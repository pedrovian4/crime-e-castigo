//! Lê o mapa gerado por `ferramentas/mapa/converter_mapa.py` a partir do OpenStreetMap:
//! blocos de 128 m com chão, prédios, árvores e lampiões, mais o grafo de ruas.

use std::collections::HashMap;

use bevy::{asset::io::file::FileAssetReader, prelude::*};
use serde::Deserialize;

pub const BLOCO: f32 = 128.0;
/// Metros por unidade nas coordenadas do arquivo.
const Q: f32 = 0.05;

// Índices de `Bloco::superficies` e `Bloco::linhas`.
pub const RUA: usize = 0;
pub const ALTO: usize = 1;
pub const VERDE: usize = 2;
pub const AGUA: usize = 3;
pub const PONTE: usize = 4;
pub const AREIA: usize = 5;
pub const MEIO_FIO: usize = 0;
pub const MARGEM: usize = 1;
pub const GUARDA: usize = 2;

pub type Anel = Vec<Vec2>;
/// O primeiro anel é o contorno; os demais são buracos (pátios, ilhas).
pub type Poligono = Vec<Anel>;

pub struct Predio {
    pub andares: u8,
    /// 0 cortiço, 1 centro nobre, 2 madeira, 3 palácio, 4 muralha.
    pub estilo: u8,
    pub cor: u8,
    pub forma: Poligono,
}

#[derive(Default)]
pub struct Bloco {
    pub superficies: [Vec<Poligono>; 6],
    pub linhas: [Vec<Anel>; 3],
    pub predios: Vec<Predio>,
    pub arvores: Vec<(Vec2, u8)>,
    /// Posição e rumo da rua.
    pub lampioes: Vec<(Vec2, f32)>,
}

/// Um lugar do romance: de onde se vê (`vista`, sempre numa rua) e o que se olha (`alvo`).
#[derive(Clone, Debug)]
pub struct Lugar {
    pub id: String,
    pub nome: String,
    pub alvo: Vec2,
    pub vista: Vec2,
    pub altura: f32,
}

/// O material do chão: muda o som do passo e o barulho que ele faz.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chao {
    Pedra,
    /// As pontes de tábua.
    Madeira,
    Terra,
    Poca,
    /// A palha espalhada na feira da Siénnaia.
    Palha,
}

impl Chao {
    /// A chave do som no banco: `passo`, `passo_madeira`...
    pub fn som(self) -> &'static str {
        match self {
            Chao::Pedra => "passo",
            Chao::Madeira => "passo_madeira",
            Chao::Terra => "passo_terra",
            Chao::Poca => "passo_poca",
            Chao::Palha => "passo_palha",
        }
    }

    /// Quanto o passo se ouve de longe, em relação à pedra.
    pub fn ruido(self) -> f32 {
        match self {
            Chao::Pedra => 1.0,
            Chao::Madeira => 1.5,
            Chao::Poca => 1.8,
            Chao::Palha => 0.7,
            Chao::Terra => 0.45,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Marco {
    pub centro: Vec2,
    pub meio: Vec2,
    pub angulo: f32,
}

#[derive(Deserialize)]
struct LugarCru {
    id: String,
    nome: String,
    alvo: (f32, f32),
    vista: (f32, f32),
    altura: f32,
}

#[derive(Deserialize)]
struct MarcoCru {
    id: String,
    centro: (f32, f32),
    meio: (f32, f32),
    angulo: f32,
}

#[derive(Deserialize)]
struct ArquivoLugares {
    lugares: Vec<LugarCru>,
    marcos: Vec<MarcoCru>,
}

#[derive(Resource)]
pub struct Mapa {
    pub blocos: HashMap<IVec2, Bloco>,
    pub nos: Vec<Vec2>,
    inicio: Vec<u32>,
    adjacentes: Vec<u32>,
    grade_nos: HashMap<IVec2, Vec<u32>>,
    /// Caminho do ensaio, da porta de Raskólnikov à da velha.
    pub rota: Vec<Vec2>,
    pub lugares: Vec<Lugar>,
    pub marcos: HashMap<String, Marco>,
    pub limites: Rect,
}

const CELULA_NOS: f32 = 64.0;

struct Leitor<'a> {
    dados: &'a [u8],
    pos: usize,
}

impl Leitor<'_> {
    fn pega<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let fatia = self.dados.get(self.pos..self.pos + N).ok_or("arquivo de mapa truncado")?;
        self.pos += N;
        let mut bytes = [0; N];
        bytes.copy_from_slice(fatia);
        Ok(bytes)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.pega::<1>()?[0])
    }
    fn u16(&mut self) -> Result<usize, String> {
        Ok(u16::from_le_bytes(self.pega()?) as usize)
    }
    fn i16(&mut self) -> Result<f32, String> {
        Ok(i16::from_le_bytes(self.pega()?) as f32)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.pega()?))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.pega()?))
    }
    fn ponto(&mut self, origem: Vec2) -> Result<Vec2, String> {
        let x = self.i16()?;
        Ok(origem + Vec2::new(x, self.i16()?) * Q)
    }
    fn pontos(&mut self, origem: Vec2) -> Result<Anel, String> {
        (0..self.u16()?).map(|_| self.ponto(origem)).collect()
    }
    fn poligono(&mut self, origem: Vec2) -> Result<Poligono, String> {
        (0..self.u8()?).map(|_| self.pontos(origem)).collect()
    }
    fn solto(&mut self) -> Result<Vec2, String> {
        let x = self.f32()?;
        Ok(Vec2::new(x, self.f32()?))
    }
}

impl Mapa {
    pub fn carregar() -> Result<Self, String> {
        let pasta = FileAssetReader::get_base_path().join("assets/mapa");
        let ler = |nome: &str| {
            let caminho = pasta.join(nome);
            std::fs::read(&caminho).map_err(|e| {
                format!("não consegui ler {}: {e}. Gere o mapa com ferramentas/mapa/converter_mapa.py", caminho.display())
            })
        };
        let bytes = ler("petersburgo.spb")?;
        let texto = String::from_utf8(ler("lugares.ron")?).map_err(|e| e.to_string())?;
        let arquivo: ArquivoLugares = ron::from_str(&texto).map_err(|e| format!("lugares.ron: {e}"))?;

        let mut l = Leitor { dados: &bytes, pos: 0 };
        if &l.pega::<4>()? != b"SPB2" {
            return Err("petersburgo.spb é de outra versão: rode ferramentas/mapa/converter_mapa.py".into());
        }
        let mut blocos = HashMap::new();
        let mut limites = Rect::EMPTY;
        for _ in 0..l.u32()? {
            let x = l.i16()? as i32;
            let chave = IVec2::new(x, l.i16()? as i32);
            let origem = chave.as_vec2() * BLOCO;
            limites = limites.union(Rect::from_corners(origem, origem + BLOCO));
            let mut bloco = Bloco::default();
            for classe in &mut bloco.superficies {
                for _ in 0..l.u16()? {
                    classe.push(l.poligono(origem)?);
                }
            }
            for classe in &mut bloco.linhas {
                for _ in 0..l.u16()? {
                    classe.push(l.pontos(origem)?);
                }
            }
            for _ in 0..l.u16()? {
                let [andares, estilo, cor] = l.pega()?;
                bloco.predios.push(Predio { andares, estilo, cor, forma: l.poligono(origem)? });
            }
            for _ in 0..l.u16()? {
                let p = l.ponto(origem)?;
                bloco.arvores.push((p, l.u8()?));
            }
            for _ in 0..l.u16()? {
                let p = l.ponto(origem)?;
                bloco.lampioes.push((p, l.f32()?));
            }
            blocos.insert(chave, bloco);
        }

        let nos = (0..l.u32()?).map(|_| l.solto()).collect::<Result<Vec<_>, _>>()?;
        let mut pares = Vec::new();
        for _ in 0..l.u32()? {
            let (a, b) = (l.u32()?, l.u32()?);
            l.f32()?; // meia largura da rua, ainda sem uso
            if a as usize >= nos.len() || b as usize >= nos.len() {
                return Err("grafo de ruas aponta para um nó inexistente".into());
            }
            pares.extend([(a, b), (b, a)]);
        }
        pares.sort_unstable();
        pares.dedup();
        let mut inicio = vec![0u32; nos.len() + 1];
        for &(a, _) in &pares {
            inicio[a as usize + 1] += 1;
        }
        for i in 0..nos.len() {
            inicio[i + 1] += inicio[i];
        }
        let adjacentes = pares.iter().map(|&(_, b)| b).collect();
        let mut grade_nos: HashMap<IVec2, Vec<u32>> = HashMap::new();
        for (i, no) in nos.iter().enumerate() {
            if inicio[i + 1] > inicio[i] {
                grade_nos.entry((*no / CELULA_NOS).floor().as_ivec2()).or_default().push(i as u32);
            }
        }
        let rota = (0..l.u16()?).map(|_| l.solto()).collect::<Result<Vec<_>, _>>()?;
        if rota.len() < 2 {
            return Err("o mapa veio sem a rota do ensaio".into());
        }

        let lugares = arquivo
            .lugares
            .into_iter()
            .map(|c| Lugar { id: c.id, nome: c.nome, alvo: c.alvo.into(), vista: c.vista.into(), altura: c.altura })
            .collect();
        let marcos = arquivo
            .marcos
            .into_iter()
            .map(|c| (c.id, Marco { centro: c.centro.into(), meio: c.meio.into(), angulo: c.angulo }))
            .collect();
        Ok(Self { blocos, nos, inicio, adjacentes, grade_nos, rota, lugares, marcos, limites })
    }

    pub fn bloco_de(p: Vec2) -> IVec2 {
        (p / BLOCO).floor().as_ivec2()
    }

    /// O ponto cai sobre uma superfície deste tipo (rua, água, ponte...)?
    pub fn sobre(&self, qual: usize, p: Vec2) -> bool {
        let dentro = |anel: &Anel| {
            let mut impar = false;
            let mut a = anel[anel.len() - 1];
            for &b in anel {
                if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                    impar = !impar;
                }
                a = b;
            }
            impar
        };
        self.blocos.get(&Self::bloco_de(p)).is_some_and(|b| b.superficies[qual].iter().any(|forma| forma.iter().filter(|anel| anel.len() > 2 && dentro(anel)).count() % 2 == 1))
    }

    /// Margens da água em volta de um bloco: as arestas dos polígonos de água dele e dos oito
    /// vizinhos que não são corte do mapa.
    pub fn margens(&self, chave: IVec2) -> Vec<(Vec2, Vec2)> {
        let no_corte = |a: f32, b: f32| (a - b).abs() < 0.02 && ((a / BLOCO).round() * BLOCO - a).abs() < 0.02;
        let mut margens = Vec::new();
        for z in -1..=1 {
            for x in -1..=1 {
                let Some(bloco) = self.blocos.get(&(chave + IVec2::new(x, z))) else { continue };
                for anel in bloco.superficies[AGUA].iter().flatten() {
                    for (k, &a) in anel.iter().enumerate() {
                        let b = anel[(k + 1) % anel.len()];
                        if !no_corte(a.x, b.x) && !no_corte(a.y, b.y) {
                            margens.push((a, b));
                        }
                    }
                }
            }
        }
        margens
    }

    /// Em que se pisa neste ponto. `molhado` vai de 0 a 1: com chuva, a rua ganha poças.
    pub fn chao_em(&self, p: Vec2, molhado: f32) -> Chao {
        // Um número por ladrilho de metro e meio, sempre o mesmo.
        let c = (p / 1.5).floor().as_ivec2();
        let sorte = ((c.x as u32).wrapping_mul(0x9E37_79B1) ^ (c.y as u32).wrapping_mul(0x85EB_CA77)).wrapping_mul(0xC2B2_AE35) >> 16 & 0xFF;
        if self.sobre(PONTE, p) {
            Chao::Madeira
        } else if self.sobre(VERDE, p) || self.sobre(AREIA, p) {
            Chao::Terra
        } else if molhado > 0.4 && (sorte as f32) < 70.0 * molhado {
            Chao::Poca
        } else if sorte % 2 == 0 && self.lugar("siennaia").is_some_and(|feira| feira.vista.distance_squared(p) < 40.0 * 40.0) {
            Chao::Palha
        } else {
            Chao::Pedra
        }
    }

    /// Água aberta: canal ou rio, fora das pontes.
    pub fn na_agua(&self, p: Vec2) -> bool {
        self.sobre(AGUA, p) && !self.sobre(PONTE, p)
    }

    pub fn vizinhos(&self, no: u32) -> &[u32] {
        &self.adjacentes[self.inicio[no as usize] as usize..self.inicio[no as usize + 1] as usize]
    }

    pub fn lugar(&self, id: &str) -> Option<&Lugar> {
        self.lugares.iter().find(|l| l.id == id)
    }

    pub fn comprimento_rota(&self) -> f32 {
        self.rota.windows(2).map(|p| p[0].distance(p[1])).sum()
    }

    /// Ponto a `d` metros do começo da rota do ensaio.
    pub fn ponto_na_rota(&self, mut d: f32) -> Vec2 {
        for p in self.rota.windows(2) {
            let trecho = p[0].distance(p[1]);
            if d <= trecho && trecho > 0.0 {
                return p[0].lerp(p[1], d / trecho);
            }
            d -= trecho;
        }
        self.rota[self.rota.len() - 1]
    }

    /// Sorteia um nó de rua a uma distância entre `min` e `max` de `centro`.
    pub fn no_perto(&self, centro: Vec2, min: f32, max: f32, sorte: &mut Sorte) -> Option<u32> {
        for _ in 0..16 {
            let p = centro + Vec2::from_angle(sorte.entre(0.0, std::f32::consts::TAU)) * sorte.entre(min, max);
            let Some(nos) = self.grade_nos.get(&(p / CELULA_NOS).floor().as_ivec2()) else { continue };
            let no = nos[sorte.ate(nos.len())];
            if self.nos[no as usize].distance(centro) >= min {
                return Some(no);
            }
        }
        None
    }

    /// O nó de rua mais próximo de `p`.
    pub fn no_junto(&self, p: Vec2) -> Option<u32> {
        let centro = (p / CELULA_NOS).floor().as_ivec2();
        let mut melhor: Option<(f32, u32)> = None;
        for anel in 0..6_i32 {
            for dx in -anel..=anel {
                for dy in -anel..=anel {
                    if dx.abs().max(dy.abs()) != anel {
                        continue;
                    }
                    for &no in self.grade_nos.get(&(centro + IVec2::new(dx, dy))).into_iter().flatten() {
                        let d = self.nos[no as usize].distance(p);
                        if melhor.is_none_or(|(m, _)| d < m) {
                            melhor = Some((d, no));
                        }
                    }
                }
            }
            // Nada fora deste anel fica a menos do que a largura dele.
            if melhor.is_some_and(|(d, _)| d <= anel as f32 * CELULA_NOS) {
                break;
            }
        }
        melhor.map(|(_, no)| no)
    }

    /// O caminho mais curto pelas ruas de um nó a outro, com os dois incluídos.
    pub fn caminho(&self, de: u32, ate: u32) -> Option<Vec<u32>> {
        use std::{cmp::Reverse, collections::BinaryHeap};
        // Centímetros inteiros: a fila precisa de ordem total, e `f32` não tem.
        let cm = |a: u32, b: u32| (self.nos[a as usize].distance(self.nos[b as usize]) * 100.0) as u32;
        let mut custo: HashMap<u32, (u32, u32)> = HashMap::from([(de, (0, de))]);
        let mut fila = BinaryHeap::from([(Reverse(cm(de, ate)), de)]);
        while let Some((Reverse(previsto), no)) = fila.pop() {
            if no == ate {
                let mut caminho = vec![ate];
                while let Some(&(_, veio)) = custo.get(caminho.last()?).filter(|(_, veio)| veio != caminho.last().unwrap()) {
                    caminho.push(veio);
                }
                caminho.reverse();
                return Some(caminho);
            }
            let ate_aqui = custo[&no].0;
            // Entrada velha da fila: já se chegou aqui por menos.
            if previsto > ate_aqui + cm(no, ate) {
                continue;
            }
            for &vizinho in self.vizinhos(no) {
                let novo = ate_aqui + cm(no, vizinho).max(1);
                if custo.get(&vizinho).is_none_or(|&(antigo, _)| novo < antigo) {
                    custo.insert(vizinho, (novo, no));
                    fila.push((Reverse(novo + cm(vizinho, ate)), vizinho));
                }
            }
        }
        None
    }

    /// Rumo da rua mais próxima de `p`, para alinhar o que fica à beira dela.
    pub fn rumo_da_rua(&self, p: Vec2) -> Vec2 {
        self.rua_perto(p).1
    }

    /// Distância de `p` ao eixo da rua mais próxima, e o rumo dela. Longe de qualquer rua a
    /// distância vem infinita.
    pub fn rua_perto(&self, p: Vec2) -> (f32, Vec2) {
        let celula = (p / CELULA_NOS).floor().as_ivec2();
        let mut melhor = (f32::MAX, Vec2::X);
        for dz in -1..=1 {
            for dx in -1..=1 {
                for &no in self.grade_nos.get(&(celula + IVec2::new(dx, dz))).into_iter().flatten() {
                    let a = self.nos[no as usize];
                    for &v in self.vizinhos(no) {
                        let b = self.nos[v as usize];
                        let d = b - a;
                        let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
                        let dist = p.distance(a + d * t);
                        if dist < melhor.0 {
                            melhor = (dist, d.normalize_or(Vec2::X));
                        }
                    }
                }
            }
        }
        melhor
    }
}

/// Paredes e margens como segmentos num grid: a consulta custa o mesmo no beco e na cidade inteira.
#[derive(Resource)]
pub struct Colisao {
    segmentos: Vec<[Vec2; 2]>,
    /// Até onde sobe cada segmento, em metros acima da rua. Prédio, muro e mureta do cais:
    /// infinito. Banca e barril têm topo, e por cima deles se passa.
    topos: Vec<f32>,
    grade: HashMap<IVec2, Vec<u32>>,
    limites: Rect,
    /// Só as paredes dos prédios, para pendurar nelas portas e vitrines.
    paredes: Vec<[Vec2; 2]>,
    /// As mesmas paredes por célula: o raio só confere as das células que atravessa.
    grade_paredes: HashMap<IVec2, Vec<u32>>,
}

const CELULA: f32 = 16.0;

/// O que se sobe sem pensar: o meio-fio, um degrau de porta.
pub const DEGRAU: f32 = 0.25;

fn celula(p: Vec2) -> IVec2 {
    (p / CELULA).floor().as_ivec2()
}

impl Colisao {
    pub fn nova(mapa: &Mapa) -> Self {
        let mut c = Self { segmentos: Vec::new(), topos: Vec::new(), grade: HashMap::new(), limites: mapa.limites.inflate(-20.0), paredes: Vec::new(), grade_paredes: HashMap::new() };
        for bloco in mapa.blocos.values() {
            for predio in &bloco.predios {
                for anel in &predio.forma {
                    c.linha(anel, true);
                    for i in 0..anel.len() {
                        c.parede(anel[i], anel[(i + 1) % anel.len()]);
                    }
                }
            }
            for linha in bloco.linhas[MARGEM].iter().chain(&bloco.linhas[GUARDA]) {
                c.linha(linha, false);
            }
        }
        c
    }

    pub fn linha(&mut self, pontos: &[Vec2], fechada: bool) {
        self.linha_ate(pontos, fechada, f32::INFINITY);
    }

    /// Uma linha que só barra até `topo` metros do chão.
    pub fn linha_ate(&mut self, pontos: &[Vec2], fechada: bool, topo: f32) {
        for par in pontos.windows(2) {
            self.segmento(par[0], par[1], topo);
        }
        if fechada && pontos.len() > 2 {
            self.segmento(pontos[pontos.len() - 1], pontos[0], topo);
        }
    }

    /// Uma porta: barra como parede enquanto fechada. Devolve o número dela, para [`Colisao::abrir`].
    pub fn porta(&mut self, a: Vec2, b: Vec2) -> u32 {
        self.segmento(a, b, f32::INFINITY);
        self.segmentos.len() as u32 - 1
    }

    /// Abre ou fecha uma porta criada por [`Colisao::porta`].
    pub fn abrir(&mut self, porta: u32, aberta: bool) {
        if let Some(topo) = self.topos.get_mut(porta as usize) {
            *topo = if aberta { 0.0 } else { f32::INFINITY };
        }
    }

    fn segmento(&mut self, a: Vec2, b: Vec2, topo: f32) {
        let i = self.segmentos.len() as u32;
        self.segmentos.push([a, b]);
        self.topos.push(topo);
        let (min, max) = (celula(a.min(b) - 1.0), celula(a.max(b) + 1.0));
        for z in min.y..=max.y {
            for x in min.x..=max.x {
                self.grade.entry(IVec2::new(x, z)).or_default().push(i);
            }
        }
    }

    fn parede(&mut self, a: Vec2, b: Vec2) {
        let i = self.paredes.len() as u32;
        self.paredes.push([a, b]);
        let (min, max) = (celula(a.min(b) - 1.0), celula(a.max(b) + 1.0));
        for z in min.y..=max.y {
            for x in min.x..=max.x {
                self.grade_paredes.entry(IVec2::new(x, z)).or_default().push(i);
            }
        }
    }

    /// Onde pendurar uma fachada de `largura` metros: a parede de prédio mais próxima de `perto`
    /// que caiba nela inteira e esteja de frente para `de`. Devolve o centro e a direção da
    /// parede, orientada de modo que a perpendicular (`perp`) aponte para a rua.
    pub fn parede_para(&self, de: Vec2, perto: Vec2, largura: f32, raio: f32) -> Option<(Vec2, Vec2)> {
        let meia = largura * 0.5 + 0.3;
        let mut candidatas: Vec<(f32, Vec2, Vec2)> = self
            .paredes
            .iter()
            .filter_map(|&[a, b]| {
                let comprimento = a.distance(b);
                if comprimento < 2.0 * meia {
                    return None;
                }
                let t = (b - a) / comprimento;
                let centro = a + t * (perto - a).dot(t).clamp(meia, comprimento - meia);
                let rumo = if t.perp().dot(de - centro) > 0.0 { t } else { -t };
                // De frente para quem olha, não de quina.
                (centro.distance(perto) <= raio && rumo.perp().dot(de - centro) > 1.0).then(|| (centro.distance(perto), centro, rumo))
            })
            .collect();
        candidatas.sort_by(|a, b| a.0.total_cmp(&b.0));
        // A primeira que não tem outro prédio entre ela e quem olha.
        candidatas.into_iter().find(|&(_, centro, rumo)| !self.tapada(de, centro + rumo.perp() * 0.2)).map(|(_, centro, rumo)| (centro, rumo))
    }

    /// O primeiro prédio na direção do olhar, ignorando muretas e margens.
    pub fn raio_parede(&self, de: Vec2, dir: Vec2, alcance: f32) -> Option<Vec2> {
        let r = dir * alcance;
        let corta = |&[a, b]: &[Vec2; 2]| {
            let s = b - a;
            let denominador = r.perp_dot(s);
            let (t, u) = ((a - de).perp_dot(s) / denominador, (a - de).perp_dot(r) / denominador);
            (denominador.abs() > 1e-9 && (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
        };
        // Anda pelas células que o raio atravessa, da origem para a ponta, e para na primeira
        // em que a batida mais próxima acontece antes de sair dela.
        let (mut c, fim) = (celula(de), celula(de + r));
        let passo = IVec2::new(if r.x > 0.0 { 1 } else { -1 }, if r.y > 0.0 { 1 } else { -1 });
        let borda = |c: i32, p: i32| (if p > 0 { c + 1 } else { c }) as f32 * CELULA;
        let eixo = |d: f32, de: f32, c: i32, p: i32| if d.abs() < 1e-9 { (f32::INFINITY, f32::INFINITY) } else { ((borda(c, p) - de) / d, CELULA / d.abs()) };
        let ((mut sai_x, anda_x), (mut sai_z, anda_z)) = (eixo(r.x, de.x, c.x, passo.x), eixo(r.y, de.y, c.y, passo.y));
        let mut perto: Option<f32> = None;
        for _ in 0..4096 {
            for &i in self.grade_paredes.get(&c).into_iter().flatten() {
                if let Some(t) = corta(&self.paredes[i as usize]).filter(|&t| perto.is_none_or(|p| t < p)) {
                    perto = Some(t);
                }
            }
            let sai = sai_x.min(sai_z);
            if c == fim || sai > 1.0 || perto.is_some_and(|t| t <= sai) {
                break;
            }
            if sai_x < sai_z {
                (c.x, sai_x) = (c.x + passo.x, sai_x + anda_x);
            } else {
                (c.y, sai_z) = (c.y + passo.y, sai_z + anda_z);
            }
        }
        perto.map(|t| de + r * t)
    }

    /// A mesma conta, olhando todas as paredes da cidade: só para conferir a outra.
    #[cfg(test)]
    fn raio_parede_bruto(&self, de: Vec2, dir: Vec2, alcance: f32) -> Option<Vec2> {
        let r = dir * alcance;
        let perto = self.paredes.iter().filter_map(|&[a, b]| {
            let s = b - a;
            let denominador = r.perp_dot(s);
            let (t, u) = ((a - de).perp_dot(s) / denominador, (a - de).perp_dot(r) / denominador);
            (denominador.abs() > 1e-9 && (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
        });
        perto.min_by(f32::total_cmp).map(|t| de + r * t)
    }

    /// Há parede de prédio entre os dois pontos?
    pub fn tapada(&self, de: Vec2, ate: Vec2) -> bool {
        self.raio_parede(de, ate - de, 1.0).is_some()
    }

    /// Retângulo girado, para as construções modeladas à mão.
    pub fn retangulo(&mut self, centro: Vec2, meio: Vec2, giro: Vec2) {
        self.retangulo_ate(centro, meio, giro, f32::INFINITY);
    }

    /// O mesmo retângulo, com `topo` metros de altura: uma banca, um barril, um carroção.
    pub fn retangulo_ate(&mut self, centro: Vec2, meio: Vec2, giro: Vec2, topo: f32) {
        let canto = |x: f32, z: f32| centro + giro.rotate(Vec2::new(x * meio.x, z * meio.y));
        self.linha_ate(&[canto(-1.0, -1.0), canto(1.0, -1.0), canto(1.0, 1.0), canto(-1.0, 1.0)], true, topo);
    }

    /// Empurra um círculo para fora das paredes, deslizando ao longo delas.
    pub fn resolver(&self, p: Vec2, raio: f32) -> Vec2 {
        self.resolver_a(p, raio, f32::NEG_INFINITY)
    }

    /// Como [`Colisao::resolver`], para quem tem os pés a `pes` metros do chão: o que fica
    /// abaixo deles (ou a um degrau, [`DEGRAU`]) não barra.
    pub fn resolver_a(&self, mut p: Vec2, raio: f32, pes: f32) -> Vec2 {
        p = p.clamp(self.limites.min, self.limites.max);
        for _ in 0..3 {
            let mut mexeu = false;
            let (min, max) = (celula(p - raio), celula(p + raio));
            for z in min.y..=max.y {
                for x in min.x..=max.x {
                    for &i in self.grade.get(&IVec2::new(x, z)).into_iter().flatten() {
                        if self.topos[i as usize] <= pes + DEGRAU {
                            continue;
                        }
                        let [a, b] = self.segmentos[i as usize];
                        let d = b - a;
                        let t = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
                        let perto = a + d * t;
                        let fora = p - perto;
                        let dist = fora.length();
                        if dist < raio {
                            let normal = if dist > 1e-5 { fora / dist } else { d.perp().normalize_or(Vec2::X) };
                            p = perto + normal * raio;
                            mexeu = true;
                        }
                    }
                }
            }
            if !mexeu {
                break;
            }
        }
        p
    }

    pub fn livre(&self, p: Vec2, raio: f32) -> bool {
        self.resolver(p, raio).distance(p) < 1e-3
    }

    /// A primeira coisa que barra o caminho de `de` na direção `dir` (de comprimento 1), até
    /// `alcance` metros: a que distância está e até onde sobe.
    pub fn barreira(&self, de: Vec2, dir: Vec2, alcance: f32) -> Option<(f32, f32)> {
        let r = dir * alcance;
        let (min, max) = (celula(de.min(de + r) - 1.0), celula(de.max(de + r) + 1.0));
        let mut perto: Option<(f32, f32)> = None;
        for z in min.y..=max.y {
            for x in min.x..=max.x {
                for &i in self.grade.get(&IVec2::new(x, z)).into_iter().flatten() {
                    let [a, b] = self.segmentos[i as usize];
                    let s = b - a;
                    let denominador = r.perp_dot(s);
                    if denominador.abs() < 1e-9 {
                        continue;
                    }
                    let (t, u) = ((a - de).perp_dot(s) / denominador, (a - de).perp_dot(r) / denominador);
                    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) && perto.is_none_or(|(d, _)| t * alcance < d) {
                        perto = Some((t * alcance, self.topos[i as usize]));
                    }
                }
            }
        }
        perto
    }

    /// O mais alto que há para passar por cima entre dois pontos: infinito se há parede, zero
    /// se o caminho é livre.
    pub fn topo_entre(&self, de: Vec2, ate: Vec2) -> f32 {
        self.cruzar(de, ate).0
    }

    /// Quantas beiradas se cruzam de um ponto ao outro. Cada coisa baixa é um contorno
    /// fechado: número ímpar quer dizer que se parou dentro de uma delas.
    pub fn beiradas_entre(&self, de: Vec2, ate: Vec2) -> usize {
        self.cruzar(de, ate).1
    }

    fn cruzar(&self, de: Vec2, ate: Vec2) -> (f32, usize) {
        let r = ate - de;
        let (min, max) = (celula(de.min(ate) - 1.0), celula(de.max(ate) + 1.0));
        let mut topo = 0.0f32;
        let mut cruzadas = 0;
        // Um segmento comprido mora em várias células: conta uma vez só.
        let mut vistos: Vec<u32> = Vec::new();
        for z in min.y..=max.y {
            for x in min.x..=max.x {
                for &i in self.grade.get(&IVec2::new(x, z)).into_iter().flatten() {
                    let [a, b] = self.segmentos[i as usize];
                    let s = b - a;
                    let denominador = r.perp_dot(s);
                    if denominador.abs() < 1e-9 {
                        continue;
                    }
                    let (t, u) = ((a - de).perp_dot(s) / denominador, (a - de).perp_dot(r) / denominador);
                    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) && !vistos.contains(&i) {
                        vistos.push(i);
                        topo = topo.max(self.topos[i as usize]);
                        cruzadas += 1;
                    }
                }
            }
        }
        (topo, cruzadas)
    }

    /// Visto de `de` (olhos a `olhos` metros), o ponto `ate` a `alvo` metros do chão fica
    /// escondido atrás de alguma coisa baixa? Banca, barril, carroção: o que tem topo.
    pub fn encoberto(&self, de: Vec2, olhos: f32, ate: Vec2, alvo: f32) -> bool {
        let r = ate - de;
        let (min, max) = (celula(de.min(ate) - 1.0), celula(de.max(ate) + 1.0));
        for z in min.y..=max.y {
            for x in min.x..=max.x {
                for &i in self.grade.get(&IVec2::new(x, z)).into_iter().flatten() {
                    let topo = self.topos[i as usize];
                    if topo.is_infinite() {
                        continue;
                    }
                    let [a, b] = self.segmentos[i as usize];
                    let s = b - a;
                    let denominador = r.perp_dot(s);
                    if denominador.abs() < 1e-9 {
                        continue;
                    }
                    let (t, u) = ((a - de).perp_dot(s) / denominador, (a - de).perp_dot(r) / denominador);
                    // A linha do olhar passa a esta altura por cima do obstáculo.
                    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) && olhos + (alvo - olhos) * t < topo {
                        return true;
                    }
                }
            }
        }
        false
    }

}

/// Gerador determinístico: a cidade e a multidão saem sempre iguais.
pub struct Sorte(u64);

impl Sorte {
    pub fn nova(semente: u64) -> Self {
        Self(semente.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn proximo(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    pub fn ate(&mut self, n: usize) -> usize {
        self.proximo() as usize % n
    }
    pub fn entre(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.proximo() as f32 / u32::MAX as f32)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn mundo() -> (Mapa, Colisao) {
        let mapa = Mapa::carregar().unwrap();
        let colisao = Colisao::nova(&mapa);
        (mapa, colisao)
    }

    #[test]
    fn o_coche_acha_caminho_entre_os_lugares_do_romance() {
        let mapa = Mapa::carregar().unwrap();
        let no = |id: &str| mapa.no_junto(mapa.lugar(id).unwrap().vista).unwrap();
        for (de, ate) in [("stoliarny", "velha"), ("siennaia", "isaac"), ("stoliarny", "vassilievski"), ("delegacia", "jardim_verao")] {
            let (a, b) = (no(de), no(ate));
            let caminho = mapa.caminho(a, b).unwrap_or_else(|| panic!("sem caminho de {de} a {ate}"));
            assert_eq!((caminho[0], *caminho.last().unwrap()), (a, b));
            // Cada passo é uma rua de verdade, e a volta não passa do dobro da linha reta mais uma folga.
            let mut comprido = 0.0;
            for par in caminho.windows(2) {
                assert!(mapa.vizinhos(par[0]).contains(&par[1]), "{de}→{ate}: {} e {} não são vizinhos", par[0], par[1]);
                comprido += mapa.nos[par[0] as usize].distance(mapa.nos[par[1] as usize]);
            }
            let reta = mapa.nos[a as usize].distance(mapa.nos[b as usize]);
            assert!(comprido <= reta * 2.0 + 200.0, "{de}→{ate}: {comprido:.0} m para {reta:.0} m em linha reta");
            println!("{de} → {ate}: {} esquinas, {comprido:.0} m (reta {reta:.0} m)", caminho.len());
        }
        // O chão: pedra na rua seca, poças com chuva (não em toda parte), palha na feira.
        let rua = mapa.lugar("stoliarny").unwrap().vista;
        assert_eq!(mapa.chao_em(rua, 0.0), Chao::Pedra);
        let em_volta: Vec<Chao> = (0..400).map(|k| mapa.chao_em(rua + Vec2::new((k % 20) as f32 * 1.5, (k / 20) as f32 * 1.5), 1.0)).collect();
        let pocas = em_volta.iter().filter(|c| **c == Chao::Poca).count();
        assert!((40..200).contains(&pocas), "{pocas} poças em 400 ladrilhos");
        let feira = mapa.lugar("siennaia").unwrap().vista;
        assert!((0..100).any(|k| mapa.chao_em(feira + Vec2::new(k as f32 * 0.31, 0.0), 0.0) == Chao::Palha));
        assert!(Chao::Poca.ruido() > Chao::Pedra.ruido() && Chao::Terra.ruido() < Chao::Palha.ruido());
        // O nó junto de um ponto é mesmo o mais próximo.
        let p = mapa.lugar("siennaia").unwrap().vista;
        let junto = mapa.nos[mapa.no_junto(p).unwrap() as usize].distance(p);
        assert!(mapa.nos.iter().all(|n| n.distance(p) >= junto - 1e-3));
    }

    #[test]
    fn ha_agua_sob_as_pontes_e_nao_nas_ruas() {
        let (mapa, _) = mundo();
        for id in ["ponte_vozniessienski", "ponte_kokushkin", "canal"] {
            let lugar = mapa.lugar(id).unwrap();
            assert!(!mapa.na_agua(lugar.vista), "{id}: o ponto de vista está na água");
            // A água mais próxima do ponto de vista, numa grade de 2 m.
            let perto = (-60..=60)
                .flat_map(|i| (-60..=60).map(move |j| Vec2::new(i as f32, j as f32) * 2.0))
                .filter(|d| mapa.na_agua(lugar.vista + *d))
                .min_by(|a, b| a.length().total_cmp(&b.length()));
            let d = perto.unwrap_or_else(|| panic!("{id}: nenhuma água a 120 m"));
            println!("{id}: vista {:?}, água mais perto em {:?} ({:.0} m)", lugar.vista, lugar.vista + d, d.length());
            assert!(d.length() < 80.0, "{id}: água a {:.0} m", d.length());
        }
    }

    #[test]
    fn todo_lugar_do_romance_tem_um_ponto_de_vista_na_rua() {
        let (mapa, colisao) = mundo();
        assert_eq!(mapa.lugares.len(), 38);
        for lugar in &mapa.lugares {
            assert!(colisao.livre(lugar.vista, 0.35), "{} está barrado", lugar.id);
            assert!(mapa.limites.contains(lugar.alvo), "{} aponta para fora do mapa", lugar.id);
        }
    }

    #[test]
    fn a_rota_do_ensaio_e_caminhavel_e_tem_a_distancia_do_livro() {
        let (mapa, colisao) = mundo();
        let total = mapa.comprimento_rota();
        // 730 passos de 0,85 a 1,1 m: a distância real entre os dois endereços.
        assert!((620.0..800.0).contains(&total), "rota de {total} m");
        let mut d = 0.0;
        while d < total {
            let p = mapa.ponto_na_rota(d);
            assert!(colisao.livre(p, 0.35), "rota barrada em {p} ({d} m)");
            d += 1.0;
        }
    }

    #[test]
    fn as_ruas_estao_desimpedidas() {
        let (mapa, colisao) = mundo();
        let (mut total, mut barradas) = (0, 0);
        for (i, a) in mapa.nos.iter().enumerate() {
            for &v in mapa.vizinhos(i as u32) {
                total += 1;
                barradas += usize::from(!colisao.livre(a.midpoint(mapa.nos[v as usize]), 0.35));
            }
        }
        assert!(total > 20_000);
        assert_eq!(barradas, 0, "{barradas} de {total} trechos de rua barrados");
    }

    #[test]
    fn o_raio_pela_grade_acha_a_mesma_parede_que_olhando_todas() {
        let mapa = Mapa::carregar().unwrap();
        let colisao = Colisao::nova(&mapa);
        let mut sorte = Sorte::nova(11);
        let (mut bateram, mut pela_grade, mut bruto) = (0, std::time::Duration::ZERO, std::time::Duration::ZERO);
        for k in 0..3000 {
            let de = mapa.nos[sorte.ate(mapa.nos.len())] + Vec2::new(sorte.entre(-3.0, 3.0), sorte.entre(-3.0, 3.0));
            let dir = Vec2::from_angle(sorte.entre(0.0, std::f32::consts::TAU));
            // Raios curtos, médios e longos, e alguns retos num eixo.
            let dir = if k % 17 == 0 { Vec2::X } else if k % 19 == 0 { Vec2::NEG_Y } else { dir };
            let alcance = [0.9, 9.0, 30.0, 120.0, 280.0][k % 5];
            let antes = std::time::Instant::now();
            let rapido = colisao.raio_parede(de, dir, alcance);
            pela_grade += antes.elapsed();
            let antes = std::time::Instant::now();
            let certo = colisao.raio_parede_bruto(de, dir, alcance);
            bruto += antes.elapsed();
            match (rapido, certo) {
                (Some(a), Some(b)) => assert!(a.distance(b) < 0.01, "raio {k}: {a} pela grade, {b} olhando todas"),
                (None, None) => {}
                outro => panic!("raio {k} de {de} para {dir} x {alcance}: {outro:?}"),
            }
            bateram += rapido.is_some() as u32;
        }
        println!("{} paredes; 3000 raios: {pela_grade:?} pela grade, {bruto:?} olhando todas; {bateram} bateram", colisao.paredes.len());
        assert!(bateram > 1000 && pela_grade * 5 < bruto);
    }

    #[test]
    fn parede_segura_e_deixa_deslizar() {
        let (mapa, mut colisao) = mundo();
        let base = mapa.limites.center();
        colisao.segmentos.clear();
        colisao.grade.clear();
        colisao.linha(&[base, base + Vec2::X * 10.0], false);
        let p = colisao.resolver(base + Vec2::new(5.0, 0.1), 0.35);
        assert!((p.y - base.y - 0.35).abs() < 1e-3 && (p.x - base.x - 5.0).abs() < 1e-3);
        assert!(colisao.livre(base + Vec2::new(5.0, 0.5), 0.35));
    }
}
