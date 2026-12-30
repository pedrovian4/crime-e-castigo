//! Ir a algum lugar sem calcular rota. Em vez de um caminho por pessoa, uma árvore por
//! destino: um Dijkstra parte do destino e guarda, para cada esquina em volta, qual saída leva
//! para lá. Decidir a próxima esquina vira uma leitura.
//!
//! As árvores são curtas de propósito. O dia do jogo tem 48 minutos, e quem atravessasse a
//! cidade a pé gastaria horas dele: cada um vive num raio de poucos quarteirões (`almas.rs`).

use std::{cmp::Reverse, collections::BinaryHeap};

use bevy::{platform::collections::HashMap, prelude::*};
use serde::Deserialize;

use crate::mundo::mapa::{Mapa, Sorte};

/// Até onde vai a árvore de cada destino, em metros de rua.
pub const ALCANCE: f32 = 520.0;
/// A vida de cada um cabe neste raio em volta de casa, em metros de rua. Dois lugares da mesma
/// pessoa ficam, no pior caso, ao dobro disso um do outro.
pub const VIZINHANCA: f32 = 190.0;

/// Que tipo de lugar é um destino.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Deserialize)]
pub enum Sitio {
    Casa,
    Obra,
    Taberna,
    Mercado,
    Agua,
    Igreja,
    Loja,
    Escola,
    Praca,
}

impl Sitio {
    /// O que se faz aqui se faz do lado de dentro: quem chega some pela porta.
    pub fn dentro(self) -> bool {
        matches!(self, Sitio::Casa | Sitio::Taberna | Sitio::Loja | Sitio::Escola)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Destino {
    pub no: u32,
    pub sitio: Sitio,
}

/// A árvore de um destino: de cada esquina ao alcance, a saída que leva a ele e quanto falta.
pub struct Rumo {
    destino: u32,
    passos: HashMap<u32, (u8, f32)>,
}

impl Rumo {
    pub fn para(mapa: &Mapa, destino: u32) -> Self {
        let mut passos: HashMap<u32, (u8, f32)> = HashMap::from([(destino, (u8::MAX, 0.0))]);
        // Milímetros inteiros: a fila precisa de ordem total.
        let mut fila = BinaryHeap::from([(Reverse(0u32), destino)]);
        while let Some((Reverse(mm), no)) = fila.pop() {
            let ate_aqui = passos[&no].1;
            if mm as f32 / 1000.0 > ate_aqui + 0.002 {
                continue;
            }
            for &vizinho in mapa.vizinhos(no) {
                let novo = ate_aqui + mapa.nos[no as usize].distance(mapa.nos[vizinho as usize]).max(0.01);
                if novo > ALCANCE || passos.get(&vizinho).is_some_and(|&(_, antigo)| antigo <= novo) {
                    continue;
                }
                // A saída é contada do lado de quem vai: em que posição `no` aparece entre os vizinhos dele.
                let Some(saida) = mapa.vizinhos(vizinho).iter().position(|&v| v == no) else { continue };
                passos.insert(vizinho, (saida.min(254) as u8, novo));
                fila.push((Reverse((novo * 1000.0) as u32), vizinho));
            }
        }
        Self { destino, passos }
    }

    /// Metros de rua que faltam de `em` até o destino. `None`: fora do alcance.
    pub fn falta(&self, em: u32) -> Option<f32> {
        self.passos.get(&em).map(|&(_, metros)| metros)
    }

    /// A próxima esquina no caminho mais curto. No destino, ou fora do alcance, fica onde está.
    pub fn proximo(&self, mapa: &Mapa, em: u32) -> u32 {
        match self.passos.get(&em) {
            Some(&(saida, _)) if em != self.destino => mapa.vizinhos(em).get(saida as usize).copied().unwrap_or(em),
            _ => em,
        }
    }

    /// Como `proximo`, mas em 15% das esquinas aceita outra saída que não alongue o resto do
    /// caminho em mais de 20%: assim não vão todos pela mesma calçada.
    pub fn proximo_variado(&self, mapa: &Mapa, em: u32, veio_de: u32, sorte: &mut Sorte) -> u32 {
        let certo = self.proximo(mapa, em);
        let Some(falta) = self.falta(em).filter(|_| sorte.ate(100) < 15) else { return certo };
        let serve = |v: u32| v != certo && v != veio_de && self.falta(v).is_some_and(|resto| mapa.nos[em as usize].distance(mapa.nos[v as usize]) + resto <= 1.2 * falta);
        let outras = mapa.vizinhos(em).iter().filter(|&&v| serve(v)).count();
        if outras == 0 {
            return certo;
        }
        let escolha = sorte.ate(outras);
        mapa.vizinhos(em).iter().copied().filter(|&v| serve(v)).nth(escolha).unwrap_or(certo)
    }

    /// Onde está quem saiu de `de` e já andou `metros` pelo caminho mais curto: as duas
    /// esquinas entre as quais se encontra e a fração do trecho. Chegou: as duas são o destino.
    pub fn trecho(&self, mapa: &Mapa, de: u32, mut metros: f32) -> (u32, u32, f32) {
        let mut em = de;
        loop {
            let adiante = self.proximo(mapa, em);
            if adiante == em {
                return (em, em, 0.0);
            }
            let trecho = mapa.nos[em as usize].distance(mapa.nos[adiante as usize]).max(0.01);
            if metros < trecho {
                return (em, adiante, metros / trecho);
            }
            metros -= trecho;
            em = adiante;
        }
    }
}

/// Os destinos da cidade e a árvore de cada um.
#[derive(Resource)]
pub struct Rumos {
    pub destinos: Vec<Destino>,
    rumos: Vec<Rumo>,
}

/// Lugares do romance que são destino de alguém, e de que tipo.
const DO_ROMANCE: [(&str, Sitio); 20] = [
    ("siennaia", Sitio::Mercado),
    ("taberna", Sitio::Taberna),
    ("palais", Sitio::Taberna),
    ("canal", Sitio::Agua),
    ("ponte_kokushkin", Sitio::Agua),
    ("ponte_vozniessienski", Sitio::Agua),
    ("ponte_egito", Sitio::Agua),
    ("nieva", Sitio::Agua),
    ("tutchkov", Sitio::Agua),
    ("isaac", Sitio::Igreja),
    ("salvador", Sitio::Igreja),
    ("pedro_paulo", Sitio::Igreja),
    ("nievski", Sitio::Loja),
    ("loja_inglesa", Sitio::Loja),
    ("knop", Sitio::Loja),
    ("vassilievski", Sitio::Escola),
    ("campo_marte", Sitio::Praca),
    ("jardim_verao", Sitio::Praca),
    ("mikhailovski", Sitio::Praca),
    ("iussupov", Sitio::Praca),
];

/// De quantos em quantos metros se semeia um quarteirão de destinos.
const QUADRA: f32 = 170.0;
/// A cidade habitada: este raio em volta do meio do romance (entre a casa dele e a da velha).
const HABITADO: f32 = 1150.0;

impl Rumos {
    pub fn novos(mapa: &Mapa) -> Self {
        let mut destinos: Vec<Destino> = Vec::new();
        let por = |destinos: &mut Vec<Destino>, no: Option<u32>, sitio: Sitio| {
            if let Some(no) = no.filter(|no| !destinos.iter().any(|d| d.no == *no && d.sitio == sitio)) {
                destinos.push(Destino { no, sitio });
            }
        };
        for (id, sitio) in DO_ROMANCE {
            por(&mut destinos, mapa.lugar(id).and_then(|l| mapa.no_junto(l.vista)), sitio);
        }
        // Em cada quadra habitada, dois cortiços e uma obra; e, revezando, taberna ou loja, e
        // praça, igreja, feira ou bica.
        let centro = match (mapa.lugar("stoliarny"), mapa.lugar("velha")) {
            (Some(a), Some(b)) => a.vista.midpoint(b.vista),
            _ => mapa.limites.center(),
        };
        let mut sorte = Sorte::nova(1866);
        let lado = (HABITADO / QUADRA).ceil() as i32;
        for qx in -lado..=lado {
            for qz in -lado..=lado {
                let meio = centro + Vec2::new(qx as f32, qz as f32) * QUADRA;
                if meio.distance(centro) > HABITADO {
                    continue;
                }
                let no = |sorte: &mut Sorte| mapa.no_junto(meio + Vec2::new(sorte.entre(-0.45, 0.45), sorte.entre(-0.45, 0.45)) * QUADRA).filter(|&n| mapa.nos[n as usize].distance(meio) < QUADRA);
                por(&mut destinos, no(&mut sorte), Sitio::Casa);
                por(&mut destinos, no(&mut sorte), Sitio::Casa);
                por(&mut destinos, no(&mut sorte), Sitio::Obra);
                por(&mut destinos, no(&mut sorte), if (qx + qz).rem_euclid(2) == 0 { Sitio::Taberna } else { Sitio::Loja });
                match (qx * 3 + qz * 5).rem_euclid(4) {
                    0 => por(&mut destinos, no(&mut sorte), Sitio::Praca),
                    1 => por(&mut destinos, no(&mut sorte), Sitio::Igreja),
                    2 => por(&mut destinos, no(&mut sorte), Sitio::Mercado),
                    _ => por(&mut destinos, no(&mut sorte), Sitio::Agua),
                }
            }
        }
        let rumos = destinos.iter().map(|d| Rumo::para(mapa, d.no)).collect();
        Self { destinos, rumos }
    }

    pub fn rumo(&self, destino: u16) -> &Rumo {
        &self.rumos[destino as usize]
    }

    pub fn no(&self, destino: u16) -> u32 {
        self.destinos[destino as usize].no
    }

    /// Metros de rua entre dois destinos, se um alcança o outro.
    pub fn entre(&self, de: u16, para: u16) -> Option<f32> {
        self.rumo(para).falta(self.no(de))
    }

    /// O destino deste tipo mais perto de `casa`, dentro da vizinhança dela.
    pub fn vizinho(&self, casa: u16, sitio: Sitio) -> Option<u16> {
        let no = self.no(casa);
        (0..self.destinos.len() as u16)
            .filter(|&d| self.destinos[d as usize].sitio == sitio)
            .filter_map(|d| self.rumo(d).falta(no).filter(|&m| m <= VIZINHANCA).map(|m| (m, d)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, d)| d)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn comprimento(mapa: &Mapa, caminho: &[u32]) -> f32 {
        caminho.windows(2).map(|p| mapa.nos[p[0] as usize].distance(mapa.nos[p[1] as usize])).sum()
    }

    #[test]
    fn seguindo_o_rumo_todo_mundo_chega_pelo_caminho_mais_curto() {
        let mapa = Mapa::carregar().unwrap();
        let antes = std::time::Instant::now();
        let rumos = Rumos::novos(&mapa);
        let levou = antes.elapsed();
        let por_sitio = |s: Sitio| rumos.destinos.iter().filter(|d| d.sitio == s).count();
        println!("{} nós, {} destinos ({} casas, {} obras, {} tabernas) em {levou:?}", mapa.nos.len(), rumos.destinos.len(), por_sitio(Sitio::Casa), por_sitio(Sitio::Obra), por_sitio(Sitio::Taberna));
        assert!(rumos.destinos.len() > 80 && por_sitio(Sitio::Casa) > 40 && por_sitio(Sitio::Taberna) >= 8);
        assert!(levou.as_millis() < 1500, "os rumos demoram {levou:?} para ficar prontos");

        let mut sorte = Sorte::nova(5);
        let mut conferidos = 0;
        for d in (0..rumos.destinos.len() as u16).step_by(3) {
            let (rumo, destino) = (rumos.rumo(d), rumos.no(d));
            for _ in 0..12 {
                let Some(de) = mapa.no_perto(mapa.nos[destino as usize], 30.0, 330.0, &mut sorte) else { continue };
                let Some(falta) = rumo.falta(de) else { continue };
                // Pelo caminho certo: tantos metros quanto o A* do mapa, e nunca mais de 10% além.
                let mut trajeto = vec![de];
                while *trajeto.last().unwrap() != destino {
                    assert!(trajeto.len() < 4000, "não chega de {de} a {destino}");
                    trajeto.push(rumo.proximo(&mapa, *trajeto.last().unwrap()));
                }
                let curto = comprimento(&mapa, &mapa.caminho(de, destino).unwrap());
                let andado = comprimento(&mapa, &trajeto);
                assert!((andado - falta).abs() < 0.5 && andado <= curto * 1.1 + 0.5, "de {de} a {destino}: {andado} m, o mapa dá {curto}");
                // Com os desvios de 15% das esquinas, ainda chega, e sem dobrar o caminho.
                let (mut em, mut veio, mut passos, mut metros) = (de, de, 0, 0.0);
                while em != destino {
                    let adiante = rumo.proximo_variado(&mapa, em, veio, &mut sorte);
                    metros += mapa.nos[em as usize].distance(mapa.nos[adiante as usize]);
                    (veio, em, passos) = (em, adiante, passos + 1);
                    assert!(passos < 6000, "com desvios não chega de {de} a {destino}");
                }
                assert!(metros <= curto * 2.0 + 30.0, "desvios demais: {metros} m para {curto}");
                // O trecho no meio do caminho fica no caminho.
                let (a, b, t) = rumo.trecho(&mapa, de, andado * 0.5);
                assert!(trajeto.windows(2).any(|p| p[0] == a && p[1] == b) && (0.0..1.0).contains(&t));
                assert_eq!(rumo.trecho(&mapa, de, andado + 5.0), (destino, destino, 0.0));
                conferidos += 1;
            }
        }
        assert!(conferidos > 200, "só {conferidos} trajetos conferidos");
    }

    #[test]
    fn cada_casa_tem_vizinhanca() {
        let mapa = Mapa::carregar().unwrap();
        let rumos = Rumos::novos(&mapa);
        let casas: Vec<u16> = (0..rumos.destinos.len() as u16).filter(|&d| rumos.destinos[d as usize].sitio == Sitio::Casa).collect();
        let com = |s: Sitio| casas.iter().filter(|&&c| rumos.vizinho(c, s).is_some()).count() as f32 / casas.len() as f32;
        println!("casas com obra {:.2}, taberna {:.2}, mercado {:.2}, igreja {:.2}, água {:.2}, loja {:.2}", com(Sitio::Obra), com(Sitio::Taberna), com(Sitio::Mercado), com(Sitio::Igreja), com(Sitio::Agua), com(Sitio::Loja));
        assert!(com(Sitio::Obra) > 0.75 && com(Sitio::Taberna) > 0.45, "falta obra ou taberna perto das casas");
        // Dois lugares da mesma vizinhança se alcançam.
        for &casa in casas.iter().step_by(4) {
            if let (Some(obra), Some(taberna)) = (rumos.vizinho(casa, Sitio::Obra), rumos.vizinho(casa, Sitio::Taberna)) {
                assert!(rumos.entre(obra, taberna).is_some_and(|m| m <= 2.0 * VIZINHANCA + 1.0));
                assert!(rumos.entre(taberna, casa).is_some_and(|m| m <= VIZINHANCA + 1.0));
            }
        }
    }
}
