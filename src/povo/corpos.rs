//! Corpos de verdade: malhas esculpidas, com textura e esqueleto, lidas de `assets/gente/*.glb`.
//! Quem está perto do jogador ganha um; de longe continua valendo o vulto leve de `gente.rs`.
//! Cada pessoa tem duas malhas presas ao mesmo esqueleto: a completa e a simplificada
//! (`<nome>_longe.glb`), trocadas pela distância. O movimento vem de `esqueleto.rs`.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::{
    asset::{LoadState, io::file::FileAssetReader},
    camera::visibility::{RenderLayers, VisibilityRange},
    ecs::query::QueryFilter,
    light::NotShadowCaster,
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode, GltfSkin},
    mesh::{
        MeshTag,
        morph::{MeshMorphWeights, MorphWeights},
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    pbr::gltf::standard_material_from_gltf_material,
    prelude::*,
};

use crate::{
    mundo::cidade::{Cena, Materiais},
    config::Config,
    povo::esqueleto::{Animo, Esqueleto, MAX_ELOS, No, Papel, maos_soltas},
    povo::gente::Tipo,
    povo::gestos::{GESTOS, Gestual, Gesto, Palco, gesticular},
    povo::jeito::{Jeito, Momento},
    jogo::jogador::Jogador,
    medicao::{Trecho, cronometrar},
    povo::multidao::{DETALHE, Pessoa, VULTO_ATE},
    povo::olhar::{Cena as Vista, Fita, rumo_de},
    povo::pele::{self, DoCorpo, Parte},
    povo::rosto::{Alvos, Cara, Genio, Rosto, duracao},
    jogo::vida::{Fala, Fase, Susto},
};

/// Até aqui vale a malha completa; daqui até `LONGE`, a simplificada. Medido na rua mais
/// cheia: a completa (28 mil triângulos em oito peças) custa uns 0,3 ms por pessoa, e a 8 m
/// já não se distingue da simplificada em 720p.
const PERTO: f32 = 8.0;
pub const LONGE: f32 = 50.0;
const FOLGA: f32 = 5.0;
/// Até aqui a sombra de cada um anda com ele; mais longe, é a do vulto parado.
const SOMBRA_VIVA: f32 = 18.0;
/// Quantas pessoas podem ter corpo ao mesmo tempo.
const MAXIMO: usize = 64;
/// Corpos entregues por quadro, para a chegada de uma multidão não travar a tela.
const POR_QUADRO: usize = 3;
/// Desses, quantos podem ser montados do zero; os outros têm de sair da [`Reserva`].
const MONTADOS_POR_QUADRO: usize = 1;
/// Corpos sem dono guardados por molde.
const GUARDADOS: usize = 3;
/// Fim da faixa da malha simplificada. Nenhum corpo chega até aqui: `encarnar` o recolhe antes.
pub const DESPE: f32 = LONGE + FOLGA + 3.0;
/// Camada que só o sol enxerga: o que está nela faz sombra e não aparece na tela.
pub const CAMADA_DE_SOMBRA: usize = 1;
/// Luz do céu roçando os contornos da pele e do pano (ver `cena.wesl`).
const BORDA: f32 = 0.55;

const NOMES: [(Tipo, &str); 8] = [
    (Tipo::Operario, "operario"),
    (Tipo::Mercador, "mercador"),
    (Tipo::Estudante, "estudante"),
    (Tipo::Guarda, "guarda"),
    (Tipo::Mulher, "mulher"),
    (Tipo::Senhora, "senhora"),
    (Tipo::Velho, "velho"),
    (Tipo::Menino, "menino"),
];

pub struct Peca {
    pub malha: Handle<Mesh>,
    pub material: Handle<Cena>,
    /// Com esqueleto: as matrizes de repouso e os nós que servem de junta. Sem: o nó a que se prende.
    pub pele: Option<(Handle<SkinnedMeshInverseBindposes>, Vec<usize>)>,
    pub no: usize,
    pub longe: bool,
    /// Quantos alvos de rosto a malha traz, ou zero, e em que ordem.
    pub alvos: usize,
    pub tracos: Alvos,
}

impl Peca {
    /// Malha com alvos só é desenhada se disser de quem são os pesos: os da raiz do corpo.
    pub fn pesos(&self, raiz: Entity) -> Option<MeshMorphWeights> {
        (self.alvos > 0).then_some(MeshMorphWeights::Reference(raiz))
    }
}

impl Molde {
    /// Os pesos do rosto, para pôr na raiz do corpo; `None` em modelo sem alvos.
    pub fn rosto(&self) -> Option<MorphWeights> {
        let alvos = self.pecas.iter().map(|p| p.alvos).max().unwrap_or(0);
        if alvos == 0 { None } else { MorphWeights::new(vec![0.0; alvos], None).ok() }
    }
}

pub struct Molde {
    /// Material sem textura da malha que só faz sombra.
    pub sombra: Handle<StandardMaterial>,
    pub nos: Vec<No>,
    /// Pais antes dos filhos.
    pub ordem: Vec<usize>,
    pub pecas: Vec<Peca>,
    pub esqueleto: Esqueleto,
    pub alvos: Alvos,
    /// A mão em descanso: rotação local dos ossos dos dedos.
    soltas: Vec<(usize, Quat)>,
}

struct Pendente {
    /// Gente de rua tem tipo; o elenco do romance e o próprio jogador se pedem pelo nome.
    tipo: Option<usize>,
    nome: String,
    perto: Handle<Gltf>,
    longe: Option<Handle<Gltf>>,
}

#[derive(Resource, Default)]
pub struct Corpos {
    pub moldes: Vec<Molde>,
    por_tipo: [Vec<usize>; 8],
    por_nome: HashMap<String, usize>,
    /// Arquivos que existem na pasta (sem o `.glb`), carregados ou não.
    arquivos: Vec<String>,
    pasta: String,
    pendentes: Vec<Pendente>,
    /// Há arquivo para este tipo de gente: a multidão nem cria os membros de torno.
    previstos: [bool; 8],
}

impl Corpos {
    pub fn previsto(&self, tipo: Tipo) -> bool {
        self.previstos[tipo as usize]
    }

    pub fn existe(&self, nome: &str) -> bool {
        self.arquivos.iter().any(|a| a == nome)
    }

    /// O molde de um personagem pelo nome do arquivo, quando já chegou.
    pub fn molde_de(&self, nome: &str) -> Option<usize> {
        self.por_nome.get(nome).copied()
    }

    /// Manda ler um modelo que não é de gente de rua. Pedir de novo não custa nada.
    pub fn pedir(&mut self, nome: &str, servidor: &AssetServer) {
        if !self.existe(nome) || self.por_nome.contains_key(nome) || self.pendentes.iter().any(|p| p.nome == nome) {
            return;
        }
        let longe = format!("{nome}_longe");
        self.pendentes.push(Pendente {
            tipo: None,
            nome: nome.to_owned(),
            perto: servidor.load(format!("{}/{nome}.glb", self.pasta)),
            longe: self.existe(&longe).then(|| servidor.load(format!("{}/{longe}.glb", self.pasta))),
        });
    }

    fn escolher(&self, tipo: Tipo, figura: u32) -> Option<usize> {
        let lista = &self.por_tipo[tipo as usize];
        (!lista.is_empty()).then(|| lista[figura as usize % lista.len()])
    }
}

/// O corpo de uma pessoa: a raiz do modelo e as entidades dos ossos que a pose move.
#[derive(Component)]
pub struct Corpo {
    molde: usize,
    raiz: Entity,
    /// Na ordem de `Esqueleto::elos`.
    juntas: Vec<Entity>,
    ciclo: f32,
    ultimo: Vec2,
    rapidez: f32,
    andar: Andar,
    /// O jeito de corpo desta pessoa, sem o que o momento soma.
    jeito: Jeito,
    gestual: Gestual,
    rosto: Rosto,
    /// Alguém fala por perto, ou houve um barulho: onde e até quando interessa.
    chamado: Option<(Vec3, f32)>,
    /// A última vez em que o rosto foi animado.
    visto: f32,
}

/// O que o corpo lembra de um quadro para o outro para andar como gente: para onde ia, quanto
/// acelera e vira, e onde cada pé pisou.
#[derive(Clone, Copy, Default)]
struct Andar {
    rumo: f32,
    impeto: f32,
    curva: f32,
    no_lugar: f32,
    /// Passos no lugar que ainda deve depois de parar: cada pé pousa de novo debaixo do corpo.
    resta: u8,
    apoios: [Apoio; 2],
}

/// Um pé no chão. Enquanto ele não sai, fica onde pisou no mundo, por mais que o corpo vire,
/// arranque ou freie.
#[derive(Clone, Copy, Default)]
struct Apoio {
    /// Onde a sola tocou, no mundo, e para onde o corpo apontava.
    em: Vec2,
    rumo: f32,
    preso: bool,
    /// O que faltava ao pé no último quadro de apoio; some ao longo do balanço seguinte.
    sobra: Vec3,
}

/// Até onde o pé preso pode ficar do lugar em que o passo o poria, em metros do modelo, e
/// quanto pode ficar torcido. Passou disso, ele arrasta.
const FOLGA_DO_PE: f32 = 0.40;
const TORCE_O_PE: f32 = 0.7;
/// A que distância do jogador o pé deixa de ser preso no mundo e o passo perde as variações.
const PASSO_INTEIRO: f32 = 25.0;

/// O menor giro que leva de um rumo a outro.
fn volta(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Andar {
    /// Avança o ciclo do passo. Quem anda conta o chão percorrido, na escala do próprio corpo:
    /// é o que impede o pé de patinar. Quem vira parado dá passos no lugar. Quem parou leva
    /// dois passos: cada pé sai de onde ficou e pousa debaixo do corpo. Ninguém para de pernas abertas.
    fn passo(&mut self, ciclo: f32, rapidez: &mut f32, andou: f32, rumo: f32, passada: impl Fn(f32) -> f32, porte: f32, dt: f32) -> f32 {
        let antes = *rapidez;
        *rapidez += (andou / dt - *rapidez) * (8.0 * dt).min(1.0);
        self.impeto += ((*rapidez - antes) / dt - self.impeto) * (6.0 * dt).min(1.0);
        self.curva += (volta(rumo - self.rumo) / dt - self.curva) * (6.0 * dt).min(1.0);
        self.rumo = rumo;
        let (mut ciclo, mut no_lugar) = (ciclo, 0.0);
        if andou / dt > 0.12 {
            ciclo += andou / (passada(*rapidez / porte.sqrt()) * porte).max(0.2);
            self.resta = 2;
        } else {
            let vira = self.curva.abs() > 0.5;
            if vira {
                self.resta = 2;
            }
            if self.resta > 0 {
                let pousos = (ciclo * 2.0).floor();
                ciclo += 1.15 * dt;
                no_lugar = 1.0;
                // Só vale o pouso de quem já parou de vez: antes disso o pé ainda cai à frente.
                if (ciclo * 2.0).floor() > pousos && *rapidez < 0.15 && !vira {
                    self.resta -= 1;
                }
            } else if (ciclo * 2.0).rem_euclid(1.0) < 0.16 {
                // O último pé acaba de deitar no chão.
                ciclo += 1.15 * dt;
            }
        }
        self.no_lugar += (no_lugar - self.no_lugar) * (10.0 * dt).min(1.0);
        ciclo.rem_euclid(64.0)
    }

    /// Solta os pés: quem pulou de lugar, ou não foi desenhado, pisa de novo onde estiver.
    fn soltar(&mut self) {
        self.apoios = [Apoio::default(); 2];
    }

    /// O que falta a cada pé para ficar onde pisou no mundo, no referencial do modelo.
    fn prender(&mut self, esqueleto: &Esqueleto, animo: &Animo, transform: &Transform, porte: f32) -> [Vec3; 2] {
        let mut falta = [Vec3::ZERO; 2];
        let de_volta = transform.rotation.inverse();
        for (s, apoio) in self.apoios.iter_mut().enumerate() {
            let (chao, balanco) = esqueleto.pegada(animo, s);
            match balanco {
                None => {
                    // O modelo olha para +Z e a pessoa anda para -Z: meia-volta entre os dois.
                    let no_mundo = transform.translation + transform.rotation * Vec3::new(-chao.x, 0.0, -chao.y) * porte;
                    if !apoio.preso {
                        *apoio = Apoio { em: no_mundo.xz(), rumo: self.rumo, preso: true, sobra: Vec3::ZERO };
                    }
                    let la = de_volta * Vec3::new(apoio.em.x - transform.translation.x, 0.0, apoio.em.y - transform.translation.z);
                    let mut d = Vec2::new(-la.x, -la.z) / porte - chao;
                    let mut giro = volta(apoio.rumo - self.rumo);
                    // O corpo foi mais longe do que a perna alcança: o pé arrasta atrás dele.
                    if d.length() > FOLGA_DO_PE {
                        d = d.normalize() * FOLGA_DO_PE;
                        let onde = chao + d;
                        apoio.em = (transform.translation + transform.rotation * Vec3::new(-onde.x, 0.0, -onde.y) * porte).xz();
                    }
                    if giro.abs() > TORCE_O_PE {
                        giro = giro.clamp(-TORCE_O_PE, TORCE_O_PE);
                        apoio.rumo = self.rumo + giro;
                    }
                    apoio.sobra = Vec3::new(d.x, giro, d.y);
                    falta[s] = apoio.sobra;
                }
                Some(fracao) => {
                    apoio.preso = false;
                    falta[s] = apoio.sobra * (1.0 - crate::mundo::malha::suave(0.0, 0.5, fracao));
                }
            }
        }
        falta
    }
}

#[derive(Component)]
pub struct Junta;

/// Quem vai sentado na boleia de um coche. A entidade fica no tampo do assento, olhando
/// para -Z como o coche; ganha corpo quando chega perto, e até lá vale o `vulto` de formas simples.
#[derive(Component)]
pub struct Boleeiro {
    pub tipo: Tipo,
    pub figura: u32,
    pub vulto: Entity,
    /// Até quando gesticula, depois de falar.
    pub gesto: f32,
}

/// Enquanto a pessoa tem corpo, o vulto de formas simples só faz sombra, e só de longe: cada
/// corpo com esqueleto é um desenho à parte em cada cascata do sol, e o vulto vai em lote.
fn ensombrar(commands: &mut Commands, vulto: Entity, ate: f32) {
    commands.entity(vulto).insert((RenderLayers::layer(CAMADA_DE_SOMBRA), VisibilityRange::abrupt(SOMBRA_VIVA.min(ate), ate)));
}

fn desensombrar(commands: &mut Commands, vulto: Entity, ate: f32) {
    commands.entity(vulto).remove::<RenderLayers>().insert(VisibilityRange::abrupt(0.0, ate));
}

/// Monta os nós e as malhas de um molde debaixo de `dono`. Devolve a raiz e as juntas que a pose move.
/// A gente de rua passa por [`Reserva::vestir`], que reaproveita corpos; o elenco chama direto.
pub fn vestir(commands: &mut Commands, molde: &Molde, dono: Entity, base: Transform) -> (Entity, Vec<Entity>) {
    let raiz = commands.spawn((ChildOf(dono), base, Visibility::Inherited)).id();
    if let Some(rosto) = molde.rosto() {
        commands.entity(raiz).insert(rosto);
    }
    let mut nos = vec![Entity::PLACEHOLDER; molde.nos.len()];
    for &i in &molde.ordem {
        let pai = molde.nos[i].pai.map_or(raiz, |p| nos[p]);
        let mut local = molde.nos[i].local;
        if let Some(&(_, giro)) = molde.soltas.iter().find(|(no, _)| *no == i) {
            local.rotation = giro;
        }
        nos[i] = commands.spawn((ChildOf(pai), local, Visibility::Inherited, Junta)).id();
    }
    // A sombra sai sempre da malha simples, numa camada que só o sol enxerga: desenhar a
    // malha completa de novo em cada cascata de sombra custava mais que a própria gente.
    let leve = molde.pecas.iter().any(|p| p.longe && p.pele.is_some());
    for peca in &molde.pecas {
        let faixa = if peca.longe { VisibilityRange::abrupt(PERTO, DESPE) } else { VisibilityRange::abrupt(0.0, PERTO) };
        let base = (Mesh3d(peca.malha.clone()), MeshMaterial3d(peca.material.clone()), faixa);
        let id = match &peca.pele {
            Some((avesso, juntas)) => {
                let pele = || SkinnedMesh { inverse_bindposes: avesso.clone(), joints: juntas.iter().map(|&j| nos[j]).collect() };
                if leve && peca.longe {
                    let faixa = VisibilityRange::abrupt(0.0, SOMBRA_VIVA);
                    let sombra = commands.spawn((ChildOf(raiz), Mesh3d(peca.malha.clone()), MeshMaterial3d(molde.sombra.clone()), pele(), RenderLayers::layer(CAMADA_DE_SOMBRA), faixa)).id();
                    if let Some(pesos) = peca.pesos(raiz) {
                        commands.entity(sombra).insert(pesos);
                    }
                }
                commands.spawn((ChildOf(raiz), base, pele())).id()
            }
            None => commands.spawn((ChildOf(nos[peca.no]), base)).id(),
        };
        // A marca da pele e do pano de quem veste este corpo (`pele::corar`).
        commands.entity(id).insert((MeshTag::new(0), DoCorpo(raiz)));
        if let Some(pesos) = peca.pesos(raiz) {
            commands.entity(id).insert(pesos);
        }
        if leve {
            commands.entity(id).insert(NotShadowCaster);
        }
    }
    (raiz, molde.esqueleto.elos.iter().map(|elo| nos[elo.no]).collect())
}

/// Corpos sem dono, à espera do próximo que precise do mesmo molde. Montar um corpo são umas
/// setenta entidades, e fazer isso a cada pessoa que chegava perto dava um tranco na
/// caminhada; passar o corpo adiante é só trocar de pai.
#[derive(Resource, Default)]
pub struct Reserva(HashMap<usize, Vec<(Entity, Vec<Entity>)>>);

impl Reserva {
    fn tem(&self, molde: usize) -> bool {
        self.0.get(&molde).is_some_and(|guardados| !guardados.is_empty())
    }

    /// Veste `dono` com um corpo do molde: um guardado, se houver, senão um novo.
    fn vestir(&mut self, commands: &mut Commands, moldes: &[Molde], molde: usize, dono: Entity, base: Transform) -> (Entity, Vec<Entity>) {
        match self.0.get_mut(&molde).and_then(Vec::pop) {
            Some((raiz, juntas)) => {
                commands.entity(raiz).insert((ChildOf(dono), base, Visibility::Inherited));
                (raiz, juntas)
            }
            None => vestir(commands, &moldes[molde], dono, base),
        }
    }

    /// Guarda o corpo para o próximo; com a reserva do molde cheia, desfaz.
    fn despir(&mut self, commands: &mut Commands, corpo: &Corpo) {
        let guardados = self.0.entry(corpo.molde).or_default();
        if guardados.len() < GUARDADOS {
            commands.entity(corpo.raiz).remove::<ChildOf>().insert(Visibility::Hidden);
            guardados.push((corpo.raiz, corpo.juntas.clone()));
        } else {
            commands.entity(corpo.raiz).despawn();
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Corpos>().init_resource::<Reserva>()
        .add_systems(Startup, procurar)
        .add_systems(Update, (montar, (encarnar, ouvir, animar).chain().after(Fase::Gente)));
}

/// Descobre que arquivos existem e pede a leitura deles. A lista fica pronta antes de a
/// multidão nascer; os modelos em si chegam aos poucos, em segundo plano.
fn procurar(mut corpos: ResMut<Corpos>, config: Res<Config>, servidor: Res<AssetServer>) {
    if !config.corpos {
        return;
    }
    let pasta = FileAssetReader::get_base_path().join("assets").join(&config.gente);
    let Ok(arquivos) = std::fs::read_dir(&pasta) else { return };
    let mut nomes: Vec<String> = arquivos
        .flatten()
        .filter_map(|a| a.file_name().into_string().ok())
        .filter_map(|a| a.strip_suffix(".glb").map(str::to_owned))
        .collect();
    nomes.sort();
    corpos.arquivos = nomes.clone();
    corpos.pasta = config.gente.clone();
    for nome in nomes.iter().filter(|n| !n.ends_with("_longe") && !n.ends_with("_medio")) {
        let prefixo = nome.trim_end_matches(|c: char| c.is_ascii_digit());
        // Quem não é gente de rua (o elenco do romance) só é lido quando alguém pede.
        let Some(tipo) = NOMES.iter().position(|(_, p)| *p == prefixo) else { continue };
        let longe = format!("{nome}_longe");
        corpos.previstos[tipo] = true;
        corpos.pendentes.push(Pendente {
            tipo: Some(tipo),
            nome: nome.clone(),
            perto: servidor.load(format!("{}/{nome}.glb", config.gente)),
            longe: nomes.contains(&longe).then(|| servidor.load(format!("{}/{longe}.glb", config.gente))),
        });
    }
    info!("corpos: {} modelos de gente a carregar", corpos.pendentes.len());
}

struct Arquivos<'a> {
    gltfs: &'a Assets<Gltf>,
    nos: &'a Assets<GltfNode>,
    malhas: &'a Assets<GltfMesh>,
    peles: &'a Assets<GltfSkin>,
    tintas: &'a Assets<GltfMaterial>,
    formas: &'a Assets<Mesh>,
}

/// Lê nós e peças de um arquivo. As juntas saem como índices na lista `nomes` (a do arquivo
/// de perto), para as duas malhas compartilharem o mesmo esqueleto.
fn ler(
    a: &Arquivos,
    arquivo: &Handle<Gltf>,
    longe: bool,
    nomes: Option<&HashMap<String, usize>>,
    cenas: &mut Assets<Cena>,
    modelo: &Cena,
) -> Result<(Vec<No>, Vec<Peca>), String> {
    let gltf = a.gltfs.get(arquivo).ok_or("arquivo ainda não carregado")?;
    let lidos: Vec<&GltfNode> = gltf.nodes.iter().map(|h| a.nos.get(h).ok_or("nó ausente")).collect::<Result<_, _>>()?;
    let mut nos = vec![No::default(); lidos.len()];
    for no in &lidos {
        nos[no.index].nome = no.name.clone();
        nos[no.index].local = no.transform;
        for filho in &no.children {
            let filho = a.nos.get(filho).ok_or("nó filho ausente")?;
            nos[filho.index].pai = Some(no.index);
        }
    }
    // No arquivo de longe os ossos são achados pelo nome no esqueleto de perto.
    let indice = |no: usize| match nomes {
        Some(nomes) => nomes.get(&nos[no].nome).copied().ok_or_else(|| format!("osso {} só existe na malha de longe", nos[no].nome)),
        None => Ok(no),
    };
    let mut tintas: HashMap<AssetId<GltfMaterial>, Handle<Cena>> = HashMap::new();
    // De que é cada material (pele, pelos, roupa), pelo nome que o `montar.py` lhe deu.
    let partes: HashMap<AssetId<GltfMaterial>, Parte> = gltf.named_materials.iter().filter_map(|(nome, tinta)| Some((tinta.id(), Parte::do_material(nome)?))).collect();
    let mut pecas = Vec::new();
    for no in &lidos {
        let Some(malha) = no.mesh.as_ref().and_then(|m| a.malhas.get(m)) else { continue };
        let pele = match &no.skin {
            Some(pele) => {
                let pele = a.peles.get(pele).ok_or("pele ausente")?;
                let juntas = pele.joints.iter().map(|j| indice(a.nos.get(j).ok_or("junta ausente")?.index)).collect::<Result<Vec<_>, String>>()?;
                Some((pele.inverse_bind_matrices.clone(), juntas))
            }
            None => None,
        };
        for primitiva in &malha.primitives {
            let material = match primitiva.material.as_ref() {
                Some(tinta) => tintas
                    .entry(tinta.id())
                    .or_insert_with(|| {
                        let base = a.tintas.get(tinta).map(standard_material_from_gltf_material).unwrap_or_default();
                        let mut extension = modelo.extension.clone();
                        let parte = partes.get(&tinta.id()).copied();
                        extension.proprio.ajuste.w = parte.map_or(0.0, |p| p as u8 as f32);
                        // Só o pano voa. De longe é tudo uma peça só, e vai junto.
                        if !matches!(parte, Some(Parte::Roupa | Parte::Inteiro)) {
                            extension.proprio.balanco.z = 0.0;
                        }
                        cenas.add(Cena { base, extension })
                    })
                    .clone(),
                None => cenas.add(Cena { base: StandardMaterial::default(), extension: modelo.extension.clone() }),
            };
            // Peça solta (um chapéu preso à cabeça): fica no nó dela, que precisa existir de perto.
            let preso = if pele.is_some() { 0 } else { indice(no.index)? };
            let nomes = a.formas.get(&primitiva.mesh).and_then(|forma| forma.morph_target_names()).unwrap_or_default();
            pecas.push(Peca { malha: primitiva.mesh.clone(), material, pele: pele.clone(), no: preso, longe, alvos: nomes.len(), tracos: Alvos::dos_nomes(nomes) });
        }
    }
    Ok((nos, pecas))
}

/// Junta o que o carregador leu num molde pronto para virar gente.
fn montar(
    mut corpos: ResMut<Corpos>,
    servidor: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    nos: Res<Assets<GltfNode>>,
    malhas: Res<Assets<GltfMesh>>,
    peles: Res<Assets<GltfSkin>>,
    tintas: Res<Assets<GltfMaterial>>,
    formas: Res<Assets<Mesh>>,
    materiais: Res<Materiais>,
    mut cenas: ResMut<Assets<Cena>>,
    mut padroes: ResMut<Assets<StandardMaterial>>,
    mut sombras: Local<Option<Handle<StandardMaterial>>>,
) {
    if corpos.pendentes.is_empty() {
        return;
    }
    let a = Arquivos { gltfs: &gltfs, nos: &nos, malhas: &malhas, peles: &peles, tintas: &tintas, formas: &formas };
    let sombra = sombras.get_or_insert_with(|| padroes.add(StandardMaterial::default())).clone();
    let falhou = |h: &Handle<Gltf>| matches!(servidor.load_state(h), LoadState::Failed(_));
    let chegou = |h: &Handle<Gltf>| servidor.is_loaded_with_dependencies(h);
    let pendentes = std::mem::take(&mut corpos.pendentes);
    for p in pendentes {
        if falhou(&p.perto) {
            warn!("corpos: {}.glb não abriu", p.nome);
            continue;
        }
        let longe_falhou = p.longe.as_ref().is_some_and(falhou);
        if !chegou(&p.perto) || (!longe_falhou && p.longe.as_ref().is_some_and(|h| !chegou(h))) {
            corpos.pendentes.push(p);
            continue;
        }
        // O material dos corpos é o liso da cidade (mesma luz do céu), com a textura do modelo.
        let Some(mut modelo) = cenas.get(&materiais.liso).cloned() else { continue };
        modelo.extension.proprio.ajuste.z = BORDA;
        modelo.extension.proprio.balanco.z = pele::frouxo(&p.nome);
        let feito = ler(&a, &p.perto, false, None, &mut cenas, &modelo).and_then(|(nos, mut pecas)| {
            let esqueleto = Esqueleto::novo(&nos)?;
            if let Some(longe) = p.longe.as_ref().filter(|_| !longe_falhou) {
                let nomes: HashMap<String, usize> = nos.iter().enumerate().map(|(i, n)| (n.nome.clone(), i)).collect();
                match ler(&a, longe, true, Some(&nomes), &mut cenas, &modelo) {
                    Ok((_, de_longe)) => pecas.extend(de_longe),
                    Err(erro) => warn!("corpos: {}_longe.glb fica de fora: {erro}", p.nome),
                }
            }
            let mut ordem: Vec<usize> = (0..nos.len()).collect();
            ordem.sort_by_key(|&i| std::iter::successors(nos[i].pai, |&k| nos[k].pai).count());
            let alvos = pecas.iter().find(|p| p.alvos > 0).map(|p| p.tracos).unwrap_or_default();
            // A altura do corpo vai a cada material: o shader mede por ela onde é rosto e onde é barra.
            for peca in &pecas {
                if let Some(mut tinta) = cenas.get_mut(&peca.material) {
                    tinta.extension.proprio.balanco.w = esqueleto.altura;
                }
            }
            let soltas = maos_soltas(&nos, &ordem, esqueleto.maos);
            Ok(Molde { soltas, alvos, sombra: sombra.clone(), nos, ordem, pecas, esqueleto })
        });
        match feito {
            Ok(molde) => {
                let (pecas, ossos) = (molde.pecas.len(), molde.esqueleto.elos.len());
                info!("corpos: {} pronto ({pecas} peças, {} nós, {ossos} ossos na pose, cabeça a {:.2} m)", p.nome, molde.nos.len(), molde.esqueleto.altura);
                let indice = corpos.moldes.len();
                corpos.moldes.push(molde);
                if let Some(tipo) = p.tipo {
                    corpos.por_tipo[tipo].push(indice);
                }
                corpos.por_nome.insert(p.nome.clone(), indice);
            }
            Err(erro) => warn!("corpos: {}.glb não serve: {erro}", p.nome),
        }
    }
}

/// Dá corpo a quem chegou perto e recolhe o de quem se afastou.
fn encarnar(
    mut commands: Commands,
    corpos: Res<Corpos>,
    mut reserva: ResMut<Reserva>,
    camera: Single<&GlobalTransform, With<Camera3d>>,
    gente: Query<(Entity, &Pessoa, &Transform, Option<&Corpo>)>,
    boleias: Query<(Entity, &Boleeiro, &GlobalTransform, Option<&Corpo>), Without<Pessoa>>,
) {
    if corpos.moldes.is_empty() {
        return;
    }
    let centro = camera.translation();
    let mut novos = 0;
    // Em rua apinhada o alcance encolhe até caberem só os `MAXIMO` mais próximos: quem fica
    // atrás deles mal se vê, e cada corpo com esqueleto é um desenho à parte para a placa.
    let mut distancias: Vec<f32> = gente.iter().map(|(_, _, t, _)| t.translation.distance_squared(centro)).collect();
    let longe = if distancias.len() > MAXIMO {
        let (_, limite, _) = distancias.select_nth_unstable_by(MAXIMO - 1, f32::total_cmp);
        limite.sqrt().clamp(PERTO + 2.0 * FOLGA, LONGE)
    } else {
        LONGE
    };
    // Corpo guardado troca de dono quase de graça; montar um do zero, só um por quadro.
    let mut montados = 0;
    let mut cabe = |reserva: &Reserva, molde: usize| {
        let guardado = reserva.tem(molde);
        if !guardado {
            montados += 1;
        }
        guardado || montados <= MONTADOS_POR_QUADRO
    };
    // O modelo olha para +Z; a pessoa anda para -Z.
    let meia_volta = Quat::from_rotation_y(std::f32::consts::PI);
    for (entidade, pessoa, transform, corpo) in &gente {
        let distancia = transform.translation.distance_squared(centro);
        match corpo {
            None if novos < POR_QUADRO && distancia < (longe - FOLGA).powi(2) => {
                let Some(indice) = corpos.escolher(pessoa.tipo, pessoa.figura) else { continue };
                if !cabe(&reserva, indice) {
                    continue;
                }
                let molde = &corpos.moldes[indice];
                let base = Transform::from_rotation(meia_volta * molde.esqueleto.acerto).with_scale(Vec3::splat(pessoa.porte));
                let (raiz, juntas) = reserva.vestir(&mut commands, &corpos.moldes, indice, entidade, base);
                let ciclo = pessoa.figura as f32 * 0.137;
                commands.entity(entidade).insert(Corpo { molde: indice, raiz, juntas, ciclo, ultimo: transform.translation.xz(), rapidez: 0.0, andar: Andar::default(), gestual: Gestual::default(), jeito: Jeito::do_tipo(pessoa.tipo).variado(pessoa.semente), rosto: Rosto::novo(pessoa.semente, Genio::da_rua(pessoa.semente)), chamado: None, visto: -9.0 });
                ensombrar(&mut commands, pessoa.vulto, VULTO_ATE);
                novos += 1;
            }
            Some(corpo) if distancia > (longe + FOLGA).powi(2) => {
                reserva.despir(&mut commands, corpo);
                commands.entity(entidade).remove::<Corpo>();
                desensombrar(&mut commands, pessoa.vulto, VULTO_ATE);
            }
            _ => {}
        }
    }
    // Os cocheiros: o corpo senta no tampo da boleia, com os pés no estribo. De longe o coche
    // já traz o seu vulto, e o corpo não pode aparecer junto com ele.
    let longe = longe.min(DETALHE - FOLGA - 4.0);
    for (entidade, boleeiro, transform, corpo) in &boleias {
        let distancia = transform.translation().distance_squared(centro);
        match corpo {
            None if novos < POR_QUADRO && distancia < (longe - FOLGA).powi(2) => {
                let Some(indice) = corpos.escolher(boleeiro.tipo, boleeiro.figura) else { continue };
                if !cabe(&reserva, indice) {
                    continue;
                }
                let molde = &corpos.moldes[indice];
                let semente = boleeiro.figura as f32 * 1.7;
                let base = Transform::from_xyz(0.0, -molde.esqueleto.assento(), 0.0).with_rotation(meia_volta * molde.esqueleto.acerto);
                let (raiz, juntas) = reserva.vestir(&mut commands, &corpos.moldes, indice, entidade, base);
                commands.entity(entidade).insert(Corpo { molde: indice, raiz, juntas, ciclo: 0.0, ultimo: transform.translation().xz(), rapidez: 0.0, andar: Andar::default(), gestual: Gestual::default(), jeito: Jeito::NEUTRO, rosto: Rosto::novo(semente, Genio::da_rua(semente)), chamado: None, visto: -9.0 });
                ensombrar(&mut commands, boleeiro.vulto, DETALHE);
                novos += 1;
            }
            Some(corpo) if distancia > (longe + FOLGA).powi(2) => {
                reserva.despir(&mut commands, corpo);
                commands.entity(entidade).remove::<Corpo>();
                desensombrar(&mut commands, boleeiro.vulto, DETALHE);
            }
            _ => {}
        }
    }
}

type Juntas<'w, 's, 'a> = Query<'w, 's, &'a mut Transform, (With<Junta>, Without<Pessoa>, Without<Jogador>)>;

/// Leva a pose pedida aos ossos do corpo. Serve à gente de rua, aos cocheiros e ao elenco:
/// cada um traz a sua consulta de juntas.
pub fn posar<F: QueryFilter>(esqueleto: &Esqueleto, animo: &Animo, aponta: Option<(Vec3, f32)>, gesto: Option<(&Gesto, f32)>, do_corpo: &[Entity], juntas: &mut Query<&mut Transform, F>) {
    let mut locais = [Quat::IDENTITY; MAX_ELOS];
    let mut pose = esqueleto.postura(animo);
    if let Some((gesto, t)) = gesto {
        gesticular(esqueleto, &mut pose, gesto, t);
    }
    if animo.bolso > 0.0 {
        esqueleto.mao_ao_bolso(&mut pose, animo.bolso);
    }
    if let Some((rumo, peso)) = aponta {
        esqueleto.apontar(&mut pose, rumo, peso);
    }
    let bacia = esqueleto.resolver(&pose, &mut locais);
    escrever_pose(esqueleto, &locais, bacia, do_corpo, juntas);
}

/// Escreve nas juntas de uma armação a pose já resolvida por [`Esqueleto::resolver`].
pub fn escrever_pose<F: QueryFilter>(esqueleto: &Esqueleto, locais: &[Quat; MAX_ELOS], bacia: Vec3, do_corpo: &[Entity], juntas: &mut Query<&mut Transform, F>) {
    for ((elo, &junta), &rot) in esqueleto.elos.iter().zip(do_corpo).zip(locais) {
        if elo.papel == Papel::Levado {
            continue;
        }
        if let Ok(mut osso) = juntas.get_mut(junta) {
            osso.rotation = rot;
            if elo.papel == Papel::Pelve {
                osso.translation = bacia;
            }
        }
    }
}

/// Para onde o vulto de longe vira a cabeça: acompanha o jogador que passa perto; fora isso, passeia o olhar pela rua.
/// `ate_mim` vem no referencial de quem olha, que anda para -Z. Quem tem corpo usa `olhar.rs`.
pub fn mirada(ate_mim: Vec3, agora: f32, semente: f32) -> f32 {
    let para_mim = f32::atan2(-ate_mim.x, -ate_mim.z).clamp(-1.15, 1.15);
    let interesse = (1.0 - (ate_mim.length() - 3.0) / 4.0).clamp(0.0, 1.0) * if ate_mim.z < 0.6 { 1.0 } else { 0.0 };
    let passeio = (agora * 0.37 + semente).sin() * 0.28;
    passeio + (para_mim - passeio) * interesse
}

/// Do osso da cabeça até a altura dos olhos.
pub const OLHOS: f32 = 0.09;

/// O que cada um diz ganha a boca de quem disse, e quem está parado por perto se vira para ouvir.
fn ouvir(tempo: Res<Time>, mut falas: MessageReader<Fala>, mut sustos: MessageReader<Susto>, mut corpos: Query<(&GlobalTransform, &mut Corpo, Option<&Pessoa>)>) {
    let agora = tempo.elapsed_secs();
    for fala in falas.read() {
        let onde = fala.em.xz();
        // A voz do cocheiro sai do meio do coche, não da boleia.
        let alcance: f32 = if fala.quem == "Cocheiro" { 2.6 } else { 0.7 };
        let dono = corpos
            .iter_mut()
            .map(|(t, corpo, _)| (t.translation().xz().distance_squared(onde), corpo))
            .filter(|(d, _)| *d < alcance * alcance)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        // Voz solta de quem passa, sem legenda, ainda assim mexe a boca.
        let texto = if fala.texto.is_empty() { "pois é, foi o que eu disse" } else { &fala.texto };
        if let Some((_, mut corpo)) = dono {
            corpo.rosto.dizer(texto, agora);
        }
        if fala.texto.is_empty() {
            continue;
        }
        for (t, mut corpo, pessoa) in &mut corpos {
            let d = t.translation().xz().distance_squared(onde);
            if d > alcance * alcance && d < 3.5 * 3.5 && pessoa.is_some_and(|p| p.postura().parado) {
                corpo.chamado = Some((fala.em, agora + duracao(texto)));
            }
        }
    }
    for susto in sustos.read() {
        for (t, mut corpo, _) in &mut corpos {
            if t.translation().distance_squared(susto.em) < susto.raio * susto.raio {
                corpo.chamado = Some((susto.em + Vec3::Y, agora + 1.8));
            }
        }
    }
}

impl Corpo {
    /// Avança o olhar e, com a malha completa à vista, a expressão. Devolve guinada e arfagem da
    /// cabeça. `olhos` é onde estão os olhos desta pessoa, `giro` para onde o corpo dela aponta e
    /// `aqui` os olhos do jogador.
    fn encarar(&mut self, alvos: &Alvos, olhos: Vec3, giro: Quat, aqui: Vec3, (comigo, fita): (bool, Fita), cara: Cara, rostos: &mut Query<&mut MorphWeights>, agora: f32, dt: f32) -> Vec2 {
        let avesso = giro.inverse();
        self.chamado = self.chamado.filter(|&(_, ate)| agora < ate);
        let ate_mim = aqui - olhos;
        let vista = Vista {
            jogador: rumo_de(avesso * ate_mim),
            distancia: ate_mim.length(),
            comigo,
            falando: self.rosto.dizendo(agora),
            chamado: self.chamado.map(|(onde, _)| rumo_de(avesso * (onde - olhos))),
            andando: self.rapidez > 0.3,
            fita,
        };
        self.rosto.olhar_para(&vista, agora, dt);
        // Quem volta ao quadro já está olhando para onde olhava.
        if agora - std::mem::replace(&mut self.visto, agora) > 0.3 {
            self.rosto.olhar.assentar(&vista);
        }
        if ate_mim.length_squared() < (PERTO + 1.0).powi(2) && let Ok(mut pesos) = rostos.get_mut(self.raiz) {
            self.rosto.expressar(pesos.weights_mut(), alvos, cara, agora, dt);
        }
        self.rosto.olhar.cabeca()
    }
}

fn animar(
    tempo: Res<Time>,
    atmosfera: Res<crate::atmosfera::luz::Atmosfera>,
    corpos: Res<Corpos>,
    jogador: Single<&Transform, With<Jogador>>,
    mut gente: Query<(&Pessoa, &Transform, &mut Corpo), (Without<Jogador>, Without<Boleeiro>)>,
    mut cocheiros: Query<(&Boleeiro, &GlobalTransform, &mut Corpo), Without<Pessoa>>,
    mut rostos: Query<&mut MorphWeights>,
    mut juntas: Juntas,
) {
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    if dt == 0.0 {
        return;
    }
    let _t = cronometrar(Trecho::Corpos);
    let aqui = jogador.translation;
    let frente = jogador.forward();
    for (pessoa, transform, mut corpo) in &mut gente {
        let Molde { esqueleto, alvos, .. } = &corpos.moldes[corpo.molde];
        // O passo acompanha o chão percorrido: é o que impede o pé de patinar.
        let lugar = transform.translation.xz();
        let andou = lugar.distance(corpo.ultimo);
        corpo.ultimo = lugar;
        let porte = pessoa.porte;
        let rumo = transform.rotation.to_euler(EulerRot::YXZ).0;
        let postura = pessoa.postura();
        // O momento soma ao jeito: frio e chuva encolhem, o calor arrasta, o medo aperta o passo.
        let jeito = corpo.jeito.com(&Momento {
            bebida: if pessoa.tipo == Tipo::Operario && atmosfera.noite > 0.5 && (postura.semente * 7.3).sin() > 0.8 { 0.8 } else { 0.0 },
            frio: ((10.0 - atmosfera.graus) / 15.0).clamp(0.0, 1.0).max(0.6 * atmosfera.chuva),
            calor: ((atmosfera.graus - 24.0) / 8.0).clamp(0.0, 1.0) * (1.0 - atmosfera.chuva),
            medo: postura.cara.medo,
            carga: 0.0,
        });
        if andou < 2.0 {
            let corpo = &mut *corpo;
            corpo.ciclo = corpo.andar.passo(corpo.ciclo, &mut corpo.rapidez, andou, rumo, |r| esqueleto.passada(r) * jeito.passada, porte, dt);
        } else {
            corpo.andar.soltar();
            corpo.andar.rumo = rumo;
        }
        // Quem está às costas do jogador não precisa de pose nova.
        let ate_mim = aqui - transform.translation;
        if ate_mim.dot(*frente) > 3.0 {
            corpo.andar.soltar();
            continue;
        }
        let olhos = transform.translation + Vec3::Y * (esqueleto.altura + OLHOS) * pessoa.porte;
        let cabeca = corpo.encarar(alvos, olhos, transform.rotation, aqui, (postura.comigo, pessoa.fitando(agora)), postura.cara, &mut rostos, agora, dt);
        let falando = postura.parado && corpo.rosto.dizendo(agora);
        let aceno = if falando { (agora * 6.0 + postura.semente).sin() * 0.05 } else { 0.0 };

        let perto = ate_mim.length_squared() < PASSO_INTEIRO * PASSO_INTEIRO;
        let andar = corpo.andar;
        // As hesitações de quem anda: olhar por cima do ombro, parar e apalpar o bolso.
        let rampa = |desde: f32, ate: f32| ((agora - desde) / 0.4).min((ate - agora) / 0.4).clamp(0.0, 1.0);
        let espia = 1.15 * rampa(pessoa.espia_ate - 1.8, pessoa.espia_ate) * if postura.semente.sin() > 0.0 { 1.0 } else { -1.0 };
        let apalpa = rampa(pessoa.apalpa.0, pessoa.apalpa.1);
        let mut animo = Animo {
            // O corpo maior dá o mesmo passo mais devagar: a pose é a de quem tem o tamanho do molde.
            rapidez: corpo.rapidez / porte.sqrt(),
            ciclo: corpo.ciclo,
            tempo: agora,
            semente: postura.semente,
            tonto: postura.tonto,
            falando,
            // Quem sente a mão no bolso vira a cabeça para o lado dele: pouco, depois mais.
            // Na curva a cabeça vai na frente do corpo.
            olhar: cabeca.x - if pessoa.sente >= 0.75 { 1.0 } else if pessoa.sente >= 0.3 { 0.5 } else { 0.0 } + (0.3 * andar.curva).clamp(-0.4, 0.4) * (corpo.rapidez / 0.8).min(1.0) + espia,
            // O queixo que aponta: sobe e desce em meio segundo.
            aceno: aceno - cabeca.y + 0.25 * apalpa - 0.16 * (((agora - pessoa.queixo) / 0.5).clamp(0.0, 1.0) * PI).sin(),
            sentado: false,
            no_lugar: andar.no_lugar,
            bolso: ((pessoa.sente - 0.75) / 0.15).clamp(0.0, 1.0).max(apalpa),
            impeto: andar.impeto,
            curva: andar.curva,
            preso: [Vec3::ZERO; 2],
            simples: !perto,
            jeito,
            agacha: 0.0,
            no_ar: 0.0,
        };
        if perto && !postura.tonto {
            animo.preso = corpo.andar.prender(esqueleto, &animo, transform, porte);
        } else {
            corpo.andar.soltar();
        }
        // Quem ensina o caminho estende o braço para lá: sobe em três décimos, desce no fim.
        let aponta = pessoa.aponta.filter(|&(_, desde, ate)| agora >= desde && agora < ate).map(|(rumo, desde, ate)| {
            let para_la = transform.rotation.inverse() * Vec3::new(rumo.x, 0.0, rumo.y);
            let peso = ((agora - desde) / 0.3).min((ate - agora) / 0.4).clamp(0.0, 1.0);
            (Vec3::new(-para_la.x, 0.10, -para_la.z), peso * peso * (3.0 - 2.0 * peso))
        });
        // Quem fala gesticula a cada frase; quem espera, de vez em quando. Só de perto.
        let palco = Palco { falando, parado: postura.parado, frio: ((10.0 - atmosfera.graus) / 15.0).clamp(0.0, 1.0).max(0.6 * atmosfera.chuva), devoto: matches!(pessoa.tipo, Tipo::Velho | Tipo::Senhora | Tipo::Mulher), inquieto: jeito.inquieto, semente: postura.semente };
        // O gesto pedido de fora (um cumprimento, uma cena de rua) passa na frente, mesmo andando.
        let pedido = pessoa.ato.and_then(|(qual, desde)| GESTOS.get(qual as usize).filter(|g| agora >= desde && agora - desde < g.duracao()).map(|g| (g, agora - desde)));
        let gesto = if perto && !postura.tonto && pessoa.sente < 0.3 { pedido.or_else(|| corpo.gestual.viver(agora, &palco)) } else { None };
        posar(esqueleto, &animo, aponta, gesto, &corpo.juntas, &mut juntas);
    }
    for (boleeiro, transform, mut corpo) in &mut cocheiros {
        let Molde { esqueleto, alvos, .. } = &corpos.moldes[corpo.molde];
        let lugar = transform.translation().xz();
        let andou = lugar.distance(corpo.ultimo);
        corpo.ultimo = lugar;
        if andou < 2.0 {
            corpo.rapidez += (andou / dt - corpo.rapidez) * (8.0 * dt).min(1.0);
            // Um solavanco a cada metro e pouco de calçamento.
            corpo.ciclo = (corpo.ciclo + andou / 1.3).rem_euclid(64.0);
        }
        let ate_mim = aqui - transform.translation();
        if ate_mim.dot(*frente) > 3.0 {
            continue;
        }
        let semente = boleeiro.figura as f32 * 1.7;
        let olhos = transform.translation() + Vec3::Y * (esqueleto.altura - esqueleto.assento() + OLHOS);
        let cabeca = corpo.encarar(alvos, olhos, transform.rotation(), aqui, (false, Fita::Nada), Cara::default(), &mut rostos, agora, dt);
        let falando = agora < boleeiro.gesto;
        let animo = Animo {
            rapidez: corpo.rapidez,
            ciclo: corpo.ciclo,
            tempo: agora,
            semente,
            tonto: false,
            falando,
            olhar: cabeca.x,
            aceno: if falando { (agora * 6.0 + semente).sin() * 0.05 } else { 0.0 } - cabeca.y,
            sentado: true,
            ..default()
        };
        posar(esqueleto, &animo, None, None, &corpo.juntas, &mut juntas);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::povo::esqueleto::testes::boneco;

    /// Arranca, anda numa curva e para. Devolve o quanto o pior pé de apoio saiu do lugar no
    /// mundo, em metros, entre os instantes `de` e `ate`, e o ponto do ciclo em que ficou.
    fn pior_escorregao(porte: f32, raio: f32, prende: bool, (de, ate): (f32, f32), jeito: Jeito) -> (f32, f32) {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let dt = 1.0 / 60.0;
        let (mut andar, mut ciclo, mut rapidez) = (Andar::default(), 0.0, 0.0);
        let (mut angulo, mut ultimo) = (0.0f32, Vec2::new(raio, 0.0));
        let mut pisou: [Option<Vec2>; 2] = [None; 2];
        let mut pior = 0.0f32;
        for quadro in 0..960 {
            // A velocidade sobe em um segundo e cai em um segundo, aos doze.
            let t = quadro as f32 * dt;
            let v = 1.3 * t.min(1.0) * (13.0 - t).clamp(0.0, 1.0);
            angulo += v * dt / raio;
            let lugar = Vec2::new(raio * angulo.cos(), raio * angulo.sin());
            // De frente para onde anda, pela tangente da curva.
            let rumo = Vec3::new(-angulo.sin(), 0.0, angulo.cos());
            let transform = Transform::from_xyz(lugar.x, 0.0, lugar.y).looking_to(rumo, Vec3::Y);
            let giro = transform.rotation.to_euler(EulerRot::YXZ).0;
            ciclo = andar.passo(ciclo, &mut rapidez, lugar.distance(ultimo), giro, |r| e.passada(r) * jeito.passada, porte, dt);
            ultimo = lugar;
            let mut animo = Animo { rapidez: rapidez / porte.sqrt(), ciclo, simples: true, jeito, ..default() };
            if prende {
                animo.preso = andar.prender(&e, &animo, &transform, porte);
            }
            for s in 0..2 {
                let (chao, balanco) = e.pegada(&animo, s);
                let pe = chao + Vec2::new(animo.preso[s].x, animo.preso[s].z);
                let no_mundo = (transform.translation + transform.rotation * Vec3::new(-pe.x, 0.0, -pe.y) * porte).xz();
                match (balanco, pisou[s]) {
                    (None, Some(onde)) if t >= de && t < ate => pior = pior.max(no_mundo.distance(onde)),
                    (None, None) => pisou[s] = Some(no_mundo),
                    (Some(_), _) => pisou[s] = None,
                    _ => {}
                }
            }
        }
        (pior, ciclo)
    }

    #[test]
    fn o_pe_de_apoio_fica_onde_pisou_na_curva_arrancando_e_parando() {
        for porte in [0.95, 1.0, 1.05] {
            let (preso, _) = pior_escorregao(porte, 2.0, true, (0.0, 16.0), Jeito::NEUTRO);
            assert!(preso < 0.005, "com porte {porte} o pé preso andou {preso} m");
        }
        // Sem prender, o pé gira com o corpo na curva: é o defeito que o apoio conserta.
        let (solto, _) = pior_escorregao(1.0, 2.0, false, (3.0, 11.0), Jeito::NEUTRO);
        assert!(solto > 0.03, "sem prender o pé só andou {solto} m: o teste não prova nada");
    }

    #[test]
    fn com_qualquer_jeito_o_pe_de_apoio_fica_onde_pisou() {
        for tipo in [Tipo::Operario, Tipo::Mercador, Tipo::Estudante, Tipo::Guarda, Tipo::Mulher, Tipo::Senhora, Tipo::Velho, Tipo::Menino] {
            let jeito = Jeito::do_tipo(tipo).variado(1.3).com(&Momento { bebida: 0.5, frio: 0.5, ..default() });
            let (preso, _) = pior_escorregao(1.0, 2.0, true, (0.0, 16.0), jeito);
            assert!(preso < 0.005, "com o jeito de {tipo:?} o pé preso andou {preso} m");
        }
        // Sem prender, e em linha reta, só quem manca patina: o ciclo torto não segue o chão.
        let (reto, _) = pior_escorregao(1.0, 4000.0, false, (3.0, 11.0), Jeito::do_tipo(Tipo::Senhora));
        assert!(reto < 0.004, "a senhora patinou {reto} m em linha reta");
    }

    #[test]
    fn o_passo_conta_o_chao_na_escala_do_corpo() {
        // Em linha reta, em velocidade de cruzeiro e sem prender, o pé de apoio não patina,
        // qualquer que seja o porte.
        for porte in [0.9, 1.1] {
            let (reto, _) = pior_escorregao(porte, 4000.0, false, (3.0, 11.0), Jeito::NEUTRO);
            assert!(reto < 0.004, "com porte {porte} o pé patinou {reto} m em linha reta");
        }
    }

    #[test]
    fn quem_para_leva_dois_passos_e_fica_de_pes_juntos() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let (mut andar, mut rapidez, mut ciclo) = (Andar::default(), 0.0, 0.0);
        let dt = 1.0 / 60.0;
        for _ in 0..120 {
            ciclo = andar.passo(ciclo, &mut rapidez, 1.3 * dt, 0.0, |r| e.passada(r), 1.0, dt);
        }
        let parou_em = ciclo;
        for _ in 0..180 {
            ciclo = andar.passo(ciclo, &mut rapidez, 0.0, 0.0, |r| e.passada(r), 1.0, dt);
        }
        let passos = ((ciclo - parou_em).rem_euclid(64.0) * 2.0).round();
        assert!((2.0..=3.0).contains(&passos), "deu {passos} passos para parar");
        assert_eq!(andar.resta, 0);
        let fim = ciclo;
        ciclo = andar.passo(ciclo, &mut rapidez, 0.0, 0.0, |r| e.passada(r), 1.0, dt);
        assert_eq!(fim, ciclo, "continua marcando passo depois de parado");
        // Quem nunca andou não marca passo.
        let mut quieto = Andar::default();
        assert_eq!(quieto.passo(0.3, &mut 0.0, 0.0, 0.0, |r| e.passada(r), 1.0, dt), 0.3);
    }
}
