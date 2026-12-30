//! Um lugar só para os impulsos. Quem quer sacudir o jogador manda um [`Impacto`]; aqui ele vira
//! câmera, mãos e vibração, e aqui se aplica o teto: nada passa de 2,5 graus, 3 cm e um terço
//! de segundo, por mais pancadas que cheguem juntas.

use std::time::Duration;

use bevy::{
    input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
    prelude::*,
};

use crate::{
    interface::{entrada::Intencao, opcoes::Opcoes},
    jogo::{eu::Maos, jogador::{Jogador, MoverJogador}},
};

/// O maior giro da câmera por tranco, em radianos, e o maior deslocamento, em metros.
pub const TETO_GIRO: f32 = 0.0436;
pub const TETO_PASSO: f32 = 0.03;
/// A mola volta ao lugar em cerca de 0,35 s.
const OMEGA: f32 = 17.0;
const ZETA: f32 = 0.5;
/// Fração da velocidade inicial que vira pico de deslocamento, para esta mola.
const PICO: f32 = 0.546;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Contato {
    /// Pegar, atirar, tocar: quase nada.
    Mao,
    /// Empurrão, esbarrão, golpe.
    Pancada,
    Vidro,
    /// De cima para baixo: os joelhos cedem.
    Queda,
    Passo,
}

impl Contato {
    fn peso(self) -> f32 {
        match self {
            Contato::Mao => 0.2,
            Contato::Passo => 0.1,
            Contato::Vidro => 0.45,
            Contato::Pancada | Contato::Queda => 1.0,
        }
    }
}

#[derive(Message, Clone, Copy, Debug)]
pub struct Impacto {
    /// De onde veio, no referencial da câmera (x à direita, y acima, z para trás): o tranco tem lado.
    pub rumo: Vec3,
    /// De 0 a 1. Entra ao quadrado: pancada pequena quase não aparece.
    pub forca: f32,
    pub tipo: Contato,
    /// As mãos param um instante no contato (o golpe, o empurrão).
    pub pausa: bool,
}

impl Impacto {
    pub fn novo(tipo: Contato, rumo: Vec3, forca: f32) -> Self {
        Self { rumo, forca, tipo, pausa: false }
    }

    /// Um contato das próprias mãos: elas e a câmera param 50 ms.
    pub fn com_pausa(mut self) -> Self {
        self.pausa = true;
        self
    }
}

/// Mola amortecida, integrada pela solução exata: dá o mesmo a 30 e a 90 quadros por segundo.
#[derive(Default, Clone, Copy, Debug)]
pub struct Mola {
    pub x: Vec3,
    v: Vec3,
}

impl Mola {
    pub fn passar(&mut self, dt: f32) {
        let amortecida = OMEGA * (1.0 - ZETA * ZETA).sqrt();
        let (sen, cos) = (amortecida * dt).sin_cos();
        let queda = (-ZETA * OMEGA * dt).exp();
        let (a, b) = (self.x, (self.v + ZETA * OMEGA * self.x) / amortecida);
        self.x = queda * (a * cos + b * sen);
        self.v = queda * ((b * amortecida - ZETA * OMEGA * a) * cos - (a * amortecida + ZETA * OMEGA * b) * sen);
    }
}

/// O que os impulsos fazem com a cabeça neste instante.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Tranco {
    /// Arfagem, guinada e rolo, em radianos.
    giro: Mola,
    desloca: Mola,
    /// Quanto já se recebeu há pouco, de 0 a 1: vários impulsos somam até 1 e param.
    carga: f32,
    /// Segundos que ainda faltam da pausa de contato.
    pub pausa: f32,
}

impl Tranco {
    /// Devolve a força que de fato entrou, de 0 a 1, depois do quadrado e do teto.
    pub fn receber(&mut self, impacto: Impacto) -> f32 {
        let quer = impacto.forca.clamp(0.0, 1.0).powi(2) * impacto.tipo.peso();
        let entra = quer.min(1.0 - self.carga).max(0.0);
        self.carga += entra;
        let de = impacto.rumo.normalize_or_zero();
        // De frente, a cabeça vai para trás; de lado, vira e tomba para o outro lado.
        let giro = match impacto.tipo {
            Contato::Queda | Contato::Passo => Vec3::new(-1.0, 0.0, 0.0),
            _ => Vec3::new(-0.6 * de.z, 0.5 * de.x, 0.8 * de.x) + Vec3::X * 0.15,
        };
        self.giro.v += giro.clamp_length_max(1.0) * entra * TETO_GIRO * OMEGA / PICO;
        self.desloca.v += -de * entra * TETO_PASSO * OMEGA / PICO;
        if impacto.pausa {
            self.pausa = 0.05;
        }
        entra
    }

    pub fn passar(&mut self, dt: f32) {
        // Durante a pausa de contato nada se mexe: o tranco começa quando ela acaba.
        let dt = (dt - self.pausa).max(0.0);
        self.pausa = (self.pausa - dt.max(1e-4)).max(0.0);
        self.giro.passar(dt);
        self.desloca.passar(dt);
        self.carga *= (-dt / 0.35).exp();
    }

    /// O giro e o deslocamento da cabeça agora, já com o teto e a opção de tremor (0 a 1).
    pub fn cabeca(&self, tremor: f32) -> (Vec3, Vec3) {
        let tremor = tremor.clamp(0.0, 1.0);
        (self.giro.x.clamp_length_max(TETO_GIRO) * tremor, self.desloca.x.clamp_length_max(TETO_PASSO) * tremor)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Tranco>().add_message::<Impacto>().add_systems(Update, sacudir.before(MoverJogador));
}

fn sacudir(
    tempo: Res<Time>,
    opcoes: Res<Opcoes>,
    intencao: Res<Intencao>,
    mut tranco: ResMut<Tranco>,
    mut maos: ResMut<Maos>,
    mut impactos: MessageReader<Impacto>,
    mut jogador: Single<&mut Jogador>,
    controles: Query<Entity, With<Gamepad>>,
    mut vibrar: MessageWriter<GamepadRumbleRequest>,
) {
    let dt = tempo.delta_secs();
    for impacto in impactos.read() {
        let entrou = tranco.receber(*impacto);
        if impacto.pausa {
            maos.congelar(0.05);
        }
        if intencao.usando_controle && opcoes.vibracao && entrou > 0.01 {
            let (forte, dura) = if impacto.tipo == Contato::Mao { (false, 35) } else { (true, 60 + (90.0 * entrou) as u64) };
            let intensity = if forte { GamepadRumbleIntensity::strong_motor(0.15 + 0.6 * entrou) } else { GamepadRumbleIntensity::weak_motor(0.25) };
            for gamepad in &controles {
                vibrar.write(GamepadRumbleRequest::Add { gamepad, duration: Duration::from_millis(dura), intensity });
            }
        }
    }
    maos.passar(dt);
    if dt == 0.0 {
        return;
    }
    tranco.passar(dt);
    let cabeca = tranco.cabeca(opcoes.tremor);
    if jogador.tranco != cabeca {
        jogador.tranco = cabeca;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Segue a mola por um segundo e devolve o maior giro, o maior deslocamento e o giro aos 0,1 s.
    fn seguir(mut tranco: Tranco, fps: f32, tremor: f32) -> (f32, f32, Vec3) {
        let (mut giro, mut passo, mut aos, dt) = (0.0_f32, 0.0_f32, Vec3::ZERO, 1.0 / fps);
        for quadro in 1..=(fps as usize) {
            tranco.passar(dt);
            let (g, d) = tranco.cabeca(tremor);
            (giro, passo) = (giro.max(g.length()), passo.max(d.length()));
            if (quadro as f32 * dt - 0.1).abs() < dt * 0.5 {
                aos = g;
            }
        }
        (giro, passo, aos)
    }

    fn pancada(lado: f32) -> Impacto {
        Impacto::novo(Contato::Pancada, Vec3::new(lado, 0.0, -0.3), 1.0)
    }

    #[test]
    fn dez_impactos_no_mesmo_quadro_nao_passam_do_teto() {
        let mut tranco = Tranco::default();
        let entrou: f32 = (0..10).map(|k| tranco.receber(pancada(if k % 2 == 0 { 1.0 } else { 0.9 }))).sum();
        assert!(entrou <= 1.0 + 1e-5, "somam até 1 e param: {entrou}");
        let (giro, passo, _) = seguir(tranco, 240.0, 1.0);
        assert!(giro <= TETO_GIRO + 1e-5 && passo <= TETO_PASSO + 1e-5, "{giro} rad e {passo} m");
        assert!(giro > 0.6 * TETO_GIRO, "uma pancada cheia chega perto do teto: {giro}");
        // Um terço de segundo depois já quase não se vê.
        let mut depois = tranco;
        depois.passar(0.35);
        assert!(depois.cabeca(1.0).0.length() < 0.12 * TETO_GIRO);
    }

    #[test]
    fn a_mola_da_o_mesmo_a_30_e_a_90_quadros() {
        let mut tranco = Tranco::default();
        tranco.receber(pancada(1.0));
        let (a, b) = (seguir(tranco, 30.0, 1.0).2, seguir(tranco, 90.0, 1.0).2);
        assert!((a - b).length() < 0.02 * a.length(), "{a} e {b}");
        assert!(a.length() > 0.2 * TETO_GIRO);
    }

    #[test]
    fn tremor_em_zero_deixa_a_camera_imovel_e_pancada_fraca_quase_nao_aparece() {
        let mut tranco = Tranco::default();
        tranco.receber(pancada(1.0));
        assert_eq!(seguir(tranco, 60.0, 0.0), (0.0, 0.0, Vec3::ZERO));
        let (mut fraca, mut forte) = (Tranco::default(), Tranco::default());
        fraca.receber(Impacto::novo(Contato::Pancada, Vec3::X, 0.2));
        forte.receber(Impacto::novo(Contato::Pancada, Vec3::X, 1.0));
        assert!(seguir(fraca, 60.0, 1.0).0 < 0.05 * seguir(forte, 60.0, 1.0).0);
        // A pancada tem lado: da direita, a cabeça tomba para a esquerda; da esquerda, o contrário.
        let (mut direita, mut esquerda) = (Tranco::default(), Tranco::default());
        direita.receber(pancada(1.0));
        esquerda.receber(pancada(-1.0));
        assert!(seguir(direita, 60.0, 1.0).2.z > 0.0 && seguir(esquerda, 60.0, 1.0).2.z < 0.0);
    }
}
