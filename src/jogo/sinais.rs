//! O corpo no lugar do texto. "Com fome", "exausto", "encharcado" eram palavras no canto da
//! tela; aqui cada uma vira um sinal que se ouve ou se vê: a barriga ronca, a pálpebra pesa,
//! a mão treme de frio, a manga enxuga a testa, a mão bêbada erra por centímetros.
//! As palavras continuam na pausa, para quem não ouviu ou não percebeu.

use bevy::prelude::*;

use crate::{
    config::Config,
    interface::opcoes::Opcoes,
    jogo::{
        jogador::{Jogador, Pisada},
        vida::{Fase, Fim, Som, Vida},
    },
    mundo::mapa::{Chao, Mapa},
};

/// Segundos de uma piscada longa, e o intervalo mínimo entre duas.
pub const PISCADA: f32 = 0.2;
pub const ENTRE_PISCADAS: f32 = 20.0;
/// Quantas gotas, no máximo, um pé levanta da poça.
const GOTAS: usize = 12;

/// De quanto em quanto tempo a barriga ronca, em segundos. Com comida por perto, vem antes
/// e mais cedo: é o corpo que acha a banca primeiro.
pub fn ronco_a_cada(fome: f32, perto_de_comida: bool) -> Option<f32> {
    let limiar = if perto_de_comida { 40.0 } else { 55.0 };
    (fome > limiar).then(|| {
        let aperto = ((fome - limiar) / (100.0 - limiar)).clamp(0.0, 1.0);
        (46.0 - 26.0 * aperto) * if perto_de_comida { 0.4 } else { 1.0 }
    })
}

/// O quanto a pálpebra está fechada (0 a 1) a `t` segundos do começo da piscada.
pub fn palpebra(t: f32) -> f32 {
    if !(0.0..PISCADA).contains(&t) {
        return 0.0;
    }
    // Fecha em um terço do tempo, fica, abre no último terço.
    (t / (PISCADA / 3.0)).min((PISCADA - t) / (PISCADA / 3.0)).clamp(0.0, 1.0)
}

/// O sono pede uma piscada? Só exausto, e nunca duas em menos de vinte segundos.
pub fn pisca(sono: f32, desde_a_ultima: f32) -> bool {
    sono > 80.0 && desde_a_ultima >= ENTRE_PISCADAS + (100.0 - sono).max(0.0)
}

/// Tremor de frio, de 0 a 1: roupa encharcada e ar frio.
pub fn frio(molhado: f32, graus: f32) -> f32 {
    ((molhado - 60.0) / 40.0).clamp(0.0, 1.0) * ((24.0 - graus) / 10.0).clamp(0.3, 1.0)
}

/// O que as mãos e a tela fazem pelo estado do corpo. Quem lê é `eu.rs` e o véu da pálpebra.
#[derive(Resource, Default)]
pub struct Sinais {
    /// A pálpebra, de 0 (aberta) a 1.
    pub palpebra: f32,
    /// A esquerda aperta o casaco contra a barriga, de 0 a 1.
    pub aperto: f32,
    /// A manga enxuga a testa: o ponto do gesto, de 0 a 1.
    pub enxuga: Option<f32>,
    /// Tremor de frio nas mãos, de 0 a 1.
    pub tremor: f32,
    /// Por quanto a mão bêbada erra o alvo, em metros.
    pub erro: Vec3,
    /// As mãos depois de uma briga, de 1 a 0 em um minuto (`briga.rs`).
    pub abalo: f32,
    /// A vista de quem apagou, de 0 a 1.
    pub apagado: f32,
    piscou_ha: f32,
    ronco_em: f32,
    enxugou_ha: f32,
}

#[derive(Component)]
struct Veu;

#[derive(Component)]
struct Gota {
    vel: Vec3,
    vida: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Sinais>().add_systems(Update, sentir.after(Fase::Bichos));
    if !app.world().resource::<Config>().automatico() {
        app.add_systems(Startup, montar).add_systems(Update, (cerrar, respingar).after(Fase::Bichos));
    }
}

fn montar(mut commands: Commands, mut malhas: ResMut<Assets<Mesh>>, mut materiais: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        Veu,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
        GlobalZIndex(5),
    ));
    let gota = malhas.add(Sphere::new(0.012).mesh().ico(1).unwrap());
    let agua = materiais.add(StandardMaterial { base_color: Color::srgb(0.42, 0.44, 0.45), perceptual_roughness: 0.25, ..default() });
    for _ in 0..GOTAS {
        commands.spawn((Gota { vel: Vec3::ZERO, vida: 0.0 }, Mesh3d(gota.clone()), MeshMaterial3d(agua.clone()), Visibility::Hidden, bevy::light::NotShadowCaster));
    }
}

/// Lê o corpo e decide os sinais do quadro.
fn sentir(
    tempo: Res<Time>,
    vida: Res<Vida>,
    fim: Res<Fim>,
    mapa: Res<Mapa>,
    jogador: Option<Single<&Jogador>>,
    mut sinais: ResMut<Sinais>,
    mut sons: MessageWriter<Som>,
) {
    let (dt, t) = (tempo.delta_secs(), tempo.elapsed_secs());
    if fim.0.is_some() || dt <= 0.0 {
        sinais.palpebra = 0.0;
        return;
    }
    // Fome: o ronco, e a mão que aperta o casaco enquanto ele dura.
    let feira = jogador.as_ref().is_some_and(|j| ["siennaia", "taberna", "palais"].iter().filter_map(|id| mapa.lugar(id)).any(|l| l.vista.distance_squared(j.em) < 28.0 * 28.0));
    sinais.ronco_em -= dt;
    match ronco_a_cada(vida.fome, feira) {
        Some(cada) if sinais.ronco_em <= 0.0 => {
            sinais.ronco_em = cada;
            sinais.aperto = 1.0;
            sons.write(Som::aqui("ronco", 0.35 + 0.4 * (vida.fome / 100.0)));
        }
        Some(cada) => sinais.ronco_em = sinais.ronco_em.min(cada),
        None => sinais.ronco_em = 4.0,
    }
    sinais.aperto = (sinais.aperto - dt / 2.4).max(0.0);
    // Sono: a piscada longa.
    sinais.piscou_ha += dt;
    if pisca(vida.sono, sinais.piscou_ha) {
        sinais.piscou_ha = 0.0;
    }
    sinais.palpebra = if vida.sono > 80.0 { palpebra(sinais.piscou_ha) } else { 0.0 };
    // Frio de roupa molhada.
    sinais.tremor = frio(vida.molhado, vida.graus);
    // Calor: de vez em quando a manga vai à testa.
    sinais.enxugou_ha += dt;
    let sufoca = vida.graus > 29.0 && vida.molhado <= 60.0;
    if sufoca && sinais.enxugou_ha > 34.0 {
        sinais.enxugou_ha = 0.0;
    }
    sinais.enxuga = (sufoca && sinais.enxugou_ha < 1.8).then_some(sinais.enxugou_ha / 1.8);
    // Vodca: a mão erra por centímetros, devagar, nunca no mesmo lugar.
    let torto = ((vida.embriaguez - 20.0) / 60.0).clamp(0.0, 1.0);
    sinais.erro = Vec3::new((t * 0.9).sin(), (t * 1.3 + 1.0).sin(), (t * 0.7 + 2.0).sin()) * 0.045 * torto;
}

/// A pálpebra é um véu preto sobre a tela. Com os efeitos reduzidos, fecha só pela metade.
fn cerrar(sinais: Res<Sinais>, opcoes: Res<Opcoes>, mut veu: Single<&mut BackgroundColor, With<Veu>>) {
    let fechada = (sinais.palpebra * if opcoes.consciencia_reduzida { 0.5 } else { 0.96 }).max(sinais.apagado);
    if veu.0.alpha() != fechada {
        veu.0.set_alpha(fechada);
    }
}

/// O pé que corre na poça levanta água: até doze gotas, que caem em menos de meio segundo.
fn respingar(tempo: Res<Time>, jogador: Single<&Jogador>, mut pisadas: MessageReader<Pisada>, mut gotas: Query<(&mut Gota, &mut Transform, &mut Visibility)>, mut semente: Local<u32>) {
    let dt = tempo.delta_secs();
    for pisada in pisadas.read() {
        if pisada.chao != Chao::Poca || pisada.forca < 0.45 {
            continue;
        }
        let frente = jogador.frente();
        let lado = if pisada.pe == 0 { -1.0 } else { 1.0 };
        let pe = jogador.em + frente * 0.25 + frente.perp() * 0.11 * lado;
        let quantas = (GOTAS as f32 * pisada.forca * 0.6).ceil() as usize;
        debug!("respingo: {quantas} gotas em {pe}");
        for (mut gota, mut transform, mut visivel) in gotas.iter_mut().filter(|(g, ..)| g.vida <= 0.0).take(quantas) {
            // Um sorteio barato, sempre diferente, sem estado além do contador.
            *semente = semente.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (a, b) = ((*semente >> 8) as f32 / (1 << 24) as f32, (*semente >> 20) as f32 / (1 << 12) as f32);
            let rumo = Vec2::from_angle(a * std::f32::consts::TAU);
            gota.vel = Vec3::new(rumo.x * (0.5 + b), 1.3 + 1.6 * b * pisada.forca, rumo.y * (0.5 + b)) + Vec3::new(frente.x, 0.0, frente.y) * 1.2 * pisada.forca;
            gota.vida = 0.45;
            transform.translation = Vec3::new(pe.x, 0.02, pe.y);
            *visivel = Visibility::Inherited;
        }
    }
    for (mut gota, mut transform, mut visivel) in &mut gotas {
        if gota.vida <= 0.0 {
            continue;
        }
        gota.vida -= dt;
        gota.vel.y -= 9.8 * dt;
        transform.translation += gota.vel * dt;
        if gota.vida <= 0.0 || transform.translation.y < 0.0 {
            gota.vida = 0.0;
            *visivel = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_corpo_avisa_antes_da_palavra() {
        // De barriga cheia, silêncio. Com fome, um ronco a cada 46 s; faminto, a cada 20.
        assert_eq!(ronco_a_cada(30.0, false), None);
        let (fome, faminto) = (ronco_a_cada(56.0, false).unwrap(), ronco_a_cada(100.0, false).unwrap());
        assert!(fome > 44.0 && (faminto - 20.0).abs() < 0.1);
        // Perto de comida o ronco começa antes e vem mais depressa.
        assert!(ronco_a_cada(45.0, true).is_some() && ronco_a_cada(45.0, false).is_none());
        assert!(ronco_a_cada(80.0, true).unwrap() < 0.5 * ronco_a_cada(80.0, false).unwrap());
        // A piscada dura dois décimos, fecha de todo no meio e nunca repete em menos de vinte segundos.
        assert_eq!((palpebra(-0.1), palpebra(0.0), palpebra(PISCADA)), (0.0, 0.0, 0.0));
        assert!(palpebra(0.1) > 0.99 && palpebra(0.03) < 0.5);
        assert!(!pisca(79.0, 500.0) && !pisca(100.0, 19.9) && pisca(100.0, 20.0) && !pisca(85.0, 25.0) && pisca(85.0, 35.0));
        // Molhado no calor treme pouco; molhado no frio, muito; seco, nada.
        assert_eq!(frio(40.0, 5.0), 0.0);
        assert!(frio(100.0, 10.0) > 0.99 && frio(100.0, 28.0) < 0.35 && frio(80.0, 14.0) > frio(80.0, 22.0));
    }
}
