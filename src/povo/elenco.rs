//! O elenco do romance: quem a história põe num lugar do mapa (`Acao::Elenco`) fica ali em
//! pé, vira-se para o jogador que chega e mexe a boca quando a legenda é dele, até a história
//! mandar sair. O corpo é o modelo do próprio nome em `assets/gente/`; enquanto o arquivo não
//! existe (ou não chegou), veste um tipo de rua parecido e troca sozinho quando ele aparece.

use std::f32::consts::{PI, TAU};

use bevy::{
    mesh::morph::MorphWeights,
    prelude::*,
};

use crate::{
    config::Config,
    povo::corpos::{Corpos, DESPE, Molde, Junta, LONGE, OLHOS, posar, vestir},
    povo::esqueleto::Animo,
    povo::gestos::{self, GESTOS, Gestual, Palco},
    povo::jeito::Jeito,
    povo::olhar::{Cena, Modos, rumo_de},
    povo::rosto::{Cara, Genio, Rosto},
    jogo::eventos::Historia,
    jogo::jogador::Jogador,
    mundo::mapa::{Colisao, Mapa},
    jogo::vida::{Fala, Fase, Voz},
};

/// A esta distância o personagem ganha corpo; passando de `DESPE` (o de `corpos.rs`), devolve.
const VESTE: f32 = LONGE - 2.0;
/// Quem chega a esta distância é notado: o corpo se vira para ele.
const ATENTO: f32 = 9.0;
/// Segundos de paciência com um modelo que ainda está sendo lido, antes de vestir a reserva.
const ESPERA: f32 = 8.0;

struct Ficha {
    /// Nome no roteiro e do arquivo em `assets/gente/`.
    id: &'static str,
    /// Como aparece na frente da fala (`Acao::Dizer`).
    nome: &'static str,
    /// Modelo de rua que serve enquanto o próprio não existe.
    reserva: &'static str,
    voz: Voz,
}

const FICHAS: [Ficha; 15] = [
    Ficha { id: "raskolnikov", nome: "Raskólnikov", reserva: "estudante1", voz: Voz::Homem(2) },
    Ficha { id: "sonia", nome: "Sônia", reserva: "mulher1", voz: Voz::Mulher(1) },
    Ficha { id: "porfiri", nome: "Porfíri", reserva: "mercador1", voz: Voz::Homem(5) },
    Ficha { id: "svidrigailov", nome: "Svidrigáilov", reserva: "mercador2", voz: Voz::Homem(7) },
    Ficha { id: "marmieladov", nome: "Marmieládov", reserva: "velho1", voz: Voz::Velho },
    Ficha { id: "aliona", nome: "Aliona", reserva: "senhora1", voz: Voz::Mulher(6) },
    Ficha { id: "lizavieta", nome: "Lizavieta", reserva: "mulher2", voz: Voz::Mulher(3) },
    Ficha { id: "razumikhin", nome: "Razumíkhin", reserva: "estudante2", voz: Voz::Homem(1) },
    Ficha { id: "dunia", nome: "Dúnia", reserva: "mulher1", voz: Voz::Mulher(2) },
    Ficha { id: "pulkheria", nome: "Pulkhéria", reserva: "senhora1", voz: Voz::Mulher(5) },
    Ficha { id: "lujin", nome: "Lújin", reserva: "mercador2", voz: Voz::Homem(4) },
    Ficha { id: "nastacia", nome: "Nastácia", reserva: "mulher2", voz: Voz::Mulher(4) },
    Ficha { id: "porokh", nome: "Pórokh", reserva: "guarda1", voz: Voz::Homem(6) },
    Ficha { id: "katerina", nome: "Katerina", reserva: "mulher1", voz: Voz::Mulher(7) },
    Ficha { id: "mikolka", nome: "Mikolka", reserva: "operario1", voz: Voz::Homem(3) },
];

/// Como cada um olha e que cara traz, pelo que o livro conta deles.
fn genio(id: &str) -> Genio {
    let nada = Cara::default();
    let g = |encara, baixa, palpebra, boca, descanso| Genio { modos: Modos { encara, baixa }, descanso, palpebra, boca };
    match id {
        // Fala de olhos no chão, com a testa sempre um pouco aflita.
        "sonia" => g(0.45, 0.85, 0.08, 0.75, Cara { tristeza: 0.45, ..nada }),
        // Encara, quase não desvia, e a boca se diverte.
        "porfiri" => g(0.92, 0.05, 0.10, 1.0, Cara { alegria: 0.32, ..nada }),
        "svidrigailov" => g(0.95, 0.0, 0.14, 0.7, Cara { alegria: 0.14, desprezo: 0.10, ..nada }),
        "marmieladov" => g(0.6, 0.5, 0.34, 0.6, Cara { tristeza: 0.40, ..nada }),
        "aliona" => g(0.85, 0.1, 0.22, 0.7, Cara { raiva: 0.45, desprezo: 0.12, ..nada }),
        "lizavieta" => g(0.3, 0.8, 0.0, 0.8, Cara { medo: 0.18, ..nada }),
        "katerina" => g(0.8, 0.1, 0.0, 1.1, Cara { raiva: 0.25, tristeza: 0.35, ..nada }),
        "raskolnikov" => g(0.45, 0.6, 0.10, 0.85, Cara { raiva: 0.30, tristeza: 0.20, ..nada }),
        "razumikhin" => g(0.8, 0.1, 0.0, 1.15, Cara { alegria: 0.30, ..nada }),
        "dunia" => g(0.85, 0.1, 0.0, 0.9, Cara { raiva: 0.10, ..nada }),
        "pulkheria" => g(0.7, 0.4, 0.0, 0.9, Cara { tristeza: 0.35, alegria: 0.10, ..nada }),
        "lujin" => g(0.6, 0.1, 0.18, 0.8, Cara { desprezo: 0.30, ..nada }),
        "nastacia" => g(0.75, 0.1, 0.0, 1.15, Cara { alegria: 0.25, ..nada }),
        "porokh" => g(0.9, 0.0, 0.0, 1.15, Cara { raiva: 0.45, ..nada }),
        "mikolka" => g(0.4, 0.7, 0.0, 0.9, Cara { medo: 0.12, tristeza: 0.20, ..nada }),
        _ => Genio::COMUM,
    }
}

/// O roteiro só pode chamar à cena quem tem ficha.
pub fn conhecido(quem: &str) -> bool {
    FICHAS.iter().any(|f| f.id == quem)
}

/// De que é feito o corpo em cena: o vulto de formas simples, o tipo de rua ou o próprio modelo.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Feitio {
    Vulto,
    Reserva,
    Proprio,
}

struct Corpo {
    raiz: Entity,
    juntas: Vec<Entity>,
    molde: Option<usize>,
    feitio: Feitio,
}

/// O que o corpo faz na marca de uma cena dirigida.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pose {
    DePe,
    /// As duas mãos ocupadas com alguma coisa miúda.
    Ocupada,
    /// A mão aberta, erguida devagar, e o medo no rosto.
    Pasma,
    Caida,
}

/// A marca de um personagem numa cena dirigida: de onde entra, onde fica e como.
#[derive(Clone, Copy, Debug)]
pub struct Marca {
    pub quem: &'static str,
    /// Onde aparece, no mapa.
    pub de: Vec2,
    /// Para onde anda e onde fica.
    pub em: Vec2,
    /// Para onde se vira ao chegar, se não encara o jogador.
    pub giro: f32,
    pub pose: Pose,
    pub encara: bool,
    /// A que passo anda até a marca, em m/s.
    pub passo: f32,
}

/// As cenas dirigidas (`jogo/crime.rs`) escrevem aqui quem está em cena e onde. Quem tem
/// marca não espera de pé num lugar do mapa: anda até ela e faz o que ela manda.
#[derive(Resource, Default)]
pub struct Direcao(pub Vec<Marca>);

/// O lugar de quem está numa cena dirigida.
const EM_CENA: &str = "cena";

#[derive(Component)]
pub struct Personagem {
    pub ficha: usize,
    lugar: String,
    /// Para onde fica virado quando não há ninguém por perto, e para onde está agora.
    repouso: f32,
    rumo: f32,
    rosto: Rosto,
    gestual: Gestual,
    /// Quando entrou em cena.
    desde: f32,
    /// A última legenda dele que já ganhou voz.
    dito: String,
    corpo: Option<Corpo>,
    /// Passadas já dadas a caminho da marca, e quanto já foi ao chão (de 0 a 1).
    ciclo: f32,
    chao: f32,
    /// Há quanto tempo está na pose da marca.
    posando: f32,
}

impl Personagem {
    /// Quem é, pelo nome da ficha.
    pub fn id(&self) -> &'static str {
        FICHAS[self.ficha].id
    }

    /// Está numa cena dirigida, e não de pé num lugar do mapa.
    pub fn em_cena(&self) -> bool {
        self.lugar == EM_CENA
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, expor.run_if(|config: Res<Config>| config.expoe_elenco()).before(escalar).after(Fase::Historia));
    app.add_systems(Update, (escalar, encarnar, animar).chain().after(Fase::Historia));
}

/// Um canto livre perto da porta: do ponto de vista do lugar para o lado do prédio, fora das
/// paredes, da água e de cima de quem já está ali.
fn posto(vista: Vec2, alvo: Vec2, ficha: usize, ocupados: &[Vec2], mapa: &Mapa, colisao: Option<&Colisao>) -> Vec2 {
    let frente = (alvo - vista).try_normalize().unwrap_or(Vec2::X);
    let cabe = |p: Vec2| colisao.is_none_or(|c| c.livre(p, 0.45)) && !mapa.na_agua(p) && ocupados.iter().all(|o| o.distance(p) > 1.2);
    // Cada um começa a procurar por um lado, para dois no mesmo lugar não brigarem pelo canto.
    let lado = if ficha % 2 == 0 { 1.0 } else { -1.0 };
    for distancia in [2.6, 1.8, 3.4, 4.2] {
        for desvio in [0.0, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9, PI] {
            let p = vista + Vec2::from_angle(desvio * lado).rotate(frente) * distancia;
            if cabe(p) {
                return p;
            }
        }
    }
    vista + Vec2::from_angle(ficha as f32 * 2.4).rotate(frente) * 1.5
}

/// Para as fotos de conferência (`--ver '!elenco:N'`): os pedidos ficam em cena, falando sem parar.
fn expor(tempo: Res<Time>, config: Res<Config>, mut historia: ResMut<Historia>, mut elenco: Query<&mut Personagem>) {
    let pedidos: Vec<(String, String)> =
        config.ver.iter().filter(|v| v.0 == "!elenco").filter_map(|v| FICHAS.get(v.1 as usize)).map(|f| (f.id.to_owned(), "siennaia".to_owned())).collect();
    if historia.elenco != pedidos {
        historia.elenco = pedidos;
    }
    let agora = tempo.elapsed_secs();
    for mut p in &mut elenco {
        if !p.rosto.dizendo(agora) {
            p.rosto.dizer("Pobreza não é defeito, meu senhor; mas a miséria, ah, a miséria é um vício!", agora);
        }
    }
}

/// Põe em cena quem a história chamou e tira quem ela dispensou.
fn escalar(
    mut commands: Commands,
    tempo: Res<Time>,
    historia: Res<Historia>,
    direcao: Option<Res<Direcao>>,
    mapa: Res<Mapa>,
    colisao: Option<Res<Colisao>>,
    mut corpos: ResMut<Corpos>,
    servidor: Res<AssetServer>,
    em_cena: Query<(Entity, &Personagem, &Transform)>,
    mut visto: Local<Vec<(String, String)>>,
) {
    // Quem a história pôs num lugar, e quem uma cena dirigida chamou.
    let marcas = direcao.as_deref().map_or(&[][..], |d| d.0.as_slice());
    let pedidos: Vec<(String, String)> = historia.elenco.iter().cloned().chain(marcas.iter().map(|m| (m.quem.to_owned(), EM_CENA.to_owned()))).collect();
    if *visto == pedidos {
        return;
    }
    visto.clone_from(&pedidos);
    let mut ocupados: Vec<Vec2> = Vec::new();
    for (entidade, p, transform) in &em_cena {
        if pedidos.iter().any(|(quem, em)| quem == FICHAS[p.ficha].id && *em == p.lugar) {
            ocupados.push(transform.translation.xz());
        } else {
            commands.entity(entidade).despawn();
        }
    }
    for (quem, em) in &pedidos {
        let Some(ficha) = FICHAS.iter().position(|f| f.id == quem) else { continue };
        if em_cena.iter().any(|(_, p, _)| p.ficha == ficha && p.lugar == *em) {
            continue;
        }
        let (ponto, repouso) = if em == EM_CENA {
            let Some(marca) = marcas.iter().find(|m| m.quem == quem) else { continue };
            (marca.de, marca.giro)
        } else {
            let Some(lugar) = mapa.lugar(em) else { continue };
            let ponto = posto(lugar.vista, lugar.alvo, ficha, &ocupados, &mapa, colisao.as_deref());
            // De costas para a casa, olhando a rua por onde se chega.
            let para_a_rua = (lugar.vista - ponto).try_normalize().unwrap_or(Vec2::NEG_Y);
            (ponto, f32::atan2(-para_a_rua.x, -para_a_rua.y))
        };
        ocupados.push(ponto);
        commands.spawn((
            Personagem {
                ficha,
                lugar: em.clone(),
                repouso,
                rumo: repouso,
                rosto: Rosto::novo(ficha as f32 * 1.7, genio(quem)),
                gestual: Gestual::default(),
                desde: tempo.elapsed_secs(),
                dito: String::new(),
                corpo: None,
                ciclo: 0.0,
                chao: 0.0,
                posando: 0.0,
            },
            Transform::from_xyz(ponto.x, 0.0, ponto.y).with_rotation(Quat::from_rotation_y(repouso)),
            Visibility::default(),
        ));
        // O modelo começa a ser lido já, para estar pronto quando o jogador chegar.
        corpos.pedir(FICHAS[ficha].id, &servidor);
        info!("elenco: {} em {em} ({:.1}, {:.1})", FICHAS[ficha].nome, ponto.x, ponto.y);
    }
}

/// O vulto de quem não tem modelo nenhum: um casaco escuro e uma cabeça.
#[derive(Default)]
struct Vulto(Option<(Handle<Mesh>, Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>)>);

/// Dá corpo a quem está perto do jogador e melhora o corpo quando um modelo melhor chega.
fn encarnar(
    mut commands: Commands,
    tempo: Res<Time>,
    config: Res<Config>,
    mut corpos: ResMut<Corpos>,
    servidor: Res<AssetServer>,
    jogador: Single<&Transform, With<Jogador>>,
    mut elenco: Query<(Entity, &mut Personagem, &Transform), Without<Jogador>>,
    mut malhas: ResMut<Assets<Mesh>>,
    mut tintas: ResMut<Assets<StandardMaterial>>,
    mut vulto: Local<Vulto>,
) {
    if config.automatico() && !config.expoe_elenco() {
        return;
    }
    let agora = tempo.elapsed_secs();
    for (entidade, mut p, transform) in &mut elenco {
        let distancia = transform.translation.xz().distance(jogador.translation.xz());
        if distancia > DESPE {
            if let Some(corpo) = p.corpo.take() {
                commands.entity(corpo.raiz).despawn();
            }
            continue;
        }
        if distancia > VESTE && p.corpo.is_none() {
            continue;
        }
        let ficha = &FICHAS[p.ficha];
        corpos.pedir(ficha.id, &servidor);
        // Um modelo a caminho merece uns segundos de espera antes de se vestir outra coisa.
        let esperando = config.corpos && agora - p.desde < ESPERA;
        let melhor = if let Some(molde) = corpos.molde_de(ficha.id) {
            Some((Feitio::Proprio, Some(molde)))
        } else if let Some(molde) = corpos.molde_de(ficha.reserva).filter(|_| !(esperando && corpos.existe(ficha.id))) {
            Some((Feitio::Reserva, Some(molde)))
        } else {
            (!esperando).then_some((Feitio::Vulto, None))
        };
        let Some((feitio, molde)) = melhor else { continue };
        if p.corpo.as_ref().is_some_and(|c| c.feitio >= feitio) {
            continue;
        }
        if let Some(antigo) = p.corpo.take() {
            commands.entity(antigo.raiz).despawn();
        }
        let (raiz, juntas) = match molde {
            Some(indice) => {
                let molde = &corpos.moldes[indice];
                // O modelo olha para +Z; a gente, como o jogador, anda para -Z.
                vestir(&mut commands, molde, entidade, Transform::from_rotation(Quat::from_rotation_y(PI) * molde.esqueleto.acerto))
            }
            None => {
                let (tronco, cabeca, pano, pele) = vulto.0.get_or_insert_with(|| {
                    (
                        malhas.add(Capsule3d::new(0.21, 1.05)),
                        malhas.add(Sphere::new(0.115)),
                        tintas.add(StandardMaterial { base_color: Color::srgb(0.10, 0.09, 0.09), perceptual_roughness: 0.95, ..default() }),
                        tintas.add(StandardMaterial { base_color: Color::srgb(0.62, 0.50, 0.42), perceptual_roughness: 0.8, ..default() }),
                    )
                });
                let raiz = commands.spawn((ChildOf(entidade), Transform::default(), Visibility::Inherited)).id();
                commands.spawn((ChildOf(raiz), Mesh3d(tronco.clone()), MeshMaterial3d(pano.clone()), Transform::from_xyz(0.0, 0.74, 0.0)));
                commands.spawn((ChildOf(raiz), Mesh3d(cabeca.clone()), MeshMaterial3d(pele.clone()), Transform::from_xyz(0.0, 1.60, 0.0)));
                (raiz, Vec::new())
            }
        };
        p.corpo = Some(Corpo { raiz, juntas, molde, feitio });
    }
}

/// Parado, mas vivo: o corpo se vira para quem chega, a cabeça acompanha, e quem está com a
/// palavra na legenda gesticula e ganha voz.
fn animar(
    tempo: Res<Time>,
    corpos: Res<Corpos>,
    historia: Res<Historia>,
    direcao: Option<Res<Direcao>>,
    jogador: Single<&Transform, (With<Jogador>, Without<Personagem>, Without<Junta>)>,
    mut elenco: Query<(&mut Personagem, &mut Transform), Without<Junta>>,
    mut juntas: Query<&mut Transform, (With<Junta>, Without<Personagem>, Without<Jogador>)>,
    mut rostos: Query<&mut MorphWeights>,
    mut falas: MessageWriter<Fala>,
) {
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    if dt == 0.0 {
        return;
    }
    for (mut p, mut transform) in &mut elenco {
        let ficha = &FICHAS[p.ficha];
        // Numa cena dirigida, anda até a marca e faz o que ela manda.
        let marca = direcao.as_deref().filter(|_| p.em_cena()).and_then(|d| d.0.iter().find(|m| m.quem == ficha.id)).copied();
        let mut rapidez = 0.0;
        let mut para_onde = None;
        if let Some(marca) = marca {
            let falta = marca.em - transform.translation.xz();
            if falta.length() > 0.06 && marca.pose != Pose::Caida {
                let passo = falta.normalize() * (marca.passo * dt).min(falta.length());
                transform.translation += Vec3::new(passo.x, 0.0, passo.y);
                rapidez = marca.passo;
                p.ciclo += marca.passo * dt / 1.25;
                para_onde = Some(f32::atan2(-falta.x, -falta.y));
            }
            p.chao = (p.chao + if marca.pose == Pose::Caida { dt / 0.45 } else { -dt }).clamp(0.0, 1.0);
            p.posando = if rapidez == 0.0 && marca.pose != Pose::DePe { p.posando + dt } else { 0.0 };
        }
        let ate_mim = jogador.translation - transform.translation;
        let distancia = ate_mim.xz().length();
        let encara = marca.is_none_or(|m| m.encara);
        let alvo = match para_onde {
            Some(rumo) => rumo,
            None if encara && distancia < ATENTO && distancia > 0.3 => f32::atan2(-ate_mim.x, -ate_mim.z),
            None => marca.map_or(p.repouso, |m| m.giro),
        };
        if p.chao == 0.0 || rapidez > 0.0 {
            let falta = (alvo - p.rumo + PI).rem_euclid(TAU) - PI;
            p.rumo += falta * (if rapidez > 0.0 { 6.0 } else { 3.0 } * dt).min(1.0);
        }
        // Quem cai vai para o lado que a marca diz (`giro`), de bruços ou de costas conforme olhava.
        let tombo = 1.5 * p.chao * p.chao * (3.0 - 2.0 * p.chao);
        let para = marca.filter(|m| m.pose == Pose::Caida).map_or(p.rumo, |m| m.giro);
        let eixo = Vec3::new(-para.cos(), 0.0, para.sin());
        transform.rotation = Quat::from_axis_angle(eixo, tombo) * Quat::from_rotation_y(p.rumo);

        // A legenda é dele quando começa pelo nome: "Porfíri: ..." ou "Aliona Ivánovna: ...".
        let com_a_palavra = historia.na_tela.strip_prefix(ficha.nome).is_some_and(|resto| resto.starts_with([':', ' ']));
        if com_a_palavra && p.dito != historia.na_tela {
            p.dito.clone_from(&historia.na_tela);
            falas.write(Fala::de_pe(ficha.nome, ficha.voz, transform.translation, ""));
            let texto = historia.na_tela.split_once(':').map_or("", |(_, texto)| texto.trim());
            p.rosto.dizer(texto, agora);
        }
        let Some((molde, corpo)) = p.corpo.as_ref().and_then(|c| c.molde.map(|m| (m, c))) else { continue };
        if distancia > VESTE {
            continue;
        }
        let semente = p.ficha as f32 * 1.7;
        let Molde { esqueleto, alvos, .. } = &corpos.moldes[molde];
        let (raiz, falando) = (corpo.raiz, p.rosto.dizendo(agora));
        let olhos = Vec3::Y * (esqueleto.altura + OLHOS);
        let cena = Cena {
            jogador: rumo_de(transform.rotation.inverse() * (ate_mim - olhos)),
            distancia,
            comigo: com_a_palavra || distancia < 5.0,
            falando,
            ..default()
        };
        p.rosto.olhar_para(&cena, agora, dt);
        let cabeca = p.rosto.olhar.cabeca();
        let aceno = if falando { (agora * 6.0 + semente).sin() * 0.05 } else { 0.0 };
        let jeito = Jeito::do_elenco(ficha.id).unwrap_or_default();
        let caido = p.chao > 0.0;
        let animo = Animo { tempo: agora, semente, falando: falando && !caido, olhar: if caido { 0.0 } else { cabeca.x }, aceno: aceno - cabeca.y, jeito, rapidez, ciclo: p.ciclo, ..default() };
        // O elenco gesticula ao falar e não fica de estátua enquanto espera; na marca, faz o que ela pede.
        let posando = p.posando;
        let posado = |nome: &str, ida: f32, volta: f32| {
            let gesto = &GESTOS[gestos::indice(nome)? as usize];
            // Entra no gesto e fica indo e vindo no meio dele, sem nunca voltar ao repouso.
            let t = if posando <= ida { posando } else { ida + (volta - ida) * (0.5 - 0.5 * ((posando - ida) * 2.4).cos()) };
            Some((gesto, t))
        };
        let gesto = match marca.map(|m| m.pose).filter(|_| rapidez == 0.0) {
            Some(Pose::Ocupada) => posado("conta nos dedos", 0.4, 1.5),
            Some(Pose::Pasma) => posado("afasta com a mão", 0.6, 0.9),
            Some(Pose::Caida) => None,
            _ if rapidez > 0.0 => None,
            _ => p.gestual.viver(agora, &Palco { falando, parado: true, inquieto: jeito.inquieto, semente, ..default() }),
        };
        if let Some(corpo) = &p.corpo {
            posar(esqueleto, &animo, None, gesto, &corpo.juntas, &mut juntas);
        }
        if let Ok(mut pesos) = rostos.get_mut(raiz) {
            let cara = match marca.map(|m| m.pose) {
                Some(Pose::Pasma) => Cara { medo: 0.9, ..default() },
                _ => Cara::default(),
            };
            p.rosto.expressar(pesos.weights_mut(), alvos, cara, agora, dt);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_ficha_tem_um_nome_so_seu() {
        for (i, a) in FICHAS.iter().enumerate() {
            assert!(conhecido(a.id));
            for b in &FICHAS[i + 1..] {
                assert_ne!(a.id, b.id);
                // A fala é atribuída pelo começo da legenda: um nome não pode ser prefixo de outro.
                assert!(!a.nome.starts_with(b.nome) && !b.nome.starts_with(a.nome), "{} e {}", a.nome, b.nome);
            }
        }
    }
}
