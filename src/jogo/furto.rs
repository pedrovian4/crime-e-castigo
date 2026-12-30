//! O furto que se joga. Segurar o botão põe a mão no bolso alheio, e ela fica entrando: quanto
//! mais fundo, mais se leva e mais a pessoa sente. Não há sorteio. Quem acompanha o passo dela,
//! espera o sino e sabe a hora de soltar, leva; quem tem pressa, é pego.
//!
//! A regra (`Furto`) é conta pura. Os sistemas em volta dela medem a rua (passo, distância,
//! barulho), mostram os sinais no corpo da vítima e resolvem o que vem depois: a mão presa,
//! a fuga, o guarda que procura onde o viram por último.

use std::time::Duration;

use bevy::{
    ecs::system::SystemParam,
    input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
    prelude::*,
};

use crate::{
    atmosfera::clima::{Clima, Raio},
    interface::{entrada::{Acao, Intencao}, opcoes::Opcoes},
    jogo::{
        casaco::{Marcas, Peca},
        eu::{Item, Maos},
        eventos::Historia,
        impacto::{Contato, Impacto},
        jogador::Jogador,
        vida::{ALTURA_DA_BOCA, Dicas, dinheiro, Empurrao, Fala, Fim, Flagrante, Som, Vida},
    },
    mundo::mapa::{Colisao, Sorte},
    povo::{bichos::Cascos, falas::Falas, gente::Tipo, multidao::{Estado, Pessoa}},
};

/// Segundos para a mão chegar ao fundo do bolso, sem interrupção.
const DEMORA: f32 = 1.6;
/// O aviso nunca sobe mais depressa do que isto por segundo: do primeiro sinal (0,3) à virada
/// (1,0) passa sempre mais de meio segundo. Ser pego é culpa de quem não parou.
const TETO: f32 = 1.3;
/// Diferença de passo que ninguém sente, em m/s.
const FOLGA: f32 = 0.15;
/// A mais de um braço o pano já puxa; além disto não há braço que chegue.
const BRACO: f32 = 1.1;
pub const ALCANCE: f32 = 2.2;

/// A mão no bolso de alguém.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Furto {
    /// Quanto a mão entrou, de 0 a 1.
    pub fundo: f32,
    /// O quanto a pessoa sente, de 0 a 1. Em 1, ela pega você.
    pub aviso: f32,
}

/// O que a rua faz com a mão neste quadro.
#[derive(Clone, Copy, Debug)]
pub struct Quadro {
    pub dt: f32,
    /// Diferença entre a sua velocidade e a dela, em m/s.
    pub descompasso: f32,
    pub distancia: f32,
    /// Quanto a câmera gira, em rad/s: quem olha em volta mexe o ombro.
    pub giro: f32,
    /// De 0 a 1: sino, trovão, carroça, aguaceiro, a roda falando.
    pub barulho: f32,
    /// A vodca no corpo, de 0 a 100.
    pub embriaguez: f32,
    /// A mão que treme com a consciência baixa, de 0 a 1.
    pub tremor: f32,
    /// O quanto esta pessoa é atenta ao próprio bolso (1 é o comum).
    pub sente: f32,
    /// O botão continua apertado.
    pub segura: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Saque {
    Nada,
    /// Moedas soltas, de um a quatro copeques.
    Moedas,
    /// A bolsa, com o que ela leva hoje.
    Bolsa,
    /// A bolsa e uma peça: lenço, tabaqueira.
    Peca,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Andamento {
    Segue,
    Pega(Saque),
    Sentiu,
    Largou,
}

/// O que o corpo dela mostra, em ordem. Não há barra: lê-se na pessoa.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Sinal {
    Nenhum,
    /// Vira um pouco a cabeça, ajeita o ombro.
    Ombro,
    Desacelera,
    MaoAoBolso,
    Vira,
}

pub fn sinal(aviso: f32) -> Sinal {
    if aviso >= 1.0 {
        Sinal::Vira
    } else if aviso >= 0.75 {
        Sinal::MaoAoBolso
    } else if aviso >= 0.5 {
        Sinal::Desacelera
    } else if aviso >= 0.3 {
        Sinal::Ombro
    } else {
        Sinal::Nenhum
    }
}

impl Furto {
    /// Recomeçar com a mesma pessoa não zera o que ela já sentiu.
    pub fn novo(aviso: f32) -> Self {
        Self { fundo: 0.0, aviso }
    }

    /// O que a mão já alcançou.
    pub fn alcancado(&self) -> Saque {
        if self.fundo >= 1.0 {
            Saque::Peca
        } else if self.fundo >= 0.70 {
            Saque::Bolsa
        } else if self.fundo >= 0.35 {
            Saque::Moedas
        } else {
            Saque::Nada
        }
    }

    /// Quanto o aviso sobe por segundo neste quadro.
    pub fn taxa(q: &Quadro) -> f32 {
        let mao = 0.5 * q.tremor + 0.4 * (q.embriaguez / 100.0).min(1.0);
        let corpo = 0.2 + 1.3 * (q.descompasso - FOLGA).max(0.0) + 0.35 * (q.giro - 0.6).max(0.0) + 5.0 * (q.distancia - BRACO).max(0.0) + mao;
        (q.sente * corpo * (1.0 - 0.55 * q.barulho.clamp(0.0, 1.0))).min(TETO)
    }

    pub fn passar(&mut self, q: &Quadro) -> Andamento {
        if !q.segura {
            return match self.alcancado() {
                Saque::Nada => Andamento::Largou,
                saque => Andamento::Pega(saque),
            };
        }
        self.aviso += Self::taxa(q) * q.dt;
        if self.aviso >= 1.0 || q.distancia > ALCANCE {
            self.aviso = 1.0;
            return Andamento::Sentiu;
        }
        self.fundo = (self.fundo + q.dt / DEMORA).min(1.0);
        if self.fundo >= 1.0 { Andamento::Pega(Saque::Peca) } else { Andamento::Segue }
    }
}

/// O quanto cada um cuida do próprio bolso. Ninguém explica a tabela: ela se lê na rua.
pub fn sente(tipo: Tipo) -> f32 {
    match tipo {
        Tipo::Velho => 0.7,
        Tipo::Menino | Tipo::Estudante => 0.85,
        Tipo::Operario | Tipo::Mulher | Tipo::Mercador => 1.0,
        Tipo::Senhora => 1.35,
        Tipo::Guarda => 1.4,
    }
}

/// O que o feirante faz agora. O jogador vê pelo corpo dele: pegar é seguro quando ele não olha.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Atencao {
    Vigia,
    /// Arruma a mercadoria, de lado.
    Arruma,
    /// Conta o dinheiro, de costas para a rua.
    Conta,
}

/// Um ciclo de catorze segundos, defasado por pessoa: vigia quase metade do tempo.
pub fn atencao(agora: f32, semente: f32) -> Atencao {
    let t = (agora + semente * 2.3).rem_euclid(14.0);
    if t < 4.5 {
        Atencao::Vigia
    } else if t < 7.5 {
        Atencao::Arruma
    } else if t < 9.5 {
        Atencao::Vigia
    } else if t < 13.0 {
        Atencao::Conta
    } else {
        Atencao::Vigia
    }
}

/// Para onde ele olha, dado onde fica a frente da banca.
pub fn olhar_do_feirante(frente: Vec2, agora: f32, semente: f32) -> Vec2 {
    let lado = if semente.sin() > 0.0 { 1.0 } else { -1.0 };
    let giro = match atencao(agora, semente) {
        Atencao::Vigia => 0.0,
        Atencao::Arruma => 1.25 * lado,
        Atencao::Conta => 2.5 * lado,
    };
    Vec2::from_angle(giro).rotate(frente.normalize_or(Vec2::Y))
}

/// Ele vê a mão? Só o que está diante dos olhos, até nove metros.
pub fn ve(olhar: Vec2, ate_a_mao: Vec2) -> bool {
    ate_a_mao.length() < 9.0 && olhar.dot(ate_a_mao.normalize_or_zero()) > 0.34
}

/// Segundos fora da vista de quem procura. Volta a zero quando o veem; correndo, não conta:
/// quem corre chama a rua inteira.
pub fn sumido_depois(sumido: f32, a_vista: bool, correndo: bool, dt: f32) -> f32 {
    if a_vista {
        0.0
    } else if correndo {
        sumido
    } else {
        sumido + dt
    }
}

/// Segundos sumido que bastam para a busca acabar.
pub const ESQUECE: f32 = 15.0;

/// O que abafa a mão agora, de 0 a 1.
#[derive(Resource, Default)]
pub struct Barulho {
    pub agora: f32,
    /// (começa, acaba, força) de cada som que cobre.
    fontes: Vec<(f32, f32, f32)>,
}

/// O guarda não sabe onde o jogador está: sabe onde o viu.
#[derive(Resource, Default)]
pub struct Busca {
    pub visto_em: Vec2,
    pub sumido: f32,
    confere: f32,
    a_vista: bool,
}

struct EmCurso {
    alvo: Entity,
    furto: Furto,
    antes: Vec2,
    vel: Vec2,
    sinal: Sinal,
}

struct Presa {
    alvo: Entity,
    ate: f32,
    levou: Saque,
}

/// A mão direita no bolso de outra pessoa, ou presa pelo pulso.
#[derive(Resource, Default)]
pub struct MaoAlheia {
    curso: Option<EmCurso>,
    presa: Option<Presa>,
    ponto: Vec3,
    fundo: f32,
    chegada: f32,
    zumbido: f32,
}

impl MaoAlheia {
    pub fn ocupada(&self) -> bool {
        self.curso.is_some() || self.presa.is_some()
    }

    /// `vel` é a velocidade dela agora: sem isso o primeiro instante contaria como descompasso.
    pub fn comecar(&mut self, alvo: Entity, pessoa: &Pessoa, la: Vec2, vel: Vec2) {
        self.curso = Some(EmCurso { alvo, furto: Furto::novo(pessoa.sente), antes: la, vel, sinal: sinal(pessoa.sente) });
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Barulho>().init_resource::<Busca>().init_resource::<MaoAlheia>().add_systems(Update, (ouvir, procurar).before(crate::jogo::vida::Fase::Gente))
        .add_systems(Update, decidir.after(crate::jogo::vida::limpar_dicas).before(crate::jogo::vida::Fase::Historia));
    if app.world().resource::<crate::config::Config>().furto {
        app.add_systems(Update, ensaiar.before(crate::jogo::vida::Fase::Gente));
    }
}

/// O protótipo do brinquedo: aos quatro segundos, o mercador mais próximo passa a andar um
/// passo à frente do jogador, de costas. A conta vai ao terminal, quatro vezes por segundo.
fn ensaiar(
    tempo: Res<Time>,
    mapa: Res<crate::mundo::mapa::Mapa>,
    barulho: Res<Barulho>,
    mao: Res<MaoAlheia>,
    jogador: Single<&mut Jogador>,
    mut gente: Query<(&mut Pessoa, &mut Transform), Without<Jogador>>,
    mut posto: Local<bool>,
    mut relato: Local<f32>,
) {
    let mut jogador = jogador.into_inner();
    let aqui = jogador.em;
    if !*posto && tempo.elapsed_secs() > 4.0 {
        let perto = gente
            .iter_mut()
            .filter(|(p, _)| p.estado == Estado::Andando && !p.recolhido && matches!(p.tipo, Tipo::Mercador | Tipo::Senhora))
            .min_by(|a, b| a.1.translation.xz().distance(aqui).total_cmp(&b.1.translation.xz().distance(aqui)));
        if let Some((p, mut t)) = perto {
            *posto = true;
            let rumo = (mapa.nos[p.para as usize] + p.desvio - aqui).normalize_or(Vec2::Y);
            t.translation = Vec3::new(aqui.x + rumo.x * 0.9, 0.0, aqui.y + rumo.y * 0.9);
            jogador.olhar_para(aqui, aqui + rumo * 10.0, 1.2);
            info!("ensaio do furto: {:?} à frente, a {:.2} m/s", p.tipo, p.velocidade);
        }
    }
    *relato -= tempo.delta_secs();
    if let (Some(curso), true) = (&mao.curso, *relato <= 0.0) {
        *relato = 0.25;
        info!("furto: fundo {:.2} aviso {:.2} ({:?}) passo dela {:.2} meu {:.2} barulho {:.2}", curso.furto.fundo, curso.furto.aviso, curso.sinal, curso.vel.length(), jogador.velocidade.length(), barulho.agora);
    }
    if mao.presa.is_some() && *relato <= 0.0 {
        *relato = 0.25;
        info!("furto: mão presa");
    }
}

/// Junta o que faz barulho na rua: o sino da hora cheia, o trovão que chega depois do clarão,
/// os cascos de um coche por perto, a chuva grossa.
fn ouvir(
    tempo: Res<Time>,
    clima: Option<Res<Clima>>,
    cascos: Option<Res<Cascos>>,
    camera: Single<&Transform, With<Jogador>>,
    mut sons: MessageReader<Som>,
    mut raios: MessageReader<Raio>,
    mut barulho: ResMut<Barulho>,
) {
    let agora = tempo.elapsed_secs();
    let aqui = camera.translation;
    for som in sons.read() {
        if som.nome.starts_with("sino") {
            let longe = som.em.map_or(0.0, |em| em.distance(aqui));
            barulho.fontes.push((agora, agora + 3.5, (1.0 - longe / 600.0).clamp(0.35, 1.0)));
        }
    }
    for raio in raios.read() {
        let chega = agora + raio.distancia / 343.0;
        barulho.fontes.push((chega, chega + 2.5, (1.0 / (1.0 + raio.distancia / 2500.0)).max(0.4)));
    }
    barulho.fontes.retain(|&(_, acaba, _)| acaba > agora);
    let pontual = barulho.fontes.iter().filter(|&&(comeca, ..)| comeca <= agora).map(|&(.., forca)| forca).fold(0.0, f32::max);
    let coche = cascos.map_or(0.0, |c| c.0.iter().map(|em| 0.8 * (1.0 - em.distance(aqui) / 16.0)).fold(0.0, f32::max));
    let chuva = clima.map_or(0.0, |c| 0.6 * ((c.ar.chuva - 0.3) / 0.5).clamp(0.0, 1.0));
    barulho.agora = pontual.max(coche).max(chuva);
}

/// O guarda que vem tirar satisfação vai ao último lugar em que viu o jogador. Quinze segundos
/// fora da vista, sem correr, e ele desiste. Parado dentro de uma roda de gente também some.
fn procurar(
    tempo: Res<Time>,
    colisao: Res<Colisao>,
    mut busca: ResMut<Busca>,
    mut historia: ResMut<Historia>,
    jogador: Single<&Jogador>,
    mut gente: Query<(&mut Pessoa, &Transform), Without<Jogador>>,
) {
    let (dt, aqui) = (tempo.delta_secs(), jogador.em);
    let guardas: Vec<Vec2> = gente.iter().filter(|(p, _)| p.estado == Estado::Advertindo).map(|(_, t)| t.translation.xz()).collect();
    if guardas.is_empty() {
        (busca.visto_em, busca.sumido, busca.a_vista) = (aqui, 0.0, true);
        return;
    }
    // A conta das paredes custa: cinco vezes por segundo chega.
    busca.confere -= dt;
    if busca.confere <= 0.0 {
        busca.confere = 0.2;
        let quieto = jogador.rapidez < 0.4;
        let na_roda = quieto && gente.iter().filter(|(p, t)| p.estado != Estado::Advertindo && !p.recolhido && t.translation.xz().distance_squared(aqui) < 2.4 * 2.4).count() >= 3;
        busca.a_vista = guardas.iter().any(|&g| {
            let d = g.distance(aqui);
            d < 4.0 || (d < 32.0 && !na_roda && !colisao.tapada(g, aqui))
        });
    }
    if busca.a_vista {
        busca.visto_em = aqui;
    }
    busca.sumido = sumido_depois(busca.sumido, busca.a_vista, jogador.rapidez > 3.0, dt);
    if busca.sumido >= ESQUECE {
        busca.sumido = 0.0;
        for (mut p, _) in &mut gente {
            if p.estado == Estado::Advertindo {
                p.estado = p.repouso();
            }
        }
        historia.pensamentos.push_back("Perdeu-me. O coração ainda não sabe disso.".into());
    }
}

#[derive(SystemParam)]
pub struct Recados<'w, 's> {
    sons: MessageWriter<'w, Som>,
    falar: MessageWriter<'w, Fala>,
    flagrantes: MessageWriter<'w, Flagrante>,
    empurroes: MessageWriter<'w, Empurrao>,
    notas: MessageWriter<'w, crate::diario::Nota>,
    impactos: MessageWriter<'w, Impacto>,
    vibrar: MessageWriter<'w, GamepadRumbleRequest>,
    controles: Query<'w, 's, Entity, With<Gamepad>>,
    lembrancas: MessageWriter<'w, crate::povo::memoria::Lembranca>,
}

/// O que há na bolsa dela hoje.
fn bolsa(tipo: Tipo, sorte: &mut Sorte) -> i32 {
    (match tipo {
        Tipo::Senhora => 8 + sorte.ate(28),
        Tipo::Mercador => 6 + sorte.ate(23),
        Tipo::Mulher => 1 + sorte.ate(9),
        Tipo::Operario => 1 + sorte.ate(7),
        Tipo::Estudante => sorte.ate(5),
        Tipo::Velho => sorte.ate(4),
        Tipo::Menino | Tipo::Guarda => 0,
    }) as i32
}

/// A peça que vem do fundo do bolso de cada um.
fn peca_de(tipo: Tipo) -> Option<Item> {
    match tipo {
        Tipo::Senhora | Tipo::Mulher => Some(Item::Lenco),
        Tipo::Mercador | Tipo::Velho | Tipo::Guarda => Some(Item::Tabaqueira),
        _ => None,
    }
}

/// O que ele pensa depois de um furto limpo. Do sexto em diante, nada: o silêncio diz mais.
fn remorso(feitos: u32, valor: i32) -> Option<String> {
    Some(match feitos {
        0 => format!("{} no bolso. A mão nem tremeu. Devia ter tremido.", dinheiro(valor)),
        1 => format!("{}. Ela nem vai dar por falta até a noite.", dinheiro(valor)),
        2 => "Outra vez. Já sei onde pôr os pés.".into(),
        3 => "Fico bom nisto. É a pior notícia do dia.".into(),
        4 => "Não olhei para o rosto. Aprendi a não olhar.".into(),
        _ => return None,
    })
}

/// Entrega o que a mão alcançou e cobra o preço: o furto bem-feito pesa do mesmo jeito.
fn levar(saque: Saque, p: &mut Pessoa, vida: &mut Vida, historia: &mut Historia, sorte: &mut Sorte, sons: &mut MessageWriter<Som>) {
    p.limpo = true;
    let cheia = bolsa(p.tipo, sorte);
    let valor = match saque {
        Saque::Nada => 0,
        Saque::Moedas => cheia.min(1 + sorte.ate(4) as i32),
        Saque::Bolsa | Saque::Peca => cheia,
    };
    vida.copeques += valor;
    let pobre = matches!(p.tipo, Tipo::Velho | Tipo::Mulher | Tipo::Menino);
    vida.pesar(if pobre { -5.0 } else { -3.0 } * if saque == Saque::Moedas { 0.6 } else { 1.0 });
    let peca = (saque == Saque::Peca).then(|| peca_de(p.tipo)).flatten();
    if let Some(item) = peca {
        vida.casaco.dar(Peca { item, marcas: Marcas { furtada: true, ..default() } });
    }
    if valor > 0 {
        sons.write(Som::aqui("moedas", 0.4));
    }
    let frase = match (valor, peca) {
        (0, None) => Some("Bolso vazio. Roubei um pobre e nem isso consegui.".into()),
        (_, Some(item)) if vida.furtos < 5 => Some(format!("{} e {}. Ainda tem o cheiro de outra pessoa.", dinheiro(valor), item.nome())),
        _ => remorso(vida.furtos, valor),
    };
    historia.pensamentos.extend(frase);
    vida.furtos += 1;
}

/// Conduz a mão no bolso alheio, quadro a quadro, e o que vem depois dela.
pub fn conduzir(
    tempo: Res<Time>,
    (barulho, fim, opcoes): (Res<Barulho>, Res<Fim>, Res<Opcoes>),
    intencao: Res<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut vida: ResMut<Vida>,
    mut maos: ResMut<Maos>,
    mut mao: ResMut<MaoAlheia>,
    mut historia: ResMut<Historia>,
    jogador: Single<(&Transform, &mut Jogador)>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut recados: Recados,
    mut sorte: Local<Option<Sorte>>,
) {
    let (dt, agora) = (tempo.delta_secs(), tempo.elapsed_secs());
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(vida.vida_numero as u64 * 131 + 17));
    let (lugar, mut jogador) = jogador.into_inner();
    let aqui = lugar.translation.xz();

    // A mão vai e volta do bolso em dois décimos de segundo; a pose é de `eu.rs`.
    let la = mao.ocupada();
    mao.chegada = (mao.chegada + if la { dt } else { -dt } / 0.22).clamp(0.0, 1.0);
    maos.furta = (mao.chegada > 0.0).then_some((mao.ponto, mao.fundo, mao.chegada));
    if !la {
        mao.fundo = 0.0;
    }

    if let Some(mut curso) = mao.curso.take() {
        let Ok((_, mut p, t)) = gente.get_mut(curso.alvo) else { return };
        if fim.0.is_some() || dt <= 0.0 {
            return;
        }
        let la = t.translation.xz();
        curso.vel += ((la - curso.antes) / dt - curso.vel) * (12.0 * dt).min(1.0);
        curso.antes = la;
        let distraido = matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Posto);
        let quadro = Quadro {
            dt,
            descompasso: (jogador.velocidade - curso.vel).length(),
            distancia: la.distance(aqui),
            giro: intencao.olhar.x.abs() / dt,
            barulho: barulho.agora.max(if p.base == Estado::Roda { 0.4 } else { 0.0 }),
            embriaguez: vida.embriaguez,
            tremor: ((30.0 - vida.consciencia) / 30.0).max(0.0),
            sente: sente(p.tipo),
            segura: distraido && intencao.segurando(Acao::Alternativa),
        };
        let andamento = curso.furto.passar(&quadro);
        p.sente = curso.furto.aviso;
        // O bolso direito do casaco dela.
        (mao.ponto, mao.fundo) = (t.translation + t.rotation * Vec3::new(0.17, 0.93 * p.porte, 0.02), curso.furto.fundo);
        // No teclado é tudo ou nada: a menos de um braço, o passo se ajusta a oitenta por cento do dela.
        jogador.acompanha = (!intencao.usando_controle && quadro.distancia < 1.25).then_some(curso.vel.length());
        // O pano dela avisa a quem escuta; o controle, a quem segura.
        let agora_mostra = sinal(curso.furto.aviso);
        if agora_mostra > curso.sinal {
            curso.sinal = agora_mostra;
            if matches!(agora_mostra, Sinal::Ombro | Sinal::MaoAoBolso) {
                recados.sons.write(Som::em("pano", t.translation + Vec3::Y * 1.2, 0.5));
            }
        }
        mao.zumbido -= dt;
        if intencao.usando_controle && opcoes.vibracao && mao.zumbido <= 0.0 {
            mao.zumbido = 0.06;
            for gamepad in recados.controles.iter() {
                recados.vibrar.write(GamepadRumbleRequest::Add { gamepad, duration: Duration::from_millis(70), intensity: GamepadRumbleIntensity::weak_motor(0.06 + 0.5 * curso.furto.aviso) });
            }
        }
        match andamento {
            Andamento::Segue => {
                dicas.q = Some("Soltar: sair com o que a mão alcançou".into());
                mao.curso = Some(curso);
            }
            Andamento::Largou => debug!("furto: largou em {:.2}", curso.furto.fundo),
            Andamento::Pega(saque) => {
                recados.notas.write(crate::diario::Nota::Agiu("furtou do bolso"));
                info!("furto: levou {saque:?} com aviso {:.2}", curso.furto.aviso);
                recados.impactos.write(Impacto::novo(Contato::Mao, Vec3::NEG_Z, 0.35));
                levar(saque, &mut p, &mut vida, &mut historia, sorte, &mut recados.sons);
            }
            Andamento::Sentiu => {
                // Ela vira e segura o pulso. Um instante para decidir o que se é.
                recados.notas.write(crate::diario::Nota::Agiu("foi pego com a mão no bolso"));
                recados.impactos.write(Impacto::novo(Contato::Pancada, Vec3::new(0.4, 0.0, -1.0), 0.7).com_pausa());
                recados.sons.write(Som::em(if p.tipo.mulher() { "ai_m" } else { "ai_h" }, t.translation + Vec3::Y * ALTURA_DA_BOCA, 0.8));
                p.reagir(Estado::Atendendo, agora + 4.0, aqui);
                mao.presa = Some(Presa { alvo: curso.alvo, ate: agora + 1.2, levou: curso.furto.alcancado() });
            }
        }
    }

}

/// A mão presa pelo pulso: um instante para devolver, inventar ou arrancar. Decide antes de
/// tudo o mais no quadro, para que nenhum lugar por perto fique com o botão.
pub fn decidir(
    tempo: Res<Time>,
    (falas, fim): (Res<Falas>, Res<Fim>),
    mut intencao: ResMut<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut vida: ResMut<Vida>,
    mut mao: ResMut<MaoAlheia>,
    mut historia: ResMut<Historia>,
    jogador: Single<&mut Jogador>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut recados: Recados,
    mut sorte: Local<Option<Sorte>>,
) {
    let mut jogador = jogador.into_inner();
    if jogador.preso {
        jogador.preso = false;
    }
    let agora = tempo.elapsed_secs();
    let aqui = jogador.em;
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(vida.vida_numero as u64 * 131 + 19));
    let Some(presa) = mao.presa.take() else { return };
    // Sozinho com ela, a mentira passa. Com gente em volta, alguém viu.
    let olhando = gente.iter().filter(|(e, o, t)| *e != presa.alvo && !o.recolhido && t.translation.xz().distance_squared(aqui) < 6.0 * 6.0).count();
    let Ok((_, mut p, t)) = gente.get_mut(presa.alvo) else { return };
    if fim.0.is_some() {
        return;
    }
    let pes = t.translation;
    let senhora = if p.tipo.mulher() { "senhora" } else { "senhor" };
    let mut grito = Grito { quem: presa.alvo, pes, aqui, agora, falas: &falas, sorte, recados: &mut recados };
    if intencao.interagir {
        intencao.interagir = false;
        // Devolver. Fingir honestidade funciona uma vez com cada pessoa.
        grito.recados.notas.write(crate::diario::Nota::Agiu("devolveu"));
        if std::mem::replace(&mut p.enganado, true) {
            historia.pensamentos.push_back("Duas vezes a mesma pessoa. Ela não é tola.".into());
            vida.pesar(-2.0);
            grito.dar(&mut p, &mut vida, 20.0);
        } else {
            historia.pensamentos.push_back(format!("\"Caiu, {senhora}.\""));
            p.sente = 0.0;
            p.gesto = agora + 2.0;
            p.reagir(Estado::Atendendo, agora + 2.5, aqui);
            grito.recados.flagrantes.write(Flagrante { em: aqui, gravidade: 7.0 });
        }
    } else if intencao.alternativa {
        intencao.alternativa = false;
        grito.recados.notas.write(crate::diario::Nota::Agiu("inventou"));
        historia.pensamentos.push_back(format!("\"Perdão, {senhora}. Empurraram-me.\""));
        vida.pesar(-3.0);
        if olhando == 0 {
            p.sente = 0.6;
            p.reagir(Estado::Atendendo, agora + 2.0, aqui);
            if presa.levou >= Saque::Moedas {
                levar(Saque::Moedas, &mut p, &mut vida, &mut historia, grito.sorte, &mut grito.recados.sons);
            }
        } else {
            grito.dar(&mut p, &mut vida, 20.0);
        }
    } else if intencao.empurrar {
        intencao.empurrar = false;
        // Arrancar a mão: sai-se com o que ela tinha, e vira agressão.
        grito.recados.notas.write(crate::diario::Nota::Agiu("arrancou a mão"));
        grito.recados.impactos.write(Impacto::novo(Contato::Pancada, Vec3::Z, 0.8).com_pausa());
        if presa.levou > Saque::Nada {
            levar(presa.levou.min(Saque::Bolsa), &mut p, &mut vida, &mut historia, grito.sorte, &mut grito.recados.sons);
        }
        grito.dar(&mut p, &mut vida, 26.0);
        p.derrubar((pes.xz() - aqui).normalize_or(Vec2::Y) * 3.2, agora, 0.8, aqui);
        vida.pesar(-2.0);
    } else if agora >= presa.ate {
        vida.pesar(-2.0);
        grito.dar(&mut p, &mut vida, 20.0);
    } else {
        jogador.preso = true;
        dicas.e = Some(format!("Devolver: \"Caiu, {senhora}.\""));
        dicas.q = Some("Inventar uma desculpa".into());
        dicas.mao = Some(format!("[{}]  Arrancar a mão", intencao.rotulo(Acao::Empurrar)));
        mao.presa = Some(presa);
    }
}

/// Ela grita, e a rua fica sabendo.
struct Grito<'a, 'w, 's> {
    quem: Entity,
    pes: Vec3,
    aqui: Vec2,
    agora: f32,
    falas: &'a Falas,
    sorte: &'a mut Sorte,
    recados: &'a mut Recados<'w, 's>,
}

impl Grito<'_, '_, '_> {
    fn dar(&mut self, p: &mut Pessoa, vida: &mut Vida, gravidade: f32) {
        self.recados.falar.write(p.diz(self.pes, Falas::uma(&self.falas.carteira, self.sorte)));
        self.recados.sons.write(Som::em(if p.tipo.mulher() { "ai_m" } else { "grito_h" }, self.pes + Vec3::Y * ALTURA_DA_BOCA, 1.0));
        p.gesto = self.agora + 3.0;
        p.reagir(Estado::Atendendo, self.agora + 4.0, self.aqui);
        self.recados.flagrantes.write(Flagrante { em: self.aqui, gravidade });
        // Ela não esquece a cara de quem lhe meteu a mão no bolso, e conta.
        self.recados.lembrancas.write(crate::povo::memoria::Lembranca { quem: self.quem, feito: crate::povo::memoria::Feito::Furtou });
        match p.tipo {
            Tipo::Operario => {
                self.recados.empurroes.write(Empurrao((self.aqui - self.pes.xz()).normalize_or_zero() * 6.5));
            }
            Tipo::Guarda => {
                vida.advertencias += 2;
                vida.calor = (vida.calor + 25.0).min(100.0);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const TODOS: [Tipo; 8] = [Tipo::Velho, Tipo::Menino, Tipo::Estudante, Tipo::Operario, Tipo::Mulher, Tipo::Mercador, Tipo::Senhora, Tipo::Guarda];

    fn quadro(dt: f32, descompasso: f32, distancia: f32, sente: f32) -> Quadro {
        Quadro { dt, descompasso, distancia, giro: 0.0, barulho: 0.0, embriaguez: 0.0, tremor: 0.0, sente, segura: true }
    }

    #[test]
    fn quem_acompanha_o_passo_leva_a_bolsa_sempre() {
        for tipo in TODOS {
            for descompasso in [0.0, 0.08, 0.15] {
                let mut furto = Furto::default();
                let mut q = quadro(1.0 / 60.0, descompasso, 0.9, sente(tipo));
                while furto.fundo < 0.70 {
                    assert_eq!(furto.passar(&q), Andamento::Segue, "{tipo:?} sentiu com descompasso {descompasso}");
                }
                q.segura = false;
                assert_eq!(furto.passar(&q), Andamento::Pega(Saque::Bolsa));
            }
        }
        // Soltar cedo demais sai de mãos vazias; um pouco depois, com as moedas.
        let mut furto = Furto { fundo: 0.2, aviso: 0.1 };
        assert_eq!(furto.passar(&Quadro { segura: false, ..quadro(0.016, 0.0, 0.9, 1.0) }), Andamento::Largou);
        furto.fundo = 0.4;
        assert_eq!(furto.passar(&Quadro { segura: false, ..quadro(0.016, 0.0, 0.9, 1.0) }), Andamento::Pega(Saque::Moedas));
    }

    #[test]
    fn parado_enquanto_ela_anda_e_pego_antes_da_bolsa() {
        // O velho anda a 0,6 m/s; os outros, de 1,0 a 1,7.
        for (tipo, passo) in [(Tipo::Velho, 0.6), (Tipo::Velho, 0.9), (Tipo::Mulher, 1.0), (Tipo::Mercador, 1.3), (Tipo::Senhora, 1.0), (Tipo::Operario, 1.7)] {
            let (mut furto, mut distancia, dt) = (Furto::default(), 0.9, 1.0 / 60.0);
            let fim = loop {
                distancia += passo * dt;
                match furto.passar(&quadro(dt, passo, distancia, sente(tipo))) {
                    Andamento::Segue => {}
                    outro => break outro,
                }
            };
            assert_eq!(fim, Andamento::Sentiu);
            assert!(furto.fundo < 0.70, "{tipo:?} a {passo} m/s: a mão chegou a {}", furto.fundo);
        }
    }

    #[test]
    fn o_sino_cobre_a_mao() {
        let q = quadro(0.016, 0.6, 1.0, 1.0);
        let coberto = Quadro { barulho: 1.0, ..q };
        assert!(Furto::taxa(&coberto) <= 0.6 * Furto::taxa(&q));
        // Mão que treme e vodca denunciam, mesmo no passo certo.
        let calmo = quadro(0.016, 0.0, 0.9, 1.0);
        assert!(Furto::taxa(&Quadro { tremor: 1.0, ..calmo }) > 2.0 * Furto::taxa(&calmo));
        assert!(Furto::taxa(&Quadro { embriaguez: 80.0, ..calmo }) > Furto::taxa(&calmo));
        assert!(Furto::taxa(&Quadro { giro: 3.0, ..calmo }) > Furto::taxa(&calmo));
    }

    #[test]
    fn do_primeiro_sinal_a_ser_pego_ha_meio_segundo() {
        for quadros in [30.0, 90.0] {
            let dt = 1.0 / quadros;
            // O pior caso: correndo, bêbado, tremendo, com a mais atenta das vítimas.
            let q = Quadro { tremor: 1.0, embriaguez: 100.0, giro: 6.0, ..quadro(dt, 5.0, 2.1, 1.4) };
            let (mut furto, mut t, mut primeiro) = (Furto::default(), 0.0, None);
            let pego = loop {
                let andamento = furto.passar(&q);
                t += dt;
                if primeiro.is_none() && sinal(furto.aviso) >= Sinal::Ombro {
                    primeiro = Some(t);
                }
                if andamento == Andamento::Sentiu {
                    break t;
                }
            };
            assert!(pego - primeiro.unwrap() >= 0.5, "a {quadros} quadros por segundo: {} s", pego - primeiro.unwrap());
        }
        assert!([0.0, 0.3, 0.5, 0.75, 1.0].map(sinal).is_sorted());
    }

    #[test]
    fn o_feirante_olha_para_algum_lugar_e_a_busca_esquece() {
        let frente = Vec2::new(0.0, 1.0);
        let mut vigiando = 0;
        for k in 0..1400 {
            let agora = k as f32 * 0.01;
            let olhar = olhar_do_feirante(frente, agora, 0.7);
            let ve_a_banca = ve(olhar, frente * 1.2);
            assert_eq!(ve_a_banca, atencao(agora, 0.7) == Atencao::Vigia);
            vigiando += ve_a_banca as u32;
        }
        assert!((500..800).contains(&vigiando), "vigia {vigiando} de 1400");
        assert!(!ve(frente, frente * 12.0), "longe demais");
        // Quinze segundos fora da vista, sem correr; correr não conta, ser visto zera.
        let mut sumido = 0.0;
        for _ in 0..(16 * 60) {
            sumido = sumido_depois(sumido, false, false, 1.0 / 60.0);
        }
        assert!(sumido >= ESQUECE);
        assert_eq!(sumido_depois(sumido, false, true, 1.0), sumido);
        assert_eq!(sumido_depois(sumido, true, false, 1.0), 0.0);
    }
}
