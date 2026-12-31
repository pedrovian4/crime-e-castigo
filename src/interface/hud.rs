use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
};

use crate::{
    diario::Nota,
    jogo::eu::Item,
    jogo::conversa::Conversa,
    config::Config,
    interface::entrada::{Acao, Intencao},
    jogo::eventos::{Historia, Legenda},
    jogo::jogador::{Jogador, MoverJogador, Passo},
    atmosfera::luz::Relogio,
    mundo::mapa::Mapa,
    jogo::vida::{Dicas, Fala, Fase, Fim, Vida},
};

#[derive(Component)]
enum Painel {
    Relogio,
    Objetivo,
    Lugar,
    Dica,
    Fala,
    Pensamento,
    Pausa,
    Estado,
    Fim,
    /// As respostas possíveis numa conversa.
    Menu,
}

#[derive(Component)]
struct Cortina;

/// O quadro escuro atrás das respostas de uma conversa.
#[derive(Component)]
struct Quadro;

/// O pano de abertura: cobre a tela enquanto a cidade e a gente acabam de chegar à placa.
#[derive(Component)]
struct Abertura;

/// Segundos de pano fechado, e quanto ele leva para abrir.
const PANO: (f32, f32) = (3.2, 1.6);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, montar)
        .add_systems(Update, atualizar.after(MoverJogador).after(Fase::Bichos))
        .add_systems(Update, abrir.run_if(any_with_component::<Abertura>))
        .add_systems(Update, |conversa: Res<Conversa>, historia: Res<Historia>, mut quadro: Single<&mut Node, With<Quadro>>| {
            let mostrar = if conversa.aberta() || historia.escolhendo() { Display::Flex } else { Display::None };
            if quadro.display != mostrar {
                quadro.display = mostrar;
            }
        });
}

fn abrir(
    mut commands: Commands,
    tempo: Res<Time<Real>>,
    pano: Single<(Entity, &mut BackgroundColor, &Children), With<Abertura>>,
    mut letras: Query<&mut TextColor>,
) {
    let (entidade, mut fundo, filhos) = pano.into_inner();
    let t = ((tempo.elapsed_secs() - PANO.0) / PANO.1).clamp(0.0, 1.0);
    let opaco = 1.0 - t * t * (3.0 - 2.0 * t);
    if opaco <= 0.0 {
        commands.entity(entidade).despawn();
        return;
    }
    fundo.0.set_alpha(opaco);
    for &filho in filhos {
        if let Ok(mut cor) = letras.get_mut(filho) {
            // As letras somem antes do pano: a cidade aparece por trás de uma tela já limpa.
            cor.0.set_alpha((opaco * 2.0 - 1.0).max(0.0));
        }
    }
}

fn montar(
    mut commands: Commands,
    config: Res<Config>,
    recursos: Res<AssetServer>,
) {
    let fonte: Handle<Font> = recursos.load("fontes/NotoSerif-Regular.ttf");
    if !config.automatico() {
        let letra = |frase: &str, tamanho: f32, cor: Color| {
            (Text::new(frase), TextFont { font: fonte.clone().into(), font_size: FontSize::Px(tamanho), ..default() }, TextColor(cor), TextLayout::justify(Justify::Center))
        };
        commands.spawn((
            Abertura,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(14),
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(20),
            children![
                letra("Crime e Castigo", 54.0, Color::srgb(0.98, 0.95, 0.88)),
                letra("São Petersburgo, julho de 1865", 21.0, Color::srgb(0.72, 0.68, 0.60)),
                // O aviso: o crime do livro é jogado, e quem não quiser pode só lê-lo.
                (
                    letra("Este jogo põe um assassinato nas mãos de quem joga.\nNas opções, a cena do crime pode ficar só narrada.", 15.0, Color::srgb(0.52, 0.49, 0.44)),
                    Node { margin: UiRect::top(px(54)), ..default() },
                ),
            ],
        ));
    }
    let texto = |painel: Painel, tamanho: f32, alinhar: Justify, cor: Color| {
        (
            painel,
            Text::default(),
            TextFont { font: fonte.clone().into(), font_size: FontSize::Px(tamanho), ..default() },
            TextColor(cor),
            TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.85) },
            TextLayout::justify(alinhar),
            BackgroundColor(Color::NONE),
        )
    };
    let (papel, palido, fala) = (Color::srgb(0.98, 0.95, 0.88), Color::srgba(0.98, 0.95, 0.88, 0.72), Color::srgb(1.0, 0.86, 0.58));
    let canto = |top: Val, bottom: Val, left: Val, right: Val| Node { position_type: PositionType::Absolute, top, bottom, left, right, ..default() };
    commands.spawn((canto(px(14), auto(), px(18), auto()), children![texto(Painel::Objetivo, 19.0, Justify::Left, papel)]));
    commands.spawn((canto(px(14), auto(), auto(), px(18)), children![texto(Painel::Relogio, 17.0, Justify::Right, papel)]));
    commands.spawn((canto(auto(), px(14), px(18), auto()), children![texto(Painel::Estado, 15.0, Justify::Left, palido)]));
    commands.spawn((
        Node { position_type: PositionType::Absolute, top: px(52), width: percent(100), justify_content: JustifyContent::Center, ..default() },
        children![texto(Painel::Lugar, 26.0, Justify::Center, papel)],
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: percent(8),
            width: percent(100),
            padding: UiRect::horizontal(percent(16)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(14),
            ..default()
        },
        children![
            texto(Painel::Pausa, 34.0, Justify::Center, papel),
            texto(Painel::Dica, 19.0, Justify::Center, papel),
            texto(Painel::Fala, 21.0, Justify::Center, fala),
            texto(Painel::Pensamento, 24.0, Justify::Center, papel),
        ],
    ));
    commands.spawn((
        Quadro,
        Node { display: Display::None, position_type: PositionType::Absolute, right: percent(4), top: percent(30), max_width: percent(36), padding: UiRect::axes(px(18), px(14)), ..default() },
        BackgroundColor(Color::srgba(0.04, 0.035, 0.03, 0.62)),
        children![texto(Painel::Menu, 19.0, Justify::Left, papel)],
    ));
    commands.spawn((
        Cortina,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(percent(14)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.88)),
        GlobalZIndex(8),
        children![texto(Painel::Fim, 30.0, Justify::Center, papel)],
    ));
}

fn atualizar(
    tempo: Res<Time<Virtual>>,
    medidas: Res<DiagnosticsStore>,
    intencao: Res<Intencao>,
    mapa: Res<Mapa>,
    passo: Res<Passo>,
    relogio: Res<Relogio>,
    vida: Res<Vida>,
    (dicas, conversa, fim, config, maos, opcoes): (Res<Dicas>, Res<Conversa>, Res<Fim>, Res<Config>, Res<crate::jogo::eu::Maos>, Res<crate::interface::opcoes::Opcoes>),
    jogador: Single<(&Jogador, &Transform)>,
    (mut historia, mut lidas): (ResMut<Historia>, ResMut<crate::interface::pausa::Lidas>),
    mut falas: MessageReader<Fala>,
    mut notas: MessageWriter<Nota>,
    mut textos: Query<(&Painel, &mut Text, &mut TextFont, &mut BackgroundColor)>,
    mut cortina: Single<&mut Node, With<Cortina>>,
    mut pensamento: Local<Option<(String, f32)>>,
    mut fala: Local<Option<(String, f32, bool)>>,
) {
    let (jogador, transform) = *jogador;
    let aqui = transform.translation;
    let agora = tempo.elapsed_secs();
    // Quem já leu passa adiante: fora de conversa, o botão de voltar vira a página.
    let adiante = intencao.voltar && !conversa.aberta() && !historia.escolhendo();
    if let (true, Some((frase, ate))) = (adiante, pensamento.as_ref()) {
        if agora < *ate - 0.5 {
            notas.write(Nota::Pulou(frase.clone()));
        }
    }
    if pensamento.as_ref().is_none_or(|(_, ate)| agora >= *ate || adiante) {
        *pensamento = match historia.proxima(aqui.xz(), agora) {
            Legenda::Nada => None,
            // Quem saiu de perto vê só as reticências: a fala espera por ele.
            Legenda::Espera => Some(("...".into(), agora + 0.4)),
            Legenda::Frase(frase) => {
                let duracao = 2.5 + frase.chars().count() as f32 * 0.05;
                lidas.guardar(&frase);
                Some((frase, agora + duracao))
            }
        };
    }
    // A história espera a legenda sair da tela antes de abrir uma escolha, e o elenco sabe
    // por ela quem está falando.
    let na_tela = pensamento.as_ref().map_or("", |(frase, _)| frase.as_str());
    if historia.na_tela != na_tela {
        historia.na_tela = na_tela.to_owned();
    }
    if fala.as_ref().is_some_and(|(_, ate, _)| agora >= *ate) {
        *fala = None;
    }
    for dita in falas.read() {
        // O falatório alheio só vira legenda de perto, e nunca atropela quem fala com você.
        let ocupada = fala.as_ref().is_some_and(|(_, _, direta)| *direta);
        if dita.texto.is_empty() || (!dita.direta && (ocupada || dita.em.distance_squared(aqui) > 81.0)) {
            continue;
        }
        let duracao = 2.2 + dita.texto.chars().count() as f32 * 0.05;
        let linha = format!("{}: {}", dita.quem, dita.texto);
        if dita.direta {
            lidas.guardar(&linha);
        }
        *fala = Some((linha, agora + duracao, dita.direta));
    }
    let lugar = mapa
        .lugares
        .iter()
        .map(|l| (l.vista.distance(aqui.xz()), l))
        .filter(|(d, _)| *d < 45.0)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let acabou = fim.0.is_some();
    let mostrar = if acabou { Display::Flex } else { Display::None };
    if cortina.display != mostrar {
        cortina.display = mostrar;
    }

    let (agir, outra, voltar) = (intencao.rotulo(Acao::Interagir), intencao.rotulo(Acao::Alternativa), intencao.rotulo(Acao::Voltar));
    // No teclado as respostas têm número; no controle, escolhe-se com o direcional.
    let escolher = if intencao.usando_controle { format!("[direcional] escolher   [{agir}]") } else { "[1-7]".to_string() };
    for (painel, mut texto, mut letra, mut fundo) in &mut textos {
        // A legenda tem o tamanho que as opções pedem, e uma faixa escura atrás para quem precisa.
        if let Some(base) = match painel {
            Painel::Fala => Some(21.0),
            Painel::Pensamento => Some(24.0),
            _ => None,
        } {
            let tamanho = FontSize::Px(base * opcoes.legenda);
            if letra.font_size != tamanho {
                letra.font_size = tamanho;
            }
            let faixa = if opcoes.fundo_da_legenda && !texto.0.is_empty() { 0.62 } else { 0.0 };
            if fundo.0.alpha() != faixa {
                fundo.0 = Color::srgba(0.03, 0.03, 0.03, faixa);
            }
        }
        let novo = match painel {
            Painel::Fim => match &fim.0 {
                Some(como) => format!("{como}\n\nVida {} encerrada no dia {}.\n\n[{}]  Recomeçar", vida.vida_numero, relogio.dia, agir),
                None => String::new(),
            },
            _ if acabou => String::new(),
            Painel::Relogio => {
                // A hora só se lê tirando o relógio do bolso. Penhorado, resta ouvir o sino.
                let olha = intencao.segurando(Acao::Hora) && !conversa.aberta();
                let hora = match (olha, vida.casaco.tem(Item::Relogio) || maos.segura == Some(Item::Relogio)) {
                    (true, true) => format!("{} · dia {}", relogio.texto(), relogio.dia),
                    (true, false) => "O relógio ficou com a velha.".into(),
                    (false, _) => String::new(),
                };
                if config.fps {
                    let fps = medidas.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()).unwrap_or_default();
                    format!("{hora}\n{fps:.0} FPS")
                } else {
                    hora
                }
            }
            Painel::Objetivo if historia.objetivo.is_empty() => String::new(),
            Painel::Objetivo => format!("{}\n{} passos", historia.objetivo, jogador.passos(&passo)),
            Painel::Lugar => lugar.map(|(_, l)| l.nome.clone()).unwrap_or_default(),
            Painel::Menu if historia.escolhendo() => historia.menu(),
            Painel::Menu => conversa.texto(),
            Painel::Dica if historia.escolhendo() => format!("{escolher} decidir"),
            Painel::Dica if conversa.aberta() => format!("{escolher} dizer   [{voltar}] deixar para lá"),
            Painel::Dica => {
                // Com o casaco aberto os botões são dele: as ofertas do lugar saem da tela.
                let linhas = [(agir, &dicas.e), (outra, &dicas.q)];
                let botoes = linhas.iter().filter(|_| maos.aberto < 0.5).filter_map(|(botao, dica)| dica.as_ref().map(|d| format!("[{botao}]  {d}")));
                botoes.chain(dicas.mao.clone()).collect::<Vec<_>>().join("\n")
            }
            Painel::Fala => fala.as_ref().map(|(f, ..)| f.clone()).unwrap_or_default(),
            Painel::Pensamento => pensamento.as_ref().map(|(f, _)| f.clone()).unwrap_or_default(),
            // A pausa tem tela própria (`pausa.rs`).
            Painel::Pausa => String::new(),
            Painel::Estado => {
                // O corpo fala por sinais; as palavras dele ficam para a pausa.
                let estado = vida.estado(false);
                // Os bolsos só se leem com o casaco aberto, ou com a lista fixa ligada nas opções.
                match (estado.is_empty(), opcoes.bolsos || maos.aberto > 0.5) {
                    (true, true) => vida.bolsos(),
                    (false, true) => format!("{}\n{}", estado.join(", "), vida.bolsos()),
                    (_, false) => estado.join(", "),
                }
            }
        };
        // Só escreve quando muda: alterar o texto refaz o layout da interface.
        if texto.0 != novo {
            texto.0 = novo;
        }
    }
}
