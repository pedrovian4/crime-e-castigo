// Material único da cidade. O tipo (proprio.ajuste.x) escolhe o tratamento:
// 0 liso (cor dos vértices), 1 texturizado, 2 fachada de reboco, 3 fachada de madeira,
// 4 folhagem, 5 água, 6 céu. As texturas são projetadas pelo espaço do mundo, sem depender de UV;
// a UV das fachadas conta vãos (u) e andares (v), e as janelas são desenhadas aqui.
import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, globals},
    mesh_functions,
    shadows,
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

@if(VIEW_TRANSMISSION_TEXTURE && DEPTH_PREPASS)
import bevy_pbr::render::mesh_view_bindings::{view_transmission_texture, view_transmission_sampler, depth_prepass_texture};

// O que é de cada material e não muda: o resto (`Cena`) é um só para a cidade inteira.
struct Proprio {
    // x: quanto este material balança com o vento; y: quanto treme;
    // na gente, z: quanto o pano é solto, w: a altura do corpo
    balanco: vec4<f32>,
    // x: tipo, y: metros por repetição da textura, z: força do relevo;
    // na gente, w: de que é a peça (1 pele, 2 olhos e dentes, 3 pelos, 4 roupa, 5 tudo junto, de longe)
    ajuste: vec4<f32>,
}

struct Cena {
    // Os três primeiros são do vento e têm de continuar no começo: vento.wesl só declara eles.
    vento: vec4<f32>,
    vento_antes: vec4<f32>,
    passo: vec4<f32>,
    zenite: vec4<f32>,
    horizonte: vec4<f32>,
    // w: força do halo em volta do sol
    clarao: vec4<f32>,
    // direção do sol no céu
    sol: vec4<f32>,
    disco: vec4<f32>,
    // direção de onde vem a luz direta (sol de dia, céu claro na noite branca)
    luz: vec4<f32>,
    ambiente: vec4<f32>,
    ricochete: vec4<f32>,
    janela: vec4<f32>,
    // w: limiar de cobertura das nuvens
    nuvem: vec4<f32>,
    sombra_nuvem: vec4<f32>,
    // x: chão molhado, y: chuva, z: clarão de relâmpago, w: neblina
    clima: vec4<f32>,
    // caminho andado pelas nuvens com o vento: xy da camada alta, zw da baixa
    deriva: vec4<f32>,
    // w: quanto a água dos canais encrespa
    agua: vec4<f32>,
    // x: roupa molhada de quem está na rua, y: lama na barra
    gente: vec4<f32>,
    // a luz direta, na medida em que o motor a soma
    direta: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> proprio: Proprio;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var<storage, read> cena: Cena;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var t_cor: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var s_cor: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var t_normal: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var t_orm: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var t_ruido: texture_2d<f32>;

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Retângulo de borda suave: 1 dentro de [a, b], 0 fora, com transição de largura e.
fn caixa(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, e: vec2<f32>) -> f32 {
    let m = smoothstep(a - e, a + e, p) * (vec2<f32>(1.0) - smoothstep(b - e, b + e, p));
    return m.x * m.y;
}

// Espelho da água. A água é pintada por último, com a cena pronta numa textura; o raio
// refletido anda por ela, de passo cada vez maior, até entrar atrás de alguma coisa. Devolve a
// cor achada e, em alfa, o quanto confiar nela (zero quando o raio sai do quadro).
@if(VIEW_TRANSMISSION_TEXTURE && DEPTH_PREPASS)
fn espelho_da_cena(P: vec3<f32>, R: vec3<f32>, sorte: f32) -> vec4<f32> {
    let origem = view.viewport.xy;
    let tamanho = view.viewport.zw;
    let perto = view.clip_from_view[3][2];
    var antes = 0.0;
    var t = 0.45 + 0.3 * sorte;
    var uv = vec2<f32>(0.0);
    var achou = false;
    for (var k = 0; k < 12; k++) {
        let q = view.clip_from_world * vec4<f32>(P + R * t, 1.0);
        if q.w <= 0.0 {
            return vec4<f32>(0.0);
        }
        let ndc = q.xyz / q.w;
        let la = ndc.xy * vec2<f32>(0.5, -0.5) + 0.5;
        if any(la < vec2<f32>(0.0)) || any(la > vec2<f32>(1.0)) {
            // Saiu do quadro por cima ou pelo lado: o mais provável é que a fachada ou o céu
            // que estavam na borda continuem, então a borda se estica. Por baixo (o raio
            // voltando para quem olha) não há o que aproveitar.
            // Nem quando o raio sobe a pique: aí o que falta ver é céu, não a borda do quadro.
            let rasante = 1.0 - smoothstep(0.22, 0.5, R.y);
            if la.y > 1.0 || k == 0 || rasante <= 0.0 {
                return vec4<f32>(0.0);
            }
            // O ponto em que o raio cruza a borda, entre o último passo dentro e este.
            let fora = max(max(-la.x, la.x - 1.0), -la.y);
            let dentro = min(min(uv.x, 1.0 - uv.x), uv.y);
            let na_borda = clamp(mix(uv, la, dentro / max(dentro + fora, 1e-4)), vec2<f32>(0.004), vec2<f32>(0.996));
            let cor = textureSampleLevel(view_transmission_texture, view_transmission_sampler, (origem + na_borda * tamanho) / vec2<f32>(textureDimensions(view_transmission_texture)), 0.0).rgb;
            return vec4<f32>(cor, 0.7 * rasante);
        }
        uv = la;
        // Profundidade invertida: maior é mais perto.
        let fundo = textureLoad(depth_prepass_texture, vec2<i32>(origem + uv * tamanho), 0);
        if fundo > ndc.z {
            // Atrás de quanto? Se for de muito mais que o passo, o raio só passou por trás de
            // algo fino e próximo (um poste, a mureta), não bateu nele.
            let atras = perto / ndc.z - perto / fundo;
            if atras < (t - antes) * 1.4 + 0.6 {
                achou = true;
                break;
            }
        }
        antes = t;
        t = t * 1.72 + 0.1;
    }
    if achou {
        // Afina o ponto de entrada entre o último passo livre e o primeiro tapado.
        var livre = antes;
        var tapado = t;
        for (var k = 0; k < 4; k++) {
            let meio = 0.5 * (livre + tapado);
            let q = view.clip_from_world * vec4<f32>(P + R * meio, 1.0);
            let ndc = q.xyz / q.w;
            let aqui = ndc.xy * vec2<f32>(0.5, -0.5) + 0.5;
            let fundo = textureLoad(depth_prepass_texture, vec2<i32>(origem + aqui * tamanho), 0);
            if fundo > ndc.z {
                tapado = meio;
                uv = aqui;
            } else {
                livre = meio;
            }
        }
    }
    // Sem bater em nada, o fim do raio já está tão longe que o que se vê ali é o céu ou a
    // cidade distante que a água espelharia.
    let borda = min(min(uv.x, 1.0 - uv.x), uv.y);
    let cor = textureSampleLevel(view_transmission_texture, view_transmission_sampler, (origem + uv * tamanho) / vec2<f32>(textureDimensions(view_transmission_texture)), 0.0).rgb;
    return vec4<f32>(cor, mix(0.7, 1.0, smoothstep(0.0, 0.07, borda)));
}

// Anéis que os pingos abrem na água parada: devolve a inclinação da superfície.
fn pingos(p: vec2<f32>, forca: f32) -> vec2<f32> {
    var soma = vec2<f32>(0.0);
    for (var k = 0; k < 2; k++) {
        let q = p * (2.6 + 1.3 * f32(k)) + f32(k) * 17.3;
        let celula = floor(q);
        let semente = hash12(celula);
        let fase = fract(globals.time * (0.9 + 0.5 * semente) + semente * 7.0);
        let centro = vec2<f32>(hash12(celula + 3.1), hash12(celula + 8.7)) * 0.5 + 0.25;
        let v = fract(q) - centro;
        let d = length(v);
        let raio = fase * 0.42;
        // Com chuva fina, só algumas células têm pingo.
        let anel = sin((d - raio) * 38.0) * smoothstep(0.07, 0.0, abs(d - raio)) * (1.0 - fase) * step(semente, 0.25 + 0.75 * forca);
        soma += v / max(d, 0.001) * anel;
    }
    return soma * 0.55;
}

fn ceu(d: vec3<f32>) -> vec3<f32> {
    let alto = sqrt(max(d.y, 0.0));
    let s = max(dot(d, cena.sol.xyz), 0.0);
    let halo = pow(s, 6.0) * (1.0 - 0.6 * alto) * cena.clarao.w;
    let fundo = mix(cena.horizonte.rgb, cena.zenite.rgb, alto);
    return mix(fundo, cena.clarao.rgb, halo * 0.85) + cena.clarao.rgb * pow(s, 90.0) * cena.clarao.w * 0.5;
}

// Nuvens num plano acima da cidade, iluminadas pelo lado do sol. rgb já misturado ao fundo.
fn nuvens(d: vec3<f32>, fundo: vec3<f32>) -> vec4<f32> {
    let y = max(d.y, 0.0) + 0.09;
    let p = d.xz / y;
    let lod = clamp(-log2(y) - 0.3, 0.0, 5.0);
    let vento = cena.deriva.xy;
    let a = textureSampleLevel(t_ruido, s_cor, p * 0.034 + vento, lod).r;
    let b = textureSampleLevel(t_ruido, s_cor, p * 0.13 + cena.deriva.zw, lod).g;
    let dens = a * 0.7 + b * 0.3;
    let massa = smoothstep(cena.nuvem.w, cena.nuvem.w + 0.2, dens);
    let rumo = normalize(cena.sol.xz + vec2<f32>(0.0001, 0.0));
    let a2 = textureSampleLevel(t_ruido, s_cor, (p + rumo * 0.8) * 0.034 + vento, lod).r;
    let luz = saturate(0.5 + (a - a2) * 3.2 + (1.0 - massa) * 0.35);
    let cor = mix(cena.sombra_nuvem.rgb, cena.nuvem.rgb, luz);
    let alfa = massa * smoothstep(0.0, 0.17, d.y) * 0.93;
    return vec4<f32>(mix(fundo, cor, alfa), alfa);
}

// Desvio de um risco de relâmpago na altura `t`: linha quebrada entre pontos sorteados.
fn quebra(t: f32, semente: f32) -> f32 {
    let i = floor(t);
    let a = hash12(vec2<f32>(i, semente));
    let b = hash12(vec2<f32>(i + 1.0, semente));
    return mix(a, b, fract(t)) - 0.5;
}

// Relâmpago visto no céu: um tronco que desce da nuvem ao horizonte e um galho que se abre
// no meio do caminho. `d` é para onde se olha; passo.z é o rumo do raio, passo.w o brilho.
fn relampago(d: vec3<f32>) -> f32 {
    var lado = atan2(d.z, d.x) - cena.passo.z;
    lado = lado - 6.2831853 * round(lado / 6.2831853);
    let h = d.y;
    if abs(lado) > 0.4 || h > 0.6 || h < -0.02 {
        return 0.0;
    }
    let semente = fract(cena.passo.z * 7.31) * 37.0;
    // Mais largo perto do chão, onde o raio está mais perto de quem olha.
    let abre = 0.35 + 1.6 * (0.6 - h);
    let tronco = (quebra(h * 22.0, semente) * 0.05 + quebra(h * 71.0, semente + 3.0) * 0.016) * abre;
    let galho_de = 0.22 + 0.2 * fract(semente * 0.37);
    let desce = max(galho_de - h, 0.0);
    let galho = tronco + (desce * (0.9 * sign(fract(semente * 0.71) - 0.5)) + quebra(h * 48.0, semente + 9.0) * 0.03 * step(0.001, desce));
    let fio = 0.0016;
    let a = abs(lado - tronco);
    let b = abs(lado - galho);
    let nucleo = smoothstep(fio * 2.2, fio * 0.5, a) + 0.5 * smoothstep(fio * 1.6, fio * 0.4, b) * step(h, galho_de) * step(galho_de - 0.2, h);
    let halo = 0.0022 / (a + 0.0022);
    // Some dentro da nuvem em cima.
    return (nucleo + 0.35 * halo * halo) * smoothstep(0.6, 0.42, h);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var out: FragmentOutput;
    let tipo = proprio.ajuste.x;
    let P = in.world_position.xyz;
    // Troca de nível de detalhe pontilhada, em vez de um salto.
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    if tipo > 5.5 {
        let d = normalize(P - view.world_position.xyz);
        let c = nuvens(d, ceu(d));
        let disco = smoothstep(0.99984, 0.99993, dot(d, cena.sol.xyz)) * (1.0 - c.a);
        // Neblina e chuva tapam o céu a partir do horizonte.
        let baixo = 1.0 - saturate(d.y * 2.5);
        let veu = saturate(cena.clima.w * (0.72 + 0.28 * baixo) + cena.clima.y * 0.6 * baixo);
        var cor = mix(c.rgb + cena.disco.rgb * disco, cena.horizonte.rgb, veu);
        if cena.passo.w > 0.01 {
            cor += vec3<f32>(0.78, 0.86, 1.0) * relampago(d) * cena.passo.w * (1.0 - 0.45 * veu);
        }
        out.color = vec4<f32>(cor, 1.0);
        return out;
    }

    let larg = fwidth(in.uv);
@if(VERTEX_COLORS)
    let semente = in.color.a;
@else
    let semente = 0.0;
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    let Ng = normalize(pbr_input.world_normal);
    let V = pbr_input.V;
    let cidade = cena.horizonte.rgb * vec3<f32>(0.34, 0.29, 0.24);

    var albedo = pbr_input.material.base_color.rgb;
    var rug = pbr_input.material.perceptual_roughness;
    var N = pbr_input.N;
    var oclusao = 1.0;
    var emissao = vec3<f32>(0.0);
    var reflexo = vec3<f32>(0.0);

    if tipo > 4.5 {
        // Água com corrente. Cada vértice traz o rumo (rg) e o quanto está junto do cais (b).
        let t = globals.time;
        let q = P.xz;
@if(VERTEX_COLORS)
        let leva = in.color;
@else
        let leva = vec4<f32>(0.2, 0.55, 0.0, 1.0);
        let fluxo = leva.rg * 2.0 - 1.0;
        let margem = leva.b;
        // A ondulação é arrastada pela corrente. Arrastada sem parar ela se esticaria até
        // virar risco; por isso são duas cópias defasadas de meio ciclo, e cada uma volta ao
        // começo quando a outra está no auge.
        let ciclo = 7.0;
        let f0 = fract(t / ciclo);
        let f1 = fract(t / ciclo + 0.5);
        let troca = abs(1.0 - 2.0 * f0);
        let arrasto = fluxo * 0.9;
        let a0 = q - arrasto * (f0 * ciclo);
        let a1 = q - arrasto * (f1 * ciclo) + vec2<f32>(17.3, 9.1);
        let m0 = textureSample(t_normal, s_cor, a0 * 0.105).xy * 2.0 - 1.0;
        let m1 = textureSample(t_normal, s_cor, a1 * 0.105).xy * 2.0 - 1.0;
        let d0 = textureSample(t_normal, s_cor, a0.yx * 0.29).xy * 2.0 - 1.0;
        let d1 = textureSample(t_normal, s_cor, a1.yx * 0.29).xy * 2.0 - 1.0;
        let marola = mix(m0, m1, troca);
        let miuda = mix(d0, d1, troca);
        // O vento encrespa por cima, mais no meio do leito do que no abrigo do cais.
        let sopro = cena.vento.xy;
        let forca = saturate(length(sopro) * 2.2);
        let rumo_do_vento = sopro / max(length(sopro), 0.001);
        let crespa = textureSample(t_normal, s_cor, q * 0.47 - rumo_do_vento * t * (0.25 + 0.5 * forca)).xy * 2.0 - 1.0;
        let larga = textureSample(t_normal, s_cor, q * 0.019 + t * vec2<f32>(0.004, -0.003)).xy * 2.0 - 1.0;
        let aberto = 1.0 - 0.65 * margem;
        var inclina = (marola * 0.50 + miuda * 0.24 + crespa * (0.10 + 0.55 * forca) * aberto + larga * 0.55 * aberto) * cena.agua.w;
        if cena.clima.y > 0.02 {
            inclina += pingos(q, cena.clima.y) * (0.5 + 0.5 * cena.clima.y);
        }
        N = normalize(vec3<f32>(inclina.x, 1.0, inclina.y));

        // Nata, folhas e lixo: riscas compridas que a corrente leva e o cais junta.
        let rumo = normalize(fluxo + vec2<f32>(0.0002, 0.0));
        let de_traves = vec2<f32>(-rumo.y, rumo.x);
        let r0 = textureSample(t_ruido, s_cor, vec2<f32>(dot(a0, rumo) * 0.011, dot(a0, de_traves) * 0.105)).r;
        let r1 = textureSample(t_ruido, s_cor, vec2<f32>(dot(a1, rumo) * 0.011, dot(a1, de_traves) * 0.105)).r;
        let nata = smoothstep(0.60, 0.78, mix(r0, r1, troca)) * (0.18 + 0.82 * margem);
        // A linha onde a água bate na pedra.
        let beira = smoothstep(0.90, 0.985, margem + 0.035 * marola.x);

        // Água de canal de cidade: escura e esverdeada no meio, parda de lodo junto ao cais.
        let leito = vec3<f32>(0.012, 0.020, 0.019);
        let lodo = vec3<f32>(0.052, 0.055, 0.032);
        var corpo = mix(leito, lodo, margem * margem);
        corpo = mix(corpo, vec3<f32>(0.115, 0.120, 0.090), nata * 0.55);
        corpo = mix(corpo, vec3<f32>(0.17, 0.18, 0.16), beira * 0.6);
        rug = mix(0.07, 0.42, saturate(nata * 0.8 + beira));

        let fres = 0.02 + 0.98 * pow(1.0 - saturate(dot(N, V)), 5.0);
        var R = reflect(-V, N);
        R.y = abs(R.y);
        // Perto do horizonte o que a água espelha são as casas da margem, não o céu;
        // e colada ao cais, o próprio paredão, escuro.
        let linha = smoothstep(0.04, 0.24, R.y);
        var espelho = mix(cidade, nuvens(R, ceu(R)).rgb, linha);
        espelho = mix(espelho, cidade * 0.38, margem * margem * (0.85 - 0.45 * linha));
        // Onde o raio refletido cabe no quadro, a água mostra a cena de verdade: as fachadas
        // da outra margem, o cais, a ponte, quem passa.
@if(VIEW_TRANSMISSION_TEXTURE && DEPTH_PREPASS) {
        // O espelho segue só a ondulação mansa: com a miúda, a imagem vira farelo em vez de
        // se ondular inteira.
        let e0 = textureSampleBias(t_normal, s_cor, a0 * 0.105, 3.0).xy * 2.0 - 1.0;
        let e1 = textureSampleBias(t_normal, s_cor, a1 * 0.105, 3.0).xy * 2.0 - 1.0;
        let mansa = (mix(e0, e1, troca) * 0.75 + larga * 0.45 * aberto) * cena.agua.w;
        var Re = reflect(-V, normalize(vec3<f32>(mansa.x, 1.0, mansa.y)));
        Re.y = abs(Re.y);
        let sorte = fract(52.9829189 * fract(dot(in.position.xy, vec2<f32>(0.06711056, 0.00583715))));
        let achado = espelho_da_cena(P, Re, 0.35 + 0.3 * sorte);
        espelho = mix(espelho, achado.rgb, achado.a);
        // A transmissão do material só existe para a água ser pintada depois da cena.
        pbr_input.material.specular_transmission = 0.0;
        pbr_input.material.ior = 1.0;
}
        reflexo = espelho * fres * (1.0 - 0.6 * saturate(nata + beira));
        albedo = corpo * (1.0 - fres);
    } else if tipo > 3.5 {
        if proprio.ajuste.z > 0.5 {
            // Copa vista de longe: o ruído faz o granulado das folhas e quebra a luz na superfície.
            let n1 = textureSample(t_ruido, s_cor, P.xz * 0.83 + P.y * 0.37).g;
            let n2 = textureSample(t_ruido, s_cor, vec2<f32>(P.x + P.z, P.y) * 1.21).r;
            let folhas = n1 * 0.6 + n2 * 0.4;
            albedo = albedo * (0.35 + 1.3 * folhas);
            N = normalize(N + vec3<f32>(n1 - 0.5, (n1 + n2) * 0.5 - 0.5, n2 - 0.5) * 1.5);
            rug = 0.85;
            oclusao = 0.45 + 0.55 * folhas;
        } else {
            // Ramos recortados: tom desigual pela copa, e a luz que atravessa a folha
            // quando o sol está do outro lado.
            let mancha = textureSample(t_ruido, s_cor, P.xz * 0.13 + P.y * 0.09).r;
            albedo = albedo * (0.72 + 0.56 * mancha);
            rug = 0.8;
            // Só acende o lado da copa que o sol não pega de frente: do lado batido de sol a
            // folha já está clara, e somar as duas coisas estourava em branco.
            let contra = saturate(dot(-V, cena.luz.xyz));
            let de_costas = saturate(0.45 - dot(N, cena.luz.xyz));
            reflexo = albedo * vec3<f32>(0.9, 1.0, 0.45) * cena.ricochete.rgb * (2.6 * contra * contra) * de_costas * view.exposure;
        }
    } else if tipo > 0.5 {
        let parede = abs(Ng.y) < 0.7;
        let T = select(vec3<f32>(1.0, 0.0, 0.0), normalize(vec3<f32>(Ng.z, 0.0, -Ng.x) + vec3<f32>(0.00001, 0.0, 0.0)), parede);
        let B = select(vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, 1.0, 0.0), parede);
        // Relevo negativo marca as peças que trazem UV própria (troncos): nelas a textura
        // segue a malha em vez de ser projetada pelo mundo.
        let projetada = select(P.xz, vec2<f32>(dot(P, T), -P.y), parede) / proprio.ajuste.y;
        let uvd = select(projetada, in.uv, proprio.ajuste.z < 0.0);
        let tc = textureSample(t_cor, s_cor, uvd).rgb;
        let tn = textureSample(t_normal, s_cor, uvd).xyz * 2.0 - 1.0;
        let to = textureSample(t_orm, s_cor, uvd).rgb;
        // Variação larga, para a repetição da textura não aparecer nas praças e empenas.
        let largo = textureSample(t_ruido, s_cor, uvd * 0.047).rgb;
        let mancha = 0.80 + 0.40 * largo.b;
        let tinta = albedo;
        albedo = tinta * tc * mancha;
        rug = to.g;
        oclusao = to.r;
        let nt = vec3<f32>(tn.xy * abs(proprio.ajuste.z), tn.z);
        N = normalize(nt.x * T + nt.y * B + nt.z * Ng);

        if tipo > 1.5 && parede {
            // O tempo na fachada. Cada prédio tem a sua conservação: uns foram caiados no ano
            // passado, outros não veem tinta há vinte anos.
            // Os monumentos e as frentes de loja (semente 1) são de pedra e tinta bem cuidadas.
            let casa = step(semente, 0.9995);
            let pobre = hash12(vec2<f32>(semente * 517.0 + 3.0, 11.0)) * casa;
            let ao_longo = dot(P, T);
            // Lama dos carros e umidade que sobe do chão: barra escura e irregular.
            let barra = (1.0 - smoothstep(0.2, 0.9 + 1.8 * largo.r, P.y)) * (0.30 + 0.45 * pobre) * (0.4 + 0.6 * casa);
            // Escorridos de chuva e fuligem, em riscas verticais.
            let risca = textureSample(t_ruido, s_cor, vec2<f32>(ao_longo * 0.37, P.y * 0.03)).g;
            let escorrido = smoothstep(0.48, 0.85, risca) * (0.12 + 0.30 * pobre) * (0.3 + 0.7 * casa);
            albedo = albedo * (1.0 - 0.6 * barra) * (1.0 - escorrido) * mix(vec3<f32>(1.0), vec3<f32>(0.93, 0.88, 0.78), pobre * largo.g);
            // Reboco caído, com o tijolo à mostra: placas de um ou dois metros, só nas fachadas dos
            // prédios maltratados, e quase todas junto ao chão.
            if tipo < 2.5 && pobre > 0.5 && in.uv.x > -5.0 {
                let pe = fwidth(P.y) + fwidth(ao_longo);
                let bolha = textureSampleLevel(t_ruido, s_cor, vec2<f32>(ao_longo, P.y) * 0.085, log2(max(pe * 0.085 * 256.0, 1.0))).r;
                let falha = 0.62 * bolha + 0.38 * largo.r + 0.10 * (risca - 0.5) - 0.035 * min(P.y, 8.0) + 0.10 * (pobre - 0.75);
                let caido = smoothstep(0.60, 0.612, falha);
                let beira = smoothstep(0.575, 0.60, falha) * (1.0 - caido);
                let miudo = saturate(1.0 - pe * 18.0);
                let fiada = P.y / 0.078;
                let junta = max(smoothstep(0.80, 0.90, fract(fiada)), smoothstep(0.90, 0.97, fract(ao_longo / 0.26 + 0.5 * floor(fiada)))) * miudo;
                let tijolo = mix(vec3<f32>(0.21, 0.085, 0.055), vec3<f32>(0.33, 0.29, 0.25), junta) * (0.75 + 0.5 * largo.b);
                albedo = mix(albedo * (1.0 - 0.35 * beira), tijolo, caido);
                rug = mix(rug, 0.95, caido);
            }
        }

        if tipo > 1.5 && in.uv.x > -5.0 {
            let madeira = tipo > 2.5;
            let uv = in.uv;
            let andar = max(floor(uv.y), 0.0);
            let col = floor(uv.x);
            let f = vec2<f32>(uv.x - col, uv.y - andar);
            let e = clamp(larg, vec2<f32>(0.002), vec2<f32>(0.5));
            let terreo = andar < 0.5;
            let porta = terreo && hash12(vec2<f32>(col, semente * 311.0 + 7.0)) < 0.17;
            var o0 = vec2<f32>(0.30, 0.20);
            var o1 = vec2<f32>(0.70, 0.80);
            if madeira {
                o0 = vec2<f32>(0.29, 0.27);
                o1 = vec2<f32>(0.71, 0.77);
            }
            if porta {
                o0 = vec2<f32>(0.29, -0.30);
                o1 = vec2<f32>(0.71, 0.74);
            }
            // O vidro fica recuado na parede: o que se vê na abertura depende do ângulo.
            let cel = vec2<f32>(3.0, 3.5);
            let prof = select(0.18, 0.32, porta);
            let Vt = vec3<f32>(dot(V, T), V.y, max(dot(V, Ng), 0.18));
            let desl = -Vt.xy / Vt.z * prof / cel;
            let f2 = f + desl;
            let ab = caixa(f, o0, o1, e);
            let dentro = caixa(f2, o0, o1, e);

            // Guarnições da parede em volta da abertura.
            let guarn = mix(tinta, vec3<f32>(0.80, 0.78, 0.71), 0.8) * tc * 1.05;
            let m = vec2<f32>(0.046, 0.036);
            let nao_porta = select(1.0, 0.0, porta);
            let moldura = caixa(f, o0 - m, o1 + m, e);
            let peitoril = caixa(f, vec2<f32>(o0.x - 0.075, o0.y - 0.055), vec2<f32>(o1.x + 0.075, o0.y), e) * nao_porta;
            let sob = caixa(f, vec2<f32>(o0.x - 0.07, o0.y - 0.09), vec2<f32>(o1.x + 0.07, o0.y - 0.055), e) * nao_porta;
            let escorre = caixa(f, vec2<f32>(o0.x - 0.05, o0.y - 0.42), vec2<f32>(o1.x + 0.05, o0.y - 0.06), e)
                * saturate(1.0 - (o0.y - 0.06 - f.y) / 0.36) * (0.5 + 0.5 * sin(f.x * 73.0 + col * 3.0)) * nao_porta;
            let nobre = select(1.0, 0.0, madeira || terreo) * nao_porta;
            let sandrik = caixa(f, vec2<f32>(o0.x - 0.09, o1.y + 0.075), vec2<f32>(o1.x + 0.09, o1.y + 0.12), e) * nobre;
            let sob_sandrik = caixa(f, vec2<f32>(o0.x - 0.08, o1.y + 0.045), vec2<f32>(o1.x + 0.08, o1.y + 0.075), e) * nobre;
            let faixa = (1.0 - smoothstep(0.035 - e.y, 0.035 + e.y, f.y)) * select(1.0, 0.0, terreo || madeira);
            let sob_faixa = smoothstep(0.95 - e.y, 0.95 + e.y, f.y) * select(1.0, 0.0, madeira);

            var pc = albedo;
            if !madeira && terreo && f.y >= 0.0 {
                // Térreo rusticado: fiadas de "pedra" marcadas no reboco.
                let fiada = f.y * 7.0;
                let gy = abs(fract(fiada) - 0.5);
                let gx = abs(fract(f.x * 2.0 + 0.5 * floor(fiada)) - 0.5);
                let sulco = max(smoothstep(0.43 - e.y * 7.0, 0.5, gy), smoothstep(0.465 - e.x * 2.0, 0.5, gx));
                pc = pc * (0.93 - 0.40 * sulco * (1.0 - moldura));
            }
            pc = pc * (1.0 - 0.30 * escorre);
            pc = mix(pc, guarn, max(max(moldura, peitoril), max(sandrik, faixa)));
            pc = pc * (1.0 - 0.42 * max(sob, sob_sandrik)) * (1.0 - 0.25 * sob_faixa * (1.0 - moldura));
            // Soco de pedra junto à calçada.
            let soco = 1.0 - smoothstep(-e.y, e.y, f.y);
            pc = mix(pc, vec3<f32>(0.27, 0.26, 0.25) * tc * mancha, soco);

            // Caixilho, vidros e folha da porta, no plano recuado.
            let g = (f2 - o0) / (o1 - o0);
            let eg = e / (o1 - o0);
            let trav_y = select(0.68, 0.80, porta);
            let borda = 1.0 - caixa(g, vec2<f32>(0.075, 0.05), vec2<f32>(0.925, 0.95), eg);
            let montante = 1.0 - smoothstep(0.03, 0.03 + eg.x, abs(g.x - 0.5));
            let travessa = 1.0 - smoothstep(0.022, 0.022 + eg.y, abs(g.y - trav_y));
            let quadro = max(borda, max(montante, travessa));
            var folha = 0.0;
            var folha_cor = vec3<f32>(0.0);
            if porta {
                folha = 1.0 - smoothstep(trav_y - eg.y, trav_y + eg.y, g.y);
                let almofada = caixa(fract(vec2<f32>(g.x * 2.0, g.y / trav_y * 2.0)), vec2<f32>(0.2, 0.16), vec2<f32>(0.8, 0.84), eg * 2.0);
                let verniz = mix(vec3<f32>(0.11, 0.065, 0.035), vec3<f32>(0.05, 0.085, 0.06), step(0.5, hash12(vec2<f32>(col, semente * 71.0))));
                folha_cor = verniz * (1.0 - 0.35 * almofada) * (1.0 - montante * 0.6);
            }
            let quadro_cor = mix(vec3<f32>(0.62, 0.60, 0.54), vec3<f32>(0.10, 0.065, 0.04), step(0.62, fract(semente * 7.31)));
            let h_j = hash12(vec2<f32>(col, andar) + semente * 53.0);
            let dobra = 0.78 + 0.22 * sin(g.x * 95.0);
            let cortina = step(h_j, 0.45) * smoothstep(0.0, 0.05, abs(g.x - 0.5) - (0.13 + 0.27 * (1.0 - g.y)));
            let vidro_cor = mix(vec3<f32>(0.016, 0.018, 0.022), vec3<f32>(0.46, 0.43, 0.36) * dobra, cortina);

            // Janela acesa: o cômodo fica mais fundo que o vidro e a lâmpada se desloca ao andar.
            let acesa = step(hash12(vec2<f32>(col * 1.7 + 3.1, andar * 2.3) + semente * 97.0), cena.janela.w) * nao_porta;
            let f3 = f + desl * 5.0;
            let dq = (f3 - vec2<f32>(0.42 + 0.16 * h_j, 0.58)) / (o1 - o0);
            let lume = exp(-dot(dq, dq) * 5.0);
            let quente = mix(vec3<f32>(1.0, 0.56, 0.22), vec3<f32>(1.0, 0.74, 0.42), fract(h_j * 13.0));
            let luz_dentro = cena.janela.rgb * quente * mix(0.25 + 1.1 * lume, 0.62 * dobra, cortina);

            var nr = vec3<f32>(0.0, 1.0, 0.0);
            if f2.x < o0.x {
                nr = T;
            } else if f2.x > o1.x {
                nr = -T;
            } else if f2.y > o1.y {
                nr = vec3<f32>(0.0, -1.0, 0.0);
            }
            let fundo_m = ab * dentro;
            let rev = ab * (1.0 - dentro);
            let vid = fundo_m * (1.0 - quadro) * (1.0 - folha);
            let duro = max(quadro, folha);

            var a = pc;
            a = mix(a, guarn * 0.82, rev);
            a = mix(a, mix(mix(vidro_cor, quadro_cor, quadro), folha_cor, folha), fundo_m);
            albedo = a;
            rug = mix(rug, mix(mix(0.04, 0.9, cortina * 0.0), 0.5, duro), fundo_m);
            let vidraca = vec2<f32>(col * 2.0 + step(0.5, g.x), andar * 2.0 + step(trav_y, g.y)) + semente * 31.0;
            let torto = (vec2<f32>(hash12(vidraca), hash12(vidraca + 17.0)) - 0.5) * 0.07;
            let Nv = normalize(Ng + T * torto.x + vec3<f32>(0.0, torto.y, 0.0));
            N = normalize(mix(N, nr, rev));
            N = normalize(mix(N, Nv, fundo_m));
            oclusao = oclusao * (1.0 - 0.4 * rev) * (1.0 - 0.25 * fundo_m);
            emissao = luz_dentro * acesa * vid;

            // A ombreira faz sombra no vidro conforme o rumo da luz.
            let L = cena.luz.xyz;
            let Lt = vec3<f32>(dot(L, T), L.y, dot(L, Ng));
            if Lt.z > 0.03 {
                let fs = f2 + Lt.xy / Lt.z * prof / cel;
                pbr_input.directional_shadow_factor = 1.0 - (1.0 - caixa(fs, o0, o1, vec2<f32>(0.012))) * fundo_m;
            }
            let fr = 0.04 + 0.96 * pow(1.0 - saturate(dot(Nv, V)), 5.0);
            let R = reflect(-V, Nv);
            let linha = smoothstep(0.06, 0.40, R.y);
            reflexo = mix(cidade, ceu(R), linha) * fr * vid * (1.0 - 0.7 * acesa);
        }
    }

    let molhado = cena.clima.x;
    if molhado > 0.01 && tipo < 3.5 && !(tipo < 0.5 && proprio.ajuste.z > 0.0) {
        // Pedra, reboco e madeira molhados escurecem e ganham brilho; no chão plano
        // juntam-se poças, que espelham o céu e se arrepiam com os pingos.
        let agua = molhado * (0.45 + 0.55 * saturate(Ng.y));
        albedo = albedo * mix(1.0, 0.58, agua);
        rug = mix(rug, 0.30, agua * 0.85);
        let nivel = textureSample(t_ruido, s_cor, P.xz * 0.043).r * 0.7 + textureSample(t_ruido, s_cor, P.xz * 0.17 + 0.3).g * 0.3;
        let poca = smoothstep(0.60, 0.66, nivel + 0.22 * molhado - 0.12) * smoothstep(0.93, 0.995, Ng.y) * smoothstep(0.25, 0.6, molhado);
        var espelho = vec3<f32>(0.0, 1.0, 0.0);
        if cena.clima.y > 0.02 {
            let anel = pingos(P.xz, cena.clima.y);
            espelho = normalize(vec3<f32>(anel.x, 1.0, anel.y));
        }
        N = normalize(mix(N, espelho, poca));
        rug = mix(rug, 0.05, poca);
        albedo = albedo * mix(1.0, 0.55, poca);
        let fr = 0.02 + 0.98 * pow(1.0 - saturate(dot(N, V)), 5.0);
        var R = reflect(-V, N);
        R.y = abs(R.y);
        // O brilho da pedra molhada pega só a cor do céu; o espelho inteiro, com nuvens,
        // fica para as poças.
        var espelhado = ceu(R);
        if poca > 0.02 {
            espelhado = mix(cidade, nuvens(R, espelhado).rgb, smoothstep(0.04, 0.24, R.y));
        }
        reflexo = reflexo + espelhado * fr * (poca + 0.25 * agua * (1.0 - poca));
    }

    if tipo < 0.5 && proprio.ajuste.z > 0.0 {
        // Gente. Cada peça do corpo sabe de que é, e cada pessoa traz na marca da malha o
        // estado da pele (`pele.rs`).
        let parte = proprio.ajuste.w;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
        let marca = mesh_functions::get_tag(in.instance_index);
@else
        let marca = 0u;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
        let pe = mesh_functions::get_world_from_local(in.instance_index)[3].y;
@else
        let pe = 0.0;
        let rubor = f32(marca & 31u) / 31.0;
        let palidez = f32((marca >> 5u) & 15u) / 15.0;
        let suor = f32((marca >> 9u) & 15u) / 15.0;
        // Altura no corpo: 0 no chão, 1 no alto da cabeça.
        let corpo = max(proprio.balanco.w, 0.5);
        let h = (P.y - pe) / corpo;
        // A chuva molha primeiro o que olha para cima: ombros, chapéu, o alto da cabeça.
        let molha = saturate(cena.gente.x * 1.8 - (0.5 - 0.5 * N.y) * 0.8);
        var penugem = proprio.ajuste.z;
        var terminador = vec3<f32>(0.0);
        if parte > 0.5 && parte < 1.5 {
            // Pele. O rosto é o que fica do queixo para cima; as mãos coram menos.
            let rosto = smoothstep(0.83, 0.87, h);
            let cora = rubor * (0.25 + 0.75 * rosto);
            // Pouco: pele vermelha demais vira cera.
            albedo = mix(albedo, albedo * vec3<f32>(1.12, 0.84, 0.80), cora * 0.6);
            let cinza = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
            albedo = mix(albedo, vec3<f32>(cinza) * vec3<f32>(1.04, 1.02, 0.95), palidez * 0.32);
            // Suor brilha na testa; a chuva, em tudo. Pele molhada não escurece.
            rug = mix(rug, 0.24, max(suor * rosto * 0.8, molha * 0.85));
            // Pele não é pelúcia: a borda clara fica quase toda para a lã.
            penugem *= 0.3;
            // A passagem da luz para a sombra é larga e vermelha: o vermelho entra mais fundo
            // na pele que o azul.
            let ndl = dot(N, cena.luz.xyz);
            let abre = vec3<f32>(0.36, 0.14, 0.08) * 0.55;
            let envolve = saturate((vec3<f32>(ndl) + abre) / ((1.0 + abre) * (1.0 + abre)));
            let a_mais = max(envolve - vec3<f32>(saturate(ndl)), vec3<f32>(0.0));
            if a_mais.r > 0.004 {
                let fundo = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), in.world_position);
                let sombra = shadows::fetch_directional_shadow(0u, in.world_position, Ng, fundo, in.position.xy);
                terminador = albedo * cena.direta.rgb * a_mais * (sombra * 0.3183 * view.exposure);
            }
        } else if parte > 2.5 && parte < 3.5 {
            // Cabelo e barba: sem o brilho redondo de plástico; molhados, escurecem e brilham.
            albedo = albedo * mix(1.0, 0.6, molha);
            rug = mix(max(rug, 0.62), 0.32, molha);
            penugem *= 0.6 * (1.0 - molha);
        } else if parte > 3.5 {
            // Pano molhado escurece, perde o aveludado e pega um brilho baço. De longe a peça
            // é uma só, com o rosto junto: escurece menos.
            albedo = albedo * mix(1.0, select(0.55, 0.74, parte > 4.5), molha);
            rug = mix(rug, 0.5, molha * 0.7);
            penugem *= 1.0 - 0.85 * molha;
            // A barra pega a lama da rua: uma linha irregular, mais alta depois da chuva.
            let lama = cena.gente.y;
            let ruido = textureSample(t_ruido, s_cor, in.uv * 5.0).r;
            let linha = (0.10 + 0.16 * lama + 0.07 * (ruido - 0.5)) / corpo;
            let suja = (1.0 - smoothstep(linha * 0.55, linha, h)) * (0.3 + 0.7 * lama);
            albedo = mix(albedo, vec3<f32>(0.115, 0.095, 0.075) * mix(1.0, 0.6, cena.gente.x), suja * 0.85);
            rug = mix(rug, mix(0.92, 0.4, cena.gente.x), suja);
        }
        // A luz do céu acende os contornos contra o fundo: muito na lã, pouco na pele.
        let borda = pow(1.0 - saturate(dot(N, V)), 3.0) * penugem;
        reflexo = albedo * (cena.ambiente.rgb + cena.ricochete.rgb) * borda * (0.45 + 0.55 * saturate(N.y + 0.6)) * view.exposure + terminador;
    }

    pbr_input.material.base_color = vec4<f32>(albedo, 1.0);
    pbr_input.material.perceptual_roughness = rug;
    pbr_input.material.emissive = vec4<f32>(emissao, 0.0);
    pbr_input.N = N;
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * oclusao;

    out.color = apply_pbr_lighting(pbr_input);

    // Luz do céu vinda de cima e luz rebatida do chão vinda de baixo: é o que dá volume às sombras.
    let hemisferio = cena.ambiente.rgb * (0.5 + 0.5 * N.y) + cena.ricochete.rgb * (0.5 - 0.5 * N.y);
    let indireta = albedo * hemisferio * pbr_input.diffuse_occlusion * view.exposure;
    out.color = vec4<f32>(out.color.rgb + indireta + reflexo, out.color.a);

    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
