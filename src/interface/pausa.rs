//! A pausa: de um lado as opções, do outro o que foi dito por último. Quem perdeu uma fala
//! para um esbarrão ou uma carroça relê aqui, e quem enjoa em primeira pessoa baixa o balanço.

use std::collections::VecDeque;

use bevy::prelude::*;

use crate::interface::opcoes::Opcoes;

/// Quantas falas a pausa guarda.
const GUARDA: usize = 30;

/// O que passou pela legenda, do mais antigo ao mais novo.
#[derive(Resource, Default)]
pub struct Lidas(VecDeque<String>);

impl Lidas {
    /// Guarda uma linha; a mesma frase duas vezes seguidas conta uma vez só.
    pub fn guardar(&mut self, linha: &str) {
        if linha.is_empty() || self.0.back().is_some_and(|ultima| ultima == linha) {
            return;
        }
        if self.0.len() == GUARDA {
            self.0.pop_front();
        }
        self.0.push_back(linha.to_owned());
    }

    /// As últimas `quantas`, a partir de `recuo` linhas para trás.
    pub fn pagina(&self, recuo: usize, quantas: usize) -> impl Iterator<Item = &String> {
        let fim = self.0.len().saturating_sub(recuo.min(self.0.len().saturating_sub(quantas)));
        self.0.range(fim.saturating_sub(quantas)..fim)
    }

    pub fn total(&self) -> usize {
        self.0.len()
    }
}

/// Onde está o cursor das opções e quanto se rolou a lista de falas.
#[derive(Resource, Default)]
struct Cursor {
    linha: usize,
    recuo: usize,
}

#[derive(Component)]
enum Coluna {
    Opcoes,
    /// Os valores, numa coluna só deles: a letra não é de largura fixa.
    Valores,
    Falas,
}

#[derive(Component)]
struct Tela;

/// Linhas de falas que cabem na coluna.
const A_VISTA: usize = 12;

pub fn plugin(app: &mut App) {
    app.init_resource::<Lidas>().init_resource::<Cursor>().add_systems(Startup, montar).add_systems(Update, folhear);
}

fn montar(mut commands: Commands, recursos: Res<AssetServer>) {
    let fonte: Handle<Font> = recursos.load("fontes/NotoSerif-Regular.ttf");
    let papel = Color::srgb(0.98, 0.95, 0.88);
    let texto = |coluna: Coluna, tamanho: f32| (coluna, Text::default(), TextFont { font: fonte.clone().into(), font_size: FontSize::Px(tamanho), ..default() }, TextColor(papel));
    commands.spawn((
        Tela,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::axes(percent(7), percent(9)),
            column_gap: percent(5),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.02, 0.025, 0.86)),
        GlobalZIndex(12),
        children![
            (Node { width: percent(30), ..default() }, children![texto(Coluna::Opcoes, 19.0)]),
            (Node { width: percent(11), ..default() }, children![texto(Coluna::Valores, 19.0)]),
            (Node { width: percent(49), ..default() }, children![texto(Coluna::Falas, 17.0)]),
        ],
    ));
}

/// O menu de opções como a tela o escreve: os nomes numa coluna, os valores na outra.
pub fn opcoes_escritas(opcoes: &Opcoes, cursor: usize) -> (String, String) {
    let mut nomes = vec!["Pausado".to_string(), String::new()];
    let mut valores = vec![String::new(); 2];
    for (k, linha) in Opcoes::LINHAS.iter().enumerate() {
        nomes.push(format!("{} {}", if k == cursor { ">" } else { "  " }, linha.nome));
        valores.push((linha.valor)(opcoes));
    }
    nomes.push(String::new());
    nomes.push("[cima/baixo] escolher\n[esquerda/direita] mudar\n[Esc] voltar".into());
    (nomes.join("\n"), valores.join("\n"))
}

fn folhear(
    tempo: Res<Time<Virtual>>,
    teclas: Res<ButtonInput<KeyCode>>,
    controles: Query<&Gamepad>,
    lidas: Res<Lidas>,
    vida: Res<crate::jogo::vida::Vida>,
    mut opcoes: ResMut<Opcoes>,
    mut cursor: ResMut<Cursor>,
    mut tela: Single<&mut Node, With<Tela>>,
    mut colunas: Query<(&Coluna, &mut Text)>,
) {
    let mostrar = if tempo.is_paused() { Display::Flex } else { Display::None };
    if tela.display != mostrar {
        tela.display = mostrar;
        cursor.recuo = 0;
    }
    if !tempo.is_paused() {
        return;
    }
    let apertou = |teclas_: &[KeyCode], botao: GamepadButton| teclas.any_just_pressed(teclas_.iter().copied()) || controles.iter().any(|c| c.just_pressed(botao));
    let total = Opcoes::LINHAS.len();
    if apertou(&[KeyCode::ArrowDown, KeyCode::KeyS], GamepadButton::DPadDown) {
        cursor.linha = (cursor.linha + 1) % total;
    }
    if apertou(&[KeyCode::ArrowUp, KeyCode::KeyW], GamepadButton::DPadUp) {
        cursor.linha = (cursor.linha + total - 1) % total;
    }
    let lado = f32::from(apertou(&[KeyCode::ArrowRight, KeyCode::KeyD], GamepadButton::DPadRight)) - f32::from(apertou(&[KeyCode::ArrowLeft, KeyCode::KeyA], GamepadButton::DPadLeft));
    if lado != 0.0 {
        let mut novas = opcoes.clone();
        (Opcoes::LINHAS[cursor.linha].mudar)(&mut novas, lado);
        let novas = novas.nos_limites();
        if *opcoes != novas {
            *opcoes = novas;
        }
    }
    // As falas rolam com as teclas de página, ou com os gatilhos do controle.
    let rolar = i32::from(apertou(&[KeyCode::PageUp, KeyCode::KeyQ], GamepadButton::LeftTrigger)) - i32::from(apertou(&[KeyCode::PageDown, KeyCode::KeyE], GamepadButton::RightTrigger));
    let teto = lidas.total().saturating_sub(A_VISTA);
    cursor.recuo = (cursor.recuo as i32 + rolar * 6).clamp(0, teto as i32) as usize;

    for (coluna, mut texto) in &mut colunas {
        let novo = match coluna {
            Coluna::Opcoes => opcoes_escritas(&opcoes, cursor.linha).0,
            Coluna::Valores => opcoes_escritas(&opcoes, cursor.linha).1,
            Coluna::Falas => {
                // O que o corpo vinha dizendo por sinais, por extenso, para quem não percebeu.
                let estado = vida.estado(true);
                let como = if estado.is_empty() { "Como ele está: de pé.".to_string() } else { format!("Como ele está: {}.", estado.join(", ")) };
                let mut linhas = vec![como, "O que foi dito".to_string(), String::new()];
                if lidas.total() == 0 {
                    linhas.push("Ainda nada.".into());
                }
                linhas.extend(lidas.pagina(cursor.recuo, A_VISTA).cloned());
                if teto > 0 {
                    linhas.push(String::new());
                    linhas.push("[Q/E] ou [PgUp/PgDn] rolar".into());
                }
                linhas.join("\n\n").replacen("\n\n\n\n", "\n\n", 2)
            }
        };
        if texto.0 != novo {
            texto.0 = novo;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_pausa_guarda_as_ultimas_trinta_falas() {
        let mut lidas = Lidas::default();
        for k in 0..45 {
            lidas.guardar(&format!("fala {k}"));
            lidas.guardar(&format!("fala {k}"));
        }
        lidas.guardar("");
        assert_eq!(lidas.total(), 30);
        let ultimas: Vec<&String> = lidas.pagina(0, 12).collect();
        assert_eq!((ultimas.len(), ultimas[11].as_str(), ultimas[0].as_str()), (12, "fala 44", "fala 33"));
        // Rolando para trás chega-se à mais antiga das guardadas, e não passa dela.
        assert_eq!(lidas.pagina(18, 12).next().unwrap(), "fala 15");
        assert_eq!(lidas.pagina(99, 12).next().unwrap(), "fala 15");
    }

    #[test]
    fn o_menu_mostra_todas_as_opcoes_e_cada_uma_muda() {
        let opcoes = Opcoes::default();
        let (nomes, valores) = opcoes_escritas(&opcoes, 3);
        assert_eq!(nomes.lines().filter(|l| l.starts_with('>')).count(), 1);
        assert!(nomes.lines().nth(5).unwrap().starts_with("> Ambiente"));
        assert_eq!(valores.lines().nth(5), Some("100%"), "o valor fica na linha do nome");
        for (k, linha) in Opcoes::LINHAS.iter().enumerate() {
            let mut mudada = opcoes.clone();
            (linha.mudar)(&mut mudada, -1.0);
            let mudada = mudada.nos_limites();
            assert!(mudada != opcoes, "a linha {k} ({}) não muda nada", linha.nome);
            assert_ne!((linha.valor)(&mudada), (linha.valor)(&opcoes), "{}", linha.nome);
        }
    }
}
