//! Almas: quem a pessoa é, separado de estar em cena. A cidade tem cinco mil almas permanentes
//! e umas centenas de corpos; a mesma pessoa de ontem sai da mesma casa hoje.
//!
//! Quem não tem corpo não é simulado: `Cidade::onde` diz onde cada alma está numa hora
//! qualquer, por conta pura, sem estado. Serve para a frente e para trás, e duas máquinas
//! calculam a mesma cidade. Aqui só entra `Sorte`.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    atmosfera::luz::Relogio,
    mundo::mapa::{Mapa, Sorte},
    povo::{
        gente::Tipo,
        rumos::{Rumos, Sitio, VIZINHANCA},
    },
};

/// Segundos de verdade em uma hora de jogo.
const SEGUNDOS: f32 = 1.0 / Relogio::RITMO;
/// Quanto tempo tem de haver entre dois compromissos em lugares diferentes, em horas: é o que
/// leva atravessar a vizinhança inteira (duas vezes `VIZINHANCA`) no passo mais lento.
#[cfg(test)]
pub const FOLGA: f32 = 2.0 * VIZINHANCA / (PASSO.0 * SEGUNDOS);
/// O passo de quem não tem corpo, em metros por segundo: do mais lento ao mais ligeiro.
const PASSO: (f32, f32) = (1.06, 1.38);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum Faz {
    Dormir,
    Trabalhar,
    Comer,
    Beber,
    Mercado,
    Agua,
    Rezar,
    Lojas,
    Aula,
    Sentar,
    Passear,
    Ronda,
    Recado,
}

impl Faz {
    /// Anda de lá para cá em vez de ficar num ponto.
    pub fn vaga(self) -> bool {
        matches!(self, Faz::Passear | Faz::Ronda | Faz::Recado)
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Compromisso {
    pub das: f32,
    pub faz: Faz,
    #[serde(default = "sempre")]
    pub chance: f32,
}

fn sempre() -> f32 {
    1.0
}

/// As agendas, lidas de `assets/rotinas.ron`.
#[derive(Resource, Debug, Deserialize)]
pub struct Rotinas {
    semana: HashMap<Tipo, Vec<Compromisso>>,
    #[serde(default)]
    domingo: HashMap<Tipo, Vec<Compromisso>>,
}

const TIPOS: [Tipo; 8] = [Tipo::Operario, Tipo::Mercador, Tipo::Estudante, Tipo::Guarda, Tipo::Mulher, Tipo::Senhora, Tipo::Velho, Tipo::Menino];

impl Rotinas {
    pub fn ler(texto: &str) -> Result<Self, String> {
        let mut rotinas: Self = ron::from_str(texto).map_err(|e| format!("rotinas.ron: {e}"))?;
        for tipo in TIPOS {
            if !rotinas.semana.contains_key(&tipo) {
                return Err(format!("rotinas.ron: falta o dia de {tipo:?}"));
            }
        }
        for (qual, dias) in [("semana", &mut rotinas.semana), ("domingo", &mut rotinas.domingo)] {
            for (tipo, dia) in dias.iter_mut() {
                dia.sort_by(|a, b| a.das.total_cmp(&b.das));
                if dia.is_empty() || dia.iter().any(|c| !(0.0..24.0).contains(&c.das) || !(0.0..=1.0).contains(&c.chance)) {
                    return Err(format!("rotinas.ron: {qual} de {tipo:?} tem hora ou chance fora do lugar"));
                }
                // O último do dia vale até o primeiro do dia seguinte: tem de ser certo.
                if dia.iter().all(|c| c.chance < 1.0) {
                    return Err(format!("rotinas.ron: {qual} de {tipo:?} não tem nenhum compromisso certo"));
                }
            }
        }
        Ok(rotinas)
    }

    /// Domingo é o dia que divide por sete.
    fn do_dia(&self, tipo: Tipo, dia: u32) -> &[Compromisso] {
        match self.domingo.get(&tipo) {
            Some(domingo) if dia % 7 == 0 => domingo,
            _ => &self.semana[&tipo],
        }
    }
}

/// Quem alguém é. Cabe em vinte e poucos bytes.
#[derive(Clone, Copy, Debug)]
pub struct Alma {
    pub tipo: Tipo,
    pub semente: u32,
    /// Onde mora, onde trabalha e onde bebe: destinos de `Rumos`.
    pub casa: u16,
    pub oficio: u16,
    pub vicio: u16,
    /// Até onde vai quando anda sem rumo.
    pub volta: u16,
    /// O mercado, a bica, a igreja, a loja e a praça mais perto de casa; a própria casa quando
    /// não há nenhum na vizinhança.
    pub perto: [u16; 5],
    /// Adiantado ou atrasado em relação à agenda, em minutos.
    pub fase: i8,
    /// Metros por segundo.
    pub passo: f32,
}

/// Onde uma alma está.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paradeiro {
    /// Num lugar. `dentro`: do lado de dentro, sem corpo na rua.
    Em { destino: u16, dentro: bool, faz: Faz },
    /// A caminho de `para`, tendo andado `andou` metros desde `de`. `volta`: já está voltando
    /// pelo mesmo caminho, e o que busca é `de`.
    Indo { de: u16, para: u16, andou: f32, volta: bool, faz: Faz },
}

impl Paradeiro {
    pub fn na_rua(&self) -> bool {
        !matches!(self, Paradeiro::Em { dentro: true, .. })
    }
}

fn acaso(semente: u32, dia: u32, qual: u32) -> f32 {
    let mut x = semente ^ dia.wrapping_mul(0x9e37_79b9) ^ qual.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// A cidade inteira: as almas e as agendas.
#[derive(Resource)]
pub struct Cidade {
    pub almas: Vec<Alma>,
    pub rotinas: Rotinas,
}

impl Cidade {
    /// Povoa a cidade. `tipos` é a mistura de gente (um tipo por figurino que existe): as almas
    /// saem na mesma proporção. Tudo de `semente`, nada do relógio do sistema.
    pub fn nova(rumos: &Rumos, rotinas: Rotinas, tipos: &[Tipo], quantas: usize, semente: u64) -> Self {
        let casas: Vec<u16> = (0..rumos.destinos.len() as u16).filter(|&d| rumos.destinos[d as usize].sitio == Sitio::Casa).collect();
        let mut sorte = Sorte::nova(semente);
        let mut almas = Vec::with_capacity(quantas);
        // A vizinhança é da casa, não de quem mora nela: acha-se uma vez por casa.
        const SITIOS: [Sitio; 8] = [Sitio::Mercado, Sitio::Agua, Sitio::Igreja, Sitio::Loja, Sitio::Praca, Sitio::Obra, Sitio::Taberna, Sitio::Escola];
        let vizinhancas: Vec<([Option<u16>; 8], Vec<u16>)> = casas
            .iter()
            .map(|&casa| {
                // Para andar sem rumo: um lugar qualquer da vizinhança que não seja a própria casa.
                let arredores = (0..rumos.destinos.len() as u16).filter(|&d| d != casa && rumos.entre(casa, d).is_some_and(|m| (40.0..=VIZINHANCA).contains(&m))).collect();
                (SITIOS.map(|sitio| rumos.vizinho(casa, sitio)), arredores)
            })
            .collect();
        while almas.len() < quantas && !casas.is_empty() && !tipos.is_empty() {
            let tipo = tipos[sorte.ate(tipos.len())];
            let qual = sorte.ate(casas.len());
            let (casa, (vizinhos, arredores)) = (casas[qual], &vizinhancas[qual]);
            let perto = |sitio: Sitio| vizinhos[SITIOS.iter().position(|&s| s == sitio).unwrap()].unwrap_or(casa);
            let oficio = match tipo {
                Tipo::Operario | Tipo::Menino => perto(Sitio::Obra),
                Tipo::Mercador => perto(Sitio::Loja),
                Tipo::Estudante => vizinhos[7].unwrap_or(perto(Sitio::Loja)),
                _ => casa,
            };
            let volta = if arredores.is_empty() { casa } else { arredores[sorte.ate(arredores.len())] };
            almas.push(Alma {
                perto: [Sitio::Mercado, Sitio::Agua, Sitio::Igreja, Sitio::Loja, Sitio::Praca].map(perto),
                tipo,
                semente: sorte.proximo(),
                casa,
                oficio,
                vicio: perto(Sitio::Taberna),
                volta,
                fase: sorte.entre(-20.0, 20.0) as i8,
                passo: sorte.entre(PASSO.0, PASSO.1) * if tipo == Tipo::Velho { 0.8 } else { 1.0 },
            });
        }
        Self { almas, rotinas }
    }

    /// Onde se faz cada coisa, para esta alma, e se é do lado de dentro.
    fn lugar(&self, rumos: &Rumos, alma: &Alma, faz: Faz, antes: u16) -> (u16, bool) {
        let [mercado, agua, igreja, loja, praca] = alma.perto;
        match faz {
            Faz::Dormir => (alma.casa, true),
            Faz::Trabalhar => (alma.oficio, rumos.destinos[alma.oficio as usize].sitio.dentro()),
            // Come onde estava, sentado no meio-fio.
            Faz::Comer => (antes, false),
            Faz::Beber => (alma.vicio, alma.vicio != alma.casa),
            Faz::Mercado => (mercado, false),
            Faz::Agua => (agua, false),
            Faz::Rezar => (igreja, false),
            Faz::Lojas => (loja, loja != alma.casa),
            Faz::Aula => (alma.oficio, alma.oficio != alma.casa),
            Faz::Sentar => (praca, false),
            Faz::Passear | Faz::Ronda | Faz::Recado => (alma.casa, false),
        }
    }

    /// Os compromissos que valem num dia, com a hora já corrigida pela fase da alma. Horas
    /// contadas do começo de `dia`.
    fn dia_de(&self, alma: &Alma, dia: u32) -> impl Iterator<Item = (f32, Faz)> + '_ {
        let (semente, fase) = (alma.semente, alma.fase as f32 / 60.0);
        self.rotinas.do_dia(alma.tipo, dia).iter().enumerate().filter(move |(i, c)| c.chance >= 1.0 || acaso(semente, dia, *i as u32) < c.chance).map(move |(_, c)| (c.das + fase, c.faz))
    }

    /// Onde a alma está, a esta hora deste dia. Conta pura.
    pub fn onde(&self, rumos: &Rumos, alma: &Alma, hora: f32, dia: u32) -> Paradeiro {
        // A linha do tempo em volta de agora: ontem, hoje e amanhã, em horas a partir de hoje.
        let linha = (dia.saturating_sub(1)..=dia + 1).flat_map(|d| self.dia_de(alma, d).map(move |(das, faz)| (das + 24.0 * (d as f32 - dia as f32), faz)));
        // O compromisso em curso, o anterior a ele e o seguinte.
        let (mut antes, mut atual, mut seguinte) = (None, None, None);
        // Para saber onde o anterior aconteceu é preciso o lugar de quem veio antes dele.
        let mut onde_estava = alma.casa;
        let mut lugar_de_antes = alma.casa;
        for (das, faz) in linha {
            if das > hora {
                seguinte = Some(das);
                break;
            }
            if let Some((_, faz_velho)) = atual {
                lugar_de_antes = self.lugar(rumos, alma, faz_velho, onde_estava).0;
                onde_estava = lugar_de_antes;
            }
            (antes, atual) = (atual, Some((das, faz)));
        }
        let _ = antes;
        let Some((desde, faz)) = atual else { return Paradeiro::Em { destino: alma.casa, dentro: true, faz: Faz::Dormir } };
        let (de, (para, dentro)) = (lugar_de_antes, self.lugar(rumos, alma, faz, lugar_de_antes));
        let por_hora = SEGUNDOS * alma.passo;
        let andou = (hora - desde) * por_hora;
        let trajeto = if de == para { 0.0 } else { rumos.entre(de, para).unwrap_or(0.0) };
        if andou < trajeto {
            return Paradeiro::Indo { de, para, andou, volta: false, faz };
        }
        // Quem anda sem rumo vai e volta entre o ponto de partida e um lugar da vizinhança, e
        // está de volta na hora do próximo compromisso.
        if let Some(ida) = rumos.entre(para, alma.volta).filter(|&m| faz.vaga() && alma.volta != para && m > 1.0) {
            let chegou = desde + trajeto / por_hora;
            let fase = ((hora - chegou) * por_hora).rem_euclid(2.0 * ida);
            let (vai, voltando) = if fase <= ida { (fase, false) } else { (2.0 * ida - fase, true) };
            let resta = seguinte.map_or(f32::MAX, |fim| (fim - hora) * por_hora);
            let (andou, volta) = if resta < vai { (resta.max(0.0), true) } else { (vai, voltando) };
            if andou > 0.5 {
                return Paradeiro::Indo { de: para, para: alma.volta, andou, volta, faz };
            }
        }
        Paradeiro::Em { destino: para, dentro, faz }
    }

    /// O ponto do mapa de um paradeiro, e as duas esquinas entre as quais fica.
    pub fn ponto(&self, mapa: &Mapa, rumos: &Rumos, paradeiro: &Paradeiro) -> (Vec2, u32, u32) {
        match *paradeiro {
            Paradeiro::Em { destino, .. } => {
                let no = rumos.no(destino);
                (mapa.nos[no as usize], no, no)
            }
            Paradeiro::Indo { de, para, andou, .. } => {
                let (a, b, t) = rumos.rumo(para).trecho(mapa, rumos.no(de), andou);
                (mapa.nos[a as usize].lerp(mapa.nos[b as usize], t), a, b)
            }
        }
    }
}

pub fn carregar_rotinas() -> Result<Rotinas, String> {
    let caminho = bevy::asset::io::file::FileAssetReader::get_base_path().join("assets/rotinas.ron");
    Rotinas::ler(&std::fs::read_to_string(&caminho).map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?)
}

#[cfg(test)]
pub mod testes {
    use super::*;

    pub fn cidade() -> (Mapa, Rumos, Cidade) {
        let mapa = Mapa::carregar().unwrap();
        let rumos = Rumos::novos(&mapa);
        let rotinas = Rotinas::ler(include_str!("../../assets/rotinas.ron")).unwrap();
        // A mistura de gente dos figurinos do jogo, mais ou menos.
        let tipos = [Tipo::Operario, Tipo::Operario, Tipo::Operario, Tipo::Mulher, Tipo::Mulher, Tipo::Mercador, Tipo::Estudante, Tipo::Senhora, Tipo::Velho, Tipo::Menino, Tipo::Guarda];
        let cidade = Cidade::nova(&rumos, rotinas, &tipos, 2000, 1865);
        (mapa, rumos, cidade)
    }

    #[test]
    fn a_agenda_do_jogo_e_valida_e_da_tempo_de_chegar() {
        let rotinas = Rotinas::ler(include_str!("../../assets/rotinas.ron")).unwrap();
        assert!(FOLGA < 3.0, "a folga pedida passou de três horas: {FOLGA}");
        // Entre dois compromissos que podem ser em lugares diferentes, pelo menos a folga.
        // Comer é onde se estava, e não conta.
        for dias in [&rotinas.semana, &rotinas.domingo] {
            for (tipo, dia) in dias {
                let muda: Vec<&Compromisso> = dia.iter().filter(|c| c.faz != Faz::Comer).collect();
                for (i, c) in muda.iter().enumerate() {
                    let seguinte = muda[(i + 1) % muda.len()];
                    let espera = (seguinte.das - c.das).rem_euclid(24.0);
                    assert!(seguinte.faz == c.faz || espera >= FOLGA || muda.len() == 1, "{tipo:?}: de {:?} às {} para {:?} às {} são só {espera} h", c.faz, c.das, seguinte.faz, seguinte.das);
                }
            }
        }
        assert!(Rotinas::ler("(semana: {})").is_err());
    }

    #[test]
    fn a_cidade_e_a_mesma_de_uma_vez_para_outra() {
        let (_, rumos, cidade) = cidade();
        let outra = Cidade::nova(&rumos, Rotinas::ler(include_str!("../../assets/rotinas.ron")).unwrap(), &[Tipo::Operario, Tipo::Operario, Tipo::Operario, Tipo::Mulher, Tipo::Mulher, Tipo::Mercador, Tipo::Estudante, Tipo::Senhora, Tipo::Velho, Tipo::Menino, Tipo::Guarda], 2000, 1865);
        assert_eq!(cidade.almas.len(), 2000);
        for (a, b) in cidade.almas.iter().zip(&outra.almas) {
            assert!(a.semente == b.semente && a.casa == b.casa && a.oficio == b.oficio && a.tipo == b.tipo);
            // O mesmo instante dá a mesma resposta, perguntado duas vezes e em qualquer ordem.
            assert_eq!(cidade.onde(&rumos, a, 14.25, 3), outra.onde(&rumos, b, 14.25, 3));
        }
        // O mercador de hoje é o de ontem, na mesma loja.
        let mercador = cidade.almas.iter().find(|a| a.tipo == Tipo::Mercador && a.oficio != a.casa).unwrap();
        for dia in 1..6 {
            assert_eq!(cidade.onde(&rumos, mercador, 10.0, dia), Paradeiro::Em { destino: mercador.oficio, dentro: true, faz: Faz::Trabalhar });
        }
    }

    #[test]
    fn ninguem_some_nem_voa_em_nenhum_minuto_do_dia() {
        let (mapa, rumos, cidade) = cidade();
        let mut pior = 0.0_f32;
        // Uma alma em cada sete, minuto a minuto, por dois dias que incluem o domingo.
        for alma in cidade.almas.iter().step_by(7) {
            let mut antes: Option<Vec2> = None;
            for minuto in 0..(48 * 60) {
                let (dia, hora) = (6 + minuto / 1440, (minuto % 1440) as f32 / 60.0);
                let ponto = cidade.ponto(&mapa, &rumos, &cidade.onde(&rumos, alma, hora, dia)).0;
                if let Some(antes) = antes {
                    // Um minuto de jogo são dois segundos: a 3 m/s, seis metros.
                    let andou = antes.distance(ponto);
                    pior = pior.max(andou);
                    assert!(andou <= 6.0, "{:?} andou {andou} m no minuto {minuto} (dia {dia}, {hora} h): {:?}", alma.tipo, cidade.onde(&rumos, alma, hora, dia));
                }
                antes = Some(ponto);
            }
        }
        assert!(pior > 1.5, "ninguém se mexeu: {pior}");
    }

    #[test]
    fn a_cidade_muda_de_cara_conforme_a_hora() {
        let (mapa, rumos, cidade) = cidade();
        let na_rua = |hora: f32, dia: u32| cidade.almas.iter().filter(|a| cidade.onde(&rumos, a, hora, dia).na_rua()).count();
        let (manha, madrugada, noite) = (na_rua(9.0, 3), na_rua(3.0, 3), na_rua(20.0, 3));
        println!("na rua: {madrugada} às 3, {manha} às 9, {noite} às 20, {} ao meio-dia de domingo", na_rua(12.0, 7));
        assert!(manha >= 3 * madrugada.max(1) && manha > 500, "às 9 há {manha} na rua, às 3 há {madrugada}");
        assert!(noite < manha);
        // Na feira, de manhã, pelo menos o triplo da madrugada.
        let feira = mapa.lugar("siennaia").unwrap().vista;
        let na_feira = |hora: f32| cidade.almas.iter().filter(|a| {
            let onde = cidade.onde(&rumos, a, hora, 3);
            onde.na_rua() && cidade.ponto(&mapa, &rumos, &onde).0.distance(feira) < 220.0
        }).count();
        println!("perto da Siénnaia: {} às 3, {} às 9", na_feira(3.0), na_feira(9.0));
        assert!(na_feira(9.0) >= 3 * na_feira(3.0).max(1), "feira às 9: {}, às 3: {}", na_feira(9.0), na_feira(3.0));
        // Domingo a obra está vazia.
        let na_obra = |dia: u32| cidade.almas.iter().filter(|a| a.tipo == Tipo::Operario && matches!(cidade.onde(&rumos, a, 10.0, dia), Paradeiro::Em { faz: Faz::Trabalhar, .. })).count();
        assert!(na_obra(3) > 100 && na_obra(7) == 0, "obra: {} na quarta, {} no domingo", na_obra(3), na_obra(7));
    }

    #[test]
    fn o_operario_vai_da_obra_a_taberna_e_para_casa() {
        let (_, rumos, cidade) = cidade();
        // Um operário com obra e taberna na vizinhança, num dia em que bebe.
        let (alma, dia) = cidade
            .almas
            .iter()
            .filter(|a| a.tipo == Tipo::Operario && a.oficio != a.casa && a.vicio != a.casa)
            .find_map(|a| (1..7).find(|&dia| matches!(cidade.onde(&rumos, a, 21.9, dia), Paradeiro::Em { faz: Faz::Beber, .. })).map(|dia| (a, dia)))
            .unwrap();
        let em = |hora: f32| cidade.onde(&rumos, alma, hora + alma.fase as f32 / 60.0, dia);
        assert_eq!(em(18.0), Paradeiro::Em { destino: alma.oficio, dentro: false, faz: Faz::Trabalhar });
        assert!(matches!(em(19.1), Paradeiro::Indo { para, faz: Faz::Beber, .. } if para == alma.vicio));
        assert_eq!(em(22.3), Paradeiro::Em { destino: alma.vicio, dentro: true, faz: Faz::Beber });
        assert!(matches!(em(22.6), Paradeiro::Indo { para, faz: Faz::Dormir, .. } if para == alma.casa));
        assert_eq!(em(4.0), Paradeiro::Em { destino: alma.casa, dentro: true, faz: Faz::Dormir });
    }
}
