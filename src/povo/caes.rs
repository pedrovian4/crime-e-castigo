//! Os cães de verdade (`assets/bichos/cao.glb` e `cao_longe.glb`): esqueleto, andaduras, pelo em
//! camadas e o humor no corpo. Sem os arquivos, ou com `--sem-corpos`, fica o de formas simples.
//!
//! O pelo vem pronto do Blender: cascas da pele numa malha só, presa aos mesmos ossos, com o recorte
//! de cada casca na cor de vértice. Aqui só se escolhe quem o veste: inteiro no cão mais próximo,
//! metade das cascas nos outros de perto, nenhum de longe.
//!
//! Os cinco portes saem do mesmo arquivo, esticando o corpo e trocando orelhas e rabo pelos ossos.

use std::{collections::HashMap, f32::consts::PI, time::Duration};

use bevy::{
    app::AnimationSystems,
    asset::io::file::FileAssetReader,
    gltf::{Gltf, GltfMaterialName},
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    world_serialization::{WorldAsset, WorldAssetRoot},
};

use crate::{
    atmosfera::clima::Clima,
    config::Config,
    jogo::{jogador::Jogador, vida::Fase},
    mundo::texturas::com_mipmaps,
    povo::bichos::{Cao, Gesto, Humor},
};

/// O pelo é o material comum, só que fora do pré-passe de profundidade. O pré-passe não conhece a cor
/// de vértice, tomaria cada casca por inteiriça e abriria buracos para o céu; e seria desenhar tudo
/// duas vezes. A malha já vem com as cascas de fora na frente, que tapam as de dentro.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
struct Cascas {}

impl MaterialExtension for Cascas {
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

type Pelo = ExtendedMaterial<StandardMaterial, Cascas>;

/// Até onde vai o modelo de perto, que é o único que tem pelo.
const PERTO: f32 = 9.0;
const FOLGA: f32 = 3.0;
/// Cães de perto ao mesmo tempo.
const MATILHA: usize = 3;
/// O pelo inteiro só no mais próximo, e só até aqui.
const PELUDO: f32 = 3.5;
const VISTO: f32 = 110.0;
const VIVO: f32 = 60.0;

/// Cores que multiplicam a pelagem clara do arquivo: ruivo, preto, cinza e palha.
const PELAGENS: [[f32; 3]; 4] = [[0.90, 0.52, 0.25], [0.20, 0.175, 0.16], [0.74, 0.71, 0.68], [1.0, 0.86, 0.62]];

/// O que faz de um cão outro cão, sobre o mesmo esqueleto e a mesma textura.
struct Porte {
    /// Largura, altura e comprimento do corpo inteiro. Estica a partir do chão: a pata continua nele.
    corpo: Vec3,
    /// O mesmo só na cabeça: largura, comprimento do focinho, altura.
    cabeca: Vec3,
    em_pe: bool,
    /// Quanto o rabo enrola para cima (negativo, cai) e o tamanho dele.
    enrola: f32,
    rabo: f32,
    /// Comprimento do pelo: baixa o alfa de todos os fios, e os mais curtos somem primeiro.
    pelo: f32,
}

const PORTES: [Porte; 5] = [
    // Vira-lata de pelo áspero, como sai do arquivo.
    Porte { corpo: Vec3::ONE, cabeca: Vec3::ONE, em_pe: false, enrola: 0.0, rabo: 1.0, pelo: 1.0 },
    // Laika: curto, orelha em pé, rabo enrolado no lombo.
    Porte { corpo: Vec3::new(1.0, 1.0, 0.92), cabeca: Vec3::new(1.03, 0.93, 1.03), em_pe: true, enrola: 0.62, rabo: 0.95, pelo: 1.0 },
    // Magro de perna comprida, pelo curto.
    Porte { corpo: Vec3::new(0.82, 1.10, 1.0), cabeca: Vec3::new(0.98, 1.08, 0.90), em_pe: false, enrola: -0.16, rabo: 1.05, pelo: 0.76 },
    // Baixo e comprido, de cabeça grande.
    Porte { corpo: Vec3::new(1.02, 0.80, 1.03), cabeca: Vec3::new(1.06, 1.02, 1.16), em_pe: false, enrola: 0.12, rabo: 0.85, pelo: 0.90 },
    // De guarda: alto, orelha em pé, rabo caído.
    Porte { corpo: Vec3::new(0.96, 1.07, 1.07), cabeca: Vec3::new(1.0, 1.05, 0.96), em_pe: true, enrola: -0.24, rabo: 1.05, pelo: 0.88 },
];

fn porte(numero: usize) -> usize {
    numero % PORTES.len()
}

/// Cor, brilho e recorte da pelagem, conforme o porte e a chuva. Pelo molhado escurece, brilha e murcha.
fn tinta(numero: usize, molhado: f32) -> (Color, f32, f32) {
    let [r, g, b] = PELAGENS[numero % PELAGENS.len()].map(|v| v * (1.0 - 0.48 * molhado));
    (Color::linear_rgb(r, g, b).with_alpha(PORTES[porte(numero)].pelo * (1.0 - 0.07 * molhado)), 0.78 - 0.20 * molhado, 0.3 + 0.08 * molhado)
}

fn tingir(material: &mut StandardMaterial, numero: usize, molhado: f32) {
    (material.base_color, material.perceptual_roughness, material.reflectance) = tinta(numero, molhado);
}

const ANDAR: usize = 0;
const TROTE: usize = 1;
const GALOPE: usize = 2;
const PARADO: usize = 3;
const SENTADO: usize = 4;
const CHEIRAR: usize = 5;
const COCAR: usize = 6;
const DEITADO: usize = 7;
const SACUDIR: usize = 8;
const CLIPES: [&str; 9] = ["andar", "trote", "galope", "parado", "sentado", "cheirar", "cocar", "deitado", "sacudir"];
/// Metros por segundo de cada clipe em tempo normal: passada dividida pela duração (ver `ficha_cao.py`).
const RAPIDEZ: [f32; 3] = [0.66 / 0.700, 0.98 / 0.4667, 1.75 / 0.3667];

struct Molde {
    cena: Handle<WorldAsset>,
    grafo: Handle<AnimationGraph>,
    clipes: [AnimationNodeIndex; CLIPES.len()],
}

#[derive(Resource, Default)]
pub struct Canil {
    arquivos: Option<[Handle<Gltf>; 2]>,
    /// Perto e longe, quando os dois arquivos acabam de carregar.
    moldes: Option<[Molde; 2]>,
    /// Por material do arquivo e número do cão.
    tintas: HashMap<(AssetId<StandardMaterial>, usize), Handle<StandardMaterial>>,
    pelos: HashMap<usize, Handle<Pelo>>,
    imagens: HashMap<AssetId<Image>, Handle<Image>>,
    de_perto: HashMap<Entity, Entity>,
    /// Quanto da chuva as tintas já mostram.
    molhado: f32,
}

impl Canil {
    /// Há cão de verdade? Quem solta os bichos pergunta antes de desenhar o seu.
    pub fn ativo(&self) -> bool {
        self.arquivos.is_some()
    }
}

/// Ossos que o humor mexe por cima do clipe.
const OSSOS: [&str; 12] =
    ["pescoco1", "pescoco2", "cabeca", "mandibula", "orelha_l", "orelha_r", "cauda1", "cauda2", "cauda3", "cauda4", "orelha_pe_l", "orelha_pe_r"];

/// Tamanho de cada osso de `OSSOS` num porte. O par de orelhas que não se usa encolhe para dentro do crânio.
fn tamanhos(p: &Porte) -> [Vec3; 12] {
    let (caida, em_pe) = if p.em_pe { (0.02, 1.0) } else { (1.0, 0.02) };
    let mut t = [Vec3::ONE; 12];
    t[2] = p.cabeca;
    (t[4], t[5], t[10], t[11]) = (Vec3::splat(caida), Vec3::splat(caida), Vec3::splat(em_pe), Vec3::splat(em_pe));
    t[6] = Vec3::splat(p.rabo);
    t
}

#[derive(Component)]
struct Corpo {
    cao: Entity,
    de_perto: bool,
    /// Número do cão: dá a cor e o porte.
    numero: usize,
    animador: Option<Entity>,
    andadura: usize,
    parado: bool,
    ossos: [Option<Entity>; 12],
    /// Pelo inteiro e pelo ralo.
    pelos: [Option<Entity>; 2],
}

/// Cão que já recebeu o corpo de longe.
#[derive(Component)]
struct Vestido;

/// O que o corpo diz agora. Vai atrás do humor aos poucos.
#[derive(Component, Clone, Copy, Default, Debug)]
pub(crate) struct Expressao {
    /// Rabo: -1 entre as pernas, 0 solto, 1 erguido.
    rabo: f32,
    /// Quanto e quão depressa abana.
    abano: f32,
    /// Orelhas: -1 coladas para trás, 1 para a frente.
    orelha: f32,
    boca: f32,
    /// Cabeça: positivo ergue, negativo procura cheiro no chão.
    cabeca: f32,
    /// Para onde olha, à esquerda e acima, em radianos.
    olhar: Vec2,
}

impl Expressao {
    /// O alvo de cada humor. `ofega` é de 0 a 1; `fareja`, se há tempo e sossego para o chão.
    fn de(humor: Humor, ofega: f32, fareja: bool) -> Self {
        let e = Self::default();
        match humor {
            Humor::Vagando | Humor::Parado if fareja => Self { rabo: 0.15, cabeca: -1.0, orelha: 0.1, ..e },
            Humor::Vagando | Humor::Parado => Self { rabo: 0.1, abano: 0.12, boca: 0.3 * ofega, ..e },
            Humor::Seguindo => Self { rabo: 0.55, abano: 1.0, orelha: -0.25, boca: 0.25 + 0.5 * ofega, cabeca: 0.2, ..e },
            Humor::Latindo => Self { rabo: 0.9, abano: 0.1, orelha: 0.8, cabeca: 0.15, ..e },
            Humor::Fugindo => Self { rabo: -1.0, orelha: -1.0, cabeca: -0.25, boca: 0.2, ..e },
        }
    }

    /// Aproxima do alvo; o mesmo a 30 ou a 90 quadros por segundo.
    fn rumo_a(&mut self, alvo: Self, dt: f32) {
        let q = 1.0 - (-6.0 * dt).exp();
        for (a, b) in [
            (&mut self.rabo, alvo.rabo),
            (&mut self.abano, alvo.abano),
            (&mut self.orelha, alvo.orelha),
            (&mut self.boca, alvo.boca),
            (&mut self.cabeca, alvo.cabeca),
            (&mut self.olhar.x, alvo.olhar.x),
            (&mut self.olhar.y, alvo.olhar.y),
        ] {
            *a += (b - *a) * q;
        }
    }

    /// Giros (em x: dobra; em z: para o lado) de cada osso de `OSSOS`, somados aos do clipe.
    /// `latido` vai de 1, no instante do latido, a 0.
    fn giros(&self, agora: f32, latido: f32, enrola: f32) -> [Vec2; 12] {
        let onda = |i: f32| (agora * (9.0 + 14.0 * self.abano) - 0.55 * i).sin() * self.abano;
        let ergue = 0.35 * self.cabeca.max(0.0) + 0.62 * self.cabeca.min(0.0) + self.olhar.y * 0.4 + 0.10 * latido;
        let vira = -self.olhar.x;
        let arfa = (agora * 21.0).sin() * 0.07 * self.boca;
        // O rabo baixa por inteiro, e a ponta entra para baixo da barriga.
        let (base, ponta) = if self.rabo < 0.0 { (1.25 * self.rabo, 0.55 * self.rabo) } else { (0.55 * self.rabo, 0.25 * self.rabo) };
        // Com medo, até o rabo enrolado desce.
        let enrola = enrola * (1.0 + self.rabo.min(0.0));
        let orelha_pe = Vec2::new(0.95 * self.orelha.min(0.0) + 0.18 * self.orelha.max(0.0), 0.0);
        [
            Vec2::new(-ergue, 0.25 * vira),
            Vec2::new(-ergue, 0.35 * vira),
            Vec2::new(-0.5 * ergue, 0.40 * vira),
            Vec2::new(0.42 * self.boca + arfa + 0.55 * latido, 0.0),
            Vec2::new(-0.45 * self.orelha, 0.0),
            Vec2::new(-0.45 * self.orelha, 0.0),
            Vec2::new(base + enrola, 0.42 * onda(0.0)),
            Vec2::new(ponta + enrola, 0.30 * onda(1.0)),
            Vec2::new(ponta + 0.9 * enrola, 0.26 * onda(2.0)),
            Vec2::new(ponta + 0.7 * enrola, 0.24 * onda(3.0)),
            orelha_pe,
            orelha_pe,
        ]
    }
}

/// Que pose o cão parado há `quieto` segundos toma. Senta antes de se coçar e de deitar.
fn repouso(gesto: Gesto, quieto: f32) -> usize {
    match gesto {
        Gesto::Sacudir if quieto < 1.3 => SACUDIR,
        Gesto::Cheirar => CHEIRAR,
        Gesto::Cocar if (1.6..5.6).contains(&quieto) => COCAR,
        Gesto::Cocar if quieto > 0.6 => SENTADO,
        Gesto::Deitar if quieto > 1.8 => DEITADO,
        Gesto::Deitar if quieto > 0.6 => SENTADO,
        _ if quieto > 3.0 => SENTADO,
        _ => PARADO,
    }
}

/// Que clipe toca a esta velocidade (de cão de tamanho normal), com folga para não ficar trocando.
fn andadura(atual: usize, veloz: f32, descanso: usize) -> (usize, f32) {
    // Quem já está na andadura mais rápida só desce dela um pouco abaixo do limite.
    let limite = |acima: usize, v: f32| if atual <= GALOPE && atual >= acima { v * 0.85 } else { v };
    let qual = if veloz < limite(ANDAR, 0.14) {
        descanso
    } else if veloz < limite(TROTE, 1.45) {
        ANDAR
    } else if veloz < limite(GALOPE, 3.5) {
        TROTE
    } else {
        GALOPE
    };
    (qual, if qual <= GALOPE { (veloz / RAPIDEZ[qual]).clamp(0.35, 1.7) } else { 1.0 })
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Pelo>::default())
        .init_resource::<Canil>()
        .add_systems(PreStartup, procurar)
        .add_systems(Update, (adotar, vestir, correr, molhar).chain().after(Fase::Bichos))
        .add_systems(PostUpdate, expressar.after(AnimationSystems).before(TransformSystems::Propagate));
}

fn procurar(config: Res<Config>, servidor: Res<AssetServer>, mut canil: ResMut<Canil>) {
    let pasta = FileAssetReader::get_base_path().join("assets/bichos");
    if !config.corpos || !["cao.glb", "cao_longe.glb"].iter().all(|nome| pasta.join(nome).is_file()) {
        return;
    }
    canil.arquivos = Some([servidor.load("bichos/cao.glb"), servidor.load("bichos/cao_longe.glb")]);
}

/// Dá o corpo de longe a cada cão e, aos mais próximos do jogador, o de perto.
fn adotar(
    mut commands: Commands,
    mut canil: ResMut<Canil>,
    gltfs: Res<Assets<Gltf>>,
    mut grafos: ResMut<Assets<AnimationGraph>>,
    camera: Single<&GlobalTransform, With<Camera3d>>,
    novos: Query<(Entity, &Cao), Without<Vestido>>,
    caes: Query<(Entity, &Cao, &Transform), With<Vestido>>,
) {
    let Some(arquivos) = canil.arquivos.clone() else { return };
    if canil.moldes.is_none() {
        let (Some(perto), Some(longe)) = (gltfs.get(&arquivos[0]), gltfs.get(&arquivos[1])) else { return };
        let mut montar = |gltf: &Gltf| -> Option<Molde> {
            let clipes = CLIPES.iter().map(|nome| gltf.named_animations.get(*nome).cloned()).collect::<Option<Vec<_>>>()?;
            let (grafo, nos) = AnimationGraph::from_clips(clipes);
            Some(Molde { cena: gltf.scenes.first()?.clone(), grafo: grafos.add(grafo), clipes: nos.try_into().ok()? })
        };
        let (Some(perto), Some(longe)) = (montar(perto), montar(longe)) else {
            error!("assets/bichos: cão sem cena ou sem os clipes {CLIPES:?}");
            canil.arquivos = None;
            return;
        };
        canil.moldes = Some([perto, longe]);
    }
    let Some(cenas) = canil.moldes.as_ref().map(|m| [m[0].cena.clone(), m[1].cena.clone()]) else { return };
    let corpo = |cao: Entity, c: &Cao, de_perto: bool| {
        (
            ChildOf(cao),
            WorldAssetRoot(cenas[usize::from(!de_perto)].clone()),
            // O modelo olha para +Z e o cão anda para -Z.
            Transform::from_rotation(Quat::from_rotation_y(PI)).with_scale(PORTES[porte(c.pelagem)].corpo),
            Visibility::Hidden,
            Corpo { cao, de_perto, numero: c.pelagem, animador: None, andadura: PARADO, parado: false, ossos: [None; 12], pelos: [None; 2] },
        )
    };
    for (cao, c) in &novos {
        commands.spawn(corpo(cao, c, false));
        commands.entity(cao).insert((Vestido, Expressao::default()));
    }
    let olho = camera.translation();
    for (cao, c, lugar) in &caes {
        let d = lugar.translation.distance(olho);
        let tem = canil.de_perto.contains_key(&cao);
        if d < PERTO && !tem && canil.de_perto.len() < MATILHA {
            let novo = commands.spawn(corpo(cao, c, true)).id();
            canil.de_perto.insert(cao, novo);
        } else if d > PERTO + FOLGA && let Some(velho) = canil.de_perto.remove(&cao) {
            commands.entity(velho).despawn();
        }
    }
}

/// Quando a cena acaba de nascer: liga os clipes, acha os ossos e o pelo, tinge e dá mipmaps.
fn vestir(
    mut commands: Commands,
    mut canil: ResMut<Canil>,
    mut materiais: ResMut<Assets<StandardMaterial>>,
    mut pelos: ResMut<Assets<Pelo>>,
    mut imagens: ResMut<Assets<Image>>,
    pais: Query<&ChildOf>,
    mut corpos: Query<&mut Corpo>,
    mut animadores: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
    nomes: Query<(Entity, &Name), Added<Name>>,
    pecas: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
) {
    let dono = |mut de: Entity, corpos: &Query<&mut Corpo>| {
        for _ in 0..16 {
            if corpos.contains(de) {
                return Some(de);
            }
            de = pais.get(de).ok()?.parent();
        }
        None
    };
    for (entidade, mut animador) in &mut animadores {
        let Some(quem) = dono(entidade, &corpos) else { continue };
        let Ok(mut corpo) = corpos.get_mut(quem) else { continue };
        let Some(molde) = canil.moldes.as_ref().map(|m| &m[usize::from(!corpo.de_perto)]) else { continue };
        let mut passagens = AnimationTransitions::new();
        passagens.play(&mut animador, molde.clipes[PARADO], Duration::ZERO).repeat().seek_to(quem.index_u32() as f32 * 0.37 % 6.0);
        commands.entity(entidade).insert((AnimationGraphHandle(molde.grafo.clone()), passagens));
        (corpo.animador, corpo.andadura) = (Some(entidade), PARADO);
    }
    for (entidade, nome) in &nomes {
        let (osso, pelo) = (OSSOS.iter().position(|o| *o == nome.as_str()), ["pelo", "pelo_ralo"].iter().position(|p| *p == nome.as_str()));
        if osso.is_none() && pelo.is_none() {
            continue;
        }
        let Some(mut corpo) = dono(entidade, &corpos).and_then(|quem| corpos.get_mut(quem).ok()) else { continue };
        if let Some(i) = osso {
            corpo.ossos[i] = Some(entidade);
        }
        if let Some(i) = pelo {
            corpo.pelos[i] = Some(entidade);
            commands.entity(entidade).insert(Visibility::Hidden);
        }
    }
    for (entidade, nome, material) in &pecas {
        let Some(corpo) = dono(entidade, &corpos).and_then(|quem| corpos.get(quem).ok()) else { continue };
        let pelo = nome.0 == "pelo";
        if pelo {
            // A sombra do corpo basta, e poupa desenhar as cascas em cada cascata.
            commands.entity(entidade).insert(NotShadowCaster);
        }
        if !pelo && nome.0 != "pelagem" {
            continue;
        }
        let numero = corpo.numero;
        let mut preparar = |canil: &mut Canil| {
            let mut tingido = materiais.get(material.id()).cloned()?;
            tingir(&mut tingido, numero, canil.molhado);
            for mapa in [&mut tingido.base_color_texture, &mut tingido.normal_map_texture, &mut tingido.metallic_roughness_texture] {
                let Some(textura) = mapa else { continue };
                let feita = match canil.imagens.get(&textura.id()) {
                    Some(feita) => Some(feita.clone()),
                    None => imagens.get(textura.id()).and_then(|i| com_mipmaps(i, pelo.then_some(190))).map(|i| imagens.add(i)),
                };
                if let Some(feita) = feita {
                    canil.imagens.insert(textura.id(), feita.clone());
                    *textura = feita;
                }
            }
            Some(tingido)
        };
        if pelo {
            let tinta = match canil.pelos.get(&numero) {
                Some(tinta) => tinta.clone(),
                None => {
                    let Some(base) = preparar(&mut canil) else { continue };
                    let tinta = pelos.add(Pelo { base, extension: Cascas {} });
                    canil.pelos.insert(numero, tinta.clone());
                    tinta
                }
            };
            commands.entity(entidade).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(tinta));
            continue;
        }
        let chave = (material.id(), numero);
        let tinta = match canil.tintas.get(&chave) {
            Some(tinta) => tinta.clone(),
            None => {
                let Some(tingido) = preparar(&mut canil) else { continue };
                let tinta = materiais.add(tingido);
                canil.tintas.insert(chave, tinta.clone());
                tinta
            }
        };
        commands.entity(entidade).insert(MeshMaterial3d(tinta));
    }
}

/// A chuva pesa no pelo. As tintas só mudam em degraus que não se notam, para não reenviá-las a cada quadro.
fn molhar(clima: Res<Clima>, mut canil: ResMut<Canil>, mut materiais: ResMut<Assets<StandardMaterial>>, mut pelos: ResMut<Assets<Pelo>>) {
    if (clima.molhado - canil.molhado).abs() < 0.03 {
        return;
    }
    canil.molhado = clima.molhado;
    for ((_, numero), tinta) in &canil.tintas {
        if let Some(mut m) = materiais.get_mut(tinta) {
            tingir(&mut m, *numero, clima.molhado);
        }
    }
    for (numero, tinta) in &canil.pelos {
        if let Some(mut m) = pelos.get_mut(tinta) {
            tingir(&mut m.base, *numero, clima.molhado);
        }
    }
}

/// Escolhe quem aparece, quem veste o pelo e a andadura pela velocidade.
fn correr(
    camera: Single<&GlobalTransform, With<Camera3d>>,
    canil: Res<Canil>,
    caes: Query<(&Cao, &Transform), Without<Corpo>>,
    mut corpos: Query<(&mut Corpo, &mut Visibility)>,
    mut pelos: Query<&mut Visibility, Without<Corpo>>,
    mut animadores: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(moldes) = canil.moldes.as_ref() else { return };
    let olho = camera.translation();
    let longe = |cao: Entity| caes.get(cao).map_or(f32::MAX, |(_, t)| t.translation.distance(olho));
    let prontos: Vec<Entity> = corpos.iter().filter(|(c, _)| c.de_perto && c.animador.is_some()).map(|(c, _)| c.cao).collect();
    let primeiro = prontos.iter().copied().min_by(|a, b| longe(*a).total_cmp(&longe(*b)));
    for (mut corpo, mut visivel) in &mut corpos {
        let Ok((cao, lugar)) = caes.get(corpo.cao) else { continue };
        let d = lugar.translation.distance(olho);
        let de_perto = prontos.contains(&corpo.cao);
        let aparece = corpo.animador.is_some() && d < VISTO && corpo.de_perto == de_perto;
        visivel.set_if_neq(if aparece { Visibility::Inherited } else { Visibility::Hidden });
        let inteiro = d < PELUDO && primeiro == Some(corpo.cao);
        for (pelo, veste) in corpo.pelos.iter().zip([inteiro, !inteiro && d < PERTO]) {
            if let Some(mut v) = pelo.and_then(|p| pelos.get_mut(p).ok()) {
                v.set_if_neq(if veste { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        let Some((mut animador, mut passagens)) = corpo.animador.and_then(|a| animadores.get_mut(a).ok()) else { continue };
        let parado = !aparece || d > VIVO;
        if parado != corpo.parado {
            corpo.parado = parado;
            if parado { animador.pause_all() } else { animador.resume_all() };
        }
        if parado {
            continue;
        }
        let (qual, compasso) = andadura(
            corpo.andadura,
            cao.veloz / (lugar.scale.x * PORTES[porte(corpo.numero)].corpo.z),
            if cao.humor == Humor::Latindo { PARADO } else { repouso(cao.gesto, cao.quieto) },
        );
        let clipes = &moldes[usize::from(!corpo.de_perto)].clipes;
        if qual != corpo.andadura {
            // Sentar e levantar levam mais tempo que mudar o passo.
            let passagem = match (corpo.andadura, qual) {
                (_, SACUDIR) => 120,
                (DEITADO, _) | (_, DEITADO) => 700,
                (SENTADO.., _) | (_, SENTADO..) => 450,
                _ => 180,
            };
            corpo.andadura = qual;
            passagens.play(&mut animador, clipes[qual], Duration::from_millis(passagem)).repeat();
        }
        if let Some(tocando) = animador.animation_mut(clipes[qual]) {
            tocando.set_speed(compasso);
        }
    }
}

/// Rabo, orelhas, boca e cabeça, por cima da pose que o clipe acabou de dar.
fn expressar(
    tempo: Res<Time>,
    jogador: Single<&Transform, (With<Jogador>, Without<Corpo>, Without<Cao>)>,
    mut caes: Query<(&Cao, &Transform, &mut Expressao), Without<Corpo>>,
    corpos: Query<&Corpo>,
    mut ossos: Query<&mut Transform, (Without<Corpo>, Without<Cao>, Without<Jogador>)>,
) {
    let (dt, agora) = (tempo.delta_secs(), tempo.elapsed_secs());
    if dt == 0.0 {
        return;
    }
    for corpo in &corpos {
        if corpo.parado || corpo.animador.is_none() {
            continue;
        }
        let Ok((cao, lugar, mut expressao)) = caes.get_mut(corpo.cao) else { continue };
        let ate = jogador.translation - (lugar.translation + Vec3::Y * 0.55);
        let d = ate.length();
        // Farejando, se coçando ou se sacudindo, a cabeça é do clipe.
        let ocupado = matches!(corpo.andadura, CHEIRAR | COCAR | SACUDIR);
        let porte = &PORTES[porte(corpo.numero)];
        let interessa = !ocupado && d < 6.0 && cao.humor != Humor::Fugindo && cao.petisco.is_none();
        let fareja = !interessa && !ocupado && corpo.andadura <= PARADO && (agora * 0.35 + corpo.numero as f32 * 1.7 + cao.casa.x).sin() > 0.2;
        let mut alvo = Expressao::de(cao.humor, (cao.veloz / 3.0).min(1.0), fareja);
        if interessa {
            let v = lugar.rotation.inverse() * ate;
            let lado = f32::atan2(-v.x, -v.z);
            // Atrás dele, desiste de torcer o pescoço.
            if lado.abs() < 2.2 {
                alvo.olhar = Vec2::new(lado.clamp(-1.25, 1.25), f32::atan2(v.y, v.xz().length()).clamp(-0.4, 0.9));
            }
        }
        expressao.rumo_a(alvo, dt);
        let latido = (1.0 - (agora - cao.latiu) / 0.22).clamp(0.0, 1.0);
        // Sentado ou deitado, o rabo descansa no chão: não enrola.
        let enrola = if matches!(corpo.andadura, SENTADO | COCAR | DEITADO) { 0.0 } else { porte.enrola };
        let giros = expressao.giros(agora + corpo.numero as f32, latido, enrola);
        for ((osso, giro), tamanho) in corpo.ossos.iter().zip(giros).zip(tamanhos(porte)) {
            if let Some(mut t) = osso.and_then(|o| ossos.get_mut(o).ok()) {
                t.rotation = t.rotation * Quat::from_rotation_x(giro.x) * Quat::from_rotation_z(giro.y);
                t.scale = tamanho;
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_andadura_segue_a_velocidade_sem_ficar_trocando() {
        assert_eq!(andadura(PARADO, 0.0, PARADO).0, PARADO);
        assert_eq!(andadura(PARADO, 0.0, SENTADO).0, SENTADO);
        assert_eq!(andadura(DEITADO, 0.9, DEITADO).0, ANDAR);
        assert_eq!(andadura(ANDAR, 2.0, PARADO).0, TROTE);
        assert_eq!(andadura(TROTE, 5.4, PARADO).0, GALOPE);
        // Oscilar em volta do limite não troca de clipe a cada quadro.
        let (mut atual, mut trocas) = (ANDAR, 0);
        for i in 0..200 {
            let novo = andadura(atual, 1.45 + if i % 2 == 0 { 0.05 } else { -0.05 }, PARADO).0;
            trocas += usize::from(novo != atual);
            atual = novo;
        }
        assert_eq!(trocas, 1);
    }

    #[test]
    fn a_pata_nao_patina_nas_velocidades_do_jogo() {
        for veloz in [0.4, 1.0, 1.4, 2.0, 2.6, 3.4, 4.6, 5.6] {
            let (qual, compasso) = andadura(PARADO, veloz, PARADO);
            assert!((RAPIDEZ[qual] * compasso - veloz).abs() < 0.01, "{veloz} m/s patina no clipe {qual}");
        }
    }

    #[test]
    fn a_expressao_chega_igual_em_qualquer_ritmo_de_quadros() {
        let alvo = Expressao::de(Humor::Fugindo, 0.0, false);
        let chega = |fps: usize| {
            let mut e = Expressao::default();
            (0..fps / 2).for_each(|_| e.rumo_a(alvo, 1.0 / fps as f32));
            e.rabo
        };
        assert!((chega(30) - chega(90)).abs() < 1e-3);
        assert!(chega(60) < -0.9);
    }

    #[test]
    fn o_medo_baixa_o_rabo_e_a_alegria_ergue() {
        let base = |h| Expressao::de(h, 0.0, false).giros(0.0, 0.0, 0.0)[6].x;
        assert!(base(Humor::Fugindo) < -1.0 && base(Humor::Seguindo) > 0.2 && base(Humor::Latindo) > base(Humor::Seguindo));
    }

    #[test]
    fn deitar_e_se_cocar_passam_por_sentar() {
        for (gesto, fim) in [(Gesto::Deitar, DEITADO), (Gesto::Cocar, COCAR)] {
            let mut poses: Vec<usize> = (0..50).map(|i| repouso(gesto, i as f32 * 0.1)).collect();
            poses.dedup();
            assert_eq!(poses, [PARADO, SENTADO, fim]);
        }
        assert_eq!((repouso(Gesto::Sacudir, 0.5), repouso(Gesto::Sacudir, 2.0)), (SACUDIR, PARADO));
    }

    #[test]
    fn a_chuva_escurece_e_murcha_o_pelo_sem_sumir_com_ele() {
        for numero in 0..20 {
            let (seco, molhado) = (tinta(numero, 0.0), tinta(numero, 1.0));
            assert!(molhado.0.to_linear().red < seco.0.to_linear().red && molhado.1 < seco.1);
            // Abaixo de 0,5 o recorte apagaria até a raiz do fio mais alto.
            assert!(molhado.0.alpha() > 0.68, "cão {numero}: {}", molhado.0.alpha());
        }
    }

    #[test]
    fn cada_porte_mostra_um_so_par_de_orelhas() {
        for p in &PORTES {
            let t = tamanhos(p);
            assert_eq!((t[4].x > 0.5, t[10].x > 0.5), (!p.em_pe, p.em_pe));
        }
    }
}
