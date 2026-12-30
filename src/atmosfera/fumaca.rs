//! A fumaça das chaminés: fogões de cozinha, padarias e oficinas, acesos mesmo no verão.
//! Cada pluma são alguns bafos que sobem, crescem e somem; o vento do `clima` os deita. Como
//! na chuva, a malha só traz sementes e quem move tudo é o shader (`fumaca.wesl`).

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use crate::{atmosfera::clima::Clima, mundo::mapa::Sorte};

/// Bafos por chaminé.
const BAFOS: usize = 9;

#[derive(ShaderType, Debug, Clone, Default)]
struct Sopro {
    /// xy: para onde o vento leva (x leste, y sul), em força de 0 a ~1,2; z: densidade.
    vento: Vec4,
    cor: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct Fumaca {
    #[uniform(0)]
    dados: Sopro,
}

impl Material for Fumaca {
    fn vertex_shader() -> ShaderRef {
        "shaders/fumaca.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/fumaca.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// O material único de todas as plumas.
#[derive(Resource)]
pub struct Fumo(pub Handle<Fumaca>);

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Fumaca>::default());
    let fumo = app.world_mut().resource_mut::<Assets<Fumaca>>().add(Fumaca::default());
    app.insert_resource(Fumo(fumo)).add_systems(Update, soprar);
}

/// Uma malha com as plumas de um bloco da cidade. Todos os vértices de uma pluma nascem na
/// boca da chaminé; a cor leva (lugar do bafo na fila, semente da chaminé, porte, acaso).
pub fn malha(chamines: &[Vec3]) -> Mesh {
    let (mut pos, mut uv, mut cor, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (c, boca) in chamines.iter().enumerate() {
        let mut sorte = Sorte::nova((boca.x * 31.0 + boca.z * 17.0) as i64 as u64);
        let (semente, porte) = (sorte.entre(0.0, 1.0), sorte.entre(0.0, 1.0));
        for b in 0..BAFOS {
            let acaso = [(b as f32 + 0.5) / BAFOS as f32, semente, porte, sorte.entre(0.0, 1.0)];
            let base = ((c * BAFOS + b) * 4) as u32;
            for canto in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
                pos.push(boca.to_array());
                uv.push(canto);
                cor.push(acaso);
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, cor)
        .with_inserted_indices(Indices::U32(indices))
}

/// Densidade da fumaça (a chuva a abate) e para onde o vento a leva.
fn sopro(clima: &Clima) -> Vec3 {
    let vento = clima.vento();
    vento.extend(0.95 * (1.0 - 0.6 * clima.ar.chuva.min(1.0)))
}

fn soprar(clima: Res<Clima>, fundo: Res<ClearColor>, fumo: Res<Fumo>, mut materiais: ResMut<Assets<Fumaca>>) {
    let Some(mut material) = materiais.get_mut(&fumo.0) else { return };
    // Fumaça de lenha: cinza um pouco mais escuro que o céu do horizonte, e clara no relâmpago.
    let ceu = fundo.0.to_linear().to_vec3();
    let cor = ceu * 0.42 + 0.012 + Vec3::new(0.5, 0.6, 0.8) * clima.clarao;
    material.dados = Sopro { vento: sopro(&clima).extend(0.0), cor: cor.extend(1.0) };
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::atmosfera::clima::Tempo;

    #[test]
    fn cada_chamine_leva_os_seus_bafos() {
        let m = malha(&[Vec3::new(1.0, 20.0, 2.0), Vec3::new(-30.0, 18.0, 4.0)]);
        assert_eq!(m.count_vertices(), 2 * BAFOS * 4);
        assert_eq!(m.indices().unwrap().len(), 2 * BAFOS * 6);
    }

    #[test]
    fn o_vento_deita_e_a_chuva_abate() {
        let mut clima = Clima::novo(3);
        clima.firmar(Tempo::Abafado);
        let parado = sopro(&clima);
        clima.firmar(Tempo::Ventania);
        let ventando = sopro(&clima);
        clima.firmar(Tempo::Tempestade);
        let chovendo = sopro(&clima);
        assert!(ventando.xy().length() > 3.0 * parado.xy().length());
        assert!(chovendo.z < 0.6 * parado.z);
    }
}
