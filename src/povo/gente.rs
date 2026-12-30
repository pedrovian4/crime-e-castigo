//! Gente e bichos modelados vértice a vértice: corpos feitos de seções empilhadas,
//! com membros separados para a animação e uma versão simples para ver de longe.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use serde::Deserialize;

use crate::mundo::malha::{Construtor, Cor, Moldes, Secao, amaciar, cor, secao, tom};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Deserialize)]
pub enum Tipo {
    Operario,
    Mercador,
    Estudante,
    Guarda,
    Mulher,
    Senhora,
    Velho,
    Menino,
}

impl Tipo {
    pub const TODOS: [Tipo; 8] = [Tipo::Operario, Tipo::Mercador, Tipo::Estudante, Tipo::Guarda, Tipo::Mulher, Tipo::Senhora, Tipo::Velho, Tipo::Menino];

    /// A velocidade em que essa gente anda sem pensar, em m/s. Sai do comprimento da perna
    /// (`0,43 * sqrt(9,81 * perna)`): quem tem perna curta anda mais devagar em vez de dar
    /// mais passos. A saia longa encurta a passada, e o velho mal levanta o pé.
    pub fn passo_de_conforto(self) -> f32 {
        let perna: f32 = match self {
            Tipo::Operario | Tipo::Mercador | Tipo::Estudante | Tipo::Guarda => 0.86,
            Tipo::Mulher | Tipo::Senhora | Tipo::Velho => 0.80,
            Tipo::Menino => 0.66,
        };
        let jeito = match self {
            Tipo::Senhora => 0.88,
            Tipo::Velho => 0.62,
            _ => 1.0,
        };
        0.43 * (9.81 * perna).sqrt() * jeito
    }

    pub fn nome(self) -> &'static str {
        match self {
            Self::Operario => "Operário",
            Self::Mercador => "Mercador",
            Self::Estudante => "Estudante",
            Self::Guarda => "Guarda",
            Self::Mulher => "Mulher",
            Self::Senhora => "Senhora",
            Self::Velho => "Velho",
            Self::Menino => "Menino",
        }
    }

    pub fn com_artigo(self) -> &'static str {
        match self {
            Self::Operario => "o operário",
            Self::Mercador => "o mercador",
            Self::Estudante => "o estudante",
            Self::Guarda => "o guarda",
            Self::Mulher => "a mulher",
            Self::Senhora => "a senhora",
            Self::Velho => "o velho",
            Self::Menino => "o menino",
        }
    }

    pub fn mulher(self) -> bool {
        matches!(self, Self::Mulher | Self::Senhora)
    }

    /// O som do grito de quem leva um tranco.
    pub fn grito(self) -> &'static str {
        if self.mulher() || self == Self::Menino { "ai_m" } else { "ai_h" }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Chapeu {
    Nenhum,
    Bone,
    Cartola,
    Quepe,
    Lenco,
    Touca,
}

#[derive(Clone, Copy)]
struct Traje {
    tipo: Tipo,
    casaco: Cor,
    calca: Cor,
    /// Camisa, avental, faixa do quepe ou xale, conforme o tipo.
    detalhe: Cor,
    cabelo: Cor,
    barba: Option<Cor>,
    chapeu: Chapeu,
    /// Altura da barra do casaco: o cafetã de mercador desce até a canela.
    barra: f32,
}

pub const OMBRO: Vec3 = Vec3::new(0.202, 1.395, 0.0);
pub const QUADRIL: Vec3 = Vec3::new(0.095, 0.92, 0.0);
/// Onde a cabeça gira sobre o tronco.
pub const PESCOCO: Vec3 = Vec3::new(0.0, 1.50, 0.0);
/// Cotovelo em relação ao ombro e joelho em relação ao quadril.
pub const COTOVELO: Vec3 = Vec3::new(0.0, -0.29, 0.0);
pub const JOELHO: Vec3 = Vec3::new(0.0, -0.45, 0.0);
const COURO: (f32, f32, f32) = (0.10, 0.08, 0.07);

/// As malhas de um traje, uma por osso: é o que deixa cotovelo, joelho e pescoço dobrarem.
/// Saias não têm pernas.
pub struct Figurino {
    pub tipo: Tipo,
    pub corpo: Handle<Mesh>,
    pub cabeca: Handle<Mesh>,
    pub braco: Handle<Mesh>,
    pub antebraco: Handle<Mesh>,
    pub perna: Option<(Handle<Mesh>, Handle<Mesh>)>,
    /// Corpo inteiro numa peça só e com poucos lados, para depois dos 55 m.
    pub vulto: Handle<Mesh>,
    pub escala: f32,
}

#[derive(Resource)]
pub struct Elenco {
    pub figurinos: Vec<Figurino>,
    pub cavalos: Vec<Animal>,
    /// O cocheiro de formas simples, para quando não há modelo de gente que o faça.
    pub cocheiro: Handle<Mesh>,
    pub cao: Vec<Handle<Mesh>>,
    pub pombo: [Handle<Mesh>; 3],
    pub lebre: Handle<Mesh>,
}

/// Bicho de quatro patas articuladas (o cavalo já vem atrelado ao coche).
pub struct Animal {
    pub corpo: Handle<Mesh>,
    pub pata: Handle<Mesh>,
    pub vulto: Handle<Mesh>,
    /// Só o coche, para quando o cavalo é o modelo de `assets/bichos`: de perto, e de longe com o cocheiro.
    pub carro: Handle<Mesh>,
    pub vulto_carro: Handle<Mesh>,
    /// Roda de raios, com o eixo em x e o centro na origem: de perto ela gira.
    pub roda: Handle<Mesh>,
}

fn trajes() -> Vec<Traje> {
    use Chapeu::*;
    use Tipo::*;
    let t = |tipo, casaco: (f32, f32, f32), calca: (f32, f32, f32), detalhe: (f32, f32, f32), cabelo: (f32, f32, f32), barba: Option<(f32, f32, f32)>, chapeu, barra| Traje {
        tipo,
        casaco: cor(casaco.0, casaco.1, casaco.2),
        calca: cor(calca.0, calca.1, calca.2),
        detalhe: cor(detalhe.0, detalhe.1, detalhe.2),
        cabelo: cor(cabelo.0, cabelo.1, cabelo.2),
        barba: barba.map(|b| cor(b.0, b.1, b.2)),
        chapeu,
        barra,
    };
    let (castanho, preto, ruivo, palha, grisalho, branco) =
        ((0.26, 0.17, 0.11), (0.09, 0.08, 0.08), (0.48, 0.24, 0.12), (0.72, 0.60, 0.36), (0.52, 0.50, 0.47), (0.84, 0.82, 0.78));
    vec![
        // Camisas russas de algodão desbotado, calça enfiada na bota.
        t(Operario, (0.56, 0.20, 0.17), (0.20, 0.19, 0.20), (0.16, 0.13, 0.11), castanho, Some(castanho), Bone, 0.74),
        t(Operario, (0.30, 0.38, 0.50), (0.24, 0.21, 0.18), (0.16, 0.13, 0.11), preto, Some(preto), Bone, 0.74),
        t(Operario, (0.74, 0.70, 0.60), (0.22, 0.24, 0.30), (0.50, 0.18, 0.15), ruivo, Some(ruivo), Nenhum, 0.74),
        t(Mercador, (0.13, 0.16, 0.26), (0.12, 0.12, 0.13), (0.55, 0.16, 0.14), preto, Some(preto), Bone, 0.40),
        t(Mercador, (0.30, 0.21, 0.14), (0.14, 0.13, 0.12), (0.74, 0.66, 0.40), grisalho, Some(grisalho), Bone, 0.40),
        t(Estudante, (0.10, 0.10, 0.12), (0.16, 0.16, 0.18), (0.82, 0.80, 0.74), castanho, None, Cartola, 0.58),
        t(Estudante, (0.33, 0.31, 0.29), (0.25, 0.23, 0.21), (0.80, 0.78, 0.72), palha, None, Nenhum, 0.58),
        t(Estudante, (0.22, 0.25, 0.22), (0.15, 0.15, 0.16), (0.78, 0.76, 0.70), preto, Some(preto), Cartola, 0.58),
        t(Guarda, (0.13, 0.20, 0.17), (0.12, 0.16, 0.15), (0.62, 0.12, 0.10), castanho, None, Quepe, 0.56),
        t(Mulher, (0.36, 0.25, 0.20), (0.30, 0.24, 0.20), (0.70, 0.18, 0.15), castanho, None, Lenco, 0.0),
        t(Mulher, (0.24, 0.30, 0.40), (0.22, 0.26, 0.36), (0.78, 0.62, 0.26), palha, None, Lenco, 0.0),
        t(Mulher, (0.52, 0.46, 0.36), (0.26, 0.30, 0.22), (0.82, 0.80, 0.72), preto, None, Lenco, 0.0),
        t(Senhora, (0.44, 0.38, 0.48), (0.40, 0.34, 0.44), (0.78, 0.74, 0.66), castanho, None, Touca, 0.0),
        t(Senhora, (0.16, 0.26, 0.22), (0.14, 0.22, 0.19), (0.30, 0.20, 0.14), preto, None, Touca, 0.0),
        t(Velho, (0.36, 0.34, 0.31), (0.26, 0.25, 0.24), (0.30, 0.27, 0.24), branco, Some(branco), Nenhum, 0.50),
        t(Velho, (0.30, 0.25, 0.19), (0.22, 0.20, 0.18), (0.26, 0.22, 0.18), grisalho, Some(grisalho), Bone, 0.50),
        t(Menino, (0.76, 0.72, 0.62), (0.28, 0.25, 0.22), (0.40, 0.30, 0.20), palha, None, Nenhum, 0.80),
    ]
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, |mut commands: Commands, moldes: Res<Moldes>, mut malhas: ResMut<Assets<Mesh>>| {
        commands.insert_resource(Elenco::novo(&moldes, &mut malhas));
    });
}

impl Elenco {
    fn novo(moldes: &Moldes, malhas: &mut Assets<Mesh>) -> Self {
        let figurinos = trajes()
            .into_iter()
            .enumerate()
            .map(|(indice, traje)| {
                let feicao = Feicao::de(&traje, indice);
                let pele = feicao.pele;
                let mut corpo = Construtor::default();
                torso(&mut corpo, moldes, &traje, &feicao, postura(traje.tipo), 16);
                let mut cabeca_fina = Construtor::default();
                cabeca(&mut cabeca_fina, moldes, &traje, &feicao, Transform::IDENTITY, true);
                let mut vulto = Construtor::default();
                tronco(&mut vulto, moldes, &traje, &feicao, postura(traje.tipo), 6);
                for lado in [-1.0, 1.0] {
                    vulto.torno(Transform::from_xyz(OMBRO.x * lado, OMBRO.y, 0.0), &BRACO_INTEIRO, 4, |i, _| if i == 2 { pele } else { tom(traje.casaco, 0.8) });
                    if !traje.tipo.mulher() {
                        vulto.torno(Transform::from_xyz(QUADRIL.x * lado, QUADRIL.y, 0.0), &PERNA_INTEIRA, 4, |i, _| cor_da_perna(&traje, i, pele));
                    }
                }
                let mut braco = Construtor::default();
                braco.torno(Transform::IDENTITY, &BRACO, 10, |i, volta| tom(traje.casaco, (0.98 - 0.03 * i as f32) * prega(volta, 5.0)));
                let mut antebraco = Construtor::default();
                antebraco.torno(Transform::IDENTITY, &ANTEBRACO, 10, |i, volta| tom(traje.casaco, (0.82 - 0.04 * i as f32) * prega(volta, 5.0)));
                antebraco.torno(Transform::IDENTITY, &MAO, 8, |i, _| tom(pele, 1.0 - 0.04 * i as f32));
                let polegar = [secao(0.0, 0.010, 0.012, 0.0), secao(-0.05, 0.008, 0.009, 0.0), secao(-0.066, 0.003, 0.003, 0.0)];
                antebraco.torno(Transform::from_xyz(0.0, -0.285, -0.03).with_rotation(Quat::from_rotation_x(0.5)), &polegar, 5, |_, _| tom(pele, 0.95));
                let perna = (!traje.tipo.mulher()).then(|| {
                    let mut coxa = Construtor::default();
                    coxa.torno(Transform::IDENTITY, &COXA, 10, |i, volta| tom(traje.calca, (1.0 - 0.05 * i as f32) * prega(volta, 4.0)));
                    let mut canela = Construtor::default();
                    canela.torno(Transform::IDENTITY, &CANELA, 10, |i, _| cor_da_perna(&traje, if i >= 1 { 2 } else { 1 }, pele));
                    let descalco = traje.tipo == Tipo::Menino;
                    let sola = if descalco { tom(pele, 0.85) } else { cor(COURO.0, COURO.1, COURO.2) };
                    let pe = if descalco { Vec3::new(0.085, 0.07, 0.23) } else { Vec3::new(0.10, 0.088, 0.28) };
                    canela.molde(&moldes.tufo, Transform::from_xyz(0.0, -0.425, -0.062).with_scale(pe), |p| tom(sola, 0.8 + 0.5 * (p.y + 0.5)));
                    if !descalco {
                        canela.molde(&moldes.cubo, Transform::from_xyz(0.0, -0.47, -0.06).with_scale(Vec3::new(0.094, 0.028, 0.26)), |_| tom(sola, 0.6));
                    }
                    (malhas.add(coxa.malha()), malhas.add(canela.malha()))
                });
                Figurino {
                    tipo: traje.tipo,
                    corpo: malhas.add(corpo.malha()),
                    cabeca: malhas.add(cabeca_fina.malha()),
                    braco: malhas.add(braco.malha()),
                    antebraco: malhas.add(antebraco.malha()),
                    perna,
                    vulto: malhas.add(vulto.malha()),
                    escala: if traje.tipo == Tipo::Menino { 0.68 } else { 1.0 },
                }
            })
            .collect();

        let roda = malhas.add(roda_de_raios(moldes).malha());
        let pelagens = [(0.30, 0.17, 0.10), (0.11, 0.10, 0.10), (0.56, 0.54, 0.50), (0.44, 0.24, 0.12)];
        let cavalos = pelagens
            .iter()
            .enumerate()
            .map(|(i, &(r, g, b))| {
                let pelo = cor(r, g, b);
                let mut corpo = Construtor::default();
                cavalo(&mut corpo, moldes, pelo, 10);
                coche(&mut corpo, moldes, i, false, false);
                let mut vulto = Construtor::default();
                cavalo(&mut vulto, moldes, pelo, 5);
                coche(&mut vulto, moldes, i, false, true);
                cocheiro(&mut vulto, moldes);
                let mut carro = Construtor::default();
                coche(&mut carro, moldes, i, true, false);
                let mut vulto_carro = Construtor::default();
                coche(&mut vulto_carro, moldes, i, true, true);
                cocheiro(&mut vulto_carro, moldes);
                for (x, z) in PATAS {
                    vulto.torno(Transform::from_xyz(x, 1.0, z), &PATA, 4, |j, _| if j == 3 { tom(pelo, 0.3) } else { tom(pelo, 0.8) });
                }
                let mut pata = Construtor::default();
                pata.torno(Transform::IDENTITY, &PATA, 6, |j, _| if j == 3 { tom(pelo, 0.3) } else { tom(pelo, 0.85) });
                Animal {
                    corpo: malhas.add(corpo.malha()),
                    pata: malhas.add(pata.malha()),
                    vulto: malhas.add(vulto.malha()),
                    carro: malhas.add(carro.malha()),
                    vulto_carro: malhas.add(vulto_carro.malha()),
                    roda: roda.clone(),
                }
            })
            .collect();

        let cao = [(0.50, 0.38, 0.24), (0.16, 0.14, 0.13), (0.70, 0.66, 0.58)].map(|(r, g, b)| malhas.add(cao(moldes, cor(r, g, b)))).to_vec();
        let pombo = [0.0, 0.9, -0.5].map(|asa| malhas.add(pombo(moldes, asa)));
        let mut boleeiro = Construtor::default();
        cocheiro(&mut boleeiro, moldes);
        Self { figurinos, cavalos, cocheiro: malhas.add(boleeiro.malha()), cao, pombo, lebre: malhas.add(lebre(moldes)) }
    }
}

const BRACO: [Secao; 6] = [
    secao(0.062, 0.018, 0.022, 0.0),
    secao(0.048, 0.040, 0.046, 0.0),
    secao(0.012, 0.055, 0.062, 0.0),
    secao(-0.05, 0.058, 0.064, 0.0),
    secao(-0.17, 0.051, 0.055, 0.0),
    secao(-0.30, 0.044, 0.047, 0.0),
];
const ANTEBRACO: [Secao; 4] = [secao(0.025, 0.046, 0.049, 0.0), secao(-0.08, 0.045, 0.048, 0.0), secao(-0.23, 0.035, 0.038, 0.0), secao(-0.255, 0.039, 0.042, 0.0)];
/// A mão pende de lado: fina em x, larga em z.
const MAO: [Secao; 5] =
    [secao(-0.25, 0.019, 0.026, 0.0), secao(-0.295, 0.015, 0.041, -0.004), secao(-0.345, 0.013, 0.039, -0.007), secao(-0.395, 0.010, 0.028, -0.012), secao(-0.42, 0.005, 0.012, -0.015)];
const COXA: [Secao; 4] = [secao(0.02, 0.088, 0.096, 0.0), secao(-0.10, 0.088, 0.097, 0.0), secao(-0.30, 0.072, 0.078, 0.0), secao(-0.46, 0.060, 0.064, 0.0)];
const CANELA: [Secao; 5] =
    [secao(0.03, 0.059, 0.063, 0.0), secao(-0.12, 0.057, 0.066, 0.008), secao(-0.30, 0.045, 0.049, 0.004), secao(-0.41, 0.041, 0.045, 0.0), secao(-0.45, 0.046, 0.052, -0.004)];
/// Membros de uma peça só, para o vulto distante e para quem está sentado.
const BRACO_INTEIRO: [Secao; 3] = [secao(0.05, 0.045, 0.050, 0.0), secao(-0.30, 0.046, 0.049, 0.0), secao(-0.66, 0.032, 0.036, -0.01)];
const PERNA_INTEIRA: [Secao; 3] = [secao(0.0, 0.088, 0.096, 0.0), secao(-0.45, 0.060, 0.064, 0.0), secao(-0.92, 0.05, 0.06, -0.01)];

fn cor_da_perna(traje: &Traje, secao: usize, pele: Cor) -> Cor {
    match (traje.tipo, secao) {
        (Tipo::Menino, 2..) => pele,
        (Tipo::Estudante | Tipo::Menino, _) => traje.calca,
        (_, 2..) => cor(COURO.0, COURO.1, COURO.2),
        _ => traje.calca,
    }
}

/// Pregas do pano: uma ondulação leve de claro e escuro em volta do corpo.
fn prega(volta: f32, quantas: f32) -> f32 {
    1.0 + 0.06 * (volta * std::f32::consts::TAU * quantas).sin()
}

/// O velho anda curvado: tronco e cabeça giram em torno do quadril.
fn postura(tipo: Tipo) -> Transform {
    let curva = if tipo == Tipo::Velho { -0.24 } else { 0.0 };
    Transform::from_xyz(0.0, QUADRIL.y, 0.0) * Transform::from_rotation(Quat::from_rotation_x(curva)) * Transform::from_xyz(0.0, -QUADRIL.y, 0.0)
}

/// O que muda de um rosto para o outro.
#[derive(Clone, Copy)]
struct Feicao {
    largura: f32,
    nariz: f32,
    queixo: f32,
    pele: Cor,
    iris: Cor,
}

impl Feicao {
    fn de(traje: &Traje, indice: usize) -> Self {
        let acaso = |k: f32| ((indice as f32 * 12.9898 + k * 78.233).sin() * 43_758.547).rem_euclid(1.0);
        let (r, g, b) = match traje.tipo {
            Tipo::Operario => (0.74, 0.55, 0.42),
            Tipo::Senhora => (0.86, 0.72, 0.64),
            Tipo::Velho => (0.78, 0.63, 0.55),
            Tipo::Menino | Tipo::Mulher => (0.83, 0.65, 0.54),
            _ => (0.80, 0.62, 0.51),
        };
        let claro = 0.94 + 0.10 * acaso(1.0);
        let iris = [cor(0.20, 0.13, 0.08), cor(0.24, 0.32, 0.40), cor(0.28, 0.30, 0.26)][(acaso(2.0) * 3.0) as usize % 3];
        Self {
            largura: if traje.tipo.mulher() { 0.95 } else { 0.97 + 0.08 * acaso(3.0) },
            nariz: 0.85 + 0.4 * acaso(4.0),
            queixo: if traje.tipo.mulher() || traje.tipo == Tipo::Menino { 0.5 } else { 0.8 + 0.5 * acaso(5.0) },
            pele: cor(r * claro, g * claro, b * claro),
            iris,
        }
    }
}

/// Centro do crânio em relação ao pescoço.
const CRANIO: Vec3 = Vec3::new(0.0, 0.133, -0.004);

/// Direção a partir do centro do crânio: `u` dá a volta (0,75 é o rosto, virado para -z)
/// e `v` sobe do queixo ao cocuruto.
fn rumo(u: f32, v: f32) -> Vec3 {
    let (sen_lat, cos_lat) = ((v - 0.5) * std::f32::consts::PI).sin_cos();
    let (sen, cos) = (u * std::f32::consts::TAU).sin_cos();
    Vec3::new(cos_lat * cos, sen_lat, cos_lat * sen)
}

/// A cabeça esculpida: um ovo com mandíbula, e por cima os relevos do rosto. Devolve o ponto
/// da superfície na direção `d` e quanto pesam ali o nariz, os olhos, a boca e as maçãs,
/// que a pintura da pele aproveita.
fn cranio(d: Vec3, f: &Feicao) -> (Vec3, [f32; 4]) {
    let baixo = (-d.y).max(0.0);
    let mut p = d * Vec3::new(0.076 * f.largura, 0.118, if d.z < 0.0 { 0.090 } else { 0.098 });
    p.x *= 1.0 - 0.30 * baixo.powf(1.5);
    if d.z > 0.0 {
        // A nuca entra em direção ao pescoço.
        p.z *= 1.0 - 0.35 * baixo;
    }
    let frente = amaciar((-d.z - 0.15) / 0.5);
    let g = |cx: f32, cy: f32, sx: f32, sy: f32| (-((p.x - cx) / sx).powi(2) - ((p.y - cy) / sy).powi(2)).exp() * frente;
    let par = |cx: f32, cy: f32, sx: f32, sy: f32| g(cx, cy, sx, sy) + g(-cx, cy, sx, sy);
    let nariz = g(0.0, -0.014, 0.011, 0.024) + 0.35 * g(0.0, 0.022, 0.009, 0.03) + 0.4 * g(0.0, -0.030, 0.015, 0.009);
    let olho = par(0.031, 0.018, 0.016, 0.010);
    let boca = g(0.0, -0.055, 0.020, 0.0048);
    let maca = par(0.044, -0.016, 0.02, 0.022);
    let sobrancelha = par(0.030, 0.037, 0.028, 0.008);
    let queixo = g(0.0, -0.095, 0.022, 0.016);
    p.z -= 0.023 * f.nariz * nariz + 0.006 * sobrancelha - 0.008 * olho + 0.005 * maca + 0.006 * boca + 0.010 * f.queixo * queixo;
    let orelha = (-((p.z - 0.010) / 0.016).powi(2) - ((p.y - 0.006) / 0.027).powi(2)).exp() * amaciar((d.x.abs() - 0.75) / 0.2);
    p.x += d.x.signum() * 0.015 * orelha;
    (p, [nariz, olho, boca, maca + orelha])
}

/// Normal da superfície do crânio, por diferenças entre pontos vizinhos.
fn normal_do_cranio(u: f32, v: f32, f: &Feicao) -> Vec3 {
    let e = 0.004;
    let du = cranio(rumo(u + e, v), f).0 - cranio(rumo(u - e, v), f).0;
    let dv = cranio(rumo(u, (v + e).min(1.0)), f).0 - cranio(rumo(u, (v - e).max(0.0)), f).0;
    let d = rumo(u, v);
    let n = du.cross(dv).normalize_or(d);
    if n.dot(d) < 0.0 { -n } else { n }
}

/// Casca por cima do crânio (cabelo, barba, lenço): a mesma superfície, um pouco maior,
/// só onde a máscara deixa. `cai` puxa para baixo o que fica sob o queixo.
fn casca(c: &mut Construtor, t: Transform, f: &Feicao, folga: f32, cai: f32, mascara: impl Fn(Vec3, [f32; 4]) -> bool, tinta: impl Fn(Vec3) -> Cor) {
    c.grade(26, 16, |u, v| {
        let d = rumo(u, v);
        let (p, tracos) = cranio(d, f);
        if !mascara(d, tracos) {
            return None;
        }
        let desce = cai * (-d.y).max(0.0).powi(2) * amaciar((-d.z + 0.2) / 0.8);
        let local = CRANIO + p * folga + Vec3::new(0.0, -desce, -desce * 0.25);
        Some((t.transform_point(local), t.rotation * normal_do_cranio(u, v, f), tinta(d)))
    });
}

/// Cabeça, rosto, cabelo, barba e chapéu, com a origem no pescoço. O rosto olha para -z.
fn cabeca(c: &mut Construtor, moldes: &Moldes, traje: &Traje, f: &Feicao, t: Transform, fino: bool) {
    let Traje { tipo, casaco, detalhe, cabelo, .. } = *traje;
    let t = if tipo == Tipo::Menino { t * Transform::from_scale(Vec3::splat(1.16)) } else { t };
    let pele = f.pele;
    let lenco = traje.chapeu == Chapeu::Lenco;
    let calvo = tipo == Tipo::Velho && traje.chapeu == Chapeu::Nenhum;
    // Onde nasce o cabelo: alto na testa, descendo até a nuca.
    let tem_cabelo = move |d: Vec3| {
        let linha = 0.50 - 0.80 * amaciar((d.z + 0.60) / 0.85);
        if calvo { d.z > -0.15 && d.y > -0.30 && d.y < 0.42 } else { d.y > linha }
    };
    let rosto = move |d: Vec3| d.z < -0.42 && d.y > -0.80 && d.y < 0.46;
    let labio = cor(0.60, 0.37, 0.34);
    let (nu, nv) = if fino { (30, 20) } else { (9, 6) };
    c.grade(nu, nv, |u, v| {
        let d = rumo(u, v);
        let (p, [nariz, olho, boca, maca]) = cranio(d, f);
        let mut tinta = pele;
        if !fino {
            // De longe não há cascas: o cabelo e o lenço são pintados direto no crânio.
            if lenco && !rosto(d) {
                tinta = detalhe;
            } else if tem_cabelo(d) || traje.barba.is_some_and(|_| d.y < -0.25 && d.z < 0.2) {
                tinta = traje.barba.filter(|_| d.y < 0.0).unwrap_or(cabelo);
            }
        } else {
            // Sangue sob a pele nas maçãs, no nariz e nas orelhas; sombra na órbita e sob o queixo.
            let rubor = (0.35 * maca + 0.30 * nariz).min(0.6);
            tinta = [tinta[0] * (1.0 + 0.05 * rubor), tinta[1] * (1.0 - 0.22 * rubor), tinta[2] * (1.0 - 0.24 * rubor), 1.0];
            tinta = tom(tinta, (1.0 - 0.30 * olho.min(1.0)) * (1.0 - 0.25 * amaciar((-d.y - 0.70) / 0.25)));
            let b = 0.45 * amaciar((boca - 0.5) / 0.4);
            tinta = [0, 1, 2, 3].map(|k| tinta[k] + (labio[k] - tinta[k]) * b);
        }
        Some((t.transform_point(CRANIO + p), t.rotation * normal_do_cranio(u, v, f), tinta))
    });
    let em = |x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32| t * Transform::from_xyz(x, y, z).with_scale(Vec3::new(sx, sy, sz));
    let escuro = cor(0.05, 0.04, 0.04);

    if fino {
        // Olhos: globo, íris e a pálpebra de cima, que tira o ar de boneco assustado.
        let orbita = CRANIO + cranio(Vec3::new(0.41, 0.153, -0.90).normalize(), f).0;
        for lado in [-1.0, 1.0] {
            let (x, y, z) = (orbita.x * lado, orbita.y, orbita.z + 0.0085);
            c.molde(&moldes.olho, em(x, y, z + 0.001, 0.021, 0.019, 0.021), |_| cor(0.80, 0.78, 0.74));
            c.molde(&moldes.olho, em(x, y - 0.0005, z - 0.0065, 0.0105, 0.0105, 0.009), |q| if q.z < -0.30 { escuro } else { f.iris });
            c.molde(&moldes.olho, em(x, y + 0.0058, z + 0.002, 0.0255, 0.0165, 0.0245), |_| tom(pele, 0.84));
            c.molde(&moldes.olho, em(x, y - 0.0075, z + 0.003, 0.0245, 0.011, 0.0225), |_| tom(pele, 0.9));
            let arco = Quat::from_rotation_z(-0.14 * lado);
            c.molde(&moldes.cubo, t * Transform::from_xyz(x, y + 0.019, z - 0.012).with_rotation(arco).with_scale(Vec3::new(0.030, 0.0048, 0.008)), |_| tom(cabelo, 0.6));
        }

        // A boca é um risco entre os lábios: pintada só na pele, virava um "o" de espanto.
        let boca = CRANIO + cranio(Vec3::new(0.0, -0.466, -0.885).normalize(), f).0;
        c.molde(&moldes.cubo, em(0.0, boca.y - 0.002, boca.z - 0.0012, 0.034, 0.0034, 0.006), |_| cor(0.30, 0.15, 0.14));

        if lenco {
            // Lenço amarrado sob o queixo, com a ponta caída na nuca.
            casca(c, t, f, 1.08, 0.0, |d, _| !rosto(d), |d| tom(detalhe, 0.80 + 0.2 * d.y));
            c.torno(t, &[secao(-0.03, 0.095, 0.085, 0.0), secao(0.03, 0.070, 0.072, 0.0)], 12, |_, _| tom(detalhe, 0.75));
            c.molde(&moldes.cone, t * Transform::from_xyz(0.0, 0.10, 0.085).with_rotation(Quat::from_rotation_x(2.7)).with_scale(Vec3::new(0.19, 0.22, 0.07)), |_| tom(detalhe, 0.85));
            c.molde(&moldes.copa, em(0.0, 0.0, -0.075, 0.05, 0.04, 0.035), |_| tom(detalhe, 0.8));
        } else {
            let folga = if tipo == Tipo::Menino { 1.08 } else { 1.05 };
            casca(c, t, f, folga, 0.0, |d, _| tem_cabelo(d), |d| tom(cabelo, 0.75 + 0.35 * d.y.max(0.0) + 0.08 * (d.x * 37.0).sin()));
            if tipo.mulher() {
                // Coque na nuca.
                c.molde(&moldes.tufo, em(0.0, 0.16, 0.085, 0.10, 0.09, 0.09), |q| tom(cabelo, 0.8 + 0.3 * (q.y + 0.5)));
            }
        }
        match traje.barba {
            Some(barba) => {
                // Barba cheia de mujique ou barba curta de estudante; o bigode faz parte da casca.
                let (folga, cai) = match tipo {
                    Tipo::Estudante => (1.045, 0.0),
                    Tipo::Operario => (1.09, 0.05),
                    _ => (1.12, 0.13),
                };
                let bigode = |d: Vec3, boca: f32| d.z < -0.6 && d.y > -0.50 && d.y < -0.26 && boca < 0.5;
                casca(c, t, f, folga, cai, |d, tr| (d.y < -0.34 && d.z < 0.25 && tr[2] < 0.35) || (d.y < -0.05 && d.z > -0.45 && d.z < 0.25 && d.y > -0.4) || bigode(d, tr[2]), |d| {
                    tom(barba, 0.85 + 0.25 * d.y.abs() + 0.07 * (d.x * 41.0).sin())
                });
            }
            None if tipo == Tipo::Guarda => {
                casca(c, t, f, 1.05, 0.0, |d, tr| d.z < -0.6 && d.y > -0.47 && d.y < -0.27 && tr[2] < 0.5, |_| tom(cabelo, 0.8));
            }
            None => {}
        }
    }

    let feltro = tom(casaco, 0.55);
    let toco = |c: &mut Construtor, y: f32, raio: f32, altura: f32, tinta: Cor| {
        let lados = if fino { 14 } else { 6 };
        c.torno(t, &[secao(y, raio, raio * 1.2, 0.0), secao(y + altura, raio, raio * 1.2, 0.0)], lados, |_, _| tinta);
    };
    match traje.chapeu {
        Chapeu::Nenhum | Chapeu::Lenco => {}
        Chapeu::Bone | Chapeu::Quepe if !fino => toco(c, 0.20, 0.088, 0.07, feltro),
        Chapeu::Cartola if !fino => toco(c, 0.21, 0.08, 0.18, escuro),
        Chapeu::Touca if !fino => toco(c, 0.19, 0.10, 0.07, tom(casaco, 0.8)),
        Chapeu::Bone | Chapeu::Quepe => {
            let faixa = if traje.chapeu == Chapeu::Quepe { detalhe } else { feltro };
            toco(c, 0.195, 0.084, 0.036, faixa);
            toco(c, 0.231, 0.096, 0.034, feltro);
            c.molde(&moldes.cubo, em(0.0, 0.196, -0.135, 0.14, 0.010, 0.075), |_| escuro);
        }
        Chapeu::Cartola => {
            toco(c, 0.205, 0.128, 0.012, escuro);
            toco(c, 0.217, 0.078, 0.17, cor(0.09, 0.08, 0.08));
            toco(c, 0.217, 0.080, 0.03, tom(detalhe, 0.35));
        }
        Chapeu::Touca => {
            // Touca de senhora: copa atrás, aba em volta do rosto e a fita.
            c.molde(&moldes.tufo, em(0.0, 0.15, 0.05, 0.19, 0.20, 0.20), |q| tom(casaco, 0.75 + 0.3 * (q.y + 0.5)));
            c.torno(t * Transform::from_xyz(0.0, 0.135, -0.02).with_rotation(Quat::from_rotation_x(-1.25)), &[secao(0.0, 0.105, 0.125, 0.0), secao(0.05, 0.125, 0.145, 0.0)], 14, |i, _| tom(casaco, 0.6 + 0.3 * i as f32));
            c.molde(&moldes.copa, em(0.0, 0.0, -0.07, 0.06, 0.035, 0.03), |_| detalhe);
        }
    }
}

/// Raio do tronco para a frente (em -z) na altura `y`, para pregar botões.
fn peito_em(perfil: &[Secao], y: f32) -> f32 {
    let i = perfil.windows(2).position(|par| y <= par[1].y).unwrap_or(perfil.len() - 2);
    let (a, b) = (perfil[i], perfil[i + 1]);
    let k = ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0);
    (a.rz - a.dz) + ((b.rz - b.dz) - (a.rz - a.dz)) * k
}

/// O tronco vestido, do quadril (ou da barra do casaco) ao pescoço, e a saia das mulheres.
fn torso(c: &mut Construtor, moldes: &Moldes, traje: &Traje, f: &Feicao, t: Transform, lados: usize) {
    let fino = lados >= 10;
    let frente = |volta: f32, largura: f32| (volta - 0.75).abs() < largura;
    let Traje { tipo, casaco, detalhe, .. } = *traje;
    let mulher = tipo.mulher();
    let pano = |volta: f32, quantas: f32| if fino { prega(volta, quantas) } else { 1.0 };

    if mulher {
        // Saia até o chão; a senhora usa crinolina, a mulher do povo um avental.
        let roda = if tipo == Tipo::Senhora { 1.5 } else { 1.0 };
        let saia = [
            secao(0.03, 0.33 * roda, 0.31 * roda, 0.0),
            secao(0.20, 0.32 * roda, 0.30 * roda, 0.0),
            secao(0.55, 0.26 * roda, 0.235 * roda, 0.0),
            secao(0.86, 0.185, 0.150, 0.0),
            secao(1.04, 0.150, 0.112, 0.0),
        ];
        c.torno(Transform::IDENTITY, &saia, lados, |i, volta| {
            if tipo == Tipo::Mulher && frente(volta, 0.13) {
                tom(cor(0.80, 0.77, 0.68), 0.75 + 0.06 * i as f32)
            } else {
                tom(traje.calca, (0.62 + 0.09 * i as f32) * pano(volta, 11.0))
            }
        });
    }
    let perfil: Vec<Secao> = if mulher {
        vec![
            secao(1.00, 0.150, 0.112, 0.0),
            secao(1.10, 0.128, 0.100, 0.0),
            secao(1.27, 0.152, 0.124, -0.018),
            secao(1.39, 0.158, 0.092, 0.0),
            secao(1.448, 0.098, 0.072, 0.0),
            secao(1.487, 0.050, 0.052, 0.0),
            secao(1.54, 0.044, 0.048, -0.004),
        ]
    } else {
        vec![
            secao(traje.barra, 0.198, 0.156, 0.0),
            secao(0.94, 0.172, 0.126, 0.0),
            secao(1.08, 0.150, 0.110, 0.0),
            secao(1.28, 0.172, 0.124, -0.012),
            secao(1.395, 0.180, 0.100, 0.0),
            secao(1.452, 0.108, 0.078, 0.0),
            secao(1.487, 0.054, 0.057, 0.0),
            secao(1.54, 0.048, 0.053, -0.004),
        ]
    };
    let salto = if mulher { 1 } else { 0 };
    c.torno(t, &perfil, lados, |i, volta| match (tipo, i + salto) {
        (_, 6..) => tom(f.pele, 0.92),
        // Peitilho da camisa, faixa na cintura, botões do uniforme.
        (Tipo::Estudante, 3..=5) if frente(volta, 0.045) => detalhe,
        (Tipo::Operario | Tipo::Menino | Tipo::Mercador, 2) => detalhe,
        (Tipo::Guarda, 1..=4) if frente(volta, 0.02) => cor(0.78, 0.62, 0.22),
        (Tipo::Senhora, 3..=4) => detalhe,
        (_, j) => tom(casaco, (0.70 + 0.055 * j as f32) * pano(volta, 7.0)),
    });

    if fino && !mulher {
        // Gola levantada em volta do pescoço e a carreira de botões do casaco.
        c.torno(t, &[secao(1.452, 0.084, 0.076, 0.004), secao(1.505, 0.066, 0.066, 0.004)], 12, |_, _| tom(casaco, 0.6));
        if matches!(tipo, Tipo::Estudante | Tipo::Mercador | Tipo::Velho | Tipo::Guarda) {
            let metal = if tipo == Tipo::Guarda { cor(0.80, 0.64, 0.24) } else { tom(casaco, 0.45) };
            for k in 0..5 {
                let y = 1.0 + 0.085 * k as f32;
                let botao = t * Transform::from_xyz(0.0, y, -peito_em(&perfil, y) - 0.002).with_scale(Vec3::splat(0.022));
                c.molde(&moldes.copa, botao, |_| metal);
            }
        }
    }
    if tipo == Tipo::Senhora {
        // Xale sobre os ombros.
        c.torno(t, &[secao(1.16, 0.215, 0.158, 0.01), secao(1.36, 0.205, 0.132, 0.01), secao(1.452, 0.10, 0.082, 0.005)], lados, |i, volta| {
            tom(detalhe, (0.8 + 0.1 * i as f32) * pano(volta, 9.0))
        });
    }
}

/// Tronco e cabeça numa peça só: o vulto distante e quem vai sentado na boleia.
fn tronco(c: &mut Construtor, moldes: &Moldes, traje: &Traje, f: &Feicao, t: Transform, lados: usize) {
    torso(c, moldes, traje, f, t, lados);
    cabeca(c, moldes, traje, f, t * Transform::from_translation(PESCOCO), false);
}

const PATAS: [(f32, f32); 4] = [(-0.16, -0.56), (0.16, -0.56), (-0.17, 0.60), (0.17, 0.60)];
const PATA: [Secao; 4] = [secao(0.05, 0.085, 0.11, 0.0), secao(-0.45, 0.052, 0.058, 0.0), secao(-0.90, 0.042, 0.046, 0.0), secao(-1.0, 0.058, 0.064, -0.01)];

/// Deita um torno: o eixo passa a apontar para trás (+z) e `rz` vira a altura.
fn deitado(x: f32, y: f32, z: f32, queda: f32) -> Transform {
    Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_x(FRAC_PI_2 + queda))
}

fn cavalo(c: &mut Construtor, moldes: &Moldes, pelo: Cor, lados: usize) {
    let crina = tom(pelo, 0.28);
    let lombo = [secao(-0.80, 0.15, 0.20, -0.06), secao(-0.60, 0.25, 0.31, 0.0), secao(0.0, 0.265, 0.30, 0.03), secao(0.56, 0.27, 0.31, 0.0), secao(0.82, 0.16, 0.20, -0.05)];
    c.torno(deitado(0.0, 1.16, 0.0, 0.0), &lombo, lados, |_, volta| tom(pelo, if (volta - 0.75).abs() < 0.25 { 1.1 } else { 0.75 }));
    let pescoco = [secao(0.0, 0.13, 0.22, 0.0), secao(0.38, 0.095, 0.16, 0.0), secao(0.68, 0.078, 0.115, 0.0)];
    c.torno(Transform::from_xyz(0.0, 1.22, -0.60).with_rotation(Quat::from_rotation_x(-0.85)), &pescoco, lados, |_, volta| {
        if (volta - 0.25).abs() < 0.09 { crina } else { tom(pelo, 0.95) }
    });
    let cabeca = [secao(0.0, 0.088, 0.125, 0.0), secao(0.26, 0.070, 0.10, 0.0), secao(0.50, 0.052, 0.066, 0.0)];
    c.torno(Transform::from_xyz(0.0, 1.72, -1.06).with_rotation(Quat::from_rotation_x(-2.05)), &cabeca, lados, |i, _| tom(pelo, 1.0 - 0.2 * i as f32));
    let rabo = [secao(0.0, 0.05, 0.05, 0.0), secao(-0.36, 0.065, 0.075, 0.07), secao(-0.80, 0.02, 0.03, 0.11)];
    c.torno(Transform::from_xyz(0.0, 1.30, 0.80), &rabo, 5, |_, _| crina);
    if lados >= 8 {
        for lado in [-1.0, 1.0] {
            c.molde(&moldes.cone, Transform::from_xyz(0.055 * lado, 1.80, -1.04).with_scale(Vec3::new(0.05, 0.11, 0.04)), |_| pelo);
        }
    }
}

/// Onde o cocheiro senta, no referencial do coche: o tampo da boleia.
pub const BOLEIA: Vec3 = Vec3::new(0.0, 1.06, 2.06);

/// Raio da roda do coche e onde fica o centro de cada uma (x troca de sinal com o lado).
pub const RAIO_DA_RODA: f32 = 0.58;
pub const EIXO: Vec3 = Vec3::new(0.56, RAIO_DA_RODA, 2.75);

/// Roda de carro: aro de madeira com chapa de ferro por fora, doze raios e o cubo.
fn roda_de_raios(moldes: &Moldes) -> Construtor {
    let (madeira, ferro) = (cor(0.20, 0.13, 0.08), cor(0.07, 0.07, 0.08));
    let mut c = Construtor::default();
    const GOMOS: usize = 18;
    let aro = RAIO_DA_RODA - 0.035;
    for k in 0..GOMOS {
        let giro = Quat::from_rotation_x(std::f32::consts::TAU * k as f32 / GOMOS as f32);
        let corda = 2.0 * RAIO_DA_RODA * (std::f32::consts::PI / GOMOS as f32).tan() * 1.02;
        let gomo = Transform::from_translation(giro * (Vec3::Y * aro)).with_rotation(giro).with_scale(Vec3::new(0.055, 0.07, corda));
        // A chapa de ferro é a face de fora do aro.
        c.molde(&moldes.cubo, gomo, |p| if p.y > 0.2 { ferro } else { madeira });
    }
    for k in 0..12 {
        let giro = Quat::from_rotation_x(std::f32::consts::TAU * (k as f32 + 0.5) / 12.0);
        let raio = Transform::from_translation(giro * (Vec3::Y * 0.29)).with_rotation(giro).with_scale(Vec3::new(0.032, 0.46, 0.036));
        c.molde(&moldes.cubo, raio, |p| tom(madeira, 0.85 + 0.3 * p.x));
    }
    let cubo = Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2)).with_scale(Vec3::new(0.17, 0.16, 0.17));
    c.molde(&moldes.cilindro, cubo, |p| if p.y.abs() > 0.3 { ferro } else { madeira });
    c
}

/// Drójki de praça: banco baixo, duas rodas e varais. `ate_a_duga` ergue os varais até os pés
/// do arco do arreio, que é onde eles chegam no cavalo de `assets/bichos`. `rodas` desenha as
/// rodas em disco, para ver de longe; de perto elas são peças à parte, que giram.
fn coche(c: &mut Construtor, moldes: &Moldes, variante: usize, ate_a_duga: bool, rodas: bool) {
    let (madeira, ferro) = (cor(0.16, 0.11, 0.08), cor(0.06, 0.06, 0.07));
    let estofo = [cor(0.36, 0.12, 0.12), cor(0.14, 0.22, 0.18), cor(0.20, 0.18, 0.30), cor(0.30, 0.22, 0.12)][variante % 4];
    let caixa = |c: &mut Construtor, x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, tinta: Cor| {
        c.molde(&moldes.cubo, Transform::from_xyz(x, y, z).with_scale(Vec3::new(sx, sy, sz)), |p| tom(tinta, 0.75 + 0.3 * p.y));
    };
    caixa(c, 0.0, 0.62, 2.55, 0.95, 0.14, 1.5, madeira);
    caixa(c, 0.0, 0.76, 2.90, 0.90, 0.22, 0.62, estofo);
    caixa(c, 0.0, 0.98, 3.24, 0.90, 0.40, 0.10, estofo);
    caixa(c, 0.0, 0.76, 2.02, 0.70, 0.30, 0.40, madeira);
    for lado in [-1.0, 1.0] {
        if rodas {
            let roda = Transform::from_xyz(EIXO.x * lado, 0.0, EIXO.z).with_rotation(Quat::from_rotation_z(FRAC_PI_2)).with_scale(Vec3::new(1.16, 0.07, 1.16));
            c.molde(&moldes.cilindro, Transform::from_xyz(0.0, RAIO_DA_RODA, 0.0) * roda, |p| if p.xz().length() > 0.40 { ferro } else { madeira });
        } else {
            // Para-lama: três tábuas em arco por cima da roda.
            for (k, angulo) in [-0.62_f32, 0.0, 0.62].into_iter().enumerate() {
                let giro = Quat::from_rotation_x(angulo);
                let tabua = Transform::from_translation(Vec3::new(EIXO.x * lado, EIXO.y, EIXO.z) + giro * (Vec3::Y * (RAIO_DA_RODA + 0.09)))
                    .with_rotation(giro)
                    .with_scale(Vec3::new(0.16, 0.025, if k == 1 { 0.44 } else { 0.40 }));
                c.molde(&moldes.cubo, tabua, |_| tom(madeira, 0.8));
            }
        }
        if ate_a_duga {
            let (ponta, pe) = (Vec3::new(0.325 * lado, 1.164, -0.651), Vec3::new(0.34 * lado, 0.74, 2.15));
            let varal = Transform::from_translation(ponta.midpoint(pe)).looking_to(pe - ponta, Vec3::Y).with_scale(Vec3::new(0.05, 0.05, ponta.distance(pe)));
            c.molde(&moldes.cubo, varal, |p| tom(madeira, 0.75 + 0.3 * p.y));
        } else {
            caixa(c, 0.34 * lado, 0.92, 0.55, 0.05, 0.05, 3.2, madeira);
        }
    }
    // O eixo de ferro, de roda a roda, e as duas molas de lâmina que seguram a caixa.
    caixa(c, 0.0, EIXO.y, EIXO.z, 1.10, 0.05, 0.05, ferro);
    for lado in [-1.0, 1.0] {
        caixa(c, 0.34 * lado, EIXO.y + 0.045, EIXO.z, 0.05, 0.035, 0.90, ferro);
    }
    // Estribo onde o cocheiro apoia os pés.
    caixa(c, 0.0, 0.60, 1.60, 0.62, 0.045, 0.36, madeira);
    caixa(c, 0.0, 0.62, 1.80, 0.62, 0.30, 0.04, madeira);
}

/// O cocheiro de cafetã azul, sentado na boleia.
fn cocheiro(c: &mut Construtor, moldes: &Moldes) {
    let traje = Traje {
        tipo: Tipo::Mercador,
        casaco: cor(0.12, 0.17, 0.30),
        calca: cor(0.1, 0.1, 0.1),
        detalhe: cor(0.60, 0.16, 0.12),
        cabelo: cor(0.2, 0.14, 0.1),
        barba: Some(cor(0.2, 0.14, 0.1)),
        chapeu: Chapeu::Cartola,
        barra: 0.86,
    };
    let assento = Transform::from_xyz(0.0, 0.20, 2.12);
    tronco(c, moldes, &traje, &Feicao::de(&traje, 3), assento, 8);
    for lado in [-1.0, 1.0] {
        let ombro = assento * Transform::from_xyz(OMBRO.x * lado, OMBRO.y, 0.0).with_rotation(Quat::from_rotation_x(1.0));
        c.torno(ombro, &BRACO_INTEIRO, 5, |_, _| tom(traje.casaco, 0.9));
    }
}

fn cao(moldes: &Moldes, pelo: Cor) -> Mesh {
    let mut c = Construtor::default();
    let lombo = [secao(-0.34, 0.07, 0.085, 0.0), secao(-0.22, 0.10, 0.13, 0.0), secao(0.10, 0.095, 0.115, 0.01), secao(0.32, 0.075, 0.09, 0.0)];
    c.torno(deitado(0.0, 0.46, 0.0, 0.0), &lombo, 7, |_, volta| tom(pelo, if (volta - 0.75).abs() < 0.25 { 1.1 } else { 0.8 }));
    let cabeca = [secao(0.0, 0.075, 0.085, 0.0), secao(0.14, 0.068, 0.075, 0.0), secao(0.30, 0.035, 0.038, 0.012)];
    c.torno(deitado(0.0, 0.60, -0.30, 3.3), &cabeca, 6, |i, _| tom(pelo, if i == 2 { 0.4 } else { 1.0 }));
    for lado in [-1.0, 1.0] {
        c.molde(&moldes.cone, Transform::from_xyz(0.05 * lado, 0.66, -0.32).with_scale(Vec3::new(0.05, 0.08, 0.03)), |_| tom(pelo, 0.6));
        for z in [-0.24, 0.24] {
            c.molde(&moldes.cubo, Transform::from_xyz(0.07 * lado, 0.0, z).with_scale(Vec3::new(0.05, 0.40, 0.055)), |p| tom(pelo, 0.6 + 0.3 * p.y));
        }
    }
    c.torno(Transform::from_xyz(0.0, 0.52, 0.32).with_rotation(Quat::from_rotation_x(0.7)), &[secao(0.0, 0.03, 0.03, 0.0), secao(0.26, 0.012, 0.012, 0.0)], 4, |_, _| pelo);
    c.malha()
}

/// `asa` é a inclinação das asas abertas; zero dá o pombo pousado.
fn pombo(moldes: &Moldes, asa: f32) -> Mesh {
    let mut c = Construtor::default();
    let (cinza, escuro) = (cor(0.50, 0.52, 0.56), cor(0.26, 0.27, 0.32));
    c.molde(&moldes.copa, Transform::from_xyz(0.0, 0.10, 0.0).with_scale(Vec3::new(0.11, 0.10, 0.22)), |p| tom(cinza, 0.8 + 0.4 * (p.y + 0.5)));
    c.molde(&moldes.copa, Transform::from_xyz(0.0, 0.17, -0.10).with_scale(Vec3::splat(0.065)), |_| cor(0.30, 0.38, 0.36));
    c.molde(&moldes.cone, Transform::from_xyz(0.0, 0.165, -0.13).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(Vec3::new(0.02, 0.04, 0.02)), |_| escuro);
    c.molde(&moldes.cubo, Transform::from_xyz(0.0, 0.08, 0.12).with_scale(Vec3::new(0.07, 0.012, 0.12)), |_| escuro);
    if asa != 0.0 {
        for lado in [-1.0, 1.0] {
            let giro = Quat::from_rotation_z(asa * lado);
            c.molde(&moldes.cubo, Transform::from_xyz(0.0, 0.13, 0.0).with_rotation(giro) * Transform::from_xyz(0.16 * lado, 0.0, 0.0).with_scale(Vec3::new(0.30, 0.012, 0.15)), |_| tom(cinza, 0.85));
        }
    }
    c.malha()
}

fn lebre(moldes: &Moldes) -> Mesh {
    let mut c = Construtor::default();
    let pelo = cor(0.46, 0.38, 0.28);
    let lombo = [secao(-0.20, 0.05, 0.06, 0.0), secao(-0.08, 0.075, 0.09, 0.0), secao(0.12, 0.095, 0.12, -0.02), secao(0.24, 0.06, 0.07, 0.0)];
    c.torno(deitado(0.0, 0.17, 0.0, 0.0), &lombo, 6, |_, volta| tom(pelo, if (volta - 0.75).abs() < 0.25 { 1.1 } else { 0.75 }));
    c.molde(&moldes.copa, Transform::from_xyz(0.0, 0.26, -0.22).with_scale(Vec3::new(0.10, 0.10, 0.13)), |_| pelo);
    c.molde(&moldes.copa, Transform::from_xyz(0.0, 0.17, 0.26).with_scale(Vec3::splat(0.07)), |_| cor(0.85, 0.83, 0.78));
    for lado in [-1.0, 1.0] {
        c.torno(Transform::from_xyz(0.03 * lado, 0.30, -0.20).with_rotation(Quat::from_rotation_x(0.35)), &[secao(0.0, 0.018, 0.012, 0.0), secao(0.10, 0.024, 0.012, 0.0), secao(0.20, 0.006, 0.006, 0.0)], 4, |_, _| tom(pelo, 0.85));
        c.molde(&moldes.cubo, Transform::from_xyz(0.07 * lado, 0.0, 0.14).with_scale(Vec3::new(0.05, 0.10, 0.16)), |_| tom(pelo, 0.7));
    }
    c.malha()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn gente_tem_tamanho_de_gente_e_o_vulto_e_leve() {
        let moldes = Moldes::novos();
        for (indice, traje) in trajes().into_iter().enumerate() {
            let feicao = Feicao::de(&traje, indice);
            let mut corpo = Construtor::default();
            torso(&mut corpo, &moldes, &traje, &feicao, postura(traje.tipo), 16);
            let mut cabeca_fina = Construtor::default();
            cabeca(&mut cabeca_fina, &moldes, &traje, &feicao, Transform::from_translation(PESCOCO), true);
            let mut longe = Construtor::default();
            tronco(&mut longe, &moldes, &traje, &feicao, postura(traje.tipo), 6);
            let perto = corpo.triangulos() + cabeca_fina.triangulos();
            assert!(perto < 5200, "{:?}: {perto} triângulos de perto", traje.tipo);
            assert!(longe.triangulos() * 5 < perto, "{:?}: o vulto precisa ser bem mais leve", traje.tipo);
            let malha = cabeca_fina.malha();
            let pontos = malha.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|v| v.as_float3()).unwrap();
            let topo = pontos.iter().map(|p| p[1]).fold(0.0, f32::max);
            assert!((1.70..2.0).contains(&topo), "{:?} com {topo} m", traje.tipo);
            assert!(pontos.iter().all(|p| p[0].abs() < 0.25 && p[1] > 1.2));
        }
    }

    #[test]
    fn o_rosto_tem_nariz_e_orbitas() {
        let f = Feicao::de(&trajes()[0], 0);
        let ponta = cranio(Vec3::new(0.0, -0.12, -1.0).normalize(), &f).0;
        let orbita = cranio(Vec3::new(0.41, 0.153, -0.90).normalize(), &f).0;
        let testa = cranio(Vec3::new(0.0, 0.5, -0.87).normalize(), &f).0;
        assert!(ponta.z < testa.z - 0.02, "o nariz avança além da testa");
        assert!(orbita.z > ponta.z + 0.02, "a órbita fica atrás do nariz");
    }
}
