//! Andar e desviar. Quem anda tem velocidade de verdade: acelera, freia e vira com limite, e
//! desvia dos outros pelo **tempo até o choque**, não pela distância. Duas pessoas lado a lado
//! no mesmo passo não se incomodam; duas de frente começam a abrir a quatro metros.
//!
//! Tudo aqui lê a rua do quadro anterior (a [`GradeDeGente`]) e decide por pessoa, sem olhar a
//! decisão dos outros: o resultado não depende da ordem em que as pessoas são percorridas.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::povo::gente::Tipo;

/// Lado de cada casa da grade, em metros.
const CASA: f32 = 4.0;
/// Até onde se olha por gente no caminho, e com quantos segundos de antecedência se desvia.
pub const VISTA: f32 = 5.0;
const HORIZONTE: f32 = 4.0;
/// Folga que cada um quer do outro ao passar, além dos corpos.
const FOLGA: f32 = 0.24;
/// Choque a menos disso, em segundos: quem tem menos precedência para.
const APERTO: f32 = 0.4;
/// Quanto a pressa de desviar vira velocidade de lado, e o teto dela em m/s.
const GANHO: f32 = 1.1;
const TETO: f32 = 1.0;
/// Precedência de quem não sai do lugar: roda de conversa, banca, gente parada.
pub const FIXO: u8 = u8::MAX;

/// Alguém na rua, como os outros o veem: onde está, para onde vai e quanto espaço ocupa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vizinho {
    /// Quem é: ninguém desvia de si mesmo, e o empate de precedência se decide por aqui.
    pub chave: u32,
    pub em: Vec2,
    pub vel: Vec2,
    pub raio: f32,
    pub vez: u8,
    /// Quem anda junto não desvia um do outro (`lacos.rs`). Zero: anda só.
    pub grupo: u32,
}

/// Onde está cada um, em casas de quatro metros. Refeita a cada quadro com a rua como estava;
/// as listas guardam a capacidade, e em regime não se aloca nada.
#[derive(Resource, Default)]
pub struct GradeDeGente {
    casas: HashMap<IVec2, Vec<Vizinho>>,
}

fn casa(p: Vec2) -> IVec2 {
    (p / CASA).floor().as_ivec2()
}

impl GradeDeGente {
    pub fn limpar(&mut self) {
        self.casas.values_mut().for_each(Vec::clear);
    }

    pub fn por(&mut self, v: Vizinho) {
        self.casas.entry(casa(v.em)).or_default().push(v);
    }

    /// Chama `f` para cada um a até `raio` de `centro`, sempre na mesma ordem.
    pub fn perto(&self, centro: Vec2, raio: f32, mut f: impl FnMut(&Vizinho)) {
        let (de, ate) = (casa(centro - raio), casa(centro + raio));
        for y in de.y..=ate.y {
            for x in de.x..=ate.x {
                for v in self.casas.get(&IVec2::new(x, y)).into_iter().flatten().filter(|v| v.em.distance_squared(centro) <= raio * raio) {
                    f(v);
                }
            }
        }
    }
}

/// Como cada gente arranca, freia e vira.
#[derive(Clone, Copy, Debug)]
pub struct Feitio {
    pub acelera: f32,
    pub freia: f32,
    /// Giro do corpo parado e andando a 1,4 m/s, em rad/s.
    pub giro_parado: f32,
    pub giro_andando: f32,
}

pub fn feitio(tipo: Tipo) -> Feitio {
    let (acelera, freia, parado, andando): (f32, f32, f32, f32) = match tipo {
        Tipo::Velho => (0.9, 1.2, 90.0, 60.0),
        Tipo::Menino => (3.0, 4.0, 300.0, 160.0),
        _ => (1.8, 2.5, 180.0, 90.0),
    };
    Feitio { acelera, freia, giro_parado: parado.to_radians(), giro_andando: andando.to_radians() }
}

/// Precedência de época: quem vale mais não sai da linha. O operário desce da calçada para a
/// senhora passar, e ninguém explica isso ao jogador.
pub fn vez(tipo: Tipo) -> u8 {
    match tipo {
        Tipo::Guarda => 7,
        Tipo::Senhora => 6,
        Tipo::Mercador => 5,
        Tipo::Velho => 4,
        Tipo::Mulher => 3,
        Tipo::Estudante => 2,
        Tipo::Operario => 1,
        Tipo::Menino => 0,
    }
}

/// Segundos até dois discos se tocarem, se ninguém mudar de rumo. `dp` e `dv` são a posição e
/// a velocidade do outro em relação a mim.
pub fn tempo_ate_o_choque(dp: Vec2, dv: Vec2, raios: f32) -> Option<f32> {
    let c = dp.length_squared() - raios * raios;
    if c < 0.0 {
        return Some(0.0);
    }
    let a = dv.length_squared();
    let b = dp.dot(dv);
    let d = b * b - a * c;
    (a > 1e-6 && b < 0.0 && d > 0.0).then(|| (-b - d.sqrt()) / a)
}

/// O que os outros pedem a quem anda.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Desvio {
    /// Velocidade de lado, em m/s, para o lado que aumenta a folga.
    pub lado: Vec2,
    /// O choque é iminente e a vez é do outro: para.
    pub para: bool,
    /// Houve empate (os dois de frente) e ele se decidiu por este lado: 1 direita, -1 esquerda.
    pub escolha: i8,
}

/// Olha quem vem no caminho de `eu`, que quer andar com a velocidade `quer`. `memoria` é o
/// lado que escolheu há pouco num empate (0: nenhum): sem ela os dois dançam no corredor.
pub fn desviar(eu: &Vizinho, quer: Vec2, grade: &GradeDeGente, memoria: i8) -> Desvio {
    let Some(frente) = quer.try_normalize() else {
        return Desvio::default();
    };
    let direita = Vec2::new(-frente.y, frente.x);
    // Quem está parado, esperando, enxerga com a velocidade que quer ter.
    let minha = if eu.vel.length_squared() > 0.04 { eu.vel } else { quer };
    let mut desvio = Desvio::default();
    let mut lado = 0.0;
    grade.perto(eu.em, VISTA, |outro| {
        let dp = outro.em - eu.em;
        // Quem vem atrás que desvie.
        if outro.chave == eu.chave || dp.dot(frente) < -0.2 || (eu.grupo != 0 && outro.grupo == eu.grupo) {
            return;
        }
        let dv = outro.vel - minha;
        let Some(t) = tempo_ate_o_choque(dp, dv, eu.raio + outro.raio + FOLGA).filter(|&t| t < HORIZONTE) else {
            return;
        };
        let cede = if outro.vez > eu.vez { 1.0 } else if outro.vez == eu.vez { 0.6 } else { 0.25 };
        let pressa = (-t / 3.0).exp() / t.max(0.3).powi(2) * cede;
        // Onde o outro vai estar na hora do toque: desvia-se para o lado contrário. De frente,
        // o empate se decide pela direita, e a escolha fica na memória.
        let la = (dp + dv * t).dot(direita);
        let para_la = if la.abs() < 0.3 && memoria != 0 {
            f32::from(memoria)
        } else if la.abs() < 0.1 {
            desvio.escolha = 1;
            1.0
        } else {
            -la.signum()
        };
        lado += para_la * pressa * GANHO;
        if t < APERTO && dp.dot(frente) > 0.0 && (outro.vez > eu.vez || (outro.vez == eu.vez && outro.chave > eu.chave)) {
            desvio.para = true;
        }
    });
    desvio.lado = direita * lado.clamp(-TETO, TETO);
    desvio
}

/// A velocidade nova de quem tem `vel` e quer `quer`: acelera e freia com limite, e cede de
/// lado ao desvio sem andar mais depressa por isso.
pub fn andar(vel: Vec2, quer: Vec2, desvio: &Desvio, feitio: &Feitio, dt: f32) -> Vec2 {
    let alvo = if desvio.para { desvio.lado } else { (quer + desvio.lado).clamp_length_max(quer.length().max(0.4) * 1.1) };
    let limite = if alvo.length_squared() < vel.length_squared() { feitio.freia } else { feitio.acelera };
    vel + (alvo - vel).clamp_length_max(limite * dt)
}

/// O rumo do corpo (giro em torno de Y, com a frente em -Z) depois de `dt`: vira para onde
/// anda, mais depressa parado do que em marcha.
pub fn virar(rumo: f32, vel: Vec2, feitio: &Feitio, dt: f32) -> f32 {
    let rapidez = vel.length();
    if rapidez < 0.15 {
        return rumo;
    }
    let alvo = f32::atan2(-vel.x, -vel.y);
    let falta = (alvo - rumo + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let giro = feitio.giro_parado + (feitio.giro_andando - feitio.giro_parado) * (rapidez / 1.4).min(1.0);
    rumo + falta.clamp(-giro * dt, giro * dt)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::mundo::mapa::Sorte;

    const RAIO: f32 = 0.27;
    const DT: f32 = 1.0 / 30.0;

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Andante {
        eu: Vizinho,
        /// Para onde quer ir (+1 ou -1 ao longo de X) e a que velocidade.
        sentido: f32,
        rapidez: f32,
        memoria: (i8, f32),
    }

    /// Um quadro da rua: todos decidem olhando a grade do quadro anterior, e só então andam.
    /// A rua corre ao longo de X, entre as paredes em z = ±meia.
    fn quadro(gente: &mut [Andante], grade: &mut GradeDeGente, agora: f32, meia: f32, ordem: impl Iterator<Item = usize>) {
        grade.limpar();
        gente.iter().for_each(|a| grade.por(a.eu));
        for i in ordem {
            let a = &mut gente[i];
            let quer = Vec2::new(a.sentido * a.rapidez, 0.0);
            let memoria = if agora < a.memoria.1 { a.memoria.0 } else { 0 };
            let desvio = desviar(&a.eu, quer, grade, memoria);
            if desvio.escolha != 0 && memoria == 0 {
                a.memoria = (desvio.escolha, agora + 1.0);
            }
            a.eu.vel = andar(a.eu.vel, quer, &desvio, &feitio(Tipo::Operario), DT);
            a.eu.em += a.eu.vel * DT;
            // A parede segura, como `Colisao::resolver`.
            if a.eu.em.y.abs() > meia - RAIO {
                a.eu.em.y = a.eu.em.y.clamp(RAIO - meia, meia - RAIO);
                a.eu.vel.y = 0.0;
            }
        }
    }

    fn andante(chave: u32, em: Vec2, sentido: f32, rapidez: f32, vez: u8) -> Andante {
        Andante { eu: Vizinho { chave, em, vel: Vec2::new(sentido * rapidez, 0.0), raio: RAIO, vez, grupo: 0 }, sentido, rapidez, memoria: (0, 0.0) }
    }

    #[test]
    fn o_tempo_ate_o_choque_so_existe_para_quem_se_aproxima() {
        // De frente, a 4 m, fechando a 2,6 m/s: os discos de 0,6 se tocam em (4 - 0,6) / 2,6.
        let t = tempo_ate_o_choque(Vec2::new(4.0, 0.0), Vec2::new(-2.6, 0.0), 0.6).unwrap();
        assert!((t - 3.4 / 2.6).abs() < 1e-4);
        // Lado a lado no mesmo passo, afastando-se, ou passando ao largo: nada.
        assert_eq!(tempo_ate_o_choque(Vec2::new(0.0, 1.0), Vec2::ZERO, 0.6), None);
        assert_eq!(tempo_ate_o_choque(Vec2::new(4.0, 0.0), Vec2::new(2.0, 0.0), 0.6), None);
        assert_eq!(tempo_ate_o_choque(Vec2::new(4.0, 1.0), Vec2::new(-2.6, 0.0), 0.6), None);
        // Já encostados.
        assert_eq!(tempo_ate_o_choque(Vec2::new(0.3, 0.0), Vec2::new(-1.0, 0.0), 0.6), Some(0.0));
    }

    #[test]
    fn a_grade_acha_os_mesmos_que_a_busca_ingenua() {
        let mut sorte = Sorte::nova(11);
        let todos: Vec<Vizinho> = (0..400).map(|k| Vizinho { chave: k, em: Vec2::new(sorte.entre(-40.0, 40.0), sorte.entre(-40.0, 40.0)), vel: Vec2::ZERO, raio: RAIO, vez: 1, grupo: 0 }).collect();
        let mut grade = GradeDeGente::default();
        todos.iter().for_each(|&v| grade.por(v));
        for _ in 0..60 {
            let (centro, raio) = (Vec2::new(sorte.entre(-45.0, 45.0), sorte.entre(-45.0, 45.0)), sorte.entre(0.5, 9.0));
            let mut achados = Vec::new();
            grade.perto(centro, raio, |v| achados.push(v.chave));
            achados.sort_unstable();
            let ingenua: Vec<u32> = todos.iter().filter(|v| v.em.distance(centro) <= raio).map(|v| v.chave).collect();
            assert_eq!(achados, ingenua);
        }
        // Limpa e reaproveitada, não devolve ninguém do quadro anterior.
        grade.limpar();
        grade.perto(Vec2::ZERO, 100.0, |_| panic!("sobrou gente na grade"));
    }

    #[test]
    fn dois_de_frente_num_corredor_se_cruzam_sem_encostar() {
        let mut sorte = Sorte::nova(5);
        let mut grade = GradeDeGente::default();
        for caso in 0..200 {
            let mut gente = [
                andante(1, Vec2::new(-sorte.entre(5.0, 9.0), sorte.entre(-1.1, 1.1)), 1.0, sorte.entre(1.0, 1.5), 1),
                andante(2, Vec2::new(sorte.entre(5.0, 9.0), sorte.entre(-1.1, 1.1)), -1.0, sorte.entre(1.0, 1.5), 1),
            ];
            let mut perto = f32::MAX;
            for k in 0..(16.0 / DT) as usize {
                quadro(&mut gente, &mut grade, k as f32 * DT, 1.5, 0..2);
                perto = perto.min(gente[0].eu.em.distance(gente[1].eu.em));
            }
            assert!(perto > 2.0 * RAIO, "no caso {caso} chegaram a {perto} m um do outro");
            assert!(gente[0].eu.em.x > 4.0 && gente[1].eu.em.x < -4.0, "no caso {caso} não passaram: {:?}", [gente[0].eu.em, gente[1].eu.em]);
        }
    }

    #[test]
    fn sessenta_em_sentidos_opostos_escoam_sem_travar() {
        let mut sorte = Sorte::nova(23);
        let mut gente: Vec<Andante> = (0..60u32)
            .map(|k| {
                let sentido = if k % 2 == 0 { 1.0 } else { -1.0 };
                andante(k, Vec2::new(-sentido * sorte.entre(2.0, 30.0), sorte.entre(-2.6, 2.6)), sentido, sorte.entre(1.0, 1.5), (k % 5) as u8)
            })
            .collect();
        let comeco: Vec<f32> = gente.iter().map(|a| a.eu.em.x).collect();
        let mut grade = GradeDeGente::default();
        let (mut encostos, mut pares) = (0usize, 0usize);
        for k in 0..(60.0 / DT) as usize {
            quadro(&mut gente, &mut grade, k as f32 * DT, 3.0, 0..60);
            if k % 10 == 0 {
                for i in 0..60 {
                    for j in i + 1..60 {
                        pares += 1;
                        encostos += usize::from(gente[i].eu.em.distance(gente[j].eu.em) < 2.0 * RAIO - 0.08);
                    }
                }
            }
        }
        // Todo mundo andou a rua: ninguém ficou preso de frente para alguém.
        for (a, de) in gente.iter().zip(&comeco) {
            let andou = (a.eu.em.x - de) * a.sentido;
            assert!(andou > 0.6 * a.rapidez * 60.0, "o {} só andou {andou} m em um minuto", a.eu.chave);
        }
        // E quase nunca um corpo entrou no outro.
        assert!(encostos * 2000 < pares, "{encostos} corpos atravessados em {pares} pares olhados");
    }

    #[test]
    fn o_resultado_nao_depende_da_ordem_em_que_se_percorre_a_gente() {
        let monta = || {
            let mut sorte = Sorte::nova(9);
            (0..24u32).map(|k| andante(k, Vec2::new(sorte.entre(-8.0, 8.0), sorte.entre(-2.5, 2.5)), if k % 2 == 0 { 1.0 } else { -1.0 }, 1.3, (k % 3) as u8)).collect::<Vec<_>>()
        };
        let (mut a, mut b) = (monta(), monta());
        let (mut ga, mut gb) = (GradeDeGente::default(), GradeDeGente::default());
        for k in 0..300 {
            quadro(&mut a, &mut ga, k as f32 * DT, 3.0, 0..24);
            quadro(&mut b, &mut gb, k as f32 * DT, 3.0, (0..24).rev());
        }
        assert_eq!(a, b);
    }

    #[test]
    fn quem_vale_menos_cede_e_no_aperto_para() {
        // O operário e a senhora de frente: é ele quem sai da linha.
        let mut gente = [andante(1, Vec2::new(-5.0, 0.0), 1.0, 1.3, vez(Tipo::Operario)), andante(2, Vec2::new(5.0, 0.0), -1.0, 1.1, vez(Tipo::Senhora))];
        let mut grade = GradeDeGente::default();
        let mut saiu = [0.0f32; 2];
        for k in 0..240 {
            quadro(&mut gente, &mut grade, k as f32 * DT, 3.0, 0..2);
            for i in 0..2 {
                saiu[i] = saiu[i].max(gente[i].eu.em.y.abs());
            }
        }
        assert!(saiu[0] > 2.0 * saiu[1] && saiu[0] > 0.3, "o operário saiu {} m da linha e a senhora {}", saiu[0], saiu[1]);
        // Choque iminente com quem tem a vez: para. O outro segue.
        let mut grade = GradeDeGente::default();
        let (menino, guarda) = (andante(1, Vec2::ZERO, 1.0, 1.3, vez(Tipo::Menino)), andante(2, Vec2::new(1.1, 0.0), -1.0, 1.3, vez(Tipo::Guarda)));
        grade.por(menino.eu);
        grade.por(guarda.eu);
        assert!(desviar(&menino.eu, Vec2::new(1.3, 0.0), &grade, 0).para);
        assert!(!desviar(&guarda.eu, Vec2::new(-1.3, 0.0), &grade, 0).para);
    }

    #[test]
    fn arranca_freia_e_vira_com_limite() {
        let f = feitio(Tipo::Operario);
        let mut vel = Vec2::ZERO;
        vel = andar(vel, Vec2::new(1.4, 0.0), &Desvio::default(), &f, 0.1);
        assert!((vel.x - 0.18).abs() < 1e-4, "arrancou a {} m/s em um décimo de segundo", vel.x);
        let mut quadros = 0;
        while vel.x < 1.39 {
            vel = andar(vel, Vec2::new(1.4, 0.0), &Desvio::default(), &f, DT);
            quadros += 1;
        }
        assert!((0.6..0.9).contains(&(quadros as f32 * DT)), "levou {} s para chegar ao passo", quadros as f32 * DT);
        // O velho vira mais devagar que o menino, e ninguém vira num quadro só.
        let para_tras = Vec2::new(0.0, 1.2);
        let (velho, menino) = (virar(0.0, para_tras, &feitio(Tipo::Velho), 0.1), virar(0.0, para_tras, &feitio(Tipo::Menino), 0.1));
        assert!(velho.abs() < menino.abs() && menino.abs() < 0.6, "velho {velho}, menino {menino}");
        // Parado, não gira à toa.
        assert_eq!(virar(0.7, Vec2::new(0.05, 0.0), &f, 0.1), 0.7);
    }
}
