//! Os bichos da cidade: cavalos de praça com seus coches, cães vadios, pombos e, no
//! mato das bordas, lebres. Todos percebem o jogador e reagem a ele.

use std::f32::consts::TAU;

use bevy::{camera::visibility::VisibilityRange, prelude::*};

use crate::{
    interface::carta::Carta,
    mundo::cidade::Materiais,
    config::Config,
    interface::entrada::{Intencao, LerEntrada},
    povo::falas::Falas,
    povo::corpos::Boleeiro,
    povo::gente::{BOLEIA, EIXO, Elenco, RAIO_DA_RODA, Tipo},
    jogo::jogador::{Assento, Jogador, Levado, MoverJogador},
    atmosfera::{clima::Clima, luz::Relogio},
    mundo::mapa::{Colisao, Mapa, Sorte},
    povo::caes::Canil,
    povo::cavalos::Cavalaria,
    povo::multidao::{AbrirAlas, DETALHE, ENCONTRAO, LONGE, PERTO, Pessoa, canto_de_rua, proxima_esquina},
    jogo::vida::{Comeu, Dicas, Empurrao, Fala, Fase, Fim, Isca, Som, Susto, Viagem, Vida, Voz, dinheiro},
};

#[derive(Component)]
pub(crate) struct Coche {
    de: u32,
    para: u32,
    rapidez: f32,
    fase: f32,
    sorte: Sorte,
    /// As patas do cavalo de formas simples. Com o cavalo de `cavalos.rs` não há nenhuma.
    patas: Option<[Entity; 4]>,
    rodas: [Entity; 2],
    /// Chão percorrido, em metros: é o que gira as rodas.
    rodado: f32,
    boleeiro: Entity,
    estacionado: bool,
    /// Susto: o cavalo empina enquanto isto não zera.
    pub(crate) empino: f32,
    calado: f32,
    /// Qual das pelagens do elenco.
    pub(crate) pelagem: usize,
    /// Metros por segundo neste quadro: é o que dá a andadura ao cavalo.
    pub(crate) veloz: f32,
    /// Leva o jogador: quem o conduz é `levar`, que deixa em `passo` o chão andado no quadro.
    corrida: bool,
    passo: f32,
}

/// Onde o passageiro senta, no referencial do coche: atrás do cocheiro e um palmo para a
/// direita, para a vista passar por cima do ombro dele.
const ASSENTO: Vec3 = Vec3::new(0.30, 0.0, 2.95);
const OLHOS_SENTADO: f32 = 0.10;
/// Trote largo de cavalo de praça, em metros por segundo.
const TROTE: f32 = 4.2;

/// Corrida de praça em curso: o jogador vai sentado no coche, pelas ruas, até o destino.
#[derive(Resource, Default)]
pub struct Carona(Option<Corrida>);

struct Corrida {
    coche: Entity,
    /// As esquinas do caminho; `proxima` é a que o coche busca agora.
    caminho: Vec<u32>,
    proxima: usize,
    destino: usize,
    veloz: f32,
    sentado: bool,
}

impl Corrida {
    fn nova(mapa: &Mapa, coche: Entity, de: Vec2, destino: usize) -> Option<Self> {
        let lugar = mapa.lugares.get(destino)?;
        let caminho = mapa.caminho(mapa.no_junto(de)?, mapa.no_junto(lugar.vista)?)?;
        if caminho.len() < 2 {
            return None;
        }
        // Se o coche já está entre a primeira esquina e a segunda, não volta à primeira.
        let (a, b) = (mapa.nos[caminho[0] as usize], mapa.nos[caminho[1] as usize]);
        let proxima = if (de - a).dot(b - a) > 0.0 { 1 } else { 0 };
        Some(Self { coche, caminho, proxima, destino, veloz: 0.0, sentado: false })
    }

    /// Metros de rua que faltam a partir de `de`.
    fn falta(&self, mapa: &Mapa, de: Vec2) -> f32 {
        let mut p = de;
        let mut total = 0.0;
        for &no in &self.caminho[self.proxima..] {
            let q = mapa.nos[no as usize];
            total += p.distance(q);
            p = q;
        }
        total
    }
}

/// Embarca o jogador no coche mais próximo, sem cocheiro por perto nem pagamento: é como as
/// fotos de `--ver` tomam o coche.
#[derive(Message)]
pub struct Embarcar {
    pub destino: usize,
}

#[derive(Component)]
struct Pata;

#[derive(Component)]
struct Roda;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Humor {
    Vagando,
    Parado,
    Latindo,
    Fugindo,
    Seguindo,
}

/// O que o cão faz da parada.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Gesto {
    Nada,
    Cheirar,
    Cocar,
    Deitar,
    Sacudir,
}

impl Gesto {
    /// Escolhe o gesto e por quantos segundos o cão fica ali. `calor` e `chuva` vão de 0 a 1.
    fn novo(calor: f32, chuva: f32, sorte: &mut Sorte) -> (Self, f32) {
        if chuva > 0.2 && sorte.ate(2) == 0 {
            return (Self::Sacudir, sorte.entre(2.0, 4.0));
        }
        // No calor, cachorro deita; na chuva, não deita na lama.
        let deita = if chuva > 0.2 { 0.0 } else { 0.18 + 0.35 * calor };
        match sorte.entre(0.0, 1.0) {
            x if x < deita => (Self::Deitar, sorte.entre(18.0, 45.0)),
            x if x < deita + 0.13 => (Self::Cocar, sorte.entre(6.5, 9.0)),
            x if x < deita + 0.43 => (Self::Cheirar, sorte.entre(3.0, 7.0)),
            _ => (Self::Nada, sorte.entre(2.0, 7.0)),
        }
    }
}

#[derive(Component)]
pub(crate) struct Cao {
    pub(crate) casa: Vec2,
    alvo: Vec2,
    pub(crate) humor: Humor,
    ate: f32,
    fase: f32,
    sorte: Sorte,
    latido: f32,
    afagado: bool,
    /// Comida que alguém jogou e que ele vai buscar.
    pub(crate) petisco: Option<Vec3>,
    /// De onde veio o susto: é disso que ele foge.
    medo: Vec2,
    pub(crate) pelagem: usize,
    /// Metros por segundo neste quadro: é o que dá a andadura.
    pub(crate) veloz: f32,
    /// Há quanto tempo está no lugar, e quando foi o último latido.
    pub(crate) quieto: f32,
    pub(crate) latiu: f32,
    pub(crate) gesto: Gesto,
}

impl Cao {
    /// Põe o cão num gesto, já no meio dele. É para as fotos de `--ver`.
    pub(crate) fn posar(&mut self, gesto: Gesto) {
        if self.gesto != gesto {
            (self.humor, self.gesto, self.ate) = (Humor::Parado, gesto, f32::MAX);
            self.quieto = if gesto == Gesto::Sacudir { 0.0 } else { 2.0 };
        }
    }
}

#[derive(Component)]
struct Pombo {
    bando: usize,
    lugar: Vec2,
    fase: f32,
}

struct Bando {
    centro: Vec2,
    /// Voo em curso: de onde saiu e quanto falta (1 a 0).
    voo: Option<(Vec2, f32)>,
}

#[derive(Component)]
struct Lebre {
    fuga: f32,
    rumo: Vec2,
    fase: f32,
    sorte: Sorte,
}

#[derive(Resource, Default)]
struct Fauna {
    bandos: Vec<Bando>,
    /// Árvores do mato, onde as lebres se escondem.
    tocas: Vec<Vec2>,
}

/// Onde soam cascos neste quadro: os coches em movimento mais próximos.
#[derive(Resource, Default)]
pub struct Cascos(pub Vec<Vec3>);

const POMBOS_POR_BANDO: usize = 8;

/// O que o cocheiro diz ao jogador, do alto da boleia.
fn fala_do_cocheiro(boleia: Vec3, texto: impl Into<String>) -> Fala {
    Fala { quem: "Cocheiro", texto: texto.into(), em: boleia, voz: Voz::Homem(3), direta: true }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Fauna>()
        .init_resource::<Cascos>()
        .init_resource::<Carona>()
        .add_message::<Embarcar>()
        .add_systems(PostStartup, soltar)
        .add_systems(Update, levar.after(LerEntrada).before(MoverJogador))
        .add_systems(Update, (rodar, vadiar, revoar, saltar).in_set(Fase::Bichos));
}

fn soltar(
    mut commands: Commands,
    config: Res<Config>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    elenco: Res<Elenco>,
    materiais: Res<Materiais>,
    (cavalaria, canil): (Res<Cavalaria>, Res<Canil>),
    camera: Single<&Transform, With<Camera3d>>,
    mut fauna: ResMut<Fauna>,
) {
    let centro = camera.translation.xz();
    let mut sorte = Sorte::nova(404);
    let material = || MeshMaterial3d(materiais.liso.clone());
    let perto = VisibilityRange::abrupt(0.0, DETALHE);

    for i in 0..(config.npcs / 14).clamp(6, 40) {
        let Some(de) = mapa.no_perto(centro, 10.0, LONGE - 20.0, &mut sorte) else { continue };
        let cavalo = &elenco.cavalos[i % elenco.cavalos.len()];
        let p = mapa.nos[de as usize];
        let pai = commands.spawn((Transform::from_xyz(p.x, 0.0, p.y), Visibility::default())).id();
        // Com cavalo de verdade para atrelar, o coche vem sozinho, de varais erguidos até a duga.
        let de_verdade = cavalaria.ativa();
        let (corpo, vulto) = if de_verdade { (&cavalo.carro, &cavalo.vulto_carro) } else { (&cavalo.corpo, &cavalo.vulto) };
        commands.spawn((ChildOf(pai), Mesh3d(corpo.clone()), material(), perto.clone()));
        commands.spawn((ChildOf(pai), Mesh3d(vulto.clone()), material(), VisibilityRange::abrupt(DETALHE, 240.0)));
        let rodas = [-1.0, 1.0].map(|lado| commands.spawn((ChildOf(pai), Roda, Mesh3d(cavalo.roda.clone()), material(), Transform::from_xyz(EIXO.x * lado, EIXO.y, EIXO.z), perto.clone())).id());
        let patas = (!de_verdade).then(|| {
            [(-0.16, -0.56), (0.16, -0.56), (-0.17, 0.60), (0.17, 0.60)]
                .map(|(x, z)| commands.spawn((ChildOf(pai), Pata, Mesh3d(cavalo.pata.clone()), material(), Transform::from_xyz(x, 1.0, z), perto.clone())).id())
        });
        // O cocheiro: um vulto de formas simples, que dá lugar a um corpo de verdade quando há.
        let vulto = commands.spawn((ChildOf(pai), Mesh3d(elenco.cocheiro.clone()), material(), perto.clone())).id();
        let tipo = if i % 3 == 2 { Tipo::Velho } else { Tipo::Mercador };
        let boleeiro = commands.spawn((ChildOf(pai), Transform::from_translation(BOLEIA), Visibility::Inherited, Boleeiro { tipo, figura: i as u32, vulto, gesto: 0.0 })).id();
        commands.entity(pai).insert(Coche {
            de,
            para: proxima_esquina(&mapa, de, de, &mut sorte),
            rapidez: sorte.entre(2.8, 3.8),
            fase: sorte.entre(0.0, TAU),
            sorte: Sorte::nova(i as u64 + 500),
            patas,
            rodas,
            rodado: 0.0,
            corrida: false,
            passo: 0.0,
            boleeiro,
            estacionado: i % 4 == 0,
            empino: 0.0,
            calado: 0.0,
            pelagem: i % elenco.cavalos.len(),
            veloz: 0.0,
        });
    }

    for i in 0..14 {
        let Some(casa) = canto_de_rua(&mapa, &colisao, centro, 8.0, &mut sorte) else { continue };
        let mut cao = commands.spawn((
            Transform::from_xyz(casa.x, 0.0, casa.y).with_scale(Vec3::splat(sorte.entre(0.85, 1.15))),
            Visibility::default(),
            Cao { casa, alvo: casa, humor: Humor::Parado, ate: 0.0, fase: 0.0, sorte: Sorte::nova(i as u64 + 700), latido: 0.0, afagado: false, petisco: None, medo: casa, pelagem: i, veloz: 0.0, quieto: 0.0, latiu: -9.0, gesto: Gesto::Nada },
        ));
        // O corpo de verdade quem dá é `caes.rs`.
        if !canil.ativo() {
            cao.insert((Mesh3d(elenco.cao[i % elenco.cao.len()].clone()), material(), VisibilityRange::abrupt(0.0, 120.0)));
        }
    }

    for _ in 0..10 {
        let Some(centro_do_bando) = canto_de_rua(&mapa, &colisao, centro, 12.0, &mut sorte) else { continue };
        fauna.bandos.push(Bando { centro: centro_do_bando, voo: None });
        for _ in 0..POMBOS_POR_BANDO {
            let lugar = Vec2::from_angle(sorte.entre(0.0, TAU)) * sorte.entre(0.2, 1.8);
            commands.spawn((
                Mesh3d(elenco.pombo[0].clone()),
                material(),
                Transform::from_xyz(centro_do_bando.x + lugar.x, 0.0, centro_do_bando.y + lugar.y),
                VisibilityRange::abrupt(0.0, 90.0),
                Pombo { bando: fauna.bandos.len() - 1, lugar, fase: sorte.entre(0.0, TAU) },
            ));
        }
    }

    // Mato: blocos de borda com muita árvore e quase nenhum prédio.
    let siennaia = mapa.lugar("siennaia").map_or(Vec2::ZERO, |l| l.alvo);
    for bloco in mapa.blocos.values() {
        if bloco.arvores.len() >= 6 && bloco.predios.len() <= 3 && bloco.arvores[0].0.distance(siennaia) > 1_800.0 {
            fauna.tocas.extend(bloco.arvores.iter().step_by(3).map(|a| a.0));
        }
    }
    for i in 0..10 {
        commands.spawn((
            Mesh3d(elenco.lebre.clone()),
            material(),
            Transform::from_xyz(0.0, -200.0, 0.0),
            VisibilityRange::abrupt(0.0, 90.0),
            Lebre { fuga: 0.0, rumo: Vec2::X, fase: 0.0, sorte: Sorte::nova(i as u64 + 900) },
        ));
    }
}

fn rodar(
    tempo: Res<Time>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    falas: Res<Falas>,
    fim: Res<Fim>,
    carta: Res<Carta>,
    mut intencao: ResMut<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut vida: ResMut<Vida>,
    mut relogio: ResMut<Relogio>,
    (mut cascos, mut carona): (ResMut<Cascos>, ResMut<Carona>),
    jogador: Single<(&Jogador, &Transform)>,
    mut coches: Query<(Entity, &mut Coche, &mut Transform), (Without<Jogador>, Without<Pata>)>,
    mut patas: Query<&mut Transform, (Or<(With<Pata>, With<Roda>)>, Without<Coche>, Without<Jogador>)>,
    mut boleeiros: Query<&mut Boleeiro>,
    (mut falar, mut sons, mut empurroes, mut viagens, mut sustos, mut alas): (MessageWriter<Fala>, MessageWriter<Som>, MessageWriter<Empurrao>, MessageWriter<Viagem>, MessageReader<Susto>, MessageWriter<AbrirAlas>),
) {
    let (dt, agora) = (tempo.delta_secs(), tempo.elapsed_secs());
    // Quatro vezes por segundo, cada coche em movimento avisa quem está na frente.
    let aviso = (agora * 4.0).floor() != ((agora - dt) * 4.0).floor();
    let sustos: Vec<Susto> = sustos.read().copied().collect();
    let (jogador, eu) = *jogador;
    let aqui = eu.translation.xz();
    let correndo = jogador.velocidade.length() > ENCONTRAO;
    cascos.0.clear();
    let mut cocheiro: Option<(f32, Vec3, Entity, Entity, Vec2)> = None;
    // Quem fala gesticula por uns segundos.
    let mut gesticular = |quem: Entity| {
        if let Ok(mut b) = boleeiros.get_mut(quem) {
            b.gesto = agora + 2.4;
        }
    };
    for (entidade, mut c, mut t) in &mut coches {
        let pos = t.translation.xz();
        let d = pos.distance(aqui);
        if d > LONGE && !c.corrida {
            let Some(de) = mapa.no_perto(aqui, PERTO, LONGE - 30.0, &mut c.sorte) else { continue };
            (c.de, c.para) = (de, proxima_esquina(&mapa, de, de, &mut c.sorte));
            let p = if c.estacionado { canto_de_rua(&mapa, &colisao, aqui, PERTO, &mut c.sorte).unwrap_or(mapa.nos[de as usize]) } else { mapa.nos[de as usize] };
            t.translation = Vec3::new(p.x, 0.0, p.y);
            if c.estacionado {
                let rumo = mapa.rumo_da_rua(p);
                t.rotation = Quat::from_rotation_y(f32::atan2(-rumo.x, -rumo.y));
            }
            continue;
        }
        let frente = (t.rotation * Vec3::NEG_Z).xz();
        // O jogador no caminho: até 7 m à frente e menos de 1,5 m para os lados.
        let relativo = aqui - pos;
        let (adiante, ao_lado) = (relativo.dot(frente), relativo.perp_dot(frente).abs());
        let barrado = !c.corrida && (0.0..7.0).contains(&adiante) && ao_lado < 1.5;
        let mut andou = if c.corrida { std::mem::take(&mut c.passo) } else { 0.0 };
        if !c.corrida && !c.estacionado && !barrado && c.empino <= 0.0 && dt > 0.0 {
            let falta = mapa.nos[c.para as usize] - pos;
            let passo = c.rapidez * dt;
            if falta.length() <= passo {
                let (em, veio_de) = (c.para, c.de);
                c.de = em;
                c.para = proxima_esquina(&mapa, em, veio_de, &mut c.sorte);
            } else {
                let rumo = falta.normalize();
                t.translation += Vec3::new(rumo.x, 0.0, rumo.y) * passo;
                let giro = Quat::from_rotation_y(f32::atan2(-rumo.x, -rumo.y));
                t.rotation = t.rotation.slerp(giro, (4.0 * dt).min(1.0));
                andou = passo;
            }
        }
        if barrado && !c.estacionado && agora >= c.calado {
            c.calado = agora + 6.0;
            let boleia = t.translation + Vec3::Y * 2.0;
            falar.write(fala_do_cocheiro(boleia, Falas::uma(&falas.cocheiro_passa, &mut c.sorte)));
            gesticular(c.boleeiro);
        }
        // Encontrão no cavalo: ele empina e devolve o tranco.
        let cabeca = pos + frente * 0.8;
        let toque = cabeca.distance(aqui);
        if toque < 1.0 {
            let fora = (aqui - cabeca).normalize_or(-frente);
            empurroes.write(Empurrao(fora * if correndo { 5.0 } else { 14.0 * dt }));
            if correndo && c.empino <= 0.0 {
                c.empino = 1.0;
                sons.write(Som::em("relincho", t.translation + Vec3::Y * 1.6, 1.6));
            }
        }
        // Vidro quebrando, pedrada, grito: o cavalo também empina.
        if c.empino <= 0.0 && sustos.iter().any(|s| s.raio >= 9.0 && s.em.xz().distance(pos) < s.raio) {
            c.empino = 1.0;
            sons.write(Som::em("relincho", t.translation + Vec3::Y * 1.6, 1.6));
        }
        c.empino = (c.empino - dt).max(0.0);
        c.fase += andou * 2.6;
        // Amaciado: o cavalo de verdade troca de andadura por este número, e não num tranco.
        let veloz = if dt > 0.0 { andou / dt } else { c.veloz };
        c.veloz += (veloz - c.veloz) * (6.0 * dt).min(1.0);
        c.rodado += andou;
        if andou > 0.0 && d < DETALHE {
            for roda in c.rodas {
                if let Ok(mut roda) = patas.get_mut(roda) {
                    roda.rotation = Quat::from_rotation_x(-c.rodado / RAIO_DA_RODA);
                }
            }
        }
        if let Some(as_quatro) = c.patas.filter(|_| d < DETALHE) {
            let alto = (c.empino * std::f32::consts::PI).sin() * 0.45;
            for (i, pata) in as_quatro.into_iter().enumerate() {
                if let Ok(mut pata) = patas.get_mut(pata) {
                    // Trote: patas em diagonal andam juntas. No empino, as da frente sobem.
                    let par = if i == 0 || i == 3 { 0.0 } else { std::f32::consts::PI };
                    let trote = if andou > 0.0 { (c.fase + par).sin() * 0.42 } else { 0.0 };
                    pata.rotation = Quat::from_rotation_x(trote + if i < 2 { alto * 2.2 } else { 0.0 });
                    pata.translation.y = 1.0 + if i < 2 { alto * 1.1 } else { 0.0 };
                }
            }
            if alto > 0.0 || c.empino > 0.0 {
                let (guinada, ..) = t.rotation.to_euler(EulerRot::YXZ);
                t.rotation = Quat::from_euler(EulerRot::YXZ, guinada, alto * 0.5, 0.0);
            }
        }
        if andou > 0.0 && d < 70.0 {
            cascos.0.push(t.translation);
            if aviso {
                alas.write(AbrirAlas { de: pos, rumo: frente });
            }
        }
        let boleia = pos - frente * 2.1;
        let perto = boleia.distance(aqui);
        if perto < 4.2 && (c.estacionado || barrado) && cocheiro.is_none_or(|(outro, ..)| perto < outro) {
            cocheiro = Some((perto, t.translation + Vec3::Y * 2.0, c.boleeiro, entidade, pos));
        }
    }
    cascos.0.sort_by(|a, b| a.xz().distance_squared(aqui).total_cmp(&b.xz().distance_squared(aqui)));
    cascos.0.truncate(4);

    // Em plena corrida, os botões são do passageiro (quem os lê é `levar`).
    if carona.0.is_some() {
        dicas.e = Some("Saltar do coche".into());
        dicas.q = Some("Cochilar até chegar".into());
        return;
    }
    // Corrida de praça: o cocheiro leva ao destino marcado no mapa.
    let Some((_, boleia, quem, coche, de)) = cocheiro.filter(|_| fim.0.is_none() && dicas.e.is_none()) else { return };
    let destino = carta.destino.map(|d| &mapa.lugares[d]);
    let preco = destino.map(|l| (l.vista.distance(aqui) / 50.0).ceil() as i32 + 5);
    dicas.e = Some(match (destino, preco) {
        (Some(lugar), Some(preco)) => format!("Tomar o coche até {} ({})", lugar.nome, dinheiro(preco)),
        _ => "Falar com o cocheiro".into(),
    });
    if !intencao.interagir {
        return;
    }
    intencao.interagir = false;
    let mut sorte = Sorte::nova(agora.to_bits() as u64);
    let texto = match (destino, preco) {
        (Some(lugar), Some(preco)) if vida.pagar(preco) => match carta.destino.and_then(|d| Corrida::nova(&mapa, coche, de, d)) {
            // Vai-se sentado, pelas ruas.
            Some(corrida) => {
                carona.0 = Some(corrida);
                ["Suba, patrão. Segure o chapéu.", "É pra já. Eia, eia!", "Sente aí, que o bicho hoje está disposto."][sorte.ate(3)]
            }
            // Sem rua que leve até lá (ou já se está na porta): como antes, num piscar de olhos.
            None => {
                // Um cavalo de praça faz uns doze quilômetros por hora.
                relogio.avancar(lugar.vista.distance(aqui) / 12_000.0);
                viagens.write(Viagem { para: lugar.vista, olhar: lugar.alvo });
                sons.write(Som::aqui("cascos", 1.0));
                Falas::uma(&falas.cocheiro_chegada, &mut sorte)
            }
        },
        (Some(_), _) => Falas::uma(&falas.cocheiro_caro, &mut sorte),
        _ => Falas::uma(&falas.cocheiro_oferta, &mut sorte),
    };
    falar.write(fala_do_cocheiro(boleia, texto));
    gesticular(quem);
}

/// Conduz o coche que leva o jogador e diz onde fica o assento neste quadro. Roda antes de
/// `MoverJogador`, para o passageiro e o coche nunca ficarem um quadro defasados.
fn levar(
    tempo: Res<Time>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    falas: Res<Falas>,
    fim: Res<Fim>,
    mut carona: ResMut<Carona>,
    mut assento: ResMut<Assento>,
    mut intencao: ResMut<Intencao>,
    mut relogio: ResMut<Relogio>,
    mut pedidos: MessageReader<Embarcar>,
    (mut viagens, mut falar): (MessageWriter<Viagem>, MessageWriter<Fala>),
    jogador: Single<&Transform, With<Jogador>>,
    gente: Query<&Transform, (With<Pessoa>, Without<Coche>, Without<Jogador>)>,
    mut coches: Query<(Entity, &mut Coche, &mut Transform), (Without<Jogador>, Without<Pessoa>)>,
) {
    let aqui = jogador.translation.xz();
    for pedido in pedidos.read() {
        let perto = coches.iter().map(|(e, _, t)| (e, t.translation.xz())).min_by(|a, b| a.1.distance_squared(aqui).total_cmp(&b.1.distance_squared(aqui)));
        if let Some((coche, de)) = perto {
            carona.0 = Corrida::nova(&mapa, coche, de, pedido.destino);
        }
    }
    assento.0 = None;
    let Some(corrida) = &mut carona.0 else { return };
    let Ok((_, mut c, mut t)) = coches.get_mut(corrida.coche) else {
        carona.0 = None;
        return;
    };
    let banco = |t: &Transform| t.transform_point(ASSENTO).xz();
    let guinada = |t: &Transform| t.rotation.to_euler(EulerRot::YXZ).0;
    let pos = t.translation.xz();
    // Acabada a corrida, o coche volta a rodar pela cidade a partir da esquina onde está.
    let soltar = |c: &mut Coche, corrida: &Corrida| {
        let em = corrida.caminho[corrida.proxima.min(corrida.caminho.len() - 1)];
        let veio = corrida.caminho[corrida.proxima.saturating_sub(1).min(corrida.caminho.len() - 1)];
        (c.corrida, c.passo, c.estacionado) = (false, 0.0, false);
        (c.de, c.para) = (veio, em);
    };
    let saltar = std::mem::take(&mut intencao.interagir);
    let cochilar = std::mem::take(&mut intencao.alternativa);
    // A história, um recomeço ou a viagem rápida levaram o jogador embora: a corrida acabou.
    let sumiu = corrida.sentado && aqui.distance(banco(&t)) > 3.0;
    if fim.0.is_some() || sumiu || intencao.viagem != 0 {
        soltar(&mut c, corrida);
        carona.0 = None;
        return;
    }
    (corrida.sentado, c.corrida) = (true, true);

    let chegou = corrida.proxima >= corrida.caminho.len();
    if chegou || saltar || cochilar {
        let lugar = &mapa.lugares[corrida.destino];
        if cochilar && !chegou {
            // Dorme-se o resto do caminho: o coche aparece na última esquina, no rumo em que vinha.
            relogio.avancar(corrida.falta(&mapa, pos) / 12_000.0);
            let n = corrida.caminho.len();
            let (penultima, ultima) = (mapa.nos[corrida.caminho[n - 2] as usize], mapa.nos[corrida.caminho[n - 1] as usize]);
            let rumo = (ultima - penultima).normalize_or(Vec2::X);
            t.translation = Vec3::new(ultima.x, 0.0, ultima.y);
            t.rotation = Quat::from_rotation_y(f32::atan2(-rumo.x, -rumo.y));
            corrida.proxima = n;
        }
        // Desce-se pelo lado que estiver livre.
        let (b, lado) = (banco(&t), (t.rotation * Vec3::X).xz());
        let pe = [1.3, -1.3, 1.9, -1.9].into_iter().map(|k| b + lado * k).find(|&p| colisao.livre(p, 0.4) && !mapa.na_agua(p)).unwrap_or(b + lado * 1.3);
        if cochilar {
            viagens.write(Viagem { para: pe, olhar: lugar.alvo });
        } else {
            // Quem salta ou chega acordado continua olhando para onde olhava.
            assento.0 = Some(Levado { em: pe, alto: 0.0, virou: 0.0, rumo: guinada(&t) });
        }
        if !saltar || chegou {
            let mut sorte = Sorte::nova(tempo.elapsed_secs().to_bits() as u64);
            falar.write(fala_do_cocheiro(t.translation + Vec3::Y * 2.0, Falas::uma(&falas.cocheiro_chegada, &mut sorte)));
        }
        soltar(&mut c, corrida);
        carona.0 = None;
        return;
    }

    let dt = tempo.delta_secs();
    let antes = guinada(&t);
    let frente = (t.rotation * Vec3::NEG_Z).xz();
    let alvo = mapa.nos[corrida.caminho[corrida.proxima] as usize];
    let mut rumo = (alvo - pos).normalize_or(frente);
    // Devagar nas esquinas fechadas e na chegada; parado enquanto o cavalo empina.
    let mut quer = (TROTE * (0.35 + 0.65 * frente.dot(rumo).max(0.0))).min(1.0 + 0.45 * corrida.falta(&mapa, pos));
    if c.empino > 0.0 {
        quer = 0.0;
    }
    // Gente na frente do cavalo: o cocheiro segura até abrirem caminho.
    let livre = gente
        .iter()
        .map(|g| g.translation.xz() - pos)
        .filter(|r| r.perp_dot(frente).abs() < 1.2)
        .map(|r| r.dot(frente))
        .filter(|adiante| (0.8..6.0).contains(adiante))
        .fold(f32::MAX, f32::min);
    if livre < f32::MAX {
        quer = quer.min(0.5 + 0.8 * (livre - 2.2).max(0.0));
    }
    corrida.veloz += (quer - corrida.veloz) * (if quer > corrida.veloz { 0.9 } else { 2.5 } * dt).min(1.0);
    let (mut p, mut passo, mut andou) = (pos, corrida.veloz * dt, 0.0);
    while passo > 0.0 && corrida.proxima < corrida.caminho.len() {
        let no = mapa.nos[corrida.caminho[corrida.proxima] as usize];
        let d = p.distance(no);
        if d <= passo {
            (p, passo, andou) = (no, passo - d, andou + d);
            corrida.proxima += 1;
        } else {
            rumo = (no - p) / d;
            (p, andou, passo) = (p + rumo * passo, andou + passo, 0.0);
        }
    }
    t.translation = Vec3::new(p.x, 0.0, p.y);
    t.rotation = t.rotation.slerp(Quat::from_rotation_y(f32::atan2(-rumo.x, -rumo.y)), (3.0 * dt).min(1.0));
    c.passo += andou;

    // O sacolejo das rodas na pedra sobe pelo banco.
    let sacolejo = (c.rodado * 9.0).sin() * 0.006 * (corrida.veloz / TROTE);
    let virou = (guinada(&t) - antes + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
    assento.0 = Some(Levado { em: banco(&t), alto: OLHOS_SENTADO + sacolejo, virou, rumo: guinada(&t) });
}

fn vadiar(
    tempo: Res<Time>,
    (canil, clima): (Res<Canil>, Res<Clima>),
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    fim: Res<Fim>,
    mut intencao: ResMut<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut vida: ResMut<Vida>,
    jogador: Single<(&Jogador, &Transform)>,
    mut caes: Query<(&mut Cao, &mut Transform), Without<Jogador>>,
    gente: Query<&Transform, (With<Pessoa>, Without<Cao>, Without<Jogador>)>,
    mut ocupados: Local<Vec<(Vec2, f32, usize)>>,
    mut sons: MessageWriter<Som>,
    mut sustos: MessageReader<Susto>,
    mut iscas: MessageReader<Isca>,
    mut comidos: MessageWriter<Comeu>,
) {
    let (dt, agora) = (tempo.delta_secs(), tempo.elapsed_secs());
    let sustos: Vec<Susto> = sustos.read().copied().collect();
    let iscas: Vec<Isca> = iscas.read().copied().collect();
    if dt == 0.0 {
        return;
    }
    let (jogador, eu) = *jogador;
    let aqui = eu.translation.xz();
    let (sen, cos) = jogador.guinada.sin_cos();
    let frente = Vec2::new(-sen, -cos);
    let correndo = jogador.velocidade.length() > ENCONTRAO;
    // Quem ocupa lugar por perto, e o espaço que um cão deixa em volta: gente e os outros cães.
    ocupados.clear();
    ocupados.extend(gente.iter().map(|t| (t.translation.xz(), 0.55, usize::MAX)).chain(caes.iter().map(|(c, t)| (t.translation.xz(), 0.75, c.pelagem))).filter(|o| o.0.distance_squared(aqui) < 45.0 * 45.0));
    for (mut c, mut t) in &mut caes {
        let pos = t.translation.xz();
        let d = pos.distance(aqui);
        if d > LONGE && c.humor != Humor::Seguindo {
            if let Some(casa) = canto_de_rua(&mapa, &colisao, aqui, PERTO, &mut c.sorte) {
                (c.casa, c.alvo, c.humor) = (casa, casa, Humor::Parado);
                t.translation = Vec3::new(casa.x, 0.0, casa.y);
            }
            continue;
        }
        if d > 90.0 {
            continue;
        }
        // Pedrada, vidro quebrado, grito: o cão some. Comida no chão: ele vem.
        if let Some(susto) = sustos.iter().find(|s| s.em.xz().distance(pos) < s.raio) {
            (c.humor, c.ate, c.latido, c.petisco, c.medo) = (Humor::Fugindo, agora + 5.0, 0.0, None, susto.em.xz());
        } else if let Some(isca) = iscas.iter().find(|i| i.0.xz().distance(pos) < 18.0).filter(|_| matches!(c.humor, Humor::Vagando | Humor::Parado)) {
            (c.humor, c.alvo, c.petisco) = (Humor::Vagando, isca.0.xz(), Some(isca.0));
        }
        // Gente correndo perto assusta ou atiça, conforme o cão.
        if correndo && d < 5.0 && matches!(c.humor, Humor::Vagando | Humor::Parado) {
            c.humor = if c.sorte.ate(2) == 0 { Humor::Latindo } else { Humor::Fugindo };
            (c.ate, c.medo) = (agora + 5.0, aqui);
        }
        if correndo && d < 0.7 && c.humor != Humor::Fugindo {
            (c.humor, c.ate, c.latido, c.medo) = (Humor::Fugindo, agora + 5.0, 0.0, aqui);
        }
        if c.humor != Humor::Vagando && c.humor != Humor::Parado && agora >= c.ate {
            (c.humor, c.alvo) = (Humor::Vagando, c.casa);
            if c.afagado && d > 40.0 {
                c.casa = pos;
            }
        }
        let (alvo, rapidez) = match c.humor {
            Humor::Parado => {
                if agora >= c.ate {
                    c.alvo = c.casa + Vec2::from_angle(c.sorte.entre(0.0, TAU)) * c.sorte.entre(2.0, 11.0);
                    c.humor = Humor::Vagando;
                }
                (pos, 0.0)
            }
            // Perto, vai a passo; com chão pela frente, no trote leve de quem tem para onde ir.
            Humor::Vagando => (c.alvo, if c.alvo.distance(pos) > 4.0 { 2.0 } else { 1.0 }),
            Humor::Latindo => (aqui + (pos - aqui).normalize_or(Vec2::X) * 2.2, 4.6),
            Humor::Fugindo => (pos + (pos - c.medo).normalize_or(Vec2::X) * 6.0, 5.6),
            Humor::Seguindo => (aqui - frente * 1.3 + frente.perp() * 0.9, (jogador.velocidade.length() + (d - 2.0) * 1.2).clamp(1.0, 5.6)),
        };
        if c.humor != Humor::Parado {
            c.gesto = Gesto::Nada;
        }
        let falta = alvo - pos;
        let distancia = falta.length();
        let mut olhar = if c.humor == Humor::Latindo { aqui - pos } else { falta };
        // Chegando, freia; saindo, pega velocidade. Quem segue não se incomoda com meio metro.
        let folga = if c.humor == Humor::Seguindo && c.veloz < 0.1 { 1.0 } else { 0.25 };
        let quer = if distancia > folga { rapidez.min(0.35 + distancia * 2.5) } else { 0.0 };
        c.veloz += (quer - c.veloz).clamp(-14.0 * dt, 7.0 * dt);
        c.quieto = if quer > 0.0 || c.humor == Humor::Latindo { 0.0 } else { c.quieto + dt };
        if distancia > folga && rapidez > 0.0 {
            // Anda para onde aponta: faz a curva em vez de girar no lugar.
            let nariz = (t.rotation * Vec3::NEG_Z).xz().normalize_or(falta / distancia);
            let reto = nariz.dot(falta / distancia);
            let rumo = if distancia < 0.8 { falta / distancia } else { nariz };
            let passo = c.veloz * reto.max(0.15) * dt;
            let novo = colisao.resolver(pos + rumo * passo.min(distancia), 0.25);
            let andou = novo.distance(pos);
            c.fase += andou * 9.0;
            // Parede no caminho: desiste e escolhe outro rumo.
            if andou < passo * 0.3 && c.humor == Humor::Vagando {
                (c.humor, c.ate) = (Humor::Parado, agora + 0.5);
            }
            t.translation = Vec3::new(novo.x, if canil.ativo() { 0.0 } else { c.fase.sin().abs() * 0.05 }, novo.y);
            c.veloz = c.veloz.min(andou / dt + 0.3);
        } else if let Some(petisco) = c.petisco.take().filter(|_| c.humor == Humor::Vagando) {
            // Comeu da mão de alguém: agora anda atrás dele.
            comidos.write(Comeu(petisco));
            (c.humor, c.ate) = (Humor::Seguindo, agora + 150.0);
            sons.write(Som::em("latido", t.translation + Vec3::Y * 0.4, 0.5));
            if !std::mem::replace(&mut c.afagado, true) {
                vida.pesar(1.5);
            }
        } else if c.humor == Humor::Vagando {
            let (gesto, espera) = Gesto::novo(clima.abafo, clima.ar.chuva, &mut c.sorte);
            (c.humor, c.gesto, c.ate) = (Humor::Parado, gesto, agora + espera);
            olhar = Vec2::ZERO;
        }
        let folga = afasta(pos, c.pelagem, &ocupados);
        if folga != Vec2::ZERO {
            let novo = colisao.resolver(t.translation.xz() + folga * 0.9 * dt, 0.25);
            (t.translation.x, t.translation.z) = (novo.x, novo.y);
            c.veloz = c.veloz.max(0.5 * folga.length());
        }
        if c.humor == Humor::Latindo || (c.humor == Humor::Fugindo && c.latido == 0.0) {
            if agora >= c.latido {
                (c.latido, c.latiu) = (agora + c.sorte.entre(0.9, 1.6), agora);
                sons.write(Som::em("latido", t.translation + Vec3::Y * 0.4, 1.3));
            }
        }
        if olhar.length_squared() > 1e-4 {
            let salto = if c.humor == Humor::Latindo && !canil.ativo() { ((agora * 9.0).sin() * 0.12).max(0.0) } else { 0.0 };
            let giro = Quat::from_rotation_y(f32::atan2(-olhar.x, -olhar.y)) * Quat::from_rotation_x(salto);
            t.rotation = t.rotation.slerp(giro, (8.0 * dt).min(1.0));
        }
        let de_frente = (pos - aqui).normalize_or_zero().dot(frente) > 0.5;
        if d < 2.2 && de_frente && dicas.e.is_none() && fim.0.is_none() && matches!(c.humor, Humor::Vagando | Humor::Parado | Humor::Seguindo) {
            dicas.e = Some(if c.humor == Humor::Seguindo { "Mandar o cão embora".into() } else { "Afagar o cão".into() });
            if intencao.interagir {
                intencao.interagir = false;
                if c.humor == Humor::Seguindo {
                    (c.humor, c.casa, c.alvo) = (Humor::Vagando, pos, pos);
                } else {
                    (c.humor, c.ate) = (Humor::Seguindo, agora + 120.0);
                    sons.write(Som::em("latido", t.translation + Vec3::Y * 0.4, 0.5));
                    // Um bicho que não pede nada em troca: alivia, mas só da primeira vez.
                    if !std::mem::replace(&mut c.afagado, true) {
                        vida.pesar(1.0);
                    }
                }
            }
        }
    }
}

/// Para onde um cão se afasta de quem está em cima dele; no máximo 1. `eu` é o número
/// dele na lista: não conta, e diz para que lado sai se outro estiver exatamente no mesmo ponto.
fn afasta(pos: Vec2, eu: usize, ocupados: &[(Vec2, f32, usize)]) -> Vec2 {
    let soma: Vec2 = ocupados
        .iter()
        .filter(|(o, raio, quem)| *quem != eu && o.distance_squared(pos) < raio * raio)
        .map(|(o, raio, _)| (pos - *o).normalize_or(Vec2::from_angle(eu as f32 * 2.4)) * (1.0 - o.distance(pos) / raio))
        .sum();
    (soma * 2.0).clamp_length_max(1.0)
}

fn revoar(
    tempo: Res<Time>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    elenco: Res<Elenco>,
    jogador: Single<(&Jogador, &Transform)>,
    mut fauna: ResMut<Fauna>,
    mut pombos: Query<(&mut Pombo, &mut Transform, &mut Mesh3d), Without<Jogador>>,
    mut sons: MessageWriter<Som>,
    mut sustos: MessageReader<Susto>,
    mut iscas: MessageReader<Isca>,
    mut sorte: Local<Option<Sorte>>,
) {
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(88));
    let (dt, agora) = (tempo.delta_secs(), tempo.elapsed_secs());
    let sustos: Vec<Susto> = sustos.read().copied().collect();
    let iscas: Vec<Isca> = iscas.read().copied().collect();
    let (jogador, eu) = *jogador;
    let aqui = eu.translation.xz();
    let susto = if jogador.velocidade.length() > ENCONTRAO { 8.0 } else { 3.6 };
    for bando in &mut fauna.bandos {
        match &mut bando.voo {
            Some((_, falta)) => {
                *falta -= dt / 3.6;
                if *falta <= 0.0 {
                    bando.voo = None;
                }
            }
            None => {
                let d = bando.centro.distance(aqui);
                let novo = if d > LONGE {
                    canto_de_rua(&mapa, &colisao, aqui, PERTO, sorte)
                } else if let Some(isca) = iscas.iter().find(|i| i.0.xz().distance(bando.centro) < 30.0).filter(|_| d > susto + 2.0) {
                    // Migalha no chão: o bando inteiro desce em cima.
                    Some(isca.0.xz())
                } else if d < susto || sustos.iter().any(|s| s.em.xz().distance(bando.centro) < s.raio + 3.0) {
                    sons.write(Som::em("pombos", Vec3::new(bando.centro.x, 1.0, bando.centro.y), 1.4));
                    canto_de_rua(&mapa, &colisao, bando.centro, 25.0, sorte).filter(|p| p.distance(bando.centro) < 90.0)
                } else {
                    None
                };
                if let Some(novo) = novo {
                    // Longe demais ninguém vê o voo: o bando só muda de lugar.
                    bando.voo = (d <= LONGE).then_some((bando.centro, 1.0));
                    bando.centro = novo;
                }
            }
        }
    }
    for (mut p, mut t, mut malha) in &mut pombos {
        let bando = &fauna.bandos[p.bando];
        let pouso = bando.centro + p.lugar;
        match bando.voo {
            Some((de, falta)) => {
                let s = 1.0 - falta;
                // Sobe em leque, cada pombo com seu atraso, e desce no lugar novo.
                let s = ((s * 1.15 - 0.15 * (p.fase / TAU)).clamp(0.0, 1.0) * std::f32::consts::PI * 0.5).sin();
                let chao = (de + p.lugar).lerp(pouso, s);
                let alto = (s * std::f32::consts::PI).sin() * (6.0 + 2.5 * p.fase.sin());
                let antes = t.translation;
                t.translation = Vec3::new(chao.x, alto, chao.y);
                let rumo = t.translation - antes;
                if rumo.xz().length_squared() > 1e-6 {
                    t.rotation = Quat::from_rotation_y(f32::atan2(-rumo.x, -rumo.z));
                }
                let bate = &elenco.pombo[1 + ((agora * 9.0 + p.fase) as usize % 2)];
                if alto > 0.05 && malha.0 != *bate {
                    malha.0 = bate.clone();
                }
            }
            None => {
                if malha.0 != elenco.pombo[0] {
                    malha.0 = elenco.pombo[0].clone();
                    t.translation = Vec3::new(pouso.x, 0.0, pouso.y);
                }
                // Ciscando: um passinho de vez em quando.
                if ((agora * 0.7 + p.fase).sin() > 0.93) && t.translation.xz().distance_squared(aqui) < 60.0 * 60.0 {
                    t.rotation = Quat::from_rotation_y(p.fase + agora * 0.5);
                    let passo = t.rotation * Vec3::NEG_Z * 0.25 * dt;
                    t.translation += passo;
                    p.lugar += passo.xz();
                }
            }
        }
    }
}

fn saltar(
    tempo: Res<Time>,
    colisao: Res<Colisao>,
    fauna: Res<Fauna>,
    jogador: Single<(&Jogador, &Transform)>,
    mut lebres: Query<(&mut Lebre, &mut Transform), Without<Jogador>>,
) {
    let (dt, agora) = (tempo.delta_secs(), tempo.elapsed_secs());
    let (jogador, eu) = *jogador;
    let aqui = eu.translation.xz();
    // Quem anda devagar chega mais perto antes de ser notado.
    let faro = if jogador.velocidade.length() < 1.6 { 7.0 } else { 14.0 };
    for (mut l, mut t) in &mut lebres {
        let pos = t.translation.xz();
        let d = pos.distance(aqui);
        if d > 150.0 || t.translation.y < -100.0 {
            // Reaparece numa toca próxima, se o jogador estiver no mato.
            let toca = (!fauna.tocas.is_empty()).then(|| fauna.tocas[l.sorte.ate(fauna.tocas.len())]).filter(|p| (30.0..140.0).contains(&p.distance(aqui)));
            match toca {
                Some(toca) => t.translation = Vec3::new(toca.x + 1.5, 0.0, toca.y + 1.0),
                None => t.translation.y = -200.0,
            }
            continue;
        }
        if d < faro && l.fuga <= 0.0 {
            l.fuga = 4.0;
            l.rumo = (pos - aqui).normalize_or(Vec2::X);
        }
        if l.fuga > 0.0 {
            l.fuga -= dt;
            // Corre em zigue-zague, como lebre perseguida.
            let rumo = (l.rumo + l.rumo.perp() * (agora * 3.0 + l.fase).sin() * 0.8).normalize();
            let novo = colisao.resolver(pos + rumo * 7.0 * dt, 0.2);
            l.fase += dt * 14.0;
            t.translation = Vec3::new(novo.x, l.fase.sin().abs() * 0.22, novo.y);
            t.rotation = Quat::from_rotation_y(f32::atan2(-rumo.x, -rumo.y));
        } else {
            t.translation.y = 0.0;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn caes_no_mesmo_ponto_se_separam() {
        let mut onde = [Vec2::ZERO, Vec2::ZERO, Vec2::new(0.1, 0.0)];
        for _ in 0..180 {
            let lista: Vec<_> = onde.iter().enumerate().map(|(i, p)| (*p, 0.75, i)).collect();
            for (i, p) in onde.iter_mut().enumerate() {
                *p += afasta(*p, i, &lista) * 0.9 / 60.0;
            }
        }
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            assert!(onde[a].distance(onde[b]) > 0.6, "{onde:?}");
        }
        // Sozinho, fica onde está.
        assert_eq!(afasta(Vec2::ONE, 0, &[(Vec2::ONE, 0.75, 0)]), Vec2::ZERO);
    }
}
