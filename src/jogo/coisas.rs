//! As coisas soltas da cidade: o que está à venda nas bancas e o que rola pela sarjeta.
//! O jogador pega, compra, furta, come, guarda no bolso e atira; o que voa acerta gente,
//! quebra, afunda no canal ou fica onde caiu.

use std::{
    collections::{HashMap, HashSet},
    f32::consts::{FRAC_PI_2, TAU},
};

use bevy::{camera::visibility::VisibilityRange, ecs::system::SystemParam, light::NotShadowCaster, prelude::*};

use crate::{
    mundo::cidade::Materiais,
    interface::entrada::{Acao, Intencao},
    jogo::eu::{Gesto, Item, Itens, Maos},
    jogo::eventos::Historia,
    povo::falas::Falas,
    jogo::jogador::Jogador,
    mundo::mapa::{Colisao, Mapa, Sorte},
    mundo::marcos::Postos,
    povo::multidao::{Estado, Pessoa},
    jogo::vida::{ALTURA_DA_BOCA, Comeu, Dicas, dinheiro, Fala, Fase, Fim, Flagrante, Isca, Som, Susto, Vida},
};

/// Até onde a mão chega, a partir dos olhos.
const ALCANCE: f32 = 2.3;
const GRAVIDADE: f32 = 9.8;
/// Lado do quadrado em que se semeia o que há pela sarjeta.
const QUADRA: f32 = 48.0;
/// O que cabe nos bolsos do casaco.
pub const BOLSOS: usize = 4;
/// Fundo do canal, onde some o que cai na água.
const FUNDO: f32 = -1.6;

#[derive(Component)]
pub struct Coisa {
    pub item: Item,
    vel: Vec3,
    voando: bool,
    quiques: u8,
    /// Banca a que pertence enquanto não for paga, e o seu lugar nela.
    banca: Option<(u32, u8)>,
    /// Semeada na sarjeta: de que quadra e qual delas.
    semente: Option<(IVec2, u8)>,
    /// Saiu da mão do jogador: se acerta alguém, a culpa é dele.
    atirada: bool,
}

impl Coisa {
    fn parada(item: Item) -> Self {
        Self { item, vel: Vec3::ZERO, voando: false, quiques: 0, banca: None, semente: None, atirada: false }
    }
}

#[derive(Resource, Default)]
struct Soltas {
    quadras: HashMap<IVec2, Vec<Entity>>,
    /// O que já foi apanhado da sarjeta não volta nesta vida.
    colhidas: HashSet<(IVec2, u8)>,
    /// Lugares vazios nas bancas: quando repor, banca e lugar.
    repor: Vec<(f32, u32, u8)>,
    /// O que a mão foi buscar, quando chega lá, e se é furto.
    pegando: Option<(Entity, f32, bool)>,
    /// Instante em que a mão solta o que atira.
    lance: Option<f32>,
    /// Instante em que a comida acaba.
    comendo: Option<f32>,
    /// Instante em que o golpe chega.
    golpe: Option<f32>,
}

/// Os recados que uma coisa manda ao resto do jogo: som, fala, susto, flagrante e isca.
#[derive(SystemParam)]
struct Recados<'w> {
    sons: MessageWriter<'w, Som>,
    falar: MessageWriter<'w, Fala>,
    flagrantes: MessageWriter<'w, Flagrante>,
    sustos: MessageWriter<'w, Susto>,
    iscas: MessageWriter<'w, Isca>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Soltas>()
        .add_systems(PostStartup, abastecer)
        .add_systems(Update, (semear, repor, mirar, colher, manejar, voar).chain().in_set(Fase::Coisas))
        .add_systems(Update, sumir.after(Fase::Bichos));
}

/// O cão chegou primeiro: a comida que estava ali não está mais.
fn sumir(mut commands: Commands, mut comidos: MessageReader<Comeu>, coisas: Query<(Entity, &Coisa, &Transform)>) {
    for comido in comidos.read() {
        let perto = coisas
            .iter()
            .filter(|(_, c, t)| !c.voando && c.banca.is_none() && c.item.sustento().is_some() && t.translation.distance_squared(comido.0) < 1.0)
            .min_by(|a, b| a.2.translation.distance_squared(comido.0).total_cmp(&b.2.translation.distance_squared(comido.0)));
        if let Some((e, ..)) = perto {
            commands.entity(e).despawn();
        }
    }
}

/// O que cada banca põe à mostra, pelo que o feirante dela vende.
fn genero(banca: u32, vaga: u8) -> Item {
    match (banca % 3, vaga) {
        (_, 2) if banca % 2 == 0 => Item::Repolho,
        (0, _) => Item::Pao,
        (1, _) => Item::Maca,
        _ => Item::Peixe,
    }
}

fn vaga_na_banca(lugar: Vec2, frente: Vec2, vaga: u8, item: Item) -> Vec3 {
    // A mesa fica a um passo do feirante; a beira da frente é do freguês.
    let p = lugar + frente * 1.25 + frente.perp() * (vaga as f32 - 1.0) * 1.2;
    Vec3::new(p.x, 0.89 + item.assento(), p.y)
}

fn por(commands: &mut Commands, itens: &Itens, materiais: &Materiais, coisa: Coisa, em: Vec3, giro: f32) -> Entity {
    let deitada = match coisa.item {
        Item::Garrafa | Item::Machado => Quat::from_rotation_x(FRAC_PI_2),
        _ => Quat::IDENTITY,
    };
    commands
        .spawn((
            Mesh3d(itens.malha(coisa.item)),
            MeshMaterial3d(materiais.liso.clone()),
            Transform::from_translation(em).with_rotation(Quat::from_rotation_y(giro) * deitada),
            VisibilityRange::abrupt(0.0, 60.0),
            NotShadowCaster,
            coisa,
        ))
        .id()
}

fn abastecer(mut commands: Commands, postos: Res<Postos>, itens: Res<Itens>, materiais: Res<Materiais>) {
    for (k, &(lugar, frente)) in postos.0.iter().enumerate() {
        debug!("banca {k} em {lugar}, de frente para {frente}");
        for vaga in 0..3 {
            let item = genero(k as u32, vaga);
            let coisa = Coisa { banca: Some((k as u32, vaga)), ..Coisa::parada(item) };
            por(&mut commands, &itens, &materiais, coisa, vaga_na_banca(lugar, frente, vaga, item), k as f32 * 1.3 + vaga as f32);
        }
    }
}

/// O que há numa quadra: pedras soltas do calçamento, garrafas, uma moeda perdida.
fn sarjeta(mapa: &Mapa, colisao: &Colisao, quadra: IVec2) -> Vec<(u8, Item, Vec2, f32)> {
    let mut sorte = Sorte::nova((quadra.x as i64 * 73_856_093 ^ quadra.y as i64 * 19_349_663) as u64 ^ 0x5eed);
    let canto = quadra.as_vec2() * QUADRA;
    (0..5u8)
        .filter_map(|n| {
            let p = canto + Vec2::new(sorte.entre(0.0, QUADRA), sorte.entre(0.0, QUADRA));
            let (qual, giro) = (sorte.ate(100), sorte.entre(0.0, TAU));
            let item = if qual < 55 { Item::Pedra } else if qual < 88 { Item::Garrafa } else { Item::Moeda };
            let (rua, _) = mapa.rua_perto(p);
            ((2.0..6.0).contains(&rua) && colisao.livre(p, 0.4) && !mapa.na_agua(p)).then_some((n, item, p, giro))
        })
        .collect()
}

fn semear(
    mut commands: Commands,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    itens: Res<Itens>,
    materiais: Res<Materiais>,
    jogador: Single<&Transform, With<Jogador>>,
    mut soltas: ResMut<Soltas>,
    coisas: Query<(Entity, &Coisa, &Transform)>,
) {
    let aqui = jogador.translation.xz();
    let centro = (aqui / QUADRA).floor().as_ivec2();
    for dx in -1..=1 {
        for dz in -1..=1 {
            let quadra = centro + IVec2::new(dx, dz);
            if soltas.quadras.contains_key(&quadra) {
                continue;
            }
            let novas = sarjeta(&mapa, &colisao, quadra)
                .into_iter()
                .filter(|(n, ..)| !soltas.colhidas.contains(&(quadra, *n)))
                .map(|(n, item, p, giro)| {
                    let coisa = Coisa { semente: Some((quadra, n)), ..Coisa::parada(item) };
                    por(&mut commands, &itens, &materiais, coisa, Vec3::new(p.x, item.assento(), p.y), giro)
                })
                .collect();
            soltas.quadras.insert(quadra, novas);
        }
    }
    // Longe do jogador a sarjeta se desfaz; o que ele mexeu fica onde está por mais tempo.
    soltas.quadras.retain(|quadra, coisas_da_quadra| {
        let perto = (*quadra - centro).abs().max_element() <= 3;
        if !perto {
            for &e in coisas_da_quadra.iter() {
                if coisas.get(e).is_ok_and(|(_, c, _)| c.semente.is_some()) {
                    commands.entity(e).despawn();
                }
            }
        }
        perto
    });
    for (e, coisa, t) in &coisas {
        if coisa.semente.is_none() && coisa.banca.is_none() && !coisa.voando && t.translation.xz().distance_squared(aqui) > 160.0 * 160.0 {
            commands.entity(e).despawn();
        }
    }
}

fn repor(
    mut commands: Commands,
    tempo: Res<Time>,
    postos: Res<Postos>,
    itens: Res<Itens>,
    materiais: Res<Materiais>,
    jogador: Single<&Transform, With<Jogador>>,
    mut soltas: ResMut<Soltas>,
) {
    let agora = tempo.elapsed_secs();
    let aqui = jogador.translation.xz();
    soltas.repor.retain(|&(quando, banca, vaga)| {
        let (lugar, frente) = postos.0[banca as usize];
        // O feirante só arruma a banca quando o freguês já foi embora.
        if agora < quando || lugar.distance_squared(aqui) < 36.0 {
            return true;
        }
        let item = genero(banca, vaga);
        let coisa = Coisa { banca: Some((banca, vaga)), ..Coisa::parada(item) };
        por(&mut commands, &itens, &materiais, coisa, vaga_na_banca(lugar, frente, vaga, item), agora);
        false
    });
}

/// A coisa parada para a qual o jogador olha, ao alcance da mão.
fn na_mira<'a>(olho: Vec3, rumo: Vec3, coisas: impl Iterator<Item = (Entity, &'a Coisa, &'a Transform)>) -> Option<(Entity, &'a Coisa, Vec3)> {
    coisas
        .filter(|(_, c, _)| !c.voando)
        .filter_map(|(e, c, t)| {
            let ate = t.translation - olho;
            let ao_longo = ate.dot(rumo);
            let desvio = (ate - rumo * ao_longo).length();
            ((0.25..ALCANCE).contains(&ao_longo) && desvio < 0.16 + 0.07 * ao_longo).then_some((desvio / ao_longo, e, c, t.translation))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e, c, p)| (e, c, p))
}

fn mirar(
    tempo: Res<Time>,
    fim: Res<Fim>,
    mut intencao: ResMut<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut vida: ResMut<Vida>,
    mut maos: ResMut<Maos>,
    mut soltas: ResMut<Soltas>,
    mut historia: ResMut<Historia>,
    jogador: Single<&Transform, With<Jogador>>,
    coisas: Query<(Entity, &Coisa, &Transform)>,
    mut sons: MessageWriter<Som>,
) {
    let agora = tempo.elapsed_secs();
    if fim.0.is_some() || maos.ocupadas(agora) || soltas.pegando.is_some() || dicas.e.is_some() {
        return;
    }
    let Some((entidade, coisa, onde)) = na_mira(jogador.translation, *jogador.forward(), coisas.iter()) else { return };
    let nome = coisa.item.nome();
    let furto = match coisa.banca {
        Some(_) => {
            dicas.e = Some(format!("Comprar {nome} ({})", dinheiro(coisa.item.preco())));
            dicas.q = Some(format!("Furtar {nome}"));
            if intencao.interagir && !vida.pagar(coisa.item.preco()) {
                intencao.interagir = false;
                historia.pensamentos.push_back("Não tenho nem isso no bolso.".into());
                return;
            }
            if intencao.interagir {
                sons.write(Som::aqui("moedas", 0.6));
            }
            intencao.alternativa
        }
        None => {
            dicas.e = Some(format!("{} {nome}", if coisa.item == Item::Moeda { "Apanhar" } else { "Pegar" }));
            false
        }
    };
    if !(intencao.interagir || furto) {
        return;
    }
    (intencao.interagir, intencao.alternativa) = (false, false);
    maos.gesticular(Gesto::Pegar(onde), agora);
    soltas.pegando = Some((entidade, agora + 0.26, furto));
}

/// Põe no bolso; devolve `false` quando não cabe.
fn embolsar(maos: &mut Maos, vida: &mut Vida, item: Item) -> bool {
    match item {
        Item::Pao => vida.paes += 1,
        Item::Peixe => vida.peixes += 1,
        Item::Moeda => vida.copeques += 1,
        _ if maos.bolso.len() < BOLSOS => maos.bolso.push(item),
        _ => return false,
    }
    true
}

/// A mão chegou: a coisa sai do mundo e passa a ser do jogador.
fn colher(
    mut commands: Commands,
    tempo: Res<Time>,
    falas: Res<Falas>,
    itens: Res<Itens>,
    materiais: Res<Materiais>,
    mut vida: ResMut<Vida>,
    mut maos: ResMut<Maos>,
    mut soltas: ResMut<Soltas>,
    mut historia: ResMut<Historia>,
    jogador: Single<&Transform, With<Jogador>>,
    coisas: Query<(&Coisa, &Transform)>,
    mut gente: Query<(&mut Pessoa, &Transform), Without<Jogador>>,
    mut recados: Recados,
    mut sorte: Local<Option<Sorte>>,
) {
    let Recados { sons, falar, flagrantes, .. } = &mut recados;
    let agora = tempo.elapsed_secs();
    let Some((entidade, _, furto)) = soltas.pegando.filter(|&(_, quando, _)| agora >= quando) else { return };
    soltas.pegando = None;
    let Ok((coisa, onde)) = coisas.get(entidade) else { return };
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(vida.vida_numero as u64 * 31 + 7));
    let aqui = jogador.translation.xz();
    commands.entity(entidade).despawn();
    if let Some(semente) = coisa.semente {
        soltas.colhidas.insert(semente);
    }
    if let Some((banca, vaga)) = coisa.banca {
        soltas.repor.push((agora + 45.0, banca, vaga));
        if furto {
            // O feirante está de frente para a banca: quase sempre vê.
            let dono = gente.iter_mut().find(|(p, _)| p.base == Estado::Posto && p.de == banca);
            match dono {
                Some((mut p, t)) if sorte.ate(100) < 72 => {
                    falar.write(p.diz(t.translation, Falas::uma(&falas.ladrao, sorte)));
                    sons.write(Som::em(if p.tipo.mulher() { "ai_m" } else { "grito_h" }, t.translation + Vec3::Y * 1.5, 1.0));
                    p.gesto = agora + 3.0;
                    p.reagir(Estado::Atendendo, agora + 5.0, aqui);
                    flagrantes.write(Flagrante { em: aqui, gravidade: 14.0 });
                    vida.pesar(-2.5);
                }
                _ => {
                    vida.pesar(-1.0);
                    historia.pensamentos.push_back("Ninguém viu. E daí? Eu vi.".into());
                }
            }
        }
    }
    if coisa.item == Item::Moeda {
        vida.copeques += 1;
        sons.write(Som::aqui("moedas", 0.5));
        return;
    }
    if let Some(antes) = maos.segura.replace(coisa.item) {
        if !embolsar(&mut maos, &mut vida, antes) {
            // Bolsos cheios: o que estava na mão fica no lugar do que se pegou.
            por(&mut commands, &itens, &materiais, Coisa::parada(antes), onde.translation.with_y(antes.assento().max(onde.translation.y - coisa.item.assento() + antes.assento())), agora);
        }
    }
}

/// O que se faz com o que está na mão: usar, atirar, guardar, tirar do bolso.
fn manejar(
    mut commands: Commands,
    tempo: Res<Time>,
    fim: Res<Fim>,
    itens: Res<Itens>,
    materiais: Res<Materiais>,
    falas: Res<Falas>,
    intencao: Res<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut vida: ResMut<Vida>,
    mut maos: ResMut<Maos>,
    mut soltas: ResMut<Soltas>,
    mut historia: ResMut<Historia>,
    jogador: Single<(&Jogador, &Transform)>,
    mut gente: Query<(&mut Pessoa, &Transform), Without<Jogador>>,
    mut recados: Recados,
    mut sorte: Local<Option<Sorte>>,
) {
    if fim.0.is_some() {
        return;
    }
    let Recados { sons, falar, flagrantes, sustos, .. } = &mut recados;
    let agora = tempo.elapsed_secs();
    let (jogador, olhos) = *jogador;
    let (olho, rumo) = (olhos.translation, *olhos.forward());
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(77));

    // O que estava marcado para acontecer.
    if soltas.lance.is_some_and(|quando| agora >= quando) {
        soltas.lance = None;
        if let Some(item) = maos.segura.take() {
            let forca = match item {
                Item::Maca | Item::Pedra | Item::Moeda => 13.0,
                Item::Garrafa | Item::Pao | Item::Peixe => 10.0,
                Item::Repolho | Item::Machado => 7.5,
            };
            let de = olho + rumo * 0.45 + *olhos.right() * 0.18 - Vec3::Y * 0.06;
            let vel = (rumo + Vec3::Y * 0.16).normalize() * forca + Vec3::new(jogador.velocidade.x, 0.0, jogador.velocidade.y);
            let coisa = Coisa { vel, voando: true, atirada: true, ..Coisa::parada(item) };
            por(&mut commands, &itens, &materiais, coisa, de, agora);
        }
    }
    if soltas.comendo.is_some_and(|quando| agora >= quando) {
        soltas.comendo = None;
        if let Some(sustento) = maos.segura.and_then(Item::sustento) {
            maos.segura = None;
            vida.fome = (vida.fome - sustento).max(0.0);
        }
    }
    if soltas.golpe.is_some_and(|quando| agora >= quando) {
        soltas.golpe = None;
        let frente = rumo.xz().normalize_or(Vec2::NEG_Y);
        let aqui = olho.xz();
        let atingido = gente
            .iter_mut()
            .filter(|(p, _)| !p.recolhido)
            .map(|(p, t)| (t.translation.xz() - aqui, p, t))
            .filter(|(ate, ..)| ate.length() < 1.7 && ate.normalize_or_zero().dot(frente) > 0.6)
            .min_by(|a, b| a.0.length().total_cmp(&b.0.length()));
        sustos.write(Susto { em: olho, raio: 14.0 });
        if let Some((_, mut p, t)) = atingido {
            p.derrubar(frente * 4.2, agora, 1.6, aqui);
            p.depois = Estado::Fugindo;
            sons.write(Som::em(p.tipo.grito(), t.translation + Vec3::Y * 1.5, 1.4));
            falar.write(p.diz(t.translation, Falas::uma(&falas.socorro, sorte)));
            flagrantes.write(Flagrante { em: aqui, gravidade: 45.0 });
            vida.pesar(-12.0);
        }
    }

    if maos.ocupadas(agora) || soltas.pegando.is_some() {
        return;
    }
    let Some(item) = maos.segura else {
        if intencao.guardar {
            // Tira do bolso a próxima coisa.
            let tirado = maos.bolso.pop().or_else(|| {
                if vida.paes > 0 {
                    vida.paes -= 1;
                    Some(Item::Pao)
                } else if vida.peixes > 0 {
                    vida.peixes -= 1;
                    Some(Item::Peixe)
                } else {
                    None
                }
            });
            match tirado {
                Some(item) => maos.segura = Some(item),
                None => historia.pensamentos.push_back("Bolsos vazios. Como sempre.".into()),
            }
        }
        return;
    };

    let botoes = (intencao.rotulo(Acao::Usar), intencao.rotulo(Acao::Atirar), intencao.rotulo(Acao::Guardar));
    let uso = match item {
        _ if item.sustento().is_some() => "comer",
        Item::Machado => "golpear",
        _ => "atirar",
    };
    dicas.mao = Some(if uso == "atirar" {
        format!("Na mão: {}  ·  [{}] atirar  ·  [{}] guardar", item.nome(), botoes.1, botoes.2)
    } else {
        format!("Na mão: {}  ·  [{}] {uso}  ·  [{}] atirar  ·  [{}] guardar", item.nome(), botoes.0, botoes.1, botoes.2)
    });

    if intencao.guardar {
        if embolsar(&mut maos, &mut vida, item) {
            maos.segura = None;
        } else {
            // Não cabe: larga aos pés.
            maos.segura = None;
            let pe = olho.xz() + rumo.xz().normalize_or(Vec2::NEG_Y) * 0.5;
            por(&mut commands, &itens, &materiais, Coisa::parada(item), Vec3::new(pe.x, item.assento(), pe.y), agora);
        }
    } else if intencao.usar && item.sustento().is_some() {
        maos.gesticular(Gesto::Comer, agora);
        soltas.comendo = Some(agora + 1.05);
        sons.write(Som::aqui("mordida", 0.7));
    } else if intencao.usar && item == Item::Machado {
        maos.gesticular(Gesto::Golpe, agora);
        soltas.golpe = Some(agora + 0.24);
    } else if intencao.usar || intencao.atirar {
        maos.gesticular(Gesto::Atirar, agora);
        soltas.lance = Some(agora + 0.29);
    }
}

/// O que foi atirado voa, quica, acerta gente, quebra ou afunda.
fn voar(
    mut commands: Commands,
    tempo: Res<Time>,
    mapa: Res<Mapa>,
    colisao: Res<Colisao>,
    falas: Res<Falas>,
    mut vida: ResMut<Vida>,
    mut coisas: Query<(Entity, &mut Coisa, &mut Transform), Without<Pessoa>>,
    mut gente: Query<(&mut Pessoa, &Transform), Without<Jogador>>,
    jogador: Single<&Transform, (With<Jogador>, Without<Coisa>)>,
    mut recados: Recados,
    mut sorte: Local<Option<Sorte>>,
) {
    let Recados { sons, falar, flagrantes, sustos, iscas } = &mut recados;
    let (dt, agora) = (tempo.delta_secs().min(0.05), tempo.elapsed_secs());
    if dt == 0.0 {
        return;
    }
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(404));
    let aqui = jogador.translation.xz();
    for (entidade, mut coisa, mut t) in &mut coisas {
        if !coisa.voando {
            continue;
        }
        let item = coisa.item;
        coisa.vel.y -= GRAVIDADE * dt;
        let de = t.translation;
        let mut para = de + coisa.vel * dt;
        let rapidez = coisa.vel.length();
        t.rotate_local_x(rapidez * 1.4 * dt);

        // Paredes dos prédios.
        let passo = (para - de).xz();
        if let Some(bate) = colisao.raio_parede(de.xz(), passo.normalize_or_zero(), passo.length() + 0.08).filter(|_| passo.length_squared() > 1e-8) {
            let volta = passo.normalize() * 0.08;
            para = Vec3::new(bate.x - volta.x, para.y, bate.y - volta.y);
            if item == Item::Garrafa && rapidez > 5.0 {
                sons.write(Som::em("vidro", para, 1.2));
                sustos.write(Susto { em: para, raio: 9.0 });
                commands.entity(entidade).despawn();
                continue;
            }
            sons.write(Som::em("baque", para, (rapidez / 10.0).min(1.0)));
            (coisa.vel.x, coisa.vel.z) = (-coisa.vel.x * 0.25, -coisa.vel.z * 0.25);
        }

        // Gente no caminho.
        if coisa.atirada && rapidez > 3.0 && (0.1..1.9).contains(&para.y) {
            let acertou = gente.iter_mut().find(|(p, alguem)| !p.recolhido && alguem.translation.xz().distance_squared(para.xz()) < 0.36 * 0.36);
            if let Some((mut p, alguem)) = acertou {
                coisa.atirada = false;
                let (pes, cabeca) = (alguem.translation, alguem.translation + Vec3::Y * ALTURA_DA_BOCA);
                match item {
                    Item::Moeda => {
                        falar.write(p.diz(pes, Falas::uma(&falas.esmola, sorte)));
                        p.gesto = agora + 2.5;
                        p.reagir(Estado::Atendendo, agora + 3.0, aqui);
                    }
                    _ if item.sustento().is_some() || item == Item::Repolho => {
                        falar.write(p.diz(pes, Falas::uma(&falas.esbarrao[&p.tipo], sorte)));
                        p.reagir(Estado::Atendendo, agora + 2.5, aqui);
                        flagrantes.write(Flagrante { em: aqui, gravidade: 3.0 });
                    }
                    _ => {
                        p.derrubar(coisa.vel.xz().normalize_or_zero() * 3.0, agora, 1.2, aqui);
                        if p.tipo != crate::povo::gente::Tipo::Operario && p.tipo != crate::povo::gente::Tipo::Guarda {
                            p.depois = Estado::Fugindo;
                        }
                        sons.write(Som::em(p.tipo.grito(), cabeca, 1.2));
                        falar.write(p.diz(pes, Falas::uma(&falas.empurrao[&p.tipo], sorte)));
                        flagrantes.write(Flagrante { em: aqui, gravidade: 26.0 });
                        sustos.write(Susto { em: para, raio: 10.0 });
                        vida.pesar(-6.0);
                    }
                }
                if item == Item::Garrafa {
                    sons.write(Som::em("vidro", para, 1.2));
                    commands.entity(entidade).despawn();
                    continue;
                }
                coisa.vel = Vec3::new(-coisa.vel.x * 0.15, coisa.vel.y.min(0.0), -coisa.vel.z * 0.15);
            }
        }

        // Chão, ou a água do canal.
        let na_agua = mapa.na_agua(para.xz());
        let chao = if na_agua { FUNDO } else { item.assento() };
        if para.y <= chao {
            para.y = chao;
            if na_agua {
                sons.write(Som::em("mergulho", para.with_y(0.0), 1.0));
                sustos.write(Susto { em: para.with_y(0.0), raio: 5.0 });
                commands.entity(entidade).despawn();
                continue;
            }
            let queda = -coisa.vel.y;
            if item == Item::Garrafa && rapidez > 6.0 {
                sons.write(Som::em("vidro", para, 1.2));
                sustos.write(Susto { em: para, raio: 9.0 });
                commands.entity(entidade).despawn();
                continue;
            }
            if queda > 1.5 {
                sons.write(Som::em(if item == Item::Moeda { "moedas" } else { "baque" }, para, (queda / 8.0).clamp(0.2, 1.0)));
                if coisa.quiques == 0 && matches!(item, Item::Pedra | Item::Machado) {
                    sustos.write(Susto { em: para, raio: 5.0 });
                }
            }
            if queda > 2.0 && coisa.quiques < 2 {
                coisa.quiques += 1;
                coisa.vel = Vec3::new(coisa.vel.x * 0.42, queda * 0.26, coisa.vel.z * 0.42);
            } else {
                (coisa.voando, coisa.vel, coisa.quiques, coisa.atirada) = (false, Vec3::ZERO, 0, false);
                let giro = t.rotation.to_euler(EulerRot::YXZ).0;
                t.rotation = Quat::from_rotation_y(giro) * if matches!(item, Item::Garrafa | Item::Machado) { Quat::from_rotation_x(FRAC_PI_2) } else { Quat::IDENTITY };
                if item.sustento().is_some() {
                    iscas.write(Isca(para));
                }
            }
        }
        t.translation = para;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_mira_escolhe_o_que_esta_na_frente_e_ao_alcance() {
        let coisas = [
            (Entity::from_raw_u32(1).unwrap(), Coisa::parada(Item::Pedra), Transform::from_xyz(0.05, 0.05, -1.5)),
            (Entity::from_raw_u32(2).unwrap(), Coisa::parada(Item::Maca), Transform::from_xyz(0.9, 0.05, -1.5)),
            (Entity::from_raw_u32(3).unwrap(), Coisa::parada(Item::Pao), Transform::from_xyz(0.0, 0.05, -4.0)),
            (Entity::from_raw_u32(4).unwrap(), Coisa { voando: true, ..Coisa::parada(Item::Moeda) }, Transform::from_xyz(0.0, 0.05, -1.0)),
        ];
        let olho = Vec3::new(0.0, 1.68, 0.0);
        let para_o_chao = (Vec3::new(0.0, 0.05, -1.5) - olho).normalize();
        let achou = na_mira(olho, para_o_chao, coisas.iter().map(|(e, c, t)| (*e, c, t)));
        assert_eq!(achou.map(|(_, c, _)| c.item), Some(Item::Pedra));
        // Olhando para o horizonte, nada do chão está na mira.
        assert!(na_mira(olho, Vec3::NEG_Z, coisas.iter().map(|(e, c, t)| (*e, c, t))).is_none());
    }

    #[test]
    fn os_bolsos_tem_fundo() {
        let (mut maos, mut vida) = (Maos::default(), Vida::default());
        for _ in 0..BOLSOS {
            assert!(embolsar(&mut maos, &mut vida, Item::Pedra));
        }
        assert!(!embolsar(&mut maos, &mut vida, Item::Garrafa), "a quinta coisa não cabe");
        // Pão, peixe e moeda têm lugar próprio.
        assert!(embolsar(&mut maos, &mut vida, Item::Pao) && embolsar(&mut maos, &mut vida, Item::Moeda));
        assert_eq!((vida.paes, vida.copeques), (1, Vida::default().copeques + 1));
    }

    #[test]
    fn cada_banca_mostra_o_que_vende() {
        assert_eq!(genero(0, 0), Item::Pao);
        assert_eq!(genero(1, 1), Item::Maca);
        assert_eq!(genero(2, 2), Item::Repolho);
        let a = vaga_na_banca(Vec2::ZERO, Vec2::Y, 0, Item::Maca);
        let b = vaga_na_banca(Vec2::ZERO, Vec2::Y, 2, Item::Maca);
        assert!(a.y > 0.89 && (a.xz().distance(b.xz()) - 2.4).abs() < 1e-4);
    }
}
