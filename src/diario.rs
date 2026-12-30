//! Diário da partida: o que o jogador fez e quando, num arquivo de texto em `diario/`.
//! Só existe com `--diario`, fica no computador de quem joga e não leva nome nem caminho.
//! `ferramentas/testes/ritmo.py` lê o arquivo e mostra onde o jogo ficou vazio.

use std::{fmt::Write as _, io::Write as _};

use bevy::prelude::*;

use crate::{
    atmosfera::luz::Relogio,
    config::Config,
    interface::entrada::Intencao,
    jogo::{
        eventos::{EventoOcorreu, Historia},
        jogador::Jogador,
        vida::Vida,
    },
};

/// Uma coisa que vale anotar. Qualquer sistema pode escrever uma; sem `--diario`, ninguém lê.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum Nota {
    Evento(String),
    Escolha { fato: String, demorou: f32 },
    /// Furtou, conversou, comeu, atirou.
    Agiu(&'static str),
    /// Sem mover nem olhar por mais de oito segundos.
    Parado { segundos: f32 },
    /// Afastando-se do objetivo por mais de um minuto.
    Perdido { segundos: f32 },
    /// Legenda passada antes do fim.
    Pulou(String),
    Estado { consciencia: f32, calor: f32, copeques: i32, fome: f32 },
    Saiu,
}

impl Nota {
    fn escrita(&self) -> String {
        match self {
            Nota::Evento(id) => format!("evento {id}"),
            Nota::Escolha { fato, demorou } => format!("escolha {fato} em {demorou:.1}s"),
            Nota::Agiu(o_que) => format!("agiu {o_que}"),
            Nota::Parado { segundos } => format!("parado {segundos:.0}s"),
            Nota::Perdido { segundos } => format!("perdido {segundos:.0}s"),
            Nota::Pulou(legenda) => format!("pulou {}", legenda.chars().take(40).collect::<String>()),
            Nota::Estado { consciencia, calor, copeques, fome } => format!("estado consciencia={consciencia:.0} calor={calor:.0} copeques={copeques} fome={fome:.0}"),
            Nota::Saiu => "saiu".into(),
        }
    }
}

/// Uma linha do diário: segundos de jogo aberto, dia e hora do romance, posição e a nota.
/// A primeira coluna é a única que muda entre duas partidas iguais.
pub fn linha(segundos: f32, dia: u32, hora: f32, em: Vec2, nota: &Nota) -> String {
    format!("{segundos:8.1}\td{dia} {:02}h{:02}\t{:.0},{:.0}\t{}", hora as u32, (hora.fract() * 60.0) as u32, em.x, em.y, nota.escrita())
}

#[derive(Resource)]
struct Diario {
    arquivo: std::path::PathBuf,
    /// O que ainda não foi para o disco.
    espera: String,
    gravar_em: f32,
    estado_em: f32,
    /// Desde quando a mão não mexe em nada.
    quieto_desde: f32,
    /// A menor distância ao objetivo, quando foi alcançada e o objetivo de então.
    melhor: (f32, f32, Vec2),
    saiu: bool,
}

pub fn plugin(app: &mut App) {
    app.add_message::<Nota>();
    if !app.world().resource::<Config>().diario {
        return;
    }
    // O nome é só a hora de abertura: nada de usuário nem de pasta dentro do arquivo.
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let arquivo = std::path::PathBuf::from(format!("diario/partida-{agora}.txt"));
    if let Err(erro) = std::fs::create_dir_all("diario") {
        error!("diário: não consegui criar ./diario: {erro}");
        return;
    }
    app.insert_resource(Diario { arquivo, espera: String::new(), gravar_em: 5.0, estado_em: 30.0, quieto_desde: 0.0, melhor: (f32::MAX, 0.0, Vec2::ZERO), saiu: false })
        .add_systems(Last, anotar);
}

fn anotar(
    tempo: Res<Time<Real>>,
    relogio: Res<Relogio>,
    vida: Res<Vida>,
    historia: Res<Historia>,
    intencao: Res<Intencao>,
    jogador: Single<&Jogador>,
    mut diario: ResMut<Diario>,
    mut notas: MessageReader<Nota>,
    mut eventos: MessageReader<EventoOcorreu>,
    mut saidas: MessageReader<AppExit>,
) {
    let agora = tempo.elapsed_secs();
    let em = jogador.em;
    let mut novas: Vec<Nota> = eventos.read().map(|e| Nota::Evento(e.0.clone())).chain(notas.read().cloned()).collect();

    // Parado: a nota sai quando ele volta a se mexer, com o tempo que ficou.
    let mexeu = intencao.mover != Vec2::ZERO || intencao.olhar != Vec2::ZERO || !novas.is_empty();
    if mexeu {
        let quieto = agora - diario.quieto_desde;
        if quieto > 8.0 {
            novas.insert(0, Nota::Parado { segundos: quieto });
        }
        diario.quieto_desde = agora;
    }
    // Perdido: mais de um minuto sem chegar mais perto do objetivo, e vinte metros mais longe.
    if let Some(destino) = historia.destino {
        let falta = destino.distance(em);
        let (melhor, desde, de) = diario.melhor;
        if de != destino || falta < melhor {
            if de == destino && agora - desde > 60.0 {
                novas.push(Nota::Perdido { segundos: agora - desde });
            }
            diario.melhor = (falta, agora, destino);
        } else if falta < melhor + 20.0 {
            // Andar em volta não é estar perdido: o relógio só corre longe.
            diario.melhor.1 = diario.melhor.1.max(agora - 60.0);
        }
    }
    if agora >= diario.estado_em {
        diario.estado_em = agora + 30.0;
        novas.push(Nota::Estado { consciencia: vida.consciencia, calor: vida.calor, copeques: vida.copeques, fome: vida.fome });
    }
    let saindo = saidas.read().next().is_some() && !std::mem::replace(&mut diario.saiu, true);
    if saindo {
        novas.push(Nota::Saiu);
    }
    for nota in &novas {
        let _ = writeln!(diario.espera, "{}", linha(agora, relogio.dia, relogio.hora, em, nota));
    }
    // Grava de cinco em cinco segundos, para o disco não travar quadro nenhum.
    if (agora >= diario.gravar_em || saindo) && !diario.espera.is_empty() {
        diario.gravar_em = agora + 5.0;
        let texto = std::mem::take(&mut diario.espera);
        let gravou = std::fs::OpenOptions::new().create(true).append(true).open(&diario.arquivo).and_then(|mut f| f.write_all(texto.as_bytes()));
        if let Err(erro) = gravou {
            error!("diário: não consegui gravar: {erro}");
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_linha_separa_o_tempo_do_resto() {
        let nota = Nota::Escolha { fato: "bate_na_porta".into(), demorou: 3.26 };
        let (a, b) = (linha(12.3, 1, 15.5, Vec2::new(10.4, -3.6), &nota), linha(99.9, 1, 15.5, Vec2::new(10.4, -3.6), &nota));
        assert_eq!(a, "    12.3\td1 15h30\t10,-4\tescolha bate_na_porta em 3.3s");
        // Duas partidas iguais só diferem na primeira coluna.
        assert_eq!(a.split_once('\t').unwrap().1, b.split_once('\t').unwrap().1);
    }

    #[test]
    fn o_diario_nao_leva_nome_nem_pasta() {
        let notas = [
            Nota::Evento("fresta".into()),
            Nota::Agiu("furtou"),
            Nota::Parado { segundos: 9.4 },
            Nota::Perdido { segundos: 75.0 },
            Nota::Pulou("Uma legenda comprida demais para caber inteira na linha do diário".into()),
            Nota::Estado { consciencia: 61.0, calor: 12.0, copeques: 9, fome: 30.0 },
            Nota::Saiu,
        ];
        let casa = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
        let usuario = std::env::var("USER").unwrap_or_else(|_| "usuario-de-teste".into());
        for nota in &notas {
            let l = linha(1.0, 2, 3.0, Vec2::ZERO, nota);
            assert!(!l.contains(&casa) && !l.contains(&usuario) && !l.contains('/') && l.matches('\t').count() == 3, "{l}");
        }
        assert_eq!(notas[4].escrita().chars().count(), "pulou ".len() + 40);
    }
}
