use bevy::prelude::*;

use crate::{interface::entrada::Acao, atmosfera::luz};

const AJUDA: &str = "\
Uso: crime-e-castigo [opções]
  --npcs N        pedestres na rua (padrão: 500)
  --tela LxA      resolução (padrão: 1280x720)
  --hora H        tarde (padrão), noite, manha, dia ou um número de 0 a 24
  --em LUGAR      começa num lugar do romance (ex.: siennaia, isaac, velha)
  --clima TEMPO   impõe o tempo: abafado, limpo, nublado, garoa, chuva, tempestade,
                  neblina ou ventania (sem isso o tempo muda sozinho, a cada jogo diferente)
  --semente N     repete o mesmo verão: o tempo e os sorteios saem da semente
  --sem-sombras   desliga as sombras do sol
  --sem-oclusao   desliga a oclusão de ambiente (ganha alguns quadros em placa fraca)
  --sem-corpos    gente de formas simples, sem os modelos de assets/gente
  --gente PASTA   lê os modelos de gente de outra pasta dentro de assets
  --bench         percorre a rota do ensaio sozinho, sem vsync, e imprime o FPS
  --fotos         percorre a rota do ensaio e salva imagens em ./fotos
  --lugares       visita todos os lugares do romance e salva uma foto de cada
  --retratos S,S  joga normalmente, fotografa nesses instantes (em segundos) e sai
  --passeio       o jogador anda sozinho para a frente (para conferir o passo)
  --aqui X,Z,G    começa nesse ponto do mapa, virado G graus (0 olha para -Z, 90 para -X)
  --nova          começa do zero, sem continuar a vida guardada
  --salvo ARQ     guarda e retoma a vida nesse arquivo (o de costume fica em ~/.local/share)
  --diario        anota a partida em ./diario (decisões, ações, vazios); nada sai do computador
  --fps           mostra os quadros por segundo no canto
  --bolsos        deixa escrito no canto o que vai nos bolsos (sem isso, só com o casaco aberto)
  --narrada       a cena do crime só narrada, como na opção do menu
  --furto         ensaio do furto: põe alguém andando um passo à frente e escreve a conta no terminal
  --toques LISTA  aperta botões sozinho: instante:botão separados por vírgula, com os botões
                  e, q, f, usar, atirar, guardar, tab, cima, baixo, mapa, hora, proximo,
                  anterior e 1 a 7 (ex.: 4:e,6.5:2). Com *segundos o botão fica apertado
                  (3:guardar*1.5); w, a, s, d, correr e devagar andam (2:w*4), e
                  gira<graus> e mira<graus> viram o olhar nesse tempo (5:gira90*1)
  --mira G        começa olhando G graus para cima (negativo: para baixo)
  --mao PECA      começa com uma peça na mão: maca, pao, repolho, garrafa, pedra,
                  machado, moeda ou peixe
  --capitulo ID   abre a história num evento de assets/eventos.ron, com tudo o que vem
                  antes dado por acontecido (ex.: machado, crime, porfiri_1, contar, acusacao)
  --consciencia N começa com a consciência em N (0 a 100), para ensaiar a paranoia
  --truques LISTA põe em cena truques da paranoia, instante:nome separados por vírgula, com os
                  nomes olhar, costas, silencio, cochicho, passos e praca (ex.: 20:olhar,35:praca)
  --boato FEITO   quem está por perto viu o jogador fazer isto, para ensaiar a memória da rua:
                  empurrou, furtou, bateu, esmola, provocou ou ameacou
  --cena ID       encena à força uma cena de assets/cenas.ron, de novo a cada poucos segundos
  --briga TIPO    o mais próximo desse tipo (Operario, Mercador, Estudante...) vem brigar
                  (freguesia, troco, bebado_enxotado, menino_e_maca, tombo, circular)";

#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Config {
    pub npcs: usize,
    pub largura: u32,
    pub altura: u32,
    pub sombras: bool,
    pub oclusao: bool,
    pub corpos: bool,
    /// Pasta dos modelos de gente, dentro de `assets`.
    pub gente: String,
    pub bench: bool,
    pub fotos: bool,
    pub lugares: bool,
    pub hora: f32,
    pub em: Option<String>,
    /// Vistas de conferência: (lugar, distância do alvo, altura para onde olhar).
    /// Tempo imposto (um dos nomes de `clima::Tempo`, ou "relampago" para as fotos).
    pub clima: Option<String>,
    /// Semente do tempo e dos sorteios: a mesma dá o mesmo verão.
    pub semente: Option<u64>,
    pub ver: Vec<(String, f32, f32)>,
    /// Segundos parado em cada vista de `--ver`; com mais tempo a medida de FPS estabiliza.
    pub parada: f32,
    /// Jogo normal, mas tira fotos nestes instantes (segundos) e sai depois da última.
    pub retratos: Vec<f32>,
    /// Arfagem inicial em graus, para conferir o corpo em primeira pessoa.
    pub mira: Option<f32>,
    /// Peça que o jogador já começa segurando.
    pub mao: Option<String>,
    /// Anda sozinho para a frente.
    pub passeio: bool,
    /// Ponto de partida e guinada em graus.
    pub aqui: Option<(Vec2, f32)>,
    /// Botões apertados sozinhos: instante em segundos e nome do botão.
    pub toques: Vec<(f32, String)>,
    /// A lista do que vai nos bolsos fica sempre escrita no canto.
    pub bolsos: bool,
    /// A cena do crime em legendas, sem o apartamento.
    pub narrada: bool,
    /// Ensaio do furto: uma vítima à frente e a conta no terminal.
    pub furto: bool,
    /// Anota a partida em `diario/`, para medir o ritmo depois.
    pub diario: bool,
    /// Mostra os quadros por segundo no canto.
    pub fps: bool,
    /// Arquivo onde guardar a vida, em vez do lugar de costume; vale até nas partidas de teste.
    pub salvo: Option<String>,
    /// Começa do zero, sem ler a vida guardada.
    pub nova: bool,
    /// Evento em que a história começa; os anteriores contam como acontecidos.
    pub capitulo: Option<String>,
    /// Com quanta consciência a vida começa, de 0 a 100, para ensaiar o que ela muda.
    pub consciencia: Option<f32>,
    /// Truques da paranoia postos em cena à força: o instante e o nome.
    pub truques: Vec<(f32, String)>,
    /// O que a gente em volta viu o jogador fazer, para ensaiar a memória da rua.
    pub boato: Option<String>,
    /// Um tipo de gente que vem brigar com o jogador logo que o jogo abre (`briga.rs`).
    pub briga: Option<String>,
    /// Uma cena de rua (`assets/cenas.ron`) encenada à força, repetidas vezes.
    pub cena: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            npcs: 500,
            largura: 1280,
            altura: 720,
            sombras: true,
            oclusao: true,
            corpos: true,
            gente: "gente".into(),
            bench: false,
            fotos: false,
            lugares: false,
            hora: 19.0,
            em: None,
            clima: None,
            semente: None,
            ver: Vec::new(),
            parada: 0.8,
            retratos: Vec::new(),
            mira: None,
            mao: None,
            passeio: false,
            aqui: None,
            toques: Vec::new(),
            bolsos: false,
            narrada: false,
            furto: false,
            diario: false,
            fps: false,
            salvo: None,
            nova: false,
            capitulo: None,
            consciencia: None,
            boato: None,
            cena: None,
            briga: None,
            truques: Vec::new(),
        }
    }
}

impl Config {
    pub fn dos_argumentos(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut c = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--npcs" => {
                    c.npcs = args
                        .next()
                        .and_then(|v| v.parse().ok())
                        .ok_or("--npcs precisa de um número")?;
                }
                "--tela" => {
                    (c.largura, c.altura) = args
                        .next()
                        .and_then(|v| {
                            let (l, a) = v.split_once('x')?;
                            Some((l.parse().ok()?, a.parse().ok()?))
                        })
                        .filter(|&(l, a): &(u32, u32)| l > 0 && a > 0)
                        .ok_or("--tela precisa do formato 1280x720")?;
                }
                "--sem-sombras" => c.sombras = false,
                "--sem-oclusao" => c.oclusao = false,
                "--sem-corpos" => c.corpos = false,
                "--gente" => c.gente = args.next().ok_or("--gente precisa do nome de uma pasta dentro de assets")?,
                "--bench" => c.bench = true,
                "--fotos" => c.fotos = true,
                "--lugares" => c.lugares = true,
                "--hora" => {
                    c.hora = args.next().and_then(|v| luz::hora_de(&v)).ok_or("--hora aceita tarde, noite, manha, dia ou um número de 0 a 24")?;
                }
                "--ver" => {
                    let lista = args.next().ok_or("--ver precisa de lugar:distância[:altura], separados por vírgula")?;
                    for item in lista.split(',') {
                        let mut partes = item.split(':');
                        let id = partes.next().unwrap_or_default().to_string();
                        let numero = |p: Option<&str>, padrao: f32| p.map_or(Some(padrao), |v| v.parse().ok());
                        let (Some(distancia), Some(altura)) = (numero(partes.next(), 30.0), numero(partes.next(), 0.0)) else {
                            return Err(format!("--ver: não entendi {item}"));
                        };
                        c.ver.push((id, distancia, altura));
                    }
                }
                "--clima" => {
                    let nome = args.next().ok_or("--clima precisa de um nome")?;
                    if nome != "relampago" && crate::atmosfera::clima::Tempo::de(&nome).is_none() {
                        let nomes: Vec<&str> = crate::atmosfera::clima::Tempo::NOMES.iter().map(|(n, _)| *n).collect();
                        return Err(format!("--clima aceita {}", nomes.join(", ")));
                    }
                    c.clima = Some(nome);
                }
                "--semente" => c.semente = Some(args.next().and_then(|v| v.parse().ok()).ok_or("--semente precisa de um número inteiro")?),
                "--parada" => c.parada = args.next().and_then(|v| v.parse().ok()).filter(|&v: &f32| v >= 0.5).ok_or("--parada precisa de um tempo em segundos, 0.5 ou mais")?,
                "--retratos" => {
                    let lista = args.next().ok_or("--retratos precisa de instantes em segundos, separados por vírgula")?;
                    c.retratos = lista.split(',').map(|v| v.parse().map_err(|_| format!("--retratos: {v} não é um número"))).collect::<Result<_, _>>()?;
                }
                "--em" => c.em = Some(args.next().ok_or("--em precisa do nome de um lugar")?),
                "--passeio" => c.passeio = true,
                "--bolsos" => c.bolsos = true,
                "--narrada" => c.narrada = true,
                "--furto" => c.furto = true,
                "--diario" => c.diario = true,
                "--fps" => c.fps = true,
                "--nova" => c.nova = true,
                "--salvo" => c.salvo = Some(args.next().ok_or("--salvo precisa do caminho de um arquivo")?),
                "--aqui" => {
                    let numeros: Vec<f32> = args.next().unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect();
                    let [x, z, graus] = numeros[..] else { return Err("--aqui precisa de X,Z,GRAUS".into()) };
                    c.aqui = Some((Vec2::new(x, z), graus));
                }
                "--toques" => {
                    let conhecido = |botao: &str| {
                        let (nome, dura) = botao.split_once('*').map_or((botao, None), |(n, d)| (n, Some(d)));
                        let angulo = |prefixo: &str| nome.strip_prefix(prefixo).is_some_and(|g| g.parse::<f32>().is_ok());
                        let segurado = matches!(nome, "w" | "a" | "s" | "d" | "correr" | "devagar") || angulo("gira") || angulo("mira");
                        dura.is_none_or(|d| d.parse::<f32>().is_ok_and(|d| d > 0.0))
                            && (Acao::do_roteiro(nome).is_some() || (dura.is_none() && (nome == "pausa" || matches!(nome.parse::<usize>(), Ok(1..=7)))) || (dura.is_some() && segurado))
                    };
                    for item in args.next().ok_or("--toques precisa de instante:botão")?.split(',') {
                        let toque = item.split_once(':').and_then(|(quando, botao)| Some((quando.parse().ok()?, botao.to_string()))).filter(|(_, b)| conhecido(b));
                        c.toques.push(toque.ok_or(format!("--toques: não entendi {item}"))?);
                    }
                }
                "--mira" => c.mira = Some(args.next().and_then(|v| v.parse().ok()).filter(|g: &f32| g.abs() <= 86.0).ok_or("--mira precisa de um ângulo entre -86 e 86 graus")?),
                "--mao" => {
                    let nome = args.next().ok_or("--mao precisa do nome de uma peça")?;
                    if crate::jogo::eu::Item::de(&nome).is_none() {
                        return Err(format!("--mao: não conheço a peça {nome}"));
                    }
                    c.mao = Some(nome);
                }
                "--capitulo" => c.capitulo = Some(args.next().ok_or("--capitulo precisa do id de um evento de assets/eventos.ron")?),
                "--consciencia" => c.consciencia = Some(args.next().and_then(|v| v.parse().ok()).filter(|c| (0.0..=100.0).contains(c)).ok_or("--consciencia precisa de um número de 0 a 100")?),
                "--truques" => {
                    for item in args.next().ok_or("--truques precisa de instante:nome")?.split(',') {
                        let par = item.split_once(':').and_then(|(quando, nome)| Some((quando.parse().ok()?, nome.to_string())));
                        c.truques.push(par.ok_or(format!("--truques: não entendi {item}"))?);
                    }
                }
                "--boato" => c.boato = Some(args.next().filter(|nome| crate::povo::memoria::Feito::de_nome(nome).is_some()).ok_or("--boato precisa de empurrou, furtou, bateu, esmola, provocou ou ameacou")?),
                "--cena" => c.cena = Some(args.next().ok_or("--cena precisa do id de uma cena de assets/cenas.ron")?),
                "--briga" => c.briga = Some(args.next().filter(|nome| ron::from_str::<crate::povo::gente::Tipo>(nome).is_ok()).ok_or("--briga precisa de um tipo de gente: Operario, Mercador, Estudante, Mulher, Senhora, Velho, Menino ou Guarda")?),
                "--ajuda" | "--help" => return Err(AJUDA.into()),
                outro => return Err(format!("opção desconhecida: {outro}\n\n{AJUDA}")),
            }
        }
        Ok(c)
    }

    /// Alguma vista de `--ver` pede gente do romance.
    pub fn expoe_elenco(&self) -> bool {
        self.ver.iter().any(|v| v.0 == "!elenco")
    }

    /// Nestes modos a câmera anda sozinha e o jogador não controla nada.
    /// Ninguém na cadeira: o mouse fica solto e a pausa não existe.
    pub fn roteirizado(&self) -> bool {
        self.automatico() || !self.retratos.is_empty() || !self.toques.is_empty()
    }

    pub fn automatico(&self) -> bool {
        self.bench || self.fotos || self.lugares || !self.ver.is_empty()
    }
}
