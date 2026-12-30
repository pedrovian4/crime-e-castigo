//! Memória e boato. O que o jogador faz numa rua chega à outra antes dele.
//!
//! Cada pessoa guarda os quatro fatos mais marcantes que viveu com ele; o que sente (medo e
//! estima) sai deles. Um fato visto por alguém vira boato, e o boato anda de boca em boca
//! quando duas almas param no mesmo lugar: um bit por boato, um XOR por par. A cada hora em
//! que é contado ele perde nitidez, até ninguém mais saber de quem se fala.
//!
//! Tudo aqui é conta pura; o acaso vem de `Sorte`.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    atmosfera::luz::{Atmosfera, Relogio},
    interface::entrada::Intencao,
    jogo::{
        eventos::{EventoOcorreu, Historia},
        jogador::Jogador,
        vida::{Fase, Vida},
    },
    mundo::mapa::{Mapa, Sorte},
    povo::{
        almas::{Cidade, Faz, Paradeiro},
        gente::Tipo,
        multidao::{Moradores, Pessoa},
        rumos::Rumos,
    },
};

/// Quantos boatos correm ao mesmo tempo: um bit para cada.
pub const VIVOS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Feito {
    #[default]
    Nada,
    Empurrou,
    Furtou,
    Bateu,
    Esmola,
    Comprou,
    Provocou,
    Encarou,
    Ajudou,
    Desculpou,
    /// Andou com o machado à mostra.
    Ameacou,
    /// O crime. O boato dele nasce sem dono.
    Matou,
    /// O que a cidade conta de uma vida passada.
    Sumiu,
}

impl Feito {
    pub const TODOS: [Feito; 12] = [
        Feito::Empurrou, Feito::Furtou, Feito::Bateu, Feito::Esmola, Feito::Comprou, Feito::Provocou, Feito::Encarou, Feito::Ajudou, Feito::Desculpou, Feito::Ameacou,
        Feito::Matou, Feito::Sumiu,
    ];

    /// O feito que `--boato` e `cenas.ron` chamam por este nome.
    pub fn de_nome(nome: &str) -> Option<Feito> {
        Some(match nome {
            "empurrou" => Feito::Empurrou,
            "furtou" => Feito::Furtou,
            "bateu" => Feito::Bateu,
            "esmola" => Feito::Esmola,
            "provocou" => Feito::Provocou,
            "ameacou" => Feito::Ameacou,
            "ajudou" => Feito::Ajudou,
            "comprou" => Feito::Comprou,
            _ => return None,
        })
    }

    /// O que deixa em quem viveu: medo e estima.
    pub fn marca(self) -> (f32, f32) {
        match self {
            Feito::Nada | Feito::Sumiu => (0.0, 0.0),
            Feito::Ameacou => (35.0, -30.0),
            Feito::Empurrou => (10.0, -15.0),
            Feito::Furtou => (5.0, -40.0),
            Feito::Bateu => (50.0, -50.0),
            Feito::Esmola => (0.0, 30.0),
            Feito::Comprou => (0.0, 5.0),
            Feito::Provocou => (5.0, -20.0),
            Feito::Encarou => (8.0, -5.0),
            Feito::Ajudou => (-10.0, 25.0),
            Feito::Desculpou => (-5.0, 15.0),
            Feito::Matou => (80.0, -80.0),
        }
    }

    /// O quanto marca: é o que decide qual lembrança sai para outra entrar, e se vira boato.
    pub fn peso(self) -> f32 {
        let (medo, estima) = self.marca();
        medo.abs() + estima.abs()
    }

    /// Violência não se esquece.
    pub fn violento(self) -> bool {
        matches!(self, Feito::Bateu | Feito::Matou | Feito::Ameacou)
    }

    /// Só vira conversa o que pesa mais de 20.
    pub fn vira_boato(self) -> bool {
        self.peso() > 20.0
    }

    /// Quanto esquenta a polícia quando chega a um guarda.
    pub fn gravidade(self) -> f32 {
        match self {
            Feito::Furtou => 8.0,
            Feito::Bateu => 22.0,
            Feito::Ameacou => 14.0,
            Feito::Empurrou | Feito::Provocou => 4.0,
            // A polícia não precisa de boato para saber da velha: a história cuida disso.
            _ => 0.0,
        }
    }
}

/// Um fato vivido com o jogador. `forca` vale 100 para uma vez; repetir soma.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Fato {
    pub oque: Feito,
    pub dia: u16,
    pub forca: u8,
}

impl Fato {
    /// A força que resta: cai pela metade a cada três dias, menos a da violência.
    fn resta(&self, dia: u32) -> f32 {
        let dias = dia.saturating_sub(self.dia as u32) as f32;
        self.forca as f32 / 100.0 * if self.oque.violento() { 1.0 } else { 0.5_f32.powf(dias / 3.0) }
    }
}

/// O que alguém sabe do jogador.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Memoria {
    /// Os quatro fatos mais marcantes que viveu com ele.
    pub fatos: [Fato; 4],
    /// Os boatos que já ouviu: um bit para cada um dos que correm.
    pub ouviu: u64,
}

/// Como alguém trata o jogador.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, PartialOrd, Ord)]
pub enum Atitude {
    Amiga,
    #[default]
    Neutra,
    /// Resposta curta, olhar que desvia.
    Reservada,
    /// Segura a bolsa; o preço sobe.
    Desconfiada,
    /// Muda de calçada; a roda se cala.
    ComMedo,
    /// Recusa vender, xinga, chama o guarda.
    Hostil,
}

impl Memoria {
    pub fn vazia(&self) -> bool {
        self.ouviu == 0 && self.fatos.iter().all(|f| f.oque == Feito::Nada)
    }

    /// Guarda um fato. O mesmo feito de novo reforça a lembrança que já havia; um novo entra no
    /// lugar do mais fraco.
    pub fn lembrar(&mut self, feito: Feito, dia: u32) {
        if feito == Feito::Nada {
            return;
        }
        if let Some(fato) = self.fatos.iter_mut().find(|f| f.oque == feito) {
            let soma = (fato.resta(dia) * 100.0 + 100.0).min(250.0);
            (fato.dia, fato.forca) = (dia as u16, soma as u8);
            return;
        }
        let pesa = |f: &Fato| f.resta(dia) * f.oque.peso();
        let fraco = self.fatos.iter_mut().min_by(|a, b| pesa(a).total_cmp(&pesa(b))).unwrap();
        if pesa(fraco) < feito.peso() {
            *fraco = Fato { oque: feito, dia: dia as u16, forca: 100 };
        }
    }

    /// Medo e estima, de -100 a 100: o que viveu, mais a metade do que ouviu contar e ligou a
    /// ele. `liga` diz, para cada boato que corre, o quanto esta pessoa o reconhece (0 a 1).
    pub fn sente(&self, dia: u32, boatos: &Boatos, liga: impl Fn(usize, &Boato) -> f32) -> (f32, f32) {
        let (mut medo, mut estima) = (0.0, 0.0);
        for fato in &self.fatos {
            let (m, e) = fato.oque.marca();
            let resta = fato.resta(dia);
            (medo, estima) = (medo + m * resta, estima + e * resta);
        }
        let mut ouviu = self.ouviu;
        while ouviu != 0 {
            let qual = ouviu.trailing_zeros() as usize;
            ouviu &= ouviu - 1;
            if let Some(boato) = boatos.vivos[qual] {
                let (m, e) = boato.feito.marca();
                let peso = 0.5 * liga(qual, &boato);
                (medo, estima) = (medo + m * peso, estima + e * peso);
            }
        }
        (medo.clamp(-100.0, 100.0), estima.clamp(-100.0, 100.0))
    }

    /// Como trata o jogador. `briga` diz se esta pessoa é das que compram briga: as outras, no
    /// pior caso, desconfiam. É o que impede a cidade inteira de virar inimiga.
    pub fn atitude(&self, dia: u32, boatos: &Boatos, briga: bool, liga: impl Fn(usize, &Boato) -> f32) -> Atitude {
        if self.vazia() {
            return Atitude::Neutra;
        }
        let (medo, estima) = self.sente(dia, boatos, liga);
        if medo >= 40.0 {
            Atitude::ComMedo
        } else if estima <= -45.0 {
            if briga { Atitude::Hostil } else { Atitude::Desconfiada }
        } else if estima <= -25.0 || medo >= 20.0 {
            Atitude::Desconfiada
        } else if estima <= -8.0 || medo >= 8.0 {
            Atitude::Reservada
        } else if estima >= 25.0 {
            Atitude::Amiga
        } else {
            Atitude::Neutra
        }
    }
}

/// O quanto um boato ainda aponta para alguém.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Idade {
    Fresco,
    Contado,
    Lenda,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Boato {
    pub feito: Feito,
    /// Onde aconteceu.
    pub onde: (f32, f32),
    pub dia: u16,
    /// O quanto a descrição ainda aponta para o jogador, de 0 a 1.
    pub nitidez: f32,
    pub exagero: u8,
    /// Já chegou a um guarda.
    pub na_policia: bool,
    /// Quantas almas já ouviram, e até onde foi (metros, a metade delas mora mais perto que isso).
    pub ouvintes: u32,
    pub alcance: f32,
}

impl Boato {
    /// Fresco é o de quem viu; contado, o que já passou por várias bocas; lenda, o que não
    /// aponta mais para ninguém. O que nasceu sem dono (o crime) envelhece com os dias.
    pub fn idade(&self, dia: u32) -> Idade {
        if self.feito == Feito::Matou {
            return match dia.saturating_sub(self.dia as u32) {
                0 => Idade::Fresco,
                1..=5 => Idade::Contado,
                _ => Idade::Lenda,
            };
        }
        if self.nitidez >= 0.6 && self.exagero == 0 {
            Idade::Fresco
        } else if self.nitidez >= 0.2 && self.exagero < 4 {
            Idade::Contado
        } else {
            Idade::Lenda
        }
    }

    /// O quanto alguém neste ponto liga a história ao jogador que tem na frente. Cai com a
    /// distância do bairro onde aconteceu, com a noite, e pela metade sem o chapéu.
    pub fn liga(&self, ponto: Vec2, de_chapeu: bool, noite: f32) -> f32 {
        let longe = ((ponto.distance(Vec2::from(self.onde)) - 400.0) / 800.0).clamp(0.0, 1.0);
        self.nitidez * nitidez_de(de_chapeu, noite) * (1.0 - 0.6 * longe)
    }

    /// O que pesa na disputa por um lugar entre os que correm.
    fn vigor(&self, dia: u32) -> f32 {
        self.feito.peso() * if self.feito.violento() { 1.0 } else { 0.5_f32.powf(dia.saturating_sub(self.dia as u32) as f32 / 3.0) }
    }

    /// Corre por aqui? Vale para quem não tem alma (passante, feirante, gente de roda): se o
    /// lugar está dentro do que o boato já andou, metade deles ouviu.
    pub fn corre_em(&self, ponto: Vec2, semente: f32, qual: usize) -> bool {
        self.ouvintes >= 3 && ponto.distance(Vec2::from(self.onde)) <= self.alcance.max(60.0) && (semente * 7.31 + qual as f32 * 1.93).sin() > 0.0
    }
}

/// Os boatos que correm.
#[derive(Resource, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Boatos {
    pub vivos: Vec<Option<Boato>>,
    /// Nascidos sem alma por perto: a quem contar primeiro (qual boato, onde, a quantos).
    #[serde(skip)]
    pub a_semear: Vec<(usize, Vec2, usize)>,
    /// O lugar que acabou de trocar de boato: quem tinha ouvido o velho esquece.
    #[serde(skip)]
    pub trocado: Option<usize>,
}

impl Default for Boatos {
    fn default() -> Self {
        Self { vivos: vec![None; VIVOS], a_semear: Vec::new(), trocado: None }
    }
}

/// A nitidez com que um feito do jogador entra na boca do povo. O chapéu furado é o que todo
/// mundo descreve: com ele, a descrição é a dele; sem ele, a de um estudante qualquer.
pub fn nitidez_de(de_chapeu: bool, noite: f32) -> f32 {
    let cara = if de_chapeu { 1.0 } else { 0.5 };
    cara * (1.0 - 0.4 * noite.clamp(0.0, 1.0))
}

impl Boatos {
    pub fn mascara(&self) -> u64 {
        self.vivos.iter().enumerate().fold(0, |m, (i, b)| m | (b.is_some() as u64) << i)
    }

    /// Um boato novo. Se não há lugar, o mais fraco dá o seu, e quem o tinha ouvido esquece.
    /// Devolve qual é, ou nada quando o feito não é assunto para ninguém.
    pub fn nascer(&mut self, feito: Feito, onde: Vec2, dia: u32, nitidez: f32, memorias: &mut [Memoria]) -> Option<usize> {
        if !feito.vira_boato() {
            return None;
        }
        // O mesmo feito no mesmo lugar e no mesmo dia é o mesmo assunto: fica mais nítido.
        if let Some((qual, velho)) = self.vivos.iter_mut().enumerate().find_map(|(i, b)| b.as_mut().filter(|b| b.feito == feito && b.dia as u32 == dia && Vec2::from(b.onde).distance(onde) < 150.0).map(|b| (i, b))) {
            velho.nitidez = velho.nitidez.max(nitidez);
            return Some(qual);
        }
        let novo = Boato { feito, onde: onde.into(), dia: dia as u16, nitidez: nitidez.clamp(0.0, 1.0), exagero: 0, na_policia: false, ouvintes: 0, alcance: 0.0 };
        let qual = match self.vivos.iter().position(Option::is_none) {
            Some(vago) => vago,
            None => {
                let (fraco, vigor) = self.vivos.iter().enumerate().map(|(i, b)| (i, b.unwrap().vigor(dia))).min_by(|a, b| a.1.total_cmp(&b.1))?;
                if vigor >= novo.vigor(dia) {
                    return None;
                }
                for memoria in memorias.iter_mut() {
                    memoria.ouviu &= !(1 << fraco);
                }
                self.trocado = Some(fraco);
                fraco
            }
        };
        self.vivos[qual] = Some(novo);
        Some(qual)
    }

    /// O boato mais recente que esta pessoa conhece, para ela contar.
    pub fn para_contar(&self, ouviu: u64) -> Option<(usize, &Boato)> {
        self.vivos.iter().enumerate().filter_map(|(i, b)| b.as_ref().filter(|_| ouviu & (1 << i) != 0).map(|b| (i, b))).max_by(|a, b| (a.1.dia, a.1.nitidez).partial_cmp(&(b.1.dia, b.1.nitidez)).unwrap())
    }

    /// Os boatos que correm neste ponto, para quem não tem alma.
    pub fn correm(&self, ponto: Vec2, semente: f32) -> u64 {
        self.vivos.iter().enumerate().fold(0, |m, (i, b)| m | (b.is_some_and(|b| b.corre_em(ponto, semente, i)) as u64) << i)
    }

    /// Outra vida começa: a cidade esquece tudo, menos uma história, que vira lenda.
    pub fn recomecar(&mut self) {
        let houve = self.vivos.iter().any(Option::is_some);
        *self = Self::default();
        if houve {
            self.vivos[0] = Some(Boato { feito: Feito::Sumiu, onde: (0.0, 0.0), dia: 0, nitidez: 0.0, exagero: 9, na_policia: true, ouvintes: 9999, alcance: 9999.0 });
        }
    }
}

/// A chance de dois que param juntos trocarem um boato numa hora.
const CONTA: f32 = 0.38;
/// O que o boato perde de nitidez a cada hora em que é contado.
const DESBOTA: f32 = 0.95;

/// Gente a esta distância se fala: a banca ao lado, o pátio do cortiço, a mesa da taberna.
const VIZINHO: f32 = 60.0;

/// Está em casa, de noite, dormindo? Então não ouve nem conta.
fn dorme(paradeiro: &Paradeiro, hora: f32) -> bool {
    matches!(paradeiro, Paradeiro::Em { faz: Faz::Dormir, .. }) && !(6.0..22.0).contains(&hora)
}

/// Uma hora de conversa na cidade. Quem está acordado e perto um do outro (a mesma banca, o
/// mesmo pátio, a mesma taberna) troca o que um sabe e o outro não. Devolve quantas vezes um
/// boato passou adiante.
pub fn propagar(cidade: &Cidade, rumos: &Rumos, mapa: &Mapa, memorias: &mut [Memoria], boatos: &mut Boatos, hora: f32, dia: u32, sorte: &mut Sorte) -> usize {
    let vivos = boatos.mascara();
    if vivos == 0 {
        return 0;
    }
    // Quem está em cada canto da cidade.
    let mut parados: Vec<((i32, i32), u32)> = cidade
        .almas
        .iter()
        .enumerate()
        .filter_map(|(i, alma)| {
            let paradeiro = cidade.onde(rumos, alma, hora, dia);
            let ponto = cidade.ponto(mapa, rumos, &paradeiro).0 / VIZINHO;
            (!dorme(&paradeiro, hora)).then_some(((ponto.x.floor() as i32, ponto.y.floor() as i32), i as u32))
        })
        .collect();
    parados.sort_unstable();
    let (mut passou, mut contados) = (0, 0u64);
    for grupo in parados.chunk_by(|a, b| a.0 == b.0) {
        if grupo.len() < 2 {
            continue;
        }
        // Cada um puxa conversa com outro dali, ao acaso.
        for (k, &(_, a)) in grupo.iter().enumerate() {
            let outro = (k + 1 + sorte.ate(grupo.len() - 1)) % grupo.len();
            let (a, b) = (a as usize, grupo[outro].1 as usize);
            let novos = (memorias[a].ouviu ^ memorias[b].ouviu) & vivos;
            if novos == 0 || sorte.entre(0.0, 1.0) >= CONTA {
                continue;
            }
            // Um assunto por conversa: um dos que só um dos dois sabe.
            let mut qual = novos;
            for _ in 0..sorte.ate(novos.count_ones() as usize) {
                qual &= qual - 1;
            }
            let bit = qual & qual.wrapping_neg();
            memorias[a].ouviu |= bit;
            memorias[b].ouviu |= bit;
            contados |= bit;
            passou += 1;
        }
    }
    // Contado, desbota; e uma vez em oito alguém aumenta.
    for (qual, boato) in boatos.vivos.iter_mut().enumerate() {
        if let Some(boato) = boato.as_mut().filter(|_| contados & (1 << qual) != 0) {
            boato.nitidez *= DESBOTA;
            if sorte.ate(8) == 0 {
                boato.exagero = boato.exagero.saturating_add(1);
            }
        }
    }
    passou
}

/// Conta a quem ouviu cada boato e até onde ele foi, para quem não tem alma saber se corre por ali.
pub fn medir(cidade: &Cidade, rumos: &Rumos, mapa: &Mapa, memorias: &[Memoria], boatos: &mut Boatos) {
    for (qual, boato) in boatos.vivos.iter_mut().enumerate() {
        let Some(boato) = boato else { continue };
        let origem = Vec2::from(boato.onde);
        let mut longe: Vec<f32> = cidade.almas.iter().zip(memorias).filter(|(_, m)| m.ouviu & (1 << qual) != 0).map(|(alma, _)| mapa.nos[rumos.no(alma.casa) as usize].distance(origem)).collect();
        longe.sort_by(f32::total_cmp);
        boato.ouvintes = longe.len() as u32;
        boato.alcance = longe.get(longe.len() / 2).copied().unwrap_or(0.0);
    }
}

/// As primeiras almas a saber de algo que aconteceu em `onde`: as `quantas` que estão mais perto agora.
pub fn semear(cidade: &Cidade, rumos: &Rumos, mapa: &Mapa, memorias: &mut [Memoria], qual: usize, onde: Vec2, quantas: usize, hora: f32, dia: u32) -> usize {
    let mut perto: Vec<(f32, usize)> = cidade
        .almas
        .iter()
        .enumerate()
        .filter_map(|(i, alma)| {
            let paradeiro = cidade.onde(rumos, alma, hora, dia);
            let d = cidade.ponto(mapa, rumos, &paradeiro).0.distance(onde);
            // Quem dorme não ouviu nada; e ninguém ouve a mais de duzentos metros.
            (d < 200.0 && !dorme(&paradeiro, hora)).then_some((d, i))
        })
        .collect();
    perto.sort_by(|a, b| a.0.total_cmp(&b.0));
    perto.truncate(quantas);
    for &(_, i) in &perto {
        memorias[i].ouviu |= 1 << qual;
    }
    perto.len()
}

/// Algum guarda já ouviu? Os boatos nítidos que chegam a um guarda esquentam a polícia uma
/// vez. Devolve quanto.
pub fn chegar_a_policia(cidade: &Cidade, memorias: &[Memoria], boatos: &mut Boatos) -> f32 {
    let guardas = cidade.almas.iter().zip(memorias).filter(|(alma, _)| alma.tipo == Tipo::Guarda).fold(0u64, |m, (_, memoria)| m | memoria.ouviu);
    let mut calor = 0.0;
    for (qual, boato) in boatos.vivos.iter_mut().enumerate() {
        if let Some(boato) = boato.as_mut().filter(|b| !b.na_policia && b.nitidez >= 0.3 && guardas & (1 << qual) != 0) {
            boato.na_policia = true;
            calor += boato.feito.gravidade() * boato.nitidez;
        }
    }
    calor
}

/// O texto de cada boato em cada idade, lido de `assets/boatos.ron`.
#[derive(Resource, Debug, Deserialize)]
pub struct Contos {
    boatos: HashMap<Feito, Conto>,
}

#[derive(Debug, Deserialize)]
struct Conto {
    fresco: String,
    contado: String,
    lenda: String,
    /// Como Porfíri diz que soube. Só para o que interessa à polícia.
    #[serde(default)]
    porfiri: String,
}

impl Contos {
    pub fn ler(texto: &str) -> Result<Self, String> {
        let contos: Self = ron::from_str(texto).map_err(|e| format!("boatos.ron: {e}"))?;
        if let Some(falta) = Feito::TODOS.iter().find(|f| contos.boatos.get(f).is_none_or(|c| c.fresco.is_empty() || c.contado.is_empty() || c.lenda.is_empty())) {
            return Err(format!("boatos.ron: faltam os três textos de {falta:?}"));
        }
        match Feito::TODOS.iter().find(|f| f.gravidade() > 0.0 && contos.boatos[f].porfiri.is_empty()) {
            Some(falta) => Err(format!("boatos.ron: falta o que Porfíri diz de {falta:?}")),
            None => Ok(contos),
        }
    }

    pub fn de(&self, boato: &Boato, dia: u32) -> &str {
        let conto = &self.boatos[&boato.feito];
        match boato.idade(dia) {
            Idade::Fresco => &conto.fresco,
            Idade::Contado => &conto.contado,
            Idade::Lenda => &conto.lenda,
        }
    }

    pub fn de_porfiri(&self, boato: &Boato) -> &str {
        &self.boatos[&boato.feito].porfiri
    }
}

/// Algo que alguém viveu com o jogador, ou o viu fazer.
#[derive(Message, Clone, Copy, Debug)]
pub struct Lembranca {
    pub quem: Entity,
    pub feito: Feito,
}

/// O que se guarda da cidade em cada vida: os boatos e a memória de quem tem alguma.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Lembrado {
    /// A semente com que a cidade foi povoada: com outra, as almas são outras e nada disto vale.
    semente: u64,
    boatos: Vec<Option<Boato>>,
    memorias: Vec<(u32, Memoria)>,
}

impl Lembrado {
    pub fn de(moradores: &Moradores, boatos: &Boatos) -> Self {
        Self {
            semente: moradores.semente,
            boatos: boatos.vivos.clone(),
            memorias: moradores.memorias.iter().enumerate().filter(|(_, m)| !m.vazia()).map(|(i, m)| (i as u32, *m)).collect(),
        }
    }

    pub fn devolver(self, moradores: &mut Moradores, boatos: &mut Boatos) {
        if self.semente != moradores.semente || self.boatos.len() != VIVOS {
            return;
        }
        boatos.vivos = self.boatos;
        for (i, memoria) in self.memorias {
            if let Some(lugar) = moradores.memorias.get_mut(i as usize) {
                *lugar = memoria;
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_message::<Lembranca>()
        .init_resource::<Boatos>()
        .add_systems(PreStartup, carregar)
        .add_systems(Update, (ensaiar, chapeu, registrar, correr, julgar, gaveta).chain().after(Fase::Gente).before(Fase::Bichos));
}

fn carregar(mut commands: Commands) -> Result {
    let caminho = bevy::asset::io::file::FileAssetReader::get_base_path().join("assets/boatos.ron");
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?;
    commands.insert_resource(Contos::ler(&texto)?);
    Ok(())
}

/// `--boato`: aos dois segundos, quem está a menos de doze metros viu o jogador fazer aquilo.
fn ensaiar(
    tempo: Res<Time>,
    config: Res<crate::config::Config>,
    jogador: Single<&Transform, With<Jogador>>,
    gente: Query<(Entity, &Pessoa, &Transform), Without<Jogador>>,
    mut lembrancas: MessageWriter<Lembranca>,
    mut feito: Local<bool>,
) {
    let Some(oque) = config.boato.as_deref().and_then(Feito::de_nome).filter(|_| !*feito && tempo.elapsed_secs() > 2.0) else { return };
    *feito = true;
    let aqui = jogador.translation.xz();
    let viram = gente.iter().filter(|(_, p, t)| !p.recolhido && t.translation.xz().distance_squared(aqui) < 12.0 * 12.0).map(|(quem, ..)| lembrancas.write(Lembranca { quem, feito: oque })).count();
    info!("ensaio: {viram} pessoas viram o jogador: {oque:?}");
}

/// O que Porfíri tem na gaveta: o boato mais nítido que já chegou a um guarda.
fn gaveta(boatos: Res<Boatos>, contos: Res<Contos>, mut historia: ResMut<Historia>) {
    if boatos.is_changed() {
        historia.boato = boatos.vivos.iter().flatten().filter(|b| b.na_policia && b.feito.gravidade() > 0.0).max_by(|a, b| a.nitidez.total_cmp(&b.nitidez)).map(|b| (b.nitidez, contos.de_porfiri(b).to_string()));
    }
}

/// Tirar e pôr o chapéu. É por ele que o descrevem.
fn chapeu(mut intencao: ResMut<Intencao>, mut vida: ResMut<Vida>, mut historia: ResMut<Historia>) {
    if !std::mem::take(&mut intencao.chapeu) {
        return;
    }
    vida.sem_chapeu = !vida.sem_chapeu;
    historia.pensamentos.push_back(if vida.sem_chapeu { "O chapéu debaixo do braço. Sem ele sou um estudante como outro qualquer." } else { "O chapéu de volta. Alto, redondo, furado: de longe se repara." }.into());
}

/// Guarda o que cada um viveu, e põe na boca do povo o que for assunto.
fn registrar(
    mut lembrancas: MessageReader<Lembranca>,
    mut ocorridos: MessageReader<EventoOcorreu>,
    (relogio, atmosfera, vida, mapa): (Res<Relogio>, Res<Atmosfera>, Res<Vida>, Res<Mapa>),
    mut boatos: ResMut<Boatos>,
    mut moradores: Option<ResMut<Moradores>>,
    mut gente: Query<(&mut Pessoa, &Transform)>,
    mut vida_numero: Local<u32>,
) {
    let mut nada = Vec::new();
    // Outra vida: a cidade recomeça limpa, com uma lenda a mais.
    if std::mem::replace(&mut *vida_numero, vida.vida_numero) != vida.vida_numero && *vida_numero > 1 {
        boatos.recomecar();
        if let Some(moradores) = moradores.as_deref_mut() {
            moradores.memorias.fill(Memoria::default());
        }
        for (mut p, _) in &mut gente {
            (p.memoria, p.atitude) = (Memoria::default(), Atitude::Neutra);
        }
    }
    // O crime corre a cidade sem apontar para ninguém.
    if ocorridos.read().any(|e| e.0 == "crime") {
        let onde = mapa.lugar("velha").map_or(Vec2::ZERO, |l| l.vista);
        let memorias = moradores.as_deref_mut().map_or(&mut nada, |m| &mut m.memorias);
        if let Some(qual) = boatos.nascer(Feito::Matou, onde, relogio.dia, 0.0, memorias) {
            boatos.a_semear.push((qual, onde, 12));
        }
    }
    for &Lembranca { quem, feito } in lembrancas.read() {
        let Ok((mut p, transform)) = gente.get_mut(quem) else { continue };
        let em = transform.translation.xz();
        p.memoria.lembrar(feito, relogio.dia);
        let memorias = moradores.as_deref_mut().map_or(&mut nada, |m| &mut m.memorias);
        if let Some(alma) = p.alma {
            if let Some(memoria) = memorias.get_mut(alma as usize) {
                memoria.fatos = p.memoria.fatos;
            }
        }
        let Some(qual) = boatos.nascer(feito, em, relogio.dia, nitidez_de(!vida.sem_chapeu, atmosfera.noite), memorias) else { continue };
        p.memoria.ouviu |= 1 << qual;
        match p.alma.and_then(|alma| memorias.get_mut(alma as usize)) {
            Some(memoria) => memoria.ouviu |= 1 << qual,
            // Um passante sem nome: conta aos três que estiverem mais perto.
            None => boatos.a_semear.push((qual, em, 3)),
        }
        debug!("boato {qual}: {feito:?} visto por {:?}", p.tipo);
    }
    // O lugar de um boato velho passou a outro: os corpos em cena esquecem o velho.
    if let Some(trocado) = boatos.trocado.take() {
        for (mut p, _) in &mut gente {
            p.memoria.ouviu &= !(1 << trocado);
        }
    }
}

/// A cada hora do relógio a cidade conversa; o que chega a um guarda esquenta a polícia.
fn correr(
    (relogio, mapa): (Res<Relogio>, Res<Mapa>),
    rumos: Option<Res<Rumos>>,
    moradores: Option<ResMut<Moradores>>,
    mut boatos: ResMut<Boatos>,
    mut vida: ResMut<Vida>,
    mut ultima: Local<Option<u32>>,
) {
    let (Some(rumos), Some(mut moradores)) = (rumos, moradores) else { return };
    let Moradores { cidade, memorias, .. } = &mut *moradores;
    let mut mexeu = false;
    for (qual, onde, quantos) in std::mem::take(&mut boatos.a_semear) {
        mexeu |= semear(cidade, &rumos, &mapa, memorias, qual, onde, quantos, relogio.hora, relogio.dia) > 0;
    }
    // Quem dormiu a noite inteira acorda com a cidade já tendo conversado.
    let agora = relogio.dia * 24 + relogio.hora as u32;
    let antes = ultima.replace(agora).unwrap_or(agora);
    for hora in antes.max(agora.saturating_sub(24)) + 1..=agora {
        let mut sorte = Sorte::nova(0x9E37_79B9 ^ (hora as u64 * 2_654_435_761 + vida.vida_numero as u64 * 97));
        let passou = propagar(cidade, &rumos, &mapa, memorias, &mut boatos, (hora % 24) as f32 + 0.5, hora / 24, &mut sorte);
        mexeu |= passou > 0;
        if passou > 0 {
            debug!("boatos: {passou} conversas às {} h do dia {}", hora % 24, hora / 24);
        }
    }
    if mexeu {
        medir(cidade, &rumos, &mapa, memorias, &mut boatos);
        let calor = chegar_a_policia(cidade, memorias, &mut boatos);
        if calor > 0.0 {
            vida.calor = (vida.calor + calor).min(100.0);
            debug!("boatos: chegou a um guarda, calor +{calor:.1}");
        }
    }
}

/// Até onde se julga quem passa, e de quantos em quantos quadros.
const JULGA_ATE: f32 = 30.0;
const VEZ: u32 = 8;

/// Como cada um por perto trata o jogador: o que viveu com ele e o que ouviu contar.
fn julgar(
    tempo: Res<Time>,
    (relogio, atmosfera, vida): (Res<Relogio>, Res<Atmosfera>, Res<Vida>),
    boatos: Res<Boatos>,
    conversa: Res<crate::jogo::conversa::Conversa>,
    jogador: Single<&Transform, With<Jogador>>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut lembrancas: MessageWriter<Lembranca>,
    mut quadro: Local<u32>,
) {
    *quadro = quadro.wrapping_add(1);
    let (aqui, frente) = (jogador.translation.xz(), jogador.forward().xz().normalize_or(Vec2::NEG_Y));
    let dt = tempo.delta_secs() * VEZ as f32;
    let (de_chapeu, noite) = (!vida.sem_chapeu, atmosfera.noite * (1.0 - 0.5 * atmosfera.lampioes));
    for (entidade, mut p, transform) in &mut gente {
        if p.recolhido || entidade.index_u32().wrapping_add(*quadro) % VEZ != 0 {
            continue;
        }
        let em = transform.translation.xz();
        let ate = em - aqui;
        if ate.length_squared() > JULGA_ATE * JULGA_ATE {
            continue;
        }
        // Quem não tem alma ouve o que corre onde está.
        if p.alma.is_none() {
            let correm = boatos.correm(em, p.semente);
            p.memoria.ouviu |= correm;
        }
        // Ficar parado a dois passos, olhando, incomoda.
        let d = ate.length();
        if d < 2.6 && ate.dot(frente) > 0.94 * d && !conversa.aberta() && p.estado != crate::povo::multidao::Estado::Atendendo {
            p.encarado += dt;
            if p.encarado > 7.0 {
                p.encarado = -40.0;
                lembrancas.write(Lembranca { quem: entidade, feito: Feito::Encarou });
            }
        } else if p.encarado > 0.0 {
            p.encarado = (p.encarado - dt).max(0.0);
        } else {
            p.encarado = (p.encarado + dt).min(0.0);
        }
        let atitude = p.memoria.atitude(relogio.dia, &boatos, p.figura % 10 < 3, |_, boato| boato.liga(em, de_chapeu, noite));
        if p.atitude != atitude {
            p.atitude = atitude;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::povo::almas::testes::cidade;

    fn sempre(_: usize, _: &Boato) -> f32 {
        1.0
    }

    #[test]
    fn quem_apanhou_lembra_e_o_tempo_cura_menos_a_violencia() {
        let boatos = Boatos::default();
        let mut m = Memoria::default();
        assert_eq!(m.atitude(1, &boatos, true, sempre), Atitude::Neutra);
        m.lembrar(Feito::Empurrou, 1);
        assert_eq!(m.atitude(1, &boatos, true, sempre), Atitude::Reservada);
        m.lembrar(Feito::Empurrou, 1);
        assert_eq!(m.atitude(1, &boatos, true, sempre), Atitude::Desconfiada);
        // Nove dias depois, o empurrão é uma lembrança fraca.
        assert_eq!(m.atitude(10, &boatos, true, sempre), Atitude::Neutra);
        // Pedir desculpas e dar esmola consertam.
        let mut m = Memoria::default();
        m.lembrar(Feito::Furtou, 1);
        assert_eq!(m.atitude(1, &boatos, true, sempre), Atitude::Desconfiada);
        m.lembrar(Feito::Desculpou, 1);
        m.lembrar(Feito::Esmola, 1);
        assert!(m.atitude(1, &boatos, true, sempre) <= Atitude::Neutra);
        // Quem apanhou tem medo, e continua tendo um mês depois.
        let mut m = Memoria::default();
        m.lembrar(Feito::Bateu, 1);
        assert_eq!(m.atitude(1, &boatos, true, sempre), Atitude::ComMedo);
        assert_eq!(m.atitude(30, &boatos, true, sempre), Atitude::ComMedo);
        // Cabem quatro lembranças: a quinta toma o lugar da mais fraca, não da violência.
        for feito in [Feito::Comprou, Feito::Encarou, Feito::Esmola, Feito::Furtou] {
            m.lembrar(feito, 2);
        }
        assert!(m.fatos.iter().any(|f| f.oque == Feito::Bateu) && m.fatos.iter().any(|f| f.oque == Feito::Furtou) && !m.fatos.iter().any(|f| f.oque == Feito::Comprou));
        // Quem só fez o bem é tratado como amigo.
        let mut m = Memoria::default();
        m.lembrar(Feito::Esmola, 1);
        assert_eq!(m.atitude(1, &boatos, true, sempre), Atitude::Amiga);
    }

    #[test]
    fn quem_so_ouviu_contar_desconfia_e_nem_todo_mundo_compra_briga() {
        let mut boatos = Boatos::default();
        let onde = Vec2::new(100.0, 50.0);
        let furto = boatos.nascer(Feito::Furtou, onde, 1, nitidez_de(true, 0.0), &mut []).unwrap();
        let briga = boatos.nascer(Feito::Bateu, onde, 1, nitidez_de(true, 0.0), &mut []).unwrap();
        let ouviu = |bits: u64| Memoria { ouviu: bits, ..default() };
        let trata = |boatos: &Boatos, memoria: &Memoria, briga: bool, de_chapeu: bool, ponto: Vec2| memoria.atitude(1, boatos, briga, |_, b| b.liga(ponto, de_chapeu, 0.0));
        // Quem ouviu falar de um furto e vê o chapéu furado fica de pé atrás; da pancadaria, desconfia.
        assert_eq!(trata(&boatos, &ouviu(1 << furto), true, true, onde), Atitude::Reservada);
        assert_eq!(trata(&boatos, &ouviu(1 << briga), true, true, onde), Atitude::Desconfiada);
        // Sem o chapéu a descrição não fecha, e do outro lado da cidade menos ainda.
        assert!(trata(&boatos, &ouviu(1 << briga), true, false, onde) < Atitude::Desconfiada);
        assert_eq!(trata(&boatos, &ouviu(1 << furto), true, false, onde + Vec2::X * 1300.0), Atitude::Neutra);
        // Roubado e empurrado: uns xingam e chamam o guarda, a maioria só fecha a cara.
        let mut m = Memoria::default();
        m.lembrar(Feito::Furtou, 1);
        m.lembrar(Feito::Empurrou, 1);
        assert_eq!(trata(&boatos, &m, true, true, onde), Atitude::Hostil);
        assert_eq!(trata(&boatos, &m, false, true, onde), Atitude::Desconfiada);
        // O boato do crime não aponta para ele: quem ouviu trata como sempre.
        let crime = boatos.nascer(Feito::Matou, onde, 1, 0.0, &mut []).unwrap();
        assert_eq!(trata(&boatos, &ouviu(1 << crime), true, true, onde), Atitude::Neutra);
        assert_eq!(boatos.vivos[crime].unwrap().idade(1), Idade::Fresco);
        assert_eq!(boatos.vivos[crime].unwrap().idade(3), Idade::Contado);
        // Outra vida: sobra uma lenda, e ela não pesa em ninguém.
        boatos.recomecar();
        assert_eq!(boatos.vivos.iter().flatten().map(|b| b.feito).collect::<Vec<_>>(), [Feito::Sumiu]);
        assert!(boatos.vivos[0].unwrap().corre_em(Vec2::new(900.0, -700.0), 3.0, 0) || boatos.vivos[0].unwrap().corre_em(Vec2::new(900.0, -700.0), 4.0, 0));
    }

    #[test]
    fn sem_testemunha_nao_ha_boato_e_coisa_pequena_nao_e_assunto() {
        let (mapa, rumos, cidade) = cidade();
        let mut memorias = vec![Memoria::default(); cidade.almas.len()];
        let mut boatos = Boatos::default();
        // Ninguém viu: ninguém chama `nascer`, e uma semana de conversa não cria nada.
        let mut sorte = Sorte::nova(1);
        for hora in 0..(7 * 24) {
            assert_eq!(propagar(&cidade, &rumos, &mapa, &mut memorias, &mut boatos, (hora % 24) as f32 + 0.5, 1 + hora / 24, &mut sorte), 0);
        }
        assert!(boatos.mascara() == 0 && memorias.iter().all(Memoria::vazia));
        // Comprar um pão não vira conversa; furtar um, vira.
        assert_eq!(boatos.nascer(Feito::Comprou, Vec2::ZERO, 1, 1.0, &mut memorias), None);
        assert_eq!(boatos.nascer(Feito::Furtou, Vec2::ZERO, 1, 1.0, &mut memorias), Some(0));
        // O mesmo furto visto por outro é o mesmo boato.
        assert_eq!(boatos.nascer(Feito::Furtou, Vec2::new(20.0, 0.0), 1, 0.7, &mut memorias), Some(0));
        assert_eq!(boatos.vivos[0].unwrap().nitidez, 1.0);
    }

    /// Um furto visto por uma pessoa perto da Siénnaia, e um dia de conversa.
    fn um_dia(semente: u64) -> (Mapa, Rumos, Cidade, Vec<Memoria>, Boatos, Vec2, Vec<f32>) {
        let (mapa, rumos, cidade) = cidade();
        let mut memorias = vec![Memoria::default(); cidade.almas.len()];
        let mut boatos = Boatos::default();
        let onde = mapa.lugar("siennaia").unwrap().vista;
        let qual = boatos.nascer(Feito::Furtou, onde, 3, 0.9, &mut memorias).unwrap();
        assert_eq!(semear(&cidade, &rumos, &mapa, &mut memorias, qual, onde, 1, 10.0, 3), 1);
        let mut sorte = Sorte::nova(semente);
        let mut nitidez = vec![boatos.vivos[qual].unwrap().nitidez];
        for hora in 10..34 {
            propagar(&cidade, &rumos, &mapa, &mut memorias, &mut boatos, (hora % 24) as f32 + 0.5, 3 + hora / 24, &mut sorte);
            nitidez.push(boatos.vivos[qual].unwrap().nitidez);
        }
        medir(&cidade, &rumos, &mapa, &memorias, &mut boatos);
        (mapa, rumos, cidade, memorias, boatos, onde, nitidez)
    }

    #[test]
    fn o_boato_toma_o_bairro_em_um_dia_e_nao_atravessa_a_cidade() {
        // Cinco dias diferentes: o acaso decide a quem a testemunha conta primeiro.
        let mut no_bairro = Vec::new();
        for semente in 3..8 {
            let (mapa, rumos, cidade, memorias, boatos, onde, _) = um_dia(semente);
            let casa = |i: usize| mapa.nos[rumos.no(cidade.almas[i].casa) as usize].distance(onde);
            let parte = |perto: bool| {
                let (mut sabem, mut todos) = (0, 0);
                for i in 0..cidade.almas.len() {
                    if (casa(i) < 260.0) == perto && (perto || casa(i) > 900.0) {
                        todos += 1;
                        sabem += (memorias[i].ouviu & 1 != 0) as u32;
                    }
                }
                sabem as f32 / todos.max(1) as f32
            };
            let boato = boatos.vivos[0].unwrap();
            println!("semente {semente}: no bairro {:.2}, do outro lado {:.3}; {} ouvintes, alcance {:.0} m, nitidez {:.2}, {:?}", parte(true), parte(false), boato.ouvintes, boato.alcance, boato.nitidez, boato.idade(4));
            assert!(parte(false) < 0.05, "do outro lado da cidade: {}", parte(false));
            no_bairro.push(parte(true));
        }
        no_bairro.sort_by(f32::total_cmp);
        assert!((0.2..=0.6).contains(&no_bairro[2]), "no bairro, em cinco dias: {no_bairro:?}");
        let (_, _, _, _, boatos, onde, nitidez) = um_dia(7);
        let boato = boatos.vivos[0].unwrap();
        // A nitidez nunca sobe ao passar adiante, e um dia de boca em boca já não é fresco.
        assert!(nitidez.windows(2).all(|p| p[1] <= p[0]), "a nitidez subiu: {nitidez:?}");
        assert!(boato.nitidez < 0.9 && boato.idade(4) != Idade::Fresco);
        // Quem não tem alma e está no bairro pode ter ouvido; do outro lado da cidade, não.
        assert!((0..40).any(|k| boato.corre_em(onde + Vec2::X * 30.0, k as f32, 0)));
        assert!(!(0..40).any(|k| boato.corre_em(onde + Vec2::X * 1500.0, k as f32, 0)));
    }

    #[test]
    fn a_mesma_semente_espalha_do_mesmo_jeito() {
        let (.., a, boatos_a, _, _) = um_dia(7);
        let (.., b, boatos_b, _, _) = um_dia(7);
        let (.., c, _, _, _) = um_dia(8);
        assert!(a == b && boatos_a == boatos_b);
        assert!(a != c, "sementes diferentes deram a mesma cidade");
    }

    #[test]
    fn o_boato_nitido_chega_ao_guarda_uma_vez_e_o_fraco_da_lugar() {
        let (_, _, cidade) = cidade();
        let mut memorias = vec![Memoria::default(); cidade.almas.len()];
        let mut boatos = Boatos::default();
        let guarda = cidade.almas.iter().position(|a| a.tipo == Tipo::Guarda).unwrap();
        let furto = boatos.nascer(Feito::Furtou, Vec2::ZERO, 1, 0.8, &mut memorias).unwrap();
        assert_eq!(chegar_a_policia(&cidade, &memorias, &mut boatos), 0.0, "esquentou sem guarda nenhum ter ouvido");
        memorias[guarda].ouviu |= 1 << furto;
        assert!((chegar_a_policia(&cidade, &memorias, &mut boatos) - 6.4).abs() < 1e-4);
        assert_eq!(chegar_a_policia(&cidade, &memorias, &mut boatos), 0.0, "o mesmo boato esquentou duas vezes");
        // Com os 64 lugares tomados por furtos velhos, uma pancadaria entra e um pão comprado não.
        for k in 1..VIVOS {
            boatos.nascer(Feito::Furtou, Vec2::new(k as f32 * 500.0, 0.0), 1, 0.5, &mut memorias).unwrap();
        }
        assert_eq!(boatos.mascara(), u64::MAX);
        memorias[3].ouviu = u64::MAX;
        let briga = boatos.nascer(Feito::Bateu, Vec2::ZERO, 2, 0.9, &mut memorias).unwrap();
        assert_eq!(boatos.vivos[briga].unwrap().feito, Feito::Bateu);
        assert_eq!(memorias[3].ouviu & (1 << briga), 0, "quem sabia do boato velho ficou sabendo do novo de graça");
        assert_eq!(boatos.nascer(Feito::Provocou, Vec2::ZERO, 2, 0.9, &mut memorias), None);
    }

    /// O critério do plano, de ponta a ponta: empurre alguém, durma, volte. A pessoa se lembra,
    /// outra comenta, o guarda fica sabendo, e outra vida começa com a cidade limpa.
    #[test]
    fn quem_foi_empurrado_lembra_e_no_dia_seguinte_outro_comenta() {
        use crate::{interface::entrada::Intencao, jogo::conversa::Conversa};
        let (mapa, rumos, cidade) = cidade();
        let onde = mapa.lugar("siennaia").unwrap().vista;
        // Uma alma que está acordada e por perto às dez da manhã do dia 3.
        let alma = (0..cidade.almas.len())
            .filter(|&i| !dorme(&cidade.onde(&rumos, &cidade.almas[i], 10.5, 3), 10.5))
            .min_by(|&a, &b| {
                let longe = |i: usize| cidade.ponto(&mapa, &rumos, &cidade.onde(&rumos, &cidade.almas[i], 10.5, 3)).0.distance(onde);
                longe(a).total_cmp(&longe(b))
            })
            .unwrap();
        let tipo = cidade.almas[alma].tipo;
        let moradores = Moradores { corpo: vec![None; cidade.almas.len()], memorias: vec![Memoria::default(); cidade.almas.len()], cidade, semente: 1865 };
        let mut app = App::new();
        app.insert_resource(Relogio { hora: 10.5, dia: 3, ritmo: 0.0 })
            .insert_resource(Contos::ler(include_str!("../../assets/boatos.ron")).unwrap())
            .insert_resource(moradores)
            .insert_resource(rumos)
            .insert_resource(mapa)
            .init_resource::<Atmosfera>()
            .init_resource::<Vida>()
            .init_resource::<Historia>()
            .init_resource::<Intencao>()
            .init_resource::<Conversa>()
            .init_resource::<Boatos>()
            .init_resource::<Time>()
            .add_message::<Lembranca>()
            .add_message::<EventoOcorreu>()
            .add_systems(Update, (chapeu, registrar, correr, julgar, gaveta).chain());
        app.world_mut().spawn((Transform::from_xyz(onde.x, 1.7, onde.y), Jogador::default()));
        // A empurrada, que tem alma; e vinte passantes sem nome à volta.
        let mut vitima = Pessoa::nova(tipo, Sorte::nova(9), false);
        vitima.alma = Some(alma as u32);
        let vitima = app.world_mut().spawn((vitima, Transform::from_xyz(onde.x + 2.0, 0.0, onde.y))).id();
        let passantes: Vec<Entity> = (0..20).map(|k| app.world_mut().spawn((Pessoa::de_teste(k), Transform::from_xyz(onde.x - 3.0 - k as f32 * 0.5, 0.0, onde.y + 4.0))).id()).collect();
        let mut rodar = |app: &mut App, quadros: usize| {
            for _ in 0..quadros {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
                app.update();
            }
        };
        let trata = |app: &App, quem: Entity| app.world().get::<Pessoa>(quem).unwrap().atitude;

        // Antes de qualquer coisa ninguém tem nada contra ele, e não corre boato nenhum.
        rodar(&mut app, 20);
        assert_eq!(trata(&app, vitima), Atitude::Neutra);
        assert_eq!(app.world().resource::<Boatos>().mascara(), 0);

        app.world_mut().write_message(Lembranca { quem: vitima, feito: Feito::Empurrou });
        rodar(&mut app, 20);
        assert_eq!(trata(&app, vitima), Atitude::Reservada, "quem foi empurrado não ficou de pé atrás");
        assert!(passantes.iter().all(|&p| trata(&app, p) == Atitude::Neutra), "quem não viu nada já o trata mal");
        let boato = app.world().resource::<Boatos>().vivos[0].expect("o empurrão não virou assunto");
        assert_eq!((boato.feito, boato.nitidez), (Feito::Empurrou, 1.0));
        assert!(app.world().resource::<Moradores>().memorias[alma].ouviu & 1 != 0, "a alma não ficou com o que o corpo viveu");
        assert!(app.world().resource::<Historia>().boato.is_none(), "Porfíri soube antes de qualquer guarda");

        // Ele dorme. Um dia de conversa na cidade.
        for _ in 0..24 {
            let mut relogio = app.world_mut().resource_mut::<Relogio>();
            relogio.hora += 1.0;
            if relogio.hora >= 24.0 {
                (relogio.hora, relogio.dia) = (relogio.hora - 24.0, relogio.dia + 1);
            }
            rodar(&mut app, 1);
        }
        rodar(&mut app, 20);
        let boatos = app.world().resource::<Boatos>().clone();
        let boato = boatos.vivos[0].unwrap();
        println!("um dia depois: {} ouvintes, alcance {:.0} m, nitidez {:.2}, na polícia: {}, calor {:.1}", boato.ouvintes, boato.alcance, boato.nitidez, boato.na_policia, app.world().resource::<Vida>().calor);
        assert!(boato.ouvintes >= 5 && boato.nitidez < 1.0, "o boato não andou: {boato:?}");
        // A empurrada continua lembrando; e algum passante que não viu nada tem o que contar.
        assert_eq!(trata(&app, vitima), Atitude::Reservada);
        let comentam = passantes.iter().filter(|&&p| boatos.para_contar(app.world().get::<Pessoa>(p).unwrap().memoria.ouviu).is_some()).count();
        assert!((1..20).contains(&comentam), "dos vinte passantes, {comentam} ouviram o boato");
        // Só de ouvir contar um empurrão ninguém vira inimigo.
        assert!(passantes.iter().all(|&p| trata(&app, p) <= Atitude::Reservada));
        // O que a polícia sabe é o que algum guarda ouviu, e Porfíri só cita isso.
        assert_eq!(app.world().resource::<Historia>().boato.is_some(), boato.na_policia);
        assert_eq!(app.world().resource::<Vida>().calor > 0.0, boato.na_policia);

        // O arquivo guarda a cidade e a devolve igual.
        let guardado = Lembrado::de(app.world().resource::<Moradores>(), &boatos);
        let texto = ron::to_string(&guardado).unwrap();
        let lido: Lembrado = ron::from_str(&texto).unwrap();
        assert_eq!(lido, guardado);
        let memorias = app.world().resource::<Moradores>().memorias.clone();
        let mut outros = Boatos::default();
        {
            let mut moradores = app.world_mut().resource_mut::<Moradores>();
            moradores.memorias.fill(Memoria::default());
            lido.devolver(&mut moradores, &mut outros);
            assert!(moradores.memorias == memorias && outros.vivos == boatos.vivos);
        }

        // Outra vida: ninguém se lembra de nada, e sobra uma lenda.
        app.world_mut().resource_mut::<Vida>().vida_numero += 1;
        rodar(&mut app, 20);
        assert_eq!(trata(&app, vitima), Atitude::Neutra);
        assert!(app.world().resource::<Moradores>().memorias.iter().all(|m| m.fatos == [Fato::default(); 4]));
        assert_eq!(app.world().resource::<Boatos>().vivos.iter().flatten().map(|b| b.feito).collect::<Vec<_>>(), [Feito::Sumiu]);
    }

    #[test]
    fn todo_feito_tem_os_tres_textos() {
        let contos = Contos::ler(include_str!("../../assets/boatos.ron")).unwrap();
        let mut boato = Boato { feito: Feito::Furtou, onde: (0.0, 0.0), dia: 1, nitidez: 0.9, exagero: 0, na_policia: false, ouvintes: 0, alcance: 0.0 };
        let fresco = contos.de(&boato, 1).to_string();
        boato.nitidez = 0.4;
        let contado = contos.de(&boato, 1).to_string();
        boato.exagero = 5;
        let lenda = contos.de(&boato, 1).to_string();
        assert!(fresco != contado && contado != lenda && fresco.contains("Eu vi"));
        assert!(contos.de_porfiri(&boato).contains("chapéu furado"));
        assert!(Contos::ler("(boatos: {})").is_err());
    }
}
