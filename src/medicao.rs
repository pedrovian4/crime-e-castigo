//! Modos automáticos: percorre a rota do ensaio para medir FPS ou fotografar, e visita
//! os lugares do romance um a um. Sempre nas mesmas condições, para comparar versões.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    config::Config,
    povo::bichos::{Cao, Embarcar, Gesto},
    jogo::jogador::{Assento, Jogador, MoverJogador},
    mundo::mapa::Mapa,
    povo::corpos::Boleeiro,
    povo::elenco::Personagem,
    povo::multidao::Pessoa,
};

const DURACAO: f32 = 20.0;
/// Tempo para compilar shaders e estabilizar antes de medir.
const AQUECIMENTO: f32 = 4.0;
const FOTOS_EM: [f32; 5] = [0.02, 0.29, 0.6, 0.93, 1.0];
/// Tempo parado em cada lugar; a foto sai um pouco antes de partir.
const PARADA: f32 = 0.8;

/// Partes do quadro que o `--bench` mede à parte, em tempo de CPU.
#[derive(Clone, Copy)]
pub enum Trecho {
    Corpos,
    /// A multidão em três tempos: ver quem está em volta, andar, e trocar quem está na rua.
    Ver,
    Mover,
    Habitar,
}

static GASTO: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Soma ao trecho o tempo até o valor devolvido sair de cena.
#[must_use]
pub fn cronometrar(trecho: Trecho) -> Cronometro {
    Cronometro(trecho, Instant::now())
}

pub struct Cronometro(Trecho, Instant);

impl Drop for Cronometro {
    fn drop(&mut self) {
        GASTO[self.0 as usize].fetch_add(self.1.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

#[derive(Resource, Default)]
struct Medicao {
    quadros_ms: Vec<f32>,
    fotos: usize,
}

pub fn plugin(app: &mut App) {
    let rota = |config: Res<Config>| config.automatico() && !config.lugares && config.ver.is_empty();
    app.init_resource::<Medicao>().add_systems(
        Update,
        (
            percorrer.run_if(rota),
            visitar.run_if(|config: Res<Config>| config.lugares),
            espiar.run_if(|config: Res<Config>| !config.ver.is_empty()),
        )
            .in_set(MoverJogador),
    )
    .add_systems(Update, retratar.run_if(|config: Res<Config>| !config.retratos.is_empty()));
}

/// Fotografa o jogo normal (abertura, legendas, som ligado) nos instantes pedidos.
fn retratar(mut commands: Commands, tempo: Res<Time<Real>>, config: Res<Config>, mut feitos: Local<usize>, mut sair: MessageWriter<AppExit>) {
    let agora = tempo.elapsed_secs();
    match config.retratos.get(*feitos) {
        Some(&quando) if agora >= quando => {
            *feitos += 1;
            fotografar(&mut commands, &format!("retrato-{}", *feitos));
        }
        None if agora >= config.retratos.last().copied().unwrap_or(0.0) + 1.0 => {
            sair.write(AppExit::Success);
        }
        _ => {}
    }
}

fn fotografar(commands: &mut Commands, nome: &str) {
    if let Err(erro) = std::fs::create_dir_all("fotos") {
        error!("não consegui criar ./fotos: {erro}");
    }
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("fotos/{nome}.png")));
}

fn visitar(
    mut commands: Commands,
    tempo: Res<Time<Real>>,
    mapa: Res<Mapa>,
    mut medicao: ResMut<Medicao>,
    jogador: Single<(&mut Jogador, &mut Transform)>,
    mut sair: MessageWriter<AppExit>,
) {
    let (mut jogador, mut transform) = jogador.into_inner();
    let t = (tempo.elapsed_secs() - AQUECIMENTO + PARADA) / PARADA;
    let indice = (t.max(0.0) as usize).min(mapa.lugares.len() - 1);
    let lugar = &mapa.lugares[indice];
    jogador.lugar = indice;
    jogador.olhar_para(lugar.vista, lugar.alvo, lugar.altura);
    *transform = jogador.pose(lugar.vista, 0.0);

    if t >= indice as f32 + 0.8 && medicao.fotos == indice {
        medicao.fotos += 1;
        fotografar(&mut commands, &format!("{:02}-{}", indice + 1, lugar.id));
    }
    if t >= mapa.lugares.len() as f32 + 1.5 {
        sair.write(AppExit::Success);
    }
}

/// Vistas do cão, e o gesto em que cada uma o põe.
const GESTOS: [(&str, Option<Gesto>); 6] = [
    ("!cao", None),
    ("!perfil", None),
    ("!cheirar", Some(Gesto::Cheirar)),
    ("!cocar", Some(Gesto::Cocar)),
    ("!deitar", Some(Gesto::Deitar)),
    ("!sacudir", Some(Gesto::Sacudir)),
];

/// Fotografa vistas pedidas na linha de comando: perto do alvo de um lugar, olhando para ele.
fn espiar(
    mut commands: Commands,
    tempo: Res<Time<Real>>,
    config: Res<Config>,
    mapa: Res<Mapa>,
    mut medicao: ResMut<Medicao>,
    jogador: Single<(&mut Jogador, &mut Transform)>,
    gente: Query<&Transform, (With<Pessoa>, Without<Jogador>)>,
    elenco: Query<(&Personagem, &Transform), Without<Jogador>>,
    boleias: Query<&GlobalTransform, With<Boleeiro>>,
    mut caes: Query<(&Transform, &mut Cao), Without<Jogador>>,
    assento: Res<Assento>,
    palco: Option<Res<crate::povo::cenas::Palco>>,
    mut embarcar: MessageWriter<Embarcar>,
    mut sair: MessageWriter<AppExit>,
) {
    let (mut jogador, mut transform) = jogador.into_inner();
    let t = (tempo.elapsed_secs() - AQUECIMENTO + config.parada) / config.parada;
    let indice = (t.max(0.0) as usize).min(config.ver.len() - 1);
    let (id, distancia, altura) = &config.ver[indice];
    // Mede o FPS da segunda metade de cada parada, com o lugar já carregado.
    if t.fract() > 0.45 && t.fract() < 0.8 && medicao.fotos == indice {
        medicao.quadros_ms.push(tempo.delta_secs() * 1000.0);
    } else if !medicao.quadros_ms.is_empty() {
        let media = medicao.quadros_ms.iter().sum::<f32>() / medicao.quadros_ms.len() as f32;
        info!("vista {} ({id}): {:.0} FPS", medicao.fotos, 1000.0 / media);
        medicao.quadros_ms.clear();
    }
    // "!corrida:N:G" toma o coche mais próximo até o lugar N e olha G graus para o lado.
    if id == "!corrida" {
        match assento.0 {
            Some(levado) => {
                jogador.guinada = levado.rumo + altura.to_radians();
                jogador.arfagem = -0.10;
                *transform = jogador.pose(levado.em, levado.alto);
            }
            None => {
                embarcar.write(Embarcar { destino: (*distancia as usize).min(mapa.lugares.len() - 1) });
            }
        }
        if t >= indice as f32 + 0.8 && medicao.fotos == indice {
            medicao.fotos += 1;
            fotografar(&mut commands, &format!("ver-{}", indice + 1));
        }
        if t >= config.ver.len() as f32 + 1.5 {
            sair.write(AppExit::Success);
        }
        return;
    }
    // Gente de perto: "!gente" é o retrato, "!corpo" o corpo inteiro de frente, "!lado" de perfil;
    // "!coche" é o cocheiro na boleia, visto de lado e um pouco à frente.
    if let Some((recuo, lado, mira)) = match id.as_str() {
        "!gente" => Some((1.9, 0.5, 1.25)),
        // O enésimo do elenco, rosto cheio.
        "!elenco" => Some((0.62, 0.10, 1.55)),
        // O cão: "!cao" de três quartos, "!perfil" de lado; os outros o põem num gesto.
        "!cao" => Some((0.85, 0.55, 0.42)),
        "!perfil" => Some((0.1, 1.25, 0.36)),
        "!cheirar" | "!deitar" | "!sacudir" => Some((0.75, 1.0, 0.30)),
        // Do lado da perna que coça.
        "!cocar" => Some((0.75, -1.0, 0.30)),
        "!corpo" => Some((2.6, 1.0, 0.75)),
        // A cena de rua em curso (`--cena`), vista do lado de onde o jogador está.
        "!cena" => Some((5.0, 0.0, 1.0)),
        "!lado" => Some((0.3, 3.0, 0.75)),
        "!coche" => Some((1.6, 3.4, 1.15)),
        // O cavalo atrelado, de três quartos, e o coche inteiro de perfil.
        "!cavalo" => Some((2.3, 2.7, 1.1)),
        "!carro" => Some((0.4, 5.6, 1.0)),
        // Do banco do passageiro, olhando para as costas do cocheiro.
        "!banco" => Some((-0.86, 0.22, 1.5)),
        _ => None,
    } {
        // A enésima pessoa (ou boleia) mais próxima da saída.
        let saida = mapa.rota[0];
        let mut perto: Vec<(Vec3, Quat)> = if ["!coche", "!cavalo", "!carro", "!banco"].contains(&id.as_str()) {
            boleias.iter().map(|b| (b.translation(), b.rotation())).collect()
        } else if GESTOS.iter().any(|(nome, _)| nome == id) {
            caes.iter().map(|(c, _)| (c.translation, c.rotation)).collect()
        } else if id == "!cena" {
            let aqui = transform.translation.xz();
            palco.iter().flat_map(|p| &p.ativas).map(|cena| (Vec3::new(cena.centro.x, 0.0, cena.centro.y), Quat::from_rotation_arc(Vec3::NEG_Z, (aqui - cena.centro).extend(0.0).xzy().normalize_or(Vec3::X)))).take(1).collect()
        } else if id == "!elenco" {
            elenco.iter().filter(|(p, _)| p.ficha == *distancia as usize).map(|(_, t)| (t.translation, t.rotation)).collect()
        } else {
            gente.iter().map(|p| (p.translation, p.rotation)).collect()
        };
        perto.sort_by(|a, b| a.0.xz().distance(saida).total_cmp(&b.0.xz().distance(saida)));
        if let Some(&(onde, giro)) = perto.get(if id == "!elenco" || id == "!cena" { 0 } else { *distancia as usize }) {
            if let Some((_, Some(gesto))) = GESTOS.iter().find(|(nome, _)| nome == id)
                && let Some((_, mut cao)) = caes.iter_mut().find(|(c, _)| c.translation == onde)
            {
                cao.posar(*gesto);
            }
            let frente = (giro * Vec3::NEG_Z).xz();
            // A boleia fica dois metros atrás do meio do cavalo.
            let alvo = onde.xz() + frente * match id.as_str() { "!cavalo" => 2.1, "!carro" => 0.9, _ => 0.0 };
            let de = alvo + frente * recuo + frente.perp() * lado;
            jogador.olhar_para(de, alvo, mira + *altura);
            *transform = jogador.pose(de, 0.0);
        }
        if t >= indice as f32 + 0.8 && medicao.fotos == indice {
            medicao.fotos += 1;
            fotografar(&mut commands, &format!("ver-{}", indice + 1));
        }
        if t >= config.ver.len() as f32 + 1.5 {
            sair.write(AppExit::Success);
        }
        return;
    }
    // "@x/z/ax/az" põe a câmera num ponto qualquer do mapa, olhando para outro.
    let livre: Vec<f32> = id.strip_prefix('@').map(|v| v.split('/').filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
    let (de, alvo) = match (livre.as_slice(), mapa.lugar(id)) {
        (&[x, z, ax, az], _) => (Vec2::new(x, z), Vec2::new(ax, az)),
        (_, Some(lugar)) => (lugar.alvo + (lugar.vista - lugar.alvo).normalize_or_zero() * *distancia, lugar.alvo),
        _ => {
            error!("--ver: lugar desconhecido: {id}");
            sair.write(AppExit::error());
            return;
        }
    };
    // Nas vistas livres o segundo número ergue a câmera acima dos olhos (um mirante, uma janela).
    let erguida = if livre.is_empty() { 0.0 } else { *distancia };
    jogador.olhar_para(de, alvo, *altura - erguida);
    *transform = jogador.pose(de, 0.0);
    transform.translation.y += erguida;
    if t >= indice as f32 + 0.8 && medicao.fotos == indice {
        medicao.fotos += 1;
        fotografar(&mut commands, &format!("ver-{}", indice + 1));
    }
    if t >= config.ver.len() as f32 + 1.5 {
        sair.write(AppExit::Success);
    }
}

fn percorrer(
    mut commands: Commands,
    tempo: Res<Time<Real>>,
    config: Res<Config>,
    mapa: Res<Mapa>,
    mut medicao: ResMut<Medicao>,
    jogador: Single<(&mut Jogador, &mut Transform)>,
    janela: Single<&Window>,
    mut sair: MessageWriter<AppExit>,
) {
    let (mut jogador, mut transform) = jogador.into_inner();
    let t = (tempo.elapsed_secs() - AQUECIMENTO) / DURACAO;
    let total = mapa.comprimento_rota();
    let andado = t.clamp(0.0, 1.0) * total;
    let aqui = mapa.ponto_na_rota(andado);
    // Olha para um ponto adiante na rota, o que arredonda as curvas.
    let adiante = mapa.ponto_na_rota((andado + 9.0).min(total));
    if adiante.distance(aqui) > 0.5 {
        jogador.olhar_para(aqui, adiante, 2.6);
    }
    jogador.distancia = andado;
    *transform = jogador.pose(aqui, 0.0);

    if t < 0.0 {
        GASTO.iter().for_each(|g| g.store(0, Ordering::Relaxed));
        return;
    }
    if config.fotos {
        if medicao.fotos < FOTOS_EM.len() && t >= FOTOS_EM[medicao.fotos] {
            medicao.fotos += 1;
            fotografar(&mut commands, &format!("rota-{}", medicao.fotos));
        }
    } else {
        medicao.quadros_ms.push(tempo.delta_secs() * 1000.0);
    }

    // Folga no fim para a última foto terminar de gravar.
    if t >= 1.0 + 2.0 / DURACAO {
        if config.bench && !config.fotos {
            let r = janela.physical_size();
            println!(
                "{}x{}, {:.1}h, {} pedestres, sombras {}: {}",
                r.x,
                r.y,
                config.hora,
                config.npcs,
                if config.sombras { "ligadas" } else { "desligadas" },
                resumo(&mut medicao.quadros_ms)
            );
            let quadros = medicao.quadros_ms.len().max(1) as f64;
            let [corpos, ver, mover, habitar] = [Trecho::Corpos, Trecho::Ver, Trecho::Mover, Trecho::Habitar].map(|t| GASTO[t as usize].load(Ordering::Relaxed) as f64 / 1e6 / quadros);
            println!("CPU por quadro: corpos {corpos:.3} ms, multidão {:.3} ms (ver {ver:.3}, mover {mover:.3}, habitar {habitar:.3})", ver + mover + habitar);
        }
        sair.write(AppExit::Success);
    }
}

fn resumo(ms: &mut [f32]) -> String {
    if ms.is_empty() {
        return "nenhum quadro medido".into();
    }
    ms.sort_by(f32::total_cmp);
    let media = ms.iter().sum::<f32>() / ms.len() as f32;
    let piores = &ms[ms.len() - ms.len().div_ceil(100)..];
    let media_piores = piores.iter().sum::<f32>() / piores.len() as f32;
    format!(
        "média {:.0} FPS ({media:.1} ms), 1% pior {:.0} FPS, pior quadro {:.1} ms",
        1000.0 / media,
        1000.0 / media_piores,
        ms[ms.len() - 1]
    )
}
