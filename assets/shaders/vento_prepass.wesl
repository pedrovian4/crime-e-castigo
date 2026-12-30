// Vértices da cidade no passe de profundidade e de sombra: o de sempre, mais o vento nas
// árvores. A conta de `soprar` é a mesma de vento.wesl e as duas têm de mudar juntas.
import bevy_pbr::{
    prepass::io::{Vertex, UncompressedVertex, VertexOutput, decompress_vertex},
    render::{
        mesh_bindings::mesh,
        mesh_functions,
        skinning,
        morph,
        morph::{morph_position, morph_normal, morph_tangent},
        view_transformations::position_world_to_clip,
    },
};
import bevy_render::globals::Globals;

// Neste passe o relógio do motor mora no grupo da vista, na ligação 1.
@group(0) @binding(1) var<uniform> relogio: Globals;

struct Vento {
    agora: vec4<f32>,
    antes: vec4<f32>,
    passo: vec4<f32>,
}

// O que é do material: aqui só interessa o quanto ele balança (x) e treme (y).
struct Proprio {
    balanco: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> proprio: Proprio;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var<storage, read> vento: Vento;

fn soprar(p: vec3<f32>, tempo: f32) -> vec3<f32> {
    if proprio.balanco.x <= 0.0 {
        return p;
    }
    let v = mix(vento.antes, vento.agora, saturate((tempo - vento.passo.x) * vento.passo.y));
    let a = sin(dot(p.xz, vec2<f32>(0.031, 0.017)) - tempo * 0.83);
    let b = sin(dot(p.xz, vec2<f32>(-0.013, 0.041)) - tempo * 1.37 + 1.9);
    let c = sin(dot(p.xz, vec2<f32>(0.067, -0.053)) - tempo * 2.31 + 4.1);
    let rajada = 0.55 + 0.30 * a + 0.22 * a * b + 0.13 * c;
    let alto = max(p.y - 0.3, 0.0) * 0.1;
    let empurra = v.xy * (rajada * pow(alto, 1.6) * proprio.balanco.x);
    var q = p;
    q.x += empurra.x;
    q.z += empurra.y;
    q.y -= dot(empurra, empurra) / max(2.0 * p.y, 1.0);
    let treme = proprio.balanco.y * v.z * (0.35 + rajada);
    let fase = dot(p, vec3<f32>(3.1, 4.7, 2.3));
    q += vec3<f32>(sin(fase + tempo * 6.1), 0.6 * sin(fase * 1.3 + tempo * 7.3), sin(fase * 0.7 + tempo * 5.3)) * treme;
    return q;
}

@if(MORPH_TARGETS)
fn morph_vertex(vertex_in: UncompressedVertex, instance_index: u32) -> UncompressedVertex  {
    var vertex = vertex_in;
    let first_vertex = mesh[instance_index].first_vertex_index;
    let vertex_index = vertex.index - first_vertex;
    let morph_descriptor_index  = mesh[instance_index].morph_descriptor_index;

    let weight_count = morph::layer_count(morph_descriptor_index);
    for (var i: u32 = 0u; i < weight_count; i ++) {
        let weight = morph::weight_at(i, morph_descriptor_index);
        if weight == 0.0 {
            continue;
        }
        vertex.position += weight * morph_position(vertex_index, i, morph_descriptor_index);
@if(VERTEX_NORMALS)
        vertex.normal += weight * morph_normal(vertex_index, i, morph_descriptor_index);
@if(VERTEX_TANGENTS)
        vertex.tangent += vec4(weight * morph_tangent(vertex_index, i, morph_descriptor_index), 0.0);
    }
    return vertex;
}

@if(MORPH_TARGETS)
fn morph_prev_vertex(vertex_in: UncompressedVertex, instance_index: u32) -> UncompressedVertex {
    var vertex = vertex_in;
    let first_vertex = mesh[instance_index].first_vertex_index;
    let vertex_index = vertex.index - first_vertex;
    let morph_descriptor_index  = mesh[instance_index].morph_descriptor_index;
    let weight_count = morph::layer_count(morph_descriptor_index);
    for (var i: u32 = 0u; i < weight_count; i ++) {
        let weight = morph::prev_weight_at(i, morph_descriptor_index);
        if weight == 0.0 {
            continue;
        }
        vertex.position += weight * morph_position(vertex_index, i, morph_descriptor_index);
    }
    return vertex;
}

@vertex
fn vertex(vertex_no_morph: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let uncompressed_vertex_no_morph = decompress_vertex(vertex_no_morph, vertex_no_morph.instance_index);
@if(MORPH_TARGETS)
    var vertex = morph_vertex(uncompressed_vertex_no_morph, vertex_no_morph.instance_index);
@else
    var vertex = uncompressed_vertex_no_morph;

    let mesh_world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);

@if(SKINNED)
    var world_from_local = skinning::skin_model(
        vertex.joint_indices,
        vertex.joint_weights,
        vertex_no_morph.instance_index
    );
@else
    var world_from_local = mesh_world_from_local;

    let parado = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    out.world_position = vec4<f32>(soprar(parado.xyz, relogio.time), parado.w);
    out.position = position_world_to_clip(out.world_position.xyz);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;

@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;

@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
@if(VERTEX_NORMALS && SKINNED)
    out.world_normal = skinning::skin_normals(world_from_local, vertex.normal);
@elif(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex_no_morph.instance_index
    );

@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex_no_morph.instance_index
    );
}

@if(VERTEX_COLORS)
    out.color = vertex.color;

@if(MOTION_VECTOR_PREPASS) {
@if(MORPH_TARGETS && HAS_PREVIOUS_MORPH)
    let prev_vertex = morph_prev_vertex(uncompressed_vertex_no_morph, vertex_no_morph.instance_index);
@elif(MORPH_TARGETS)
    let prev_vertex = uncompressed_vertex_no_morph;
@else
    let prev_vertex = uncompressed_vertex_no_morph;

@if(SKINNED && HAS_PREVIOUS_SKIN)
    let prev_model = skinning::skin_prev_model(
        prev_vertex.joint_indices,
        prev_vertex.joint_weights,
        vertex_no_morph.instance_index
    );
@elif(SKINNED)
    let prev_model = mesh_functions::get_previous_world_from_local(vertex_no_morph.instance_index);
@else
    let prev_model = mesh_functions::get_previous_world_from_local(vertex_no_morph.instance_index);

    let antes = mesh_functions::mesh_position_local_to_world(
        prev_model,
        vec4<f32>(prev_vertex.position, 1.0)
    );
    out.previous_world_position = vec4<f32>(soprar(antes.xyz, relogio.time - relogio.delta_time), antes.w);
}

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_no_morph.instance_index;

@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_no_morph.instance_index, mesh_world_from_local[3]);

    return out;
}
