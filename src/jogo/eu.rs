//! O corpo do próprio jogador: pernas, tronco e mãos vistos em primeira pessoa, a sombra
//! no chão, o que se leva na mão e os gestos (alcançar, empurrar, oferecer, comer, atirar).
//!
//! O corpo é o mesmo modelo da gente da rua, vestido duas vezes: uma armação que se vê, com
//! a cabeça encolhida para não tapar a câmera, e outra inteira que só faz sombra.

use std::f32::consts::PI;

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, mesh::skinning::SkinnedMesh, prelude::*};
use serde::{Deserialize, Serialize};

use crate::{
    mundo::cidade::{Cena, Materiais},
    config::Config,
    povo::corpos::{CAMADA_DE_SOMBRA, Corpos, Junta, escrever_pose},
    povo::esqueleto::{Animo, MAX_ELOS, Mao, repouso},
    povo::multidao::Pessoa,
    jogo::briga::Golpe,
    jogo::casaco::{Lugar, Marcas, Peca},
    jogo::jogador::{ALTURA_OLHOS, Jogador, MoverJogador, volta},
    jogo::vida::Vida,
    mundo::mapa::Colisao,
    mundo::malha::{Construtor, Cor, Moldes, amaciar, cor, tom},
};

/// Quanto o corpo fica atrás dos olhos: o bastante para o peito não entrar na câmera.
const RECUO: f32 = 0.15;

/// O que cabe numa mão.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Item {
    Maca,
    Pao,
    Repolho,
    Garrafa,
    Pedra,
    Machado,
    Moeda,
    Peixe,
    /// O relógio de prata do pai.
    Relogio,
    Lebre,
    /// O laço de crina, para lebre.
    Laco,
    /// Lenço de bolso alheio.
    Lenco,
    /// Caixinha de rapé, de quem tem com que comprá-lo.
    Tabaqueira,
}

impl Item {
    pub const TODOS: [Item; 13] = [
        Item::Maca, Item::Pao, Item::Repolho, Item::Garrafa, Item::Pedra, Item::Machado, Item::Moeda, Item::Peixe, Item::Relogio, Item::Lebre, Item::Laco,
        Item::Lenco, Item::Tabaqueira,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Item::Maca => "a maçã",
            Item::Pao => "o pão",
            Item::Repolho => "o repolho",
            Item::Garrafa => "a garrafa",
            Item::Pedra => "a pedra",
            Item::Machado => "o machado",
            Item::Moeda => "a moeda",
            Item::Peixe => "o peixe",
            Item::Relogio => "o relógio",
            Item::Lebre => "a lebre",
            Item::Laco => "o laço",
            Item::Lenco => "o lenço",
            Item::Tabaqueira => "a tabaqueira",
        }
    }

    /// O que ele pensa ao olhar a peça de perto.
    pub fn exame(self, marcas: Marcas) -> String {
        let frase = match self {
            Item::Maca => "Uma maçã pequena, machucada de um lado.",
            Item::Pao => "Pão preto de ontem. Duro por fora, azedo por dentro.",
            Item::Repolho => "Um repolho. Dá sopa para três dias, se houver panela.",
            Item::Garrafa => "Vazia. Ainda cheira a vodca barata.",
            Item::Pedra => "Uma pedra do calçamento. Cabe na mão e pesa.",
            Item::Machado if marcas.sangue => "O cabo está pegajoso. Não sai com a manga.",
            Item::Machado => "O machado do zelador. Cego de um lado, pesado na cabeça.",
            Item::Moeda => "Um copeque de cobre, gasto.",
            Item::Peixe => "Uma perca do canal. O olho já está baço.",
            Item::Relogio => "O relógio do pai. Prata gasta, um globo gravado na tampa. Por dentro, as iniciais dele.",
            Item::Lebre => "Ainda quente. Vinte e cinco copeques na Siénnaia.",
            Item::Laco => "Crina trançada, um nó corrediço. Fiz no escuro, de cabeça.",
            Item::Lenco => "Um lenço de cambraia, com um monograma bordado. Cheira a alfazema.",
            Item::Tabaqueira => "Uma tabaqueira de chifre, com aro de prata. Ainda tem rapé.",
        };
        match (marcas.furtada, marcas.molhada) {
            (true, _) => format!("{frase} Não é meu."),
            (false, true) => format!("{frase} Está encharcado."),
            _ => frase.into(),
        }
    }

    pub fn de(nome: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|i| format!("{i:?}").to_lowercase() == nome)
    }

    /// Quanto mata a fome, para o que se come.
    pub fn sustento(self) -> Option<f32> {
        match self {
            Item::Maca => Some(8.0),
            Item::Pao => Some(26.0),
            Item::Peixe => Some(14.0),
            _ => None,
        }
    }

    /// Quanto pesa, em quilos: atrasa a mão, alonga o gesto e pende o ombro.
    pub fn massa(self) -> f32 {
        match self {
            Item::Moeda => 0.01,
            Item::Maca => 0.15,
            Item::Pao => 0.4,
            Item::Peixe => 0.5,
            Item::Pedra => 0.8,
            Item::Garrafa => 0.9,
            Item::Repolho => 1.0,
            Item::Machado => 1.6,
            Item::Relogio => 0.12,
            Item::Lebre => 2.2,
            Item::Laco | Item::Lenco => 0.03,
            Item::Tabaqueira => 0.09,
        }
    }

    /// Meia altura da peça deitada no chão.
    pub fn assento(self) -> f32 {
        match self {
            Item::Maca => 0.030,
            Item::Pao => 0.037,
            Item::Repolho => 0.075,
            Item::Garrafa => 0.034,
            Item::Pedra => 0.042,
            Item::Machado => 0.02,
            Item::Moeda => 0.004,
            Item::Peixe => 0.04,
            Item::Relogio | Item::Laco | Item::Lenco => 0.008,
            Item::Tabaqueira => 0.012,
            Item::Lebre => 0.07,
        }
    }

    /// Quanto custa na banca, em copeques.
    pub fn preco(self) -> i32 {
        match self {
            Item::Maca => 1,
            Item::Pao | Item::Repolho => 2,
            Item::Peixe => 4,
            _ => 1,
        }
    }

    /// Ajuste do encaixe na mão. Os eixos do encaixe: x sai da palma, y vai do mínimo ao
    /// indicador, z acompanha os dedos.
    fn encaixe(self) -> Transform {
        match self {
            // O cabo atravessa o punho, com a lâmina para cima e para a frente.
            Item::Machado => Transform::from_xyz(0.0, 0.16, 0.0),
            Item::Garrafa => Transform::from_xyz(0.012, 0.03, 0.0),
            Item::Peixe => Transform::from_xyz(0.01, 0.0, 0.0).with_rotation(Quat::from_rotation_x(PI * 0.5)),
            Item::Maca | Item::Pedra => Transform::from_xyz(0.030, 0.0, 0.01),
            Item::Pao => Transform::from_xyz(0.034, 0.0, 0.0),
            Item::Repolho => Transform::from_xyz(0.07, 0.0, 0.02),
            Item::Moeda => Transform::from_xyz(0.012, 0.05, 0.02).with_rotation(Quat::from_rotation_z(PI * 0.5)),
            Item::Relogio => Transform::from_xyz(0.022, 0.03, 0.01).with_rotation(Quat::from_rotation_z(PI * 0.5)),
            // Pelas patas de trás, o corpo pendurado.
            Item::Lebre => Transform::from_xyz(0.015, -0.02, 0.0),
            Item::Laco | Item::Lenco => Transform::from_xyz(0.02, 0.0, 0.0).with_rotation(Quat::from_rotation_z(PI * 0.5)),
            Item::Tabaqueira => Transform::from_xyz(0.022, 0.03, 0.01).with_rotation(Quat::from_rotation_z(PI * 0.5)),
        }
    }

    /// Quanto os dedos se fecham em volta da peça, de 0 (mão aberta) a 1 (punho).
    fn aperto(self) -> f32 {
        match self {
            Item::Machado => 1.0,
            Item::Garrafa | Item::Peixe => 0.72,
            Item::Maca | Item::Pedra => 0.52,
            Item::Pao => 0.42,
            Item::Repolho => 0.22,
            Item::Relogio | Item::Tabaqueira => 0.6,
            Item::Lebre | Item::Laco | Item::Lenco => 0.9,
            Item::Moeda => 0.85,
        }
    }

    /// A peça em malha, com o punho na origem e +Y saindo pelo lado do polegar.
    fn malha(self, m: &Moldes) -> Mesh {
        let mut c = Construtor::default();
        let peca = |c: &mut Construtor, molde, pos: Vec3, tamanho: Vec3, giro: Quat, tinta: Cor| {
            c.molde(molde, Transform { translation: pos, rotation: giro, scale: tamanho }, |p: Vec3| tom(tinta, 0.78 + 0.3 * (p.y + 0.5).clamp(0.0, 1.0)));
        };
        let reto = Quat::IDENTITY;
        match self {
            Item::Maca => {
                peca(&mut c, &m.tufo, Vec3::ZERO, Vec3::new(0.066, 0.060, 0.066), reto, cor(0.62, 0.16, 0.10));
                peca(&mut c, &m.cubo, Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.005, 0.022, 0.005), Quat::from_rotation_z(0.3), cor(0.22, 0.15, 0.08));
            }
            Item::Pao => peca(&mut c, &m.tufo, Vec3::ZERO, Vec3::new(0.095, 0.075, 0.16), reto, cor(0.52, 0.32, 0.14)),
            Item::Repolho => peca(&mut c, &m.tufo, Vec3::ZERO, Vec3::new(0.17, 0.15, 0.17), reto, cor(0.42, 0.56, 0.30)),
            Item::Garrafa => {
                let vidro = cor(0.10, 0.22, 0.12);
                peca(&mut c, &m.cilindro, Vec3::new(0.0, -0.09, 0.0), Vec3::new(0.068, 0.17, 0.068), reto, vidro);
                peca(&mut c, &m.cone, Vec3::new(0.0, 0.08, 0.0), Vec3::new(0.068, 0.05, 0.068), reto, vidro);
                peca(&mut c, &m.cilindro, Vec3::new(0.0, 0.10, 0.0), Vec3::new(0.026, 0.07, 0.026), reto, vidro);
            }
            Item::Pedra => peca(&mut c, &m.copa, Vec3::ZERO, Vec3::new(0.11, 0.085, 0.095), Quat::from_rotation_y(0.6), cor(0.36, 0.35, 0.33)),
            Item::Machado => {
                peca(&mut c, &m.cilindro, Vec3::new(0.0, -0.30, 0.0), Vec3::new(0.030, 0.56, 0.036), reto, cor(0.42, 0.29, 0.16));
                peca(&mut c, &m.cubo, Vec3::new(0.0, 0.17, 0.045), Vec3::new(0.026, 0.085, 0.15), reto, cor(0.30, 0.31, 0.33));
                // O gume: uma cunha mais clara na frente do ferro.
                peca(&mut c, &m.cubo, Vec3::new(0.0, 0.158, 0.118), Vec3::new(0.010, 0.11, 0.03), reto, cor(0.62, 0.63, 0.64));
            }
            Item::Moeda => peca(&mut c, &m.cilindro, Vec3::new(0.0, -0.002, 0.0), Vec3::new(0.026, 0.004, 0.026), reto, cor(0.62, 0.42, 0.20)),
            Item::Peixe => {
                peca(&mut c, &m.tufo, Vec3::ZERO, Vec3::new(0.05, 0.08, 0.24), reto, cor(0.50, 0.54, 0.56));
                peca(&mut c, &m.cone, Vec3::new(0.0, 0.0, -0.17), Vec3::new(0.012, 0.07, 0.08), Quat::from_rotation_x(PI * 0.5), cor(0.40, 0.44, 0.46));
            }
            Item::Relogio => {
                peca(&mut c, &m.cilindro, Vec3::ZERO, Vec3::new(0.046, 0.011, 0.046), reto, cor(0.66, 0.66, 0.62));
                peca(&mut c, &m.cilindro, Vec3::new(0.0, 0.0, 0.028), Vec3::new(0.010, 0.006, 0.014), reto, cor(0.55, 0.55, 0.50));
            }
            Item::Lebre => {
                let pelo = cor(0.42, 0.34, 0.25);
                peca(&mut c, &m.tufo, Vec3::new(0.0, -0.22, 0.0), Vec3::new(0.11, 0.36, 0.13), reto, pelo);
                peca(&mut c, &m.tufo, Vec3::new(0.0, -0.43, 0.02), Vec3::new(0.075, 0.10, 0.085), reto, pelo);
                for lado in [-1.0, 1.0] {
                    peca(&mut c, &m.tufo, Vec3::new(0.018 * lado, -0.50, -0.02), Vec3::new(0.020, 0.11, 0.035), reto, cor(0.36, 0.29, 0.22));
                    peca(&mut c, &m.cilindro, Vec3::new(0.02 * lado, -0.02, 0.0), Vec3::new(0.022, 0.12, 0.022), reto, pelo);
                }
            }
            Item::Laco => {
                let crina = cor(0.13, 0.11, 0.09);
                for k in 0..10 {
                    let a = k as f32 / 10.0 * 2.0 * PI;
                    peca(&mut c, &m.cubo, Vec3::new(a.cos() * 0.04, 0.0, a.sin() * 0.04), Vec3::new(0.027, 0.005, 0.005), Quat::from_rotation_y(-a + PI * 0.5), crina);
                }
                peca(&mut c, &m.cubo, Vec3::new(0.06, 0.0, 0.0), Vec3::new(0.05, 0.004, 0.004), reto, crina);
            }
            Item::Lenco => {
                // Dobrado em quatro, com uma ponta solta.
                let pano = cor(0.86, 0.84, 0.78);
                peca(&mut c, &m.cubo, Vec3::new(0.0, -0.004, 0.0), Vec3::new(0.085, 0.008, 0.085), reto, pano);
                peca(&mut c, &m.cubo, Vec3::new(0.03, 0.002, 0.03), Vec3::new(0.05, 0.004, 0.05), Quat::from_rotation_y(0.5), cor(0.80, 0.78, 0.72));
            }
            Item::Tabaqueira => {
                peca(&mut c, &m.cilindro, Vec3::new(0.0, -0.011, 0.0), Vec3::new(0.052, 0.022, 0.040), reto, cor(0.20, 0.15, 0.10));
                peca(&mut c, &m.cilindro, Vec3::new(0.0, 0.008, 0.0), Vec3::new(0.055, 0.004, 0.043), reto, cor(0.66, 0.66, 0.62));
            }
        }
        c.malha()
    }
}

/// As malhas das peças, feitas uma vez.
#[derive(Resource)]
pub struct Itens(Vec<Handle<Mesh>>, Handle<Mesh>);

impl Itens {
    pub fn malha(&self, item: Item) -> Handle<Mesh> {
        self.0[item as usize].clone()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesto {
    /// Estende a mão até um ponto do mundo e volta.
    Pegar(Vec3),
    /// As duas mãos para a frente.
    Empurrar,
    Comer,
    Atirar,
    /// A mão aberta estendida a alguém.
    Oferecer,
    /// Um golpe com seus três tempos (`briga.rs`), e a mão que o dá (0 esquerda, 1 direita).
    Bate(Golpe, usize),
    /// A mão vai a um lugar do casaco e volta.
    Bolso(Lugar),
}

impl Gesto {
    fn dura(self) -> f32 {
        match self {
            Gesto::Pegar(_) => 0.55,
            Gesto::Empurrar => 0.45,
            Gesto::Comer => 1.3,
            Gesto::Atirar => 0.5,
            Gesto::Oferecer => 1.6,
            Gesto::Bate(golpe, _) => golpe.dura(),
            Gesto::Bolso(lugar) => lugar.demora(),
        }
    }
}

/// O que as mãos do jogador levam e fazem.
#[derive(Resource, Default)]
pub struct Maos {
    pub segura: Option<Item>,
    /// O que a peça da mão carrega da sua história.
    pub marcas: Marcas,
    gesto: Option<(Gesto, f32)>,
    /// O casaco aberto, de 0 a 1.
    pub aberto: f32,
    /// Onde a mão aponta dentro do casaco aberto, e o lugar que isso escolhe.
    pub cursor: Vec2,
    pub lugar: Lugar,
    /// O que se pediu com o casaco aberto, até `coisas.rs` atender.
    pub pedido: Option<Pedido>,
    /// Desde quando a peça está diante dos olhos.
    pub examina: Option<f32>,
    /// O que escapou da mão e ainda vai ao chão.
    pub cair: Vec<Item>,
    /// Segundos que faltam da pausa de contato.
    pausa: f32,
    /// De 0 a 1, o quanto a mão esquerda ergue o bilhete do caminho.
    pub bilhete: f32,
    /// A direita no bolso alheio: onde ele está, quanto ela entrou e quanto já chegou lá (0 a 1).
    pub furta: Option<(Vec3, f32, f32)>,
    /// A guarda, de 0 a 1: os antebraços à frente do rosto.
    pub guarda: f32,
    /// As duas mãos seguram alguém pelo casaco.
    pub agarra: bool,
}

/// O que os botões pedem com o casaco aberto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pedido {
    Pegar,
    Guardar,
    Examinar,
}

impl Maos {
    pub fn gesticular(&mut self, gesto: Gesto, agora: f32) {
        self.gesto = Some((gesto, agora));
    }

    /// O gesto em curso e em que ponto dele se está, de 0 a 1.
    pub fn fase(&self, agora: f32) -> Option<(Gesto, f32)> {
        let (gesto, inicio) = self.gesto?;
        // O que pesa demora mais a subir e a sair da mão.
        let peso = if gesto == Gesto::Atirar { 1.0 + 0.12 * self.segura.map_or(0.0, Item::massa) } else { 1.0 };
        let t = (agora - inicio) / (gesto.dura() * peso);
        (t < 1.0).then_some((gesto, t.max(0.0)))
    }

    /// Troca o gesto em curso por outro, sem voltar ao começo: o tapa que vira soco.
    pub fn trocar_gesto(&mut self, gesto: Gesto) {
        if let Some((atual, _)) = &mut self.gesto {
            *atual = gesto;
        }
    }

    /// Larga o gesto no meio: a mão volta sozinha.
    pub fn parar(&mut self) {
        self.gesto = None;
    }

    pub fn ocupadas(&self, agora: f32) -> bool {
        self.fase(agora).is_some()
    }

    /// As mãos param por um instante: o contato do golpe, do empurrão.
    pub fn congelar(&mut self, segundos: f32) {
        self.pausa = segundos;
    }

    /// O tempo passa: enquanto a pausa dura, o gesto em curso não avança.
    pub fn passar(&mut self, dt: f32) {
        if self.pausa > 0.0 {
            let parado = dt.min(self.pausa);
            self.pausa -= parado;
            if let Some((_, inicio)) = &mut self.gesto {
                *inicio += parado;
            }
        }
    }

    /// A peça da mão direita, com as marcas dela.
    pub fn peca(&self) -> Option<Peca> {
        self.segura.map(|item| Peca { item, marcas: self.marcas })
    }

    /// Põe (ou tira) a peça da mão direita; devolve a que estava.
    pub fn trocar(&mut self, peca: Option<Peca>) -> Option<Peca> {
        let antes = self.peca();
        (self.segura, self.marcas) = (peca.map(|p| p.item), peca.map(|p| p.marcas).unwrap_or_default());
        antes
    }
}

/// Um dedo: a junta, a rotação de repouso e o eixo (no referencial dela) em que se fecha.
struct Dedo {
    junta: Entity,
    repouso: Quat,
    eixo: Vec3,
    polegar: bool,
}

#[derive(Component)]
pub struct MeuCorpo {
    molde: usize,
    /// As juntas da pose em cada armação: a que se vê e a que só faz sombra.
    juntas: [Vec<Entity>; 2],
    dedos: [Vec<Dedo>; 2],
    /// A peça na mão direita.
    na_mao: Entity,
    /// As peças que aparecem na boca dos bolsos com o casaco aberto.
    bolsos: Vec<Entity>,
    /// As duas abas do casaco, vistas por dentro.
    abas: [Entity; 2],
    mostrando: Option<Item>,
    /// Encaixe de uma peça na mão direita, no referencial do nó da mão.
    pega: Transform,
    /// Para onde cada mão vira a palma, os dedos e o lado do indicador no repouso (referencial do modelo).
    base: [Quat; 2],
    /// O giro que cada mão tem agora, em relação ao repouso.
    giro: [Quat; 2],
    /// Há quanto tempo está parado, de mãos vazias.
    quieto: f32,
    /// O olhar do quadro anterior e a pressa com que ele vira, alisada: a mão que carrega atrasa.
    olhava: Vec2,
    virada: Vec2,
    /// Onde cada punho está (no referencial do modelo) e quanto obedece ao gesto, de 0 a 1.
    punho: [Vec3; 2],
    uso: [f32; 2],
    /// Quanto os dedos da mão direita estão fechados.
    fecho: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Maos>().add_systems(Startup, moldar).add_systems(Update, (encorpar, viver.after(MoverJogador)).chain());
}

fn moldar(mut commands: Commands, moldes: Res<Moldes>, mut malhas: ResMut<Assets<Mesh>>, config: Res<Config>, mut maos: ResMut<Maos>) {
    // A aba do casaco vista por dentro: o forro escuro, a boca do bolso e a costura da beirada.
    let mut aba = Construtor::default();
    // Os moldes assentam na base: a aba vai de -0,30 a +0,26 em volta do seu centro.
    let forro = cor(0.21, 0.18, 0.15);
    for (pos, tamanho, tinta) in [
        (Vec3::new(0.0, -0.30, 0.0), Vec3::new(0.30, 0.56, 0.010), forro),
        (Vec3::new(0.02, -0.075, 0.007), Vec3::new(0.17, 0.012, 0.006), cor(0.05, 0.045, 0.04)),
        (Vec3::new(-0.142, -0.30, 0.007), Vec3::new(0.012, 0.56, 0.006), cor(0.30, 0.26, 0.21)),
    ] {
        aba.molde(&moldes.cubo, Transform { translation: pos, scale: tamanho, ..default() }, |p: Vec3| tom(tinta, 0.8 + 0.25 * (p.y + 0.5).clamp(0.0, 1.0)));
    }
    commands.insert_resource(Itens(Item::TODOS.map(|item| malhas.add(item.malha(&moldes))).to_vec(), malhas.add(aba.malha())));
    maos.segura = config.mao.as_deref().and_then(Item::de);
}

/// Dá corpo ao jogador assim que o modelo chega.
fn encorpar(
    mut commands: Commands,
    mut corpos: ResMut<Corpos>,
    servidor: Res<AssetServer>,
    config: Res<Config>,
    materiais: Res<Materiais>,
    mut cenas: ResMut<Assets<Cena>>,
    itens: Res<Itens>,
    existente: Query<(), With<MeuCorpo>>,
) {
    if !existente.is_empty() || !config.corpos || config.automatico() {
        return;
    }
    let nome = if corpos.existe("raskolnikov") { "raskolnikov" } else { "estudante1" };
    let Some(indice) = corpos.molde_de(nome) else {
        corpos.pedir(nome, &servidor);
        return;
    };
    let molde = &corpos.moldes[indice];
    let esqueleto = &molde.esqueleto;
    let raiz = commands.spawn((Transform::default(), Visibility::default())).id();
    // O modelo olha para +Z; o jogador, como toda a gente, anda para -Z.
    let base = Transform::from_rotation(Quat::from_rotation_y(PI) * esqueleto.acerto);
    let tem_longe = molde.pecas.iter().any(|p| p.longe && p.pele.is_some());
    // Quem olha para baixo vê o casaco por dentro da gola: o pano do próprio corpo tem avesso.
    let mut avessos: Vec<(Handle<Cena>, Handle<Cena>)> = Vec::new();
    let mut com_avesso = |tecido: &Handle<Cena>| {
        if let Some((_, pronto)) = avessos.iter().find(|(de, _)| de == tecido) {
            return pronto.clone();
        }
        let Some(mut copia) = cenas.get(tecido).cloned() else { return tecido.clone() };
        copia.base.cull_mode = None;
        copia.base.double_sided = true;
        let pronto = cenas.add(copia);
        avessos.push((tecido.clone(), pronto.clone()));
        pronto
    };
    let mut armacoes: [Vec<Entity>; 2] = default();
    for (qual, nos) in armacoes.iter_mut().enumerate() {
        let pe = commands.spawn((ChildOf(raiz), base, Visibility::Inherited)).id();
        // O rosto não se vê em primeira pessoa, mas malha com alvos sem pesos não é desenhada.
        if let Some(rosto) = molde.rosto() {
            commands.entity(pe).insert(rosto);
        }
        *nos = vec![Entity::PLACEHOLDER; molde.nos.len()];
        for &i in &molde.ordem {
            let pai = molde.nos[i].pai.map_or(pe, |p| nos[p]);
            let mut local = molde.nos[i].local;
            if qual == 0 && i == esqueleto.cabeca {
                // A cabeça vira um ponto dentro da gola: quem olha é a câmera.
                local.scale = Vec3::splat(0.01);
            }
            nos[i] = commands.spawn((ChildOf(pai), local, Visibility::Inherited, Junta)).id();
        }
        for peca in &molde.pecas {
            let Some((avesso, juntas)) = &peca.pele else { continue };
            let pele = SkinnedMesh { inverse_bindposes: avesso.clone(), joints: juntas.iter().map(|&j| nos[j]).collect() };
            let malha = if qual == 0 && !peca.longe {
                commands.spawn((ChildOf(pe), Mesh3d(peca.malha.clone()), MeshMaterial3d(com_avesso(&peca.material)), pele, NotShadowCaster)).id()
            } else if qual == 1 && peca.longe == tem_longe {
                commands.spawn((ChildOf(pe), Mesh3d(peca.malha.clone()), MeshMaterial3d(molde.sombra.clone()), pele, RenderLayers::layer(CAMADA_DE_SOMBRA))).id()
            } else {
                continue;
            };
            if let Some(pesos) = peca.pesos(pe) {
                commands.entity(malha).insert(pesos);
            }
        }
    }

    // As mãos: de que lado fica a palma e em que eixo cada dedo se fecha, medidos no repouso.
    let mundo = repouso(&molde.nos, &molde.ordem);
    let onde = |i: usize| Vec3::from(mundo[i].translation);
    let mut dedos: [Vec<Dedo>; 2] = default();
    let mut pega = Transform::IDENTITY;
    let mut bases = [Quat::IDENTITY; 2];
    for s in 0..2 {
        let mao = esqueleto.maos[s];
        let Some(Mao { ao_longo, atraves, palma, falanges }) = Mao::nova(&molde.nos, &mundo, mao, s) else {
            warn!("eu: mão sem dedos reconhecíveis; fica aberta");
            continue;
        };
        bases[s] = esqueleto.acerto * eixos_da_mao(s, ao_longo, palma);
        dedos[s] = falanges.iter().map(|f| Dedo { junta: armacoes[0][f.no], repouso: molde.nos[f.no].local.rotation, eixo: f.eixo, polegar: f.polegar }).collect();
        if s == 1 {
            let (escala, rot, _) = mundo[mao].to_scale_rotation_translation();
            let eixos = Mat3::from_cols(palma, atraves, palma.cross(atraves));
            let no_mundo = onde(mao) + ao_longo * 0.085 + palma * 0.032;
            pega = Transform {
                translation: mundo[mao].inverse().transform_point3(no_mundo),
                rotation: rot.inverse() * Quat::from_mat3(&eixos),
                scale: Vec3::splat(1.0 / escala.x.max(1e-3)),
            };
        }
    }
    let na_mao = commands
        .spawn((ChildOf(armacoes[0][esqueleto.maos[1]]), pega, Mesh3d(itens.malha(Item::Pedra)), MeshMaterial3d(materiais.liso.clone()), Visibility::Hidden))
        .id();
    let bolsos = (0..12).map(|_| commands.spawn((ChildOf(raiz), Transform::IDENTITY, Mesh3d(itens.malha(Item::Pedra)), MeshMaterial3d(materiais.liso.clone()), NotShadowCaster, Visibility::Hidden)).id()).collect();
    let abas = [0, 1].map(|_| commands.spawn((ChildOf(raiz), Transform::IDENTITY, Mesh3d(itens.1.clone()), MeshMaterial3d(materiais.liso.clone()), NotShadowCaster, Visibility::Hidden)).id());
    let juntas = armacoes.map(|nos| esqueleto.elos.iter().map(|elo| nos[elo.no]).collect());
    commands.entity(raiz).insert(MeuCorpo {
        molde: indice,
        juntas,
        dedos,
        na_mao,
        bolsos,
        abas,
        mostrando: None,
        pega,
        base: bases,
        giro: [Quat::IDENTITY; 2],
        quieto: 0.0,
        olhava: Vec2::ZERO,
        virada: Vec2::ZERO,
        punho: [Vec3::ZERO; 2],
        uso: [0.0; 2],
        fecho: 0.0,
    });
    info!("eu: corpo de {nome} vestido");
}

type Ossos<'w, 's, 'a> = Query<'w, 's, &'a mut Transform, (With<Junta>, Without<Jogador>, Without<MeuCorpo>)>;

/// Do referencial do jogador (olhos na origem, direita, cima, frente do olhar) para o do modelo.
struct Olhar {
    olho: Vec3,
    direita: Vec3,
    cima: Vec3,
    frente: Vec3,
}

impl Olhar {
    /// `virada` é quanto o olhar está para a esquerda do corpo; `avanco`, quanto o pescoço dobrou.
    fn novo(arfagem: f32, balanco: f32, virada: f32, avanco: f32) -> Self {
        let (s, c) = arfagem.sin_cos();
        let gira = Quat::from_rotation_y(virada);
        Self {
            olho: Vec3::new(0.0, ALTURA_OLHOS + balanco, RECUO) + gira * Vec3::Z * avanco,
            direita: gira * Vec3::NEG_X,
            cima: gira * Vec3::new(0.0, c, -s),
            frente: gira * Vec3::new(0.0, s, c),
        }
    }

    /// `direita` para o lado da mão direita, que no modelo é -X.
    fn ponto(&self, direita: f32, cima: f32, frente: f32) -> Vec3 {
        self.olho + self.rumo(direita, cima, frente)
    }

    fn rumo(&self, direita: f32, cima: f32, frente: f32) -> Vec3 {
        self.direita * direita + self.cima * cima + self.frente * frente
    }
}

/// Quanto a mão que carrega fica para trás do olhar, em metros (para a direita, para cima).
/// `virada` é a pressa do olhar em radianos por segundo. Dois centímetros com a maçã, sete com
/// o machado, e nunca mais que isso.
fn atraso_da_mao(virada: Vec2, massa: f32) -> Vec2 {
    let teto = 0.017 + 0.033 * massa.min(2.0);
    (Vec2::new(virada.x, -virada.y) * 0.035 * (0.4 + massa)).clamp_length_max(teto)
}

/// O que as mãos fazem quando ninguém lhes pede nada.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Descanso {
    Soltas,
    /// Parede a menos de dois palmos: a esquerda se apoia nela, a esta distância.
    Parede(f32),
    /// Gente demais em volta: a esquerda sobe à frente do peito.
    Aperto,
    /// Parado há tempo: uma esfrega a outra. O número é o ponto do gesto, de 0 a 1.
    Esfregar(f32),
}

/// Escolhe o descanso. `parede` é a distância até a parede em frente; `gente`, quantos estão a
/// um braço; `quieto`, há quantos segundos se está parado.
fn descanso(parede: Option<f32>, gente: usize, quieto: f32, livres: bool, parado: bool) -> Descanso {
    const ESPERA: f32 = 10.0;
    const DURA: f32 = 2.6;
    const VOLTA: f32 = 17.0;
    match parede {
        Some(d) if d < 0.62 && parado => Descanso::Parede(d),
        _ if gente >= 3 => Descanso::Aperto,
        _ if livres && quieto > ESPERA && (quieto - ESPERA) % VOLTA < DURA => Descanso::Esfregar((quieto - ESPERA) % VOLTA / DURA),
        _ => Descanso::Soltas,
    }
}

/// Os eixos de uma mão (palma, do mínimo ao indicador, e o terceiro) a partir de para onde
/// apontam os dedos e a palma. A esquerda é o espelho da direita.
fn eixos_da_mao(s: usize, dedos: Vec3, palma: Vec3) -> Quat {
    let dedos = dedos.normalize_or(Vec3::Z);
    let palma = (palma - dedos * palma.dot(dedos)).normalize_or(Vec3::Y);
    let atraves = dedos.cross(palma) * if s == 0 { -1.0 } else { 1.0 };
    Quat::from_mat3(&Mat3::from_cols(palma, atraves, palma.cross(atraves)))
}

/// Sobe de 0 a 1 em `ida`, fica, e volta a 0 a partir de `volta`.
fn vai_e_volta(t: f32, ida: f32, volta: f32) -> f32 {
    amaciar(t / ida) * (1.0 - amaciar((t - volta) / (1.0 - volta)))
}

/// Segue o jogador, anda com ele e move as mãos.
fn viver(
    tempo: Res<Time>,
    corpos: Res<Corpos>,
    maos: Res<Maos>,
    itens: Res<Itens>,
    (vida, colisao, sinais): (Res<Vida>, Res<Colisao>, Res<crate::jogo::sinais::Sinais>),
    jogador: Single<(&mut Jogador, &Transform)>,
    gente: Query<&Transform, (With<Pessoa>, Without<Jogador>, Without<MeuCorpo>, Without<Junta>)>,
    meu: Option<Single<(&mut MeuCorpo, &mut Transform), Without<Jogador>>>,
    mut ossos: Ossos,
    mut pecas: Query<(&mut Mesh3d, &mut Transform, &mut Visibility), (Without<Junta>, Without<Jogador>, Without<MeuCorpo>, Without<Pessoa>)>,
) {
    let Some(meu) = meu else { return };
    let (mut corpo, mut lugar) = meu.into_inner();
    let (mut jogador, camera) = jogador.into_inner();
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    if dt == 0.0 {
        return;
    }
    let esqueleto = &corpos.moldes[corpo.molde].esqueleto;
    // O passo, a câmera e o som saem do ciclo do jogador; aqui ele só ganha pernas.
    (jogador.perna, jogador.carga) = (esqueleto.comprimento_da_perna(), maos.segura.map_or(0.0, Item::massa));
    let (sen, cos) = jogador.corpo.sin_cos();
    let frente = Vec3::new(-sen, 0.0, -cos);
    let pes = Vec3::new(jogador.em.x, jogador.vertical.alto, jogador.em.y);
    *lugar = Transform::from_translation(pes - frente * RECUO).with_rotation(Quat::from_rotation_y(jogador.corpo));

    let virada = volta(jogador.corpo, jogador.guinada);
    let animo = Animo { rapidez: jogador.rapidez, ciclo: jogador.ciclo, tempo: agora, semente: 0.7, no_lugar: f32::from(jogador.virando()), agacha: jogador.encolhido(), no_ar: f32::from(jogador.vertical.no_ar), ..default() };
    let mut pose = esqueleto.postura(&animo);
    // Primeiro vira a cabeça, depois o peito; os pés só quando o pescoço não dá mais.
    pose.peito = Quat::from_rotation_y(0.45 * virada) * pose.peito;
    let mira = jogador.mira();
    pose.cabeca = Quat::from_rotation_y(virada) * Quat::from_rotation_x(-mira * 0.8);

    // As mãos. O que se segura fica à vista, embaixo e à direita, e acompanha um pouco o olhar.
    // A altura dos olhos acima dos próprios pés, que podem estar no meio-fio ou no ar.
    let balanco = camera.translation.y - jogador.vertical.alto - ALTURA_OLHOS;
    let avanco = jogador.avanco().length();
    let olhar = Olhar::novo((mira * 0.75).clamp(-0.9, 0.5), balanco, virada, avanco);
    let direto = Olhar::novo(mira, balanco, virada, avanco);
    // Com o casaco aberto, cada lugar tem um ponto diante dos olhos; fechado, a mão vai ao quadril.
    let aberto = amaciar(maos.aberto);
    let na_vista = |lugar: Lugar, k: usize| {
        let a = lugar.ancora();
        direto.ponto(0.21 * a.x + 0.06 * k as f32 * a.x.signum(), -0.05 + 0.13 * a.y, 0.46)
    };
    let no_corpo = |lugar: Lugar| match lugar {
        Lugar::Direito => Vec3::new(-0.19, 0.93, RECUO - 0.08),
        Lugar::Esquerda => Vec3::new(0.16, 1.05, RECUO + 0.16),
        _ => Vec3::new(0.11, 1.12, RECUO + 0.04),
    };
    let parado = jogador.rapidez < 0.25;
    let corre = ((jogador.rapidez - 2.6) / 1.2).clamp(0.0, 1.0);
    let livres = maos.segura.is_none() && !maos.ocupadas(agora);
    corpo.quieto = if parado && livres && !jogador.virando() { corpo.quieto + dt } else { 0.0 };

    // A mão que carrega fica um pouco para trás do olhar, tanto mais quanto pesa a peça.
    let agora_olha = Vec2::new(jogador.guinada, mira);
    let girou = Vec2::new(volta(corpo.olhava.x, agora_olha.x), agora_olha.y - corpo.olhava.y) / dt;
    corpo.olhava = agora_olha;
    let alisa = 1.0 - (-9.0 * dt).exp();
    corpo.virada = corpo.virada + (girou.clamp_length_max(12.0) - corpo.virada) * alisa;
    let atraso = atraso_da_mao(corpo.virada, jogador.carga);
    // Consciência baixa: as mãos tremem.
    let medo = ((30.0 - vida.consciencia) / 30.0).clamp(0.0, 1.0);
    // As mãos tremem de medo e de frio: roupa encharcada num dia frio não se esconde.
    let tremor = Vec3::new((agora * 31.0).sin(), (agora * 37.0 + 1.0).sin(), (agora * 29.0 + 2.0).sin()) * 0.006 * (medo + 0.8 * sinais.tremor + 1.1 * sinais.abalo).min(1.4);

    // Parede em frente e gente a um braço: as mãos se recolhem ou se adiantam.
    let rumo_do_olhar = jogador.frente();
    let parede = colisao.raio_parede(jogador.em, rumo_do_olhar, 0.9).map(|p| p.distance(jogador.em));
    let a_um_braco = gente.iter().filter(|g| g.translation.xz().distance_squared(jogador.em) < 0.95 * 0.95).count();
    let folga = parede.map_or(1.0, |d| ((d - 0.30) / 0.45).clamp(0.0, 1.0));

    let passo = (jogador.ciclo * std::f32::consts::TAU).sin() * 0.012 * jogador.rapidez.min(3.0);
    let carrega = olhar.ponto(0.20 + atraso.x, -0.20 + passo + atraso.y, 0.22 + 0.14 * folga) + tremor;
    let mut alvo: [Option<Vec3>; 2] = [None, maos.segura.map(|_| carrega)];
    let aperto = maos.segura.map_or(0.0, Item::aperto);
    let mut fecho = aperto.max(if maos.segura.is_none() { 0.55 * corre } else { 0.0 });
    let mut fecho_esquerdo = 0.12 + 0.5 * corre;
    // Para onde apontam os dedos e a palma de cada mão. Quem segura mostra a peça: dedos
    // para a frente e para cima, palma virada para dentro (ou para cima, se a peça é de pousar).
    let pousada = maos.segura.is_some_and(|i| i.aperto() < 0.6);
    let segurando = if pousada { (olhar.rumo(-0.25, 0.30, 0.9), olhar.rumo(-0.45, 0.9, -0.2)) } else { (olhar.rumo(-0.20, 0.45, 0.85), olhar.rumo(-0.95, 0.25, -0.1)) };
    let mut vira: [(Vec3, Vec3); 2] = [segurando; 2];
    if aberto > 0.02 {
        // A esquerda segura a aba; a direita paira sobre o lugar apontado, ou traz a peça aos olhos.
        let solta = esqueleto.punho(&pose, 0);
        alvo[0] = Some(solta.lerp(direto.ponto(-0.27, -0.17, 0.30), aberto));
        vira[0] = (direto.rumo(0.5, 0.6, 0.5), direto.rumo(0.9, 0.0, -0.3));
        fecho_esquerdo = 0.7;
        let paira = if maos.examina.is_some() { direto.ponto(0.03, -0.06, 0.27) } else { na_vista(maos.lugar, 0) + direto.rumo(0.05, -0.04, -0.10) };
        let de = alvo[1].unwrap_or_else(|| esqueleto.punho(&pose, 1));
        alvo[1] = Some(de.lerp(paira, aberto) + tremor);
        if maos.segura.is_none() {
            vira[1] = (direto.rumo(-0.2, 0.5, 0.8), direto.rumo(-0.3, -0.8, 0.3));
            fecho = 0.25;
        }
    } else if let Some(t) = sinais.enxuga.filter(|_| !maos.ocupadas(agora) && maos.furta.is_none()) {
        // Calor: a manga esquerda passa pela testa, de um lado ao outro.
        let de = esqueleto.punho(&pose, 0);
        let testa = direto.ponto(-0.10 + 0.16 * t, 0.07, 0.15);
        alvo[0] = Some(de.lerp(testa, vai_e_volta(t, 0.3, 0.75)));
        vira[0] = (direto.rumo(0.9, 0.35, 0.1), direto.rumo(0.0, -0.3, -1.0));
        fecho_esquerdo = 0.2;
    } else if sinais.aperto > 0.02 && !maos.ocupadas(agora) && maos.furta.is_none() && maos.bilhete < 0.02 {
        // Fome: a esquerda aperta o casaco contra a barriga enquanto o ronco dura.
        let de = esqueleto.punho(&pose, 0);
        alvo[0] = Some(de.lerp(olhar.ponto(-0.03, -0.40, 0.17), amaciar(sinais.aperto.min(1.0) * 2.0)) + tremor);
        vira[0] = (olhar.rumo(0.8, -0.1, 0.3), olhar.rumo(0.0, 0.0, -1.0));
        fecho_esquerdo = 0.75;
    } else if let Some((ponto, fundo, chegada)) = maos.furta {
        // Do mundo para o referencial do modelo, que olha para +Z.
        let no_corpo = lugar.rotation.inverse() * (ponto - lugar.translation);
        let no_modelo = Vec3::new(-no_corpo.x, no_corpo.y, -no_corpo.z);
        let ate_la = (no_modelo - direto.olho).normalize_or(Vec3::Z);
        // O punho para a um palmo do bolso; são os dedos que entram, devagar.
        let ate = no_modelo - ate_la * (0.13 - 0.11 * fundo);
        let de = esqueleto.punho(&pose, 1);
        alvo[1] = Some(de.lerp(ate, amaciar(chegada)) + tremor * (1.0 + 2.0 * fundo));
        vira[1] = (ate_la + Vec3::Y * 0.15, Vec3::NEG_Y + ate_la * 0.4);
        fecho = 0.12 + 0.5 * fundo;
    } else if maos.bilhete > 0.02 {
        // A esquerda ergue o bilhete à altura do peito, virado para os olhos.
        let solta = esqueleto.punho(&pose, 0);
        alvo[0] = Some(solta.lerp(olhar.ponto(-0.17, -0.19, 0.33), amaciar(maos.bilhete)) + tremor);
        vira[0] = (olhar.rumo(0.3, 0.8, 0.4), olhar.rumo(0.5, 0.2, -0.8));
        fecho_esquerdo = 0.6;
    } else if !maos.ocupadas(agora) {
        match descanso(parede, a_um_braco, corpo.quieto, livres, parado) {
            Descanso::Soltas => {}
            Descanso::Parede(d) => {
                // A palma esquerda na parede, à altura do ombro.
                alvo[0] = Some(direto.olho + olhar.direita * -0.24 + Vec3::Y * -0.30 + Quat::from_rotation_y(virada) * Vec3::Z * (d - 0.05).clamp(0.2, 0.55) + tremor);
                vira[0] = (Vec3::Y + olhar.direita * 0.2, Quat::from_rotation_y(virada) * Vec3::Z);
                fecho_esquerdo = 0.05;
            }
            Descanso::Aperto => {
                // Mão aberta à frente do peito, abrindo caminho.
                alvo[0] = Some(olhar.ponto(-0.14, -0.33, 0.30) + tremor);
                vira[0] = (olhar.rumo(0.25, 0.9, 0.3), olhar.rumo(0.0, -0.1, 1.0));
                fecho_esquerdo = 0.1;
            }
            Descanso::Esfregar(t) => {
                // As duas se encontram à frente da barriga; a direita corre sobre a esquerda.
                let entra = vai_e_volta(t, 0.2, 0.8);
                let roda = (t * 9.0 * std::f32::consts::TAU).sin() * 0.025;
                for (s, lado) in [(0, -1.0), (1, 1.0)] {
                    let de = esqueleto.punho(&pose, s);
                    let junto = olhar.ponto(lado * 0.045, -0.36 + lado * roda * 0.4, 0.27 + lado * roda);
                    alvo[s] = Some(de.lerp(junto, entra) + tremor);
                    vira[s] = (olhar.rumo(-lado * 0.75, 0.25, 0.6), olhar.rumo(-lado, -0.1, 0.0));
                }
                (fecho, fecho_esquerdo) = (0.3, 0.3);
            }
        }
    }
    // A guarda sobe os dois punhos à frente do rosto; quem agarra leva as duas mãos ao casaco do outro.
    let mut rapido = [false; 2];
    let guarda = amaciar(maos.guarda);
    if guarda > 0.01 || maos.agarra {
        for (s, lado) in [(0, -1.0), (1, 1.0)] {
            let de = alvo[s].unwrap_or_else(|| esqueleto.punho(&pose, s));
            if maos.agarra {
                alvo[s] = Some(direto.ponto(lado * 0.13, -0.26, 0.50) + tremor * 2.0);
                vira[s] = (direto.rumo(-lado * 0.2, 0.2, 1.0), direto.rumo(-lado, -0.2, 0.0));
            } else {
                alvo[s] = Some(de.lerp(direto.ponto(lado * 0.10, -0.09 + 0.02 * lado, 0.25), guarda));
                vira[s] = (direto.rumo(-lado * 0.1, 1.0, 0.15), direto.rumo(-lado * 0.4, 0.0, -1.0));
            }
        }
        (fecho, fecho_esquerdo) = (0.9, 0.9);
    }
    if let Some((gesto, t)) = maos.fase(agora) {
        let descanso = alvo[1].unwrap_or_else(|| esqueleto.punho(&pose, 1));
        match gesto {
            Gesto::Pegar(ponto) => {
                // Do mundo para o referencial do modelo, que olha para +Z. Bêbada, a mão erra
                // o alvo por centímetros.
                let no_corpo = lugar.rotation.inverse() * (ponto - lugar.translation);
                let no_modelo = Vec3::new(-no_corpo.x, no_corpo.y, -no_corpo.z) + sinais.erro;
                // O punho para um palmo antes: quem chega à peça são os dedos.
                let ate = no_modelo - (no_modelo - direto.olho).normalize_or(Vec3::Z) * 0.09;
                alvo[1] = Some(descanso.lerp(ate, vai_e_volta(t, 0.45, 0.6)));
                fecho = aperto.max(0.5) * amaciar((t - 0.35) / 0.2);
                // A mão vai de palma para baixo, dedos apontados à peça.
                let ate_la = (no_modelo - direto.olho).normalize_or(Vec3::Z);
                vira[1] = (ate_la + Vec3::Y * 0.25, Vec3::NEG_Y + ate_la * 0.4);
            }
            Gesto::Bolso(onde) => {
                let la = if aberto > 0.5 { na_vista(onde, 0) } else { no_corpo(onde) };
                alvo[1] = Some(descanso.lerp(la, vai_e_volta(t, 0.4, 0.6)));
                fecho = aperto.max(0.45);
            }
            Gesto::Empurrar => {
                let ida = vai_e_volta(t, 0.35, 0.55);
                for (s, lado) in [(0, -1.0), (1, 1.0)] {
                    let de = alvo[s].unwrap_or_else(|| esqueleto.punho(&pose, s));
                    alvo[s] = Some(de.lerp(direto.ponto(lado * 0.17, -0.20, 0.30 + 0.30 * ida), amaciar(t / 0.2) * (1.0 - amaciar((t - 0.75) / 0.25))));
                    // Palmas para a frente, dedos para cima.
                    vira[s] = (direto.rumo(-lado * 0.15, 1.0, 0.25), direto.rumo(0.0, -0.2, 1.0));
                }
                fecho = 0.0;
            }
            Gesto::Comer => {
                // Três mordidas: a mão vai à boca e recua um pouco entre uma e outra.
                let morde = 0.5 + 0.5 * (t * 3.0 * std::f32::consts::TAU - PI * 0.5).sin();
                let boca = direto.ponto(0.03, -0.10 - 0.05 * (1.0 - morde), 0.10 + 0.07 * (1.0 - morde));
                alvo[1] = Some(descanso.lerp(boca, vai_e_volta(t, 0.2, 0.85)));
                vira[1] = (direto.rumo(-0.75, 0.55, 0.2), direto.rumo(-0.3, 0.3, -0.9));
            }
            Gesto::Atirar => {
                let atras = direto.ponto(0.30, 0.05, -0.12);
                let adiante = direto.ponto(0.12, -0.02, 0.62);
                let p = if t < 0.4 { descanso.lerp(atras, amaciar(t / 0.4)) } else { atras.lerp(adiante, amaciar((t - 0.4) / 0.25)) };
                alvo[1] = Some(p.lerp(descanso, amaciar((t - 0.75) / 0.25)));
                fecho = aperto * (1.0 - amaciar((t - 0.55) / 0.1));
                vira[1] = (direto.rumo(-0.1, 0.5, 0.85), direto.rumo(-0.3, -0.5, 0.8));
            }
            Gesto::Oferecer => {
                alvo[1] = Some(descanso.lerp(direto.ponto(0.10, -0.26, 0.52), vai_e_volta(t, 0.25, 0.8)));
                fecho = 0.25;
                vira[1] = (direto.rumo(-0.2, 0.1, 1.0), direto.rumo(-0.15, 1.0, 0.0));
            }
            Gesto::Bate(golpe, s) => {
                // A mão segue a curva do golpe, a mesma que o teste de contato lê.
                let (lado, segundos) = (if s == 1 { 1.0 } else { -1.0 }, t * golpe.dura());
                let tempos = golpe.tempos();
                let p = crate::jogo::briga::trajeto(golpe, segundos);
                let de = alvo[s].unwrap_or_else(|| esqueleto.punho(&pose, s));
                // Sai de onde a mão estava e volta para lá.
                let entra = amaciar(segundos / (0.6 * tempos.preparo)) * (1.0 - amaciar((t - 0.85) / 0.15));
                alvo[s] = Some(de.lerp(direto.ponto(lado * p.x, p.y, p.z), entra));
                rapido[s] = true;
                // O ombro vai atrás do braço: o peito gira para dentro do golpe.
                let estende = ((segundos - tempos.preparo) / tempos.contato).clamp(0.0, 1.0) * (1.0 - amaciar((segundos - tempos.preparo - tempos.contato) / tempos.volta));
                let recua = amaciar(segundos / tempos.preparo) * (1.0 - estende);
                pose.peito = Quat::from_rotation_y(lado * (0.30 * estende - 0.18 * recua)) * pose.peito;
                match golpe {
                    Golpe::Tapa => {
                        // Mão aberta, palma para dentro.
                        vira[s] = (direto.rumo(-lado * 0.3, 0.45, 1.0), direto.rumo(-lado, 0.0, 0.3));
                        if s == 1 { fecho = 0.1 } else { fecho_esquerdo = 0.1 }
                    }
                    Golpe::Soco | Golpe::Empurrao => {
                        // Punho fechado, os nós dos dedos à frente.
                        vira[s] = (direto.rumo(0.0, 0.1, 1.0), direto.rumo(0.0, -1.0, 0.0));
                        if s == 1 { fecho = 1.0 } else { fecho_esquerdo = 1.0 }
                    }
                    Golpe::Objeto | Golpe::Machado => {
                        // O que pesa sobe de pé e desce deitado.
                        vira[1] = (direto.rumo(-0.2, 0.9 - 1.3 * estende, 0.4 + 0.5 * estende), direto.rumo(-0.95, 0.1, -0.1));
                        fecho = aperto.max(0.8);
                    }
                }
            }
        }
    }
    for s in 0..2 {
        let solto = esqueleto.punho(&pose, s);
        let quer = alvo[s].unwrap_or(solto);
        if corpo.uso[s] < 0.01 {
            corpo.punho[s] = solto;
        }
        // O golpe não espera a mão amaciar o caminho.
        let pressa = 1.0 - (-if rapido[s] { 70.0 } else { 16.0 } * dt).exp();
        corpo.punho[s] = corpo.punho[s].lerp(quer, pressa);
        let uso = corpo.uso[s] + (f32::from(alvo[s].is_some()) - corpo.uso[s]) * (1.0 - (-10.0 * dt).exp());
        corpo.uso[s] = uso;
        let quer = eixos_da_mao(s, vira[s].0, vira[s].1) * corpo.base[s].inverse();
        corpo.giro[s] = if uso < 0.02 { quer } else { corpo.giro[s].slerp(quer, 1.0 - (-12.0 * dt).exp()) };
        if uso > 0.01 {
            let ponto = solto.lerp(corpo.punho[s], uso);
            esqueleto.alcancar(&mut pose, s, ponto);
            pose.mao[s] = Some((corpo.giro[s], amaciar(uso)));
        }
    }

    let mut locais = [Quat::IDENTITY; MAX_ELOS];
    let bacia = esqueleto.resolver(&pose, &mut locais);
    for armacao in &corpo.juntas {
        escrever_pose(esqueleto, &locais, bacia, armacao, &mut ossos);
    }

    // Os dedos da mão direita fecham em volta do que se segura; os da esquerda ficam soltos.
    corpo.fecho += (fecho - corpo.fecho) * (1.0 - (-18.0 * dt).exp());
    for (s, dedos) in corpo.dedos.iter().enumerate() {
        let aperto = if s == 1 { corpo.fecho } else { fecho_esquerdo };
        for dedo in dedos {
            let angulo = if dedo.polegar { 0.35 * aperto } else { 0.15 + 0.85 * aperto };
            if let Ok(mut osso) = ossos.get_mut(dedo.junta) {
                osso.rotation = dedo.repouso * Quat::from_axis_angle(dedo.eixo, angulo);
            }
        }
    }

    // A peça na mão.
    if corpo.mostrando != maos.segura {
        corpo.mostrando = maos.segura;
        if let Ok((mut malha, mut encaixe, mut visivel)) = pecas.get_mut(corpo.na_mao) {
            if let Some(item) = maos.segura {
                malha.0 = itens.malha(item);
                *encaixe = corpo.pega * item.encaixe();
            }
            *visivel = if maos.segura.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        }
    }

    // As peças na boca dos bolsos, só com o casaco aberto.
    let mut usados = 0;
    if aberto > 0.02 {
        let de_frente = Quat::from_rotation_y(PI) * Quat::from_mat3(&Mat3::from_cols(-direto.direita, direto.cima, direto.frente));
        let mut por_lugar = [0usize; Lugar::TODOS.len()];
        for (onde, peca) in vida.casaco.todas().filter(|(l, _)| vida.casaco.em_casa || *l != Lugar::Buraco) {
            let Some(&entidade) = corpo.bolsos.get(usados) else { break };
            let k = por_lugar[onde as usize];
            por_lugar[onde as usize] += 1;
            if let Ok((mut malha, mut local, mut visivel)) = pecas.get_mut(entidade) {
                let (quer, p) = (itens.malha(peca.item), na_vista(onde, k));
                if malha.0 != quer {
                    malha.0 = quer;
                }
                // O que é comprido fica de pé na boca do bolso; o resto, deitado como caiu.
                let giro = if matches!(peca.item, Item::Machado | Item::Lebre) { Quat::IDENTITY } else { Quat::from_rotation_x(-0.9) };
                *local = Transform { translation: Vec3::new(-p.x, p.y, -p.z), rotation: de_frente * giro, scale: Vec3::splat(aberto) };
                visivel.set_if_neq(Visibility::Inherited);
            }
            usados += 1;
        }
    }
    for &entidade in corpo.bolsos.iter().skip(usados) {
        if let Ok((_, _, mut visivel)) = pecas.get_mut(entidade) {
            visivel.set_if_neq(Visibility::Hidden);
        }
    }
    // As abas abrem para os lados, uma de cada vez de dentro para fora.
    for (entidade, lado) in corpo.abas.into_iter().zip([-1.0, 1.0]) {
        let Ok((_, mut local, mut visivel)) = pecas.get_mut(entidade) else { continue };
        if aberto <= 0.02 {
            visivel.set_if_neq(Visibility::Hidden);
            continue;
        }
        let p = direto.ponto(lado * (0.04 + 0.145 * aberto), -0.07, 0.52);
        // A costura da beirada fica para o meio; a aba direita é a esquerda espelhada.
        let frente = Quat::from_mat3(&Mat3::from_cols(-direto.direita, direto.cima, direto.frente));
        let giro = Quat::from_rotation_y(PI) * frente * Quat::from_rotation_y(lado * 0.22) * Quat::from_rotation_y(if lado > 0.0 { 0.0 } else { PI });
        *local = Transform { translation: Vec3::new(-p.x, p.y, -p.z), rotation: giro, scale: Vec3::new(aberto.max(0.05), 1.0, 1.0) };
        visivel.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_gesto_tem_comeco_meio_e_fim() {
        let mut maos = Maos::default();
        assert!(!maos.ocupadas(0.0));
        maos.gesticular(Gesto::Comer, 10.0);
        let (gesto, t) = maos.fase(10.65).unwrap();
        assert_eq!(gesto, Gesto::Comer);
        assert!((t - 0.5).abs() < 0.01);
        assert!(!maos.ocupadas(11.4), "o gesto acaba sozinho");
        assert!(vai_e_volta(0.0, 0.3, 0.7) < 0.01 && vai_e_volta(0.5, 0.3, 0.7) > 0.99 && vai_e_volta(1.0, 0.3, 0.7) < 0.01);
    }

    #[test]
    fn a_mao_atrasa_mais_com_o_machado_que_com_a_maca() {
        let virando = Vec2::new(6.0, 0.0);
        let (maca, machado) = (atraso_da_mao(virando, Item::Maca.massa()).length(), atraso_da_mao(virando, Item::Machado.massa()).length());
        assert!((0.015..0.025).contains(&maca) && (0.06..0.075).contains(&machado), "{maca} e {machado}");
        assert_eq!(atraso_da_mao(Vec2::ZERO, 1.6), Vec2::ZERO);
        // Atirar o que pesa demora mais; o golpe tem os tempos da tabela, pese o que pesar.
        let golpe = |item| {
            let mut maos = Maos { segura: item, ..default() };
            maos.gesticular(Gesto::Atirar, 0.0);
            maos.fase(0.3).unwrap().1
        };
        assert!(golpe(Some(Item::Machado)) < golpe(Some(Item::Maca)));
        let mut maos = Maos { segura: Some(Item::Machado), ..default() };
        maos.gesticular(Gesto::Bate(Golpe::Machado, 1), 0.0);
        assert!((maos.fase(0.45).unwrap().1 * Golpe::Machado.dura() - 0.45).abs() < 1e-4);
    }

    #[test]
    fn as_maos_descansam_conforme_o_lugar() {
        assert_eq!(descanso(None, 0, 3.0, true, true), Descanso::Soltas);
        assert_eq!(descanso(Some(0.4), 5, 0.0, true, true), Descanso::Parede(0.4), "a parede vem antes da gente");
        assert_eq!(descanso(Some(0.4), 0, 0.0, true, false), Descanso::Soltas, "andando, ninguém se apoia");
        assert_eq!(descanso(None, 3, 0.0, false, false), Descanso::Aperto);
        assert!(matches!(descanso(None, 0, 11.0, true, true), Descanso::Esfregar(t) if t > 0.3 && t < 0.5));
        assert_eq!(descanso(None, 0, 11.0, false, true), Descanso::Soltas, "com a mão ocupada não se esfrega");
        assert_eq!(descanso(None, 0, 14.0, true, true), Descanso::Soltas, "o gesto acaba");
    }

    #[test]
    fn toda_peca_tem_nome_e_malha() {
        let moldes = Moldes::novos();
        for item in Item::TODOS {
            assert!(item.malha(&moldes).count_vertices() > 0);
            assert_eq!(Item::de(&format!("{item:?}").to_lowercase()), Some(item));
            assert!(item.nome().starts_with("a ") || item.nome().starts_with("o "));
        }
    }
}
