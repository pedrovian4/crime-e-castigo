// Vértices da cidade no passe principal: o de sempre, mais o vento nas árvores.
// O passe de profundidade e sombra (vento_prepass.wesl) faz a mesma conta, senão a sombra
// ficaria parada debaixo de uma copa que balança.
import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_functions,
    skinning,
    morph,
    morph::{morph_position, morph_normal, morph_tangent},
    forward_io::{Vertex, UncompressedVertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::globals,
};

// O começo de `Cena` (cena.wesl): só o que o vento usa.
struct Vento {
    // xy: rumo do vento vezes o balanço, em metros, a dez metros do chão; z: tremor das folhas
    agora: vec4<f32>,
    antes: vec4<f32>,
    // x: instante em que `agora` passou a valer; y: inverso da duração da passagem
    passo: vec4<f32>,
}

// O que é do material: o quanto ele balança (x) e treme (y); na gente, o quanto o pano é
// solto (z) e a altura do corpo (w).
struct Proprio {
    balanco: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> proprio: Proprio;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var<storage, read> vento: Vento;

// Rajadas: três ondas cruzam o mapa em rumos e ritmos sem relação entre si, de modo que
// cada árvore pega o vento num momento, e nenhuma repete o balanço da vizinha.
fn soprar(p: vec3<f32>, tempo: f32) -> vec3<f32> {
    if proprio.balanco.x <= 0.0 {
        return p;
    }
    let v = mix(vento.antes, vento.agora, saturate((tempo - vento.passo.x) * vento.passo.y));
    let a = sin(dot(p.xz, vec2<f32>(0.031, 0.017)) - tempo * 0.83);
    let b = sin(dot(p.xz, vec2<f32>(-0.013, 0.041)) - tempo * 1.37 + 1.9);
    let c = sin(dot(p.xz, vec2<f32>(0.067, -0.053)) - tempo * 2.31 + 4.1);
    let rajada = 0.55 + 0.30 * a + 0.22 * a * b + 0.13 * c;
    // O tronco verga mais quanto mais alto, e o pé não sai do lugar.
    let alto = max(p.y - 0.3, 0.0) * 0.1;
    let empurra = v.xy * (rajada * pow(alto, 1.6) * proprio.balanco.x);
    var q = p;
    q.x += empurra.x;
    q.z += empurra.y;
    q.y -= dot(empurra, empurra) / max(2.0 * p.y, 1.0);
    // Tremor das folhas: cada vértice por si.
    let treme = proprio.balanco.y * v.z * (0.35 + rajada);
    let fase = dot(p, vec3<f32>(3.1, 4.7, 2.3));
    q += vec3<f32>(sin(fase + tempo * 6.1), 0.6 * sin(fase * 1.3 + tempo * 7.3), sin(fase * 0.7 + tempo * 5.3)) * treme;
    return q;
}

// Pano de gente: da cintura para baixo a roupa vai com o vento que a pessoa sente (o do tempo
// menos o do próprio passo, que vem na marca da malha) e bate um pouco. O sapato fica onde
// está. Não usa a normal, para os dois passes fazerem a mesma conta: tem de mudar junto
// com a cópia em vento_prepass.wesl.
fn esvoacar(p: vec3<f32>, pe: f32, marca: u32, tempo: f32) -> vec3<f32> {
    let frouxo = proprio.balanco.z;
    if frouxo <= 0.0 {
        return p;
    }
    // Altura no corpo: 0 no chão, 1 no alto da cabeça.
    let h = (p.y - pe) / max(proprio.balanco.w, 0.5);
    // Roupa molhada cola no corpo.
    let molhado = f32((marca >> 13u) & 7u) / 7.0;
    let solta = (1.0 - smoothstep(0.26, 0.58, h)) * smoothstep(0.03, 0.10, h) * frouxo * (1.0 - 0.5 * molhado);
    if solta <= 0.001 {
        return p;
    }
    // Dois bytes com sinal, em décimos de metro por segundo.
    let vento = vec2<f32>(f32(i32(marca << 8u) >> 24u), f32(i32(marca) >> 24u)) * 0.1;
    let forca = length(vento);
    if forca <= 0.01 {
        return p;
    }
    let rumo = vento / forca;
    let fase = dot(p, vec3<f32>(5.0, 7.0, 6.0)) - tempo * (2.5 + forca);
    let bate = 0.012 * solta * saturate(forca * 0.25);
    // Empurra pouco: debaixo da saia há pernas, e pano que voa demais as deixa de fora.
    let d = rumo * (min(forca * 0.020, 0.07) * solta * solta) + vec2<f32>(-rumo.y, rumo.x) * (sin(fase) * bate);
    return p + vec3<f32>(d.x, 0.5 * bate * sin(fase * 1.3 + 1.7), d.y);
}

@if(MORPH_TARGETS)
fn morph_vertex(vertex_in: UncompressedVertex, instance_index: u32) -> UncompressedVertex {
    var vertex = vertex_in;
    let first_vertex = mesh[instance_index].first_vertex_index;
    let vertex_index = vertex.index - first_vertex;
    let morph_descriptor_index = mesh[instance_index].morph_descriptor_index;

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

@if(VERTEX_NORMALS && SKINNED)
    out.world_normal = skinning::skin_normals(world_from_local, vertex.normal);
@if(VERTEX_NORMALS && !SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex_no_morph.instance_index
    );

@if(VERTEX_POSITIONS) {
    let parado = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    let marca = mesh_functions::get_tag(vertex_no_morph.instance_index);
    out.world_position = vec4<f32>(esvoacar(soprar(parado.xyz, globals.time), mesh_world_from_local[3].y, marca, globals.time), parado.w);
    out.position = position_world_to_clip(out.world_position.xyz);
}

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;

@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex_no_morph.instance_index
    );

@if(VERTEX_COLORS)
    out.color = vertex.color;

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_no_morph.instance_index;

@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_no_morph.instance_index, mesh_world_from_local[3]);

    return out;
}
