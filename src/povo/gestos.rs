//! Biblioteca de gestos. Um gesto é uma sequência curta de alvos para os punhos, o tronco e a
//! cabeça. Os alvos são relativos ao corpo (ombro, rosto, quadril, peito, a outra mão) e
//! medidos em braços: o mesmo gesto serve ao menino e ao mercador.
//!
//! Quem fala deixa de repetir um gesto só; quem espera troca o peso, cruza os braços, boceja.

use bevy::math::{Quat, Vec2, Vec3};

use crate::{
    mundo::malha::amaciar,
    povo::esqueleto::{Esqueleto, Pose},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ancora {
    Ombro,
    Rosto,
    Quadril,
    Peito,
    OutraMao,
}

/// Um instante do gesto.
#[derive(Clone, Copy, Debug)]
pub struct Chave {
    pub t: f32,
    /// Para onde vai cada punho (esquerdo, direito): a âncora e o deslocamento a partir dela,
    /// em braços, como (para fora, para cima, para a frente). `None`: o braço fica como a pose o deixou.
    pub mao: [Option<(Ancora, Vec3)>; 2],
    /// Tronco e cabeça: (para a frente, giro para a esquerda), em radianos.
    pub tronco: Vec2,
    pub cabeca: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quando {
    Falando,
    Esperando,
    /// Costumes: persignar-se, tirar o chapéu.
    Epoca,
    /// Frio e chuva: soprar as mãos, tossir.
    Frio,
    /// Só a pedido de uma briga (`briga.rs`): ninguém soca o ar esperando o bonde.
    Briga,
}

#[derive(Debug)]
pub struct Gesto {
    pub nome: &'static str,
    pub quando: Quando,
    pub chaves: &'static [Chave],
}

impl Gesto {
    pub fn duracao(&self) -> f32 {
        self.chaves.last().map_or(0.0, |c| c.t)
    }
}

const fn em(a: Ancora, fora: f32, cima: f32, frente: f32) -> Option<(Ancora, Vec3)> {
    Some((a, Vec3::new(fora, cima, frente)))
}

const fn c(t: f32, esquerda: Option<(Ancora, Vec3)>, direita: Option<(Ancora, Vec3)>, tronco: (f32, f32), cabeca: (f32, f32)) -> Chave {
    Chave { t, mao: [esquerda, direita], tronco: Vec2::new(tronco.0, tronco.1), cabeca: Vec2::new(cabeca.0, cabeca.1) }
}

const SOLTO: (f32, f32) = (0.0, 0.0);
use Ancora::{Ombro, OutraMao, Peito, Quadril, Rosto};

pub const GESTOS: [Gesto; 22] = [
    Gesto {
        nome: "abre as mãos",
        quando: Quando::Falando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.35, em(Quadril, 0.25, 0.35, 0.45), em(Quadril, 0.25, 0.35, 0.45), SOLTO, (0.03, 0.0)),
            c(0.9, em(Quadril, 0.34, 0.33, 0.42), em(Quadril, 0.34, 0.33, 0.42), SOLTO, (0.0, 0.0)),
            c(1.3, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "aponta o chão",
        quando: Quando::Falando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.3, None, em(Quadril, 0.10, 0.16, 0.52), SOLTO, (0.08, 0.0)),
            c(0.5, None, em(Quadril, 0.10, 0.06, 0.55), (0.03, 0.0), (0.10, 0.0)),
            c(0.7, None, em(Quadril, 0.10, 0.16, 0.52), SOLTO, (0.08, 0.0)),
            c(0.9, None, em(Quadril, 0.10, 0.06, 0.55), (0.03, 0.0), (0.10, 0.0)),
            c(1.3, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "dá de ombros",
        quando: Quando::Falando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.3, em(Quadril, 0.36, 0.26, 0.24), em(Quadril, 0.36, 0.26, 0.24), (-0.02, 0.0), (-0.04, 0.10)),
            c(0.8, em(Quadril, 0.38, 0.24, 0.22), em(Quadril, 0.38, 0.24, 0.22), (-0.02, 0.0), (-0.02, 0.06)),
            c(1.15, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "mão no peito",
        quando: Quando::Falando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.4, None, em(Peito, -0.06, 0.02, 0.05), (0.03, 0.0), (0.05, 0.0)),
            c(1.2, None, em(Peito, -0.06, 0.0, 0.05), (0.04, 0.0), (0.07, 0.0)),
            c(1.6, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "afasta com a mão",
        quando: Quando::Falando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.3, None, em(Peito, 0.05, -0.08, 0.28), SOLTO, SOLTO),
            c(0.6, None, em(Peito, 0.56, -0.14, 0.34), (0.0, -0.05), (0.0, -0.10)),
            c(0.9, None, em(Peito, 0.60, -0.18, 0.30), (0.0, -0.05), (0.0, -0.08)),
            c(1.3, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "ergue o dedo",
        quando: Quando::Falando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.3, None, em(Ombro, 0.05, 0.10, 0.52), SOLTO, (-0.03, 0.0)),
            c(0.5, None, em(Ombro, 0.05, 0.17, 0.48), SOLTO, (-0.03, 0.0)),
            c(0.7, None, em(Ombro, 0.05, 0.10, 0.52), SOLTO, (0.02, 0.0)),
            c(0.9, None, em(Ombro, 0.05, 0.17, 0.48), SOLTO, (-0.03, 0.0)),
            c(1.3, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "coça a nuca",
        quando: Quando::Falando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.5, None, em(Rosto, 0.16, -0.02, -0.20), SOLTO, (0.10, 0.06)),
            c(0.8, None, em(Rosto, 0.14, 0.02, -0.21), SOLTO, (0.10, 0.06)),
            c(1.1, None, em(Rosto, 0.16, -0.02, -0.20), SOLTO, (0.12, 0.04)),
            c(1.4, None, em(Rosto, 0.14, 0.02, -0.21), SOLTO, (0.10, 0.06)),
            c(1.9, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "conta nos dedos",
        quando: Quando::Falando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.4, em(Peito, 0.10, -0.14, 0.26), em(OutraMao, 0.02, 0.10, 0.03), SOLTO, (0.12, 0.0)),
            c(0.6, em(Peito, 0.10, -0.14, 0.26), em(OutraMao, 0.02, 0.04, 0.03), SOLTO, (0.14, 0.0)),
            c(0.85, em(Peito, 0.10, -0.14, 0.26), em(OutraMao, 0.02, 0.10, 0.03), SOLTO, (0.12, 0.0)),
            c(1.05, em(Peito, 0.10, -0.14, 0.26), em(OutraMao, 0.02, 0.04, 0.03), SOLTO, (0.14, 0.0)),
            c(1.3, em(Peito, 0.10, -0.14, 0.26), em(OutraMao, 0.02, 0.10, 0.03), SOLTO, (0.12, 0.0)),
            c(1.5, em(Peito, 0.10, -0.14, 0.26), em(OutraMao, 0.02, 0.04, 0.03), SOLTO, (0.14, 0.0)),
            c(1.95, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "cruza os braços",
        quando: Quando::Esperando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.7, em(Peito, -0.16, -0.10, 0.12), em(Peito, -0.16, -0.16, 0.17), SOLTO, SOLTO),
            c(5.0, em(Peito, -0.16, -0.10, 0.12), em(Peito, -0.16, -0.16, 0.17), (-0.02, 0.0), SOLTO),
            c(5.7, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "mãos atrás",
        quando: Quando::Esperando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.8, em(Quadril, -0.10, 0.04, -0.24), em(Quadril, -0.10, 0.02, -0.26), (-0.03, 0.0), (-0.03, 0.0)),
            c(6.0, em(Quadril, -0.10, 0.04, -0.24), em(Quadril, -0.10, 0.02, -0.26), (-0.03, 0.0), (-0.03, 0.0)),
            c(6.8, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "enxuga a testa",
        quando: Quando::Esperando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.5, None, em(Rosto, 0.12, 0.08, 0.14), SOLTO, (0.04, 0.0)),
            c(1.1, None, em(Rosto, -0.10, 0.08, 0.14), SOLTO, (0.04, 0.05)),
            c(1.7, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "ajeita o chapéu",
        quando: Quando::Esperando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.5, None, em(Rosto, 0.08, 0.17, 0.12), SOLTO, (0.06, 0.0)),
            c(1.0, None, em(Rosto, 0.08, 0.15, 0.12), SOLTO, (0.02, 0.0)),
            c(1.5, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "coça a barba",
        quando: Quando::Esperando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.5, None, em(Rosto, 0.02, -0.13, 0.15), SOLTO, (-0.03, 0.0)),
            c(0.9, None, em(Rosto, 0.04, -0.15, 0.15), SOLTO, (-0.03, 0.03)),
            c(1.3, None, em(Rosto, 0.02, -0.13, 0.15), SOLTO, (-0.03, 0.0)),
            c(1.7, None, em(Rosto, 0.04, -0.15, 0.15), SOLTO, (-0.03, 0.03)),
            c(2.2, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "boceja",
        quando: Quando::Esperando,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.6, None, em(Rosto, 0.0, -0.08, 0.16), (-0.03, 0.0), (-0.12, 0.0)),
            c(1.6, None, em(Rosto, 0.0, -0.08, 0.16), (-0.05, 0.0), (-0.18, 0.0)),
            c(2.3, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "troca o peso",
        quando: Quando::Esperando,
        chaves: &[c(0.0, None, None, SOLTO, SOLTO), c(0.8, None, None, (0.02, 0.06), (0.0, -0.12)), c(3.0, None, None, (0.02, 0.06), (0.0, -0.10)), c(3.8, None, None, SOLTO, SOLTO)],
    },
    Gesto {
        // À maneira ortodoxa: testa, ventre, ombro direito, ombro esquerdo, e a vênia.
        nome: "persigna-se",
        quando: Quando::Epoca,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.5, None, em(Rosto, 0.0, 0.07, 0.14), SOLTO, (0.05, 0.0)),
            c(0.9, None, em(Peito, -0.02, -0.22, 0.08), SOLTO, (0.08, 0.0)),
            c(1.3, None, em(Peito, 0.24, 0.24, 0.10), SOLTO, (0.06, 0.0)),
            c(1.7, None, em(Peito, -0.26, 0.24, 0.12), SOLTO, (0.06, 0.0)),
            // A mão desce pela frente do corpo, não por dentro dele.
            c(2.1, None, em(Peito, 0.16, -0.10, 0.26), (0.12, 0.0), (0.10, 0.0)),
            c(2.6, None, None, (0.24, 0.0), (0.18, 0.0)),
            c(3.4, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "tira o chapéu",
        quando: Quando::Epoca,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.5, None, em(Rosto, 0.08, 0.17, 0.10), SOLTO, SOLTO),
            c(1.0, None, em(Peito, -0.04, 0.0, 0.12), (0.14, 0.0), (0.12, 0.0)),
            c(1.7, None, em(Peito, -0.04, 0.0, 0.12), (0.14, 0.0), (0.12, 0.0)),
            c(2.2, None, em(Rosto, 0.08, 0.17, 0.10), SOLTO, SOLTO),
            c(2.7, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "sopra as mãos",
        quando: Quando::Frio,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.6, em(Rosto, -0.05, -0.11, 0.18), em(Rosto, -0.05, -0.12, 0.18), (0.08, 0.0), (0.10, 0.0)),
            c(2.2, em(Rosto, -0.05, -0.11, 0.18), em(Rosto, -0.05, -0.12, 0.18), (0.10, 0.0), (0.12, 0.0)),
            c(2.9, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "tosse",
        quando: Quando::Frio,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.35, None, em(Rosto, 0.0, -0.09, 0.15), (0.06, 0.0), (0.10, 0.0)),
            c(0.5, None, em(Rosto, 0.0, -0.09, 0.15), (0.16, 0.0), (0.16, 0.0)),
            c(0.7, None, em(Rosto, 0.0, -0.09, 0.15), (0.08, 0.0), (0.10, 0.0)),
            c(0.85, None, em(Rosto, 0.0, -0.09, 0.15), (0.17, 0.0), (0.16, 0.0)),
            c(1.1, None, em(Rosto, 0.0, -0.09, 0.15), (0.08, 0.0), (0.10, 0.0)),
            c(1.6, None, None, SOLTO, SOLTO),
        ],
    },
    // Os três de briga chegam ao contato em 0,36 s: é o aviso que o ombro dá (`briga::ANUNCIO`).
    Gesto {
        nome: "soco",
        quando: Quando::Briga,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.22, em(Peito, 0.08, 0.12, 0.28), em(Ombro, 0.12, -0.12, -0.08), (-0.04, -0.28), SOLTO),
            c(0.36, em(Peito, 0.08, 0.10, 0.22), em(Ombro, -0.10, 0.02, 0.96), (0.14, 0.32), (0.04, -0.2)),
            c(0.50, em(Peito, 0.08, 0.10, 0.24), em(Ombro, -0.08, 0.00, 0.80), (0.10, 0.22), (0.02, -0.1)),
            c(0.90, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "bofetada",
        quando: Quando::Briga,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.22, None, em(Ombro, 0.48, 0.16, 0.10), (0.0, -0.22), SOLTO),
            c(0.36, None, em(Ombro, -0.22, 0.10, 0.82), (0.06, 0.26), SOLTO),
            c(0.52, None, em(Ombro, -0.46, 0.00, 0.52), (0.04, 0.30), SOLTO),
            c(0.95, None, None, SOLTO, SOLTO),
        ],
    },
    Gesto {
        nome: "ergue a bengala",
        quando: Quando::Briga,
        chaves: &[
            c(0.0, None, None, SOLTO, SOLTO),
            c(0.25, None, em(Ombro, 0.16, 0.72, 0.14), (-0.05, 0.0), (-0.06, 0.0)),
            c(0.36, None, em(Ombro, 0.10, 0.80, 0.22), (-0.06, 0.0), (-0.08, 0.0)),
            c(0.80, None, em(Ombro, 0.14, 0.70, 0.26), (-0.04, 0.0), (-0.05, 0.0)),
            c(1.20, None, em(Ombro, 0.10, 0.80, 0.20), (-0.06, 0.0), (-0.08, 0.0)),
            c(1.70, None, None, SOLTO, SOLTO),
        ],
    },
];

/// Aplica o gesto à pose, no instante `t` desde que ele começou. Entre duas chaves a passagem
/// é suave, e toda sequência começa e termina com o corpo como a pose o deixou: não há corte.
pub fn gesticular(e: &Esqueleto, pose: &mut Pose, gesto: &Gesto, t: f32) {
    let Some(k) = gesto.chaves.windows(2).position(|par| t >= par[0].t && t < par[1].t) else {
        return;
    };
    let (de, ate) = (&gesto.chaves[k], &gesto.chaves[k + 1]);
    let w = amaciar((t - de.t) / (ate.t - de.t));
    let (tronco, cabeca) = (de.tronco.lerp(ate.tronco, w), de.cabeca.lerp(ate.cabeca, w));
    pose.peito = pose.peito * Quat::from_rotation_y(tronco.y) * Quat::from_rotation_x(tronco.x);
    pose.cabeca = pose.cabeca * Quat::from_rotation_y(cabeca.y) * Quat::from_rotation_x(cabeca.x);
    // Primeiro a mão que não depende da outra.
    let ordem = if matches!((de.mao[0], ate.mao[0]), (Some((OutraMao, _)), _) | (_, Some((OutraMao, _)))) { [1, 0] } else { [0, 1] };
    for s in ordem {
        if de.mao[s].is_none() && ate.mao[s].is_none() {
            continue;
        }
        let solto = e.punho(pose, s);
        let ponto = |chave: Option<(Ancora, Vec3)>| chave.map_or(solto, |(ancora, d)| e.ancora(pose, ancora, s) + Vec3::new(if s == 0 { d.x } else { -d.x }, d.y, d.z) * e.alcance(s));
        let alvo = ponto(de.mao[s]).lerp(ponto(ate.mao[s]), w);
        e.alcancar(pose, s, alvo);
    }
}

/// O número de um gesto pelo nome, para quem o pede de fora (cumprimento, cena de rua).
pub fn indice(nome: &str) -> Option<u8> {
    GESTOS.iter().position(|g| g.nome == nome).map(|i| i as u8)
}

/// O que o corpo precisa saber para escolher um gesto.
#[derive(Clone, Copy, Debug, Default)]
pub struct Palco {
    pub falando: bool,
    /// Parado numa roda, atrás da banca, esperando.
    pub parado: bool,
    /// Frio ou chuva, de 0 a 1.
    pub frio: f32,
    /// Gente que se benze e cumprimenta: velhos, senhoras.
    pub devoto: bool,
    /// Frequência dos gestos de quem espera (`Jeito::inquieto`).
    pub inquieto: f32,
    pub semente: f32,
}

/// Qual gesto o corpo faz agora, e quando vem o próximo. Um por corpo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gestual {
    atual: Option<(u8, f32)>,
    proximo: f32,
    ultimo: u8,
    conta: u32,
}

impl Gestual {
    /// Sorteio que só depende da pessoa e de quantos gestos ela já fez: repete com a mesma semente.
    fn sorte(&mut self, semente: f32) -> f32 {
        self.conta += 1;
        ((semente * 12.9898 + self.conta as f32 * 78.233).sin() * 43758.547).fract().abs()
    }

    /// Avança o gestual e devolve o gesto ativo com o tempo dentro dele. Quem anda não
    /// gesticula; quem fala gesticula a cada frase; quem espera, de vez em quando.
    pub fn viver(&mut self, agora: f32, palco: &Palco) -> Option<(&'static Gesto, f32)> {
        if let Some((qual, desde)) = self.atual {
            let gesto = &GESTOS[qual as usize];
            if agora - desde < gesto.duracao() {
                return Some((gesto, agora - desde));
            }
            self.atual = None;
            let pausa = if palco.falando { 0.3 + 1.2 * self.sorte(palco.semente) } else { (5.0 + 9.0 * self.sorte(palco.semente)) / palco.inquieto.max(0.2) };
            self.proximo = agora + pausa;
        }
        if !palco.falando && !palco.parado {
            return None;
        }
        if self.proximo == 0.0 {
            // Uma rua inteira não começa a se coçar no mesmo instante.
            self.proximo = agora + if palco.falando { 0.2 } else { 9.0 * self.sorte(palco.semente) };
        }
        if agora < self.proximo {
            return None;
        }
        let quando = if palco.falando {
            Quando::Falando
        } else {
            let sorte = self.sorte(palco.semente);
            if palco.frio > 0.4 && sorte < 0.35 {
                Quando::Frio
            } else if palco.devoto && sorte > 0.88 {
                Quando::Epoca
            } else {
                Quando::Esperando
            }
        };
        let quantos = GESTOS.iter().filter(|g| g.quando == quando).count();
        let mut escolha = (self.sorte(palco.semente) * quantos as f32) as usize % quantos;
        let indice = |n: usize| GESTOS.iter().enumerate().filter(|(_, g)| g.quando == quando).nth(n).map_or(0, |(i, _)| i as u8);
        // Nunca o mesmo duas vezes seguidas.
        if indice(escolha) == self.ultimo && quantos > 1 {
            escolha = (escolha + 1) % quantos;
        }
        self.ultimo = indice(escolha);
        self.atual = Some((self.ultimo, agora));
        Some((&GESTOS[self.ultimo as usize], 0.0))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::povo::esqueleto::{Animo, testes::boneco};

    #[test]
    fn todo_gesto_comeca_e_termina_solto_e_tem_as_chaves_em_ordem() {
        for g in &GESTOS {
            let (primeira, ultima) = (g.chaves.first().unwrap(), g.chaves.last().unwrap());
            for chave in [primeira, ultima] {
                assert!(chave.mao == [None, None] && chave.tronco == Vec2::ZERO && chave.cabeca == Vec2::ZERO, "{}: não começa ou não termina solto", g.nome);
            }
            assert!(primeira.t == 0.0 && g.chaves.windows(2).all(|p| p[1].t > p[0].t + 0.1), "{}: chaves fora de ordem ou coladas", g.nome);
            // Os de briga são secos: menos de um segundo, e o contato aos 0,36 s.
            let minimo = if g.quando == Quando::Briga { 0.8 } else { 1.0 };
            assert!((minimo..8.0).contains(&g.duracao()), "{}: dura {} s", g.nome, g.duracao());
            assert!(g.quando != Quando::Briga || g.chaves.iter().any(|c| (c.t - crate::jogo::briga::ANUNCIO).abs() < 1e-4), "{}: o golpe não chega na hora anunciada", g.nome);
        }
        for quando in [Quando::Falando, Quando::Esperando, Quando::Epoca, Quando::Frio] {
            assert!(GESTOS.iter().filter(|g| g.quando == quando).count() >= 2, "{quando:?} tem gesto de menos");
        }
    }

    #[test]
    fn nenhum_gesto_poe_a_mao_dentro_do_tronco_nem_da_tranco() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let parado = e.postura(&Animo::default());
        for g in &GESTOS {
            let mut antes = [e.punho(&parado, 0), e.punho(&parado, 1)];
            let quadros = (g.duracao() * 60.0) as usize;
            for k in 0..=quadros {
                let mut pose = e.postura(&Animo::default());
                gesticular(&e, &mut pose, g, k as f32 / 60.0);
                for s in 0..2 {
                    let punho = e.punho(&pose, s);
                    // O tronco do boneco: da bacia aos ombros, um palmo para cada lado e para a frente.
                    let dentro = punho.x.abs() < 0.10 && punho.z.abs() < 0.07 && (0.92..1.38).contains(&punho.y);
                    assert!(!dentro, "{}: o punho {s} entrou no tronco em {punho} aos {} s", g.nome, k as f32 / 60.0);
                    // Um soco anda mais num quadro que um aceno, mas também não dá tranco.
                    let salto = if g.quando == Quando::Briga { 0.14 } else { 0.06 };
                    assert!(punho.distance(antes[s]) < salto, "{}: o punho {s} pulou {} m num quadro aos {} s", g.nome, punho.distance(antes[s]), k as f32 / 60.0);
                    antes[s] = punho;
                }
            }
        }
    }

    #[test]
    fn quem_espera_nao_repete_o_gesto_em_seguida_e_quem_anda_nao_gesticula() {
        for semente in [0.4, 2.9, 5.1] {
            let palco = Palco { parado: true, devoto: true, frio: 0.6, inquieto: 1.0, semente, ..Default::default() };
            let mut gestual = Gestual::default();
            let mut feitos: Vec<&str> = Vec::new();
            for quadro in 0..(120.0 * 30.0) as usize {
                if let Some((g, t)) = gestual.viver(1.0 + quadro as f32 / 30.0, &palco)
                    && t == 0.0
                {
                    feitos.push(g.nome);
                }
            }
            assert!(feitos.len() >= 6, "em dois minutos só fez {feitos:?}");
            assert!(feitos.windows(2).all(|p| p[0] != p[1]), "repetiu em seguida: {feitos:?}");
            assert!(feitos.iter().all(|n| GESTOS.iter().any(|g| g.nome == *n && g.quando != Quando::Falando)));
        }
        let mut gestual = Gestual::default();
        let andando = Palco { inquieto: 1.0, semente: 1.0, ..Default::default() };
        assert!((0..600).all(|q| gestual.viver(q as f32 / 30.0, &andando).is_none()));
        // Quem fala gesticula logo, e só com gestos de fala.
        let falando = Palco { falando: true, parado: true, inquieto: 1.0, semente: 1.0, ..Default::default() };
        let primeiro = (0..60).find_map(|q| gestual.viver(30.0 + q as f32 / 30.0, &falando));
        assert!(primeiro.is_some_and(|(g, _)| g.quando == Quando::Falando));
    }
}
