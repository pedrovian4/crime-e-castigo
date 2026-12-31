mod atmosfera;
mod config;
mod diario;
mod interface;
mod jogo;
mod medicao;
mod mundo;
mod povo;

use bevy::{
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    diagnostic::FrameTimeDiagnosticsPlugin,
    prelude::*,
    window::{PresentMode, WindowResolution},
};

fn main() -> AppExit {
    let config = match config::Config::dos_argumentos(std::env::args().skip(1)) {
        Ok(config) => config,
        Err(erro) => {
            eprintln!("{erro}");
            return AppExit::from_code(2);
        }
    };

    let present_mode = if config.bench {
        PresentMode::AutoNoVsync
    } else {
        PresentMode::AutoVsync
    };

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Crime e Castigo".into(),
                resolution: WindowResolution::new(config.largura, config.altura),
                present_mode,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .insert_resource(config)
        // Nada no jogo usa o passo fixo; sem isto o motor roda as agendas dele, vazias, a cada quadro.
        .insert_resource(Time::<Fixed>::from_seconds(3600.0))
        .add_systems(Last, fixar_caixas)
        .add_plugins((
            interface::entrada::plugin,
            mundo::cidade::plugin,
            atmosfera::luz::plugin,
            mundo::marcos::plugin,
            jogo::jogador::plugin,
            povo::multidao::plugin,
            jogo::eventos::plugin,
            povo::bichos::plugin,
            interface::carta::plugin,
            povo::gente::plugin,
            povo::falas::plugin,
            jogo::vida::plugin,
            interface::hud::plugin,
            interface::som::plugin,
            medicao::plugin,
        ))
        .add_plugins((povo::corpos::plugin, atmosfera::clima::plugin, atmosfera::chuva::plugin, atmosfera::fumaca::plugin, jogo::eu::plugin, jogo::coisas::plugin, povo::cavalos::plugin, povo::caes::plugin, jogo::conversa::plugin, povo::elenco::plugin, diario::plugin, jogo::salvar::plugin))
        .add_plugins((interface::opcoes::plugin, jogo::impacto::plugin, interface::bilhete::plugin, jogo::furto::plugin, interface::pausa::plugin, jogo::sinais::plugin, jogo::paranoia::plugin, povo::memoria::plugin, povo::lacos::plugin, povo::cenas::plugin, povo::pele::plugin, jogo::briga::plugin, jogo::crime::plugin, jogo::provas::plugin))
        .run()
}

/// Caixa de malha medida uma vez não precisa ser conferida de novo: nenhuma malha do jogo muda
/// depois de criada, e sem esta marca o motor repassa todas, a cada quadro, atrás de mudança.
fn fixar_caixas(mut commands: Commands, novas: Query<Entity, (Added<Aabb>, Without<NoAutoAabb>)>) {
    for entidade in &novas {
        commands.entity(entidade).try_insert(NoAutoAabb);
    }
}
