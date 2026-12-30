//! O rosto: que alvos de forma o modelo traz, como a boca segue o texto que a pessoa diz e que
//! cara ela faz. O português se escreve quase como se fala, então cada letra vira direto uma
//! forma de boca, sem dicionário de fonemas.

use bevy::prelude::*;

use crate::povo::olhar::{Cena, Modos, OLHO_ALTO, OLHO_LADO, Olhar};

/// Os alvos que `ferramentas/gente/rostos.py` grava. São achados pelo nome: um modelo antigo,
/// com menos alvos, só fica menos expressivo.
#[derive(Clone, Copy)]
pub enum Traco {
    Piscar,
    Boca,
    Sorriso,
    Cenho,
    Bico,
    Larga,
    Fechada,
    Aflicao,
    Espanto,
    Nojo,
    OlhoEsq,
    OlhoDir,
    OlhoCima,
    OlhoBaixo,
}

pub const TRACOS: [&str; 14] =
    ["piscar", "boca", "sorriso", "cenho", "bico", "larga", "fechada", "aflicao", "espanto", "nojo", "olho_esq", "olho_dir", "olho_cima", "olho_baixo"];

/// Giro do globo com o alvo em peso 1: `GIRO_LADO` e `GIRO_ALTO` de `rostos.py`.
const GIRO_LADO: f32 = 30.0 * std::f32::consts::PI / 180.0;
const GIRO_ALTO: f32 = 22.0 * std::f32::consts::PI / 180.0;

/// Em que posição da lista de pesos do modelo está cada traço.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Alvos([Option<u8>; TRACOS.len()]);

impl Alvos {
    pub fn dos_nomes(nomes: &[String]) -> Self {
        Self(TRACOS.map(|t| nomes.iter().position(|n| n == t).map(|i| i as u8)))
    }

    fn por(&self, pesos: &mut [f32], traco: Traco, valor: f32) {
        if let Some(peso) = self.0[traco as usize].and_then(|i| pesos.get_mut(i as usize)) {
            // Zero de verdade: o vertex shader pula alvo sem peso.
            *peso = if valor < 0.004 { 0.0 } else { valor.min(1.0) };
        }
    }
}

/// As formas que a boca faz ao falar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Visema {
    Neutra,
    Aberta,
    Bico,
    Larga,
    Fechada,
}

/// Forma, força e duração relativa de cada letra. `None` é letra que não se pronuncia.
fn da_letra(c: char) -> Option<(Visema, f32, f32)> {
    use Visema::*;
    Some(match c {
        'á' | 'à' | 'é' | 'ó' => (Aberta, 1.0, 1.25),
        'a' | 'ã' | 'â' => (Aberta, 0.85, 1.0),
        'ô' | 'õ' | 'ú' => (Bico, 1.0, 1.15),
        'o' | 'u' => (Bico, 0.8, 0.9),
        'ê' | 'í' => (Larga, 1.0, 1.1),
        'e' | 'i' | 'y' => (Larga, 0.8, 0.8),
        'm' | 'b' | 'p' => (Fechada, 1.0, 0.55),
        'f' | 'v' => (Fechada, 0.6, 0.5),
        's' | 'z' | 'c' | 'ç' | 'x' | 'j' => (Larga, 0.4, 0.5),
        'h' => return None,
        ' ' => (Neutra, 0.0, 0.25),
        ',' | ';' | ':' | '-' | '—' | '–' => (Neutra, 0.0, 2.0),
        '.' | '!' | '?' | '…' => (Neutra, 0.0, 3.0),
        _ if c.is_alphabetic() => (Neutra, 0.0, 0.3),
        _ => return None,
    })
}

/// Segundos de fala que o texto pede.
pub fn duracao(texto: &str) -> f32 {
    (0.3 + texto.chars().count() as f32 * 0.062).min(14.0)
}

/// O texto em formas de boca: (instante em que cada uma começa, forma, força), em `dura` segundos.
pub fn soletrar(texto: &str, dura: f32) -> Vec<(f32, Visema, f32)> {
    let mut chaves = Vec::with_capacity(texto.len());
    let mut t = 0.0;
    let mut antes = ' ';
    for c in texto.chars().flat_map(char::to_lowercase) {
        // Dois pontos finais seguidos (reticências) são uma pausa só.
        if let Some((forma, forca, custa)) = da_letra(c).filter(|_| !(c == antes && matches!(c, '.' | ' '))) {
            chaves.push((t, forma, forca));
            t += custa;
        }
        antes = c;
    }
    if t > 0.0 {
        let escala = dura / t;
        chaves.iter_mut().for_each(|chave| chave.0 *= escala);
    }
    chaves
}

/// Uma fala em curso.
struct Dito {
    chaves: Vec<(f32, Visema, f32)>,
    inicio: f32,
    dura: f32,
    /// Por onde a leitura vai: as falas só andam para a frente.
    aqui: usize,
    pergunta: bool,
    grito: bool,
}

impl Dito {
    fn novo(texto: &str, agora: f32) -> Self {
        let dura = duracao(texto);
        Self { chaves: soletrar(texto, dura), inicio: agora, dura, aqui: 0, pergunta: texto.trim_end().ends_with('?'), grito: texto.contains('!') }
    }

    /// Quanto de cada forma (aberta, bico, larga, fechada) a boca faz agora. A janela olha um
    /// pouco à frente: a boca já se arma para o som seguinte.
    fn boca(&mut self, agora: f32) -> [f32; 4] {
        const ANTES: f32 = 0.045;
        const DEPOIS: f32 = 0.075;
        let t = agora - self.inicio;
        let fim = |i: usize, chaves: &[(f32, Visema, f32)]| chaves.get(i + 1).map_or(self.dura, |c| c.0);
        while self.aqui < self.chaves.len() && fim(self.aqui, &self.chaves) < t - ANTES {
            self.aqui += 1;
        }
        let mut formas = [0.0; 4];
        for i in self.aqui..self.chaves.len() {
            let (comeca, forma, forca) = self.chaves[i];
            if comeca > t + DEPOIS {
                break;
            }
            let cobre = (fim(i, &self.chaves).min(t + DEPOIS) - comeca.max(t - ANTES)).max(0.0) / (ANTES + DEPOIS);
            if forma != Visema::Neutra {
                formas[forma as usize - 1] += cobre * forca;
            }
        }
        formas
    }
}

/// O que se sente, de 0 a 1 cada coisa. A expressão é a soma.
#[derive(Clone, Copy, Default, Debug)]
pub struct Cara {
    pub alegria: f32,
    pub raiva: f32,
    pub medo: f32,
    pub tristeza: f32,
    pub desprezo: f32,
}

impl Cara {
    fn para(self, alvo: Cara, dt: f32) -> Cara {
        // A gente se assusta depressa e se acalma devagar.
        let vai = |a: f32, b: f32| a + (b - a) * (1.0 - (-dt * if b > a { 9.0 } else { 0.9 }).exp());
        Cara {
            alegria: vai(self.alegria, alvo.alegria),
            raiva: vai(self.raiva, alvo.raiva),
            medo: vai(self.medo, alvo.medo),
            tristeza: vai(self.tristeza, alvo.tristeza),
            desprezo: vai(self.desprezo, alvo.desprezo),
        }
    }

    fn mais(self, o: Cara) -> Cara {
        Cara {
            alegria: self.alegria + o.alegria,
            raiva: self.raiva + o.raiva,
            medo: self.medo + o.medo,
            tristeza: self.tristeza + o.tristeza,
            desprezo: self.desprezo + o.desprezo,
        }
    }
}

/// O temperamento de cada um: como olha, a cara de descanso, a pálpebra e a boca.
#[derive(Clone, Copy)]
pub struct Genio {
    pub modos: Modos,
    pub descanso: Cara,
    /// Quanto a pálpebra pesa, de 0 a 1.
    pub palpebra: f32,
    /// Quanto a boca se mexe ao falar: 1 é o comum, menos é voz mole.
    pub boca: f32,
}

impl Genio {
    pub const COMUM: Genio = Genio {
        modos: Modos { encara: 0.7, baixa: 0.3 },
        descanso: Cara { alegria: 0.0, raiva: 0.0, medo: 0.0, tristeza: 0.0, desprezo: 0.0 },
        palpebra: 0.0,
        boca: 1.0,
    };

    /// Gente de rua: cada um com a sua cara, mais aberta ou mais fechada.
    pub fn da_rua(semente: f32) -> Genio {
        let feitio = (semente * 1.37).fract().abs();
        let outro = (semente * 2.71).fract().abs();
        Genio {
            modos: Modos { encara: 0.55 + 0.25 * outro, baixa: 0.15 + 0.4 * (1.0 - outro) },
            descanso: Cara { raiva: 0.42 * (1.0 - feitio).powi(2), alegria: 0.35 * (feitio - 0.7).max(0.0), tristeza: 0.25 * (0.3 - outro).max(0.0), ..default() },
            palpebra: 0.12 * (semente * 0.53).fract().abs(),
            boca: 0.85 + 0.25 * outro,
        }
    }
}

/// O estado vivo de um rosto.
pub struct Rosto {
    pub olhar: Olhar,
    semente: f32,
    genio: Genio,
    cara: Cara,
    dito: Option<Dito>,
    /// Instante da última piscada fora do compasso.
    pisca: f32,
}

impl Rosto {
    pub fn novo(semente: f32, genio: Genio) -> Self {
        Self { olhar: Olhar::novo(semente.to_bits() as u64), semente, genio, cara: genio.descanso, dito: None, pisca: -9.0 }
    }

    pub fn dizer(&mut self, texto: &str, agora: f32) {
        self.dito = Some(Dito::novo(texto, agora));
    }

    /// Ainda há texto por dizer.
    pub fn dizendo(&self, agora: f32) -> bool {
        self.dito.as_ref().is_some_and(|d| agora < d.inicio + d.dura)
    }

    /// Avança só o olhar: é o que a cabeça segue, e vale também de longe.
    pub fn olhar_para(&mut self, cena: &Cena, agora: f32, dt: f32) {
        if self.olhar.mover(cena, self.genio.modos, agora, dt) {
            self.pisca = agora;
        }
    }

    /// Escreve a expressão nos pesos do modelo.
    pub fn expressar(&mut self, pesos: &mut [f32], alvos: &Alvos, sente: Cara, agora: f32, dt: f32) {
        if self.dito.as_ref().is_some_and(|d| agora >= d.inicio + d.dura) {
            self.dito = None;
        }
        let (mut pergunta, mut grito) = (0.0, 0.0);
        let mut boca = [0.0; 4];
        if let Some(dito) = &mut self.dito {
            boca = dito.boca(agora);
            (pergunta, grito) = (dito.pergunta as u8 as f32, dito.grito as u8 as f32);
        }

        self.cara = self.cara.para(self.genio.descanso.mais(sente), dt);
        let c = self.cara;
        let olho = self.olhar.olho();

        // Uma piscada de um sexto de segundo a cada três a seis segundos, cada um no seu compasso.
        let periodo = 2.8 + 3.4 * (self.semente * 0.731).fract().abs();
        let desde = (agora / periodo + self.semente).rem_euclid(1.0) * periodo;
        let fecha = |desde: f32| (1.0 - (desde - 0.085).abs() / 0.085).max(0.0);
        let piscada = fecha(desde).max(fecha(agora - self.pisca));
        // A pálpebra acompanha o olho: desce com ele e sobe com ele.
        let baixa = (-olho.y / OLHO_ALTO).max(0.0);
        let palpebra = (self.genio.palpebra + 0.26 * baixa - 0.5 * c.medo).max(0.0);

        let fala = self.genio.boca * (0.72 + 0.2 * grito);
        let mut por = |traco, valor| alvos.por(pesos, traco, valor);
        por(Traco::Piscar, piscada.max(palpebra));
        por(Traco::Boca, boca[0] * fala + 0.12 * c.medo);
        por(Traco::Bico, boca[1] * fala);
        por(Traco::Larga, boca[2] * fala * 0.55);
        por(Traco::Fechada, boca[3] * 0.9);
        por(Traco::Sorriso, 0.75 * c.alegria);
        por(Traco::Cenho, c.raiva + 0.25 * grito);
        por(Traco::Aflicao, c.tristeza + 0.45 * c.medo);
        por(Traco::Espanto, (0.9 * c.medo + 0.3 * pergunta + 0.35 * (olho.y / OLHO_ALTO).max(0.0)) * (1.0 - piscada));
        por(Traco::Nojo, c.desprezo + 0.12 * c.raiva);
        por(Traco::OlhoEsq, olho.x / GIRO_LADO);
        por(Traco::OlhoDir, -olho.x / GIRO_LADO);
        por(Traco::OlhoCima, olho.y / GIRO_ALTO);
        por(Traco::OlhoBaixo, -olho.y / GIRO_ALTO);
    }
}

// O globo não pode ser pedido além do que o alvo do modelo gira.
const _: () = assert!(OLHO_LADO <= GIRO_LADO && OLHO_ALTO <= GIRO_ALTO);

#[cfg(test)]
mod testes {
    use super::*;

    fn formas(texto: &str) -> Vec<Visema> {
        soletrar(texto, 1.0).into_iter().map(|c| c.1).collect()
    }

    #[test]
    fn a_boca_fecha_duas_vezes_em_mamae() {
        assert_eq!(formas("Mamãe").iter().filter(|&&v| v == Visema::Fechada).count(), 2);
        let mut dito = Dito::novo("Mamãe", 0.0);
        let mut fechou = 0;
        let mut estava = false;
        for quadro in 0..60 {
            let b = dito.boca(quadro as f32 / 60.0 * dito.dura);
            let fechada = b[3] > b[0].max(b[2]);
            fechou += (fechada && !estava) as u32;
            estava = fechada;
        }
        assert_eq!(fechou, 2);
    }

    #[test]
    fn a_fala_ocupa_o_tempo_dado_e_anda_para_a_frente() {
        for texto in ["", "...", "?!", "Pobreza não é defeito.", "—", "123", "Ah"] {
            let chaves = soletrar(texto, 2.0);
            assert!(chaves.windows(2).all(|p| p[0].0 < p[1].0), "{texto}");
            assert!(chaves.iter().all(|c| (0.0..2.0).contains(&c.0)), "{texto}");
            let mut dito = Dito::novo(texto, 5.0);
            for quadro in 0..400 {
                assert!(dito.boca(5.0 + quadro as f32 / 60.0).iter().all(|p| (0.0..=1.01).contains(p)), "{texto}");
            }
            // Terminada a fala, a boca descansa.
            assert_eq!(dito.boca(60.0), [0.0; 4]);
        }
    }

    #[test]
    fn alvos_sao_achados_pelo_nome() {
        let antigo: Vec<String> = ["piscar", "boca", "sorriso", "cenho"].map(String::from).to_vec();
        let alvos = Alvos::dos_nomes(&antigo);
        let mut rosto = Rosto::novo(3.0, Genio::COMUM);
        rosto.dizer("Uma palavra só!", 0.0);
        let mut pesos = [0.0; 4];
        for quadro in 0..600 {
            rosto.olhar_para(&Cena::default(), quadro as f32 / 60.0, 1.0 / 60.0);
            rosto.expressar(&mut pesos, &alvos, Cara { medo: 1.0, ..default() }, quadro as f32 / 60.0, 1.0 / 60.0);
            assert!(pesos.iter().all(|p| (0.0..=1.0).contains(p)));
        }
    }

    /// Todo modelo de perto traz todos os traços, na ordem que for, só na malha do rosto.
    #[test]
    fn os_modelos_trazem_todos_os_tracos() {
        let pasta = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/gente");
        let mut vistos = 0;
        for arquivo in std::fs::read_dir(pasta).unwrap().flatten() {
            let nome = arquivo.file_name().into_string().unwrap();
            if !nome.ends_with(".glb") || nome.contains("_longe") {
                continue;
            }
            // O cabeçalho JSON do .glb vem logo depois de vinte bytes.
            let dados = std::fs::read(arquivo.path()).unwrap();
            let tamanho = u32::from_le_bytes(dados[12..16].try_into().unwrap()) as usize;
            let json = std::str::from_utf8(&dados[20..20 + tamanho]).unwrap();
            let onde = json.find("\"targetNames\"").unwrap_or_else(|| panic!("{nome} não tem alvos"));
            let lista = &json[onde..onde + json[onde..].find(']').unwrap()];
            for traco in TRACOS {
                assert!(lista.contains(&format!("\"{traco}\"")), "{nome} sem {traco}");
            }
            assert_eq!(json.matches("\"targetNames\"").count(), 1, "{nome}: alvos em mais de uma malha");
            vistos += 1;
        }
        assert!(vistos >= 28, "só {vistos} modelos");
    }
}
