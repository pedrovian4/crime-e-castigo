//! Achar o caminho sem coluna de luz. Segurar o botão do mapa ergue um bilhete com as próximas
//! esquinas, escritas por referência ("até a ponte, depois à esquerda"). Quem precisa de marcador
//! tem um losango pequeno, cor de papel, sobre o lugar, com a distância em passos.

use bevy::prelude::*;

use crate::{
    config::Config,
    interface::{carta::Carta, entrada::{Acao, Intencao, LerEntrada}, opcoes::Opcoes},
    jogo::{conversa::Conversa, eu::Maos, eventos::Historia, jogador::{Jogador, MoverJogador, Passo}, vida::Fim},
    mundo::mapa::Mapa,
};

/// Até quanto tempo de botão apertado ainda é um toque (abre o mapa grande).
pub const TOQUE: f32 = 0.28;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vira {
    Esquerda,
    Direita,
    Chega,
}

/// Um trecho reto do caminho: por onde passa, o que se faz no fim dele e o que há ali para ver.
#[derive(Clone, PartialEq, Debug)]
pub struct Trecho {
    pub rua: Vec<Vec2>,
    pub vira: Vira,
    pub marco: Option<String>,
}

impl Trecho {
    pub fn metros(&self) -> f32 {
        self.rua.windows(2).map(|p| p[0].distance(p[1])).sum()
    }
}

/// Parte uma linha de pontos em trechos retos: há esquina onde o rumo muda mais de 40 graus.
/// `marcos` são os lugares com nome; cada esquina leva o mais próximo, a menos de 60 m.
pub fn trechos(pontos: &[Vec2], marcos: &[(Vec2, &str)], quantos: usize) -> Vec<Trecho> {
    let perto = |p: Vec2| marcos.iter().map(|(m, nome)| (m.distance(p), *nome)).filter(|(d, _)| *d < 60.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, nome)| nome.to_string());
    let mut feitos: Vec<Trecho> = Vec::new();
    let mut rua = vec![pontos[0]];
    for k in 1..pontos.len() {
        rua.push(pontos[k]);
        let Some(&seguinte) = pontos.get(k + 1) else { break };
        // O rumo do trecho é o do começo dele até aqui: uma rua que faz curva devagar não é esquina.
        let (rumo, sai) = ((pontos[k] - rua[0]).normalize_or_zero(), (seguinte - pontos[k]).normalize_or_zero());
        if rumo.dot(sai) < 0.766 && rua[0].distance(pontos[k]) > 6.0 {
            let vira = if rumo.perp_dot(sai) < 0.0 { Vira::Esquerda } else { Vira::Direita };
            feitos.push(Trecho { rua: std::mem::replace(&mut rua, vec![pontos[k]]), vira, marco: perto(pontos[k]) });
            if feitos.len() == quantos {
                return feitos;
            }
        }
    }
    feitos.push(Trecho { marco: perto(rua[rua.len() - 1]), rua, vira: Vira::Chega });
    feitos
}

/// As próximas esquinas a partir de onde se está, pelas ruas.
pub fn proximos(mapa: &Mapa, aqui: Vec2, destino: Vec2, quantos: usize) -> Vec<Trecho> {
    let nos = mapa.no_junto(aqui).zip(mapa.no_junto(destino)).and_then(|(de, ate)| mapa.caminho(de, ate)).unwrap_or_default();
    let mut pontos = vec![aqui];
    // O primeiro nó costuma ficar para trás de quem já está na rua: entra só se adianta.
    pontos.extend(nos.iter().map(|&n| mapa.nos[n as usize]).skip_while(|n| n.distance(destino) > aqui.distance(destino)));
    pontos.push(destino);
    pontos.dedup_by(|a, b| a.distance(*b) < 0.5);
    if pontos.len() < 2 {
        return Vec::new();
    }
    // Onde se está e aonde se vai não servem de referência: só o que há pelo caminho.
    let marcos: Vec<(Vec2, &str)> = mapa.lugares.iter().filter(|l| l.vista.distance(destino) > 30.0 && l.vista.distance(aqui) > 45.0).map(|l| (l.vista, l.nome.as_str())).collect();
    trechos(&pontos, &marcos, quantos)
}

/// O bilhete como ele o escreveria: curto, por referência, sem metro nem rumo de bússola.
pub fn escrito(para: &str, caminho: &[Trecho], passo: f32) -> String {
    let mut linhas = vec![para.to_string()];
    for (k, trecho) in caminho.iter().enumerate() {
        let passos = ((trecho.metros() / passo / 10.0).round() * 10.0).max(10.0) as u32;
        let ate = trecho.marco.as_ref().map(|m| format!(", até {m}")).unwrap_or_default();
        let comeco = if k == 0 { "Em frente" } else { "Depois" };
        linhas.push(match trecho.vira {
            Vira::Esquerda => format!("{comeco} uns {passos} passos{ate}. À esquerda."),
            Vira::Direita => format!("{comeco} uns {passos} passos{ate}. À direita."),
            Vira::Chega => format!("{comeco} uns {passos} passos. É ali."),
        });
    }
    linhas.join("\n")
}

/// Onde o marcador fica na tela: sobre o lugar quando ele está no quadro, na borda quando não.
/// `no_olho` é o ponto no referencial da câmera (x à direita, y acima, -z à frente); devolve a
/// posição de -1 a 1 em cada eixo e se o lugar está à vista.
pub fn na_tela(no_olho: Vec3, tangente: Vec2) -> (Vec2, bool) {
    let frente = -no_olho.z;
    let plano = Vec2::new(no_olho.x, no_olho.y);
    if frente > 0.05 {
        let p = plano / (frente * tangente);
        if p.abs().max_element() <= 0.92 {
            return (p, true);
        }
        return (p / p.abs().max_element() * 0.92, false);
    }
    // Atrás de quem olha: vale o lado, colado à borda.
    let lado = if plano.length_squared() < 1e-6 { Vec2::NEG_Y } else { plano.normalize() };
    (lado / lado.abs().max_element() * 0.92, false)
}

#[derive(Component)]
struct Marcador;

#[derive(Component)]
struct Papel;

/// O texto do bilhete e de onde ele foi escrito: refaz só quando se anda ou o destino muda.
#[derive(Resource, Default)]
struct Bilhete {
    texto: String,
    de: Vec2,
    para: Option<Vec2>,
    /// De 0 a 1, o quanto o papel está erguido.
    erguido: f32,
}

pub fn plugin(app: &mut App) {
    if app.world().resource::<Config>().automatico() {
        return;
    }
    app.init_resource::<Bilhete>()
        .add_systems(Startup, montar)
        .add_systems(Update, erguer.after(LerEntrada).before(MoverJogador))
        .add_systems(Update, marcar.after(MoverJogador));
}

fn montar(mut commands: Commands, recursos: Res<AssetServer>) {
    let fonte: Handle<Font> = recursos.load("fontes/NotoSerif-Regular.ttf");
    let papel = Color::srgb(0.87, 0.82, 0.69);
    commands.spawn((
        Marcador,
        Node { position_type: PositionType::Absolute, display: Display::None, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5), ..default() },
        children![
            (Node { width: px(9), height: px(9), ..default() }, BackgroundColor(papel), UiTransform::from_rotation(Rot2::degrees(45.0))),
            (Text::default(), TextFont { font: fonte.clone().into(), font_size: FontSize::Px(13.0), ..default() }, TextColor(papel), TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.8) }),
        ],
    ));
    commands.spawn((
        Papel,
        Node { position_type: PositionType::Absolute, display: Display::None, left: percent(5), bottom: percent(9), max_width: percent(30), padding: UiRect::axes(px(20), px(16)), ..default() },
        BackgroundColor(papel),
        UiTransform::from_rotation(Rot2::degrees(-3.0)),
        children![(Text::default(), TextFont { font: fonte.into(), font_size: FontSize::Px(18.0), ..default() }, TextColor(Color::srgb(0.10, 0.08, 0.12)))],
    ));
}

/// Segurar o botão do mapa ergue o bilhete. Anda-se com ele erguido, mais devagar, e nada pausa.
fn erguer(
    tempo: Res<Time>,
    (mapa, passo, historia, carta, conversa, fim): (Res<Mapa>, Res<Passo>, Res<Historia>, Res<Carta>, Res<Conversa>, Res<Fim>),
    mut intencao: ResMut<Intencao>,
    mut bilhete: ResMut<Bilhete>,
    mut maos: ResMut<Maos>,
    jogador: Single<&Jogador>,
    papel: Single<(&mut Node, &mut BackgroundColor, &Children), With<Papel>>,
    mut textos: Query<&mut Text>,
) {
    let quer = fim.0.is_none() && !conversa.aberta() && !historia.escolhendo() && !carta.aberta && intencao.segura_ha(Acao::Mapa) >= TOQUE;
    let erguido = (bilhete.erguido + if quer { 1.0 } else { -1.0 } * tempo.delta_secs() / 0.3).clamp(0.0, 1.0);
    let (mut no, mut fundo, filhos) = papel.into_inner();
    if erguido != bilhete.erguido {
        bilhete.erguido = erguido;
        maos.bilhete = erguido;
        no.display = if erguido > 0.0 { Display::Flex } else { Display::None };
        fundo.0.set_alpha(erguido);
    }
    if erguido == 0.0 {
        return;
    }
    intencao.devagar = true;
    let destino = historia.destino.or(carta.destino.map(|d| mapa.lugares[d].vista));
    // A rota pelas ruas custa: só se refaz a cada dez metros andados ou quando o destino muda.
    if bilhete.para != destino || bilhete.de.distance(jogador.em) > 10.0 || bilhete.texto.is_empty() {
        (bilhete.para, bilhete.de) = (destino, jogador.em);
        bilhete.texto = match destino {
            None => "Nenhum lugar para ir. O papel está em branco.".into(),
            Some(destino) => {
                let nome = mapa.lugares.iter().min_by(|a, b| a.vista.distance(destino).total_cmp(&b.vista.distance(destino))).filter(|l| l.vista.distance(destino) < 30.0).map_or("Para lá", |l| l.nome.as_str());
                escrito(nome, &proximos(&mapa, jogador.em, destino, 3), passo.0)
            }
        };
        if let Some(mut texto) = filhos.first().and_then(|f| textos.get_mut(*f).ok()) {
            texto.0 = bilhete.texto.clone();
        }
    }
}

/// O losango sobre o destino: na borda quando o lugar está fora do quadro, menor ao chegar,
/// e nenhum a menos de oito metros.
fn marcar(
    (opcoes, historia, carta, mapa, passo): (Res<Opcoes>, Res<Historia>, Res<Carta>, Res<Mapa>, Res<Passo>),
    camera: Single<(&GlobalTransform, &Projection, &Jogador)>,
    janela: Single<&Window>,
    marcador: Single<(&mut Node, &Children), With<Marcador>>,
    mut textos: Query<&mut Text>,
    mut nos: Query<&mut Node, Without<Marcador>>,
) {
    let (olho, projecao, jogador) = *camera;
    let (mut no, filhos) = marcador.into_inner();
    let destino = historia.destino.or(carta.destino.map(|d| mapa.lugares[d].vista));
    let longe = destino.map(|d| d.distance(jogador.em));
    let (Some(destino), Some(longe), true, false) = (destino, longe, opcoes.marcador, carta.aberta) else {
        no.display = Display::None;
        return;
    };
    if longe < 8.0 {
        no.display = Display::None;
        return;
    }
    let Projection::Perspective(perspectiva) = projecao else { return };
    let meia = (perspectiva.fov * 0.5).tan();
    let no_olho = olho.affine().inverse().transform_point3(Vec3::new(destino.x, 2.6, destino.y));
    let (p, a_vista) = na_tela(no_olho, Vec2::new(meia * perspectiva.aspect_ratio, meia));
    let (largura, altura) = (janela.width(), janela.height());
    no.display = Display::Flex;
    (no.left, no.top) = (px((p.x * 0.5 + 0.5) * largura - 24.0), px((0.5 - p.y * 0.5) * altura - 8.0));
    no.width = px(48);
    // Encolhe ao chegar.
    let lado = if longe < 30.0 { 5.0 + 4.0 * (longe - 8.0) / 22.0 } else { 9.0 };
    if let Some(mut losango) = filhos.first().and_then(|f| nos.get_mut(*f).ok()) {
        (losango.width, losango.height) = (px(lado), px(lado));
    }
    if let Some(mut texto) = filhos.get(1).and_then(|f| textos.get_mut(*f).ok()) {
        let escrito = if a_vista || longe > 30.0 { format!("{:.0}", (longe / passo.0 / 10.0).round() * 10.0) } else { String::new() };
        if texto.0 != escrito {
            texto.0 = escrito;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_linha_vira_trechos_com_esquina_e_referencia() {
        // Norte por 100 m, com uma curva leve no meio, depois leste por 50 m, depois norte outra vez.
        let pontos = [Vec2::new(0.0, 0.0), Vec2::new(2.0, -50.0), Vec2::new(0.0, -100.0), Vec2::new(50.0, -100.0), Vec2::new(50.0, -140.0)];
        let marcos = [(Vec2::new(5.0, -110.0), "a ponte"), (Vec2::new(500.0, 0.0), "longe demais")];
        let caminho = trechos(&pontos, &marcos, 3);
        assert_eq!(caminho.iter().map(|t| t.vira).collect::<Vec<_>>(), [Vira::Direita, Vira::Esquerda, Vira::Chega]);
        assert_eq!(caminho[0].marco.as_deref(), Some("a ponte"));
        assert!((caminho[0].metros() - 100.1).abs() < 0.5 && (caminho[1].metros() - 50.0).abs() < 0.1);
        // Pedindo só a próxima esquina, vem só ela.
        assert_eq!(trechos(&pontos, &marcos, 1).len(), 1);
        let bilhete = escrito("Casa da velha", &caminho, 0.96);
        assert_eq!(bilhete.lines().count(), 4);
        assert!(bilhete.contains("Em frente uns 100 passos, até a ponte. À direita.") && bilhete.ends_with("É ali."), "{bilhete}");
    }

    #[test]
    fn o_bilhete_do_jogo_leva_de_casa_ate_a_velha() {
        let mapa = Mapa::carregar().unwrap();
        let (casa, velha) = (mapa.lugar("stoliarny").unwrap().vista, mapa.lugar("velha").unwrap().vista);
        let caminho = proximos(&mapa, casa, velha, 8);
        assert!(!caminho.is_empty() && caminho.last().unwrap().vira == Vira::Chega);
        let total: f32 = caminho.iter().map(Trecho::metros).sum();
        assert!(total >= casa.distance(velha) * 0.99 && total < casa.distance(velha) * 2.5, "{total} m para {} em linha reta", casa.distance(velha));
        // Nenhum trecho manda voltar para trás logo de saída.
        assert!(caminho[0].metros() > 5.0);
    }

    #[test]
    fn o_marcador_fica_sobre_o_lugar_ou_na_borda() {
        let tangente = Vec2::new(1.0, 0.6);
        let (centro, a_vista) = na_tela(Vec3::new(0.0, 0.0, -50.0), tangente);
        assert!(a_vista && centro.length() < 1e-4);
        let (direita, a_vista) = na_tela(Vec3::new(80.0, 0.0, -10.0), tangente);
        assert!(!a_vista && direita.x > 0.9 && direita.abs().max_element() <= 0.921);
        let (atras, a_vista) = na_tela(Vec3::new(-3.0, 0.0, 40.0), tangente);
        assert!(!a_vista && atras.x < -0.9, "atrás e à esquerda fica na borda esquerda: {atras}");
    }
}
