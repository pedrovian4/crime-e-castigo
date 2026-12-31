//! Os lugares do romance que o mapa não traz prontos: monumentos, igrejas, a feira,
//! as portas e tabuletas. Tudo montado com formas simples e cor por vértice.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, prelude::*};

use crate::{
    mundo::cidade::Materiais,
    mundo::malha::{Construtor, Cor, LISO, Molde, Moldes, Secao, cor, secao, tom},
    mundo::mapa::{Colisao, Mapa},
};

pub mod apartamento;
mod comercio;

/// Que pedaço da obra se monta. O comércio de rua separa o casco (visto de longe, uma malha
/// por bloco) do miúdo (mercadoria, almofadas, ferragens), que só existe de perto.
#[derive(Clone, Copy, PartialEq)]
enum Parte {
    Tudo,
    Casco,
    Miudo,
    /// Nenhuma peça: só as barreiras, para a colisão valer antes de a malha existir.
    Barreiras,
}

/// Como as malhas de uma obra entram no mundo.
struct Solta {
    pai: Option<Entity>,
    sombra: bool,
    /// Distância até onde a obra aparece (com a troca pontilhada no fim).
    ate: Option<f32>,
}

#[derive(Clone, Copy)]
enum Forma {
    Cubo,
    Cilindro,
    Cone,
    Esfera,
    Pedra,
}

/// Uma construção em coordenadas próprias: x ao longo da fachada, z para a frente.
struct Obra<'a> {
    liso: Construtor,
    ouro: Construtor,
    vidro: Construtor,
    /// Madeira pintada: a cor dos vértices tinge a textura das tábuas.
    madeira: Construtor,
    tabuleta: Construtor,
    vitrine: Construtor,
    interior: Construtor,
    /// Lona de toldo: cor lisa, e a única peça do comércio que faz sombra.
    lona: Construtor,
    moldes: &'a Moldes,
    base: Transform,
    /// Onde fica a entidade que leva as malhas: os vértices são medidos a partir daqui.
    origem: Vec3,
    parte: Parte,
    /// Ligado dentro de `detalhe`: as peças que entram agora são do miúdo.
    miudo: bool,
    /// Centro no mundo, meio tamanho e rumo de cada barreira.
    obstaculos: Vec<(Vec2, Vec2, Vec2, f32)>,
    /// Onde fica quem trabalha ali, e para que lado olha (coordenadas da obra).
    postos: Vec<(Vec2, Vec2)>,
}

/// Lugares de feirante no mundo: posição e frente.
#[derive(Resource, Default)]
pub struct Postos(pub Vec<(Vec2, Vec2)>);

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

impl<'a> Obra<'a> {
    /// `rumo` é para onde aponta o eixo x da obra, no plano do mapa.
    fn nova(moldes: &'a Moldes, centro: Vec2, rumo: Vec2) -> Self {
        let base = Transform::from_xyz(centro.x, 0.0, centro.y).with_rotation(Quat::from_rotation_y(-rumo.to_angle()));
        Self {
            liso: default(),
            ouro: default(),
            vidro: default(),
            madeira: default(),
            tabuleta: default(),
            vitrine: default(),
            interior: default(),
            lona: default(),
            moldes,
            base,
            origem: Vec3::ZERO,
            parte: Parte::Tudo,
            miudo: false,
            obstaculos: Vec::new(),
            postos: Vec::new(),
        }
    }

    /// Obra vazia cujas malhas ficam penduradas numa entidade em `origem`.
    fn em(moldes: &'a Moldes, origem: Vec3, parte: Parte) -> Self {
        Self { origem, parte, ..Self::nova(moldes, Vec2::ZERO, Vec2::X) }
    }

    /// Leva a obra para outro ponto do mundo sem trocar de malha: o que vier depois sai lá.
    /// `largo` e `alto` esticam a frente, para a mesma loja servir a vãos e térreos maiores.
    fn mudar(&mut self, centro: Vec2, rumo: Vec2, largo: f32, alto: f32) {
        self.base = Transform::from_translation(Vec3::new(centro.x, 0.0, centro.y) - self.origem)
            .with_rotation(Quat::from_rotation_y(-rumo.to_angle()))
            .with_scale(Vec3::new(largo, alto, 1.0));
    }

    fn aceita(&self) -> bool {
        match self.parte {
            Parte::Tudo => true,
            Parte::Casco => !self.miudo,
            Parte::Miudo => self.miudo,
            Parte::Barreiras => false,
        }
    }

    /// O que `f` montar é miúdo: some de longe.
    fn detalhe(&mut self, f: impl FnOnce(&mut Self)) {
        let antes = std::mem::replace(&mut self.miudo, true);
        f(self);
        self.miudo = antes;
    }

    fn molde(&self, forma: Forma) -> &'a Molde {
        match forma {
            Forma::Cubo => &self.moldes.cubo,
            Forma::Cilindro => &self.moldes.cilindro,
            Forma::Cone => &self.moldes.cone,
            Forma::Esfera => &self.moldes.esfera,
            Forma::Pedra => &self.moldes.copa,
        }
    }

    fn local(&self, pos: Vec3, tamanho: Vec3, giro: Quat) -> Transform {
        self.base * Transform { translation: pos, rotation: giro, scale: tamanho }
    }

    /// Peça pintada, mais escura embaixo. `pos` é o centro da base (ou o centro, nas esferas).
    fn peca(&mut self, forma: Forma, pos: Vec3, tamanho: Vec3, c: Cor) {
        self.girada(forma, pos, tamanho, Quat::IDENTITY, c);
    }

    fn girada(&mut self, forma: Forma, pos: Vec3, tamanho: Vec3, giro: Quat, c: Cor) {
        if !self.aceita() {
            return;
        }
        let centrada = matches!(forma, Forma::Esfera | Forma::Pedra);
        let t = self.local(pos, tamanho, giro);
        self.liso.molde(self.molde(forma), t, |p| tom(c, 0.7 + 0.3 * if centrada { p.y + 0.5 } else { p.y }));
    }

    fn pintada(&mut self, forma: Forma, pos: Vec3, tamanho: Vec3, c: impl Fn(Vec3) -> Cor) {
        if !self.aceita() {
            return;
        }
        let t = self.local(pos, tamanho, Quat::IDENTITY);
        self.liso.molde(self.molde(forma), t, c);
    }

    fn dourada(&mut self, forma: Forma, pos: Vec3, tamanho: Vec3) {
        if !self.aceita() {
            return;
        }
        let t = self.local(pos, tamanho, Quat::IDENTITY);
        self.ouro.molde(self.molde(forma), t, |_| [1.0; 4]);
    }

    fn acesa(&mut self, forma: Forma, pos: Vec3, tamanho: Vec3) {
        if !self.aceita() {
            return;
        }
        let t = self.local(pos, tamanho, Quat::IDENTITY);
        self.vidro.molde(self.molde(forma), t, |_| [1.0; 4]);
    }

    fn caixa(&mut self, pos: Vec3, tamanho: Vec3, c: Cor) {
        self.peca(Forma::Cubo, pos, tamanho, c);
    }

    /// Tábua pintada, dada pelo centro em x, a base em y e o intervalo que ocupa em z.
    fn tabua(&mut self, x: f32, y: f32, largura: f32, altura: f32, z: (f32, f32), c: Cor) {
        if !self.aceita() {
            return;
        }
        let t = self.local(v(x, y, (z.0 + z.1) * 0.5), v(largura, altura, z.1 - z.0), Quat::IDENTITY);
        self.madeira.molde(&self.moldes.cubo, t, |p| tom(c, 0.82 + 0.18 * p.y));
    }

    /// Fundo de vitrine ou bandeira de porta: escuro de dia, aceso à noite.
    fn fundo(&mut self, x: f32, y: f32, largura: f32, altura: f32, z: f32) {
        if !self.aceita() {
            return;
        }
        let t = self.local(v(x, y, z), v(largura, altura, 0.02), Quat::IDENTITY);
        self.interior.molde(&self.moldes.cubo, t, |_| [1.0; 4]);
    }

    /// Retângulo de pé, virado para a rua, com o canto de baixo à esquerda de quem olha em (x0, y0).
    fn painel(&self, x: (f32, f32), y: (f32, f32), z: f32) -> [Vec3; 4] {
        [v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z)].map(|p| self.base.transform_point(p))
    }

    fn vidraca(&mut self, x: (f32, f32), y: (f32, f32), z: f32) {
        if !self.aceita() {
            return;
        }
        let (cantos, fora) = (self.painel(x, y, z), self.base.rotation * Vec3::Z);
        self.vitrine.quad(cantos, [[0.0; 2]; 4], [1.0; 4], [1.0; 4], fora);
    }

    /// Tabuleta pintada: uma das 32 faixas do atlas de `ferramentas/texturas/tabuletas.py`, que as
    /// arruma em duas colunas de dezesseis.
    fn letreiro(&mut self, x: f32, y: f32, largura: f32, altura: f32, z: f32, faixa: usize) {
        if !self.aceita() {
            return;
        }
        let (coluna, linha) = ((faixa / 16) as f32, (faixa % 16) as f32);
        let (u0, u1) = (coluna * 0.5, coluna * 0.5 + 0.5);
        let (v0, v1) = (linha / 16.0, (linha + 1.0) / 16.0);
        let cantos = self.painel((x - largura * 0.5, x + largura * 0.5), (y, y + altura), z);
        let fora = self.base.rotation * Vec3::Z;
        self.tabuleta.quad(cantos, [[u0, v1], [u1, v1], [u1, v0], [u0, v0]], [1.0; 4], [1.0; 4], fora);
    }

    fn coluna(&mut self, pos: Vec3, raio: f32, altura: f32, c: Cor) {
        self.peca(Forma::Cilindro, pos, v(raio * 2.0, altura, raio * 2.0), c);
    }

    /// Peça de torno com o pé em `pos`. `tinta` recebe o número da seção.
    fn torneada(&mut self, pos: Vec3, secoes: &[Secao], lados: usize, tinta: impl Fn(usize) -> Cor) {
        if !self.aceita() {
            return;
        }
        let t = self.local(pos, Vec3::ONE, Quat::IDENTITY);
        self.liso.torno(t, secoes, lados, |i, _| tinta(i));
    }

    fn torneada_de_ouro(&mut self, pos: Vec3, secoes: &[Secao], lados: usize) {
        if !self.aceita() {
            return;
        }
        let t = self.local(pos, Vec3::ONE, Quat::IDENTITY);
        self.ouro.torno(t, secoes, lados, |_, _| [1.0; 4]);
    }

    /// Frontão: prisma de três lados deitado, com o meio da base em `pos` e a face para +z.
    fn frontao(&mut self, pos: Vec3, largura: f32, altura: f32, fundo: f32, c: Cor) {
        if !self.aceita() {
            return;
        }
        let (m, f) = (largura * 0.5, fundo * 0.5);
        let p = |x: f32, y: f32, z: f32| self.base.transform_point(pos + v(x, y, z));
        let para = |d: Vec3| self.base.rotation * d;
        let (e0, d0, t0) = (p(-m, 0.0, f), p(m, 0.0, f), p(0.0, altura, f));
        let (e1, d1, t1) = (p(-m, 0.0, -f), p(m, 0.0, -f), p(0.0, altura, -f));
        let sombra = tom(c, 0.82);
        self.liso.quad([e0, d0, t0, t0], [LISO; 4], sombra, c, para(Vec3::Z));
        self.liso.quad([e1, d1, t1, t1], [LISO; 4], sombra, c, para(Vec3::NEG_Z));
        self.liso.quad([e0, e1, t1, t0], [LISO; 4], sombra, c, para(v(-altura, m, 0.0)));
        self.liso.quad([d0, d1, t1, t0], [LISO; 4], sombra, c, para(v(altura, m, 0.0)));
    }

    /// O que `f` montar sai girado de `angulo` em torno do eixo vertical da obra.
    fn virada(&mut self, angulo: f32, f: impl FnOnce(&mut Self)) {
        let antes = self.base;
        self.base = antes * Transform::from_rotation(Quat::from_rotation_y(angulo));
        f(self);
        self.base = antes;
    }

    /// Coluna de ordem clássica: base e capitel de bronze, fuste que afina para cima.
    fn coluna_nobre(&mut self, pos: Vec3, raio: f32, altura: f32, lados: usize, fuste: Cor, bronze: Cor) {
        let r = raio;
        let secoes = [
            secao(0.0, r * 1.32, r * 1.32, 0.0),
            secao(0.028 * altura, r * 1.32, r * 1.32, 0.0),
            secao(0.03 * altura, r, r, 0.0),
            secao(0.38 * altura, r * 0.985, r * 0.985, 0.0),
            secao(0.925 * altura, r * 0.86, r * 0.86, 0.0),
            secao(0.93 * altura, r * 0.92, r * 0.92, 0.0),
            secao(0.985 * altura, r * 1.28, r * 1.28, 0.0),
        ];
        self.torneada(pos, &secoes, lados, |i| if (2..5).contains(&i) { tom(fuste, 0.78 + 0.07 * i as f32) } else { bronze });
        self.caixa(pos + Vec3::Y * 0.985 * altura, v(r * 2.75, 0.015 * altura, r * 2.75), bronze);
    }

    /// Cruz dourada com o pé em `pos`.
    fn cruz(&mut self, pos: Vec3, altura: f32) {
        self.dourada(Forma::Cubo, pos, v(altura * 0.08, altura, altura * 0.08));
        self.dourada(Forma::Cubo, pos + Vec3::Y * altura * 0.62, v(altura * 0.5, altura * 0.08, altura * 0.08));
    }

    /// Faixas alternadas, como nas guaritas e marcos de estrada do Império.
    fn listrada(&mut self, forma: Forma, pos: Vec3, tamanho: Vec3, faixas: usize) {
        let (preto, branco) = (cor(0.08, 0.08, 0.09), cor(0.90, 0.88, 0.82));
        let altura = tamanho.y / faixas as f32;
        for i in 0..faixas {
            let c = if i % 2 == 0 { preto } else { branco };
            self.peca(forma, pos + Vec3::Y * altura * i as f32, v(tamanho.x, altura, tamanho.z), c);
        }
    }

    fn barrar(&mut self, centro: Vec2, meio: Vec2) {
        self.barrar_ate(centro, meio, f32::INFINITY);
    }

    /// Uma barreira com `topo` metros de altura: quem tem pernas passa por cima.
    fn barrar_ate(&mut self, centro: Vec2, meio: Vec2, topo: f32) {
        // Barreira é coisa do casco: o miúdo não tranca ninguém.
        if self.miudo || self.parte == Parte::Miudo {
            return;
        }
        let mundo = (self.base.transform_point(v(centro.x, 0.0, centro.y)) + self.origem).xz();
        let rumo = Vec2::from_angle(-self.base.rotation.to_euler(EulerRot::YXZ).0);
        self.obstaculos.push((mundo, meio * self.base.scale.xz(), rumo, topo));
    }

    /// Entrega as barreiras à colisão. Chamar uma vez só por obra.
    fn trancar(&mut self, colisao: &mut Colisao) {
        for (mundo, meio, rumo, topo) in std::mem::take(&mut self.obstaculos) {
            colisao.retangulo_ate(mundo, meio, rumo, topo);
        }
    }

    fn fim(mut self, commands: &mut Commands, malhas: &mut Assets<Mesh>, materiais: &Materiais, colisao: &mut Colisao, postos: &mut Postos) {
        for (lugar, frente) in &self.postos {
            let mundo = self.base.transform_point(v(lugar.x, 0.0, lugar.y)).xz();
            postos.0.push((mundo, (self.base.rotation * v(frente.x, 0.0, frente.y)).xz()));
        }
        self.trancar(colisao);
        self.soltar(commands, malhas, materiais, &Solta { pai: None, sombra: true, ate: None });
    }

    fn soltar(self, commands: &mut Commands, malhas: &mut Assets<Mesh>, materiais: &Materiais, como: &Solta) {
        let lugar = Transform::from_translation(self.origem);
        let s = como.sombra;
        peca_solta(commands, malhas, self.liso, &materiais.reboco, lugar, como, s);
        peca_solta(commands, malhas, self.ouro, &materiais.ouro, lugar, como, s);
        peca_solta(commands, malhas, self.vidro, &materiais.vidro, lugar, como, false);
        peca_solta(commands, malhas, self.madeira, &materiais.madeira, lugar, como, s);
        peca_solta(commands, malhas, self.tabuleta, &materiais.tabuleta, lugar, como, false);
        peca_solta(commands, malhas, self.interior, &materiais.interior, lugar, como, false);
        peca_solta(commands, malhas, self.vitrine, &materiais.vitrine, lugar, como, false);
        peca_solta(commands, malhas, self.lona, &materiais.liso, lugar, como, true);
    }
}

fn peca_solta<M: Material>(commands: &mut Commands, malhas: &mut Assets<Mesh>, construtor: Construtor, material: &Handle<M>, lugar: Transform, como: &Solta, sombra: bool) {
    if construtor.vazio() {
        return;
    }
    let mut peca = commands.spawn((Mesh3d(malhas.add(construtor.malha())), MeshMaterial3d(material.clone()), lugar));
    if !sombra {
        peca.insert(NotShadowCaster);
    }
    if let Some(ate) = como.ate {
        peca.insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: ate * 0.85..ate, use_aabb: false });
    }
    if let Some(pai) = como.pai {
        peca.insert(ChildOf(pai));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, erguer).add_systems(Update, comercio::montar);
}

fn erguer(
    mut commands: Commands,
    mapa: Res<Mapa>,
    moldes: Res<Moldes>,
    materiais: Res<Materiais>,
    mut colisao: ResMut<Colisao>,
    mut malhas: ResMut<Assets<Mesh>>,
) {
    let mut postos = Postos::default();
    let mut pronto = |obra: Obra, colisao: &mut Colisao| obra.fim(&mut commands, &mut malhas, &materiais, colisao, &mut postos);

    let monumentos: [(&str, fn(&mut Obra)); 5] = [
        ("isaac", sao_isaac),
        ("almirantado", almirantado),
        ("coluna", coluna_de_alexandre),
        ("pedro_paulo", pedro_e_paulo),
        ("salvador", igreja_da_siennaia),
    ];
    for (id, construir) in monumentos {
        let Some(marco) = mapa.marcos.get(id) else {
            warn!("marco ausente no mapa: {id}");
            continue;
        };
        let mut obra = Obra::nova(&moldes, marco.centro, Vec2::from_angle(marco.angulo));
        construir(&mut obra);
        pronto(obra, &mut colisao);
    }

    // Cenários em terreno aberto, alinhados com a rua mais próxima.
    let cenarios: [(&str, fn(&mut Obra)); 7] = [
        ("siennaia", feira_da_siennaia),
        ("torre_bombeiros", torre_dos_bombeiros),
        ("cemiterio", cemiterio),
        ("aguas_minerais", aguas_minerais),
        ("udielnaia", manicomio),
        ("iussupov", balao_de_berg),
        ("ponte_egito", ponte_do_egito),
    ];
    for (id, construir) in cenarios {
        let Some(lugar) = mapa.lugar(id) else { continue };
        let rumo = if id == "ponte_egito" { mapa.rumo_da_rua(lugar.alvo) } else { mapa.rumo_da_rua(lugar.vista) };
        let mut obra = Obra::nova(&moldes, lugar.alvo, rumo);
        construir(&mut obra);
        pronto(obra, &mut colisao);
    }
    if let Some(lugar) = mapa.lugar("vladimirka") {
        let rumo = (lugar.alvo - lugar.vista).normalize_or(Vec2::X);
        let mut obra = Obra::nova(&moldes, lugar.vista + rumo * 30.0, rumo);
        barreira(&mut obra);
        pronto(obra, &mut colisao);
    }

    // Portas, vitrines e tabuletas: na parede de prédio que a vista do lugar encara, num
    // trecho em que a fachada caiba inteira.
    let fachadas: [(&str, f32, fn(&mut Obra)); 10] = [
        ("stoliarny", 2.4, porta_de_casa),
        ("sonia", 2.4, porta_de_casa),
        ("velha", 4.6, portao_de_patio),
        ("esconderijo", 2.4, pedra_do_patio),
        ("delegacia", 5.6, delegacia),
        ("taberna", 7.2, taberna),
        ("palais", LOJA, |o| loja(o, &Loja { tinta: cor(0.13, 0.20, 0.38), faixa: 1, toldo: None, generos: Generos::Garrafas })),
        ("knop", LOJA, |o| loja(o, &Loja { tinta: cor(0.12, 0.26, 0.18), faixa: 2, toldo: Some((cor(0.74, 0.70, 0.58), cor(0.24, 0.40, 0.30))), generos: Generos::Tecidos })),
        ("loja_inglesa", LOJA, |o| loja(o, &Loja { tinta: cor(0.36, 0.10, 0.12), faixa: 3, toldo: Some((cor(0.78, 0.74, 0.62), cor(0.50, 0.16, 0.16))), generos: Generos::Chapeus })),
        ("dussot", LOJA, |o| loja(o, &Loja { tinta: cor(0.07, 0.07, 0.08), faixa: 4, toldo: None, generos: Generos::Mesas })),
    ];
    let mut ocupados = Vec::new();
    let mut da_velha = None;
    for (id, largura, construir) in fachadas {
        let Some(lugar) = mapa.lugar(id) else { continue };
        let perto = fachada_perto(&mapa, &colisao, id).unwrap_or(lugar.alvo);
        let Some((centro, rumo)) = fachada(&mapa, &colisao, id, largura) else {
            warn!("sem parede para a fachada de {id}");
            continue;
        };
        if id == "velha" {
            da_velha = Some((centro, rumo));
        }
        debug!("fachada {id}: vista {:.0?} alvo {:.0?} parede {:.0?} centro {:.0?} (a {:.1} m da parede, {:.1} m do alvo)", lugar.vista, lugar.alvo, perto, centro, centro.distance(perto), centro.distance(lugar.alvo));
        ocupados.push((centro, largura));
        let mut obra = Obra::nova(&moldes, centro, rumo);
        construir(&mut obra);
        pronto(obra, &mut colisao);
    }
    drop(pronto);
    if let Some((centro, rumo)) = da_velha {
        apartamento::erguer(&mut commands, &mut malhas, &materiais, &mut colisao, &moldes, centro, rumo);
    }
    commands.insert_resource(postos);
    commands.insert_resource(comercio::levantar(&mapa, &mut colisao, &moldes, &ocupados));
}

/// O primeiro prédio na linha do olhar de um lugar, se fica aquém do alvo.
fn fachada_perto(mapa: &Mapa, colisao: &Colisao, id: &str) -> Option<Vec2> {
    let lugar = mapa.lugar(id)?;
    let dir = (lugar.alvo - lugar.vista).try_normalize()?;
    colisao.raio_parede(lugar.vista, dir, 80.0).filter(|p| p.distance(lugar.vista) < lugar.alvo.distance(lugar.vista) + 3.0)
}

/// Onde vai a fachada de um lugar: o meio dela na parede e o rumo da parede. Se o primeiro
/// prédio na linha do olhar fica além do alvo (um canal no meio, por exemplo), a fachada vai
/// para a parede mais próxima do próprio alvo.
fn fachada(mapa: &Mapa, colisao: &Colisao, id: &str, largura: f32) -> Option<(Vec2, Vec2)> {
    let lugar = mapa.lugar(id)?;
    match fachada_perto(mapa, colisao, id) {
        Some(perto) => colisao.parede_para(lugar.vista, perto, largura, 18.0),
        None => colisao.parede_para(lugar.vista, lugar.alvo, largura, 45.0),
    }
}

/// Meia esfera um pouco apontada, de raio `raio` na base e `altura` de flecha.
fn calota(raio: f32, altura: f32) -> [Secao; 9] {
    std::array::from_fn(|i| {
        let a = i as f32 / 8.0 * FRAC_PI_2;
        let r = raio * a.cos().powf(0.86);
        secao(altura * a.sin(), r, r, 0.0)
    })
}

/// Santo Isaac: corpo de mármore cinzento, quatro pórticos de granito vermelho com frontão,
/// o tambor com a colunata em volta, a cúpula dourada e os quatro campanários dos cantos.
fn sao_isaac(o: &mut Obra) {
    let marmore = cor(0.60, 0.60, 0.59);
    let claro = cor(0.70, 0.69, 0.67);
    let granito = cor(0.40, 0.205, 0.185);
    let soco = cor(0.38, 0.36, 0.35);
    let bronze = cor(0.20, 0.17, 0.11);
    let vao = cor(0.06, 0.07, 0.09);
    const PISO: f32 = 1.4;
    const COLUNA: f32 = 17.2;
    const VAOS: f32 = 4.8;

    o.caixa(v(0.0, 0.0, 0.0), v(86.0, PISO, 68.0), soco);
    o.caixa(v(0.0, PISO, 0.0), v(84.0, 26.0, 66.0), marmore);
    o.caixa(v(0.0, PISO + 26.0, 0.0), v(85.6, 1.8, 67.6), claro);
    o.caixa(v(0.0, PISO + 27.8, 0.0), v(84.0, 4.2, 66.0), marmore);
    o.caixa(v(0.0, PISO + 32.0, 0.0), v(84.8, 0.8, 66.8), claro);
    o.caixa(v(0.0, 34.2, 0.0), v(46.0, 5.0, 46.0), marmore);
    o.caixa(v(0.0, 39.2, 0.0), v(47.0, 0.8, 47.0), claro);
    o.barrar(Vec2::ZERO, Vec2::new(45.0, 38.0));

    // As quatro faces, cada uma com o seu pórtico: os do norte e do sul têm duas fileiras.
    for (giro, dist, meia, fileiras) in [(0.0, 33.0, 42.0, 2), (TAU * 0.5, 33.0, 42.0, 2), (FRAC_PI_2, 42.0, 33.0, 1), (-FRAC_PI_2, 42.0, 33.0, 1)] {
        o.virada(giro, |o| {
            let fundo = fileiras as f32 * 2.4 + 1.0;
            let meio = dist + fundo * 0.5;
            let largo = 7.0 * VAOS;
            o.caixa(v(0.0, 0.0, meio), v(largo + 4.4, PISO, fundo), soco);
            for i in 0..8 {
                for f in 0..fileiras {
                    o.coluna_nobre(v(-largo * 0.5 + VAOS * i as f32, PISO, dist + 1.9 + 2.4 * f as f32), 0.95, COLUNA, 14, granito, bronze);
                }
            }
            // Arquitrave, friso com a inscrição em bronze, cornija e o frontão com o relevo.
            let topo = PISO + COLUNA;
            o.caixa(v(0.0, topo, meio), v(largo + 3.4, 2.6, fundo - 0.2), marmore);
            o.caixa(v(0.0, topo + 1.1, dist + fundo - 0.08), v(largo * 0.72, 0.9, 0.12), bronze);
            o.caixa(v(0.0, topo + 2.6, meio), v(largo + 4.8, 0.8, fundo + 0.6), claro);
            o.frontao(v(0.0, topo + 3.4, meio), largo + 4.8, 6.4, fundo + 0.6, claro);
            o.frontao(v(0.0, topo + 3.95, meio + 0.1), (largo + 4.8) * 0.84, 5.1, fundo + 0.6, tom(bronze, 1.5));
            for (x, y) in [(0.0, 6.4), (-(largo + 4.8) * 0.5 + 0.7, 0.3), ((largo + 4.8) * 0.5 - 0.7, 0.3)] {
                o.caixa(v(x, topo + 3.4 + y - 0.3, dist + fundo - 0.4), v(0.9, 3.4, 0.9), bronze);
            }
            // As portas de bronze atrás das colunas.
            for (x, largura, altura) in [(0.0, 3.6, 10.5), (-2.0 * VAOS, 2.6, 7.5), (2.0 * VAOS, 2.6, 7.5)] {
                o.caixa(v(x, PISO, dist), v(largura + 1.0, altura + 0.6, 0.3), claro);
                o.caixa(v(x, PISO, dist + 0.1), v(largura, altura, 0.3), bronze);
            }
            // De cada lado do pórtico, pilastras e uma janela alta com o seu frontãozinho.
            let livre = (largo * 0.5 + 2.6, meia);
            for lado in [-1.0, 1.0] {
                for x in [livre.0 + 1.1, livre.1 - 1.1] {
                    o.caixa(v(lado * x, PISO, dist), v(2.0, 26.0, 0.7), claro);
                }
                let x = lado * (livre.0 + livre.1) * 0.5;
                o.caixa(v(x, PISO + 5.4, dist), v(6.4, 0.6, 1.0), claro);
                o.caixa(v(x, PISO + 6.0, dist), v(4.0, 10.5, 0.36), vao);
                for jamba in [-1.0, 1.0] {
                    o.coluna_nobre(v(x + jamba * 2.6, PISO + 6.0, dist + 0.35), 0.34, 10.5, 8, granito, bronze);
                }
                o.caixa(v(x, PISO + 16.5, dist), v(6.4, 0.9, 1.1), claro);
                o.frontao(v(x, PISO + 17.4, dist), 6.8, 1.6, 1.2, claro);
            }
        });
    }

    // O tambor: pedestal redondo, parede com doze janelas, vinte e quatro colunas em volta.
    o.torneada(v(0.0, 40.0, 0.0), &[secao(0.0, 17.4, 17.4, 0.0), secao(2.6, 17.4, 17.4, 0.0), secao(3.0, 16.6, 16.6, 0.0)], 32, |i| tom(marmore, 0.85 + 0.08 * i as f32));
    o.torneada(v(0.0, 43.0, 0.0), &[secao(0.0, 12.6, 12.6, 0.0), secao(13.4, 12.6, 12.6, 0.0)], 32, |i| tom(marmore, 0.72 + 0.2 * i as f32));
    for i in 0..24 {
        let a = i as f32 / 24.0 * TAU;
        let (sen, cos) = a.sin_cos();
        o.coluna_nobre(v(cos * 15.2, 43.0, sen * 15.2), 0.72, 13.0, 10, granito, bronze);
        if i % 2 == 0 {
            let b = a + TAU / 48.0;
            o.girada(Forma::Cubo, v(b.cos() * 12.5, 45.2, b.sin() * 12.5), v(0.5, 8.4, 2.2), Quat::from_rotation_y(-b), vao);
        }
    }
    // Entablamento, balaustrada com os anjos de bronze e o ático de onde nasce a cúpula.
    o.torneada(v(0.0, 56.0, 0.0), &[secao(0.0, 16.3, 16.3, 0.0), secao(1.4, 16.3, 16.3, 0.0), secao(1.4, 16.9, 16.9, 0.0), secao(2.0, 16.9, 16.9, 0.0)], 32, |i| if i < 2 { marmore } else { claro });
    o.torneada(v(0.0, 58.0, 0.0), &[secao(0.0, 15.9, 15.9, 0.0), secao(1.3, 15.9, 15.9, 0.0)], 32, |_| tom(marmore, 0.9));
    for i in 0..24 {
        let a = i as f32 / 24.0 * TAU;
        o.caixa(v(a.cos() * 15.4, 59.3, a.sin() * 15.4), v(0.7, 2.7, 0.7), bronze);
        if i % 2 == 0 {
            o.girada(Forma::Cubo, v(a.cos() * 13.0, 60.2, a.sin() * 13.0), v(0.4, 2.6, 1.8), Quat::from_rotation_y(-a), vao);
        }
    }
    o.torneada(v(0.0, 58.0, 0.0), &[secao(0.0, 13.1, 13.1, 0.0), secao(6.0, 13.1, 13.1, 0.0), secao(6.0, 13.8, 13.8, 0.0), secao(6.7, 13.8, 13.8, 0.0)], 32, |i| if i < 2 { marmore } else { claro });
    o.torneada_de_ouro(v(0.0, 64.7, 0.0), &calota(13.2, 14.6), 32);
    // Lanterna: oito colunas douradas, a cupulazinha e a cruz.
    o.torneada_de_ouro(v(0.0, 78.6, 0.0), &[secao(0.0, 4.0, 4.0, 0.0), secao(1.2, 3.6, 3.6, 0.0)], 16);
    o.torneada(v(0.0, 79.8, 0.0), &[secao(0.0, 2.3, 2.3, 0.0), secao(6.2, 2.3, 2.3, 0.0)], 16, |_| vao);
    for i in 0..8 {
        let a = (i as f32 + 0.5) / 8.0 * TAU;
        o.dourada(Forma::Cilindro, v(a.cos() * 2.9, 79.8, a.sin() * 2.9), v(0.6, 6.2, 0.6));
    }
    o.torneada_de_ouro(v(0.0, 86.0, 0.0), &[secao(0.0, 3.6, 3.6, 0.0), secao(0.7, 3.6, 3.6, 0.0)], 16);
    o.torneada_de_ouro(v(0.0, 86.7, 0.0), &calota(3.1, 3.9), 16);
    o.dourada(Forma::Esfera, v(0.0, 91.0, 0.0), v(1.3, 1.3, 1.3));
    o.cruz(v(0.0, 91.5, 0.0), 7.5);

    // Os quatro campanários dos cantos: sineira aberta entre pilares, cúpula dourada.
    for (x, z) in [(-31.0, -22.0), (31.0, -22.0), (-31.0, 22.0), (31.0, 22.0)] {
        let pe = 34.2;
        o.caixa(v(x, pe, z), v(10.6, 2.0, 10.6), marmore);
        o.caixa(v(x, pe + 2.0, z), v(11.2, 0.5, 11.2), claro);
        o.caixa(v(x, pe + 2.5, z), v(6.6, 7.6, 6.6), vao);
        for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            o.caixa(v(x + dx * 4.0, pe + 2.5, z + dz * 4.0), v(2.4, 7.6, 2.4), marmore);
            for k in [-1.3, 1.3] {
                o.coluna(v(x + dx * 4.55, pe + 2.5, z + k), 0.4, 7.6, granito);
                o.coluna(v(x + k, pe + 2.5, z + dz * 4.55), 0.4, 7.6, granito);
            }
        }
        o.caixa(v(x, pe + 10.1, z), v(10.6, 1.4, 10.6), marmore);
        o.caixa(v(x, pe + 11.5, z), v(11.3, 0.5, 11.3), claro);
        o.torneada(v(x, pe + 12.0, z), &[secao(0.0, 4.4, 4.4, 0.0), secao(1.6, 4.4, 4.4, 0.0)], 16, |_| marmore);
        o.torneada_de_ouro(v(x, pe + 13.6, z), &calota(4.5, 4.9), 16);
        o.dourada(Forma::Esfera, v(x, pe + 18.9, z), v(0.8, 0.8, 0.8));
        o.cruz(v(x, pe + 19.2, z), 3.2);
    }
}

fn almirantado(o: &mut Obra) {
    let (amarelo, branco) = (cor(0.88, 0.72, 0.34), cor(0.92, 0.90, 0.84));
    o.caixa(v(0.0, 0.0, 0.0), v(24.0, 28.0, 24.0), amarelo);
    o.caixa(v(0.0, 28.0, 0.0), v(26.0, 1.5, 26.0), branco);
    o.caixa(v(0.0, 29.5, 0.0), v(15.0, 12.0, 15.0), amarelo);
    for i in 0..16 {
        let a = Vec2::from_angle(i as f32 / 16.0 * TAU) * 10.0;
        o.coluna(v(a.x, 29.5, a.y), 0.55, 12.0, branco);
    }
    o.caixa(v(0.0, 41.5, 0.0), v(22.0, 1.2, 22.0), branco);
    o.coluna(v(0.0, 42.7, 0.0), 5.0, 5.0, amarelo);
    o.dourada(Forma::Esfera, v(0.0, 48.0, 0.0), v(11.0, 7.0, 11.0));
    o.dourada(Forma::Cilindro, v(0.0, 50.5, 0.0), v(2.8, 3.5, 2.8));
    // A agulha: 72,5 m, o ponto de fuga das três avenidas.
    o.dourada(Forma::Cone, v(0.0, 54.0, 0.0), v(2.6, 18.5, 2.6));
    o.dourada(Forma::Esfera, v(0.0, 61.0, 0.0), v(1.5, 1.5, 1.5));
}

fn coluna_de_alexandre(o: &mut Obra) {
    let (granito, bronze) = (cor(0.56, 0.30, 0.27), cor(0.24, 0.26, 0.22));
    o.caixa(v(0.0, 0.0, 0.0), v(9.0, 1.2, 9.0), cor(0.6, 0.57, 0.53));
    o.caixa(v(0.0, 1.2, 0.0), v(6.5, 6.5, 6.5), granito);
    o.coluna(v(0.0, 7.7, 0.0), 1.9, 25.6, granito);
    o.caixa(v(0.0, 33.3, 0.0), v(4.6, 1.5, 4.6), bronze);
    o.coluna(v(0.0, 34.8, 0.0), 1.2, 2.6, bronze);
    o.peca(Forma::Esfera, v(0.0, 39.4, 0.0), v(1.7, 4.2, 1.7), bronze);
    o.caixa(v(0.9, 37.4, 0.0), v(0.26, 9.6, 0.26), bronze);
    o.caixa(v(0.9, 44.2, 0.0), v(2.2, 0.26, 0.26), bronze);
    o.barrar(Vec2::ZERO, Vec2::splat(4.5));
}

fn pedro_e_paulo(o: &mut Obra) {
    let amarelo = cor(0.88, 0.76, 0.44);
    o.caixa(v(0.0, 0.0, 0.0), v(58.0, 16.0, 26.0), amarelo);
    o.caixa(v(-22.0, 0.0, 0.0), v(13.0, 34.0, 13.0), amarelo);
    o.caixa(v(-22.0, 34.0, 0.0), v(10.0, 14.0, 10.0), amarelo);
    o.caixa(v(-22.0, 48.0, 0.0), v(7.5, 10.0, 7.5), amarelo);
    o.dourada(Forma::Esfera, v(-22.0, 59.0, 0.0), v(7.5, 5.0, 7.5));
    o.dourada(Forma::Cone, v(-22.0, 60.5, 0.0), v(4.6, 57.0, 4.6));
    o.dourada(Forma::Esfera, v(-22.0, 118.0, 0.0), v(2.2, 2.2, 2.2));
    o.cruz(v(-22.0, 118.5, 0.0), 4.5);
    o.coluna(v(18.0, 16.0, 0.0), 5.0, 8.0, amarelo);
    o.dourada(Forma::Esfera, v(18.0, 25.0, 0.0), v(9.5, 8.0, 9.5));
    o.barrar(Vec2::ZERO, Vec2::new(30.0, 14.0));
}

/// A igreja do Salvador, que dominava a Siénnaia em 1865 (demolida em 1961).
fn igreja_da_siennaia(o: &mut Obra) {
    let (parede, cupula) = (cor(0.90, 0.84, 0.66), cor(0.26, 0.40, 0.42));
    o.caixa(v(4.0, 0.0, 0.0), v(34.0, 17.0, 22.0), parede);
    o.coluna(v(6.0, 17.0, 0.0), 6.0, 9.0, parede);
    o.peca(Forma::Esfera, v(6.0, 28.0, 0.0), v(15.0, 13.0, 15.0), cupula);
    o.cruz(v(6.0, 34.0, 0.0), 4.5);
    for (x, z) in [(-3.0, -7.5), (15.0, -7.5), (-3.0, 7.5), (15.0, 7.5)] {
        o.coluna(v(x, 17.0, z), 2.2, 5.0, parede);
        o.peca(Forma::Esfera, v(x, 23.5, z), v(6.0, 6.0, 6.0), cupula);
        o.cruz(v(x, 26.2, z), 2.4);
    }
    o.caixa(v(-18.0, 0.0, 0.0), v(10.0, 26.0, 10.0), parede);
    o.caixa(v(-18.0, 26.0, 0.0), v(8.0, 10.0, 8.0), parede);
    o.coluna(v(-18.0, 36.0, 0.0), 3.2, 5.0, parede);
    o.dourada(Forma::Cone, v(-18.0, 41.0, 0.0), v(6.6, 15.0, 6.6));
    o.cruz(v(-18.0, 55.5, 0.0), 3.6);
    for z in [-3.0, 3.0] {
        o.coluna(v(-24.0, 0.0, z), 0.7, 9.0, cor(0.94, 0.92, 0.86));
    }
    o.barrar(Vec2::new(-1.0, 0.0), Vec2::new(23.0, 11.5));
}

/// Uma banca de feira: mesa de cavalete, toldo de lona listrada e a mercadoria do dia.
/// `k` decide o que ela vende (pão, maçã e kvas, peixe seco) e a cor da lona.
fn banca(o: &mut Obra, x: f32, z: f32, k: usize) {
    let (madeira, escura, palha) = (cor(0.44, 0.33, 0.21), cor(0.25, 0.18, 0.11), cor(0.72, 0.62, 0.40));
    const TAMPO: f32 = 0.89;
    // Mesa: três tábuas sobre dois cavaletes de pernas abertas.
    for (i, dz) in [-0.30, 0.0, 0.30].into_iter().enumerate() {
        o.tabua(x, TAMPO - 0.05, 3.3, 0.05, (z + dz - 0.147, z + dz + 0.147), tom(madeira, 0.90 + 0.07 * i as f32));
    }
    for lado in [-1.25, 1.25] {
        for (dz, tombo) in [(0.34, -0.30), (-0.34, 0.30)] {
            o.girada(Forma::Cubo, v(x + lado, 0.0, z + dz), v(0.07, 0.90, 0.06), Quat::from_rotation_x(tombo), escura);
        }
        o.caixa(v(x + lado, 0.34, z), v(0.05, 0.05, 0.46), escura);
    }
    // Toldo: quatro esteios e a lona em faixas, mais baixa na frente.
    for (dx, dz, alto) in [(-1.8, 0.85, 2.02), (1.8, 0.85, 2.02), (-1.8, -0.80, 2.46), (1.8, -0.80, 2.46)] {
        o.coluna(v(x + dx, 0.0, z + dz), 0.04, alto, escura);
    }
    o.caixa(v(x, 2.44, z - 0.80), v(3.7, 0.05, 0.05), escura);
    o.caixa(v(x, 2.00, z + 0.85), v(3.7, 0.05, 0.05), escura);
    let lonas = [(cor(0.62, 0.20, 0.16), cor(0.84, 0.79, 0.66)), (cor(0.24, 0.34, 0.44), cor(0.82, 0.78, 0.66)), (cor(0.74, 0.56, 0.22), cor(0.50, 0.26, 0.16)), (cor(0.30, 0.42, 0.28), cor(0.84, 0.80, 0.68))];
    let (uma, outra) = lonas[(k + k / 7) % 4];
    for faixa in 0..9 {
        let fx = x - 1.76 + 0.44 * faixa as f32;
        let tinta = if faixa % 2 == 0 { uma } else { outra };
        o.girada(Forma::Cubo, v(fx, 2.245, z + 0.08), v(0.44, 0.025, 2.02), Quat::from_rotation_x(0.262), tinta);
        // A barra da lona, pendurada na frente.
        o.caixa(v(fx, 1.80, z + 1.045), v(0.44, 0.19 + 0.04 * (faixa % 2) as f32, 0.02), tom(tinta, 0.9));
    }
    // Caixote aberto: fundo e quatro tábuas.
    let caixote = |o: &mut Obra, cx: f32, cz: f32, largo: f32, fundo: f32, alto: f32| {
        let pinho = cor(0.60, 0.48, 0.32);
        o.caixa(v(cx, TAMPO, cz), v(largo, 0.015, fundo), tom(pinho, 0.8));
        for lado in [-0.5, 0.5] {
            o.caixa(v(cx + lado * largo, TAMPO, cz), v(0.018, alto, fundo), pinho);
            o.caixa(v(cx, TAMPO, cz + lado * fundo), v(largo, alto, 0.018), pinho);
        }
    };
    // O que varia de uma peça para outra, sem sorteio: sempre igual a cada partida.
    let ruido = |n: usize| ((k * 37 + n * 101) % 17) as f32 / 16.0;
    match k % 3 {
        0 => {
            // Pão: uma tábua de pães de trigo em fila e a pilha de broas de centeio.
            let (trigo, centeio) = (cor(0.66, 0.44, 0.20), cor(0.30, 0.19, 0.11));
            o.caixa(v(x - 0.55, TAMPO, z - 0.14), v(1.5, 0.02, 0.46), cor(0.52, 0.40, 0.26));
            for n in 0..10 {
                let (col, fila) = (n % 5, n / 5);
                let giro = Quat::from_rotation_y(0.5 + 0.3 * ruido(n));
                o.girada(Forma::Pedra, v(x - 1.12 + 0.285 * col as f32, TAMPO + 0.075, z - 0.25 + 0.21 * fila as f32), v(0.27, 0.12, 0.13), giro, tom(trigo, 0.85 + 0.3 * ruido(n + 3)));
            }
            for n in 0..5 {
                let (dx, dy) = [(0.0, 0.0), (0.27, 0.0), (0.135, 0.105), (0.54, 0.0), (0.40, 0.105)][n];
                o.peca(Forma::Pedra, v(x + 0.55 + dx, TAMPO + 0.06 + dy, z - 0.16), v(0.25, 0.115, 0.25), tom(centeio, 0.9 + 0.3 * ruido(n)));
            }
        }
        1 => {
            // Maçãs em dois caixotes e o barrilete de kvas com as canecas.
            let cores = [cor(0.62, 0.14, 0.10), cor(0.70, 0.24, 0.12), cor(0.52, 0.58, 0.20), cor(0.78, 0.66, 0.22)];
            for (c, cx) in [x - 1.05, x - 0.28].into_iter().enumerate() {
                caixote(o, cx, z - 0.14, 0.66, 0.44, 0.10);
                for n in 0..20 {
                    let (col, fila, camada) = (n % 5, (n / 5) % 2, n / 10);
                    let recuo = 0.035 * camada as f32;
                    let centro = v(cx - 0.25 + 0.125 * col as f32 + recuo, TAMPO + 0.055 + 0.062 * camada as f32, z - 0.24 + 0.20 * fila as f32 + recuo);
                    o.peca(Forma::Pedra, centro, Vec3::splat(0.078), tom(cores[(n + c * 2 + k) % 4], 0.85 + 0.3 * ruido(n + c)));
                }
            }
            let (lenho, arco) = (cor(0.38, 0.27, 0.16), cor(0.12, 0.12, 0.13));
            o.coluna(v(x + 0.75, TAMPO, z - 0.12), 0.15, 0.32, lenho);
            for y in [0.04, 0.26] {
                o.coluna(v(x + 0.75, TAMPO + y, z - 0.12), 0.156, 0.025, arco);
            }
            for dx in [0.42, 1.08] {
                o.coluna(v(x + dx, TAMPO, z - 0.02), 0.042, 0.10, cor(0.55, 0.50, 0.44));
            }
        }
        _ => {
            // Peixe seco em fila sobre a esteira, e os laços de crina pendurados.
            let prata = cor(0.52, 0.54, 0.52);
            o.caixa(v(x - 0.45, TAMPO, z - 0.14), v(1.7, 0.012, 0.46), palha);
            for n in 0..11 {
                let giro = Quat::from_rotation_y(0.12 * (ruido(n) - 0.5));
                o.girada(Forma::Pedra, v(x - 1.20 + 0.15 * n as f32, TAMPO + 0.035, z - 0.14), v(0.075, 0.05, 0.34), giro, tom(prata, 0.8 + 0.4 * ruido(n + 5)));
            }
            for n in 0..4 {
                let lx = x + 0.55 + 0.30 * n as f32;
                o.caixa(v(lx, 1.96, z + 0.85), v(0.012, 0.06, 0.012), escura);
                o.girada(Forma::Cilindro, v(lx, 1.80, z + 0.85), v(0.20, 0.012, 0.20), Quat::from_rotation_x(FRAC_PI_2), cor(0.16, 0.13, 0.10));
            }
            // O balde de salmoura.
            o.coluna(v(x + 0.85, TAMPO, z - 0.15), 0.14, 0.24, cor(0.30, 0.27, 0.22));
        }
    }
    if k % 2 == 0 {
        // Repolhos empilhados na ponta da mesa.
        for (n, (dx, dy, dz)) in [(0.0, 0.0, 0.0), (0.21, 0.0, 0.03), (0.10, 0.0, -0.19), (0.11, 0.15, -0.06)].into_iter().enumerate() {
            o.peca(Forma::Pedra, v(x + 1.22 + dx, TAMPO + 0.10 + dy, z - 0.08 + dz), Vec3::splat(0.205), tom(cor(0.42, 0.56, 0.30), 0.85 + 0.3 * ruido(n)));
        }
    } else {
        // A balança: haste, travessão e dois pratos.
        let ferro = cor(0.16, 0.16, 0.17);
        o.coluna(v(x + 1.35, TAMPO, z - 0.20), 0.012, 0.36, ferro);
        o.caixa(v(x + 1.35, TAMPO + 0.35, z - 0.20), v(0.40, 0.012, 0.012), ferro);
        for lado in [-0.19, 0.19] {
            o.coluna(v(x + 1.35 + lado, TAMPO + 0.14, z - 0.20), 0.075, 0.012, cor(0.56, 0.44, 0.22));
        }
    }
    // No chão: o saco de farinha ou de batata e um cesto.
    o.peca(Forma::Esfera, v(x - 1.95 + 0.2 * ruido(1), 0.29, z - 0.55), v(0.46, 0.62, 0.40), tom(cor(0.66, 0.60, 0.46), 0.9 + 0.15 * ruido(2)));
    o.peca(Forma::Esfera, v(x - 1.95 + 0.2 * ruido(1), 0.62, z - 0.55), v(0.16, 0.14, 0.14), tom(cor(0.60, 0.54, 0.40), 0.9));
    o.coluna(v(x + 1.95, 0.0, z - 0.50), 0.24, 0.30, tom(palha, 0.8));
    o.peca(Forma::Pedra, v(x + 1.95, 0.30, z - 0.50), v(0.42, 0.18, 0.42), tom(cor(0.50, 0.36, 0.18), 0.9 + 0.3 * ruido(4)));
    // O tampo barra quem anda; quem tem pressa passa por cima dele, por baixo do toldo.
    o.barrar_ate(Vec2::new(x, z), Vec2::new(1.72, 0.50), TAMPO);
    // O feirante fica atrás da mesa, de frente para o freguês.
    o.postos.push((Vec2::new(x, z - 0.95), Vec2::Y));
}

fn feira_da_siennaia(o: &mut Obra) {
    let madeira = cor(0.40, 0.29, 0.19);
    for fila in 0..3 {
        for i in 0..7 {
            banca(o, -19.5 + 6.5 * i as f32, -10.0 + 10.0 * fila as f32, fila * 7 + i);
        }
    }
    // Carroças de feno, que deram nome à praça.
    let palha = cor(0.84, 0.72, 0.36);
    for (x, z, giro) in [(-34.0, 6.0, 0.3), (33.0, -6.0, -0.5), (30.0, 22.0, 1.2), (-30.0, -24.0, 2.0)] {
        let q = Quat::from_rotation_y(giro);
        let em = |p: Vec3| v(x, 0.0, z) + q * p;
        o.girada(Forma::Cubo, em(v(0.0, 0.75, 0.0)), v(3.4, 0.45, 1.5), q, madeira);
        o.girada(Forma::Pedra, em(v(0.0, 2.0, 0.0)), v(3.6, 2.4, 2.0), q, palha);
        o.girada(Forma::Cubo, em(v(2.9, 0.8, 0.0)), v(2.6, 0.08, 0.9), q, madeira);
        for (rx, rz) in [(-1.1, -0.85), (1.1, -0.85), (-1.1, 0.85), (1.1, 0.85)] {
            o.girada(Forma::Cilindro, em(v(rx, 0.6, rz - 0.06)), v(1.2, 0.12, 1.2), q * Quat::from_rotation_x(FRAC_PI_2), cor(0.20, 0.15, 0.11));
        }
        o.barrar(Vec2::new(x, z), Vec2::splat(1.7));
    }
}

fn torre_dos_bombeiros(o: &mut Obra) {
    let (tijolo, verde, preto) = (cor(0.58, 0.30, 0.24), cor(0.20, 0.32, 0.26), cor(0.06, 0.06, 0.07));
    o.caixa(v(0.0, 0.0, 0.0), v(18.0, 9.0, 10.0), tijolo);
    for x in [-5.5, 0.0, 5.5] {
        o.caixa(v(x, 0.0, 5.05), v(3.2, 4.2, 0.1), cor(0.22, 0.14, 0.10));
    }
    o.caixa(v(0.0, 9.0, 0.0), v(6.0, 13.0, 6.0), tijolo);
    o.coluna(v(0.0, 22.0, 0.0), 2.5, 9.0, tijolo);
    o.coluna(v(0.0, 31.0, 0.0), 3.9, 0.4, preto);
    o.coluna(v(0.0, 31.4, 0.0), 1.9, 3.2, cor(0.86, 0.82, 0.72));
    o.peca(Forma::Cone, v(0.0, 34.6, 0.0), v(5.6, 2.6, 5.6), verde);
    // Mastro de sinais: as bolas pretas avisavam em que bairro era o incêndio.
    o.coluna(v(0.0, 37.0, 0.0), 0.12, 7.0, preto);
    o.caixa(v(0.0, 42.0, 0.0), v(3.4, 0.12, 0.12), preto);
    o.peca(Forma::Esfera, v(-1.4, 41.2, 0.0), v(0.8, 0.8, 0.8), preto);
    o.peca(Forma::Esfera, v(1.4, 40.6, 0.0), v(0.8, 0.8, 0.8), preto);
    o.barrar(Vec2::ZERO, Vec2::new(9.0, 5.0));
}

fn cemiterio(o: &mut Obra) {
    let (pedra, verde, lenho, terra) = (cor(0.76, 0.74, 0.68), cor(0.22, 0.44, 0.30), cor(0.22, 0.17, 0.13), cor(0.36, 0.30, 0.22));
    // Igreja de pedra com cúpula verde, como a do sonho com a égua.
    o.caixa(v(0.0, 0.0, 0.0), v(14.0, 9.0, 22.0), pedra);
    o.coluna(v(0.0, 9.0, 2.0), 4.5, 5.0, pedra);
    o.peca(Forma::Esfera, v(0.0, 15.8, 2.0), v(11.0, 9.0, 11.0), verde);
    o.cruz(v(0.0, 19.8, 2.0), 3.6);
    o.caixa(v(0.0, 0.0, -14.0), v(6.0, 16.0, 6.0), pedra);
    o.peca(Forma::Cone, v(0.0, 16.0, -14.0), v(7.6, 8.0, 7.6), verde);
    o.cruz(v(0.0, 23.6, -14.0), 2.6);
    o.barrar(Vec2::new(0.0, -3.0), Vec2::new(7.0, 14.0));
    for i in -9..=9i32 {
        for j in -9..=9i32 {
            let sorte = (i * 31 + j * 17).rem_euclid(7);
            let (x, z) = (i as f32 * 6.0 + sorte as f32 * 0.3, j as f32 * 6.0);
            let raio = Vec2::new(x, z).length();
            if sorte == 0 || !(20.0..56.0).contains(&raio) {
                continue;
            }
            let altura = 1.3 + sorte as f32 * 0.08;
            o.caixa(v(x, 0.0, z), v(0.13, altura, 0.13), lenho);
            o.caixa(v(x, altura * 0.68, z), v(0.8, 0.12, 0.12), lenho);
            o.peca(Forma::Pedra, v(x, 0.05, z + 1.0), v(0.9, 0.5, 1.9), terra);
        }
    }
}

fn aguas_minerais(o: &mut Obra) {
    let (branco, telha, lenho) = (cor(0.92, 0.90, 0.84), cor(0.68, 0.24, 0.20), cor(0.46, 0.34, 0.22));
    // Coreto da orquestra.
    o.coluna(v(0.0, 0.0, 0.0), 6.2, 0.6, lenho);
    for i in 0..8 {
        let a = Vec2::from_angle(i as f32 / 8.0 * TAU) * 5.4;
        o.coluna(v(a.x, 0.6, a.y), 0.14, 4.0, branco);
    }
    o.peca(Forma::Cone, v(0.0, 4.6, 0.0), v(13.6, 3.2, 13.6), telha);
    o.dourada(Forma::Esfera, v(0.0, 8.0, 0.0), v(0.7, 0.7, 0.7));
    // Lanternas de papel em roda.
    for i in 0..14 {
        let a = Vec2::from_angle(i as f32 / 14.0 * TAU) * 21.0;
        o.coluna(v(a.x, 0.0, a.y), 0.06, 4.2, cor(0.1, 0.1, 0.1));
        o.acesa(Forma::Esfera, v(a.x, 4.4, a.y), v(0.7, 0.8, 0.7));
    }
    for (x, toldo) in [(-15.0, cor(0.30, 0.42, 0.54)), (15.0, cor(0.80, 0.62, 0.24))] {
        o.caixa(v(x, 0.0, -30.0), v(6.0, 3.0, 4.0), branco);
        o.girada(Forma::Cubo, v(x, 2.8, -27.0), v(6.6, 0.1, 2.8), Quat::from_rotation_x(0.3), toldo);
        o.barrar(Vec2::new(x, -30.0), Vec2::new(3.0, 2.0));
    }
}

fn manicomio(o: &mut Obra) {
    let (amarelo, branco, janela, muro) = (cor(0.86, 0.74, 0.40), cor(0.92, 0.90, 0.84), cor(0.10, 0.11, 0.14), cor(0.70, 0.67, 0.60));
    o.caixa(v(0.0, 0.0, 0.0), v(72.0, 11.0, 13.0), amarelo);
    o.caixa(v(0.0, 0.0, 0.0), v(18.0, 15.0, 16.0), amarelo);
    o.caixa(v(0.0, 15.0, 0.0), v(15.0, 1.6, 16.6), branco);
    o.caixa(v(0.0, 16.6, 0.0), v(9.0, 1.4, 16.6), branco);
    for i in -10..=10i32 {
        if i.abs() < 3 {
            continue;
        }
        for y in [1.8, 6.4] {
            o.caixa(v(i as f32 * 3.3, y, 6.55), v(1.2, 2.4, 0.1), janela);
        }
    }
    o.caixa(v(0.0, 0.0, 8.05), v(2.2, 3.4, 0.1), cor(0.22, 0.15, 0.10));
    o.barrar(Vec2::ZERO, Vec2::new(36.0, 8.0));
    // Muro alto com um único portão.
    for (x, z, largura, fundo) in [(-28.0, 34.0, 44.0, 0.5), (28.0, 34.0, 44.0, 0.5), (0.0, -30.0, 100.0, 0.5), (-50.0, 2.0, 0.5, 64.5), (50.0, 2.0, 0.5, 64.5)] {
        o.caixa(v(x, 0.0, z), v(largura, 2.8, fundo), muro);
        o.barrar(Vec2::new(x, z), Vec2::new(largura, fundo) / 2.0);
    }
    for x in [-6.0, 6.0] {
        o.caixa(v(x, 0.0, 34.0), v(1.2, 3.8, 1.2), muro);
        o.acesa(Forma::Cubo, v(x, 3.8, 34.0), v(0.5, 0.6, 0.5));
    }
}

fn balao_de_berg(o: &mut Obra) {
    let (rubro, creme, vime) = (cor(0.74, 0.20, 0.16), cor(0.92, 0.84, 0.62), cor(0.50, 0.36, 0.20));
    // "Berg vai subir num imenso balão no Jardim de Iussúpov" (parte 4).
    o.pintada(Forma::Esfera, v(0.0, 34.0, 0.0), v(17.0, 20.0, 17.0), |p| {
        let gomo = (p.z.atan2(p.x) / TAU * 12.0).floor() as i32;
        tom(if gomo.rem_euclid(2) == 0 { rubro } else { creme }, 0.6 + 0.5 * (p.y + 0.5))
    });
    o.peca(Forma::Cone, v(0.0, 21.8, 0.0), v(5.0, 4.0, 5.0), creme);
    o.caixa(v(0.0, 19.0, 0.0), v(2.0, 1.3, 2.0), vime);
    for (x, z) in [(-0.9, -0.9), (0.9, -0.9), (-0.9, 0.9), (0.9, 0.9)] {
        o.caixa(v(x, 20.3, z), v(0.05, 4.2, 0.05), vime);
    }
    o.coluna(v(0.0, 0.0, 0.0), 0.05, 19.0, vime);
}

fn ponte_do_egito(o: &mut Obra) {
    let (ferro, granito) = (cor(0.14, 0.20, 0.18), cor(0.56, 0.44, 0.40));
    for lado in [-1.0, 1.0] {
        let x = lado * 24.0;
        for z in [-6.0, 6.0] {
            o.caixa(v(x, 0.0, z), v(1.8, 7.5, 1.8), ferro);
            o.barrar(Vec2::new(x, z), Vec2::splat(0.9));
            // Esfinges de ferro fundido nas cabeceiras.
            let xe = lado * 30.0;
            o.caixa(v(xe, 0.0, z * 1.5), v(3.0, 1.5, 1.3), granito);
            o.caixa(v(xe, 1.5, z * 1.5), v(2.4, 0.8, 0.8), ferro);
            o.peca(Forma::Esfera, v(xe + lado * 1.1, 2.6, z * 1.5), v(0.8, 0.95, 0.8), ferro);
            o.dourada(Forma::Cone, v(xe + lado * 1.1, 2.95, z * 1.5), v(0.7, 0.5, 0.7));
            o.barrar(Vec2::new(xe, z * 1.5), Vec2::new(1.5, 0.65));
        }
        o.caixa(v(x, 7.5, 0.0), v(2.0, 1.5, 14.0), ferro);
        o.dourada(Forma::Cubo, v(x, 9.0, 0.0), v(2.4, 0.3, 14.6));
        o.dourada(Forma::Esfera, v(x, 8.2, 0.0), v(0.4, 1.6, 2.6));
    }
}

/// Saída da cidade pela estrada dos condenados.
fn barreira(o: &mut Obra) {
    o.listrada(Forma::Cilindro, v(0.0, 0.0, -6.5), v(0.3, 3.2, 0.3), 8);
    o.caixa(v(0.0, 3.2, -6.5), v(0.9, 0.6, 0.1), cor(0.9, 0.88, 0.82));
    o.listrada(Forma::Cubo, v(2.0, 0.0, 6.5), v(1.4, 2.4, 1.4), 6);
    o.peca(Forma::Cone, v(2.0, 2.4, 6.5), v(2.2, 0.9, 2.2), cor(0.08, 0.08, 0.09));
    o.barrar(Vec2::new(2.0, 6.5), Vec2::splat(0.7));
    o.listrada(Forma::Cilindro, v(0.0, 0.0, 5.2), v(0.24, 1.3, 0.24), 4);
    for i in 0..8 {
        let c = if i % 2 == 0 { cor(0.08, 0.08, 0.09) } else { cor(0.9, 0.88, 0.82) };
        o.caixa(v(0.0, 1.15, 4.6 - 1.2 * i as f32), v(0.14, 0.14, 1.2), c);
    }
}

const PEDRA: Cor = [0.62, 0.58, 0.52, 1.0];
const FERRO: Cor = [0.07, 0.07, 0.08, 1.0];
/// Largura de uma frente de loja.
const LOJA: f32 = 7.8;
/// Quanto a frente de madeira avança sobre a calçada.
const AVANCO: f32 = 0.42;

/// Folhas de porta almofadadas, com a base em `y` e a face em `z`.
fn folhas(o: &mut Obra, x: f32, y: f32, largura: f32, altura: f32, z: f32, tinta: Cor, envidracada: bool) {
    let meia = largura * 0.5;
    for lado in [-1.0, 1.0] {
        let cx = x + lado * meia * 0.5;
        o.tabua(cx, y, meia - 0.015, altura, (z - 0.05, z), tinta);
        // Almofadas: uma baixa e uma alta em cada folha; a alta pode ser de vidro.
        let (larga, baixa, alta) = (meia - 0.20, altura * 0.30, altura * 0.42);
        if envidracada {
            o.fundo(cx, y + 0.26 + baixa, larga, alta, z + 0.004);
        }
        o.detalhe(|o| {
            o.tabua(cx, y + 0.14, larga, baixa, (z, z + 0.018), tom(tinta, 1.25));
            if envidracada {
                o.tabua(cx, y + 0.26 + baixa + alta * 0.5 - 0.012, larga, 0.024, (z, z + 0.02), tinta);
            } else {
                o.tabua(cx, y + 0.26 + baixa, larga, alta, (z, z + 0.018), tom(tinta, 1.25));
            }
            o.dourada(Forma::Esfera, v(x + lado * 0.07, y + altura * 0.46, z + 0.05), v(0.05, 0.05, 0.05));
        });
    }
}

/// Porta de casa: ombreiras e verga de pedra, folhas de madeira, bandeira envidraçada e degrau.
fn porta(o: &mut Obra, x: f32, largura: f32, altura: f32) {
    let lenho = cor(0.22, 0.13, 0.08);
    let bandeira = 0.42;
    o.caixa(v(x, 0.0, 0.42), v(largura + 0.9, 0.16, 0.84), PEDRA);
    for lado in [-1.0, 1.0] {
        o.caixa(v(x + lado * (largura * 0.5 + 0.11), 0.16, 0.09), v(0.22, altura + bandeira, 0.18), PEDRA);
    }
    o.caixa(v(x, 0.16 + altura + bandeira, 0.10), v(largura + 0.56, 0.24, 0.20), PEDRA);
    o.caixa(v(x, 0.40 + altura + bandeira, 0.14), v(largura + 0.76, 0.08, 0.28), PEDRA);
    folhas(o, x, 0.16, largura, altura, 0.10, lenho, false);
    // Bandeira da porta, acesa à noite, com as travessas em leque.
    o.tabua(x, 0.16 + altura, largura, 0.05, (0.04, 0.12), lenho);
    o.fundo(x, 0.21 + altura, largura, bandeira - 0.05, 0.06);
    o.detalhe(|o| {
        for dx in [-0.25, 0.0, 0.25] {
            o.tabua(x + dx * largura, 0.21 + altura, 0.03, bandeira - 0.05, (0.07, 0.09), lenho);
        }
    });
}

fn lanterna(o: &mut Obra, x: f32) {
    o.caixa(v(x, 3.2, 0.5), v(0.06, 0.06, 1.0), FERRO);
    o.detalhe(|o| {
        o.girada(Forma::Cubo, v(x, 2.86, 0.25), v(0.04, 0.60, 0.04), Quat::from_rotation_x(-0.9), FERRO);
        o.caixa(v(x, 2.85, 0.95), v(0.04, 0.38, 0.04), FERRO);
    });
    o.caixa(v(x, 2.86, 0.95), v(0.36, 0.03, 0.36), FERRO);
    o.acesa(Forma::Cubo, v(x, 2.45, 0.95), v(0.28, 0.4, 0.28));
    o.peca(Forma::Cone, v(x, 2.40, 0.95), v(0.2, -0.14, 0.2), FERRO);
}

fn porta_de_casa(o: &mut Obra) {
    porta(o, 0.0, 1.3, 2.4);
    lanterna(o, 1.35);
}

/// O prédio da velha: entra-se pelo portão, cruza-se o pátio e sobe-se a escada dos fundos.
fn portao_de_patio(o: &mut Obra) {
    let (escuro, lenho) = (cor(0.03, 0.03, 0.04), cor(0.20, 0.12, 0.08));
    // Arco rebaixado de pedra e, no vão escuro, um portão de tábuas com uma das folhas aberta.
    for lado in [-1.0, 1.0] {
        o.caixa(v(lado * 1.75, 0.0, 0.10), v(0.5, 3.4, 0.20), PEDRA);
        o.peca(Forma::Cone, v(lado * 1.95, 0.0, 0.5), v(0.5, 0.9, 0.5), PEDRA);
    }
    o.caixa(v(0.0, 3.4, 0.11), v(4.0, 0.5, 0.22), PEDRA);
    o.caixa(v(0.0, 3.9, 0.15), v(4.3, 0.1, 0.30), PEDRA);
    o.caixa(v(0.0, 0.0, 0.03), v(3.0, 3.4, 0.04), escuro);
    o.tabua(-0.75, 0.05, 1.46, 3.2, (0.05, 0.11), lenho);
    o.detalhe(|o| {
        for y in [0.5, 1.7, 2.9] {
            o.tabua(-0.75, y, 1.46, 0.10, (0.11, 0.13), tom(lenho, 0.7));
        }
    });
    if o.aceita() {
        let aberta = o.local(v(1.48, 0.05, 0.60), v(0.06, 3.2, 1.1), Quat::from_rotation_y(-0.25));
        o.madeira.molde(&o.moldes.cubo, aberta, |p| tom(lenho, 0.8 + 0.2 * p.y));
    }
    lanterna(o, 2.5);
}

fn pedra_do_patio(o: &mut Obra) {
    // "Uma pedra grande, não lavrada, de uns trinta quilos", encostada ao muro.
    o.peca(Forma::Pedra, v(0.0, 0.28, 0.7), v(1.5, 0.8, 1.1), cor(0.42, 0.41, 0.40));
    o.peca(Forma::Pedra, v(1.2, 0.12, 0.5), v(0.5, 0.3, 0.4), cor(0.36, 0.35, 0.34));
}

fn delegacia(o: &mut Obra) {
    porta(o, 0.0, 1.5, 2.6);
    o.tabua(0.0, 3.62, 3.9, 0.56, (0.02, 0.10), cor(0.10, 0.10, 0.11));
    o.letreiro(0.0, 3.66, 3.8, 0.48, 0.112, 5);
    // Guarita listrada do sentinela, com o telhado de quatro águas.
    o.listrada(Forma::Cubo, v(2.3, 0.0, 1.0), v(1.1, 2.3, 1.1), 6);
    o.peca(Forma::Cone, v(2.3, 2.3, 1.0), v(1.8, 0.8, 1.8), cor(0.08, 0.08, 0.09));
    o.barrar(Vec2::new(2.3, 1.0), Vec2::splat(0.6));
    lanterna(o, -1.6);
}

fn barril(o: &mut Obra, x: f32, z: f32) {
    let (lenho, arco) = (cor(0.36, 0.25, 0.15), cor(0.10, 0.10, 0.11));
    // Bojudo no meio, como todo barril.
    let perfil = [(0.0, 0.27), (0.20, 0.31), (0.46, 0.335), (0.72, 0.31), (0.92, 0.27)].map(|(y, r)| secao(y, r, r, 0.0));
    if o.aceita() {
        let t = o.local(v(x, 0.0, z), Vec3::ONE, Quat::IDENTITY);
        o.madeira.torno(t, &perfil, 14, |i, _| tom(lenho, 0.75 + 0.06 * i as f32));
    }
    o.detalhe(|o| {
        for (y, raio) in [(0.10, 0.295), (0.44, 0.340), (0.78, 0.305)] {
            o.coluna(v(x, y, z), raio, 0.035, arco);
        }
    });
    o.barrar_ate(Vec2::new(x, z), Vec2::splat(0.34), 0.92);
}

fn taberna(o: &mut Obra) {
    let verde = cor(0.12, 0.26, 0.17);
    // Fica no subsolo: as janelas rentes à calçada, a luz amarela vindo de baixo.
    porta(o, 0.0, 1.2, 2.0);
    for x in [-2.5, 2.5] {
        o.caixa(v(x, 0.0, 0.07), v(2.3, 1.25, 0.14), PEDRA);
        o.fundo(x, 0.22, 1.9, 0.86, 0.146);
        for dx in [-0.48, 0.0, 0.48] {
            o.tabua(x + dx, 0.22, 0.05, 0.86, (0.14, 0.18), verde);
        }
        o.tabua(x, 0.62, 1.9, 0.05, (0.14, 0.18), verde);
    }
    o.tabua(0.0, 3.30, 4.3, 0.62, (0.02, 0.10), verde);
    o.letreiro(0.0, 3.34, 4.2, 0.54, 0.112, 0);
    // A placa que balança sobre a porta: um copo e uma garrafa dourados.
    o.caixa(v(1.5, 3.05, 0.55), v(0.05, 0.05, 1.1), FERRO);
    o.tabua(1.5, 2.15, 0.06, 0.82, (0.62, 1.42), verde);
    o.dourada(Forma::Cilindro, v(1.5, 2.30, 0.90), v(0.10, 0.34, 0.16));
    o.dourada(Forma::Cilindro, v(1.5, 2.30, 1.18), v(0.10, 0.20, 0.20));
    barril(o, -3.9, 0.55);
    barril(o, -4.65, 0.62);
    lanterna(o, -1.4);
}

#[derive(Clone, Copy)]
enum Generos {
    Garrafas,
    Tecidos,
    Chapeus,
    Mesas,
    Paes,
    Livros,
    /// Secos e molhados: pães de açúcar, latas de chá, caixas de charuto e de vela.
    Caixas,
}

struct Loja {
    tinta: Cor,
    faixa: usize,
    /// As duas cores das listras do toldo.
    toldo: Option<(Cor, Cor)>,
    generos: Generos,
}

/// O que se vê atrás do vidro, sobre o tablado da vitrine. `x` é o centro do vão.
fn mercadoria(o: &mut Obra, generos: Generos, x: f32, largura: f32, piso: f32) {
    let n = (largura / 0.36) as usize;
    let em = |i: usize| x - largura * 0.5 + (i as f32 + 0.5) * largura / n as f32;
    match generos {
        Generos::Garrafas => {
            let vidros = [cor(0.10, 0.22, 0.12), cor(0.28, 0.16, 0.07), cor(0.16, 0.20, 0.10), cor(0.42, 0.30, 0.10)];
            for fila in 0..2 {
                let (z, y) = (0.30 - 0.14 * fila as f32, piso + 0.12 * fila as f32);
                if fila == 1 {
                    o.tabua(x, piso, largura - 0.1, 0.12, (0.08, 0.24), cor(0.26, 0.17, 0.10));
                }
                for i in 0..n {
                    if i == n / 2 && fila == 0 {
                        // O samovar no meio da vitrine.
                        o.dourada(Forma::Cilindro, v(em(i), y, z), v(0.16, 0.06, 0.16));
                        o.dourada(Forma::Esfera, v(em(i), y + 0.22, z), v(0.24, 0.30, 0.24));
                        o.dourada(Forma::Cilindro, v(em(i), y + 0.36, z), v(0.09, 0.10, 0.09));
                        continue;
                    }
                    let c = vidros[(i * 3 + fila) % 4];
                    let alta = 0.24 + 0.05 * ((i * 7 + fila * 3) % 3) as f32;
                    o.coluna(v(em(i), y, z), 0.040, alta, c);
                    o.coluna(v(em(i), y + alta, z), 0.016, 0.08, c);
                }
            }
        }
        Generos::Tecidos => {
            let panos = [cor(0.50, 0.14, 0.16), cor(0.16, 0.24, 0.44), cor(0.70, 0.62, 0.40), cor(0.20, 0.36, 0.24), cor(0.46, 0.30, 0.46), cor(0.80, 0.76, 0.68)];
            // Peças de pano deitadas em pilha, e fitas penduradas do alto.
            for i in 0..n {
                for andar in 0..(1 + (i * 5) % 3) {
                    let rolo = o.local(v(em(i), piso + 0.07 + 0.13 * andar as f32, 0.20), v(0.13, 0.30, 0.13), Quat::from_rotation_x(FRAC_PI_2));
                    let c = panos[(i * 2 + andar) % 6];
                    if o.aceita() {
                        o.liso.molde(&o.moldes.cilindro, rolo, |p| tom(c, 0.8 + 0.2 * p.x.abs()));
                    }
                }
            }
            for i in 0..n {
                let comprida = 0.5 + 0.12 * ((i * 3) % 4) as f32;
                o.caixa(v(em(i), piso + 2.0 - comprida, 0.33), v(0.05, comprida, 0.008), panos[(i * 5 + 1) % 6]);
            }
        }
        Generos::Chapeus => {
            let (feltro, palha, lenho) = (cor(0.05, 0.05, 0.06), cor(0.74, 0.64, 0.40), cor(0.30, 0.19, 0.11));
            for i in 0..n {
                let alta = 0.22 + 0.16 * (i % 3) as f32;
                o.coluna(v(em(i), piso, 0.22), 0.014, alta, lenho);
                o.coluna(v(em(i), piso, 0.22), 0.06, 0.02, lenho);
                if i % 3 == 1 {
                    // Chapéu de palha de aba larga.
                    o.coluna(v(em(i), piso + alta, 0.22), 0.15, 0.012, palha);
                    o.coluna(v(em(i), piso + alta, 0.22), 0.085, 0.09, palha);
                } else {
                    // Cartola.
                    o.coluna(v(em(i), piso + alta, 0.22), 0.125, 0.012, feltro);
                    o.coluna(v(em(i), piso + alta, 0.22), 0.082, 0.17, feltro);
                }
            }
            // Caixas de luvas e uma bengala encostada.
            for i in (0..n).step_by(2) {
                o.caixa(v(em(i) + 0.15, piso, 0.33), v(0.22, 0.06, 0.10), cor(0.62, 0.56, 0.44));
            }
            o.girada(Forma::Cilindro, v(x + largura * 0.42, piso, 0.26), v(0.022, 0.92, 0.022), Quat::from_rotation_z(0.16), cor(0.12, 0.07, 0.04));
        }
        Generos::Paes => {
            let (crosta, clara) = (cor(0.50, 0.30, 0.13), cor(0.76, 0.58, 0.30));
            for fila in 0..2 {
                let (z, y) = (0.30 - 0.14 * fila as f32, piso + 0.16 * fila as f32);
                if fila == 1 {
                    o.tabua(x, piso, largura - 0.1, 0.16, (0.08, 0.24), cor(0.30, 0.20, 0.12));
                }
                for i in 0..n {
                    match (i + fila) % 3 {
                        // Pão redondo de centeio.
                        0 => o.peca(Forma::Pedra, v(em(i), y + 0.085, z), v(0.27, 0.17, 0.25), crosta),
                        // Filão deitado.
                        1 => o.girada(Forma::Cilindro, v(em(i) - 0.14, y + 0.06, z), v(0.12, 0.28, 0.12), Quat::from_rotation_z(-FRAC_PI_2), clara),
                        // Kalatch, o pão branco de argola.
                        _ => o.peca(Forma::Pedra, v(em(i), y + 0.05, z), v(0.21, 0.10, 0.21), clara),
                    }
                }
            }
        }
        Generos::Livros => {
            let capas = [cor(0.36, 0.10, 0.10), cor(0.12, 0.20, 0.14), cor(0.14, 0.16, 0.30), cor(0.42, 0.30, 0.14), cor(0.10, 0.10, 0.11), cor(0.50, 0.44, 0.34)];
            for i in 0..n {
                if i % 2 == 0 {
                    // Pilha deitada, cada volume um pouco fora de esquadro.
                    for k in 0..(2 + (i * 3) % 4) {
                        o.caixa(v(em(i) + 0.012 * (k % 2) as f32, piso + 0.045 * k as f32, 0.22), v(0.24, 0.04, 0.17), capas[(i + k * 5) % 6]);
                    }
                } else {
                    // De pé, lombada para a rua.
                    for k in 0..4 {
                        o.caixa(v(em(i) - 0.10 + 0.065 * k as f32, piso, 0.24), v(0.05, 0.25 + 0.03 * ((i + k) % 3) as f32, 0.17), capas[(i * 3 + k) % 6]);
                    }
                }
            }
            // Uma estampa emoldurada no fundo.
            o.tabua(x, piso + 0.95, 0.52, 0.64, (0.05, 0.07), cor(0.42, 0.30, 0.14));
            o.caixa(v(x, piso + 1.01, 0.073), v(0.40, 0.52, 0.006), cor(0.80, 0.76, 0.66));
        }
        Generos::Caixas => {
            let (azul, papel, rubra, verde) = (cor(0.16, 0.22, 0.44), cor(0.84, 0.82, 0.76), cor(0.40, 0.12, 0.10), cor(0.10, 0.24, 0.18));
            for i in 0..n {
                match i % 3 {
                    // Pão de açúcar no papel azul, com a ponta branca de fora.
                    0 => {
                        o.peca(Forma::Cone, v(em(i), piso, 0.22), v(0.20, 0.42, 0.20), azul);
                        o.peca(Forma::Cone, v(em(i), piso + 0.30, 0.22), v(0.058, 0.125, 0.058), papel);
                    }
                    // Latas de chá, com o rótulo dourado.
                    1 => {
                        for k in 0..2 {
                            let y = piso + 0.17 * k as f32;
                            o.coluna(v(em(i), y, 0.22), 0.075, 0.16, if k == 0 { rubra } else { verde });
                            o.dourada(Forma::Cilindro, v(em(i), y + 0.06, 0.22), v(0.154, 0.04, 0.154));
                        }
                    }
                    // Caixas de charuto e de vela.
                    _ => {
                        for k in 0..3 {
                            o.caixa(v(em(i), piso + 0.065 * k as f32, 0.22), v(0.24 - 0.03 * k as f32, 0.06, 0.16), cor(0.46, 0.32, 0.16));
                        }
                    }
                }
            }
        }
        Generos::Mesas => {
            // Restaurante: meia cortina de renda, e por cima dela os lustres acesos lá dentro.
            o.caixa(v(x, piso, 0.20), v(largura - 0.06, 0.95, 0.015), cor(0.86, 0.82, 0.72));
            o.dourada(Forma::Cilindro, v(x, piso + 0.95, 0.20), v(0.02, 0.02, 0.02));
            o.tabua(x, piso + 0.95, largura - 0.02, 0.025, (0.19, 0.22), cor(0.50, 0.38, 0.14));
            for dx in [-0.28, 0.28] {
                o.acesa(Forma::Esfera, v(x + dx * largura, piso + 1.62, 0.16), v(0.20, 0.20, 0.12));
                o.dourada(Forma::Cilindro, v(x + dx * largura, piso + 1.72, 0.16), v(0.02, 0.36, 0.02));
            }
        }
    }
}

/// Frente de loja de madeira pintada, aplicada sobre o térreo: pilastras, tabuleta com
/// cornija, duas vitrines com a mercadoria à mostra e a porta envidraçada no meio.
fn loja(o: &mut Obra, l: &Loja) {
    let (meia, a) = (LOJA * 0.5, AVANCO);
    let (rodape, piso, verga) = (0.20, 0.92, 2.98);
    // Em tinta clara (a botica) o filete vai mais escuro, não estourado.
    let clara = if l.tinta[0] + l.tinta[1] + l.tinta[2] > 1.5 { tom(l.tinta, 0.72) } else { tom(l.tinta, 1.35) };
    o.caixa(v(0.0, 0.0, a * 0.5 + 0.03), v(LOJA + 0.1, rodape, a + 0.06), PEDRA);
    o.barrar(Vec2::new(0.0, a * 0.5), Vec2::new(meia, a * 0.5));

    // Pilastras nas pontas e ladeando a porta, com base e capitel.
    for (x, largura) in [(-meia + 0.17, 0.34), (meia - 0.17, 0.34), (-0.95, 0.20), (0.95, 0.20)] {
        o.tabua(x, rodape, largura, verga - rodape, (0.0, a + 0.05), l.tinta);
        o.detalhe(|o| {
            o.tabua(x, rodape, largura + 0.08, 0.32, (0.0, a + 0.09), l.tinta);
            o.tabua(x, verga - 0.14, largura + 0.10, 0.14, (0.0, a + 0.10), clara);
        });
    }
    // Arquitrave, tabuleta e cornija.
    o.tabua(0.0, verga, LOJA, 0.14, (0.0, a + 0.06), clara);
    o.tabua(0.0, verga + 0.14, LOJA, 0.80, (0.0, a + 0.03), l.tinta);
    o.letreiro(0.0, verga + 0.17, LOJA - 0.5, 0.74, a + 0.042, l.faixa);
    o.tabua(0.0, verga + 0.94, LOJA + 0.16, 0.07, (0.0, a + 0.16), clara);
    o.tabua(0.0, verga + 1.01, LOJA + 0.34, 0.10, (0.0, a + 0.32), l.tinta);

    // Vitrines: mureta almofadada, tablado, fundo, vidraça e os pinázios por cima.
    for lado in [-1.0, 1.0] {
        let (x0, x1) = (1.05, meia - 0.34);
        let (x, largura) = (lado * (x0 + x1) * 0.5, x1 - x0);
        o.tabua(x, rodape, largura, piso - rodape - 0.06, (0.0, a), l.tinta);
        o.tabua(x, piso - 0.06, largura + 0.04, 0.06, (0.0, a + 0.07), clara);
        o.fundo(x, piso, largura, verga - piso, 0.03);
        let (e, d) = (x - largura * 0.5, x + largura * 0.5);
        o.vidraca((e, d), (piso, verga), a - 0.03);
        o.detalhe(|o| {
            o.tabua(x, rodape + 0.12, largura - 0.36, piso - rodape - 0.30, (a, a + 0.02), clara);
            mercadoria(o, l.generos, x, largura - 0.2, piso);
            for k in 1..3 {
                o.tabua(e + largura * k as f32 / 3.0, piso, 0.045, verga - piso, (a - 0.04, a), l.tinta);
            }
            o.tabua(x, 2.40, largura, 0.045, (a - 0.04, a), l.tinta);
            o.tabua(x, piso, largura, 0.05, (a - 0.05, a + 0.01), l.tinta);
        });
    }

    // A porta fica recuada, com degrau de pedra e bandeira de vidro.
    o.caixa(v(0.0, 0.0, a + 0.10), v(1.9, 0.12, 0.9), PEDRA);
    folhas(o, 0.0, rodape, 1.70, 2.25, 0.16, l.tinta, true);
    o.tabua(0.0, rodape + 2.25, 1.70, 0.06, (0.08, 0.18), l.tinta);
    o.fundo(0.0, rodape + 2.31, 1.70, verga - rodape - 2.31, 0.10);
    for lado in [-1.0, 1.0] {
        o.tabua(lado * 0.875, rodape, 0.05, verga - rodape, (0.0, a), tom(l.tinta, 0.8));
    }

    if let Some((clara, escura)) = l.toldo {
        toldo(o, meia, verga + 1.02, a + 0.34, clara, escura);
    }
    lanterna(o, meia + 0.45);
}

/// Toldo de lona listrada, caído para a rua, com a barra pendente na ponta. Folhas finas:
/// uma face para o céu, outra para quem passa por baixo.
fn toldo(o: &mut Obra, meia: f32, y: f32, z: f32, clara: Cor, escura: Cor) {
    let (queda, alcance, listras) = (0.34_f32, 1.9, 20);
    let (desce, avanca) = (alcance * queda.sin(), alcance * queda.cos());
    if o.aceita() {
        let largura = 2.0 * meia / listras as f32;
        let (cima, frente) = (o.base.rotation * v(0.0, queda.cos(), queda.sin()), o.base.rotation * Vec3::Z);
        for i in 0..listras {
            let (x0, x1) = (-meia + i as f32 * largura, -meia + (i + 1) as f32 * largura);
            let c = if i % 2 == 0 { clara } else { escura };
            let pano = [v(x0, y - desce, z + avanca), v(x1, y - desce, z + avanca), v(x1, y, z), v(x0, y, z)].map(|p| o.base.transform_point(p));
            o.lona.quad(pano, [[0.0; 2]; 4], c, c, cima);
            // Por baixo a lona deixa passar um pouco de luz: mais escura, mas não preta.
            o.lona.quad(pano, [[0.0; 2]; 4], tom(c, 0.62), tom(c, 0.62), -cima);
            let barra = [v(x0, y - desce - 0.20, z + avanca), v(x1, y - desce - 0.20, z + avanca), v(x1, y - desce, z + avanca), v(x0, y - desce, z + avanca)]
                .map(|p| o.base.transform_point(p));
            o.lona.quad(barra, [[0.0; 2]; 4], tom(c, 0.9), c, frente);
            o.lona.quad(barra, [[0.0; 2]; 4], tom(c, 0.6), tom(c, 0.6), -frente);
        }
    }
    o.detalhe(|o| {
        for lado in [-1.0, 1.0] {
            let escora = v(lado * (meia - 0.05), y - 0.82, z + 0.02 + 0.5 * avanca);
            o.girada(Forma::Cubo, escora, v(0.03, 0.03, alcance * 1.02), Quat::from_rotation_x(-0.12), FERRO);
        }
    });
}
