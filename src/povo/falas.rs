//! O que a rua diz. O texto fica em `assets/falas.ron`, para ser editado sem recompilar.

use std::collections::HashMap;

use bevy::{asset::io::file::FileAssetReader, prelude::*};
use serde::Deserialize;

use crate::{povo::gente::Tipo, mundo::mapa::Sorte};

#[derive(Deserialize, Resource)]
pub struct Falas {
    pub cumprimento: HashMap<Tipo, Vec<String>>,
    pub esbarrao: HashMap<Tipo, Vec<String>>,
    pub empurrao: HashMap<Tipo, Vec<String>>,
    pub doente: Vec<String>,
    pub noite: Vec<String>,
    /// O que se diz do tempo: chuva, calor parado, bruma e vento forte.
    pub chuva: Vec<String>,
    pub calor: Vec<String>,
    pub bruma: Vec<String>,
    pub ventania: Vec<String>,
    pub adverte: Vec<String>,
    pub multa: Vec<String>,
    pub desconfia: Vec<String>,
    pub esmola: Vec<String>,
    pub sem_esmola: Vec<String>,
    pub pregoes: Vec<String>,
    pub venda: Vec<String>,
    pub fiado: Vec<String>,
    pub cocheiro_passa: Vec<String>,
    pub cocheiro_oferta: Vec<String>,
    pub cocheiro_caro: Vec<String>,
    pub cocheiro_chegada: Vec<String>,
    pub conversas: Vec<Vec<String>>,
    /// O feirante que vê a mão do freguês na mercadoria.
    pub ladrao: Vec<String>,
    /// Quem apanha ou vê alguém apanhar.
    pub socorro: Vec<String>,
    /// Assuntos de conversa: o que o jogador pergunta e o que cada tipo de gente responde.
    pub prosa: HashMap<Tipo, Vec<(String, String)>>,
    pub rumores: Vec<String>,
    /// Quem ensina o caminho. `{passos}` vira a distância.
    pub caminho: Vec<String>,
    pub caminho_perto: Vec<String>,
    pub sem_rumo: Vec<String>,
    /// `{lugar}` vira o nome do lugar.
    pub aqui: Vec<String>,
    pub aqui_nenhum: Vec<String>,
    /// O jogador pedindo dinheiro, e o que ouve.
    pub pedir: Vec<String>,
    pub pedir_sim: Vec<String>,
    pub pedir_nao: Vec<String>,
    /// O jogador provocando, e a resposta de cada tipo de gente.
    pub insultos: Vec<String>,
    pub provocado: HashMap<Tipo, Vec<String>>,
    pub aceita: Vec<String>,
    pub recusa: Vec<String>,
    pub despedida: Vec<String>,
    /// Quem sente a mão no bolso.
    pub carteira: Vec<String>,
    /// Como cada um recebe o jogador conforme o que sabe dele (`memoria.rs`).
    pub frio: Vec<String>,
    pub com_medo: Vec<String>,
    pub hostil: Vec<String>,
    pub amiga: Vec<String>,
    /// A amiga avisa que a polícia perguntou por ele.
    pub aviso_guarda: Vec<String>,
    /// Quem vê o jogador agachado na calçada, à toa.
    pub passando_mal: Vec<String>,
    /// Quem é agarrado pelo casaco.
    pub agarrado: Vec<String>,
    /// O jogador pede desculpas, e o que ouve.
    pub desculpa: Vec<String>,
    pub desculpa_aceita: Vec<String>,
    pub desculpa_recusa: Vec<String>,
    /// Quem gosta dele fia; quem desconfia cobra mais e antes.
    pub fia: Vec<String>,
    pub caro: Vec<String>,
    /// Dois conhecidos que se cruzam na rua.
    pub saudacoes: Vec<String>,
}

impl Falas {
    pub fn ler(texto: &str) -> Result<Self, String> {
        let falas: Self = ron::from_str(texto).map_err(|e| format!("falas.ron: {e}"))?;
        falas.validar()?;
        Ok(falas)
    }

    /// Uma lista vazia calaria um tipo de gente sem ninguém perceber.
    fn validar(&self) -> Result<(), String> {
        use Tipo::*;
        for tipo in [Operario, Mercador, Estudante, Guarda, Mulher, Senhora, Velho, Menino] {
            if self.prosa.get(&tipo).is_none_or(|l| l.is_empty()) {
                return Err(format!("falas.ron: prosa não tem assunto para {tipo:?}"));
            }
        }
        for (nome, mapa) in [("cumprimento", &self.cumprimento), ("esbarrao", &self.esbarrao), ("empurrao", &self.empurrao), ("provocado", &self.provocado)] {
            for tipo in [Operario, Mercador, Estudante, Guarda, Mulher, Senhora, Velho, Menino] {
                if mapa.get(&tipo).is_none_or(|l| l.is_empty()) {
                    return Err(format!("falas.ron: {nome} não tem falas para {tipo:?}"));
                }
            }
        }
        let listas = [
            &self.doente, &self.noite, &self.adverte, &self.multa, &self.desconfia, &self.esmola, &self.sem_esmola, &self.pregoes, &self.venda,
            &self.fiado, &self.cocheiro_passa, &self.cocheiro_oferta, &self.cocheiro_caro, &self.cocheiro_chegada, &self.chuva, &self.calor,
            &self.bruma, &self.ventania, &self.ladrao, &self.socorro, &self.rumores, &self.caminho, &self.caminho_perto, &self.sem_rumo,
            &self.aqui, &self.aqui_nenhum, &self.pedir, &self.pedir_sim, &self.pedir_nao, &self.insultos, &self.aceita, &self.recusa,
            &self.despedida, &self.carteira,
        ];
        if listas.iter().any(|l| l.is_empty()) || self.conversas.iter().any(|c| c.len() < 2) || self.conversas.is_empty() {
            return Err("falas.ron: há uma lista vazia ou uma conversa de uma fala só".into());
        }
        Ok(())
    }

    pub fn uma<'a>(lista: &'a [String], sorte: &mut Sorte) -> &'a str {
        &lista[sorte.ate(lista.len())]
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, carregar);
}

fn carregar(mut commands: Commands) -> Result {
    let caminho = FileAssetReader::get_base_path().join("assets/falas.ron");
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("não consegui ler {}: {e}", caminho.display()))?;
    commands.insert_resource(Falas::ler(&texto)?);
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_falas_do_jogo_sao_validas_e_variadas() {
        let falas = Falas::ler(include_str!("../../assets/falas.ron")).unwrap();
        assert!(falas.conversas.len() >= 25);
        let todas: Vec<&String> = falas.cumprimento.values().flatten().chain(falas.conversas.iter().flatten()).collect();
        assert!(todas.len() > 130);
        assert!(todas.iter().all(|f| !f.trim().is_empty() && f.chars().count() < 150), "fala vazia ou longa demais para a tela");
        let unicas: std::collections::HashSet<_> = todas.iter().collect();
        assert_eq!(unicas.len(), todas.len(), "há fala repetida");
    }
}
