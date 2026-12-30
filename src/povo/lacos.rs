//! Relações entre eles: quem anda junto e quem se cumprimenta. Metade de uma rua de verdade
//! está acompanhada, e é isso que mais muda a silhueta da multidão.
//!
//! Quem acompanha não segue o trajeto: mira um lugar ao lado de quem guia e anda com a
//! velocidade dele. Onde não cabem lado a lado, vão em fila e se refazem adiante.

use bevy::prelude::*;

use crate::{
    jogo::{
        jogador::Jogador,
        vida::{Fala, Fase},
    },
    mundo::mapa::Sorte,
    povo::{
        falas::Falas,
        gente::Tipo,
        gestos,
        marcha::GradeDeGente,
        multidao::{Estado, Pessoa},
    },
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Laco {
    Amigos,
    Casal,
    MaeEFilho,
    Colegas,
    PatraoECriado,
}

/// Quem acompanha alguém: quem guia (e a semente dele, para não seguir um estranho se o corpo
/// mudar de dono), o laço e o lugar na formação.
#[derive(Clone, Copy, Debug)]
pub struct Par {
    pub lider: Entity,
    pub semente: f32,
    pub laco: Laco,
    pub lugar: u8,
}

/// O que quem acompanha precisa saber de quem guia.
#[derive(Clone, Copy, Debug)]
pub struct Guia {
    pub em: Vec2,
    pub vel: Vec2,
    /// Para onde vai, mesmo parado.
    pub frente: Vec2,
    pub de: u32,
    pub para: u32,
    pub destino: Option<u16>,
    /// Está andando pela rua (não parou para falar, não fugiu, não saiu de cena).
    pub anda: bool,
    pub semente: f32,
}

impl Laco {
    /// Que laço há entre quem guia e quem acompanha, pelo que cada um é. `sorteio` de 0 a 1.
    /// `None`: esses dois não andariam juntos.
    pub fn entre(guia: Tipo, outro: Tipo, sorteio: f32) -> Option<Laco> {
        use Tipo::*;
        Some(match (guia, outro) {
            (Mulher | Senhora, Menino) => Laco::MaeEFilho,
            (Senhora | Mercador, Operario) => Laco::PatraoECriado,
            (Operario | Mercador | Estudante | Velho, Mulher) | (Mercador | Velho, Senhora) => Laco::Casal,
            (Guarda, _) | (_, Guarda) => return None,
            (Menino, _) | (Operario, Senhora | Mercador) | (Mulher, Operario | Mercador | Estudante | Velho) => return None,
            (a, b) if a == b => {
                if sorteio < 0.6 {
                    Laco::Amigos
                } else {
                    Laco::Colegas
                }
            }
            (Operario | Estudante | Velho | Mercador, Operario | Estudante | Velho | Mercador) => Laco::Colegas,
            (Mulher | Senhora, Mulher | Senhora) => Laco::Amigos,
            _ => return None,
        })
    }

    /// O lugar de quem acompanha em relação a quem guia: (para a direita, para trás), em metros.
    pub fn lugar(self, lugar: u8) -> Vec2 {
        let lado = if lugar % 2 == 1 { 1.0 } else { -1.0 };
        match self {
            Laco::Amigos => Vec2::new(0.8 * lado, 0.0),
            // De braço dado.
            Laco::Casal => Vec2::new(0.5, 0.0),
            // Mão dada, o menino meio passo atrás.
            Laco::MaeEFilho => Vec2::new(0.5, 0.3),
            // Trio frouxo: um sempre um pouco atrás.
            Laco::Colegas => Vec2::new(0.85 * lado, 0.25 + 0.45 * f32::from(lugar / 2)),
            // Nunca lado a lado.
            Laco::PatraoECriado => Vec2::new(0.3, 1.5),
        }
    }

    /// Andam tão juntos que ninguém passa pelo meio.
    pub fn colados(self) -> bool {
        matches!(self, Laco::Casal | Laco::MaeEFilho | Laco::Amigos)
    }
}

/// O ponto que quem acompanha mira agora. `livre` diz se ali se pode pisar: onde não cabem
/// lado a lado (ponte estreita, beco, gente na frente da parede), o lugar passa para trás.
pub fn posto(laco: Laco, lugar: u8, guia: Vec2, frente: Vec2, livre: impl Fn(Vec2) -> bool) -> Vec2 {
    let direita = Vec2::new(-frente.y, frente.x);
    let de = laco.lugar(lugar);
    let ao_lado = guia + direita * de.x - frente * de.y;
    if livre(ao_lado) {
        return ao_lado;
    }
    // Do outro lado, se couber; senão em fila, cada um mais atrás que o anterior.
    let do_outro = guia - direita * de.x - frente * de.y;
    if de.x.abs() > 0.6 && livre(do_outro) {
        return do_outro;
    }
    guia - frente * (0.85 + 0.75 * f32::from(lugar.saturating_sub(1)))
}

/// A velocidade de quem acompanha: a de quem guia, mais o que falta para chegar ao seu lugar.
/// Nunca corre mais que uma vez e meia o seu passo.
pub fn seguir(aqui: Vec2, alvo: Vec2, guia_vel: Vec2, passo: f32) -> Vec2 {
    (guia_vel + (alvo - aqui) * 2.2).clamp_length_max(passo.max(guia_vel.length()) * 1.5)
}

/// São conhecidos? Sem lista: sai das sementes dos dois, sempre igual para o mesmo par. Um
/// par em cada seis se conhece; do mesmo ofício, um em cada três.
pub fn conhecidos(a: f32, b: f32, mesmo_tipo: bool) -> bool {
    let (menor, maior) = if a < b { (a, b) } else { (b, a) };
    let sorteio = ((menor * 127.1 + maior * 311.7).sin() * 43_758.547).fract().abs();
    sorteio < if mesmo_tipo { 0.33 } else { 0.17 }
}

/// Como um cumprimenta o outro ao cruzar: o gesto de `gestos.rs`, e se diz alguma coisa.
pub fn saudacao(eu: Tipo, outro: Tipo) -> (&'static str, bool) {
    use Tipo::*;
    match (eu, outro) {
        // O inferior para o superior: descobre-se. O superior mal acena.
        (Operario | Menino | Velho, Senhora | Mercador | Guarda) => ("tira o chapéu", true),
        (Senhora | Mercador | Guarda, Operario | Menino | Velho) => ("ajeita o chapéu", false),
        // Homem para senhora: tira o chapéu.
        (Operario | Mercador | Estudante | Velho | Guarda, Mulher | Senhora) => ("tira o chapéu", true),
        (Mulher | Senhora, _) => ("mão no peito", true),
        // Homem para homem: um toque na aba.
        _ => ("ajeita o chapéu", true),
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, cumprimentar.after(Fase::Gente).before(Fase::Bichos));
}

/// Até onde do jogador se cumprimentam (mais longe ninguém veria o gesto), a que distância um
/// do outro, e o descanso de cada um entre dois cumprimentos.
const SAUDA_ATE: f32 = 22.0;
const CRUZA: f32 = 3.6;
const DESCANSO: f32 = 25.0;

/// Dois conhecidos que se cruzam: o gesto de cada um conforme quem é o outro, e uma palavra.
fn cumprimentar(
    tempo: Res<Time>,
    grade: Res<GradeDeGente>,
    falas: Res<Falas>,
    jogador: Single<&Transform, With<Jogador>>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut falar: MessageWriter<Fala>,
    mut quadro: Local<u32>,
    mut sorte: Local<Option<Sorte>>,
    mut de_numero: Local<bevy::platform::collections::HashMap<u32, Entity>>,
) {
    *quadro = quadro.wrapping_add(1);
    if *quadro % 12 != 0 {
        return;
    }
    let agora = tempo.elapsed_secs();
    let aqui = jogador.translation.xz();
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(77));
    let apto = |p: &Pessoa| p.estado == Estado::Andando && !p.recolhido && p.em_cena.is_none() && agora - p.saudou > DESCANSO;
    // Quem cruza com quem: de frente, perto, cada um no seu rumo.
    de_numero.clear();
    let mut cruzam = Vec::new();
    for (entidade, p, transform) in &gente {
        let em = transform.translation.xz();
        if em.distance_squared(aqui) > SAUDA_ATE * SAUDA_ATE || !apto(p) {
            continue;
        }
        de_numero.insert(entidade.index_u32(), entidade);
        grade.perto(em, CRUZA, |outro| {
            let de_frente = outro.vel.dot(p.vel) < -0.3 && (outro.em - em).dot(p.vel) > 0.0;
            if outro.chave > entidade.index_u32() && outro.chave < u32::MAX - 8192 && de_frente && (outro.grupo == 0 || outro.grupo != p.par.map_or(0, |par| par.lider.index_u32() + 1)) {
                cruzam.push((entidade, outro.chave));
            }
        });
    }
    for (a, b) in cruzam {
        let Some(&b) = de_numero.get(&b) else { continue };
        let Ok([(_, mut p, onde_p), (_, mut q, onde_q)]) = gente.get_many_mut([a, b]) else { continue };
        if !apto(&p) || !apto(&q) || !conhecidos(p.semente, q.semente, p.tipo == q.tipo) {
            continue;
        }
        let (tipo_p, tipo_q) = (p.tipo, q.tipo);
        for (eu, outro, onde, espera) in [(&mut *p, tipo_q, onde_p, 0.0), (&mut *q, tipo_p, onde_q, 0.5)] {
            let (gesto, diz) = saudacao(eu.tipo, outro);
            eu.ato = gestos::indice(gesto).map(|g| (g, agora + espera));
            eu.saudou = agora;
            if diz && sorte.ate(100) < 70 {
                falar.write(Fala { quem: eu.tipo.nome(), texto: Falas::uma(&falas.saudacoes, sorte).to_string(), em: onde.translation + Vec3::Y * 1.6, voz: eu.voz, direta: false });
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::povo::marcha::{self, GradeDeGente, Vizinho};

    const RAIO: f32 = 0.27;
    const DT: f32 = 1.0 / 30.0;

    #[test]
    fn cada_laco_tem_a_sua_formacao() {
        // Casal e mãe e filho andam colados; o criado, atrás; amigos, lado a lado.
        assert!(Laco::Casal.lugar(1).length() < 0.6 && Laco::MaeEFilho.lugar(1).y > 0.0);
        assert!(Laco::PatraoECriado.lugar(1).y >= 1.5 && Laco::Amigos.lugar(1).y == 0.0);
        // Num trio, o segundo e o terceiro não disputam o mesmo lugar.
        for laco in [Laco::Amigos, Laco::Colegas] {
            assert!(laco.lugar(1).distance(laco.lugar(2)) > 2.0 * RAIO, "{laco:?}");
        }
        // Mãe leva filho, não o contrário; guarda anda só; iguais andam juntos.
        assert_eq!(Laco::entre(Tipo::Mulher, Tipo::Menino, 0.5), Some(Laco::MaeEFilho));
        assert_eq!(Laco::entre(Tipo::Menino, Tipo::Mulher, 0.5), None);
        assert_eq!(Laco::entre(Tipo::Guarda, Tipo::Operario, 0.5), None);
        assert_eq!(Laco::entre(Tipo::Senhora, Tipo::Operario, 0.5), Some(Laco::PatraoECriado));
        assert_eq!(Laco::entre(Tipo::Operario, Tipo::Operario, 0.1), Some(Laco::Amigos));
        assert_eq!(Laco::entre(Tipo::Estudante, Tipo::Mulher, 0.1), Some(Laco::Casal));
    }

    /// Uma rua ao longo de X com 6 m de largura, que entre x = 20 e x = 30 aperta para `gargalo`.
    fn meia(x: f32, gargalo: f32) -> f32 {
        if (20.0..=30.0).contains(&x) { gargalo / 2.0 } else { 3.0 }
    }

    /// Três amigos seguem pela rua: devolve, a cada quadro, onde está cada um.
    fn travessia(laco: Laco, gargalo: f32) -> Vec<[Vec2; 3]> {
        let livre = |p: Vec2| p.y.abs() < meia(p.x, gargalo) - RAIO;
        let frente = Vec2::X;
        let mut guia = Vec2::new(0.0, 0.0);
        let mut seguem = [guia + Vec2::new(0.0, 0.8), guia + Vec2::new(0.0, -0.8)];
        let mut trilha = Vec::new();
        for _ in 0..(45.0 / DT) as usize {
            let vel = frente * 1.25;
            guia += vel * DT;
            for (k, eu) in seguem.iter_mut().enumerate() {
                let alvo = posto(laco, k as u8 + 1, guia, frente, livre);
                *eu += seguir(*eu, alvo, vel, 1.25) * DT;
                // A parede segura, como `Colisao::resolver`.
                eu.y = eu.y.clamp(RAIO - meia(eu.x, gargalo), meia(eu.x, gargalo) - RAIO);
            }
            trilha.push([guia, seguem[0], seguem[1]]);
        }
        trilha
    }

    #[test]
    fn o_grupo_passa_pela_ponte_estreita_e_se_refaz_do_outro_lado() {
        for laco in [Laco::Amigos, Laco::Colegas] {
            // Numa ponte de 2,5 m não cabem três lado a lado; num beco de 1,2 m, nem dois.
            for gargalo in [2.5, 1.2] {
                let trilha = travessia(laco, gargalo);
                let mut em_fila = 0;
                for [guia, a, b] in &trilha {
                    // Ninguém fica para trás nem atravessa a parede.
                    assert!(a.distance(*guia) < 3.2 && b.distance(*guia) < 3.2, "{laco:?} no gargalo de {gargalo}: alguém ficou para trás");
                    for p in [guia, a, b] {
                        assert!(p.y.abs() <= meia(p.x, gargalo) - RAIO + 1e-3);
                    }
                    // No meio do gargalo cada um tem o seu lugar, sem pisar no outro.
                    if (23.0..=27.0).contains(&guia.x) {
                        assert!(a.distance(*b) > 1.5 * RAIO && a.distance(*guia) > 1.5 * RAIO && b.distance(*guia) > 1.5 * RAIO, "{laco:?}, gargalo {gargalo}: amontoados em {guia} {a} {b}");
                        em_fila += usize::from(a.x < guia.x - 0.5 || b.x < guia.x - 0.5);
                    }
                }
                // Três amigos cabem lado a lado na ponte de 2,5 m; no beco, só em fila.
                assert!(em_fila > 0 || gargalo > 2.0, "{laco:?}: passaram lado a lado por um gargalo de {gargalo} m");
                // Do outro lado, cada um de volta ao seu lugar.
                let [guia, a, b] = trilha[trilha.len() - 1];
                for (k, eu) in [a, b].into_iter().enumerate() {
                    let lugar = laco.lugar(k as u8 + 1);
                    let devia = guia + Vec2::new(-lugar.y, lugar.x);
                    assert!(eu.distance(devia) < 0.15, "{laco:?}: depois do gargalo de {gargalo} m, o {k} ficou a {} m do seu lugar", eu.distance(devia));
                }
            }
        }
    }

    #[test]
    fn ninguem_atravessa_entre_mae_e_filho_de_maos_dadas() {
        let feitio = marcha::feitio(Tipo::Operario);
        // Vinte passantes vêm de frente, um de cada vez, cada um mirando um ponto diferente do par.
        for k in 0..20 {
            let mira = -0.6 + 0.085 * k as f32;
            let de = Laco::MaeEFilho.lugar(1);
            let mut mae = Vizinho { chave: 1, em: Vec2::ZERO, vel: Vec2::new(1.1, 0.0), raio: RAIO, vez: marcha::vez(Tipo::Mulher), grupo: 1 };
            let mut filho = Vizinho { chave: 2, em: Vec2::new(-de.y, de.x), vel: mae.vel, raio: RAIO, vez: marcha::vez(Tipo::Menino), grupo: 1 };
            let mut outro = Vizinho { chave: 3, em: Vec2::new(9.0, mira), vel: Vec2::new(-1.3, 0.0), raio: RAIO, vez: marcha::vez(Tipo::Operario), grupo: 0 };
            let mut grade = GradeDeGente::default();
            let mut memoria = (0i8, 0.0f32);
            let mut cruzou = false;
            for quadro in 0..(9.0 / DT) as usize {
                let agora = quadro as f32 * DT;
                grade.limpar();
                grade.por(mae);
                grade.por(filho);
                // O par é um corpo só para quem vem de frente.
                grade.por(meio(&mae, &filho));
                grade.por(outro);
                let quer = Vec2::new(-1.3, 0.0);
                let lembra = if agora < memoria.1 { memoria.0 } else { 0 };
                let desvio = marcha::desviar(&outro, quer, &grade, lembra);
                if desvio.escolha != 0 && lembra == 0 {
                    memoria = (desvio.escolha, agora + 1.0);
                }
                outro.vel = marcha::andar(outro.vel, quer, &desvio, &feitio, DT);
                outro.em += outro.vel * DT;
                // A mãe segue em frente, o filho no lugar dele: quem tem de sair é o outro.
                mae.em += mae.vel * DT;
                filho.em = posto(Laco::MaeEFilho, 1, mae.em, Vec2::X, |_| true);
                // Entre os dois: dentro da faixa que vai de um ao outro, na hora em que passa por eles.
                let (baixo, cima) = (mae.em.y.min(filho.em.y), mae.em.y.max(filho.em.y));
                if (outro.em.x - (mae.em.x + filho.em.x) / 2.0).abs() < 0.25 {
                    cruzou = true;
                    assert!(outro.em.y < baixo - 0.2 || outro.em.y > cima + 0.2, "mirando {mira}: passou pelo meio, em y = {} (eles em {baixo} e {cima})", outro.em.y);
                }
            }
            assert!(cruzou, "mirando {mira}: nem chegou a cruzar com eles");
        }
    }

    #[test]
    fn conhecer_e_dos_dois_e_nao_muda() {
        let (mut pares, mut conhecem) = (0, 0);
        for a in 0..60 {
            for b in (a + 1)..60 {
                let (x, y) = (a as f32 * 0.104 + 0.01, b as f32 * 0.104 + 0.01);
                assert_eq!(conhecidos(x, y, false), conhecidos(y, x, false));
                pares += 1;
                conhecem += usize::from(conhecidos(x, y, false));
            }
        }
        let parte = conhecem as f32 / pares as f32;
        assert!((0.10..0.25).contains(&parte), "{parte} dos pares se conhecem");
        // O operário se descobre diante da senhora; ela mal responde. Entre homens, um toque na aba.
        assert_eq!(saudacao(Tipo::Operario, Tipo::Senhora).0, "tira o chapéu");
        assert_eq!(saudacao(Tipo::Senhora, Tipo::Operario), ("ajeita o chapéu", false));
        assert_eq!(saudacao(Tipo::Estudante, Tipo::Operario).0, "ajeita o chapéu");
        for (gesto, _) in [saudacao(Tipo::Mulher, Tipo::Velho), saudacao(Tipo::Velho, Tipo::Mulher), saudacao(Tipo::Guarda, Tipo::Menino)] {
            assert!(crate::povo::gestos::GESTOS.iter().any(|g| g.nome == gesto), "não existe o gesto {gesto}");
        }
    }
}

/// O par visto por quem vem de frente: um corpo só, do tamanho do vão entre os dois.
pub fn meio(a: &crate::povo::marcha::Vizinho, b: &crate::povo::marcha::Vizinho) -> crate::povo::marcha::Vizinho {
    crate::povo::marcha::Vizinho { chave: u32::MAX - 4096 - a.chave.min(b.chave) % 4096, em: (a.em + b.em) / 2.0, vel: a.vel, raio: a.em.distance(b.em) / 2.0, vez: a.vez.max(b.vez), grupo: a.grupo }
}
