//! A cidade real, carregada em blocos de 128 m ao redor do jogador. Cada bloco vira
//! no máximo onze malhas, uma por material, e some quando fica para trás.

use std::{collections::HashMap, time::Instant};

use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers, VisibilityRange},
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::{
        render_resource::{AsBindGroup, Buffer, ShaderType, StorageBuffer},
        renderer::{RenderDevice, RenderQueue},
    },
    shader::ShaderRef,
};

use crate::{
    povo::corpos::CAMADA_DE_SOMBRA,
    atmosfera::fumaca::{self, Fumo},
    jogo::jogador::{MoverJogador, Passo},
    mundo::malha::{BRANCO, Construtor, Cor, LISO, Moldes, Secao, cor, secao, tom, v3},
    mundo::mapa::{AGUA, ALTO, AREIA, BLOCO, Bloco, Colisao, GUARDA, MARGEM, MEIO_FIO, Mapa, PONTE, Predio, RUA, VERDE},
    mundo::texturas,
};

/// Até onde os blocos ficam carregados. A neblina termina antes disso.
pub const RAIO_CARGA: f32 = 720.0;
/// Tempo por quadro gasto montando blocos novos enquanto o jogador anda.
const ORCAMENTO_MS: u128 = 3;

/// O que o shader precisa saber do céu e da hora. É um só para a cidade inteira e mora numa
/// área de memória da placa de vídeo que todos os materiais enxergam ([`AmbienteComum`]):
/// `luz.rs` a reescreve sem tocar em material nenhum.
#[derive(ShaderType, Debug, Clone, Default)]
pub struct Ambiente {
    /// xy: rumo do vento vezes o balanço, em metros, a dez metros do chão; z: tremor das
    /// folhas. Estes três ficam no começo: os shaders de vértice só declaram eles.
    pub vento: Vec4,
    /// O vento da pintura anterior: o shader passa de um ao outro sem degrau.
    pub vento_antes: Vec4,
    /// x: instante em que `vento` passou a valer; y: o inverso da duração da passagem.
    pub passo: Vec4,
    pub zenite: Vec4,
    pub horizonte: Vec4,
    pub clarao: Vec4,
    pub sol: Vec4,
    pub disco: Vec4,
    pub luz: Vec4,
    pub ambiente: Vec4,
    pub ricochete: Vec4,
    /// rgb: luz das janelas acesas; w: fração delas que está acesa.
    pub janela: Vec4,
    pub nuvem: Vec4,
    pub sombra_nuvem: Vec4,
    /// x: chão molhado, y: chuva, z: clarão de relâmpago, w: neblina.
    pub clima: Vec4,
    /// Caminho andado pelas nuvens com o vento: xy da camada alta, zw da baixa.
    pub deriva: Vec4,
    /// w: quanto a água dos canais encrespa.
    pub agua: Vec4,
    /// x: quanto a roupa de quem está na rua está molhada; y: quanta lama há na barra.
    pub gente: Vec4,
    /// rgb: a luz direta (sol, ou o céu claro da noite branca), na medida em que o motor a soma.
    pub direta: Vec4,
}

/// O que é de cada material e não muda depois de criado.
#[derive(ShaderType, Debug, Clone, Default)]
pub struct Proprio {
    /// x: quanto este material balança com o vento; y: quanto treme. Na gente, z: quanto o
    /// pano é solto (saia 1, calça um terço); w: a altura do corpo, em metros.
    pub balanco: Vec4,
    /// x: tipo de superfície, y: metros por repetição da textura, z: força do relevo. Na
    /// gente, w: de que é a peça (`pele::Parte`).
    pub ajuste: Vec4,
}

/// O [`Ambiente`] na placa de vídeo. Mudar um material obriga o motor a refazer as
/// ligações dele; com centenas de tecidos e peles, repintar todos dava um tranco de 16 ms
/// quatro vezes por segundo. Aqui se escreve uma vez e todos leem.
#[derive(Resource)]
pub struct AmbienteComum(StorageBuffer<Ambiente>);

impl AmbienteComum {
    fn novo(aparelho: &RenderDevice, fila: &RenderQueue) -> (Self, Buffer) {
        let mut area = StorageBuffer::from(Ambiente::default());
        area.set_label(Some("ambiente"));
        area.write_buffer(aparelho, fila);
        let na_placa = area.buffer().expect("a área do ambiente acabou de ser criada").clone();
        (Self(area), na_placa)
    }

    /// Reescreve o ambiente. A área na placa é sempre a mesma, só o conteúdo muda.
    pub fn pintar(&mut self, aparelho: &RenderDevice, fila: &RenderQueue, pintar: impl FnOnce(&mut Ambiente)) {
        pintar(self.0.get_mut());
        self.0.write_buffer(aparelho, fila);
    }
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct CenaExt {
    #[uniform(100)]
    pub proprio: Proprio,
    #[texture(101)]
    #[sampler(102)]
    pub cor: Option<Handle<Image>>,
    #[texture(103)]
    pub normal: Option<Handle<Image>>,
    #[texture(104)]
    pub orm: Option<Handle<Image>>,
    #[texture(105)]
    pub ruido: Option<Handle<Image>>,
    #[storage(106, read_only, buffer)]
    pub ambiente: Buffer,
}

impl MaterialExtension for CenaExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/cena.wesl".into()
    }

    fn vertex_shader() -> ShaderRef {
        "shaders/vento.wesl".into()
    }

    // As sombras usam este: sem ele a sombra da copa ficaria parada no vento.
    fn prepass_vertex_shader() -> ShaderRef {
        "shaders/vento_prepass.wesl".into()
    }
}

pub type Cena = ExtendedMaterial<StandardMaterial, CenaExt>;

/// Tipos de superfície que o shader distingue.
const LISA: f32 = 0.0;
const TEXTURA: f32 = 1.0;
const REBOCO: f32 = 2.0;
const MADEIRA: f32 = 3.0;
const FOLHAGEM: f32 = 4.0;
const AGUA_VIVA: f32 = 5.0;
const CEU: f32 = 6.0;

#[derive(Resource)]
pub struct Materiais {
    /// Paralelepípedo das ruas e praças.
    pub chao: Handle<Cena>,
    pub calcada: Handle<Cena>,
    /// Terra batida, tingida de verde nos gramados e de ocre na areia.
    pub terra: Handle<Cena>,
    /// Granito do cais, das muretas e dos meios-fios.
    pub pedra: Handle<Cena>,
    pub telhado: Handle<Cena>,
    /// Copas das árvores: cor dos vértices com o granulado das folhas por cima.
    pub folhagem: Handle<Cena>,
    /// Sem textura: a cor vem dos vértices. Gente, bichos, árvores, monumentos.
    pub liso: Handle<Cena>,
    pub reboco: Handle<Cena>,
    pub madeira: Handle<Cena>,
    pub agua: Handle<Cena>,
    pub ceu: Handle<Cena>,
    pub ouro: Handle<StandardMaterial>,
    /// Vidro de lampião e de vitrine, que acende à noite.
    pub vidro: Handle<StandardMaterial>,
    /// Tabuletas pintadas: 32 faixas num atlas (`ferramentas/texturas/tabuletas.py`).
    pub tabuleta: Handle<Cena>,
    /// Casca dos troncos e galhos, com UV própria (enrolada no tronco).
    pub casca: Handle<Cena>,
    /// Ramos de folhas recortados pelo alfa: a copa das árvores vistas de perto.
    pub folhas: Handle<Cena>,
    /// Vidraça de loja: deixa ver a mercadoria e espelha o céu.
    pub vitrine: Handle<StandardMaterial>,
    /// Fundo das vitrines e bandeiras de porta: escuro de dia, aceso por dentro à noite.
    pub interior: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
struct Carregados(HashMap<IVec2, Entity>);

/// Quadrantes de bloco que já têm a copa de ramos montada.
#[derive(Resource, Default)]
struct Folheados(HashMap<(IVec2, usize), Option<Entity>>);

/// Distância do jogador ao meio do quadrante até a qual as folhas fazem sombra recortada.
const SOMBRA_DE_FOLHA: f32 = 52.0;

/// Lado do quadrante de árvores dentro de um bloco.
const QUADRANTE: f32 = BLOCO * 0.5;
/// Faixa de distância em que os ramos dão lugar ao volume simples (a troca é pontilhada).
const FOLHAS_ATE: std::ops::Range<f32> = 72.0..92.0;
const CASCA_M: f32 = 1.3;

/// A placa de vídeo mede a distância da troca até a origem da entidade, por isso cada
/// copa mora no meio do seu quadrante e não na origem do bloco.
fn meio_do_quadrante((bloco, q): (IVec2, usize)) -> Vec2 {
    (bloco.as_vec2() + Vec2::new((q % 2) as f32 + 0.5, (q / 2) as f32 + 0.5) * 0.5) * BLOCO
}

fn quadrante(pos: Vec2) -> usize {
    let dentro = (pos / QUADRANTE).floor().as_ivec2().rem_euclid(IVec2::splat(2));
    (dentro.x + 2 * dentro.y) as usize
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Cena>::default())
        .init_resource::<Carregados>()
        .init_resource::<Folheados>()
        .add_systems(PreStartup, preparar)
        .add_systems(Update, (transmitir, folhear).chain().after(MoverJogador));
}

fn preparar(world: &mut World) -> Result {
    let mapa = Mapa::carregar()?;
    world.insert_resource(Colisao::nova(&mapa));
    world.insert_resource(Passo(mapa.comprimento_rota() / 730.0));
    world.insert_resource(mapa);
    world.insert_resource(Moldes::novos());
    let (comum, ambiente) = AmbienteComum::novo(world.resource::<RenderDevice>(), world.resource::<RenderQueue>());
    world.insert_resource(comum);

    let mut imagens = world.resource_mut::<Assets<Image>>();
    let ruido = imagens.add(texturas::ruido());
    let ondas = imagens.add(texturas::ondas());
    let ramos = texturas::recortada("texturas/folhas.png").map(|imagem| imagens.add(imagem));
    if ramos.is_none() {
        warn!("texturas/folhas.png ausente: as copas ficam sem folhas");
    }
    let casca = texturas::conjunto("casca").map(|imagem| imagens.add(imagem));
    let letreiros = texturas::quadrada("texturas/tabuletas.png").map(|imagem| imagens.add(imagem));
    if letreiros.is_none() {
        warn!("texturas/tabuletas.png ausente: as tabuletas ficam sem letras");
    }
    let mut conjunto = |nome: &str| texturas::conjunto(nome).map(|imagem| imagens.add(imagem));
    // (conjunto, tipo, metros por repetição, relevo, ganho de cor)
    let texturizados = [
        ("calcamento", TEXTURA, 2.5, 1.0, 1.0),
        ("calcada", TEXTURA, 3.0, 1.0, 1.0),
        ("terra", TEXTURA, 1.7, 1.0, 1.35),
        ("pedra", TEXTURA, 2.1, 1.0, 1.4),
        ("telhado", TEXTURA, 2.5, 1.0, 1.35),
        ("reboco", REBOCO, 2.4, 0.9, 1.22),
        ("madeira", MADEIRA, 2.0, 1.0, 1.35),
    ]
    .map(|(nome, tipo, metros, relevo, ganho)| (conjunto(nome), Vec4::new(tipo, metros, relevo, 0.0), ganho));

    let cena = |base: StandardMaterial, ajuste: Vec4, [cor, normal, orm]: [Option<Handle<Image>>; 3]| Cena {
        base,
        extension: CenaExt { proprio: Proprio { ajuste, ..default() }, cor, normal, orm, ruido: Some(ruido.clone()), ambiente: ambiente.clone() },
    };
    // Árvore balança inteira; só a folha treme.
    let ao_vento = |mut material: Cena, treme: f32| {
        material.extension.proprio.balanco = Vec4::new(1.0, treme, 0.0, 0.0);
        material
    };
    let fosco = |ganho: f32| StandardMaterial {
        base_color: Color::linear_rgb(ganho, ganho, ganho),
        perceptual_roughness: 0.9,
        reflectance: 0.4,
        ..default()
    };
    let mut cenas = world.resource_mut::<Assets<Cena>>();
    let [chao, calcada, terra, pedra, telhado, reboco, madeira] =
        texturizados.map(|(imagens, ajuste, ganho)| cenas.add(cena(fosco(ganho), ajuste, imagens.map(Some))));
    // O sampler vem da primeira textura: água e céu usam o ruído só para herdar a repetição.
    let liso = cenas.add(cena(fosco(1.0), Vec4::new(LISA, 1.0, 0.0, 0.0), [Some(ruido.clone()), None, None]));
    let tabuleta = cenas.add(cena(
        StandardMaterial { base_color_texture: letreiros, perceptual_roughness: 0.6, reflectance: 0.4, ..default() },
        Vec4::new(LISA, 1.0, 0.0, 0.0),
        [Some(ruido.clone()), None, None],
    ));
    // Relevo negativo: a textura segue a UV da malha, em vez de ser projetada pelo mundo.
    let casca = cenas.add(ao_vento(cena(fosco(1.3), Vec4::new(TEXTURA, CASCA_M, -1.0, 0.0), casca.map(Some)), 0.0));
    let folhas = cenas.add(ao_vento(cena(
        StandardMaterial {
            base_color_texture: ramos,
            alpha_mode: AlphaMode::Mask(0.5),
            cull_mode: None,
            perceptual_roughness: 0.8,
            // Folha quase não espelha: com mais que isto, a copa vista contra o sol estoura em branco.
            reflectance: 0.12,
            ..default()
        },
        Vec4::new(FOLHAGEM, 1.0, 0.0, 0.0),
        [Some(ruido.clone()), None, None],
    ), 1.0));
    let copa = StandardMaterial { reflectance: 0.12, ..fosco(1.0) };
    let folhagem = cenas.add(ao_vento(cena(copa, Vec4::new(FOLHAGEM, 1.0, 1.0, 0.0), [Some(ruido.clone()), None, None]), 0.3));
    let agua = cenas.add(cena(
        // A transmissão ínfima só serve para a água ser pintada depois do resto, com a cena
        // pronta à mão: é nela que o shader vai buscar o que a água espelha.
        StandardMaterial { reflectance: 0.35, specular_transmission: 0.001, ..default() },
        Vec4::new(AGUA_VIVA, 1.0, 0.30, 0.0),
        [Some(ruido.clone()), Some(ondas), None],
    ));
    let ceu = cenas.add(cena(
        StandardMaterial { unlit: true, fog_enabled: false, cull_mode: None, ..default() },
        Vec4::new(CEU, 1.0, 0.0, 0.0),
        [Some(ruido.clone()), None, None],
    ));

    let mut padroes = world.resource_mut::<Assets<StandardMaterial>>();
    // Sem neblina: cúpulas e agulhas douradas continuam visíveis no horizonte, como no livro.
    let ouro = padroes.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.76, 0.26),
        perceptual_roughness: 0.3,
        reflectance: 1.0,
        fog_enabled: false,
        ..default()
    });
    // De dia o vidro é escuro e brilha no sol; à noite a chama de dentro toma conta.
    let vidro = padroes.add(StandardMaterial {
        base_color: Color::srgb(0.30, 0.29, 0.25),
        perceptual_roughness: 0.12,
        reflectance: 0.7,
        ..default()
    });
    let vitrine = padroes.add(StandardMaterial {
        base_color: Color::srgba(0.10, 0.12, 0.12, 0.30),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.05,
        reflectance: 0.6,
        ..default()
    });
    let interior = padroes.add(StandardMaterial { base_color: Color::srgb(0.20, 0.15, 0.11), perceptual_roughness: 0.9, reflectance: 0.2, ..default() });
    world.insert_resource(Materiais { chao, calcada, terra, pedra, telhado, folhagem, liso, reboco, madeira, agua, ceu, ouro, vidro, tabuleta, vitrine, interior, casca, folhas });
    Ok(())
}

fn transmitir(
    mut commands: Commands,
    camera: Single<&Transform, With<Camera3d>>,
    mapa: Res<Mapa>,
    moldes: Res<Moldes>,
    materiais: Res<Materiais>,
    fumo: Res<Fumo>,
    mut malhas: ResMut<Assets<Mesh>>,
    mut carregados: ResMut<Carregados>,
) {
    let centro = camera.translation.xz();
    let distancia = |chave: IVec2| ((chave.as_vec2() + 0.5) * BLOCO).distance(centro);
    carregados.0.retain(|&chave, &mut entidade| {
        let fica = distancia(chave) <= RAIO_CARGA + BLOCO;
        if !fica {
            commands.entity(entidade).despawn();
        }
        fica
    });

    let aqui = Mapa::bloco_de(centro);
    let alcance = (RAIO_CARGA / BLOCO).ceil() as i32;
    let mut faltam: Vec<(f32, IVec2)> = (-alcance..=alcance)
        .flat_map(|z| (-alcance..=alcance).map(move |x| aqui + IVec2::new(x, z)))
        .filter(|chave| mapa.blocos.contains_key(chave) && !carregados.0.contains_key(chave))
        .map(|chave| (distancia(chave), chave))
        .filter(|&(d, _)| d <= RAIO_CARGA)
        .collect();
    faltam.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Depois de um teletransporte o bloco sob os pés não existe: carrega tudo de uma vez.
    let urgente = !carregados.0.contains_key(&aqui);
    let inicio = Instant::now();
    for (_, chave) in faltam {
        let pecas = construir_bloco(&mapa.blocos[&chave], &mapa.margens(chave), &moldes);
        let bloco = commands.spawn((Transform::default(), Visibility::default())).id();
        // O que é chão ou água recebe sombra mas não projeta: economiza o passe de sombras.
        let m = &materiais;
        let partes = [
            (pecas.chao, &m.chao, false),
            (pecas.calcada, &m.calcada, false),
            (pecas.terra, &m.terra, false),
            (pecas.agua, &m.agua, false),
            (pecas.pedra, &m.pedra, true),
            (pecas.telhado, &m.telhado, true),
            (pecas.liso, &m.liso, true),
            (pecas.casca, &m.casca, true),
            (pecas.reboco, &m.reboco, true),
            (pecas.madeira, &m.madeira, true),
        ];
        for (construtor, material, sombra) in partes {
            if construtor.vazio() {
                continue;
            }
            let mut filho = commands.spawn((ChildOf(bloco), Mesh3d(malhas.add(construtor.malha())), MeshMaterial3d(material.clone())));
            if !sombra {
                filho.insert(NotShadowCaster);
            }
        }
        if !pecas.vidro.vazio() {
            commands.spawn((ChildOf(bloco), Mesh3d(malhas.add(pecas.vidro.malha())), MeshMaterial3d(m.vidro.clone()), NotShadowCaster));
        }
        if !pecas.fumos.is_empty() {
            // Os bafos só ganham lugar no shader: a caixa da malha não diz até onde a pluma vai.
            commands.spawn((ChildOf(bloco), Mesh3d(malhas.add(fumaca::malha(&pecas.fumos))), MeshMaterial3d(fumo.0.clone()), NotShadowCaster, NoFrustumCulling));
        }
        // De longe a copa é um volume simples; de perto somem e entram os ramos de `folhear`.
        for (q, mut copa) in pecas.copas.into_iter().enumerate().filter(|(_, c)| !c.vazio()) {
            let faixa = VisibilityRange { start_margin: FOLHAS_ATE, end_margin: 1e6..1e6, use_aabb: false };
            let meio = v3(meio_do_quadrante((chave, q)), 0.0);
            copa.deslocar(-meio);
            commands.spawn((ChildOf(bloco), Transform::from_translation(meio), Mesh3d(malhas.add(copa.malha())), MeshMaterial3d(m.folhagem.clone()), faixa));
        }
        carregados.0.insert(chave, bloco);
        if !urgente && inicio.elapsed().as_millis() >= ORCAMENTO_MS {
            break;
        }
    }
}

#[derive(Default)]
struct Pecas {
    chao: Construtor,
    calcada: Construtor,
    terra: Construtor,
    /// Copas vistas de longe, uma malha por quadrante do bloco.
    copas: [Construtor; 4],
    casca: Construtor,
    pedra: Construtor,
    telhado: Construtor,
    liso: Construtor,
    reboco: Construtor,
    madeira: Construtor,
    agua: Construtor,
    vidro: Construtor,
    /// Bocas das chaminés que fumegam.
    fumos: Vec<Vec3>,
}

fn construir_bloco(bloco: &Bloco, margens: &[(Vec2, Vec2)], moldes: &Moldes) -> Pecas {
    let mut p = Pecas::default();
    for forma in &bloco.superficies[RUA] {
        p.chao.poligono(forma, 0.0, 1.0, BRANCO);
    }
    for forma in &bloco.superficies[PONTE] {
        p.chao.poligono(forma, 0.04, 1.0, tom(BRANCO, 0.9));
    }
    for forma in &bloco.superficies[ALTO] {
        p.calcada.poligono(forma, 0.15, 1.0, BRANCO);
    }
    for (classe, y, tinta) in [(VERDE, 0.12, cor(0.30, 0.40, 0.17)), (AREIA, 0.06, cor(0.74, 0.64, 0.45))] {
        for forma in &bloco.superficies[classe] {
            p.terra.poligono(forma, y, 1.0, tinta);
        }
    }
    for forma in &bloco.superficies[AGUA] {
        // As águas de Petersburgo correm para o golfo, a oeste.
        p.agua.agua(forma, -1.5, Vec2::new(-0.98, 0.2), margens);
    }

    let granito = cor(0.50, 0.44, 0.42);
    for linha in &bloco.linhas[MEIO_FIO] {
        p.pedra.muro(linha, 0.0, 0.15, 0.0, tom(granito, 0.8), granito);
    }
    for linha in &bloco.linhas[MARGEM] {
        // Paredão do cais, escurecendo até a água, e a mureta por cima.
        p.pedra.muro(linha, -2.6, 0.0, 0.0, tom(granito, 0.35), tom(granito, 0.85));
        p.pedra.muro(linha, 0.0, 0.9, 0.45, tom(granito, 0.8), tom(granito, 1.1));
    }
    for linha in &bloco.linhas[GUARDA] {
        p.pedra.muro(linha, 0.0, 1.05, 0.3, tom(granito, 0.7), granito);
    }

    for predio in &bloco.predios {
        let paredes = if predio.estilo == 2 { &mut p.madeira } else { &mut p.reboco };
        erguer_predio(paredes, &mut p.telhado, &mut p.fumos, moldes, predio);
    }
    for &(pos, sorte) in &bloco.arvores {
        let arvore = Arvore::nova(pos, sorte);
        arvore.tronco(&mut p.casca);
        arvore.vulto(&mut p.copas[quadrante(pos)], moldes);
    }
    let ferro = cor(0.07, 0.07, 0.08);
    for &(pos, _) in &bloco.lampioes {
        let em = |y: f32, largura: f32, altura: f32| {
            Transform::from_xyz(pos.x, y, pos.y).with_scale(Vec3::new(largura, altura, largura))
        };
        p.liso.molde(&moldes.cilindro, em(0.0, 0.13, ALTURA_LAMPIAO), |_| ferro);
        p.liso.molde(&moldes.cone, em(ALTURA_LAMPIAO + 0.42, 0.56, 0.26), |_| ferro);
        p.vidro.molde(&moldes.cubo, em(ALTURA_LAMPIAO, 0.34, 0.42), |_| BRANCO);
    }
    p
}

pub const ALTURA_LAMPIAO: f32 = 3.3;

/// (altura do andar, altura do embasamento, largura do vão de janela) por estilo.
/// Altura do andar, do soco e largura do vão de janela de cada estilo de prédio.
pub fn medidas(estilo: u8) -> (f32, f32, f32) {
    match estilo {
        1 => (3.9, 1.0, 3.1),
        2 => (2.9, 0.45, 2.6),
        3 => (6.0, 1.4, 4.2),
        4 => (4.0, 0.0, 0.0),
        _ => (3.4, 0.8, 2.9),
    }
}

fn tinta(estilo: u8, sorteio: u8) -> Cor {
    let paleta: &[(f32, f32, f32)] = match estilo {
        // A "Petersburgo amarela" do bairro da Siénnaia: ocres sujos e rosas velhos.
        0 => &[(0.80, 0.63, 0.30), (0.84, 0.71, 0.40), (0.74, 0.52, 0.40), (0.62, 0.62, 0.48), (0.70, 0.44, 0.28), (0.78, 0.68, 0.50), (0.66, 0.56, 0.36)],
        1 => &[(0.90, 0.80, 0.52), (0.88, 0.84, 0.70), (0.84, 0.66, 0.58), (0.70, 0.78, 0.66), (0.86, 0.86, 0.82), (0.80, 0.72, 0.50)],
        2 => &[(0.46, 0.33, 0.22), (0.50, 0.47, 0.42), (0.52, 0.24, 0.18), (0.62, 0.50, 0.28), (0.36, 0.40, 0.32)],
        3 => &[(0.88, 0.70, 0.34), (0.84, 0.60, 0.36), (0.90, 0.78, 0.50)],
        _ => &[(0.56, 0.40, 0.36)],
    };
    let (r, g, b) = paleta[sorteio as usize % paleta.len()];
    cor(r, g, b)
}

pub fn area_assinada(anel: &[Vec2]) -> f32 {
    (0..anel.len()).map(|i| anel[i].perp_dot(anel[(i + 1) % anel.len()])).sum::<f32>() / 2.0
}

/// Desloca o contorno para fora, emendando os cantos em meia-esquadria.
fn alargar(anel: &[Vec2], distancia: f32, sinal: f32) -> Vec<Vec2> {
    let n = anel.len();
    let fora = |a: Vec2, b: Vec2| -(b - a).normalize_or_zero().perp() * sinal;
    (0..n)
        .map(|i| {
            let (antes, aqui, depois) = (anel[(i + n - 1) % n], anel[i], anel[(i + 1) % n]);
            let (n1, n2) = (fora(antes, aqui), fora(aqui, depois));
            match (n1 + n2).try_normalize() {
                Some(m) => aqui + m * (distancia / m.dot(n1).max(0.4)),
                None => aqui + n1 * distancia,
            }
        })
        .collect()
}

fn erguer_predio(paredes: &mut Construtor, telhado: &mut Construtor, fumos: &mut Vec<Vec3>, moldes: &Moldes, predio: &Predio) {
    let (andar, base, vao) = medidas(predio.estilo);
    let topo = base + predio.andares as f32 * andar;
    let mut tinta = tinta(predio.estilo, predio.cor);
    // Nas fachadas o alfa não é transparência: é a semente com que o shader varia
    // portas, cortinas e janelas acesas de um prédio para o outro.
    let canto = predio.forma[0].first().copied().unwrap_or_default();
    tinta[3] = (canto.x * 0.37 + canto.y * 0.71 + predio.cor as f32 * 0.113).rem_euclid(1.0);
    let telhas = [cor(0.40, 0.19, 0.15), cor(0.27, 0.33, 0.27), cor(0.33, 0.30, 0.28), cor(0.36, 0.16, 0.13)][predio.cor as usize % 4];

    for (i, anel) in predio.forma.iter().enumerate() {
        // Para fora do sólido: no contorno e nos pátios o lado certo depende do sentido do anel.
        let sinal = if (area_assinada(anel) > 0.0) == (i == 0) { 1.0 } else { -1.0 };
        let n = anel.len();
        for k in 0..n {
            let (a, b) = (anel[k], anel[(k + 1) % n]);
            let largura = a.distance(b);
            if largura < 0.05 {
                continue;
            }
            let fora = v3(-(b - a).perp() * sinal, 0.0);
            let vaos = if vao == 0.0 || largura < 1.6 { 0.0 } else { (largura / vao).round().max(1.0) };
            let uv = if vaos == 0.0 {
                [LISO; 4]
            } else {
                // u conta vãos e v conta andares; abaixo de zero fica o soco. O shader deduz o
                // eixo u da normal (Y × normal), então u tem de crescer nesse sentido. Cada
                // parede começa numa coluna diferente, para as portas não se repetirem.
                let u0 = (k % 8 * 16) as f32;
                let (ua, ub) = if sinal > 0.0 { (u0 + vaos, u0) } else { (u0, u0 + vaos) };
                let (v0, v1) = (-base / andar, predio.andares as f32);
                [[ua, v0], [ub, v0], [ub, v1], [ua, v1]]
            };
            // Mais escuro junto ao chão: a sujeira da rua faz as vezes de oclusão.
            paredes.quad([v3(a, 0.0), v3(b, 0.0), v3(b, topo), v3(a, topo)], uv, tom(tinta, 0.74), tinta, fora);
        }
    }

    let contorno = &predio.forma[0];
    if predio.estilo == 4 || contorno.len() < 3 {
        telhado.poligono(&predio.forma, topo, 1.0, tom(telhas, 0.8));
        return;
    }
    let sinal = if area_assinada(contorno) > 0.0 { 1.0 } else { -1.0 };
    let madeira = predio.estilo == 2;
    let (beiral, espessura) = if madeira { (0.5, 0.2) } else { (0.4, 0.55) };
    let largo = alargar(contorno, beiral, sinal);
    let n = contorno.len();
    // O telhado sobe do beiral até um patamar recuado. Em casa estreita o recuo encolhe,
    // e com pátio interno fica curto para não invadir o vazio.
    let perimetro: f32 = (0..n).map(|k| contorno[k].distance(contorno[(k + 1) % n])).sum();
    let folga = 2.0 * area_assinada(contorno).abs() / perimetro.max(1.0);
    let recuo = (folga * 0.75).min(if madeira { 3.2 } else if predio.forma.len() > 1 { 1.3 } else { 2.6 });
    let altura = recuo * if madeira { 0.75 } else { 0.42 };
    let cume = alargar(contorno, -recuo, sinal);
    for k in 0..n {
        let j = (k + 1) % n;
        let (a, b, a2, b2) = (contorno[k], contorno[j], largo[k], largo[j]);
        let fora = v3(-(b - a).perp() * sinal, 0.0);
        let y = topo - espessura;
        // A cornija projeta uma linha de sombra na fachada e pega luz na borda.
        paredes.quad([v3(a, y), v3(b, y), v3(b2, y), v3(a2, y)], [LISO; 4], tom(tinta, 0.5), tom(tinta, 0.5), Vec3::NEG_Y);
        paredes.quad([v3(a2, y), v3(b2, y), v3(b2, topo), v3(a2, topo)], [LISO; 4], tom(tinta, 1.05), tom(tinta, 1.15), fora);
        telhado.quad(
            [v3(a2, topo), v3(b2, topo), v3(cume[j], topo + altura), v3(cume[k], topo + altura)],
            [LISO; 4],
            tom(telhas, 0.8),
            telhas,
            fora.normalize_or_zero() + Vec3::Y,
        );
    }
    let mut patamar = predio.forma.clone();
    patamar[0] = cume.clone();
    telhado.poligono(&patamar, topo + altura, 1.0, telhas);

    // Chaminés: toda casa de Petersburgo tem várias, e são elas que recortam o céu.
    let centro = contorno.iter().sum::<Vec2>() / n as f32;
    let tijolo = cor(0.40, 0.27, 0.22);
    let quantas = ((perimetro / 30.0) as usize).clamp(1, 5);
    for c in 0..quantas {
        let k = (predio.cor as usize + c * (n / quantas).max(1)) % n;
        let (a, b) = (cume[k], cume[(k + 1) % n]);
        let p = a.midpoint(b).lerp(centro, 0.18);
        let giro = Quat::from_rotation_y(-(b - a).to_angle());
        let chamine = Transform::from_xyz(p.x, topo + altura - 0.3, p.y).with_rotation(giro).with_scale(Vec3::new(0.95, 1.9, 0.7));
        paredes.molde(&moldes.cubo, chamine, |q| tom(tijolo, 0.7 + 0.4 * q.y));
        let capa = Transform::from_xyz(p.x, topo + altura + 1.6, p.y).with_rotation(giro).with_scale(Vec3::new(1.1, 0.12, 0.85));
        paredes.molde(&moldes.cubo, capa, |_| tom(tijolo, 0.55));
        // Perto de metade das casas tem o fogão aceso a qualquer hora.
        if (c == 0 && tinta[3] < 0.45) || (c == 2 && tinta[3] > 0.8) {
            fumos.push(Vec3::new(p.x, topo + altura + 1.72, p.y));
        }
    }
}

/// Monta os ramos de folhas dos quadrantes perto do jogador e desfaz os que ficaram para trás.
fn folhear(
    mut commands: Commands,
    camera: Single<&Transform, With<Camera3d>>,
    mapa: Res<Mapa>,
    materiais: Res<Materiais>,
    moldes: Res<Moldes>,
    carregados: Res<Carregados>,
    mut folheados: ResMut<Folheados>,
    mut malhas: ResMut<Assets<Mesh>>,
) {
    let centro = camera.translation.xz();
    let meio = meio_do_quadrante;
    let (monta, desfaz) = (FOLHAS_ATE.end + QUADRANTE, FOLHAS_ATE.end + QUADRANTE + 40.0);
    folheados.0.retain(|&chave, &mut entidade| {
        let fica = carregados.0.contains_key(&chave.0) && meio(chave).distance(centro) <= desfaz;
        // Se o bloco inteiro já saiu, os ramos foram junto: daí o `try`.
        if let Some(entidade) = entidade.filter(|_| !fica) {
            commands.entity(entidade).try_despawn();
        }
        fica
    });
    let aqui = Mapa::bloco_de(centro);
    let mut faltam: Vec<(f32, (IVec2, usize))> = (-2..=2)
        .flat_map(|z| (-2..=2).flat_map(move |x| (0..4).map(move |q| (aqui + IVec2::new(x, z), q))))
        .filter(|chave| carregados.0.contains_key(&chave.0) && !folheados.0.contains_key(chave))
        .map(|chave| (meio(chave).distance(centro), chave))
        .filter(|&(d, _)| d <= monta)
        .collect();
    faltam.sort_by(|a, b| a.0.total_cmp(&b.0));
    // O quadrante sob os pés sai na hora; os outros, dois por quadro.
    let urgentes = faltam.iter().filter(|&&(d, _)| d < QUADRANTE).count();
    for (_, chave) in faltam.into_iter().take(urgentes.max(2)) {
        let (mut ramos, mut volume) = (Construtor::default(), Construtor::default());
        for &(pos, sorte) in mapa.blocos[&chave.0].arvores.iter().filter(|(pos, _)| quadrante(*pos) == chave.1) {
            let arvore = Arvore::nova(pos, sorte);
            arvore.folhas(&mut ramos);
            arvore.sombra(&mut volume, &moldes);
        }
        // Quadrante sem árvore também fica anotado, para não ser revisto a cada quadro.
        let entidade = (!ramos.vazio()).then(|| {
            // A margem de entrada não pode ter largura zero: o pontilhado divide por ela.
            let faixa = VisibilityRange { start_margin: -1.0..0.0, end_margin: FOLHAS_ATE, use_aabb: false };
            let meio = v3(meio(chave), 0.0);
            ramos.deslocar(-meio);
            volume.deslocar(-meio);
            let (ramos, volume) = (malhas.add(ramos.malha()), malhas.add(volume.malha()));
            let folhas = MeshMaterial3d(materiais.folhas.clone());
            let copa = commands.spawn((ChildOf(carregados.0[&chave.0]), Transform::from_translation(meio), Mesh3d(ramos.clone()), folhas.clone(), faixa, NotShadowCaster)).id();
            // A sombra recortada das folhas é cara (cada ramo entra em várias cascatas do sol): fica
            // para as árvores em volta do jogador. Mais longe, quem faz sombra é um volume liso.
            let so_sombra = RenderLayers::layer(CAMADA_DE_SOMBRA);
            commands.spawn((ChildOf(copa), Mesh3d(ramos), folhas, so_sombra.clone(), VisibilityRange::abrupt(0.0, SOMBRA_DE_FOLHA)));
            commands.spawn((ChildOf(copa), Mesh3d(volume), MeshMaterial3d(materiais.folhagem.clone()), so_sombra, VisibilityRange::abrupt(SOMBRA_DE_FOLHA, FOLHAS_ATE.end)));
            copa
        });
        folheados.0.insert(chave, entidade);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Especie {
    Tilia,
    Betula,
    Abeto,
}

/// Uma árvore decidida por inteiro a partir do lugar e do sorteio do mapa: tronco, copa de
/// longe e ramos de perto saem sempre iguais, mesmo montados em momentos diferentes.
struct Arvore {
    especie: Especie,
    pos: Vec2,
    semente: u64,
    /// Altura em que o tronco se abre em galhos, e a do topo.
    fuste: f32,
    altura: f32,
    /// Centro e meios eixos da copa.
    centro: Vec3,
    raios: Vec3,
    verde: Cor,
}

impl Arvore {
    fn nova(pos: Vec2, sorte: u8) -> Self {
        let semente = sorte as u64 * 7919 + (pos.x * 13.0 + pos.y * 7.0).abs() as u64;
        let mut acaso = crate::mundo::mapa::Sorte::nova(semente);
        let porte = acaso.entre(0.8, 1.25);
        // Dentro da cidade, tílias e algumas bétulas; nos arredores, mata de bétula e abeto.
        let mata = pos.length() > 4300.0;
        let especie = match (mata, sorte % 8) {
            (false, 0..=5) | (true, 0..=1) => Especie::Tilia,
            (false, _) | (true, 2..=4) => Especie::Betula,
            _ => Especie::Abeto,
        };
        let (fuste, altura, largura) = match especie {
            Especie::Tilia => (3.6 * porte, 10.5 * porte, 3.5 * porte),
            Especie::Betula => (3.2 * porte, 11.5 * porte, 2.3 * porte),
            Especie::Abeto => (1.6 * porte, 13.0 * porte, 2.9 * porte),
        };
        let meia = (altura - fuste) * 0.5;
        let verde = match especie {
            Especie::Tilia => [cor(0.86, 0.96, 0.78), cor(0.96, 1.0, 0.80), cor(0.80, 0.92, 0.82)][sorte as usize % 3],
            Especie::Betula => cor(1.0, 1.05, 0.80),
            Especie::Abeto => cor(0.85, 0.95, 0.90),
        };
        Self { especie, pos, semente, fuste, altura, centro: v3(pos, fuste + meia), raios: Vec3::new(largura, meia, largura), verde }
    }

    fn acaso(&self, parte: u64) -> crate::mundo::mapa::Sorte {
        crate::mundo::mapa::Sorte::nova(self.semente * 31 + parte)
    }

    /// Tronco e galhos mestres, com a casca enrolada neles.
    fn tronco(&self, casca: &mut Construtor) {
        let mut acaso = self.acaso(1);
        let porte = self.raios.x / 3.5;
        let (tinta, grosso) = match self.especie {
            Especie::Tilia => (cor(0.62, 0.56, 0.50), 0.36 * porte),
            // A casca branca da bétula, com as marcas escuras que a textura já traz.
            Especie::Betula => (cor(1.9, 1.85, 1.7), 0.30 * porte),
            Especie::Abeto => (cor(0.58, 0.46, 0.40), 0.30 * porte),
        };
        let pe = Transform::from_xyz(self.pos.x, 0.0, self.pos.y).with_rotation(Quat::from_rotation_z(acaso.entre(-0.05, 0.05)));
        let ponta = if self.especie == Especie::Abeto { self.altura } else { self.fuste + (self.altura - self.fuste) * 0.6 };
        let perfil = [
            secao(-0.2, grosso * 1.35, grosso * 1.35, 0.0),
            secao(0.45, grosso, grosso, 0.0),
            secao(self.fuste, grosso * 0.72, grosso * 0.72, 0.0),
            secao(ponta, grosso * 0.14, grosso * 0.14, 0.0),
        ];
        lenho(casca, pe, &perfil, 8, tinta);
        if self.especie == Especie::Abeto {
            return;
        }
        for galho in 0..5 {
            let de = v3(self.pos, self.fuste * acaso.entre(0.86, 1.22));
            let sobe = acaso.entre(0.45, 0.95);
            let rumo = Quat::from_rotation_y(galho as f32 * 1.257 + acaso.entre(0.0, 0.6)) * Quat::from_rotation_z(sobe);
            let comprido = self.raios.x * acaso.entre(0.75, 1.0);
            let haste = [secao(0.0, grosso * 0.36, grosso * 0.36, 0.0), secao(comprido * 0.55, grosso * 0.20, grosso * 0.20, 0.0), secao(comprido, grosso * 0.05, grosso * 0.05, 0.0)];
            lenho(casca, Transform::from_translation(de).with_rotation(rumo), &haste, 5, tom(tinta, 0.9));
        }
    }

    /// A copa de longe: poucos volumes do tamanho certo, na cor média dos ramos.
    fn vulto(&self, copa: &mut Construtor, moldes: &Moldes) {
        let mut acaso = self.acaso(2);
        let base = match self.especie {
            // Média do atlas de folhas × tinta dos ramos × o que os ramos se sombreiam.
            Especie::Tilia => cor(0.12, 0.235, 0.055),
            Especie::Betula => cor(0.24, 0.36, 0.06),
            Especie::Abeto => cor(0.06, 0.17, 0.085),
        };
        let tinta = |claro: f32| move |p: Vec3| tom(base, claro * (0.50 + 0.72 * (p.y + 0.5)));
        if self.especie == Especie::Abeto {
            let cone = Transform::from_translation(v3(self.pos, self.fuste * 0.8)).with_scale(Vec3::new(self.raios.x * 2.0, self.altura - self.fuste * 0.8, self.raios.x * 2.0));
            copa.molde(&moldes.cone, cone, |p| tom(base, 0.55 + 0.6 * p.y));
            return;
        }
        for tufo in 0..3 {
            let (fora, tamanho) = if tufo == 0 { (Vec3::ZERO, self.raios * 1.9) } else { (Vec3::new(acaso.entre(-0.5, 0.5), acaso.entre(-0.35, 0.3), acaso.entre(-0.5, 0.5)), self.raios * acaso.entre(1.1, 1.4)) };
            let centro = self.centro + fora * self.raios;
            let fase = acaso.entre(0.0, 6.28);
            let inicio = copa.vertices();
            let giro = Quat::from_rotation_y(acaso.entre(0.0, 6.28));
            copa.molde(&moldes.tufo, Transform::from_translation(centro).with_rotation(giro).with_scale(tamanho), tinta(acaso.entre(0.9, 1.1)));
            copa.amassar(inicio, centro, |p| 1.0 + 0.12 * ((p.x * 1.9 + fase).sin() * (p.z * 2.1 + fase).cos() + (p.y * 2.3 + fase).sin() * 0.6));
        }
    }

    /// Um volume menor que a copa, que só faz sombra: cabe dentro dos ramos, e assim os de
    /// fora continuam ao sol.
    fn sombra(&self, volume: &mut Construtor, moldes: &Moldes) {
        if self.especie == Especie::Abeto {
            let cone = Transform::from_translation(v3(self.pos, self.fuste)).with_scale(Vec3::new(self.raios.x * 1.4, self.altura - self.fuste - 0.6, self.raios.x * 1.4));
            volume.molde(&moldes.cone, cone, |_| BRANCO);
        } else {
            volume.molde(&moldes.copa, Transform::from_translation(self.centro).with_scale(self.raios * 1.5), |_| BRANCO);
        }
    }

    /// A copa de perto: ramos recortados, com a normal apontando para fora da copa, o que
    /// faz a luz cair nela como num volume e não em cada cartão.
    fn folhas(&self, ramos: &mut Construtor) {
        let mut acaso = self.acaso(3);
        let normal = |p: Vec3| (p - self.centro) / self.raios + Vec3::Y * 0.35;
        // Mais claro no alto e por fora; escuro no miolo e na saia da copa.
        let luz = |p: Vec3, claro: f32| {
            let alto = ((p.y - self.centro.y) / self.raios.y * 0.5 + 0.5).clamp(0.0, 1.0);
            let fora = ((p - self.centro) / self.raios).length().min(1.2);
            tom(self.verde, claro * (0.42 + 0.50 * alto) * (0.62 + 0.38 * fora))
        };
        let mut cartao = |cantos: [Vec3; 4], quadro: usize, claro: f32| {
            let (u, v) = ((quadro % 2) as f32 * 0.5, (quadro / 2) as f32 * 0.5);
            let uv = [[u, v + 0.5], [u + 0.5, v + 0.5], [u + 0.5, v], [u, v]];
            ramos.cartao(cantos, uv, cantos.map(normal), cantos.map(|p| luz(p, claro)));
        };
        if self.especie == Especie::Abeto {
            // Andares de galhos em roda do tronco, cada vez mais curtos e sempre caídos. Cada
            // galho são dois cartões em cruz, um deitado e um de pé: de lado nenhum some.
            let andares = 10;
            for andar in 0..andares {
                let t = andar as f32 / (andares - 1) as f32;
                let y = self.fuste + (self.altura - self.fuste - 0.8) * t;
                let comprido = self.raios.x * (1.0 - 0.80 * t) * acaso.entre(0.9, 1.1);
                let galhos = if andar < 6 { 6 } else { 4 };
                for k in 0..galhos {
                    let rumo = Quat::from_rotation_y(k as f32 / galhos as f32 * std::f32::consts::TAU + andar as f32 * 0.9 + acaso.entre(-0.25, 0.25));
                    let (fora, lado) = (rumo * Vec3::X, rumo * Vec3::Z);
                    let cai = comprido * acaso.entre(0.30, 0.55);
                    let (de, ate) = (v3(self.pos, y), v3(self.pos, y - cai) + fora * comprido);
                    let claro = acaso.entre(0.85, 1.15);
                    // O quadro do abeto tem o tronco à esquerda e a ponta do galho à direita.
                    let meia = lado * comprido * 0.36;
                    cartao([de + meia, ate + meia, ate - meia, de - meia], 3, claro);
                    let pende = Vec3::Y * comprido * 0.30;
                    cartao([de - pende * 1.5, ate - pende * 1.5, ate + pende * 0.5, de + pende * 0.5], 3, claro * 0.9);
                }
            }
            let ponta = v3(self.pos, self.altura);
            for giro in [0.0, 1.57] {
                let lado = Quat::from_rotation_y(giro) * Vec3::X * 0.55;
                // A ponta: o mesmo galho, de pé.
                cartao([ponta - Vec3::Y * 1.9 + lado, ponta + lado, ponta - lado, ponta - Vec3::Y * 1.9 - lado], 3, 1.0);
            }
            return;
        }
        let tufos = if self.especie == Especie::Tilia { 26 } else { 20 };
        for k in 0..tufos {
            // Espalhados pela casca da copa (espiral áurea), uns mais para dentro.
            let t = (k as f32 + 0.5) / tufos as f32;
            let (y, giro) = (1.0 - 1.75 * t, k as f32 * 2.399_963 + acaso.entre(-0.3, 0.3));
            let r = (1.0 - y * y).max(0.0).sqrt();
            let rumo = Vec3::new(r * giro.cos(), y, r * giro.sin());
            let fundo = acaso.entre(0.58, 0.98);
            let centro = self.centro + rumo * self.raios * fundo;
            let tamanho = self.raios.x * acaso.entre(0.62, 0.86);
            let claro = acaso.entre(0.85, 1.15);
            if self.especie == Especie::Betula {
                // Cortinas de ramos finos que pendem: sempre de pé, viradas para fora.
                for extra in [0.0, 1.3] {
                    let lado = Quat::from_rotation_y(giro + 1.57 + extra) * Vec3::X * tamanho * 0.55;
                    let (alto, baixo) = (centro + Vec3::Y * tamanho * 0.7, centro - Vec3::Y * tamanho * 0.9);
                    cartao([baixo - lado, baixo + lado, alto + lado, alto - lado], 2, claro);
                }
                continue;
            }
            // Dois cartões cruzados por tufo: um de frente para fora, outro atravessado.
            let fora = Vec3::new(rumo.x, rumo.y * 0.4, rumo.z).normalize_or(Vec3::Y);
            let eixo = Quat::from_rotation_arc(Vec3::Z, fora);
            for (volta, tomba) in [(0.0, acaso.entre(-0.3, 0.3)), (acaso.entre(1.1, 2.0), acaso.entre(0.5, 1.1))] {
                let q = eixo * Quat::from_rotation_y(volta) * Quat::from_rotation_x(tomba) * Quat::from_rotation_z(acaso.entre(0.0, 6.28));
                let (a, b) = (q * Vec3::X * tamanho, q * Vec3::Y * tamanho);
                cartao([centro - a - b, centro + a - b, centro + a + b, centro - a + b], k % 2, claro);
            }
        }
    }
}

/// Peça torneada com a casca enrolada: a textura vai e volta em torno do tronco, sem emenda.
fn lenho(casca: &mut Construtor, t: Transform, secoes: &[Secao], lados: usize, tinta: Cor) {
    let inicio = casca.vertices();
    casca.torno(t, secoes, lados, |i, _| tom(tinta, 0.82 + 0.08 * i as f32));
    let volta = std::f32::consts::PI * secoes[0].rx * t.scale.x / CASCA_M;
    casca.uv_desde(inicio, |k| {
        let secao = secoes[(k / lados).min(secoes.len() - 1)];
        let em_volta = (k % lados) as f32 / lados as f32;
        [(1.0 - (2.0 * em_volta - 1.0).abs()) * volta.max(0.25), secao.y * t.scale.y / CASCA_M]
    });
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn beiral_cresce_para_fora_nos_dois_sentidos() {
        let quadrado = [Vec2::ZERO, Vec2::X * 10.0, Vec2::splat(10.0), Vec2::Y * 10.0];
        let invertido: Vec<Vec2> = quadrado.iter().rev().copied().collect();
        for anel in [&quadrado[..], &invertido[..]] {
            let sinal = if area_assinada(anel) > 0.0 { 1.0 } else { -1.0 };
            let largo = alargar(anel, 0.5, sinal);
            assert!((area_assinada(&largo).abs() - 121.0).abs() < 0.01);
        }
    }

    #[test]
    fn todo_bloco_do_mapa_vira_malha() {
        let mapa = Mapa::carregar().unwrap();
        let moldes = Moldes::novos();
        let mut predios = 0;
        let mut agua = (0, 0);
        for (&chave, bloco) in &mapa.blocos {
            let pecas = construir_bloco(bloco, &mapa.margens(chave), &moldes);
            agua = (agua.0.max(pecas.agua.vertices()), agua.1 + pecas.agua.vertices());
            predios += bloco.predios.len();
            assert_eq!(bloco.predios.iter().any(|p| p.estilo != 2), !pecas.reboco.vazio());
        }
        assert!(predios > 13_000);
        // A água picada não pode pesar: nenhum bloco com malha exagerada.
        println!("água: {} vértices no bloco mais pesado, {} no mapa todo", agua.0, agua.1);
        assert!(agua.0 < 30_000, "bloco com {} vértices de água", agua.0);
    }
}
