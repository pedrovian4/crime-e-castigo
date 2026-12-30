//! Perceber e reagir. Uma pessoa vê, estranha, entende e só então age. Aqui ficam as contas:
//! quanto alguém vê e ouve, a suspeita que enche e esvazia, o tempo de cair em si e o que cada
//! gente faz quando entende (`assets/reacoes.ron`).
//!
//! O jogador lê o próprio risco no corpo das pessoas: o olho que salta, a cabeça que vira, a
//! conversa que se cala. Nada disso vai para a tela em barra ou ícone.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use crate::povo::gente::Tipo;

/// Abaixo desta nota de visão nem vale lançar o raio contra a parede.
pub const VE: f32 = 0.15;

/// Quanto alguém em `de`, de frente para `frente`, vê o que está em `alvo`: de 0 a 1. Cai com
/// a distância (inteira até 6 m, nada a 30; de noite, nada a 14), com o ângulo (inteira no
/// centro, metade a 60 graus, nada além de 100) e com a chuva. A parede é conta de quem chama.
pub fn visao(de: Vec2, frente: Vec2, alvo: Vec2, noite: f32, chuva: f32) -> f32 {
    let para = alvo - de;
    let d = para.length();
    let alcance = 30.0 - 16.0 * noite.clamp(0.0, 1.0);
    let perto = 1.0 - ((d - 6.0) / (alcance - 6.0)).clamp(0.0, 1.0);
    let graus = frente.normalize_or(Vec2::NEG_Y).dot(para / d.max(1e-3)).clamp(-1.0, 1.0).acos().to_degrees();
    let angulo = if graus <= 60.0 { 1.0 - 0.5 * graus / 60.0 } else { (0.5 * (100.0 - graus) / 40.0).max(0.0) };
    perto * angulo * (1.0 - 0.5 * chuva.clamp(0.0, 1.0))
}

/// Quanto se ouve a `d` metros um barulho de força `forca` (0 a 1): sem ângulo, e a parede
/// corta 60%. Quem ouve sem ver vira a cabeça para o som, não para o autor.
pub fn audicao(d: f32, forca: f32, parede: bool) -> f32 {
    let raio = 4.0 + 26.0 * forca.clamp(0.0, 1.0);
    ((1.0 - d / raio) * if parede { 0.4 } else { 1.0 }).max(0.0)
}

/// Até onde a suspeita já chegou.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fase {
    Alheio,
    /// O olho salta para você; a cabeça, não.
    Notou,
    /// Para, vira a cabeça, cala a conversa.
    Desconfia,
    /// Age.
    Certeza,
}

pub fn fase(suspeita: f32) -> Fase {
    match suspeita {
        s if s >= 0.85 => Fase::Certeza,
        s if s >= 0.5 => Fase::Desconfia,
        s if s >= 0.2 => Fase::Notou,
        _ => Fase::Alheio,
    }
}

/// O que o jogador está fazendo que dá na vista.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conduta {
    pub machado: bool,
    pub mao_no_bolso: bool,
    pub correndo: bool,
    pub sangue: bool,
    /// Homem feito pulando na rua, ou passando por cima de uma banca.
    pub pulando: bool,
}

impl Conduta {
    /// Quanto enche a suspeita por segundo de visão plena.
    pub fn taxa(&self) -> f32 {
        1.5 * f32::from(self.machado) + 0.9 * f32::from(self.mao_no_bolso) + 1.2 * f32::from(self.sangue) + 0.15 * f32::from(self.correndo) + 0.5 * f32::from(self.pulando)
    }

    /// Até onde essa conduta, sozinha, leva a suspeita. Quem só corre chega a ser estranhado,
    /// nunca denunciado: se correr já alarma, ninguém corre.
    pub fn teto(&self) -> f32 {
        if self.machado || self.mao_no_bolso || self.sangue { 1.0 } else if self.correndo || self.pulando { 0.6 } else { 0.0 }
    }

    /// Que ocasião é essa para quem chega à certeza.
    pub fn ocasiao(&self) -> Ocasiao {
        if self.machado || self.sangue { Ocasiao::Violencia } else { Ocasiao::Furto }
    }
}

/// A suspeita depois de `dt` vendo o jogador com nota `nota` (0 a 1): sobe com o que vê,
/// desce 0,15 por segundo quando não há o que ver, e mais devagar enquanto ainda há.
pub fn suspeitar(suspeita: f32, nota: f32, conduta: &Conduta, dt: f32) -> f32 {
    let sobe = nota * conduta.taxa();
    if sobe > 0.0 && suspeita < conduta.teto() {
        (suspeita + (sobe - 0.10) * dt).clamp(0.0, conduta.teto().max(suspeita))
    } else {
        (suspeita - 0.15 * dt).max(0.0)
    }
}

/// O que acontece diante de alguém.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ocasiao {
    Furto,
    Violencia,
    Tranco,
    Gritaria,
}

/// Segundos entre entender e agir. O susto é quase reflexo; o furto leva um instante; o que
/// não faz sentido (um machado na praça) deixa a pessoa olhando parada. Velho demora mais.
/// `sorte` vai de 0 a 1.
pub fn atraso(ocasiao: Ocasiao, tipo: Tipo, sorte: f32) -> f32 {
    let (de, ate) = match ocasiao {
        Ocasiao::Tranco | Ocasiao::Gritaria => (0.15, 0.35),
        Ocasiao::Furto => (0.5, 1.2),
        Ocasiao::Violencia => (1.0, 2.0),
    };
    (de + (ate - de) * sorte.clamp(0.0, 1.0)) * if tipo == Tipo::Velho { 1.5 } else { 1.0 }
}

/// A reação forte de um vira estímulo para os outros, com 70% da força. Quem não viu o crime
/// vê a fuga. Corta abaixo de 0,2 e no terceiro salto, para não alimentar a si mesma.
pub fn eco(forca: f32, saltos: u8) -> Option<(f32, u8)> {
    let forca = forca * 0.7;
    (saltos < 3 && forca >= 0.2).then_some((forca, saltos + 1))
}

/// Sem ninguém que tenha visto, nada chega à polícia; com três que viram, chega inteiro, e
/// além disso dobra devagar. Conta quem chegou à certeza, não quem estava por perto.
pub fn testemunhas_pesam(testemunhas: usize) -> f32 {
    (0.5 * testemunhas as f32).min(1.5)
}

/// O que se faz ao entender.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Reacao {
    Ignora,
    Olha,
    Encara,
    Para,
    VaiVer,
    Cochicha,
    Resmunga,
    Aponta,
    MaoAoPeito,
    Grita,
    ChamaOGuarda,
    Foge,
    Paralisa,
    Chora,
    Persegue,
    Adverte,
    Recolhe,
    Xinga,
    Desculpa,
    Devolve,
    Cai,
}

/// Como a reação aparece: o que os pés fazem, o que a boca diz, se os outros ouvem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pes {
    Segue,
    /// Para e olha, por tantos segundos.
    Olha(f32),
    Foge(f32),
    VaiAteEle,
}

impl Reacao {
    pub fn pes(self) -> Pes {
        match self {
            Reacao::Ignora | Reacao::Recolhe | Reacao::Devolve | Reacao::Desculpa | Reacao::Xinga | Reacao::Cai => Pes::Segue,
            Reacao::Olha | Reacao::Para | Reacao::Resmunga => Pes::Olha(1.8),
            Reacao::Encara | Reacao::Cochicha | Reacao::Aponta | Reacao::MaoAoPeito | Reacao::VaiVer | Reacao::Chora => Pes::Olha(2.8),
            Reacao::Grita | Reacao::ChamaOGuarda | Reacao::Paralisa => Pes::Olha(3.2),
            Reacao::Foge => Pes::Foge(3.5),
            Reacao::Persegue | Reacao::Adverte => Pes::VaiAteEle,
        }
    }

    /// O que diz em voz alta, se diz.
    pub fn fala(self, ocasiao: Ocasiao) -> Option<&'static str> {
        Some(match self {
            Reacao::Grita if ocasiao == Ocasiao::Violencia => "Socorro! Acudam!",
            Reacao::Grita => "Pega! Pega o ladrão!",
            Reacao::ChamaOGuarda => "Guarda! Guarda!",
            Reacao::Aponta => "Olha lá! Foi aquele ali!",
            Reacao::MaoAoPeito => "Ai, meu Deus...",
            Reacao::Resmunga => "No meu tempo não se via disso.",
            Reacao::Cochicha => "Viu aquilo? Não olhe, não olhe.",
            _ => return None,
        })
    }

    /// Grito que a rua ouve e que chama o guarda.
    pub fn alarde(self) -> bool {
        matches!(self, Reacao::Grita | Reacao::ChamaOGuarda)
    }

    /// Reação forte o bastante para os outros reagirem a ela.
    pub fn contagia(self) -> bool {
        matches!(self, Reacao::Grita | Reacao::ChamaOGuarda | Reacao::Foge)
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Linha {
    pub furto: Reacao,
    pub violencia: Reacao,
    pub tranco: Reacao,
    pub gritaria: Reacao,
}

/// A tabela de reações, lida de `assets/reacoes.ron`.
#[derive(Resource, Debug, Deserialize)]
pub struct Reacoes {
    reacoes: HashMap<Tipo, Linha>,
}

impl Reacoes {
    pub fn ler(texto: &str) -> Result<Self, String> {
        let tabela: Self = ron::from_str(texto).map_err(|e| format!("reacoes.ron: {e}"))?;
        match TODOS.iter().find(|t| !tabela.reacoes.contains_key(t)) {
            Some(falta) => Err(format!("reacoes.ron: falta a linha de {falta:?}")),
            None => Ok(tabela),
        }
    }

    pub fn de(&self, tipo: Tipo, ocasiao: Ocasiao) -> Reacao {
        let linha = self.reacoes[&tipo];
        match ocasiao {
            Ocasiao::Furto => linha.furto,
            Ocasiao::Violencia => linha.violencia,
            Ocasiao::Tranco => linha.tranco,
            Ocasiao::Gritaria => linha.gritaria,
        }
    }
}

const TODOS: [Tipo; 8] = [Tipo::Operario, Tipo::Mercador, Tipo::Estudante, Tipo::Guarda, Tipo::Mulher, Tipo::Senhora, Tipo::Velho, Tipo::Menino];

pub fn carregar(mut commands: Commands) -> Result {
    let caminho = bevy::asset::io::file::FileAssetReader::get_base_path().join("assets/reacoes.ron");
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?;
    commands.insert_resource(Reacoes::ler(&texto)?);
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn de_costas_nao_ve_longe_nao_ve_e_de_noite_ve_menos() {
        let (eu, frente) = (Vec2::ZERO, Vec2::NEG_Y);
        assert_eq!(visao(eu, frente, Vec2::new(0.0, -4.0), 0.0, 0.0), 1.0);
        assert_eq!(visao(eu, frente, Vec2::new(0.0, 4.0), 0.0, 0.0), 0.0, "viu de costas");
        assert!((visao(eu, frente, Vec2::new(4.0 * 60f32.to_radians().sin(), -4.0 * 60f32.to_radians().cos()), 0.0, 0.0) - 0.5).abs() < 1e-3);
        assert_eq!(visao(eu, frente, Vec2::new(0.0, -31.0), 0.0, 0.0), 0.0);
        // De noite, fora da luz, quem está a 15 m some; de dia ainda se vê.
        assert_eq!(visao(eu, frente, Vec2::new(0.0, -15.0), 1.0, 0.0), 0.0);
        assert!(visao(eu, frente, Vec2::new(0.0, -15.0), 0.0, 0.0) > 0.5);
        // A chuva corta pela metade.
        assert!((visao(eu, frente, Vec2::new(0.0, -4.0), 0.0, 1.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn de_costas_ouve_e_a_parede_abafa() {
        // Sem ângulo: a conta nem pergunta para onde se olha.
        assert!(audicao(5.0, 0.5, false) > 0.6);
        assert!((audicao(5.0, 0.5, true) / audicao(5.0, 0.5, false) - 0.4).abs() < 1e-5);
        assert_eq!(audicao(40.0, 1.0, false), 0.0);
        assert!(audicao(10.0, 1.0, false) > audicao(10.0, 0.3, false));
    }

    #[test]
    fn a_suspeita_enche_com_o_que_ve_e_esvazia_sozinha() {
        let machado = Conduta { machado: true, ..Default::default() };
        // De perto e de frente, o machado leva menos de um segundo até a certeza.
        let mut s = 0.0;
        let mut passou = [0.0f32; 3];
        for k in 1..=40 {
            s = suspeitar(s, 1.0, &machado, 0.05);
            for (i, limite) in [Fase::Notou, Fase::Desconfia, Fase::Certeza].into_iter().enumerate() {
                if passou[i] == 0.0 && fase(s) >= limite {
                    passou[i] = k as f32 * 0.05;
                }
            }
        }
        assert!(passou[0] < passou[1] && passou[1] < passou[2] && passou[2] < 1.0, "fases em {passou:?}");
        // Sem nada para ver, esvazia a 0,15 por segundo.
        let depois = suspeitar(1.0, 0.0, &Conduta::default(), 2.0);
        assert!((depois - 0.7).abs() < 1e-5);
        // Correr estranha, mas nunca dá certeza; e com o canto do olho nem isso.
        let correndo = Conduta { correndo: true, ..Default::default() };
        let mut s = 0.0;
        for _ in 0..2000 {
            s = suspeitar(s, 1.0, &correndo, 0.05);
        }
        assert!(fase(s) == Fase::Desconfia, "correr levou a {s}");
        assert_eq!(suspeitar(0.0, 0.4, &correndo, 5.0), 0.0);
    }

    #[test]
    fn quarenta_no_mesmo_susto_reagem_espalhados() {
        let atrasos: Vec<f32> = (0..40).map(|k| atraso(Ocasiao::Gritaria, if k % 7 == 0 { Tipo::Velho } else { Tipo::Mulher }, (k as f32 * 0.618).fract())).collect();
        let (cedo, tarde) = atrasos.iter().fold((f32::MAX, f32::MIN), |(a, b), &t| (a.min(t), b.max(t)));
        assert!(tarde - cedo >= 0.2, "todos reagiram em {} s", tarde - cedo);
        assert!(cedo >= 0.15 && tarde <= 0.35 * 1.5 + 1e-5);
        // O que não faz sentido demora mais que um susto.
        assert!(atraso(Ocasiao::Violencia, Tipo::Operario, 0.0) > atraso(Ocasiao::Gritaria, Tipo::Operario, 1.0));
    }

    #[test]
    fn a_onda_morre_sozinha() {
        // Quinhentas pessoas juntas: cada uma reage no máximo uma vez, e cada reação só passa
        // adiante até o terceiro salto.
        let mut ondas = vec![(1.0f32, 0u8)];
        let mut reagiram = 0usize;
        let mut saltos = 0;
        while let Some((forca, n)) = ondas.pop() {
            saltos = saltos.max(n);
            if let Some(proxima) = eco(forca, n) {
                // Cada reação alcança muita gente, mas quem já reagiu não reage de novo.
                let novos = (500 - reagiram).min(40);
                reagiram += novos;
                ondas.extend(std::iter::repeat_n(proxima, novos));
            }
        }
        assert!(saltos <= 3 && reagiram <= 500);
        assert_eq!(eco(0.25, 0), None, "eco fraco demais ainda anda");
        assert_eq!(eco(1.0, 3), None);
    }

    #[test]
    fn a_tabela_do_jogo_e_valida_e_o_furto_em_beco_vazio_nao_pesa() {
        let tabela = Reacoes::ler(include_str!("../../assets/reacoes.ron")).unwrap();
        assert_eq!(tabela.de(Tipo::Guarda, Ocasiao::Furto), Reacao::Persegue);
        assert_eq!(tabela.de(Tipo::Mercador, Ocasiao::Furto), Reacao::Grita);
        // Ninguém foge de um tranco, e todo mundo tem o que fazer diante de violência.
        for tipo in TODOS {
            assert!(!matches!(tabela.de(tipo, Ocasiao::Tranco).pes(), Pes::Foge(_)));
            assert_ne!(tabela.de(tipo, Ocasiao::Violencia), Reacao::Ignora, "{tipo:?} ignora violência");
        }
        assert!(Reacoes::ler("(reacoes: {})").is_err());
        // Sem testemunha nada chega à polícia; na praça, chega.
        assert_eq!(testemunhas_pesam(0), 0.0);
        assert!(testemunhas_pesam(2) >= 1.0 && testemunhas_pesam(40) == 1.5);
    }
}
