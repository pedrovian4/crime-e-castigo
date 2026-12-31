//! As opções de quem joga, em `~/.config/crime-e-castigo/opcoes.ron`. Tremor e balanço não são
//! luxo: há quem passe mal em primeira pessoa. Valor fora da faixa volta para dentro dela, e
//! arquivo que não se lê vale como se não existisse.

use std::path::PathBuf;

use bevy::{audio::{GlobalVolume, Volume}, prelude::*};
use serde::{Deserialize, Serialize};

use crate::config::Config;

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Opcoes {
    /// Volumes, de 0 a 1: o geral e, dentro dele, música, vozes e ambiente.
    pub volume: f32,
    pub musica: f32,
    pub vozes: f32,
    pub ambiente: f32,
    /// Multiplicadores da sensibilidade, de 0,2 a 3.
    pub mouse: f32,
    pub analogico: f32,
    /// Empurrar o mouse para a frente olha para baixo.
    pub inverter: bool,
    /// Campo de visão vertical, em graus, de 55 a 90.
    pub campo: f32,
    /// Tamanho da legenda, de 0,8 a 1,8 vezes o normal, e uma faixa escura atrás dela.
    pub legenda: f32,
    pub fundo_da_legenda: bool,
    /// Quanto os trancos sacodem a câmera e quanto o passo a balança, de 0 a 1.
    pub tremor: f32,
    pub balanco: f32,
    pub vibracao: bool,
    /// Os efeitos da consciência baixa (cor que some, tremor) pela metade.
    pub consciencia_reduzida: bool,
    /// Correr alterna com um toque, em vez de pedir o botão apertado.
    pub correr_alterna: bool,
    /// A lista do que vai nos bolsos fica escrita no canto.
    pub bolsos: bool,
    /// Um losango pequeno sobre o destino, com a distância em passos.
    pub marcador: bool,
    /// A cena do crime contada em legendas, sem ser jogada.
    pub crime_narrado: bool,
}

impl Default for Opcoes {
    fn default() -> Self {
        Self {
            volume: 1.0,
            musica: 0.8,
            vozes: 1.0,
            ambiente: 1.0,
            mouse: 1.0,
            analogico: 1.0,
            inverter: false,
            campo: 62.0,
            legenda: 1.0,
            fundo_da_legenda: false,
            tremor: 1.0,
            balanco: 1.0,
            vibracao: true,
            consciencia_reduzida: false,
            correr_alterna: false,
            bolsos: false,
            marcador: true,
            crime_narrado: false,
        }
    }
}

/// Uma linha do menu de opções: o nome, o valor escrito e como ela anda para um lado e para o outro.
pub struct Linha {
    pub nome: &'static str,
    pub valor: fn(&Opcoes) -> String,
    pub mudar: fn(&mut Opcoes, f32),
}

fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

fn liga(v: bool) -> String {
    if v { "sim".into() } else { "não".into() }
}

impl Opcoes {
    pub const LINHAS: [Linha; 18] = [
        Linha { nome: "Volume geral", valor: |o| pct(o.volume), mudar: |o, d| o.volume += 0.1 * d },
        Linha { nome: "Música", valor: |o| pct(o.musica), mudar: |o, d| o.musica += 0.1 * d },
        Linha { nome: "Vozes", valor: |o| pct(o.vozes), mudar: |o, d| o.vozes += 0.1 * d },
        Linha { nome: "Ambiente", valor: |o| pct(o.ambiente), mudar: |o, d| o.ambiente += 0.1 * d },
        Linha { nome: "Sensibilidade do mouse", valor: |o| pct(o.mouse), mudar: |o, d| o.mouse += 0.1 * d },
        Linha { nome: "Sensibilidade do analógico", valor: |o| pct(o.analogico), mudar: |o, d| o.analogico += 0.1 * d },
        Linha { nome: "Inverter o eixo vertical", valor: |o| liga(o.inverter), mudar: |o, _| o.inverter = !o.inverter },
        Linha { nome: "Campo de visão", valor: |o| format!("{:.0} graus", o.campo), mudar: |o, d| o.campo += 2.0 * d },
        Linha { nome: "Tamanho da legenda", valor: |o| pct(o.legenda), mudar: |o, d| o.legenda += 0.1 * d },
        Linha { nome: "Fundo atrás da legenda", valor: |o| liga(o.fundo_da_legenda), mudar: |o, _| o.fundo_da_legenda = !o.fundo_da_legenda },
        Linha { nome: "Tremor da câmera", valor: |o| pct(o.tremor), mudar: |o, d| o.tremor += 0.1 * d },
        Linha { nome: "Balanço do passo", valor: |o| pct(o.balanco), mudar: |o, d| o.balanco += 0.1 * d },
        Linha { nome: "Vibração do controle", valor: |o| liga(o.vibracao), mudar: |o, _| o.vibracao = !o.vibracao },
        Linha { nome: "Efeitos da consciência reduzidos", valor: |o| liga(o.consciencia_reduzida), mudar: |o, _| o.consciencia_reduzida = !o.consciencia_reduzida },
        Linha { nome: "Correr com um toque", valor: |o| liga(o.correr_alterna), mudar: |o, _| o.correr_alterna = !o.correr_alterna },
        Linha { nome: "Bolsos sempre escritos", valor: |o| liga(o.bolsos), mudar: |o, _| o.bolsos = !o.bolsos },
        Linha { nome: "Marcador sobre o destino", valor: |o| liga(o.marcador), mudar: |o, _| o.marcador = !o.marcador },
        Linha { nome: "Cena do crime só narrada", valor: |o| liga(o.crime_narrado), mudar: |o, _| o.crime_narrado = !o.crime_narrado },
    ];

    /// Traz cada valor de volta para a sua faixa.
    pub fn nos_limites(mut self) -> Self {
        for v in [&mut self.volume, &mut self.musica, &mut self.vozes, &mut self.ambiente, &mut self.tremor, &mut self.balanco] {
            *v = if v.is_finite() { (*v * 10.0).round() / 10.0 } else { 1.0 }.clamp(0.0, 1.0);
        }
        for v in [&mut self.mouse, &mut self.analogico] {
            *v = if v.is_finite() { (*v * 10.0).round() / 10.0 } else { 1.0 }.clamp(0.2, 3.0);
        }
        self.campo = if self.campo.is_finite() { self.campo.round() } else { 62.0 }.clamp(55.0, 90.0);
        self.legenda = if self.legenda.is_finite() { (self.legenda * 10.0).round() / 10.0 } else { 1.0 }.clamp(0.8, 1.8);
        self
    }

    /// Quanto os efeitos da consciência aparecem: inteiros, ou pela metade.
    pub fn consciencia(&self) -> f32 {
        if self.consciencia_reduzida { 0.5 } else { 1.0 }
    }

    pub fn ler(caminho: &std::path::Path) -> Self {
        match std::fs::read_to_string(caminho).map(|texto| ron::from_str::<Opcoes>(&texto)) {
            Ok(Ok(opcoes)) => opcoes.nos_limites(),
            Ok(Err(erro)) => {
                warn!("opções: {} não se lê ({erro}); valem as de fábrica", caminho.display());
                Self::default()
            }
            Err(_) => Self::default(),
        }
    }

    pub fn gravar(&self, caminho: &std::path::Path) -> Result<(), String> {
        let texto = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default()).map_err(|e| e.to_string())?;
        if let Some(pasta) = caminho.parent() {
            std::fs::create_dir_all(pasta).map_err(|e| e.to_string())?;
        }
        std::fs::write(caminho, texto).map_err(|e| e.to_string())
    }
}

/// Onde as opções moram. Nas partidas de teste não há arquivo: valem as de fábrica.
#[derive(Resource, Default)]
pub struct ArquivoDeOpcoes(pub Option<PathBuf>);

pub fn plugin(app: &mut App) {
    let config = app.world().resource::<Config>();
    let caminho = if config.roteirizado() {
        None
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|casa| PathBuf::from(casa).join(".config"))).map(|p| p.join("crime-e-castigo/opcoes.ron"))
    };
    let mut opcoes = caminho.as_deref().map(Opcoes::ler).unwrap_or_default();
    opcoes.bolsos |= config.bolsos;
    opcoes.crime_narrado |= config.narrada;
    app.insert_resource(opcoes).insert_resource(ArquivoDeOpcoes(caminho)).add_systems(Update, aplicar);
}

/// Leva ao motor o que mudou: o volume geral e o campo de visão. O resto cada sistema lê quando usa.
fn aplicar(opcoes: Res<Opcoes>, arquivo: Res<ArquivoDeOpcoes>, mut volume: ResMut<GlobalVolume>, mut cameras: Query<&mut Projection, With<Camera3d>>, mut primeira: Local<bool>) {
    if !opcoes.is_changed() {
        return;
    }
    volume.volume = Volume::Linear(opcoes.volume);
    for mut projecao in &mut cameras {
        if let Projection::Perspective(perspectiva) = &mut *projecao {
            perspectiva.fov = opcoes.campo.to_radians();
        }
    }
    // A primeira passada é a leitura do arquivo: não há o que gravar.
    if std::mem::replace(&mut *primeira, true) {
        if let Some(Err(erro)) = arquivo.0.as_deref().map(|caminho| opcoes.gravar(caminho)) {
            error!("opções: não consegui gravar: {erro}");
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn valor_torto_volta_para_a_faixa() {
        let torto = Opcoes { volume: 7.0, tremor: -3.0, mouse: 0.0, campo: 200.0, legenda: f32::NAN, balanco: 0.449, ..default() }.nos_limites();
        assert_eq!((torto.volume, torto.tremor, torto.mouse, torto.campo, torto.legenda, torto.balanco), (1.0, 0.0, 0.2, 90.0, 1.0, 0.4));
        assert_eq!(Opcoes::default().nos_limites(), Opcoes::default());
    }

    #[test]
    fn as_opcoes_vao_e_voltam_do_arquivo_e_arquivo_ruim_nao_derruba() {
        let pasta = std::env::temp_dir().join(format!("crime-e-castigo-opcoes-{}", std::process::id()));
        let caminho = pasta.join("opcoes.ron");
        assert_eq!(Opcoes::ler(&caminho), Opcoes::default(), "sem arquivo valem as de fábrica");
        let minhas = Opcoes { tremor: 0.0, campo: 80.0, inverter: true, ..default() };
        minhas.gravar(&caminho).unwrap();
        assert_eq!(Opcoes::ler(&caminho), minhas);
        // Arquivo antigo, sem as opções novas: as que faltam vêm de fábrica.
        std::fs::write(&caminho, "(tremor: 0.3)").unwrap();
        assert_eq!(Opcoes::ler(&caminho), Opcoes { tremor: 0.3, ..default() });
        std::fs::write(&caminho, "isto não é ron").unwrap();
        assert_eq!(Opcoes::ler(&caminho), Opcoes::default());
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn cada_linha_do_menu_anda_para_os_dois_lados_sem_sair_da_faixa() {
        for linha in &Opcoes::LINHAS {
            let mut o = Opcoes::default();
            let antes = (linha.valor)(&o);
            (linha.mudar)(&mut o, -1.0);
            o = o.nos_limites();
            let menos = (linha.valor)(&o);
            for _ in 0..60 {
                (linha.mudar)(&mut o, 1.0);
                o = o.nos_limites();
            }
            // Liga e desliga volta ao mesmo depois de um número par de toques; o resto para no teto.
            assert!(!(linha.valor)(&o).is_empty() && (antes != menos || (linha.valor)(&o) != menos || antes == "100%"), "{}", linha.nome);
            assert_eq!(o.clone().nos_limites(), o, "{} saiu da faixa", linha.nome);
        }
    }
}
