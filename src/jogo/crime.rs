//! O crime, jogado. A cena central deixa de ser um E e um menu: sobe-se ao quarto andar,
//! toca-se a sineta, espera-se, entrega-se o penhor, e a velha vai à janela brigar com o
//! barbante, de costas. Ninguém manda. Não há dica na tela. Se o barbante se desfaz e nada
//! aconteceu, ela se vira e o põe para fora, e a vida segue sem crime.
//!
//! No começo do arquivo, a regra pura ([`Cena`]): uma máquina de etapas que recebe o que o
//! jogador fez neste quadro e devolve fatos para o roteiro, sons e falas. Os sistemas, no fim,
//! só traduzem o mundo para ela e de volta. O apartamento é o de
//! `mundo/marcos/apartamento.rs`; as falas, as de `assets/crime.ron`.

use std::collections::HashMap;

use bevy::{light::NotShadowCaster, prelude::*};
use serde::Deserialize;

use crate::{
    atmosfera::luz::{Atmosfera, Relogio},
    interface::{
        entrada::{Acao, Intencao},
        opcoes::Opcoes,
    },
    jogo::{
        briga::{Briga, Golpe, Vulto},
        eu::{Item, Maos},
        eventos::{Historia, semente_da_vida, sorte_de},
        jogador::Jogador,
        provas::{Prova, Quem, calor_das, juntar},
        sinais::Sinais,
        vida::{Dicas, Fala, Fim, Som, Viagem, Vida, Voz, limpar_dicas},
    },
    mundo::{
        mapa::{Colisao, Sorte},
        marcos::apartamento::{self as casa, Planta},
    },
    povo::elenco::{Direcao, Marca, Personagem, Pose},
};

/// Quanto o barbante a segura de costas, em segundos, e quanto Lizavieta demora a voltar
/// depois do golpe.
pub const BARBANTE: (f32, f32) = (12.0, 20.0);
pub const VOLTA: (f32, f32) = (90.0, 240.0);
/// O caminho dela da porta à janela.
const ANDA: f32 = 4.5;
/// Quanto ela espera o penhor, de porta aberta, antes de fechá-la.
const PACIENCIA: f32 = 25.0;
/// Quanto dura a bronca, depois de ela achar a tábua, até pô-lo na rua.
const BRONCA: f32 = 5.0;
/// Quanto Lizavieta fica parada, olhando, antes de gritar.
const PASMO: f32 = 9.0;
/// Quanto Koch sacode a porta, e quanto ela pode ficar sem ninguém segurando.
const CERCO: f32 = 16.0;
const FOLGA: f32 = 3.5;
/// Depois que Koch desce: até quando a escada ainda está livre, quando chegam ao patamar e
/// quando acabam de passar.
const SOBEM: (f32, f32, f32) = (8.0, 20.0, 32.0);

/// Onde o jogador está, do ponto de vista da cena.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Onde {
    #[default]
    Fora,
    /// A boca da escada, de onde se desce.
    Escada,
    Patamar,
    /// O apartamento vazio dos pintores.
    Vazio,
    Antessala,
    Saleta,
    Quarto,
    Cozinha,
}

impl Onde {
    /// Dentro do apartamento da velha, da porta para lá.
    pub fn dentro(self) -> bool {
        matches!(self, Onde::Antessala | Onde::Saleta | Onde::Quarto | Onde::Cozinha)
    }

    /// De (u, w), as medidas da planta, para o cômodo.
    pub fn de(p: Vec2) -> Self {
        let (u, w) = (p.x, p.y);
        if !(2.4..=18.1).contains(&u) || !(0.7..=10.5).contains(&w) {
            Onde::Fora
        } else if w < 2.7 {
            if u > 12.5 {
                Onde::Fora
            } else if u < 4.4 {
                Onde::Escada
            } else {
                Onde::Patamar
            }
        } else if u < 8.5 {
            if w < 7.1 { Onde::Vazio } else { Onde::Fora }
        } else if w < 4.9 {
            if u < 12.5 { Onde::Antessala } else { Onde::Cozinha }
        } else if u < 14.5 {
            Onde::Saleta
        } else {
            Onde::Quarto
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Etapa {
    /// Na rua: ainda não subiu, ou subiu e desceu sem tocar.
    Fora,
    Patamar,
    /// Tocou: ela escuta atrás da porta.
    Tocou,
    /// A porta abriu e ela espera o penhor.
    Aberta,
    /// Ela vai à janela e briga com o barbante, de costas.
    Barbante,
    /// Achou a tábua e se virou.
    Virou,
    /// Feito. O tempo corre.
    Depois,
    /// Lizavieta no meio da sala.
    Liza,
    /// Koch sacode a porta.
    Cerco,
    /// Foram buscar o zelador e voltam subindo.
    Subindo,
    /// De volta à rua, de vez.
    Fim,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alvo {
    Aliona,
    Lizavieta,
}

/// O que se faz com as mãos depois do golpe. Cada coisa leva o seu tempo, de botão apertado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feito {
    Chaves,
    Bolsa,
    Comoda,
    Bau,
    LavarMachado,
    LavarMaos,
    Penhor,
    Trancar,
    Destrancar,
    /// Puxar a porta ao sair, do lado do patamar.
    Fechar,
}

impl Feito {
    #[cfg(test)]
    pub const TODOS: [Feito; 10] =
        [Feito::Chaves, Feito::Bolsa, Feito::Comoda, Feito::Bau, Feito::LavarMachado, Feito::LavarMaos, Feito::Penhor, Feito::Trancar, Feito::Destrancar, Feito::Fechar];

    /// Segundos de botão apertado. Revirar tudo e lavar tudo passa dos noventa segundos em
    /// que Lizavieta, na pior sorte, já está de volta.
    pub fn demora(self) -> f32 {
        match self {
            Feito::Chaves | Feito::Bolsa => 4.0,
            Feito::Comoda => 18.0,
            Feito::Bau => 30.0,
            Feito::LavarMachado => 9.0,
            Feito::LavarMaos => 8.0,
            Feito::Penhor => 1.5,
            Feito::Trancar | Feito::Destrancar | Feito::Fechar => 0.6,
        }
    }

    pub fn dica(self) -> &'static str {
        match self {
            Feito::Chaves => "tirar as chaves do bolso dela",
            Feito::Bolsa => "cortar o cordão do pescoço",
            Feito::Comoda => "abrir a cômoda",
            Feito::Bau => "abrir o baú",
            Feito::LavarMachado => "lavar o machado",
            Feito::LavarMaos => "lavar as mãos e a manga",
            Feito::Penhor => "apanhar o embrulho",
            Feito::Trancar => "passar a tranca",
            Feito::Destrancar => "abrir a tranca",
            Feito::Fechar => "fechar a porta",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Porta {
    Fechada,
    Aberta,
    /// Com a tranca passada por dentro.
    Trancada,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Velha {
    AtrasDaPorta,
    NoLimiar,
    IndoAJanela,
    NaJanela,
    Virada,
    Caida,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Irma {
    Longe,
    NaSala,
    Caida,
    Fugiu,
}

/// Quem fala na cena.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Papel {
    Aliona,
    Lizavieta,
    Koch,
    Zelador,
}

impl Papel {
    pub fn nome(self) -> &'static str {
        match self {
            Papel::Aliona => "Aliona",
            Papel::Lizavieta => "Lizavieta",
            Papel::Koch => "Koch",
            Papel::Zelador => "Zelador",
        }
    }

    fn voz(self) -> Voz {
        match self {
            Papel::Aliona => Voz::Mulher(6),
            Papel::Lizavieta => Voz::Mulher(3),
            Papel::Koch => Voz::Homem(4),
            Papel::Zelador => Voz::Homem(6),
        }
    }
}

/// As falas que a cena pede, pela chave de `assets/crime.ron`.
pub const FALAS: [&str; 19] = [
    "abre", "penhor", "barbante", "virou", "fora", "fecha", "machado", "socorro", "chama", "grita", "bate", "tranca", "puxa", "zelador", "desce", "viu", "sobem", "patamar", "pega",
];
/// O que a versão só narrada conta, pela mesma ordem do livro.
pub const NARRADAS: [&str; 6] = ["bolsa", "revirar", "lizavieta", "sem_ela", "koch", "saida"];

/// O que a cena devolve ao mundo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sinal {
    /// Um fato para o roteiro (`Historia::registrar`).
    Fato(&'static str),
    Som(&'static str),
    Diz(Papel, &'static str),
    /// De volta à rua: desceu, ou foi posto para fora.
    Rua,
}

/// O que o jogador fez neste quadro.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entrada {
    pub dt: f32,
    pub onde: Onde,
    pub tocou: bool,
    pub entregou: bool,
    /// Acertou alguém, e se foi com o machado.
    pub golpe: Option<(Alvo, bool)>,
    /// Acabou de fazer alguma coisa com as mãos.
    pub fez: Option<Feito>,
    /// Segura a porta por dentro.
    pub segura: bool,
    pub desceu: bool,
    /// Leva o machado na mão, à vista.
    pub machado_a_vista: bool,
}

/// A cena inteira, da escada à rua.
#[derive(Clone, Debug)]
pub struct Cena {
    pub etapa: Etapa,
    /// Segundos nesta etapa.
    t: f32,
    pub barbante: f32,
    /// Quando Lizavieta volta e quando Koch bate, em segundos depois do golpe.
    pub volta: f32,
    koch_em: f32,
    espera: f32,
    pub toques: u32,
    pub matou: bool,
    pub desde_o_golpe: f32,
    pub porta: Porta,
    pub velha: Velha,
    pub irma: Irma,
    irma_resolvida: bool,
    koch_veio: bool,
    /// Quanto a porta já ficou sem ninguém segurando, no cerco.
    solta: f32,
    visto_subindo: bool,
    /// As falas de hora marcada que esta etapa já disse.
    ditas: u8,
    pub chaves: bool,
    pub bolsa: bool,
    pub comoda: bool,
    pub bau: bool,
    pub maos_sujas: bool,
    pub machado_sujo: bool,
    /// O embrulho ficou com ela, e depois no chão.
    pub penhor_la: bool,
    pub provas: Vec<Prova>,
    /// Tudo o que já foi contado ao roteiro.
    pub fatos: Vec<&'static str>,
}

impl Cena {
    /// `sorte` é a desta vida para Lizavieta, de 0 a 1: decide a hora em que ela volta.
    pub fn nova(sorte: f32, semente: u64) -> Self {
        let mut dado = Sorte::nova(semente ^ 0x0C21_3E5A);
        let volta = VOLTA.0 + (VOLTA.1 - VOLTA.0) * sorte.clamp(0.0, 1.0);
        Self {
            etapa: Etapa::Fora,
            t: 0.0,
            barbante: dado.entre(BARBANTE.0, BARBANTE.1),
            volta,
            koch_em: volta + dado.entre(45.0, 75.0),
            espera: dado.entre(5.0, 8.0),
            toques: 0,
            matou: false,
            desde_o_golpe: 0.0,
            porta: Porta::Fechada,
            velha: Velha::AtrasDaPorta,
            irma: Irma::Longe,
            irma_resolvida: false,
            koch_veio: false,
            solta: 0.0,
            visto_subindo: false,
            ditas: 0,
            chaves: false,
            bolsa: false,
            comoda: false,
            bau: false,
            maos_sujas: false,
            machado_sujo: false,
            penhor_la: false,
            provas: Vec::new(),
            fatos: Vec::new(),
        }
    }

    pub fn acabou(&self) -> bool {
        self.etapa == Etapa::Fim
    }

    /// Segundos nesta etapa.
    pub fn ha(&self) -> f32 {
        self.t
    }

    /// Eles estão passando pelo patamar agora.
    pub fn passam(&self) -> bool {
        self.etapa == Etapa::Subindo && (SOBEM.1..SOBEM.2).contains(&self.t)
    }

    fn ir(&mut self, etapa: Etapa) {
        (self.etapa, self.t, self.ditas) = (etapa, 0.0, 0);
    }

    fn fato(&mut self, sinais: &mut Vec<Sinal>, fato: &'static str) {
        if !self.fatos.contains(&fato) {
            self.fatos.push(fato);
            sinais.push(Sinal::Fato(fato));
        }
    }

    /// Diz uma vez por etapa a fala de número `k`, quando chega a hora dela.
    fn na_hora(&mut self, sinais: &mut Vec<Sinal>, k: u8, hora: f32, quem: Papel, fala: &'static str) {
        if self.t >= hora && self.ditas & (1 << k) == 0 {
            self.ditas |= 1 << k;
            sinais.push(Sinal::Diz(quem, fala));
        }
    }

    /// O que as mãos podem fazer agora, estando ele em `onde`. Estar junto da coisa é com
    /// quem chama.
    pub fn pode(&self, feito: Feito, onde: Onde) -> bool {
        let livre = matches!(self.etapa, Etapa::Depois | Etapa::Subindo);
        match feito {
            Feito::Chaves => livre && self.velha == Velha::Caida && !self.chaves,
            Feito::Bolsa => livre && self.velha == Velha::Caida && !self.bolsa,
            Feito::Comoda => livre && self.chaves && !self.comoda,
            Feito::Bau => livre && self.comoda && !self.bau,
            Feito::LavarMachado => livre && self.machado_sujo,
            Feito::LavarMaos => livre && self.maos_sujas,
            Feito::Penhor => livre && self.penhor_la,
            Feito::Trancar => (livre || self.etapa == Etapa::Cerco) && self.porta == Porta::Aberta && onde.dentro(),
            Feito::Destrancar => (livre || self.etapa == Etapa::Cerco) && self.porta == Porta::Trancada && onde.dentro(),
            Feito::Fechar => livre && self.porta == Porta::Aberta && !onde.dentro(),
        }
    }

    fn fazer(&mut self, e: &Entrada, sinais: &mut Vec<Sinal>) {
        let Some(feito) = e.fez.filter(|f| self.pode(*f, e.onde)) else { return };
        match feito {
            // Mexer nela suja as mãos de novo, por mais que se tenham lavado.
            Feito::Chaves => (self.chaves, self.maos_sujas) = (true, true),
            Feito::Bolsa => (self.bolsa, self.maos_sujas) = (true, true),
            Feito::Comoda => self.comoda = true,
            Feito::Bau => {
                self.bau = true;
                self.fato(sinais, "revirou");
            }
            Feito::LavarMachado => self.machado_sujo = false,
            Feito::LavarMaos => self.maos_sujas = false,
            Feito::Penhor => self.penhor_la = false,
            Feito::Trancar => self.porta = Porta::Trancada,
            Feito::Destrancar => self.porta = Porta::Aberta,
            Feito::Fechar => self.porta = Porta::Fechada,
        }
        sinais.push(Sinal::Som(match feito {
            Feito::Chaves | Feito::Comoda | Feito::Bau => "moedas",
            Feito::LavarMachado | Feito::LavarMaos => "agua",
            Feito::Bolsa | Feito::Penhor => "pano",
            Feito::Trancar | Feito::Destrancar | Feito::Fechar => "porta",
        }));
    }

    fn desistir(&mut self, sinais: &mut Vec<Sinal>) {
        (self.porta, self.velha) = (Porta::Fechada, Velha::AtrasDaPorta);
        self.fato(sinais, "desistiu");
        sinais.push(Sinal::Rua);
        self.ir(Etapa::Fim);
    }

    /// Bateu nela sem o machado, ou ela o viu na mão dele: grita, e ele some escada abaixo.
    fn escandalo(&mut self, sinais: &mut Vec<Sinal>, fala: &'static str) {
        sinais.push(Sinal::Diz(Papel::Aliona, fala));
        juntar(&mut self.provas, Prova::Grito);
        self.desistir(sinais);
    }

    fn matar(&mut self, sinais: &mut Vec<Sinal>, de_frente: bool) {
        (self.velha, self.matou, self.desde_o_golpe) = (Velha::Caida, true, 0.0);
        (self.machado_sujo, self.maos_sujas) = (true, true);
        if de_frente {
            // De frente ela teve tempo de gritar.
            juntar(&mut self.provas, Prova::Grito);
            sinais.push(Sinal::Som("ai_m"));
        }
        self.fato(sinais, "matou");
        self.ir(Etapa::Depois);
    }

    fn viu(&mut self, sinais: &mut Vec<Sinal>, gritou: bool) {
        self.irma = Irma::Fugiu;
        juntar(&mut self.provas, Prova::VistoNaEscada(Quem::Lizavieta));
        if gritou {
            juntar(&mut self.provas, Prova::Grito);
            sinais.push(Sinal::Diz(Papel::Lizavieta, "grita"));
        }
        self.fato(sinais, "lizavieta_viu");
        // Com ela na escada aos gritos, a casa acorda depressa.
        self.koch_em = self.koch_em.min(self.desde_o_golpe + 20.0);
        self.ir(Etapa::Depois);
    }

    /// Sai do prédio depois do golpe: o que ficou para trás vira prova.
    fn sair(&mut self, sinais: &mut Vec<Sinal>) {
        if self.porta == Porta::Aberta {
            juntar(&mut self.provas, Prova::PortaAberta);
        }
        if self.maos_sujas {
            juntar(&mut self.provas, Prova::SangueNaRoupa);
        }
        if self.machado_sujo {
            juntar(&mut self.provas, Prova::SangueNoMachado);
        }
        if self.penhor_la {
            juntar(&mut self.provas, Prova::PenhorDeixado);
        }
        self.fato(sinais, if self.bolsa || self.bau { "saiu" } else { "saiu_sem_nada" });
        sinais.push(Sinal::Rua);
        self.ir(Etapa::Fim);
    }

    /// Um quadro da cena.
    pub fn tick(&mut self, e: &Entrada) -> Vec<Sinal> {
        let mut s = Vec::new();
        self.t += e.dt;
        if self.matou {
            self.desde_o_golpe += e.dt;
        }
        let golpe_nela = e.golpe.and_then(|(alvo, machado)| (alvo == Alvo::Aliona).then_some(machado));
        match self.etapa {
            Etapa::Fim => {}
            Etapa::Fora => {
                if e.onde != Onde::Fora {
                    self.ir(Etapa::Patamar);
                    self.fato(&mut s, "la_em_cima");
                }
            }
            Etapa::Patamar => {
                if e.tocou {
                    self.toques = 1;
                    s.push(Sinal::Som("sineta"));
                    self.ir(Etapa::Tocou);
                } else if e.desceu {
                    // Não tocou: nada aconteceu, e ele pode voltar.
                    s.push(Sinal::Rua);
                    self.ir(Etapa::Fora);
                }
            }
            Etapa::Tocou => {
                if e.tocou {
                    // Tocar de novo a assusta: demora mais a abrir e desconfia mais depressa.
                    self.toques += 1;
                    self.espera += 3.0;
                    self.barbante = (self.barbante - 2.0).max(8.0);
                    s.push(Sinal::Som("sineta"));
                }
                if e.desceu {
                    self.desistir(&mut s);
                } else if self.t >= self.espera {
                    (self.porta, self.velha) = (Porta::Aberta, Velha::NoLimiar);
                    s.extend([Sinal::Som("porta"), Sinal::Diz(Papel::Aliona, "abre")]);
                    self.ir(Etapa::Aberta);
                }
            }
            Etapa::Aberta => match golpe_nela {
                Some(true) => self.matar(&mut s, true),
                Some(false) => self.escandalo(&mut s, "socorro"),
                None if e.machado_a_vista && self.t > 1.2 => self.escandalo(&mut s, "machado"),
                None if e.entregou => {
                    (self.velha, self.penhor_la) = (Velha::IndoAJanela, true);
                    s.push(Sinal::Diz(Papel::Aliona, "penhor"));
                    self.ir(Etapa::Barbante);
                }
                None if self.t > PACIENCIA => {
                    s.push(Sinal::Diz(Papel::Aliona, "fecha"));
                    self.desistir(&mut s);
                }
                None if e.desceu => self.desistir(&mut s),
                None => {}
            },
            Etapa::Barbante => {
                if self.velha == Velha::IndoAJanela && self.t >= ANDA {
                    self.velha = Velha::NaJanela;
                    s.push(Sinal::Diz(Papel::Aliona, "barbante"));
                }
                match golpe_nela {
                    Some(true) => self.matar(&mut s, false),
                    Some(false) => self.escandalo(&mut s, "socorro"),
                    None if self.t >= ANDA + self.barbante => {
                        self.velha = Velha::Virada;
                        s.push(Sinal::Diz(Papel::Aliona, "virou"));
                        self.ir(Etapa::Virou);
                    }
                    None if e.desceu => self.desistir(&mut s),
                    None => {}
                }
            }
            Etapa::Virou => match golpe_nela {
                Some(true) => self.matar(&mut s, true),
                Some(false) => self.escandalo(&mut s, "socorro"),
                None if self.t >= BRONCA => {
                    s.push(Sinal::Diz(Papel::Aliona, "fora"));
                    self.desistir(&mut s);
                }
                None if e.desceu => self.desistir(&mut s),
                None => {}
            },
            Etapa::Depois => {
                self.fazer(e, &mut s);
                if !self.irma_resolvida && self.desde_o_golpe >= self.volta {
                    self.irma_resolvida = true;
                    if e.onde.dentro() && self.porta == Porta::Trancada {
                        // Achou a tranca passada, chamou e foi procurar a irmã noutro lugar.
                        s.extend([Sinal::Som("porta"), Sinal::Diz(Papel::Lizavieta, "chama")]);
                    } else if e.onde.dentro() {
                        self.irma = Irma::NaSala;
                        s.push(Sinal::Som("porta"));
                        self.fato(&mut s, "lizavieta_voltou");
                        self.ir(Etapa::Liza);
                    }
                } else if self.irma_resolvida && !self.koch_veio && self.desde_o_golpe >= self.koch_em {
                    self.koch_veio = true;
                    if e.onde.dentro() {
                        self.solta = 0.0;
                        s.extend([Sinal::Som("sineta"), Sinal::Diz(Papel::Koch, "bate")]);
                        self.fato(&mut s, "koch");
                        self.ir(Etapa::Cerco);
                    }
                }
                if e.desceu && self.etapa == Etapa::Depois {
                    self.sair(&mut s);
                }
            }
            Etapa::Liza => match e.golpe {
                Some((Alvo::Lizavieta, true)) => {
                    (self.irma, self.machado_sujo, self.maos_sujas) = (Irma::Caida, true, true);
                    self.fato(&mut s, "lizavieta_cai");
                    self.koch_em = self.koch_em.max(self.desde_o_golpe + 30.0);
                    self.ir(Etapa::Depois);
                }
                Some((Alvo::Lizavieta, false)) => self.viu(&mut s, true),
                // Passou por ela e correu.
                _ if !e.onde.dentro() => self.viu(&mut s, false),
                _ if self.t >= PASMO => self.viu(&mut s, true),
                _ => {}
            },
            Etapa::Cerco => {
                self.fazer(e, &mut s);
                let trancada = self.porta == Porta::Trancada;
                if !trancada && !e.segura {
                    self.solta += e.dt;
                }
                self.na_hora(&mut s, 0, 4.0, Papel::Koch, if trancada { "tranca" } else { "puxa" });
                self.na_hora(&mut s, 1, 10.0, Papel::Koch, "zelador");
                let abriu = e.fez == Some(Feito::Destrancar) || !e.onde.dentro() || (!trancada && self.solta > FOLGA);
                if abriu {
                    self.porta = Porta::Aberta;
                    juntar(&mut self.provas, Prova::VistoNaEscada(Quem::Koch));
                    s.push(Sinal::Diz(Papel::Koch, "viu"));
                    self.ir(Etapa::Depois);
                } else if self.t >= CERCO {
                    s.push(Sinal::Diz(Papel::Koch, "desce"));
                    self.ir(Etapa::Subindo);
                }
            }
            Etapa::Subindo => {
                self.fazer(e, &mut s);
                self.na_hora(&mut s, 0, SOBEM.0, Papel::Zelador, "sobem");
                self.na_hora(&mut s, 1, SOBEM.1, Papel::Zelador, "patamar");
                let na_escada = matches!(e.onde, Onde::Patamar | Onde::Escada);
                let pegam = (self.passam() && na_escada) || (self.t >= SOBEM.2 && e.onde.dentro()) || (e.desceu && (SOBEM.0..SOBEM.2).contains(&self.t));
                if pegam && !self.visto_subindo {
                    self.visto_subindo = true;
                    juntar(&mut self.provas, Prova::VistoNaEscada(Quem::Zelador));
                    s.push(Sinal::Diz(Papel::Zelador, "pega"));
                }
                if e.desceu {
                    self.sair(&mut s);
                } else if self.t >= SOBEM.2 {
                    // Entraram no apartamento dela: a escada ficou livre.
                    self.ir(Etapa::Depois);
                }
            }
        }
        s
    }
}

/// As falas da cena, por chave, e o texto da versão narrada.
#[derive(Deserialize, Resource)]
pub struct Tabela {
    falas: HashMap<String, Vec<String>>,
    narrada: HashMap<String, Vec<String>>,
}

impl Tabela {
    pub fn ler(texto: &str) -> Result<Self, String> {
        let tabela: Self = ron::from_str(texto).map_err(|e| format!("crime.ron: {e}"))?;
        for chave in FALAS {
            if tabela.falas.get(chave).is_none_or(|l| l.is_empty() || l.iter().any(|f| f.trim().is_empty())) {
                return Err(format!("crime.ron: falta a fala {chave}"));
            }
        }
        for chave in NARRADAS {
            if tabela.narrada.get(chave).is_none_or(|l| l.is_empty()) {
                return Err(format!("crime.ron: falta o trecho narrado {chave}"));
            }
        }
        Ok(tabela)
    }

    fn fala(&self, chave: &str, sorte: &mut Sorte) -> &str {
        let lista = &self.falas[chave];
        &lista[sorte.ate(lista.len())]
    }
}

/// Para onde a passagem escura leva.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Rumo {
    Sobe,
    Desce,
}

/// A cena no mundo: a regra, e o que só existe enquanto ele está lá dentro.
#[derive(Resource)]
pub struct Crime {
    pub cena: Option<Cena>,
    /// A vida a que a cena pertence: noutra vida, outra cena.
    vida: u32,
    /// Ele está no quarto andar.
    pub dentro: bool,
    /// A passagem pelo escuro: quando a troca acontece e para onde.
    passagem: Option<(f32, Rumo)>,
    veu: f32,
    /// O que as mãos fazem agora e há quanto tempo.
    acao: Option<(Feito, f32)>,
    /// Luzes, vidraças, a folha da porta, o embrulho: o que se monta ao subir e se desfaz ao descer.
    cenario: Vec<Entity>,
    folha: Option<Entity>,
    embrulho: Option<Entity>,
    /// Quanto a porta está aberta, de 0 a 1.
    abertura: f32,
    /// Onde cada uma caiu, em (u, w), e para que lado foi a cabeça.
    caiu: [Option<Vec2>; 2],
    tombo: [Vec2; 2],
    /// Quando Lizavieta saiu correndo.
    fugiu_em: Option<f32>,
    /// As mãos depois: até quando tremem. E o ouvido, que volta aos poucos.
    treme_ate: f32,
    sorte: Sorte,
}

impl Default for Crime {
    fn default() -> Self {
        Self {
            cena: None,
            vida: 0,
            dentro: false,
            passagem: None,
            veu: 0.0,
            acao: None,
            cenario: Vec::new(),
            folha: None,
            embrulho: None,
            abertura: 0.0,
            caiu: [None; 2],
            tombo: [Vec2::NEG_Y, Vec2::Y],
            fugiu_em: None,
            treme_ate: 0.0,
            sorte: Sorte::nova(1866),
        }
    }
}

/// Por quanto tempo as mãos tremem depois, em segundos.
const TREME: f32 = 600.0;
/// A passagem pelo escuro, de ida.
const ESCURO: f32 = 0.5;

pub fn plugin(app: &mut App) {
    app.init_resource::<Crime>()
        .init_resource::<Direcao>()
        .add_systems(PreStartup, carregar)
        .add_systems(Update, (passar, viver, narrar).chain().after(limpar_dicas).before(crate::jogo::vida::Fase::Historia));
}

fn carregar(mut commands: Commands) -> Result {
    let caminho = bevy::asset::io::file::FileAssetReader::get_base_path().join("assets/crime.ron");
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?;
    commands.insert_resource(Tabela::ler(&texto)?);
    Ok(())
}

/// A cena é desta vida: a sorte dela marca a hora de Lizavieta.
fn cena_da_vida(historia: &Historia, vida: &Vida) -> Cena {
    let semente = semente_da_vida(historia.semente, vida.vida_numero);
    Cena::nova(sorte_de("lizavieta", semente), semente)
}

/// A porta do prédio: subir, descer e o meio segundo de escuro entre a rua e o quarto andar.
#[allow(clippy::too_many_arguments)]
fn passar(
    mut commands: Commands,
    tempo: Res<Time>,
    planta: Option<Res<Planta>>,
    (historia, vida, fim, opcoes): (Res<Historia>, Res<Vida>, Res<Fim>, Res<Opcoes>),
    mut crime: ResMut<Crime>,
    (mut intencao, mut dicas, mut sinais, mut atmosfera, mut briga, mut direcao): (ResMut<Intencao>, ResMut<Dicas>, ResMut<Sinais>, ResMut<Atmosfera>, ResMut<Briga>, ResMut<Direcao>),
    (mut viagens, mut sons): (MessageWriter<Viagem>, MessageWriter<Som>),
    mut jogador: Single<&mut Jogador>,
    (mut malhas, mut tintas): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let Some(planta) = planta else { return };
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    let crime = &mut *crime;
    // Outra vida, outra cena; e quem recomeça de dentro do apartamento volta para a rua.
    if crime.vida != vida.vida_numero {
        desmontar(&mut commands, crime, &mut atmosfera, &mut briga, &mut direcao);
        (crime.vida, crime.cena, crime.passagem, crime.treme_ate) = (vida.vida_numero, None, None, 0.0);
    }
    let la = Onde::de(planta.local(jogador.em)) != Onde::Fora;
    if crime.passagem.is_none() {
        if crime.dentro && !la {
            // Alguma coisa o levou embora (o fim de uma vida, um atalho de teste).
            desmontar(&mut commands, crime, &mut atmosfera, &mut briga, &mut direcao);
        } else if !crime.dentro && la {
            // Abriu o jogo guardado lá em cima: a cena não se retoma do meio.
            viagens.write(Viagem { para: planta.rua(), olhar: planta.rua() + planta.rumo.perp() * 6.0 });
        }
    }

    // O escuro sobe até a troca e desce depois dela.
    let no_escuro = crime.passagem.is_some();
    let antes = crime.veu;
    crime.veu = (crime.veu + if no_escuro { dt / ESCURO } else { -dt / 0.9 }).clamp(0.0, 1.0);
    if crime.veu > 0.0 || antes > 0.0 {
        sinais.apagado = crime.veu;
    }
    if let Some((quando, rumo)) = crime.passagem {
        jogador.preso = true;
        if agora >= quando {
            crime.passagem = None;
            match rumo {
                Rumo::Sobe => {
                    viagens.write(Viagem { para: planta.mundo(casa::CHEGADA), olhar: planta.mundo(casa::CHEGADA + Vec2::X * 5.0) });
                    montar(&mut commands, crime, &planta, &mut malhas, &mut tintas);
                    (crime.dentro, atmosfera.dentro, briga.a_portas_fechadas) = (true, 1.0, true);
                }
                Rumo::Desce => {
                    viagens.write(Viagem { para: planta.rua(), olhar: planta.rua() + planta.rumo.perp() * 6.0 });
                    desmontar(&mut commands, crime, &mut atmosfera, &mut briga, &mut direcao);
                }
            }
        }
        return;
    }

    // Na calçada, diante do portão, na hora do crime.
    let hora = historia.ocorreu("patio") && !historia.ocorreu("crime") && !historia.ocorreu("desistiu") && !historia.ocorreu("narrada");
    let ao_portao = !crime.dentro && jogador.em.distance(planta.centro) < 4.2 && (jogador.em - planta.centro).dot(planta.rumo.perp()) > 0.0;
    // (Com a cena só narrada, quem atende ao portão é `narrar`.)
    if hora && ao_portao && !opcoes.crime_narrado && fim.0.is_none() && !historia.escolhendo() && crime.cena.as_ref().is_none_or(|c| !c.acabou()) {
        dicas.e = Some("Subir ao quarto andar".into());
        if intencao.interagir {
            intencao.interagir = false;
            sons.write(Som::aqui("porta", 0.5));
            crime.cena.get_or_insert_with(|| cena_da_vida(&historia, &vida));
            crime.passagem = Some((agora + ESCURO, Rumo::Sobe));
        }
    }
}

/// Monta o que só existe com ele lá dentro: a luz das janelas, a lamparina, a folha da porta.
fn montar(commands: &mut Commands, crime: &mut Crime, planta: &Planta, malhas: &mut Assets<Mesh>, tintas: &mut Assets<StandardMaterial>) {
    if !crime.cenario.is_empty() {
        return;
    }
    let de_frente = Quat::from_rotation_y(-planta.rumo.to_angle());
    // A tarde entra pelas duas janelas da saleta: uma luz só, que faz sombra, no meio delas.
    let tarde = Color::srgb(1.0, 0.80, 0.56);
    let meio = (casa::VIDRACAS[0] + casa::VIDRACAS[1]) * 0.5 - Vec2::Y * 2.3;
    let mut luz = |em: Vec2, y: f32, cor: Color, lumens: f32, alcance: f32, sombra: bool| {
        commands.spawn((PointLight { color: cor, intensity: lumens, range: alcance, radius: 0.12, shadow_maps_enabled: sombra, ..default() }, Transform::from_translation(planta.ponto(em, y)))).id()
    };
    let mut cenario = vec![
        luz(meio, 2.45, tarde, 300_000.0, 12.0, true),
        // A lamparina dos ícones, o resto de dia na escada, a fresta do quarto e a boca do fogão.
        luz(casa::LAMPARINA - Vec2::new(0.25, -0.2), 1.45, Color::srgb(1.0, 0.45, 0.20), 30_000.0, 3.6, false),
        luz(Vec2::new(6.2, 1.7), 1.9, Color::srgb(0.72, 0.80, 0.90), 170_000.0, 9.0, false),
        luz(Vec2::new(16.4, 7.4), 2.0, tarde, 90_000.0, 4.8, false),
        luz(Vec2::new(15.0, 3.8), 2.0, Color::srgb(0.85, 0.80, 0.70), 60_000.0, 4.4, false),
        luz(Vec2::new(5.4, 5.0), 2.0, Color::srgb(0.80, 0.84, 0.88), 150_000.0, 5.5, false),
        // A antessala é escura, mas a porta e a tranca têm de se ver.
        luz(Vec2::new(10.65, 3.9), 2.1, Color::srgb(0.90, 0.72, 0.50), 34_000.0, 3.4, false),
    ];
    // As vidraças: o céu da tarde, que não depende da exposição da câmera.
    let vidro = tintas.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::new(2.4, 1.9, 1.25, 0.0), unlit: false, ..default() });
    let vidraca = malhas.add(Cuboid::new(1.06, 1.5, 0.02));
    for janela in casa::VIDRACAS {
        cenario.push(commands.spawn((Mesh3d(vidraca.clone()), MeshMaterial3d(vidro.clone()), Transform::from_translation(planta.ponto(janela, 1.68)).with_rotation(de_frente), NotShadowCaster)).id());
    }
    // A porta dela: a dobradiça numa ombreira, a folha para o lado da outra.
    let lenho = tintas.add(StandardMaterial { base_color: Color::srgb(0.20, 0.12, 0.08), perceptual_roughness: 0.85, ..default() });
    let eixo = commands.spawn((Transform::from_translation(planta.ponto(casa::PORTA[0], 0.0)).with_rotation(de_frente), Visibility::default())).id();
    commands.spawn((ChildOf(eixo), Mesh3d(malhas.add(Cuboid::new(1.18, 2.0, 0.05))), MeshMaterial3d(lenho), Transform::from_xyz(0.6, 1.02, 0.0)));
    // O penhor: uma tabuinha embrulhada, com muito barbante.
    let papel = tintas.add(StandardMaterial { base_color: Color::srgb(0.55, 0.47, 0.34), perceptual_roughness: 0.9, ..default() });
    let embrulho = commands
        .spawn((Mesh3d(malhas.add(Cuboid::new(0.11, 0.03, 0.07))), MeshMaterial3d(papel), Transform::from_translation(planta.ponto(casa::JANELA + Vec2::new(0.45, 0.2), 0.035)), Visibility::Hidden))
        .id();
    cenario.extend([eixo, embrulho]);
    (crime.cenario, crime.folha, crime.embrulho, crime.abertura) = (cenario, Some(eixo), Some(embrulho), 0.0);
}

fn desmontar(commands: &mut Commands, crime: &mut Crime, atmosfera: &mut Atmosfera, briga: &mut Briga, direcao: &mut Direcao) {
    for entidade in crime.cenario.drain(..) {
        commands.entity(entidade).despawn();
    }
    (crime.folha, crime.embrulho, crime.acao, crime.dentro) = (None, None, None, false);
    (atmosfera.dentro, briga.a_portas_fechadas) = (0.0, false);
    briga.figurantes.clear();
    briga.atingidos.clear();
    direcao.0.clear();
}

/// Junto de um ponto da planta e mais ou menos virado para ele.
fn junto(aqui: Vec2, frente: Vec2, ponto: Vec2, alcance: f32) -> bool {
    let ate = ponto - aqui;
    ate.length() < alcance && (ate.length() < 0.5 || ate.normalize().dot(frente) > 0.2)
}

/// Lá dentro: traduz o mundo para a cena e a cena para o mundo.
#[allow(clippy::too_many_arguments)]
fn viver(
    tempo: Res<Time>,
    planta: Option<Res<Planta>>,
    tabela: Res<Tabela>,
    relogio: Res<Relogio>,
    mut crime: ResMut<Crime>,
    (mut historia, mut vida, mut intencao, mut dicas, mut atmosfera, mut briga, mut direcao): (ResMut<Historia>, ResMut<Vida>, ResMut<Intencao>, ResMut<Dicas>, ResMut<Atmosfera>, ResMut<Briga>, ResMut<Direcao>),
    (maos, mut colisao): (Res<Maos>, ResMut<Colisao>),
    (mut sons, mut falar): (MessageWriter<Som>, MessageWriter<Fala>),
    jogador: Single<&Jogador>,
    elenco: Query<(&Personagem, &Transform)>,
    mut pecas: Query<(&mut Transform, &mut Visibility), Without<Personagem>>,
) {
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    let crime = &mut *crime;
    // As mãos depois: dez minutos tremendo, e a cidade que volta ao ouvido aos poucos.
    let resto = ((crime.treme_ate - agora) / TREME).clamp(0.0, 1.0);
    if resto > 0.0 {
        briga.abalo = briga.abalo.max(resto.sqrt());
    }
    atmosfera.surdo = if crime.dentro { 0.0 } else { ((resto - 0.8) / 0.2).clamp(0.0, 1.0) };
    let Some(planta) = planta else { return };
    if !crime.dentro || crime.passagem.is_some() || dt == 0.0 {
        return;
    }
    let Some(cena) = crime.cena.as_mut() else { return };
    let aqui = planta.local(jogador.em);
    if (agora * 2.0).fract() < dt * 2.0 {
        debug!("crime: em ({:.2}, {:.2}), {:?}, {:?}, porta {:?}", aqui.x, aqui.y, Onde::de(aqui), cena.etapa, cena.porta);
    }
    let frente = planta.local(jogador.em + jogador.frente()) - aqui;
    let onde = Onde::de(aqui);
    let de_pe = |quem: &str| elenco.iter().find(|(p, _)| p.id() == quem && p.em_cena()).map(|(_, t)| t.translation);

    // O que ele pede com o botão, pelo lugar em que está.
    let meio_da_porta = (casa::PORTA[0] + casa::PORTA[1]) * 0.5;
    let apertou = std::mem::take(&mut intencao.interagir);
    let segurando = intencao.segurando(Acao::Interagir);
    let mut e = Entrada { dt, onde, machado_a_vista: maos.segura == Some(Item::Machado), ..default() };
    let mut pedido: Option<Feito> = None;
    let corpos = [crime.caiu[0].filter(|_| cena.velha == Velha::Caida), crime.caiu[1].filter(|_| cena.irma == Irma::Caida)];
    if onde == Onde::Escada && cena.etapa != Etapa::Cerco {
        dicas.e = Some("Descer a escada".into());
        e.desceu = apertou;
    } else if matches!(cena.etapa, Etapa::Patamar | Etapa::Tocou) && onde == Onde::Patamar && junto(aqui, frente, meio_da_porta, 1.7) {
        dicas.e = Some("Tocar a sineta".into());
        e.tocou = apertou;
    } else if cena.etapa == Etapa::Aberta && junto(aqui, frente, casa::LIMIAR, 2.9) {
        dicas.e = Some("Entregar o penhor".into());
        e.entregou = apertou;
    } else if cena.etapa == Etapa::Cerco && onde.dentro() && aqui.distance(meio_da_porta) < 1.5 {
        if cena.porta == Porta::Trancada {
            pedido = Some(Feito::Destrancar);
        } else {
            // Segurar a porta com o corpo; quem aguenta dois segundos e meio alcança a tranca.
            dicas.e = Some("segurar: a porta".into());
            e.segura = segurando;
            let ha = if segurando { crime.acao.map_or(0.0, |(_, ha)| ha) + dt } else { 0.0 };
            crime.acao = segurando.then_some((Feito::Trancar, ha));
            if ha >= 2.5 {
                (e.fez, crime.acao) = (Some(Feito::Trancar), None);
            }
        }
    } else {
        let com_machado = maos.segura == Some(Item::Machado);
        let candidatos = [
            (Feito::Chaves, corpos[0], 1.4),
            (Feito::Bolsa, corpos[0], 1.4),
            (Feito::Comoda, Some(casa::COMODA), 1.25),
            (Feito::Bau, Some(casa::BAU), 1.3),
            (if com_machado && cena.machado_sujo { Feito::LavarMachado } else { Feito::LavarMaos }, Some(casa::BALDE), 1.3),
            (Feito::Penhor, Some(casa::JANELA + Vec2::new(0.45, 0.2)), 1.3),
            (Feito::Trancar, Some(meio_da_porta), 1.3),
            (Feito::Destrancar, Some(meio_da_porta), 1.3),
            (Feito::Fechar, Some(meio_da_porta), 1.5),
        ];
        pedido = candidatos.into_iter().find(|&(feito, ponto, alcance)| cena.pode(feito, onde) && ponto.is_some_and(|p| junto(aqui, frente, p, alcance))).map(|(feito, ..)| feito);
    }
    // As mãos trabalham enquanto o botão fica apertado; largar não desfaz o que já andou,
    // mudar de coisa sim.
    if cena.etapa != Etapa::Cerco || pedido.is_some() {
        match pedido {
            Some(feito) => {
                let ha = crime.acao.filter(|(f, _)| *f == feito).map_or(0.0, |(_, ha)| ha);
                let curto = feito.demora() < 1.0;
                dicas.e = Some(if curto { capitular(feito.dica()) } else { format!("segurar: {}", feito.dica()) });
                let ha = ha + if segurando { dt } else { 0.0 };
                if (curto && apertou) || (!curto && ha >= feito.demora()) {
                    (e.fez, crime.acao) = (Some(feito), None);
                } else {
                    // As chaves que não entram, a água no balde: de tempo em tempo, um ruído.
                    if segurando && !curto && (ha / 1.6).floor() > ((ha - dt) / 1.6).floor() {
                        let ruido = if matches!(feito, Feito::LavarMachado | Feito::LavarMaos) { "agua" } else if matches!(feito, Feito::Comoda | Feito::Bau | Feito::Chaves) { "moedas" } else { "pano" };
                        sons.write(Som::aqui(ruido, 0.35));
                    }
                    crime.acao = Some((feito, ha));
                }
            }
            None => crime.acao = None,
        }
    }
    for (quem, golpe, _) in briga.atingidos.drain(..) {
        let alvo = if quem == "lizavieta" { Alvo::Lizavieta } else { Alvo::Aliona };
        e.golpe = Some((alvo, golpe == Golpe::Machado));
    }

    let provas_antes = cena.provas.len();
    let velha_antes = cena.velha;
    let irma_antes = cena.irma;
    for sinal in cena.tick(&e) {
        match sinal {
            Sinal::Fato(fato) => {
                historia.registrar(fato);
                if fato == "matou" {
                    crime.treme_ate = agora + TREME;
                }
            }
            Sinal::Som(nome) => {
                let em = if matches!(nome, "sineta" | "porta") { planta.ponto(meio_da_porta, 1.4) } else { planta.ponto(aqui, 1.0) };
                sons.write(Som::em(nome, em, 0.9));
            }
            Sinal::Diz(quem, chave) => {
                // Cada um fala de onde está: elas, do corpo; os homens, do outro lado da porta ou da escada.
                let pes = match quem {
                    Papel::Aliona => de_pe("aliona").unwrap_or(planta.ponto(casa::LIMIAR, 0.0)),
                    Papel::Lizavieta => de_pe("lizavieta").unwrap_or(planta.ponto(meio_da_porta - Vec2::Y * 0.8, 0.0)),
                    Papel::Koch => planta.ponto(meio_da_porta - Vec2::Y * 0.8, 0.0),
                    Papel::Zelador => planta.ponto(casa::CHEGADA - Vec2::X * 1.2, 0.0),
                };
                falar.write(Fala::de_pe(quem.nome(), quem.voz(), pes, tabela.fala(chave, &mut crime.sorte)));
            }
            Sinal::Rua => {
                crime.passagem = Some((agora + ESCURO, Rumo::Desce));
                // À rua, de dia claro, com sangue na manga.
                if cena.matou && cena.maos_sujas && (5.0..21.5).contains(&relogio.hora) {
                    juntar(&mut cena.provas, Prova::VistoNaRua { hora: relogio.hora });
                }
            }
        }
    }
    // O que ficou para trás pesa na hora em que acontece.
    if cena.provas.len() > provas_antes {
        let peso = calor_das(&vida.provas);
        for prova in &cena.provas[provas_antes..] {
            juntar(&mut vida.provas, *prova);
        }
        vida.calor = (vida.calor + calor_das(&vida.provas) - peso).min(100.0);
        info!("crime: provas {:?}", vida.provas);
    }
    // Onde cada uma caiu: ali fica.
    // Cai para onde há chão (a velha, de costas para a sala; a irmã, para o lado das janelas)
    // e um pouco para longe dele, que está em cima.
    let para_longe = |ela: Vec2, fundo: f32| Vec2::new(if ela.x >= aqui.x { 0.5 } else { -0.5 }, fundo).normalize();
    if cena.velha == Velha::Caida && velha_antes != Velha::Caida {
        let ela = de_pe("aliona").map_or(casa::JANELA, |p| planta.local(p.xz()));
        (crime.caiu[0], crime.tombo[0]) = (Some(ela), para_longe(ela, -1.0));
    }
    if cena.irma == Irma::Caida && irma_antes != Irma::Caida {
        let ela = de_pe("lizavieta").map_or(casa::MEIO_DA_SALA, |p| planta.local(p.xz()));
        (crime.caiu[1], crime.tombo[1]) = (Some(ela), para_longe(ela, 1.0));
    }
    if cena.irma == Irma::Fugiu && irma_antes != Irma::Fugiu {
        crime.fugiu_em = Some(agora);
    }

    // A porta, na colisão e à vista.
    let aberta = cena.porta == Porta::Aberta;
    colisao.abrir(planta.porta, aberta);
    crime.abertura = (crime.abertura + if aberta { dt / 0.7 } else { -dt / 0.35 }).clamp(0.0, 1.0);
    // No cerco, a porta sem tranca treme na mão de quem a segura.
    let tranco = if cena.etapa == Etapa::Cerco && cena.porta != Porta::Trancada { 0.05 + 0.04 * (agora * 23.0).sin() * (agora * 7.0).sin().abs() } else { 0.0 };
    if let Some(Ok((mut eixo, _))) = crime.folha.map(|f| pecas.get_mut(f)) {
        let angulo = (crime.abertura * 1.45).max(tranco);
        let para = planta.rumo * angulo.cos() - planta.rumo.perp() * angulo.sin();
        eixo.rotation = Quat::from_rotation_y(-para.to_angle());
    }
    if let Some(Ok((_, mut visivel))) = crime.embrulho.map(|f| pecas.get_mut(f)) {
        visivel.set_if_neq(if cena.penhor_la && cena.velha == Velha::Caida { Visibility::Visible } else { Visibility::Hidden });
    }

    // A direção das duas: onde ficam, para onde olham, o que fazem com o corpo.
    direcao.0.clear();
    briga.figurantes.clear();
    let para_a_janela = planta.giro(Vec2::Y);
    let (em, pose, encara) = match cena.velha {
        Velha::AtrasDaPorta | Velha::NoLimiar => (casa::LIMIAR, Pose::DePe, true),
        Velha::IndoAJanela => (casa::JANELA, Pose::DePe, false),
        Velha::NaJanela => (casa::JANELA, Pose::Ocupada, false),
        Velha::Virada => (casa::JANELA, Pose::DePe, true),
        Velha::Caida => (crime.caiu[0].unwrap_or(casa::JANELA), Pose::Caida, false),
    };
    let giro = match cena.velha {
        Velha::AtrasDaPorta => planta.giro(Vec2::NEG_Y),
        Velha::Caida => planta.giro(crime.tombo[0]),
        _ => para_a_janela,
    };
    direcao.0.push(Marca { quem: "aliona", de: planta.mundo(casa::LIMIAR), em: planta.mundo(em), giro, pose, encara, passo: 1.35 });
    if !matches!(cena.velha, Velha::AtrasDaPorta | Velha::Caida)
        && let Some(pes) = de_pe("aliona")
    {
        briga.figurantes.push(("aliona", Vulto { pes, altura: 1.55 }));
    }
    let entrada = meio_da_porta + Vec2::Y * 0.7;
    match cena.irma {
        Irma::Longe => {}
        Irma::NaSala | Irma::Caida => {
            let caida = cena.irma == Irma::Caida;
            let em = if caida { crime.caiu[1].unwrap_or(casa::MEIO_DA_SALA) } else { casa::MEIO_DA_SALA };
            let giro = if caida { planta.giro(crime.tombo[1]) } else { para_a_janela };
            direcao.0.push(Marca { quem: "lizavieta", de: planta.mundo(entrada), em: planta.mundo(em), giro, pose: if caida { Pose::Caida } else { Pose::Pasma }, encara: !caida, passo: 0.8 });
            if let Some(pes) = de_pe("lizavieta").filter(|_| !caida) {
                briga.figurantes.push(("lizavieta", Vulto { pes, altura: 1.66 }));
            }
        }
        // Corre para a escada, e some.
        Irma::Fugiu if crime.fugiu_em.is_some_and(|t| agora - t < 4.0) => {
            direcao.0.push(Marca { quem: "lizavieta", de: planta.mundo(entrada), em: planta.mundo(casa::CHEGADA - Vec2::X * 0.9), giro: para_a_janela, pose: Pose::DePe, encara: false, passo: 2.6 });
        }
        Irma::Fugiu => {}
    }
    // Enquanto passam pelo patamar, os passos e as vozes vêm de lá.
    if cena.passam() && (cena.ha() / 0.5).floor() > ((cena.ha() - dt) / 0.5).floor() {
        let k = (cena.ha() - SOBEM.1) / (SOBEM.2 - SOBEM.1);
        sons.write(Som::em("passo_madeira", planta.ponto(casa::CHEGADA.lerp(meio_da_porta - Vec2::Y * 0.8, k), 0.1), 0.9));
    }
    if cena.etapa == Etapa::Cerco && cena.porta != Porta::Trancada && (cena.ha() / 0.9).floor() > ((cena.ha() - dt) / 0.9).floor() {
        sons.write(Som::em("porta", planta.ponto(meio_da_porta, 1.2), 0.6));
    }
}

fn capitular(texto: &str) -> String {
    let mut letras = texto.chars();
    letras.next().map_or(String::new(), |c| c.to_uppercase().chain(letras).collect())
}

/// A versão só narrada: o mesmo roteiro, contado em legendas, com a sorte no lugar do tempo.
fn narrar(planta: Option<Res<Planta>>, tabela: Res<Tabela>, opcoes: Res<Opcoes>, fim: Res<Fim>, mut historia: ResMut<Historia>, mut vida: ResMut<Vida>, mut crime: ResMut<Crime>, mut dicas: ResMut<Dicas>, mut intencao: ResMut<Intencao>, jogador: Single<&Jogador>) {
    let Some(planta) = planta else { return };
    let pendente = historia.ocorreu("patio") && !historia.ocorreu("crime") && !historia.ocorreu("desistiu");
    if !pendente || crime.dentro || crime.passagem.is_some() || fim.0.is_some() {
        // Quem guardou o jogo lá em cima com o golpe já dado desceu por conta do jogo.
        if !crime.dentro && crime.passagem.is_none() && historia.ocorreu("crime") && !historia.ocorreu("escada") && !historia.ocorreu("sem_nada") {
            historia.registrar("saiu");
        }
        return;
    }
    let ao_portao = jogador.em.distance(planta.centro) < 4.2 && (jogador.em - planta.centro).dot(planta.rumo.perp()) > 0.0;
    if opcoes.crime_narrado && !historia.ocorreu("narrada") && ao_portao && !historia.escolhendo() {
        dicas.e = Some("Subir ao quarto andar".into());
        if std::mem::take(&mut intencao.interagir) {
            historia.registrar("narrada");
        }
    }
    let (so_a_bolsa, revirou) = (historia.ocorreu("n_bolsa"), historia.ocorreu("n_revirar"));
    if !(so_a_bolsa || revirou) {
        return;
    }
    // A resposta do menu vira os mesmos fatos da cena jogada; Lizavieta volta pela sorte da vida.
    let semente = semente_da_vida(historia.semente, vida.vida_numero);
    let volta = sorte_de("lizavieta", semente) < 0.5;
    let contar = |historia: &mut Historia, chave: &str| historia.pensamentos.extend(tabela.narrada[chave].iter().cloned());
    historia.registrar("matou");
    contar(&mut historia, if revirou { "revirar" } else { "bolsa" });
    if revirou {
        historia.registrar("revirou");
    }
    if volta {
        historia.registrar("lizavieta_voltou");
        historia.registrar("lizavieta_cai");
    }
    contar(&mut historia, if volta { "lizavieta" } else { "sem_ela" });
    if revirou {
        historia.registrar("koch");
        contar(&mut historia, "koch");
    }
    contar(&mut historia, "saida");
    historia.registrar("saiu");
    // Quem não jogou a cena não escolheu os descuidos: ficam os do livro.
    let peso = calor_das(&vida.provas);
    for prova in [Prova::PortaAberta, Prova::PenhorDeixado] {
        juntar(&mut vida.provas, prova);
    }
    vida.calor = (vida.calor + calor_das(&vida.provas) - peso).min(100.0);
    crime.cena = None;
}

#[cfg(test)]
mod testes {
    use super::*;

    const DT: f32 = 0.25;

    fn cena(semente: u64) -> Cena {
        Cena::nova(sorte_de("lizavieta", semente), semente)
    }

    /// Roda a cena com a mesma entrada por `segundos`, e devolve os sinais.
    fn passar(c: &mut Cena, segundos: f32, e: Entrada) -> Vec<Sinal> {
        let mut sinais = Vec::new();
        let mut t = 0.0;
        while t < segundos {
            sinais.extend(c.tick(&Entrada { dt: DT, ..e }));
            t += DT;
        }
        sinais
    }

    fn uma(c: &mut Cena, e: Entrada) -> Vec<Sinal> {
        c.tick(&Entrada { dt: DT, ..e })
    }

    fn em(onde: Onde) -> Entrada {
        Entrada { onde, ..default() }
    }

    /// Sobe, toca, espera, entrega o penhor e espera ela chegar à janela.
    fn ate_a_janela(c: &mut Cena) {
        uma(c, em(Onde::Patamar));
        assert_eq!(c.etapa, Etapa::Patamar);
        assert_eq!(uma(c, Entrada { tocou: true, ..em(Onde::Patamar) }), [Sinal::Som("sineta")]);
        passar(c, 9.0, em(Onde::Patamar));
        assert_eq!((c.etapa, c.porta, c.velha), (Etapa::Aberta, Porta::Aberta, Velha::NoLimiar));
        assert_eq!(uma(c, Entrada { entregou: true, ..em(Onde::Antessala) }), [Sinal::Diz(Papel::Aliona, "penhor")]);
        passar(c, ANDA + 0.5, em(Onde::Saleta));
        assert_eq!((c.etapa, c.velha), (Etapa::Barbante, Velha::NaJanela));
    }

    fn golpe(alvo: Alvo) -> Entrada {
        Entrada { golpe: Some((alvo, true)), machado_a_vista: true, ..em(Onde::Saleta) }
    }

    fn ate_o_golpe(c: &mut Cena) {
        ate_a_janela(c);
        assert_eq!(uma(c, golpe(Alvo::Aliona)), [Sinal::Fato("matou")]);
        assert_eq!((c.etapa, c.velha, c.matou), (Etapa::Depois, Velha::Caida, true));
    }

    fn faz(c: &mut Cena, feito: Feito, onde: Onde) {
        assert!(c.pode(feito, onde), "{feito:?} em {onde:?}, na etapa {:?}", c.etapa);
        passar(c, feito.demora(), em(onde));
        uma(c, Entrada { fez: Some(feito), ..em(onde) });
    }

    #[test]
    fn as_falas_estao_todas_no_arquivo() {
        let tabela = Tabela::ler(include_str!("../../assets/crime.ron")).unwrap();
        let mut sorte = Sorte::nova(3);
        for chave in FALAS {
            assert!(!tabela.fala(chave, &mut sorte).is_empty());
        }
        assert!(Tabela::ler("(falas: {}, narrada: {})").is_err());
        for feito in Feito::TODOS {
            assert!(feito.demora() > 0.0 && !feito.dica().is_empty());
        }
    }

    #[test]
    fn a_planta_tem_cada_comodo_no_seu_lugar() {
        let lugares = [
            (casa::CHEGADA, Onde::Escada),
            ((casa::PORTA[0] + casa::PORTA[1]) * 0.5 - Vec2::Y * 0.8, Onde::Patamar),
            (casa::LIMIAR, Onde::Antessala),
            (casa::JANELA, Onde::Saleta),
            (casa::MEIO_DA_SALA, Onde::Saleta),
            (casa::COMODA, Onde::Quarto),
            (casa::BAU, Onde::Quarto),
            (casa::BALDE, Onde::Cozinha),
            (Vec2::new(5.0, 5.0), Onde::Vazio),
            (Vec2::new(0.0, -3.0), Onde::Fora),
            (Vec2::new(15.0, 1.5), Onde::Fora),
        ];
        for (ponto, onde) in lugares {
            assert_eq!(Onde::de(ponto), onde, "{ponto}");
        }
    }

    #[test]
    fn a_mesma_semente_traz_lizavieta_na_mesma_hora() {
        for semente in 0..300 {
            let (a, b) = (cena(semente), cena(semente));
            assert_eq!((a.volta, a.barbante), (b.volta, b.barbante));
            assert!((VOLTA.0..=VOLTA.1).contains(&a.volta) && (BARBANTE.0..=BARBANTE.1).contains(&a.barbante), "{} e {}", a.volta, a.barbante);
        }
        let cedo = (0..300).filter(|s| cena(*s).volta < 140.0).count();
        assert!((60..160).contains(&cedo), "em 300 vidas ela voltou cedo {cedo} vezes");
    }

    #[test]
    fn ninguem_manda_e_quem_nao_faz_e_posto_para_fora() {
        let mut c = cena(7);
        ate_a_janela(&mut c);
        // O barbante dura o que foi sorteado; depois ela se vira, briga e o põe na rua.
        let sinais = passar(&mut c, 40.0, em(Onde::Saleta));
        assert_eq!(sinais, [Sinal::Diz(Papel::Aliona, "virou"), Sinal::Diz(Papel::Aliona, "fora"), Sinal::Fato("desistiu"), Sinal::Rua]);
        assert!(c.acabou() && !c.matou && c.fatos == ["la_em_cima", "desistiu"] && c.provas.is_empty());
        // Daí em diante, nada: nem tocando de novo.
        assert!(passar(&mut c, 30.0, Entrada { tocou: true, golpe: Some((Alvo::Aliona, true)), ..em(Onde::Patamar) }).is_empty());

        // Quem sobe, olha a porta e desce sem tocar pode voltar outro dia.
        let mut c = cena(7);
        uma(&mut c, em(Onde::Patamar));
        assert_eq!(uma(&mut c, Entrada { desceu: true, ..em(Onde::Escada) }), [Sinal::Rua]);
        assert_eq!((c.etapa, c.fatos.as_slice()), (Etapa::Fora, ["la_em_cima"].as_slice()));
        // Quem toca e foge desistiu.
        uma(&mut c, em(Onde::Patamar));
        uma(&mut c, Entrada { tocou: true, ..em(Onde::Patamar) });
        assert_eq!(uma(&mut c, Entrada { desceu: true, ..em(Onde::Escada) }), [Sinal::Fato("desistiu"), Sinal::Rua]);
    }

    #[test]
    fn tocar_de_novo_a_assusta_e_o_machado_a_vista_tambem() {
        let (mut calmo, mut afoito) = (cena(11), cena(11));
        for (c, toques) in [(&mut calmo, 1), (&mut afoito, 4)] {
            uma(c, em(Onde::Patamar));
            for _ in 0..toques {
                uma(c, Entrada { tocou: true, ..em(Onde::Patamar) });
            }
        }
        assert!(afoito.barbante < calmo.barbante && afoito.barbante >= 8.0);
        let demora = |c: &mut Cena| (0..200).find(|_| !uma(c, em(Onde::Patamar)).is_empty()).unwrap();
        assert!(demora(&mut afoito) > demora(&mut calmo) + 20, "ela demora mais a abrir");

        // De porta aberta, com o machado na mão: ela grita, e o prédio ouve.
        let sinais = passar(&mut calmo, 3.0, Entrada { machado_a_vista: true, ..em(Onde::Patamar) });
        assert_eq!(sinais, [Sinal::Diz(Papel::Aliona, "machado"), Sinal::Fato("desistiu"), Sinal::Rua]);
        assert_eq!(calmo.provas, [Prova::Grito]);
        // Bater nela sem o machado dá no mesmo.
        let mut c = cena(5);
        ate_a_janela(&mut c);
        let sinais = uma(&mut c, Entrada { golpe: Some((Alvo::Aliona, false)), ..em(Onde::Saleta) });
        assert_eq!(sinais, [Sinal::Diz(Papel::Aliona, "socorro"), Sinal::Fato("desistiu"), Sinal::Rua]);
        // E quem a golpeia de frente não a pega calada.
        let mut c = cena(5);
        uma(&mut c, em(Onde::Patamar));
        uma(&mut c, Entrada { tocou: true, ..em(Onde::Patamar) });
        passar(&mut c, 9.0, em(Onde::Patamar));
        uma(&mut c, Entrada { golpe: Some((Alvo::Aliona, true)), ..em(Onde::Patamar) });
        assert!(c.matou && c.provas == [Prova::Grito] && !c.penhor_la);
    }

    #[test]
    fn quem_sai_em_menos_de_noventa_segundos_nunca_a_encontra() {
        for semente in 0..400 {
            let mut c = cena(semente);
            ate_o_golpe(&mut c);
            faz(&mut c, Feito::Bolsa, Onde::Saleta);
            let resto = 88.0 - c.desde_o_golpe;
            let sinais = passar(&mut c, resto, em(Onde::Antessala));
            assert!(sinais.is_empty(), "semente {semente}: {sinais:?}");
            assert!(c.desde_o_golpe < 90.0);
            assert_eq!(uma(&mut c, Entrada { desceu: true, ..em(Onde::Escada) }), [Sinal::Fato("saiu"), Sinal::Rua]);
            assert_eq!(c.fatos, ["la_em_cima", "matou", "saiu"]);
            // Saiu depressa e largou tudo como estava.
            assert_eq!(c.provas, [Prova::PortaAberta, Prova::SangueNaRoupa, Prova::SangueNoMachado, Prova::PenhorDeixado]);
        }
    }

    #[test]
    fn a_ganancia_custa_tempo_e_o_cuidado_apaga_provas() {
        // Revirar tudo e lavar tudo, sem contar um passo entre uma coisa e outra, já passa
        // da hora em que Lizavieta volta na pior sorte.
        let tudo: f32 = [Feito::Chaves, Feito::Bolsa, Feito::Comoda, Feito::Bau, Feito::LavarMachado, Feito::LavarMaos, Feito::Penhor].iter().map(|f| f.demora()).sum();
        assert!(tudo > 70.0 && tudo + 25.0 > VOLTA.0, "{tudo} s");
        // Com a pior sorte, quem revira tudo e ainda vai lavar as mãos a encontra no caminho.
        let semente = (0..).find(|s| cena(*s).volta < 95.0).unwrap();
        let mut c = cena(semente);
        ate_o_golpe(&mut c);
        assert!(!c.pode(Feito::Comoda, Onde::Quarto), "sem as chaves a cômoda não abre");
        faz(&mut c, Feito::Chaves, Onde::Saleta);
        assert!(!c.pode(Feito::Bau, Onde::Quarto), "a chave do baú está na cômoda");
        let resto = [(Feito::Bolsa, Onde::Saleta), (Feito::Comoda, Onde::Quarto), (Feito::Bau, Onde::Quarto), (Feito::LavarMachado, Onde::Cozinha), (Feito::LavarMaos, Onde::Cozinha), (Feito::Penhor, Onde::Saleta)];
        let mut feitos = 0;
        for (feito, onde) in resto {
            // Quatro segundos de um cômodo ao outro, e o tempo da coisa.
            passar(&mut c, 4.0 + feito.demora(), em(onde));
            if c.etapa != Etapa::Depois {
                break;
            }
            uma(&mut c, Entrada { fez: Some(feito), ..em(onde) });
            feitos += 1;
        }
        assert!(feitos >= 3 && feitos < resto.len(), "ela chegou depois de {feitos} coisas");
        assert!(c.bau && c.fatos.contains(&"lizavieta_voltou") && c.etapa == Etapa::Liza && c.irma == Irma::NaSala && c.porta == Porta::Aberta);

        // O cuidadoso: tranca, pega só a bolsa, lava tudo, apanha o embrulho, fecha ao sair.
        let mut c = cena(semente);
        ate_o_golpe(&mut c);
        faz(&mut c, Feito::Trancar, Onde::Antessala);
        faz(&mut c, Feito::Bolsa, Onde::Saleta);
        faz(&mut c, Feito::Penhor, Onde::Saleta);
        faz(&mut c, Feito::LavarMachado, Onde::Cozinha);
        faz(&mut c, Feito::LavarMaos, Onde::Cozinha);
        faz(&mut c, Feito::Destrancar, Onde::Antessala);
        assert!(!c.pode(Feito::Fechar, Onde::Antessala), "a porta se fecha por fora");
        faz(&mut c, Feito::Fechar, Onde::Patamar);
        assert_eq!(uma(&mut c, Entrada { desceu: true, ..em(Onde::Escada) }), [Sinal::Fato("saiu"), Sinal::Rua]);
        assert!(c.provas.is_empty(), "{:?}", c.provas);
        // Mexer no corpo depois de lavar suja de novo.
        let mut c = cena(semente);
        ate_o_golpe(&mut c);
        faz(&mut c, Feito::LavarMaos, Onde::Cozinha);
        assert!(!c.maos_sujas);
        faz(&mut c, Feito::Chaves, Onde::Saleta);
        assert!(c.maos_sujas);
        // Quem não leva nada sai de mãos vazias, e o roteiro sabe.
        let mut c = cena(semente);
        ate_o_golpe(&mut c);
        assert_eq!(uma(&mut c, Entrada { desceu: true, ..em(Onde::Escada) }), [Sinal::Fato("saiu_sem_nada"), Sinal::Rua]);
    }

    /// A cena com Lizavieta já no meio da sala.
    fn com_lizavieta() -> Cena {
        let semente = (0..).find(|s| cena(*s).volta < 100.0).unwrap();
        let mut c = cena(semente);
        ate_o_golpe(&mut c);
        let sinais = passar(&mut c, 101.0, em(Onde::Quarto));
        assert_eq!(sinais, [Sinal::Som("porta"), Sinal::Fato("lizavieta_voltou")]);
        assert_eq!(c.etapa, Etapa::Liza);
        c
    }

    #[test]
    fn lizavieta_tem_tres_saidas_e_a_tranca_a_poupa() {
        // O machado.
        let mut c = com_lizavieta();
        assert_eq!(uma(&mut c, golpe(Alvo::Lizavieta)), [Sinal::Fato("lizavieta_cai")]);
        assert_eq!((c.etapa, c.irma), (Etapa::Depois, Irma::Caida));
        // Passar por ela e correr: ela viu.
        let mut c = com_lizavieta();
        assert_eq!(uma(&mut c, em(Onde::Patamar)), [Sinal::Fato("lizavieta_viu")]);
        assert_eq!(c.provas, [Prova::VistoNaEscada(Quem::Lizavieta)]);
        // Ficar parado: ela grita.
        let mut c = com_lizavieta();
        let sinais = passar(&mut c, PASMO + 1.0, em(Onde::Quarto));
        assert_eq!(sinais[..2], [Sinal::Diz(Papel::Lizavieta, "grita"), Sinal::Fato("lizavieta_viu")]);
        assert!(c.provas.contains(&Prova::Grito) && c.irma == Irma::Fugiu);
        assert!(!c.fatos.contains(&"lizavieta_cai"), "matá-la nunca é a única saída");
        // Com a tranca passada, ela chama e vai embora.
        let semente = (0..).find(|s| cena(*s).volta < 100.0).unwrap();
        let mut c = cena(semente);
        ate_o_golpe(&mut c);
        faz(&mut c, Feito::Trancar, Onde::Antessala);
        let sinais = passar(&mut c, 100.0, em(Onde::Quarto));
        assert_eq!(sinais, [Sinal::Som("porta"), Sinal::Diz(Papel::Lizavieta, "chama")]);
        assert_eq!((c.etapa, c.irma), (Etapa::Depois, Irma::Longe));
    }

    /// A cena com Koch à porta: sem Lizavieta (ele estava no patamar quando ela passou).
    fn com_koch(trancada: bool) -> Cena {
        let mut c = cena(3);
        ate_o_golpe(&mut c);
        if trancada {
            faz(&mut c, Feito::Trancar, Onde::Antessala);
        }
        passar(&mut c, 400.0, em(Onde::Quarto));
        c
    }

    #[test]
    fn koch_sacode_a_porta_e_quem_sobe_passa_a_um_metro() {
        // Com a tranca passada, ele desiste e vai buscar o zelador.
        let mut c = cena(3);
        ate_o_golpe(&mut c);
        faz(&mut c, Feito::Trancar, Onde::Antessala);
        let mut sinais = Vec::new();
        while c.etapa != Etapa::Subindo {
            sinais.extend(uma(&mut c, em(Onde::Quarto)));
            assert!(c.desde_o_golpe < 500.0, "a cena parou em {:?}", c.etapa);
        }
        let falas: Vec<&str> = sinais.iter().filter_map(|s| if let Sinal::Diz(Papel::Koch, f) = s { Some(*f) } else { None }).collect();
        assert_eq!(falas, ["bate", "tranca", "zelador", "desce"]);
        assert!(c.fatos.contains(&"koch") && c.provas.is_empty());
        // Escondido no apartamento vazio enquanto sobem: ninguém o vê.
        faz(&mut c, Feito::Destrancar, Onde::Antessala);
        let sinais = passar(&mut c, SOBEM.2 + 1.0, em(Onde::Vazio));
        assert_eq!(sinais, [Sinal::Diz(Papel::Zelador, "sobem"), Sinal::Diz(Papel::Zelador, "patamar")]);
        assert_eq!(c.etapa, Etapa::Depois);
        uma(&mut c, Entrada { desceu: true, ..em(Onde::Escada) });
        assert_eq!(c.provas, [Prova::PortaAberta, Prova::SangueNaRoupa, Prova::SangueNoMachado, Prova::PenhorDeixado]);

        // No patamar quando eles chegam: visto.
        let mut c = com_koch(true);
        assert_eq!(c.etapa, Etapa::Depois, "sozinho no apartamento, o cerco passa e eles entram");
        assert_eq!(c.provas, [Prova::VistoNaEscada(Quem::Zelador)], "e o acham lá dentro");
        let mut c = cena(3);
        ate_o_golpe(&mut c);
        faz(&mut c, Feito::Trancar, Onde::Antessala);
        while c.etapa != Etapa::Subindo {
            uma(&mut c, em(Onde::Quarto));
        }
        faz(&mut c, Feito::Destrancar, Onde::Antessala);
        // Descer logo, antes de eles entrarem na escada, ainda é limpo.
        let mut cedo = c.clone();
        uma(&mut cedo, Entrada { desceu: true, ..em(Onde::Escada) });
        assert!(!cedo.provas.contains(&Prova::VistoNaEscada(Quem::Zelador)));
        passar(&mut c, SOBEM.1 + 1.0, em(Onde::Patamar));
        assert!(c.provas.contains(&Prova::VistoNaEscada(Quem::Zelador)));

        // Sem tranca: segurar a porta aguenta; largar, não.
        let mut c = com_koch(false);
        assert!(c.provas.contains(&Prova::VistoNaEscada(Quem::Koch)), "ninguém segurou: {:?}", c.provas);
        // (A tranca fica passada até Lizavieta ir embora; depois ele a abre e Koch o pega de porta solta.)
        let mut c = cena(3);
        ate_o_golpe(&mut c);
        faz(&mut c, Feito::Trancar, Onde::Antessala);
        let espera = c.volta + 2.0 - c.desde_o_golpe;
        passar(&mut c, espera, em(Onde::Antessala));
        faz(&mut c, Feito::Destrancar, Onde::Antessala);
        while c.etapa != Etapa::Cerco {
            uma(&mut c, em(Onde::Antessala));
            assert!(c.desde_o_golpe < 500.0);
        }
        passar(&mut c, CERCO + 1.0, Entrada { segura: true, ..em(Onde::Antessala) });
        assert!(c.etapa == Etapa::Subindo && c.provas.is_empty(), "{:?}: {:?}", c.etapa, c.provas);
        // E quem aguenta um pouco alcança a tranca, e não precisa mais segurar.
        let mut d = c.clone();
        (d.etapa, d.t, d.solta) = (Etapa::Cerco, 0.0, 0.0);
        uma(&mut d, Entrada { fez: Some(Feito::Trancar), ..em(Onde::Antessala) });
        passar(&mut d, CERCO, em(Onde::Antessala));
        assert!(d.etapa == Etapa::Subindo && d.porta == Porta::Trancada && d.provas.is_empty());
    }

    /// Para onde se pode andar de cada cômodo, com a porta dela aberta ou não.
    fn vizinhos(onde: Onde, aberta: bool) -> Vec<Onde> {
        match onde {
            Onde::Fora => vec![Onde::Escada],
            Onde::Escada => vec![Onde::Patamar],
            Onde::Patamar if aberta => vec![Onde::Escada, Onde::Vazio, Onde::Antessala],
            Onde::Patamar => vec![Onde::Escada, Onde::Vazio],
            Onde::Vazio => vec![Onde::Patamar],
            Onde::Antessala if aberta => vec![Onde::Patamar, Onde::Saleta, Onde::Cozinha],
            Onde::Antessala => vec![Onde::Saleta, Onde::Cozinha],
            Onde::Saleta => vec![Onde::Antessala, Onde::Quarto],
            Onde::Quarto => vec![Onde::Saleta],
            Onde::Cozinha => vec![Onde::Antessala],
        }
    }

    /// O próximo cômodo no caminho da escada.
    fn rumo_a_escada(onde: Onde) -> Onde {
        match onde {
            Onde::Quarto => Onde::Saleta,
            Onde::Saleta | Onde::Cozinha => Onde::Antessala,
            Onde::Antessala | Onde::Vazio => Onde::Patamar,
            _ => Onde::Escada,
        }
    }

    #[test]
    fn todos_os_caminhos_chegam_a_rua_e_nenhum_trava() {
        let mut dado = Sorte::nova(1865);
        let (mut mataram, mut desistiram, mut voltaram) = (0, 0, 0);
        for jogo in 0..3000_u64 {
            let mut c = cena(jogo);
            let mut onde = Onde::Escada;
            uma(&mut c, em(onde));
            // Um jogador sem juízo: anda a esmo e aperta tudo, por até cinco minutos.
            let passos = 40 + dado.ate(1200);
            for _ in 0..passos {
                if c.etapa == Etapa::Fim || c.etapa == Etapa::Fora {
                    break;
                }
                if dado.ate(4) == 0 {
                    let para = vizinhos(onde, c.porta == Porta::Aberta);
                    onde = para[dado.ate(para.len())];
                }
                let presente = matches!(c.velha, Velha::NoLimiar | Velha::IndoAJanela | Velha::NaJanela | Velha::Virada);
                let e = Entrada {
                    dt: DT,
                    onde,
                    tocou: dado.ate(12) == 0,
                    entregou: dado.ate(6) == 0,
                    golpe: if presente && dado.ate(40) == 0 {
                        Some((Alvo::Aliona, dado.ate(3) > 0))
                    } else if c.irma == Irma::NaSala && dado.ate(12) == 0 {
                        Some((Alvo::Lizavieta, dado.ate(3) > 0))
                    } else {
                        None
                    },
                    fez: (dado.ate(5) == 0).then(|| Feito::TODOS[dado.ate(Feito::TODOS.len())]),
                    segura: dado.ate(2) == 0,
                    desceu: onde == Onde::Escada && dado.ate(60) == 0,
                    machado_a_vista: dado.ate(30) == 0,
                };
                c.tick(&e);
            }
            // Depois, só quer ir embora: abre o que estiver trancado e desce.
            let mut quadros = 0;
            while !matches!(c.etapa, Etapa::Fim | Etapa::Fora) {
                let fez = (c.porta != Porta::Aberta && onde.dentro()).then_some(Feito::Destrancar);
                c.tick(&Entrada { dt: DT, onde, fez, desceu: onde == Onde::Escada, ..default() });
                if c.porta == Porta::Aberta || !onde.dentro() || onde != Onde::Antessala {
                    onde = rumo_a_escada(onde);
                }
                quadros += 1;
                assert!(quadros < 400, "jogo {jogo}: travou em {:?}, em {onde:?}, com a porta {:?}", c.etapa, c.porta);
            }
            let tem = |fato: &str| c.fatos.contains(&fato);
            let saidas = [tem("saiu"), tem("saiu_sem_nada"), tem("desistiu")].iter().filter(|s| **s).count();
            if tem("matou") {
                mataram += 1;
                assert!(saidas == 1 && !tem("desistiu"), "jogo {jogo}: {:?}", c.fatos);
            } else if c.etapa == Etapa::Fim {
                desistiram += 1;
                assert!(saidas == 1 && tem("desistiu"), "jogo {jogo}: {:?}", c.fatos);
            } else {
                voltaram += 1;
                assert_eq!(c.fatos, ["la_em_cima"], "jogo {jogo}");
            }
            assert!(!tem("lizavieta_cai") || tem("lizavieta_voltou"));
            assert!(!(tem("lizavieta_cai") && tem("lizavieta_viu")));
            assert!(!tem("koch") && !tem("revirou") && !tem("lizavieta_voltou") || tem("matou"));
        }
        assert!(mataram > 200 && desistiram > 200 && voltaram > 20, "{mataram} mataram, {desistiram} desistiram, {voltaram} voltaram sem tocar");
    }
}
