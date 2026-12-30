use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::Hdr,
    core_pipeline::{prepass::DepthPrepass, tonemapping::Tonemapping},
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel, ScreenSpaceTransmission, ScreenSpaceTransmissionQuality},
    post_process::bloom::Bloom,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal},
};

use crate::{
    config::Config,
    interface::entrada::{Intencao, LerEntrada},
    mundo::mapa::{Colisao, Mapa},
    jogo::vida::{Empurrao, Fim, Som, Viagem, Vida},
};

pub const ALTURA_OLHOS: f32 = 1.68;
const RAIO: f32 = 0.35;
const ANDANDO: f32 = 2.6;
const CORRENDO: f32 = 5.2;
const LIMITE_ARFAGEM: f32 = 1.5;

/// Comprimento do passo: a rota real do ensaio dividida pelos 730 passos do livro.
#[derive(Resource)]
pub struct Passo(pub f32);

#[derive(Component, Default)]
pub struct Jogador {
    pub guinada: f32,
    pub arfagem: f32,
    pub velocidade: Vec2,
    pub distancia: f32,
    /// Índice do último lugar visitado pela viagem rápida.
    pub lugar: usize,
    /// Inclinação da cabeça: vodca, delírio, o tranco de um empurrão.
    pub rolo: f32,
    abalo: f32,
}

impl Jogador {
    pub fn passos(&self, passo: &Passo) -> u32 {
        (self.distancia / passo.0) as u32
    }

    /// Vira o rosto para um ponto a `altura` metros do chão.
    pub fn olhar_para(&mut self, de: Vec2, alvo: Vec2, altura: f32) {
        let d = alvo - de;
        self.guinada = f32::atan2(-d.x, -d.y);
        self.arfagem = f32::atan2(altura - ALTURA_OLHOS, d.length().max(1.0)).clamp(-1.0, 1.0);
    }

    pub fn pose(&self, p: Vec2, balanco: f32) -> Transform {
        Transform::from_xyz(p.x, ALTURA_OLHOS + balanco, p.y)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, self.guinada, self.arfagem, self.rolo))
    }
}

/// Onde o jogador vai sentado neste quadro, quando alguém o leva (o coche de praça).
/// Quem leva preenche antes de `MoverJogador`; sem isso, anda-se a pé.
#[derive(Resource, Default)]
pub struct Assento(pub Option<Levado>);

#[derive(Clone, Copy)]
pub struct Levado {
    pub em: Vec2,
    /// Quanto os olhos ficam acima da altura de quem está de pé.
    pub alto: f32,
    /// Quanto o assento virou neste quadro: o olhar vira junto.
    pub virou: f32,
    /// Para onde o assento aponta, na mesma medida de `Jogador::guinada`.
    pub rumo: f32,
}

/// O jogador já está na posição final deste quadro.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MoverJogador;

pub fn plugin(app: &mut App) {
    app.init_resource::<Assento>()
        .add_systems(Startup, nascer)
        .configure_sets(Update, MoverJogador.after(LerEntrada))
        .add_systems(Update, mover.in_set(MoverJogador).run_if(|config: Res<Config>| !config.automatico()));
}

fn nascer(mut commands: Commands, config: Res<Config>, mapa: Res<Mapa>) -> Result {
    let id = config.em.as_deref().unwrap_or("stoliarny");
    let Some(indice) = mapa.lugares.iter().position(|l| l.id == id) else {
        let opcoes: Vec<&str> = mapa.lugares.iter().map(|l| l.id.as_str()).collect();
        return Err(format!("lugar desconhecido: {id}. Opções: {}", opcoes.join(", ")).into());
    };
    let lugar = &mapa.lugares[indice];
    let mut jogador = Jogador { lugar: indice, ..default() };
    if config.em.is_some() {
        jogador.olhar_para(lugar.vista, lugar.alvo, lugar.altura);
    } else {
        // O jogo abre na porta de Raskólnikov, já de frente para o caminho do ensaio.
        jogador.olhar_para(mapa.rota[0], mapa.ponto_na_rota(15.0), ALTURA_OLHOS);
    }
    if let Some(graus) = config.mira {
        jogador.arfagem = graus.to_radians();
    }
    let mut inicio = if config.em.is_some() { lugar.vista } else { mapa.rota[0] };
    if let Some((ponto, graus)) = config.aqui {
        (inicio, jogador.guinada) = (ponto, graus.to_radians());
    }
    let camera = commands.spawn((
        jogador.pose(inicio, 0.0),
        jogador,
        Camera3d::default(),
        Projection::from(PerspectiveProjection { fov: 62_f32.to_radians(), near: 0.08, far: 9_000.0, ..default() }),
        Hdr,
        Tonemapping::TonyMcMapface,
        // O brilho transborda do sol, das cúpulas e das janelas acesas.
        // Metade da resolução padrão: com brilho tão discreto não se nota, e são menos passes.
        Bloom { intensity: 0.16, max_mip_dimension: 256, ..Bloom::NATURAL },
        ColorGrading { global: ColorGradingGlobal { post_saturation: 1.04, ..default() }, ..default() },
        Msaa::Off,
        Fxaa::default(),
        DistanceFog::default(),
        // Copia a cena pronta antes de pintar a água, para ela ter o que espelhar.
        ScreenSpaceTransmission { steps: 1, quality: ScreenSpaceTransmissionQuality::Low },
    ))
    .id();
    if config.oclusao {
        // Escurece frestas, cantos e o pé das paredes: é o que cola as coisas no chão.
        commands.entity(camera).insert(ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Medium,
            constant_object_thickness: 0.5,
            ..default()
        });
    } else {
        // Sem a oclusão ainda vale desenhar a profundidade antes: com ela a placa só pinta o
        // que fica à vista, e o material da cidade é caro demais para ser pintado duas vezes.
        commands.entity(camera).insert(DepthPrepass);
    }
    Ok(())
}

fn mover(
    tempo: Res<Time>,
    intencao: Res<Intencao>,
    colisao: Res<Colisao>,
    mapa: Res<Mapa>,
    passo: Res<Passo>,
    vida: Res<Vida>,
    fim: Res<Fim>,
    assento: Res<Assento>,
    mut empurroes: MessageReader<Empurrao>,
    mut viagens: MessageReader<Viagem>,
    mut sons: MessageWriter<Som>,
    consulta: Single<(&mut Jogador, &mut Transform)>,
) {
    let (mut jogador, mut transform) = consulta.into_inner();
    if let Some(viagem) = viagens.read().last() {
        jogador.olhar_para(viagem.para, viagem.olhar, ALTURA_OLHOS);
        jogador.velocidade = Vec2::ZERO;
        *transform = jogador.pose(viagem.para, 0.0);
        return;
    }
    if fim.0.is_some() {
        return;
    }
    for empurrao in empurroes.read() {
        jogador.velocidade += empurrao.0;
        jogador.abalo = 0.45;
    }
    if intencao.viagem != 0 {
        let total = mapa.lugares.len() as i32;
        jogador.lugar = (jogador.lugar as i32 + intencao.viagem).rem_euclid(total) as usize;
        let lugar = &mapa.lugares[jogador.lugar];
        jogador.olhar_para(lugar.vista, lugar.alvo, lugar.altura);
        jogador.velocidade = Vec2::ZERO;
        *transform = jogador.pose(lugar.vista, 0.0);
        return;
    }
    let dt = tempo.delta_secs();
    if dt == 0.0 {
        return;
    }

    // Levado no coche: a cabeça é livre, o corpo vai com o assento.
    let levado = assento.0;
    jogador.guinada = (jogador.guinada + intencao.olhar.x + levado.map_or(0.0, |l| l.virou)) % std::f32::consts::TAU;
    jogador.arfagem = (jogador.arfagem + intencao.olhar.y).clamp(-LIMITE_ARFAGEM, LIMITE_ARFAGEM);
    if let Some(levado) = levado {
        jogador.velocidade = Vec2::ZERO;
        jogador.abalo = (jogador.abalo - dt).max(0.0);
        jogador.rolo = jogador.abalo * 0.25 * (tempo.elapsed_secs() * 31.0).sin();
        *transform = jogador.pose(levado.em, levado.alto);
        return;
    }

    let (sen, cos) = jogador.guinada.sin_cos();
    let frente = Vec2::new(-sen, -cos);
    let direita = Vec2::new(cos, -sen);
    let maxima = if intencao.correr { CORRENDO } else { ANDANDO } * vida.folego();
    let alvo = (frente * intencao.mover.y + direita * intencao.mover.x) * maxima;
    // Aceleração exponencial: mesma sensação em qualquer taxa de quadros.
    jogador.velocidade = alvo + (jogador.velocidade - alvo) * (-12.0 * dt).exp();

    // Passos curtos: as paredes são linhas, e um quadro lento não pode atravessá-las.
    let antes = transform.translation.xz();
    let deslocamento = jogador.velocidade * dt;
    let etapas = (deslocamento.length() / 0.2).ceil().max(1.0);
    let mut depois = antes;
    for _ in 0..etapas as u32 {
        depois = colisao.resolver(depois + deslocamento / etapas, RAIO);
    }
    // Mede o deslocamento real, então andar contra a parede não conta passo.
    let passos = jogador.passos(&passo);
    jogador.distancia += antes.distance(depois);
    if jogador.passos(&passo) != passos {
        let forca = if intencao.correr { 0.55 } else { 0.32 };
        sons.write(Som::aqui(["passo1", "passo2", "passo3", "passo4"][passos as usize % 4], forca));
    }

    // A cabeça denuncia o corpo: a vodca balança devagar, o delírio treme, o tranco sacode.
    let t = tempo.elapsed_secs();
    jogador.abalo = (jogador.abalo - dt).max(0.0);
    let tremor = ((30.0 - vida.consciencia) / 30.0).max(0.0) * 0.012 * (t * 23.0).sin();
    jogador.rolo = (t * 1.1).sin() * 0.06 * (vida.embriaguez / 60.0).min(1.0) + tremor + jogador.abalo * 0.25 * (t * 31.0).sin();

    let balanco = (jogador.distancia / passo.0 * std::f32::consts::PI).sin().abs() * 0.035;
    *transform = jogador.pose(depois, balanco);
}
