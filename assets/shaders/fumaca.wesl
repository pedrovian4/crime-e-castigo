// Fumaça de chaminé: bafos que nascem na boca, sobem, crescem e somem, levados pelo vento.
// A malha traz só a boca da chaminé (posição), o canto do bafo (UV) e as sementes (cor).
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{view, globals},
};

struct Fumaca {
    // xy: para onde o vento leva (x leste, y sul); z: densidade
    vento: vec4<f32>,
    cor: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> fumaca: Fumaca;

@vertex
fn vertex(entrada: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(entrada, entrada.instance_index);
    let acaso = v.color;
    // Idade do bafo, de 0 (na boca) a 1 (desfeito). Os bafos de uma pluma andam em fila.
    let t = fract(acaso.r + acaso.g * 7.0 + globals.time * (0.045 + 0.02 * acaso.b));
    let vento = fumaca.vento.xy;
    let forca = length(vento);
    // No ar parado a pluma sobe a prumo; com vento, deita e é levada longe.
    let sobe = (9.0 + 9.0 * acaso.b) * t / (1.0 + 1.6 * forca);
    let leva = vento * (5.0 * t + 22.0 * t * t);
    let giro = acaso.g * 40.0 + globals.time * 0.5;
    let vaga = vec2<f32>(sin(t * 8.0 + giro), cos(t * 6.3 + giro * 1.3)) * (0.9 * t);
    let centro = v.position + vec3<f32>(leva.x + vaga.x, 0.2 + sobe, leva.y + vaga.y);
    let raio = 0.45 + (2.4 + 1.4 * acaso.a) * t;

    let ate = view.world_position - centro;
    let distancia = length(ate);
    let para = ate / distancia;
    let lado = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), para));
    let cima = cross(para, lado);
    let ponto = centro + (lado * (v.uv.x - 0.5) + cima * (v.uv.y - 0.5)) * (2.0 * raio);
    out.world_position = vec4<f32>(ponto, 1.0);
    out.position = position_world_to_clip(ponto);
    out.uv = v.uv;
    // Nasce fino, engrossa e se desfaz; de longe some na bruma.
    let vida = smoothstep(0.0, 0.05, t) * pow(1.0 - t, 1.25);
    let longe = 1.0 - smoothstep(260.0, 420.0, distancia);
    out.color = vec4<f32>(1.0, 1.0, 1.0, vida * longe * fumaca.vento.z * (0.7 + 0.6 * acaso.a));
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let r = length(in.uv - 0.5) * 2.0;
    let forma = 1.0 - smoothstep(0.15, 1.0, r);
    // Um pouco mais clara em cima, onde pega o céu.
    let luz = 0.85 + 0.3 * in.uv.y;
    return vec4<f32>(fumaca.cor.rgb * luz, forma * forma * in.color.a);
}
