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
    povo::almas::{self, Cidade, Paradeiro},
    povo::lacos::{self, Guia, Laco, Par},
    povo::memoria::{Atitude, Boatos, Contos, Feito, Lembranca, Memoria},
    povo::olhar::Fita,
    povo::rumos::Rumos,
    povo::sentidos::{self, Conduta, Ocasiao, Pes, Reacao, Reacoes},
    medicao::{Trecho, cronometrar},
    povo::rosto::Cara,
    interface::entrada::Intencao,
    povo::falas::Falas,
    povo::gente::{COTOVELO, Elenco, Figurino, JOELHO, OMBRO, PESCOCO, QUADRIL, Tipo},
    jogo::jogador::Jogador,
    atmosfera::clima::Tempo,
    atmosfera::luz::{Atmosfera, Relogio},
    jogo::furto::olhar_do_feirante,
    mundo::mapa::{ALTO, Colisao, Mapa, Sorte},
    mundo::marcos::Postos,
    jogo::conversa::Conversa,
    jogo::vida::{Dicas, Fala, Fase, Fim, Flagrante, Som, Susto, Vida, Voz},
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
    /// Vai para cima do jogador, de punho fechado (`briga.rs`).
    Brigando,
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
    /// O quanto desconfia do jogador, de 0 a 1 (`sentidos.rs`), e até quando não se alarma de novo.
    pub suspeita: f32,
    pub(crate) certo_ate: f32,
    /// O que vai fazer daqui a um instante: ninguém reage no mesmo quadro em que vê.
    pub(crate) pendente: Option<Pendente>,
    /// É um corpo do rodízio da rua: pode vestir uma alma ou andar ao acaso. Quem está em roda
    /// fixa ou atrás de banca não é.
    pub(crate) solto: bool,
    /// A alma que este corpo veste (`almas.rs`). Sem ela, é um passante qualquer.
    pub alma: Option<u32>,
    /// Aonde vai (um destino de `Rumos`), se já chegou, e se ao chegar entra pela porta.
    pub(crate) destino: Option<u16>,
    pub(crate) chegou: bool,
    pub(crate) entra: bool,
    /// Quando saiu de cena pela última vez.
    pub(crate) solto_em: f32,
    /// Encara o jogador desde quando e até quando, sem que isso queira dizer nada (`paranoia.rs`).
    pub fita: (f32, f32),
    /// Quando aponta o jogador com o queixo.
    pub queixo: f32,
    /// O que viveu com o jogador e o que ouviu contar dele (`memoria.rs`), e como o trata por isso.
    pub memoria: Memoria,
    pub atitude: Atitude,
    /// Há quantos segundos o jogador o encara de perto. Negativo: já se incomodou, descansa.
    pub(crate) encarado: f32,
    /// A altura do chão onde pisa (a calçada é um degrau), e onde isso foi medido.
    pub(crate) piso: (Vec2, f32),
    /// Anda acompanhando alguém (`lacos.rs`).
    pub par: Option<Par>,
    /// Um gesto pedido de fora (cumprimento, cena de rua): qual de `GESTOS` e desde quando.
    pub ato: Option<(u8, f32)>,
    /// Quando cumprimentou alguém pela última vez.
    pub(crate) saudou: f32,
    /// Faz parte de uma cena de rua (`cenas.rs`): qual.
    pub em_cena: Option<u32>,
    /// O vento que a roupa sente, atrasado como o pano, e o número que o shader lê (`pele.rs`).
    pub(crate) pano: Vec2,
    /// Até quando fica no chão sem se levantar (infinito: não levanta), e o quanto já desceu (0 a 1).
    pub(crate) tombado: f32,
    pub(crate) chao: f32,
    pub(crate) marca: u32,
}

/// Uma reação a caminho: entre entender e agir passa um tempo, diferente para cada um.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pendente {
    quando: f32,
    estado: Option<(Estado, f32)>,
    foco: Vec2,
    fala: Option<&'static str>,
    /// Grito que chama o guarda.
    alarde: bool,
    /// Reação forte: os outros reagem a ela, com esta força e este número de saltos.
    eco: Option<(f32, u8)>,
}

/// Uma reação que os outros viram: quem não viu o crime vê a fuga.
#[derive(Clone, Copy)]
struct Eco {
    em: Vec2,
    forca: f32,
    saltos: u8,
}

/// O que as testemunhas ainda vão contar ao guarda. O jogador tem uns segundos para sumir.
#[derive(Resource, Default)]
struct Denuncias {
    pendentes: Vec<(f32, Vec2, f32, usize)>,
    ecos: Vec<Eco>,
}

/// Segundos entre o ato e a queixa chegar a quem importa.
const DENUNCIA: f32 = 4.0;
/// Até onde alguém acompanha o que o jogador faz.
const VIGIA_ATE: f32 = 30.0;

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
    /// Alguém que anda, recém-chegado à rua. `encorpado`: tem corpo esculpido para mostrar de perto.
    pub(crate) fn nova(tipo: Tipo, mut sorte: Sorte, encorpado: bool) -> Self {
        Pessoa {
            tipo,
            encorpado,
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
            suspeita: 0.0,
            certo_ate: 0.0,
            pendente: None,
            fita: (0.0, 0.0),
            queixo: -9.0,
            solto: false,
            alma: None,
            destino: None,
            chegou: false,
            entra: false,
            solto_em: -9.0,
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
            memoria: Memoria::default(),
            atitude: Atitude::Neutra,
            encarado: 0.0,
            piso: (Vec2::splat(f32::MAX), 0.0),
            par: None,
            ato: None,
            saudou: -60.0,
            em_cena: None,
            pano: Vec2::ZERO,
            tombado: 0.0,
            chao: 0.0,
            marca: 0,
        }
    }

    /// Sai de cena: o corpo fica à disposição de outra alma, ou de um passante.
    fn sair(&mut self, agora: f32) {
        (self.alma, self.destino, self.chegou, self.entra, self.par) = (None, None, false, false, None);
        (self.recolhido, self.solto_em) = (true, agora);
        (self.estado, self.base, self.pendente, self.suspeita) = (Estado::Andando, Estado::Andando, None, 0.0);
    }

    /// Não tem reação a caminho.
    pub(crate) fn pendente_nenhum(&self) -> bool {
        self.pendente.is_none()
    }

    /// Para os testes de outros módulos: um operário qualquer, e o mesmo posto numa roda.
    #[cfg(test)]
    pub(crate) fn de_teste(semente: u64) -> Self {
        Self::nova(Tipo::Operario, Sorte::nova(semente + 1), false)
    }

    #[cfg(test)]
    pub(crate) fn em_roda(&mut self) {
        (self.estado, self.base) = (Estado::Roda, Estado::Roda);
    }

    /// O quanto prende os olhos no jogador agora. Quem notou segue com os olhos; quem desconfia
    /// encara. O olhar que só existe na cabeça dele entra pela mesma porta.
    pub fn fitando(&self, agora: f32) -> Fita {
        if self.suspeita >= 0.5 || (agora >= self.fita.0 && agora < self.fita.1) {
            Fita::Encara
        } else if self.suspeita >= 0.2 || matches!(self.atitude, Atitude::Desconfiada | Atitude::Hostil) {
            // Quem tem motivo para desconfiar não tira os olhos dele.
            Fita::Olhos
        } else {
            Fita::Nada
        }
    }

    pub(crate) fn repouso(&self) -> Estado {
        if self.base == Estado::Andando { Estado::Andando } else { Estado::Voltando }
    }

    pub fn postura(&self) -> Postura {
        let parado = matches!(self.estado, Estado::Roda | Estado::Posto | Estado::Atendendo | Estado::Advertindo | Estado::Brigando);
        let cara = match self.estado {
            Estado::Fugindo => Cara { medo: 1.0, ..default() },
            Estado::Brigando => Cara { raiva: 1.0, ..default() },
            Estado::Cambaleando => Cara { medo: 0.6, raiva: 0.3, ..default() },
            Estado::Advertindo => Cara { raiva: 0.8, ..default() },
            // Quem vende sorri a quem compra.
            Estado::Atendendo if self.base == Estado::Posto && self.suspeita < 0.5 => Cara { alegria: 0.45, ..default() },
            // Quem desconfia fecha a cara.
            _ if self.suspeita >= 0.5 => Cara { desprezo: 0.5, raiva: 0.25 * self.suspeita, ..default() },
            // E a cara de cada um diz o que ele pensa do jogador.
            _ => match self.atitude {
                Atitude::Hostil => Cara { desprezo: 0.55, raiva: 0.3, ..default() },
                Atitude::ComMedo => Cara { medo: 0.45, ..default() },
                Atitude::Desconfiada => Cara { desprezo: 0.3, ..default() },
                Atitude::Amiga if self.estado == Estado::Atendendo => Cara { alegria: 0.5, ..default() },
                _ => Cara::default(),
            },
        };
        let comigo = matches!(self.estado, Estado::Atendendo | Estado::Advertindo | Estado::Brigando);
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
    /// Quando alguém ali contou um boato pela última vez.
    contou: f32,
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
        .init_resource::<Denuncias>()
        .add_systems(PreStartup, sentidos::carregar)
        .add_systems(PostStartup, fundar.before(povoar))
        .add_systems(Update, (enxergar, mover, habitar, vigiar, alarmar, contato, prosear, animar).chain().in_set(Fase::Gente));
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
    let nova = |tipo: Tipo, sorte: Sorte| Pessoa::nova(tipo, sorte, corpos.previsto(tipo));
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
            rodas.rodas.push(Roda { centro: canto, gente, conversa: sorteio.ate(1000), linha: 0, proxima: sorteio.entre(0.0, 6.0), contou: -40.0 });
            i += em_roda;
            continue;
        }
        let figurino = &figurinos[sorteio.ate(figurinos.len())];
        let mut p = nova(figurino.tipo, Sorte::nova(i as u64 + 100));
        i += 1;
        p.solto = true;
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
fn enxergar(
    mut grade: ResMut<GradeDeGente>,
    jogador: Single<(&Transform, &Jogador)>,
    gente: Query<(Entity, &Pessoa, &Transform), Without<Jogador>>,
    rodas: Res<Rodas>,
    mut guias: Local<std::collections::HashSet<u32>>,
) {
    let _t = cronometrar(Trecho::Ver);
    grade.limpar();
    let (eu, jogador) = *jogador;
    let centro = eu.translation.xz();
    // O jogador é um estudante como outro qualquer: cedem a ele ou não conforme quem são.
    grade.por(Vizinho { chave: u32::MAX, em: centro, vel: jogador.velocidade, raio: RAIO, vez: marcha::vez(Tipo::Estudante), grupo: 0 });
    let longe = (DESVIA_ATE + marcha::VISTA).powi(2);
    // Quem guia alguém: o grupo tem o número de quem vai à frente.
    guias.clear();
    guias.extend(gente.iter().filter_map(|(_, p, _)| p.par.filter(|_| !p.recolhido).map(|par| par.lider.index_u32())));
    let vizinho = |entidade: Entity, p: &Pessoa, em: Vec2| {
        let parado = matches!(p.estado, Estado::Roda | Estado::Posto | Estado::Atendendo);
        let grupo = match p.par {
            Some(par) => par.lider.index_u32() + 1,
            None if guias.contains(&entidade.index_u32()) => entidade.index_u32() + 1,
            None => 0,
        };
        Vizinho { chave: entidade.index_u32(), em, vel: if parado { Vec2::ZERO } else { p.vel }, raio: RAIO, vez: if parado { marcha::FIXO } else { marcha::vez(p.tipo) }, grupo }
    };
    for (entidade, p, transform) in &gente {
        let em = transform.translation.xz();
        if p.recolhido || em.distance_squared(centro) > longe {
            continue;
        }
        let eu = vizinho(entidade, p, em);
        grade.por(eu);
        // Quem anda colado a alguém fecha o vão: ninguém passa pelo meio de um casal.
        if let Some((_, guia, onde)) = p.par.filter(|par| par.laco.colados() && p.estado == Estado::Andando).and_then(|par| gente.get(par.lider).ok()) {
            let guia = vizinho(Entity::PLACEHOLDER, guia, onde.translation.xz());
            if guia.em.distance_squared(em) < 1.2 * 1.2 {
                grade.por(lacos::meio(&Vizinho { grupo: eu.grupo, ..guia }, &eu));
            }
        }
    }
    // Ninguém corta uma conversa pelo meio.
    for (k, roda) in rodas.rodas.iter().enumerate().filter(|(_, r)| r.gente.len() > 1 && r.centro.distance_squared(centro) < longe) {
        grade.por(Vizinho { chave: u32::MAX - 1 - k as u32, em: roda.centro, vel: Vec2::ZERO, raio: 0.55, vez: marcha::FIXO, grupo: 0 });
    }
}

fn mover(
    tempo: Res<Time>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    atmosfera: Res<Atmosfera>,
    busca: Res<crate::jogo::furto::Busca>,
    grade: Res<GradeDeGente>,
    rumos: Option<Res<Rumos>>,
    jogador: Single<&Transform, With<Jogador>>,
    mut gente: Query<(Entity, &mut Pessoa, &mut Transform), Without<Jogador>>,
    mut guias: Local<bevy::platform::collections::HashMap<Entity, Option<Guia>>>,
) {
    let _t = cronometrar(Trecho::Mover);
    let rumos = rumos.as_deref();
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
    // Quem guia alguém: onde está e para onde vai, para quem o acompanha.
    guias.clear();
    for (_, p, _) in &gente {
        if let Some(par) = p.par.filter(|_| !p.recolhido) {
            guias.entry(par.lider).or_insert(None);
        }
    }
    for (lider, guia) in guias.iter_mut() {
        let Ok((_, p, transform)) = gente.get(*lider) else { continue };
        let em = transform.translation.xz();
        let frente = p.vel.try_normalize().filter(|_| p.vel.length_squared() > 0.09).unwrap_or((mapa.nos[p.para as usize] + p.desvio - em).normalize_or(Vec2::X));
        *guia = Some(Guia { em, vel: p.vel, frente, de: p.de, para: p.para, destino: p.destino, anda: p.estado == Estado::Andando && !p.recolhido, semente: p.semente });
    }
    let guias = &*guias;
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
                // Quem acompanha alguém vai aonde ele for; se ele parou, fugiu ou sumiu, segue só.
                let guia = p.par.and_then(|par| {
                    let guia = guias.get(&par.lider).copied().flatten().filter(|g| g.semente == par.semente && g.anda && g.em.distance_squared(aqui) < 15.0 * 15.0 && (p.alma.is_none() || p.destino == g.destino));
                    guia.map(|g| (par, g))
                });
                match guia {
                    Some((_, g)) => {
                        (p.de, p.para) = (g.de, g.para);
                        if p.alma.is_none() {
                            p.destino = g.destino;
                        }
                    }
                    None => p.par = None,
                }
                let falta = mapa.nos[p.para as usize] + p.desvio - aqui;
                let d = falta.length();
                if d < CHEGOU && guia.is_none() {
                    let (em, veio_de) = (p.para, p.de);
                    p.de = em;
                    match p.destino.zip(rumos).map(|(destino, rumos)| rumos.rumo(destino)).filter(|rumo| rumo.falta(em).is_some()) {
                        // Quem vai a algum lugar lê a saída na árvore do destino.
                        Some(rumo) => {
                            let adiante = rumo.proximo_variado(&mapa, em, veio_de, &mut p.sorte);
                            if adiante == em {
                                // Chegou: encosta junto à parede. Ali fica, ou por ali entra.
                                p.chegou = true;
                                (p.estado, p.base) = (Estado::Voltando, Estado::Roda);
                                (p.casa, p.foco) = (canto_do(&mapa, &colisao, em, p.semente), mapa.nos[em as usize]);
                            } else {
                                p.para = adiante;
                            }
                        }
                        // Uma vez em cinquenta a pessoa muda de ideia na esquina e volta por onde veio.
                        None => p.para = if p.sorte.ate(50) == 0 { veio_de } else { proxima_esquina(&mapa, em, veio_de, &mut p.sorte) },
                    }
                }
                // De tempos em tempos alguém diminui e olha para trás, ou para e apalpa o bolso.
                if p.hesita_em == 0.0 {
                    p.hesita_em = agora + p.sorte.entre(15.0, 110.0);
                } else if agora >= p.hesita_em && guia.is_none() {
                    p.hesita_em = agora + p.sorte.entre(60.0, 120.0);
                    if matches!(p.tipo, Tipo::Mercador | Tipo::Senhora) && p.sorte.ate(2) == 0 {
                        p.apalpa = (agora, agora + 2.4);
                    } else {
                        p.espia_ate = agora + 1.8;
                    }
                }
                let hesita = if agora < p.apalpa.1 { 0.0 } else if agora < p.espia_ate { 0.45 } else { 1.0 };
                let mut quer = match guia {
                    Some((par, g)) => lacos::seguir(aqui, lacos::posto(par.laco, par.lugar, g.em, g.frente, |ponto| colisao.livre(ponto, RAIO)), g.vel, p.velocidade * pressa) * cisma,
                    None => falta / d.max(1e-3) * p.velocidade * p.porte.sqrt() * pressa * cisma * hesita,
                };
                // Quem tem medo dele passa longe e aperta o passo: muda de calçada.
                if p.atitude == Atitude::ComMedo {
                    let dele = aqui - centro;
                    let perto = 1.0 - dele.length() / 8.0;
                    if perto > 0.0 {
                        quer = quer * (1.0 + 0.35 * perto) + dele.normalize_or_zero() * 1.5 * perto;
                    }
                }
                if aqui.distance_squared(centro) < DESVIA_ATE * DESVIA_ATE {
                    let feitio = marcha::feitio(p.tipo);
                    let grupo = p.par.map_or(if guias.contains_key(&entidade) { entidade.index_u32() + 1 } else { 0 }, |par| par.lider.index_u32() + 1);
                    let eu = Vizinho { chave: entidade.index_u32(), em: aqui, vel: p.vel, raio: RAIO, vez: marcha::vez(p.tipo), grupo };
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
            // Quem briga chega a um braço e fica de frente.
            Estado::Brigando => match ir(alvo_do_guarda, 2.5, 0.84) {
                Some(passo) => novo = colisao.resolver(passo, RAIO),
                None => olhar = Some(alvo_do_guarda - aqui),
            },
            Estado::Cambaleando => {
                novo = colisao.resolver(aqui + p.impulso * dt, RAIO);
                p.impulso *= (-5.0 * dt).exp();
            }
            // O feirante olha para algum lugar, e vê-se para onde: vigia, arruma, conta o dinheiro.
            Estado::Posto if agora >= p.distraido && p.vitrine != Vec2::ZERO => olhar = Some(olhar_do_feirante(p.vitrine, agora, p.semente)),
            Estado::Roda | Estado::Posto | Estado::Atendendo => olhar = Some(p.foco - aqui),
        }
        // No chão: desce em três décimos, levanta em um segundo e pouco.
        let no_chao = p.estado == Estado::Cambaleando && p.tombado > agora;
        p.chao = (p.chao + if no_chao { dt / 0.32 } else { -dt / 1.2 }).clamp(0.0, 1.0);
        let andou = novo.distance(aqui);
        p.passo += (andou / dt - p.passo) * (10.0 * dt).min(1.0);
        p.fase += andou * 4.2;
        // Quem tem corpo esculpido sobe e desce pela própria bacia, com os pés no chão.
        let pisada = if p.encorpado || p.estado == Estado::Cambaleando { 0.0 } else { p.fase.sin().abs() * 0.03 * p.passo.min(1.5) };
        // A calçada é um degrau de quinze centímetros: quem pisa nela sobe. Mede-se de perto e a cada passo.
        let piso = if novo.distance_squared(centro) < DETALHE * DETALHE {
            if novo.distance_squared(p.piso.0) > 0.09 {
                p.piso = (novo, if mapa.sobre(ALTO, novo) { 0.15 } else { 0.0 });
            }
            p.piso.1
        } else {
            0.0
        };
        let antes = transform.translation.y;
        let altura = if p.recolhido {
            -200.0
        } else if antes < -100.0 {
            pisada + piso
        } else {
            pisada + piso + (antes - pisada - piso) * (-14.0 * dt).exp()
        };
        transform.translation = Vec3::new(novo.x, altura, novo.y);
        if p.estado != Estado::Andando {
            p.vel = (novo - aqui) / dt;
        }
        let rumo = if andou > 1e-4 && p.estado != Estado::Cambaleando { Some(novo - aqui) } else { olhar };
        if let Some(rumo) = rumo_do_corpo {
            // Quem anda vira o corpo com limite: mais depressa parado do que em marcha.
            transform.rotation = Quat::from_rotation_y(rumo);
        } else if let Some(rumo) = rumo.filter(|r| r.length_squared() > 1e-8) {
            // Quem foi ao chão deita de costas, para longe de quem bateu.
            let tombo = if p.estado == Estado::Cambaleando { 0.35 * (p.impulso.length() / 3.4).min(1.0) } else { 0.0 } + 1.32 * p.chao;
            let giro = Quat::from_rotation_y(f32::atan2(-rumo.x, -rumo.y)) * Quat::from_rotation_x(-tombo);
            transform.rotation = transform.rotation.slerp(giro, (9.0 * dt).min(1.0));
        }
    });
}

/// As almas da cidade e o corpo que cada uma veste agora, se veste algum.
#[derive(Resource)]
pub struct Moradores {
    pub cidade: Cidade,
    pub corpo: Vec<Option<Entity>>,
    /// O que cada alma sabe do jogador. Quem está em cena leva uma cópia no corpo.
    pub memorias: Vec<Memoria>,
    /// A semente com que a cidade foi povoada.
    pub semente: u64,
}

impl Moradores {
    /// O corpo sai de cena: o que ele viveu fica com a alma.
    fn guardar(memorias: &mut [Memoria], alma: u32, p: &Pessoa) {
        if let Some(memoria) = memorias.get_mut(alma as usize) {
            memoria.fatos = p.memoria.fatos;
            memoria.ouviu |= p.memoria.ouviu;
        }
    }
}

/// Quantas almas a cidade tem.
const ALMAS: usize = 5000;
/// Quantas almas se conferem por quadro: a volta inteira leva pouco mais de um segundo.
const RODIZIO: usize = 80;

/// Calcula os rumos e povoa a cidade de almas, na proporção dos figurinos que existem.
fn fundar(mut commands: Commands, mapa: Res<Mapa>, elenco: Res<Elenco>, config: Res<Config>) -> Result {
    let antes = std::time::Instant::now();
    let rumos = Rumos::novos(&mapa);
    let tipos: Vec<Tipo> = elenco.figurinos.iter().map(|f| f.tipo).collect();
    let semente = config.semente.unwrap_or(1865);
    let cidade = Cidade::nova(&rumos, almas::carregar_rotinas()?, &tipos, ALMAS, semente);
    info!("almas: {} na cidade, {} destinos, em {:?}", cidade.almas.len(), rumos.destinos.len(), antes.elapsed());
    commands.insert_resource(Moradores { corpo: vec![None; cidade.almas.len()], memorias: vec![Memoria::default(); cidade.almas.len()], cidade, semente });
    commands.insert_resource(rumos);
    Ok(())
}

/// Um canto junto à parede perto de uma esquina: onde para quem chegou, e por onde entra.
fn canto_do(mapa: &Mapa, colisao: &Colisao, no: u32, semente: f32) -> Vec2 {
    let meio = mapa.nos[no as usize];
    let rua = mapa.rumo_da_rua(meio);
    let lado = rua.perp() * if semente.sin() > 0.0 { 1.0 } else { -1.0 };
    // Cada um no seu pedaço de parede, para não se empilharem.
    let de = meio + rua * 3.5 * (semente * 2.7).sin();
    let canto = match colisao.raio_parede(de, lado, 9.0) {
        Some(parede) => parede - lado * 0.55,
        None => de + lado * 2.2,
    };
    colisao.resolver(canto, RAIO)
}

/// A partir daqui um vulto que surge é meia dúzia de pontos na tela: ninguém nota.
const SOME_DE_VISTA: f32 = 140.0;

/// O jogador veria alguém surgir ou sumir neste ponto? Perto demais conta sempre; mais longe,
/// só se estiver diante dele e sem prédio no meio.
fn a_vista(colisao: &Colisao, olho: Vec2, frente: Vec2, ponto: Vec2) -> bool {
    let para = ponto - olho;
    let d = para.length();
    d < 25.0 || (d < SOME_DE_VISTA && para.dot(frente) > 0.35 * d && !colisao.tapada(olho, ponto))
}

/// Dá corpo às almas que estão por perto e tira o de quem foi embora ou entrou em casa. Ninguém
/// aparece nem some à vista: o corpo nasce atrás da esquina, e quem chega à porta espera o
/// jogador desviar os olhos. O que sobra de corpos anda ao acaso, para a rua ter o movimento da hora.
fn habitar(
    tempo: Res<Time>,
    relogio: Res<Relogio>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    atmosfera: Res<Atmosfera>,
    rumos: Option<Res<Rumos>>,
    moradores: Option<ResMut<Moradores>>,
    jogador: Single<&Transform, With<Jogador>>,
    mut rodas: ResMut<Rodas>,
    mut gente: Query<(Entity, &mut Pessoa, &mut Transform), Without<Jogador>>,
    mut vez: Local<usize>,
    mut estava: Local<Option<Vec2>>,
    mut sorte: Local<Option<Sorte>>,
) {
    let (Some(rumos), Some(mut moradores)) = (rumos, moradores) else { return };
    let _t = cronometrar(Trecho::Habitar);
    let agora = tempo.elapsed_secs();
    let (centro, frente) = (jogador.translation.xz(), jogador.forward().xz().normalize_or(Vec2::NEG_Y));
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(31));
    // No primeiro quadro, e quando ele chega de coche a outro bairro, ninguém viu nada ainda:
    // a cidade em volta toma o seu lugar de uma vez.
    let primeiro = estava.replace(centro).is_none_or(|antes| antes.distance_squared(centro) > 30.0 * 30.0);
    let escondido = |ponto: Vec2| primeiro || !a_vista(&colisao, centro, frente, ponto);
    let Moradores { cidade, corpo, memorias, .. } = &mut *moradores;

    // Quem foi longe demais sai de cena; quem está fora dela fica à disposição.
    let (mut livres, mut passantes): (Vec<(Entity, Tipo)>, Vec<(Entity, Tipo, Vec2)>) = (Vec::new(), Vec::new());
    let (mut rodizio, mut ativos) = (0usize, 0usize);
    let mut guiam = std::collections::HashSet::new();
    // Quem vai sozinho a algum lugar: quem sair de casa para o mesmo lugar pode ir junto.
    struct Sozinho {
        quem: Entity,
        alvo: u16,
        em: Vec2,
        tipo: Tipo,
        semente: f32,
        rota: (u32, u32),
    }
    let mut sozinhos: Vec<Sozinho> = Vec::new();
    for (entidade, mut p, transform) in &mut gente {
        if !p.solto {
            continue;
        }
        rodizio += 1;
        if let Some(par) = p.par.filter(|_| !p.recolhido) {
            guiam.insert(par.lider);
        } else if let Some(alvo) = p.destino.filter(|_| p.alma.is_some() && p.estado == Estado::Andando && !p.recolhido) {
            sozinhos.push(Sozinho { quem: entidade, alvo, em: transform.translation.xz(), tipo: p.tipo, semente: p.semente, rota: (p.de, p.para) });
        }
        let em = transform.translation.xz();
        let longe = em.distance_squared(centro) > LONGE * LONGE;
        match p.alma {
            Some(alma) if longe => {
                corpo[alma as usize] = None;
                Moradores::guardar(memorias, alma, &p);
                p.sair(agora);
                if primeiro {
                    livres.push((entidade, p.tipo));
                }
            }
            // Na chegada a um bairro ninguém viu nada ainda: os passantes se refazem, e vêm acompanhados.
            None if !p.recolhido && (longe || (primeiro && em.distance_squared(centro) > 40.0 * 40.0)) => {
                p.sair(agora);
                if primeiro {
                    livres.push((entidade, p.tipo));
                }
            }
            None if p.recolhido => {
                // Um instante fora de cena antes de voltar com outra cara: o corpo esculpido é desfeito nesse meio-tempo.
                if primeiro || agora - p.solto_em > 1.0 {
                    livres.push((entidade, p.tipo));
                }
            }
            Some(_) => ativos += 1,
            None => {
                ativos += 1;
                // Quem está numa cena de rua não some no meio dela.
                if p.em_cena.is_none() {
                    passantes.push((entidade, p.tipo, em));
                }
            }
        }
    }

    sozinhos.retain(|s| !guiam.contains(&s.quem));

    // O rodízio das almas: onde cada uma está agora, e o que isso pede do corpo.
    let quantas = if primeiro { cidade.almas.len() } else { RODIZIO.min(cidade.almas.len()) };
    for _ in 0..quantas {
        let i = *vez % cidade.almas.len();
        *vez = i + 1;
        let alma = cidade.almas[i];
        let onde = cidade.onde(&rumos, &alma, relogio.hora, relogio.dia);
        let (alvo, entra) = match onde {
            Paradeiro::Indo { de, para, volta, .. } => (if volta { de } else { para }, false),
            Paradeiro::Em { destino, dentro, .. } => (destino, dentro),
        };
        if let Some(entidade) = corpo[i] {
            let Ok((_, mut p, transform)) = gente.get_mut(entidade) else {
                corpo[i] = None;
                continue;
            };
            if p.alma != Some(i as u32) {
                corpo[i] = None;
                continue;
            }
            // O que viveu em cena vai para a alma; o que a alma ouviu fora de cena vem para o corpo.
            (memorias[i].fatos, p.memoria.ouviu) = (p.memoria.fatos, memorias[i].ouviu);
            // Quem está reagindo a alguma coisa termina primeiro.
            if !matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Voltando) || p.pendente.is_some() || p.em_cena.is_some() {
                continue;
            }
            p.entra = entra;
            let em = transform.translation.xz();
            if p.destino != Some(alvo) {
                // A agenda mandou para outro lugar: sai de onde está.
                (p.destino, p.chegou) = (Some(alvo), false);
                if p.base != Estado::Andando {
                    let no = mapa.no_junto(em).unwrap_or(p.de);
                    (p.estado, p.base, p.de) = (Estado::Andando, Estado::Andando, no);
                    p.para = rumos.rumo(alvo).proximo(&mapa, no);
                }
            } else if p.chegou && entra && p.estado == Estado::Roda && escondido(em) {
                // Chegou à porta e ninguém está olhando: entrou.
                corpo[i] = None;
                Moradores::guardar(memorias, i as u32, &p);
                p.sair(agora);
            }
            continue;
        }
        if !onde.na_rua() {
            continue;
        }
        let (ponto, a, b) = cidade.ponto(&mapa, &rumos, &onde);
        if ponto.distance_squared(centro) > (LONGE - 20.0).powi(2) || !escondido(ponto) {
            continue;
        }
        // Um corpo do mesmo tipo: um que esteja fora de cena ou, na falta, o de um passante que ninguém vê.
        let achado = match livres.iter().position(|&(_, tipo)| tipo == alma.tipo) {
            Some(k) => Some(livres.swap_remove(k).0),
            None => passantes.iter().position(|&(_, tipo, em)| tipo == alma.tipo && escondido(em) && (primeiro || em.distance_squared(centro) > 40.0 * 40.0)).map(|k| {
                ativos -= 1;
                passantes.swap_remove(k).0
            }),
        };
        let Some((entidade, mut p, mut transform)) = achado.and_then(|e| gente.get_mut(e).ok()) else { continue };
        // A mesma alma tem sempre a mesma cara, a mesma voz e o mesmo passo: tudo sai da semente dela.
        let nova = Pessoa::nova(alma.tipo, Sorte::nova(alma.semente as u64), p.encorpado);
        let velho = std::mem::replace(&mut *p, nova);
        (p.membros, p.vulto, p.solto) = (velho.membros, velho.vulto, true);
        (p.alma, p.destino, p.entra, p.velocidade) = (Some(i as u32), Some(alvo), entra, alma.passo);
        p.memoria = memorias[i];
        let em = match onde {
            Paradeiro::Indo { volta, .. } => {
                (p.de, p.para) = if volta { (b, a) } else { (a, b) };
                // Dois que vão ao mesmo lugar à mesma hora vão juntos, se são de andar juntos.
                let sorteio = sorte.entre(0.0, 1.0);
                let junto = sozinhos.iter().position(|s| s.alvo == alvo && s.em.distance_squared(ponto) < 25.0 * 25.0 && escondido(s.em)).filter(|_| sorteio < 0.6);
                match junto.and_then(|k| Laco::entre(sozinhos[k].tipo, alma.tipo, sorteio / 0.6).map(|laco| (sozinhos.swap_remove(k), laco))) {
                    Some((guia, laco)) => {
                        (p.de, p.para) = guia.rota;
                        p.par = Some(Par { lider: guia.quem, semente: guia.semente, laco, lugar: 1 });
                        let frente = (mapa.nos[guia.rota.1 as usize] - guia.em).normalize_or(Vec2::X);
                        lacos::posto(laco, 1, guia.em, frente, |ponto| colisao.livre(ponto, RAIO))
                    }
                    None => {
                        sozinhos.push(Sozinho { quem: entidade, alvo, em: ponto + p.desvio, tipo: alma.tipo, semente: p.semente, rota: (p.de, p.para) });
                        ponto + p.desvio
                    }
                }
            }
            Paradeiro::Em { destino, .. } => {
                let no = rumos.no(destino);
                (p.estado, p.base, p.chegou, p.de, p.para) = (Estado::Roda, Estado::Roda, true, no, no);
                (p.casa, p.foco) = (canto_do(&mapa, &colisao, no, p.semente), mapa.nos[no as usize]);
                p.casa
            }
        };
        transform.translation = Vec3::new(em.x, 0.0, em.y);
        corpo[i] = Some(entidade);
        ativos += 1;
    }

    // O movimento da hora: de madrugada sobra um quarto da gente na rua. O que falta para
    // isso anda ao acaso, e nasce onde ninguém vê.
    let cabem = (rodizio as f32 * (1.0 - atmosfera.recolhe(0.75))) as usize;
    let mut novos = 0;
    while ativos < cabem && (primeiro || novos < 4) {
        let Some((entidade, _)) = livres.pop() else { break };
        let Some(de) = (0..3).find_map(|_| mapa.no_perto(centro, 45.0, LONGE - 30.0, sorte).filter(|&no| escondido(mapa.nos[no as usize]))) else { break };
        let Ok((_, mut p, mut transform)) = gente.get_mut(entidade) else { continue };
        (p.recolhido, p.estado, p.base, p.destino, p.chegou) = (false, Estado::Andando, Estado::Andando, None, false);
        (p.de, p.para, p.par) = (de, proxima_esquina(&mapa, de, de, &mut p.sorte), None);
        let em = mapa.nos[de as usize] + p.desvio;
        transform.translation = Vec3::new(em.x, 0.0, em.y);
        (ativos, novos) = (ativos + 1, novos + 1);
        // Muitos vêm acompanhados: um amigo, a mulher, o filho, o criado. Às vezes dois.
        let (guia, para, velocidade, semente, tipo, figura) = (entidade, p.para, p.velocidade, p.semente, p.tipo, p.figura);
        let frente = (mapa.nos[para as usize] - mapa.nos[de as usize]).normalize_or(Vec2::X);
        let quantos = match sorte.ate(100) {
            0..55 => 0,
            55..92 => 1,
            _ => 2,
        };
        for lugar in 1..=quantos {
            let sorteio = sorte.entre(0.0, 1.0);
            // O terceiro só entra em grupo de amigos ou colegas.
            let Some((k, laco)) = livres.iter().enumerate().find_map(|(k, &(_, outro))| Laco::entre(tipo, outro, sorteio).filter(|l| lugar == 1 || matches!(l, Laco::Amigos | Laco::Colegas)).map(|laco| (k, laco))) else { break };
            let (seguidor, _) = livres.swap_remove(k);
            let Ok((_, mut q, mut transform)) = gente.get_mut(seguidor) else { continue };
            (q.recolhido, q.estado, q.base, q.destino, q.chegou) = (false, Estado::Andando, Estado::Andando, None, false);
            (q.de, q.para, q.velocidade) = (de, para, velocidade);
            // Dois do mesmo tipo lado a lado não podem ser a mesma pessoa duas vezes.
            if q.tipo == tipo {
                q.figura = figura + u32::from(lugar);
            }
            q.par = Some(Par { lider: guia, semente, laco, lugar });
            let ali = lacos::posto(laco, lugar, em, frente, |ponto| colisao.livre(ponto, RAIO));
            transform.translation = Vec3::new(ali.x, 0.0, ali.y);
            (ativos, novos) = (ativos + 1, novos + 1);
            if laco != Laco::Amigos && laco != Laco::Colegas {
                break;
            }
        }
    }
    // Gente demais para a hora: recolhe, um por quadro, um passante que ninguém vê.
    let mut sobram = ativos.saturating_sub(cabem + 6);
    if !primeiro {
        sobram = sobram.min(1);
    }
    for (entidade, _, em) in passantes {
        if sobram == 0 {
            break;
        }
        if !escondido(em) {
            continue;
        }
        if let Ok((_, mut p, _)) = gente.get_mut(entidade) {
            p.sair(agora);
            (sobram, ativos) = (sobram - 1, ativos - 1);
        }
    }

    // A feira abre às seis e fecha às oito da noite. O feirante chega e vai embora sem ninguém ver.
    let aberta = (6.0..20.0).contains(&relogio.hora) && atmosfera.abrigo < 0.8;
    for &feirante in &rodas.feirantes {
        if let Ok((_, mut p, transform)) = gente.get_mut(feirante) {
            if p.recolhido == aberta && p.estado == Estado::Posto && escondido(transform.translation.xz()) {
                p.recolhido = !aberta;
            }
        }
    }

    if primeiro {
        let andam = gente.iter().filter(|(_, p, _)| p.solto && !p.recolhido && p.estado == Estado::Andando).count();
        let pares: Vec<Entity> = gente.iter().filter(|(_, p, _)| !p.recolhido).filter_map(|(_, p, _)| p.par.map(|par| par.lider)).collect();
        let juntos = pares.len() + pares.iter().collect::<std::collections::HashSet<_>>().len();
        info!("almas: {} com corpo às {:.1} h, {ativos} de {rodizio} corpos na rua (cabem {cabem}); dos {andam} que andam, {juntos} vão acompanhados", corpo.iter().flatten().count(), relogio.hora);
    }

    // As rodas de conversa que ficaram para trás mudam de esquina.
    for roda in &mut rodas.rodas {
        if roda.centro.distance_squared(centro) <= LONGE * LONGE {
            continue;
        }
        let Some(canto) = canto_de_rua(&mapa, &colisao, centro, PERTO, sorte) else { continue };
        roda.centro = canto;
        let (giro, n) = (sorte.entre(0.0, TAU), roda.gente.len() as f32);
        for (k, &pessoa) in roda.gente.iter().enumerate() {
            let Ok((_, mut p, mut transform)) = gente.get_mut(pessoa) else { continue };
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
        // Quem se apruma segue para o que vinha depois: fugir, brigar (`briga.rs`), voltar à vida.
        if matches!(p.estado, Estado::Atendendo | Estado::Cambaleando | Estado::Fugindo | Estado::Brigando) && agora >= p.ate {
            p.estado = p.depois;
            p.depois = p.repouso();
            if matches!(p.estado, Estado::Fugindo | Estado::Brigando) {
                (p.ate, p.foco) = (agora + 4.0, aqui);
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
    // No chão não se puxa conversa.
    if dicas.e.is_some() || conversa.aberta() || jogador.derrubado {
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
        // Quem tem contas com ele diz primeiro o que pensa.
        _ if p.atitude == Atitude::ComMedo => Falas::uma(&falas.com_medo, sorte),
        _ if p.atitude == Atitude::Hostil => Falas::uma(&falas.hostil, sorte),
        Tipo::Guarda if vida.calor > 30.0 => Falas::uma(&falas.desconfia, sorte),
        _ if p.atitude == Atitude::Amiga && chance < 70 => Falas::uma(&falas.amiga, sorte),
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
/// Agenda a reação de alguém que entendeu o que viu ou ouviu, conforme quem ele é.
fn agendar(p: &mut Pessoa, reacoes: &Reacoes, ocasiao: Ocasiao, agora: f32, foco: Vec2, onda: Option<(f32, u8)>) {
    let reacao: Reacao = reacoes.de(p.tipo, ocasiao);
    let sorte = p.sorte.entre(0.0, 1.0);
    let estado = match reacao.pes() {
        Pes::Segue => None,
        Pes::Olha(dura) => Some((Estado::Atendendo, dura)),
        Pes::Foge(dura) => Some((Estado::Fugindo, dura)),
        Pes::VaiAteEle => Some((Estado::Advertindo, 0.0)),
    };
    // Quem vende não larga a banca: olha, grita, mas não sai do posto.
    let estado = estado.filter(|_| p.base != Estado::Posto);
    p.pendente = Some(Pendente {
        quando: agora + sentidos::atraso(ocasiao, p.tipo, sorte),
        estado,
        foco,
        fala: reacao.fala(ocasiao),
        alarde: reacao.alarde(),
        eco: onda.filter(|_| reacao.contagia()).and_then(|(forca, saltos)| sentidos::eco(forca, saltos)),
    });
}

/// Quem está perto acompanha o que o jogador faz. A suspeita enche com o que cada um **vê**:
/// de costas, atrás da esquina ou no escuro, não vê. O corpo mostra em que ponto está: o olho
/// salta, depois a pessoa para e se cala, e só com a certeza ela age.
fn vigiar(
    tempo: Res<Time>,
    atmosfera: Res<Atmosfera>,
    colisao: Res<Colisao>,
    reacoes: Res<Reacoes>,
    maos: Res<crate::jogo::eu::Maos>,
    mao_alheia: Res<crate::jogo::furto::MaoAlheia>,
    jogador: Single<(&Transform, &Jogador)>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut flagrantes: MessageWriter<Flagrante>,
    mut lembrancas: MessageWriter<Lembranca>,
    mut quadro: Local<u32>,
    mut ja_gritaram: Local<f32>,
    (falas, mut falar, mut perguntaram): (Res<Falas>, MessageWriter<Fala>, Local<f32>),
) {
    /// Cada um olha uma vez a cada tantos quadros: a vigilância não precisa de 60 Hz, e os
    /// raios contra as paredes ficam espalhados.
    const VEZ: u32 = 6;
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs() * VEZ as f32);
    *quadro = quadro.wrapping_add(1);
    let (eu, andando) = *jogador;
    let aqui = eu.translation.xz();
    let conduta = Conduta {
        machado: maos.segura == Some(crate::jogo::eu::Item::Machado),
        mao_no_bolso: mao_alheia.ocupada(),
        correndo: andando.velocidade.length() > 3.6 && atmosfera.chuva < 0.3,
        sangue: false,
        // Quem pula ou salta uma banca é olhado por uns instantes.
        pulando: andando.pulou.is_some_and(|quando| agora - quando < 2.5),
    };
    let agachado = andando.agacha > 0.5;
    for (entidade, mut p, transform) in &mut gente {
        if p.recolhido || entidade.index_u32().wrapping_add(*quadro) % VEZ != 0 {
            continue;
        }
        let de = transform.translation.xz();
        if de.distance_squared(aqui) > VIGIA_ATE * VIGIA_ATE {
            p.suspeita = (p.suspeita - 0.15 * dt).max(0.0);
            continue;
        }
        // A vítima do furto sente pelo bolso, não pelos olhos (`furto.rs`).
        let conduta = Conduta { mao_no_bolso: conduta.mao_no_bolso && p.sente == 0.0, ..conduta };
        let mut nota = sentidos::visao(de, (transform.rotation * Vec3::NEG_Z).xz(), aqui, atmosfera.noite * (1.0 - 0.5 * atmosfera.lampioes), atmosfera.chuva);
        if nota >= sentidos::VE && conduta.taxa() > 0.0 && colisao.tapada(de, aqui) {
            nota = 0.0;
        }
        // Agachado ele é menos coisa para ver, e atrás de uma banca ou de um barril some.
        if agachado && nota > 0.0 {
            nota = if colisao.encoberto(de, 1.6, aqui, 0.8) { 0.0 } else { nota * 0.6 };
        }
        // Agachado na calçada sem motivo, de perto: alguém pergunta se ele passa mal.
        if andando.agachado_ha > 6.0 && nota > 0.35 && agora >= *perguntaram && de.distance_squared(aqui) < 4.5 * 4.5 && p.estado == Estado::Andando && p.pendente.is_none() {
            *perguntaram = agora + 50.0;
            p.reagir(Estado::Atendendo, agora + 2.8, aqui);
            let texto = &falas.passando_mal[(p.semente * 31.0).abs() as usize % falas.passando_mal.len()];
            falar.write(p.diz(transform.translation, texto.clone()));
        }
        let antes = sentidos::fase(p.suspeita);
        p.suspeita = sentidos::suspeitar(p.suspeita, nota, &conduta, dt);
        let depois = sentidos::fase(p.suspeita);
        if depois <= antes {
            continue;
        }
        match depois {
            sentidos::Fase::Desconfia => {
                // Para, vira para ele e se cala.
                p.calado = p.calado.max(agora + 3.0);
                if matches!(p.estado, Estado::Andando | Estado::Roda) {
                    p.reagir(Estado::Atendendo, agora + 1.4, aqui);
                }
            }
            sentidos::Fase::Certeza if agora >= p.certo_ate && p.pendente.is_none() => {
                p.certo_ate = agora + 20.0;
                let ocasiao = conduta.ocasiao();
                agendar(&mut p, &reacoes, ocasiao, agora, aqui, Some((1.0, 0)));
                // Quem viu lembra, e conta.
                lembrancas.write(Lembranca { quem: entidade, feito: if ocasiao == Ocasiao::Violencia { Feito::Ameacou } else { Feito::Furtou } });
                // A rua inteira vendo a mesma coisa é uma queixa só, não uma por pessoa.
                if agora >= *ja_gritaram {
                    *ja_gritaram = agora + 15.0;
                    flagrantes.write(Flagrante { em: aqui, gravidade: if ocasiao == Ocasiao::Violencia { 10.0 } else { 8.0 } });
                }
            }
            _ => {}
        }
    }
}

fn alarmar(
    tempo: Res<Time>,
    atmosfera: Res<Atmosfera>,
    colisao: Res<Colisao>,
    reacoes: Res<Reacoes>,
    mut vida: ResMut<Vida>,
    mut denuncias: ResMut<Denuncias>,
    jogador: Single<&Transform, With<Jogador>>,
    mensagens: (MessageReader<Flagrante>, MessageReader<Susto>, MessageReader<AbrirAlas>, MessageWriter<Fala>),
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
) {
    let (mut flagrantes, mut sustos, mut alas, mut falar) = mensagens;
    let agora = tempo.elapsed_secs();
    let (noite, chuva) = (atmosfera.noite * (1.0 - 0.5 * atmosfera.lampioes), atmosfera.chuva);
    let aqui = jogador.translation.xz();
    let ve = |p: &Pessoa, t: &Transform, alvo: Vec2| {
        let de = t.translation.xz();
        !p.recolhido && de.distance_squared(alvo) < 30.0 * 30.0 && sentidos::visao(de, (t.rotation * Vec3::NEG_Z).xz(), alvo, noite, chuva) >= sentidos::VE && !colisao.tapada(de, alvo)
    };
    let livre = |p: &Pessoa| p.pendente.is_none() && matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Voltando | Estado::Posto);

    // As reações que já venceram o tempo de cair em si.
    let mut chamam_o_guarda: Option<Vec2> = None;
    for (_, mut p, t) in &mut gente {
        let Some(pendente) = p.pendente.filter(|pendente| agora >= pendente.quando) else { continue };
        p.pendente = None;
        if let Some((estado, dura)) = pendente.estado {
            p.reagir(estado, agora + dura, pendente.foco);
        }
        if let Some(texto) = pendente.fala {
            falar.write(p.diz(t.translation, texto));
            p.calado = agora + 4.0;
        }
        if pendente.alarde {
            chamam_o_guarda = Some(pendente.foco);
        }
        if let Some((forca, saltos)) = pendente.eco {
            denuncias.ecos.push(Eco { em: t.translation.xz(), forca, saltos });
        }
    }
    // A onda: quem não viu o crime vê a fuga ou ouve o grito, e reage sem saber de quê.
    for eco in std::mem::take(&mut denuncias.ecos) {
        for (_, mut p, t) in &mut gente {
            let d = t.translation.xz().distance(eco.em);
            if d > 0.5 && d < 12.0 * eco.forca && livre(&p) && p.base != Estado::Posto && ve(&p, t, eco.em) {
                agendar(&mut p, &reacoes, Ocasiao::Gritaria, agora, eco.em, Some((eco.forca, eco.saltos)));
            }
        }
    }

    for flagrante in flagrantes.read() {
        let ocasiao = if flagrante.gravidade >= 20.0 { Ocasiao::Violencia } else { Ocasiao::Furto };
        let mut testemunhas = 0;
        let mut guarda: Option<(f32, Entity)> = None;
        for (entidade, mut p, t) in &mut gente {
            if p.recolhido {
                continue;
            }
            let d = t.translation.xz().distance(flagrante.em);
            // Testemunha é quem viu: de costas ou do outro lado do prédio não conta.
            let viu = ve(&p, t, flagrante.em);
            if viu {
                testemunhas += 1;
                p.suspeita = p.suspeita.max(0.9);
                if livre(&p) && agora >= p.certo_ate {
                    p.certo_ate = agora + 20.0;
                    agendar(&mut p, &reacoes, ocasiao, agora, flagrante.em, Some((1.0, 0)));
                }
            } else if ocasiao == Ocasiao::Violencia && livre(&p) && sentidos::audicao(d, flagrante.gravidade / 45.0, colisao.tapada(t.translation.xz(), flagrante.em)) > 0.3 {
                // Quem só ouviu vira para o som.
                agendar(&mut p, &reacoes, Ocasiao::Gritaria, agora, flagrante.em, Some((0.7, 1)));
            }
            let de_ronda = p.tipo == Tipo::Guarda && p.base == Estado::Andando && matches!(p.estado, Estado::Andando | Estado::Atendendo);
            if de_ronda && d < 45.0 && guarda.is_none_or(|(perto, _)| d < perto) {
                guarda = Some((d, entidade));
            }
        }
        // Nada chega à polícia no instante do ato: leva uns segundos, e só o que alguém viu.
        if testemunhas > 0 {
            denuncias.pendentes.push((agora + DENUNCIA, flagrante.em, flagrante.gravidade, testemunhas));
        }
        // Coisa séria com gente olhando: o guarda mais perto vem tirar satisfação.
        if let Some((_, mut p, _)) = guarda.filter(|_| testemunhas > 0 && flagrante.gravidade >= 8.0).and_then(|(_, e)| gente.get_mut(e).ok()) {
            p.pendente = None;
            p.estado = Estado::Advertindo;
        }
    }
    // Alguém gritou pelo guarda: o mais próximo de ronda atende.
    if let Some(onde) = chamam_o_guarda {
        let perto = gente
            .iter()
            .filter(|(_, p, t)| p.tipo == Tipo::Guarda && !p.recolhido && p.base == Estado::Andando && matches!(p.estado, Estado::Andando | Estado::Atendendo) && t.translation.xz().distance(onde) < 45.0)
            .min_by(|a, b| a.2.translation.xz().distance(onde).total_cmp(&b.2.translation.xz().distance(onde)))
            .map(|(e, ..)| e);
        if let Some((_, mut p, _)) = perto.and_then(|e| gente.get_mut(e).ok()) {
            p.estado = Estado::Advertindo;
        }
    }
    // A queixa chega. Quem já sumiu dali leva a fama pela metade.
    denuncias.pendentes.retain(|&(quando, em, gravidade, testemunhas)| {
        if agora < quando {
            return true;
        }
        let sumiu = if aqui.distance(em) > 30.0 { 0.6 } else { 1.0 };
        vida.calor = (vida.calor + gravidade * sentidos::testemunhas_pesam(testemunhas) * sumiu).min(100.0);
        false
    });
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
            let d2 = t.translation.distance_squared(susto.em);
            if p.recolhido || d2 > susto.raio * susto.raio {
                continue;
            }
            // A parede abafa: do outro lado dela o susto chega a menos da metade da distância.
            if d2 > (0.4 * susto.raio).powi(2) && colisao.tapada(t.translation.xz(), susto.em.xz()) {
                continue;
            }
            // O feirante não larga a banca, mas olha: são três segundos sem ninguém vigiando.
            if p.estado == Estado::Posto {
                (p.distraido, p.foco) = (agora + 3.0, susto.em.xz());
            }
            if p.pendente.is_some() || !matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Voltando) {
                continue;
            }
            let frageis = matches!(p.tipo, Tipo::Mulher | Tipo::Senhora | Tipo::Menino | Tipo::Velho);
            let estado = if susto.raio >= 10.0 && frageis { (Estado::Fugindo, 3.5) } else { (Estado::Atendendo, 1.8) };
            // Ninguém pula no mesmo quadro: cada um leva o seu tempo, e a rua reage em onda.
            let sorte = p.sorte.entre(0.0, 1.0);
            let quando = agora + sentidos::atraso(Ocasiao::Gritaria, p.tipo, sorte);
            let eco = (estado.0 == Estado::Fugindo).then(|| sentidos::eco(1.0, 0)).flatten();
            p.pendente = Some(Pendente { quando, estado: Some(estado), foco: susto.em.xz(), fala: None, alarde: false, eco });
        }
    }
}

/// As rodas conversam, os feirantes apregoam e quem passa resmunga: é o som da rua.
fn prosear(
    tempo: Res<Time>,
    falas: Res<Falas>,
    (boatos, contos, relogio): (Res<Boatos>, Res<Contos>, Res<Relogio>),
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
        // A roda que fala dele se cala quando ele chega perto: é o jeito mais barato de dizer que sabem.
        if roda.centro.distance_squared(aqui) < 6.0 * 6.0 {
            let contra = roda.gente.iter().filter(|&&e| gente.get(e).is_ok_and(|(p, _)| p.atitude >= Atitude::Desconfiada)).count();
            if contra * 2 >= roda.gente.len() {
                for &membro in &roda.gente {
                    if let Ok((mut p, _)) = gente.get_mut(membro) {
                        p.calado = p.calado.max(agora + 1.5);
                    }
                }
                roda.proxima = agora + 2.0;
                continue;
            }
        }
        let vez = roda.gente[roda.linha % roda.gente.len()];
        let Ok((mut p, t)) = gente.get_mut(vez) else { continue };
        if p.estado != Estado::Roda || p.recolhido {
            roda.proxima = agora + 2.0;
            continue;
        }
        // Entre um assunto e outro, quem ouviu alguma coisa conta. O boato se ouve antes de doer.
        if roda.linha == 0 && agora >= roda.contou + 40.0 {
            if let Some((_, boato)) = boatos.para_contar(p.memoria.ouviu).filter(|_| sorte.ate(100) < 45) {
                let texto = contos.de(boato, relogio.dia).to_string();
                roda.contou = agora;
                roda.proxima = agora + 3.0 + texto.chars().count() as f32 * 0.05;
                falar.write(Fala { quem: p.tipo.nome(), texto, em: t.translation + Vec3::Y * 1.6, voz: p.voz, direta: false });
                p.gesto = agora + 2.6;
                continue;
            }
        }
        // Quem se calou segura a roda inteira: a conversa espera por ele.
        if agora < p.calado {
            roda.proxima = p.calado + 0.6;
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
        // Quem ouve concorda com a cabeça, no meio da frase do outro.
        let ouvinte = roda.gente[sorte.ate(roda.gente.len())];
        if ouvinte != vez && let Ok((mut q, _)) = gente.get_mut(ouvinte) {
            if q.estado == Estado::Roda {
                q.queixo = agora + sorte.entre(0.9, 2.0);
            }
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
            Estado::Roda | Estado::Posto | Estado::Atendendo | Estado::Advertindo | Estado::Brigando => {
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
