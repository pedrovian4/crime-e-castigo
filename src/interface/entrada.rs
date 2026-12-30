//! Junta controle, teclado e mouse em intenções. O resto do jogo só lê `Intencao`,
//! então nenhum outro sistema precisa saber qual dispositivo está em uso.

use std::time::Duration;

use bevy::{
    input::{
        gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
        mouse::AccumulatedMouseMotion,
    },
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{config::Config, interface::opcoes::Opcoes, jogo::{eventos::EventoOcorreu, jogador::Pisada}};

const SENSIBILIDADE_MOUSE: f32 = 0.0022;
/// Radianos por segundo com o analógico no máximo.
const SENSIBILIDADE_ANALOGICO: Vec2 = Vec2::new(2.8, 1.9);
const ZONA_MORTA: f32 = 0.15;

#[derive(Resource, Default)]
pub struct Intencao {
    /// x = lateral, y = frente. Comprimento máximo 1.
    pub mover: Vec2,
    /// Giro deste quadro em radianos (x = guinada, y = arfagem).
    pub olhar: Vec2,
    pub correr: bool,
    pub interagir: bool,
    /// Segunda ação do lugar (comer, acender vela, vender).
    pub alternativa: bool,
    /// Abre e fecha o mapa de papel.
    pub mapa: bool,
    /// Passa para a próxima hora do dia.
    pub hora: bool,
    /// Viagem rápida: +1 ou -1 na lista de lugares do romance.
    pub viagem: i32,
    /// Usa o que tem na mão: come, bebe, golpeia.
    pub usar: bool,
    /// Atira o que tem na mão.
    pub atirar: bool,
    /// Guarda no bolso o que tem na mão, ou tira dele a próxima coisa.
    pub guardar: bool,
    /// Empurra com as duas mãos quem está na frente.
    pub empurrar: bool,
    /// Tira ou põe o chapéu.
    pub chapeu: bool,
    /// Pula, ou passa por cima do que está à frente.
    pub pular: bool,
    /// Agacha, ou levanta se já está agachado.
    pub agachar: bool,
    /// Numa conversa: a resposta escolhida direto pelo número (0 é a primeira).
    pub escolha: Option<usize>,
    /// Numa conversa: sobe (-1) ou desce (+1) na lista de respostas.
    pub menu: i32,
    /// Numa conversa: deixa para lá.
    pub voltar: bool,
    /// Último dispositivo usado, para o HUD mostrar o botão certo.
    pub usando_controle: bool,
    /// Passo de passeio: metade da velocidade, sem pressa.
    pub devagar: bool,
    /// Há quantos segundos cada botão está apertado; zero é solto.
    seguro: [f32; Acao::TODAS.len()],
    /// O botão solto neste quadro e quanto tempo ficou apertado.
    solto: [Option<f32>; Acao::TODAS.len()],
}

/// O que se faz com um botão. Uma tabela só ([`Acao::atalho`]) diz que tecla e que botão do
/// controle disparam cada ação e com que nome ela aparece na tela: a leitura dos
/// dispositivos, as dicas do HUD e os toques de roteiro (`--toques`) saem todos dela.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Acao {
    Interagir,
    Alternativa,
    Usar,
    Atirar,
    Guardar,
    Empurrar,
    Voltar,
    Mapa,
    Hora,
    Proximo,
    Anterior,
    Sobe,
    Desce,
    /// Tira e põe o chapéu.
    Chapeu,
    /// Pula, ou passa por cima do que está à frente.
    Pular,
    /// Agacha e levanta.
    Agachar,
}

#[derive(Clone, Copy)]
enum Tecla {
    Teclado(KeyCode),
    Mouse(MouseButton),
}

struct Atalho {
    tecla: Tecla,
    botao: GamepadButton,
    /// Como o botão se chama na tela, no teclado e no controle. Por extenso: a fonte do
    /// jogo não tem setas.
    nomes: [&'static str; 2],
    /// Como se chama em `--toques`.
    roteiro: &'static str,
}

impl Acao {
    pub const TODAS: [Acao; 16] = [
        Acao::Interagir, Acao::Alternativa, Acao::Usar, Acao::Atirar, Acao::Guardar, Acao::Empurrar, Acao::Voltar,
        Acao::Mapa, Acao::Hora, Acao::Proximo, Acao::Anterior, Acao::Sobe, Acao::Desce, Acao::Chapeu, Acao::Pular, Acao::Agachar,
    ];

    const fn atalho(self) -> Atalho {
        use GamepadButton as B;
        use Tecla::{Mouse, Teclado};
        let (tecla, botao, nomes, roteiro) = match self {
            Acao::Interagir => (Teclado(KeyCode::KeyE), B::South, ["E", "A"], "e"),
            Acao::Alternativa => (Teclado(KeyCode::KeyQ), B::West, ["Q", "X"], "q"),
            Acao::Usar => (Mouse(MouseButton::Left), B::RightTrigger2, ["botão esquerdo", "RT"], "usar"),
            Acao::Atirar => (Mouse(MouseButton::Right), B::RightTrigger, ["botão direito", "RB"], "atirar"),
            Acao::Guardar => (Teclado(KeyCode::KeyR), B::DPadDown, ["R", "direcional baixo"], "guardar"),
            Acao::Empurrar => (Teclado(KeyCode::KeyF), B::East, ["F", "B"], "f"),
            Acao::Voltar => (Teclado(KeyCode::Tab), B::East, ["Tab", "B"], "tab"),
            Acao::Mapa => (Teclado(KeyCode::KeyM), B::Select, ["M", "Select"], "mapa"),
            Acao::Hora => (Teclado(KeyCode::KeyT), B::DPadUp, ["T", "direcional cima"], "hora"),
            Acao::Proximo => (Teclado(KeyCode::KeyN), B::DPadRight, ["N", "direcional direita"], "proximo"),
            Acao::Anterior => (Teclado(KeyCode::KeyB), B::DPadLeft, ["B", "direcional esquerda"], "anterior"),
            Acao::Sobe => (Teclado(KeyCode::ArrowUp), B::DPadUp, ["seta para cima", "direcional cima"], "cima"),
            Acao::Desce => (Teclado(KeyCode::ArrowDown), B::DPadDown, ["seta para baixo", "direcional baixo"], "baixo"),
            Acao::Chapeu => (Teclado(KeyCode::KeyH), B::RightThumb, ["H", "apertar o analógico direito"], "chapeu"),
            Acao::Pular => (Teclado(KeyCode::Space), B::North, ["Espaço", "Y"], "pular"),
            Acao::Agachar => (Teclado(KeyCode::KeyC), B::LeftTrigger2, ["C", "LT"], "agachar"),
        };
        Atalho { tecla, botao, nomes, roteiro }
    }

    /// A ação que `--toques` chama por este nome.
    pub fn do_roteiro(nome: &str) -> Option<Acao> {
        Acao::TODAS.into_iter().find(|a| a.atalho().roteiro == nome)
    }
}

/// O que um menu aberto lê dos botões.
#[derive(Default, Clone, Copy)]
pub struct Navegacao {
    pub confirmar: bool,
    /// A resposta apontada direto pelo número (0 é a primeira).
    pub escolha: Option<usize>,
    pub passo: i32,
    pub voltar: bool,
}

impl Navegacao {
    /// Onde o cursor fica, numa lista de `n` itens, depois deste quadro.
    pub fn mover(&self, cursor: usize, n: usize) -> usize {
        (cursor as i32 + self.passo).rem_euclid(n.max(1) as i32) as usize
    }

    /// O item decidido neste quadro, se houve: pelo número, ou confirmando o do cursor.
    pub fn decidido(&self, cursor: usize, n: usize) -> Option<usize> {
        self.escolha.filter(|&k| k < n).or(self.confirmar.then_some(cursor)).filter(|&k| k < n)
    }
}

/// Um menu como o HUD o escreve: o título e as opções numeradas, com a marca no cursor.
pub fn menu_escrito<T: std::fmt::Display>(titulo: &str, cursor: usize, opcoes: impl IntoIterator<Item = T>) -> String {
    let linhas = opcoes.into_iter().enumerate().map(|(k, o)| format!("{} {}  {o}", if k == cursor { "›" } else { "  " }, k + 1));
    std::iter::once(titulo.to_string()).chain(linhas).collect::<Vec<_>>().join("\n")
}

impl Intencao {
    /// O nome, na tela, do botão que faz `acao` no dispositivo que está em uso.
    pub fn rotulo(&self, acao: Acao) -> &'static str {
        acao.atalho().nomes[usize::from(self.usando_controle)]
    }

    /// O botão está apertado agora.
    pub fn segurando(&self, acao: Acao) -> bool {
        self.seguro[acao as usize] > 0.0
    }

    /// Há quantos segundos o botão está apertado; zero se está solto.
    pub fn segura_ha(&self, acao: Acao) -> f32 {
        self.seguro[acao as usize]
    }

    /// Soltou o botão neste quadro: quanto tempo ele ficou apertado.
    pub fn soltou(&self, acao: Acao) -> Option<f32> {
        self.solto[acao as usize]
    }

    /// Com um menu na tela os botões são dele: entrega o que ele lê e apaga o resto, para
    /// que nada mais no jogo os veja neste quadro.
    pub fn tomar_menu(&mut self) -> Navegacao {
        let lido = Navegacao { confirmar: self.interagir, escolha: self.escolha, passo: self.menu, voltar: self.voltar || self.alternativa };
        (self.interagir, self.alternativa, self.usar, self.atirar) = (false, false, false, false);
        (self.escolha, self.seguro, self.solto) = (None, default(), default());
        (self.guardar, self.empurrar, self.hora, self.viagem) = (false, false, false, 0);
        lido
    }
}

/// Roda antes de tudo que reage ao jogador.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct LerEntrada;

pub fn plugin(app: &mut App) {
    app.init_resource::<Intencao>()
        .add_systems(Startup, prender_cursor)
        .add_systems(Update, (alternar_pausa, ler).chain().in_set(LerEntrada))
        .add_systems(PostUpdate, vibrar);
}

/// Pulso curto no controle quando a história avança, e a batida de cada pé na corrida.
fn vibrar(
    mut eventos: MessageReader<EventoOcorreu>,
    mut pisadas: MessageReader<Pisada>,
    intencao: Res<Intencao>,
    opcoes: Res<Opcoes>,
    controles: Query<Entity, With<Gamepad>>,
    mut pedidos: MessageWriter<GamepadRumbleRequest>,
) {
    let (historia, pes): (usize, Vec<Pisada>) = (eventos.read().count(), pisadas.read().copied().collect());
    if !intencao.usando_controle || !opcoes.vibracao {
        return;
    }
    // Só correndo o pé se sente na mão; andando seria ruído. Cada pé bate do seu lado.
    for pisada in pes.iter().filter(|p| p.forca > 0.7) {
        let forca = 0.10 * pisada.forca;
        let intensity = if pisada.pe == 0 { GamepadRumbleIntensity::strong_motor(forca) } else { GamepadRumbleIntensity::weak_motor(forca) };
        for gamepad in &controles {
            pedidos.write(GamepadRumbleRequest::Add { gamepad, duration: Duration::from_millis(45), intensity });
        }
    }
    if historia == 0 {
        return;
    }
    for gamepad in &controles {
        pedidos.write(GamepadRumbleRequest::Add {
            gamepad,
            duration: Duration::from_millis(180),
            intensity: GamepadRumbleIntensity::weak_motor(0.5),
        });
    }
}

/// Zona morta radial: não cria "degrau" ao sair dela nem prende o analógico nos eixos.
pub fn zona_morta(v: Vec2) -> Vec2 {
    let forca = v.length();
    if forca <= ZONA_MORTA {
        return Vec2::ZERO;
    }
    v / forca * ((forca - ZONA_MORTA) / (1.0 - ZONA_MORTA)).min(1.0)
}

fn prender_cursor(
    config: Res<Config>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if !config.roteirizado() {
        definir_cursor(&mut cursor, true);
    }
}

fn definir_cursor(cursor: &mut CursorOptions, preso: bool) {
    cursor.visible = !preso;
    cursor.grab_mode = if preso {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
}

fn alternar_pausa(
    config: Res<Config>,
    teclas: Res<ButtonInput<KeyCode>>,
    controles: Query<&Gamepad>,
    real: Res<Time<Real>>,
    mut tempo: ResMut<Time<Virtual>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    // No roteiro, `pausa` conta pelo relógio de verdade: o do jogo para junto com ela.
    let (agora, dt) = (real.elapsed_secs(), real.delta_secs());
    if config.roteirizado() {
        if config.toques.iter().any(|(quando, botao)| botao == "pausa" && *quando <= agora && *quando > agora - dt) {
            if tempo.is_paused() { tempo.unpause() } else { tempo.pause() }
        }
        return;
    }
    let apertou = teclas.just_pressed(KeyCode::Escape)
        || controles.iter().any(|c| c.just_pressed(GamepadButton::Start));
    if !apertou {
        return;
    }
    let pausar = !tempo.is_paused();
    if pausar {
        tempo.pause();
    } else {
        tempo.unpause();
    }
    definir_cursor(&mut cursor, !pausar);
}

fn ler(
    config: Res<Config>,
    tempo: Res<Time<Virtual>>,
    teclas: Res<ButtonInput<KeyCode>>,
    botoes: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    controles: Query<&Gamepad>,
    (opcoes, dicas): (Res<Opcoes>, Res<crate::jogo::vida::Dicas>),
    mut intencao: ResMut<Intencao>,
    mut seguros: Local<[f32; Acao::TODAS.len()]>,
    mut adiantados: Local<[Adiantado; 4]>,
    mut firmes: Local<[Firme; 2]>,
    mut correndo: Local<bool>,
) {
    let usava_controle = intencao.usando_controle;
    // O que sobrou do quadro passado diz quais apertos alguém já gastou.
    let sobrou = [intencao.interagir, intencao.alternativa, intencao.usar, intencao.empurrar];
    *intencao = Intencao {
        usando_controle: usava_controle,
        ..default()
    };
    if tempo.is_paused() {
        (*seguros, *adiantados) = default();
        return;
    }

    let eixo = |mais: KeyCode, menos: KeyCode| {
        f32::from(teclas.pressed(mais)) - f32::from(teclas.pressed(menos))
    };
    let mut mover = Vec2::new(
        eixo(KeyCode::KeyD, KeyCode::KeyA),
        eixo(KeyCode::KeyW, KeyCode::KeyS),
    );
    if config.passeio {
        mover.y = 0.8;
    }
    let mut olhar = -mouse.delta * SENSIBILIDADE_MOUSE * opcoes.mouse;
    let mut correr = teclas.pressed(KeyCode::ShiftLeft);
    let mut alternou = teclas.just_pressed(KeyCode::ShiftLeft);
    let mut devagar = teclas.pressed(KeyCode::AltLeft);
    if mouse.delta != Vec2::ZERO || teclas.get_pressed().next().is_some() || botoes.get_pressed().next().is_some() {
        intencao.usando_controle = false;
    }

    for controle in &controles {
        let esquerdo = zona_morta(controle.left_stick());
        let direito = zona_morta(controle.right_stick());
        mover += esquerdo;
        // Curva quadrática: mira fina perto do centro, giro rápido na borda.
        olhar += Vec2::new(-direito.x, direito.y)
            * direito.length()
            * SENSIBILIDADE_ANALOGICO
            * opcoes.analogico
            * tempo.delta_secs();
        alternou |= controle.any_just_pressed([GamepadButton::LeftTrigger, GamepadButton::LeftThumb]);
        correr |= controle.any_pressed([GamepadButton::LeftTrigger, GamepadButton::LeftThumb]);
        if esquerdo != Vec2::ZERO
            || direito != Vec2::ZERO
            || controle.get_pressed().next().is_some()
        {
            intencao.usando_controle = true;
        }
    }

    // Botões apertados por roteiro, para conferir o jogo sem ninguém na cadeira.
    let (agora, dt) = (tempo.elapsed_secs(), tempo.delta_secs());
    let roteiro: Vec<&str> = config.toques.iter().filter(|(quando, _)| *quando <= agora && *quando > agora - dt).map(|(_, botao)| toque(botao).0).collect();
    // No roteiro, `botão*segundos` segura o botão; `w`, `a`, `s`, `d`, `correr` e `devagar` andam,
    // e `gira<graus>` e `mira<graus>` viram o olhar por igual ao longo desse tempo.
    let seguros_no_roteiro: Vec<(&str, f32)> =
        config.toques.iter().map(|(quando, botao)| (*quando, toque(botao))).filter(|(quando, (_, dura))| *quando <= agora && agora < *quando + dura.max(dt)).map(|(_, (nome, dura))| (nome, dura.max(dt))).collect();
    for &(nome, dura) in &seguros_no_roteiro {
        let graus = |prefixo: &str| nome.strip_prefix(prefixo).and_then(|g| g.parse::<f32>().ok()).map(|g| g.to_radians() * dt / dura);
        match nome {
            "w" => mover.y += 1.0,
            "s" => mover.y -= 1.0,
            "d" => mover.x += 1.0,
            "a" => mover.x -= 1.0,
            "correr" => correr = true,
            "devagar" => devagar = true,
            _ => olhar += Vec2::new(graus("gira").unwrap_or(0.0), graus("mira").unwrap_or(0.0)),
        }
    }
    for (i, acao) in Acao::TODAS.into_iter().enumerate() {
        let atalho = acao.atalho();
        let na_mao = match atalho.tecla {
            Tecla::Teclado(tecla) => teclas.pressed(tecla),
            Tecla::Mouse(botao) => botoes.pressed(botao),
        };
        if na_mao || controles.iter().any(|c| c.pressed(atalho.botao)) || seguros_no_roteiro.iter().any(|(nome, _)| *nome == atalho.roteiro) {
            // O quadro em que se aperta já conta como segurando.
            seguros[i] += dt.max(1e-4);
            intencao.seguro[i] = seguros[i];
        } else if seguros[i] > 0.0 {
            intencao.solto[i] = Some(std::mem::take(&mut seguros[i]));
        }
    }
    let apertou = |acao: Acao| {
        let atalho = acao.atalho();
        let na_mao = match atalho.tecla {
            Tecla::Teclado(tecla) => teclas.just_pressed(tecla),
            Tecla::Mouse(botao) => botoes.just_pressed(botao),
        };
        na_mao || controles.iter().any(|c| c.just_pressed(atalho.botao)) || roteiro.contains(&atalho.roteiro)
    };
    intencao.interagir = apertou(Acao::Interagir);
    intencao.alternativa = apertou(Acao::Alternativa);
    intencao.mapa = apertou(Acao::Mapa);
    intencao.hora = apertou(Acao::Hora);
    intencao.viagem = i32::from(apertou(Acao::Proximo)) - i32::from(apertou(Acao::Anterior));
    intencao.usar = apertou(Acao::Usar);
    intencao.atirar = apertou(Acao::Atirar);
    intencao.guardar = apertou(Acao::Guardar);
    intencao.empurrar = apertou(Acao::Empurrar);
    intencao.chapeu = apertou(Acao::Chapeu);
    intencao.pular = apertou(Acao::Pular);
    intencao.agachar = apertou(Acao::Agachar);
    intencao.voltar = apertou(Acao::Voltar) || teclas.just_pressed(KeyCode::Backspace);
    intencao.menu = i32::from(apertou(Acao::Desce)) - i32::from(apertou(Acao::Sobe));
    let digitos = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7];
    intencao.escolha = digitos.iter().position(|&d| teclas.just_pressed(d)).or_else(|| roteiro.iter().find_map(|r| r.parse::<usize>().ok()).and_then(|n| n.checked_sub(1)));
    // O botão não troca de sentido debaixo do dedo: a dica é a do quadro passado.
    let firmes = [firmes[0].vale(dicas.e.as_deref(), agora), firmes[1].vale(dicas.q.as_deref(), agora)];
    intencao.interagir &= firmes[0];
    intencao.alternativa &= firmes[1];
    // O jogo espera pela mão: estes quatro apertos valem por um instante, até alguém usá-los.
    let apertos = [intencao.interagir, intencao.alternativa, intencao.usar, intencao.empurrar];
    let mut valem = [false; 4];
    for i in 0..4 {
        valem[i] = adiantados[i].passar(apertos[i], !sobrou[i], dt);
    }
    [intencao.interagir, intencao.alternativa, intencao.usar, intencao.empurrar] = valem;
    if opcoes.inverter {
        olhar.y = -olhar.y;
    }
    // Correr com um toque: liga no aperto e desliga no seguinte, ou quando ele para.
    if opcoes.correr_alterna {
        *correndo = (*correndo ^ alternou) && mover != Vec2::ZERO;
        correr = *correndo;
    }
    intencao.mover = mover.clamp_length_max(1.0);
    intencao.olhar = olhar;
    intencao.correr = correr;
    intencao.devagar = devagar && !correr;
}

/// O que um botão faria, e desde quando. Se a dica trocou de uma coisa para outra há menos de
/// dois décimos de segundo, o aperto não vale: quem apertou leu a anterior.
#[derive(Default)]
pub struct Firme {
    dica: Option<String>,
    trocou: bool,
    desde: f32,
}

impl Firme {
    pub const VALE: f32 = 0.2;

    /// Recebe a dica do quadro passado e diz se um aperto agora vale.
    pub fn vale(&mut self, dica: Option<&str>, agora: f32) -> bool {
        if self.dica.as_deref() != dica {
            self.trocou = self.dica.is_some() && dica.is_some();
            self.dica = dica.map(str::to_owned);
            self.desde = agora;
        }
        !(self.trocou && agora - self.desde < Self::VALE)
    }
}

/// Aperto que espera a sua vez: vale por um instante depois de dado, até alguém usá-lo.
/// Apertar E no fim de um gesto não se perde; apertar muito antes, sim.
#[derive(Default, Clone, Copy)]
pub struct Adiantado(f32);

impl Adiantado {
    pub const VALE: f32 = 0.15;

    /// `apertou` neste quadro; `usado` diz que alguém gastou o aperto no quadro anterior.
    /// Devolve se o botão ainda vale como apertado.
    pub fn passar(&mut self, apertou: bool, usado: bool, dt: f32) -> bool {
        if usado {
            self.0 = 0.0;
        }
        self.0 = if apertou { Self::VALE } else { (self.0 - dt).max(0.0) };
        self.0 > 0.0
    }
}

/// Perdão de mira: o alvo que estava ao alcance há um instante ainda conta.
#[derive(Default, Clone, Copy)]
pub struct Perdao(Option<(Entity, f32)>);

impl Perdao {
    pub const VALE: f32 = 0.12;

    /// Dado o alvo deste quadro, devolve o que vale: ele mesmo, ou o de há pouco.
    pub fn alvo(&mut self, agora: f32, visto: Option<Entity>) -> Option<Entity> {
        match visto {
            Some(alvo) => {
                self.0 = Some((alvo, agora));
                Some(alvo)
            }
            None => self.0.filter(|(_, quando)| agora - quando <= Self::VALE).map(|(alvo, _)| alvo),
        }
    }
}

/// Um toque do roteiro: o nome do botão e por quantos segundos fica apertado (`e`, `guardar*1.5`).
fn toque(escrito: &str) -> (&str, f32) {
    match escrito.split_once('*') {
        Some((nome, dura)) => (nome, dura.parse().unwrap_or(0.0)),
        None => (escrito, 0.0),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_acao_tem_o_seu_lugar_na_lista() {
        for (i, acao) in Acao::TODAS.into_iter().enumerate() {
            assert_eq!(acao as usize, i, "{acao:?} fora de ordem: segurar um botão leria outro");
        }
        assert_eq!((toque("guardar*1.5"), toque("e")), (("guardar", 1.5), ("e", 0.0)));
    }

    #[test]
    fn o_botao_nao_troca_de_sentido_debaixo_do_dedo() {
        let mut firme = Firme::default();
        // A dica aparece: vale na hora. Trocar de uma ação para outra pede dois décimos.
        assert!(firme.vale(None, 0.0) && firme.vale(Some("Comprar o pão"), 1.0));
        assert!(firme.vale(Some("Comprar o pão"), 1.5));
        assert!(!firme.vale(Some("Empurrar"), 2.0) && !firme.vale(Some("Empurrar"), 2.15));
        assert!(firme.vale(Some("Empurrar"), 2.21));
        // Sumir e reaparecer não é troca.
        assert!(firme.vale(None, 3.0) && firme.vale(Some("Comprar o pão"), 3.05));
    }

    #[test]
    fn o_aperto_adiantado_espera_a_mao_mas_nao_para_sempre() {
        // A mão fica ocupada por `gesto` segundos depois do aperto; quem consome é o gesto seguinte.
        let executa = |gesto: f32| {
            let (mut botao, dt) = (Adiantado::default(), 1.0 / 60.0);
            let mut vale = botao.passar(true, false, dt);
            let mut t = 0.0;
            while t < gesto {
                t += dt;
                vale = botao.passar(false, false, dt);
            }
            vale
        };
        assert!(executa(0.1), "a 0,1 s do fim do gesto o aperto ainda vale");
        assert!(!executa(0.3), "a 0,3 s já não");
        // Usado uma vez, não dispara de novo no quadro seguinte.
        let mut botao = Adiantado::default();
        assert!(botao.passar(true, false, 0.016));
        assert!(!botao.passar(false, true, 0.016));
    }

    #[test]
    fn a_mira_perdoa_um_instante() {
        let (mut perdao, a) = (Perdao::default(), Entity::from_raw_u32(3).unwrap());
        assert_eq!(perdao.alvo(1.0, Some(a)), Some(a));
        assert_eq!(perdao.alvo(1.1, None), Some(a), "saiu da mira há um décimo: ainda conta");
        assert_eq!(perdao.alvo(1.2, None), None);
    }

    #[test]
    fn zona_morta_filtra_ruido_e_preserva_o_maximo() {
        assert_eq!(zona_morta(Vec2::new(0.1, 0.05)), Vec2::ZERO);
        assert!((zona_morta(Vec2::X).length() - 1.0).abs() < 1e-5);
        assert!(zona_morta(Vec2::new(0.16, 0.0)).length() < 0.02);
    }
}
