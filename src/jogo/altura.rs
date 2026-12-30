//! O corpo do jogador na vertical: pular, agachar, passar por cima de uma banca, cair.
//!
//! Contas puras, sem mundo: `jogador.rs` pergunta à colisão o que há à frente e debaixo dos
//! pés, e aqui se decide o que o corpo faz com isso. O pulo é o de um homem fraco, de casaco.

use bevy::prelude::*;

use crate::mundo::mapa::{Colisao, DEGRAU};

/// Trinta e dois centímetros de altura, meio segundo no ar.
pub const ALTURA_DO_PULO: f32 = 0.32;
pub const NO_AR: f32 = 0.5;
/// A queda que dá esses dois números, e o impulso que sobe até lá.
pub const GRAVIDADE: f32 = 8.0 * ALTURA_DO_PULO / (NO_AR * NO_AR);
pub const IMPULSO: f32 = GRAVIDADE * NO_AR * 0.5;
/// O joelho dobra antes de o corpo subir: o botão responde no mesmo quadro, o corpo carrega.
pub const PREPARO: f32 = 0.08;
/// Vale pular um instante depois de sair da beirada, e o aperto adiantado conta.
pub const PERDAO: f32 = 0.10;
pub const ANTECIPA: f32 = 0.12;
/// No ar quase não se manda no rumo.
pub const MANDO_NO_AR: f32 = 0.15;
/// O que cada pulo tira do fôlego: três seguidos, e ele para de mãos nos joelhos.
pub const CUSTO_DO_PULO: f32 = 0.36;

/// Agachado: os olhos descem de 1,68 para 1,05 m em um quarto de segundo, e anda-se devagar.
pub const DESCE_AGACHADO: f32 = 0.63;
pub const TEMPO_DE_AGACHAR: f32 = 0.25;
pub const PASSO_AGACHADO: f32 = 1.2;
/// O passo de quem vai agachado faz um terço do barulho.
pub const RUIDO_AGACHADO: f32 = 1.0 / 3.0;

/// O que acontece com os pés num quadro.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pes {
    NoChao,
    /// Saiu do chão neste quadro, por querer.
    Saltou,
    NoAr,
    /// Tocou o chão neste quadro, vindo de tantos metros acima.
    Pousou(f32),
}

/// A vertical do corpo: a altura dos pés acima da rua e o que os leva para cima ou para baixo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vertical {
    /// Altura dos pés acima da rua, em metros.
    pub alto: f32,
    vel: f32,
    pub no_ar: bool,
    /// Há quanto tempo saiu do chão sem pular (para o perdão da beirada).
    solto: f32,
    /// Há quanto tempo pediu o pulo, se pediu e ainda não saiu.
    pedido: Option<f32>,
    /// Dobrando o joelho: quanto falta para subir.
    preparo: Option<f32>,
    /// De que altura começou a cair.
    de: f32,
    /// Quanto tempo deste quadro passou no ar, de 0 a 1: é o que o avanço horizontal usa.
    pub fracao_no_ar: f32,
}

impl Vertical {
    /// Avança `dt` segundos com o chão a `piso` metros. `pular` é o aperto deste quadro, e
    /// `pode` diz se o corpo tem como (fôlego, mãos, não está preso).
    pub fn avancar(&mut self, dt: f32, piso: f32, pular: bool, pode: bool) -> Pes {
        self.fracao_no_ar = 0.0;
        if pular {
            self.pedido = Some(0.0);
        }
        let mut resto = dt;
        let mut saltou = false;
        if !self.no_ar {
            // O chão sumiu debaixo dos pés (uma beirada): cai, mas ainda vale pular um instante.
            if piso < self.alto - DEGRAU {
                (self.no_ar, self.vel, self.solto, self.de) = (true, 0.0, 0.0, self.alto);
            } else {
                // Meio-fio e degrau: o pé sobe e desce sem pulo, macio.
                self.alto += (piso - self.alto) * (1.0 - (-18.0 * dt).exp());
                if (piso - self.alto).abs() < 0.002 {
                    self.alto = piso;
                }
            }
        }
        let no_perdao = self.no_ar && self.vel <= 0.0 && self.solto <= PERDAO && self.preparo.is_none();
        if self.preparo.is_none() && self.pedido.is_some_and(|ha| ha <= ANTECIPA) && pode && (!self.no_ar || no_perdao) {
            (self.preparo, self.pedido) = (Some(PREPARO), None);
        }
        if let Some(falta) = self.preparo {
            if falta > resto {
                self.preparo = Some(falta - resto);
                resto = 0.0;
            } else {
                // O que sobrou do quadro depois do preparo já é tempo de ar: assim o pulo dura
                // o mesmo a 30 e a 90 quadros por segundo.
                resto -= falta;
                (self.preparo, self.no_ar, self.vel, self.de, self.solto) = (None, true, IMPULSO, self.alto, PERDAO + 1.0);
                saltou = true;
            }
        }
        if let Some(ha) = &mut self.pedido {
            *ha += dt;
            if *ha > ANTECIPA {
                self.pedido = None;
            }
        }
        if !self.no_ar {
            return Pes::NoChao;
        }
        self.solto += dt;
        // Movimento uniformemente acelerado: a conta é exata em qualquer passo de tempo.
        let alto = self.alto + self.vel * resto - 0.5 * GRAVIDADE * resto * resto;
        if alto <= piso && self.vel * resto - 0.5 * GRAVIDADE * resto * resto < 0.0 {
            // Tocou o chão no meio do quadro: quanto dele foi no ar.
            let (a, b, c) = (0.5 * GRAVIDADE, -self.vel, piso - self.alto);
            let t = ((-b + (b * b - 4.0 * a * c).max(0.0).sqrt()) / (2.0 * a)).clamp(0.0, resto);
            self.fracao_no_ar = if dt > 0.0 { t / dt } else { 0.0 };
            let caiu = (self.de.max(self.alto) - piso).max(0.0);
            (self.alto, self.vel, self.no_ar) = (piso, 0.0, false);
            return Pes::Pousou(caiu);
        }
        self.de = self.de.max(alto);
        (self.alto, self.vel) = (alto, self.vel - GRAVIDADE * resto);
        self.fracao_no_ar = if dt > 0.0 { resto / dt } else { 0.0 };
        if saltou { Pes::Saltou } else { Pes::NoAr }
    }

    /// Quanto o joelho está dobrado à espera do pulo, de 0 a 1: a câmera desce com ele.
    pub fn dobra(&self) -> f32 {
        self.preparo.map_or(0.0, |falta| 1.0 - falta / PREPARO)
    }

    /// Põe os pés no chão sem cerimônia (viagem, cena, fim de uma transposição).
    pub fn pousar(&mut self, piso: f32) {
        *self = Self { alto: piso, ..default() };
    }
}

/// O que uma queda faz com o corpo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Queda {
    /// Até um metro: os joelhos dobram.
    Leve,
    /// De um a dois metros e meio: cambaleia e fica mancando.
    Cambaleia,
    /// Mais que isso: vai ao chão.
    Chao,
}

impl Queda {
    pub fn de(metros: f32) -> Self {
        if metros <= 1.0 { Queda::Leve } else if metros <= 2.5 { Queda::Cambaleia } else { Queda::Chao }
    }

    /// Quanto a câmera afunda ao pousar, em metros.
    pub fn afunda(self, metros: f32) -> f32 {
        match self {
            Queda::Leve => 0.06 * (metros / 0.32).clamp(0.3, 1.0),
            Queda::Cambaleia => 0.16,
            Queda::Chao => 0.5,
        }
    }
}

/// Como se passa por cima de uma coisa, conforme a altura dela acima dos pés.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Passagem {
    /// Um pé em cima, e passa.
    Pisa,
    /// Apoia a mão, senta de lado, gira as pernas.
    Apoia,
    /// Iça-se, com esforço.
    Ica,
}

impl Passagem {
    /// `None`: baixo demais para precisar de botão, alto demais, ou as mãos estão ocupadas.
    pub fn para(altura: f32, maos_livres: bool) -> Option<Self> {
        match altura {
            a if a <= DEGRAU => None,
            a if a <= 0.6 => Some(Passagem::Pisa),
            a if a <= 1.1 && maos_livres => Some(Passagem::Apoia),
            a if a <= 1.6 && maos_livres => Some(Passagem::Ica),
            _ => None,
        }
    }

    pub fn dura(self) -> f32 {
        match self {
            Passagem::Pisa => 0.5,
            Passagem::Apoia => 1.0,
            Passagem::Ica => 1.8,
        }
    }

    /// Quanto custa de fôlego.
    pub fn custo(self) -> f32 {
        match self {
            Passagem::Pisa => 0.10,
            Passagem::Apoia => 0.22,
            Passagem::Ica => 0.45,
        }
    }
}

/// Uma passagem em curso: de onde, para onde, por cima de quê.
#[derive(Clone, Copy, Debug)]
pub struct Transposicao {
    pub de: Vec2,
    pub ate: Vec2,
    /// Altura dos pés na partida e na chegada, e o topo do que se passa.
    pub base: f32,
    pub fim: f32,
    pub topo: f32,
    pub como: Passagem,
    pub t: f32,
}

impl Transposicao {
    pub fn acabou(&self) -> bool {
        self.t >= self.como.dura()
    }

    /// Onde o corpo está: o ponto no chão, a altura dos pés e quanto ele se encolhe (0 a 1).
    pub fn corpo(&self) -> (Vec2, f32, f32) {
        let u = (self.t / self.como.dura()).clamp(0.0, 1.0);
        // Sobe no primeiro terço, atravessa, desce no último.
        let sobe = suave((u / 0.35).min(1.0));
        let desce = suave(((u - 0.65) / 0.35).clamp(0.0, 1.0));
        // Quem pisa em cima sobe até o topo. Quem se apoia passa sentado de lado, e os pés
        // vão mais baixo que o tampo; quem se iça passa deitado sobre o muro.
        let (cume, encolhido) = match self.como {
            Passagem::Pisa => (self.topo, 0.25),
            Passagem::Apoia => (self.topo - 0.25, 1.0),
            Passagem::Ica => (self.topo - 0.5, 1.0),
        };
        let alto = self.base + (cume - self.base) * sobe + (self.fim - cume) * desce;
        let anda = suave(((u - 0.15) / 0.75).clamp(0.0, 1.0));
        let encolhe = encolhido * (std::f32::consts::PI * u).sin().max(0.0);
        (self.de.lerp(self.ate, anda), alto, encolhe)
    }
}

fn suave(u: f32) -> f32 {
    u * u * (3.0 - 2.0 * u)
}

/// Acha onde pousar do outro lado de uma barreira: anda de `de` na direção `dir`, a partir
/// de `longe` metros, até o primeiro ponto em que o corpo cabe. `livre(p)` diz se cabe e
/// `cruza(a, b)` se há parede de verdade entre os dois pontos.
pub fn pouso(de: Vec2, dir: Vec2, longe: f32, alcance: f32, livre: impl Fn(Vec2) -> bool, cruza: impl Fn(Vec2, Vec2) -> bool) -> Option<Vec2> {
    let mut d = longe + 0.3;
    while d <= longe + alcance {
        let p = de + dir * d;
        if livre(p) {
            return (!cruza(de, p)).then_some(p);
        }
        d += 0.15;
    }
    None
}

/// Até onde se procura alguma coisa para passar por cima, e até onde se procura pouso.
const ALCANCE: f32 = 0.95;
const TRAVESSIA: f32 = 2.4;

/// O que Espaço faz diante de uma coisa baixa: se há como passar por cima dela e pousar do
/// outro lado, a passagem. `pes` é a altura dos pés, `piso(p)` a do chão em cada ponto.
/// `gente(p)` diz se há alguém em cima do ponto: não se pula por cima de quem vende.
pub fn transpor(colisao: &Colisao, de: Vec2, rumo: Vec2, pes: f32, maos_livres: bool, raio: f32, piso: impl Fn(Vec2) -> f32, gente: impl Fn(Vec2) -> bool) -> Option<Transposicao> {
    let (longe, _) = colisao.barreira(de, rumo, ALCANCE)?;
    // O contorno é só a beirada: no meio do tampo de uma banca o corpo "cabe". Cruzar um
    // número ímpar de beiradas é ter parado em cima dela.
    let ate = pouso(de, rumo, longe, TRAVESSIA, |p| colisao.livre(p, raio) && colisao.beiradas_entre(de, p) % 2 == 0, |a, b| colisao.topo_entre(a, b).is_infinite())?;
    let topo = colisao.topo_entre(de, ate);
    let como = Passagem::para(topo - pes, maos_livres)?;
    // O caminho todo tem de estar vazio de gente, não só o pouso.
    let passos = (de.distance(ate) / 0.3).ceil() as usize;
    if (1..=passos).any(|k| gente(de.lerp(ate, k as f32 / passos as f32))) {
        return None;
    }
    Some(Transposicao { de, ate, base: pes, fim: piso(ate), topo, como, t: 0.0 })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::mundo::mapa::{Mapa, Sorte};

    /// A cidade de verdade, com bancas e barris espalhados perto das esquinas.
    fn cidade_com_bancas() -> (Mapa, Colisao, Vec<(Vec2, Vec2, Vec2)>) {
        let mapa = Mapa::carregar().unwrap();
        let mut colisao = Colisao::nova(&mapa);
        let mut sorte = Sorte::nova(11);
        let mut bancas = Vec::new();
        for k in 0..400 {
            let no = mapa.nos[sorte.ate(mapa.nos.len())];
            let centro = no + Vec2::new(sorte.entre(-9.0, 9.0), sorte.entre(-9.0, 9.0));
            // Só onde cabe: banca dentro de prédio não ensina nada.
            if !colisao.livre(centro, 2.2) {
                continue;
            }
            let (meio, topo) = if k % 3 == 0 { (Vec2::splat(0.34), 0.92) } else { (Vec2::new(1.72, 0.50), 0.86) };
            let giro = Vec2::from_angle(sorte.entre(0.0, 6.28));
            colisao.retangulo_ate(centro, meio, giro, topo);
            bancas.push((centro, meio, giro));
        }
        (mapa, colisao, bancas)
    }

    #[test]
    fn quem_passa_por_cima_pousa_em_chao_livre_e_nunca_atravessa_parede() {
        const RAIO: f32 = 0.35;
        let (_, colisao, bancas) = cidade_com_bancas();
        assert!(bancas.len() > 150, "só {} bancas couberam", bancas.len());
        let mut sorte = Sorte::nova(5);
        let (mut passou, mut tentou) = (0, 0);
        for k in 0..5000 {
            let (banca, ..) = bancas[k % bancas.len()];
            let lado = Vec2::from_angle(sorte.entre(0.0, 6.28));
            let de = colisao.resolver(banca + lado * sorte.entre(0.8, 2.6), RAIO);
            // Ninguém começa em cima de uma banca: lá não se chega andando.
            let dentro = |p: Vec2| bancas.iter().any(|&(centro, meio, giro)| Vec2::new(giro.x, -giro.y).rotate(p - centro).abs().cmple(meio).all());
            if dentro(de) {
                continue;
            }
            // Virado mais ou menos para a banca, como quem quer passar por ela.
            let rumo = Vec2::from_angle(sorte.entre(-0.7, 0.7)).rotate(-lado);
            tentou += 1;
            let Some(t) = transpor(&colisao, de, rumo, 0.0, true, RAIO, |_| 0.0, |_| false) else { continue };
            passou += 1;
            // Pousa onde cabe, sem parede de verdade no caminho, e do outro lado de alguma coisa.
            assert!(colisao.livre(t.ate, RAIO), "pousou dentro de alguma coisa em {}", t.ate);
            // Nem em cima do tampo de banca nenhuma.
            assert!(!dentro(t.ate), "pousou em cima de uma banca, em {}", t.ate);
            assert!(colisao.topo_entre(t.de, t.ate).is_finite(), "atravessou parede de {} a {}", t.de, t.ate);
            assert!(t.topo > DEGRAU && t.topo <= 1.6 && t.de.distance(t.ate) <= ALCANCE + TRAVESSIA + 0.01);
            // E não fica preso: dali dá para andar meio metro para algum lado.
            let sai = (0..8).any(|i| {
                let lado = Vec2::from_angle(i as f32 * 0.785);
                colisao.resolver(t.ate + lado * 0.5, RAIO).distance(t.ate) > 0.3
            });
            assert!(sai, "ficou preso em {}", t.ate);
        }
        assert!(passou > 300, "de {tentou} tentativas, só {passou} passaram por cima");
    }

    #[test]
    fn a_banca_barra_quem_anda_e_nao_quem_tem_os_pes_acima_dela() {
        let (_, colisao, bancas) = cidade_com_bancas();
        let mut barradas = 0;
        for &(banca, meio, giro) in &bancas {
            // Quem anda (os NPCs usam `resolver`) é empurrado para fora da beirada.
            let beirada = banca + giro.rotate(Vec2::new(0.0, meio.y));
            let fora = colisao.resolver(beirada, 0.27);
            barradas += usize::from(fora.distance(beirada) > 0.2);
            assert_eq!(fora, colisao.resolver_a(beirada, 0.27, 0.0));
            // Com os pés acima do tampo (menos um degrau), nada ali barra.
            assert_eq!(colisao.resolver_a(beirada, 0.27, 0.95), beirada);
        }
        assert!(barradas * 10 >= bancas.len() * 9, "{barradas} de {} bancas barram", bancas.len());
        // Parede de prédio barra em qualquer altura, e a mureta do cais também.
        let mapa = Mapa::carregar().unwrap();
        let limpa = Colisao::nova(&mapa);
        let mut sorte = Sorte::nova(3);
        for _ in 0..3000 {
            let p = mapa.nos[sorte.ate(mapa.nos.len())] + Vec2::new(sorte.entre(-40.0, 40.0), sorte.entre(-40.0, 40.0));
            assert_eq!(limpa.resolver(p, 0.35), limpa.resolver_a(p, 0.35, 5.0));
        }
    }

    #[test]
    fn agachado_atras_da_banca_nao_se_e_visto() {
        let mapa = Mapa::carregar().unwrap();
        let mut colisao = Colisao::nova(&mapa);
        let praca = mapa.lugar("siennaia").unwrap().vista;
        colisao.retangulo_ate(praca, Vec2::new(1.72, 0.50), Vec2::X, 0.86);
        let (atras, olheiro) = (praca + Vec2::new(0.0, 0.9), praca - Vec2::new(0.0, 6.0));
        // De pé, o peito aparece por cima do tampo; agachado, não.
        assert!(!colisao.encoberto(olheiro, 1.6, atras, 1.4));
        assert!(colisao.encoberto(olheiro, 1.6, atras, 0.8));
        // De lado, sem a banca no meio, vê-se de qualquer jeito.
        assert!(!colisao.encoberto(praca + Vec2::new(6.0, 0.9), 1.6, atras, 0.8));
        // E quem está colado do outro lado olha por cima.
        assert!(!colisao.encoberto(praca - Vec2::new(0.0, 0.7), 1.6, atras, 0.8));
    }

    /// Um pulo inteiro a `fps` quadros por segundo, andando a `rapidez`: a altura máxima vista
    /// e o quanto se avançou no ar.
    fn pulo(fps: f32, rapidez: f32) -> (f32, f32, f32) {
        let dt = 1.0 / fps;
        let mut v = Vertical::default();
        let (mut topo, mut alcance, mut no_ar) = (0.0f32, 0.0, 0.0);
        let mut primeiro = true;
        for _ in 0..(2.0 * fps) as usize {
            let pes = v.avancar(dt, 0.0, primeiro, true);
            primeiro = false;
            topo = topo.max(v.alto);
            alcance += rapidez * dt * v.fracao_no_ar;
            no_ar += dt * v.fracao_no_ar;
            if matches!(pes, Pes::Pousou(_)) {
                break;
            }
        }
        (topo, alcance, no_ar)
    }

    #[test]
    fn o_pulo_tem_32_cm_e_o_mesmo_alcance_a_30_60_e_90_quadros() {
        for fps in [30.0, 60.0, 90.0, 144.0, 47.0] {
            let (topo, alcance, no_ar) = pulo(fps, 4.0);
            assert!((topo - ALTURA_DO_PULO).abs() < 0.02 * ALTURA_DO_PULO, "a {fps} FPS subiu {topo}");
            assert!((no_ar - NO_AR).abs() < 0.02 * NO_AR, "a {fps} FPS ficou {no_ar} s no ar");
            assert!((alcance - 2.0).abs() < 0.04, "a {fps} FPS avançou {alcance}");
        }
    }

    #[test]
    fn o_botao_adiantado_conta_e_a_beirada_perdoa() {
        let dt = 1.0 / 60.0;
        // Apertou um décimo de segundo antes de tocar o chão: pula de novo ao pousar.
        let mut v = Vertical::default();
        v.avancar(dt, 0.0, true, true);
        let mut pulos = 0;
        let mut apertou = false;
        for _ in 0..120 {
            let perto_do_chao = v.no_ar && v.alto < 0.11 && v.vel < 0.0 && !apertou;
            apertou |= perto_do_chao;
            if v.avancar(dt, 0.0, perto_do_chao, true) == Pes::Saltou {
                pulos += 1;
            }
        }
        assert_eq!(pulos, 2);
        // Cedo demais não conta: o aperto se perde.
        let mut v = Vertical::default();
        v.avancar(dt, 0.0, true, true);
        let mut saltos = 0;
        for quadro in 0..120 {
            if v.avancar(dt, 0.0, quadro == 8, true) == Pes::Saltou {
                saltos += 1;
            }
        }
        assert_eq!(saltos, 1);
        // Saiu da beirada de um metro: até um décimo de segundo depois ainda pula.
        for (espera, pula) in [(3, true), (5, true), (9, false)] {
            let mut v = Vertical { alto: 1.0, ..default() };
            let mut saltou = false;
            for quadro in 0..60 {
                saltou |= v.avancar(dt, 0.0, quadro == espera, true) == Pes::Saltou;
            }
            assert_eq!(saltou, pula, "apertando {espera} quadros depois da beirada");
        }
        // Sem fôlego não sai do chão.
        let mut v = Vertical::default();
        assert_eq!(v.avancar(dt, 0.0, true, false), Pes::NoChao);
        assert!(!(0..30).any(|_| v.avancar(dt, 0.0, false, false) != Pes::NoChao));
    }

    #[test]
    fn o_meio_fio_se_sobe_sem_pulo_e_a_queda_conta_a_altura() {
        let dt = 1.0 / 60.0;
        let mut v = Vertical::default();
        for _ in 0..30 {
            assert_eq!(v.avancar(dt, 0.15, false, true), Pes::NoChao);
        }
        assert_eq!(v.alto, 0.15);
        for _ in 0..30 {
            assert_eq!(v.avancar(dt, 0.0, false, true), Pes::NoChao);
        }
        assert_eq!(v.alto, 0.0);
        // De um muro de dois metros cai-se de verdade, e o pouso diz de quanto.
        let mut v = Vertical { alto: 2.0, ..default() };
        let mut caiu = None;
        for _ in 0..120 {
            if let Pes::Pousou(metros) = v.avancar(dt, 0.0, false, true) {
                caiu = Some(metros);
                break;
            }
        }
        assert!((caiu.unwrap() - 2.0).abs() < 1e-3);
        assert_eq!((Queda::de(0.32), Queda::de(1.0), Queda::de(2.0), Queda::de(3.0)), (Queda::Leve, Queda::Leve, Queda::Cambaleia, Queda::Chao));
        assert!(Queda::Leve.afunda(0.32) > Queda::Leve.afunda(0.05) && Queda::Leve.afunda(0.32) <= 0.06);
    }

    #[test]
    fn cada_altura_pede_um_jeito_de_passar() {
        assert_eq!(Passagem::para(0.15, true), None);
        assert_eq!(Passagem::para(0.5, false), Some(Passagem::Pisa));
        assert_eq!(Passagem::para(0.86, true), Some(Passagem::Apoia));
        // Com as mãos ocupadas, só até sessenta centímetros.
        assert_eq!(Passagem::para(0.86, false), None);
        assert_eq!(Passagem::para(1.4, true), Some(Passagem::Ica));
        assert_eq!(Passagem::para(2.8, true), None);
        assert_eq!(Passagem::para(f32::INFINITY, true), None);
        assert!(Passagem::Pisa.dura() < Passagem::Apoia.dura() && Passagem::Apoia.dura() < Passagem::Ica.dura());
        // O corpo sai de um lado, passa pelo topo e chega ao outro com os pés no chão.
        let mut t = Transposicao { de: Vec2::ZERO, ate: Vec2::new(0.0, 1.6), base: 0.0, fim: 0.15, topo: 0.86, como: Passagem::Apoia, t: 0.0 };
        assert_eq!(t.corpo(), (Vec2::ZERO, 0.0, 0.0));
        let (mut mais_alto, mut antes) = (0.0f32, 0.0);
        while !t.acabou() {
            t.t += 1.0 / 60.0;
            let (p, alto, encolhe) = t.corpo();
            assert!(p.y >= antes - 1e-5 && (0.0..=1.0).contains(&encolhe));
            (mais_alto, antes) = (mais_alto.max(alto), p.y);
        }
        let (p, alto, encolhe) = t.corpo();
        // Apoiado na mão, os pés passam um palmo abaixo do tampo e a cabeça não bate no toldo.
        assert!((mais_alto - 0.61).abs() < 1e-3 && p.distance(t.ate) < 1e-4 && (alto - 0.15).abs() < 1e-4 && encolhe.abs() < 1e-4);
        let meio = Transposicao { t: 0.5, ..t };
        assert!(meio.corpo().1 + 1.68 - DESCE_AGACHADO * meio.corpo().2 < 1.9);
    }
}
