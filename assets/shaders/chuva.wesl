// Chuva: riscos presos ao mundo, que se repetem numa caixa em volta da câmera. A malha só
// traz uma semente por risco (a posição, num cubo de lado 1) e os cantos (na UV); quem
// põe cada pingo no lugar é este shader, sem custo de processador.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{view, globals},
};

struct Chuva {
    // xyz: velocidade dos pingos em m/s; w: quanto chove, de 0 a 1
    queda: vec4<f32>,
    // rgb: cor do risco contra o céu; a: opacidade
    cor: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> chuva: Chuva;

const CAIXA: vec3<f32> = vec3<f32>(24.0, 14.0, 24.0);

@vertex
fn vertex(entrada: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(entrada, entrada.instance_index);
    let acaso = v.color;
    // Com chuva fina, só parte dos pingos existe.
    if acaso.g > chuva.queda.w {
        out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let queda = chuva.queda.xyz * (0.8 + 0.4 * acaso.r);
    let livre = v.position * CAIXA + queda * globals.time;
    let camera = view.world_position;
    let centro = camera + (fract((livre - camera) / CAIXA + 0.5) - 0.5) * CAIXA;
    let rumo = normalize(queda);
    let distancia = length(centro - camera);
    // Nesta ordem a face do risco fica de frente para a câmera; na outra o motor a descarta.
    let lado = normalize(cross(centro - camera, rumo));
    // De longe o risco engrossa para não sumir entre os pixels, e clareia em troca.
    let largura = 0.0025 + distancia * 0.0009;
    let comprido = length(queda) * 0.045 * (0.7 + 0.6 * acaso.b);
    let ponto = centro + lado * ((v.uv.x - 0.5) * 2.0 * largura) + rumo * ((v.uv.y - 0.5) * comprido);
    out.world_position = vec4<f32>(ponto, 1.0);
    out.position = position_world_to_clip(ponto);
    out.uv = v.uv;
    // Some nas bordas da caixa, para ninguém ver o pingo trocar de lado.
    let borda = 1.0 - smoothstep(0.38, 0.5, distancia / CAIXA.x);
    out.color = vec4<f32>(1.0, 1.0, 1.0, borda * (0.55 + 0.45 * acaso.a) * min(1.0, 0.004 / largura + 0.35));
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let lado = abs(in.uv.x - 0.5) * 2.0;
    let forma = (1.0 - lado * lado) * smoothstep(0.0, 0.3, in.uv.y) * smoothstep(1.0, 0.55, in.uv.y);
    return vec4<f32>(chuva.cor.rgb, chuva.cor.a * forma * in.color.a);
}
