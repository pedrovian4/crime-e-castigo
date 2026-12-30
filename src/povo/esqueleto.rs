//! O esqueleto de uma pessoa e o cálculo da pose: sem animação gravada, cada quadro sai de
//! contas. As pernas são resolvidas por cinemática inversa, de modo que o pé de apoio fica
//! parado no chão enquanto o corpo passa por cima dele, e a bacia sobe e desce o que as
//! pernas permitem. Nada aqui depende do motor: são só ossos, ângulos e posições.
//!
//! Espaço do modelo: +Y para cima, +Z para a frente, +X para a esquerda de quem anda.

use std::f32::consts::{PI, TAU};

use bevy::math::{Affine3A, Quat, Vec3};
use bevy::transform::components::Transform;

use crate::mundo::malha::suave;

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
    /// Do tornozelo à ponta do pé, no chão.
    pe: f32,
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

/// O menor dos valores, mas sem bico na troca de um para outro.
fn minimo_suave(valores: &[f32], k: f32) -> f32 {
    let menor = valores.iter().copied().fold(f32::MAX, f32::min);
    menor - valores.iter().map(|v| (-k * (v - menor)).exp()).sum::<f32>().ln() / k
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

/// Onde está o tornozelo ao longo de uma passada. `u` é a fração do ciclo desde que o
/// calcanhar tocou o chão. Devolve (avanço em relação ao quadril, altura, inclinação do pé:
/// positiva com o bico para baixo). Com o pé chapado no chão, ele recua exatamente o que o
/// corpo avança; no fim do apoio o calcanhar sobe e o pé gira sobre a ponta, que não sai do lugar.
pub fn pisada(u: f32, passada: f32, apoio: f32, erguer: f32, impulso: f32, pe: f32) -> (f32, f32, f32) {
    /// Ângulo do pé, de bico para cima, quando o calcanhar chega.
    const CHEGADA: f32 = 0.22;
    /// Parte do apoio em que o pé está à frente do quadril: a perna de trás estica mais.
    const ADIANTE: f32 = 0.42;
    let frente = passada * apoio * ADIANTE;
    if u < apoio {
        let chega = 1.0 - suave(0.0, 0.14, u / apoio);
        let gira = impulso * suave(0.66, 1.0, u / apoio);
        (frente - u * passada + pe * (1.0 - gira.cos()), pe * gira.sin(), gira - CHEGADA * chega)
    } else {
        let s = (u - apoio) / (1.0 - apoio);
        // Curva de Hermite que sai e chega com a velocidade do chão: sem tranco nas trocas.
        let saida = frente - apoio * passada + pe * (1.0 - impulso.cos());
        let m = -passada * (1.0 - apoio);
        let (s2, s3) = (s * s, s * s * s);
        let z = (2.0 * s3 - 3.0 * s2 + 1.0) * saida + (s3 - 2.0 * s2 + s) * m + (-2.0 * s3 + 3.0 * s2) * frente + (s3 - s2) * m;
        let alto = pe * impulso.sin() * (1.0 - suave(0.0, 0.5, s)) + erguer * (PI * s).sin().powi(2);
        (z, alto, mistura(impulso, -CHEGADA, suave(0.0, 0.7, s)))
    }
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
        let perna = self.perna();
        let anda = suave(0.08, 0.5, a.rapidez);
        let corre = suave(2.2, 3.6, a.rapidez);
        let passada = self.passada(a.rapidez);
        let apoio = mistura(0.63, 0.36, corre);
        let largo = (passada / (1.6 * perna)).min(1.8);
        let fi = TAU * a.ciclo;
        let calmo = (a.tempo * 0.9 + a.semente).sin();
        let parado = 1.0 - anda;

        // A bacia gira com as pernas, pende para o lado do pé de apoio e deixa cair o outro quadril.
        let balanco = (fi - 0.3).sin();
        let gira = -0.085 * largo * anda * fi.cos();
        let tomba = 0.035 * anda * (1.0 - corre) * balanco;
        let mut pende = (0.025 + 0.02 * a.rapidez.min(2.0)) * anda + 0.20 * corre;
        let vai = 0.022 * anda * (1.0 - corre) * balanco + 0.014 * parado * (a.tempo * 0.31 + a.semente).sin();
        if a.tonto {
            pende = -0.18;
        }

        let mut tornozelo = [Vec3::ZERO; 2];
        let mut pe = [Quat::IDENTITY; 2];
        let mut dedos = [Quat::IDENTITY; 2];
        // Quem anda vai um pouco mais baixo do que quem está em pé: o joelho de apoio nunca trava.
        let mut tetos = [-0.004 - 0.039 * perna * anda; 3];
        for s in 0..2 {
            let lado = if s == 0 { 1.0 } else { -1.0 };
            let u = (a.ciclo + 0.5 * s as f32).rem_euclid(1.0);
            let (z, y, inclina) = pisada(u, passada, apoio, perna * (0.075 + 0.17 * corre), 0.95, self.pe);
            let r = self.tornozelo[s];
            tornozelo[s] = Vec3::new(r.x * mistura(1.0, 0.74, anda), r.y + y * anda.max(0.8 * a.no_lugar), r.z + z * anda);
            let abre = Quat::from_rotation_y(lado * 0.07 * anda);
            pe[s] = abre * Quat::from_rotation_x(inclina * anda);
            // Quando o calcanhar sobe, os dedos continuam deitados no chão.
            dedos[s] = abre * Quat::from_rotation_x(inclina.min(0.0) * anda);
            // A bacia não pode ficar mais alta do que a perna alcança.
            let q = self.quadril[s];
            let alcance = 0.99 * (self.coxa[s] + self.canela[s]);
            let longe = (tornozelo[s].x - q.x - vai).powi(2) + (tornozelo[s].z - q.z).powi(2);
            tetos[s] = tornozelo[s].y + (alcance * alcance - longe).max(1e-4).sqrt() - q.y;
        }
        let desce = minimo_suave(&tetos, 70.0);

        let respiro = 0.008 * (a.tempo * 1.6 + a.semente).sin();
        let pelve = Quat::from_rotation_y(gira) * Quat::from_rotation_z(tomba) * Quat::from_rotation_x(pende * 0.4);
        let peito = Quat::from_rotation_y(-0.7 * gira + 0.04 * calmo * parado) * Quat::from_rotation_z(-0.5 * tomba) * Quat::from_rotation_x(pende + respiro);
        let cabeca = Quat::from_rotation_y(a.olhar) * Quat::from_rotation_x(a.aceno + 0.25 * pende);

        let mut braco = [Vec3::NEG_Y; 2];
        let mut antebraco = [Vec3::NEG_Y; 2];
        let vaivem = 0.34 * largo * anda * (1.0 + 0.8 * corre);
        for s in 0..2 {
            let lado = if s == 0 { 1.0 } else { -1.0 };
            // O braço vai à frente junto com a perna do outro lado.
            let mut frente = -lado * vaivem * fi.cos() + 0.05 + 0.04 * calmo * lado * parado;
            let mut dobra = 0.20 + 0.22 * anda + 1.1 * corre + 0.45 * frente.max(0.0);
            let mut abre = 0.10 + 0.05 * corre;
            if a.tonto {
                // Braços abertos, batendo no ar para achar o equilíbrio.
                frente = if s == 0 { 1.2 + (a.tempo * 17.0).sin() * 0.5 } else { 0.9 + (a.tempo * 13.0).cos() * 0.5 };
                (dobra, abre) = (0.5 + 0.2 * s as f32, 0.9);
            } else if a.falando {
                // Quem fala gesticula com a mão direita.
                if s == 1 {
                    frente = 0.50 + (a.tempo * 5.5 + a.semente).sin() * 0.22;
                    dobra = 1.35 + (a.tempo * 7.0 + a.semente).cos() * 0.3;
                    abre = 0.16;
                } else {
                    dobra = 0.5;
                }
            }
            braco[s] = membro(lado, abre, frente);
            antebraco[s] = membro(lado, abre - 0.10 - 0.12 * dobra, frente + dobra);
        }

        Pose { pelve, desloca: Vec3::new(vai, desce, 0.0), peito, cabeca, braco, antebraco, tornozelo, pe, dedos, mao: [None; 2] }
    }

    /// Onde a pose põe o punho do lado `s`, no referencial do modelo (de frente para +Z).
    pub fn punho(&self, pose: &Pose, s: usize) -> Vec3 {
        self.ombro[s] + pose.desloca + pose.peito * (pose.braco[s] * self.braco[s] + pose.antebraco[s] * self.antebraco[s])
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
        let (passada, apoio, impulso, pe) = (1.4, 0.63, 0.95, 0.13);
        let passo = |u: f32| pisada(u, passada, apoio, 0.07, impulso, pe);
        let mut antes = passo(0.0);
        for i in 1..=2000 {
            let u = i as f32 / 2000.0;
            let agora = passo(u.min(0.9999));
            // Sem saltos em nenhum ponto do ciclo, nem na volta ao começo.
            assert!((agora.0 - antes.0).abs() < 0.004 && (agora.1 - antes.1).abs() < 0.003 && (agora.2 - antes.2).abs() < 0.02, "salto em u={u}");
            if u < apoio * 0.66 {
                assert!((antes.0 - agora.0 - passada / 2000.0).abs() < 1e-4, "escorregou em u={u}");
            } else if u < apoio {
                // Com o calcanhar no ar, quem fica parada no chão é a ponta do pé.
                let ponta = |p: (f32, f32, f32)| p.0 + pe * p.2.cos();
                assert!((ponta(antes) - ponta(agora) - passada / 2000.0).abs() < 1e-4, "a ponta do pé escorregou em u={u}");
            }
            assert!(agora.1 >= -1e-5);
            antes = agora;
        }
        let (fim, comeco) = (passo(0.9999), passo(0.0));
        assert!((fim.0 - comeco.0).abs() < 0.003 && (fim.2 - comeco.2).abs() < 0.01);
    }

    #[test]
    fn andando_os_pes_alcancam_o_chao_e_a_bacia_quase_nao_pula() {
        let e = Esqueleto::novo(&boneco()).unwrap();
        let (mut alto, mut baixo) = (f32::MIN, f32::MAX);
        let mut antes: Option<f32> = None;
        for i in 0..200 {
            let animo = Animo { rapidez: 1.3, ciclo: i as f32 / 200.0, ..Default::default() };
            let pose = e.postura(&animo);
            let mundo = armar(&e, &pose);
            for s in 0..2 {
                let pe = elo(&e, Papel::Pe(s));
                assert!(mundo[pe].1.distance(pose.tornozelo[s]) < 4e-3, "o pé {s} não alcança no ciclo {}", animo.ciclo);
            }
            (alto, baixo) = (alto.max(pose.desloca.y), baixo.min(pose.desloca.y));
            if let Some(a) = antes {
                assert!((pose.desloca.y - a).abs() < 0.006, "a bacia deu um tranco no ciclo {}", animo.ciclo);
            }
            antes = Some(pose.desloca.y);
        }
        assert!(alto - baixo > 0.01 && alto - baixo < 0.09, "sobe e desce de {} m", alto - baixo);
    }
}
