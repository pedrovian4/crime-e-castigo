//! Briga de rua. Ninguém tem barra de vida: cada um tem equilíbrio e vontade. O golpe tem três
//! tempos (preparo, contato, volta) e só acerta se o punho tocou o corpo. Bater é possível, é
//! físico e quase nunca compensa: a mão dói, a rua olha, o outro guarda rancor.
//!
//! A regra é pura e fica no começo do arquivo; os sistemas, no fim, só a traduzem em corpo,
//! som e fala. O que cada tipo de gente faz está em `assets/briga.ron`.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    atmosfera::luz::Relogio,
    interface::entrada::{Acao, Intencao},
    jogo::{
        conversa::Conversa,
        eu::{Gesto, Maos},
        eventos::Historia,
        furto::MaoAlheia,
        impacto::{Contato, Impacto},
        jogador::Jogador,
        sinais::Sinais,
        vida::{ALTURA_DA_BOCA, Dicas, Empurrao, Fala, Fase, Fim, Flagrante, Som, Susto, Vida},
    },
    mundo::mapa::{Colisao, Sorte},
    povo::{
        gente::Tipo,
        gestos,
        memoria::{Feito, Lembranca},
        multidao::{self, Estado, Pessoa},
    },
};

/// Quanto tempo o ombro do outro avisa antes de o golpe chegar.
pub const ANUNCIO: f32 = 0.36;
/// De quão longe o golpe do outro alcança, de pé a pé.
const ALCANCE_DELE: f32 = 1.2;
/// Depois de tanto tempo alguém separa, se há quem; e de qualquer jeito a briga acaba.
pub const SEPARAM: f32 = 14.0;
pub const LIMITE: f32 = 26.0;
/// No máximo dois batem por vez.
const BATEM: usize = 2;
/// O fim de quem derruba alguém a machado na rua, quando a polícia chega.
const PRESO_PELO_FERRO: &str = "PRISÃO\n\nPegaram-no a duas ruas dali, com o machado ainda na mão. Não negou nada.\nUm golpe no meio da rua, à vista de todos: nem teoria, nem segredo.\nOito anos de trabalhos forçados na Sibéria.";
/// Quanto tempo no chão sem se mexer encerra a briga.
const FICA_NO_CHAO: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Golpe {
    /// Tapa ou soco curto: um toque no botão.
    Tapa,
    /// Soco com o ombro: o botão segurado.
    Soco,
    Empurrao,
    /// Garrafa, pedra, o que estiver na mão.
    Objeto,
    Machado,
}

#[derive(Clone, Copy, Debug)]
pub struct Tempos {
    pub preparo: f32,
    pub contato: f32,
    pub volta: f32,
    /// Do eixo do corpo ao fim do braço, em metros.
    pub alcance: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tempo {
    Preparo,
    Contato,
    Volta,
    Fim,
}

impl Golpe {
    pub const fn tempos(self) -> Tempos {
        let (preparo, contato, volta, alcance) = match self {
            Golpe::Tapa => (0.12, 0.08, 0.25, 0.75),
            Golpe::Soco => (0.30, 0.10, 0.45, 0.85),
            Golpe::Empurrao => (0.17, 0.10, 0.30, 0.80),
            Golpe::Objeto => (0.25, 0.08, 0.40, 0.90),
            Golpe::Machado => (0.45, 0.10, 0.70, 1.20),
        };
        Tempos { preparo, contato, volta, alcance }
    }

    pub fn dura(self) -> f32 {
        let t = self.tempos();
        t.preparo + t.contato + t.volta
    }

    /// Em que tempo do golpe se está a `t` segundos do começo. Só o do meio acerta.
    pub fn tempo(self, t: f32) -> Tempo {
        let tempos = self.tempos();
        if t < tempos.preparo {
            Tempo::Preparo
        } else if t < tempos.preparo + tempos.contato {
            Tempo::Contato
        } else if t < self.dura() {
            Tempo::Volta
        } else {
            Tempo::Fim
        }
    }

    /// Quanto equilíbrio tira de um tronco firme.
    pub const fn peso(self) -> f32 {
        match self {
            Golpe::Tapa => 0.16,
            Golpe::Soco => 0.42,
            Golpe::Empurrao => 0.5,
            Golpe::Objeto => 0.65,
            Golpe::Machado => 20.0,
        }
    }

    /// Quanto fôlego custa a quem bate.
    pub const fn custo(self) -> f32 {
        match self {
            Golpe::Tapa => 0.04,
            Golpe::Soco => 0.09,
            Golpe::Empurrao => 0.05,
            Golpe::Objeto => 0.08,
            Golpe::Machado => 0.14,
        }
    }

    /// O raio da esfera que acompanha o punho, e quanto ela vai além dele (a garrafa, o ferro).
    pub const fn ponta(self) -> (f32, f32) {
        match self {
            Golpe::Objeto => (0.08, 0.10),
            Golpe::Machado => (0.15, 0.42),
            _ => (0.06, 0.0),
        }
    }

    /// O que a rua acha de ver isto.
    const fn gravidade(self) -> f32 {
        match self {
            Golpe::Tapa => 8.0,
            Golpe::Soco | Golpe::Empurrao => 14.0,
            Golpe::Objeto => 26.0,
            Golpe::Machado => 30.0,
        }
    }
}

/// Onde vai o punho a `t` segundos do começo do golpe, no referencial do olhar: (para o lado
/// da mão que bate, para cima, para a frente), em metros a partir dos olhos. A pose das mãos
/// (`eu.rs`) e o teste de contato leem a mesma curva.
pub fn trajeto(golpe: Golpe, t: f32) -> Vec3 {
    let tempos = golpe.tempos();
    let descanso = Vec3::new(0.17, -0.24, 0.26);
    let (recuo, longe) = match golpe {
        Golpe::Tapa => (Vec3::new(0.30, -0.10, 0.14), Vec3::new(-0.05, -0.07, tempos.alcance - 0.12)),
        Golpe::Soco => (Vec3::new(0.24, -0.20, 0.05), Vec3::new(0.02, -0.08, tempos.alcance - 0.12)),
        Golpe::Empurrao => (Vec3::new(0.17, -0.22, 0.20), Vec3::new(0.17, -0.20, tempos.alcance - 0.18)),
        // O que pesa sobe e desce: a ponta vai além da mão.
        Golpe::Objeto => (Vec3::new(0.26, 0.12, 0.14), Vec3::new(0.06, -0.20, tempos.alcance - 0.28)),
        // O machado desce até o peito de quem é alto: gente baixa não fica por baixo do arco.
        Golpe::Machado => (Vec3::new(0.26, 0.16, 0.20), Vec3::new(0.06, -0.50, tempos.alcance - 0.68)),
    };
    let suave = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    if t < tempos.preparo {
        descanso.lerp(recuo, suave(t / tempos.preparo))
    } else if t < tempos.preparo + tempos.contato {
        recuo.lerp(longe, (t - tempos.preparo) / tempos.contato)
    } else {
        longe.lerp(descanso, suave((t - tempos.preparo - tempos.contato) / tempos.volta))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Onde {
    Cabeca,
    Tronco,
    Braco,
}

/// O corpo de quem pode levar o golpe: onde estão os pés e quanto ele mede.
#[derive(Clone, Copy, Debug)]
pub struct Vulto {
    pub pes: Vec3,
    pub altura: f32,
}

impl Vulto {
    /// Onde a esfera de raio `raio`, indo de `de` a `ate` neste quadro, toca o corpo. Varre o
    /// caminho inteiro: um quadro lento não atravessa ninguém, um rápido não inventa acerto.
    /// Os braços pendem dos lados do tronco: só contam se o golpe passou por eles sem chegar
    /// ao peito, ou parou neles (`fim`: o braço de quem bate já se estendeu todo).
    pub fn tocado(&self, de: Vec3, ate: Vec3, raio: f32, fim: bool) -> Option<Onde> {
        let h = self.altura;
        let cabeca = self.pes + Vec3::Y * 0.925 * h;
        // O tronco vai do quadril ao pescoço: entre o queixo e o ombro não sobra vão.
        let (baixo, alto) = (self.pes + Vec3::Y * 0.55 * h, self.pes + Vec3::Y * 0.86 * h);
        let (r_cabeca, r_tronco, r_braco) = (0.065 * h, 0.10 * h, 0.155 * h);
        let passos = (de.distance(ate) / 0.02).ceil().max(1.0) as usize;
        // No braço: em que passo a esfera esteve mais perto do eixo do corpo.
        let mut no_braco: Option<(usize, f32)> = None;
        for k in 0..=passos {
            let p = de.lerp(ate, k as f32 / passos as f32);
            if p.distance(cabeca) < r_cabeca + raio {
                return Some(Onde::Cabeca);
            }
            // O ponto do eixo do tronco mais perto da esfera.
            let eixo = alto - baixo;
            let no_eixo = baixo + eixo * ((p - baixo).dot(eixo) / eixo.length_squared()).clamp(0.0, 1.0);
            let d = p.distance(no_eixo);
            // Acima dos ombros o tronco afina em pescoço: quem mira o rosto não para no colarinho.
            let largura = if p.y > alto.y { 0.07 * h } else { r_tronco };
            if d < largura + raio {
                return Some(Onde::Tronco);
            }
            // Os braços vão do ombro ao quadril, não acima nem abaixo.
            if d < r_braco + raio && (baixo.y..=alto.y).contains(&p.y) && no_braco.is_none_or(|(_, perto)| d < perto) {
                no_braco = Some((k, d));
            }
        }
        // Ainda se aproximando do corpo: o golpe segue, e o quadro que vem dirá onde pegou.
        no_braco.filter(|&(k, _)| fim || k < passos).map(|_| Onde::Braco)
    }
}

/// O que um golpe faz a quem o leva.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Desfecho {
    Segue,
    Cambaleia,
    Cai,
    Foge,
    Implora,
    Desiste,
}

#[derive(Clone, Copy, Debug)]
pub struct Lutador {
    /// 1 firme, 0 no chão. Volta 0,25 por segundo depois de um instante sem apanhar.
    pub equilibrio: f32,
    /// Quanto ainda quer brigar. Só desce.
    pub vontade: f32,
    /// Quanto aguenta: divide o que cada golpe tira.
    pub firmeza: f32,
    pub quedas: u32,
    /// Há quanto tempo levou o último golpe.
    sossego: f32,
}

impl Lutador {
    pub fn novo(firmeza: f32, vontade: f32) -> Self {
        Self { equilibrio: 1.0, vontade, firmeza, quedas: 0, sossego: 9.0 }
    }

    /// O jogador: um estudante magro que não come direito. Cai fácil, e levanta uma vez.
    pub fn proprio() -> Self {
        Self::novo(1.0, 2.0)
    }

    /// Leva um golpe de peso `peso`. Na cabeça tira mais; de costas ou no meio de um passo,
    /// o dobro; com a guarda alta, um terço. Devolve só o que o corpo faz: seguir, cambalear, cair.
    pub fn levar(&mut self, peso: f32, onde: Onde, desprevenido: bool, guarda: bool) -> Desfecho {
        let parte = match onde {
            Onde::Cabeca => 1.5,
            Onde::Tronco => 1.0,
            Onde::Braco => 0.5,
        };
        let dano = peso * parte * if desprevenido { 2.0 } else { 1.0 } * if guarda { 1.0 / 3.0 } else { 1.0 } / self.firmeza;
        self.equilibrio -= dano;
        self.vontade -= 0.5 * dano;
        self.sossego = 0.0;
        if self.equilibrio <= 0.0 {
            // Quem cai uma vez raramente volta.
            self.equilibrio = 0.0;
            self.quedas += 1;
            self.vontade -= 0.6;
            Desfecho::Cai
        } else if self.equilibrio < 0.4 {
            Desfecho::Cambaleia
        } else {
            Desfecho::Segue
        }
    }

    /// Errou: o braço passa, o corpo vai atrás e desequilibra.
    pub fn errar(&mut self, golpe: Golpe) {
        self.equilibrio = (self.equilibrio - 0.3 * golpe.peso().min(0.6)).max(0.05);
    }

    pub fn passar(&mut self, dt: f32) {
        self.sossego += dt;
        if self.sossego > 0.6 {
            self.equilibrio = (self.equilibrio + 0.25 * dt).min(1.0);
        }
    }

    /// Levanta do chão, ainda mal das pernas.
    pub fn levantar(&mut self) {
        self.equilibrio = self.equilibrio.max(0.5);
    }

    pub fn entregue(&self) -> bool {
        self.vontade <= 0.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum Revide {
    Logo,
    Xinga,
    Hesita,
    Adverte,
    Esbofeteia,
    Bengala,
    Chuta,
}

impl Revide {
    /// Quantos golpes dá antes de largar; `None` é até não querer mais.
    fn limite(self) -> Option<u32> {
        matches!(self, Revide::Esbofeteia | Revide::Bengala | Revide::Chuta).then_some(1)
    }

    /// Quanto demora a partir para cima.
    fn demora(self) -> f32 {
        match self {
            Revide::Logo | Revide::Chuta => 0.5,
            Revide::Esbofeteia => 0.35,
            Revide::Hesita => 1.6,
            _ => 0.9,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum Apanha {
    ChamaAmigos,
    GritaPega,
    Senta,
    Apito,
    Rua,
    NaoLevanta,
    Corre,
}

impl Apanha {
    /// Como larga a briga quem não quer mais.
    pub fn entrega(self) -> Desfecho {
        match self {
            Apanha::Corre | Apanha::Rua | Apanha::GritaPega => Desfecho::Foge,
            Apanha::Senta | Apanha::NaoLevanta => Desfecho::Implora,
            Apanha::ChamaAmigos | Apanha::Apito => Desfecho::Desiste,
        }
    }
}

/// A linha de um tipo de gente na tabela.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Ficha {
    pub revide: Revide,
    pub apanha: Apanha,
    pub forca: f32,
    pub mira: f32,
    pub firmeza: f32,
    pub vontade: f32,
}

/// Contra criança, a mão não desce: nenhum golpe, nenhuma arma.
pub fn mao_desce(tipo: Tipo) -> bool {
    tipo != Tipo::Menino
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Passo {
    Espera,
    /// O ombro recua: o golpe vem daqui a [`ANUNCIO`].
    Anuncia,
    /// O golpe chega agora.
    Bate,
    /// Pelas costas não se soca: segura-se.
    Agarra,
    /// Deu os golpes que tinha a dar.
    Larga,
}

/// Quem briga com o jogador: o que aguenta e quando bate.
#[derive(Clone, Copy, Debug)]
pub struct Rival {
    pub lutador: Lutador,
    pub ficha: Ficha,
    proximo: f32,
    bate_em: Option<f32>,
    pub golpes: u32,
}

impl Rival {
    pub fn novo(ficha: Ficha, agora: f32) -> Self {
        Self { lutador: Lutador::novo(ficha.firmeza, ficha.vontade), ficha, proximo: agora + ficha.revide.demora(), bate_em: None, golpes: 0 }
    }

    /// O que ele faz neste instante. `ao_alcance`: o jogador está a um braço; `pelas_costas`:
    /// o jogador não o vê. O golpe anunciado chega de qualquer jeito, e quem recuou não o leva.
    pub fn viver(&mut self, agora: f32, ao_alcance: bool, pelas_costas: bool, sorte: &mut Sorte) -> Passo {
        if let Some(quando) = self.bate_em {
            if agora < quando {
                return Passo::Espera;
            }
            self.bate_em = None;
            self.golpes += 1;
            self.proximo = agora + sorte.entre(0.75, 1.5);
            return Passo::Bate;
        }
        if self.ficha.revide.limite().is_some_and(|n| self.golpes >= n) {
            return Passo::Larga;
        }
        if agora < self.proximo || !ao_alcance {
            return Passo::Espera;
        }
        if pelas_costas {
            self.proximo = agora + 1.2;
            return Passo::Agarra;
        }
        self.bate_em = Some(agora + ANUNCIO);
        Passo::Anuncia
    }

    /// Cambaleou ou caiu: o golpe que vinha não vem, e o próximo demora.
    pub fn atordoar(&mut self, agora: f32, dura: f32) {
        self.bate_em = None;
        self.proximo = self.proximo.max(agora + dura + 0.3);
    }

    /// O golpe dele alcança quem está a `distancia`? A mira decide o resto.
    pub fn acerta(&self, distancia: f32, sorte: &mut Sorte) -> bool {
        distancia <= ALCANCE_DELE && sorte.entre(0.0, 1.0) < self.ficha.mira
    }
}

/// Como uma briga acaba.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Final {
    /// Os outros não querem mais.
    Desistiram,
    /// O jogador ficou no chão.
    Ficou,
    /// O jogador apagou.
    Perdeu,
    Separaram,
    Guarda,
    Fugiu,
    Cansaram,
}

/// O relógio da briga: alguém separa se há quem, e de qualquer jeito ela não passa do limite.
pub fn prazo(dura: f32, ha_quem_separe: bool) -> Option<Final> {
    if dura >= LIMITE {
        Some(Final::Cansaram)
    } else if dura >= SEPARAM && ha_quem_separe {
        Some(Final::Separaram)
    } else {
        None
    }
}

/// As falas e a tabela de `assets/briga.ron`.
#[derive(Resource, Deserialize)]
pub struct Tabela {
    pub tipos: HashMap<Tipo, Ficha>,
    revida: HashMap<Tipo, Vec<String>>,
    xinga: Vec<String>,
    desiste: Vec<String>,
    implora: Vec<String>,
    foge: Vec<String>,
    venceu: Vec<String>,
    cansou: Vec<String>,
    separam: Vec<String>,
    torcida: Vec<String>,
    rua: Vec<String>,
    amigos: Vec<String>,
    pega: Vec<String>,
    apito: Vec<String>,
    guarda: Vec<String>,
    nao: Vec<String>,
    na_parede: Vec<String>,
    no_chao: Vec<String>,
    acordou: Vec<String>,
    depois: Vec<String>,
    matou: Vec<String>,
    ameaca: Vec<String>,
    perdao: Vec<String>,
    perdoa: Vec<String>,
}

impl Tabela {
    pub fn ler(texto: &str) -> Result<Self, String> {
        let tabela: Self = ron::from_str(texto).map_err(|e| format!("briga.ron: {e}"))?;
        for tipo in Tipo::TODOS {
            let ficha = tabela.tipos.get(&tipo).ok_or(format!("briga.ron: falta a ficha de {tipo:?}"))?;
            if !(ficha.firmeza > 0.0 && ficha.vontade > 0.0 && (0.0..=1.0).contains(&ficha.mira) && ficha.forca >= 0.0) {
                return Err(format!("briga.ron: {tipo:?} tem números que não servem"));
            }
            if tabela.revida.get(&tipo).is_none_or(Vec::is_empty) {
                return Err(format!("briga.ron: {tipo:?} não tem o que dizer quando revida"));
            }
        }
        let listas = [
            &tabela.xinga, &tabela.desiste, &tabela.implora, &tabela.foge, &tabela.venceu, &tabela.cansou, &tabela.separam, &tabela.torcida,
            &tabela.rua, &tabela.amigos, &tabela.pega, &tabela.apito, &tabela.guarda, &tabela.nao, &tabela.na_parede, &tabela.no_chao,
            &tabela.acordou, &tabela.depois, &tabela.matou, &tabela.ameaca, &tabela.perdao, &tabela.perdoa,
        ];
        if listas.iter().any(|l| l.is_empty()) {
            return Err("briga.ron: há uma lista de falas vazia".into());
        }
        Ok(tabela)
    }
}

fn uma<'a>(lista: &'a [String], sorte: &mut Sorte) -> &'a str {
    &lista[sorte.ate(lista.len())]
}

// ---------------------------------------------------------------------------------------------
// Daqui para baixo, o jogo: quem bate, quem apanha, a roda em volta.
// ---------------------------------------------------------------------------------------------

/// Alguém que entrou na história: apanhou, foi ofendido, veio acudir.
struct Envolvido {
    quem: Entity,
    rival: Rival,
    /// Está brigando, ou só apanhou.
    luta: bool,
    /// Já largou a briga, e como.
    saiu: bool,
    lembrado: bool,
    reagiu: bool,
}

/// O golpe do jogador em curso.
struct Curso {
    golpe: Golpe,
    mao: usize,
    /// Até que instante do golpe o caminho da ponta já foi varrido.
    varrido: f32,
    /// Já encontrou alguém, uma parede, ou o vazio.
    resolvido: bool,
    /// Já passou do preparo: o que era toque virou soco curto, o que era segurar virou soco.
    decidido: bool,
    /// Diante de uma criança: o gesto para no ar.
    recusa: bool,
    custou: bool,
}

/// A briga em curso, e o que as mãos do jogador fazem nela.
#[derive(Resource)]
pub struct Briga {
    curso: Option<Curso>,
    mao: usize,
    /// A guarda, de 0 a 1: os antebraços à frente do rosto.
    pub guarda: f32,
    pub eu: Lutador,
    envolvidos: Vec<Envolvido>,
    /// Quem só xingou: na segunda ofensa, briga.
    ofendidos: Vec<(Entity, f32)>,
    /// O que os outros sistemas pediram: ofensas e golpes.
    ofensas: Vec<Entity>,
    /// Quem apanhou e tem quem acuda: onde, e de que jeito.
    socorro: Vec<(Vec2, Apanha)>,
    pedido: Option<Golpe>,
    desde: Option<f32>,
    longe: f32,
    torcida: f32,
    /// Desde quando o jogador está no chão.
    no_chao: Option<f32>,
    /// O apagão de quem perdeu: desde quando, e se a conta já foi cobrada.
    apagao: Option<(f32, bool)>,
    /// Seguro pelos braços até aqui.
    seguro_ate: f32,
    /// As mãos tremem depois: de 1 a 0 em um minuto.
    pub abalo: f32,
    /// Quem o jogador segura pelo casaco.
    pub agarra: Option<Entity>,
    /// Gente de cena, fora da multidão, que o golpe também encontra: o nome e o vulto. Quem
    /// dirige a cena escreve a cada quadro.
    pub figurantes: Vec<(&'static str, Vulto)>,
    /// Os figurantes que o golpe encontrou: quem, com quê, onde. Quem dirige a cena recolhe.
    pub atingidos: Vec<(&'static str, Golpe, Onde)>,
    /// A portas fechadas: erguer o machado não assusta a rua do outro lado da parede.
    pub a_portas_fechadas: bool,
    sorte: Sorte,
}

impl Default for Briga {
    fn default() -> Self {
        Self {
            curso: None,
            mao: 1,
            guarda: 0.0,
            eu: Lutador::proprio(),
            envolvidos: Vec::new(),
            ofendidos: Vec::new(),
            ofensas: Vec::new(),
            socorro: Vec::new(),
            pedido: None,
            desde: None,
            longe: 0.0,
            torcida: 0.0,
            no_chao: None,
            apagao: None,
            seguro_ate: 0.0,
            abalo: 0.0,
            agarra: None,
            figurantes: Vec::new(),
            atingidos: Vec::new(),
            a_portas_fechadas: false,
            sorte: Sorte::nova(1865),
        }
    }
}

impl Briga {
    /// Há gente brigando com o jogador agora.
    pub fn acesa(&self) -> bool {
        self.envolvidos.iter().any(|e| e.luta && !e.saiu)
    }

    /// O jogador ofendeu alguém: empurrou, insultou. O que vem depois depende de quem é.
    pub fn ofender(&mut self, quem: Entity) {
        self.ofensas.push(quem);
    }

    /// As mãos pedem um golpe com o que seguram (o machado, a garrafa).
    pub fn pedir(&mut self, golpe: Golpe) {
        self.pedido = Some(golpe);
    }

    /// O jogador está no chão, ou apagado.
    pub fn caido(&self) -> bool {
        self.no_chao.is_some() || self.apagao.is_some()
    }

    fn envolver(&mut self, quem: Entity, ficha: Ficha, agora: f32, luta: bool) -> &mut Envolvido {
        let i = match self.envolvidos.iter().position(|e| e.quem == quem) {
            Some(i) => i,
            None => {
                self.envolvidos.push(Envolvido { quem, rival: Rival::novo(ficha, agora), luta: false, saiu: false, lembrado: false, reagiu: false });
                self.envolvidos.len() - 1
            }
        };
        let e = &mut self.envolvidos[i];
        if luta && !e.luta && !e.saiu {
            e.luta = true;
            e.rival.proximo = agora + ficha.revide.demora();
        }
        e
    }

    fn batendo(&self) -> usize {
        self.envolvidos.iter().filter(|e| e.luta && !e.saiu).count()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Briga>()
        .add_systems(PreStartup, carregar)
        .add_systems(Update, (ensaiar, golpear, revidar, encerrar).chain().in_set(Fase::Gente).after(multidao::contato));
}

fn carregar(mut commands: Commands) -> Result {
    let caminho = bevy::asset::io::file::FileAssetReader::get_base_path().join("assets/briga.ron");
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?;
    commands.insert_resource(Tabela::ler(&texto)?);
    Ok(())
}

/// `--briga TIPO`: aos três segundos, o mais próximo desse tipo vem brigar. Para ensaiar sem
/// ter de achar quem provocar.
fn ensaiar(tempo: Res<Time>, config: Res<crate::config::Config>, tabela: Res<Tabela>, mut briga: ResMut<Briga>, mut jogador: Single<&mut Jogador>, gente: Query<(Entity, &Pessoa, &Transform)>, mut feito: Local<bool>) {
    let Some(tipo) = config.briga.as_ref().and_then(|nome| ron::from_str::<Tipo>(nome).ok()) else { return };
    // No ensaio não há mão no mouse: o olhar acompanha quem vem.
    if let Some(rival) = briga.envolvidos.iter().find(|e| e.luta && !e.saiu).and_then(|e| gente.get(e.quem).ok()).filter(|_| !briga.caido()) {
        let (de, alvo) = (jogador.em, rival.2.translation.xz());
        jogador.olhar_para(de, alvo, 1.5);
    }
    if *feito || tempo.elapsed_secs() < 3.0 {
        return;
    }
    let perto = gente
        .iter()
        .filter(|(_, p, _)| p.tipo == tipo && !p.recolhido && p.estado == Estado::Andando)
        .min_by(|a, b| a.2.translation.xz().distance_squared(jogador.em).total_cmp(&b.2.translation.xz().distance_squared(jogador.em)));
    if let Some((quem, _, lugar)) = perto.filter(|(.., t)| t.translation.xz().distance(jogador.em) < 25.0) {
        *feito = true;
        debug!("ensaio: {tipo:?} a {:.1} m vem brigar", lugar.translation.xz().distance(jogador.em));
        let agora = tempo.elapsed_secs();
        briga.envolver(quem, tabela.tipos[&tipo], agora, true);
        briga.desde = Some(agora);
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Recados<'w> {
    sons: MessageWriter<'w, Som>,
    falar: MessageWriter<'w, Fala>,
    flagrantes: MessageWriter<'w, Flagrante>,
    empurroes: MessageWriter<'w, Empurrao>,
    impactos: MessageWriter<'w, Impacto>,
    lembrancas: MessageWriter<'w, Lembranca>,
    sustos: MessageWriter<'w, Susto>,
    notas: MessageWriter<'w, crate::diario::Nota>,
}

/// As mãos do jogador: o golpe com seus três tempos, a guarda, o agarrão.
fn golpear(
    tempo: Res<Time>,
    tabela: Res<Tabela>,
    (colisao, conversa, mao_alheia, fim): (Res<Colisao>, Res<Conversa>, Res<MaoAlheia>, Res<Fim>),
    mut intencao: ResMut<Intencao>,
    mut briga: ResMut<Briga>,
    mut maos: ResMut<Maos>,
    (mut vida, mut historia, mut dicas): (ResMut<Vida>, ResMut<Historia>, ResMut<Dicas>),
    jogador: Single<(&mut Jogador, &Transform)>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut recados: Recados,
) {
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    let (mut jogador, camera) = jogador.into_inner();
    let briga = &mut *briga;
    let aqui = jogador.em;
    let frente = jogador.frente();
    briga.eu.passar(dt);
    briga.abalo = (briga.abalo - dt / 60.0).max(0.0);
    let livre = fim.0.is_none() && !conversa.aberta() && !mao_alheia.ocupada() && !briga.caido() && agora >= briga.seguro_ate && maos.aberto < 0.3;

    // A guarda: botão direito segurado, de mãos vazias.
    let quer_guarda = livre && maos.segura.is_none() && briga.curso.is_none() && briga.agarra.is_none() && intencao.segurando(Acao::Atirar);
    briga.guarda = (briga.guarda + if quer_guarda { dt } else { -dt } / 0.15).clamp(0.0, 1.0);
    maos.guarda = briga.guarda;

    // Quem está à frente, a um braço: é a quem o golpe se dirige.
    let diante = |gente: &Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>, alcance: f32| {
        gente
            .iter()
            .filter(|(_, p, _)| !p.recolhido)
            .map(|(e, p, t)| (e, p.tipo, t.translation.xz() - aqui))
            .filter(|(.., ate)| ate.length() < alcance && ate.normalize_or_zero().dot(frente) > 0.6)
            .min_by(|a, b| a.2.length().total_cmp(&b.2.length()))
    };

    // Começa um golpe: o botão de usar com as mãos vazias, ou o pedido de quem segura algo.
    let pedido = briga.pedido.take().or_else(|| (intencao.usar && maos.segura.is_none()).then_some(Golpe::Tapa));
    if let Some(golpe) = pedido.filter(|_| livre && briga.curso.is_none() && !maos.ocupadas(agora) && briga.agarra.is_none()) {
        intencao.usar = false;
        let mao = if golpe == Golpe::Tapa { briga.mao } else { 1 };
        briga.mao = 1 - briga.mao;
        let recusa = diante(&gente, golpe.tempos().alcance + 0.55).is_some_and(|(_, tipo, _)| !mao_desce(tipo));
        briga.curso = Some(Curso { golpe, mao, varrido: 0.0, resolvido: false, decidido: false, recusa, custou: false });
        maos.gesticular(Gesto::Bate(golpe, mao), agora);
        recados.notas.write(crate::diario::Nota::Agiu(if golpe == Golpe::Machado { "golpeou" } else { "bateu" }));
        if golpe == Golpe::Machado && !briga.a_portas_fechadas {
            // Erguer já basta: quem vê se cala, recua, corre.
            recados.sustos.write(Susto { em: camera.translation, raio: 14.0 });
        }
    }

    // O golpe em curso.
    if let Some(mut curso) = briga.curso.take() {
        let fase = maos.fase(agora).filter(|(gesto, _)| *gesto == Gesto::Bate(curso.golpe, curso.mao));
        let mut segue = fase.is_some();
        if let Some((_, parte)) = fase {
            let mut t = parte * curso.golpe.dura();
            let tempos = curso.golpe.tempos();
            if !curso.decidido {
                match curso.golpe {
                    // Segurou até o fim do preparo curto: o tapa vira soco com o ombro.
                    Golpe::Tapa if t >= tempos.preparo => {
                        curso.decidido = true;
                        if intencao.segurando(Acao::Usar) && !curso.recusa {
                            curso.golpe = Golpe::Soco;
                            maos.trocar_gesto(Gesto::Bate(Golpe::Soco, curso.mao));
                            t = maos.fase(agora).map_or(t, |(_, parte)| parte * Golpe::Soco.dura());
                        }
                    }
                    // O machado só desce para quem segura o botão até o fim: soltar é desistir.
                    Golpe::Machado if curso.golpe.tempo(t) == Tempo::Preparo && !intencao.segurando(Acao::Usar) && t > 0.1 => {
                        maos.parar();
                        segue = false;
                    }
                    _ if t >= tempos.preparo => curso.decidido = true,
                    _ => {}
                }
            }
            let tempos = curso.golpe.tempos();
            // Diante de uma criança o gesto para no ar.
            if segue && curso.recusa && t >= tempos.preparo * 0.8 {
                maos.parar();
                historia.pensamentos.push_back(uma(&tabela.nao, &mut briga.sorte).into());
                vida.pesar(-1.0);
                segue = false;
            }
            if segue && !curso.custou && t >= tempos.preparo {
                curso.custou = true;
                jogador.folego = (jogador.folego - curso.golpe.custo()).max(0.0);
            }
            // A ponta do golpe no mundo, pela mesma curva que move a mão.
            let lado = if curso.mao == 1 { 1.0 } else { -1.0 };
            let (raio, haste) = curso.golpe.ponta();
            let ponto_em = |t: f32, parte: f32| {
                let p = trajeto(curso.golpe, t);
                camera.translation + camera.right() * (lado * p.x) + camera.up() * p.y + camera.forward() * (p.z + haste * parte)
            };
            let ponto = |t: f32| ponto_em(t, 1.0);
            // Coisa de cabo comprido pega com o ferro e com o cabo: quem está colado não escapa por dentro.
            let partes: &[f32] = if haste > 0.3 { &[1.0, 0.6, 0.2] } else { &[1.0] };
            // Varre o contato inteiro, do ponto em que parou até onde o golpe está: o quadro
            // lento não pula pedaço, e o que cai depois do contato ainda fecha o caminho.
            let fim_do_contato = tempos.preparo + tempos.contato;
            let (de_t, ate_t) = (curso.varrido.max(tempos.preparo), t.min(fim_do_contato));
            if segue && !curso.resolvido && ate_t > de_t {
                let ponta = ponto(ate_t);
                let chegou = ate_t >= fim_do_contato;
                let toca = |vulto: Vulto| partes.iter().find_map(|parte| vulto.tocado(ponto_em(de_t, *parte), ponto_em(ate_t, *parte), raio, chegou));
                curso.varrido = ate_t;
                let tocado = gente
                    .iter_mut()
                    .filter(|(_, p, _)| !p.recolhido && p.tombado <= agora)
                    .filter(|(.., t)| t.translation.xz().distance_squared(aqui) < 9.0)
                    .filter_map(|(e, p, t)| toca(Vulto { pes: t.translation, altura: 1.72 * p.porte }).map(|onde| (e, p, t, onde)))
                    .min_by(|a, b| a.2.translation.distance_squared(ponta).total_cmp(&b.2.translation.distance_squared(ponta)));
                let figurante = briga.figurantes.iter().find_map(|(nome, vulto)| toca(*vulto).map(|onde| (*nome, onde)));
                if let Some((nome, onde)) = figurante.filter(|_| tocado.is_none()) {
                    // Quem dirige a cena decide o que isto quer dizer; aqui só o tranco na mão.
                    curso.resolvido = true;
                    briga.atingidos.push((nome, curso.golpe, onde));
                    recados.impactos.write(Impacto::novo(Contato::Pancada, Vec3::NEG_Z, curso.golpe.peso().min(1.0)).com_pausa());
                    recados.sons.write(Som::aqui("baque", 0.8));
                } else if let Some((quem, mut p, lugar, onde)) = tocado {
                    curso.resolvido = true;
                    acertar(briga, &tabela, &mut vida, &mut historia, &mut maos, &mut recados, agora, aqui, frente, curso.golpe, onde, quem, &mut p, lugar, jogador.ofegante());
                } else if ate_t >= fim_do_contato && colisao.raio_parede(aqui, frente, tempos.alcance - 0.1).is_some() && curso.golpe != Golpe::Machado {
                    // Bater em parede dói na mão, e só nela.
                    curso.resolvido = true;
                    recados.impactos.write(Impacto::novo(Contato::Pancada, Vec3::NEG_Z, 0.8).com_pausa());
                    recados.sons.write(Som::aqui("baque", 0.7));
                    historia.pensamentos.push_back(uma(&tabela.na_parede, &mut briga.sorte).into());
                    briga.abalo = briga.abalo.max(0.3);
                }
            }
            // Errou, errou: o braço passa e o corpo vai atrás.
            if segue && !curso.resolvido && t >= fim_do_contato {
                curso.resolvido = true;
                briga.eu.errar(curso.golpe);
                let perto = gente.iter().map(|(_, _, t)| t.translation.xz() - aqui).min_by(|a, b| a.length().total_cmp(&b.length()));
                debug!("{:?} no vazio; o mais perto em {:.2?}, olhando para {frente:.2}; figurantes {:.2?}, olhos {:.2}", curso.golpe, perto, briga.figurantes.iter().map(|(n, v)| (*n, v.pes - camera.translation, v.altura)).collect::<Vec<_>>(), camera.translation);
            }
        }
        if segue {
            briga.curso = Some(curso);
        }
    }

    // Quem ele segura pelo casaco: enquanto o botão de empurrar continua apertado.
    if let Some(quem) = briga.agarra {
        let solta = !intencao.segurando(Acao::Empurrar) || !livre || jogador.folego <= 0.02;
        match gente.get_mut(quem) {
            Ok((_, mut p, lugar)) if !solta && lugar.translation.xz().distance(aqui) < 1.5 && !p.recolhido => {
                maos.agarra = true;
                jogador.folego = (jogador.folego - 0.07 * dt).max(0.0);
                // Preso pelos braços, ele não bate nem anda.
                p.reagir(Estado::Atendendo, agora + 0.4, aqui);
                p.depois = if briga.envolvidos.iter().any(|e| e.quem == quem && e.luta && !e.saiu) { Estado::Brigando } else { p.repouso() };
                if let Some(e) = briga.envolvidos.iter_mut().find(|e| e.quem == quem) {
                    e.rival.proximo = e.rival.proximo.max(agora + 0.8);
                    e.rival.bate_em = None;
                }
                (dicas.e, dicas.q) = (Some("Pedir desculpa".into()), Some("Ameaçar".into()));
                let pes = lugar.translation;
                if intencao.interagir {
                    intencao.interagir = false;
                    historia.pensamentos.push_back(format!("\"{}\"", uma(&tabela.perdao, &mut briga.sorte)));
                    recados.falar.write(p.diz(pes, uma(&tabela.perdoa, &mut briga.sorte)));
                    // Acabou com este: ele vai embora sem rancor novo.
                    if let Some(e) = briga.envolvidos.iter_mut().find(|e| e.quem == quem) {
                        (e.saiu, e.luta) = (true, false);
                    }
                    p.depois = p.repouso();
                    briga.agarra = None;
                } else if intencao.alternativa {
                    intencao.alternativa = false;
                    historia.pensamentos.push_back(format!("\"{}\"", uma(&tabela.ameaca, &mut briga.sorte)));
                    recados.lembrancas.write(Lembranca { quem, feito: Feito::Ameacou });
                    let ficha = tabela.tipos[&p.tipo];
                    let e = briga.envolver(quem, ficha, agora, false);
                    // Quem tem pouca vontade foge; o outro fica com mais raiva.
                    if e.rival.lutador.vontade < 0.9 {
                        (e.saiu, e.luta) = (true, false);
                        p.depois = Estado::Fugindo;
                    } else {
                        e.rival.lutador.vontade += 0.3;
                        e.luta = true;
                        p.depois = Estado::Brigando;
                    }
                    briga.agarra = None;
                }
            }
            _ => briga.agarra = None,
        }
        if briga.agarra.is_none() {
            maos.agarra = false;
        }
    } else {
        maos.agarra = false;
    }
}

/// Um golpe do jogador encontrou alguém.
#[allow(clippy::too_many_arguments)]
fn acertar(
    briga: &mut Briga,
    tabela: &Tabela,
    vida: &mut Vida,
    historia: &mut Historia,
    maos: &mut Maos,
    recados: &mut Recados,
    agora: f32,
    aqui: Vec2,
    frente: Vec2,
    golpe: Golpe,
    onde: Onde,
    quem: Entity,
    p: &mut Pessoa,
    lugar: &Transform,
    ofegante: bool,
) {
    let pes = lugar.translation;
    let cabeca = pes + Vec3::Y * ALTURA_DA_BOCA;
    if !mao_desce(p.tipo) {
        return;
    }
    let ficha = tabela.tipos[&p.tipo];
    // De costas ou no meio de um passo, o dobro.
    let de_costas = lugar.forward().xz().normalize_or_zero().dot((aqui - pes.xz()).normalize_or_zero()) < 0.0;
    // Quem cambaleia está aberto: é a hora do segundo soco.
    let desprevenido = de_costas || matches!(p.estado, Estado::Andando | Estado::Cambaleando);
    let peso = golpe.peso() * if ofegante { 0.6 } else { 1.0 };
    let forte = (peso / 0.5).clamp(0.4, 1.0);
    recados.impactos.write(Impacto::novo(Contato::Pancada, Vec3::new(0.2, -0.1, -1.0), forte).com_pausa());
    recados.sons.write(Som::em("baque", cabeca, 0.5 + 0.5 * forte));
    recados.sons.write(Som::em(p.tipo.grito(), cabeca, 1.0));
    recados.sustos.write(Susto { em: pes, raio: if golpe == Golpe::Machado { 22.0 } else { 8.0 } });
    let fragil = matches!(p.tipo, Tipo::Mulher | Tipo::Senhora | Tipo::Velho);
    vida.pesar(if fragil { -4.0 } else { -1.0 });
    briga.abalo = 1.0;
    if briga.desde.is_none() {
        (briga.desde, briga.longe) = (Some(agora), 0.0);
    }
    let e = briga.envolver(quem, ficha, agora, false);
    // A rua repara no primeiro golpe em cada um, não em cada soco: briga de dois homens dá
    // advertência e multa, não casa de correção. Em quem não pode se defender, repara sempre.
    // O ferro não precisa de denúncia: a vida já caminha sozinha para a prisão (`Vida::sem_volta`).
    if (!e.lembrado || fragil) && golpe != Golpe::Machado {
        recados.flagrantes.write(Flagrante { em: aqui, gravidade: golpe.gravidade() * if fragil { 1.6 } else { 1.0 } });
    }
    if !e.lembrado {
        e.lembrado = true;
        recados.lembrancas.write(Lembranca { quem, feito: Feito::Bateu });
    }

    // O ferro derruba de vez. Sem corte nem detalhe: o corpo cede e a rua esvazia.
    if golpe == Golpe::Machado {
        (e.saiu, e.luta) = (true, false);
        p.derrubar(frente * 2.2, agora, f32::INFINITY, aqui);
        p.tombado = f32::INFINITY;
        maos.marcas.sangue = true;
        vida.pesar(-25.0);
        vida.sem_volta = true;
        vida.calor = vida.calor.max(60.0);
        historia.pensamentos.push_back(uma(&tabela.matou, &mut briga.sorte).into());
        return;
    }

    let desfecho = e.rival.lutador.levar(peso, onde, desprevenido, false);
    let entregue = e.rival.lutador.entregue();
    debug!("{golpe:?} em {:?}, {onde:?}: {desfecho:?}; equilíbrio {:.2}, vontade {:.2}", p.tipo, e.rival.lutador.equilibrio, e.rival.lutador.vontade);
    match desfecho {
        Desfecho::Cai => {
            let tombo = if ficha.apanha == Apanha::NaoLevanta { 14.0 } else { 2.6 };
            p.derrubar(frente * 2.8, agora, tombo, aqui);
            p.tombado = agora + tombo;
            if ficha.apanha == Apanha::NaoLevanta {
                vida.pesar(-8.0);
            }
        }
        Desfecho::Cambaleia => p.derrubar(frente * 2.2, agora, 0.9, aqui),
        // Quem só sentiu o golpe não perde o pé: o que ele ia fazer, faz.
        _ => p.impulso = frente * 0.6,
    }
    match desfecho {
        Desfecho::Cai => e.rival.atordoar(agora, 2.6),
        Desfecho::Cambaleia => e.rival.atordoar(agora, 0.9),
        _ => {}
    }
    // O que vem quando ele se aprumar.
    let primeira = !e.reagiu;
    e.reagiu = true;
    if entregue {
        (e.saiu, e.luta) = (true, false);
        match ficha.apanha.entrega() {
            Desfecho::Foge => {
                p.depois = Estado::Fugindo;
                recados.falar.write(p.diz(pes, uma(&tabela.foge, &mut briga.sorte)));
            }
            Desfecho::Implora => {
                // Senta no chão e não levanta tão cedo.
                p.tombado = p.tombado.max(agora + 7.0);
                p.ate = p.ate.max(agora + 7.0);
                recados.falar.write(p.diz(pes, uma(&tabela.implora, &mut briga.sorte)));
            }
            _ => {
                recados.falar.write(p.diz(pes, uma(&tabela.desiste, &mut briga.sorte)));
            }
        }
    } else if matches!(ficha.revide, Revide::Logo | Revide::Xinga | Revide::Esbofeteia | Revide::Bengala) || (ficha.revide == Revide::Hesita && briga.sorte.ate(2) == 0) {
        // Quem leva um soco e ainda quer, revida.
        let pode = briga.batendo() < BATEM;
        let e = briga.envolver(quem, ficha, agora, pode);
        if e.luta {
            p.depois = Estado::Brigando;
            if primeira {
                recados.falar.write(p.diz(pes, uma(&tabela.revida[&p.tipo], &mut briga.sorte)));
            }
        }
    }
    if !primeira {
        return;
    }
    // E o que a rua faz por ele.
    briga.socorro.push((pes.xz(), ficha.apanha));
    match ficha.apanha {
        Apanha::GritaPega => {
            recados.falar.write(p.diz(pes, uma(&tabela.pega, &mut briga.sorte)));
            recados.flagrantes.write(Flagrante { em: aqui, gravidade: 30.0 });
        }
        Apanha::Apito => {
            recados.falar.write(p.diz(pes, uma(&tabela.apito, &mut briga.sorte)));
            recados.flagrantes.write(Flagrante { em: aqui, gravidade: 60.0 });
            vida.calor = (vida.calor + 40.0).min(100.0);
            vida.advertencias += 2;
            // Você já perdeu: ele segura pelo colarinho.
            briga.seguro_ate = agora + 2.5;
        }
        Apanha::Rua | Apanha::NaoLevanta => {
            recados.flagrantes.write(Flagrante { em: aqui, gravidade: 45.0 });
        }
        _ => {}
    }
}

/// Os outros: quem parte para cima, quem acode, quem olha; e o jogador que apanha.
fn revidar(
    tempo: Res<Time>,
    tabela: Res<Tabela>,
    intencao: Res<Intencao>,
    mut briga: ResMut<Briga>,
    (mut vida, mut historia, mut dicas, mut sinais): (ResMut<Vida>, ResMut<Historia>, ResMut<Dicas>, ResMut<Sinais>),
    jogador: Single<(&mut Jogador, &Transform)>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut recados: Recados,
) {
    let agora = tempo.elapsed_secs();
    let (mut jogador, _) = jogador.into_inner();
    let briga = &mut *briga;
    let aqui = jogador.em;
    let frente = jogador.frente();
    sinais.abalo = briga.abalo;

    // As ofensas que chegaram: empurrões e insultos.
    for quem in std::mem::take(&mut briga.ofensas) {
        let Ok((_, mut p, lugar)) = gente.get_mut(quem) else { continue };
        let ficha = tabela.tipos[&p.tipo];
        let pes = lugar.translation;
        let reincidente = briga.ofendidos.iter().any(|&(e, ate)| e == quem && agora < ate);
        let parte = match ficha.revide {
            Revide::Logo | Revide::Esbofeteia | Revide::Chuta | Revide::Bengala => true,
            Revide::Xinga => reincidente,
            Revide::Hesita => briga.sorte.ate(100) < 35,
            Revide::Adverte => false,
        };
        if !parte {
            if ficha.revide == Revide::Xinga {
                briga.ofendidos.push((quem, agora + 90.0));
                recados.falar.write(p.diz(pes, uma(&tabela.xinga, &mut briga.sorte)));
            }
            continue;
        }
        if briga.batendo() >= BATEM {
            continue;
        }
        let e = briga.envolver(quem, ficha, agora, true);
        if e.luta {
            recados.falar.write(p.diz(pes, uma(&tabela.revida[&p.tipo], &mut briga.sorte)));
            p.depois = Estado::Brigando;
            if !matches!(p.estado, Estado::Cambaleando) {
                p.reagir(Estado::Brigando, agora + 1.0, aqui);
            }
            if briga.desde.is_none() {
                (briga.desde, briga.longe) = (Some(agora), 0.0);
            }
        }
    }
    briga.ofendidos.retain(|&(_, ate)| agora < ate);

    // Cada um dos que brigam.
    let novos = std::mem::take(&mut briga.socorro);
    let mut golpes: Vec<(Vec2, f32, Entity)> = Vec::new();
    for e in briga.envolvidos.iter_mut().filter(|e| e.luta && !e.saiu) {
        let Ok((_, mut p, lugar)) = gente.get_mut(e.quem) else {
            e.saiu = true;
            continue;
        };
        if p.recolhido {
            e.saiu = true;
            continue;
        }
        let pes = lugar.translation;
        e.rival.lutador.passar(tempo.delta_secs());
        // No chão ou cambaleando, espera; aprumado, vem.
        if p.estado == Estado::Cambaleando {
            p.depois = Estado::Brigando;
            e.rival.bate_em = None;
            continue;
        }
        if p.estado != Estado::Brigando && briga.agarra != Some(e.quem) {
            p.reagir(Estado::Brigando, agora + 1.0, aqui);
        }
        if p.estado == Estado::Brigando {
            (p.ate, p.foco) = (agora + 1.0, aqui);
        }
        let ate = pes.xz() - aqui;
        let d = ate.length();
        let pelas_costas = ate.normalize_or_zero().dot(frente) < -0.25;
        match e.rival.viver(agora, d < ALCANCE_DELE - 0.1, pelas_costas, &mut briga.sorte) {
            Passo::Anuncia => {
                let gesto = match e.rival.ficha.revide {
                    Revide::Esbofeteia => "bofetada",
                    Revide::Bengala => "ergue a bengala",
                    _ => "soco",
                };
                p.ato = gestos::indice(gesto).map(|g| (g, agora));
                recados.sons.write(Som::em("pano", pes + Vec3::Y * 1.3, 0.4));
            }
            Passo::Bate => {
                debug!("{:?} bate a {d:.2} m", p.tipo);
                if e.rival.acerta(d, &mut briga.sorte) {
                    golpes.push((ate.normalize_or_zero(), e.rival.ficha.forca, e.quem));
                } else {
                    // Passou reto: quem recuou na hora certa ganha um instante.
                    e.rival.lutador.errar(Golpe::Soco);
                    e.rival.proximo += 0.5;
                }
            }
            Passo::Agarra => {
                // Pelas costas ele só segura.
                jogador.velocidade *= 0.2;
                briga.seguro_ate = briga.seguro_ate.max(agora + 0.5);
                recados.impactos.write(Impacto::novo(Contato::Pancada, Vec3::Z, 0.35));
                recados.sons.write(Som::aqui("pano", 0.6));
            }
            Passo::Larga => {
                e.saiu = true;
                p.reagir(if e.rival.ficha.revide == Revide::Chuta { Estado::Fugindo } else { Estado::Atendendo }, agora + 3.0, aqui);
            }
            Passo::Espera => {}
        }
    }

    // O jogador apanha.
    for (de, forca, quem) in golpes {
        if briga.caido() {
            break;
        }
        let onde = if briga.sorte.ate(100) < 45 { Onde::Cabeca } else { Onde::Tronco };
        let guarda = briga.guarda > 0.6;
        let desfecho = briga.eu.levar(forca, onde, false, guarda);
        debug!("levei em {onde:?}: {desfecho:?}; equilíbrio {:.2}, vontade {:.2}", briga.eu.equilibrio, briga.eu.vontade);
        let rumo = Vec3::new(de.perp_dot(frente), if onde == Onde::Cabeca { 0.3 } else { -0.1 }, de.dot(frente));
        let forte = (forca / 0.42).clamp(0.3, 1.0) * if guarda { 0.5 } else { 1.0 };
        recados.impactos.write(Impacto::novo(Contato::Pancada, rumo, forte));
        recados.sons.write(Som::aqui("baque", 0.5 + 0.5 * forte));
        if !guarda {
            recados.sons.write(Som::aqui("ai_h", 0.7));
        }
        vida.pesar(-0.5);
        briga.abalo = 1.0;
        let tranco = match desfecho {
            Desfecho::Cai => 4.5,
            Desfecho::Cambaleia => 3.2,
            _ => 1.4,
        };
        recados.empurroes.write(Empurrao(-de * tranco * if guarda { 0.5 } else { 1.0 }));
        if desfecho == Desfecho::Cai {
            briga.no_chao = Some(agora);
            jogador.derrubado = true;
            briga.curso = None;
            // Na segunda queda, ou sem vontade nenhuma, apaga.
            if briga.eu.quedas >= 2 || briga.eu.entregue() {
                briga.apagao = Some((agora, false));
            }
            if let Ok((_, p, lugar)) = gente.get(quem) {
                recados.falar.write(p.diz(lugar.translation, uma(&tabela.venceu, &mut briga.sorte)));
            }
        }
    }

    // No chão: levantar ou ficar.
    if let Some(desde) = briga.no_chao.filter(|_| briga.apagao.is_none()) {
        dicas.mao = Some(format!("[{}]  Levantar", intencao.rotulo(Acao::Pular)));
        if agora - desde > 0.8 && (intencao.pular || intencao.mover.length() > 0.5) {
            briga.no_chao = None;
            jogador.derrubado = false;
            briga.eu.levantar();
        } else if agora - desde > 2.0 && briga.torcida < agora && agora - desde < 2.2 {
            historia.pensamentos.push_back(uma(&tabela.no_chao, &mut briga.sorte).into());
            briga.torcida = agora + 1.0;
        }
    }

    // Quem chama amigos, e a rua que se vira contra ele.
    for (onde, apanha) in novos {
        let (quantos, tipos, grito): (usize, &[Tipo], &[String]) = match apanha {
            Apanha::ChamaAmigos => (1, &[Tipo::Operario], &tabela.amigos),
            Apanha::Rua | Apanha::NaoLevanta => (2, &[Tipo::Operario, Tipo::Mercador], &tabela.rua),
            _ => continue,
        };
        let mut perto: Vec<(f32, Entity)> = gente
            .iter()
            .filter(|(e, p, _)| !p.recolhido && tipos.contains(&p.tipo) && matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Atendendo) && !briga.envolvidos.iter().any(|x| x.quem == *e))
            .map(|(e, _, t)| (t.translation.xz().distance(onde), e))
            .filter(|(d, _)| *d < 15.0)
            .collect();
        perto.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, quem) in perto.into_iter().take(quantos) {
            if briga.batendo() >= BATEM {
                break;
            }
            let Ok((_, mut p, lugar)) = gente.get_mut(quem) else { continue };
            let ficha = tabela.tipos[&p.tipo];
            briga.envolver(quem, ficha, agora, true);
            p.reagir(Estado::Brigando, agora + 1.0, aqui);
            recados.falar.write(p.diz(lugar.translation, uma(grito, &mut briga.sorte)));
        }
    }

    // A roda em volta: quem passa para e olha, e alguém sempre grita.
    if briga.acesa() && agora >= briga.torcida {
        briga.torcida = agora + briga.sorte.entre(2.0, 3.5);
        let mut olham = 0;
        let mut grita = None;
        for (e, mut p, lugar) in &mut gente {
            let d2 = lugar.translation.xz().distance_squared(aqui);
            if p.recolhido || !(9.0..144.0).contains(&d2) || briga.envolvidos.iter().any(|x| x.quem == e) || !matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Atendendo) || p.tipo == Tipo::Guarda {
                continue;
            }
            p.reagir(Estado::Atendendo, agora + 4.0, aqui);
            grita = grita.or(Some((e, lugar.translation)));
            olham += 1;
            if olham >= 7 {
                break;
            }
        }
        if let Some((e, pes)) = grita {
            if let Ok((_, p, _)) = gente.get(e) {
                recados.falar.write(p.diz(pes, uma(&tabela.torcida, &mut briga.sorte)));
            }
        }
    }
}

/// O fim: desistiram, ficou no chão, apagou, separaram, o guarda, a fuga, o cansaço.
fn encerrar(
    tempo: Res<Time>,
    tabela: Res<Tabela>,
    mut briga: ResMut<Briga>,
    (mut vida, mut historia, mut sinais, mut relogio, mut fim): (ResMut<Vida>, ResMut<Historia>, ResMut<Sinais>, ResMut<Relogio>, ResMut<Fim>),
    jogador: Single<&mut Jogador>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut recados: Recados,
) {
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    let mut jogador = jogador.into_inner();
    let briga = &mut *briga;
    let aqui = jogador.em;
    // Depois do ferro na rua, a prisão tem outro nome: chega antes da que a história guarda.
    if vida.sem_volta && vida.calor >= 97.0 && fim.0.is_none() {
        fim.0 = Some(PRESO_PELO_FERRO.into());
    }
    jogador.preso = jogador.preso || agora < briga.seguro_ate;
    if briga.seguro_ate > 0.0 && agora >= briga.seguro_ate {
        briga.seguro_ate = 0.0;
        jogador.preso = false;
    }

    // O apagão de quem perdeu: a tela fecha, as horas passam, os bolsos de fora se esvaziam.
    if let Some((desde, cobrado)) = briga.apagao {
        let t = agora - desde;
        sinais.apagado = if t < 3.2 { (t / 0.5).min(1.0) } else { (1.0 - (t - 3.2) / 1.2).max(0.0) };
        if t >= 1.6 && !cobrado {
            briga.apagao = Some((desde, true));
            debug!("briga acabou: {:?}", Final::Perdeu);
            let horas = briga.sorte.entre(1.5, 3.5);
            relogio.avancar(horas);
            vida.pular += horas;
            vida.sono = (vida.sono + 10.0).min(100.0);
            vida.pesar(-5.0);
            while vida.casaco.furtavel(true).is_some() || vida.casaco.furtavel(false).is_some() {}
            historia.pensamentos.push_back(uma(&tabela.acordou, &mut briga.sorte).into());
            soltar(briga, &mut gente, agora, None);
        }
        if t >= 4.4 {
            (briga.apagao, briga.no_chao) = (None, None);
            jogador.derrubado = false;
            sinais.apagado = 0.0;
            briga.eu = Lutador::proprio();
        }
        return;
    }

    let Some(desde) = briga.desde else {
        // Sem briga, o corpo volta ao que era.
        briga.eu.vontade = (briga.eu.vontade + 0.02 * dt).min(Lutador::proprio().vontade);
        briga.envolvidos.retain(|e| gente.get(e.quem).is_ok_and(|(_, p, _)| !p.recolhido && (p.tombado > agora || p.estado == Estado::Cambaleando)));
        return;
    };
    let dura = agora - desde;
    let mais_perto = briga
        .envolvidos
        .iter()
        .filter(|e| e.luta && !e.saiu)
        .filter_map(|e| gente.get(e.quem).ok())
        .map(|(_, _, t)| t.translation.xz().distance(aqui))
        .min_by(f32::total_cmp);
    briga.longe = if mais_perto.is_some_and(|d| d > 9.0) { briga.longe + dt } else { 0.0 };
    // Homens feitos por perto que não estão na briga: são eles que separam.
    let separam = gente
        .iter()
        .filter(|(e, p, t)| {
            !p.recolhido
                && matches!(p.tipo, Tipo::Operario | Tipo::Mercador | Tipo::Estudante)
                && p.estado != Estado::Cambaleando
                && t.translation.xz().distance_squared(aqui) < 100.0
                && !briga.envolvidos.iter().any(|x| x.quem == *e)
        })
        .map(|(e, _, t)| (e, t.translation))
        .take(2)
        .collect::<Vec<_>>();
    let guarda = gente.iter().find(|(_, p, t)| p.tipo == Tipo::Guarda && !p.recolhido && p.estado != Estado::Cambaleando && t.translation.xz().distance_squared(aqui) < 16.0).map(|(e, _, t)| (e, t.translation));
    let fim = if !briga.acesa() {
        Some(Final::Desistiram)
    } else if briga.no_chao.is_some_and(|quando| agora - quando >= FICA_NO_CHAO) {
        Some(Final::Ficou)
    } else if guarda.is_some() && dura > 1.0 {
        Some(Final::Guarda)
    } else if briga.longe > 1.5 {
        Some(Final::Fugiu)
    } else {
        prazo(dura, separam.len() >= 2)
    };
    let Some(fim) = fim else { return };
    debug!("briga acabou em {dura:.1} s: {fim:?}");
    let diz = |gente: &Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>, quem: Entity, lista: &[String], sorte: &mut Sorte| gente.get(quem).ok().map(|(_, p, t)| p.diz(t.translation, uma(lista, sorte)));
    let um_rival = briga.envolvidos.iter().find(|e| e.luta && !e.saiu).map(|e| e.quem);
    match fim {
        Final::Desistiram => {
            // Venceu, e não fica bem com isso.
            vida.pesar(-3.0);
            historia.pensamentos.push_back(uma(&tabela.depois, &mut briga.sorte).into());
        }
        Final::Ficou => {
            vida.pesar(-2.0);
            (briga.no_chao, jogador.derrubado) = (None, false);
            briga.eu.levantar();
        }
        Final::Separaram => {
            if let Some(fala) = separam.first().and_then(|&(e, _)| diz(&gente, e, &tabela.separam, &mut briga.sorte)) {
                recados.falar.write(fala);
            }
            // Dois homens seguram os braços dele até ele parar.
            for &(e, _) in &separam {
                if let Ok((_, mut p, _)) = gente.get_mut(e) {
                    p.reagir(Estado::Brigando, agora + 2.5, aqui);
                    p.depois = p.repouso();
                }
            }
            briga.seguro_ate = agora + 2.5;
            jogador.preso = true;
            recados.sons.write(Som::aqui("pano", 0.7));
        }
        Final::Guarda => {
            if let Some(fala) = guarda.and_then(|(e, _)| diz(&gente, e, &tabela.guarda, &mut briga.sorte)) {
                recados.falar.write(fala);
            }
            vida.advertencias += 1;
            vida.calor = (vida.calor + 12.0).min(100.0);
        }
        Final::Cansaram => {
            if let Some(fala) = um_rival.and_then(|e| diz(&gente, e, &tabela.cansou, &mut briga.sorte)) {
                recados.falar.write(fala);
            }
        }
        Final::Fugiu | Final::Perdeu => {}
    }
    soltar(briga, &mut gente, agora, Some(aqui));
}

/// Acabou: quem brigava volta à vida que tinha, e a conta do jogador zera.
fn soltar(briga: &mut Briga, gente: &mut Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>, agora: f32, olha: Option<Vec2>) {
    for e in briga.envolvidos.drain(..) {
        let Ok((_, mut p, _)) = gente.get_mut(e.quem) else { continue };
        if p.estado == Estado::Brigando {
            match olha {
                // Ainda encara um instante antes de ir.
                Some(aqui) => p.reagir(Estado::Atendendo, agora + 2.0, aqui),
                None => (p.estado, p.ate) = (p.repouso(), agora),
            }
        }
        if p.depois == Estado::Brigando {
            p.depois = p.repouso();
        }
    }
    (briga.desde, briga.curso, briga.agarra, briga.longe) = (None, None, None, 0.0);
    briga.eu = Lutador { vontade: briga.eu.vontade, ..Lutador::proprio() };
}

#[cfg(test)]
mod testes {
    use super::*;

    fn tabela() -> Tabela {
        Tabela::ler(include_str!("../../assets/briga.ron")).unwrap()
    }

    /// Dá um golpe inteiro a `fps` quadros por segundo contra quem está a `distancia` e diz
    /// onde a esfera tocou, se tocou. Os olhos a 1,68 m, olhando para -Z.
    fn golpe_a(golpe: Golpe, fps: f32, distancia: f32, altura: f32) -> Option<Onde> {
        let olho = Vec3::new(0.0, 1.68, 0.0);
        let vulto = Vulto { pes: Vec3::new(0.0, 0.0, -distancia), altura };
        let (raio, haste) = golpe.ponta();
        let ponto = |t: f32| {
            let p = trajeto(golpe, t);
            olho + Vec3::new(p.x, p.y, -(p.z + haste))
        };
        let tempos = golpe.tempos();
        let (mut t, mut varrido, dt) = (0.0, 0.0f32, 1.0 / fps);
        while t < golpe.dura() + dt {
            let (de, ate) = (varrido.max(tempos.preparo), t.min(tempos.preparo + tempos.contato));
            if ate > de {
                varrido = ate;
                if let Some(onde) = vulto.tocado(ponto(de), ponto(ate), raio, ate >= tempos.preparo + tempos.contato) {
                    return Some(onde);
                }
            }
            t += dt;
        }
        None
    }

    #[test]
    fn so_ha_acerto_se_o_punho_tocou_o_corpo_a_30_e_a_90_quadros() {
        for golpe in [Golpe::Tapa, Golpe::Soco, Golpe::Objeto, Golpe::Machado] {
            let alcance = golpe.tempos().alcance;
            for fps in [9.0, 30.0, 60.0, 90.0, 144.0] {
                // A um braço, acerta; um passo além do alcance, o braço passa no vazio.
                assert!(golpe_a(golpe, fps, alcance - 0.15, 1.72).is_some(), "{golpe:?} a {fps} quadros devia acertar de perto");
                assert!(golpe_a(golpe, fps, alcance + 0.45, 1.72).is_none(), "{golpe:?} a {fps} quadros acertou o vazio");
            }
            // O mesmo resultado em qualquer taxa de quadros, de dez em dez centímetros.
            for k in 3..20 {
                let d = k as f32 * 0.1;
                let lento = golpe_a(golpe, 30.0, d, 1.72).is_some();
                assert_eq!(lento, golpe_a(golpe, 90.0, d, 1.72).is_some(), "{golpe:?} a {d} m difere entre 30 e 90 quadros");
            }
        }
        // O preparo e a volta não acertam ninguém, mesmo com o corpo colado.
        for golpe in [Golpe::Tapa, Golpe::Soco] {
            let t = golpe.tempos();
            assert_eq!(golpe.tempo(t.preparo * 0.5), Tempo::Preparo);
            assert!(golpe.dura() < 1.0, "soco de mão vazia dura menos de um segundo");
            assert_eq!(golpe.tempo(t.preparo + t.contato * 0.5), Tempo::Contato);
            assert_eq!(golpe.tempo(t.preparo + t.contato + 0.01), Tempo::Volta);
            assert_eq!(golpe.tempo(golpe.dura()), Tempo::Fim);
        }
        // Soco na altura do rosto pega a cabeça de quem tem a mesma altura, e o peito do alto.
        assert_eq!(golpe_a(Golpe::Soco, 60.0, 0.7, 1.72), Some(Onde::Cabeca));
        assert_ne!(golpe_a(Golpe::Soco, 60.0, 0.7, 2.0), Some(Onde::Cabeca));
    }

    #[test]
    fn nenhum_golpe_tem_efeito_em_menino() {
        assert!(!mao_desce(Tipo::Menino));
        for tipo in Tipo::TODOS {
            assert_eq!(mao_desce(tipo), tipo != Tipo::Menino);
        }
        // E a tabela não deixa o menino entrar numa briga de gente grande: um chute, e corre.
        let ficha = tabela().tipos[&Tipo::Menino];
        assert_eq!(ficha.revide.limite(), Some(1));
        assert_eq!(ficha.apanha.entrega(), Desfecho::Foge);
    }

    #[test]
    fn equilibrio_e_vontade_no_lugar_de_vida() {
        let mut firme = Lutador::novo(1.0, 1.0);
        // Um tapa no braço não derruba ninguém.
        assert_eq!(firme.levar(Golpe::Tapa.peso(), Onde::Braco, false, false), Desfecho::Segue);
        // Na cabeça tira mais que no tronco; de costas, o dobro; com guarda, um terço.
        let tira = |onde, desprevenido, guarda| {
            let mut l = Lutador::novo(1.0, 5.0);
            l.levar(0.2, onde, desprevenido, guarda);
            1.0 - l.equilibrio
        };
        assert!(tira(Onde::Cabeca, false, false) > tira(Onde::Tronco, false, false));
        assert!((tira(Onde::Tronco, true, false) - 2.0 * tira(Onde::Tronco, false, false)).abs() < 1e-5);
        assert!((tira(Onde::Tronco, false, true) * 3.0 - tira(Onde::Tronco, false, false)).abs() < 1e-5);
        // Três socos seguidos no peito derrubam um homem comum (na cabeça, dois), e quem cai perde a vontade.
        let mut homem = Lutador::novo(1.0, 1.0);
        let desfechos: Vec<_> = (0..3).map(|_| homem.levar(Golpe::Soco.peso(), Onde::Tronco, false, false)).collect();
        assert_eq!(desfechos, [Desfecho::Segue, Desfecho::Cambaleia, Desfecho::Cai]);
        assert!(homem.entregue() && homem.quedas == 1);
        let mut outro = Lutador::novo(1.0, 1.0);
        assert_eq!((0..2).map(|_| outro.levar(Golpe::Soco.peso(), Onde::Cabeca, false, false)).last(), Some(Desfecho::Cai));
        // O equilíbrio volta com o sossego; a vontade, não.
        let vontade = homem.vontade;
        for _ in 0..600 {
            homem.passar(1.0 / 60.0);
        }
        assert!(homem.equilibrio > 0.99 && homem.vontade == vontade);
        // Errar desequilibra, mas não derruba.
        let mut afoito = Lutador::novo(1.0, 1.0);
        for _ in 0..20 {
            afoito.errar(Golpe::Soco);
        }
        assert!(afoito.equilibrio > 0.0 && afoito.equilibrio < 0.2);
    }

    /// Uma briga inteira contra um tipo de gente, com o jogador fazendo o que `politica` manda:
    /// 0 só apanha e fica no chão, 1 bate sempre que pode, 2 só se defende, 3 bate e recua.
    /// Quem bate acerta sete socos em dez: o outro também se mexe.
    fn duelo(ficha: Ficha, politica: u32, semente: u64, ha_quem_separe: bool) -> (Final, f32) {
        let mut sorte = Sorte::nova(semente);
        let mut eu = Lutador::proprio();
        let mut rival = Rival::novo(ficha, 0.0);
        let (dt, mut agora) = (1.0 / 60.0, 0.0);
        let (mut meu_golpe, mut no_chao, mut ele_no_chao, mut ele_tonto): (f32, Option<f32>, f32, f32) = (0.6, None, 0.0, 0.0);
        loop {
            agora += dt;
            eu.passar(dt);
            rival.lutador.passar(dt);
            if let Some(fim) = prazo(agora, ha_quem_separe) {
                return (fim, agora);
            }
            if let Some(desde) = no_chao {
                if matches!(politica, 1 | 3) && agora - desde >= 1.0 {
                    no_chao = None;
                    eu.levantar();
                } else if agora - desde >= FICA_NO_CHAO {
                    return (Final::Ficou, agora);
                } else {
                    continue;
                }
            }
            // O jogador. Em quem está no chão não se bate.
            if matches!(politica, 1 | 3) && agora >= meu_golpe && agora >= ele_no_chao {
                meu_golpe = agora + Golpe::Soco.dura() + 0.1;
                if sorte.ate(10) < 7 {
                    let onde = if sorte.ate(3) == 0 { Onde::Cabeca } else { Onde::Tronco };
                    match rival.lutador.levar(Golpe::Soco.peso(), onde, agora < ele_tonto, false) {
                        Desfecho::Cai => {
                            ele_no_chao = agora + 2.6;
                            rival.atordoar(agora, 2.6);
                        }
                        Desfecho::Cambaleia => {
                            ele_tonto = agora + 0.9;
                            rival.atordoar(agora, 0.9);
                        }
                        _ => {}
                    }
                    if rival.lutador.entregue() {
                        return (Final::Desistiram, agora);
                    }
                } else {
                    eu.errar(Golpe::Soco);
                }
            }
            if agora < ele_no_chao {
                continue;
            }
            // O outro. Quem recua na hora certa (a política 3, metade das vezes) não leva.
            let recuou = politica == 3 && sorte.ate(2) == 0;
            match rival.viver(agora, true, false, &mut sorte) {
                Passo::Bate if !recuou && rival.acerta(0.9, &mut sorte) => {
                    let onde = if sorte.ate(100) < 45 { Onde::Cabeca } else { Onde::Tronco };
                    if eu.levar(ficha.forca, onde, false, politica == 2) == Desfecho::Cai {
                        if eu.quedas >= 2 || eu.entregue() {
                            return (Final::Perdeu, agora);
                        }
                        no_chao = Some(agora);
                    }
                }
                Passo::Larga => return (Final::Desistiram, agora),
                _ => {}
            }
            assert!(agora < 60.0, "a briga não acaba");
        }
    }

    #[test]
    fn toda_briga_termina_em_trinta_segundos_para_qualquer_par() {
        let tabela = tabela();
        let mut finais = std::collections::HashSet::new();
        for tipo in Tipo::TODOS {
            for politica in 0..4 {
                for semente in 0..40 {
                    for ha_quem_separe in [false, true] {
                        let (fim, dura) = duelo(tabela.tipos[&tipo], politica, semente, ha_quem_separe);
                        assert!(dura <= 30.0, "{tipo:?}, política {politica}: {dura} s ({fim:?})");
                        finais.insert(fim);
                    }
                }
            }
        }
        // Todos os fins de regra acontecem de verdade: ninguém é enfeite.
        for fim in [Final::Desistiram, Final::Ficou, Final::Perdeu, Final::Separaram, Final::Cansaram] {
            assert!(finais.contains(&fim), "nenhuma briga acabou em {fim:?}");
        }
    }

    #[test]
    fn o_operario_bate_melhor_e_vence_lo_acontece() {
        let tabela = tabela();
        let operario = tabela.tipos[&Tipo::Operario];
        let conta = |politica: u32, ficha: Ficha| (0..400).filter(|&s| duelo(ficha, politica, s, false).0 == Final::Desistiram).count();
        // Parado apanhando, nunca se vence; só batendo, raramente; batendo e recuando, às vezes.
        assert_eq!(conta(0, operario), 0);
        let (bruto, esperto) = (conta(1, operario), conta(3, operario));
        println!("contra o operário: bruto {bruto}, esperto {esperto}; estudante {}, mercador {}", conta(1, tabela.tipos[&Tipo::Estudante]), conta(1, tabela.tipos[&Tipo::Mercador]));
        assert!(esperto > bruto, "recuar na hora certa tem de valer: {esperto} contra {bruto}");
        assert!((40..320).contains(&esperto) && bruto < 120, "vencer um operário acontece, sem ser a regra: {esperto} e {bruto} de 400");
        // O estudante é presa fácil; o guarda, não se vence.
        assert!(conta(1, tabela.tipos[&Tipo::Estudante]) > 300);
        assert_eq!(conta(1, tabela.tipos[&Tipo::Guarda]), 0);
        // A guarda alta segura: quem só se defende de um operário não vai ao chão antes de alguém separar.
        let aguenta = (0..200).filter(|&s| duelo(operario, 2, s, true).0 == Final::Separaram).count();
        assert!(aguenta > 180, "{aguenta} de 200");
    }

    #[test]
    fn o_golpe_do_outro_se_anuncia_e_pelas_costas_ele_so_agarra() {
        let tabela = tabela();
        let mut sorte = Sorte::nova(9);
        let mut rival = Rival::novo(tabela.tipos[&Tipo::Operario], 0.0);
        let (mut agora, mut anunciou) = (0.0, None);
        loop {
            agora += 1.0 / 90.0;
            match rival.viver(agora, true, false, &mut sorte) {
                Passo::Anuncia => anunciou = Some(agora),
                Passo::Bate => break,
                passo => assert_eq!(passo, Passo::Espera),
            }
        }
        let aviso = agora - anunciou.unwrap();
        assert!((0.3..0.45).contains(&aviso), "o ombro avisou {aviso} s antes");
        // Fora do alcance ele não começa golpe nenhum.
        let mut longe = Rival::novo(tabela.tipos[&Tipo::Operario], 0.0);
        assert!((0..600).all(|k| longe.viver(k as f32 / 60.0, false, false, &mut sorte) == Passo::Espera));
        // Pelas costas, só segura.
        let mut atras = Rival::novo(tabela.tipos[&Tipo::Operario], 0.0);
        let passos: Vec<_> = (0..600).map(|k| atras.viver(k as f32 / 60.0, true, true, &mut sorte)).filter(|p| *p != Passo::Espera).collect();
        assert!(!passos.is_empty() && passos.iter().all(|p| *p == Passo::Agarra));
        // A mulher dá um tapa só e larga.
        let mut mulher = Rival::novo(tabela.tipos[&Tipo::Mulher], 0.0);
        let passos: Vec<_> = (0..600).map(|k| mulher.viver(k as f32 / 60.0, true, false, &mut sorte)).filter(|p| *p != Passo::Espera).collect();
        assert_eq!(passos[..3], [Passo::Anuncia, Passo::Bate, Passo::Larga]);
    }

    #[test]
    fn a_tabela_cobre_todo_mundo_e_recusa_o_que_falta() {
        let tabela = tabela();
        assert_eq!(tabela.tipos.len(), Tipo::TODOS.len());
        assert_eq!(tabela.tipos[&Tipo::Operario].revide, Revide::Logo);
        assert_eq!(tabela.tipos[&Tipo::Velho].apanha, Apanha::NaoLevanta);
        let sem_velho = include_str!("../../assets/briga.ron").replacen("Velho: (revide", "// Velho: (revide", 1);
        assert!(Tabela::ler(&sem_velho).err().unwrap().contains("falta a ficha"));
    }
}
