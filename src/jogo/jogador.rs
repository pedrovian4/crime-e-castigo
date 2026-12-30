use std::f32::consts::{PI, TAU};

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
    mundo::mapa::{ALTO, Colisao, Mapa},
    jogo::altura::{self, Pes, Queda, Transposicao, Vertical},
    atmosfera::clima::Clima,
    interface::opcoes::Opcoes,
    jogo::impacto::{Contato, Impacto},
    jogo::vida::{Empurrao, Fim, Som, Viagem, Vida},
    mundo::mapa::Chao,
    povo::esqueleto::passada_de,
    povo::marcha::GradeDeGente,
};

pub const ALTURA_OLHOS: f32 = 1.68;
const RAIO: f32 = 0.35;
/// O meio-fio: quinze centímetros que agora o pé sente.
const MEIO_FIO: f32 = 0.15;
/// Passo de quem não tem pressa (Alt, ou o analógico pela metade).
const PASSEANDO: f32 = 1.3;
const ANDANDO: f32 = 2.6;
const CORRENDO: f32 = 5.2;
/// Sem fôlego, a corrida cai para isto.
const TROTE: f32 = 3.4;
const LIMITE_ARFAGEM: f32 = 1.5;
/// Parado, o olhar gira até aqui sem os pés saírem do lugar.
const GIRO_LIVRE: f32 = 0.87;
/// Quanto o corpo gira a cada passo dado no lugar.
const GIRO_POR_PASSO: f32 = 0.75;
/// Quanto a câmera avança quando se olha para o chão: é o pescoço que dobra.
const AVANCO: f32 = 0.08;
/// Perna de um homem de 1,78 m, até o modelo chegar e dizer a dele.
const PERNA: f32 = 0.86;

/// Comprimento do passo **da história**: a rota real do ensaio dividida pelos 730 passos do
/// livro. Não é o passo das pernas, que encurta e alonga com a pressa: esse é a [`Pisada`].
#[derive(Resource)]
pub struct Passo(pub f32);

/// Um pé do jogador tocou o chão. Sai do ciclo das pernas, o mesmo que desenha o corpo e
/// balança a câmera: som, tranco no controle e o que os outros ouvem partem daqui.
#[derive(Message, Clone, Copy, Debug)]
pub struct Pisada {
    /// 0 esquerdo, 1 direito.
    pub pe: usize,
    /// De 0 (pé ante pé) a 1 (correndo).
    pub forca: f32,
    pub chao: Chao,
    /// Até onde se ouve, em metros: correr na ponte ou na poça denuncia.
    pub ruido: f32,
}

/// A rampa da velocidade (o coeficiente da exponencial). O movimento começa sempre no mesmo
/// quadro; o que muda é o peso: o corpo demora um passo a arrancar, planta o pé para parar e
/// derrapa ao inverter correndo. Fraco de fome ou de sono, arranca ainda mais devagar.
pub fn rampa(velocidade: Vec2, alvo: Vec2, correndo: bool, fraco: bool) -> f32 {
    if alvo.length_squared() < 1e-4 {
        16.0
    } else if velocidade.dot(alvo) < -0.05 {
        if correndo { 7.0 } else { 12.0 }
    } else if alvo.length() > velocidade.length() + 0.05 {
        if fraco { 6.0 } else { 9.0 }
    } else {
        12.0
    }
}

/// O fôlego, de 0 a 1, `dt` segundos depois. O corpo são corre uns doze segundos e recupera
/// em nove; `saude` (1 são, menos com fome, sono ou vodca) encurta um e alonga o outro.
pub fn folego_depois(folego: f32, correndo: bool, saude: f32, dt: f32) -> f32 {
    if correndo { (folego - dt / (12.0 * saude)).max(0.0) } else { (folego + dt * saude / 9.0).min(1.0) }
}

/// A menor volta de `de` até `para`, em radianos, entre -pi e pi.
pub fn volta(de: f32, para: f32) -> f32 {
    (para - de + PI).rem_euclid(TAU) - PI
}

/// Para onde o corpo aponta, separado de para onde se olha. Parado, os pés ficam onde estão
/// enquanto o olhar não passa de [`GIRO_LIVRE`]; passando, o corpo vai atrás até alcançar.
/// Andando (`anda` é o rumo do movimento), segue o chão, sem deixar o olhar muito para trás.
/// Devolve o novo rumo e se o corpo está virando no lugar.
pub fn rumo_do_corpo(corpo: f32, virando: bool, olhar: f32, anda: Option<f32>, dt: f32) -> (f32, bool) {
    match anda {
        Some(rumo) => {
            // De costas, anda-se de ré: o corpo não dá meia-volta.
            let pelo_chao = volta(olhar, rumo);
            let pelo_chao = if pelo_chao.abs() > 1.75 { volta(olhar, rumo + PI) } else { pelo_chao };
            let alvo = olhar + pelo_chao.clamp(-0.6, 0.6);
            (corpo + volta(corpo, alvo) * (1.0 - (-9.0 * dt).exp()), false)
        }
        None => {
            let falta = volta(corpo, olhar);
            let virando = if virando { falta.abs() > 0.08 } else { falta.abs() > GIRO_LIVRE };
            if !virando {
                return (corpo, false);
            }
            // Mais depressa quanto mais longe, sem nunca passar do olhar.
            let giro = (2.2 + 3.0 * falta.abs()) * dt;
            (corpo + falta.signum() * giro.min(falta.abs()), true)
        }
    }
}

/// Quantas pisadas cabem até este ponto do ciclo: duas por passada, a esquerda no começo.
pub fn pisadas(ciclo: f32) -> i32 {
    (ciclo * 2.0).floor() as i32
}

/// O quanto a cabeça sai do lugar no passo: (para a esquerda do corpo, para cima), em metros.
/// A cabeça real balança mais; o ouvido interno desconta a maior parte, e a câmera também.
pub fn balanco_da_cabeca(ciclo: f32, rapidez: f32) -> Vec2 {
    let anda = ((rapidez - 0.08) / 0.42).clamp(0.0, 1.0);
    let corre = ((rapidez - 2.2) / 1.4).clamp(0.0, 1.0);
    let fi = TAU * ciclo;
    // Mais baixa quando o pé chega, mais alta com o corpo em cima dele.
    let sobe = (fi.sin().abs() - 0.6) * (0.016 + 0.014 * corre) * anda;
    // Pende para o pé de apoio: esquerdo na primeira metade do ciclo.
    let pende = 0.005 * anda * (1.0 - corre) * (fi - 0.3).sin();
    Vec2::new(pende, sobe)
}

#[derive(Component, Default)]
pub struct Jogador {
    pub guinada: f32,
    pub arfagem: f32,
    pub velocidade: Vec2,
    pub distancia: f32,
    /// Índice do último lugar visitado pela viagem rápida.
    pub lugar: usize,
    /// Inclinação da cabeça: vodca, delírio, o peso na mão.
    pub rolo: f32,
    /// O que os impactos fazem com a cabeça agora: giro (arfagem, guinada, rolo) e deslocamento.
    pub tranco: (Vec3, Vec3),
    /// De 0 a 1. Em zero, a corrida vira trote até ele voltar.
    pub folego: f32,
    ofegante: bool,
    /// Quanto o passo balança a câmera, de 0 a 1 (vem das opções).
    pub balanco: f32,
    /// Seguro pelo pulso: não sai do lugar.
    pub preso: bool,
    /// Com a mão no bolso de alguém, o passo se ajusta ao dela (m/s). Vale por um quadro.
    pub acompanha: Option<f32>,
    /// Onde os pés estão. A câmera fica a um palmo disto, não em cima.
    pub em: Vec2,
    /// Para onde o corpo aponta; o olhar é a `guinada`.
    pub corpo: f32,
    virando: bool,
    /// Passadas completas das pernas, duas pisadas cada; a fração é o ponto do ciclo.
    pub ciclo: f32,
    /// A velocidade de fato, alisada: é ela que dá o tamanho da passada.
    pub rapidez: f32,
    /// Comprimento da perna.
    pub perna: f32,
    /// Peso que a mão direita leva, em quilos: pende o ombro e a linha do horizonte.
    pub carga: f32,
    /// De 0 a 1, o quanto o olhar desce para o casaco aberto.
    pub baixa: f32,
    /// O que atrapalha a corrida, de 0 a 1: o machado preso no laço, sob o braço.
    pub estorvo: f32,
    /// A altura dos pés e o que os tira do chão (`altura.rs`).
    pub vertical: Vertical,
    /// Agachado por querer, e o quanto o corpo já desceu (0 a 1).
    pub agachado: bool,
    pub agacha: f32,
    /// Há quantos segundos está agachado.
    pub agachado_ha: f32,
    /// Passando por cima de uma banca, de um barril.
    pub passando: Option<Transposicao>,
    /// Quando pulou ou passou por cima de algo pela última vez: a rua repara.
    pub pulou: Option<f32>,
    /// Quanto a câmera ainda afunda do último pouso, em metros.
    afunda: f32,
    /// Derrubado numa briga: no chão até levantar. E o quanto o corpo já desceu, de 0 a 1.
    pub derrubado: bool,
    pub caido: f32,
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
        let (giro, desloca) = self.tranco;
        let olhar = Quat::from_euler(EulerRot::YXZ, self.guinada + giro.y, self.mira() + giro.x, self.rolo + giro.z);
        Transform::from_translation(Vec3::new(p.x, ALTURA_OLHOS + balanco, p.y) + Quat::from_rotation_y(self.guinada) * desloca).with_rotation(olhar)
    }

    /// Quanto o corpo está encolhido, de 0 a 1: agachado, ou passando sentado por cima de algo.
    pub fn encolhido(&self) -> f32 {
        self.agacha.max(self.passando.map_or(0.0, |p| p.corpo().2))
    }

    /// Onde os olhos ficam em relação à altura de quem está de pé na rua: os pés sobem no
    /// meio-fio e no pulo, o corpo desce agachado, o joelho cede antes de saltar e ao pousar.
    pub fn erguido(&self) -> f32 {
        let caido = self.caido * self.caido * (3.0 - 2.0 * self.caido);
        self.vertical.alto - altura::DESCE_AGACHADO * self.encolhido() * (1.0 - caido) - 0.04 * self.vertical.dobra() - self.afunda - 1.32 * caido
    }

    /// Sem fôlego: o que faz, faz mais fraco.
    pub fn ofegante(&self) -> bool {
        self.ofegante
    }

    /// De pé, com os pés na rua: é como chega quem viaja, quem vai de coche, quem acorda.
    pub fn aprumar(&mut self) {
        self.vertical.pousar(0.0);
        (self.agachado, self.agacha, self.agachado_ha, self.passando, self.afunda) = (false, 0.0, 0.0, None, 0.0);
        (self.derrubado, self.caido) = (false, 0.0);
    }

    /// A inclinação de fato do olhar: com o casaco aberto, ele desce para os bolsos.
    pub fn mira(&self) -> f32 {
        self.arfagem + (-0.92 - self.arfagem) * self.baixa
    }

    /// Os pés estão dando passos no lugar para o corpo alcançar o olhar.
    pub fn virando(&self) -> bool {
        self.virando
    }

    /// Para onde aponta o olhar, no chão.
    pub fn frente(&self) -> Vec2 {
        let (sen, cos) = self.guinada.sin_cos();
        Vec2::new(-sen, -cos)
    }

    /// Onde ficam os olhos em relação aos pés, no chão: quem olha para baixo dobra o pescoço.
    pub fn avanco(&self) -> Vec2 {
        self.frente() * AVANCO * (-self.mira() / 1.2).clamp(0.0, 1.0)
    }

    /// A câmera de quem está de pé em `em`, com o balanço do passo.
    fn de_pe(&self) -> Transform {
        let balanco = balanco_da_cabeca(self.ciclo, self.rapidez) * self.balanco;
        let (sen, cos) = self.corpo.sin_cos();
        let esquerda = Vec2::new(-cos, sen);
        self.pose(self.em + self.avanco() + esquerda * balanco.x, balanco.y + self.erguido())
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
        .add_message::<Pisada>()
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
    let mut jogador = Jogador { lugar: indice, perna: PERNA, folego: 1.0, balanco: 1.0, ..default() };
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
    (jogador.em, jogador.corpo) = (inicio, jogador.guinada);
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
    vida: Res<Vida>,
    fim: Res<Fim>,
    assento: Res<Assento>,
    mut empurroes: MessageReader<Empurrao>,
    mut viagens: MessageReader<Viagem>,
    mut sons: MessageWriter<Som>,
    mut pisou: MessageWriter<Pisada>,
    (opcoes, clima, grade): (Res<Opcoes>, Option<Res<Clima>>, Option<Res<GradeDeGente>>),
    mut impactos: MessageWriter<Impacto>,
    mut respiro: Local<f32>,
    consulta: Single<(&mut Jogador, &mut Transform)>,
) {
    let (mut jogador, mut transform) = consulta.into_inner();
    if jogador.balanco != opcoes.balanco {
        jogador.balanco = opcoes.balanco;
    }
    if let Some(viagem) = viagens.read().last() {
        jogador.olhar_para(viagem.para, viagem.olhar, ALTURA_OLHOS);
        (jogador.velocidade, jogador.em, jogador.corpo, jogador.rapidez) = (Vec2::ZERO, viagem.para, jogador.guinada, 0.0);
        jogador.aprumar();
        *transform = jogador.pose(viagem.para, 0.0);
        return;
    }
    if fim.0.is_some() {
        return;
    }
    for empurrao in empurroes.read() {
        jogador.velocidade += empurrao.0;
        // O tranco vem do lado de quem empurrou, visto da câmera.
        let de = -empurrao.0.normalize_or_zero();
        let (sen, cos) = jogador.guinada.sin_cos();
        let rumo = Vec3::new(de.dot(Vec2::new(cos, -sen)), 0.0, de.dot(Vec2::new(sen, cos)));
        impactos.write(Impacto::novo(Contato::Pancada, rumo, (empurrao.0.length() / 6.5).min(1.0)));
    }
    if intencao.viagem != 0 {
        let total = mapa.lugares.len() as i32;
        jogador.lugar = (jogador.lugar as i32 + intencao.viagem).rem_euclid(total) as usize;
        let lugar = &mapa.lugares[jogador.lugar];
        jogador.olhar_para(lugar.vista, lugar.alvo, lugar.altura);
        (jogador.velocidade, jogador.em, jogador.corpo, jogador.rapidez) = (Vec2::ZERO, lugar.vista, jogador.guinada, 0.0);
        jogador.aprumar();
        *transform = jogador.pose(lugar.vista, 0.0);
        return;
    }
    let dt = tempo.delta_secs();
    if dt == 0.0 {
        return;
    }

    // Levado no coche: a cabeça é livre, o corpo vai com o assento.
    let levado = assento.0;
    jogador.guinada = (jogador.guinada + intencao.olhar.x + levado.map_or(0.0, |l| l.virou)) % TAU;
    jogador.arfagem = (jogador.arfagem + intencao.olhar.y).clamp(-LIMITE_ARFAGEM, LIMITE_ARFAGEM);
    if let Some(levado) = levado {
        jogador.velocidade = Vec2::ZERO;
        jogador.rolo = 0.0;
        (jogador.em, jogador.corpo, jogador.rapidez) = (levado.em, levado.rumo, 0.0);
        jogador.aprumar();
        *transform = jogador.pose(levado.em, levado.alto);
        return;
    }

    let (sen, cos) = jogador.guinada.sin_cos();
    let frente = Vec2::new(-sen, -cos);
    let direita = Vec2::new(cos, -sen);
    // Correr gasta um fôlego curto. Sem barra: a respiração sobe e a corrida cai para um trote.
    let saude = vida.folego();
    let correndo = intencao.correr && intencao.mover != Vec2::ZERO;
    jogador.folego = folego_depois(jogador.folego, correndo && jogador.rapidez > TROTE, saude, dt);
    jogador.ofegante = if jogador.ofegante { jogador.folego < 0.35 } else { jogador.folego <= 0.0 };
    *respiro -= dt;
    if jogador.folego < 0.55 && *respiro <= 0.0 {
        *respiro = 0.55 + 0.7 * jogador.folego;
        sons.write(Som::aqui("folego", 0.15 + 0.75 * (0.55 - jogador.folego)));
    }
    let corrida = if jogador.ofegante { TROTE } else { CORRENDO };
    let mut maxima = if intencao.correr { corrida * (1.0 - jogador.estorvo) } else if intencao.devagar { PASSEANDO } else { ANDANDO } * saude;
    let agora = tempo.elapsed_secs();

    // Passando por cima de alguma coisa: o corpo vai sozinho até o outro lado.
    if let Some(mut passagem) = jogador.passando {
        passagem.t += dt;
        let (em, alto, _) = passagem.corpo();
        let andou = jogador.em.distance(em);
        (jogador.em, jogador.velocidade, jogador.vertical.alto) = (em, Vec2::ZERO, alto);
        jogador.rapidez += (andou / dt - jogador.rapidez) * (1.0 - (-8.0 * dt).exp());
        jogador.passando = Some(passagem);
        if passagem.acabou() {
            jogador.passando = None;
            jogador.vertical.pousar(passagem.fim);
            jogador.afunda = 0.05;
            sons.write(Som::aqui(mapa.chao_em(em, 0.0).som(), 0.5));
            impactos.write(Impacto::novo(Contato::Queda, Vec3::Y, 0.35));
        }
        jogador.afunda *= (-9.0 * dt).exp();
        *transform = jogador.de_pe();
        return;
    }

    // Agachar e levantar. Correr levanta; agachado anda-se devagar.
    if intencao.agachar && !jogador.vertical.no_ar && jogador.caido == 0.0 {
        jogador.agachado = !jogador.agachado;
    }
    if intencao.correr && intencao.mover != Vec2::ZERO {
        jogador.agachado = false;
    }
    jogador.agacha = (jogador.agacha + if jogador.agachado { dt } else { -dt } / altura::TEMPO_DE_AGACHAR).clamp(0.0, 1.0);
    jogador.agachado_ha = if jogador.agachado { jogador.agachado_ha + dt } else { 0.0 };
    if jogador.agachado {
        maxima = maxima.min(altura::PASSO_AGACHADO);
    }
    if let Some(dela) = jogador.acompanha.take() {
        maxima += (dela.min(maxima) - maxima) * 0.8;
    }
    // No chão: cai em quatro décimos, levanta em um segundo.
    jogador.caido = (jogador.caido + if jogador.derrubado { dt / 0.4 } else { -dt / 1.0 }).clamp(0.0, 1.0);
    let anda = if jogador.preso || jogador.caido > 0.0 { Vec2::ZERO } else { intencao.mover };
    // Bêbado, o rumo escorrega uns graus para um lado e para o outro, devagar.
    let deriva = Vec2::from_angle(0.105 * (tempo.elapsed_secs() * 0.7).sin() * (vida.embriaguez / 60.0).min(1.0));
    let alvo = deriva.rotate(frente * anda.y + direita * anda.x) * maxima;
    // Exponencial: mesma sensação em qualquer taxa de quadros. O peso está na rampa, não na espera.
    // No ar quase não se manda no rumo.
    let peso = rampa(jogador.velocidade, alvo, intencao.correr, saude < 1.0) * if jogador.vertical.no_ar { altura::MANDO_NO_AR } else { 1.0 };
    jogador.velocidade = alvo + (jogador.velocidade - alvo) * (-peso * dt).exp();

    // Espaço: com alguma coisa baixa à frente, passa por cima dela; senão, pula.
    let antes = jogador.em;
    let pode = !jogador.preso && !jogador.ofegante && jogador.folego > 0.08 && jogador.caido == 0.0;
    let mut pular = intencao.pular && pode;
    if pular && !jogador.vertical.no_ar {
        // Para onde anda, ou para onde olha se está parado.
        let rumo = jogador.velocidade.try_normalize().filter(|_| jogador.velocidade.length() > 0.4).unwrap_or(frente);
        let pes = jogador.vertical.alto;
        let gente = |p: Vec2| {
            let mut alguem = false;
            if let Some(grade) = &grade {
                grade.perto(p, 0.6, |v| alguem |= v.chave != u32::MAX && v.em.distance_squared(p) < 0.6 * 0.6);
            }
            alguem
        };
        let passagem = altura::transpor(&colisao, antes, rumo, pes, jogador.carga == 0.0, RAIO, |p| if mapa.sobre(ALTO, p) { MEIO_FIO } else { 0.0 }, gente);
        if let Some(passagem) = passagem {
            jogador.passando = Some(passagem);
            (jogador.agachado, jogador.pulou) = (false, Some(agora));
            jogador.folego = (jogador.folego - passagem.como.custo()).max(0.0);
            jogador.corpo = f32::atan2(-rumo.x, -rumo.y).rem_euclid(TAU);
            sons.write(Som::aqui("pano", 0.5));
            pular = false;
        }
    }
    if pular {
        jogador.agachado = false;
    }

    // A vertical: meio-fio, pulo, queda.
    let piso = if mapa.sobre(ALTO, antes) { MEIO_FIO } else { 0.0 };
    match jogador.vertical.avancar(dt, piso, pular, pode) {
        Pes::Saltou => {
            jogador.folego = (jogador.folego - altura::CUSTO_DO_PULO).max(0.0);
            jogador.pulou = Some(agora);
            sons.write(Som::aqui("pano", 0.35));
        }
        Pes::Pousou(metros) => {
            let queda = Queda::de(metros);
            jogador.afunda = queda.afunda(metros);
            let chao = mapa.chao_em(antes, clima.as_ref().map_or(0.0, |c| c.molhado));
            sons.write(Som::aqui(chao.som(), (0.5 + 0.4 * metros).min(1.0)));
            pisou.write(Pisada { pe: 0, forca: 1.0, chao, ruido: 22.0 * chao.ruido() });
            impactos.write(Impacto::novo(Contato::Queda, Vec3::Y, (metros / 1.2).clamp(0.25, 1.0)));
            if queda != Queda::Leve {
                jogador.velocidade *= 0.3;
            }
        }
        Pes::NoChao | Pes::NoAr => {}
    }
    jogador.afunda *= (-9.0 * dt).exp();
    let no_ar = jogador.vertical.no_ar;

    // Passos curtos: as paredes são linhas, e um quadro lento não pode atravessá-las.
    let deslocamento = jogador.velocidade * dt;
    let etapas = (deslocamento.length() / 0.2).ceil().max(1.0);
    let mut depois = antes;
    for _ in 0..etapas as u32 {
        depois = colisao.resolver_a(depois + deslocamento / etapas, RAIO, jogador.vertical.alto);
    }
    // Mede o deslocamento real, então andar contra a parede não conta passo.
    let andou = antes.distance(depois);
    jogador.distancia += andou;
    jogador.em = depois;
    jogador.rapidez += (andou / dt - jogador.rapidez) * (1.0 - (-8.0 * dt).exp());

    // O corpo vai atrás do olhar: parado, só quando ele passa do que o pescoço dá.
    let anda = (jogador.rapidez > 0.35 && andou > 0.0).then(|| f32::atan2(-(depois - antes).x, -(depois - antes).y));
    let (corpo, virando) = rumo_do_corpo(jogador.corpo, jogador.virando, jogador.guinada, anda, dt);
    let girou = volta(jogador.corpo, corpo).abs();
    (jogador.corpo, jogador.virando) = (corpo.rem_euclid(TAU), virando);

    // Um ciclo só: as pernas, a câmera e o som saem dele. Quem vira no lugar também pisa.
    let antes_do_passo = pisadas(jogador.ciclo);
    let no_lugar = if virando { 0.5 * girou / GIRO_POR_PASSO } else { 0.0 };
    // No ar as pernas não contam passo.
    if !no_ar {
        jogador.ciclo += andou / passada_de(jogador.perna, jogador.rapidez).max(0.2) + no_lugar;
    }
    let agora_no_passo = pisadas(jogador.ciclo);
    if agora_no_passo != antes_do_passo {
        let forca = if virando { 0.15 } else { (jogador.rapidez / CORRENDO).clamp(0.15, 1.0) };
        // O som sai do material: pedra, tábua de ponte, terra, poça, palha.
        let chao = mapa.chao_em(depois, clima.as_ref().map_or(0.0, |c| c.molhado));
        sons.write(Som::aqui(chao.som(), (0.18 + 0.40 * forca) * if chao == Chao::Poca { 1.3 } else { 1.0 }));
        let abafa = 1.0 + (altura::RUIDO_AGACHADO - 1.0) * jogador.agacha;
        pisou.write(Pisada { pe: agora_no_passo.rem_euclid(2) as usize, forca, chao, ruido: (2.0 + 16.0 * forca * forca) * chao.ruido() * abafa });
        // De roupa encharcada, todo passo chapinha um pouco, em qualquer chão.
        if vida.molhado > 60.0 && chao != Chao::Poca {
            sons.write(Som::aqui("passo_poca", 0.10 + 0.10 * forca));
        }
        if forca > 0.6 {
            impactos.write(Impacto::novo(Contato::Passo, Vec3::Y, forca));
        }
    }
    jogador.ciclo = jogador.ciclo.rem_euclid(64.0);

    // A cabeça denuncia o corpo: a vodca balança devagar, o delírio treme, o tranco sacode.
    let t = agora;
    let tremor = ((30.0 - vida.consciencia) / 30.0).max(0.0) * 0.012 * (t * 23.0).sin() * opcoes.consciencia() * opcoes.tremor;
    // O que pesa na mão direita puxa esse ombro, e o horizonte pende com ele.
    let pende = -0.0055 * jogador.carga.min(2.0);
    // A cabeça cheia respira com o coração: três décimos de grau, que só se nota parado.
    let respira = 0.0052 * crate::jogo::paranoia::nivel(vida.consciencia) * (t * 5.0).sin() * opcoes.consciencia();
    // Caído, a cabeça deita de lado no chão.
    jogador.rolo = (t * 1.1).sin() * 0.06 * (vida.embriaguez / 60.0).min(1.0) * opcoes.tremor.max(0.3) + tremor + pende + respira + 0.75 * jogador.caido * jogador.caido;

    *transform = jogador.de_pe();
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Gira o olhar parado e conta os passos que o corpo dá para alcançar.
    fn girar_parado(graus: f32) -> (f32, usize) {
        let (mut corpo, mut virando, mut ciclo) = (0.0, false, 0.0_f32);
        let olhar = graus.to_radians();
        let mut passos = 0;
        for _ in 0..240 {
            let (novo, v) = rumo_do_corpo(corpo, virando, olhar, None, 1.0 / 60.0);
            let antes = pisadas(ciclo);
            if v {
                ciclo += 0.5 * volta(corpo, novo).abs() / GIRO_POR_PASSO;
            }
            passos += usize::from(pisadas(ciclo) != antes);
            (corpo, virando) = (novo, v);
        }
        (corpo, passos)
    }

    #[test]
    fn parado_o_olhar_gira_sem_mover_os_pes_ate_o_limite() {
        let (corpo, passos) = girar_parado(45.0);
        assert_eq!((corpo, passos), (0.0, 0), "45 graus é só pescoço e peito");
        let (corpo, passos) = girar_parado(90.0);
        assert!((corpo - 90_f32.to_radians()).abs() < 0.09, "o corpo alcança o olhar: {corpo}");
        assert!((1..=2).contains(&passos), "90 graus pede um ou dois passos no lugar, deu {passos}");
        // Pelo outro lado é a mesma coisa.
        assert!((girar_parado(-120.0).0 + 120_f32.to_radians()).abs() < 0.09);
    }

    #[test]
    fn o_corpo_chega_igual_em_qualquer_ritmo_de_quadros() {
        let chega = |fps: usize| {
            let (mut corpo, mut virando) = (0.0, false);
            for _ in 0..fps {
                (corpo, virando) = rumo_do_corpo(corpo, virando, 2.0, None, 1.0 / fps as f32);
            }
            corpo
        };
        assert!((chega(30) - chega(90)).abs() < 0.09, "{} e {}", chega(30), chega(90));
        // Andando de ré, o corpo continua de frente para onde se olha.
        let (de_re, _) = rumo_do_corpo(0.0, false, 0.0, Some(PI), 0.5);
        assert!(de_re.abs() < 0.01);
        // De lado, vira um pouco, não tudo.
        let (de_lado, _) = rumo_do_corpo(0.0, false, 0.0, Some(PI / 2.0), 2.0);
        assert!((0.5..0.65).contains(&de_lado), "{de_lado}");
    }

    #[test]
    fn o_corpo_tem_peso_e_o_folego_e_curto() {
        let (frente, parado) = (Vec2::new(0.0, 2.6), Vec2::ZERO);
        // Parar planta o pé; arrancar demora um passo; inverter correndo derrapa.
        assert!(rampa(frente, parado, false, false) > rampa(parado, frente, false, false));
        assert!(rampa(frente * 2.0, -frente * 2.0, true, false) < rampa(frente, -frente, false, false));
        assert!(rampa(parado, frente, false, true) < rampa(parado, frente, false, false), "com fome arranca mais devagar");
        // Em qualquer rampa, meio segundo depois já anda a mais de noventa por cento.
        for fraco in [false, true] {
            let falta = (-rampa(parado, frente, false, fraco) * 0.5_f32).exp();
            assert!(falta < 0.06, "{falta}");
        }
        // Doze segundos de corrida, nove de descanso; fraco, corre menos e demora mais a voltar.
        let correr = |saude: f32| (0..2000).scan(1.0_f32, |f, _| { *f = folego_depois(*f, true, saude, 0.01); Some(*f) }).position(|f| f <= 0.0).unwrap() as f32 * 0.01;
        assert!((correr(1.0) - 12.0).abs() < 0.1 && correr(0.8) < 10.0);
        assert!((folego_depois(0.0, false, 1.0, 9.0) - 1.0).abs() < 1e-4 && folego_depois(0.0, false, 0.8, 9.0) < 0.85);
    }

    #[test]
    fn cada_pisada_das_pernas_da_um_som_em_qualquer_velocidade() {
        for rapidez in [0.6, 1.3, 2.6, 5.2] {
            let (mut ciclo, mut sons, dt) = (0.0_f32, 0, 1.0 / 60.0);
            let passada = passada_de(PERNA, rapidez);
            let quadros = (40.0 / (rapidez * dt)) as usize;
            for _ in 0..quadros {
                let antes = pisadas(ciclo);
                ciclo += rapidez * dt / passada;
                sons += usize::from(pisadas(ciclo) != antes);
            }
            // Quarenta metros: duas pisadas por passada, nem uma a mais.
            let esperado = (40.0 / passada * 2.0) as usize;
            assert!(sons.abs_diff(esperado) <= 1, "a {rapidez} m/s: {sons} sons para {esperado} pisadas");
        }
    }

    #[test]
    fn a_cabeca_desce_quando_o_pe_chega_e_o_balanco_e_pequeno() {
        for rapidez in [1.3, 2.6, 5.2] {
            let chegada = balanco_da_cabeca(0.0, rapidez).y;
            let no_alto = balanco_da_cabeca(0.25, rapidez).y;
            assert!(chegada < 0.0 && no_alto > 0.0 && no_alto - chegada < 0.035, "a {rapidez}: {chegada} {no_alto}");
            // As duas pisadas balançam igual: quem ouve o pé vê a cabeça descer.
            assert!((balanco_da_cabeca(0.5, rapidez).y - chegada).abs() < 1e-4);
        }
        assert_eq!(balanco_da_cabeca(0.3, 0.0), Vec2::ZERO);
    }

    #[test]
    fn a_camera_nunca_entra_no_corpo() {
        // O corpo fica um palmo atrás dos pés; o olhar gira até o limite e o pescoço dobra.
        let recuo = 0.15;
        for corpo in [0.0, 1.0, -2.5] {
            for passo in -10..=10 {
                for arfagem in [-1.5, -0.8, 0.0, 1.5] {
                    let j = Jogador { corpo, guinada: corpo + GIRO_LIVRE * passo as f32 / 10.0, arfagem, ..default() };
                    let (sen, cos) = corpo.sin_cos();
                    let eixo_do_pescoco = -Vec2::new(-sen, -cos) * recuo;
                    assert!(j.avanco().distance(eixo_do_pescoco) >= recuo - 1e-4);
                }
            }
        }
    }
}
