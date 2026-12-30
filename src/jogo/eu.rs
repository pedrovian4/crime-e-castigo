//! O corpo do próprio jogador: pernas, tronco e mãos vistos em primeira pessoa, a sombra
//! no chão, o que se leva na mão e os gestos (alcançar, empurrar, oferecer, comer, atirar).
//!
//! O corpo é o mesmo modelo da gente da rua, vestido duas vezes: uma armação que se vê, com
//! a cabeça encolhida para não tapar a câmera, e outra inteira que só faz sombra.

use std::f32::consts::PI;

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, math::Affine3A, mesh::skinning::SkinnedMesh, prelude::*};

use crate::{
    mundo::cidade::{Cena, Materiais},
    config::Config,
    povo::corpos::{CAMADA_DE_SOMBRA, Corpos, Junta, Molde, escrever_pose},
    povo::esqueleto::{Animo, MAX_ELOS},
    jogo::jogador::{ALTURA_OLHOS, Jogador, MoverJogador},
    mundo::malha::{Construtor, Cor, Moldes, amaciar, cor, tom},
};

/// Quanto o corpo fica atrás dos olhos: o bastante para o peito não entrar na câmera.
const RECUO: f32 = 0.15;

/// O que cabe numa mão.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Maca,
    Pao,
    Repolho,
    Garrafa,
    Pedra,
    Machado,
    Moeda,
    Peixe,
}

impl Item {
    pub const TODOS: [Item; 8] = [Item::Maca, Item::Pao, Item::Repolho, Item::Garrafa, Item::Pedra, Item::Machado, Item::Moeda, Item::Peixe];

    pub fn nome(self) -> &'static str {
        match self {
            Item::Maca => "a maçã",
            Item::Pao => "o pão",
            Item::Repolho => "o repolho",
            Item::Garrafa => "a garrafa",
            Item::Pedra => "a pedra",
            Item::Machado => "o machado",
            Item::Moeda => "a moeda",
            Item::Peixe => "o peixe",
        }
    }

    pub fn de(nome: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|i| format!("{i:?}").to_lowercase() == nome)
    }

    /// Quanto mata a fome, para o que se come.
    pub fn sustento(self) -> Option<f32> {
        match self {
            Item::Maca => Some(8.0),
            Item::Pao => Some(22.0),
            Item::Peixe => Some(14.0),
            _ => None,
        }
    }

    /// Meia altura da peça deitada no chão.
    pub fn assento(self) -> f32 {
        match self {
            Item::Maca => 0.030,
            Item::Pao => 0.037,
            Item::Repolho => 0.075,
            Item::Garrafa => 0.034,
            Item::Pedra => 0.042,
            Item::Machado => 0.02,
            Item::Moeda => 0.004,
            Item::Peixe => 0.04,
        }
    }

    /// Quanto custa na banca, em copeques.
    pub fn preco(self) -> i32 {
        match self {
            Item::Maca => 1,
            Item::Pao | Item::Repolho => 2,
            Item::Peixe => 4,
            _ => 1,
        }
    }

    /// Ajuste do encaixe na mão. Os eixos do encaixe: x sai da palma, y vai do mínimo ao
    /// indicador, z acompanha os dedos.
    fn encaixe(self) -> Transform {
        match self {
            // O cabo atravessa o punho, com a lâmina para cima e para a frente.
            Item::Machado => Transform::from_xyz(0.0, 0.16, 0.0),
            Item::Garrafa => Transform::from_xyz(0.012, 0.03, 0.0),
            Item::Peixe => Transform::from_xyz(0.01, 0.0, 0.0).with_rotation(Quat::from_rotation_x(PI * 0.5)),
            Item::Maca | Item::Pedra => Transform::from_xyz(0.030, 0.0, 0.01),
            Item::Pao => Transform::from_xyz(0.034, 0.0, 0.0),
            Item::Repolho => Transform::from_xyz(0.07, 0.0, 0.02),
            Item::Moeda => Transform::from_xyz(0.012, 0.05, 0.02).with_rotation(Quat::from_rotation_z(PI * 0.5)),
        }
    }

    /// Quanto os dedos se fecham em volta da peça, de 0 (mão aberta) a 1 (punho).
    fn aperto(self) -> f32 {
        match self {
            Item::Machado => 1.0,
            Item::Garrafa | Item::Peixe => 0.72,
            Item::Maca | Item::Pedra => 0.52,
            Item::Pao => 0.42,
            Item::Repolho => 0.22,
            Item::Moeda => 0.85,
        }
    }

    /// A peça em malha, com o punho na origem e +Y saindo pelo lado do polegar.
    fn malha(self, m: &Moldes) -> Mesh {
        let mut c = Construtor::default();
        let peca = |c: &mut Construtor, molde, pos: Vec3, tamanho: Vec3, giro: Quat, tinta: Cor| {
            c.molde(molde, Transform { translation: pos, rotation: giro, scale: tamanho }, |p: Vec3| tom(tinta, 0.78 + 0.3 * (p.y + 0.5).clamp(0.0, 1.0)));
        };
        let reto = Quat::IDENTITY;
        match self {
            Item::Maca => {
                peca(&mut c, &m.tufo, Vec3::ZERO, Vec3::new(0.066, 0.060, 0.066), reto, cor(0.62, 0.16, 0.10));
                peca(&mut c, &m.cubo, Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.005, 0.022, 0.005), Quat::from_rotation_z(0.3), cor(0.22, 0.15, 0.08));
            }
            Item::Pao => peca(&mut c, &m.tufo, Vec3::ZERO, Vec3::new(0.095, 0.075, 0.16), reto, cor(0.52, 0.32, 0.14)),
            Item::Repolho => peca(&mut c, &m.tufo, Vec3::ZERO, Vec3::new(0.17, 0.15, 0.17), reto, cor(0.42, 0.56, 0.30)),
            Item::Garrafa => {
                let vidro = cor(0.10, 0.22, 0.12);
                peca(&mut c, &m.cilindro, Vec3::new(0.0, -0.09, 0.0), Vec3::new(0.068, 0.17, 0.068), reto, vidro);
                peca(&mut c, &m.cone, Vec3::new(0.0, 0.08, 0.0), Vec3::new(0.068, 0.05, 0.068), reto, vidro);
                peca(&mut c, &m.cilindro, Vec3::new(0.0, 0.10, 0.0), Vec3::new(0.026, 0.07, 0.026), reto, vidro);
            }
            Item::Pedra => peca(&mut c, &m.copa, Vec3::ZERO, Vec3::new(0.11, 0.085, 0.095), Quat::from_rotation_y(0.6), cor(0.36, 0.35, 0.33)),
            Item::Machado => {
                peca(&mut c, &m.cilindro, Vec3::new(0.0, -0.30, 0.0), Vec3::new(0.030, 0.56, 0.036), reto, cor(0.42, 0.29, 0.16));
                peca(&mut c, &m.cubo, Vec3::new(0.0, 0.17, 0.045), Vec3::new(0.026, 0.085, 0.15), reto, cor(0.30, 0.31, 0.33));
                // O gume: uma cunha mais clara na frente do ferro.
                peca(&mut c, &m.cubo, Vec3::new(0.0, 0.158, 0.118), Vec3::new(0.010, 0.11, 0.03), reto, cor(0.62, 0.63, 0.64));
            }
            Item::Moeda => peca(&mut c, &m.cilindro, Vec3::new(0.0, -0.002, 0.0), Vec3::new(0.026, 0.004, 0.026), reto, cor(0.62, 0.42, 0.20)),
            Item::Peixe => {
                peca(&mut c, &m.tufo, Vec3::ZERO, Vec3::new(0.05, 0.08, 0.24), reto, cor(0.50, 0.54, 0.56));
                peca(&mut c, &m.cone, Vec3::new(0.0, 0.0, -0.17), Vec3::new(0.012, 0.07, 0.08), Quat::from_rotation_x(PI * 0.5), cor(0.40, 0.44, 0.46));
            }
        }
        c.malha()
    }
}

/// As malhas das peças, feitas uma vez.
#[derive(Resource)]
pub struct Itens(Vec<Handle<Mesh>>);

impl Itens {
    pub fn malha(&self, item: Item) -> Handle<Mesh> {
        self.0[item as usize].clone()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesto {
    /// Estende a mão até um ponto do mundo e volta.
    Pegar(Vec3),
    /// As duas mãos para a frente.
    Empurrar,
    Comer,
    Atirar,
    /// A mão aberta estendida a alguém.
    Oferecer,
    /// O que está na mão sobe e desce com força.
    Golpe,
}

impl Gesto {
    fn dura(self) -> f32 {
        match self {
            Gesto::Pegar(_) => 0.55,
            Gesto::Empurrar => 0.45,
            Gesto::Comer => 1.3,
            Gesto::Atirar => 0.5,
            Gesto::Oferecer => 1.6,
            Gesto::Golpe => 0.6,
        }
    }
}

/// O que as mãos do jogador levam e fazem.
#[derive(Resource, Default)]
pub struct Maos {
    pub segura: Option<Item>,
    /// O que vai nos bolsos do casaco; o último guardado sai primeiro.
    pub bolso: Vec<Item>,
    gesto: Option<(Gesto, f32)>,
}

impl Maos {
    pub fn gesticular(&mut self, gesto: Gesto, agora: f32) {
        self.gesto = Some((gesto, agora));
    }

    /// O gesto em curso e em que ponto dele se está, de 0 a 1.
    pub fn fase(&self, agora: f32) -> Option<(Gesto, f32)> {
        let (gesto, inicio) = self.gesto?;
        let t = (agora - inicio) / gesto.dura();
        (t < 1.0).then_some((gesto, t.max(0.0)))
    }

    pub fn ocupadas(&self, agora: f32) -> bool {
        self.fase(agora).is_some()
    }
}

/// Um dedo: a junta, a rotação de repouso e o eixo (no referencial dela) em que se fecha.
struct Dedo {
    junta: Entity,
    repouso: Quat,
    eixo: Vec3,
    polegar: bool,
}

#[derive(Component)]
pub struct MeuCorpo {
    molde: usize,
    /// As juntas da pose em cada armação: a que se vê e a que só faz sombra.
    juntas: [Vec<Entity>; 2],
    dedos: [Vec<Dedo>; 2],
    /// A peça na mão direita.
    na_mao: Entity,
    mostrando: Option<Item>,
    /// Encaixe de uma peça na mão direita, no referencial do nó da mão.
    pega: Transform,
    /// Para onde cada mão vira a palma, os dedos e o lado do indicador no repouso (referencial do modelo).
    base: [Quat; 2],
    /// O giro que cada mão tem agora, em relação ao repouso.
    giro: [Quat; 2],
    ciclo: f32,
    rapidez: f32,
    andado: f32,
    /// Onde cada punho está (no referencial do modelo) e quanto obedece ao gesto, de 0 a 1.
    punho: [Vec3; 2],
    uso: [f32; 2],
    /// Quanto os dedos da mão direita estão fechados.
    fecho: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Maos>().add_systems(Startup, moldar).add_systems(Update, (encorpar, viver.after(MoverJogador)).chain());
}

fn moldar(mut commands: Commands, moldes: Res<Moldes>, mut malhas: ResMut<Assets<Mesh>>, config: Res<Config>, mut maos: ResMut<Maos>) {
    commands.insert_resource(Itens(Item::TODOS.map(|item| malhas.add(item.malha(&moldes))).to_vec()));
    maos.segura = config.mao.as_deref().and_then(Item::de);
}

/// Posição de repouso de cada nó no referencial do arquivo.
fn repouso(molde: &Molde) -> Vec<Affine3A> {
    let mut mundo = vec![Affine3A::IDENTITY; molde.nos.len()];
    for &i in &molde.ordem {
        let local = molde.nos[i].local.compute_affine();
        mundo[i] = molde.nos[i].pai.map_or(local, |p| mundo[p] * local);
    }
    mundo
}

/// Dá corpo ao jogador assim que o modelo chega.
fn encorpar(
    mut commands: Commands,
    mut corpos: ResMut<Corpos>,
    servidor: Res<AssetServer>,
    config: Res<Config>,
    materiais: Res<Materiais>,
    mut cenas: ResMut<Assets<Cena>>,
    itens: Res<Itens>,
    existente: Query<(), With<MeuCorpo>>,
) {
    if !existente.is_empty() || !config.corpos || config.automatico() {
        return;
    }
    let nome = if corpos.existe("raskolnikov") { "raskolnikov" } else { "estudante1" };
    let Some(indice) = corpos.molde_de(nome) else {
        corpos.pedir(nome, &servidor);
        return;
    };
    let molde = &corpos.moldes[indice];
    let esqueleto = &molde.esqueleto;
    let raiz = commands.spawn((Transform::default(), Visibility::default())).id();
    // O modelo olha para +Z; o jogador, como toda a gente, anda para -Z.
    let base = Transform::from_rotation(Quat::from_rotation_y(PI) * esqueleto.acerto);
    let tem_longe = molde.pecas.iter().any(|p| p.longe && p.pele.is_some());
    // Quem olha para baixo vê o casaco por dentro da gola: o pano do próprio corpo tem avesso.
    let mut avessos: Vec<(Handle<Cena>, Handle<Cena>)> = Vec::new();
    let mut com_avesso = |tecido: &Handle<Cena>| {
        if let Some((_, pronto)) = avessos.iter().find(|(de, _)| de == tecido) {
            return pronto.clone();
        }
        let Some(mut copia) = cenas.get(tecido).cloned() else { return tecido.clone() };
        copia.base.cull_mode = None;
        copia.base.double_sided = true;
        let pronto = cenas.add(copia);
        avessos.push((tecido.clone(), pronto.clone()));
        pronto
    };
    let mut armacoes: [Vec<Entity>; 2] = default();
    for (qual, nos) in armacoes.iter_mut().enumerate() {
        let pe = commands.spawn((ChildOf(raiz), base, Visibility::Inherited)).id();
        // O rosto não se vê em primeira pessoa, mas malha com alvos sem pesos não é desenhada.
        if let Some(rosto) = molde.rosto() {
            commands.entity(pe).insert(rosto);
        }
        *nos = vec![Entity::PLACEHOLDER; molde.nos.len()];
        for &i in &molde.ordem {
            let pai = molde.nos[i].pai.map_or(pe, |p| nos[p]);
            let mut local = molde.nos[i].local;
            if qual == 0 && i == esqueleto.cabeca {
                // A cabeça vira um ponto dentro da gola: quem olha é a câmera.
                local.scale = Vec3::splat(0.01);
            }
            nos[i] = commands.spawn((ChildOf(pai), local, Visibility::Inherited, Junta)).id();
        }
        for peca in &molde.pecas {
            let Some((avesso, juntas)) = &peca.pele else { continue };
            let pele = SkinnedMesh { inverse_bindposes: avesso.clone(), joints: juntas.iter().map(|&j| nos[j]).collect() };
            let malha = if qual == 0 && !peca.longe {
                commands.spawn((ChildOf(pe), Mesh3d(peca.malha.clone()), MeshMaterial3d(com_avesso(&peca.material)), pele, NotShadowCaster)).id()
            } else if qual == 1 && peca.longe == tem_longe {
                commands.spawn((ChildOf(pe), Mesh3d(peca.malha.clone()), MeshMaterial3d(molde.sombra.clone()), pele, RenderLayers::layer(CAMADA_DE_SOMBRA))).id()
            } else {
                continue;
            };
            if let Some(pesos) = peca.pesos(pe) {
                commands.entity(malha).insert(pesos);
            }
        }
    }

    // As mãos: de que lado fica a palma e em que eixo cada dedo se fecha, medidos no repouso.
    let mundo = repouso(molde);
    let onde = |i: usize| Vec3::from(mundo[i].translation);
    let descende = |de: usize, mut i: usize| {
        while let Some(p) = molde.nos[i].pai {
            if p == de {
                return true;
            }
            i = p;
        }
        false
    };
    let mut dedos: [Vec<Dedo>; 2] = default();
    let mut pega = Transform::IDENTITY;
    let mut bases = [Quat::IDENTITY; 2];
    for s in 0..2 {
        let mao = esqueleto.maos[s];
        let falanges: Vec<usize> = (0..molde.nos.len()).filter(|&i| descende(mao, i)).collect();
        let primeira = |parte: &str| falanges.iter().copied().find(|&i| molde.nos[i].nome.to_lowercase().contains(parte) && molde.nos[i].pai == Some(mao));
        let (Some(medio), Some(indicador), Some(minimo)) = (primeira("middle"), primeira("index"), primeira("pinky")) else {
            warn!("eu: mão sem dedos reconhecíveis; fica aberta");
            continue;
        };
        let lado = if s == 0 { 1.0 } else { -1.0 };
        let ao_longo = (onde(medio) - onde(mao)).normalize_or(Vec3::NEG_Y);
        let atraves = (onde(indicador) - onde(minimo)).normalize_or(Vec3::Z);
        let palma = ao_longo.cross(atraves).normalize_or(Vec3::X) * lado;
        let fechar = ao_longo.cross(palma);
        bases[s] = esqueleto.acerto * eixos_da_mao(s, ao_longo, palma);
        for &i in &falanges {
            let (_, rot, _) = mundo[i].to_scale_rotation_translation();
            let polegar = molde.nos[i].nome.to_lowercase().contains("thumb");
            // O polegar fecha de través, por cima dos outros dedos.
            let eixo = if polegar { rot.inverse() * (ao_longo * lado) } else { rot.inverse() * fechar };
            dedos[s].push(Dedo { junta: armacoes[0][i], repouso: molde.nos[i].local.rotation, eixo, polegar });
        }
        if s == 1 {
            let (escala, rot, _) = mundo[mao].to_scale_rotation_translation();
            let eixos = Mat3::from_cols(palma, atraves, palma.cross(atraves));
            let no_mundo = onde(mao) + ao_longo * 0.085 + palma * 0.032;
            pega = Transform {
                translation: mundo[mao].inverse().transform_point3(no_mundo),
                rotation: rot.inverse() * Quat::from_mat3(&eixos),
                scale: Vec3::splat(1.0 / escala.x.max(1e-3)),
            };
        }
    }
    let na_mao = commands
        .spawn((ChildOf(armacoes[0][esqueleto.maos[1]]), pega, Mesh3d(itens.malha(Item::Pedra)), MeshMaterial3d(materiais.liso.clone()), Visibility::Hidden))
        .id();
    let juntas = armacoes.map(|nos| esqueleto.elos.iter().map(|elo| nos[elo.no]).collect());
    commands.entity(raiz).insert(MeuCorpo {
        molde: indice,
        juntas,
        dedos,
        na_mao,
        mostrando: None,
        pega,
        base: bases,
        giro: [Quat::IDENTITY; 2],
        ciclo: 0.0,
        rapidez: 0.0,
        andado: 0.0,
        punho: [Vec3::ZERO; 2],
        uso: [0.0; 2],
        fecho: 0.0,
    });
    info!("eu: corpo de {nome} vestido");
}

type Ossos<'w, 's, 'a> = Query<'w, 's, &'a mut Transform, (With<Junta>, Without<Jogador>, Without<MeuCorpo>)>;

/// Do referencial do jogador (olhos na origem, direita, cima, frente do olhar) para o do modelo.
struct Olhar {
    olho: Vec3,
    cima: Vec3,
    frente: Vec3,
}

impl Olhar {
    fn novo(arfagem: f32, balanco: f32) -> Self {
        let (s, c) = arfagem.sin_cos();
        Self { olho: Vec3::new(0.0, ALTURA_OLHOS + balanco, RECUO), cima: Vec3::new(0.0, c, -s), frente: Vec3::new(0.0, s, c) }
    }

    /// `direita` para o lado da mão direita, que no modelo é -X.
    fn ponto(&self, direita: f32, cima: f32, frente: f32) -> Vec3 {
        self.olho + self.rumo(direita, cima, frente)
    }

    fn rumo(&self, direita: f32, cima: f32, frente: f32) -> Vec3 {
        Vec3::new(-direita, 0.0, 0.0) + self.cima * cima + self.frente * frente
    }
}

/// Os eixos de uma mão (palma, do mínimo ao indicador, e o terceiro) a partir de para onde
/// apontam os dedos e a palma. A esquerda é o espelho da direita.
fn eixos_da_mao(s: usize, dedos: Vec3, palma: Vec3) -> Quat {
    let dedos = dedos.normalize_or(Vec3::Z);
    let palma = (palma - dedos * palma.dot(dedos)).normalize_or(Vec3::Y);
    let atraves = dedos.cross(palma) * if s == 0 { -1.0 } else { 1.0 };
    Quat::from_mat3(&Mat3::from_cols(palma, atraves, palma.cross(atraves)))
}

/// Sobe de 0 a 1 em `ida`, fica, e volta a 0 a partir de `volta`.
fn vai_e_volta(t: f32, ida: f32, volta: f32) -> f32 {
    amaciar(t / ida) * (1.0 - amaciar((t - volta) / (1.0 - volta)))
}

/// Segue o jogador, anda com ele e move as mãos.
fn viver(
    tempo: Res<Time>,
    corpos: Res<Corpos>,
    maos: Res<Maos>,
    itens: Res<Itens>,
    jogador: Single<(&Jogador, &Transform)>,
    meu: Option<Single<(&mut MeuCorpo, &mut Transform), Without<Jogador>>>,
    mut ossos: Ossos,
    mut pecas: Query<(&mut Mesh3d, &mut Transform, &mut Visibility), (Without<Junta>, Without<Jogador>, Without<MeuCorpo>)>,
) {
    let Some(meu) = meu else { return };
    let (mut corpo, mut lugar) = meu.into_inner();
    let (jogador, camera) = jogador.into_inner();
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    if dt == 0.0 {
        return;
    }
    let esqueleto = &corpos.moldes[corpo.molde].esqueleto;
    let (sen, cos) = jogador.guinada.sin_cos();
    let frente = Vec3::new(-sen, 0.0, -cos);
    *lugar = Transform::from_translation(camera.translation.with_y(0.0) - frente * RECUO).with_rotation(Quat::from_rotation_y(jogador.guinada));

    // O passo acompanha o chão percorrido, como na gente da rua.
    let andou = (jogador.distancia - corpo.andado).clamp(0.0, 2.0);
    corpo.andado = jogador.distancia;
    corpo.rapidez += (andou / dt - corpo.rapidez) * (8.0 * dt).min(1.0);
    corpo.ciclo = (corpo.ciclo + andou / esqueleto.passada(corpo.rapidez).max(0.2)).rem_euclid(64.0);
    let animo = Animo { rapidez: corpo.rapidez, ciclo: corpo.ciclo, tempo: agora, semente: 0.7, ..default() };
    let mut pose = esqueleto.postura(&animo);
    // A sombra olha para onde o jogador olha.
    pose.cabeca = Quat::from_rotation_x(-jogador.arfagem * 0.8);

    // As mãos. O que se segura fica à vista, embaixo e à direita, e acompanha um pouco o olhar.
    let balanco = camera.translation.y - ALTURA_OLHOS;
    let olhar = Olhar::novo((jogador.arfagem * 0.75).clamp(-0.9, 0.5), balanco);
    let direto = Olhar::novo(jogador.arfagem, balanco);
    let passo = (corpo.ciclo * std::f32::consts::TAU).sin() * 0.012 * corpo.rapidez.min(3.0);
    let mut alvo: [Option<Vec3>; 2] = [None, maos.segura.map(|_| olhar.ponto(0.20, -0.20 + passo, 0.36))];
    let aperto = maos.segura.map_or(0.0, Item::aperto);
    let mut fecho = aperto;
    // Para onde apontam os dedos e a palma de cada mão. Quem segura mostra a peça: dedos
    // para a frente e para cima, palma virada para dentro (ou para cima, se a peça é de pousar).
    let pousada = maos.segura.is_some_and(|i| i.aperto() < 0.6);
    let segurando = if pousada { (olhar.rumo(-0.25, 0.30, 0.9), olhar.rumo(-0.45, 0.9, -0.2)) } else { (olhar.rumo(-0.20, 0.45, 0.85), olhar.rumo(-0.95, 0.25, -0.1)) };
    let mut vira: [(Vec3, Vec3); 2] = [segurando; 2];
    if let Some((gesto, t)) = maos.fase(agora) {
        let descanso = alvo[1].unwrap_or_else(|| esqueleto.punho(&pose, 1));
        match gesto {
            Gesto::Pegar(ponto) => {
                // Do mundo para o referencial do modelo, que olha para +Z.
                let no_corpo = lugar.rotation.inverse() * (ponto - lugar.translation);
                let no_modelo = Vec3::new(-no_corpo.x, no_corpo.y, -no_corpo.z);
                // O punho para um palmo antes: quem chega à peça são os dedos.
                let ate = no_modelo - (no_modelo - direto.olho).normalize_or(Vec3::Z) * 0.09;
                alvo[1] = Some(descanso.lerp(ate, vai_e_volta(t, 0.45, 0.6)));
                fecho = aperto.max(0.5) * amaciar((t - 0.35) / 0.2);
                // A mão vai de palma para baixo, dedos apontados à peça.
                let ate_la = (no_modelo - direto.olho).normalize_or(Vec3::Z);
                vira[1] = (ate_la + Vec3::Y * 0.25, Vec3::NEG_Y + ate_la * 0.4);
            }
            Gesto::Empurrar => {
                let ida = vai_e_volta(t, 0.35, 0.55);
                for (s, lado) in [(0, -1.0), (1, 1.0)] {
                    let de = alvo[s].unwrap_or_else(|| esqueleto.punho(&pose, s));
                    alvo[s] = Some(de.lerp(direto.ponto(lado * 0.17, -0.20, 0.30 + 0.30 * ida), amaciar(t / 0.2) * (1.0 - amaciar((t - 0.75) / 0.25))));
                    // Palmas para a frente, dedos para cima.
                    vira[s] = (direto.rumo(-lado * 0.15, 1.0, 0.25), direto.rumo(0.0, -0.2, 1.0));
                }
                fecho = 0.0;
            }
            Gesto::Comer => {
                // Três mordidas: a mão vai à boca e recua um pouco entre uma e outra.
                let morde = 0.5 + 0.5 * (t * 3.0 * std::f32::consts::TAU - PI * 0.5).sin();
                let boca = direto.ponto(0.03, -0.10 - 0.05 * (1.0 - morde), 0.10 + 0.07 * (1.0 - morde));
                alvo[1] = Some(descanso.lerp(boca, vai_e_volta(t, 0.2, 0.85)));
                vira[1] = (direto.rumo(-0.75, 0.55, 0.2), direto.rumo(-0.3, 0.3, -0.9));
            }
            Gesto::Atirar => {
                let atras = direto.ponto(0.30, 0.05, -0.12);
                let adiante = direto.ponto(0.12, -0.02, 0.62);
                let p = if t < 0.4 { descanso.lerp(atras, amaciar(t / 0.4)) } else { atras.lerp(adiante, amaciar((t - 0.4) / 0.25)) };
                alvo[1] = Some(p.lerp(descanso, amaciar((t - 0.75) / 0.25)));
                fecho = aperto * (1.0 - amaciar((t - 0.55) / 0.1));
                vira[1] = (direto.rumo(-0.1, 0.5, 0.85), direto.rumo(-0.3, -0.5, 0.8));
            }
            Gesto::Oferecer => {
                alvo[1] = Some(descanso.lerp(direto.ponto(0.10, -0.26, 0.52), vai_e_volta(t, 0.25, 0.8)));
                fecho = 0.25;
                vira[1] = (direto.rumo(-0.2, 0.1, 1.0), direto.rumo(-0.15, 1.0, 0.0));
            }
            Gesto::Golpe => {
                let no_alto = direto.ponto(0.26, 0.16, 0.20);
                let embaixo = direto.ponto(0.06, -0.30, 0.52);
                let p = if t < 0.3 { descanso.lerp(no_alto, amaciar(t / 0.3)) } else { no_alto.lerp(embaixo, amaciar((t - 0.3) / 0.15)) };
                alvo[1] = Some(p.lerp(descanso, amaciar((t - 0.7) / 0.3)));
                let desce = amaciar((t - 0.3) / 0.15) * (1.0 - amaciar((t - 0.7) / 0.3));
                vira[1] = (direto.rumo(-0.2, 0.9 - 1.3 * desce, 0.4 + 0.5 * desce), direto.rumo(-0.95, 0.1, -0.1));
            }
        }
    }
    for s in 0..2 {
        let solto = esqueleto.punho(&pose, s);
        let quer = alvo[s].unwrap_or(solto);
        if corpo.uso[s] < 0.01 {
            corpo.punho[s] = solto;
        }
        let pressa = 1.0 - (-16.0 * dt).exp();
        corpo.punho[s] = corpo.punho[s].lerp(quer, pressa);
        let uso = corpo.uso[s] + (f32::from(alvo[s].is_some()) - corpo.uso[s]) * (1.0 - (-10.0 * dt).exp());
        corpo.uso[s] = uso;
        let quer = eixos_da_mao(s, vira[s].0, vira[s].1) * corpo.base[s].inverse();
        corpo.giro[s] = if uso < 0.02 { quer } else { corpo.giro[s].slerp(quer, 1.0 - (-12.0 * dt).exp()) };
        if uso > 0.01 {
            let ponto = solto.lerp(corpo.punho[s], uso);
            esqueleto.alcancar(&mut pose, s, ponto);
            pose.mao[s] = Some((corpo.giro[s], amaciar(uso)));
        }
    }

    let mut locais = [Quat::IDENTITY; MAX_ELOS];
    let bacia = esqueleto.resolver(&pose, &mut locais);
    for armacao in &corpo.juntas {
        escrever_pose(esqueleto, &locais, bacia, armacao, &mut ossos);
    }

    // Os dedos da mão direita fecham em volta do que se segura; os da esquerda ficam soltos.
    corpo.fecho += (fecho - corpo.fecho) * (1.0 - (-18.0 * dt).exp());
    for (s, dedos) in corpo.dedos.iter().enumerate() {
        let aperto = if s == 1 { corpo.fecho } else { 0.12 };
        for dedo in dedos {
            let angulo = if dedo.polegar { 0.35 * aperto } else { 0.15 + 0.85 * aperto };
            if let Ok(mut osso) = ossos.get_mut(dedo.junta) {
                osso.rotation = dedo.repouso * Quat::from_axis_angle(dedo.eixo, angulo);
            }
        }
    }

    // A peça na mão.
    if corpo.mostrando != maos.segura {
        corpo.mostrando = maos.segura;
        if let Ok((mut malha, mut encaixe, mut visivel)) = pecas.get_mut(corpo.na_mao) {
            if let Some(item) = maos.segura {
                malha.0 = itens.malha(item);
                *encaixe = corpo.pega * item.encaixe();
            }
            *visivel = if maos.segura.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_gesto_tem_comeco_meio_e_fim() {
        let mut maos = Maos::default();
        assert!(!maos.ocupadas(0.0));
        maos.gesticular(Gesto::Comer, 10.0);
        let (gesto, t) = maos.fase(10.65).unwrap();
        assert_eq!(gesto, Gesto::Comer);
        assert!((t - 0.5).abs() < 0.01);
        assert!(!maos.ocupadas(11.4), "o gesto acaba sozinho");
        assert!(vai_e_volta(0.0, 0.3, 0.7) < 0.01 && vai_e_volta(0.5, 0.3, 0.7) > 0.99 && vai_e_volta(1.0, 0.3, 0.7) < 0.01);
    }

    #[test]
    fn toda_peca_tem_nome_e_malha() {
        let moldes = Moldes::novos();
        for item in Item::TODOS {
            assert!(item.malha(&moldes).count_vertices() > 0);
            assert_eq!(Item::de(&format!("{item:?}").to_lowercase()), Some(item));
            assert!(item.nome().starts_with("a ") || item.nome().starts_with("o "));
        }
    }
}
