//! Eventos narrativos descritos em `assets/eventos.ron`. Cada evento dispara uma vez;
//! só os pendentes são avaliados, então o custo cai conforme a história anda.
//!
//! A história se ramifica por três listas: `requer` (tudo isto já aconteceu), `algum` (ao
//! menos um destes) e `impede` (nada disto). As escolhas do jogador viram fatos, e o evento
//! que espera o fato passa a ser a marca durável do caminho tomado.

use std::collections::{HashMap, HashSet, VecDeque};

use bevy::{asset::io::file::FileAssetReader, prelude::*};
use serde::Deserialize;

use crate::{
    config::Config,
    jogo::conversa::Conversa,
    interface::entrada::{Intencao, Navegacao, menu_escrito},
    jogo::eu::{Item, Maos},
    jogo::jogador::{Jogador, Passo},
    atmosfera::luz::Relogio,
    mundo::mapa::Mapa,
    jogo::vida::{Dicas, Fase, Fim, Som, Viagem, Vida},
};

/// O que o jogador faz no mundo e a história pode esperar (`vida::executar`).
const FATOS_DO_MUNDO: [&str; 21] = [
    "penhorou", "resgatou", "dormiu", "bebeu", "comeu", "rezou", "vendeu", "pescou", "armou", "cacou",
    // O que a cena do crime devolve (`crime.rs`).
    "la_em_cima", "narrada", "matou", "desistiu", "revirou", "lizavieta_voltou", "lizavieta_cai", "lizavieta_viu", "koch", "saiu", "saiu_sem_nada",
];

#[derive(Deserialize, Debug, Clone)]
pub struct Evento {
    pub id: String,
    pub quando: Gatilho,
    /// Ids de eventos que precisam ter acontecido antes.
    #[serde(default)]
    pub requer: Vec<String>,
    /// Basta um destes ter acontecido: é onde dois ramos voltam a se encontrar.
    #[serde(default)]
    pub algum: Vec<String>,
    /// Nenhum destes pode ter acontecido.
    #[serde(default)]
    pub impede: Vec<String>,
    /// Condições do mundo que também têm de valer: hora, dia, consciência, calor, sorte.
    #[serde(default)]
    pub se: Vec<Gatilho>,
    /// História à margem (a mãe, o enterro, o relógio): quem abre o jogo num capítulo adiante
    /// ainda a encontra por fazer.
    #[serde(default)]
    pub avulso: bool,
    pub acoes: Vec<Acao>,
}

/// Os lugares são os ids de `assets/mapa/lugares.ron`.
#[derive(Deserialize, Debug, Clone)]
pub enum Gatilho {
    Inicio,
    /// Dispara ao chegar a menos de `raio` metros do lugar.
    Area { em: String, raio: f32 },
    /// Perto do lugar, mostra a dica e espera o botão de interagir.
    Interagir { em: String, raio: f32, dica: String },
    Passos(u32),
    /// Algo que o jogador fez no mundo ("penhorou", "bebeu", "dormiu", "rezou"...) ou
    /// respondeu numa escolha.
    Fato(String),
    Depois { evento: String, segundos: f32 },
    /// Horas do relógio do jogo passadas desde um evento.
    Horas { evento: String, horas: f32 },
    /// O evento aconteceu e as legendas dele já saíram da tela: a cena seguinte pode entrar.
    Lido(String),
    /// Janela do relógio. Com `de` maior que `ate`, atravessa a meia-noite.
    Hora { de: f32, ate: f32 },
    /// Do dia tal em diante.
    Dia(u32),
    ConscienciaAbaixo(f32),
    ConscienciaAcima(f32),
    CalorAcima(f32),
    CalorAbaixo(f32),
    /// A sorte desta vida, de 0 a 1: a mesma semente responde sempre igual.
    Sorte(f32),
}

#[derive(Deserialize, Debug, Clone)]
pub enum Acao {
    Pensar(String),
    Objetivo(String),
    /// Acende o facho de luz sobre um lugar. Vazio apaga.
    Destino(String),
    /// Peso (negativo) ou alívio (positivo) na consciência.
    Consciencia(f32),
    Copeques(i32),
    Som(String),
    /// Impõe um tempo pelo nome (`clima::Tempo`); "livre" devolve o comando ao acaso.
    Tempo(String),
    /// Fala de alguém, na legenda, com o nome na frente.
    Dizer(String, String),
    /// Quem fala cita o que a rua contou do jogador e chegou à polícia (`memoria.rs`), se a
    /// história ainda aponta para ele com pelo menos esta nitidez. Sem isso, diz outra coisa.
    DizerBoato { quem: String, minimo: f32, senao: String },
    /// Abre um menu quando as legendas acabarem. Cada opção é o texto e o fato que registra.
    Escolha { titulo: String, opcoes: Vec<(String, String)> },
    /// Põe uma peça na mão do jogador (`eu::Item`); o que ele segurava vai para o bolso.
    Dar(String),
    /// Tira a peça da mão ou do bolso, se ele ainda a tiver.
    Tirar(String),
    /// Atenção da polícia: sobe com o que se deixa para trás, desce com o que se apaga.
    Calor(f32),
    /// Põe um personagem do romance num lugar do mapa. Quem já estava noutro, muda-se.
    Elenco { quem: String, em: String },
    Sair(String),
    /// Faz o relógio andar de uma vez, sem cobrar fome nem sono (a febre, o desmaio).
    Passar(f32),
    /// O mesmo, até o relógio dar tal hora (o dia dormido inteiro, a espera no patamar).
    Ate(f32),
    /// Encerra a vida. O texto conta como.
    Fim(String),
}

impl Evento {
    /// Os eventos de que o gatilho e as condições falam: têm de ter acontecido antes, mesmo
    /// sem estar em `requer`.
    fn citados(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.quando).chain(&self.se).filter_map(|c| match c {
            Gatilho::Depois { evento, .. } | Gatilho::Horas { evento, .. } | Gatilho::Lido(evento) => Some(evento),
            _ => None,
        })
    }
}

/// Uma pergunta posta ao jogador.
#[derive(Debug, Clone)]
struct Escolha {
    titulo: String,
    opcoes: Vec<(String, String)>,
    cursor: usize,
}

/// Outros sistemas (vibração, áudio, NPCs) ouvem isto sem conhecer o arquivo de eventos.
#[derive(Message)]
pub struct EventoOcorreu(pub String);

#[derive(Resource, Default)]
pub struct Historia {
    roteiro: Vec<Evento>,
    pendentes: Vec<Evento>,
    fatos: HashSet<String>,
    /// Efeitos dos eventos que outros sistemas aplicam: consciência, copeques e sons.
    pub saldo: (f32, i32),
    /// Idem para o calor da polícia e as horas que o relógio tem de pular, ou a hora em
    /// que ele tem de parar.
    pub calor: f32,
    pub passar: f32,
    pub ate: Option<f32>,
    /// Peças a dar (verdadeiro) ou a tirar das mãos do jogador.
    pub maos: Vec<(String, bool)>,
    /// O desfecho pedido por um evento.
    pub fim: Option<String>,
    /// Quem do elenco está em cena, e em que lugar.
    pub elenco: Vec<(String, String)>,
    pub sons: Vec<String>,
    /// Tempo pedido por um evento, à espera de `clima` atender.
    pub tempo: Option<String>,
    /// O aperto de botão deste quadro foi gasto por um evento.
    pub usou_botao: bool,
    /// Quando cada evento ocorreu: segundos de jogo aberto e horas do relógio do romance.
    ocorridos: HashMap<String, (f32, f32)>,
    lugares: HashMap<String, Vec2>,
    pub objetivo: String,
    pub destino: Option<Vec2>,
    /// O boato mais nítido que chegou à polícia: quanto aponta para ele, e como Porfíri o diz.
    pub boato: Option<(f32, String)>,
    pub pensamentos: VecDeque<String>,
    /// Onde foi dita cada fala do elenco que ainda está na fila: quem saiu de perto não a
    /// perde para o vento, ela espera um pouco por ele.
    ditas_em: HashMap<String, Vec2>,
    /// O palco da cena cujas ações estão sendo aplicadas, e desde quando a fila espera.
    cena: Option<Vec2>,
    espera_desde: Option<f32>,
    /// A legenda que o HUD mostra agora (ele é quem escreve aqui).
    pub na_tela: String,
    pub dica: Option<String>,
    /// A pergunta aberta e as que esperam a vez.
    escolha: Option<Escolha>,
    /// Quando a pergunta apareceu, e a resposta dada neste quadro com o tempo que levou.
    perguntou_em: f32,
    pub decidiu: Option<(String, f32)>,
    espera: VecDeque<Escolha>,
    /// De onde sai a sorte desta abertura do jogo.
    pub semente: u64,
    /// Para onde levar o jogador na abertura (`--capitulo`): o ponto e para onde olhar.
    pub partida: Option<(Vec2, Vec2)>,
    /// Vida nova: as mãos e os bolsos voltam vazios.
    pub limpar: bool,
}

/// O que da história vai para o arquivo. O roteiro não vai: vem sempre de `eventos.ron`.
#[derive(serde::Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct HistoriaGuardada {
    /// Cada evento ocorrido: há quantos segundos de jogo aberto, e em que hora do relógio.
    ocorridos: Vec<(String, f32, f32)>,
    objetivo: String,
    destino: Option<(f32, f32)>,
    elenco: Vec<(String, String)>,
    semente: u64,
    /// As perguntas à espera de resposta, a aberta primeiro: título e opções.
    perguntas: Vec<(String, Vec<(String, String)>)>,
}

#[derive(Default, Clone)]
pub struct Situacao {
    pub posicao: Vec2,
    pub passos: u32,
    pub interagiu: bool,
    pub agora: f32,
    /// Horas corridas no relógio do jogo (dia × 24 + hora), a hora do dia e o dia.
    pub relogio: f32,
    pub hora: f32,
    pub dia: u32,
    pub consciencia: f32,
    pub calor: f32,
    /// Ainda há legenda na tela ou na fila: a escolha espera.
    pub lendo: bool,
    pub semente: u64,
    /// Para onde ele olha, no chão. Zero quando não importa (testes, saltos de capítulo).
    pub olhar: Vec2,
}

/// Até onde se ouve o que o elenco diz, em metros, e quanto a fala espera por quem saiu.
const OUVIDO: f32 = 16.0;
const ESPERA_DA_CENA: f32 = 12.0;

/// O que a tela faz com a fila de legendas.
#[derive(Clone, PartialEq, Debug)]
pub enum Legenda {
    Nada,
    /// Há uma fala esperando por quem se afastou.
    Espera,
    Frase(String),
}

/// O ponto a `ate` metros está diante de quem olha para `olhar`? A menos de três metros,
/// sempre: quem está em cima da porta não precisa mirar nela.
pub fn de_frente(ate: Vec2, olhar: Vec2) -> bool {
    ate.length() < 3.0 || olhar == Vec2::ZERO || ate.normalize().dot(olhar) > 0.34
}

/// Um número de 0 a 1 que só depende do evento e da semente da vida.
pub fn sorte_de(id: &str, semente: u64) -> f32 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ semente.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for b in id.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    (h >> 40) as f32 / (1_u64 << 24) as f32
}

impl Historia {
    pub fn nova(pendentes: Vec<Evento>, lugares: HashMap<String, Vec2>) -> Self {
        Self { roteiro: pendentes.clone(), pendentes, lugares, ..default() }
    }

    pub fn recomecar(&mut self) {
        let semente = self.semente;
        *self = Self::nova(std::mem::take(&mut self.roteiro), std::mem::take(&mut self.lugares));
        (self.semente, self.limpar) = (semente, true);
    }

    /// O que guardar. Os tempos vão como "há quantos segundos", para valerem noutra abertura.
    pub fn guardar(&self, agora: f32) -> HistoriaGuardada {
        let mut ocorridos: Vec<_> = self.ocorridos.iter().map(|(id, (quando, horas))| (id.clone(), agora - quando, *horas)).collect();
        ocorridos.sort_by(|a, b| a.0.cmp(&b.0));
        HistoriaGuardada {
            ocorridos,
            objetivo: self.objetivo.clone(),
            destino: self.destino.map(|d| (d.x, d.y)),
            elenco: self.elenco.clone(),
            semente: self.semente,
            perguntas: self.escolha.iter().chain(&self.espera).map(|e| (e.titulo.clone(), e.opcoes.clone())).collect(),
        }
    }

    /// Retoma de onde parou. Evento guardado que o roteiro já não tem é ignorado, com aviso.
    pub fn restaurar(&mut self, guardada: HistoriaGuardada, agora: f32) {
        *self = Self::nova(std::mem::take(&mut self.roteiro), std::mem::take(&mut self.lugares));
        for (id, ha, horas) in guardada.ocorridos {
            if self.roteiro.iter().any(|e| e.id == id) {
                self.ocorridos.insert(id, (agora - ha, horas));
            } else {
                warn!("história: o evento guardado {id} não existe mais no roteiro");
            }
        }
        let ocorridos = &self.ocorridos;
        self.pendentes.retain(|e| !ocorridos.contains_key(&e.id));
        (self.objetivo, self.elenco, self.semente) = (guardada.objetivo, guardada.elenco, guardada.semente);
        self.destino = guardada.destino.map(|(x, z)| Vec2::new(x, z));
        self.espera = guardada.perguntas.into_iter().map(|(titulo, opcoes)| Escolha { titulo, opcoes, cursor: 0 }).collect();
    }

    /// Este evento, ao ocorrer, deu um objetivo novo: é hora de gravar.
    pub fn muda_objetivo(&self, id: &str) -> bool {
        self.roteiro.iter().any(|e| e.id == id && e.acoes.iter().any(|a| matches!(a, Acao::Objetivo(_))))
    }

    pub fn registrar(&mut self, fato: &str) {
        self.fatos.insert(fato.to_string());
    }

    pub fn ocorreu(&self, id: &str) -> bool {
        self.ocorridos.contains_key(id)
    }

    /// Há uma pergunta na tela, à espera de resposta.
    pub fn escolhendo(&self) -> bool {
        self.escolha.is_some()
    }

    /// A pergunta como o HUD a escreve: o título e as respostas numeradas.
    pub fn menu(&self) -> String {
        let Some(e) = &self.escolha else { return String::new() };
        menu_escrito(&e.titulo, e.cursor, e.opcoes.iter().map(|(texto, _)| texto))
    }

    /// Leva os botões à pergunta aberta: o cursor anda e, se houve decisão, a opção vira fato
    /// para o próximo `avancar`.
    pub fn responder(&mut self, botoes: Navegacao) {
        let Some(e) = &mut self.escolha else { return };
        e.cursor = botoes.mover(e.cursor, e.opcoes.len());
        if let Some(k) = botoes.decidido(e.cursor, e.opcoes.len()) {
            let fato = e.opcoes[k].1.clone();
            self.escolha = None;
            self.decidiu = Some((fato.clone(), self.perguntou_em));
            self.fatos.insert(fato);
        }
    }

    pub fn avancar(&mut self, s: &Situacao) -> Vec<String> {
        self.dica = None;
        self.usou_botao = false;
        // A pergunta só aparece depois de lida a última legenda.
        if self.escolha.is_none() && !s.lendo {
            self.escolha = self.espera.pop_front();
            self.perguntou_em = s.agora;
        }
        let mut novos = Vec::new();
        let mut interagiu = s.interagiu;
        let mut i = 0;
        while i < self.pendentes.len() {
            if !self.deve_disparar(i, s, &mut interagiu) {
                i += 1;
                continue;
            }
            let evento = self.pendentes.remove(i);
            self.cena = self.palco(&evento.id).and_then(|em| self.lugares.get(em).copied());
            self.aplicar(evento.acoes, true);
            self.ocorridos.insert(evento.id.clone(), (s.agora, s.relogio));
            novos.push(evento.id);
        }
        self.usou_botao = s.interagiu && !interagiu;
        // Fato é pulso: quem não estava esperando por ele neste instante o perde.
        self.fatos.clear();
        novos
    }

    /// Leva as ações de um evento ao estado da história. Fora de cena (`ao_vivo` falso, o salto
    /// de capítulo) só vale o que deixa marca: objetivo, elenco, bolsos, consciência, calor.
    fn aplicar(&mut self, acoes: Vec<Acao>, ao_vivo: bool) {
        for acao in acoes {
            match acao {
                Acao::Objetivo(texto) => self.objetivo = texto,
                Acao::Destino(lugar) => self.destino = self.lugares.get(&lugar).copied(),
                Acao::Consciencia(delta) => self.saldo.0 += delta,
                Acao::Copeques(valor) => self.saldo.1 += valor,
                Acao::Calor(delta) => self.calor += delta,
                Acao::Dar(peca) => self.maos.push((peca, true)),
                Acao::Tirar(peca) => self.maos.push((peca, false)),
                Acao::Elenco { quem, em } => {
                    self.elenco.retain(|(q, _)| *q != quem);
                    self.elenco.push((quem, em));
                }
                Acao::Sair(quem) => self.elenco.retain(|(q, _)| *q != quem),
                _ if !ao_vivo => {}
                Acao::Pensar(texto) => self.pensamentos.push_back(texto),
                Acao::Dizer(..) | Acao::DizerBoato { .. } => {
                    let linha = match acao {
                        Acao::Dizer(quem, texto) => format!("{quem}: {texto}"),
                        Acao::DizerBoato { quem, minimo, senao } => {
                            let texto = self.boato.as_ref().filter(|(nitidez, _)| *nitidez >= minimo).map_or(senao, |(_, texto)| texto.clone());
                            format!("{quem}: {texto}")
                        }
                        _ => unreachable!(),
                    };
                    if let Some(palco) = self.cena {
                        self.ditas_em.insert(linha.clone(), palco);
                    }
                    self.pensamentos.push_back(linha);
                }
                Acao::Som(nome) => self.sons.push(nome),
                Acao::Tempo(nome) => self.tempo = Some(nome),
                Acao::Escolha { titulo, opcoes } => self.espera.push_back(Escolha { titulo, opcoes, cursor: 0 }),
                Acao::Passar(horas) => self.passar += horas,
                Acao::Ate(hora) => self.ate = Some(hora),
                Acao::Fim(texto) => self.fim = Some(texto),
            }
        }
    }

    fn deve_disparar(&mut self, i: usize, s: &Situacao, interagiu: &mut bool) -> bool {
        let evento = &self.pendentes[i];
        let ja = |id: &String| self.ocorridos.contains_key(id);
        if !evento.requer.iter().all(ja) || (!evento.algum.is_empty() && !evento.algum.iter().any(ja)) || evento.impede.iter().any(ja) {
            return false;
        }
        if !evento.se.iter().all(|condicao| self.vale(condicao, &evento.id, s)) {
            return false;
        }
        match &evento.quando {
            Gatilho::Interagir { em, raio, dica } => {
                // Com uma pergunta na tela (ou a caminho), o botão é dela.
                if self.escolha.is_some() || !self.espera.is_empty() || !self.perto(em, *raio, s) {
                    return false;
                }
                // Um aperto de botão resolve no máximo uma interação, e só de quem olha para o lugar:
                // de costas para a porta, o botão é de outra coisa.
                if self.olhando(em, s) && std::mem::take(interagiu) {
                    return true;
                }
                let dica = dica.clone();
                self.dica.get_or_insert(dica);
                false
            }
            Gatilho::Fato(fato) => self.fatos.contains(fato),
            outro => self.vale(outro, &evento.id, s),
        }
    }

    /// A próxima legenda da fila. A fala de alguém do elenco espera por quem se afastou do
    /// palco, até doze segundos; depois é dita assim mesmo, para a história não emperrar.
    pub fn proxima(&mut self, aqui: Vec2, agora: f32) -> Legenda {
        let Some(frente) = self.pensamentos.front() else {
            self.espera_desde = None;
            return Legenda::Nada;
        };
        let longe = self.ditas_em.get(frente).is_some_and(|palco| palco.distance(aqui) > OUVIDO);
        if longe && agora - *self.espera_desde.get_or_insert(agora) < ESPERA_DA_CENA {
            return Legenda::Espera;
        }
        self.espera_desde = None;
        let frase = self.pensamentos.pop_front().unwrap_or_default();
        self.ditas_em.remove(&frase);
        Legenda::Frase(frase)
    }

    /// Olha para o lado do lugar, ou está em cima dele.
    fn olhando(&self, em: &str, s: &Situacao) -> bool {
        self.lugares.get(em).is_none_or(|p| de_frente(*p - s.posicao, s.olhar))
    }

    fn perto(&self, em: &str, raio: f32, s: &Situacao) -> bool {
        self.lugares.get(em).is_some_and(|p| s.posicao.distance(*p) <= raio)
    }

    /// As condições que duram. O aperto de botão e o fato são de um instante e ficam de fora.
    fn vale(&self, condicao: &Gatilho, id: &str, s: &Situacao) -> bool {
        match condicao {
            Gatilho::Inicio => true,
            Gatilho::Area { em, raio } => self.perto(em, *raio, s),
            Gatilho::Passos(n) => s.passos >= *n,
            Gatilho::Depois { evento, segundos } => self.ocorridos.get(evento).is_some_and(|quando| s.agora - quando.0 >= *segundos),
            Gatilho::Horas { evento, horas } => self.ocorridos.get(evento).is_some_and(|quando| s.relogio - quando.1 >= *horas),
            // Só vale de um quadro para o outro: no quadro do evento a legenda ainda nem entrou na fila.
            Gatilho::Lido(evento) => !s.lendo && self.ocorridos.get(evento).is_some_and(|quando| quando.0 < s.agora),
            Gatilho::Hora { de, ate } if de <= ate => s.hora >= *de && s.hora < *ate,
            Gatilho::Hora { de, ate } => s.hora >= *de || s.hora < *ate,
            Gatilho::Dia(n) => s.dia >= *n,
            Gatilho::ConscienciaAbaixo(limite) => s.consciencia < *limite,
            Gatilho::ConscienciaAcima(limite) => s.consciencia >= *limite,
            Gatilho::CalorAcima(limite) => s.calor >= *limite,
            Gatilho::CalorAbaixo(limite) => s.calor < *limite,
            Gatilho::Sorte(chance) => sorte_de(id, s.semente) < *chance,
            Gatilho::Interagir { .. } | Gatilho::Fato(_) => false,
        }
    }

    /// Abre a história num capítulo: o que vem antes dele no arquivo passa a ter acontecido,
    /// sem legendas nem sons, mas com o objetivo, o elenco, os bolsos e a consciência no ponto
    /// em que estariam. Onde a história se divide, vale o ramo de que o capítulo depende; sem
    /// isso, a primeira resposta de cada escolha. A sorte é a desta vida, e desfechos nunca
    /// são dados por acontecidos. Se o capítulo é a resposta a uma escolha, ela já vem dada.
    pub fn saltar(&mut self, capitulo: &str, s: &Situacao) -> Result<(), String> {
        let Some(corte) = self.pendentes.iter().position(|e| e.id == capitulo) else {
            let ids: Vec<&str> = self.pendentes.iter().map(|e| e.id.as_str()).collect();
            return Err(format!("--capitulo: não existe o evento {capitulo}. Os que existem: {}", ids.join(", ")));
        };
        let alvo = &self.pendentes[corte];
        let mut passados = self.passado(corte, s, None);
        // Um capítulo que junta ramos precisa de um deles: se nenhum veio por si, vale o primeiro.
        if !alvo.algum.is_empty() && !passados.iter().any(|&i| alvo.algum.contains(&self.pendentes[i].id)) {
            passados = self.passado(corte, s, alvo.algum.first().map(String::as_str));
        }
        let resposta = self.pergunta_de(alvo).and_then(|_| if let Gatilho::Fato(fato) = &alvo.quando { Some(fato.clone()) } else { None });
        // De trás para a frente, para os índices não mudarem; as ações, na ordem do arquivo.
        let mut eventos: Vec<Evento> = passados.iter().rev().map(|&i| self.pendentes.remove(i)).collect();
        eventos.reverse();
        for evento in eventos {
            self.aplicar(evento.acoes, false);
            // Um instante antes de tudo: as cenas que esperam a leitura destes eventos não esperam mais.
            self.ocorridos.insert(evento.id, (s.agora - 1.0, s.relogio));
        }
        self.fatos.extend(resposta);
        Ok(())
    }

    /// Para o evento que espera a resposta de uma escolha: quem fez a pergunta, e qual delas
    /// (a posição do evento que pergunta e a da ação dentro dele).
    fn pergunta_de(&self, evento: &Evento) -> Option<((usize, usize), &str)> {
        let Gatilho::Fato(fato) = &evento.quando else { return None };
        self.pendentes.iter().enumerate().find_map(|(i, quem)| {
            let k = quem.acoes.iter().position(|a| matches!(a, Acao::Escolha { opcoes, .. } if opcoes.iter().any(|(_, f)| f == fato)))?;
            Some(((i, k), quem.id.as_str()))
        })
    }

    /// As posições, em `pendentes`, do que já aconteceu para quem abre o jogo no evento
    /// `corte`. `ramo` força um evento a mais no caminho.
    fn passado(&self, corte: usize, s: &Situacao, ramo: Option<&str>) -> Vec<usize> {
        let achar = |id: &str| self.pendentes.iter().find(|e| e.id == id);
        // Tudo de que o capítulo depende, e de que isso depende.
        let alvo = &self.pendentes[corte];
        let mut preciso: HashSet<&str> = ramo.into_iter().collect();
        let mut fila: Vec<&Evento> = std::iter::once(alvo).chain(ramo.and_then(achar)).collect();
        while let Some(evento) = fila.pop() {
            // De um `algum` de vários ramos não se força nenhum: vale o que a escolha ou a sorte der.
            let um = if evento.algum.len() == 1 { evento.algum.first() } else { None };
            let de_antes = evento.requer.iter().chain(evento.citados()).chain(um).map(String::as_str);
            for id in de_antes.chain(self.pergunta_de(evento).map(|(_, quem)| quem)) {
                if preciso.insert(id) {
                    fila.extend(achar(id));
                }
            }
        }
        // Cada pergunta tem uma resposta só: a do caminho ou, na falta, a primeira do arquivo.
        let do_caminho = || preciso.iter().filter_map(|id| achar(id)).chain(std::iter::once(alvo));
        let mut respondidas: HashMap<(usize, usize), &str> = do_caminho().filter_map(|e| Some((self.pergunta_de(e)?.0, e.id.as_str()))).collect();
        let mut vedados: HashSet<&str> = do_caminho().flat_map(|e| &e.impede).map(String::as_str).collect();
        let mut dados: HashSet<&str> = HashSet::new();
        let mut passados = Vec::new();
        for (i, evento) in self.pendentes[..corte].iter().enumerate() {
            let id = evento.id.as_str();
            let ja = |id: &String| dados.contains(id.as_str());
            let pergunta = self.pergunta_de(evento);
            let cabe = !evento.avulso
                && evento.requer.iter().chain(evento.citados()).all(ja)
                && (evento.algum.is_empty() || evento.algum.iter().any(ja))
                && !evento.impede.iter().any(ja)
                && !vedados.contains(id)
                && pergunta.is_none_or(|(k, quem)| dados.contains(quem) && respondidas.get(&k).is_none_or(|resposta| *resposta == id))
                && std::iter::once(&evento.quando).chain(&evento.se).all(|c| !matches!(c, Gatilho::Sorte(_)) || self.vale(c, id, s));
            if (cabe || preciso.contains(id)) && !evento.acoes.iter().any(|a| matches!(a, Acao::Fim(_))) {
                dados.insert(id);
                vedados.extend(evento.impede.iter().map(String::as_str));
                if let Some((k, _)) = pergunta {
                    respondidas.insert(k, id);
                }
                passados.push(i);
            }
        }
        passados
    }

    /// Onde a cena de um evento se passa: o lugar do gatilho dele ou, na falta, o da cena
    /// anterior no arquivo. Quem espera o sono acorda em casa.
    pub fn palco(&self, id: &str) -> Option<&str> {
        let ate = self.roteiro.iter().position(|e| e.id == id)?;
        let evento = &self.roteiro[ate];
        if let Gatilho::Fato(fato) = &evento.quando {
            if fato == "dormiu" {
                return None;
            }
            // A resposta acontece onde a pergunta foi feita.
            let pergunta = |a: &Acao| matches!(a, Acao::Escolha { opcoes, .. } if opcoes.iter().any(|(_, f)| f == fato));
            if let Some(quem) = self.roteiro.iter().find(|e| e.acoes.iter().any(pergunta)) {
                return self.palco(&quem.id);
            }
        }
        self.roteiro[..=ate].iter().rev().filter(|e| evento.avulso || !e.avulso).find_map(|e| match &e.quando {
            Gatilho::Area { em, .. } | Gatilho::Interagir { em, .. } => Some(em.as_str()),
            _ => None,
        })
    }

    /// Entrega ao mundo o que os eventos pediram: o peso na consciência, o dinheiro, o calor
    /// e as horas a pular. Devolve o desfecho, se algum evento encerrou a vida.
    pub fn liquidar(&mut self, vida: &mut Vida, relogio: &mut Relogio) -> Option<String> {
        let (peso, copeques) = std::mem::take(&mut self.saldo);
        if peso != 0.0 {
            vida.pesar(peso);
        }
        vida.copeques = (vida.copeques + copeques).max(0);
        let calor = std::mem::take(&mut self.calor);
        if calor != 0.0 {
            vida.calor = (vida.calor + calor).clamp(0.0, 100.0);
        }
        let mut horas = std::mem::take(&mut self.passar);
        if let Some(hora) = self.ate.take() {
            horas += (hora - relogio.hora - horas).rem_euclid(24.0);
        }
        if horas > 0.0 {
            relogio.avancar(horas);
            vida.pular += horas;
        }
        self.fim.take()
    }
}

/// Aponta erros de roteiro na abertura do jogo, em vez de um evento que nunca dispara.
pub fn validar(eventos: &[Evento], lugares: &HashMap<String, Vec2>) -> Result<(), String> {
    let mut ids = HashSet::new();
    for e in eventos {
        if !ids.insert(e.id.as_str()) {
            return Err(format!("evento repetido: {}", e.id));
        }
    }
    // Os fatos que as escolhas registram e os que algum evento espera.
    let respostas: HashSet<&str> = eventos
        .iter()
        .flat_map(|e| &e.acoes)
        .filter_map(|a| if let Acao::Escolha { opcoes, .. } = a { Some(opcoes) } else { None })
        .flatten()
        .map(|(_, fato)| fato.as_str())
        .collect();
    let esperados: HashSet<&str> = eventos.iter().filter_map(|e| if let Gatilho::Fato(f) = &e.quando { Some(f.as_str()) } else { None }).collect();
    for e in eventos {
        let condicoes = || std::iter::once(&e.quando).chain(&e.se);
        for id in e.requer.iter().chain(&e.algum).chain(&e.impede).chain(e.citados()) {
            if !ids.contains(id.as_str()) {
                return Err(format!("{} depende de um evento que não existe: {id}", e.id));
            }
        }
        for condicao in condicoes() {
            let certo = match condicao {
                Gatilho::Hora { de, ate } => (0.0..=24.0).contains(de) && (0.0..=24.0).contains(ate),
                Gatilho::Sorte(chance) => (0.0..=1.0).contains(chance),
                Gatilho::ConscienciaAbaixo(v) | Gatilho::ConscienciaAcima(v) | Gatilho::CalorAcima(v) | Gatilho::CalorAbaixo(v) => (0.0..=100.0).contains(v),
                Gatilho::Horas { horas, .. } => *horas >= 0.0,
                _ => true,
            };
            if !certo {
                return Err(format!("{}: condição fora da medida: {condicao:?}", e.id));
            }
        }
        if let Some(instante) = e.se.iter().find(|c| matches!(c, Gatilho::Interagir { .. } | Gatilho::Fato(_) | Gatilho::Inicio)) {
            return Err(format!("{}: `se` só aceita condições que duram, e não {instante:?}", e.id));
        }
        if let Gatilho::Fato(fato) = &e.quando
            && !FATOS_DO_MUNDO.contains(&fato.as_str())
            && !respostas.contains(fato.as_str())
        {
            return Err(format!("{} espera um fato que nada registra: {fato}", e.id));
        }
        let gatilhos = condicoes().filter_map(|c| match c {
            Gatilho::Area { em, .. } | Gatilho::Interagir { em, .. } => Some(em),
            _ => None,
        });
        let destinos = e.acoes.iter().filter_map(|a| match a {
            Acao::Destino(lugar) if !lugar.is_empty() => Some(lugar),
            Acao::Elenco { em, .. } => Some(em),
            _ => None,
        });
        for lugar in gatilhos.chain(destinos) {
            if !lugares.contains_key(lugar) {
                return Err(format!("{} cita um lugar que não existe no mapa: {lugar}", e.id));
            }
        }
        for acao in &e.acoes {
            match acao {
                Acao::Tempo(nome) if nome != "livre" && crate::atmosfera::clima::Tempo::de(nome).is_none() => {
                    return Err(format!("{} pede um tempo que não existe: {nome}", e.id));
                }
                Acao::Dar(peca) | Acao::Tirar(peca) if Item::de(peca).is_none() => {
                    return Err(format!("{} cita uma peça que não existe: {peca}", e.id));
                }
                Acao::Elenco { quem, .. } | Acao::Sair(quem) if !crate::povo::elenco::conhecido(quem) => {
                    return Err(format!("{} chama alguém que não está no elenco: {quem}", e.id));
                }
                Acao::Escolha { opcoes, .. } => {
                    if !(2..=7).contains(&opcoes.len()) {
                        return Err(format!("{}: uma escolha tem de 2 a 7 respostas", e.id));
                    }
                    if let Some((_, fato)) = opcoes.iter().find(|(_, fato)| !esperados.contains(fato.as_str())) {
                        return Err(format!("{}: nenhum evento espera a resposta {fato}", e.id));
                    }
                }
                Acao::Passar(horas) if *horas <= 0.0 => return Err(format!("{}: Passar precisa de horas positivas", e.id)),
                Acao::Ate(hora) if !(0.0..24.0).contains(hora) => return Err(format!("{}: Ate pede uma hora do relógio, de 0 a 24", e.id)),
                Acao::Fim(texto) if texto.trim().is_empty() => return Err(format!("{}: desfecho sem texto", e.id)),
                _ => {}
            }
        }
    }
    Ok(())
}

pub fn lugares_do(mapa: &Mapa) -> HashMap<String, Vec2> {
    mapa.lugares.iter().map(|l| (l.id.clone(), l.vista)).collect()
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Historia>()
        .add_message::<EventoOcorreu>()
        .add_systems(Startup, carregar)
        .add_systems(Update, avancar.in_set(Fase::Historia));
}

fn carregar(mut commands: Commands, mapa: Res<Mapa>, config: Res<Config>) -> Result {
    let caminho = FileAssetReader::get_base_path().join("assets/eventos.ron");
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?;
    let eventos: Vec<Evento> = ron::from_str(&texto).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let lugares = lugares_do(&mapa);
    validar(&eventos, &lugares)?;
    let mut historia = Historia::nova(eventos, lugares);
    // Sem semente pedida, cada abertura do jogo tem a sua sorte.
    historia.semente = config.semente.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1865, |d| d.as_nanos() as u64));
    if let Some(capitulo) = &config.capitulo {
        let vida = Vida::default();
        // O relógio do jogo ainda não existe na partida: começa no dia 1, na hora pedida.
        historia.saltar(capitulo, &Situacao { relogio: 24.0 + config.hora, semente: semente_da_vida(historia.semente, vida.vida_numero), ..default() })?;
        // Quem não disse onde quer começar começa onde a cena acontece.
        if config.em.is_none() && config.aqui.is_none() {
            historia.partida = historia.palco(capitulo).and_then(|id| mapa.lugar(id)).map(|l| (l.vista, l.alvo));
        }
        info!("história: aberta em {capitulo}; objetivo: {}", historia.objetivo);
    }
    commands.insert_resource(historia);
    Ok(())
}

/// Cada vida tem a sua sorte, tirada da semente da abertura.
pub fn semente_da_vida(semente: u64, vida: u32) -> u64 {
    semente ^ (vida as u64).wrapping_mul(0x2545_F491_4F6C_DD1D)
}

fn avancar(
    tempo: Res<Time>,
    mut intencao: ResMut<Intencao>,
    passo: Res<Passo>,
    mut fim: ResMut<Fim>,
    jogador: Single<(&Jogador, &Transform)>,
    mut historia: ResMut<Historia>,
    mut vida: ResMut<Vida>,
    mut relogio: ResMut<Relogio>,
    mut maos: ResMut<Maos>,
    mut conversa: ResMut<Conversa>,
    mut dicas: ResMut<Dicas>,
    mut avisos: MessageWriter<EventoOcorreu>,
    mut notas: MessageWriter<crate::diario::Nota>,
    mut sons: MessageWriter<Som>,
    mut viagens: MessageWriter<Viagem>,
) {
    if fim.0.is_some() {
        return;
    }
    if let Some((para, olhar)) = historia.partida.take() {
        viagens.write(Viagem { para, olhar });
    }
    if std::mem::take(&mut historia.limpar) {
        maos.trocar(None);
        // O que é da vida dele fica; o que apanhou pela rua, não.
        vida.casaco.reter(|item| matches!(item, Item::Relogio | Item::Pao | Item::Peixe | Item::Lebre | Item::Laco));
    }
    // Com uma pergunta da história na tela, os botões são dela e de mais ninguém.
    if historia.escolhendo() {
        conversa.encerrar();
        historia.responder(intencao.tomar_menu());
        if let Some((fato, desde)) = historia.decidiu.take() {
            notas.write(crate::diario::Nota::Escolha { fato, demorou: tempo.elapsed_secs() - desde });
        }
    }
    let (jogador, transform) = *jogador;
    let situacao = Situacao {
        posicao: transform.translation.xz(),
        passos: jogador.passos(&passo),
        interagiu: intencao.interagir,
        olhar: transform.forward().xz().normalize_or_zero(),
        agora: tempo.elapsed_secs(),
        relogio: relogio.dia as f32 * 24.0 + relogio.hora,
        hora: relogio.hora,
        dia: relogio.dia,
        consciencia: vida.consciencia,
        calor: vida.calor,
        lendo: !historia.na_tela.is_empty() || !historia.pensamentos.is_empty(),
        semente: semente_da_vida(historia.semente, vida.vida_numero),
    };
    for id in historia.avancar(&situacao) {
        info!("evento: {id}");
        avisos.write(EventoOcorreu(id));
    }
    if historia.usou_botao {
        intencao.interagir = false;
    }
    // A mão presa pelo pulso já tomou o botão neste quadro (`furto::decidir`).
    if dicas.e.is_none() {
        dicas.e = historia.dica.clone();
    }
    for (peca, dar) in std::mem::take(&mut historia.maos) {
        let Some(item) = Item::de(&peca) else { continue };
        if dar {
            // O que ele levava na mão desce para o casaco; se não couber, vai ao chão.
            if let Some(antes) = maos.trocar(Some(item.into())) {
                match vida.casaco.melhor_lugar(antes.item) {
                    Some(lugar) => drop(vida.casaco.guardar(antes, lugar)),
                    None => maos.cair.push(antes.item),
                }
            }
        } else if maos.segura == Some(item) {
            maos.trocar(None);
        } else {
            vida.casaco.tirar_um(item);
        }
    }
    if let Some(desfecho) = historia.liquidar(&mut vida, &mut relogio) {
        fim.0 = Some(desfecho);
    }
    for nome in std::mem::take(&mut historia.sons) {
        sons.write(Som::aqui(&nome, 0.9));
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::jogo::vida::COLAPSO;

    fn do_jogo() -> (Vec<Evento>, HashMap<String, Vec2>) {
        let eventos = ron::from_str(include_str!("../../assets/eventos.ron")).unwrap();
        (eventos, lugares_do(&Mapa::carregar().unwrap()))
    }

    fn em(posicao: Vec2, passos: u32, interagiu: bool, agora: f32) -> Situacao {
        Situacao { posicao, passos, interagiu, agora, consciencia: 60.0, hora: 12.0, dia: 1, ..default() }
    }

    fn ler(texto: &str) -> Vec<Evento> {
        ron::from_str(texto).unwrap()
    }

    /// Uma semente em que, na primeira vida, Lizavieta volta (ou não) para casa antes da hora.
    fn semente_com(volta: bool) -> u64 {
        (1..).find(|s| (sorte_de("lizavieta", semente_da_vida(*s, 1)) < 0.5) == volta).unwrap()
    }

    /// A mesa de jogo dos testes: a história, a vida e o relógio, sem o resto do mundo. As
    /// legendas são lidas na hora e o que os eventos pedem é entregue como no jogo.
    struct Mesa {
        h: Historia,
        lugares: HashMap<String, Vec2>,
        vida: Vida,
        relogio: Relogio,
        agora: f32,
        semente: u64,
        fim: Option<String>,
        /// O que foi posto nas mãos (verdadeiro) e o que foi tirado delas.
        maos: Vec<(String, bool)>,
        legendas: Vec<String>,
    }

    impl Mesa {
        fn nova(semente: u64) -> Self {
            let (eventos, lugares) = do_jogo();
            Self {
                h: Historia::nova(eventos, lugares.clone()),
                lugares,
                vida: Vida::default(),
                relogio: Relogio { hora: 19.0, dia: 1, ritmo: 0.0 },
                agora: 0.0,
                semente,
                fim: None,
                maos: Vec::new(),
                legendas: Vec::new(),
            }
        }

        /// Como `--capitulo`: tudo o que vem antes já aconteceu.
        fn aberta_em(capitulo: &str, semente: u64) -> Self {
            let mut mesa = Self::nova(semente);
            let situacao = mesa.situacao("stoliarny", false);
            mesa.h.saltar(capitulo, &situacao).unwrap();
            mesa
        }

        fn situacao(&self, em: &str, interagiu: bool) -> Situacao {
            Situacao {
                posicao: self.lugares[em],
                passos: 0,
                interagiu,
                agora: self.agora,
                relogio: self.relogio.dia as f32 * 24.0 + self.relogio.hora,
                hora: self.relogio.hora,
                dia: self.relogio.dia,
                consciencia: self.vida.consciencia,
                calor: self.vida.calor,
                lendo: false,
                semente: semente_da_vida(self.semente, self.vida.vida_numero),
                olhar: Vec2::ZERO,
            }
        }

        fn quadro(&mut self, em: &str, interagiu: bool) -> Vec<String> {
            if self.fim.is_some() {
                return Vec::new();
            }
            self.agora += 1.0;
            let novos = self.h.avancar(&self.situacao(em, interagiu));
            self.legendas.extend(self.h.pensamentos.drain(..));
            self.maos.append(&mut self.h.maos);
            // Como no jogo: o desfecho do roteiro primeiro; sem ele, a vida confere a consciência.
            self.fim = self.h.liquidar(&mut self.vida, &mut self.relogio).or_else(|| self.vida.colapso().map(str::to_owned));
            novos
        }

        /// Fica no lugar até a história sossegar, e conta o que aconteceu.
        fn ir(&mut self, em: &str) -> Vec<String> {
            let (mut tudo, mut quietos) = (Vec::new(), 0);
            while quietos < 8 && self.fim.is_none() {
                let novos = self.quadro(em, false);
                quietos = if novos.is_empty() { quietos + 1 } else { 0 };
                tudo.extend(novos);
            }
            tudo
        }

        /// Aperta o botão ali.
        fn agir(&mut self, em: &str) -> Vec<String> {
            let mut tudo = self.quadro(em, true);
            tudo.extend(self.ir(em));
            tudo
        }

        /// Responde à pergunta aberta com a opção que registra tal fato.
        fn responder(&mut self, em: &str, fato: &str) -> Vec<String> {
            let k = self.h.escolha.as_ref().and_then(|e| e.opcoes.iter().position(|(_, f)| f == fato));
            let k = k.unwrap_or_else(|| panic!("ninguém ofereceu {fato}; o menu: {:?}", self.h.menu()));
            self.h.responder(Navegacao { escolha: Some(k), ..default() });
            assert!(!self.h.escolhendo(), "a resposta {fato} não fechou o menu");
            self.ir(em)
        }

        fn dormir(&mut self) -> Vec<String> {
            self.h.registrar("dormiu");
            self.ir("stoliarny")
        }

        fn em_cena(&self, quem: &str) -> Option<&str> {
            self.h.elenco.iter().find(|(q, _)| q == quem).map(|(_, em)| em.as_str())
        }

        /// Missões 1 a 3, pelo caminho mais curto.
        fn ate_a_carta(&mut self) {
            self.ir("stoliarny");
            self.ir("velha");
            self.agir("velha");
            self.h.registrar("penhorou");
            self.ir("velha");
            self.ir("taberna");
            self.agir("taberna");
            self.dormir();
            assert!(self.agir("stoliarny").contains(&"carta".into()));
            // A dica do cocheiro vem quarenta segundos depois da carta.
            while !self.h.ocorreu("livre") {
                self.quadro("stoliarny", false);
            }
        }

        /// A cena do crime, como o apartamento a devolve ao roteiro (`crime.rs`): os fatos, e o
        /// que as provas de uma cena descuidada pesam. Aqui se joga o livro: Lizavieta volta pela
        /// sorte da vida, e quem ela encontra a mata; só quem revira ainda está lá quando Koch bate.
        fn crime(&mut self, saque: &str) -> Vec<String> {
            self.h.registrar("la_em_cima");
            let mut tudo = self.ir("velha");
            let volta = sorte_de("lizavieta", semente_da_vida(self.semente, self.vida.vida_numero)) < 0.5;
            let revira = saque == "revirar";
            let fatos = [("matou", true), ("revirou", revira), ("lizavieta_voltou", volta), ("lizavieta_cai", volta), ("koch", revira), ("saiu", true)];
            for (fato, _) in fatos.iter().filter(|(_, vale)| *vale) {
                self.h.registrar(fato);
            }
            // O que o jogo soma ao descer: a porta aberta, o sangue, o penhor no chão, e quem o viu.
            self.vida.calor += 12.0 + if revira { 18.0 } else { 0.0 } + if volta { 10.0 } else { 0.0 };
            tudo.extend(self.ir("velha"));
            tudo
        }

        /// Missões 4 a 7: do plano à febre, com as três escolhas do caminho.
        fn do_plano_a_febre(&mut self, rota: &str, saque: &str, pedra: &str) {
            self.ate_o_portao(rota);
            self.crime(saque);
            self.da_pedra_a_febre(pedra);
        }

        /// Missão 4: do plano ao portão da velha.
        fn ate_o_portao(&mut self, rota: &str) {
            self.ir("taberna");
            self.ir("siennaia");
            self.dormir();
            self.agir("stoliarny");
            self.responder("stoliarny", rota);
            assert_eq!(self.ir("velha"), ["patio"]);
        }

        /// Missões 5 a 7, depois da cena: a pedra, o machado devolvido, a delegacia e a febre.
        fn da_pedra_a_febre(&mut self, pedra: &str) {
            self.agir("esconderijo");
            self.responder("esconderijo", pedra);
            self.agir("stoliarny");
            self.dormir();
            self.agir("delegacia");
            assert!(self.fim.is_some() || self.ir("stoliarny").contains(&"febre".into()), "aconteceu: {:?}", self.h.ocorridos.keys());
        }

        /// Missões 8 e 9 e o começo da 10: as três conversas de Porfíri e as duas visitas a Sônia.
        fn da_febre_ao_prazo(&mut self, respostas: [&str; 5]) {
            let [viuva, primeira, segunda, sonia, terceira] = respostas;
            self.ir("sadovaia");
            self.agir("sadovaia");
            self.responder("sadovaia", viuva);
            self.agir("delegacia");
            self.responder("delegacia", primeira);
            self.ir("stoliarny");
            self.agir("sonia");
            self.dormir();
            self.agir("delegacia");
            self.responder("delegacia", segunda);
            self.agir("sonia");
            self.responder("sonia", sonia);
            self.agir("stoliarny");
            assert!(self.responder("stoliarny", terceira).contains(&"prazo".into()), "aconteceu: {:?}", self.h.ocorridos.keys());
        }
    }

    #[test]
    fn roteiro_e_valido() {
        let (eventos, lugares) = do_jogo();
        validar(&eventos, &lugares).unwrap();
        // Os cinco desfechos do desenho: quatro escritos aqui, o colapso em `vida.rs`.
        let fins: Vec<&str> = eventos.iter().flat_map(|e| &e.acoes).filter_map(|a| if let Acao::Fim(texto) = a { texto.split('\n').next() } else { None }).collect();
        for titulo in ["CONFISSÃO", "FUGA", "PRISÃO", "SUICÍDIO"] {
            assert!(fins.contains(&titulo), "falta o desfecho {titulo}");
        }
        assert!(COLAPSO.starts_with("COLAPSO"));
    }

    #[test]
    fn a_historia_vai_do_ensaio_a_carta_da_mae() {
        let (eventos, lugares) = do_jogo();
        let (casa, velha, taberna) = (lugares["stoliarny"], lugares["velha"], lugares["taberna"]);
        let mut h = Historia::nova(eventos, lugares);
        h.avancar(&em(casa, 0, true, 0.0));
        assert!(!h.objetivo.is_empty());
        assert_eq!(h.destino, Some(velha));
        // Dormir antes da hora não adianta nada na história.
        h.registrar("dormiu");
        h.avancar(&em(casa.midpoint(velha), 500, false, 60.0));
        assert!(h.avancar(&em(velha, 730, false, 200.0)).contains(&"chegada".into()));
        h.avancar(&em(velha, 730, false, 201.0));
        assert!(h.dica.is_some());
        assert_eq!(h.avancar(&em(velha, 730, true, 202.0)), ["campainha"]);
        assert!(h.usou_botao && h.sons.contains(&"sineta".into()));
        assert_eq!(h.avancar(&em(velha, 730, false, 208.0)), ["fresta"]);
        assert!(h.ocorreu("fresta") && h.elenco.contains(&("aliona".into(), "velha".into())), "a velha vem à porta");
        h.registrar("penhorou");
        assert_eq!(h.avancar(&em(velha, 730, false, 210.0)), ["penhor"]);
        assert_eq!((h.destino, h.saldo.0), (Some(taberna), -4.0));
        assert!(h.elenco.is_empty(), "e fecha a porta");
        assert_eq!(h.avancar(&em(taberna, 900, false, 400.0)), ["taberna"]);
        assert_eq!(h.avancar(&em(taberna, 900, true, 401.0)), ["marmieladov"]);
        assert!(h.pensamentos.iter().any(|fala| fala.starts_with("Marmieládov: ")), "a fala vai com o nome na frente");
        // Na taberna as legendas correm; da rua, a fala dele espera doze segundos e então sai.
        let mut ouvidas = 0;
        while h.pensamentos.front().is_some_and(|f| !f.starts_with("Marmieládov: ")) {
            assert!(matches!(h.proxima(taberna + Vec2::new(60.0, 0.0), 402.0), Legenda::Frase(_)), "pensamento não espera por lugar");
            ouvidas += 1;
        }
        assert!(ouvidas < 40);
        let longe = taberna + Vec2::new(60.0, 0.0);
        assert_eq!(h.proxima(longe, 403.0), Legenda::Espera);
        assert_eq!(h.proxima(longe, 410.0), Legenda::Espera);
        assert!(matches!(h.proxima(taberna, 411.0), Legenda::Frase(f) if f.starts_with("Marmieládov: ")), "de volta, ele fala");
        if h.pensamentos.front().is_some_and(|f| f.starts_with("Marmieládov: ")) {
            assert_eq!(h.proxima(longe, 420.0), Legenda::Espera);
            assert!(matches!(h.proxima(longe, 432.5), Legenda::Frase(_)), "esperou o que tinha de esperar");
        }
        // O botão da história pede o olhar: de costas para a porta, a mais de três metros, não vale.
        assert!(de_frente(Vec2::new(0.0, -8.0), Vec2::new(0.0, -1.0)) && !de_frente(Vec2::new(0.0, -8.0), Vec2::new(0.0, 1.0)));
        assert!(de_frente(Vec2::new(0.0, -2.0), Vec2::new(0.0, 1.0)) && de_frente(Vec2::new(5.0, -8.0), Vec2::ZERO));
        assert_eq!(h.destino, Some(casa));
        assert!(h.avancar(&em(casa, 1200, false, 600.0)).is_empty(), "a carta só chega depois de dormir");
        h.registrar("dormiu");
        assert_eq!(h.avancar(&em(casa, 1200, false, 601.0)), ["manha"]);
        assert_eq!(h.avancar(&em(casa, 1200, true, 602.0)), ["carta"]);
        assert_eq!(h.destino, Some(taberna), "a carta empurra para a rua, e a história segue");
        assert_eq!(h.avancar(&em(casa, 1200, false, 700.0)), ["livre"]);
        h.recomecar();
        assert!(h.limpar && h.elenco.is_empty());
        assert_eq!(h.avancar(&em(casa, 0, false, 0.0)), ["saida"], "uma vida nova recomeça a história");
    }

    #[test]
    fn do_plano_ao_crime_e_a_febre() {
        let mut m = Mesa::nova(semente_com(true));
        m.ate_a_carta();
        // 4. O plano: a conversa ouvida, a notícia da praça, o machado e o caminho.
        assert_eq!(m.ir("taberna"), ["estudante"]);
        assert!(m.legendas.iter().any(|l| l.starts_with("O oficial: ")));
        assert_eq!(m.em_cena("lizavieta"), Some("siennaia"));
        assert_eq!(m.ir("siennaia"), ["feira"]);
        assert_eq!(m.dormir(), ["vespera"]);
        assert_eq!((m.relogio.hora, m.em_cena("lizavieta")), (18.0, None), "dorme o dia inteiro e acorda às seis");
        assert!(!m.h.ocorreu("patio"), "sem machado e sem caminho não há crime");
        assert_eq!(m.agir("stoliarny"), ["machado"]);
        assert_eq!(m.maos, [("machado".to_string(), true)]);
        assert!(m.h.escolhendo() && m.h.menu().lines().count() == 4, "o menu: {}", m.h.menu());
        // Com a pergunta na tela, o botão não serve a mais nada.
        m.quadro("stoliarny", true);
        assert!(m.h.dica.is_none() && !m.h.usou_botao && m.h.escolhendo());
        m.h.responder(Navegacao { passo: -1, ..default() });
        assert!(m.h.menu().lines().nth(3).is_some_and(|l| l.starts_with('›')), "o cursor dá a volta: {}", m.h.menu());
        let pular = m.vida.pular;
        assert_eq!(m.responder("stoliarny", "ir_tarde"), ["ir_tarde", "caminho"]);
        assert_eq!(m.relogio.hora, 19.5, "quem espera no patamar sai às sete e meia");
        assert_eq!(m.vida.pular, pular + 1.5, "e a hora e meia de espera não dá fome");

        // 5. O crime.
        let (consciencia, calor) = (m.vida.consciencia, m.vida.calor);
        assert_eq!(m.ir("velha"), ["patio"]);
        // Daqui em diante quem manda é a cena: o botão diante do portão não é do roteiro, e a
        // velha espera lá em cima, não na calçada.
        assert!(m.em_cena("aliona").is_none() && m.agir("velha").is_empty());
        // A sorte desta vida trouxe Lizavieta de volta, e ele ainda estava lá, revirando.
        assert_eq!(m.crime("revirar"), ["visita", "crime", "revirar", "lizavieta", "lizavieta_cai", "koch", "escada"]);
        assert!(m.h.ocorreu("crime") && !m.h.escolhendo());
        assert!(m.vida.consciencia <= consciencia - 20.0 && m.vida.calor >= calor + 20.0, "a consciência despenca e a polícia acorda");
        assert_eq!(m.h.destino, Some(m.lugares["esconderijo"]));
        assert_eq!(m.agir("esconderijo"), ["pedra"]);
        let copeques = m.vida.copeques;
        assert_eq!(m.responder("esconderijo", "ficar"), ["ficar", "espolio"]);
        assert_eq!(m.vida.copeques, copeques + 2500);
        assert_eq!(m.agir("stoliarny"), ["volta"]);
        assert_eq!(m.maos.last(), Some(&("machado".to_string(), false)), "o machado volta para debaixo do banco");

        // 6. A intimação e o desmaio. (A mesa não dorme de verdade: o fôlego das noites vem à mão.)
        m.vida.consciencia = 40.0;
        assert_eq!(m.dormir(), ["intimacao"]);
        assert_eq!((m.em_cena("porokh"), m.em_cena("nastacia")), (Some("delegacia"), Some("stoliarny")));
        let calor = m.vida.calor;
        assert_eq!(m.agir("delegacia"), ["delegacia", "desmaio"]);
        assert!(m.vida.calor > calor, "desmaiar ao ouvir falar do crime chama atenção");

        // 7. A febre: três dias passam de uma vez, sem cobrar fome nem sono.
        let (dia, pular) = (m.relogio.dia, m.vida.pular);
        assert_eq!(m.ir("stoliarny"), ["febre"]);
        assert_eq!((m.relogio.dia, m.vida.pular), (dia + 3, pular + 72.0));
        assert_eq!((m.em_cena("razumikhin"), m.em_cena("nastacia")), (Some("stoliarny"), Some("stoliarny")));
        assert!(m.legendas.iter().any(|l| l.starts_with("Razumíkhin: ")) && m.fim.is_none());

        // Noutra vida, com outra sorte, Lizavieta não volta.
        let mut m = Mesa::nova(semente_com(false));
        m.ate_a_carta();
        m.do_plano_a_febre("ir_direto", "so_a_bolsa", "enterrar");
        assert!(!m.h.ocorreu("lizavieta") && !m.h.ocorreu("koch") && !m.h.ocorreu("revirar") && m.h.ocorreu("febre"));
    }

    #[test]
    fn a_pergunta_espera_a_legenda_e_a_cena_seguinte_tambem() {
        let roteiro = ler(
            r#"[
            (id: "a", quando: Inicio, acoes: [Pensar("um"), Escolha(titulo: "E agora?", opcoes: [("Sim", "sim"), ("Não", "nao")])]),
            (id: "depois", quando: Lido("a"), acoes: [Pensar("dois")]),
            (id: "sim", quando: Fato("sim"), acoes: []),
            (id: "nao", quando: Fato("nao"), impede: ["sim"], acoes: []),
        ]"#,
        );
        validar(&roteiro, &HashMap::new()).unwrap();
        let mut h = Historia::nova(roteiro, HashMap::new());
        assert_eq!(h.avancar(&Situacao { agora: 1.0, ..default() }), ["a"], "a cena seguinte não entra no mesmo quadro");
        let lendo = Situacao { agora: 2.0, lendo: true, ..default() };
        assert!(h.avancar(&lendo).is_empty() && !h.escolhendo(), "com legenda na tela, nem pergunta nem cena");
        assert_eq!(h.avancar(&Situacao { agora: 3.0, ..default() }), ["depois"]);
        assert!(h.escolhendo());
        assert_eq!(h.menu(), "E agora?\n› 1  Sim\n   2  Não");
        h.responder(Navegacao { escolha: Some(5), ..default() });
        assert!(h.escolhendo(), "resposta que não existe não fecha o menu");
        h.responder(Navegacao { confirmar: true, ..default() });
        assert!(!h.escolhendo(), "confirmar fica com a opção do cursor");
        assert_eq!(h.avancar(&Situacao { agora: 4.0, ..default() }), ["sim"]);
        h.registrar("nao");
        assert!(h.avancar(&Situacao { agora: 5.0, ..default() }).is_empty(), "o caminho tomado fecha o outro");
    }

    #[test]
    fn hora_dia_consciencia_calor_e_sorte_seguram_o_evento() {
        let roteiro = ler(
            r#"[
            (id: "noite", quando: Hora(de: 22.0, ate: 4.0), acoes: []),
            (id: "tarde", quando: Hora(de: 14.0, ate: 18.0), se: [Dia(2)], acoes: []),
            (id: "oco", quando: ConscienciaAbaixo(20.0), acoes: []),
            (id: "firme", quando: Inicio, se: [ConscienciaAcima(50.0), CalorAbaixo(30.0)], acoes: []),
            (id: "cerco", quando: CalorAcima(90.0), acoes: [Calor(-5.0), Passar(2.0)]),
            (id: "nunca", quando: Sorte(0.0), acoes: []),
            (id: "sempre", quando: Sorte(1.0), acoes: []),
            (id: "depois", quando: Horas(evento: "sempre", horas: 3.0), acoes: [Ate(6.0)]),
        ]"#,
        );
        validar(&roteiro, &HashMap::new()).unwrap();
        let mut h = Historia::nova(roteiro, HashMap::new());
        let s = |hora: f32, dia: u32, consciencia: f32, calor: f32| Situacao { hora, dia, relogio: dia as f32 * 24.0 + hora, consciencia, calor, ..default() };
        assert_eq!(h.avancar(&s(15.0, 1, 40.0, 50.0)), ["sempre"]);
        assert_eq!(h.avancar(&s(17.0, 1, 40.0, 50.0)), [] as [&str; 0], "nem noite, nem dia dois, nem três horas passadas");
        assert_eq!(h.avancar(&s(23.0, 1, 40.0, 50.0)), ["noite", "depois"], "a janela atravessa a meia-noite");
        assert_eq!(h.avancar(&s(15.0, 2, 60.0, 10.0)), ["tarde", "firme"]);
        assert_eq!(h.avancar(&s(15.0, 2, 10.0, 95.0)), ["oco", "cerco"]);
        // O que os eventos pedem chega à vida e ao relógio.
        let (mut vida, mut relogio) = (Vida::default(), Relogio { hora: 15.0, dia: 2, ritmo: 0.0 });
        vida.calor = 95.0;
        assert_eq!(h.liquidar(&mut vida, &mut relogio), None);
        assert_eq!((vida.calor, relogio.dia, relogio.hora), (90.0, 3, 6.0), "duas horas e depois até as seis da manhã");
        assert_eq!(vida.pular, 15.0);
        // A sorte é da vida: a mesma semente responde igual, e vidas diferentes divergem.
        assert_eq!(sorte_de("lizavieta", 7), sorte_de("lizavieta", 7));
        let voltas = (0..200).filter(|v| sorte_de("lizavieta", semente_da_vida(1865, *v)) < 0.5).count();
        assert!((60..140).contains(&voltas), "em 200 vidas ela voltou {voltas} vezes");
    }

    #[test]
    fn desfecho_confissao() {
        for volta in [true, false] {
            let mut m = Mesa::nova(semente_com(volta));
            m.ate_a_carta();
            m.do_plano_a_febre("ir_volta", "so_a_bolsa", "enterrar");
            m.da_febre_ao_prazo(["dar_tudo", "p1_enfrentar", "p2_calar", "contou", "p3_perguntar"]);
            assert!(m.vida.consciencia >= 35.0, "quem se poupou chega inteiro ao fim: {}", m.vida.consciencia);
            assert_eq!(m.em_cena("svidrigailov"), Some("palais"));
            // Sem consciência não se confessa: a mão não chega ao trinco.
            let consciencia = std::mem::replace(&mut m.vida.consciencia, 20.0);
            assert_eq!(m.agir("delegacia"), ["recuo"]);
            assert!(m.fim.is_none());
            m.vida.consciencia = consciencia;
            assert_eq!(m.agir("siennaia"), ["encruzilhada"]);
            let fim = if volta { "fim_confissao_dupla" } else { "fim_confissao" };
            assert_eq!(m.agir("delegacia"), ["confissao", fim]);
            let texto = m.fim.clone().expect("a vida acaba na confissão");
            assert!(texto.starts_with("CONFISSÃO") && texto.contains(if volta { "Oito anos" } else { "Seis anos" }), "{texto}");
            assert!(m.agir("delegacia").is_empty(), "depois do fim, nada mais acontece");
        }
        // Quem calou diante de Sônia precisa voltar lá antes.
        let mut m = Mesa::nova(semente_com(false));
        m.ate_a_carta();
        m.do_plano_a_febre("ir_volta", "so_a_bolsa", "enterrar");
        m.da_febre_ao_prazo(["dar_tudo", "p1_enfrentar", "p2_rir", "calou", "p3_perguntar"]);
        m.vida.consciencia = 60.0;
        assert_eq!(m.agir("delegacia"), ["sem_sonia"]);
        assert_eq!(m.h.destino, Some(m.lugares["sonia"]));
        assert_eq!(m.agir("sonia"), ["segunda_vez"]);
        assert_eq!(m.agir("delegacia"), ["confissao", "fim_confissao"]);
    }

    #[test]
    fn desfecho_fuga() {
        let mut m = Mesa::aberta_em("svidrigailov", semente_com(false));
        assert!(m.ir("stoliarny").is_empty());
        assert!(m.vida.calor < 80.0 && m.em_cena("svidrigailov") == Some("palais"));
        assert!(m.ir("vladimirka").is_empty(), "sem o passaporte de Svidrigáilov a estrada não leva a nada");
        assert_eq!(m.agir("palais"), ["svidrigailov"]);
        assert_eq!(m.responder("palais", "aceitou"), ["aceitou", "noite"]);
        assert_eq!((m.h.tempo.as_deref(), m.h.destino), (Some("tempestade"), Some(m.lugares["vladimirka"])));
        assert!(m.vida.copeques >= 300_000 && m.em_cena("svidrigailov").is_none());
        assert_eq!(m.ir("vladimirka"), ["fuga"]);
        assert!(m.fim.as_deref().is_some_and(|t| t.starts_with("FUGA")));

        // Com a polícia no encalço, a barreira da estrada não deixa passar.
        let mut m = Mesa::aberta_em("aceitou", semente_com(false));
        assert_eq!(m.ir("stoliarny"), ["aceitou", "noite"], "abrir na resposta já a dá por dada");
        m.vida.calor = 88.0;
        assert_eq!(m.ir("vladimirka"), ["barreira"]);
        assert!(m.fim.as_deref().is_some_and(|t| t.starts_with("PRISÃO")));

        // Quem recusa ouve, de manhã, como Svidrigáilov foi para a América.
        let mut m = Mesa::aberta_em("recusou", semente_com(false));
        assert_eq!(m.ir("stoliarny"), ["recusou", "noite"]);
        m.relogio.avancar(9.0);
        assert_eq!(m.ir("stoliarny"), ["america"]);
        assert_eq!(m.h.tempo.as_deref(), Some("livre"));
        assert!(m.ir("vladimirka").is_empty() && m.fim.is_none());
    }

    #[test]
    fn desfecho_prisao() {
        // O prazo de Porfíri vence sem confissão.
        let mut m = Mesa::aberta_em("svidrigailov", semente_com(true));
        m.ir("stoliarny");
        m.relogio.avancar(47.0);
        assert!(m.ir("stoliarny").is_empty() && m.fim.is_none());
        m.relogio.avancar(2.0);
        assert_eq!(m.ir("stoliarny"), ["prazo_vencido", "prisao"]);
        assert!(m.fim.as_deref().is_some_and(|t| t.starts_with("PRISÃO") && t.contains("Quinze anos")));

        // Depois do crime, o calor no máximo basta, sem prazo nenhum.
        let mut m = Mesa::aberta_em("pedra", semente_com(false));
        m.ir("esconderijo");
        assert!(m.fim.is_none());
        m.vida.calor = 97.0;
        assert_eq!(m.ir("esconderijo"), ["prisao"]);

        // Quem já está confessando não é preso no meio da frase.
        let mut m = Mesa::aberta_em("confissao", semente_com(false));
        m.ir("delegacia");
        (m.vida.consciencia, m.vida.calor) = (60.0, 99.0);
        assert_eq!(m.quadro("delegacia", true), ["confissao"]);
        assert_eq!(m.ir("delegacia"), ["fim_confissao"]);

        // Antes do crime também se vai preso, por muito menos.
        let mut m = Mesa::nova(1);
        m.ir("stoliarny");
        m.vida.calor = 100.0;
        assert_eq!(m.ir("stoliarny"), ["preso_antes"]);
        assert!(m.fim.as_deref().is_some_and(|t| t.starts_with("PRISÃO") && t.contains("Seis meses")));
    }

    #[test]
    fn quem_nao_faz_tem_o_seu_verao() {
        let mut m = Mesa::nova(1);
        m.ate_a_carta();
        m.ate_o_portao("ir_direto");
        m.h.registrar("la_em_cima");
        assert_eq!(m.ir("velha"), ["visita"]);
        let consciencia = m.vida.consciencia;
        m.h.registrar("desistiu");
        assert_eq!(m.ir("velha"), ["desistiu"]);
        assert!(m.vida.consciencia > consciencia && m.h.destino == Some(m.lugares["stoliarny"]));
        // Daí em diante não há crime nesta vida, nem que a cena dissesse outra coisa.
        m.h.registrar("matou");
        assert!(m.ir("velha").is_empty() && !m.h.ocorreu("crime"));
        assert_eq!(m.agir("stoliarny"), ["verao"]);
        assert_eq!(m.maos.last(), Some(&("machado".to_string(), false)), "o machado volta para debaixo do banco");
        assert!(m.fim.as_deref().is_some_and(|f| f.starts_with("O VERÃO")), "{:?}", m.fim);
    }

    #[test]
    fn a_cena_jogada_abre_ramos_que_o_livro_nao_tinha() {
        // Lizavieta voltou, viu, e ele passou por ela: uma morte só na conta, e ela viva.
        let mut m = Mesa::nova(semente_com(false));
        m.ate_a_carta();
        m.ate_o_portao("ir_volta");
        let consciencia = m.vida.consciencia;
        for fato in ["la_em_cima", "matou", "lizavieta_voltou", "lizavieta_viu", "saiu"] {
            m.h.registrar(fato);
        }
        assert_eq!(m.ir("velha"), ["visita", "crime", "lizavieta", "lizavieta_viu", "escada"]);
        assert_eq!(m.vida.consciencia, consciencia - 30.0);
        m.da_pedra_a_febre("enterrar");
        m.da_febre_ao_prazo(["dar_tudo", "p1_enfrentar", "p2_calar", "contou", "p3_perguntar"]);
        assert!(m.h.ocorreu("promessa_velha") && !m.h.ocorreu("promessa_liz"));
        assert_eq!(m.agir("siennaia"), ["encruzilhada"]);
        assert_eq!(m.agir("delegacia"), ["confissao", "fim_confissao"]);

        // Matou e saiu sem levar nada: não há o que esconder debaixo da pedra.
        let mut m = Mesa::nova(semente_com(false));
        m.ate_a_carta();
        m.ate_o_portao("ir_volta");
        for fato in ["la_em_cima", "matou", "saiu_sem_nada"] {
            m.h.registrar(fato);
        }
        assert_eq!(m.ir("velha"), ["visita", "crime", "sem_nada", "espolio"]);
        assert_eq!(m.h.destino, Some(m.lugares["stoliarny"]));
        assert!(m.agir("esconderijo").is_empty());
        assert_eq!(m.agir("stoliarny"), ["volta"]);

        // A versão narrada: o livro em legendas, uma pergunta, e os mesmos fatos depois.
        let mut m = Mesa::nova(semente_com(false));
        m.ate_a_carta();
        m.ate_o_portao("ir_volta");
        m.h.registrar("narrada");
        assert_eq!(m.ir("velha"), ["narrada"]);
        assert!(m.h.escolhendo() && m.legendas.iter().any(|l| l.starts_with("Aliona: ")));
        assert_eq!(m.responder("velha", "n_revirar"), ["n_revirar"]);
        for fato in ["matou", "revirou", "koch", "saiu"] {
            m.h.registrar(fato);
        }
        assert_eq!(m.ir("velha"), ["crime", "revirar", "koch", "escada"]);
        assert!(!m.h.ocorreu("visita"));
    }

    #[test]
    fn desfecho_colapso() {
        // As piores escolhas, com Lizavieta morta, esvaziam a consciência antes da febre.
        let mut m = Mesa::nova(semente_com(true));
        m.ate_a_carta();
        m.do_plano_a_febre("ir_tarde", "revirar", "ficar");
        assert!(m.h.ocorreu("crime") && m.h.ocorreu("lizavieta_cai") && m.h.ocorreu("desmaio"));
        assert_eq!((m.vida.consciencia, m.vida.colapso()), (0.0, Some(COLAPSO)));
        assert_eq!(m.fim.as_deref(), Some(COLAPSO), "o colapso é da vida: nenhum evento escreve outro fim por cima");
        assert!(m.ir("stoliarny").is_empty() && !m.h.ocorreu("febre"), "e a história para ali");
        // As mesmas escolhas, sem a morte de Lizavieta, ainda deixam algum chão.
        let mut m = Mesa::nova(semente_com(false));
        m.ate_a_carta();
        m.do_plano_a_febre("ir_tarde", "revirar", "ficar");
        assert!(m.vida.consciencia > 0.0 && m.vida.colapso().is_none() && m.h.ocorreu("febre"));
    }

    #[test]
    fn desfecho_suicidio() {
        let mut m = Mesa::aberta_em("porfiri_1", semente_com(false));
        m.ir("stoliarny");
        // Com a consciência de pé, a ponte é só uma ponte.
        m.vida.consciencia = 50.0;
        m.ir("ponte_vozniessienski");
        m.quadro("ponte_vozniessienski", false);
        assert_eq!(m.h.dica, None);
        m.vida.consciencia = 25.0;
        m.quadro("ponte_vozniessienski", false);
        assert_eq!(m.h.dica.as_deref(), Some("Debruçar-se no parapeito"));
        assert_eq!(m.agir("ponte_vozniessienski"), ["parapeito"]);
        assert_eq!(m.responder("ponte_vozniessienski", "recuou"), ["recuou"]);
        assert!(m.fim.is_none() && m.vida.consciencia == 29.0);
        // A segunda vez é mais embaixo, na margem do canal.
        assert!(m.agir("canal").is_empty(), "ainda não está tão fundo");
        m.vida.consciencia = 15.0;
        assert_eq!(m.agir("canal"), ["margem"]);
        assert_eq!(m.responder("canal", "afundou"), ["afundou", "suicidio"]);
        assert!(m.fim.as_deref().is_some_and(|t| t.starts_with("SUICÍDIO")));

        let mut m = Mesa::aberta_em("parapeito", semente_com(true));
        m.ir("ponte_vozniessienski");
        m.vida.consciencia = 10.0;
        m.agir("ponte_vozniessienski");
        assert_eq!(m.responder("ponte_vozniessienski", "pulou"), ["pulou", "suicidio"]);
        // Antes do crime não há por que olhar a água desse jeito.
        let mut m = Mesa::nova(1);
        m.ir("stoliarny");
        m.vida.consciencia = 5.0;
        assert!(m.agir("ponte_vozniessienski").is_empty());
    }

    #[test]
    fn todo_capitulo_abre_pronto_para_acontecer() {
        let (eventos, lugares) = do_jogo();
        let respostas: HashMap<&str, &str> = eventos
            .iter()
            .flat_map(|e| e.acoes.iter().map(move |a| (e, a)))
            .filter_map(|(e, a)| if let Acao::Escolha { opcoes, .. } = a { Some((e, opcoes)) } else { None })
            .flat_map(|(e, opcoes)| opcoes.iter().map(move |(_, fato)| (fato.as_str(), e.id.as_str())))
            .collect();
        for capitulo in &eventos {
            for volta in [true, false] {
                let mut h = Historia::nova(eventos.clone(), lugares.clone());
                h.saltar(&capitulo.id, &Situacao { semente: semente_da_vida(semente_com(volta), 1), ..default() }).unwrap();
                let (id, ja) = (&capitulo.id, |id: &String| h.ocorreu(id));
                assert!(h.pendentes.iter().any(|e| e.id == *id), "{id} tem de continuar por acontecer");
                assert!(capitulo.requer.iter().chain(capitulo.citados()).all(ja), "{id}: falta o que ele requer");
                assert!(capitulo.algum.is_empty() || capitulo.algum.iter().any(ja), "{id}: falta um dos ramos");
                assert!(!capitulo.impede.iter().any(ja), "{id}: aconteceu o que o impede");
                if let Gatilho::Fato(fato) = &capitulo.quando
                    && let Some(quem) = respostas.get(fato.as_str())
                {
                    assert!(h.ocorreu(quem) && h.fatos.contains(fato), "{id}: a pergunta de {quem} já vem respondida");
                }
                for passado in eventos.iter().filter(|e| h.ocorreu(&e.id)) {
                    assert!(!passado.acoes.iter().any(|a| matches!(a, Acao::Fim(_))), "{id}: {} é um desfecho", passado.id);
                    assert!(passado.requer.iter().chain(passado.citados()).all(ja), "{id}: {} sem o que requer", passado.id);
                    assert!(!passado.impede.iter().any(ja), "{id}: {} com o que o impede", passado.id);
                }
                // Cada pergunta, uma resposta.
                let mut dadas: HashMap<&str, &str> = HashMap::new();
                for passado in eventos.iter().filter(|e| h.ocorreu(&e.id)) {
                    if let Gatilho::Fato(fato) = &passado.quando
                        && let Some(quem) = respostas.get(fato.as_str())
                    {
                        assert_eq!(dadas.insert(quem, &passado.id), None, "{id}: duas respostas a {quem}");
                    }
                }
            }
        }
        // O estado acompanha o salto: objetivo, elenco, bolsos, e a história à margem por fazer.
        let mut h = Historia::nova(eventos.clone(), lugares.clone());
        h.saltar("porfiri_1", &Situacao::default()).unwrap();
        assert!(h.objetivo.starts_with("Porfíri") && h.destino == Some(lugares["delegacia"]));
        assert!(h.elenco.contains(&("porfiri".into(), "delegacia".into())) && h.elenco.contains(&("sonia".into(), "sonia".into())));
        assert_eq!(h.maos, [("machado".to_string(), true), ("machado".to_string(), false)]);
        assert!(h.pensamentos.is_empty() && h.sons.is_empty() && h.passar == 0.0 && h.saldo.0 < -20.0 && h.calor > 0.0);
        assert!(!h.ocorreu("mae") && !h.ocorreu("relogio") && !h.ocorreu("enterro"));
        assert_eq!((h.palco("porfiri_1"), h.palco("crime"), h.palco("vespera"), h.palco("aceitou")), (Some("delegacia"), Some("velha"), None, Some("palais")));
        assert!(h.saltar("nao_existe", &Situacao::default()).is_err());
    }

    #[test]
    fn salvar_e_carregar_em_cada_capitulo_da_a_mesma_historia() {
        let (eventos, lugares) = do_jogo();
        for capitulo in &eventos {
            let mut h = Historia::nova(eventos.clone(), lugares.clone());
            h.saltar(&capitulo.id, &Situacao { agora: 500.0, relogio: 43.0, semente: semente_da_vida(semente_com(true), 1), ..default() }).unwrap();
            let guardada = h.guardar(620.0);
            // Vai ao arquivo e volta, numa abertura do jogo que só tem dez segundos.
            let guardada: HistoriaGuardada = ron::from_str(&ron::to_string(&guardada).unwrap()).unwrap();
            let mut outra = Historia::nova(eventos.clone(), lugares.clone());
            outra.restaurar(guardada.clone(), 10.0);
            let ids = |h: &Historia| h.pendentes.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
            assert_eq!(ids(&outra), ids(&h), "{}: os pendentes mudaram", capitulo.id);
            assert_eq!((&outra.objetivo, outra.destino, &outra.elenco, outra.semente), (&h.objetivo, h.destino, &h.elenco, h.semente), "{}", capitulo.id);
            assert_eq!(outra.guardar(10.0), guardada, "{}: o que foi guardado volta igual", capitulo.id);
            for (id, (quando, horas)) in &h.ocorridos {
                let (la, horas_la) = outra.ocorridos[id];
                assert!(((620.0 - quando) - (10.0 - la)).abs() < 1e-3 && *horas == horas_la, "{id}: o tempo desde o evento mudou");
            }
        }
        // Evento que saiu do roteiro some sem derrubar nada, e a pergunta aberta volta a esperar.
        let mut h = Historia::nova(eventos.clone(), lugares.clone());
        let mut guardada = h.guardar(0.0);
        guardada.ocorridos.push(("evento_que_nao_existe".into(), 3.0, 1.0));
        guardada.perguntas.push(("E agora?".into(), vec![("Ficar".into(), "ficou".into())]));
        h.restaurar(guardada, 0.0);
        assert!(!h.ocorreu("evento_que_nao_existe") && h.pendentes.len() == eventos.len() && h.espera.len() == 1);
    }

    #[test]
    fn roteiro_torto_e_erro() {
        let lugares = HashMap::from([("velha".to_string(), Vec2::ZERO)]);
        let vale = |texto: &str| validar(&ler(texto), &lugares).is_ok();
        assert!(!vale(r#"[(id: "a", quando: Inicio, requer: ["b"], acoes: [])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, impede: ["b"], acoes: [])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, algum: ["b"], acoes: [])]"#));
        assert!(!vale(r#"[(id: "a", quando: Lido("b"), acoes: [])]"#));
        assert!(!vale(r#"[(id: "a", quando: Area(em: "lua", raio: 1.0), acoes: [])]"#));
        assert!(vale(r#"[(id: "a", quando: Area(em: "velha", raio: 1.0), acoes: [Destino("")])]"#));
        assert!(vale(r#"[(id: "a", quando: Inicio, acoes: [Tempo("tempestade"), Tempo("livre")])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Tempo("neve")])]"#));
        assert!(!vale(r#"[(id: "a", quando: Hora(de: 8.0, ate: 25.0), acoes: [])]"#));
        assert!(!vale(r#"[(id: "a", quando: Sorte(1.5), acoes: [])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, se: [Fato("dormiu")], acoes: [])]"#), "fato é de um instante: não serve de condição");
        assert!(!vale(r#"[(id: "a", quando: Fato("voou"), acoes: [])]"#), "ninguém registra esse fato");
        assert!(vale(r#"[(id: "a", quando: Fato("dormiu"), acoes: [])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Escolha(titulo: "?", opcoes: [("Sim", "sim"), ("Não", "nao")])])]"#), "resposta que ninguém espera");
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Escolha(titulo: "?", opcoes: [("Sim", "sim")])]), (id: "sim", quando: Fato("sim"), acoes: [])]"#), "escolha de uma opção só");
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Dar("espada")])]"#));
        assert!(vale(r#"[(id: "a", quando: Inicio, acoes: [Dar("machado"), Tirar("machado")])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Elenco(quem: "napoleao", em: "velha")])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Elenco(quem: "sonia", em: "lua")])]"#));
        assert!(vale(r#"[(id: "a", quando: Inicio, acoes: [Elenco(quem: "sonia", em: "velha"), Sair("sonia")])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Passar(0.0)])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Ate(24.0)])]"#));
        assert!(!vale(r#"[(id: "a", quando: Inicio, acoes: [Fim(" ")])]"#));
    }
}
