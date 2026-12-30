//! Para onde se olha. O olho salta de um ponto a outro e para; a cabeça vem depois, se o ponto
//! estiver longe do centro, e enquanto ela gira o olho compensa para não largar o que fitava.
//! Tudo aqui é conta pura, em ângulos no referencial do corpo: guinada positiva para a esquerda
//! da pessoa, arfagem positiva para cima.

use bevy::prelude::*;

use crate::mundo::mapa::Sorte;

/// Até onde o globo gira na órbita, em radianos. Não passa do giro dos alvos `olho_*` dos modelos.
pub const OLHO_LADO: f32 = 0.52;
pub const OLHO_ALTO: f32 = 0.38;
/// Até onde vai o pescoço.
const CABECA_LADO: f32 = 1.15;
const CABECA_ALTO: f32 = 0.40;
/// Sem estar em conversa, quem cruza o olhar com o jogador o sustenta por menos que isto.
const FITA: (f32, f32) = (0.3, 0.8);

/// O que chama a atenção agora, medido do olho de quem olha.
#[derive(Clone, Copy, Default)]
pub struct Cena {
    /// Direção e distância do rosto do jogador.
    pub jogador: Vec2,
    pub distancia: f32,
    /// Está em conversa com o jogador: respondendo, advertindo ou em cena da história.
    pub comigo: bool,
    pub falando: bool,
    /// Alguém fala por perto, ou houve um barulho: para onde virar.
    pub chamado: Option<Vec2>,
    pub andando: bool,
    /// Prende os olhos no jogador sem estar em conversa com ele.
    pub fita: Fita,
}

/// O quanto alguém prende os olhos no jogador. Quem desconfia de verdade e quem só existe na
/// cabeça dele passam por aqui do mesmo jeito: pela animação não se distingue um do outro.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Fita {
    #[default]
    Nada,
    /// Só os olhos acompanham; a cabeça fica onde estava.
    Olhos,
    /// Encara, de cabeça virada. Se ele já passou, olha por cima do ombro.
    Encara,
}

/// O jeito de olhar de cada um.
#[derive(Clone, Copy)]
pub struct Modos {
    /// Parte do tempo em que encara quem fala com ele, de 0 a 1.
    pub encara: f32,
    /// Quando desvia, a chance de baixar os olhos em vez de olhar para o lado.
    pub baixa: f32,
}

impl Default for Modos {
    fn default() -> Self {
        Self { encara: 0.7, baixa: 0.3 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Alvo {
    /// Uma direção qualquer da rua, do chão ou do céu.
    Solto(Vec2),
    /// O rosto do jogador, com o desvio de quem fita um olho, o outro ou a boca.
    Jogador(Vec2),
    /// Quem está falando, ou o lugar do barulho.
    Chamado,
}

pub struct Olhar {
    alvo: Alvo,
    /// De onde o salto partiu, quando começou e quanto dura.
    de: Vec2,
    salto: (f32, f32),
    /// Fim da fixação.
    ate: f32,
    /// Até quando não volta a fitar o jogador, depois de ter desviado.
    esquiva: f32,
    chamavam: bool,
    fitava: Fita,
    olha: Vec2,
    cabeca: Vec2,
    giro: Vec2,
    sorte: Sorte,
}

impl Olhar {
    pub fn novo(semente: u64) -> Self {
        Self {
            alvo: Alvo::Solto(Vec2::ZERO),
            de: Vec2::ZERO,
            salto: (0.0, 0.0),
            ate: 0.0,
            esquiva: 0.0,
            chamavam: false,
            fitava: Fita::Nada,
            olha: Vec2::ZERO,
            cabeca: Vec2::ZERO,
            giro: Vec2::ZERO,
            sorte: Sorte::nova(semente ^ 0x5bd1_e995),
        }
    }

    /// Onde a cabeça está: guinada e arfagem.
    pub fn cabeca(&self) -> Vec2 {
        self.cabeca
    }

    /// Quanto o globo gira dentro da órbita.
    pub fn olho(&self) -> Vec2 {
        (self.olha - self.cabeca).clamp(-Vec2::new(OLHO_LADO, OLHO_ALTO), Vec2::new(OLHO_LADO, OLHO_ALTO))
    }

    /// Avança `dt` segundos. Devolve `true` no quadro em que começa um salto grande, que vem com piscada.
    pub fn mover(&mut self, cena: &Cena, modos: Modos, agora: f32, dt: f32) -> bool {
        let chamado_novo = cena.chamado.is_some() && !self.chamavam;
        self.chamavam = cena.chamado.is_some();
        let perdeu = self.alvo == Alvo::Chamado && cena.chamado.is_none();
        // Começar a fitar e deixar de fitar são saltos: ninguém termina a fixação antiga antes.
        let mudou = cena.fita != self.fitava;
        if mudou && cena.fita == Fita::Nada {
            // Quem desviou não volta a olhar logo em seguida.
            self.esquiva = agora + self.sorte.entre(3.0, 6.0);
        }
        self.fitava = cena.fita;
        let mut piscou = false;
        if agora >= self.ate || chamado_novo || perdeu || mudou {
            let (alvo, dura) = self.escolher(cena, modos, agora);
            self.de = self.olha;
            self.alvo = alvo;
            let graus = (self.direcao(cena) - self.de).length().to_degrees();
            self.salto = (agora, 0.021 + 0.0022 * graus);
            self.ate = agora + self.salto.1 + dura;
            piscou = graus > 25.0;
        }
        // No salto o olho corre; depois acompanha o alvo, que pode estar andando.
        let feito = ((agora - self.salto.0) / self.salto.1.max(1e-3)).clamp(0.0, 1.0);
        self.olha = self.de.lerp(self.direcao(cena), feito * feito * (3.0 - 2.0 * feito));

        let quer = self.pescoco(cena);
        // Mola sem balanço, resolvida exata para não estourar em quadro longo.
        const RIGOR: f32 = 9.0;
        let (falta, amortece) = (self.cabeca - quer, (-RIGOR * dt).exp());
        let puxa = (self.giro + falta * RIGOR) * dt;
        self.cabeca = quer + (falta + puxa) * amortece;
        self.giro = (self.giro - puxa * RIGOR) * amortece;
        piscou
    }

    /// Para onde a cabeça quer ir. Ela só cobre o que o olho não alcança com conforto; para
    /// fitar alguém, vira-se de frente; e quem apenas notou segue só com os olhos.
    fn pescoco(&self, cena: &Cena) -> Vec2 {
        let no_jogador = matches!(self.alvo, Alvo::Jogador(_));
        let conforto = if no_jogador && !cena.comigo && cena.fita == Fita::Olhos {
            0.46
        } else if matches!(self.alvo, Alvo::Solto(_)) || !(cena.comigo || cena.fita == Fita::Encara) && self.alvo != Alvo::Chamado {
            0.24
        } else {
            0.06
        };
        let sobra = self.olha - self.olha.clamp(Vec2::splat(-conforto), Vec2::splat(conforto));
        Vec2::new(sobra.x.clamp(-CABECA_LADO, CABECA_LADO), sobra.y.clamp(-CABECA_ALTO, CABECA_ALTO))
    }

    /// Depois de um tempo sem ninguém ver, não há de onde vir: olhos e cabeça já estão onde
    /// estariam. Sem isto, quem volta ao quadro chega virando a cabeça de um ponto antigo.
    pub fn assentar(&mut self, cena: &Cena) {
        self.olha = self.direcao(cena);
        (self.de, self.salto.1) = (self.olha, 1e-3);
        (self.cabeca, self.giro) = (self.pescoco(cena), Vec2::ZERO);
    }

    fn direcao(&self, cena: &Cena) -> Vec2 {
        let bruta = match self.alvo {
            Alvo::Solto(para) => para,
            Alvo::Jogador(desvio) => cena.jogador + desvio,
            Alvo::Chamado => cena.chamado.unwrap_or(self.olha),
        };
        let teto = Vec2::new(CABECA_LADO + OLHO_LADO, CABECA_ALTO + OLHO_ALTO);
        bruta.clamp(-teto, teto)
    }

    /// Alvo novo e por quanto tempo ficar nele.
    fn escolher(&mut self, cena: &Cena, modos: Modos, agora: f32) -> (Alvo, f32) {
        let s = &mut self.sorte;
        let a_vista = cena.jogador.x.abs() < CABECA_LADO + 0.3;
        if cena.comigo && a_vista {
            // Quem fala desvia mais do que quem ouve.
            let encara = modos.encara * if cena.falando { 0.62 } else { 1.0 };
            if s.entre(0.0, 1.0) < encara {
                return (feicao(s, cena), s.entre(0.5, 1.3));
            }
            let lado = if s.ate(2) == 0 { 1.0 } else { -1.0 };
            let para = if s.entre(0.0, 1.0) < modos.baixa {
                Vec2::new(cena.jogador.x + lado * s.entre(0.05, 0.25), -s.entre(0.22, 0.42))
            } else {
                cena.jogador + Vec2::new(lado * s.entre(0.2, 0.45), s.entre(-0.12, 0.14))
            };
            return (Alvo::Solto(para), s.entre(0.4, 1.1));
        }
        if cena.fita != Fita::Nada {
            if a_vista {
                return (feicao(s, cena), s.entre(0.5, 1.1));
            }
            if cena.fita == Fita::Encara {
                // Ele já passou: olha por cima do ombro, até onde o pescoço dá.
                let lado = if cena.jogador.x >= 0.0 { 1.0 } else { -1.0 };
                return (Alvo::Solto(Vec2::new(lado * (CABECA_LADO + OLHO_LADO - 0.08), -0.06)), s.entre(0.6, 1.2));
            }
        }
        if cena.chamado.is_some_and(|c| c.x.abs() < CABECA_LADO + OLHO_LADO) && s.entre(0.0, 1.0) < 0.78 {
            return (Alvo::Chamado, s.entre(0.6, 1.6));
        }
        // Um estranho que passa merece um relance, e logo se disfarça.
        if cena.distancia < 7.0 && a_vista && agora >= self.esquiva && s.entre(0.0, 1.0) < 0.6 {
            self.esquiva = agora + s.entre(2.5, 6.0);
            return (feicao(s, cena), s.entre(FITA.0, FITA.1));
        }
        if cena.andando {
            // Quem anda olha sobretudo para onde vai, e às vezes para onde pisa.
            let para = match s.ate(10) {
                0 | 1 => Vec2::new(s.entre(-0.15, 0.15), -s.entre(0.3, 0.55)),
                2..=4 => Vec2::new(s.entre(-0.9, 0.9), s.entre(-0.05, 0.12)),
                _ => Vec2::new(s.entre(-0.22, 0.22), s.entre(-0.12, 0.03)),
            };
            return (Alvo::Solto(para), s.entre(0.4, 1.8));
        }
        (Alvo::Solto(Vec2::new(s.entre(-0.8, 0.8), s.entre(-0.3, 0.12))), s.entre(0.5, 2.4))
    }
}

/// Um olho, o outro ou a boca: o olhar passeia no rosto de quem se fita.
fn feicao(s: &mut Sorte, cena: &Cena) -> Alvo {
    let perto = 1.0 / cena.distancia.max(0.6);
    Alvo::Jogador(match s.ate(5) {
        0 | 1 => Vec2::new(0.032 * perto, 0.0),
        2 | 3 => Vec2::new(-0.032 * perto, 0.0),
        _ => Vec2::new(0.0, -0.075 * perto),
    })
}

/// Direção de um ponto dado no referencial do corpo, que anda para -Z.
pub fn rumo_de(local: Vec3) -> Vec2 {
    Vec2::new(f32::atan2(-local.x, -local.z), f32::atan2(local.y, local.xz().length()))
}

#[cfg(test)]
mod testes {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn conversa(jogador: Vec2) -> Cena {
        Cena { jogador, distancia: 1.6, comigo: true, ..default() }
    }

    #[test]
    fn o_olho_nao_larga_o_alvo_enquanto_a_cabeca_gira() {
        let mut o = Olhar::novo(1);
        o.alvo = Alvo::Jogador(Vec2::ZERO);
        o.salto = (0.0, 0.05);
        o.ate = 100.0;
        let cena = conversa(Vec2::new(0.6, 0.1));
        let mut girou = 0.0_f32;
        for quadro in 0..120 {
            let agora = quadro as f32 * DT;
            let antes = o.cabeca;
            o.mover(&cena, Modos::default(), agora, DT);
            girou = girou.max((o.cabeca - antes).length());
            // Passado o salto e o tempo de a cabeça chegar ao alcance do olho, o olhar fica cravado.
            if agora > 0.15 {
                assert!((o.cabeca + o.olho() - cena.jogador).length() < 0.017, "em {agora}: {:?}", o.cabeca + o.olho());
            }
        }
        assert!(girou > 0.01, "a cabeça nem se mexeu");
    }

    #[test]
    fn o_olho_chega_antes_da_cabeca() {
        let mut o = Olhar::novo(2);
        o.alvo = Alvo::Jogador(Vec2::ZERO);
        o.salto = (0.0, 0.06);
        o.ate = 9.0;
        let cena = conversa(Vec2::new(0.45, 0.0));
        for quadro in 0..6 {
            o.mover(&cena, Modos::default(), quadro as f32 * DT, DT);
        }
        assert!(o.olha.x > 0.44 && o.cabeca.x < 0.25, "{} {}", o.olha.x, o.cabeca.x);
    }

    #[test]
    fn nenhum_angulo_passa_do_limite() {
        for semente in 0..12 {
            let mut o = Olhar::novo(semente);
            for quadro in 0..6000 {
                let agora = quadro as f32 * DT;
                let volta = Vec2::new((agora * 0.9).sin() * 3.1, (agora * 0.4).sin() * 1.4);
                let chamado = (quadro / 200 % 3 == 0).then_some(-volta);
                let cena = Cena { jogador: volta, distancia: 2.0, comigo: quadro % 900 < 400, chamado, ..default() };
                o.mover(&cena, Modos::default(), agora, if quadro % 97 == 0 { 0.3 } else { DT });
                assert!(o.olho().x.abs() <= OLHO_LADO && o.olho().y.abs() <= OLHO_ALTO);
                assert!(o.cabeca.x.abs() < CABECA_LADO + 0.1 && o.cabeca.y.abs() < CABECA_ALTO + 0.1, "{:?}", o.cabeca);
            }
        }
    }

    /// Parte do tempo com os olhos no rosto do jogador.
    fn encarando(cena: Cena) -> f32 {
        let (mut fita, mut total) = (0, 0);
        for semente in 0..20 {
            let mut o = Olhar::novo(semente * 7 + 1);
            for quadro in 0..3600 {
                o.mover(&cena, Modos::default(), quadro as f32 * DT, DT);
                fita += matches!(o.alvo, Alvo::Jogador(_)) as u32;
                total += 1;
            }
        }
        fita as f32 / total as f32
    }

    #[test]
    fn quem_ouve_encara_mais_do_que_quem_fala_e_estranho_so_de_relance() {
        let ouvindo = encarando(conversa(Vec2::ZERO));
        let falando = encarando(Cena { falando: true, ..conversa(Vec2::ZERO) });
        let estranho = encarando(Cena { jogador: Vec2::ZERO, distancia: 4.0, ..default() });
        assert!((0.6..0.82).contains(&ouvindo), "ouvindo {ouvindo}");
        assert!((0.35..0.6).contains(&falando), "falando {falando}");
        assert!((0.02..0.25).contains(&estranho), "estranho {estranho}");
    }

    #[test]
    fn quem_fita_sustenta_o_olhar_e_quem_ja_passou_olha_por_cima_do_ombro() {
        // Um estranho a quatro metros: de relance. Com `fita`, quase o tempo todo.
        let fitando = encarando(Cena { jogador: Vec2::ZERO, distancia: 4.0, fita: Fita::Encara, ..default() });
        assert!(fitando > 0.9, "fitando {fitando}");
        // Só com os olhos: a cabeça não vira para quem está a 25 graus.
        let mut o = Olhar::novo(4);
        let de_lado = Cena { jogador: Vec2::new(0.44, 0.0), distancia: 4.0, fita: Fita::Olhos, ..default() };
        for quadro in 0..90 {
            o.mover(&de_lado, Modos::default(), quadro as f32 * DT, DT);
        }
        assert!(o.cabeca.x.abs() < 0.03 && (o.olho().x - 0.44).abs() < 0.06, "cabeça {} olho {}", o.cabeca.x, o.olho().x);
        // O jogador às costas, à esquerda: a cabeça vai ao limite desse lado.
        let mut o = Olhar::novo(5);
        let as_costas = Cena { jogador: Vec2::new(2.6, 0.0), distancia: 5.0, andando: true, fita: Fita::Encara, ..default() };
        o.mover(&as_costas, Modos::default(), 0.0, DT);
        o.assentar(&as_costas);
        assert!(o.cabeca.x > CABECA_LADO - 0.01, "cabeça em {}", o.cabeca.x);
        // Deixou de fitar: a cabeça volta em menos de meio segundo, e não torna a olhar logo.
        let solto = Cena { fita: Fita::Nada, ..as_costas };
        for quadro in 1..=30 {
            o.mover(&solto, Modos::default(), quadro as f32 * DT, DT);
        }
        assert!(o.cabeca.x < 0.6, "ainda virada: {}", o.cabeca.x);
        assert!(o.esquiva > 3.0);
    }

    #[test]
    fn a_direcao_segue_o_referencial_do_corpo() {
        let esquerda = rumo_de(Vec3::new(-1.0, 0.0, -1.0));
        assert!((esquerda.x - std::f32::consts::FRAC_PI_4).abs() < 1e-4);
        assert!(rumo_de(Vec3::new(0.0, 1.0, -1.0)).y > 0.7);
    }
}
