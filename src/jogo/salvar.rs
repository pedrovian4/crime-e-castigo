//! Salvar e continuar. Um arquivo só, gravado sozinho ao dormir, a cada objetivo novo e ao sair:
//! não há como voltar atrás numa escolha. Grava num temporário e renomeia, e guarda a versão
//! anterior ao lado: queda de luz não come a vida de ninguém.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    atmosfera::luz::Relogio,
    config::Config,
    diario::Nota,
    jogo::{
        casaco::Peca,
        eu::Maos,
        eventos::{EventoOcorreu, Historia, HistoriaGuardada},
        jogador::{Assento, Jogador},
        vida::{Fim, Vida},
    },
    povo::{
        memoria::{Boatos, Lembrado},
        multidao::Moradores,
    },
};

const VERSAO: u32 = 1;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Guardado {
    versao: u32,
    vida: Vida,
    /// Hora e dia do romance.
    relogio: (f32, u32),
    historia: HistoriaGuardada,
    /// O que ele levava na mão direita.
    mao: Option<Peca>,
    /// Onde estava e para onde olhava.
    onde: (f32, f32, f32),
    /// O que a cidade sabe dele: boatos e a memória de cada um.
    #[serde(default)]
    cidade: Lembrado,
}

/// Onde o jogo guarda a vida em curso. `None` quando não se salva (modos de teste).
#[derive(Resource, Clone)]
struct Arquivo(PathBuf);

fn anterior(caminho: &Path) -> PathBuf {
    caminho.with_extension("anterior.ron")
}

/// Grava inteiro ou não grava: escreve ao lado e troca de nome no fim.
pub fn escrever(caminho: &Path, guardado: &Guardado) -> Result<(), String> {
    let texto = ron::ser::to_string_pretty(guardado, ron::ser::PrettyConfig::default()).map_err(|e| e.to_string())?;
    if let Some(pasta) = caminho.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| e.to_string())?;
    }
    let temporario = caminho.with_extension("tmp");
    std::fs::write(&temporario, texto).map_err(|e| e.to_string())?;
    if caminho.exists() {
        std::fs::rename(caminho, anterior(caminho)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&temporario, caminho).map_err(|e| e.to_string())
}

/// Lê a vida guardada. Arquivo cortado ou de outra versão não derruba nada: vale o anterior.
pub fn ler(caminho: &Path) -> Option<Guardado> {
    [caminho.to_path_buf(), anterior(caminho)].into_iter().find_map(|arquivo| {
        let texto = std::fs::read_to_string(&arquivo).ok()?;
        match ron::from_str::<Guardado>(&texto) {
            Ok(guardado) if guardado.versao == VERSAO => Some(guardado),
            Ok(guardado) => {
                warn!("salvar: {} é da versão {}, e esta lê a {VERSAO}", arquivo.display(), guardado.versao);
                None
            }
            Err(erro) => {
                warn!("salvar: {} não se lê ({erro})", arquivo.display());
                None
            }
        }
    })
}

/// A pasta de dados do usuário, pelo costume do sistema.
fn pasta_de_dados() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|casa| PathBuf::from(casa).join(".local/share")))?;
    Some(base.join("crime-e-castigo"))
}

pub fn plugin(app: &mut App) {
    let config = app.world().resource::<Config>();
    // Partida de teste (roteiro, capítulo, lugar pedido) não toca na vida de ninguém.
    let de_teste = config.roteirizado() || config.capitulo.is_some() || config.aqui.is_some() || config.em.is_some() || config.consciencia.is_some() || config.boato.is_some();
    let caminho = match &config.salvo {
        Some(caminho) => Some(PathBuf::from(caminho)),
        None if de_teste => None,
        None => pasta_de_dados().map(|pasta| pasta.join("vida.ron")),
    };
    let Some(caminho) = caminho else { return };
    let nova = config.nova;
    app.insert_resource(Arquivo(caminho)).add_systems(Last, guardar);
    if !nova {
        app.add_systems(PostStartup, continuar);
    }
}

fn continuar(
    arquivo: Res<Arquivo>,
    tempo: Res<Time>,
    mut vida: ResMut<Vida>,
    mut relogio: ResMut<Relogio>,
    mut historia: ResMut<Historia>,
    mut maos: ResMut<Maos>,
    mut boatos: ResMut<Boatos>,
    moradores: Option<ResMut<Moradores>>,
    jogador: Single<(&mut Jogador, &mut Transform)>,
) {
    let Some(guardado) = ler(&arquivo.0) else { return };
    if let Some(mut moradores) = moradores {
        guardado.cidade.clone().devolver(&mut moradores, &mut boatos);
    }
    let (mut jogador, mut transform) = jogador.into_inner();
    *vida = guardado.vida;
    (relogio.hora, relogio.dia) = guardado.relogio;
    historia.restaurar(guardado.historia, tempo.elapsed_secs());
    maos.trocar(guardado.mao);
    let (x, z, guinada) = guardado.onde;
    (jogador.em, jogador.guinada, jogador.corpo, jogador.arfagem) = (Vec2::new(x, z), guinada, guinada, 0.0);
    *transform = jogador.pose(jogador.em, 0.0);
    info!("salvar: vida {} retomada no dia {}; objetivo: {}", vida.vida_numero, relogio.dia, historia.objetivo);
}

fn guardar(
    arquivo: Res<Arquivo>,
    tempo: Res<Time>,
    (vida, relogio, historia, maos, fim, assento): (Res<Vida>, Res<Relogio>, Res<Historia>, Res<Maos>, Res<Fim>, Res<Assento>),
    (boatos, moradores): (Res<Boatos>, Option<Res<Moradores>>),
    jogador: Single<&Jogador>,
    mut eventos: MessageReader<EventoOcorreu>,
    mut notas: MessageReader<Nota>,
    mut saidas: MessageReader<AppExit>,
    mut pedido: Local<bool>,
) {
    let agora = tempo.elapsed_secs();
    // Ao dormir e a cada evento que muda o objetivo.
    *pedido |= eventos.read().any(|e| historia.muda_objetivo(&e.0)) | notas.read().any(|n| *n == Nota::Agiu("dormiu"));
    let saindo = saidas.read().next().is_some();
    // Só com os pés no chão e sem gesto em curso; ao sair, grava como estiver.
    let firme = assento.0.is_none() && !maos.ocupadas(agora);
    if fim.0.is_some() || !(saindo || (*pedido && firme)) {
        return;
    }
    *pedido = false;
    let guardado = Guardado {
        versao: VERSAO,
        vida: vida.clone(),
        relogio: (relogio.hora, relogio.dia),
        historia: historia.guardar(agora),
        mao: maos.peca(),
        onde: (jogador.em.x, jogador.em.y, jogador.guinada),
        cidade: moradores.map(|m| Lembrado::de(&m, &boatos)).unwrap_or_default(),
    };
    match escrever(&arquivo.0, &guardado) {
        Ok(()) => info!("salvar: vida guardada"),
        Err(erro) => error!("salvar: não consegui gravar: {erro}"),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::jogo::eu::Item;

    fn exemplo() -> Guardado {
        let mut vida = Vida::default();
        (vida.copeques, vida.consciencia) = (42, 37.5);
        vida.casaco.dar(Item::Pao);
        Guardado { versao: VERSAO, vida, relogio: (19.25, 3), historia: HistoriaGuardada::default(), mao: Some(Item::Machado.into()), onde: (10.0, -20.0, 1.5), cidade: Lembrado::default() }
    }

    fn pasta(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("crime-e-castigo-teste-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        pasta
    }

    #[test]
    fn a_vida_vai_e_volta_do_arquivo_igual() {
        let caminho = pasta("ida").join("vida.ron");
        assert!(ler(&caminho).is_none(), "sem arquivo, começa do zero");
        let guardado = exemplo();
        escrever(&caminho, &guardado).unwrap();
        let lido = ler(&caminho).unwrap();
        assert_eq!(lido, guardado);
        assert_eq!((lido.vida.casaco.quantos(Item::Pao), lido.vida.casaco.tem(Item::Relogio)), (1, true));
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    #[test]
    fn arquivo_cortado_ao_meio_volta_ao_anterior() {
        let caminho = pasta("corte").join("vida.ron");
        let (primeiro, mut segundo) = (exemplo(), exemplo());
        segundo.vida.copeques = 7;
        escrever(&caminho, &primeiro).unwrap();
        escrever(&caminho, &segundo).unwrap();
        assert_eq!(ler(&caminho).unwrap().vida.copeques, 7);
        // A luz cai no meio da gravação seguinte: sobra meio arquivo.
        let texto = std::fs::read_to_string(&caminho).unwrap();
        std::fs::write(&caminho, &texto[..texto.len() / 2]).unwrap();
        assert_eq!(ler(&caminho).unwrap().vida.copeques, 42, "vale o que estava guardado antes");
        // Versão que este jogo não conhece também não derruba nada.
        std::fs::write(&caminho, texto.replacen("versao: 1", "versao: 99", 1)).unwrap();
        assert_eq!(ler(&caminho).unwrap().vida.copeques, 42);
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }
}
