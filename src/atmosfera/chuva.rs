//! A chuva que se vê: riscos de pingo em volta da câmera, tombados pelo vento. A malha é
//! fixa e o shader faz tudo (ver `chuva.wesl`); aqui só se diz quanto chove e para onde.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use crate::{atmosfera::clima::Clima, mundo::mapa::Sorte};

/// Riscos na caixa de 24 m em volta da câmera, com a chuva no auge: perto de um por metro cúbico.
const PINGOS: usize = 9000;

#[derive(ShaderType, Debug, Clone, Default)]
struct Pingos {
    /// xyz: velocidade dos pingos em m/s; w: quanto chove, de 0 a 1.
    queda: Vec4,
    cor: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
struct Chuvisco {
    #[uniform(0)]
    dados: Pingos,
}

impl Material for Chuvisco {
    fn vertex_shader() -> ShaderRef {
        "shaders/chuva.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/chuva.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Component)]
struct Aguaceiro;

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Chuvisco>::default()).add_systems(Startup, montar).add_systems(Update, chover);
}

/// A malha dos pingos: quatro vértices por risco, todos na mesma semente; a UV diz o canto.
fn malha() -> Mesh {
    let mut sorte = Sorte::nova(1865);
    let (mut pos, mut uv, mut cor, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..PINGOS as u32 {
        let semente = [sorte.entre(0.0, 1.0), sorte.entre(0.0, 1.0), sorte.entre(0.0, 1.0)];
        // O verde decide com quanta chuva o pingo aparece: os primeiros já na garoa.
        let acaso = [sorte.entre(0.0, 1.0), (k as f32 + 0.5) / PINGOS as f32, sorte.entre(0.0, 1.0), sorte.entre(0.0, 1.0)];
        for canto in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
            pos.push(semente);
            uv.push(canto);
            cor.push(acaso);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| k * 4 + i));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, cor)
        .with_inserted_indices(Indices::U32(indices))
}

fn montar(mut commands: Commands, mut malhas: ResMut<Assets<Mesh>>, mut materiais: ResMut<Assets<Chuvisco>>) {
    commands.spawn((
        Aguaceiro,
        Mesh3d(malhas.add(malha())),
        MeshMaterial3d(materiais.add(Chuvisco::default())),
        // Os vértices só ganham lugar no shader: a caixa da malha não diz onde a chuva está.
        NoFrustumCulling,
        NotShadowCaster,
        Visibility::Hidden,
    ));
}

/// Velocidade dos pingos: caem mais depressa quanto mais grossos, e o vento os deita.
pub fn queda(clima: &Clima) -> Vec3 {
    let vento = clima.vento() * 8.0;
    Vec3::new(vento.x, -(5.5 + 3.5 * clima.ar.chuva), vento.y)
}

fn chover(
    clima: Res<Clima>,
    atmosfera: Res<crate::atmosfera::luz::Atmosfera>,
    fundo: Res<ClearColor>,
    aguaceiro: Single<(&MeshMaterial3d<Chuvisco>, &mut Visibility), With<Aguaceiro>>,
    mut materiais: ResMut<Assets<Chuvisco>>,
) {
    let (material, mut visivel) = aguaceiro.into_inner();
    let chove = clima.ar.chuva > 0.01 && atmosfera.dentro < 0.5;
    visivel.set_if_neq(if chove { Visibility::Visible } else { Visibility::Hidden });
    if !chove {
        return;
    }
    let Some(mut material) = materiais.get_mut(&material.0) else { return };
    // O pingo espelha o céu: um pouco mais claro que o horizonte, e branco no relâmpago.
    let ceu = fundo.0.to_linear().to_vec3();
    let cor = ceu * 1.25 + 0.06 + Vec3::new(0.7, 0.8, 1.0) * clima.clarao;
    material.dados = Pingos { queda: queda(&clima).extend(0.12 + 0.88 * clima.ar.chuva), cor: cor.extend(0.30 + 0.25 * clima.ar.chuva) };
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::atmosfera::clima::Tempo;

    #[test]
    fn a_malha_tem_quatro_cantos_por_pingo() {
        let malha = malha();
        assert_eq!(malha.count_vertices(), PINGOS * 4);
        assert_eq!(malha.indices().unwrap().len(), PINGOS * 6);
    }

    #[test]
    fn o_vento_deita_a_chuva() {
        let mut clima = Clima::novo(1);
        clima.firmar(Tempo::Garoa);
        let fina = queda(&clima);
        clima.firmar(Tempo::Tempestade);
        let grossa = queda(&clima);
        assert!(fina.y < -5.0 && grossa.y < fina.y, "pingo grosso cai mais depressa");
        assert!(grossa.xz().length() > 2.0 * fina.xz().length(), "na tempestade a chuva vem de lado");
        assert!(grossa.xz().length() < -grossa.y * 1.5, "mas não chove na horizontal");
    }
}
