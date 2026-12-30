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
    povo::corpos::{Corpos, DESPE, Junta, LONGE, posar, rosto_vivo, vestir},
    povo::esqueleto::Animo,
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

#[derive(Component)]
struct Personagem {
    ficha: usize,
    lugar: String,
    /// Para onde fica virado quando não há ninguém por perto, e para onde está agora.
    repouso: f32,
    rumo: f32,
    olhar: f32,
    /// Quando entrou em cena.
    desde: f32,
    /// A última legenda dele que já ganhou voz.
    dito: String,
    corpo: Option<Corpo>,
}

pub fn plugin(app: &mut App) {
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

/// Põe em cena quem a história chamou e tira quem ela dispensou.
fn escalar(
    mut commands: Commands,
    tempo: Res<Time>,
    historia: Res<Historia>,
    mapa: Res<Mapa>,
    colisao: Option<Res<Colisao>>,
    mut corpos: ResMut<Corpos>,
    servidor: Res<AssetServer>,
    em_cena: Query<(Entity, &Personagem, &Transform)>,
    mut visto: Local<Vec<(String, String)>>,
) {
    if *visto == historia.elenco {
        return;
    }
    visto.clone_from(&historia.elenco);
    let mut ocupados: Vec<Vec2> = Vec::new();
    for (entidade, p, transform) in &em_cena {
        if historia.elenco.iter().any(|(quem, em)| quem == FICHAS[p.ficha].id && *em == p.lugar) {
            ocupados.push(transform.translation.xz());
        } else {
            commands.entity(entidade).despawn();
        }
    }
    for (quem, em) in &historia.elenco {
        let Some(ficha) = FICHAS.iter().position(|f| f.id == quem) else { continue };
        if em_cena.iter().any(|(_, p, _)| p.ficha == ficha && p.lugar == *em) {
            continue;
        }
        let Some(lugar) = mapa.lugar(em) else { continue };
        let ponto = posto(lugar.vista, lugar.alvo, ficha, &ocupados, &mapa, colisao.as_deref());
        ocupados.push(ponto);
        // De costas para a casa, olhando a rua por onde se chega.
        let para_a_rua = (lugar.vista - ponto).try_normalize().unwrap_or(Vec2::NEG_Y);
        let repouso = f32::atan2(-para_a_rua.x, -para_a_rua.y);
        commands.spawn((
            Personagem { ficha, lugar: em.clone(), repouso, rumo: repouso, olhar: 0.0, desde: tempo.elapsed_secs(), dito: String::new(), corpo: None },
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
    if config.automatico() {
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
        let ate_mim = jogador.translation - transform.translation;
        let distancia = ate_mim.xz().length();
        let alvo = if distancia < ATENTO && distancia > 0.3 { f32::atan2(-ate_mim.x, -ate_mim.z) } else { p.repouso };
        let falta = (alvo - p.rumo + PI).rem_euclid(TAU) - PI;
        p.rumo += falta * (3.0 * dt).min(1.0);
        transform.rotation = Quat::from_rotation_y(p.rumo);

        // A legenda é dele quando começa pelo nome: "Porfíri: ..." ou "Aliona Ivánovna: ...".
        let falando = historia.na_tela.strip_prefix(ficha.nome).is_some_and(|resto| resto.starts_with([':', ' ']));
        if falando && p.dito != historia.na_tela {
            p.dito.clone_from(&historia.na_tela);
            falas.write(Fala::de_pe(ficha.nome, ficha.voz, transform.translation, ""));
        }
        let Some((molde, corpo)) = p.corpo.as_ref().and_then(|c| c.molde.map(|m| (m, c))) else { continue };
        if distancia > VESTE {
            continue;
        }
        let semente = p.ficha as f32 * 1.7;
        let local = transform.rotation.inverse() * ate_mim;
        let para_mim = f32::atan2(-local.x, -local.z).clamp(-1.1, 1.1);
        let interesse = (1.0 - (distancia - 5.0) / 6.0).clamp(0.0, 1.0);
        let passeio = (agora * 0.31 + semente).sin() * 0.22;
        let olhar = p.olhar + (passeio + (para_mim - passeio) * interesse - p.olhar) * (5.0 * dt).min(1.0);
        let animo = Animo { tempo: agora, semente, falando, olhar, aceno: if falando { (agora * 6.0 + semente).sin() * 0.07 } else { 0.0 }, ..default() };
        posar(&corpos.moldes[molde].esqueleto, &animo, None, &corpo.juntas, &mut juntas);
        if let Ok(mut rosto) = rostos.get_mut(corpo.raiz) {
            rosto_vivo(rosto.weights_mut(), agora, dt, semente, falando);
        }
        p.olhar = olhar;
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
