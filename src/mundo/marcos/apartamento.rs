//! O quarto andar da velha, por dentro: o patamar da escada, o apartamento vazio dos pintores
//! e os quatro cômodos dela. Fica montado dentro do próprio prédio do mapa, atrás do portão, e
//! só se chega a ele pela cena do crime (`jogo/crime.rs`), que conhece a [`Planta`].
//!
//! As medidas são em metros a partir do meio do portão: `u` ao longo da fachada, `w` para
//! dentro do prédio. O jogo não tem escadas, e o quarto andar fica no rés do chão: quem sobe
//! atravessa um escuro de meio segundo.

use bevy::prelude::*;

use super::{Forma, Obra, Parte, Solta, v};
use crate::mundo::{
    cidade::Materiais,
    malha::{Cor, Moldes, cor, tom},
    mapa::Colisao,
};

/// Pé-direito.
pub const ALTO: f32 = 2.75;
const GROSSA: f32 = 0.2;
/// Altura do vão das portas.
const VERGA: f32 = 2.05;
/// Até onde o apartamento é desenhado: de mais longe o prédio o esconde de qualquer jeito.
const VISTO_ATE: f32 = 70.0;

/// Onde se chega ao subir, e de onde se desce.
pub const CHEGADA: Vec2 = Vec2::new(3.6, 1.7);
/// O vão da porta da velha: as duas ombreiras, na parede entre o patamar e a antessala.
pub const PORTA: [Vec2; 2] = [Vec2::new(10.05, 2.7), Vec2::new(11.25, 2.7)];
/// A porta do apartamento vazio, no mesmo patamar.
const VAZIO: (f32, f32) = (5.35, 6.65);
/// Onde ela para ao abrir, e onde fica de costas, junto à janela.
pub const LIMIAR: Vec2 = Vec2::new(10.65, 3.75);
pub const JANELA: Vec2 = Vec2::new(10.5, 9.7);
/// As duas janelas da saleta, no meio da vidraça: (u, w).
pub const VIDRACAS: [Vec2; 2] = [Vec2::new(10.5, 10.39), Vec2::new(12.9, 10.39)];
/// A lamparina diante dos ícones.
pub const LAMPARINA: Vec2 = Vec2::new(14.1, 5.3);
/// Onde se mexe em cada coisa: a cômoda, o baú debaixo da cama, o balde da cozinha.
pub const COMODA: Vec2 = Vec2::new(17.45, 6.0);
pub const BAU: Vec2 = Vec2::new(16.3, 9.0);
pub const BALDE: Vec2 = Vec2::new(13.6, 4.45);
/// Onde Lizavieta para, com a trouxa nos braços.
pub const MEIO_DA_SALA: Vec2 = Vec2::new(10.9, 6.2);

/// Onde o apartamento está no mundo.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Planta {
    /// O meio do portão, na fachada.
    pub centro: Vec2,
    /// Ao longo da fachada; a perpendicular aponta para a rua.
    pub rumo: Vec2,
    /// A porta da velha na colisão ([`Colisao::abrir`]).
    pub porta: u32,
}

impl Planta {
    /// De (u, w) para o mapa.
    pub fn mundo(&self, p: Vec2) -> Vec2 {
        self.centro + self.rumo * p.x - self.rumo.perp() * p.y
    }

    /// Do mapa para (u, w).
    pub fn local(&self, m: Vec2) -> Vec2 {
        let d = m - self.centro;
        Vec2::new(d.dot(self.rumo), -d.dot(self.rumo.perp()))
    }

    /// Um ponto do apartamento a `y` metros do chão.
    pub fn ponto(&self, p: Vec2, y: f32) -> Vec3 {
        let m = self.mundo(p);
        Vec3::new(m.x, y, m.y)
    }

    /// Na calçada, diante do portão.
    pub fn rua(&self) -> Vec2 {
        self.centro + self.rumo.perp() * 2.4
    }

    /// O giro que vira um corpo (que anda para -z) para a direção `d`, dada em (u, w).
    pub fn giro(&self, d: Vec2) -> f32 {
        let m = self.rumo * d.x - self.rumo.perp() * d.y;
        f32::atan2(-m.x, -m.y)
    }
}

/// Parede ao longo de `u` (em `w` fixo) ou ao longo de `w` (em `u` fixo), com vãos de porta.
fn parede(o: &mut Obra, ao_longo_de_u: bool, fixo: f32, de: f32, ate: f32, vaos: &[(f32, f32)], c: Cor) {
    let trecho = |o: &mut Obra, a: f32, b: f32, base: f32, altura: f32, barra: bool| {
        if b - a < 0.01 {
            return;
        }
        let (meio, comprimento) = ((a + b) * 0.5, b - a);
        let (pos, tamanho, centro, metade) = if ao_longo_de_u {
            (v(meio, base, -fixo), v(comprimento, altura, GROSSA), Vec2::new(meio, -fixo), Vec2::new(comprimento * 0.5, GROSSA * 0.5))
        } else {
            (v(fixo, base, -meio), v(GROSSA, altura, comprimento), Vec2::new(fixo, -meio), Vec2::new(GROSSA * 0.5, comprimento * 0.5))
        };
        o.caixa(pos, tamanho, c);
        if barra {
            o.barrar(centro, metade);
        }
    };
    let mut inicio = de;
    for &(a, b) in vaos {
        trecho(o, inicio, a, 0.0, ALTO, true);
        trecho(o, a, b, VERGA, ALTO - VERGA, false);
        inicio = b;
    }
    trecho(o, inicio, ate, 0.0, ALTO, true);
}

/// Móvel em caixa, com o meio da base em (u, w), que barra o caminho.
fn movel(o: &mut Obra, u: f32, w: f32, tamanho: Vec3, c: Cor) {
    o.caixa(v(u, 0.02, -w), tamanho, c);
    o.barrar(Vec2::new(u, -w), Vec2::new(tamanho.x * 0.5, tamanho.z * 0.5));
}

fn construir(o: &mut Obra) {
    let corredor = cor(0.40, 0.42, 0.36);
    let amarelo = cor(0.74, 0.62, 0.27);
    let caiado = cor(0.80, 0.79, 0.74);
    let (lenho, escuro, pano) = (cor(0.26, 0.16, 0.10), cor(0.05, 0.05, 0.06), cor(0.78, 0.76, 0.70));

    // Soalho e teto de tudo.
    o.tabua(9.7, -0.08, 17.2, 0.10, (-10.7, -0.5), cor(0.46, 0.34, 0.22));
    o.caixa(v(9.7, ALTO, -5.6), v(17.4, 0.25, 10.4), cor(0.60, 0.58, 0.53));

    // A caixa da escada: os degraus descem para o escuro, de onde ele veio.
    for k in 0..6 {
        let topo = -0.18 * (k + 1) as f32;
        o.caixa(v(2.39 - 0.22 * k as f32, -1.6, -1.7), v(0.22, 1.6 + topo, 1.8), tom(corredor, 0.55));
    }
    o.caixa(v(1.1, -1.6, -1.7), v(GROSSA, ALTO + 1.6, 2.2), escuro);
    for w in [0.7, 2.7] {
        o.caixa(v(1.8, -1.6, -w), v(1.4, ALTO + 1.6, GROSSA), escuro);
    }
    o.barrar(Vec2::new(2.42, -1.7), Vec2::new(0.08, 0.95));
    // Corrimão de ferro na boca da escada.
    o.caixa(v(2.55, 0.9, -0.95), v(0.05, 0.05, 0.3), escuro);
    o.caixa(v(2.55, 0.0, -0.85), v(0.05, 0.95, 0.05), escuro);

    // O casco: frente, fundo e as duas pontas.
    parede(o, true, 0.7, 2.5, 18.2, &[], corredor);
    parede(o, false, 2.5, 2.7, 7.2, &[], caiado);
    parede(o, false, 18.1, 0.6, 10.6, &[], amarelo);
    parede(o, true, 10.5, 8.8, 18.2, &[], amarelo);
    // A parede do patamar, com a porta dos pintores e a da velha; o patamar acaba em 12,5.
    parede(o, true, 2.7, 2.5, 18.2, &[VAZIO, (PORTA[0].x, PORTA[1].x)], corredor);
    parede(o, false, 12.5, 0.6, 2.7, &[], corredor);
    // O apartamento vazio: caiado de fresco.
    parede(o, true, 7.1, 2.5, 8.2, &[], caiado);
    parede(o, false, 8.1, 2.7, 7.2, &[], caiado);
    // O apartamento dela: a antessala escura, a cozinha, a saleta amarela e o quarto.
    parede(o, false, 8.9, 2.7, 10.6, &[], amarelo);
    parede(o, true, 4.9, 8.9, 18.2, &[(9.95, 11.35)], amarelo);
    parede(o, false, 12.5, 2.8, 4.9, &[(3.2, 4.45)], corredor);
    parede(o, false, 14.5, 4.9, 10.6, &[(6.25, 7.55)], amarelo);

    // Patamar: as ombreiras das duas portas e o puxador da sineta.
    for (a, b) in [VAZIO, (PORTA[0].x, PORTA[1].x)] {
        for u in [a - 0.04, b + 0.04] {
            o.tabua(u, 0.0, 0.09, VERGA, (-2.82, -2.58), lenho);
        }
        o.tabua((a + b) * 0.5, VERGA, b - a + 0.26, 0.09, (-2.82, -2.58), lenho);
    }
    o.dourada(Forma::Cubo, v(11.52, 1.28, -2.57), v(0.04, 0.14, 0.04));
    o.caixa(v(11.52, 1.42, -2.585), v(0.02, 0.9, 0.02), escuro);
    // A porta dos pintores ficou escancarada para dentro.
    o.tabua(5.47, 0.02, 0.05, VERGA - 0.04, (-3.76, -2.8), tom(lenho, 1.2));

    // O apartamento vazio: escada de pintor, baldes de cal, tábuas e panos no chão.
    for lado in [-0.22, 0.22] {
        o.girada(Forma::Cubo, v(3.2, 0.0, -6.4 + lado), v(0.05, 2.3, 0.05), Quat::from_rotation_z(-0.26), lenho);
    }
    o.detalhe(|o| {
        for k in 0..6 {
            let y = 0.3 + 0.34 * k as f32;
            o.caixa(v(3.2 + y * 0.268, y, -6.4), v(0.03, 0.03, 0.48), lenho);
        }
    });
    for (u, w) in [(7.2, 3.5), (7.5, 3.95), (4.4, 6.3)] {
        o.coluna(v(u, 0.02, -w), 0.15, 0.28, cor(0.34, 0.33, 0.31));
        o.coluna(v(u, 0.27, -w), 0.13, 0.02, caiado);
    }
    o.caixa(v(5.6, 0.02, -5.4), v(2.4, 0.015, 1.6), tom(pano, 0.8));
    o.tabua(6.6, 0.03, 2.2, 0.04, (-6.75, -6.5), tom(lenho, 1.4));

    // Antessala: uma arca e o cabide.
    movel(o, 9.35, 4.35, v(0.6, 0.5, 0.9), tom(lenho, 0.8));
    o.tabua(9.02, 1.55, 0.04, 0.10, (-4.2, -3.2), lenho);
    o.caixa(v(9.12, 0.9, -3.5), v(0.14, 0.75, 0.4), cor(0.16, 0.14, 0.13));

    // Saleta: o sofá de espaldar, a mesa oval, as cadeiras, as janelas com gerânios e cortinas
    // de musselina, e no canto os ícones com a lamparina.
    movel(o, 9.45, 7.6, v(0.7, 0.44, 2.0), cor(0.30, 0.20, 0.13));
    o.caixa(v(9.12, 0.02, -7.6), v(0.12, 0.98, 2.0), cor(0.26, 0.17, 0.11));
    o.coluna(v(12.7, 0.02, -6.5), 0.07, 0.70, lenho);
    o.peca(Forma::Cilindro, v(12.7, 0.72, -6.5), v(1.15, 0.05, 0.85), tom(lenho, 1.25));
    o.barrar(Vec2::new(12.7, -6.5), Vec2::new(0.45, 0.35));
    for (u, w) in [(12.7, 7.35), (13.6, 6.5)] {
        o.caixa(v(u, 0.02, -w), v(0.42, 0.45, 0.42), tom(lenho, 0.9));
        o.caixa(v(u + if w > 7.0 { 0.0 } else { 0.19 }, 0.47, -w - if w > 7.0 { 0.19 } else { 0.0 }), v(if w > 7.0 { 0.42 } else { 0.04 }, 0.5, if w > 7.0 { 0.04 } else { 0.42 }), tom(lenho, 0.9));
    }
    for janela in VIDRACAS {
        let u = janela.x;
        // Caixilho, travessas, peitoril e as duas cortinas.
        for du in [-0.56, 0.56] {
            o.tabua(u + du, 0.9, 0.08, 1.56, (-10.42, -10.34), caiado);
            o.caixa(v(u + du * 1.25, 0.6, -10.33), v(0.28, 1.95, 0.03), pano);
        }
        for y in [0.9, 1.62, 2.42] {
            o.tabua(u, y, 1.2, 0.06, (-10.42, -10.34), caiado);
        }
        o.tabua(u, 0.9, 0.05, 1.56, (-10.42, -10.35), caiado);
        o.tabua(u, 0.84, 1.36, 0.05, (-10.42, -10.16), caiado);
        o.detalhe(|o| {
            for du in [-0.38, 0.36] {
                o.coluna(v(u + du, 0.89, -10.26), 0.07, 0.12, cor(0.52, 0.27, 0.18));
                o.peca(Forma::Esfera, v(u + du, 1.12, -10.26), v(0.24, 0.22, 0.20), cor(0.20, 0.36, 0.16));
                o.peca(Forma::Esfera, v(u + du + 0.04, 1.22, -10.24), v(0.09, 0.08, 0.09), cor(0.72, 0.16, 0.14));
            }
        });
    }
    o.tabua(14.2, 1.5, 0.5, 0.04, (-5.32, -5.0), lenho);
    o.dourada(Forma::Cubo, v(14.22, 1.56, -5.06), v(0.30, 0.38, 0.03));
    o.dourada(Forma::Cubo, v(13.9, 1.56, -5.06), v(0.18, 0.24, 0.03));

    // Quarto: a cama alta e limpa, o baú debaixo dela, a cômoda e mais ícones.
    movel(o, 16.9, 9.85, v(1.9, 0.5, 1.0), tom(lenho, 0.9));
    o.caixa(v(16.9, 0.52, -9.85), v(1.86, 0.16, 0.96), pano);
    o.caixa(v(17.6, 0.68, -9.85), v(0.42, 0.14, 0.7), pano);
    o.caixa(v(16.3, 0.02, -9.28), v(0.85, 0.34, 0.5), cor(0.42, 0.10, 0.09));
    o.detalhe(|o| {
        for du in [-0.34, 0.0, 0.34] {
            o.dourada(Forma::Cubo, v(16.3 + du, 0.16, -9.02), v(0.03, 0.03, 0.01));
        }
    });
    movel(o, 17.75, 6.0, v(0.5, 1.0, 1.1), tom(lenho, 1.1));
    o.detalhe(|o| {
        for y in [0.3, 0.55, 0.8] {
            o.caixa(v(17.49, y, -6.0), v(0.01, 0.02, 1.0), escuro);
        }
    });
    o.dourada(Forma::Cubo, v(17.96, 1.5, -7.6), v(0.03, 0.34, 0.26));

    // Cozinha: o fogão de tijolo caiado, a mesa e o balde com um resto de sabão.
    movel(o, 17.3, 3.8, v(1.3, 1.5, 1.7), caiado);
    o.caixa(v(16.64, 0.5, -3.8), v(0.02, 0.45, 0.5), escuro);
    movel(o, 15.3, 3.1, v(1.0, 0.74, 0.55), tom(lenho, 1.2));
    o.coluna(v(BALDE.x, 0.02, -BALDE.y - 0.12), 0.17, 0.30, cor(0.30, 0.24, 0.17));
    o.coluna(v(BALDE.x, 0.28, -BALDE.y - 0.12), 0.15, 0.02, cor(0.16, 0.20, 0.22));
    o.caixa(v(BALDE.x + 0.4, 0.02, -BALDE.y - 0.1), v(0.12, 0.05, 0.08), cor(0.72, 0.66, 0.45));
}

/// Monta o apartamento atrás da fachada em `centro`, e conta onde ficou.
pub(super) fn erguer(commands: &mut Commands, malhas: &mut Assets<Mesh>, materiais: &Materiais, colisao: &mut Colisao, moldes: &Moldes, centro: Vec2, rumo: Vec2) {
    // As malhas penduram-se no meio do portão: é de lá que se mede a distância até onde aparecem.
    let mut obra = Obra::em(moldes, Vec3::new(centro.x, 0.0, centro.y), Parte::Tudo);
    obra.mudar(centro, rumo, 1.0, 1.0);
    construir(&mut obra);
    obra.trancar(colisao);
    obra.soltar(commands, malhas, materiais, &Solta { pai: None, sombra: true, ate: Some(VISTO_ATE) });
    let mut planta = Planta { centro, rumo, porta: 0 };
    planta.porta = colisao.porta(planta.mundo(PORTA[0]), planta.mundo(PORTA[1]));
    commands.insert_resource(planta);
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_planta_vai_e_volta() {
        let planta = Planta { centro: Vec2::new(-389.0, 153.2), rumo: Vec2::new(0.034, -0.9994).normalize(), porta: 0 };
        for p in [CHEGADA, LIMIAR, JANELA, COMODA, BAU, BALDE, MEIO_DA_SALA] {
            assert!(planta.local(planta.mundo(p)).distance(p) < 1e-3);
        }
        // Para dentro do prédio é contra a rua.
        assert!((planta.mundo(Vec2::new(0.0, 5.0)) - planta.centro).dot(planta.rumo.perp()) < -4.9);
        assert!((planta.rua() - planta.centro).dot(planta.rumo.perp()) > 2.0);
        // Quem olha de (u, w) para +w vira as costas para a rua.
        let giro = planta.giro(Vec2::Y);
        let frente = Quat::from_rotation_y(giro) * Vec3::NEG_Z;
        assert!(frente.xz().dot(-planta.rumo.perp()) > 0.99, "{frente}");
    }

    #[test]
    fn o_apartamento_cabe_dentro_do_predio_da_velha() {
        let mapa = crate::mundo::mapa::Mapa::carregar().unwrap();
        let colisao = Colisao::nova(&mapa);
        let (centro, rumo) = super::super::fachada(&mapa, &colisao, "velha", 4.6).expect("a velha tem fachada");
        let planta = Planta { centro, rumo, porta: 0 };
        // Nenhuma parede do mapa corta o apartamento: as linhas de uma grade de meio em meio
        // metro, nos dois sentidos, passam livres da caixa da escada ao fundo do quarto.
        let (u, w) = ((1.0_f32, 18.3_f32), (0.45_f32, 10.75_f32));
        let mut k = 0.0;
        while w.0 + k <= w.1 {
            assert!(!colisao.tapada(planta.mundo(Vec2::new(u.0, w.0 + k)), planta.mundo(Vec2::new(u.1, w.0 + k))), "parede do mapa a {k} m da frente");
            k += 0.5;
        }
        let mut k = 0.0;
        while u.0 + k <= u.1 {
            assert!(!colisao.tapada(planta.mundo(Vec2::new(u.0 + k, w.0)), planta.mundo(Vec2::new(u.0 + k, w.1))), "parede do mapa a {k} m da escada");
            k += 0.5;
        }
        // E fica do lado de dentro: entre a calçada e a chegada há a parede da fachada.
        assert!(colisao.tapada(planta.rua(), planta.mundo(CHEGADA)));
    }
}
