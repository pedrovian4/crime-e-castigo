//! O som do jogo, quase todo espacial: vozes, cascos, sinos e música vêm de um ponto da
//! cidade e mudam conforme o jogador anda e vira a cabeça. A trilha incidental é rara.

use std::collections::HashMap;

use bevy::{asset::io::file::FileAssetReader, audio::Volume, prelude::*};

use crate::{
    povo::bichos::Cascos,
    atmosfera::clima::{Clima, Raio},
    config::Config,
    interface::opcoes::Opcoes,
    atmosfera::luz::{Atmosfera, Relogio},
    mundo::mapa::{Mapa, Sorte},
    jogo::vida::{Fala, Som, Vida, Voz},
};

/// Arquivos por nome, sem o número do fim: "passo" reúne passo1, passo2...
/// Uma gravação real em `som/real` substitui a versão sintetizada de mesmo nome.
#[derive(Resource, Default)]
struct Banco(HashMap<String, Vec<Handle<AudioSource>>>);

impl Banco {
    fn um(&self, chave: &str, n: usize) -> Option<Handle<AudioSource>> {
        let lista = self.0.get(chave)?;
        Some(lista[n % lista.len()].clone())
    }
}

pub fn chave(arquivo: &str, achada: bool) -> String {
    let nome = arquivo.trim_end_matches(".ogg");
    if achada {
        // As faixas baixadas se chamam papel_obra: dia_..., noite_..., igreja_...
        return format!("musica_{}", nome.split('_').next().unwrap_or(nome));
    }
    nome.trim_end_matches(|c: char| c.is_ascii_digit()).to_string()
}

/// Fonte fixa na cidade: toca em laço, mas só perto e nas horas certas.
#[derive(Component)]
struct Emissor {
    alcance: f32,
    volume: f32,
    /// É voz de gente: abaixa quando a rua parece parar para ouvir (`paranoia.rs`).
    gente: bool,
    /// Horas em que toca (início, fim); o fim pode passar da meia-noite.
    horas: (f32, f32),
}

#[derive(Component)]
enum Leito {
    Dia,
    Noite,
    Vento,
    Chuva,
    Aguaceiro,
    Ventania,
}

/// Trovões a caminho: o som anda 343 m por segundo, e o raio caiu longe.
#[derive(Resource, Default)]
struct Trovoes(Vec<(f32, f32)>);

#[derive(Component)]
struct Trote(usize);

#[derive(Component)]
struct Efemero;

#[derive(Component)]
struct Musica;

#[derive(Resource)]
struct Maestro {
    proxima: f32,
    sorte: Sorte,
    hora: u32,
    igrejas: Vec<Vec3>,
}

fn espacial(alcance: f32) -> PlaybackSettings {
    PlaybackSettings::DESPAWN.with_spatial(true).with_spatial_scale(bevy::audio::SpatialScale::new(1.0 / alcance))
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Banco>()
        .init_resource::<Trovoes>()
        .add_systems(PostStartup, montar.run_if(|config: Res<Config>| !config.automatico()))
        .add_systems(Update, (efeitos, vozes, emissores, leitos, trotes, maestro, trovoar).run_if(resource_exists::<Maestro>));
}

fn montar(
    mut commands: Commands,
    recursos: Res<AssetServer>,
    mapa: Res<Mapa>,
    mut banco: ResMut<Banco>,
    camera: Single<Entity, With<Camera3d>>,
) {
    let raiz = FileAssetReader::get_base_path().join("assets");
    for (pasta, real, achada) in [("som", false, false), ("som/real", true, false), ("musica", false, false), ("musica/achadas", false, true)] {
        let Ok(entradas) = std::fs::read_dir(raiz.join(pasta)) else { continue };
        let mut nomes: Vec<String> = entradas.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".ogg")).collect();
        nomes.sort();
        let mut novos: HashMap<String, Vec<Handle<AudioSource>>> = HashMap::new();
        for nome in nomes {
            novos.entry(chave(&nome, achada)).or_default().push(recursos.load(format!("{pasta}/{nome}")));
        }
        for (chave, lista) in novos {
            if real {
                banco.0.insert(chave, lista);
            } else {
                banco.0.entry(chave).or_default().extend(lista);
            }
        }
    }
    info!("som: {} grupos de arquivos carregados", banco.0.len());
    commands.entity(*camera).insert(SpatialListener::new(0.4));

    let lugar = |id: &str| mapa.lugar(id).map(|l| Vec3::new(l.alvo.x, 2.0, l.alvo.y));
    let marco = |id: &str| mapa.marcos.get(id).map(|m| Vec3::new(m.centro.x, 3.0, m.centro.y));
    let mut emissor = |chave: &str, variante: usize, em: Option<Vec3>, alcance: f32, volume: f32, horas: (f32, f32)| {
        if let (Some(som), Some(em)) = (banco.um(chave, variante), em) {
            let laco = PlaybackSettings { mode: bevy::audio::PlaybackMode::Loop, paused: true, ..espacial(alcance) };
            commands.spawn((Emissor { alcance, volume, horas, gente: matches!(chave, "multidao" | "taberna") }, AudioPlayer::new(som), laco, Transform::from_translation(em)));
        }
    };
    let feira = lugar("siennaia");
    emissor("multidao", 0, feira, 26.0, 1.0, (6.0, 22.0));
    emissor("realejo", 0, feira.map(|p| p + Vec3::new(34.0, 0.0, 24.0)), 13.0, 0.8, (10.0, 21.5));
    emissor("taberna", 0, lugar("taberna"), 5.0, 1.0, (10.0, 4.0));
    emissor("sanfona", 0, lugar("taberna"), 7.0, 0.7, (17.0, 3.0));
    emissor("musica_povo", 0, lugar("palais"), 9.0, 0.8, (18.0, 2.0));
    emissor("valsa", 0, lugar("aguas_minerais"), 26.0, 0.9, (15.0, 23.5));
    // Coro de ofício: de manhã e nas vésperas.
    emissor("musica_igreja", 0, marco("isaac"), 30.0, 0.9, (17.0, 20.0));
    emissor("coro", 0, marco("salvador"), 16.0, 0.9, (6.0, 10.0));
    emissor("coro", 0, marco("salvador"), 16.0, 0.9, (17.0, 20.0));
    emissor("coro", 0, lugar("cemiterio"), 14.0, 0.8, (8.0, 18.0));
    for id in ["ponte_kokushkin", "canal", "ponte_vozniessienski", "nieva", "tutchkov", "ponte_egito"] {
        emissor("canal", 0, lugar(id).map(|p| p - Vec3::Y * 2.5), 9.0, 0.8, (0.0, 24.0));
    }

    let fundo = PlaybackSettings { mode: bevy::audio::PlaybackMode::Loop, volume: Volume::Linear(0.0), ..default() };
    let leitos = [
        ("cidade", Leito::Dia),
        ("noite", Leito::Noite),
        ("vento", Leito::Vento),
        ("chuva", Leito::Chuva),
        ("chuva_forte", Leito::Aguaceiro),
        ("ventania", Leito::Ventania),
    ];
    for (chave, leito) in leitos {
        if let Some(som) = banco.um(chave, 0) {
            commands.spawn((leito, AudioPlayer::new(som), fundo));
        }
    }
    if let Some(som) = banco.um("cascos", 0) {
        for i in 0..4 {
            let laco = PlaybackSettings { mode: bevy::audio::PlaybackMode::Loop, paused: true, ..espacial(9.0) };
            commands.spawn((Trote(i), AudioPlayer::new(som.clone()), laco, Transform::default()));
        }
    }
    let igrejas = ["salvador", "isaac", "pedro_paulo"].into_iter().filter_map(marco).map(|p| p + Vec3::Y * 30.0).collect();
    commands.insert_resource(Maestro { proxima: 14.0, sorte: Sorte::nova(1865), hora: u32::MAX, igrejas });
}

fn efeitos(mut commands: Commands, banco: Res<Banco>, mut pedidos: MessageReader<Som>, tocando: Query<(), With<Efemero>>, mut vez: Local<usize>) {
    let mut vagas = 24usize.saturating_sub(tocando.iter().count());
    for pedido in pedidos.read() {
        *vez += 1;
        let Some(som) = banco.um(&pedido.nome, *vez) else { continue };
        if vagas == 0 {
            break;
        }
        vagas -= 1;
        let volume = Volume::Linear(pedido.volume.min(1.0));
        match pedido.em {
            // Volume acima de 1 não estoura: vira alcance, e o som chega mais longe.
            Some(em) => commands.spawn((Efemero, AudioPlayer::new(som), espacial(5.0 * pedido.volume.max(1.0)).with_volume(volume), Transform::from_translation(em))),
            None => commands.spawn((Efemero, AudioPlayer::new(som), PlaybackSettings::DESPAWN.with_volume(volume))),
        };
    }
}

fn vozes(mut commands: Commands, banco: Res<Banco>, opcoes: Res<Opcoes>, mut falas: MessageReader<Fala>, tocando: Query<(), With<Efemero>>, mut vez: Local<usize>) {
    let mut vagas = 16usize.saturating_sub(tocando.iter().count());
    for fala in falas.read() {
        *vez += 1;
        // Sem gravação própria, o velho fala grave e devagar e a criança, agudo.
        let (chave, reserva, n, tom) = match fala.voz {
            Voz::Homem(n) => ("fala_h", "fala_h", n as usize, 0.95 + 0.012 * (n % 8) as f32),
            Voz::Mulher(n) => ("fala_m", "fala_m", n as usize, 0.96 + 0.012 * (n % 8) as f32),
            Voz::Velho => ("fala_velho", "fala_h", 0, 1.0),
            Voz::Crianca => ("fala_crianca", "fala_m", 0, 1.0),
        };
        let (som, tom) = match banco.um(chave, n + *vez) {
            Some(som) => (som, tom),
            None => match (banco.um(reserva, n + *vez), fala.voz) {
                (Some(som), Voz::Velho) => (som, 0.86),
                (Some(som), Voz::Crianca) => (som, 1.24),
                (Some(som), _) => (som, tom),
                (None, _) => continue,
            },
        };
        if vagas == 0 {
            break;
        }
        vagas -= 1;
        let (alcance, volume) = if fala.direta { (7.0, 1.0) } else if fala.texto.is_empty() { (4.0, 0.5) } else { (6.0, 0.8) };
        commands.spawn((
            Efemero,
            AudioPlayer::new(som),
            espacial(alcance).with_volume(Volume::Linear(volume * opcoes.vozes)).with_speed(tom),
            Transform::from_translation(fala.em),
        ));
    }
}

fn na_hora(hora: f32, (inicio, fim): (f32, f32)) -> bool {
    if inicio <= fim { (inicio..fim).contains(&hora) } else { hora >= inicio || hora < fim }
}

fn emissores(
    relogio: Res<Relogio>,
    camera: Single<&Transform, With<Camera3d>>,
    paranoia: Res<crate::jogo::paranoia::Paranoia>,
    mut fontes: Query<(&Emissor, &Transform, &mut SpatialAudioSink)>,
) {
    for (emissor, transform, mut saida) in &mut fontes {
        // Fora de hora ou longe demais para se ouvir, a fonte nem decodifica.
        let ouve = na_hora(relogio.hora, emissor.horas) && transform.translation.distance(camera.translation) < emissor.alcance * 7.0;
        if ouve == saida.is_paused() {
            if ouve {
                saida.set_volume(Volume::Linear(emissor.volume));
                saida.play();
            } else {
                saida.pause();
            }
        }
        if ouve && emissor.gente {
            let alvo = emissor.volume * (1.0 - paranoia.abafa);
            if (saida.volume().to_linear() - alvo).abs() > 0.004 {
                saida.set_volume(Volume::Linear(alvo));
            }
        }
    }
}

/// Volume de cada leito de fundo, de 0 a 1, conforme a hora e o tempo que faz.
fn volume_do_leito(leito: &Leito, noite: f32, clima: &Clima) -> f32 {
    let sopro = (clima.ar.vento * clima.rajada).clamp(0.0, 1.2);
    let grossa = ((clima.ar.chuva - 0.55) / 0.35).clamp(0.0, 1.0);
    // A chuva abafa o burburinho da rua.
    let rua = 1.0 - 0.6 * clima.ar.chuva.min(1.0);
    match leito {
        Leito::Dia => 0.55 * (1.0 - noite) * rua,
        Leito::Noite => 0.55 * noite * rua,
        Leito::Vento => 0.05 + 0.45 * sopro.min(1.0),
        // As duas gravações têm o mesmo nível; na rua, o aguaceiro é uns 7 dB mais forte.
        Leito::Chuva => 0.42 * (clima.ar.chuva * 2.2).min(1.0) * (1.0 - 0.5 * grossa),
        Leito::Aguaceiro => 0.95 * grossa,
        Leito::Ventania => 0.6 * ((sopro - 0.55) / 0.4).clamp(0.0, 1.0),
    }
}

fn leitos(tempo: Res<Time>, atmosfera: Res<Atmosfera>, clima: Res<Clima>, opcoes: Res<Opcoes>, paranoia: Res<crate::jogo::paranoia::Paranoia>, mut fundos: Query<(&Leito, &mut AudioSink)>, mut musicas: Query<&mut AudioSink, (With<Musica>, Without<Leito>)>) {
    // A música em curso acompanha o volume das opções.
    for mut saida in &mut musicas {
        if (saida.volume().to_linear() - 0.34 * opcoes.musica).abs() > 0.004 {
            saida.set_volume(Volume::Linear(0.34 * opcoes.musica));
        }
    }
    let passo = (tempo.delta_secs() * 0.5).min(1.0);
    for (leito, mut saida) in &mut fundos {
        // A cidade de dia é feita de gente: é ela que abaixa quando ele para.
        let abafa = if matches!(leito, Leito::Dia) { 1.0 - paranoia.abafa } else { 1.0 };
        // Dentro de casa a cidade fica do outro lado da parede.
        let alvo = volume_do_leito(leito, atmosfera.noite, &clima) * opcoes.ambiente * abafa * (1.0 - 0.85 * atmosfera.dentro) * (1.0 - 0.75 * atmosfera.surdo);
        let atual = saida.volume().to_linear();
        if (alvo - atual).abs() > 0.004 {
            saida.set_volume(Volume::Linear(atual + (alvo - atual) * passo));
        }
        // Laço em silêncio não precisa ser decodificado: a chuva fica parada até chover.
        let calado = alvo < 0.004 && atual < 0.012;
        if calado != saida.is_paused() {
            if calado { saida.pause() } else { saida.play() }
        }
    }
}

/// Volume e gravação do trovão pela distância do raio: de perto estala, de longe ribomba.
fn trovao(distancia: f32) -> (usize, f32) {
    let variante = if distancia < 1200.0 { 0 } else if distancia < 3500.0 { 1 } else { 2 };
    (variante, (1.0 / (1.0 + distancia / 1500.0)).max(0.12))
}

fn trovoar(mut commands: Commands, tempo: Res<Time>, banco: Res<Banco>, mut raios: MessageReader<Raio>, mut fila: ResMut<Trovoes>) {
    let agora = tempo.elapsed_secs();
    fila.0.extend(raios.read().map(|raio| (agora + raio.distancia / 343.0, raio.distancia)));
    fila.0.retain(|&(quando, distancia)| {
        if quando > agora {
            return true;
        }
        let (variante, volume) = trovao(distancia);
        if let Some(som) = banco.um("trovao", variante) {
            commands.spawn((Efemero, AudioPlayer::new(som), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume))));
        }
        false
    });
}

fn trotes(cascos: Res<Cascos>, mut fontes: Query<(&Trote, &mut Transform, &mut SpatialAudioSink)>) {
    for (trote, mut transform, saida) in &mut fontes {
        match cascos.0.get(trote.0) {
            Some(em) => {
                transform.translation = *em;
                if saida.is_paused() {
                    saida.play();
                }
            }
            None if !saida.is_paused() => saida.pause(),
            None => {}
        }
    }
}

/// Sinos na hora cheia e a trilha incidental: uma peça, depois um bom silêncio.
fn maestro(
    mut commands: Commands,
    tempo: Res<Time>,
    banco: Res<Banco>,
    relogio: Res<Relogio>,
    atmosfera: Res<Atmosfera>,
    vida: Res<Vida>,
    opcoes: Res<Opcoes>,
    camera: Single<&Transform, With<Camera3d>>,
    tocando: Query<(), With<Musica>>,
    mut maestro: ResMut<Maestro>,
    mut sons: MessageWriter<Som>,
) {
    let hora = relogio.hora as u32;
    if std::mem::replace(&mut maestro.hora, hora) != hora && maestro.hora != u32::MAX && (6..=22).contains(&hora) {
        let aqui = camera.translation;
        if let Some(torre) = maestro.igrejas.iter().min_by(|a, b| a.distance_squared(aqui).total_cmp(&b.distance_squared(aqui))) {
            // Nas horas de ofício, repique; nas outras, uma badalada só.
            let nome = if matches!(hora, 9 | 19) && banco.0.contains_key("sinos") { "sinos" } else { "sino" };
            sons.write(Som::em(nome, *torre, 14.0));
        }
    }

    let agora = tempo.elapsed_secs();
    if !tocando.is_empty() {
        maestro.proxima = agora + 45.0;
        return;
    }
    if agora < maestro.proxima {
        return;
    }
    let sorteio = maestro.sorte.ate(100);
    let chave = if vida.consciencia < 40.0 {
        "tema"
    } else if atmosfera.noite > 0.5 {
        if sorteio < 50 { "musica_noite" } else { "tema" }
    } else if sorteio < 45 {
        "calma"
    } else {
        "musica_dia"
    };
    maestro.proxima = agora + maestro.sorte.entre(60.0, 140.0);
    let variante = maestro.sorte.ate(8);
    if let Some(som) = banco.um(chave, variante).or_else(|| banco.um("calma", 0)) {
        commands.spawn((Musica, AudioPlayer::new(som), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.34 * opcoes.musica))));
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_tempo_se_ouve() {
        use crate::atmosfera::clima::Tempo;
        let com = |tempo: Tempo| {
            let mut clima = Clima::novo(7);
            clima.firmar(tempo);
            clima
        };
        let (seco, garoa, temporal, vendaval) = (com(Tempo::Limpo), com(Tempo::Garoa), com(Tempo::Tempestade), com(Tempo::Ventania));
        let v = |leito: Leito, clima: &Clima| volume_do_leito(&leito, 0.0, clima);
        assert_eq!(v(Leito::Chuva, &seco), 0.0);
        assert_eq!(v(Leito::Aguaceiro, &seco), 0.0);
        assert!(v(Leito::Chuva, &garoa) > 0.05 && v(Leito::Aguaceiro, &garoa) == 0.0);
        assert!(v(Leito::Aguaceiro, &temporal) > 2.0 * v(Leito::Chuva, &garoa), "o aguaceiro abafa o resto");
        assert!(v(Leito::Dia, &temporal) < 0.6 * v(Leito::Dia, &seco), "a rua se cala na chuva");
        assert!(v(Leito::Ventania, &vendaval) > 0.2 && v(Leito::Ventania, &seco) < 0.05);
        assert!(v(Leito::Vento, &vendaval) > v(Leito::Vento, &seco));
        // De perto o trovão estala; de longe ribomba, mais baixo.
        let ((perto, forte), (longe, fraco)) = (trovao(400.0), trovao(6000.0));
        assert!(perto == 0 && longe == 2 && forte > 2.0 * fraco && fraco >= 0.12);
    }

    #[test]
    fn arquivos_numerados_viram_um_grupo() {
        assert_eq!(chave("passo3.ogg", false), "passo");
        assert_eq!(chave("fala_h12.ogg", false), "fala_h");
        assert_eq!(chave("tema.ogg", false), "tema");
        assert_eq!(chave("noite_mussorgsky_velho_castelo.ogg", true), "musica_noite");
    }

    #[test]
    fn horario_que_passa_da_meia_noite() {
        assert!(na_hora(23.0, (17.0, 3.0)) && na_hora(1.0, (17.0, 3.0)));
        assert!(!na_hora(10.0, (17.0, 3.0)));
        assert!(na_hora(12.0, (0.0, 24.0)));
    }
}
