//! O que ele deixou para trás. Cada descuido da cena do crime vira uma prova com nome, e é a
//! soma delas, não um número fixo, que acorda a polícia. Ficam guardadas na vida
//! ([`Vida::provas`](crate::jogo::vida::Vida)) para quem depois vai interrogá-lo.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::jogo::{eventos::Historia, vida::Vida};

/// Quem o viu onde não devia.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Quem {
    Lizavieta,
    Koch,
    Zelador,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Prova {
    /// Saiu e deixou a porta da velha aberta: acharam o corpo cedo.
    PortaAberta,
    SangueNaRoupa,
    SangueNoMachado,
    /// O penhor falso ficou no chão, com o barbante dele.
    PenhorDeixado,
    /// Alguém gritou lá dentro, e o prédio inteiro ouviu.
    Grito,
    VistoNaEscada(Quem),
    /// Saiu à rua com sangue na manga, de dia claro.
    VistoNaRua { hora: f32 },
    /// Copeques gastos depois do crime por quem na véspera não tinha com que comer.
    GastouDepois(i32),
}

impl Prova {
    /// Quanto pesa na atenção da polícia.
    pub fn peso(&self) -> f32 {
        match self {
            Prova::PortaAberta => 4.0,
            Prova::SangueNaRoupa => 8.0,
            Prova::SangueNoMachado => 5.0,
            Prova::PenhorDeixado => 6.0,
            Prova::Grito => 10.0,
            Prova::VistoNaEscada(Quem::Lizavieta) => 35.0,
            Prova::VistoNaEscada(Quem::Koch) => 16.0,
            Prova::VistoNaEscada(Quem::Zelador) => 20.0,
            Prova::VistoNaRua { .. } => 5.0,
            // Meio ponto por rublo, e não mais que dez: gastar muito chama a mesma atenção que gastar demais.
            Prova::GastouDepois(copeques) => (*copeques as f32 / 200.0).clamp(0.0, 10.0),
        }
    }

    /// Como o inquérito a chama.
    pub fn nome(&self) -> &'static str {
        match self {
            Prova::PortaAberta => "a porta aberta",
            Prova::SangueNaRoupa => "o sangue na manga",
            Prova::SangueNoMachado => "o sangue no machado",
            Prova::PenhorDeixado => "o penhor de tábua",
            Prova::Grito => "o grito",
            Prova::VistoNaEscada(Quem::Lizavieta) => "Lizavieta o viu",
            Prova::VistoNaEscada(Quem::Koch) => "Koch o viu à porta",
            Prova::VistoNaEscada(Quem::Zelador) => "viram-no na escada",
            Prova::VistoNaRua { .. } => "viram-no na rua",
            Prova::GastouDepois(_) => "o dinheiro gasto",
        }
    }
}

/// A soma das provas, com teto: prova nenhuma, sozinha ou junta, é a prisão na hora.
pub fn calor_das(provas: &[Prova]) -> f32 {
    provas.iter().map(Prova::peso).sum::<f32>().min(70.0)
}

/// Guarda a prova sem repetir. O dinheiro gasto soma; a rua guarda só a primeira hora.
pub fn juntar(provas: &mut Vec<Prova>, nova: Prova) {
    for antiga in provas.iter_mut() {
        match (antiga, nova) {
            (Prova::GastouDepois(total), Prova::GastouDepois(mais)) => {
                *total += mais;
                return;
            }
            (Prova::VistoNaRua { .. }, Prova::VistoNaRua { .. }) => return,
            (antiga, nova) if *antiga == nova => return,
            _ => {}
        }
    }
    provas.push(nova);
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, gastos);
}

/// Um rublo ou mais de uma vez, depois do crime: fica anotado.
fn gastos(historia: Res<Historia>, mut vida: ResMut<Vida>, mut antes: Local<Option<i32>>) {
    let agora = vida.copeques;
    let tinha = antes.replace(agora).unwrap_or(agora);
    if tinha - agora >= 100 && historia.ocorreu("crime") {
        let peso = calor_das(&vida.provas);
        juntar(&mut vida.provas, Prova::GastouDepois(tinha - agora));
        let mais = calor_das(&vida.provas) - peso;
        vida.calor = (vida.calor + mais).min(100.0);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_descuido_pesa_e_o_cuidado_nao() {
        assert_eq!(calor_das(&[]), 0.0);
        let descuidado = [Prova::PortaAberta, Prova::SangueNaRoupa, Prova::SangueNoMachado, Prova::PenhorDeixado];
        assert!((20.0..30.0).contains(&calor_das(&descuidado)), "{}", calor_das(&descuidado));
        // Ser visto por quem sabe o nome dele pesa mais que tudo o que se esquece no chão.
        assert!(Prova::VistoNaEscada(Quem::Lizavieta).peso() > calor_das(&descuidado));
        let tudo = [descuidado.as_slice(), &[Prova::Grito, Prova::VistoNaEscada(Quem::Lizavieta), Prova::VistoNaEscada(Quem::Koch), Prova::VistoNaEscada(Quem::Zelador)]].concat();
        assert_eq!(calor_das(&tudo), 70.0, "há teto: a prisão não vem na hora");
    }

    #[test]
    fn a_mesma_prova_nao_entra_duas_vezes_e_o_gasto_soma() {
        let mut provas = Vec::new();
        for nova in [Prova::Grito, Prova::Grito, Prova::VistoNaRua { hora: 19.5 }, Prova::VistoNaRua { hora: 20.0 }, Prova::GastouDepois(300), Prova::GastouDepois(500)] {
            juntar(&mut provas, nova);
        }
        assert_eq!(provas, [Prova::Grito, Prova::VistoNaRua { hora: 19.5 }, Prova::GastouDepois(800)]);
        assert_eq!(Prova::GastouDepois(800).peso(), 4.0);
        assert_eq!(Prova::GastouDepois(250_000).peso(), 10.0);
        for prova in [Prova::PortaAberta, Prova::VistoNaEscada(Quem::Koch), Prova::GastouDepois(1)] {
            assert!(!prova.nome().is_empty());
        }
    }
}
