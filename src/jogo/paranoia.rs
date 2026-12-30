//! Paranoia. Estão olhando para você, ou é a sua cabeça? O jogo nunca responde.
//!
//! Um diretor só decide quanta pressão pôr em cima do jogador, no ritmo de filme de medo:
//! sobe, segura, solta. Os truques não criam nada: dirigem contra ele o olhar, o silêncio e o
//! som que a rua já tem.
//!
//! Duas regras não se quebram. O que é imaginado nunca muda o mundo: não vira testemunha, não
//! sobe o calor da polícia, não gera boato (este módulo só lê `Vida`, e o que escreve nas
//! pessoas é olhar e silêncio). E o jogo não confirma: o olhar imaginado passa pelo mesmo
//! código do olhar de quem desconfia de verdade (`Pessoa::fitando`).

use bevy::prelude::*;

use crate::{
    interface::opcoes::Opcoes,
    jogo::{
        jogador::{Jogador, Pisada},
        vida::{Fase, Fim, Som, Vida},
    },
    mundo::mapa::Sorte,
    povo::{
        elenco::Personagem,
        multidao::{Estado, Pessoa},
    },
};

/// Quantos truques podem correr ao mesmo tempo.
const ATIVOS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Truque {
    /// Alguém que cruza sustenta o olhar um segundo e meio, em vez de meio.
    OlharDemorado,
    /// Quem já passou vira a cabeça; quando você se vira, está desvirando.
    PelasCostas,
    /// A roda se cala quando você chega perto, e retoma quando sai.
    Silencio,
    /// Dois se calam e olham; um aponta com o queixo.
    Cochicho,
    /// Passos atrás, no seu ritmo, que param um instante depois dos seus.
    Passos,
    /// Por um segundo, todos olham. Uma vez por vida.
    PracaInteira,
}

impl Truque {
    const TODOS: [Truque; 6] = [Truque::OlharDemorado, Truque::PelasCostas, Truque::Silencio, Truque::Cochicho, Truque::Passos, Truque::PracaInteira];

    /// Abaixo de que consciência aparece.
    pub fn limite(self) -> f32 {
        match self {
            Truque::OlharDemorado => 60.0,
            Truque::PelasCostas => 55.0,
            Truque::Silencio => 50.0,
            Truque::Cochicho => 45.0,
            Truque::Passos => 40.0,
            Truque::PracaInteira => 20.0,
        }
    }

    /// Segundos em que fica em cena.
    pub fn dura(self) -> f32 {
        match self {
            Truque::OlharDemorado => 1.5,
            Truque::PelasCostas => 6.0,
            Truque::Silencio => 20.0,
            Truque::Cochicho => 3.0,
            Truque::Passos => 14.0,
            Truque::PracaInteira => 1.2,
        }
    }

    fn peso(self) -> f32 {
        match self {
            Truque::OlharDemorado => 0.2,
            Truque::PelasCostas => 0.25,
            Truque::Silencio => 0.3,
            Truque::Cochicho => 0.35,
            Truque::Passos => 0.5,
            Truque::PracaInteira => 1.0,
        }
    }

    /// O nome que `--truques` aceita.
    pub fn de_nome(nome: &str) -> Option<Self> {
        Some(match nome {
            "olhar" => Truque::OlharDemorado,
            "costas" => Truque::PelasCostas,
            "silencio" => Truque::Silencio,
            "cochicho" => Truque::Cochicho,
            "passos" => Truque::Passos,
            "praca" => Truque::PracaInteira,
            _ => return None,
        })
    }

    /// Momento forte: depois dele vem um bom tempo de rua normal. É no alívio que o próximo pega.
    pub fn forte(self) -> bool {
        matches!(self, Truque::Passos | Truque::PracaInteira)
    }
}

/// De 0 a 1: nada acima de 60 de consciência, tudo abaixo de 15.
pub fn nivel(consciencia: f32) -> f32 {
    let x = ((60.0 - consciencia) / 45.0).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Segundos até o próximo truque: de minuto e meio, quando mal começou, a doze segundos.
/// `sorteio` vai de 0,6 a 1,6.
pub fn intervalo(nivel: f32, sorteio: f32) -> f32 {
    (90.0 + (12.0 - 90.0) * nivel.clamp(0.0, 1.0)) * sorteio
}

#[derive(Resource)]
pub struct Paranoia {
    /// De 0 a 1. A imagem e o som seguem o nível, nunca o truque.
    pub nivel: f32,
    /// O quanto o burburinho abaixa quando o jogador para, de 0 a 1 (`som.rs`).
    pub abafa: f32,
    /// Quanto já se gastou nos últimos segundos: impede de saturar.
    tensao: f32,
    proxima: f32,
    ativos: Vec<(Truque, f32)>,
    feitos: u32,
    /// Quantas vezes seguidas não houve com quem encenar.
    adiados: u32,
    praca: bool,
    ultimo: Option<Truque>,
    vida: u32,
    bebeu: bool,
    sono: f32,
    sorte: Sorte,
    /// Quem encara sem motivo: se foi pelas costas, e há quanto tempo o jogador o encara de volta.
    olhares: Vec<(Entity, bool, f32)>,
    /// Passos que ainda vão soar atrás: quando, com que som e força.
    ecos: Vec<(f32, &'static str, f32)>,
}

impl Default for Paranoia {
    fn default() -> Self {
        Self::nova(1865)
    }
}

impl Paranoia {
    pub fn nova(semente: u64) -> Self {
        Self {
            nivel: 0.0,
            abafa: 0.0,
            tensao: 0.0,
            proxima: 0.0,
            ativos: Vec::with_capacity(ATIVOS),
            feitos: 0,
            adiados: 0,
            praca: false,
            ultimo: None,
            vida: 0,
            bebeu: false,
            sono: 0.0,
            sorte: Sorte::nova(semente),
            olhares: Vec::new(),
            ecos: Vec::new(),
        }
    }

    pub fn ativo(&self, truque: Truque) -> bool {
        self.ativos.iter().any(|&(t, _)| t == truque)
    }

    /// Avança o diretor. `calma` (0 a 1) é o que cala a cabeça por ora: bebida, Sônia por perto.
    /// Devolve o truque que quer pôr em cena; quem chama responde com `feito` ou `adiar`.
    pub fn dirigir(&mut self, agora: f32, dt: f32, consciencia: f32, calma: f32, reduzido: bool) -> Option<Truque> {
        self.nivel = nivel(consciencia) * (1.0 - calma.clamp(0.0, 1.0));
        self.tensao = (self.tensao - dt / 40.0).max(0.0);
        self.ativos.retain(|&(_, ate)| agora < ate);
        if self.nivel <= 0.0 {
            self.proxima = 0.0;
            return None;
        }
        if self.proxima == 0.0 {
            self.proxima = agora + self.espera(reduzido) * 0.5;
        }
        if agora < self.proxima || self.ativos.len() >= ATIVOS {
            return None;
        }
        // Excesso mata o medo: gastou demais, espera.
        if self.tensao >= 1.0 {
            self.proxima = agora + 15.0;
            return None;
        }
        // O primeiro de cada vida é o mais legível: um olhar demorado, perto e de frente. Numa
        // rua vazia não há quem olhe, e depois de um tempo os outros truques ficam livres.
        if self.feitos == 0 && self.adiados < 5 {
            return Some(Truque::OlharDemorado);
        }
        let mut abertos = [Truque::OlharDemorado; 6];
        let mut n = 0;
        for truque in Truque::TODOS {
            let vetado = match truque {
                Truque::PracaInteira => self.praca || reduzido,
                Truque::Passos => reduzido,
                _ => false,
            };
            if consciencia < truque.limite() && !vetado && Some(truque) != self.ultimo && !self.ativo(truque) {
                abertos[n] = truque;
                n += 1;
            }
        }
        match n {
            0 => (!self.ativo(Truque::OlharDemorado)).then_some(Truque::OlharDemorado),
            _ => Some(abertos[self.sorte.ate(n)]),
        }
    }

    fn espera(&mut self, reduzido: bool) -> f32 {
        intervalo(self.nivel, self.sorte.entre(0.6, 1.6)) * if reduzido { 2.0 } else { 1.0 }
    }

    /// O truque foi para a cena.
    pub fn feito(&mut self, truque: Truque, agora: f32, reduzido: bool) {
        self.ativos.push((truque, agora + truque.dura()));
        self.tensao += truque.peso();
        self.feitos += 1;
        self.adiados = 0;
        self.ultimo = Some(truque);
        self.praca |= truque == Truque::PracaInteira;
        let espera = self.espera(reduzido);
        self.proxima = agora + if truque.forte() { espera.max(self.sorte.entre(30.0, 60.0)) } else { espera };
    }

    /// Não havia com quem encenar: tenta outra coisa daqui a pouco.
    pub fn adiar(&mut self, truque: Truque, agora: f32) {
        self.adiados += 1;
        self.ultimo = Some(truque);
        self.proxima = agora + 3.0;
    }

    /// O que baixa a tensão: dormir, encarar de volta e ver que não era nada.
    pub fn aliviar(&mut self, quanto: f32, agora: f32) {
        self.tensao = (self.tensao - quanto).max(0.0);
        self.proxima = self.proxima.max(agora + 40.0 * quanto);
    }

    /// Vida nova: a praça inteira pode olhar de novo, e o primeiro truque volta a ser o mais claro.
    fn renascer(&mut self, vida: u32) {
        let sorte = Sorte::nova(1865 + vida as u64);
        *self = Self { vida, sorte, ..Self::nova(0) };
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Paranoia>().add_systems(PostStartup, ensaiar).add_systems(Update, assombrar.after(Fase::Gente).before(Fase::Bichos));
}

/// `--consciencia N`: a vida começa já pesada, para ver o que isso faz com a rua.
fn ensaiar(config: Res<crate::config::Config>, mut vida: ResMut<Vida>) {
    if let Some(consciencia) = config.consciencia {
        vida.consciencia = consciencia;
        info!("paranoia: ensaio com a consciência em {consciencia}");
    }
}

/// Está dentro do que a câmera mostra, com alguma folga.
fn no_quadro(aqui: Vec2, frente: Vec2, ponto: Vec2) -> bool {
    (ponto - aqui).normalize_or_zero().dot(frente) > 0.62
}

fn assombrar(
    tempo: Res<Time>,
    vida: Res<Vida>,
    fim: Res<Fim>,
    opcoes: Res<Opcoes>,
    mut paranoia: ResMut<Paranoia>,
    jogador: Single<(&Transform, &Jogador)>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    elenco: Query<(&Personagem, &Transform), Without<Jogador>>,
    mut pisadas: MessageReader<Pisada>,
    mut sons: MessageWriter<Som>,
    config: Option<Res<crate::config::Config>>,
    mut ensaiados: Local<usize>,
) {
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    let (camera, eu) = *jogador;
    let (aqui, frente) = (camera.translation.xz(), camera.forward().xz().normalize_or(Vec2::NEG_Y));
    let reduzido = opcoes.consciencia_reduzida;
    if vida.vida_numero != paranoia.vida {
        paranoia.renascer(vida.vida_numero);
    }
    // Dormiu: acorda com a cabeça mais quieta.
    if vida.sono + 20.0 < paranoia.sono {
        paranoia.aliviar(1.0, agora);
    }
    paranoia.sono = vida.sono;
    // A bebida cala por um tempo e cobra depois: quando passa, o primeiro truque vem logo.
    if vida.embriaguez > 30.0 {
        paranoia.bebeu = true;
    } else if paranoia.bebeu && vida.embriaguez < 8.0 {
        (paranoia.bebeu, paranoia.tensao) = (false, 0.0);
        paranoia.proxima = paranoia.proxima.min(agora + 6.0);
    }
    let com_sonia = elenco.iter().any(|(p, t)| p.id() == "sonia" && t.translation.xz().distance_squared(aqui) < 8.0 * 8.0);
    // Acabou a vida (preso, morto ou confesso): a rua fica só uma rua.
    let calma = if fim.0.is_some() || com_sonia { 1.0 } else { 0.9 * (vida.embriaguez / 40.0).min(1.0) };
    let mut pedido = paranoia.dirigir(agora, dt, vida.consciencia, calma, reduzido);
    // Ensaio: o truque pedido na linha de comando entra na hora marcada, queira o diretor ou não.
    if let Some((quando, nome)) = config.as_ref().and_then(|c| c.truques.get(*ensaiados)) {
        pedido = pedido.filter(|_| false);
        if agora >= *quando {
            *ensaiados += 1;
            pedido = Truque::de_nome(nome);
            info!("paranoia: ensaio de {nome} aos {agora:.1} s");
        }
    }

    // O burburinho abaixa quando ele para, como se tivessem parado para ouvir.
    let quer = if vida.consciencia < 45.0 && eu.rapidez < 0.25 { 0.65 * paranoia.nivel * opcoes.consciencia() } else { 0.0 };
    paranoia.abafa += (quer - paranoia.abafa) * (1.0 - (-dt / if quer > paranoia.abafa { 1.2 } else { 0.5 }).exp());

    if let Some(truque) = pedido {
        let Paranoia { sorte, olhares, .. } = &mut *paranoia;
        let encenou = match truque {
            Truque::OlharDemorado => {
                // O mais próximo que vem de frente e tem o jogador diante dos olhos.
                let escolhido = gente
                    .iter()
                    .filter(|(_, p, t)| {
                        let em = t.translation.xz();
                        let d = em.distance(aqui);
                        let me_ve = (t.rotation * Vec3::NEG_Z).xz().dot((aqui - em).normalize_or_zero()) > 0.25;
                        !p.recolhido && p.suspeita < 0.2 && matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Posto) && (2.5..8.0).contains(&d) && me_ve && no_quadro(aqui, frente, em)
                    })
                    .min_by(|a, b| a.2.translation.xz().distance_squared(aqui).total_cmp(&b.2.translation.xz().distance_squared(aqui)))
                    .map(|(e, ..)| e);
                escolhido.and_then(|e| gente.get_mut(e).ok()).map(|(e, mut p, _)| {
                    p.fita = (agora, agora + truque.dura());
                    olhares.push((e, false, 0.0));
                })
            }
            Truque::PelasCostas => {
                // Alguém que acabou de passar e vai embora, fora do quadro.
                let escolhido = gente
                    .iter()
                    .filter(|(_, p, t)| {
                        let em = t.translation.xz();
                        let para_la = (em - aqui).normalize_or_zero();
                        let vai_embora = (t.rotation * Vec3::NEG_Z).xz().dot(para_la) > 0.3;
                        !p.recolhido && p.suspeita < 0.2 && p.estado == Estado::Andando && (2.0..8.0).contains(&em.distance(aqui)) && para_la.dot(frente) < -0.4 && vai_embora
                    })
                    .min_by(|a, b| a.2.translation.xz().distance_squared(aqui).total_cmp(&b.2.translation.xz().distance_squared(aqui)))
                    .map(|(e, ..)| e);
                escolhido.and_then(|e| gente.get_mut(e).ok()).map(|(e, mut p, _)| {
                    p.fita = (agora, agora + truque.dura());
                    olhares.push((e, true, 0.0));
                })
            }
            // A roda precisa estar perto para o silêncio ser notado; calar é a cada quadro, abaixo.
            Truque::Silencio => gente.iter().any(|(_, p, t)| p.estado == Estado::Roda && !p.recolhido && t.translation.xz().distance_squared(aqui) < 9.0 * 9.0).then_some(()),
            Truque::Cochicho => {
                // Dois da mesma roda, à vista.
                let da_roda: Vec<(Entity, Vec2)> = gente
                    .iter()
                    .filter(|(_, p, t)| {
                        let em = t.translation.xz();
                        p.estado == Estado::Roda && !p.recolhido && p.suspeita < 0.2 && (4.0..14.0).contains(&em.distance(aqui)) && no_quadro(aqui, frente, em)
                    })
                    .map(|(e, _, t)| (e, t.translation.xz()))
                    .collect();
                let par = da_roda.iter().enumerate().find_map(|(i, &(a, em))| da_roda[i + 1..].iter().find(|(_, outro)| outro.distance_squared(em) < 2.2 * 2.2).map(|&(b, _)| (a, b)));
                par.map(|(a, b)| {
                    for (quem, atraso, aponta) in [(a, 0.0, false), (b, 0.5, true)] {
                        if let Ok((e, mut p, _)) = gente.get_mut(quem) {
                            p.fita = (agora + atraso, agora + atraso + 1.3);
                            p.calado = p.calado.max(agora + truque.dura());
                            if aponta {
                                p.queixo = agora + 0.75;
                            }
                            olhares.push((e, false, 0.0));
                        }
                    }
                })
            }
            Truque::Passos => (eu.rapidez > 0.8).then_some(()),
            Truque::PracaInteira => {
                // Só vale com gente bastante para ser a praça inteira.
                let ve = |p: &Pessoa, t: &Transform| {
                    let em = t.translation.xz();
                    !p.recolhido && em.distance_squared(aqui) < 40.0 * 40.0 && (em - aqui).normalize_or_zero().dot(frente) > 0.2
                };
                (gente.iter().filter(|(_, p, t)| ve(p, t)).count() >= 10).then(|| {
                    for (_, mut p, t) in &mut gente {
                        if ve(&p, t) {
                            // Escalonado em dois décimos: não é um cardume, é uma praça.
                            let de = agora + sorte.entre(0.0, 0.2);
                            p.fita = (de, de + 1.0);
                        }
                    }
                })
            }
        };
        match encenou {
            Some(()) => {
                debug!("paranoia: {truque:?} aos {agora:.1} s");
                paranoia.feito(truque, agora, reduzido)
            }
            None => {
                debug!("paranoia: {truque:?} sem ter com quem, aos {agora:.1} s");
                paranoia.adiar(truque, agora)
            }
        }
    }

    // O silêncio dura enquanto ele estiver perto da roda.
    if paranoia.ativo(Truque::Silencio) {
        for (_, mut p, t) in &mut gente {
            if p.estado == Estado::Roda && t.translation.xz().distance_squared(aqui) < 7.0 * 7.0 {
                p.calado = p.calado.max(agora + 0.7);
            }
        }
    }

    // Quem olhava pelas costas desvira quando entra no quadro; e o olhar imaginado não aguenta
    // ser encarado de volta. O de quem desconfia de verdade aguenta.
    let mira = camera.forward();
    let mut alivio = 0.0;
    paranoia.olhares.retain_mut(|(entidade, pelas_costas, encarado)| {
        let Ok((_, mut p, t)) = gente.get_mut(*entidade) else { return false };
        if agora >= p.fita.1 {
            return false;
        }
        let em = t.translation.xz();
        if *pelas_costas && no_quadro(aqui, frente, em) {
            p.fita.1 = p.fita.1.min(agora + 0.12);
            return false;
        }
        let rosto = t.translation + Vec3::Y * 1.6 * p.porte - camera.translation;
        if agora >= p.fita.0 && rosto.length() < 14.0 && rosto.normalize_or_zero().dot(*mira) > 0.996 {
            *encarado += dt;
            if *encarado > 0.35 {
                p.fita.1 = p.fita.1.min(agora + 0.1);
                alivio += 0.1;
                return false;
            }
        }
        true
    });
    if alivio > 0.0 {
        paranoia.aliviar(alivio, agora);
    }

    // Os passos de alguém atrás: um para cada passo dele, um instante depois. Parou, param.
    let seguem = paranoia.ativo(Truque::Passos);
    for pisada in pisadas.read() {
        if seguem && eu.rapidez > 0.5 {
            let quando = agora + 0.34 + paranoia.sorte.entre(0.0, 0.1);
            paranoia.ecos.push((quando, pisada.chao.som(), 0.55 + 0.35 * pisada.forca));
        }
    }
    let atras = camera.translation - Vec3::new(frente.x, 0.0, frente.y) * 4.0 - Vec3::Y * 1.5 + camera.right() * 0.7;
    paranoia.ecos.retain(|&(quando, som, forca)| {
        if agora >= quando {
            sons.write(Som::em(som, atras, forca));
        }
        agora < quando
    });
}

#[cfg(test)]
mod testes {
    use super::*;

    const DT: f32 = 0.1;

    /// Roda o diretor por `segundos`, encenando tudo o que ele pede. Devolve os truques e quando.
    fn uma_hora(consciencia: f32, segundos: f32, semente: u64, reduzido: bool) -> (Vec<(f32, Truque)>, usize) {
        let mut p = Paranoia::nova(semente);
        let (mut feitos, mut juntos) = (Vec::new(), 0);
        for quadro in 0..(segundos / DT) as u32 {
            let agora = quadro as f32 * DT;
            if let Some(truque) = p.dirigir(agora, DT, consciencia, 0.0, reduzido) {
                p.feito(truque, agora, reduzido);
                feitos.push((agora, truque));
            }
            juntos = juntos.max(p.ativos.len());
        }
        (feitos, juntos)
    }

    #[test]
    fn de_consciencia_limpa_nada_acontece() {
        for consciencia in [60.0, 78.0, 100.0] {
            assert!(uma_hora(consciencia, 3600.0, 3, false).0.is_empty(), "truque com consciência {consciencia}");
        }
        assert_eq!(nivel(60.0), 0.0);
        assert_eq!(nivel(15.0), 1.0);
        assert!(nivel(40.0) > nivel(50.0));
    }

    #[test]
    fn cada_truque_so_aparece_abaixo_do_seu_limite_e_o_primeiro_e_o_olhar() {
        for (consciencia, semente) in [(58.0, 1), (52.0, 2), (47.0, 3), (42.0, 4), (30.0, 5), (10.0, 6)] {
            let (feitos, _) = uma_hora(consciencia, 3600.0, semente, false);
            assert!(!feitos.is_empty(), "nada em uma hora com consciência {consciencia}");
            assert_eq!(feitos[0].1, Truque::OlharDemorado);
            for (quando, truque) in &feitos {
                assert!(consciencia < truque.limite(), "{truque:?} com consciência {consciencia} aos {quando} s");
            }
        }
        // Com pouca culpa, é raro; perto do delírio, frequente, mas nunca uma metralhadora.
        let (poucos, muitos) = (uma_hora(56.0, 3600.0, 9, false).0.len(), uma_hora(10.0, 3600.0, 9, false).0.len());
        assert!(poucos < 60 && muitos > poucos * 2 && muitos < 260, "{poucos} e {muitos} truques por hora");
    }

    #[test]
    fn nunca_ha_mais_de_quatro_e_depois_do_momento_forte_vem_a_pausa() {
        for semente in 0..20 {
            let (feitos, juntos) = uma_hora(5.0, 3600.0, semente, false);
            assert!(juntos <= ATIVOS, "{juntos} truques ao mesmo tempo");
            for par in feitos.windows(2) {
                if par[0].1.forte() {
                    assert!(par[1].0 - par[0].0 >= 30.0 - DT, "{:?} e {:?} separados por {} s", par[0].1, par[1].1, par[1].0 - par[0].0);
                }
                assert_ne!(par[0].1, par[1].1, "o mesmo truque duas vezes seguidas");
            }
        }
    }

    #[test]
    fn a_praca_inteira_olha_uma_vez_por_vida() {
        let mut viu = 0;
        for semente in 0..20 {
            let (feitos, _) = uma_hora(5.0, 7200.0, semente, false);
            let vezes = feitos.iter().filter(|(_, t)| *t == Truque::PracaInteira).count();
            assert!(vezes <= 1, "a praça olhou {vezes} vezes");
            viu += vezes;
        }
        assert!(viu >= 15, "a praça quase nunca olha: {viu} de 20 vidas");
        // Vida nova, pode olhar de novo.
        let mut p = Paranoia::nova(1);
        p.feito(Truque::PracaInteira, 0.0, false);
        assert!(p.praca);
        p.renascer(2);
        assert!(!p.praca && p.feitos == 0 && p.vida == 2);
        // No modo reduzido, nem praça nem passos, e tudo mais espaçado.
        let (reduzidos, _) = uma_hora(5.0, 3600.0, 4, true);
        assert!(reduzidos.iter().all(|(_, t)| !matches!(t, Truque::PracaInteira | Truque::Passos)));
        assert!(reduzidos.len() < uma_hora(5.0, 3600.0, 4, false).0.len());
    }

    #[test]
    fn a_bebida_e_o_sono_calam_e_adiar_nao_gasta() {
        let mut p = Paranoia::nova(2);
        // Bêbado (calma quase inteira), o nível mal sai do zero.
        p.dirigir(0.0, DT, 20.0, 0.9, false);
        assert!(p.nivel < 0.11);
        // Sem com quem encenar, o diretor tenta outra coisa em três segundos, sem contar tensão.
        let mut p = Paranoia::nova(3);
        let mut agora = 0.0;
        let truque = loop {
            agora += DT;
            if let Some(truque) = p.dirigir(agora, DT, 30.0, 0.0, false) {
                break truque;
            }
        };
        p.adiar(truque, agora);
        assert!(p.tensao == 0.0 && p.feitos == 0 && (p.proxima - agora - 3.0).abs() < 1e-3);
        // Rua vazia: depois de cinco tentativas o olhar deixa de ser obrigatório.
        let mut pedidos = Vec::new();
        for _ in 0..600 {
            agora += DT;
            if let Some(truque) = p.dirigir(agora, DT, 30.0, 0.0, false) {
                p.adiar(truque, agora);
                pedidos.push(truque);
            }
        }
        assert!(pedidos.iter().any(|t| *t != Truque::OlharDemorado), "só pediu olhar: {pedidos:?}");
        // Dormir empurra o próximo para longe.
        p.aliviar(1.0, agora);
        assert!(p.proxima >= agora + 40.0);
    }

    /// O que é imaginado nunca muda o mundo: com a praça cheia e a consciência no chão, dez
    /// minutos de truques não mexem em `Vida` nem em nenhuma suspeita, e não geram flagrante.
    #[test]
    fn nenhum_truque_muda_o_mundo() {
        use crate::jogo::vida::Flagrante;
        let mut app = App::new();
        let mut vida = Vida::default();
        vida.consciencia = 5.0;
        app.insert_resource(vida)
            .init_resource::<Fim>()
            .init_resource::<Opcoes>()
            .init_resource::<Paranoia>()
            .init_resource::<Time>()
            .add_message::<Pisada>()
            .add_message::<Som>()
            .add_message::<Flagrante>()
            .add_systems(Update, assombrar);
        // O jogador anda, olhando para -Z. À frente, gente que vem na direção dele e duas rodas;
        // atrás, gente que vai embora.
        let mut jogador = Jogador::default();
        jogador.rapidez = 1.3;
        app.world_mut().spawn((Transform::from_xyz(0.0, 1.7, 0.0), jogador));
        let de_frente = Quat::from_rotation_y(std::f32::consts::PI);
        for k in 0..40u64 {
            let (coluna, fila) = ((k % 5) as f32 - 2.0, (k / 5) as f32);
            let mut pessoa = Pessoa::de_teste(k);
            let em = if k < 10 {
                pessoa.em_roda();
                Vec3::new(coluna * 0.9, 0.0, -5.0 - fila * 4.0)
            } else if k < 30 {
                Vec3::new(coluna * 1.6, 0.0, -3.0 - fila * 1.5)
            } else {
                Vec3::new(coluna * 1.2, 0.0, 3.0 + (fila - 6.0) * 2.0)
            };
            app.world_mut().spawn((pessoa, Transform::from_translation(em).with_rotation(de_frente)));
        }
        let antes = app.world().resource::<Vida>().clone();
        let mut fitaram = 0;
        let mut vistos = Vec::new();
        for quadro in 0..6000 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(100));
            if quadro % 6 == 0 {
                app.world_mut().write_message(Pisada { pe: quadro / 6 % 2, forca: 0.4, chao: crate::mundo::mapa::Chao::Pedra, ruido: 4.0 });
            }
            app.update();
            if let Some(truque) = app.world().resource::<Paranoia>().ultimo.filter(|t| !vistos.contains(t)) {
                vistos.push(truque);
            }
            let agora = app.world().resource::<Time>().elapsed_secs();
            let mut gente = app.world_mut().query::<&Pessoa>();
            for p in gente.iter(app.world()) {
                assert_eq!(p.suspeita, 0.0, "o olhar imaginado virou suspeita");
                fitaram += (agora < p.fita.1) as u32;
            }
        }
        let p = app.world().resource::<Paranoia>();
        assert!(fitaram > 50 && p.feitos > 10 && p.praca, "quase nada foi para a cena: {} feitos, praça {}", p.feitos, p.praca);
        assert_eq!(vistos.len(), Truque::TODOS.len(), "faltou encenar algum: {vistos:?}");
        assert_eq!(*app.world().resource::<Vida>(), antes, "a paranoia mexeu na vida");
        assert!(app.world().resource::<Messages<Flagrante>>().is_empty(), "o imaginado virou flagrante");
    }
}
