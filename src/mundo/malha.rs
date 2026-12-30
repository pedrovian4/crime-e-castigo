//! Montagem de malhas com cor por vértice: prédios, chão, árvores e monumentos saem daqui.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use earcut::Earcut;

use crate::mundo::mapa::Poligono;

pub type Cor = [f32; 4];

/// De 0 a 1 entre `a` e `b`, com entrada e saída suaves.
pub fn suave(a: f32, b: f32, x: f32) -> f32 {
    amaciar((x - a) / (b - a))
}

/// De 0 a 1, com entrada e saída suaves.
pub fn amaciar(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub const BRANCO: Cor = [1.0; 4];
/// UV de superfície sem janelas. Nas fachadas a UV conta vãos e andares; valores
/// muito negativos avisam o shader de que ali é só parede.
pub const LISO: [f32; 2] = [-9.0, -9.0];

pub fn cor(r: f32, g: f32, b: f32) -> Cor {
    let l = Color::srgb(r, g, b).to_linear();
    [l.red, l.green, l.blue, 1.0]
}

pub fn tom(c: Cor, f: f32) -> Cor {
    [c[0] * f, c[1] * f, c[2] * f, c[3]]
}

pub fn v3(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

/// Forma básica com a base em y = 0 e 1 m de lado, pronta para ser esticada e copiada.
pub struct Molde {
    pontos: Vec<(Vec3, Vec3)>,
    indices: Vec<u32>,
}

impl Molde {
    pub fn de(malha: &Mesh, subir: f32) -> Self {
        let ler = |valores: Option<&bevy::mesh::VertexAttributeValues>| {
            valores.and_then(|v| v.as_float3()).unwrap_or_default().iter().map(|&p| Vec3::from(p)).collect::<Vec<_>>()
        };
        let pos = ler(malha.attribute(Mesh::ATTRIBUTE_POSITION));
        let normal = ler(malha.attribute(Mesh::ATTRIBUTE_NORMAL));
        Self {
            pontos: pos.into_iter().map(|p| p + Vec3::Y * subir).zip(normal).collect(),
            indices: malha.indices().map(|i| i.iter().map(|x| x as u32).collect()).unwrap_or_default(),
        }
    }
}

#[derive(Resource)]
pub struct Moldes {
    pub cubo: Molde,
    pub cilindro: Molde,
    pub cone: Molde,
    /// Centrada na origem.
    pub esfera: Molde,
    /// Esfera de poucos lados, para pedras e volumes pequenos.
    pub copa: Molde,
    /// Esfera média, que depois de amassada vira um tufo de folhas.
    pub tufo: Molde,
    pub olho: Molde,
}

impl Moldes {
    pub fn novos() -> Self {
        Self {
            cubo: Molde::de(&Mesh::from(Cuboid::new(1.0, 1.0, 1.0)), 0.5),
            cilindro: Molde::de(&Mesh::from(Cylinder::new(0.5, 1.0).mesh().resolution(12)), 0.5),
            cone: Molde::de(&Mesh::from(Cone { radius: 0.5, height: 1.0 }.mesh().resolution(12)), 0.5),
            esfera: Molde::de(&Sphere::new(0.5).mesh().uv(20, 12), 0.0),
            copa: Molde::de(&Sphere::new(0.5).mesh().uv(7, 5), 0.0),
            tufo: Molde::de(&Sphere::new(0.5).mesh().uv(11, 7), 0.0),
            olho: Molde::de(&Sphere::new(0.5).mesh().uv(10, 6), 0.0),
        }
    }
}

/// Seção de um corpo: altura no eixo, meia largura, meia profundidade e avanço do centro.
#[derive(Clone, Copy)]
pub struct Secao {
    pub y: f32,
    pub rx: f32,
    pub rz: f32,
    pub dz: f32,
}

pub const fn secao(y: f32, rx: f32, rz: f32, dz: f32) -> Secao {
    Secao { y, rx, rz, dz }
}

#[derive(Default)]
pub struct Construtor {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    cor: Vec<Cor>,
    indices: Vec<u32>,
    corte: Earcut<f32>,
}

impl Construtor {
    pub fn vazio(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn vertices(&self) -> usize {
        self.pos.len()
    }

    /// Desloca a malha inteira: serve para montar em coordenadas do mundo uma peça cuja
    /// entidade fica noutro ponto.
    pub fn deslocar(&mut self, por: Vec3) {
        for p in &mut self.pos {
            *p = (Vec3::from_array(*p) + por).to_array();
        }
    }

    /// Estica ou encolhe, em relação a `centro`, os vértices criados a partir de `inicio`.
    /// `fator` recebe a posição de cada um; serve para tirar a cara de esfera das copas.
    pub fn amassar(&mut self, inicio: usize, centro: Vec3, fator: impl Fn(Vec3) -> f32) {
        for p in &mut self.pos[inicio..] {
            let v = Vec3::from(*p);
            *p = (centro + (v - centro) * fator(v)).to_array();
        }
    }

    /// Troca a UV dos vértices criados desde `inicio`; a função recebe a ordem de criação.
    pub fn uv_desde(&mut self, inicio: usize, uv: impl Fn(usize) -> [f32; 2]) {
        for (k, lugar) in self.uv[inicio..].iter_mut().enumerate() {
            *lugar = uv(k);
        }
    }

    /// Cartão de dois lados com normal e cor próprias em cada canto (folhagem).
    pub fn cartao(&mut self, c: [Vec3; 4], uv: [[f32; 2]; 4], normais: [Vec3; 4], cores: [Cor; 4]) {
        let base = self.pos.len() as u32;
        self.pos.extend(c.map(|p| p.to_array()));
        self.normal.extend(normais.map(|n| n.normalize_or(Vec3::Y).to_array()));
        self.uv.extend(uv);
        self.cor.extend(cores);
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    /// `c[0]` e `c[1]` recebem a cor `baixo`; `c[2]` e `c[3]`, a cor `cima`.
    /// A face fica virada para o lado de `fora`, seja qual for a ordem dos cantos.
    pub fn quad(&mut self, c: [Vec3; 4], uv: [[f32; 2]; 4], baixo: Cor, cima: Cor, fora: Vec3) {
        let base = self.pos.len() as u32;
        let mut n = (c[1] - c[0]).cross(c[3] - c[0]).normalize_or_zero();
        let virar = n.dot(fora) < 0.0;
        if virar {
            n = -n;
        }
        self.pos.extend(c.map(|p| p.to_array()));
        self.normal.extend([n.to_array(); 4]);
        self.uv.extend(uv);
        self.cor.extend([baixo, baixo, cima, cima]);
        let ordem = if virar { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] };
        self.indices.extend(ordem.map(|i| base + i));
    }

    /// Polígono horizontal com buracos, virado para cima.
    pub fn poligono(&mut self, p: &Poligono, y: f32, escala_uv: f32, cor: Cor) {
        let base = self.pos.len() as u32;
        let mut furos = Vec::new();
        let mut pontos = Vec::new();
        for (i, anel) in p.iter().enumerate() {
            if i > 0 {
                furos.push(pontos.len() as u32);
            }
            pontos.extend(anel.iter().map(|v| [v.x, v.y]));
        }
        let mut triangulos: Vec<u32> = Vec::new();
        self.corte.earcut(pontos.iter().copied(), &furos, &mut triangulos);
        for v in &pontos {
            self.pos.push([v[0], y, v[1]]);
            self.normal.push([0.0, 1.0, 0.0]);
            self.uv.push([v[0] / escala_uv, v[1] / escala_uv]);
            self.cor.push(cor);
        }
        for t in triangulos.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec2::from(pontos[i as usize]));
            let para_cima = (b - a).perp_dot(c - a) < 0.0;
            let ordem = if para_cima { [t[0], t[1], t[2]] } else { [t[0], t[2], t[1]] };
            self.indices.extend(ordem.map(|i| base + i));
        }
    }

    /// Superfície de água com corrente. A malha é picada em triângulos pequenos e cada vértice
    /// leva na cor o rumo da corrente (r, g, de -1 a 1 guardado em 0 a 1), o quanto está junto
    /// da margem (b) e 1 em alfa. A corrente é o declive (`jusante`) projetado no rumo das
    /// margens em volta: acompanha o cais, vai mais forte no meio do leito e quase para onde o
    /// canal corre de través. `margens` traz também as dos pedaços vizinhos, porque o mapa
    /// corta a água em quadras e a outra margem pode ter ficado do lado de lá.
    pub fn agua(&mut self, p: &Poligono, y: f32, jusante: Vec2, margens: &[(Vec2, Vec2)]) {
        // Junto do cais a malha é miúda, para a faixa de lodo e a beira saírem lisas; no meio
        // de um rio largo os triângulos podem ser grandes.
        const ARESTAS: (f32, f32) = (3.2, 14.0);
        /// Até onde a margem pinta a água.
        const BEIRA: f32 = 7.0;
        /// Além disto a margem não manda mais na corrente.
        const ALCANCE: f32 = 40.0;
        let base = self.pos.len() as u32;
        let mut furos = Vec::new();
        let mut pontos: Vec<Vec2> = Vec::new();
        for (i, anel) in p.iter().enumerate() {
            if i > 0 {
                furos.push(pontos.len() as u32);
            }
            pontos.extend(anel.iter().copied());
        }
        if pontos.len() < 3 {
            return;
        }
        let mut triangulos: Vec<u32> = Vec::new();
        self.corte.earcut(pontos.iter().map(|v| [v.x, v.y]), &furos, &mut triangulos);

        // Só as margens que alcançam este pedaço.
        let (minimo, maximo) = pontos.iter().fold((pontos[0], pontos[0]), |(a, b), &v| (a.min(v), b.max(v)));
        let (minimo, maximo) = (minimo - ALCANCE, maximo + ALCANCE);
        let margens: Vec<(Vec2, Vec2, f32)> = margens
            .iter()
            .filter(|(a, b)| a.max(*b).cmpge(minimo).all() && a.min(*b).cmple(maximo).all())
            .map(|&(a, b)| (a, b - a, a.distance(b)))
            .filter(|m| m.2 > 1e-3)
            .collect();
        // Distância à margem mais próxima e corrente num ponto. Depende só do lugar, para dois
        // pedaços vizinhos concordarem na emenda.
        let campo = |v: Vec2| -> (f32, Vec2) {
            let mut perto = ALCANCE * ALCANCE;
            let (mut soma, mut peso) = (Vec2::ZERO, 0.0);
            for &(a, ab, comprimento) in &margens {
                let s = ((v - a).dot(ab) / (comprimento * comprimento)).clamp(0.0, 1.0);
                let d2 = v.distance_squared(a + ab * s);
                if d2 >= ALCANCE * ALCANCE {
                    continue;
                }
                perto = perto.min(d2);
                let rumo = ab / comprimento;
                let conta = comprimento.min(6.0) / ((d2 + 4.0) * (d2 + 4.0));
                soma += rumo * rumo.dot(jusante) * conta;
                peso += conta;
            }
            let d = perto.sqrt();
            let guiada = if peso > 0.0 { soma / peso } else { jusante };
            let corrente = guiada.lerp(jusante, suave(12.0, ALCANCE, d)) * (0.35 + 0.65 * suave(0.0, 6.0, d));
            (d, corrente)
        };
        let mut campos: Vec<(f32, Vec2)> = pontos.iter().map(|&v| campo(v)).collect();

        // Pica as arestas pelo meio. Quem decide é a aresta, não o triângulo: assim os dois
        // triângulos que a partilham concordam, e também os dois pedaços do mapa que se
        // encontram nela.
        let mut meios: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::new();
        let mut pilha: Vec<[u32; 3]> = triangulos.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        let mut prontos: Vec<[u32; 3]> = Vec::new();
        while let Some(t) = pilha.pop() {
            let sobra = |k: usize| {
                let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
                let lado = pontos[a].distance(pontos[b]);
                // A aresta pode passar pela faixa da margem mesmo com as pontas fora dela.
                let na_beira = campos[a].0.min(campos[b].0) - lado * 0.5 < BEIRA;
                lado - if na_beira { ARESTAS.0 } else { ARESTAS.1 }
            };
            let sobras = [sobra(0), sobra(1), sobra(2)];
            let k = (0..3).max_by(|&a, &b| sobras[a].total_cmp(&sobras[b])).unwrap_or(0);
            if sobras[k] <= 0.0 || prontos.len() + pilha.len() > 120_000 {
                prontos.push(t);
                continue;
            }
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let meio = *meios.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let v = (pontos[a as usize] + pontos[b as usize]) * 0.5;
                pontos.push(v);
                campos.push(campo(v));
                pontos.len() as u32 - 1
            });
            pilha.push([a, meio, c]);
            pilha.push([meio, b, c]);
        }

        for (&v, &(d, corrente)) in pontos.iter().zip(&campos) {
            self.pos.push([v.x, y, v.y]);
            self.normal.push([0.0, 1.0, 0.0]);
            self.uv.push([v.x, v.y]);
            self.cor.push([0.5 + 0.5 * corrente.x, 0.5 + 0.5 * corrente.y, 1.0 - suave(0.0, BEIRA, d), 1.0]);
        }
        for t in prontos {
            let [a, b, c] = t.map(|i| pontos[i as usize]);
            let para_cima = (b - a).perp_dot(c - a) < 0.0;
            let ordem = if para_cima { [t[0], t[1], t[2]] } else { [t[0], t[2], t[1]] };
            self.indices.extend(ordem.map(|i| base + i));
        }
    }

    /// Muro ao longo de uma linha. Com espessura zero vira uma lâmina de duas faces.
    pub fn muro(&mut self, linha: &[Vec2], y0: f32, y1: f32, espessura: f32, baixo: Cor, cima: Cor) {
        for par in linha.windows(2) {
            let (a, b) = (par[0], par[1]);
            let Some(dir) = (b - a).try_normalize() else { continue };
            let lado = dir.perp();
            for sinal in [-1.0, 1.0] {
                let o = lado * (sinal * espessura / 2.0);
                self.quad(
                    [v3(a + o, y0), v3(b + o, y0), v3(b + o, y1), v3(a + o, y1)],
                    [LISO; 4],
                    baixo,
                    cima,
                    v3(lado * sinal, 0.0),
                );
            }
            if espessura > 0.0 {
                let o = lado * (espessura / 2.0);
                self.quad([v3(a - o, y1), v3(b - o, y1), v3(b + o, y1), v3(a + o, y1)], [LISO; 4], cima, cima, Vec3::Y);
            }
        }
    }

    /// Copia um molde. `cor` recebe a posição no molde, para degradês e listras.
    pub fn molde(&mut self, molde: &Molde, t: Transform, cor: impl Fn(Vec3) -> Cor) {
        let base = self.pos.len() as u32;
        for &(p, n) in &molde.pontos {
            self.pos.push(t.transform_point(p).to_array());
            self.normal.push((t.rotation * (n / t.scale)).normalize_or_zero().to_array());
            self.uv.push(LISO);
            self.cor.push(cor(p));
        }
        self.indices.extend(molde.indices.iter().map(|i| base + i));
    }

    /// Corpo de seções elípticas empilhadas, com normais suaves: é assim que se modelam
    /// gente e bichos. `cor` recebe o índice da seção e a volta (0 a 1, a partir de +x;
    /// 0,25 é +z e 0,75 é -z). Pontas com raio maior que um fio ganham tampa.
    pub fn torno(&mut self, t: Transform, secoes: &[Secao], lados: usize, cor: impl Fn(usize, f32) -> Cor) {
        let base = self.pos.len() as u32;
        let (n, l) = (secoes.len(), lados as u32);
        let normal = |v: Vec3| (t.rotation * (v / t.scale)).normalize_or_zero().to_array();
        for (i, s) in secoes.iter().enumerate() {
            let (a, b) = (secoes[i.saturating_sub(1)], secoes[(i + 1).min(n - 1)]);
            for k in 0..lados {
                let volta = k as f32 / lados as f32;
                let (sen, cos) = (volta * std::f32::consts::TAU).sin_cos();
                let raio = |q: Secao| (q.rx * cos).hypot(q.rz * sen);
                let dy = b.y - a.y;
                let inclinacao = if dy.abs() > 1e-5 { (raio(b) - raio(a)) / dy } else { 0.0 };
                let chao = Vec2::new(cos * s.rz, sen * s.rx).normalize_or(Vec2::new(cos, sen));
                self.pos.push(t.transform_point(Vec3::new(s.rx * cos, s.y, s.dz + s.rz * sen)).to_array());
                self.normal.push(normal(Vec3::new(chao.x, -inclinacao, chao.y)));
                self.uv.push(LISO);
                self.cor.push(cor(i, volta));
            }
        }
        for i in 0..n as u32 - 1 {
            for k in 0..l {
                let (a, b) = (base + i * l + k, base + i * l + (k + 1) % l);
                self.triangulo(a, b, b + l);
                self.triangulo(a, b + l, a + l);
            }
        }
        for (i, sentido) in [(0, -1.0), (n - 1, 1.0)] {
            let s = secoes[i];
            if s.rx.max(s.rz) < 0.012 {
                continue;
            }
            // A tampa aponta para fora do corpo, seja qual for a ordem das seções.
            let fora = sentido * (secoes[n - 1].y - secoes[0].y).signum();
            let centro = self.pos.len() as u32;
            self.pos.push(t.transform_point(Vec3::new(0.0, s.y, s.dz)).to_array());
            self.normal.push(normal(Vec3::Y * fora));
            self.uv.push(LISO);
            self.cor.push(cor(i, 0.0));
            let anel = base + i as u32 * l;
            for k in 0..l {
                self.triangulo(centro, anel + k, anel + (k + 1) % l);
            }
        }
    }

    /// Superfície em grade, para formas esculpidas por fórmula (a cabeça, o cabelo, a barba).
    /// `u` dá a volta e fecha em si mesmo; `v` vai de 0 a 1. Onde `ponto` devolve `None`
    /// a superfície fica aberta.
    pub fn grade(&mut self, nu: usize, nv: usize, ponto: impl Fn(f32, f32) -> Option<(Vec3, Vec3, Cor)>) {
        let base = self.pos.len() as u32;
        let pontos: Vec<_> = (0..(nv + 1) * nu).map(|k| ponto((k % nu) as f32 / nu as f32, (k / nu) as f32 / nv as f32)).collect();
        // Os furos guardam um ponto qualquer da própria superfície, para não esticar a caixa
        // de visibilidade da malha até a origem.
        let Some(reserva) = pontos.iter().flatten().next().copied() else { return };
        let vale: Vec<bool> = pontos.iter().map(Option::is_some).collect();
        for (pos, normal, cor) in pontos.into_iter().map(|p| p.unwrap_or(reserva)) {
            self.pos.push(pos.to_array());
            self.normal.push(normal.to_array());
            self.uv.push(LISO);
            self.cor.push(cor);
        }
        let n = nu as u32;
        for j in 0..nv as u32 {
            for i in 0..n {
                let (a, b) = (j * n + i, j * n + (i + 1) % n);
                let (c, d) = (b + n, a + n);
                if [a, b, c, d].iter().all(|k| vale[*k as usize]) {
                    self.triangulo(base + a, base + b, base + c);
                    self.triangulo(base + a, base + c, base + d);
                }
            }
        }
    }

    /// Triângulo virado para o lado das normais dos seus vértices.
    fn triangulo(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from(self.pos[i as usize]);
        let n = |i: u32| Vec3::from(self.normal[i as usize]);
        let face = (p(b) - p(a)).cross(p(c) - p(a));
        self.indices.extend(if face.dot(n(a) + n(b) + n(c)) < 0.0 { [a, c, b] } else { [a, b, c] });
    }

    #[cfg(test)]
    pub fn triangulos(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn malha(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.cor)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_agua_corre_ao_longo_das_margens_para_jusante() {
        // Um canal de 12 m de largura, de oeste a leste. O mapa cortou-o ao comprido em z = 26:
        // cada metade só tem uma margem sua, a outra vem na lista de margens.
        let margens = [(Vec2::new(-64.0, 20.0), Vec2::new(128.0, 20.0)), (Vec2::new(-64.0, 32.0), Vec2::new(128.0, 32.0))];
        let metade = |z0: f32, z1: f32| -> Poligono { vec![vec![Vec2::new(0.0, z0), Vec2::new(64.0, z0), Vec2::new(64.0, z1), Vec2::new(0.0, z1)]] };
        let mut c = Construtor::default();
        c.agua(&metade(20.0, 26.0), -1.5, Vec2::new(-1.0, 0.0), &margens);
        let norte = c.pos.len();
        c.agua(&metade(26.0, 32.0), -1.5, Vec2::new(-1.0, 0.0), &margens);
        assert!(norte > 60 && c.pos.len() > 2 * 60, "a malha foi picada: {} vértices", c.pos.len());
        for (p, cor) in c.pos.iter().zip(&c.cor) {
            let fluxo = Vec2::new(cor[0], cor[1]) * 2.0 - 1.0;
            assert!(fluxo.x < 0.0 && fluxo.y.abs() < 0.01, "em {p:?} a água corre para {fluxo:?}");
            // Colado ao cais: devagar e marcado como margem. No meio: depressa e limpo.
            let ao_cais = (p[2] - 20.0).min(32.0 - p[2]);
            if ao_cais < 0.01 {
                assert!(cor[2] > 0.99 && fluxo.length() < 0.4, "margem em {p:?}: {cor:?}");
            } else if ao_cais > 5.9 {
                assert!(cor[2] < 0.1 && fluxo.length() > 0.95, "meio em {p:?}: {cor:?}");
            }
        }
        // Na emenda as duas metades têm os mesmos vértices, com a mesma cor: não abre nem marca.
        let na_emenda = |faixa: std::ops::Range<usize>| {
            let mut v: Vec<(i32, [i32; 3])> = faixa.filter(|&i| (c.pos[i][2] - 26.0).abs() < 1e-3).map(|i| ((c.pos[i][0] * 100.0) as i32, [0, 1, 2].map(|k| (c.cor[i][k] * 1000.0) as i32))).collect();
            v.sort();
            v
        };
        let (de_ca, de_la) = (na_emenda(0..norte), na_emenda(norte..c.pos.len()));
        assert!(de_ca.len() >= 20, "a emenda foi picada: {}", de_ca.len());
        assert_eq!(de_ca, de_la);
    }
}
