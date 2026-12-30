//! Cenas de rua: a cidade continua interessante quando o jogador não faz nada. Um bêbado é
//! posto para fora, um menino leva uma maçã, um velho cai, uma freguesa regateia.
//!
//! Cada cena é um roteiro de `assets/cenas.ron` representado por gente que já estava ali. O
//! diretor escolhe quando e com quem; quem representa volta ao que fazia assim que a cena
//! acaba, ou é interrompida.

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    config::Config,
    interface::entrada::Intencao,
    jogo::{
        conversa::Conversa,
        eventos::Historia,
        jogador::Jogador,
        vida::{Dicas, Fala, Fase, Fim, Som, Susto, Vida},
    },
    mundo::mapa::Sorte,
    povo::{
        gente::Tipo,
        gestos,
        memoria::{Feito, Lembranca},
        multidao::{Estado, Pessoa, contato},
    },
};

#[derive(Deserialize, Debug, Clone)]
pub struct Roteiro {
    pub id: String,
    pub papeis: Vec<Papel>,
    #[serde(default = "junto_padrao")]
    pub junto: f32,
    pub atos: Vec<Ato>,
    #[serde(default)]
    pub curiosos: u8,
    #[serde(default)]
    pub ajuda: Option<Ajuda>,
    #[serde(default = "descanso_padrao")]
    pub descanso: f32,
    #[serde(default)]
    pub corriqueira: bool,
}

fn junto_padrao() -> f32 {
    8.0
}

fn descanso_padrao() -> f32 {
    1200.0
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct Papel {
    /// Vazio: qualquer um.
    #[serde(default)]
    pub tipos: Vec<Tipo>,
    /// Quem vende atrás de uma banca.
    #[serde(default)]
    pub posto: bool,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Ato {
    pub t: f32,
    pub quem: usize,
    pub faz: Faz,
}

#[derive(Deserialize, Debug, Clone)]
pub enum Faz {
    Encara(usize),
    Diz(Vec<String>),
    Gesto(String),
    Empurra(usize),
    VaiA(usize, f32),
    Foge(usize),
    Cai,
    Embora,
}

/// O que o jogador pode fazer junto de um dos papéis.
#[derive(Deserialize, Debug, Clone)]
pub struct Ajuda {
    pub papel: usize,
    pub dica: String,
    pub feito: String,
    #[serde(default)]
    pub consciencia: f32,
    #[serde(default)]
    pub copeques: i32,
    pub diz: Vec<String>,
}

#[derive(Resource, Deserialize, Debug)]
pub struct Roteiros {
    pub cenas: Vec<Roteiro>,
}

impl Roteiro {
    /// Quanto dura: o último ato, e um instante para ele assentar.
    pub fn dura(&self) -> f32 {
        self.atos.last().map_or(0.0, |ato| ato.t) + 1.5
    }
}

impl Roteiros {
    pub fn ler(texto: &str) -> Result<Self, String> {
        let roteiros: Self = ron::from_str(texto).map_err(|e| format!("cenas.ron: {e}"))?;
        for cena in &roteiros.cenas {
            let erro = |falta: String| Err(format!("cenas.ron: {}: {falta}", cena.id));
            let papeis = cena.papeis.len();
            if papeis == 0 || cena.atos.is_empty() {
                return erro("sem papéis ou sem atos".into());
            }
            if cena.atos.windows(2).any(|par| par[1].t < par[0].t) {
                return erro("atos fora de ordem".into());
            }
            for ato in &cena.atos {
                let alvo = match &ato.faz {
                    Faz::Encara(alvo) | Faz::Empurra(alvo) | Faz::VaiA(alvo, _) | Faz::Foge(alvo) => *alvo,
                    Faz::Diz(falas) if falas.iter().any(String::is_empty) || falas.is_empty() => return erro(format!("fala vazia aos {} s", ato.t)),
                    Faz::Gesto(nome) if gestos::indice(nome).is_none() => return erro(format!("não existe o gesto \"{nome}\"")),
                    _ => 0,
                };
                if ato.quem >= papeis || alvo >= papeis {
                    return erro(format!("o ato aos {} s fala de um papel que não existe", ato.t));
                }
            }
            // Todo mundo tem de ser devolvido à rua: o último ato de cada papel é ir embora.
            for papel in 0..papeis {
                if !matches!(cena.atos.iter().rev().find(|ato| ato.quem == papel).map(|ato| &ato.faz), Some(Faz::Embora)) {
                    return erro(format!("o papel {papel} não termina indo embora"));
                }
            }
            if let Some(ajuda) = &cena.ajuda {
                if ajuda.papel >= papeis || Feito::de_nome(&ajuda.feito).is_none() || ajuda.diz.is_empty() {
                    return erro("a ajuda fala de um papel ou de um feito que não existe".into());
                }
            }
        }
        Ok(roteiros)
    }
}

/// Quem representa: onde está cada papel, e como mexer nele. No jogo é a consulta de gente;
/// nos testes, uma lista.
pub trait Atores {
    fn onde(&self, papel: usize) -> Option<Vec2>;
    fn mexer(&mut self, papel: usize, f: &mut dyn FnMut(&mut Pessoa));
}

/// O que cada ator fazia antes: é para lá que ele volta.
#[derive(Clone, Copy, Debug)]
struct Antes {
    base: Estado,
    casa: Vec2,
    foco: Vec2,
}

/// Uma cena em curso.
#[derive(Debug)]
pub struct EmCena {
    pub roteiro: usize,
    pub numero: u32,
    pub atores: Vec<Entity>,
    /// O relógio da cena: anda com o tempo, mas espera quem ainda caminha até a sua marca.
    relogio: f32,
    ultimo: f32,
    /// Quem está a caminho, e até quando se espera por ele.
    espera: Option<(usize, f32)>,
    proximo: usize,
    antes: Vec<Antes>,
    /// Quanto dura, no relógio da cena. Encurta se o jogador se mete.
    dura: f32,
    pub centro: Vec2,
    curiosos: u8,
    ajudada: bool,
}

/// Devolve alguém ao que fazia.
fn soltar(p: &mut Pessoa, antes: &Antes, agora: f32) {
    (p.base, p.casa, p.foco, p.em_cena) = (antes.base, antes.casa, antes.foco, None);
    match p.estado {
        // Quem está reagindo termina logo e volta sozinho (`multidao::contato`).
        Estado::Atendendo | Estado::Advertindo | Estado::Brigando => (p.ate, p.depois) = (p.ate.min(agora + 0.3), p.repouso()),
        Estado::Fugindo => (p.ate, p.depois) = (p.ate.min(agora + 2.0), p.repouso()),
        Estado::Cambaleando => p.depois = p.repouso(),
        _ => p.estado = p.repouso(),
    }
    if p.base == Estado::Posto {
        p.foco = p.casa + p.vitrine;
    }
}

impl EmCena {
    pub fn comecar(roteiro: usize, def: &Roteiro, numero: u32, atores_em_cena: Vec<Entity>, agora: f32, atores: &mut dyn Atores) -> Self {
        let mut antes = Vec::new();
        for papel in 0..def.papeis.len() {
            atores.mexer(papel, &mut |p| {
                antes.push(Antes { base: p.base, casa: p.casa, foco: p.foco });
                p.em_cena = Some(numero);
            });
        }
        let centro = atores.onde(0).unwrap_or_default();
        Self { roteiro, numero, atores: atores_em_cena, relogio: 0.0, ultimo: agora, espera: None, proximo: 0, antes, dura: def.dura(), centro, curiosos: 0, ajudada: false }
    }

    pub fn acabou(&self) -> bool {
        self.relogio >= self.dura
    }

    /// Faz os atos que já venceram. Devolve o que cada papel disse.
    pub fn avancar(&mut self, def: &Roteiro, agora: f32, atores: &mut dyn Atores, sorte: &mut Sorte) -> Vec<(usize, String)> {
        let mut falas = Vec::new();
        let numero = self.numero;
        let passou = (agora - self.ultimo).max(0.0);
        self.ultimo = agora;
        self.relogio += passou;
        // Quem anda até a marca segura o ato seguinte: ninguém regateia do meio da praça.
        if let Some((papel, limite)) = self.espera {
            let mut a_caminho = false;
            atores.mexer(papel, &mut |p| a_caminho = p.estado == Estado::Voltando && p.em_cena == Some(numero));
            match def.atos.get(self.proximo) {
                Some(ato) if a_caminho && agora < limite => self.relogio = self.relogio.min(ato.t - 0.01),
                _ => self.espera = None,
            }
        }
        while let Some(ato) = def.atos.get(self.proximo).filter(|ato| self.relogio >= ato.t) {
            self.proximo += 1;
            let (fim, antes) = (agora + self.dura - self.relogio, self.antes[ato.quem]);
            let eu = atores.onde(ato.quem).unwrap_or_default();
            // Onde está o outro de quem o ato fala.
            let para = match &ato.faz {
                Faz::Encara(papel) | Faz::Empurra(papel) | Faz::VaiA(papel, _) | Faz::Foge(papel) => atores.onde(*papel).unwrap_or(eu),
                _ => eu,
            };
            // Quem já foi embora não volta à cena.
            let mut em_cena = false;
            atores.mexer(ato.quem, &mut |p| em_cena = p.em_cena == Some(numero));
            if !em_cena {
                continue;
            }
            match &ato.faz {
                Faz::Encara(_) => {
                    atores.mexer(ato.quem, &mut |p| {
                        p.reagir(Estado::Atendendo, fim, para);
                        // Quem atende não vigia: é a hora de quem tem a mão leve.
                        p.distraido = p.distraido.max(fim);
                    });
                }
                Faz::Diz(textos) => {
                    falas.push((ato.quem, textos[sorte.ate(textos.len())].clone()));
                    atores.mexer(ato.quem, &mut |p| p.gesto = agora + 2.6);
                }
                Faz::Gesto(nome) => atores.mexer(ato.quem, &mut |p| p.ato = gestos::indice(nome).map(|g| (g, agora))),
                Faz::Empurra(papel) => {
                    atores.mexer(ato.quem, &mut |p| p.ato = gestos::indice("afasta com a mão").map(|g| (g, agora)));
                    atores.mexer(*papel, &mut |p| {
                        if p.em_cena == Some(numero) {
                            p.derrubar((para - eu).normalize_or(Vec2::X) * 2.4, agora, 1.2, eu);
                        }
                    });
                }
                Faz::VaiA(papel, metros) => {
                    // Diante da banca, se o outro vende; senão, do lado de onde vem.
                    let mut frente = (eu - para).normalize_or(Vec2::X);
                    atores.mexer(*papel, &mut |outro| {
                        if outro.base == Estado::Posto && outro.vitrine != Vec2::ZERO {
                            frente = outro.vitrine.normalize_or(frente);
                        }
                    });
                    atores.mexer(ato.quem, &mut |p| (p.estado, p.base, p.casa, p.foco) = (Estado::Voltando, Estado::Roda, para + frente * *metros, para));
                    self.espera = Some((ato.quem, agora + ESPERA));
                    // O que vem depois espera a chegada, mesmo o que estava marcado para o mesmo instante.
                    break;
                }
                Faz::Foge(_) => {
                    atores.mexer(ato.quem, &mut |p| {
                        // Volta a ser quem anda antes de correr: a fuga acaba em passo, não em roda.
                        (p.base, p.casa) = (antes.base, antes.casa);
                        p.reagir(Estado::Fugindo, fim, para);
                    });
                }
                Faz::Cai => atores.mexer(ato.quem, &mut |p| {
                    let lado = Vec2::from_angle(p.semente * 7.0);
                    p.derrubar(lado * 1.6, agora, 2.4, eu - lado);
                }),
                Faz::Embora => atores.mexer(ato.quem, &mut |p| soltar(p, &antes, agora)),
            }
        }
        // Quem encara fica encarando enquanto a cena durar, mesmo que ela se atrase.
        for papel in 0..self.antes.len() {
            atores.mexer(papel, &mut |p| {
                if p.em_cena == Some(numero) && p.estado == Estado::Atendendo {
                    p.ate = p.ate.max(agora + 0.5);
                }
            });
        }
        falas
    }

    /// Acaba a cena onde estiver: cada um volta ao que fazia.
    pub fn encerrar(&mut self, agora: f32, atores: &mut dyn Atores) {
        let numero = self.numero;
        for (papel, antes) in self.antes.iter().enumerate() {
            atores.mexer(papel, &mut |p| {
                if p.em_cena == Some(numero) {
                    soltar(p, antes, agora);
                }
            });
        }
        (self.dura, self.espera) = (self.relogio, None);
    }

    /// O jogador se meteu: o roteiro para ali, e a cena dura só mais um instante.
    fn abreviar(&mut self, def: &Roteiro, resto: f32) {
        (self.ajudada, self.proximo, self.espera, self.dura) = (true, def.atos.len(), None, self.relogio + resto);
    }
}

/// Os atores no mundo do jogo.
struct NoMundo<'a, 'w, 's> {
    atores: &'a [Entity],
    gente: &'a mut Query<'w, 's, (Entity, &'static mut Pessoa, &'static Transform), Without<Jogador>>,
}

impl Atores for NoMundo<'_, '_, '_> {
    fn onde(&self, papel: usize) -> Option<Vec2> {
        self.gente.get(*self.atores.get(papel)?).ok().map(|(_, _, t)| t.translation.xz())
    }

    fn mexer(&mut self, papel: usize, f: &mut dyn FnMut(&mut Pessoa)) {
        if let Some((_, mut p, _)) = self.atores.get(papel).and_then(|&e| self.gente.get_mut(e).ok()) {
            f(&mut p);
        }
    }
}

/// Alguém que podia entrar numa cena.
#[derive(Clone, Copy, Debug)]
pub struct Candidato {
    pub quem: Entity,
    pub tipo: Tipo,
    pub em: Vec2,
    pub posto: bool,
}

/// Escolhe quem faz cada papel entre os candidatos, que vêm em ordem de preferência. O
/// primeiro papel é a âncora; os outros têm de estar perto dele.
pub fn escalar(def: &Roteiro, candidatos: &[Candidato]) -> Option<Vec<Entity>> {
    let serve = |papel: &Papel, c: &Candidato| papel.posto == c.posto && (papel.tipos.is_empty() || papel.tipos.contains(&c.tipo));
    candidatos.iter().filter(|c| serve(&def.papeis[0], c)).find_map(|ancora| {
        let mut elenco = vec![ancora.quem];
        for papel in &def.papeis[1..] {
            let outro = candidatos.iter().find(|c| !elenco.contains(&c.quem) && serve(papel, c) && c.em.distance_squared(ancora.em) < def.junto * def.junto && c.em.distance_squared(ancora.em) > 1.0)?;
            elenco.push(outro.quem);
        }
        Some(elenco)
    })
}

/// O diretor: o que está em cena, quando vem a próxima e o que já passou.
#[derive(Resource, Default)]
pub struct Palco {
    pub ativas: Vec<EmCena>,
    proxima: f32,
    comercio: f32,
    /// Quando cada roteiro foi encenado pela última vez.
    vistas: Vec<Option<f32>>,
    numero: u32,
    /// Quantas cenas já houve, para os testes e o registro.
    pub encenadas: u32,
}

/// Quantas cenas ao mesmo tempo, a que distância do jogador nascem, e de quanto em quanto tempo.
const ATIVAS: usize = 2;
const DE_PERTO: f32 = 9.0;
const DE_LONGE: f32 = 34.0;
const INTERVALO: (f32, f32) = (60.0, 150.0);
const COMERCIO: (f32, f32) = (10.0, 26.0);
/// Quanto se espera por quem anda até a marca.
const ESPERA: f32 = 12.0;

pub fn plugin(app: &mut App) {
    app.init_resource::<Palco>().add_systems(PreStartup, carregar).add_systems(Update, dirigir.in_set(Fase::Gente).before(contato));
}

fn carregar(mut commands: Commands) -> Result {
    let caminho = bevy::asset::io::file::FileAssetReader::get_base_path().join("assets/cenas.ron");
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?;
    commands.insert_resource(Roteiros::ler(&texto)?);
    Ok(())
}

fn dirigir(
    tempo: Res<Time>,
    (roteiros, config, conversa, historia, fim): (Res<Roteiros>, Res<Config>, Res<Conversa>, Res<Historia>, Res<Fim>),
    mut palco: ResMut<Palco>,
    (mut dicas, mut intencao, mut vida): (ResMut<Dicas>, ResMut<Intencao>, ResMut<Vida>),
    jogador: Single<&Transform, With<Jogador>>,
    mut gente: Query<(Entity, &'static mut Pessoa, &'static Transform), Without<Jogador>>,
    (mut falar, mut lembrancas, mut sons): (MessageWriter<Fala>, MessageWriter<Lembranca>, MessageWriter<Som>),
    mut sustos: MessageReader<Susto>,
    mut sorte: Local<Option<Sorte>>,
) {
    let agora = tempo.elapsed_secs();
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(config.semente.unwrap_or(1865) ^ 0xCE4A));
    let (aqui, frente) = (jogador.translation.xz(), jogador.forward().xz().normalize_or(Vec2::NEG_Y));
    let palco = &mut *palco;
    palco.vistas.resize(roteiros.cenas.len(), None);
    if palco.proxima == 0.0 {
        (palco.proxima, palco.comercio) = (agora + sorte.entre(20.0, 50.0), agora + sorte.entre(4.0, 10.0));
    }
    // A história com a palavra, o jogador em conversa, o fim: a rua se cala.
    let calada = fim.0.is_some() || historia.escolhendo() || !historia.na_tela.is_empty();

    // Grito, pancada, sangue: o teatro acaba e cada um cuida de si.
    let sustos: Vec<Susto> = sustos.read().copied().collect();

    // As cenas em curso.
    for cena in &mut palco.ativas {
        let def = &roteiros.cenas[cena.roteiro];
        let numero = cena.numero;
        let atores = cena.atores.clone();
        let mut mundo = NoMundo { atores: &atores, gente: &mut gente };
        // Alguém saiu de cena por fora (fugiu de um susto, sumiu, virou outra pessoa): acabou.
        let inteira = atores.iter().enumerate().all(|(papel, &e)| mundo.gente.get(e).is_ok_and(|(_, p, _)| !p.recolhido && (p.em_cena == Some(numero) || def.atos[..cena.proximo].iter().any(|ato| ato.quem == papel && matches!(ato.faz, Faz::Embora)))));
        // A conversa do jogador ali ao lado também cala a cena.
        let abafada = (conversa.aberta() && cena.centro.distance_squared(aqui) < 8.0 * 8.0) || sustos.iter().any(|s| s.em.xz().distance(cena.centro) < s.raio + 6.0);
        if !inteira || calada || abafada || cena.centro.distance_squared(aqui) > 70.0 * 70.0 {
            debug!("cena: {} cortada aos {:.1} s (elenco inteiro: {inteira}, rua calada: {calada})", def.id, cena.relogio);
            cena.encerrar(agora, &mut mundo);
            continue;
        }
        for (papel, texto) in cena.avancar(def, agora, &mut mundo, sorte) {
            debug!("cena: {} aos {:.1} s, papel {papel}: {texto}", def.id, cena.relogio);
            if let Ok((_, p, t)) = mundo.gente.get(atores[papel]) {
                falar.write(Fala { quem: p.tipo.nome(), texto, em: t.translation + Vec3::Y * 1.6, voz: p.voz, direta: false });
            }
        }
        // Quem passa para e olha.
        if cena.curiosos < def.curiosos && cena.relogio > 0.8 + 1.4 * f32::from(cena.curiosos) && cena.espera.is_none() {
            cena.curiosos += 1;
            let centro = cena.centro;
            let curioso = mundo.gente.iter_mut().find(|(_, p, t)| p.estado == Estado::Andando && !p.recolhido && p.em_cena.is_none() && p.par.is_none() && p.tipo != Tipo::Guarda && (2.5 * 2.5..9.0 * 9.0).contains(&t.translation.xz().distance_squared(centro)));
            if let Some((_, mut p, _)) = curioso {
                p.reagir(Estado::Atendendo, agora + sorte.entre(3.0, 6.5), centro);
            }
        }
        // O jogador pode se meter.
        if let Some(ajuda) = def.ajuda.as_ref().filter(|_| !cena.ajudada && !conversa.aberta() && dicas.e.is_none()) {
            let Ok((quem, mut p, t)) = mundo.gente.get_mut(atores[ajuda.papel]) else { continue };
            if t.translation.xz().distance_squared(aqui) > 2.8 * 2.8 || p.em_cena != Some(numero) {
                continue;
            }
            dicas.e = Some(ajuda.dica.clone());
            if !intencao.interagir {
                continue;
            }
            intencao.interagir = false;
            if vida.copeques + ajuda.copeques < 0 {
                continue;
            }
            vida.copeques += ajuda.copeques;
            vida.pesar(ajuda.consciencia);
            if ajuda.copeques != 0 {
                sons.write(Som::aqui("moedas", 0.5));
            }
            if let Some(feito) = Feito::de_nome(&ajuda.feito) {
                lembrancas.write(Lembranca { quem, feito });
            }
            falar.write(p.diz(t.translation, ajuda.diz[sorte.ate(ajuda.diz.len())].clone()));
            // Quem estava no chão se apruma e agradece; a cena acaba em seguida.
            p.reagir(Estado::Atendendo, agora + 2.6, aqui);
            cena.abreviar(def, 2.8);
        }
    }
    palco.ativas.retain_mut(|cena| {
        if !cena.acabou() {
            return true;
        }
        let atores = cena.atores.clone();
        cena.encerrar(agora, &mut NoMundo { atores: &atores, gente: &mut gente });
        false
    });

    // Uma cena nova?
    let ensaio = config.cena.as_deref();
    let (drama, comercio) = (agora >= palco.proxima, agora >= palco.comercio);
    if calada || conversa.aberta() || palco.ativas.len() >= ATIVAS || !(drama || comercio) {
        return;
    }
    // Quem está por ali e pode entrar: de preferência à frente do jogador, e perto.
    let mut candidatos: Vec<(f32, Candidato)> = gente
        .iter()
        .filter(|(_, p, _)| !p.recolhido && p.em_cena.is_none() && p.par.is_none() && p.pendente_nenhum() && p.sente == 0.0)
        // Quem passa, quem vende, e quem chegou aonde ia e está à toa junto à parede.
        .filter(|(_, p, _)| p.estado == Estado::Andando || (p.estado == Estado::Posto && p.base == Estado::Posto) || (p.estado == Estado::Roda && p.chegou))
        .filter_map(|(quem, p, t)| {
            let em = t.translation.xz();
            let d = em.distance(aqui);
            let na_frente = (em - aqui).dot(frente) > 0.3 * d;
            (DE_PERTO..DE_LONGE).contains(&d).then_some((d + if na_frente { 0.0 } else { 30.0 }, Candidato { quem, tipo: p.tipo, em, posto: p.base == Estado::Posto && p.vitrine != Vec2::ZERO }))
        })
        .collect();
    candidatos.sort_by(|a, b| a.0.total_cmp(&b.0));
    let candidatos: Vec<Candidato> = candidatos.into_iter().map(|(_, c)| c).collect();
    // Os roteiros que cabem agora, em ordem sorteada: o primeiro que achar elenco entra.
    let mut ordem: Vec<usize> = (0..roteiros.cenas.len()).collect();
    for k in (1..ordem.len()).rev() {
        ordem.swap(k, sorte.ate(k + 1));
    }
    let escolha = ordem.into_iter().find_map(|k| {
        let def = &roteiros.cenas[k];
        let da_vez = match ensaio {
            Some(id) => def.id == id,
            None => if def.corriqueira { comercio } else { drama },
        };
        let descansada = palco.vistas[k].is_none_or(|quando| agora - quando >= if ensaio.is_some() { 15.0 } else { def.descanso });
        (da_vez && descansada && !palco.ativas.iter().any(|a| a.roteiro == k)).then(|| escalar(def, &candidatos)).flatten().map(|elenco| (k, elenco))
    });
    // Sem elenco para nada, tenta de novo daqui a pouco.
    let Some((k, elenco)) = escolha else {
        if ensaio.is_some() {
            debug!("cena: sem elenco entre {} por perto, {} deles de banca", candidatos.len(), candidatos.iter().filter(|c| c.posto).count());
        }
        if drama {
            palco.proxima = agora + 6.0;
        }
        if comercio {
            palco.comercio = agora + 3.0;
        }
        return;
    };
    let def = &roteiros.cenas[k];
    palco.numero += 1;
    let cena = EmCena::comecar(k, def, palco.numero, elenco.clone(), agora, &mut NoMundo { atores: &elenco, gente: &mut gente });
    debug!("cena: {} a {:.0} m", def.id, cena.centro.distance(aqui));
    palco.ativas.push(cena);
    palco.vistas[k] = Some(agora);
    palco.encenadas += 1;
    if def.corriqueira {
        palco.comercio = agora + sorte.entre(COMERCIO.0, COMERCIO.1);
    } else {
        palco.proxima = agora + if ensaio.is_some() { 12.0 } else { sorte.entre(INTERVALO.0, INTERVALO.1) };
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O elenco de um teste: gente numa lista, cada um no seu lugar.
    struct NoPapel {
        gente: Vec<Pessoa>,
        onde: Vec<Vec2>,
    }

    impl Atores for NoPapel {
        fn onde(&self, papel: usize) -> Option<Vec2> {
            self.onde.get(papel).copied()
        }

        fn mexer(&mut self, papel: usize, f: &mut dyn FnMut(&mut Pessoa)) {
            if let Some(p) = self.gente.get_mut(papel) {
                f(p);
            }
        }
    }

    fn roteiros() -> Roteiros {
        Roteiros::ler(include_str!("../../assets/cenas.ron")).unwrap()
    }

    /// Gente para os papéis de um roteiro: quem vende está atrás da banca, os outros passam.
    fn elenco(def: &Roteiro) -> NoPapel {
        let gente = def
            .papeis
            .iter()
            .enumerate()
            .map(|(k, papel)| {
                let mut p = Pessoa::nova(papel.tipos.first().copied().unwrap_or(Tipo::Mercador), Sorte::nova(k as u64 + 3), false);
                if papel.posto {
                    (p.estado, p.base, p.casa, p.vitrine) = (Estado::Posto, Estado::Posto, Vec2::new(k as f32 * 4.0, 0.0), Vec2::Y);
                }
                p
            })
            .collect();
        NoPapel { gente, onde: (0..def.papeis.len()).map(|k| Vec2::new(k as f32 * 4.0, 0.0)).collect() }
    }

    /// Está de volta à rotina: fora de cena, com a base e o lugar de antes, e andando, no posto,
    /// voltando a ele, ou numa reação que acaba sozinha e devolve a isso.
    fn de_volta(depois: &Pessoa, antes: &Pessoa, agora: f32) -> Result<(), String> {
        if depois.em_cena.is_some() {
            return Err("ainda em cena".into());
        }
        if depois.base != antes.base || depois.casa != antes.casa {
            return Err(format!("ficou com base {:?} e casa {} (eram {:?} e {})", depois.base, depois.casa, antes.base, antes.casa));
        }
        let descansa = |estado: Estado| if antes.base == Estado::Posto { matches!(estado, Estado::Posto | Estado::Voltando) } else { estado == Estado::Andando };
        match depois.estado {
            estado if descansa(estado) => Ok(()),
            Estado::Atendendo | Estado::Fugindo | Estado::Cambaleando if descansa(depois.depois) && depois.ate <= agora + 3.0 => Ok(()),
            estado => Err(format!("ficou em {estado:?} até {} (agora {agora}), depois {:?}", depois.ate, depois.depois)),
        }
    }

    #[test]
    fn os_roteiros_do_jogo_sao_validos_e_os_errados_nao_passam() {
        let roteiros = roteiros();
        assert!(roteiros.cenas.len() >= 5);
        assert!(roteiros.cenas.iter().any(|c| c.corriqueira) && roteiros.cenas.iter().filter(|c| c.ajuda.is_some()).count() >= 3);
        // Ninguém mostra o menino apanhando: ele nunca é empurrado, e foge sempre.
        for cena in &roteiros.cenas {
            for (papel, quem) in cena.papeis.iter().enumerate().filter(|(_, p)| p.tipos.contains(&Tipo::Menino)) {
                assert!(quem.tipos == [Tipo::Menino] || !cena.atos.iter().any(|a| matches!(a.faz, Faz::Empurra(alvo) if alvo == papel)), "{}: o menino apanha", cena.id);
                assert!(!cena.atos.iter().any(|a| matches!(a.faz, Faz::Empurra(alvo) if alvo == papel) || (a.quem == papel && matches!(a.faz, Faz::Cai))), "{}: o menino apanha", cena.id);
            }
        }
        let errada = |atos: &str| Roteiros::ler(&format!("(cenas: [(id: \"x\", papeis: [(tipos: [Velho])], atos: [{atos}])])"));
        assert!(errada("(t: 0.0, quem: 0, faz: Cai), (t: 1.0, quem: 0, faz: Embora)").is_ok());
        assert!(errada("(t: 0.0, quem: 0, faz: Cai)").unwrap_err().contains("não termina indo embora"));
        assert!(errada("(t: 0.0, quem: 1, faz: Cai), (t: 1.0, quem: 0, faz: Embora)").unwrap_err().contains("papel que não existe"));
        assert!(errada("(t: 0.0, quem: 0, faz: Gesto(\"dança\")), (t: 1.0, quem: 0, faz: Embora)").unwrap_err().contains("não existe o gesto"));
        assert!(errada("(t: 2.0, quem: 0, faz: Cai), (t: 1.0, quem: 0, faz: Embora)").unwrap_err().contains("fora de ordem"));
    }

    #[test]
    fn toda_cena_termina_e_devolve_os_atores_mesmo_interrompida_em_qualquer_ato() {
        let roteiros = roteiros();
        for (k, def) in roteiros.cenas.iter().enumerate() {
            // Inteira, e depois cortada logo após cada ato.
            for corte in std::iter::once(None).chain((0..def.atos.len()).map(Some)) {
                let mut palco = elenco(def);
                let antes: Vec<Pessoa> = palco.gente.iter().map(|p| Pessoa { ..clonar(p) }).collect();
                let mut sorte = Sorte::nova(5);
                let mut cena = EmCena::comecar(k, def, 7, Vec::new(), 100.0, &mut palco);
                assert!(palco.gente.iter().all(|p| p.em_cena == Some(7)));
                let mut agora = 100.0;
                let mut falas = 0;
                while !cena.acabou() {
                    falas += cena.avancar(def, agora, &mut palco, &mut sorte).len();
                    if corte.is_some_and(|ato| cena.proximo > ato) {
                        break;
                    }
                    agora += 0.1;
                    // O que `multidao::mover` faz: quem vai à marca leva o seu tempo e chega.
                    for (p, onde) in palco.gente.iter_mut().zip(&mut palco.onde) {
                        if p.estado == Estado::Voltando {
                            *onde = onde.move_towards(p.casa, 0.15);
                            if *onde == p.casa {
                                p.estado = p.base;
                            }
                        }
                    }
                }
                cena.encerrar(agora, &mut palco);
                for (papel, (depois, antes)) in palco.gente.iter().zip(&antes).enumerate() {
                    if let Err(erro) = de_volta(depois, antes, agora) {
                        panic!("{}, cortada em {corte:?}: o papel {papel} {erro}", def.id);
                    }
                }
                if corte.is_none() {
                    assert!(agora - 100.0 >= def.dura() - 0.2 && agora - 100.0 < 30.0, "{}: durou {}", def.id, agora - 100.0);
                    assert!(falas >= 2, "{}: só {falas} falas", def.id);
                }
            }
        }
    }

    /// `Pessoa` não é `Clone` (carrega entidades do corpo); para comparar basta isto.
    fn clonar(p: &Pessoa) -> Pessoa {
        let mut copia = Pessoa::nova(p.tipo, Sorte::nova(1), false);
        (copia.estado, copia.base, copia.casa, copia.foco, copia.vitrine) = (p.estado, p.base, p.casa, p.foco, p.vitrine);
        copia
    }

    #[test]
    fn o_elenco_sai_de_quem_esta_por_perto_e_serve_para_o_papel() {
        let roteiros = roteiros();
        let de = |id: &str| roteiros.cenas.iter().find(|c| c.id == id).unwrap();
        let alguem = |n: u32, tipo: Tipo, x: f32, posto: bool| Candidato { quem: Entity::from_raw_u32(n).unwrap(), tipo, em: Vec2::new(x, 0.0), posto };
        let rua = [alguem(1, Tipo::Operario, 0.0, false), alguem(2, Tipo::Mercador, 3.0, false), alguem(3, Tipo::Mulher, 30.0, false), alguem(4, Tipo::Mercador, 34.0, true), alguem(5, Tipo::Menino, 80.0, false)];
        // O bêbado e quem o enxota estão a três metros um do outro.
        assert_eq!(escalar(de("bebado_enxotado"), &rua), Some(vec![rua[1].quem, rua[0].quem]));
        // A freguesa é a que está perto da banca, não o operário do outro lado da rua.
        assert_eq!(escalar(de("freguesia"), &rua), Some(vec![rua[3].quem, rua[2].quem]));
        // O menino está longe demais da banca; não há velho nem guarda.
        assert_eq!(escalar(de("menino_e_maca"), &rua), None);
        assert_eq!(escalar(de("tombo"), &rua), None);
        assert_eq!(escalar(de("circular"), &rua), None);
    }
}
