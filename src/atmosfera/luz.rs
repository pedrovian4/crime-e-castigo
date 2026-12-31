//! Luz, céu e relógio do mundo. O sol percorre o céu de Petersburgo em julho: nasce
//! antes das quatro, se põe perto das dez, e a noite branca nunca escurece de todo.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::renderer::{RenderDevice, RenderQueue},
};

use crate::{
    mundo::cidade::{ALTURA_LAMPIAO, AmbienteComum, Materiais},
    atmosfera::clima::{self, Clima, Tempo},
    povo::{corpos::CAMADA_DE_SOMBRA, pele},
    config::Config,
    interface::entrada::Intencao,
    jogo::jogador::MoverJogador,
    mundo::malha::suave,
    mundo::mapa::Mapa,
};

#[derive(Resource)]
pub struct Relogio {
    pub hora: f32,
    pub dia: u32,
    /// Horas de jogo por segundo real. Zero nos modos automáticos.
    pub ritmo: f32,
}

impl Relogio {
    /// Uma hora de jogo dura dois minutos: o dia inteiro cabe em 48.
    pub const RITMO: f32 = 1.0 / 120.0;

    pub fn avancar(&mut self, horas: f32) {
        self.hora += horas;
        while self.hora >= 24.0 {
            self.hora -= 24.0;
            self.dia += 1;
        }
    }

    pub fn texto(&self) -> String {
        format!("{:02}h{:02}", self.hora as u32, (self.hora.fract() * 60.0) as u32)
    }

    /// Direção do sol (x leste, y cima, z sul) a 60° de latitude, em julho.
    pub fn sol(&self) -> Vec3 {
        let a = (self.hora - 13.0) / 24.0 * TAU;
        let altura = 0.310 + 0.467 * a.cos();
        let chao = (1.0 - altura * altura).sqrt();
        Vec3::new(-a.sin() * chao, altura, a.cos() * chao)
    }
}

pub fn hora_de(nome: &str) -> Option<f32> {
    match nome {
        "tarde" => Some(19.0),
        "noite" => Some(0.5),
        "manha" => Some(8.0),
        "dia" => Some(13.0),
        outro => outro.parse().ok().filter(|h| (0.0..24.0).contains(h)),
    }
}

/// O que os outros sistemas precisam saber da hora: quanta noite há no ar.
#[derive(Resource, Default)]
pub struct Atmosfera {
    pub lampioes: f32,
    /// 0 de dia, 1 de noite fechada.
    pub noite: f32,
    /// Quanto o tempo tira a gente da rua: 0 nada, 1 aguaceiro.
    pub abrigo: f32,
    /// Passo de quem anda na rua: apertado na chuva, arrastado no calor.
    pub pressa: f32,
    pub tempo: Tempo,
    /// Graus à sombra e quanto chove (0 a 1): o que o corpo de quem anda na rua sente.
    pub graus: f32,
    pub chuva: f32,
    /// O vento ao rés do chão, em m/s: o que mexe na roupa de quem passa.
    pub vento: Vec2,
    /// Quanto a roupa de quem está na rua está molhada, e quanta lama há na barra (0 a 1).
    pub gente_molhada: f32,
    pub lama: f32,
    /// Debaixo de teto, de 0 a 1: a luz do céu quase não entra, a chuva não cai e a rua se ouve
    /// de longe. Quem leva o jogador para dentro de casa é que escreve aqui.
    pub dentro: f32,
    /// O ouvido de quem acabou de fazer o que fez, de 1 a 0: a cidade volta aos poucos.
    pub surdo: f32,
}

impl Atmosfera {
    /// Fração da gente que fica em casa, dada a parte que a noite sozinha recolheria.
    pub fn recolhe(&self, de_noite: f32) -> f32 {
        1.0 - (1.0 - self.noite * de_noite) * (1.0 - self.abrigo * 0.8)
    }
}

#[derive(Clone, Copy)]
struct Paleta {
    sol_cor: Vec3,
    sol_lux: f32,
    ceu_luz: Vec3,
    ceu_brilho: f32,
    zenite: Vec3,
    horizonte: Vec3,
    /// Clarão em volta do sol, no céu e na neblina.
    clarao: Vec3,
    neblina: Vec2,
    disco: Vec3,
    janelas: f32,
    vidros: f32,
    lampioes: f32,
    ouro: f32,
}

/// Luzes-chave pela altura do sol (seno da elevação). Entre eles, mistura linear.
const CHAVES: [(f32, Paleta); 4] = [
    (
        -0.13,
        Paleta {
            sol_cor: Vec3::new(0.55, 0.66, 1.0),
            sol_lux: 900.0,
            ceu_luz: Vec3::new(0.36, 0.46, 0.95),
            ceu_brilho: 300.0,
            zenite: Vec3::new(0.07, 0.10, 0.26),
            horizonte: Vec3::new(0.46, 0.44, 0.56),
            clarao: Vec3::new(0.78, 0.62, 0.60),
            neblina: Vec2::new(15.0, 560.0),
            disco: Vec3::ZERO,
            janelas: 3.2,
            vidros: 9.0,
            lampioes: 260_000.0,
            ouro: 0.12,
        },
    ),
    (
        0.0,
        Paleta {
            sol_cor: Vec3::new(0.80, 0.62, 0.74),
            sol_lux: 700.0,
            ceu_luz: Vec3::new(0.46, 0.48, 0.92),
            ceu_brilho: 560.0,
            zenite: Vec3::new(0.16, 0.22, 0.50),
            horizonte: Vec3::new(0.96, 0.58, 0.42),
            clarao: Vec3::new(1.0, 0.50, 0.24),
            neblina: Vec2::new(18.0, 600.0),
            disco: Vec3::new(9.0, 2.6, 0.8),
            janelas: 2.4,
            vidros: 6.0,
            lampioes: 200_000.0,
            ouro: 0.3,
        },
    ),
    (
        0.30,
        Paleta {
            sol_cor: Vec3::new(1.0, 0.70, 0.40),
            sol_lux: 13_000.0,
            ceu_luz: Vec3::new(0.50, 0.58, 1.0),
            ceu_brilho: 1_050.0,
            zenite: Vec3::new(0.30, 0.42, 0.72),
            horizonte: Vec3::new(1.0, 0.78, 0.52),
            clarao: Vec3::new(1.0, 0.66, 0.30),
            neblina: Vec2::new(25.0, 640.0),
            disco: Vec3::new(14.0, 8.0, 3.0),
            janelas: 0.5,
            vidros: 0.9,
            lampioes: 0.0,
            ouro: 0.55,
        },
    ),
    (
        0.62,
        // Meio-dia de calor: céu esbranquiçado de poeira, sombras curtas e duras.
        Paleta {
            sol_cor: Vec3::new(1.0, 0.93, 0.78),
            sol_lux: 12_000.0,
            ceu_luz: Vec3::new(0.62, 0.72, 1.0),
            ceu_brilho: 1_050.0,
            zenite: Vec3::new(0.30, 0.50, 0.82),
            horizonte: Vec3::new(0.90, 0.86, 0.72),
            clarao: Vec3::new(1.0, 0.94, 0.76),
            neblina: Vec2::new(40.0, 700.0),
            disco: Vec3::new(13.0, 12.0, 9.0),
            janelas: 0.0,
            vidros: 0.25,
            lampioes: 0.0,
            ouro: 0.5,
        },
    ),
];

fn paleta(altura: f32) -> Paleta {
    let i = CHAVES.iter().rposition(|(s, _)| altura >= *s).unwrap_or(0).min(CHAVES.len() - 2);
    let ((s0, a), (s1, b)) = (CHAVES[i], CHAVES[i + 1]);
    let t = ((altura - s0) / (s1 - s0)).clamp(0.0, 1.0);
    let f = |x: f32, y: f32| x + (y - x) * t;
    Paleta {
        sol_cor: a.sol_cor.lerp(b.sol_cor, t),
        sol_lux: f(a.sol_lux, b.sol_lux),
        ceu_luz: a.ceu_luz.lerp(b.ceu_luz, t),
        ceu_brilho: f(a.ceu_brilho, b.ceu_brilho),
        zenite: a.zenite.lerp(b.zenite, t),
        horizonte: a.horizonte.lerp(b.horizonte, t),
        clarao: a.clarao.lerp(b.clarao, t),
        neblina: a.neblina.lerp(b.neblina, t),
        disco: a.disco.lerp(b.disco, t),
        janelas: f(a.janelas, b.janelas),
        vidros: f(a.vidros, b.vidros),
        lampioes: f(a.lampioes, b.lampioes),
        ouro: f(a.ouro, b.ouro),
    }
}

/// O tempo que faz por cima da hora do dia: nuvem tira o sol e acinzenta o céu, chuva
/// escurece tudo e fecha o horizonte, neblina engole a rua.
fn encobrir(mut c: Paleta, clima: &Clima) -> Paleta {
    let tampa = suave(0.5, 0.95, clima.ar.nuvens);
    let peso = clima.ar.chuva;
    let cinza = |v: Vec3, quanto: f32| v.lerp(Vec3::splat(v.dot(Vec3::new(0.3, 0.5, 0.2))) * Vec3::new(0.93, 0.96, 1.0), quanto);
    c.sol_lux *= (1.0 - 0.9 * tampa) * (1.0 - 0.4 * peso);
    c.sol_cor = cinza(c.sol_cor, 0.6 * tampa);
    // Céu encoberto ilumina mais por igual; nuvem de chuva é escura.
    c.ceu_brilho *= (1.0 + 0.25 * tampa - 0.6 * peso).max(0.4);
    c.ceu_luz = cinza(c.ceu_luz, 0.75 * tampa);
    c.zenite = cinza(c.zenite, 0.85 * tampa) * (1.0 + 0.30 * tampa * (1.0 - peso) - 0.45 * peso);
    // A neblina é branca e sem cor, mesmo com o sol dourado por cima dela.
    c.horizonte = cinza(c.horizonte, (0.8 * tampa).max(0.85 * clima.neblina)) * (1.0 - 0.35 * peso);
    c.clarao = cinza(c.clarao, 0.9 * tampa) * (1.0 - 0.3 * tampa - 0.3 * peso);
    c.disco *= (1.0 - tampa) * (1.0 - tampa);
    // Calor parado: poeira de cal no ar, céu desbotado e o fim da rua sumindo num véu amarelado.
    let poeira = clima.abafo * (1.0 - tampa) * (1.0 - peso) * (c.sol_lux / 12_000.0).min(1.0);
    c.horizonte = c.horizonte.lerp(Vec3::new(0.93, 0.87, 0.72), 0.40 * poeira);
    c.zenite = c.zenite.lerp(Vec3::new(0.62, 0.70, 0.80), 0.35 * poeira);
    c.neblina.y -= 260.0 * poeira;
    let fecha = clima.neblina.max(0.5 * peso);
    c.neblina.x += (2.0 - c.neblina.x) * fecha;
    c.neblina.y += (320.0 - c.neblina.y) * peso;
    c.neblina.y += (75.0 - c.neblina.y) * clima.neblina;
    // Com o dia escuro de temporal, acende-se vela em casa.
    c.janelas += 1.8 * tampa * peso;
    c.vidros += 1.5 * tampa * peso;
    c.ouro *= 1.0 - 0.6 * tampa;
    c
}

/// De quanto em quanto tempo os materiais são repintados; o shader faz a passagem entre
/// uma pintura e outra, de modo que o vento não anda aos degraus.
const PINTURA: f32 = 0.25;
/// O vento do clima vai de 0 a pouco mais de 1; na rua, isso são metros por segundo.
const VENTO_NA_RUA: f32 = 9.0;

#[derive(Default)]
struct Pintura {
    quando: Option<f32>,
    /// Vento mostrado antes e depois da última pintura, e o instante dela no relógio do shader.
    vento: [Vec4; 2],
    instante: f32,
    /// Caminho já andado pelas duas camadas de nuvens.
    deriva: Vec4,
    relampago: bool,
    /// O `dentro` da última pintura: entrar ou sair de casa repinta na hora.
    dentro: f32,
}

/// Abaixo desta altura quem ilumina é o céu da noite branca, vindo do alto.
const TROCA: f32 = 0.035;
const LUZ_DA_NOITE: Vec3 = Vec3::new(-0.30, 0.62, -0.72);

#[derive(Component)]
struct Sol;

/// Acompanha a câmera a esta distância: o céu e o disco do sol nunca chegam perto.
#[derive(Component)]
struct Segue(Vec3);

#[derive(Component)]
struct LuzLampiao;

const LUZES: usize = 16;
const RAIO_CEU: f32 = 3_800.0;

pub fn plugin(app: &mut App) {
    app.init_resource::<Atmosfera>()
        .add_systems(Startup, montar)
        .add_systems(Update, (correr, clima::evoluir, aplicar).chain().before(MoverJogador))
        .add_systems(Update, (acompanhar, acender_lampioes).after(MoverJogador));
}

fn cor(v: Vec3) -> Color {
    Color::srgb(v.x, v.y, v.z)
}

fn montar(mut commands: Commands, config: Res<Config>, materiais: Res<Materiais>, mut malhas: ResMut<Assets<Mesh>>) {
    let ritmo = if config.automatico() { 0.0 } else { Relogio::RITMO };
    commands.insert_resource(Relogio { hora: config.hora, dia: 1, ritmo });
    commands.spawn((
        Sol,
        DirectionalLight { shadow_maps_enabled: config.sombras, ..default() },
        // O sol enxerga também a camada das malhas que só fazem sombra (`corpos.rs`).
        RenderLayers::from_layers(&[0, CAMADA_DE_SOMBRA]),
        // Cada cascata é uma vista a mais para o motor preparar, e nesta máquina o quadro é
        // limitado por isso (CPU do render), não por pixels. Medido: três cascatas até 220 m
        // custam 1,4 ms a mais que duas até 180 m, e nas fotos não se distingue uma da outra.
        CascadeShadowConfigBuilder { num_cascades: 2, first_cascade_far_bound: 18.0, maximum_distance: 180.0, overlap_proportion: 0.25, ..default() }.build(),
    ));

    // Cúpula do céu: o degradê, o sol e as nuvens são calculados no shader, pixel a pixel.
    const SETORES: u32 = 32;
    let alturas = [-12.0_f32, 0.0, 12.0, 28.0, 48.0, 70.0, 89.0];
    let mut pontos = Vec::new();
    for graus in alturas {
        let (sen, cos) = graus.to_radians().sin_cos();
        for k in 0..SETORES {
            let (z, x) = (k as f32 / SETORES as f32 * TAU).sin_cos();
            pontos.push(Vec3::new(x * cos, sen, z * cos));
        }
    }
    let mut indices = Vec::new();
    for anel in 0..alturas.len() as u32 - 1 {
        for k in 0..SETORES {
            let (a, b) = (anel * SETORES + k, anel * SETORES + (k + 1) % SETORES);
            indices.extend([a, b, b + SETORES, a, b + SETORES, a + SETORES]);
        }
    }
    let malha = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pontos.iter().map(|r| (*r * RAIO_CEU).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, pontos.iter().map(|r| (-*r).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0_f32; 2]; pontos.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0_f32; 4]; pontos.len()])
        .with_inserted_indices(Indices::U32(indices));
    commands.spawn((Segue(Vec3::ZERO), Mesh3d(malhas.add(malha)), MeshMaterial3d(materiais.ceu.clone()), NotShadowCaster));
    for _ in 0..LUZES {
        commands.spawn((
            LuzLampiao,
            PointLight { color: Color::srgb(1.0, 0.72, 0.38), range: 24.0, radius: 0.2, ..default() },
            Visibility::Hidden,
        ));
    }
}

fn correr(tempo: Res<Time>, intencao: Res<Intencao>, config: Res<Config>, mut relogio: ResMut<Relogio>) {
    // Segurar a tecla da hora é olhar o relógio de bolso; pular duas horas é atalho de quem
    // testa (com correr junto, ou pelo roteiro).
    let pulo = intencao.hora && (intencao.correr || config.roteirizado());
    let horas = tempo.delta_secs() * relogio.ritmo + if pulo { 2.0 } else { 0.0 };
    if horas > 0.0 {
        relogio.avancar(horas);
    }
}

/// Fração das janelas com luz: cresce ao anoitecer e míngua na madrugada.
fn janelas_acesas(hora: f32, escuro: f32) -> f32 {
    let madrugada = if (1.0..6.0).contains(&hora) { 0.25 } else if hora < 1.0 { 0.7 } else { 1.0 };
    0.55 * (escuro / 2.4).min(1.0) * madrugada
}

fn aplicar(
    tempo: Res<Time>,
    relogio: Res<Relogio>,
    clima: Res<Clima>,
    mapeados: Res<Materiais>,
    mut atmosfera: ResMut<Atmosfera>,
    (mut comum, aparelho, fila): (ResMut<AmbienteComum>, Res<RenderDevice>, Res<RenderQueue>),
    mut materiais: ResMut<Assets<StandardMaterial>>,
    mut ambiente: ResMut<GlobalAmbientLight>,
    mut fundo: ResMut<ClearColor>,
    sol: Single<(&mut DirectionalLight, &mut Transform), With<Sol>>,
    mut neblina: Single<&mut DistanceFog>,
    mut pintura: Local<Pintura>,
) {
    let rumo = relogio.sol();
    let c = encobrir(paleta(rumo.y), &clima);

    // A luz muda a cada quadro, para as sombras deslizarem em vez de saltar.
    let (mut luz, mut transform) = sol.into_inner();
    let de_dia = rumo.y > TROCA;
    // Perto da troca a luz direta quase some, e a mudança de direção passa despercebida.
    let passagem = ((rumo.y - TROCA).abs() / 0.05).clamp(0.0, 1.0);
    let direcao = if de_dia { rumo } else { LUZ_DA_NOITE.normalize() };
    luz.color = cor(c.sol_cor);
    luz.illuminance = c.sol_lux * (0.08 + 0.92 * passagem * passagem);
    *transform = Transform::from_translation(direcao).looking_at(Vec3::ZERO, Vec3::Y);

    // O resto (materiais, céu) quatro vezes por segundo; durante um relâmpago, a cada quadro.
    let agora = tempo.elapsed_secs();
    let relampago = clima.clarao > 0.003;
    let passou = pintura.quando.map_or(PINTURA, |q| agora - q);
    if passou < PINTURA && !relampago && !pintura.relampago && (pintura.dentro - atmosfera.dentro).abs() < 0.02 {
        return;
    }
    pintura.dentro = atmosfera.dentro;
    // Dentro de casa sobra um resto da luz do céu, pelas frestas.
    let do_ceu = 1.0 - 0.82 * atmosfera.dentro;
    // Quem já estava na rua quando o jogo abre na chuva já está molhado.
    if pintura.quando.is_none() {
        (atmosfera.gente_molhada, atmosfera.lama) = (if clima.ar.chuva > 0.05 { 1.0 } else { 0.0 }, clima.molhado);
    }
    pintura.quando = Some(agora);
    pintura.relampago = relampago;
    atmosfera.lampioes = c.lampioes;
    atmosfera.noite = ((0.12 - rumo.y) / 0.2).clamp(0.0, 1.0);
    atmosfera.abrigo = (clima.ar.chuva * 1.25).min(1.0).max(0.25 * clima.neblina);
    atmosfera.pressa = 1.0 + 0.45 * clima.ar.chuva.min(0.8) - 0.15 * clima.abafo * (1.0 - clima.ar.chuva);
    atmosfera.tempo = clima.tempo();
    atmosfera.graus = clima.temperatura(relogio.hora);
    atmosfera.chuva = clima.ar.chuva;
    atmosfera.vento = clima.vento() * VENTO_NA_RUA;
    atmosfera.gente_molhada = pele::molhar(atmosfera.gente_molhada, clima.ar.chuva, passou.min(1.0));
    atmosfera.lama = pele::enlamear(atmosfera.lama, clima.molhado, passou.min(1.0));
    // O clarão do relâmpago é luz fria que vem de todo lado, sem sombra.
    let raio = Vec3::new(0.72, 0.82, 1.0) * clima.clarao;
    // Parte da luz do céu vai pelo shader, que a faz vir de cima; o resto é ambiente plano.
    *ambiente = GlobalAmbientLight { color: cor(c.ceu_luz.lerp(Vec3::splat(0.6), 0.5)), brightness: (c.ceu_brilho * 0.4 + 4500.0 * clima.clarao) * do_ceu, ..default() };
    fundo.0 = cor(c.horizonte);
    neblina.color = cor(c.horizonte + raio * 0.5);
    neblina.directional_light_color = cor(if de_dia { c.clarao } else { c.horizonte });
    neblina.directional_light_exponent = 8.0;
    neblina.falloff = FogFalloff::Linear { start: c.neblina.x, end: c.neblina.y };

    // Alfa zero: o brilho não depende da exposição da câmera.
    let brilho = |r: f32, g: f32, b: f32, forca: f32| LinearRgba::new(r * forca, g * forca, b * forca, 0.0);
    if let Some(mut m) = materiais.get_mut(&mapeados.ouro) {
        m.emissive = brilho(1.0, 0.62, 0.16, c.ouro);
        // Em dia claro as agulhas douradas furam a névoa do horizonte; na bruma e na chuva, não.
        let fura = clima.neblina < 0.25 && clima.ar.chuva < 0.3;
        if m.fog_enabled == fura {
            m.fog_enabled = !fura;
        }
    }
    if let Some(mut m) = materiais.get_mut(&mapeados.vidro) {
        m.emissive = brilho(1.0, 0.66, 0.30, c.vidros);
    }
    if let Some(mut m) = materiais.get_mut(&mapeados.interior) {
        m.emissive = brilho(1.0, 0.62, 0.28, c.vidros * 0.45);
    }

    // Vento: o arrasto cresce com o quadrado da força. O shader vai do vento que mostrava
    // ao novo no tempo de uma pintura.
    let instante = tempo.elapsed_secs_wrapped();
    let andou = if instante < pintura.instante { 1.0 } else { ((instante - pintura.instante) / PINTURA).min(1.0) };
    let mostrado = pintura.vento[0].lerp(pintura.vento[1], andou);
    let sopro = clima.vento();
    let forca = sopro.length();
    let balanco = sopro * (forca * 0.9);
    pintura.vento = [mostrado, Vec4::new(balanco.x, balanco.y, 0.02 + 0.13 * forca, 0.0)];
    pintura.instante = instante;
    // As nuvens correm com o vento, a camada de baixo mais depressa.
    let corrida = clima.ar.rumo * (0.0010 + 0.0050 * clima.ar.vento) * passou.min(1.0);
    pintura.deriva = (pintura.deriva - Vec4::new(corrida.x, corrida.y, corrida.x * 2.2, corrida.y * 2.2)).fract_gl();

    let linear = |v: Vec3| cor(v).to_linear().to_vec3();
    let (zenite, horizonte, clarao) = (linear(c.zenite) + raio * 0.35, linear(c.horizonte) + raio * 0.45, linear(c.clarao));
    // A luz do céu é azulada, mas não tanto quanto o próprio céu: nuvens e fachadas a diluem.
    let azul = linear(c.ceu_luz);
    let ceu_luz = azul.lerp(Vec3::splat(azul.dot(Vec3::new(0.2126, 0.7152, 0.0722))), 0.55) * c.ceu_brilho + raio * 6000.0;
    // Luz do sol rebatida pelo calçamento: enche de tom quente o que está na sombra.
    let rebatida = linear(c.sol_cor) * Vec3::new(0.55, 0.48, 0.40) * (luz.illuminance * rumo.y.max(0.0) * 0.045);
    // Limiar de cobertura: céu limpo deixa passar só as nuvens mais densas.
    let nublado = 0.72 - 0.54 * clima.ar.nuvens;
    let escura = 1.0 - 0.5 * clima.ar.chuva;
    let acesas = janelas_acesas(relogio.hora, c.janelas);
    let disco = c.disco;
    // Com vento a água dos canais encrespa; no ar parado fica um espelho mole.
    let agua = Vec4::new(0.0, 0.0, 0.0, 0.16 + 0.42 * forca.min(1.2));
    let (vento_antes, vento, deriva) = (pintura.vento[0], pintura.vento[1], pintura.deriva);
    let (gente_molhada, lama) = (atmosfera.gente_molhada, atmosfera.lama);
    let direta = luz.color.to_linear().to_vec3() * luz.illuminance;
    comum.pintar(&aparelho, &fila, |d| {
        d.vento_antes = vento_antes;
        d.vento = vento;
        d.passo = Vec4::new(instante, 1.0 / PINTURA, clima.risco.x, clima.risco.y * 16.0);
        d.zenite = zenite.extend(0.0);
        d.horizonte = horizonte.extend(0.0);
        d.clarao = clarao.extend((disco.max_element() / 10.0).clamp(0.0, 1.0).max(0.25 * (1.0 - clima.ar.nuvens)));
        d.sol = rumo.extend(0.0);
        d.disco = if rumo.y > -0.03 { disco.extend(0.0) } else { Vec4::ZERO };
        d.luz = direcao.extend(0.0);
        d.ambiente = (ceu_luz * 0.6 * do_ceu).extend(0.0);
        d.ricochete = ((rebatida + ceu_luz * 0.08) * do_ceu).extend(0.0);
        d.janela = Vec4::new(2.6, 2.6, 2.6, acesas);
        d.nuvem = ((horizonte.lerp(clarao, 0.55) * 1.2 + 0.03) * escura + raio * 0.5).extend(nublado);
        d.sombra_nuvem = (zenite.lerp(horizonte, 0.5) * 0.85 * escura).extend(0.0);
        d.clima = Vec4::new(clima.molhado, clima.ar.chuva, clima.clarao, clima.neblina);
        d.deriva = deriva;
        d.agua = agua;
        d.gente = Vec4::new(gente_molhada, lama, 0.0, 0.0);
        d.direta = direta.extend(0.0);
    });
}

fn acompanhar(camera: Single<&Transform, With<Camera3d>>, mut seguidores: Query<(&mut Transform, &Segue), Without<Camera3d>>) {
    for (mut transform, segue) in &mut seguidores {
        transform.translation = camera.translation + segue.0;
    }
}

/// Poucas luzes de verdade, sempre nos lampiões mais próximos do jogador.
fn acender_lampioes(
    atmosfera: Res<Atmosfera>,
    mapa: Res<Mapa>,
    camera: Single<&Transform, With<Camera3d>>,
    mut luzes: Query<(&mut PointLight, &mut Transform, &mut Visibility), (With<LuzLampiao>, Without<Camera3d>)>,
    mut ultimo: Local<Option<(Vec2, f32)>>,
) {
    let aqui = camera.translation.xz();
    let lumens = atmosfera.lampioes;
    if ultimo.is_some_and(|(p, l)| l == lumens && p.distance(aqui) < 5.0) {
        return;
    }
    *ultimo = Some((aqui, lumens));
    let mut perto: Vec<Vec2> = Vec::new();
    if lumens > 1_000.0 {
        let bloco = Mapa::bloco_de(aqui);
        for z in -1..=1 {
            for x in -1..=1 {
                if let Some(b) = mapa.blocos.get(&(bloco + IVec2::new(x, z))) {
                    perto.extend(b.lampioes.iter().map(|l| l.0));
                }
            }
        }
        perto.sort_by(|a, b| a.distance_squared(aqui).total_cmp(&b.distance_squared(aqui)));
    }
    let mut perto = perto.into_iter();
    for (mut luz, mut transform, mut visivel) in &mut luzes {
        match perto.next() {
            Some(p) => {
                luz.intensity = lumens;
                transform.translation = Vec3::new(p.x, ALTURA_LAMPIAO + 0.2, p.y);
                *visivel = Visibility::Inherited;
            }
            None => *visivel = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_sol_de_julho_nasce_cedo_e_se_poe_tarde() {
        let em = |hora| Relogio { hora, dia: 1, ritmo: 0.0 }.sol();
        assert!(em(13.0).y > 0.75 && em(13.0).z > 0.0, "meio-dia: alto e ao sul");
        assert!(em(19.0).x < -0.9 && (0.25..0.36).contains(&em(19.0).y), "fim de tarde: baixo e a oeste");
        assert!(em(7.0).x > 0.9, "manhã: a leste");
        assert!(em(1.0).y < 0.0 && em(1.0).y > -0.2, "noite branca: o sol mal desce");
        assert!(em(21.0).y > 0.0 && em(22.5).y < 0.0, "poente perto das dez");
        for h in 0..96 {
            assert!((em(h as f32 / 4.0).length() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn a_luz_muda_sem_saltos() {
        let mut antes = paleta(-0.3);
        for i in 0..=220 {
            let depois = paleta(-0.3 + i as f32 * 0.005);
            assert!((depois.sol_lux - antes.sol_lux).abs() < 400.0);
            assert!(depois.zenite.distance(antes.zenite) < 0.02);
            antes = depois;
        }
        assert_eq!(paleta(-1.0).lampioes, CHAVES[0].1.lampioes);
        assert_eq!(paleta(1.0).lampioes, 0.0);
    }

    #[test]
    fn relogio_vira_o_dia() {
        let mut r = Relogio { hora: 23.5, dia: 1, ritmo: 0.0 };
        r.avancar(1.0);
        assert_eq!((r.dia, r.texto().as_str()), (2, "00h30"));
        assert_eq!(hora_de("tarde"), Some(19.0));
        assert_eq!(hora_de("6.5"), Some(6.5));
        assert_eq!(hora_de("25"), None);
    }
}
