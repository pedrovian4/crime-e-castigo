//! O mapa de papel: a cidade desenhada a partir dos mesmos polígonos que viram chão e
//! prédios. Nele se escolhe o destino que o cocheiro entende.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
    interface::entrada::{Acao, Intencao, LerEntrada},
    jogo::jogador::{Jogador, MoverJogador},
    mundo::mapa::{AGUA, Mapa, PONTE, Poligono, RUA, VERDE},
    jogo::vida::Som,
};

const LADO: usize = 1024;

#[derive(Resource, Default)]
pub struct Carta {
    pub aberta: bool,
    /// Índice em `mapa.lugares` do destino marcado.
    pub destino: Option<usize>,
}

#[derive(Component)]
struct Folha;

#[derive(Component)]
enum Marca {
    Jogador,
    Destino,
    Legenda,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Carta>().add_systems(Startup, desenhar).add_systems(Update, folhear.after(LerEntrada).before(MoverJogador));
}

/// Preenche um polígono com furos por varredura (regra par-ímpar).
fn pintar(tela: &mut [[u8; 4]], forma: &Poligono, para_tela: impl Fn(Vec2) -> Vec2, cor: [u8; 4]) {
    let aneis: Vec<Vec<Vec2>> = forma.iter().map(|anel| anel.iter().map(|&p| para_tela(p)).collect()).collect();
    let (mut y0, mut y1) = (f32::MAX, f32::MIN);
    for p in aneis.iter().flatten() {
        (y0, y1) = (y0.min(p.y), y1.max(p.y));
    }
    let mut cruzamentos = Vec::new();
    for linha in y0.max(0.0) as usize..=(y1.min(LADO as f32 - 1.0).max(0.0) as usize) {
        let y = linha as f32 + 0.5;
        cruzamentos.clear();
        for anel in &aneis {
            for i in 0..anel.len() {
                let (a, b) = (anel[i], anel[(i + 1) % anel.len()]);
                if (a.y <= y) != (b.y <= y) {
                    cruzamentos.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        cruzamentos.sort_by(f32::total_cmp);
        for par in cruzamentos.chunks_exact(2) {
            let (x0, x1) = (par[0].round().max(0.0) as usize, (par[1].round().max(0.0) as usize).min(LADO));
            for x in x0..x1 {
                tela[linha * LADO + x] = cor;
            }
        }
    }
}

pub fn rasterizar(mapa: &Mapa) -> Vec<[u8; 4]> {
    let (min, tamanho) = (mapa.limites.min, mapa.limites.size().max_element());
    let para_tela = |p: Vec2| (p - min) / tamanho * LADO as f32;
    // Papel envelhecido, com a tinta mais fraca nas bordas.
    let mut tela: Vec<[u8; 4]> = (0..LADO * LADO)
        .map(|i| {
            let (x, y) = ((i % LADO) as f32 / LADO as f32 - 0.5, (i / LADO) as f32 / LADO as f32 - 0.5);
            let borda = 1.0 - 0.35 * (x * x + y * y);
            [(206.0 * borda) as u8, (190.0 * borda) as u8, (150.0 * borda) as u8, 255]
        })
        .collect();
    let camadas = [(RUA, [226, 214, 180, 255]), (PONTE, [226, 214, 180, 255]), (VERDE, [158, 168, 112, 255]), (AGUA, [112, 142, 150, 255])];
    for (classe, cor) in camadas {
        for bloco in mapa.blocos.values() {
            for forma in &bloco.superficies[classe] {
                pintar(&mut tela, forma, para_tela, cor);
            }
        }
    }
    for bloco in mapa.blocos.values() {
        for predio in &bloco.predios {
            pintar(&mut tela, &predio.forma, para_tela, [142, 112, 84, 255]);
        }
    }
    tela
}

fn desenhar(mut commands: Commands, mapa: Res<Mapa>, recursos: Res<AssetServer>, mut imagens: ResMut<Assets<Image>>) {
    let tela = rasterizar(&mapa);
    let imagem = Image::new(
        Extent3d { width: LADO as u32, height: LADO as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        tela.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let fonte: Handle<Font> = recursos.load("fontes/NotoSerif-Regular.ttf");
    let ponto = |marca: Marca, lado: f32, cor: Color| {
        (marca, Node { position_type: PositionType::Absolute, width: px(lado), height: px(lado), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(cor))
    };
    commands.spawn((
        Folha,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(8),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.04, 0.03, 0.82)),
        GlobalZIndex(5),
        children![
            (
                ImageNode::new(imagens.add(imagem)),
                Node { height: percent(86), aspect_ratio: Some(1.0), ..default() },
                children![ponto(Marca::Destino, 16.0, Color::srgb(0.95, 0.75, 0.2)), ponto(Marca::Jogador, 11.0, Color::srgb(0.75, 0.1, 0.08))],
            ),
            (
                Marca::Legenda,
                Text::default(),
                TextFont { font: fonte.into(), font_size: FontSize::Px(20.0), ..default() },
                TextColor(Color::srgb(0.98, 0.95, 0.88)),
                TextLayout::justify(Justify::Center),
            ),
        ],
    ));
}

fn folhear(
    mut intencao: ResMut<Intencao>,
    mut carta: ResMut<Carta>,
    mapa: Res<Mapa>,
    jogador: Single<&Transform, With<Jogador>>,
    mut folha: Single<&mut Node, (With<Folha>, Without<Marca>)>,
    mut marcas: Query<(&Marca, &mut Node, Option<&mut Text>), Without<Folha>>,
    mut sons: MessageWriter<Som>,
) {
    // Um toque abre o mapa grande; segurar ergue o bilhete (em `bilhete.rs`).
    if intencao.soltou(Acao::Mapa).is_some_and(|durou| durou < crate::interface::bilhete::TOQUE) {
        carta.aberta = !carta.aberta;
        folha.display = if carta.aberta { Display::Flex } else { Display::None };
        sons.write(Som::aqui("papel", 0.7));
    }
    if !carta.aberta {
        return;
    }
    // Com o mapa aberto os botões de viagem escolhem o destino, e o jogador fica parado.
    let total = mapa.lugares.len() as i32;
    if intencao.viagem != 0 {
        let atual = carta.destino.map_or(if intencao.viagem > 0 { -1 } else { 0 }, |d| d as i32);
        carta.destino = Some((atual + intencao.viagem).rem_euclid(total) as usize);
    }
    if intencao.alternativa {
        carta.destino = None;
    }
    (intencao.mover, intencao.olhar, intencao.viagem, intencao.interagir, intencao.alternativa) = (Vec2::ZERO, Vec2::ZERO, 0, false, false);

    let aqui = jogador.translation.xz();
    let (min, tamanho) = (mapa.limites.min, mapa.limites.size().max_element());
    let destino = carta.destino.map(|d| &mapa.lugares[d]);
    let troca = if intencao.usando_controle { "[direcional]".to_string() } else { format!("[{}] [{}]", intencao.rotulo(Acao::Anterior), intencao.rotulo(Acao::Proximo)) };
    let (apagar, dobrar) = (intencao.rotulo(Acao::Alternativa), intencao.rotulo(Acao::Mapa));
    for (marca, mut node, texto) in &mut marcas {
        let por = |node: &mut Node, p: Vec2, lado: f32| {
            let t = (p - min) / tamanho * 100.0;
            (node.left, node.top, node.margin) = (percent(t.x), percent(t.y), UiRect::all(px(-lado / 2.0)));
        };
        match (marca, destino) {
            (Marca::Jogador, _) => por(&mut node, aqui, 11.0),
            (Marca::Destino, Some(lugar)) => {
                node.display = Display::Flex;
                por(&mut node, lugar.vista, 16.0);
            }
            (Marca::Destino, None) => node.display = Display::None,
            (Marca::Legenda, _) => {
                let legenda = match destino {
                    Some(lugar) => format!("{}, a {:.0} m daqui\n{troca} trocar de destino · [{apagar}] apagar · [{dobrar}] dobrar o mapa", lugar.nome, lugar.vista.distance(aqui)),
                    None => format!("Você é o ponto vermelho.\n{troca} marcar um destino para o cocheiro · [{dobrar}] dobrar o mapa"),
                };
                if let Some(mut texto) = texto.filter(|t| t.0 != legenda) {
                    texto.0 = legenda;
                }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_mapa_de_papel_mostra_agua_ruas_e_predios() {
        let mapa = Mapa::carregar().unwrap();
        let tela = rasterizar(&mapa);
        let conta = |cor: [u8; 4]| tela.iter().filter(|p| **p == cor).count() as f32 / tela.len() as f32;
        assert!(conta([112, 142, 150, 255]) > 0.03, "o Nievá e os canais somem do mapa");
        assert!(conta([142, 112, 84, 255]) > 0.08, "faltam os quarteirões");
        assert!(conta([226, 214, 180, 255]) > 0.05, "faltam as ruas");
    }
}
