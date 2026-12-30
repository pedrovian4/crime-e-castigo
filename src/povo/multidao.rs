//! Gente na rua, sempre em volta do jogador: quem fica para trás reaparece adiante.
//! Uns andam, outros param em roda para conversar, os feirantes apregoam. Todos reagem:
//! respondem quando se fala com eles e não perdoam um encontrão.

use std::f32::consts::TAU;

use bevy::{camera::visibility::VisibilityRange, prelude::*};

use crate::{
    mundo::cidade::{Cena, Materiais},
    config::Config,
    povo::corpos::{Corpos, mirada},
    povo::marcha::{self, GradeDeGente, Vizinho},
    medicao::{Trecho, cronometrar},
    povo::rosto::Cara,
    interface::entrada::Intencao,
    povo::falas::Falas,
    povo::gente::{COTOVELO, Elenco, Figurino, JOELHO, OMBRO, PESCOCO, QUADRIL, Tipo},
    jogo::jogador::Jogador,
    atmosfera::clima::Tempo,
    atmosfera::luz::Atmosfera,
    jogo::furto::olhar_do_feirante,
    mundo::mapa::{Colisao, Mapa, Sorte},
    mundo::marcos::Postos,
    jogo::conversa::Conversa,
    jogo::vida::{Dicas, Empurrao, Fala, Fase, Fim, Flagrante, Som, Susto, Vida, Voz},
};

pub const PERTO: f32 = 110.0;
pub const LONGE: f32 = 280.0;
/// Até aqui a pessoa tem braços e pernas que se mexem; depois vira um vulto de peça única.
pub const DETALHE: f32 = 55.0;
/// Até onde se vê o vulto de uma pessoa.
pub const VULTO_ATE: f32 = 210.0;
const RAIO: f32 = 0.27;
/// Distância entre os centros em que jogador e pedestre se tocam.
const TOQUE: f32 = 0.62;
pub const ENCONTRAO: f32 = 3.8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Estado {
    Andando,
    /// Parado numa roda de conversa.
    Roda,
    /// Atrás da banca, vendendo.
    Posto,
    Voltando,
    /// Virado para o jogador, respondendo.
    Atendendo,
    Cambaleando,
    Fugindo,
    /// Guarda a caminho do jogador para repreendê-lo.
    Advertindo,
}

#[derive(Component)]
pub struct Pessoa {
    pub tipo: Tipo,
    pub(crate) voz: Voz,
    pub(crate) de: u32,
    pub(crate) para: u32,
    pub(crate) desvio: Vec2,
    pub(crate) velocidade: f32,
    pub(crate) sorte: Sorte,
    pub(crate) estado: Estado,
    /// O que faz quando não está reagindo a nada: andar, conversar ou vender.
    pub(crate) base: Estado,
    pub(crate) ate: f32,
    pub(crate) depois: Estado,
    /// Para onde olha, ou de quem foge.
    pub(crate) foco: Vec2,
    pub(crate) impulso: Vec2,
    /// Seu lugar na roda ou atrás da banca.
    pub(crate) casa: Vec2,
    pub(crate) fase: f32,
    pub(crate) passo: f32,
    pub(crate) gesto: f32,
    pub(crate) calado: f32,
    pub(crate) semente: f32,
    /// À noite boa parte da cidade se recolhe.
    pub(crate) recolhido: bool,
    /// Braços e coxas (0..4), antebraços e canelas (4..8), tronco e cabeça (8, 9).
    pub(crate) membros: [Entity; 10],
    /// Tem corpo esculpido (`corpos.rs`): de perto, é ele que aparece no lugar do vulto.
    pub encorpado: bool,
    pub vulto: Entity,
    /// Qual dos modelos do seu tipo, e o tamanho em relação a ele.
    pub figura: u32,
    pub porte: f32,
    /// Braço estendido mostrando um rumo, e até quando.
    pub aponta: Option<(Vec2, f32, f32)>,
    /// Já deu o que tinha para dar: esmola pedida, carteira batida.
    pub(crate) limpo: bool,
    /// O quanto sente uma mão no bolso, de 0 a 1 (`furto.rs`). O corpo mostra.
    pub sente: f32,
    /// Já ouviu um "caiu, senhora": não cai duas vezes.
    pub(crate) enganado: bool,
    /// A frente da banca, para quem vende.
    pub(crate) vitrine: Vec2,
    /// Até quando olha para um barulho em vez de olhar a banca.
    pub(crate) distraido: f32,
    /// A velocidade com que anda de fato: arranca, freia e desvia com ela (`marcha.rs`).
    pub(crate) vel: Vec2,
    /// O lado que escolheu ao cruzar com alguém de frente (1 direita, -1 esquerda) e até quando vale.
    pub(crate) lado: (i8, f32),
    /// Há quantos segundos quer andar e não sai do lugar, e até quando força a passagem.
    pub(crate) travado: f32,
    pub(crate) fura_ate: f32,
    /// Quando vem a próxima hesitação. Zero: ainda não sorteou.
    pub(crate) hesita_em: f32,
    /// Até quando diminui o passo e olha para trás.
    pub espia_ate: f32,
    /// Parou para apalpar o bolso: desde quando e até quando.
    pub apalpa: (f32, f32),
}

/// O que o corpo precisa saber para se mexer.
pub struct Postura {
    pub tonto: bool,
    /// Parado, com as mãos livres para gesticular.
    pub parado: bool,
    /// Em conversa com o jogador.
    pub comigo: bool,
    pub cara: Cara,
    pub semente: f32,
}

impl Pessoa {
    pub(crate) fn repouso(&self) -> Estado {
        if self.base == Estado::Andando { Estado::Andando } else { Estado::Voltando }
    }

    pub fn postura(&self) -> Postura {
        let parado = matches!(self.estado, Estado::Roda | Estado::Posto | Estado::Atendendo | Estado::Advertindo);
        let cara = match self.estado {
            Estado::Fugindo => Cara { medo: 1.0, ..default() },
            Estado::Cambaleando => Cara { medo: 0.6, raiva: 0.3, ..default() },
            Estado::Advertindo => Cara { raiva: 0.8, ..default() },
            // Quem vende sorri a quem compra.
            Estado::Atendendo if self.base == Estado::Posto => Cara { alegria: 0.45, ..default() },
            _ => Cara::default(),
        };
        let comigo = matches!(self.estado, Estado::Atendendo | Estado::Advertindo);
        Postura { tonto: self.estado == Estado::Cambaleando, parado, comigo, cara, semente: self.semente }
    }

    pub(crate) fn reagir(&mut self, estado: Estado, ate: f32, foco: Vec2) {
        (self.estado, self.ate, self.foco) = (estado, ate, foco);
        self.depois = self.repouso();
    }

    /// Leva um tranco vindo de `de` e perde o pé: cambaleia para o lado de `impulso` por
    /// `tombo` segundos (o velho demora mais a se aprumar). O que vem depois (fugir, chamar
    /// o guarda, pesar na consciência) é de quem chama, e `depois` só vale se posto em seguida.
    pub(crate) fn derrubar(&mut self, impulso: Vec2, agora: f32, tombo: f32, de: Vec2) {
        let tombo = if self.tipo == Tipo::Velho { tombo.max(2.2) } else { tombo };
        self.impulso = impulso;
        self.reagir(Estado::Cambaleando, agora + tombo, de);
    }

    /// O que esta pessoa, de pé em `pes`, diz ao jogador.
    pub(crate) fn diz(&self, pes: Vec3, texto: impl Into<String>) -> Fala {
        Fala::de_pe(self.tipo.nome(), self.voz, pes, texto)
    }
}

#[derive(Component)]
struct Membro;

struct Roda {
    centro: Vec2,
    gente: Vec<Entity>,
    conversa: usize,
    linha: usize,
    proxima: f32,
}

#[derive(Resource, Default)]
struct Rodas {
    rodas: Vec<Roda>,
    feirantes: Vec<Entity>,
    pregao: f32,
    murmurio: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Rodas>()
        .add_message::<AbrirAlas>()
        .add_systems(PostStartup, povoar)
        .init_resource::<GradeDeGente>()
        .add_systems(Update, (enxergar, mover, reciclar, alarmar, contato, prosear, animar).chain().in_set(Fase::Gente));
}

/// Um coche vem vindo por aqui, neste rumo: quem está na frente dele sai para o lado.
#[derive(Message, Clone, Copy)]
pub struct AbrirAlas {
    pub de: Vec2,
    pub rumo: Vec2,
}

/// Evita dar meia-volta quando existe outra saída.
pub fn proxima_esquina(mapa: &Mapa, em: u32, veio_de: u32, sorte: &mut Sorte) -> u32 {
    let saidas = mapa.vizinhos(em);
    let outras = saidas.iter().filter(|&&v| v != veio_de).count();
    if outras == 0 {
        return saidas.first().copied().unwrap_or(em);
    }
    let escolha = sorte.ate(outras);
    saidas.iter().copied().filter(|&v| v != veio_de).nth(escolha).unwrap_or(veio_de)
}

/// Um canto junto à parede, fora do caminho de quem passa.
pub fn canto_de_rua(mapa: &Mapa, colisao: &Colisao, centro: Vec2, min: f32, sorte: &mut Sorte) -> Option<Vec2> {
    let no = mapa.nos[mapa.no_perto(centro, min, LONGE - 30.0, sorte)? as usize];
    let lado = mapa.rumo_da_rua(no).perp() * if sorte.ate(2) == 0 { 2.2 } else { -2.2 };
    Some(if colisao.livre(no + lado, 0.9) { no + lado } else { no })
}

fn voz_de(tipo: Tipo, sorte: &mut Sorte) -> Voz {
    match tipo {
        Tipo::Mulher | Tipo::Senhora => Voz::Mulher(sorte.ate(16) as u8),
        Tipo::Velho => Voz::Velho,
        Tipo::Menino => Voz::Crianca,
        _ => Voz::Homem(sorte.ate(16) as u8),
    }
}

fn vestir(commands: &mut Commands, figurino: &Figurino, material: &Handle<Cena>, mut pessoa: Pessoa, pos: Vec2) -> Entity {
    let escala = figurino.escala * pessoa.porte;
    let em = Transform::from_xyz(pos.x, 0.0, pos.y);
    if pessoa.encorpado {
        // O corpo esculpido já vem do tamanho certo; só o vulto de longe usa a escala do figurino.
        let pai = commands.spawn((em, Visibility::default())).id();
        let faixa = VisibilityRange::abrupt(0.0, VULTO_ATE);
        let vulto = (ChildOf(pai), Mesh3d(figurino.vulto.clone()), MeshMaterial3d(material.clone()), Transform::from_scale(Vec3::splat(escala)), faixa);
        pessoa.vulto = commands.spawn(vulto).id();
        commands.entity(pai).insert(pessoa);
        return pai;
    }
    let perto = VisibilityRange::abrupt(0.0, DETALHE);
    let pai = commands.spawn((em.with_scale(Vec3::splat(escala)), Visibility::default())).id();
    let mut osso = |de: Entity, malha: &Handle<Mesh>, em: Vec3| {
        commands.spawn((ChildOf(de), Mesh3d(malha.clone()), MeshMaterial3d(material.clone()), Membro, Transform::from_translation(em), perto.clone())).id()
    };
    // Braços e cabeça pendem do tronco, e as pernas do quadril: quando o tronco gira ou
    // se inclina, leva junto o que está preso nele.
    let tronco = osso(pai, &figurino.corpo, Vec3::ZERO);
    pessoa.membros[8] = tronco;
    pessoa.membros[9] = osso(tronco, &figurino.cabeca, PESCOCO);
    for (i, lado) in [-1.0, 1.0].into_iter().enumerate() {
        let lado = Vec3::new(lado, 1.0, 1.0);
        let braco = osso(tronco, &figurino.braco, OMBRO * lado);
        pessoa.membros[i] = braco;
        pessoa.membros[4 + i] = osso(braco, &figurino.antebraco, COTOVELO);
        if let Some((coxa, canela)) = &figurino.perna {
            let perna = osso(pai, coxa, QUADRIL * lado);
            pessoa.membros[2 + i] = perna;
            pessoa.membros[6 + i] = osso(perna, canela, JOELHO);
        }
    }
    pessoa.vulto = commands.spawn((ChildOf(pai), Mesh3d(figurino.vulto.clone()), MeshMaterial3d(material.clone()), VisibilityRange::abrupt(DETALHE, VULTO_ATE))).id();
    commands.entity(pai).insert(pessoa);
    pai
}

fn povoar(
    mut commands: Commands,
    config: Res<Config>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    elenco: Res<Elenco>,
    corpos: Res<Corpos>,
    materiais: Res<Materiais>,
    postos: Res<Postos>,
    camera: Single<&Transform, With<Camera3d>>,
    mut rodas: ResMut<Rodas>,
) {
    let centro = camera.translation.xz();
    let nova = |tipo: Tipo, mut sorte: Sorte| Pessoa {
        tipo,
        encorpado: corpos.previsto(tipo),
        vulto: Entity::PLACEHOLDER,
        figura: sorte.ate(1 << 20) as u32,
        porte: sorte.entre(0.95, 1.05),
        aponta: None,
        limpo: false,
        sente: 0.0,
        enganado: false,
        vitrine: Vec2::ZERO,
        distraido: 0.0,
        vel: Vec2::ZERO,
        lado: (0, 0.0),
        travado: 0.0,
        fura_ate: 0.0,
        hesita_em: 0.0,
        espia_ate: 0.0,
        apalpa: (0.0, 0.0),
        voz: voz_de(tipo, &mut sorte),
        de: 0,
        para: 0,
        desvio: Vec2::new(sorte.entre(0.9, 2.1), sorte.entre(0.9, 2.1)) * Vec2::new(if sorte.ate(2) == 0 { 1.0 } else { -1.0 }, if sorte.ate(2) == 0 { 1.0 } else { -1.0 }),
        // Cada um anda no passo que a perna pede, um pouco mais ou um pouco menos conforme o gênio.
        velocidade: tipo.passo_de_conforto() * sorte.entre(0.85, 1.22),
        semente: sorte.entre(0.0, TAU),
        sorte,
        estado: Estado::Andando,
        base: Estado::Andando,
        ate: 0.0,
        depois: Estado::Andando,
        foco: Vec2::ZERO,
        impulso: Vec2::ZERO,
        casa: Vec2::ZERO,
        fase: 0.0,
        passo: 0.0,
        gesto: 0.0,
        calado: 0.0,
        recolhido: false,
        membros: [Entity::PLACEHOLDER; 10],
    };
    let figurinos = &elenco.figurinos;
    let mut sorteio = Sorte::nova(77);

    // Uma roda de dois ou três a cada nove pessoas; o resto anda.
    let mut i = 0;
    while i < config.npcs {
        let em_roda = if i % 9 == 0 { 2 + sorteio.ate(2) } else { 0 };
        let canto = (em_roda > 0).then(|| canto_de_rua(&mapa, &colisao, centro, 6.0, &mut sorteio)).flatten();
        if let Some(canto) = canto {
            let giro = sorteio.entre(0.0, TAU);
            let gente = (0..em_roda)
                .map(|k| {
                    let figurino = &figurinos[sorteio.ate(figurinos.len())];
                    let lugar = canto + Vec2::from_angle(giro + k as f32 / em_roda as f32 * TAU) * 0.72;
                    let mut p = nova(figurino.tipo, Sorte::nova((i + k) as u64 + 100));
                    (p.estado, p.base, p.casa, p.foco) = (Estado::Roda, Estado::Roda, lugar, canto);
                    vestir(&mut commands, figurino, &materiais.liso, p, lugar)
                })
                .collect();
            rodas.rodas.push(Roda { centro: canto, gente, conversa: sorteio.ate(1000), linha: 0, proxima: sorteio.entre(0.0, 6.0) });
            i += em_roda;
            continue;
        }
        let figurino = &figurinos[sorteio.ate(figurinos.len())];
        let mut p = nova(figurino.tipo, Sorte::nova(i as u64 + 100));
        i += 1;
        let Some(de) = mapa.no_perto(centro, 4.0, LONGE - 20.0, &mut p.sorte) else { continue };
        (p.de, p.para) = (de, proxima_esquina(&mapa, de, de, &mut p.sorte));
        let pos = mapa.nos[de as usize].lerp(mapa.nos[p.para as usize], p.sorte.entre(0.0, 1.0)) + p.desvio;
        vestir(&mut commands, figurino, &materiais.liso, p, pos);
    }

    // Feirantes: sempre os mesmos, atrás das mesmas bancas.
    let vendem: Vec<&Figurino> = figurinos.iter().filter(|f| matches!(f.tipo, Tipo::Mercador | Tipo::Mulher)).collect();
    for (k, &(lugar, frente)) in postos.0.iter().enumerate() {
        let figurino = vendem[sorteio.ate(vendem.len())];
        let mut p = nova(figurino.tipo, Sorte::nova(k as u64 + 9000));
        (p.estado, p.base, p.casa, p.foco, p.vitrine) = (Estado::Posto, Estado::Posto, lugar, lugar + frente, frente);
        p.de = k as u32;
        rodas.feirantes.push(vestir(&mut commands, figurino, &materiais.liso, p, lugar));
    }
}

/// A que distância do jogador a gente deixa de desviar e de sentir parede: longe, o trajeto
/// entre as esquinas já é livre e ninguém vê corpo atravessar corpo.
const DESVIA_ATE: f32 = 60.0;
/// A que distância da esquina o pedestre já toma a rua seguinte: é o que arredonda a curva.
const CHEGOU: f32 = 0.6;

/// Guarda a rua como está para o quadro seguinte: quem anda decide olhando esta foto, e não a
/// decisão dos outros. Entram os pedestres, o jogador e o meio de cada roda de conversa.
fn enxergar(mut grade: ResMut<GradeDeGente>, jogador: Single<(&Transform, &Jogador)>, gente: Query<(Entity, &Pessoa, &Transform), Without<Jogador>>, rodas: Res<Rodas>) {
    let _t = cronometrar(Trecho::Multidao);
    grade.limpar();
    let (eu, jogador) = *jogador;
    let centro = eu.translation.xz();
    // O jogador é um estudante como outro qualquer: cedem a ele ou não conforme quem são.
    grade.por(Vizinho { chave: u32::MAX, em: centro, vel: jogador.velocidade, raio: RAIO, vez: marcha::vez(Tipo::Estudante) });
    let longe = (DESVIA_ATE + marcha::VISTA).powi(2);
    for (entidade, p, transform) in &gente {
        let em = transform.translation.xz();
        if p.recolhido || em.distance_squared(centro) > longe {
            continue;
        }
        let parado = matches!(p.estado, Estado::Roda | Estado::Posto | Estado::Atendendo);
        grade.por(Vizinho { chave: entidade.index_u32(), em, vel: if parado { Vec2::ZERO } else { p.vel }, raio: RAIO, vez: if parado { marcha::FIXO } else { marcha::vez(p.tipo) } });
    }
    // Ninguém corta uma conversa pelo meio.
    for (k, roda) in rodas.rodas.iter().enumerate().filter(|(_, r)| r.gente.len() > 1 && r.centro.distance_squared(centro) < longe) {
        grade.por(Vizinho { chave: u32::MAX - 1 - k as u32, em: roda.centro, vel: Vec2::ZERO, raio: 0.55, vez: marcha::FIXO });
    }
}

fn mover(
    tempo: Res<Time>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    atmosfera: Res<Atmosfera>,
    busca: Res<crate::jogo::furto::Busca>,
    grade: Res<GradeDeGente>,
    jogador: Single<&Transform, With<Jogador>>,
    mut gente: Query<(Entity, &mut Pessoa, &mut Transform), Without<Jogador>>,
) {
    let _t = cronometrar(Trecho::Multidao);
    let dt = tempo.delta_secs();
    if dt == 0.0 {
        return;
    }
    // Na chuva todo mundo aperta o passo; no calor parado, arrasta.
    let pressa = if atmosfera.pressa > 0.0 { atmosfera.pressa } else { 1.0 };
    // O guarda vai aonde viu o jogador por último, não aonde ele está.
    let alvo_do_guarda = busca.visto_em;
    let agora = tempo.elapsed_secs();
    let (grade, centro) = (&*grade, jogador.translation.xz());
    gente.par_iter_mut().for_each(|(entidade, mut p, mut transform)| {
        if p.sente > 0.0 {
            p.sente = (p.sente - 0.08 * dt).max(0.0);
        }
        // Quem sente a mão no bolso encurta o passo: é acompanhar ou largar.
        let cisma = if p.sente >= 0.5 { 0.55 } else { 1.0 };
        let aqui = transform.translation.xz();
        let mut novo = aqui;
        let mut olhar = None;
        let ir = |alvo: Vec2, rapidez: f32, folga: f32| {
            let falta = alvo - aqui;
            let d = falta.length();
            (d > folga.max(rapidez * dt)).then(|| aqui + falta / d * rapidez * dt)
        };
        let mut rumo_do_corpo = None;
        match p.estado {
            Estado::Andando => {
                let falta = mapa.nos[p.para as usize] + p.desvio - aqui;
                let d = falta.length();
                if d < CHEGOU {
                    let (em, veio_de) = (p.para, p.de);
                    p.de = em;
                    // Uma vez em cinquenta a pessoa muda de ideia na esquina e volta por onde veio.
                    p.para = if p.sorte.ate(50) == 0 { veio_de } else { proxima_esquina(&mapa, em, veio_de, &mut p.sorte) };
                }
                // De tempos em tempos alguém diminui e olha para trás, ou para e apalpa o bolso.
                if p.hesita_em == 0.0 {
                    p.hesita_em = agora + p.sorte.entre(15.0, 110.0);
                } else if agora >= p.hesita_em {
                    p.hesita_em = agora + p.sorte.entre(60.0, 120.0);
                    if matches!(p.tipo, Tipo::Mercador | Tipo::Senhora) && p.sorte.ate(2) == 0 {
                        p.apalpa = (agora, agora + 2.4);
                    } else {
                        p.espia_ate = agora + 1.8;
                    }
                }
                let hesita = if agora < p.apalpa.1 { 0.0 } else if agora < p.espia_ate { 0.45 } else { 1.0 };
                let quer = falta / d.max(1e-3) * p.velocidade * p.porte.sqrt() * pressa * cisma * hesita;
                if aqui.distance_squared(centro) < DESVIA_ATE * DESVIA_ATE {
                    let feitio = marcha::feitio(p.tipo);
                    let eu = Vizinho { chave: entidade.index_u32(), em: aqui, vel: p.vel, raio: RAIO, vez: marcha::vez(p.tipo) };
                    let lembra = if agora < p.lado.1 { p.lado.0 } else { 0 };
                    // Quem ficou preso tempo demais numa passagem estreita força a passagem.
                    let desvio = if agora < p.fura_ate { marcha::Desvio::default() } else { marcha::desviar(&eu, quer, grade, lembra) };
                    if desvio.escolha != 0 && lembra == 0 {
                        // Uma vez em doze, meio passo para o lado errado antes de acertar.
                        p.lado = if p.sorte.ate(12) == 0 { (-desvio.escolha, agora + 0.35) } else { (desvio.escolha, agora + 1.0) };
                    }
                    p.vel = marcha::andar(p.vel, quer, &desvio, &feitio, dt);
                    let passo = aqui + p.vel * dt;
                    novo = colisao.resolver(passo, RAIO);
                    if novo != passo {
                        p.vel = (novo - aqui) / dt;
                    }
                    p.travado = if hesita > 0.0 && p.vel.length_squared() < 0.04 { p.travado + dt } else { 0.0 };
                    if p.travado > 4.0 {
                        (p.travado, p.fura_ate) = (0.0, agora + 1.5);
                    }
                    let (rumo, _, _) = transform.rotation.to_euler(EulerRot::YXZ);
                    rumo_do_corpo = Some(marcha::virar(rumo, p.vel, &feitio, dt));
                } else {
                    p.vel = quer;
                    novo = aqui + quer * dt;
                }
            }
            Estado::Voltando => match ir(p.casa, 1.5, 0.12) {
                Some(passo) => novo = colisao.resolver(passo, RAIO),
                None => {
                    p.estado = p.base;
                    p.foco = if p.base == Estado::Posto { p.casa + p.vitrine } else { p.casa + (p.foco - p.casa).normalize_or_zero() * 0.72 };
                }
            },
            Estado::Advertindo => match ir(alvo_do_guarda, 2.9, 1.6) {
                Some(passo) => novo = colisao.resolver(passo, RAIO),
                None => olhar = Some(alvo_do_guarda - aqui),
            },
            Estado::Fugindo => novo = colisao.resolver(aqui + (aqui - p.foco).normalize_or(Vec2::X) * 4.6 * dt, RAIO),
            Estado::Cambaleando => {
                novo = colisao.resolver(aqui + p.impulso * dt, RAIO);
                p.impulso *= (-5.0 * dt).exp();
            }
            // O feirante olha para algum lugar, e vê-se para onde: vigia, arruma, conta o dinheiro.
            Estado::Posto if agora >= p.distraido && p.vitrine != Vec2::ZERO => olhar = Some(olhar_do_feirante(p.vitrine, agora, p.semente)),
            Estado::Roda | Estado::Posto | Estado::Atendendo => olhar = Some(p.foco - aqui),
        }
        let andou = novo.distance(aqui);
        p.passo += (andou / dt - p.passo) * (10.0 * dt).min(1.0);
        p.fase += andou * 4.2;
        // Quem tem corpo esculpido sobe e desce pela própria bacia, com os pés no chão.
        let pisada = if p.encorpado || p.estado == Estado::Cambaleando { 0.0 } else { p.fase.sin().abs() * 0.03 * p.passo.min(1.5) };
        transform.translation = Vec3::new(novo.x, if p.recolhido { -200.0 } else { pisada }, novo.y);
        if p.estado != Estado::Andando {
            p.vel = (novo - aqui) / dt;
        }
        let rumo = if andou > 1e-4 && p.estado != Estado::Cambaleando { Some(novo - aqui) } else { olhar };
        if let Some(rumo) = rumo_do_corpo {
            // Quem anda vira o corpo com limite: mais depressa parado do que em marcha.
            transform.rotation = Quat::from_rotation_y(rumo);
        } else if let Some(rumo) = rumo.filter(|r| r.length_squared() > 1e-8) {
            let tombo = if p.estado == Estado::Cambaleando { 0.35 * (p.impulso.length() / 3.4).min(1.0) } else { 0.0 };
            let giro = Quat::from_rotation_y(f32::atan2(-rumo.x, -rumo.y)) * Quat::from_rotation_x(-tombo);
            transform.rotation = transform.rotation.slerp(giro, (9.0 * dt).min(1.0));
        }
    });
}

fn reciclar(
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    atmosfera: Res<Atmosfera>,
    jogador: Single<&Transform, With<Jogador>>,
    mut rodas: ResMut<Rodas>,
    mut gente: Query<(&mut Pessoa, &mut Transform), Without<Jogador>>,
    mut sorte: Local<Option<Sorte>>,
) {
    let centro = jogador.translation.xz();
    for (mut p, mut transform) in &mut gente {
        if p.base != Estado::Andando || transform.translation.xz().distance_squared(centro) <= LONGE * LONGE {
            continue;
        }
        let Some(de) = mapa.no_perto(centro, PERTO, LONGE - 30.0, &mut p.sorte) else { continue };
        p.de = de;
        p.para = proxima_esquina(&mapa, de, de, &mut p.sorte);
        p.estado = Estado::Andando;
        // De madrugada sobra um quarto da gente na rua.
        p.recolhido = p.semente / TAU < atmosfera.recolhe(0.75);
        let aqui = mapa.nos[de as usize] + p.desvio;
        transform.translation = Vec3::new(aqui.x, 0.0, aqui.y);
    }
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(31));
    for roda in &mut rodas.rodas {
        if roda.centro.distance_squared(centro) <= LONGE * LONGE {
            continue;
        }
        let Some(canto) = canto_de_rua(&mapa, &colisao, centro, PERTO, sorte) else { continue };
        roda.centro = canto;
        let (giro, n) = (sorte.entre(0.0, TAU), roda.gente.len() as f32);
        for (k, &pessoa) in roda.gente.iter().enumerate() {
            let Ok((mut p, mut transform)) = gente.get_mut(pessoa) else { continue };
            let lugar = canto + Vec2::from_angle(giro + k as f32 / n * TAU) * 0.72;
            (p.estado, p.casa, p.foco) = (Estado::Roda, lugar, canto);
            p.recolhido = p.semente / TAU < atmosfera.recolhe(0.6);
            transform.translation = Vec3::new(lugar.x, 0.0, lugar.y);
        }
    }
}

/// O que o feirante de cada banca vende: rótulo, preço em copeques.
pub(crate) const MERCADORIAS: [(&str, i32); 3] = [("Comprar um pão", 2), ("Beber um copo de kvas", 1), ("Comprar um laço de crina", 6)];

pub(crate) fn contato(
    tempo: Res<Time>,
    falas: Res<Falas>,
    atmosfera: Res<Atmosfera>,
    fim: Res<Fim>,
    mut intencao: ResMut<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut vida: ResMut<Vida>,
    jogador: Single<(&mut Jogador, &Transform)>,
    mut gente: Query<(Entity, &mut Pessoa, &mut Transform), Without<Jogador>>,
    mut falar: MessageWriter<Fala>,
    mut sons: MessageWriter<Som>,
    mut impactos: MessageWriter<crate::jogo::impacto::Impacto>,
    mut empurroes: MessageWriter<Empurrao>,
    mut conversa: ResMut<Conversa>,
    mut sorte: Local<Option<Sorte>>,
    mut perdao: Local<crate::interface::entrada::Perdao>,
) {
    if fim.0.is_some() {
        return;
    }
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(5));
    let agora = tempo.elapsed_secs();
    let (mut jogador, transform) = jogador.into_inner();
    let aqui = transform.translation.xz();
    let (sen, cos) = jogador.guinada.sin_cos();
    let frente = Vec2::new(-sen, -cos);
    let rapidez = jogador.velocidade.length();

    let mut interlocutor: Option<(f32, Entity)> = None;
    let mut guarda: Option<(f32, Entity)> = None;
    let mut agredido = None;
    for (entidade, mut p, mut t) in &mut gente {
        if p.recolhido {
            continue;
        }
        let pos = t.translation.xz();
        let d2 = pos.distance_squared(aqui);
        if matches!(p.estado, Estado::Atendendo | Estado::Cambaleando | Estado::Fugindo) && agora >= p.ate {
            let era = p.estado;
            p.estado = p.depois;
            p.depois = p.repouso();
            if p.estado == Estado::Fugindo {
                (p.ate, p.foco) = (agora + 4.0, aqui);
            }
            // O operário não leva desaforo: devolve o empurrão.
            if era == Estado::Cambaleando && p.tipo == Tipo::Operario && d2 < 9.0 {
                empurroes.write(Empurrao((aqui - pos).normalize_or_zero() * 6.0));
                sons.write(Som::em("grito_h", t.translation, 1.0));
                p.reagir(Estado::Atendendo, agora + 2.5, aqui);
            }
        }
        if d2 > 900.0 {
            continue;
        }
        let d = d2.sqrt();
        if p.estado == Estado::Advertindo && d < 1.9 {
            vida.advertencias += 1;
            vida.calor = (vida.calor + 10.0).min(100.0);
            let texto = if vida.advertencias >= 3 {
                vida.advertencias = 0;
                vida.copeques -= vida.copeques.min(30);
                sons.write(Som::aqui("moedas", 0.7));
                Falas::uma(&falas.multa, sorte)
            } else {
                Falas::uma(&falas.adverte, sorte)
            };
            falar.write(p.diz(t.translation, texto));
            p.gesto = agora + 2.5;
            p.reagir(Estado::Atendendo, agora + 4.0, aqui);
            continue;
        }
        if p.tipo == Tipo::Guarda && p.base == Estado::Andando && p.estado == Estado::Andando && guarda.is_none_or(|(perto, _)| d < perto) {
            guarda = Some((d, entidade));
        }
        if d < TOQUE && p.estado != Estado::Cambaleando {
            let fora = (pos - aqui).normalize_or(frente);
            t.translation += Vec3::new(fora.x, 0.0, fora.y) * (TOQUE - d);
            if agora >= p.calado && rapidez > ENCONTRAO && fora.dot(jogador.velocidade) > 0.0 {
                p.calado = agora + 2.0;
                p.derrubar(jogador.velocidade.normalize_or_zero() * 3.4, agora, 0.8, aqui);
                jogador.velocidade *= 0.35;
                // O encontrão também se sente do lado de cá.
                let lado = fora.perp_dot(frente).signum();
                impactos.write(crate::jogo::impacto::Impacto::novo(crate::jogo::impacto::Contato::Pancada, Vec3::new(lado, 0.0, -1.0), 0.75));
                sons.write(Som::aqui("pano", 0.6));
                sons.write(Som::em(p.tipo.grito(), t.translation + Vec3::Y * 1.5, 1.0));
                falar.write(p.diz(t.translation, Falas::uma(&falas.empurrao[&p.tipo], sorte)));
                match p.tipo {
                    Tipo::Mulher | Tipo::Menino => p.depois = Estado::Fugindo,
                    Tipo::Velho => vida.pesar(-3.0),
                    Tipo::Mercador | Tipo::Senhora => vida.calor = (vida.calor + 8.0).min(100.0),
                    Tipo::Guarda => {
                        vida.advertencias += 1;
                        vida.calor = (vida.calor + 15.0).min(100.0);
                    }
                    _ => {}
                }
                agredido = Some(entidade);
            } else if agora >= p.calado && rapidez > 0.7 {
                p.calado = agora + 3.0;
                // Esbarrão: o ombro cede um pouco para o lado de quem passou.
                impactos.write(crate::jogo::impacto::Impacto::novo(crate::jogo::impacto::Contato::Mao, Vec3::new(fora.perp_dot(frente).signum(), 0.0, -0.3), 0.4));
                sons.write(Som::aqui("pano", 0.3));
                p.desvio = (p.desvio + fora.perp() * 0.6).clamp_length_max(2.2);
                if sorte.ate(100) < 55 {
                    falar.write(p.diz(t.translation, Falas::uma(&falas.esbarrao[&p.tipo], sorte)));
                }
            }
        }
        let centro = (pos - aqui).normalize_or_zero().dot(frente);
        let de_frente = centro > 0.55;
        // Quem está no centro do olhar ganha; a distância só desempata.
        let longe_do_centro = (1.0 - centro) + 0.04 * d;
        let disponivel = matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Posto | Estado::Voltando | Estado::Atendendo);
        if d < 2.7 && de_frente && disponivel && interlocutor.is_none_or(|(melhor, _)| longe_do_centro < melhor) {
            interlocutor = Some((longe_do_centro, entidade));
        }
    }

    // Um guarda por perto vê a agressão e vem tirar satisfação.
    if let (Some(vitima), Some((d, entidade))) = (agredido, guarda) {
        if d < 32.0 && vitima != entidade {
            if let Ok((_, mut p, _)) = gente.get_mut(entidade) {
                p.estado = Estado::Advertindo;
            }
        }
    }

    // Quem estava de frente há um instante ainda ouve o chamado.
    let Some(entidade) = perdao.alvo(agora, interlocutor.map(|(_, entidade)| entidade)) else { return };
    let Ok((_, mut p, t)) = gente.get_mut(entidade) else { return };
    if dicas.e.is_some() || conversa.aberta() {
        return;
    }
    dicas.e = Some(format!("Falar com {}", p.tipo.com_artigo()));
    if !intencao.interagir {
        return;
    }
    intencao.interagir = false;
    // Quem é abordado diz alguma coisa antes de ouvir: o que tem na cabeça, o tempo que faz.
    let chance = sorte.ate(100);
    let texto = match p.tipo {
        Tipo::Guarda if vida.calor > 30.0 => Falas::uma(&falas.desconfia, sorte),
        _ if vida.consciencia < 40.0 && chance < 50 => Falas::uma(&falas.doente, sorte),
        _ if atmosfera.noite > 0.6 && chance < 40 => Falas::uma(&falas.noite, sorte),
        // O tempo é assunto de todo mundo.
        _ if chance >= 60 => match atmosfera.tempo {
            Tempo::Garoa | Tempo::Chuva | Tempo::Tempestade => Falas::uma(&falas.chuva, sorte),
            Tempo::Abafado => Falas::uma(&falas.calor, sorte),
            Tempo::Neblina => Falas::uma(&falas.bruma, sorte),
            Tempo::Ventania => Falas::uma(&falas.ventania, sorte),
            Tempo::Limpo | Tempo::Nublado => Falas::uma(&falas.cumprimento[&p.tipo], sorte),
        },
        tipo => Falas::uma(&falas.cumprimento[&tipo], sorte),
    };
    falar.write(p.diz(t.translation, texto));
    p.gesto = agora + 2.8;
    p.reagir(Estado::Atendendo, agora + 4.5, aqui);
    conversa.abrir(entidade);
}

/// Quem está na rua vê e ouve: o delito vira atenção da polícia, o estrondo vira susto.
fn alarmar(
    tempo: Res<Time>,
    mut vida: ResMut<Vida>,
    mut flagrantes: MessageReader<Flagrante>,
    mut sustos: MessageReader<Susto>,
    mut alas: MessageReader<AbrirAlas>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
) {
    let agora = tempo.elapsed_secs();
    for flagrante in flagrantes.read() {
        let mut testemunhas = 0;
        let mut guarda: Option<(f32, Entity)> = None;
        for (entidade, p, t) in &gente {
            if p.recolhido {
                continue;
            }
            let d = t.translation.xz().distance(flagrante.em);
            if d < 18.0 {
                testemunhas += 1;
            }
            let de_ronda = p.tipo == Tipo::Guarda && p.base == Estado::Andando && matches!(p.estado, Estado::Andando | Estado::Atendendo);
            if de_ronda && d < 45.0 && guarda.is_none_or(|(perto, _)| d < perto) {
                guarda = Some((d, entidade));
            }
        }
        vida.calor = (vida.calor + flagrante.gravidade * testemunhas_pesam(testemunhas)).min(100.0);
        // Coisa séria com gente olhando: o guarda mais perto vem tirar satisfação.
        if let Some((_, mut p, _)) = guarda.filter(|_| testemunhas > 0 && flagrante.gravidade >= 8.0).and_then(|(_, e)| gente.get_mut(e).ok()) {
            p.estado = Estado::Advertindo;
        }
    }
    // Coche na rua: quem está nos seis metros à frente do cavalo corre para a beira.
    for coche in alas.read() {
        for (_, mut p, t) in &mut gente {
            if p.recolhido || !matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Voltando | Estado::Atendendo) {
                continue;
            }
            let relativo = t.translation.xz() - coche.de;
            let (adiante, ao_lado) = (relativo.dot(coche.rumo), relativo.perp_dot(coche.rumo));
            if (-0.5..6.5).contains(&adiante) && ao_lado.abs() < 1.5 {
                // Foge do eixo do caminho, para o lado em que já está.
                let eixo = coche.de + coche.rumo * adiante - coche.rumo.perp() * if ao_lado >= 0.0 { 0.2 } else { -0.2 };
                p.reagir(Estado::Fugindo, agora + 0.7, eixo);
            }
        }
    }
    for susto in sustos.read() {
        for (_, mut p, t) in &mut gente {
            // O feirante não larga a banca, mas olha: são três segundos sem ninguém vigiando.
            if p.estado == Estado::Posto && !p.recolhido && t.translation.distance_squared(susto.em) <= susto.raio * susto.raio {
                (p.distraido, p.foco) = (agora + 3.0, susto.em.xz());
            }
            if p.recolhido || !matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Voltando) || t.translation.distance_squared(susto.em) > susto.raio * susto.raio {
                continue;
            }
            let frageis = matches!(p.tipo, Tipo::Mulher | Tipo::Senhora | Tipo::Menino | Tipo::Velho);
            if susto.raio >= 10.0 && frageis {
                p.reagir(Estado::Fugindo, agora + 3.5, susto.em.xz());
            } else {
                p.reagir(Estado::Atendendo, agora + 1.8, susto.em.xz());
            }
        }
    }
}

/// Sem ninguém olhando, nada chega à polícia; com a rua cheia, chega dobrado.
fn testemunhas_pesam(testemunhas: usize) -> f32 {
    (0.3 * testemunhas as f32).min(1.5)
}

/// As rodas conversam, os feirantes apregoam e quem passa resmunga: é o som da rua.
fn prosear(
    tempo: Res<Time>,
    falas: Res<Falas>,
    jogador: Single<&Transform, With<Jogador>>,
    mut rodas: ResMut<Rodas>,
    mut gente: Query<(&mut Pessoa, &Transform), Without<Jogador>>,
    mut falar: MessageWriter<Fala>,
    mut sorte: Local<Option<Sorte>>,
) {
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(63));
    let agora = tempo.elapsed_secs();
    let aqui = jogador.translation.xz();
    let Rodas { rodas, feirantes, pregao, murmurio } = &mut *rodas;
    for roda in rodas.iter_mut() {
        if agora < roda.proxima || roda.centro.distance_squared(aqui) > 26.0 * 26.0 {
            continue;
        }
        let conversa = &falas.conversas[roda.conversa % falas.conversas.len()];
        let vez = roda.gente[roda.linha % roda.gente.len()];
        let Ok((mut p, t)) = gente.get_mut(vez) else { continue };
        if p.estado != Estado::Roda || p.recolhido {
            roda.proxima = agora + 2.0;
            continue;
        }
        let texto = &conversa[roda.linha];
        falar.write(Fala { quem: p.tipo.nome(), texto: texto.clone(), em: t.translation + Vec3::Y * 1.6, voz: p.voz, direta: false });
        p.gesto = agora + 2.6;
        roda.linha += 1;
        roda.proxima = agora + 2.2 + texto.chars().count() as f32 * 0.045;
        if roda.linha >= conversa.len() {
            (roda.conversa, roda.linha) = (sorte.ate(falas.conversas.len()), 0);
            roda.proxima += sorte.entre(3.0, 8.0);
        }
    }

    if agora >= *pregao && !feirantes.is_empty() {
        *pregao = agora + sorte.entre(3.5, 7.0);
        let feirante = feirantes[sorte.ate(feirantes.len())];
        if let Ok((mut p, t)) = gente.get_mut(feirante) {
            if p.estado == Estado::Posto && t.translation.xz().distance_squared(aqui) < 34.0 * 34.0 {
                let texto = Falas::uma(&falas.pregoes, sorte).to_string();
                falar.write(Fala { quem: "Feirante", texto, em: t.translation + Vec3::Y * 1.6, voz: p.voz, direta: false });
                p.gesto = agora + 2.0;
            }
        }
    }

    // Vozes soltas de quem passa perto, sem legenda: só o ruído de gente.
    if agora >= *murmurio {
        *murmurio = agora + sorte.entre(1.4, 3.6);
        let mut vistos = 0;
        let mut escolhido = None;
        for (p, t) in &gente {
            if !p.recolhido && p.estado == Estado::Andando && t.translation.xz().distance_squared(aqui) < 16.0 * 16.0 {
                vistos += 1;
                if sorte.ate(vistos) == 0 {
                    escolhido = Some((p.voz, t.translation));
                }
            }
        }
        if let Some((voz, em)) = escolhido {
            falar.write(Fala { quem: "", texto: String::new(), em: em + Vec3::Y * 1.6, voz, direta: false });
        }
    }
}

fn animar(
    tempo: Res<Time>,
    jogador: Single<&Transform, With<Jogador>>,
    gente: Query<(&Pessoa, &Transform), Without<Jogador>>,
    mut membros: Query<&mut Transform, (With<Membro>, Without<Pessoa>, Without<Jogador>)>,
) {
    let agora = tempo.elapsed_secs();
    let aqui = jogador.translation;
    for (p, t) in &gente {
        let ate_mim = aqui - t.translation;
        if p.encorpado || ate_mim.length_squared() > DETALHE * DETALHE {
            continue;
        }
        let correndo = p.estado == Estado::Fugindo;
        let forca = (p.passo / 1.5).min(if correndo { 1.9 } else { 1.3 });
        // Ângulos em torno do ombro e do quadril: positivo leva a mão ou o pé para a frente.
        // O joelho dobra quando a perna vem de trás para a frente; a que apoia fica esticada.
        let fases = [p.fase, p.fase + std::f32::consts::PI];
        let coxas = fases.map(|f| 0.50 * forca * f.sin());
        let joelhos = fases.map(|f| forca * (0.08 + 0.80 * f.cos().max(0.0)));
        let mut bracos = [-coxas[0] * 0.8, -coxas[1] * 0.8];
        let mut cotovelos = bracos.map(|b| 0.16 + 0.30 * forca.min(1.0) + 0.5 * b.max(0.0));
        let mut abertura = 0.05;
        // O tronco gira contra as pernas, sobe e desce a cada passo e se inclina na corrida.
        let mut torcao = -0.07 * forca * p.fase.sin();
        let mut inclina = if correndo { -0.16 } else { -0.02 * forca };
        let mut aceno = 0.0;
        match p.estado {
            Estado::Cambaleando => {
                bracos = [1.2 + (agora * 17.0).sin() * 0.5, 0.9 + (agora * 13.0).cos() * 0.5];
                cotovelos = [0.5, 0.7];
                abertura = 0.9;
                inclina = 0.18;
            }
            Estado::Roda | Estado::Posto | Estado::Atendendo | Estado::Advertindo => {
                // Parado, o peso passa devagar de uma perna para a outra.
                let calmo = (agora * 0.9 + p.semente).sin();
                bracos = [calmo * 0.05, -calmo * 0.05];
                cotovelos = [0.22, 0.22];
                torcao = calmo * 0.05;
                if agora < p.gesto {
                    // Quem fala gesticula com a mão direita e acompanha com a cabeça.
                    bracos[1] = 0.55 + (agora * 5.5 + p.semente).sin() * 0.25;
                    cotovelos[1] = 1.35 + (agora * 7.0 + p.semente).cos() * 0.3;
                    cotovelos[0] = 0.5;
                    abertura = 0.14;
                    aceno = (agora * 6.0 + p.semente).sin() * 0.07;
                }
            }
            _ => {}
        }
        // A cabeça acompanha quem passa perto; fora isso, passeia o olhar pela rua.
        let rumo_local = t.rotation.inverse() * ate_mim;
        let olhar = mirada(rumo_local, agora, p.semente);

        if let Ok(mut tronco) = membros.get_mut(p.membros[8]) {
            tronco.rotation = Quat::from_rotation_y(torcao) * Quat::from_rotation_x(inclina);
            tronco.translation.y = 0.016 * forca * (p.fase * 2.0).cos();
        }
        if let Ok(mut cabeca) = membros.get_mut(p.membros[9]) {
            cabeca.rotation = Quat::from_rotation_y(olhar - torcao) * Quat::from_rotation_x(aceno - inclina * 0.6);
        }
        for (i, lado) in [-1.0_f32, 1.0].into_iter().enumerate() {
            if let Ok(mut braco) = membros.get_mut(p.membros[i]) {
                braco.rotation = Quat::from_rotation_z(lado * abertura) * Quat::from_rotation_x(bracos[i]);
            }
            if let Ok(mut antebraco) = membros.get_mut(p.membros[4 + i]) {
                antebraco.rotation = Quat::from_rotation_x(cotovelos[i]);
            }
            if let Ok(mut coxa) = membros.get_mut(p.membros[2 + i]) {
                coxa.rotation = Quat::from_rotation_x(coxas[i]);
            }
            if let Ok(mut canela) = membros.get_mut(p.membros[6 + i]) {
                canela.rotation = Quat::from_rotation_x(-joelhos[i]);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pedestre_so_volta_atras_em_beco_sem_saida() {
        let mapa = Mapa::carregar().unwrap();
        let mut sorte = Sorte::nova(3);
        for no in 0..mapa.nos.len() as u32 {
            for &veio_de in mapa.vizinhos(no) {
                let proxima = proxima_esquina(&mapa, no, veio_de, &mut sorte);
                assert!(mapa.vizinhos(no).contains(&proxima));
                assert!(proxima != veio_de || mapa.vizinhos(no).len() == 1);
            }
        }
    }

    #[test]
    fn roda_de_conversa_fica_num_canto_livre() {
        let mapa = Mapa::carregar().unwrap();
        let colisao = Colisao::nova(&mapa);
        let centro = mapa.lugar("siennaia").unwrap().vista;
        let mut sorte = Sorte::nova(9);
        let mut achados = 0;
        for _ in 0..200 {
            if let Some(canto) = canto_de_rua(&mapa, &colisao, centro, PERTO, &mut sorte) {
                let d = canto.distance(centro);
                assert!((PERTO - 3.0..LONGE + 64.0).contains(&d), "roda a {d} m");
                assert!(colisao.livre(canto, 0.3), "roda dentro de parede");
                achados += 1;
            }
        }
        assert!(achados > 150);
    }
}
