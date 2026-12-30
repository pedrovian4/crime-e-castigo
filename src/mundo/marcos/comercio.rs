//! O comércio miúdo das ruas: frentes de loja, portas com tabuleta e portões de pátio,
//! pendurados nas paredes dos prédios comuns. Os pontos são sorteados uma vez, pela
//! geometria do mapa (saem sempre iguais, o que serve ao jogo em rede); as malhas só
//! existem perto do jogador.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{FERRO, Generos, Loja, Obra, PEDRA, Parte, Solta, barril, lanterna, loja, porta, portao_de_patio, v};
use crate::{
    mundo::cidade::{Materiais, area_assinada, medidas},
    mundo::malha::{Cor, Moldes, cor, tom},
    mundo::mapa::{BLOCO, Colisao, Mapa, Predio, Sorte},
};

/// Até onde (do meio do bloco) o casco das lojas fica montado, e quando se desfaz.
const MONTA: f32 = 230.0;
const DESFAZ: f32 = 290.0;
/// Até onde se vê o miúdo de cada loja: mercadoria, almofadas, ferragens.
const MIUDO_ATE: f32 = 46.0;
/// O vão de janela para o qual as frentes foram desenhadas; noutros, a frente estica.
const VAO: f32 = 2.9;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tipo {
    Loja,
    Venda,
    Portao,
}

/// Um ponto de comércio numa parede.
#[derive(Clone, Copy)]
struct Ponto {
    centro: Vec2,
    /// Ao longo da parede, de modo que a perpendicular aponte para a rua.
    rumo: Vec2,
    largo: f32,
    alto: f32,
    tipo: Tipo,
    sorteio: u32,
}

#[derive(Resource, Default)]
pub struct Comercio {
    pontos: HashMap<IVec2, Vec<Ponto>>,
    montados: HashMap<IVec2, Entity>,
}

/// Cor de fundo de cada faixa do atlas (as mesmas de `ferramentas/texturas/tabuletas.py`): a madeira
/// da frente é pintada da cor da tabuleta.
const FUNDOS: [[u8; 3]; 32] = [
    [26, 58, 40], [30, 48, 92], [28, 62, 44], [92, 26, 30], [18, 18, 20], [226, 220, 204], [70, 44, 24], [44, 52, 60],
    [96, 60, 22], [64, 20, 26], [24, 40, 30], [222, 216, 198], [26, 40, 74], [20, 20, 22], [54, 34, 22], [84, 30, 22],
    [60, 44, 20], [40, 46, 54], [100, 36, 50], [30, 44, 26], [26, 44, 80], [20, 20, 22], [70, 44, 24], [22, 36, 28],
    [214, 206, 186], [18, 18, 20], [30, 54, 38], [16, 16, 18], [206, 204, 190], [92, 24, 22], [34, 62, 34], [46, 46, 50],
];

/// Faixa da tabuleta e o que cada ramo põe na vitrine.
const RAMOS: [(usize, Generos); 12] = [
    (8, Generos::Paes),
    (9, Generos::Garrafas),
    (10, Generos::Caixas),
    (11, Generos::Garrafas),
    (12, Generos::Tecidos),
    (13, Generos::Chapeus),
    (14, Generos::Livros),
    (15, Generos::Mesas),
    (16, Generos::Caixas),
    (17, Generos::Caixas),
    (18, Generos::Paes),
    (19, Generos::Mesas),
];
/// Tabuletas de porta: barbeiro, alfaiate, sapateiro, penhor, quartos, relojoeiro...
const VENDAS: [usize; 14] = [20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 6, 7];

fn tinta(faixa: usize) -> Cor {
    let [r, g, b] = FUNDOS[faixa].map(|c| c as f32 / 255.0 * 1.08);
    cor(r, g, b)
}

fn ramo(sorteio: u32) -> Loja {
    let (faixa, generos) = RAMOS[sorteio as usize % RAMOS.len()];
    let listras = [cor(0.50, 0.16, 0.16), cor(0.24, 0.40, 0.30), cor(0.20, 0.28, 0.46), cor(0.46, 0.36, 0.18)];
    let toldo = ((sorteio >> 8) % 5 < 2).then(|| (cor(0.78, 0.74, 0.62), listras[(sorteio >> 12) as usize % 4]));
    Loja { tinta: tinta(faixa), faixa, toldo, generos }
}

/// Porta de rua com tabuleta por cima: o comércio de uma porta só.
fn venda(o: &mut Obra, sorteio: u32) {
    let faixa = VENDAS[sorteio as usize % VENDAS.len()];
    let tinta = tinta(faixa);
    // Ombreiras largas: tapam a janela pintada que havia neste vão.
    for lado in [-1.0, 1.0] {
        o.caixa(v(lado * 0.93, 0.16, 0.05), v(0.26, 2.94, 0.10), PEDRA);
    }
    porta(o, 0.0, 1.3, 2.2);
    o.tabua(0.0, 3.10, 3.5, 0.66, (0.02, 0.10), tinta);
    o.letreiro(0.0, 3.14, 3.4, 0.58, 0.112, faixa);
    o.detalhe(|o| o.tabua(0.0, 3.76, 3.6, 0.05, (0.02, 0.17), tom(tinta, 0.7)));
    match (sorteio >> 8) % 4 {
        0 => barril(o, -1.9, 0.5),
        1 => lanterna(o, 1.5),
        2 => {
            // A placa que balança sobre a calçada, de través para quem vem pela rua.
            o.caixa(v(-1.45, 3.0, 0.5), v(0.05, 0.05, 1.0), FERRO);
            o.tabua(-1.45, 2.25, 0.06, 0.66, (0.42, 1.0), tinta);
        }
        _ => {}
    }
}

fn erguer_ponto(o: &mut Obra, p: &Ponto) {
    o.mudar(p.centro, p.rumo, p.largo, p.alto);
    match p.tipo {
        Tipo::Loja => loja(o, &ramo(p.sorteio)),
        Tipo::Venda => venda(o, p.sorteio),
        Tipo::Portao => portao_de_patio(o),
    }
}

/// Onde a cidade é mais movimentada: os lugares de comércio do romance e as ruas em volta.
fn focos(mapa: &Mapa) -> Vec<(Vec2, f32)> {
    let raios = [
        ("siennaia", 330.0),
        ("sadovaia", 260.0),
        ("stoliarny", 200.0),
        ("taberna", 180.0),
        ("palais", 200.0),
        ("nievski", 380.0),
        ("vozniessienski", 260.0),
        ("knop", 220.0),
        ("loja_inglesa", 220.0),
        ("dussot", 220.0),
        ("cinco_esquinas", 220.0),
        ("grande_avenida", 260.0),
        ("beco_k", 150.0),
        ("tairov", 150.0),
        ("ponte_kokushkin", 180.0),
    ];
    let mut focos = Vec::new();
    for (id, raio) in raios {
        let Some(lugar) = mapa.lugar(id) else { continue };
        focos.push((lugar.alvo, raio));
        focos.push((lugar.vista, raio));
    }
    focos
}

/// De 0 (rua quieta) a 1 (no meio do comércio).
fn movimento(focos: &[(Vec2, f32)], p: Vec2) -> f32 {
    focos.iter().map(|&(centro, raio)| (1.0 - p.distance(centro) / raio).clamp(0.0, 1.0)).fold(0.0, f32::max).sqrt()
}

/// Sorteia o comércio das paredes de um prédio que dão para a rua. Cada ponto fica no eixo
/// de um vão de janela, para a frente cobrir janelas inteiras e não cortar nenhuma ao meio.
fn pontos_do_predio(mapa: &Mapa, colisao: &Colisao, focos: &[(Vec2, f32)], ocupados: &[(Vec2, f32)], predio: &Predio, saida: &mut Vec<Ponto>) {
    // Cortiços e casas do centro; madeira, palácios e muralhas ficam como estão.
    if predio.estilo > 1 || predio.andares < 2 {
        return;
    }
    let Some(anel) = predio.forma.first().filter(|anel| anel.len() >= 3) else { return };
    let (_, _, vao) = medidas(predio.estilo);
    let sinal = if area_assinada(anel) > 0.0 { 1.0 } else { -1.0 };
    let mut portoes = 0;
    for k in 0..anel.len() {
        let (a, b) = (anel[k], anel[(k + 1) % anel.len()]);
        let comprimento = a.distance(b);
        if comprimento < 5.4 {
            continue;
        }
        let t = (b - a) / comprimento;
        let fora = -t.perp() * sinal;
        let meio = a.midpoint(b);
        // Só parede que dá para a rua, não para o pátio.
        if mapa.rua_perto(meio + fora * 5.0).0 > 18.0 {
            continue;
        }
        let vaos = (comprimento / vao).round().max(1.0);
        let w = comprimento / vaos;
        let largo = w / VAO;
        if !(0.85..=1.25).contains(&largo) {
            continue;
        }
        let agito = movimento(focos, meio);
        let (p_loja, p_venda) = (0.05 + 0.30 * agito, 0.08 + 0.17 * agito);
        let mut sorte = Sorte::nova(((meio.x * 13.7).to_bits() as u64) << 32 | (meio.y * 7.3).to_bits() as u64);
        let mut livre = 0.5;
        let mut j = 0;
        while (j as f32) < vaos {
            let s = (j as f32 + 0.5) * w;
            j += 1;
            if s < livre {
                continue;
            }
            let r = sorte.entre(0.0, 1.0);
            let tipo = if r < p_loja {
                Tipo::Loja
            } else if r < p_loja + p_venda {
                Tipo::Venda
            } else if r < p_loja + p_venda + 0.04 && portoes == 0 && predio.forma.len() > 1 {
                Tipo::Portao
            } else {
                continue;
            };
            // Meia largura que o ponto toma da parede, com a lanterna e o barril, e o
            // quanto a frente estica neste prédio (os térreos do centro são mais altos).
            let (reserva, largo, alto) = match (tipo, predio.estilo) {
                (Tipo::Loja, 1) => (4.55 * largo, largo, 1.06),
                (Tipo::Loja, _) => (4.55 * largo, largo, 1.0),
                (Tipo::Venda, 1) => (2.3, 1.0, 1.15),
                (Tipo::Venda, _) => (2.3, 1.0, 1.0),
                (Tipo::Portao, 1) => (2.75 * largo, largo, 1.08),
                (Tipo::Portao, _) => (2.75 * largo, largo, 1.0),
            };
            if s - reserva < livre || s + reserva > comprimento - 0.5 {
                continue;
            }
            let centro = a + t * s;
            // Com espaço aberto na frente: nem vão estreito entre dois prédios, nem beira d'água.
            if !colisao.livre(centro + fora * 3.2, 2.6) || !colisao.livre(centro + fora * 7.0, 2.0) {
                continue;
            }
            if ocupados.iter().any(|(c, largura)| c.distance(centro) < reserva + largura * 0.5 + 1.0) {
                continue;
            }
            saida.push(Ponto { centro, rumo: -fora.perp(), largo, alto, tipo, sorteio: sorte.proximo() });
            portoes += usize::from(tipo == Tipo::Portao);
            livre = s + reserva + 0.3;
        }
    }
}

/// Sorteia o comércio da cidade inteira e já entrega as barreiras à colisão: a frente de
/// loja tranca o passo mesmo antes de a malha dela existir.
pub(super) fn levantar(mapa: &Mapa, colisao: &mut Colisao, moldes: &Moldes, ocupados: &[(Vec2, f32)]) -> Comercio {
    let focos = focos(mapa);
    let mut chaves: Vec<IVec2> = mapa.blocos.keys().copied().collect();
    chaves.sort_by_key(|c| (c.x, c.y));
    let mut pontos = HashMap::new();
    for chave in chaves {
        let mut do_bloco = Vec::new();
        for predio in &mapa.blocos[&chave].predios {
            pontos_do_predio(mapa, colisao, &focos, ocupados, predio, &mut do_bloco);
        }
        if !do_bloco.is_empty() {
            pontos.insert(chave, do_bloco);
        }
    }
    let mut barreiras = Obra::em(moldes, Vec3::ZERO, Parte::Barreiras);
    let mut quantos = [0; 3];
    for p in pontos.values().flatten() {
        erguer_ponto(&mut barreiras, p);
        quantos[p.tipo as usize] += 1;
    }
    barreiras.trancar(colisao);
    info!("comércio de rua: {} lojas, {} portas com tabuleta e {} portões em {} blocos", quantos[0], quantos[1], quantos[2], pontos.len());
    Comercio { pontos, montados: HashMap::new() }
}

/// Monta o comércio dos blocos perto do jogador (um bloco por quadro) e desfaz o dos que
/// ficaram para trás.
pub(super) fn montar(
    mut commands: Commands,
    camera: Single<&Transform, With<Camera3d>>,
    mut comercio: ResMut<Comercio>,
    moldes: Res<Moldes>,
    materiais: Res<Materiais>,
    mut malhas: ResMut<Assets<Mesh>>,
) {
    let olho = camera.translation.xz();
    let meio = |chave: IVec2| (chave.as_vec2() + 0.5) * BLOCO;
    let comercio = &mut *comercio;
    comercio.montados.retain(|&chave, &mut pai| {
        let fica = meio(chave).distance(olho) <= DESFAZ;
        if !fica {
            commands.entity(pai).despawn();
        }
        fica
    });
    let falta = comercio
        .pontos
        .keys()
        .filter(|chave| !comercio.montados.contains_key(*chave) && meio(**chave).distance(olho) <= MONTA)
        .min_by(|a, b| meio(**a).distance(olho).total_cmp(&meio(**b).distance(olho)))
        .copied();
    let Some(chave) = falta else { return };
    let pai = commands.spawn((Transform::default(), Visibility::default())).id();
    let centro = meio(chave);
    let mut casco = Obra::em(&moldes, Vec3::new(centro.x, 0.0, centro.y), Parte::Casco);
    for p in &comercio.pontos[&chave] {
        erguer_ponto(&mut casco, p);
        // O miúdo de cada ponto é uma entidade à parte, com o seu próprio alcance.
        let mut miudo = Obra::em(&moldes, Vec3::new(p.centro.x, 0.0, p.centro.y), Parte::Miudo);
        erguer_ponto(&mut miudo, p);
        miudo.soltar(&mut commands, &mut malhas, &materiais, &Solta { pai: Some(pai), sombra: false, ate: Some(MIUDO_ATE) });
    }
    casco.soltar(&mut commands, &mut malhas, &materiais, &Solta { pai: Some(pai), sombra: false, ate: None });
    comercio.montados.insert(chave, pai);
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_comercio_sai_sempre_igual_e_cabe_nas_paredes() {
        let mapa = Mapa::carregar().expect("mapa");
        let colisao = Colisao::nova(&mapa);
        let focos = focos(&mapa);
        let sortear = || {
            let mut todos = Vec::new();
            let mut chaves: Vec<IVec2> = mapa.blocos.keys().copied().collect();
            chaves.sort_by_key(|c| (c.x, c.y));
            for chave in chaves {
                for predio in &mapa.blocos[&chave].predios {
                    pontos_do_predio(&mapa, &colisao, &focos, &[], predio, &mut todos);
                }
            }
            todos
        };
        let (um, outro) = (sortear(), sortear());
        assert!(um.len() > 200, "a cidade tem comércio: {}", um.len());
        assert_eq!(um.len(), outro.len());
        assert!(um.iter().zip(&outro).all(|(a, b)| a.centro == b.centro && a.sorteio == b.sorteio && a.tipo == b.tipo));
        for p in &um {
            assert!((0.85..=1.25).contains(&p.largo) && (1.0..=1.15).contains(&p.alto));
            // A frente dá para espaço livre, não para dentro de outro prédio.
            assert!(colisao.livre(p.centro + p.rumo.perp() * 3.2, 2.0), "ponto {:?} sem rua na frente", p.centro);
        }
    }
}
