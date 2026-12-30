//! O esqueleto de uma pessoa e o cálculo da pose: sem animação gravada, cada quadro sai de
//! contas. As pernas são resolvidas por cinemática inversa, de modo que o pé de apoio fica
//! parado no chão enquanto o corpo passa por cima dele, e a bacia sobe e desce o que as
//! pernas permitem. Nada aqui depende do motor: são só ossos, ângulos e posições.
//!
//! Espaço do modelo: +Y para cima, +Z para a frente, +X para a esquerda de quem anda.

use std::f32::consts::{PI, TAU};

use bevy::math::{Affine3A, Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use crate::mundo::malha::suave;
use crate::povo::gestos::Ancora;
use crate::povo::jeito::Jeito;

pub const MAX_ELOS: usize = 64;

/// Um nó do arquivo: nome, pai e posição de repouso em relação ao pai.
#[derive(Clone, Debug, Default)]
pub struct No {
    pub nome: String,
    pub pai: Option<usize>,
    pub local: Transform,
}

/// O que cada osso faz na pose. Os lados: 0 esquerda (+X), 1 direita.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Papel {
    /// Vai aonde o pai o leva.
    Levado,
    Pelve,
    /// Fração do caminho entre a bacia e o peito.
    Espinha(f32),
    /// Fração do caminho entre o peito e a cabeça.
    Pescoco(f32),
    Cabeca,
    Braco(usize),
    Antebraco(usize),
    Coxa(usize),
    Canela(usize),
    Pe(usize),
    Dedos(usize),
    Mao(usize),
}

#[derive(Clone, Debug)]
pub struct Elo {
    /// Índice do nó no arquivo.
    pub no: usize,
    /// Posição do pai nesta lista (os pais vêm antes).
    pai: Option<usize>,
    local: Transform,
    /// Escala acumulada do pai (uniforme).
    esc: f32,
    /// Rotação de repouso no espaço do modelo.
    rot: Quat,
    pub papel: Papel,
    /// Para onde o osso aponta, no referencial dele (até o próximo osso do membro).
    eixo: Vec3,
    /// Eixo da dobradiça do joelho, no referencial da coxa.
    dobra: Vec3,
}

/// Ossos que participam da pose, com tudo o que se mede uma vez só no repouso.
#[derive(Clone, Debug)]
pub struct Esqueleto {
    pub elos: Vec<Elo>,
    /// Gira o arquivo para o modelo olhar para +Z.
    pub acerto: Quat,
    coxa: [f32; 2],
    canela: [f32; 2],
    quadril: [Vec3; 2],
    tornozelo: [Vec3; 2],
    /// Do tornozelo à junta dos dedos, na horizontal, e quanto o tornozelo fica acima dela.
    pe: f32,
    peito_do_pe: f32,
    pub altura: f32,
    /// Ombros no repouso e os comprimentos do braço e do antebraço.
    ombro: [Vec3; 2],
    braco: [f32; 2],
    antebraco: [f32; 2],
    /// Nós das mãos e da cabeça no arquivo.
    pub maos: [usize; 2],
    pub cabeca: usize,
}

/// O que se pede ao corpo num instante.
#[derive(Clone, Debug)]
pub struct Pose {
    /// Giro da bacia em relação ao repouso, e quanto ela se desloca.
    pub pelve: Quat,
    pub desloca: Vec3,
    pub peito: Quat,
    pub cabeca: Quat,
    /// Direções do braço e do antebraço, medidas a partir do peito.
    pub braco: [Vec3; 2],
    pub antebraco: [Vec3; 2],
    pub tornozelo: [Vec3; 2],
    pub pe: [Quat; 2],
    pub dedos: [Quat; 2],
    /// Giro pedido a cada mão em relação ao repouso (no referencial do modelo) e quanto ele
    /// vale, de 0 a 1. Sem pedido, a mão vai como o antebraço a leva.
    pub mao: [Option<(Quat, f32)>; 2],
}

/// O que a pessoa está fazendo, em números.
#[derive(Clone, Copy, Debug, Default)]
pub struct Animo {
    pub rapidez: f32,
    /// Passadas completas já dadas; a parte fracionária é o ponto do ciclo (0 = calcanhar esquerdo no chão).
    pub ciclo: f32,
    pub tempo: f32,
    pub semente: f32,
    /// Levou um encontrão e tenta não cair.
    pub tonto: bool,
    pub falando: bool,
    /// Para onde vira a cabeça (positivo: esquerda) e quanto a inclina.
    pub olhar: f32,
    pub aceno: f32,
    /// Vai sentado (o cocheiro na boleia); `rapidez` e `ciclo` são os do coche.
    pub sentado: bool,
    /// Marca passo sem sair do lugar, de 0 a 1: os pés sobem e não avançam.
    pub no_lugar: f32,
    /// A mão direita vai conferir o bolso do casaco, de 0 a 1.
    pub bolso: f32,
    /// Quanto acelera para a frente, em m/s²: o tronco tomba ao arrancar e volta ao frear.
    pub impeto: f32,
    /// Quanto vira, em rad/s (positivo: para a esquerda): o corpo se inclina para dentro da curva.
    pub curva: f32,
    /// O que falta a cada pé de apoio para ficar onde pisou no mundo: (para o lado, giro, para a
    /// frente), no referencial do modelo. Quem não prende os pés deixa zero.
    pub preso: [Vec3; 2],
    /// De longe o passo vai sem as variações de um passo para o outro.
    pub simples: bool,
    /// O jeito de corpo de quem anda (`jeito.rs`). O neutro deixa a pose como ela é.
    pub jeito: Jeito,
    /// Agachado, de 0 a 1: a bacia desce e os joelhos dobram sozinhos.
    pub agacha: f32,
    /// No ar, de 0 a 1: as pernas se recolhem um pouco.
    pub no_ar: f32,
}

fn limpo(nome: &str) -> String {
    let nome = nome.rsplit(':').next().unwrap_or(nome);
    nome.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

fn achar(nomes: &[String], bases: &[&str]) -> Option<usize> {
    bases.iter().find_map(|base| nomes.iter().position(|n| n == base))
}

fn achar_par(nomes: &[String], bases: &[&str]) -> Option<[usize; 2]> {
    let lado = |base: &str, curto: &str, longo: &str| {
        let formas = [format!("{base}{curto}"), format!("{curto}{base}"), format!("{longo}{base}"), format!("{base}{longo}")];
        formas.iter().find_map(|f| nomes.iter().position(|n| n == f))
    };
    bases.iter().find_map(|base| Some([lado(base, "l", "left")?, lado(base, "r", "right")?]))
}

fn mistura(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Quase o menor dos valores, sem bico na troca de um para outro: média que pesa quase tudo no
/// menor. Vale o menor quando todos empatam e fica no máximo 0,28/k acima dele.
fn quase_o_menor(valores: &[f32], k: f32) -> f32 {
    let menor = valores.iter().copied().fold(f32::MAX, f32::min);
    let (soma, peso) = valores.iter().fold((0.0, 0.0), |(soma, peso), v| {
        let p = (-k * (v - menor)).exp();
        (soma + p * v, peso + p)
    });
    soma / peso
}

/// O passo de agora em números.
struct Andar {
    perna: f32,
    /// De 0 (parado) a 1 (andando), e de 0 (anda) a 1 (corre).
    anda: f32,
    corre: f32,
    passada: f32,
    /// Fração do ciclo com o pé no chão.
    apoio: f32,
}

/// Leva o osso a apontar para `alvo` com o menor giro possível a partir de onde o pai o deixou.
fn mirar(levado: Quat, eixo: Vec3, alvo: Vec3) -> Quat {
    let atual = (levado * eixo).normalize_or(Vec3::NEG_Y);
    Quat::from_rotation_arc(atual, alvo.normalize_or(atual)) * levado
}

/// Gira em torno do próprio osso até a dobradiça ficar no plano em que o membro dobra.
fn torcer(rot: Quat, osso: Vec3, dobra_local: Vec3, dobra: Vec3) -> Quat {
    let chato = |v: Vec3| (v - osso * v.dot(osso)).normalize_or_zero();
    let (de, para) = (chato(rot * dobra_local), chato(dobra));
    if de == Vec3::ZERO || para == Vec3::ZERO || de.dot(para) < -0.9 { rot } else { Quat::from_rotation_arc(de, para) * rot }
}

/// Perna de dois ossos: dado o quadril e onde o tornozelo deve estar, devolve as direções
/// da coxa e da canela e o eixo do joelho. O joelho dobra para o lado de `frente`.
fn perna(quadril: Vec3, alvo: Vec3, coxa: f32, canela: f32, frente: Vec3) -> (Vec3, Vec3, Vec3) {
    let v = alvo - quadril;
    let d = v.length().clamp((coxa - canela).abs() + 1e-3, (coxa + canela) * 0.9995);
    let n = v.normalize_or(Vec3::NEG_Y);
    let cos = ((coxa * coxa + d * d - canela * canela) / (2.0 * coxa * d)).clamp(-1.0, 1.0);
    let sen = (1.0 - cos * cos).sqrt();
    let f = (frente - n * frente.dot(n)).normalize_or(Vec3::Z);
    let joelho = quadril + (n * cos + f * sen) * coxa;
    let pe = quadril + n * d;
    ((joelho - quadril) / coxa, (pe - joelho).normalize_or(n), f.cross(n).normalize_or(Vec3::X))
}

/// Ângulo do pé, de bico para cima, quando o calcanhar chega.
const CHEGADA: f32 = 0.30;
/// Parte do apoio em que o pé está à frente do quadril: a perna de trás estica mais.
const ADIANTE: f32 = 0.37;
/// Fração do apoio em que o calcanhar começa a subir.
const SOBE: f32 = 0.60;
/// Até onde a junta dos dedos dobra; daí em diante o pé gira sobre a ponta dos dedos.
const DOBRA: f32 = 0.8;

/// As medidas do pé que o rolamento usa.
#[derive(Clone, Copy, Debug)]
pub struct Sola {
    /// Do tornozelo à junta dos dedos, na horizontal.
    pub ponta: f32,
    /// Quanto o tornozelo fica acima da junta dos dedos.
    pub alto: f32,
}

impl Sola {
    /// O ponto do calcanhar que toca o chão: quanto fica atrás e abaixo do tornozelo.
    pub fn calcanhar(self) -> (f32, f32) {
        (0.35 * self.ponta, self.alto + 0.02)
    }

    /// Comprimento dos dedos, da junta à ponta.
    pub fn dedos(self) -> f32 {
        0.45 * self.ponta
    }

    /// Quanto o tornozelo se desloca (para a frente, para cima) com o pé de bico para cima `a`,
    /// girando sobre o calcanhar, que não sai do lugar.
    fn chegar(self, a: f32) -> (f32, f32) {
        let (tras, baixo) = self.calcanhar();
        (-tras * (1.0 - a.cos()) - baixo * a.sin(), tras * a.sin() - baixo * (1.0 - a.cos()))
    }

    /// Quanto os dedos giram com o pé inclinado `g` de bico para baixo: nada enquanto a junta
    /// dobra, quase tudo depois que ela trava. Sem quina na passagem.
    pub fn dedos_em(g: f32) -> f32 {
        let x = (g - DOBRA).max(0.0);
        x * x / (x + 0.15)
    }

    /// Quanto o tornozelo avança e sobe com o pé inclinado `g` de bico para baixo: gira sobre a
    /// junta dos dedos e, quando ela trava, sobre a ponta deles.
    fn rolar(self, g: f32) -> (f32, f32) {
        let t = Self::dedos_em(g);
        (self.ponta * (1.0 - g.cos()) + self.alto * g.sin() + self.dedos() * (1.0 - t.cos()), self.ponta * g.sin() - self.alto * (1.0 - g.cos()) + self.dedos() * t.sin())
    }

    /// Derivada de [`Sola::rolar`] em relação a `g`.
    fn rolando(self, g: f32) -> (f32, f32) {
        let x = (g - DOBRA).max(0.0);
        let (t, dt) = (Self::dedos_em(g), x * (x + 0.3) / (x + 0.15).powi(2));
        (self.ponta * g.sin() + self.alto * g.cos() + self.dedos() * t.sin() * dt, self.ponta * g.cos() - self.alto * g.sin() + self.dedos() * t.cos() * dt)
    }
}

/// Curva que sai de `p0` com velocidade `v0` e chega a `p1` com `v1`, para `s` de 0 a 1.
fn hermite(p0: f32, v0: f32, p1: f32, v1: f32, s: f32) -> f32 {
    let (s2, s3) = (s * s, s * s * s);
    (2.0 * s3 - 3.0 * s2 + 1.0) * p0 + (s3 - 2.0 * s2 + s) * v0 + (-2.0 * s3 + 3.0 * s2) * p1 + (s3 - s2) * v1
}

/// Onde está o tornozelo ao longo de uma passada. `u` é a fração do ciclo desde que o
/// calcanhar tocou o chão. Devolve (avanço em relação ao quadril, altura, inclinação do pé:
/// positiva com o bico para baixo).
///
/// O pé rola como o de uma pessoa: chega de calcanhar e deita girando sobre ele; fica chapado
/// e recua exatamente o que o corpo avança; depois o calcanhar sobe, cada vez mais depressa,
/// com o pé girando sobre a junta dos dedos e por fim sobre a ponta deles. Em cada trecho o
/// ponto de apoio não sai do lugar. No balanço a curva sai e chega com a posição e a
/// velocidade do apoio: não há tranco nas trocas.
pub fn pisada(u: f32, passada: f32, apoio: f32, erguer: f32, impulso: f32, sola: Sola) -> (f32, f32, f32) {
    let frente = passada * apoio * ADIANTE;
    // Rapidez com que o pé gira no instante em que deixa o chão, por unidade de ciclo.
    let giro = 2.0 * impulso / (apoio * (1.0 - SOBE));
    if u < apoio {
        let t = u / apoio;
        let chega = CHEGADA * (1.0 - suave(0.0, 0.14, t));
        let r = ((t - SOBE) / (1.0 - SOBE)).clamp(0.0, 1.0);
        let gira = impulso * r * r;
        let ((az, ay), (bz, by)) = (sola.chegar(chega), sola.rolar(gira));
        (frente - u * passada + az + bz, ay + by, gira - chega)
    } else {
        let dura = 1.0 - apoio;
        let s = (u - apoio) / dura;
        let ((z0, y0), (dz0, dy0)) = (sola.rolar(impulso), sola.rolando(impulso));
        let (vz, vy) = (dz0 * giro * dura - passada * dura, dy0 * giro * dura);
        let (z1, y1) = sola.chegar(CHEGADA);
        let z = hermite(frente - apoio * passada + z0, vz, frente + z1, -passada * dura, s);
        // Sobe com a velocidade com que saiu do chão e desce cedo: no fim do balanço o pé vem rente.
        let y = (y0 + (vy + 3.0 * y0) * s) * (1.0 - s).powi(3) + y1 * s * s * (3.0 - 2.0 * s) + erguer * (PI * s).sin().powi(2);
        (z, y, hermite(impulso, 0.42 * giro * dura, -CHEGADA, 0.0, (s / 0.7).min(1.0)))
    }
}

/// Desvio lento de um passo para o outro, entre -1 e 1. Um passo largo costuma vir depois de
/// outro largo: sorteio puro a cada passo pareceria tremor. Sai da semente da pessoa e do
/// número do passo, e por isso se repete com a mesma semente.
pub fn desvio_do_passo(semente: f32, passo: i32) -> f32 {
    let sorteio = |n: i32| ((n as f32 * 12.9898 + semente * 78.233).sin() * 43758.547).fract();
    let (mut soma, mut peso) = (0.0, 1.0);
    for k in 0..5 {
        soma += peso * sorteio(passo - k);
        peso *= 0.7;
    }
    (soma * 0.42).clamp(-1.0, 1.0)
}

/// Quanto avança num ciclo completo (dois passos) quem tem essa perna e vai a essa rapidez.
pub fn passada_de(perna: f32, rapidez: f32) -> f32 {
    perna * (0.9 + 1.55 * rapidez / (9.81 * perna).sqrt())
}

/// Pendurado para baixo, aberto `abre` para fora e levado `frente` para diante.
fn membro(lado: f32, abre: f32, frente: f32) -> Vec3 {
    Vec3::new(lado * abre.sin(), -abre.cos() * frente.cos(), abre.cos() * frente.sin()).normalize()
}

/// Onde cada nó está no repouso, no referencial do modelo.
pub fn repouso(nos: &[No], ordem: &[usize]) -> Vec<Affine3A> {
    let mut mundo = vec![Affine3A::IDENTITY; nos.len()];
    for &i in ordem {
        let local = nos[i].local.compute_affine();
        mundo[i] = nos[i].pai.map_or(local, |p| mundo[p] * local);
    }
    mundo
}

/// Um osso de dedo e o eixo, no referencial dele, em que se fecha.
pub struct Falange {
    pub no: usize,
    pub eixo: Vec3,
    pub polegar: bool,
}

/// Para onde a mão aponta no repouso, de que lado fica a palma e como os dedos se fecham.
pub struct Mao {
    pub ao_longo: Vec3,
    pub atraves: Vec3,
    pub palma: Vec3,
    pub falanges: Vec<Falange>,
}

impl Mao {
    /// `s` é o lado: 0 esquerda, 1 direita. `None` se os dedos não têm nome reconhecível.
    pub fn nova(nos: &[No], mundo: &[Affine3A], mao: usize, s: usize) -> Option<Self> {
        let onde = |i: usize| Vec3::from(mundo[i].translation);
        let chama = |i: usize, parte: &str| nos[i].nome.to_lowercase().contains(parte);
        let da_mao = |i: usize| std::iter::successors(nos[i].pai, |&p| nos[p].pai).any(|p| p == mao);
        let primeira = |parte: &str| (0..nos.len()).find(|&i| nos[i].pai == Some(mao) && chama(i, parte));
        let (medio, indicador, minimo) = (primeira("middle")?, primeira("index")?, primeira("pinky")?);
        let lado = if s == 0 { 1.0 } else { -1.0 };
        let ao_longo = (onde(medio) - onde(mao)).normalize_or(Vec3::NEG_Y);
        let atraves = (onde(indicador) - onde(minimo)).normalize_or(Vec3::Z);
        let palma = ao_longo.cross(atraves).normalize_or(Vec3::X) * lado;
        let falanges = (0..nos.len())
            .filter(|&i| da_mao(i))
            .map(|no| {
                let (_, rot, _) = mundo[no].to_scale_rotation_translation();
                let polegar = chama(no, "thumb");
                // O polegar fecha de través, por cima dos outros dedos.
                let eixo = rot.inverse() * if polegar { ao_longo * lado } else { ao_longo.cross(palma) };
                Falange { no, eixo, polegar }
            })
            .collect();
        Some(Self { ao_longo, atraves, palma, falanges })
    }
}

/// A mão em descanso não é espalmada: os dedos caem curvados, o mínimo mais que o indicador.
/// Devolve a rotação local de cada osso de dedo; não custa nada por quadro.
pub fn maos_soltas(nos: &[No], ordem: &[usize], maos: [usize; 2]) -> Vec<(usize, Quat)> {
    let mundo = repouso(nos, ordem);
    let mut soltas = Vec::new();
    for (s, &mao) in maos.iter().enumerate() {
        for f in Mao::nova(nos, &mundo, mao, s).into_iter().flat_map(|m| m.falanges) {
            let nome = nos[f.no].nome.to_lowercase();
            let angulo = match () {
                _ if f.polegar => 0.10,
                _ if nome.contains("index") => 0.24,
                _ if nome.contains("middle") => 0.32,
                _ if nome.contains("ring") => 0.38,
                _ => 0.43,
            };
            soltas.push((f.no, nos[f.no].local.rotation * Quat::from_axis_angle(f.eixo, angulo)));
        }
    }
    soltas
}

impl Esqueleto {
    pub fn novo(nos: &[No]) -> Result<Self, String> {
        let n = nos.len();
        // Pais antes dos filhos, seja qual for a ordem do arquivo.
        let mut fundo = vec![0usize; n];
        for (i, f) in fundo.iter_mut().enumerate() {
            let mut atual = nos[i].pai;
            while let Some(p) = atual {
                *f += 1;
                if *f > n {
                    return Err("a hierarquia dos ossos dá voltas".into());
                }
                atual = nos.get(p).ok_or("osso com pai inexistente")?.pai;
            }
        }
        let mut ordem: Vec<usize> = (0..n).collect();
        ordem.sort_by_key(|&i| fundo[i]);
        let mut mundo = vec![Affine3A::IDENTITY; n];
        for &i in &ordem {
            let local = nos[i].local.compute_affine();
            mundo[i] = nos[i].pai.map_or(local, |p| mundo[p] * local);
        }

        let nomes: Vec<String> = nos.iter().map(|n| limpo(&n.nome)).collect();
        let falta = |o: &str| format!("esqueleto sem {o}");
        let pelve = achar(&nomes, &["pelvis", "hips", "hip", "root"]).ok_or(falta("bacia"))?;
        let cabeca = achar(&nomes, &["head"]).ok_or(falta("cabeça"))?;
        let mut braco = achar_par(&nomes, &["upperarm", "upperarm01", "uparm", "arm"]).ok_or(falta("braços"))?;
        let mut antebraco = achar_par(&nomes, &["lowerarm", "lowerarm01", "forearm"]).ok_or(falta("antebraços"))?;
        let mut mao = achar_par(&nomes, &["hand", "wrist"]).ok_or(falta("mãos"))?;
        let mut coxa = achar_par(&nomes, &["thigh", "upperleg", "upperleg01", "upleg"]).ok_or(falta("coxas"))?;
        let mut canela = achar_par(&nomes, &["calf", "lowerleg", "lowerleg01", "shin", "leg"]).ok_or(falta("canelas"))?;
        let mut pe = achar_par(&nomes, &["foot"]).ok_or(falta("pés"))?;
        let mut dedos = achar_par(&nomes, &["ball", "toe", "toebase", "toes", "toe11"]);

        // O arquivo pode olhar para qualquer dos dois lados: a ponta do pé diz qual é a frente.
        let onde = |m: &[Affine3A], i: usize| Vec3::from(m[i].translation);
        let para_frente = dedos.map_or(1.0, |d| onde(&mundo, d[0]).z - onde(&mundo, pe[0]).z + onde(&mundo, d[1]).z - onde(&mundo, pe[1]).z);
        let acerto = if para_frente < 0.0 { Quat::from_rotation_y(PI) } else { Quat::IDENTITY };
        for m in &mut mundo {
            *m = Affine3A::from_quat(acerto) * *m;
        }
        let pos = |i: usize| onde(&mundo, i);
        // Esquerda é o lado de +X, chame o arquivo como chamar.
        if pos(coxa[0]).x < pos(coxa[1]).x {
            for par in [&mut braco, &mut antebraco, &mut mao, &mut coxa, &mut canela, &mut pe] {
                par.swap(0, 1);
            }
            if let Some(d) = &mut dedos {
                d.swap(0, 1);
            }
        }

        let ancestral = |a: usize, mut de: usize| {
            while let Some(p) = nos[de].pai {
                if p == a {
                    return true;
                }
                de = p;
            }
            false
        };
        if !ancestral(pelve, cabeca) {
            return Err("a cabeça não está presa à bacia".into());
        }
        let mut papel = vec![Papel::Levado; n];
        // Da bacia à cabeça: primeiro a espinha, até onde os braços se prendem; depois o pescoço.
        let mut coluna = Vec::new();
        let mut atual = nos[cabeca].pai;
        while let Some(p) = atual.filter(|&p| p != pelve) {
            coluna.push(p);
            atual = nos[p].pai;
        }
        coluna.reverse();
        let peito = coluna.iter().rposition(|&c| ancestral(c, braco[0])).unwrap_or(coluna.len().saturating_sub(1));
        for (j, &osso) in coluna.iter().enumerate() {
            papel[osso] = if j <= peito {
                Papel::Espinha((j + 1) as f32 / (peito + 1) as f32)
            } else {
                Papel::Pescoco((j - peito) as f32 / (coluna.len() - peito) as f32)
            };
        }
        papel[pelve] = Papel::Pelve;
        papel[cabeca] = Papel::Cabeca;
        let mut aponta = vec![None; n];
        for s in 0..2 {
            for (osso, p, proximo) in [
                (braco[s], Papel::Braco(s), Some(antebraco[s])),
                (antebraco[s], Papel::Antebraco(s), Some(mao[s])),
                (coxa[s], Papel::Coxa(s), Some(canela[s])),
                (canela[s], Papel::Canela(s), Some(pe[s])),
                (pe[s], Papel::Pe(s), None),
                (mao[s], Papel::Mao(s), None),
            ] {
                papel[osso] = p;
                aponta[osso] = proximo;
            }
            if let Some(d) = dedos {
                papel[d[s]] = Papel::Dedos(s);
            }
        }

        let mut dentro = vec![false; n];
        for i in (0..n).filter(|&i| papel[i] != Papel::Levado) {
            let mut atual = Some(i);
            while let Some(k) = atual.filter(|&k| !dentro[k]) {
                dentro[k] = true;
                atual = nos[k].pai;
            }
        }
        let mut lugar = vec![usize::MAX; n];
        let mut elos = Vec::new();
        for &i in ordem.iter().filter(|&&i| dentro[i]) {
            let (escala, rot, _) = mundo[i].to_scale_rotation_translation();
            if (escala.x - escala.y).abs() > 1e-3 * escala.x.abs() || (escala.x - escala.z).abs() > 1e-3 * escala.x.abs() {
                return Err(format!("osso {} com escala desigual", nos[i].nome));
            }
            let esc = nos[i].pai.map_or(1.0, |p| mundo[p].to_scale_rotation_translation().0.x);
            let eixo = aponta[i].map_or(Vec3::Y, |a| rot.inverse() * (pos(a) - pos(i)).normalize_or(Vec3::NEG_Y));
            lugar[i] = elos.len();
            elos.push(Elo { no: i, pai: nos[i].pai.map(|p| lugar[p]), local: nos[i].local, esc, rot, papel: papel[i], eixo, dobra: rot.inverse() * Vec3::X });
        }
        if elos.len() > MAX_ELOS {
            return Err(format!("ossos demais na pose: {}", elos.len()));
        }

        let entre = |a: [usize; 2], b: [usize; 2]| [pos(a[0]).distance(pos(b[0])), pos(a[1]).distance(pos(b[1]))];
        let (coxas, canelas) = (entre(coxa, canela), entre(canela, pe));
        if coxas.iter().chain(&canelas).any(|&c| c < 0.05) {
            return Err("pernas sem comprimento".into());
        }
        let ponta = dedos.map_or(0.13, |d| (pos(d[0]) - pos(pe[0])).with_y(0.0).length().max(0.05));
        Ok(Self {
            elos,
            acerto,
            coxa: coxas,
            canela: canelas,
            quadril: [pos(coxa[0]), pos(coxa[1])],
            tornozelo: [pos(pe[0]), pos(pe[1])],
            pe: ponta,
            peito_do_pe: dedos.map_or(0.06, |d| (pos(pe[0]).y - pos(d[0]).y).clamp(0.02, 0.12)),
            altura: pos(cabeca).y,
            ombro: [pos(braco[0]), pos(braco[1])],
            braco: entre(braco, antebraco),
            antebraco: entre(antebraco, mao),
            maos: mao,
            cabeca,
        })
    }

    fn perna(&self) -> f32 {
        (self.coxa[0] + self.canela[0] + self.coxa[1] + self.canela[1]) * 0.5
    }

    /// O que o passo de agora pede, tirado da rapidez.
    fn andar(&self, a: &Animo) -> Andar {
        let corre = suave(2.2, 3.6, a.rapidez);
        // No passeio o pé fica mais tempo no chão; na pressa, menos.
        let apoio = (0.62 - 0.08 * (a.rapidez - 1.3)).clamp(0.57, 0.67);
        Andar { perna: self.perna(), anda: suave(0.08, 0.5, a.rapidez), corre, passada: self.passada(a.rapidez) * a.jeito.passada, apoio: mistura(apoio, 0.36, corre) }
    }

    /// Quanto os pés se afastam da linha do meio, em fração do repouso. A largura muda de um
    /// passo para o outro, e só com o pé no ar.
    fn largura(&self, a: &Animo, m: &Andar, s: usize) -> f32 {
        let base = mistura(1.0, 0.70, m.anda);
        if a.simples {
            return base;
        }
        let passo = a.ciclo + 0.5 * s as f32;
        let (n, u) = (passo.floor() as i32, passo.rem_euclid(1.0));
        let semente = a.semente + s as f32;
        let agora = desvio_do_passo(semente, n);
        let varia = if u < m.apoio { agora } else { mistura(agora, desvio_do_passo(semente, n + 1), suave(m.apoio, 1.0, u)) };
        base * (1.0 + 0.2 * m.anda * varia)
    }

    /// Cada pessoa tem um lado que pisa mais à frente, sempre o mesmo: um passo sai mais longo que o outro.
    fn torto(&self, a: &Animo, lado: f32) -> f32 {
        if a.simples { 0.0 } else { lado * 0.012 * (a.semente * 5.3).sin() }
    }

    /// Onde o pé `s` fica chapado no chão neste ponto do passo (x e z, no referencial do modelo)
    /// e em que fração do balanço vai. `None`: está apoiado, e o ponto não devia sair do lugar no mundo.
    pub fn pegada(&self, a: &Animo, s: usize) -> (Vec2, Option<f32>) {
        let a = &Animo { ciclo: a.jeito.manco(a.ciclo), ..*a };
        let m = self.andar(a);
        let u = (a.ciclo + 0.5 * s as f32).rem_euclid(1.0);
        let lado = if s == 0 { 1.0 } else { -1.0 };
        let r = self.tornozelo[s];
        let z = m.passada * (m.apoio * ADIANTE - u.min(m.apoio)) + self.torto(a, lado);
        (Vec2::new(r.x * self.largura(a, &m, s), r.z + z * m.anda), (u >= m.apoio).then(|| (u - m.apoio) / (1.0 - m.apoio)))
    }

    /// Quanto o corpo avança num ciclo completo (dois passos) a essa rapidez.
    pub fn passada(&self, rapidez: f32) -> f32 {
        passada_de(self.perna(), rapidez)
    }

    /// Comprimento médio das pernas, do quadril ao tornozelo.
    pub fn comprimento_da_perna(&self) -> f32 {
        self.perna()
    }

    /// Altura do assento acima da sola dos pés para quem senta com as canelas a prumo.
    pub fn assento(&self) -> f32 {
        (self.tornozelo[0].y + self.canela[0] + self.tornozelo[1].y + self.canela[1]) * 0.5 - 0.09
    }

    /// Sentado na boleia: coxas para a frente, canelas a prumo, as rédeas nas mãos.
    fn sentada(&self, a: &Animo) -> Pose {
        let calmo = (a.tempo * 0.9 + a.semente).sin();
        // O coche sacode quem vai em cima.
        let sacode = suave(0.2, 1.5, a.rapidez);
        let solavanco = sacode * (TAU * a.ciclo).sin();
        let mut tornozelo = [Vec3::ZERO; 2];
        for s in 0..2 {
            let (q, r) = (self.quadril[s], self.tornozelo[s]);
            tornozelo[s] = Vec3::new(r.x * 1.3, r.y, q.z + self.coxa[s] * 0.96);
        }
        let quadril = (self.quadril[0].y + self.quadril[1].y) * 0.5;
        let desce = self.assento() + 0.09 - quadril + 0.010 * solavanco;
        let respiro = 0.008 * (a.tempo * 1.6 + a.semente).sin();
        let pelve = Quat::from_rotation_x(-0.10);
        let peito = Quat::from_rotation_y(0.03 * calmo) * Quat::from_rotation_x(0.13 + respiro + 0.015 * solavanco);
        let cabeca = Quat::from_rotation_y(a.olhar) * Quat::from_rotation_x(a.aceno + 0.04);
        let mut braco = [Vec3::NEG_Y; 2];
        let mut antebraco = [Vec3::NEG_Y; 2];
        for s in 0..2 {
            let lado = if s == 0 { 1.0 } else { -1.0 };
            // As rédeas pedem as duas mãos à frente, à altura do colo.
            let (mut frente, mut dobra, mut abre) = (0.22 + 0.03 * calmo * lado, 1.12 + 0.05 * solavanco * lado, 0.13);
            if a.falando && s == 1 {
                frente = 0.50 + (a.tempo * 5.5 + a.semente).sin() * 0.22;
                dobra = 1.35 + (a.tempo * 7.0 + a.semente).cos() * 0.3;
                abre = 0.16;
            }
            braco[s] = membro(lado, abre, frente);
            antebraco[s] = membro(lado, abre - 0.16, frente + dobra);
        }
        Pose { pelve, desloca: Vec3::new(0.0, desce, 0.0), peito, cabeca, braco, antebraco, tornozelo, pe: [Quat::IDENTITY; 2], dedos: [Quat::IDENTITY; 2], mao: [None; 2] }
    }

    /// A pose de quem anda, corre, conversa ou cambaleia.
    pub fn postura(&self, a: &Animo) -> Pose {
        if a.sentado {
            return self.sentada(a);
        }
        // Quem manca vive o ciclo torto: passa depressa pela perna que dói.
        let a = &Animo { ciclo: a.jeito.manco(a.ciclo), ..*a };
        let j = a.jeito;
        let m = self.andar(a);
        let Andar { perna, anda, corre, passada, apoio } = m;
        let largo = (passada / (1.6 * perna)).min(1.8);
        let fi = TAU * a.ciclo;
        let calmo = (a.tempo * 0.9 + a.semente).sin();
        let parado = 1.0 - anda;
        let sola = Sola { ponta: self.pe, alto: self.peito_do_pe };

        // A bacia gira com a perna da frente, deixa cair o lado livre logo que o outro pé sai do
        // chão e vai para cima do pé de apoio. Na curva o corpo todo pende para dentro.
        let gira = -0.085 * largo * anda * fi.cos();
        let tomba = 0.06 * anda * (1.0 - corre) * (fi + 0.44).sin() * j.gingado;
        let na_curva = -(0.05 * a.rapidez.min(3.0) * a.curva).clamp(-0.09, 0.09);
        // Quem perdeu o prumo balança devagar, para os lados e para a frente.
        let (oscila, cai) = ((a.tempo * 0.9 + a.semente).sin() * j.oscila, (a.tempo * 0.63 + a.semente * 1.7).sin() * j.oscila);
        let mut pende = (0.025 + 0.02 * a.rapidez.min(2.0)) * anda + 0.20 * corre + (0.02 * a.impeto).clamp(-0.07, 0.09) + j.curva + 0.05 * cai;
        let vai = 0.022 * anda * (1.0 - corre) * (fi - 0.3).sin() * j.gingado + 0.014 * parado * (a.tempo * 0.31 + a.semente).sin() + 0.03 * oscila;
        // Avança mais devagar no alto do passo e mais depressa embaixo.
        let avanca = -0.008 * anda * (1.0 - corre) * (2.0 * (fi - TAU * 0.31)).sin();
        if a.tonto {
            pende = -0.18;
        }

        let mut tornozelo = [Vec3::ZERO; 2];
        let mut pe = [Quat::IDENTITY; 2];
        let mut dedos = [Quat::IDENTITY; 2];
        // Quem anda vai em onda: mais alto com o corpo sobre o pé de apoio, mais baixo na troca
        // de peso, e sempre perto da perna reta. Quem corre vai mais baixo e pula com as pernas.
        let oscila = perna * (0.014 + 0.03 * (a.rapidez - 0.8)).clamp(0.012, 0.07);
        let onda = 0.5 * (1.0 - (2.0 * (fi - TAU * 0.31)).cos());
        let mut tetos = [-0.003 - mistura(0.006 * perna + oscila * onda, 0.039 * perna, corre) * anda; 3];
        for s in 0..2 {
            let lado = if s == 0 { 1.0 } else { -1.0 };
            let passo = a.ciclo + 0.5 * s as f32;
            let u = passo.rem_euclid(1.0);
            // Cada balanço ergue o pé um pouco mais ou um pouco menos que o anterior.
            let varia = if a.simples { 0.0 } else { desvio_do_passo(a.semente + 7.0 + s as f32, (passo - apoio).floor() as i32) };
            // Quem arrasta o pé mal o tira do chão e quase não empurra com a ponta.
            let erguer = perna * (0.03 + 0.215 * corre) * (1.0 + 0.3 * varia) * (1.0 - 0.8 * j.arrasta);
            let (z, y, inclina) = pisada(u, passada, apoio, erguer, mistura(1.3, 0.95, corre) * (1.0 - 0.5 * j.arrasta), sola);
            let (r, preso) = (self.tornozelo[s], a.preso[s]);
            tornozelo[s] = Vec3::new(r.x * self.largura(a, &m, s) + preso.x, r.y + y * anda.max(0.8 * a.no_lugar), r.z + (z + self.torto(a, lado)) * anda + preso.z);
            let abre = Quat::from_rotation_y(preso.y + lado * (0.10 * anda + j.abre_pes));
            pe[s] = abre * Quat::from_rotation_x(inclina * anda);
            // Quando o calcanhar sobe, os dedos continuam deitados no chão até a junta travar.
            dedos[s] = abre * Quat::from_rotation_x((inclina.min(0.0) + Sola::dedos_em(inclina)) * anda);
            // A bacia não pode ficar mais alta do que a perna alcança, contado o que ela gira e tomba.
            let q = self.quadril[s];
            let (qz, qy) = (q.z + avanca - q.x * gira.sin(), q.y + q.x * (tomba + 0.5 * na_curva).sin());
            let alcance = 0.996 * (self.coxa[s] + self.canela[s]);
            let longe = (tornozelo[s].x - q.x - vai).powi(2) + (tornozelo[s].z - qz).powi(2);
            tetos[s] = tornozelo[s].y + (alcance * alcance - longe).max(1e-4).sqrt() - qy;
        }
        // Agachado a bacia desce meia perna e vai um pouco para trás, com os joelhos à frente;
        // no ar as pernas se recolhem.
        let desce = quase_o_menor(&tetos, 150.0) - 0.56 * perna * a.agacha;
        let avanca = avanca - 0.10 * perna * a.agacha;
        for t in &mut tornozelo {
            t.y += 0.07 * perna * a.no_ar;
        }

        let respiro = 0.008 * (a.tempo * 1.6 + a.semente).sin();
        let pelve = Quat::from_rotation_y(gira) * Quat::from_rotation_z(tomba + 0.5 * na_curva) * Quat::from_rotation_x(pende * 0.4);
        // O peito gira ao contrário da bacia e a linha dos ombros pende ao contrário da do quadril.
        // O tronco de quem manca cai para cima da perna que dói enquanto ela apoia.
        let dolorida = if j.manca < 0.0 { a.ciclo } else { a.ciclo + 0.5 }.rem_euclid(1.0);
        let sobre_ela = if j.manca != 0.0 && dolorida < apoio { 0.07 * j.manca * anda * (PI * dolorida / apoio).sin().powi(2) } else { 0.0 };
        let peito = Quat::from_rotation_y(-0.7 * gira + 0.04 * calmo * parado) * Quat::from_rotation_z(na_curva - 0.5 * tomba + sobre_ela - 0.10 * oscila) * Quat::from_rotation_x(pende + respiro);
        // A cabeça não acompanha o giro do peito, e desconta o sobe e desce: quando o corpo sobe, o queixo desce um pouco.
        let cabeca = Quat::from_rotation_y(a.olhar) * Quat::from_rotation_x(a.aceno + 0.25 * pende + 0.03 * anda * (1.0 - corre) * (0.5 - onda) - j.queixo);

        let mut braco = [Vec3::NEG_Y; 2];
        let mut antebraco = [Vec3::NEG_Y; 2];
        // Os braços vão mais para trás do que para a frente, crescem com a pressa e quase param no passo lento.
        let vaivem = (0.26 * anda * (a.rapidez / 1.3).powf(1.4)).min(1.15) * j.balanco;
        let centro = mistura(0.05, -0.087, anda * (1.0 - corre));
        for s in 0..2 {
            let lado = if s == 0 { 1.0 } else { -1.0 };
            // Um braço balança mais que o outro, sempre o mesmo.
            let mais = if a.simples { 1.0 } else { 1.0 + 0.12 * lado * (a.semente * 3.7).sin() };
            // O braço vai à frente junto com a perna do outro lado, um nada atrasado.
            let mut frente = -lado * vaivem * mais * (fi - 0.15).cos() + centro + 0.04 * calmo * lado * parado;
            // O cotovelo é passivo: dobra mais com o braço na frente e chega atrasado.
            // Ombros tensos colam os braços no corpo e dobram os cotovelos; caídos, soltam.
            let mut dobra = mistura(0.20, 0.41, anda) - lado * 0.20 * anda * (vaivem / 0.26).min(1.5) * (fi - 0.56).cos() + 1.1 * corre + 0.18 * j.ombros.max(0.0);
            let mut abre = 0.10 + 0.05 * corre - 0.05 * j.ombros;
            if a.tonto {
                // Braços abertos, batendo no ar para achar o equilíbrio.
                frente = if s == 0 { 1.2 + (a.tempo * 17.0).sin() * 0.5 } else { 0.9 + (a.tempo * 13.0).cos() * 0.5 };
                (dobra, abre) = (0.5 + 0.2 * s as f32, 0.9);
            } else if a.falando {
                // Quem fala traz as mãos um pouco à frente; os gestos vêm de `gestos.rs`.
                frente += 0.10;
                dobra += 0.25;
            }
            braco[s] = membro(lado, abre, frente);
            antebraco[s] = membro(lado, abre - 0.10 - 0.12 * dobra, frente + dobra);
        }

        Pose { pelve, desloca: Vec3::new(vai, desce, avanca), peito, cabeca, braco, antebraco, tornozelo, pe, dedos, mao: [None; 2] }
    }

    /// Onde a pose põe o punho do lado `s`, no referencial do modelo (de frente para +Z).
    pub fn punho(&self, pose: &Pose, s: usize) -> Vec3 {
        self.ombro[s] + pose.desloca + pose.peito * (pose.braco[s] * self.braco[s] + pose.antebraco[s] * self.antebraco[s])
    }

    /// Comprimento do braço do lado `s`, do ombro ao punho: a medida dos gestos.
    pub fn alcance(&self, s: usize) -> f32 {
        self.braco[s] + self.antebraco[s]
    }

    /// Um ponto do corpo em que os gestos se apoiam, no referencial do modelo, para a mão do lado `s`.
    pub fn ancora(&self, pose: &Pose, ancora: Ancora, s: usize) -> Vec3 {
        let meio = (self.ombro[0] + self.ombro[1]) * 0.5 + pose.desloca;
        let braco = self.alcance(s);
        match ancora {
            Ancora::Ombro => self.ombro[s] + pose.desloca,
            // A boca fica um palmo abaixo do alto da cabeça e à frente do pescoço.
            Ancora::Rosto => Vec3::new(0.0, self.altura + 0.04, meio.z + 0.02) + pose.desloca,
            Ancora::Quadril => self.quadril[s] + pose.desloca + Vec3::X * self.quadril[s].x.signum() * 0.07,
            Ancora::Peito => meio + Vec3::new(0.0, -0.30 * braco, 0.20 * braco),
            Ancora::OutraMao => self.punho(pose, 1 - s),
        }
    }

    /// Leva o punho do lado `s` a um ponto, no referencial do modelo. O cotovelo dobra para
    /// baixo e um pouco para fora; ponto fora do alcance fica com o braço esticado até onde dá.
    pub fn alcancar(&self, pose: &mut Pose, s: usize, alvo: Vec3) {
        let ombro = self.ombro[s] + pose.desloca;
        let (a, b) = (self.braco[s], self.antebraco[s]);
        let para = alvo - ombro;
        let d = para.length().clamp((a - b).abs() + 0.01, (a + b) * 0.995);
        let rumo = para.normalize_or(Vec3::Z);
        let cos_ombro = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
        let lado = if s == 0 { 1.0 } else { -1.0 };
        let polo = Vec3::new(lado * 0.55, -1.0, -0.30);
        let fora = (polo - rumo * polo.dot(rumo)).normalize_or(Vec3::NEG_Y);
        let braco = rumo * cos_ombro + fora * (1.0 - cos_ombro * cos_ombro).sqrt();
        let antebraco = (rumo * d - braco * a).normalize_or(rumo);
        let avesso = pose.peito.inverse();
        pose.braco[s] = avesso * braco;
        pose.antebraco[s] = avesso * antebraco;
    }

    /// Leva a mão direita ao bolso do casaco, como quem confere se ainda está tudo lá.
    pub fn mao_ao_bolso(&self, pose: &mut Pose, peso: f32) {
        let alcance = self.braco[1] + self.antebraco[1];
        let bolso = self.ombro[1] + pose.desloca + Vec3::new(self.ombro[1].x.signum() * -0.03, -alcance * 0.72, -0.10);
        let alvo = self.punho(pose, 1).lerp(bolso, peso);
        self.alcancar(pose, 1, alvo);
    }

    /// Estende um braço mostrando um rumo (no referencial do modelo). `peso` vai de 0, braço
    /// como estava, a 1, braço esticado.
    pub fn apontar(&self, pose: &mut Pose, rumo: Vec3, peso: f32) {
        let s = if rumo.x > 0.0 { 0 } else { 1 };
        let esticado = self.ombro[s] + pose.desloca + rumo.normalize_or(Vec3::Z) * (self.braco[s] + self.antebraco[s]) * 0.97;
        let alvo = self.punho(pose, s).lerp(esticado, peso);
        self.alcancar(pose, s, alvo);
    }

    /// Transforma a pose em rotações locais, uma por elo. Devolve também a posição local da bacia.
    pub fn resolver(&self, pose: &Pose, locais: &mut [Quat; MAX_ELOS]) -> Vec3 {
        let mut rot = [Quat::IDENTITY; MAX_ELOS];
        let mut pos = [Vec3::ZERO; MAX_ELOS];
        let mut canela = [Vec3::NEG_Y; 2];
        let mut bacia = Vec3::ZERO;
        for (k, elo) in self.elos.iter().enumerate() {
            let (pr, pp) = elo.pai.map_or((self.acerto, Vec3::ZERO), |p| (rot[p], pos[p]));
            let levado = pr * elo.local.rotation;
            let mut aqui = pp + pr * (elo.local.translation * elo.esc);
            let r = match elo.papel {
                Papel::Levado => levado,
                Papel::Pelve => {
                    aqui += pose.desloca;
                    bacia = elo.local.translation + pr.inverse() * pose.desloca / elo.esc;
                    pose.pelve * elo.rot
                }
                Papel::Espinha(f) => pose.pelve.slerp(pose.peito, f) * elo.rot,
                Papel::Pescoco(f) => pose.peito.slerp(pose.cabeca, f) * elo.rot,
                Papel::Cabeca => pose.cabeca * elo.rot,
                Papel::Braco(s) => mirar(levado, elo.eixo, pose.peito * pose.braco[s]),
                Papel::Antebraco(s) => {
                    let rumo = pose.peito * pose.antebraco[s];
                    let r = mirar(levado, elo.eixo, rumo);
                    // Quem vira a palma gira o antebraço inteiro; só o resto fica para o punho.
                    match (pose.mao[s], self.elos.iter().find(|e| e.papel == Papel::Mao(s))) {
                        (Some((giro, peso)), Some(mao)) => {
                            let pedido = (giro * mao.rot) * (r * mao.local.rotation).inverse();
                            let eixo = rumo.normalize_or(Vec3::Y);
                            let ao_longo = Vec3::new(pedido.x, pedido.y, pedido.z).dot(eixo);
                            let torcao = 2.0 * ao_longo.atan2(pedido.w);
                            let torcao = if torcao > PI { torcao - TAU } else if torcao < -PI { torcao + TAU } else { torcao };
                            Quat::from_axis_angle(eixo, torcao * 0.8 * peso) * r
                        }
                        _ => r,
                    }
                }
                Papel::Coxa(s) => {
                    let para_fora = if s == 0 { 0.10 } else { -0.10 };
                    let (c, t, dobra) = perna(aqui, pose.tornozelo[s], self.coxa[s], self.canela[s], Vec3::new(para_fora, 0.0, 1.0));
                    canela[s] = t;
                    torcer(mirar(levado, elo.eixo, c), c, elo.dobra, dobra)
                }
                Papel::Canela(s) => mirar(levado, elo.eixo, canela[s]),
                Papel::Pe(s) => pose.pe[s] * elo.rot,
                Papel::Dedos(s) => pose.dedos[s] * elo.rot,
                Papel::Mao(s) => pose.mao[s].map_or(levado, |(giro, peso)| levado.slerp(giro * elo.rot, peso)),
            };
            rot[k] = r;
            pos[k] = aqui;
            locais[k] = (pr.inverse() * r).normalize();
        }
        bacia
    }
}

#[cfg(test)]
pub mod testes {
    use super::*;

    /// Boneco de palitos em T, com os nomes de um esqueleto de jogo e alguns ossos já girados no repouso.
    pub fn boneco() -> Vec<No> {
        let mut nos = Vec::new();
        let mut osso = |nome: &str, pai: Option<usize>, em: Vec3, giro: Quat| {
            nos.push(No { nome: nome.into(), pai, local: Transform::from_translation(em).with_rotation(giro) });
            nos.len() - 1
        };
        let raiz = osso("Root", None, Vec3::ZERO, Quat::IDENTITY);
        let pelve = osso("pelvis", Some(raiz), Vec3::new(0.0, 0.95, 0.0), Quat::IDENTITY);
        let e1 = osso("spine_01", Some(pelve), Vec3::new(0.0, 0.10, 0.0), Quat::IDENTITY);
        let e2 = osso("spine_02", Some(e1), Vec3::new(0.0, 0.15, 0.0), Quat::IDENTITY);
        let e3 = osso("spine_03", Some(e2), Vec3::new(0.0, 0.15, 0.0), Quat::IDENTITY);
        let pescoco = osso("neck_01", Some(e3), Vec3::new(0.0, 0.20, 0.0), Quat::IDENTITY);
        osso("head", Some(pescoco), Vec3::new(0.0, 0.10, 0.0), Quat::IDENTITY);
        for (sufixo, lado) in [("l", 1.0), ("r", -1.0)] {
            let clavicula = osso(&format!("clavicle_{sufixo}"), Some(e3), Vec3::new(0.05 * lado, 0.15, 0.0), Quat::IDENTITY);
            // Como nos arquivos do Blender: o osso aponta ao longo do próprio eixo Y.
            let deitado = Quat::from_rotation_z(-lado * PI / 2.0);
            let braco = osso(&format!("upperarm_{sufixo}"), Some(clavicula), Vec3::new(0.13 * lado, 0.0, 0.0), deitado);
            let antebraco = osso(&format!("lowerarm_{sufixo}"), Some(braco), Vec3::new(0.0, 0.28, 0.0), Quat::IDENTITY);
            osso(&format!("hand_{sufixo}"), Some(antebraco), Vec3::new(0.0, 0.26, 0.0), Quat::IDENTITY);
            let virado = Quat::from_rotation_x(PI);
            let coxa = osso(&format!("thigh_{sufixo}"), Some(pelve), Vec3::new(0.09 * lado, -0.05, 0.0), virado);
            let canela = osso(&format!("calf_{sufixo}"), Some(coxa), Vec3::new(0.0, 0.42, 0.0), Quat::IDENTITY);
            let pe = osso(&format!("foot_{sufixo}"), Some(canela), Vec3::new(0.0, 0.40, 0.0), Quat::IDENTITY);
            // No referencial virado do pé: 6 cm para baixo e 13 para a frente.
            osso(&format!("ball_{sufixo}"), Some(pe), Vec3::new(0.0, 0.06, -0.13), Quat::IDENTITY);
        }
        nos
    }

    /// Posições no espaço do modelo depois de aplicada a pose.
    fn armar(e: &Esqueleto, pose: &Pose) -> Vec<(Quat, Vec3)> {
        let mut locais = [Quat::IDENTITY; MAX_ELOS];
        let bacia = e.resolver(pose, &mut locais);
        let mut mundo: Vec<(Quat, Vec3)> = Vec::new();
        for (k, elo) in e.elos.iter().enumerate() {
            let (pr, pp) = elo.pai.map_or((e.acerto, Vec3::ZERO), |p| mundo[p]);
            let t = if elo.papel == Papel::Pelve { bacia } else { elo.local.translation };
            mundo.push((pr * locais[k], pp + pr * t));
        }
        mundo
    }

    fn elo(e: &Esqueleto, papel: Papel) -> usize {
        e.elos.iter().position(|x| x.papel == papel).unwrap()
    }

    #[test]
    fn acha_os_ossos_e_os_lados() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        assert!(e.quadril[0].x > 0.0 && e.quadril[1].x < 0.0, "esquerda é +X");
        assert!((e.coxa[0] - 0.42).abs() < 1e-4 && (e.canela[1] - 0.40).abs() < 1e-4);
        assert!((e.pe - 0.13).abs() < 1e-4);
        assert_eq!(e.acerto, Quat::IDENTITY);
        let espinhas = e.elos.iter().filter(|x| matches!(x.papel, Papel::Espinha(_))).count();
        let pescocos = e.elos.iter().filter(|x| matches!(x.papel, Papel::Pescoco(_))).count();
        assert_eq!((espinhas, pescocos), (3, 1));
    }

    #[test]
    fn modelo_de_costas_e_virado_para_a_frente() {
        let mut nos = boneco();
        nos[0].local.rotation = Quat::from_rotation_y(PI);
        let e = Esqueleto::novo(&nos).unwrap();
        assert!(e.acerto.angle_between(Quat::from_rotation_y(PI)) < 1e-3);
        assert!(e.quadril[0].x > 0.0, "o lado esquerdo continua em +X depois do acerto");
    }

    #[test]
    fn o_tornozelo_chega_aonde_se_pede_e_o_joelho_dobra_para_a_frente() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let mut pose = e.postura(&Animo::default());
        pose.desloca = Vec3::new(0.0, -0.05, 0.0);
        pose.tornozelo = [Vec3::new(0.08, 0.20, 0.30), Vec3::new(-0.08, 0.08, -0.25)];
        let mundo = armar(&e, &pose);
        for s in 0..2 {
            let (coxa, canela, pe) = (elo(&e, Papel::Coxa(s)), elo(&e, Papel::Canela(s)), elo(&e, Papel::Pe(s)));
            assert!(mundo[pe].1.distance(pose.tornozelo[s]) < 2e-3, "pé {s} em {:?}", mundo[pe].1);
            let meio = (mundo[coxa].1 + mundo[pe].1) * 0.5;
            assert!(mundo[canela].1.z > meio.z + 0.02, "joelho {s} dobrou para trás");
        }
    }

    #[test]
    fn parado_fica_como_no_repouso_com_os_bracos_caidos() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let pose = e.postura(&Animo::default());
        assert!(pose.desloca.y <= 0.0 && pose.desloca.y > -0.03, "bacia desceu {}", pose.desloca.y);
        let mundo = armar(&e, &pose);
        for s in 0..2 {
            let pe = elo(&e, Papel::Pe(s));
            assert!(mundo[pe].1.distance(e.tornozelo[s]) < 4e-3);
            let (braco, antebraco) = (elo(&e, Papel::Braco(s)), elo(&e, Papel::Antebraco(s)));
            let caido = (mundo[antebraco].1 - mundo[braco].1).normalize();
            assert!(caido.y < -0.95, "braço {s} aponta para {caido:?}");
        }
        // A cabeça continua em cima do pescoço, olhando para a frente.
        let cabeca = elo(&e, Papel::Cabeca);
        assert!((mundo[cabeca].0 * Vec3::Z).z > 0.99);
    }

    #[test]
    fn a_mao_chega_aonde_se_pede() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let mut pose = e.postura(&Animo::default());
        for s in 0..2 {
            let lado = if s == 0 { 1.0 } else { -1.0 };
            let alvo = Vec3::new(lado * 0.18, e.altura - 0.25, 0.32);
            e.alcancar(&mut pose, s, alvo);
            assert!(e.punho(&pose, s).distance(alvo) < 0.01, "lado {s}: {:?}", e.punho(&pose, s));
            // O cotovelo fica abaixo da linha do ombro ao punho.
            let cotovelo = e.ombro[s] + pose.desloca + pose.peito * pose.braco[s] * e.braco[s];
            assert!(cotovelo.y < (e.ombro[s].y + alvo.y) * 0.5, "lado {s}: cotovelo em {cotovelo:?}");
        }
        // Longe demais: o braço estica na direção do alvo e não inventa comprimento.
        let longe = Vec3::new(0.0, e.altura, 5.0);
        e.alcancar(&mut pose, 1, longe);
        assert!(e.punho(&pose, 1).distance(e.ombro[1]) <= e.braco[1] + e.antebraco[1] + 0.02);
    }

    #[test]
    fn sentado_dobra_os_joelhos_e_leva_as_maos_a_frente() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let pose = e.postura(&Animo { sentado: true, ..Default::default() });
        assert!(pose.desloca.y < -0.3, "a bacia desceu só {}", pose.desloca.y);
        let mundo = armar(&e, &pose);
        for s in 0..2 {
            let (coxa, canela, pe) = (elo(&e, Papel::Coxa(s)), elo(&e, Papel::Canela(s)), elo(&e, Papel::Pe(s)));
            assert!(mundo[pe].1.distance(pose.tornozelo[s]) < 4e-3, "pé {s} em {:?}", mundo[pe].1);
            // Coxa deitada (o joelho à altura do quadril, bem à frente dele), canela a prumo.
            let (quadril, joelho) = (mundo[coxa].1, mundo[canela].1);
            assert!(joelho.z - quadril.z > 0.3 && (joelho.y - quadril.y).abs() < 0.12, "coxa {s}: {quadril:?} -> {joelho:?}");
            let antebraco = elo(&e, Papel::Antebraco(s));
            let mao = mundo[antebraco].1 + mundo[antebraco].0 * e.elos[antebraco].eixo * 0.26;
            assert!(mao.z > 0.2 && mao.y > quadril.y, "mão {s} em {mao:?}");
        }
        // O assento fica onde `assento` diz: é por ele que o corpo é posto na boleia.
        let bacia = mundo[elo(&e, Papel::Coxa(0))].1.y;
        assert!((bacia - 0.09 - e.assento()).abs() < 0.03, "quadril a {bacia}, assento a {}", e.assento());
    }

    #[test]
    fn o_pe_de_apoio_nao_escorrega() {
        let (passada, apoio, impulso) = (1.4, 0.63, 1.3);
        let sola = Sola { ponta: 0.13, alto: 0.06 };
        let passo = |u: f32| pisada(u, passada, apoio, 0.03, impulso, sola);
        // Um ponto do pé (à frente e acima do tornozelo, com o pé chapado) levado pela inclinação.
        let ponto = |p: (f32, f32, f32), (a, b): (f32, f32)| (p.0 + a * p.2.cos() + b * p.2.sin(), p.1 - a * p.2.sin() + b * p.2.cos());
        let (tras, baixo) = sola.calcanhar();
        let junta = (sola.ponta, -sola.alto);
        let bico = |p: (f32, f32, f32)| {
            let (j, d) = (ponto(p, junta), p.2.min(0.0) + Sola::dedos_em(p.2));
            (j.0 + sola.dedos() * d.cos(), j.1 - sola.dedos() * d.sin())
        };
        // Em que ponto o pé se apoia: 0 calcanhar, 1 chapado, 2 junta dos dedos, 3 ponta, 4 no ar.
        let trecho = |u: f32, p: (f32, f32, f32)| match u / apoio {
            t if t < 0.14 => 0,
            t if t < SOBE => 1,
            t if t < 1.0 => if p.2 < DOBRA { 2 } else { 3 },
            _ => 4,
        };
        let n = 4000;
        let (mut antes, mut u_antes) = (passo(0.0), 0.0);
        for i in 1..=n {
            let u = (i as f32 / n as f32).min(0.9999);
            let agora = passo(u);
            // Sem saltos em nenhum ponto do ciclo.
            assert!((agora.0 - antes.0).abs() < 0.003 && (agora.1 - antes.1).abs() < 0.002 && (agora.2 - antes.2).abs() < 0.012, "salto em u={u}");
            // O ponto que apoia recua exatamente o que o corpo avança, e não sobe nem desce.
            if trecho(u, agora) == trecho(u_antes, antes) {
                let (a, b) = match trecho(u, agora) {
                    0 => (ponto(antes, (-tras, -baixo)), ponto(agora, (-tras, -baixo))),
                    1 => (ponto(antes, (0.0, 0.0)), ponto(agora, (0.0, 0.0))),
                    2 => (ponto(antes, junta), ponto(agora, junta)),
                    3 => (bico(antes), bico(agora)),
                    _ => ((0.0, 0.0), (-(u - u_antes) * passada, 0.0)),
                };
                assert!((a.0 - b.0 - (u - u_antes) * passada).abs() < 1.5e-4 && (a.1 - b.1).abs() < 1.5e-4, "o apoio escorregou em u={u}: {a:?} -> {b:?}");
            }
            // Nada do pé abaixo do chão: nem o calcanhar, nem a junta, nem a ponta dos dedos.
            let fundo = (ponto(agora, (-tras, -baixo)).1 + baixo).min(ponto(agora, junta).1 + sola.alto).min(bico(agora).1 + sola.alto);
            assert!(fundo > -0.003, "o pé furou o chão {fundo} em u={u}");
            (antes, u_antes) = (agora, u);
        }
        let (fim, comeco) = (passo(0.9999), passo(0.0));
        assert!((fim.0 - comeco.0).abs() < 0.003 && (fim.1 - comeco.1).abs() < 0.002 && (fim.2 - comeco.2).abs() < 0.01);
    }

    /// Joelho, coxa e bacia ao longo de um ciclo, medidos no boneco já armado.
    fn medir(e: &Esqueleto, rapidez: f32) -> Vec<(f32, f32, f32)> {
        (0..200)
            .map(|i| {
                let animo = Animo { rapidez, ciclo: i as f32 / 200.0, simples: true, ..Default::default() };
                let pose = e.postura(&animo);
                let mundo = armar(e, &pose);
                for s in 0..2 {
                    let pe = elo(e, Papel::Pe(s));
                    assert!(mundo[pe].1.distance(pose.tornozelo[s]) < 4e-3, "a {rapidez} m/s o pé {s} não alcança no ciclo {}", animo.ciclo);
                }
                let (q, j, t) = (mundo[elo(e, Papel::Coxa(0))].1, mundo[elo(e, Papel::Canela(0))].1, mundo[elo(e, Papel::Pe(0))].1);
                let (coxa, canela) = (j - q, t - j);
                (coxa.angle_between(canela).to_degrees(), coxa.z.atan2(-coxa.y).to_degrees(), pose.desloca.y)
            })
            .collect()
    }

    #[test]
    fn andando_os_pes_alcancam_o_chao_e_a_bacia_vai_em_onda() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        for (rapidez, sobe_e_desce) in [(0.8, 0.012..0.032), (1.3, 0.028..0.05), (1.8, 0.045..0.07)] {
            let ciclo = medir(&e, rapidez);
            let (alto, baixo) = ciclo.iter().fold((f32::MIN, f32::MAX), |(a, b), p| (a.max(p.2), b.min(p.2)));
            assert!(sobe_e_desce.contains(&(alto - baixo)), "a {rapidez} m/s a bacia sobe e desce {} m", alto - baixo);
            for (a, b) in ciclo.iter().zip(ciclo.iter().cycle().skip(1)) {
                assert!((a.2 - b.2).abs() < 0.0045, "a bacia deu um tranco a {rapidez} m/s");
                assert!((a.0 - b.0).abs() < 5.0, "o joelho deu um tranco a {rapidez} m/s: {} -> {}", a.0, b.0);
            }
            // Mais alta com o corpo sobre o pé de apoio (31 e 81% do ciclo), mais baixa na troca de peso.
            let em = |f: f32| ciclo[(f * 200.0) as usize];
            assert!(em(0.31).2 > em(0.04).2 + 0.01 && em(0.81).2 > em(0.54).2 + 0.01, "a onda da bacia está fora de fase a {rapidez} m/s");
        }
    }

    #[test]
    fn quem_anda_nao_vai_agachado() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        for rapidez in [0.8, 1.3, 1.8] {
            let ciclo = medir(&e, rapidez);
            let em = |f: f32| ciclo[(f * 200.0) as usize];
            let pico = |de: f32, ate: f32| ciclo[(de * 200.0) as usize..(ate * 200.0) as usize].iter().map(|p| p.0).fold(0.0, f32::max);
            // Com o corpo sobre o pé a perna vai quase reta. O andar antigo passava de 30 graus aqui.
            assert!((3.0..15.0).contains(&em(0.40).0), "a {rapidez} m/s o joelho vai a {} graus aos 40%", em(0.40).0);
            assert!((3.0..16.0).contains(&em(0.30).0), "a {rapidez} m/s o joelho vai a {} graus aos 30%", em(0.30).0);
            // Cede ao receber o peso e dobra de verdade para trazer o pé.
            assert!((10.0..32.0).contains(&pico(0.04, 0.26)), "a {rapidez} m/s o joelho cede {} graus ao receber o peso", pico(0.04, 0.26));
            assert!((38.0..70.0).contains(&pico(0.60, 0.90)), "a {rapidez} m/s o joelho dobra {} graus no balanço", pico(0.60, 0.90));
            // Nunca trava: perto de reta a cinemática inversa treme.
            assert!(ciclo.iter().all(|p| p.0 > 2.5), "o joelho travou a {rapidez} m/s");
        }
        // A coxa vai para trás no fim do apoio e para a frente ao pisar.
        let ciclo = medir(&e, 1.3);
        assert!(ciclo[100].1 < -7.0 && ciclo[0].1 > 15.0, "coxa a {} graus aos 50% e a {} ao pisar", ciclo[100].1, ciclo[0].1);
    }

    #[test]
    fn a_cabeca_fica_parada_e_os_bracos_vao_mais_para_tras() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let (mut frente, mut tras) = (0.0f32, 0.0f32);
        for i in 0..100 {
            let pose = e.postura(&Animo { rapidez: 1.3, ciclo: i as f32 / 100.0, simples: true, ..Default::default() });
            // Não vira com o peito nem pende com os ombros; só o queixo desconta o sobe e desce.
            let nariz = pose.cabeca * Vec3::Z;
            assert!(nariz.x.abs() < 1e-4 && (pose.cabeca * Vec3::Y).x.abs() < 1e-4, "a cabeça gira com o corpo");
            assert!(nariz.y.asin().to_degrees().abs() < 1.8, "a cabeça acena {} graus", nariz.y.asin().to_degrees());
            let rumo = pose.braco[0];
            let angulo = rumo.z.atan2(-rumo.y).to_degrees();
            (frente, tras) = (frente.max(angulo), tras.max(-angulo));
        }
        assert!(tras > frente + 5.0 && (22.0..40.0).contains(&(frente + tras)), "braço {frente} graus à frente e {tras} atrás");
    }

    #[test]
    fn o_jeito_muda_o_corpo_e_o_neutro_nao() {
        use crate::povo::gente::Tipo;
        let e = Esqueleto::novo(&boneco()).unwrap();
        let pose = |jeito: Jeito, ciclo: f32| e.postura(&Animo { rapidez: 1.0, ciclo, tempo: 3.0, simples: true, jeito, ..Default::default() });
        let neutra = pose(Jeito::NEUTRO, 0.3);
        // O velho vai curvado, de queixo baixo, e levanta menos o pé.
        let velho = Jeito::do_tipo(Tipo::Velho);
        let curvo = pose(velho, 0.3);
        let frente = |p: &Pose| (p.peito * Vec3::Y).z;
        assert!(frente(&curvo) > frente(&neutra) + 0.15, "tronco do velho {} e o neutro {}", frente(&curvo), frente(&neutra));
        // No meio do balanço, acima da altura de repouso do tornozelo.
        let repouso = pose(Jeito::NEUTRO, 0.3).tornozelo[0].y;
        let pe_no_ar = |j: Jeito| pose(j, 0.84).tornozelo[0].y - repouso;
        assert!(pe_no_ar(velho) < 0.85 * pe_no_ar(Jeito::NEUTRO), "o velho ergue o pé {} m e o neutro {}", pe_no_ar(velho), pe_no_ar(Jeito::NEUTRO));
        // O guarda vai de queixo alto; o operário balança mais os braços que a senhora.
        let nariz = |p: &Pose| (p.cabeca * Vec3::Z).y;
        assert!(nariz(&pose(Jeito::do_tipo(Tipo::Guarda), 0.3)) > nariz(&neutra) + 0.05);
        let braco = |j: Jeito| (0..50).map(|k| pose(j, k as f32 / 50.0).braco[0].z).fold(f32::MIN, f32::max);
        assert!(braco(Jeito::do_tipo(Tipo::Operario)) > braco(Jeito::do_tipo(Tipo::Senhora)) + 0.05);
        // Com qualquer jeito a perna alcança o chão e a bacia não dá tranco.
        for tipo in [Tipo::Operario, Tipo::Mercador, Tipo::Estudante, Tipo::Guarda, Tipo::Mulher, Tipo::Senhora, Tipo::Velho, Tipo::Menino] {
            let jeito = Jeito::do_tipo(tipo).variado(2.1);
            let mut antes: Option<f32> = None;
            for k in 0..=200 {
                let p = pose(jeito, k as f32 / 200.0);
                let mundo = armar(&e, &p);
                for s in 0..2 {
                    assert!(mundo[elo(&e, Papel::Pe(s))].1.distance(p.tornozelo[s]) < 5e-3, "{tipo:?}: o pé {s} não alcança no ciclo {}", k as f32 / 200.0);
                }
                assert!(antes.is_none_or(|a| (a - p.desloca.y).abs() < 0.006), "{tipo:?}: a bacia deu um tranco");
                antes = Some(p.desloca.y);
            }
        }
    }

    #[test]
    fn o_desvio_do_passo_e_lento_e_se_repete() {
        let serie: Vec<f32> = (0..400).map(|n| desvio_do_passo(3.7, n)).collect();
        assert_eq!(serie[17], desvio_do_passo(3.7, 17));
        assert!(serie.iter().all(|v| v.abs() <= 1.0));
        let media = serie.iter().sum::<f32>() / 400.0;
        // Um passo se parece com o anterior mais do que com um qualquer.
        let vizinhos = serie.windows(2).map(|p| (p[0] - media) * (p[1] - media)).sum::<f32>();
        let todos = serie.iter().map(|v| (v - media).powi(2)).sum::<f32>();
        assert!(vizinhos / todos > 0.4, "passos vizinhos pouco parecidos: {}", vizinhos / todos);
        assert!(todos / 400.0 > 0.02, "quase não varia");
    }
}
