//! O cavalo de praça de verdade (`assets/bichos/cavalo.glb` e `cavalo_longe.glb`): esqueleto,
//! pelagem tingida e três andaduras, tocadas conforme o coche anda. Sem os arquivos, ou com
//! `--sem-corpos`, fica o cavalo de formas simples de `gente.rs`.

use std::{collections::HashMap, f32::consts::PI, time::Duration};

use bevy::{
    asset::io::file::FileAssetReader,
    gltf::{Gltf, GltfMaterialName},
    prelude::*,
    world_serialization::{WorldAsset, WorldAssetRoot},
};

use crate::{povo::bichos::Coche, config::Config, jogo::vida::Fase};

/// O modelo de perto serve até uns quinze metros; daí em diante entra o de longe.
const PERTO: f32 = 16.0;
/// O de perto só é desfeito bem depois, para não ficar nascendo e sumindo na fronteira.
const FOLGA: f32 = 14.0;
const VISTO: f32 = 240.0;
/// Além disto a passada congela: ninguém vê, e são trinta e seis ossos a menos por cavalo.
const VIVO: f32 = 130.0;
/// Onde os cascos traseiros pisam, no referencial do coche: é em torno deles que o cavalo empina.
const TRASEIROS: Vec3 = Vec3::new(0.0, 0.0, 0.80);

/// Cor que multiplica a pelagem clara do arquivo, e a da crina: castanho, preto, tordilho, baio.
const PELAGENS: [([f32; 3], [f32; 3]); 4] = [
    ([0.36, 0.20, 0.11], [0.26, 0.19, 0.15]),
    ([0.10, 0.09, 0.09], [0.13, 0.13, 0.13]),
    ([0.80, 0.78, 0.74], [0.92, 0.92, 0.92]),
    ([0.46, 0.25, 0.13], [0.10, 0.09, 0.08]),
];

const ANDAR: usize = 0;
const TROTE: usize = 1;
const PARADO: usize = 2;
/// Metros por segundo de cada clipe em tempo normal (medidos nos arquivos, ver LEIA.md).
const RAPIDEZ: [f32; 3] = [1.36, 3.11, 1.0];

struct Montaria {
    cena: Handle<WorldAsset>,
    grafo: Handle<AnimationGraph>,
    clipes: [AnimationNodeIndex; 3],
}

#[derive(Resource, Default)]
pub struct Cavalaria {
    arquivos: Option<[Handle<Gltf>; 2]>,
    /// Perto e longe, quando os dois arquivos acabam de carregar.
    montarias: Option<[Montaria; 2]>,
    tintas: HashMap<(AssetId<StandardMaterial>, usize), Handle<StandardMaterial>>,
    /// O cavalo de perto de cada coche que tem um.
    de_perto: HashMap<Entity, Entity>,
}

impl Cavalaria {
    /// Há cavalo de verdade para atrelar? Quem monta o coche pergunta antes de desenhar o seu.
    pub fn ativa(&self) -> bool {
        self.arquivos.is_some()
    }
}

/// Um cavalo atrelado a um coche. O de longe nasce com o coche; o de perto, quando se chega.
#[derive(Component)]
struct Cavalo {
    coche: Entity,
    de_perto: bool,
    pelagem: usize,
    /// Quem toca os clipes, depois que a cena acaba de nascer.
    animador: Option<Entity>,
    andadura: usize,
    parado: bool,
}

/// Coche que já recebeu o cavalo de longe.
#[derive(Component)]
struct Atrelado;

pub fn plugin(app: &mut App) {
    app.init_resource::<Cavalaria>()
        .add_systems(PreStartup, procurar)
        .add_systems(Update, (atrelar, vestir, cavalgar).chain().after(Fase::Bichos));
}

fn procurar(config: Res<Config>, servidor: Res<AssetServer>, mut cavalaria: ResMut<Cavalaria>) {
    let pasta = FileAssetReader::get_base_path().join("assets/bichos");
    if !config.corpos || !["cavalo.glb", "cavalo_longe.glb"].iter().all(|nome| pasta.join(nome).is_file()) {
        return;
    }
    cavalaria.arquivos = Some([servidor.load("bichos/cavalo.glb"), servidor.load("bichos/cavalo_longe.glb")]);
}

/// Dá o cavalo de longe a cada coche e, a quem está perto do jogador, o de perto.
fn atrelar(
    mut commands: Commands,
    mut cavalaria: ResMut<Cavalaria>,
    gltfs: Res<Assets<Gltf>>,
    mut grafos: ResMut<Assets<AnimationGraph>>,
    camera: Single<&GlobalTransform, With<Camera3d>>,
    novos: Query<(Entity, &Coche), Without<Atrelado>>,
    coches: Query<(Entity, &Coche, &GlobalTransform), With<Atrelado>>,
) {
    let Some(arquivos) = cavalaria.arquivos.clone() else { return };
    if cavalaria.montarias.is_none() {
        let (Some(perto), Some(longe)) = (gltfs.get(&arquivos[0]), gltfs.get(&arquivos[1])) else { return };
        let mut montar = |gltf: &Gltf| -> Option<Montaria> {
            let clipe = |nome: &str| gltf.named_animations.get(nome).cloned();
            let (grafo, nos) = AnimationGraph::from_clips([clipe("andar")?, clipe("trote")?, clipe("parado")?]);
            Some(Montaria { cena: gltf.scenes.first()?.clone(), grafo: grafos.add(grafo), clipes: [nos[0], nos[1], nos[2]] })
        };
        let (Some(perto), Some(longe)) = (montar(perto), montar(longe)) else {
            warn!("assets/bichos: cavalo sem cena ou sem os clipes andar, trote e parado; fica o de formas simples");
            cavalaria.arquivos = None;
            return;
        };
        cavalaria.montarias = Some([perto, longe]);
    }
    let Some(cenas) = cavalaria.montarias.as_ref().map(|m| [m[0].cena.clone(), m[1].cena.clone()]) else { return };
    let cavalo = |coche: Entity, c: &Coche, de_perto: bool| {
        (
            ChildOf(coche),
            WorldAssetRoot(cenas[usize::from(!de_perto)].clone()),
            // O modelo olha para +Z e o coche anda para -Z.
            Transform::from_rotation(Quat::from_rotation_y(PI)),
            Visibility::Hidden,
            Cavalo { coche, de_perto, pelagem: c.pelagem % PELAGENS.len(), animador: None, andadura: PARADO, parado: false },
        )
    };
    for (coche, c) in &novos {
        commands.spawn(cavalo(coche, c, false));
        commands.entity(coche).insert(Atrelado);
    }
    let olho = camera.translation();
    for (coche, c, lugar) in &coches {
        let d = lugar.translation().distance(olho);
        let tem = cavalaria.de_perto.contains_key(&coche);
        if d < PERTO && !tem {
            let novo = commands.spawn(cavalo(coche, c, true)).id();
            cavalaria.de_perto.insert(coche, novo);
        } else if d > PERTO + FOLGA && tem {
            if let Some(velho) = cavalaria.de_perto.remove(&coche) {
                commands.entity(velho).despawn();
            }
        }
    }
}

/// O cavalo a que uma peça da cena pertence, subindo pelos pais.
fn dono(mut de: Entity, pais: &Query<&ChildOf>, cavalos: &Query<&mut Cavalo>) -> Option<Entity> {
    for _ in 0..8 {
        if cavalos.contains(de) {
            return Some(de);
        }
        de = pais.get(de).ok()?.parent();
    }
    None
}

/// Quando a cena de um cavalo acaba de nascer: liga os clipes e tinge a pelagem e a crina.
fn vestir(
    mut commands: Commands,
    mut cavalaria: ResMut<Cavalaria>,
    mut materiais: ResMut<Assets<StandardMaterial>>,
    pais: Query<&ChildOf>,
    mut cavalos: Query<&mut Cavalo>,
    mut animadores: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
    pecas: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
) {
    for (entidade, mut animador) in &mut animadores {
        let Some(quem) = dono(entidade, &pais, &cavalos) else { continue };
        let Ok(mut cavalo) = cavalos.get_mut(quem) else { continue };
        let Some(montaria) = cavalaria.montarias.as_ref().map(|m| &m[usize::from(!cavalo.de_perto)]) else { continue };
        let mut passagens = AnimationTransitions::new();
        // Cada cavalo começa num ponto do ciclo, para a praça não respirar em uníssono.
        passagens.play(&mut animador, montaria.clipes[PARADO], Duration::ZERO).repeat().seek_to(quem.index_u32() as f32 * 0.37 % 8.0);
        commands.entity(entidade).insert((AnimationGraphHandle(montaria.grafo.clone()), passagens));
        (cavalo.animador, cavalo.andadura) = (Some(entidade), PARADO);
    }
    for (entidade, nome, material) in &pecas {
        let Some(quem) = dono(entidade, &pais, &cavalos) else { continue };
        let Ok(cavalo) = cavalos.get(quem) else { continue };
        let (pelo, crina) = PELAGENS[cavalo.pelagem];
        let cor = match nome.0.as_str() {
            "pelagem" => pelo,
            "crina" => crina,
            _ => continue,
        };
        let chave = (material.id(), cavalo.pelagem);
        let tinta = match cavalaria.tintas.get(&chave) {
            Some(tinta) => tinta.clone(),
            None => {
                let Some(mut tingido) = materiais.get(material.id()).cloned() else { continue };
                tingido.base_color = Color::linear_rgb(cor[0], cor[1], cor[2]);
                let tinta = materiais.add(tingido);
                cavalaria.tintas.insert(chave, tinta.clone());
                tinta
            }
        };
        commands.entity(entidade).insert(MeshMaterial3d(tinta));
    }
}

/// Escolhe quem aparece (perto ou longe), a andadura pela velocidade do coche, e empina no susto.
fn cavalgar(
    camera: Single<&GlobalTransform, With<Camera3d>>,
    cavalaria: Res<Cavalaria>,
    coches: Query<(&Coche, &GlobalTransform)>,
    mut cavalos: Query<(&mut Cavalo, &mut Transform, &mut Visibility)>,
    mut animadores: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(montarias) = cavalaria.montarias.as_ref() else { return };
    let olho = camera.translation();
    // Coches cujo cavalo de perto já está vestido: só então o de longe sai de cena.
    let prontos: Vec<Entity> = cavalos.iter().filter(|(c, ..)| c.de_perto && c.animador.is_some()).map(|(c, ..)| c.coche).collect();
    for (mut cavalo, mut lugar, mut visivel) in &mut cavalos {
        let Ok((coche, onde)) = coches.get(cavalo.coche) else { continue };
        let d = onde.translation().distance(olho);
        let de_perto = d < PERTO && prontos.contains(&cavalo.coche);
        let aparece = cavalo.animador.is_some() && d < VISTO && cavalo.de_perto == de_perto;
        visivel.set_if_neq(if aparece { Visibility::Inherited } else { Visibility::Hidden });
        let Some((mut animador, mut passagens)) = cavalo.animador.and_then(|a| animadores.get_mut(a).ok()) else { continue };
        let parado = !aparece || d > VIVO;
        if parado != cavalo.parado {
            cavalo.parado = parado;
            if parado { animador.pause_all() } else { animador.resume_all() };
        }
        if parado {
            continue;
        }
        // No susto o cavalo empina sobre as traseiras e bate as dianteiras no ar.
        let alto = (coche.empino * PI).sin().max(0.0) * 0.5;
        let giro = Quat::from_rotation_x(alto);
        let novo = Transform { translation: TRASEIROS - giro * TRASEIROS, rotation: giro * Quat::from_rotation_y(PI), scale: Vec3::ONE };
        if lugar.rotation != novo.rotation {
            *lugar = novo;
        }
        let (andadura, compasso) = if coche.empino > 0.0 {
            (TROTE, 1.5)
        } else if coche.veloz > 2.2 {
            (TROTE, coche.veloz / RAPIDEZ[TROTE])
        } else if coche.veloz > 0.15 {
            (ANDAR, coche.veloz / RAPIDEZ[ANDAR])
        } else {
            (PARADO, 1.0)
        };
        let clipes = &montarias[usize::from(!cavalo.de_perto)].clipes;
        if andadura != cavalo.andadura {
            cavalo.andadura = andadura;
            passagens.play(&mut animador, clipes[andadura], Duration::from_millis(280)).repeat();
        }
        if let Some(tocando) = animador.animation_mut(clipes[andadura]) {
            tocando.set_speed(compasso.clamp(0.5, 1.6));
        }
    }
}
