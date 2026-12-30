//! "Ir até lá". O trecho que já foi feito a pé uma vez não precisa ser refeito toda vez: da
//! porta de casa, o caminho conhecido se oferece, e o relógio cobra o tempo que as pernas
//! cobrariam. Não é viagem de graça, e não existe a caminho do crime: aquela se anda.

use bevy::prelude::*;

use crate::{
    atmosfera::luz::Relogio,
    interface::{bilhete::proximos, carta::Carta, entrada::Intencao},
    jogo::{
        conversa::Conversa,
        eventos::Historia,
        jogador::{Assento, Jogador},
        vida::{Dicas, Fim, Viagem, Vida},
    },
    mundo::mapa::Mapa,
};

/// O passo de quem anda, em m/s: é com ele que o relógio faz a conta.
const PASSO: f32 = 2.6;
/// A menos disto de um lugar, a pé, ele passa a ser conhecido.
const CHEGOU: f32 = 22.0;

/// O atalho existe para este destino?
pub fn oferece(conhecidos: &[String], destino: &str, a_caminho_do_crime: bool) -> bool {
    !(a_caminho_do_crime && destino == "velha") && conhecidos.iter().any(|c| c == destino)
}

/// Minutos do relógio do jogo que o trecho leva a pé. `ritmo` é quantas horas do jogo passam
/// num segundo de quem joga: o atalho custa o mesmo que as pernas custariam.
pub fn minutos(metros: f32, ritmo: f32) -> f32 {
    (metros / PASSO * ritmo * 60.0).ceil().max(1.0)
}

/// Quem chega a pé a um lugar passa a conhecer o caminho.
pub fn conhecer(tempo: Res<Time>, mapa: Res<Mapa>, assento: Res<Assento>, mut vida: ResMut<Vida>, jogador: Single<&Jogador>, mut espera: Local<f32>) {
    *espera -= tempo.delta_secs();
    if *espera > 0.0 || assento.0.is_some() {
        return;
    }
    *espera = 0.5;
    for lugar in &mapa.lugares {
        if lugar.vista.distance_squared(jogador.em) < CHEGOU * CHEGOU && !vida.conhecidos.contains(&lugar.id) {
            vida.conhecidos.push(lugar.id.clone());
        }
    }
}

/// Da porta de casa, com um destino marcado e já visitado, o segundo botão leva até lá.
pub fn atalhar(
    (mapa, carta, conversa, fim): (Res<Mapa>, Res<Carta>, Res<Conversa>, Res<Fim>),
    mut intencao: ResMut<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut relogio: ResMut<Relogio>,
    mut historia: ResMut<Historia>,
    vida: Res<Vida>,
    jogador: Single<&Jogador>,
    mut viagens: MessageWriter<Viagem>,
    mut notas: MessageWriter<crate::diario::Nota>,
) {
    if !vida.casaco.em_casa || fim.0.is_some() || conversa.aberta() || historia.escolhendo() || dicas.q.is_some() {
        return;
    }
    let Some(destino) = historia.destino.or(carta.destino.map(|d| mapa.lugares[d].vista)) else { return };
    let Some(lugar) = mapa.lugares.iter().min_by(|a, b| a.vista.distance(destino).total_cmp(&b.vista.distance(destino))).filter(|l| l.vista.distance(destino) < 30.0) else { return };
    let a_caminho_do_crime = historia.ocorreu("machado") && !historia.ocorreu("crime");
    if lugar.vista.distance(jogador.em) < 60.0 || !oferece(&vida.conhecidos, &lugar.id, a_caminho_do_crime) {
        return;
    }
    let metros: f32 = proximos(&mapa, jogador.em, lugar.vista, usize::MAX).iter().map(|t| t.metros()).sum();
    let leva = minutos(metros, relogio.ritmo);
    dicas.q = Some(format!("Ir até {} ({leva:.0} min a pé)", lugar.nome));
    if !intencao.alternativa {
        return;
    }
    intencao.alternativa = false;
    relogio.avancar(leva / 60.0);
    viagens.write(Viagem { para: lugar.vista, olhar: lugar.alvo });
    notas.write(crate::diario::Nota::Agiu("foi direto"));
    historia.pensamentos.push_back("As pernas sabem o caminho. Não vi nada do que passou.".into());
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_caminho_ja_feito_se_oferece_e_nunca_o_do_crime() {
        let conhecidos = vec!["stoliarny".to_string(), "velha".to_string(), "taberna".to_string()];
        assert!(oferece(&conhecidos, "taberna", false) && oferece(&conhecidos, "velha", false));
        assert!(!oferece(&conhecidos, "siennaia", false), "onde nunca se foi, vai-se a pé");
        assert!(!oferece(&conhecidos, "velha", true), "os 730 passos se andam");
        assert!(oferece(&conhecidos, "taberna", true));
        // 780 m são cinco minutos de quem joga; com o dia passando em uma hora, duas horas do
        // relógio. Nenhum trecho sai de graça.
        assert_eq!((minutos(780.0, 24.0 / 3600.0), minutos(5.0, 0.0)), (120.0, 1.0));
    }
}
