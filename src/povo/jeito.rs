//! O jeito de corpo. De longe se reconhece alguém pelo andar, antes do rosto: como não há
//! animação gravada, a personalidade é um punhado de números que mexem na mesma pose
//! calculada. O jeito neutro deixa o passo como ele é.

use crate::povo::gente::Tipo;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jeito {
    /// Tronco para a frente, em radianos. Negativo: barriga à frente, tronco para trás.
    pub curva: f32,
    /// Ombros erguidos de tensão (positivo) ou caídos (negativo): os braços colam ou soltam.
    pub ombros: f32,
    /// Quanto os pés abrem além do normal, em radianos.
    pub abre_pes: f32,
    /// Multiplicador do comprimento da passada: o mesmo chão em mais ou menos passos.
    pub passada: f32,
    /// Bacia para os lados.
    pub gingado: f32,
    /// Amplitude dos braços.
    pub balanco: f32,
    /// Manca: -1 da perna esquerda, 1 da direita. Fica menos tempo nela e o tronco cai para cima dela.
    pub manca: f32,
    /// O pé mal sai do chão, de 0 a 1.
    pub arrasta: f32,
    /// Desequilíbrio lento, de 0 a 1 e além.
    pub oscila: f32,
    /// Queixo alto (positivo) ou baixo, em radianos.
    pub queixo: f32,
    /// Frequência dos pequenos gestos.
    pub inquieto: f32,
}

impl Default for Jeito {
    fn default() -> Self {
        Self::NEUTRO
    }
}

/// O que o momento soma ao jeito de cada um, de 0 a 1 cada coisa.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Momento {
    pub bebida: f32,
    pub frio: f32,
    pub calor: f32,
    pub medo: f32,
    pub carga: f32,
}

impl Jeito {
    pub const NEUTRO: Jeito = Jeito { curva: 0.0, ombros: 0.0, abre_pes: 0.0, passada: 1.0, gingado: 1.0, balanco: 1.0, manca: 0.0, arrasta: 0.0, oscila: 0.0, queixo: 0.0, inquieto: 1.0 };

    /// O jeito de cada gente da rua. Metade do que pareceria certo: tudo calculado tende à caricatura.
    pub fn do_tipo(tipo: Tipo) -> Jeito {
        let n = Self::NEUTRO;
        match tipo {
            // Ombros largos, balanço amplo, pés abertos, passada pesada.
            Tipo::Operario => Jeito { abre_pes: 0.06, balanco: 1.2, gingado: 1.15, arrasta: 0.1, ombros: -0.2, ..n },
            // Barriga à frente, tronco para trás, braços que mal se mexem.
            Tipo::Mercador => Jeito { curva: -0.05, balanco: 0.6, gingado: 1.25, abre_pes: 0.08, queixo: 0.03, ..n },
            // Curvado, passada longa, mãos que não balançam.
            Tipo::Estudante => Jeito { curva: 0.08, passada: 1.08, balanco: 0.55, queixo: -0.08, ombros: 0.2, inquieto: 1.3, ..n },
            // Queixo alto, balanço curto, ritmo de marcha.
            Tipo::Guarda => Jeito { curva: -0.02, queixo: 0.08, balanco: 0.7, gingado: 0.7, abre_pes: 0.02, inquieto: 0.5, ..n },
            // Passada curta, bacia firme.
            Tipo::Senhora => Jeito { passada: 0.88, gingado: 0.6, balanco: 0.5, queixo: 0.04, inquieto: 0.7, ..n },
            Tipo::Mulher => Jeito { passada: 0.95, gingado: 1.1, balanco: 0.8, ..n },
            // Curvo, arrasta, manca, olha o chão.
            Tipo::Velho => Jeito { curva: 0.22, arrasta: 0.6, manca: 0.5, passada: 0.8, balanco: 0.5, queixo: -0.10, oscila: 0.15, inquieto: 0.6, ..n },
            // Balanço solto, não sossega.
            Tipo::Menino => Jeito { balanco: 1.3, passada: 1.05, gingado: 1.2, inquieto: 2.0, ..n },
        }
    }

    /// O jeito de quem tem nome no romance, quando ele é só dele.
    pub fn do_elenco(id: &str) -> Option<Jeito> {
        let n = Self::NEUTRO;
        Some(match id {
            // Ombros para dentro, queixo baixo, braços junto ao corpo.
            "sonia" => Jeito { ombros: 0.5, queixo: -0.12, balanco: 0.4, passada: 0.92, curva: 0.04, inquieto: 0.6, ..n },
            // Oscila muito: endireita-se e despenca.
            "marmieladov" => Jeito { oscila: 0.9, curva: 0.12, arrasta: 0.4, queixo: -0.05, gingado: 1.4, ..n },
            // Ereta demais, brusca.
            "katerina" => Jeito { curva: -0.04, queixo: 0.10, ombros: 0.4, balanco: 0.7, inquieto: 1.8, ..n },
            // Passinhos, mãos que não sossegam.
            "porfiri" => Jeito { passada: 0.8, gingado: 1.3, balanco: 0.8, inquieto: 2.4, curva: 0.03, ..n },
            // Lento, econômico, nenhum gesto sobrando.
            "svidrigailov" => Jeito { balanco: 0.5, gingado: 0.8, queixo: 0.04, inquieto: 0.3, ..n },
            // Empertigado.
            "lujin" => Jeito { curva: -0.05, queixo: 0.12, balanco: 0.5, gingado: 0.6, inquieto: 1.2, ..n },
            // Solto, desajeitado.
            "mikolka" => Jeito { balanco: 1.3, gingado: 1.3, abre_pes: 0.08, oscila: 0.2, ..n },
            "aliona" => Jeito { curva: 0.14, passada: 0.85, balanco: 0.4, queixo: -0.06, ombros: 0.4, ..n },
            "raskolnikov" => Jeito { curva: 0.07, queixo: -0.08, balanco: 0.6, ombros: 0.3, inquieto: 1.4, ..n },
            _ => return None,
        })
    }

    /// Cada pessoa de rua é uma variação de um quinto em volta do seu tipo, sempre a mesma.
    /// Quem manca, manca de um lado só, sorteado aqui.
    pub fn variado(self, semente: f32) -> Jeito {
        let v = |k: f32| 1.0 + 0.2 * (semente * k).sin();
        let fora = |x: f32, k: f32| 1.0 + (x - 1.0) * v(k);
        Jeito {
            curva: self.curva * v(1.3),
            ombros: self.ombros * v(2.1),
            abre_pes: self.abre_pes * v(2.9),
            passada: fora(self.passada, 3.7) * (1.0 + 0.04 * (semente * 4.3).sin()),
            gingado: fora(self.gingado, 5.1) * (1.0 + 0.10 * (semente * 5.9).sin()),
            balanco: fora(self.balanco, 6.7) * (1.0 + 0.12 * (semente * 7.3).sin()),
            manca: self.manca * v(8.1) * if (semente * 9.7).sin() > 0.0 { 1.0 } else { -1.0 },
            arrasta: self.arrasta * v(10.3),
            oscila: self.oscila * v(11.9),
            queixo: self.queixo * v(13.1) + 0.02 * (semente * 14.7).sin(),
            inquieto: self.inquieto * v(15.3),
        }
    }

    /// O estado do momento soma: o frio encolhe os ombros, o calor curva e arrasta, o medo
    /// encurta a passada, a bebida tira o prumo, a carga trava os braços.
    pub fn com(self, m: &Momento) -> Jeito {
        Jeito {
            curva: self.curva + 0.06 * m.bebida + 0.05 * m.frio + 0.04 * m.calor + 0.10 * m.carga,
            ombros: (self.ombros + 0.6 * m.frio - 0.3 * m.calor + 0.5 * m.medo).clamp(-1.0, 1.0),
            abre_pes: self.abre_pes + 0.05 * m.bebida,
            passada: self.passada * (1.0 - 0.10 * m.bebida - 0.12 * m.frio - 0.15 * m.medo - 0.08 * m.carga),
            gingado: self.gingado * (1.0 + 0.5 * m.bebida + 0.2 * m.carga),
            balanco: self.balanco * (1.0 + 0.2 * m.bebida - 0.5 * m.frio - 0.15 * m.calor - 0.6 * m.carga).max(0.1),
            manca: self.manca,
            arrasta: (self.arrasta + 0.2 * m.calor + 0.25 * m.bebida).min(1.0),
            oscila: self.oscila + 0.8 * m.bebida,
            queixo: self.queixo - 0.05 * m.medo - 0.04 * m.frio,
            inquieto: self.inquieto * (1.0 + m.medo),
        }
    }

    /// O ponto do ciclo como quem manca o vive: passa depressa pelo apoio da perna que dói e se
    /// demora na outra. `ciclo` conta passadas, com o calcanhar esquerdo no chão no zero.
    pub fn manco(&self, ciclo: f32) -> f32 {
        if self.manca == 0.0 {
            return ciclo;
        }
        // O apoio sozinho da perna esquerda tem o meio em 0,31 do ciclo; o da direita, em 0,81.
        let meio = if self.manca < 0.0 { 0.31 } else { 0.81 };
        ciclo + 0.035 * self.manca.abs().min(1.0) * (std::f32::consts::TAU * (ciclo - meio)).sin()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const TODOS: [Tipo; 8] = [Tipo::Operario, Tipo::Mercador, Tipo::Estudante, Tipo::Guarda, Tipo::Mulher, Tipo::Senhora, Tipo::Velho, Tipo::Menino];

    #[test]
    fn o_neutro_nao_muda_nada_e_o_momento_vazio_tambem_nao() {
        assert_eq!(Jeito::default(), Jeito::NEUTRO);
        assert_eq!(Jeito::NEUTRO.com(&Momento::default()), Jeito::NEUTRO);
        assert_eq!(Jeito::NEUTRO.manco(0.37), 0.37);
        for tipo in TODOS {
            assert_eq!(Jeito::do_tipo(tipo).com(&Momento::default()), Jeito::do_tipo(tipo));
        }
    }

    #[test]
    fn a_variacao_fica_em_volta_do_tipo_e_e_sempre_a_mesma() {
        for tipo in TODOS {
            let base = Jeito::do_tipo(tipo);
            for k in 0..50 {
                let semente = k as f32 * 0.37;
                let j = base.variado(semente);
                assert_eq!(j, base.variado(semente));
                assert!((j.passada / base.passada - 1.0).abs() < 0.12, "{tipo:?}: passada {} de {}", j.passada, base.passada);
                assert!((j.curva - base.curva).abs() <= 0.2 * base.curva.abs() + 1e-6);
                assert!(j.balanco > 0.2 && j.gingado > 0.3 && j.arrasta <= 1.0);
            }
        }
        // Os velhos mancam, uns de um lado e outros do outro.
        let lados: Vec<f32> = (0..40).map(|k| Jeito::do_tipo(Tipo::Velho).variado(k as f32 * 0.61).manca).collect();
        assert!(lados.iter().any(|&m| m > 0.3) && lados.iter().any(|&m| m < -0.3));
    }

    #[test]
    fn o_momento_empurra_cada_coisa_para_o_seu_lado() {
        let base = Jeito::do_tipo(Tipo::Operario);
        let frio = base.com(&Momento { frio: 1.0, ..Default::default() });
        assert!(frio.ombros > base.ombros && frio.balanco < base.balanco && frio.passada < base.passada);
        let bebado = base.com(&Momento { bebida: 1.0, ..Default::default() });
        assert!(bebado.oscila > 0.7 && bebado.gingado > base.gingado);
        let medo = base.com(&Momento { medo: 1.0, ..Default::default() });
        assert!(medo.passada < base.passada && medo.ombros > base.ombros);
    }

    #[test]
    fn quem_manca_passa_depressa_pela_perna_que_doi() {
        let direita = Jeito { manca: 1.0, ..Jeito::NEUTRO };
        // O ciclo continua crescendo sempre, e um ciclo inteiro continua valendo um.
        let mut antes = direita.manco(0.0);
        for k in 1..=200 {
            let agora = direita.manco(k as f32 / 200.0);
            assert!(agora > antes, "o ciclo voltou atrás em {k}");
            antes = agora;
        }
        assert!((direita.manco(1.0) - direita.manco(0.0) - 1.0).abs() < 1e-5);
        // Em volta do apoio da direita (0,81) o ciclo corre; em volta do da esquerda (0,31), demora.
        let passo = |c: f32| direita.manco(c + 0.05) - direita.manco(c - 0.05);
        assert!(passo(0.81) > 1.15 * passo(0.31), "direita {} e esquerda {}", passo(0.81), passo(0.31));
    }
}
