//! Texturas do jogo: conjuntos escaneados lidos do disco e ruídos gerados em código,
//! todos com mipmaps para não cintilar à distância.

use bevy::{
    asset::{RenderAssetUsages, io::file::FileAssetReader},
    image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::mundo::mapa::Sorte;

/// Ruído em três canais que emenda nas bordas: nuvens (r, g) e manchas largas (b).
pub fn ruido() -> Image {
    const LADO: usize = 256;
    let canais = [fbm(LADO, 3, 6, 21), fbm(LADO, 8, 5, 22), fbm(LADO, 4, 4, 23)];
    let dados = (0..LADO * LADO).flat_map(|i| [byte(canais[0][i]), byte(canais[1][i]), byte(canais[2][i]), 255]).collect();
    imagem(LADO, TextureFormat::Rgba8Unorm, dados)
}

/// Mapa de normais de ondulação, também sem emenda. A água soma três leituras dele.
pub fn ondas() -> Image {
    const LADO: usize = 256;
    let altura = fbm(LADO, 5, 5, 31);
    let h = |x: usize, y: usize| altura[(y % LADO) * LADO + x % LADO];
    let dados = (0..LADO * LADO)
        .flat_map(|i| {
            let (x, y) = (i % LADO + LADO, i / LADO + LADO);
            let n = Vec3::new((h(x - 1, y) - h(x + 1, y)) * 14.0, (h(x, y - 1) - h(x, y + 1)) * 14.0, 1.0).normalize();
            [byte(n.x * 0.5 + 0.5), byte(n.y * 0.5 + 0.5), byte(n.z * 0.5 + 0.5), 255]
        })
        .collect();
    imagem(LADO, TextureFormat::Rgba8Unorm, dados)
}

/// Cor, normal e oclusão/rugosidade de `assets/texturas/<nome>`. Se o conjunto faltar,
/// entra um material liso no lugar: o jogo abre do mesmo jeito, só mais pobre.
pub fn conjunto(nome: &str) -> [Image; 3] {
    let pasta = FileAssetReader::get_base_path().join("assets/texturas").join(nome);
    let ler = |arquivo: &str, srgb: bool, reserva: [u8; 4]| {
        let formato = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
        let lida = std::fs::read(pasta.join(arquivo)).ok().and_then(|bytes| {
            let tipo = ImageType::Extension("png");
            let imagem = Image::from_buffer(&bytes, tipo, CompressedImageFormats::NONE, srgb, ImageSampler::Default, RenderAssetUsages::RENDER_WORLD).ok()?;
            let lado = imagem.width() as usize;
            let quadrada = imagem.height() as usize == lado && lado.is_power_of_two() && imagem.texture_descriptor.format == formato;
            imagem.data.filter(|_| quadrada).map(|dados| (lado, dados))
        });
        if lida.is_none() {
            warn!("textura {nome}/{arquivo} ausente ou em formato inesperado");
        }
        let (lado, dados) = lida.unwrap_or_else(|| (4, reserva.repeat(16)));
        imagem(lado, formato, dados)
    };
    [ler("cor.png", true, [205, 205, 205, 255]), ler("normal.png", false, [128, 128, 255, 255]), ler("orm.png", false, [255, 225, 0, 255])]
}

/// Uma imagem quadrada de `assets`, já com os níveis de redução. Serve para o que é pintado
/// fora do jogo, como as tabuletas.
pub fn quadrada(caminho: &str) -> Option<Image> {
    let bytes = std::fs::read(FileAssetReader::get_base_path().join("assets").join(caminho)).ok()?;
    let lida = Image::from_buffer(&bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::RENDER_WORLD).ok()?;
    let lado = lida.width() as usize;
    let serve = lida.height() as usize == lado && lado.is_power_of_two() && lida.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    lida.data.filter(|_| serve).map(|dados| imagem(lado, TextureFormat::Rgba8UnormSrgb, dados))
}

/// Como `quadrada`, para imagens recortadas pelo alfa (folhagem).
pub fn recortada(caminho: &str) -> Option<Image> {
    let bytes = std::fs::read(FileAssetReader::get_base_path().join("assets").join(caminho)).ok()?;
    let lida = Image::from_buffer(&bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::RENDER_WORLD).ok()?;
    let lado = lida.width() as usize;
    let serve = lida.height() as usize == lado && lado.is_power_of_two() && lida.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    lida.data.filter(|_| serve).map(|dados| reduzida(lado, TextureFormat::Rgba8UnormSrgb, dados, Some(128)))
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0) as u8
}

/// Soma de oitavas de ruído de valor numa grade que dá a volta, esticada para 0..1.
fn fbm(lado: usize, celulas: usize, oitavas: u32, semente: u64) -> Vec<f32> {
    let mut soma = vec![0.0_f32; lado * lado];
    let (mut amplitude, mut n) = (1.0, celulas);
    for oitava in 0..oitavas {
        let mut sorte = Sorte::nova(semente * 977 + oitava as u64);
        let grade: Vec<f32> = (0..n * n).map(|_| sorte.entre(0.0, 1.0)).collect();
        let g = |i: usize, j: usize| grade[(j % n) * n + i % n];
        let suave = |t: f32| t * t * (3.0 - 2.0 * t);
        for (i, valor) in soma.iter_mut().enumerate() {
            let (fx, fy) = ((i % lado * n) as f32 / lado as f32, (i / lado * n) as f32 / lado as f32);
            let (x, y) = (fx as usize, fy as usize);
            let (tx, ty) = (suave(fx.fract()), suave(fy.fract()));
            let (a, b) = (g(x, y) + (g(x + 1, y) - g(x, y)) * tx, g(x, y + 1) + (g(x + 1, y + 1) - g(x, y + 1)) * tx);
            *valor += amplitude * (a + (b - a) * ty);
        }
        amplitude *= 0.5;
        n *= 2;
    }
    let (min, max) = soma.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    soma.iter().map(|v| (v - min) / (max - min)).collect()
}

/// Completa a cadeia de mipmaps (média de 2×2) e monta a imagem com repetição e anisotropia.
fn imagem(lado: usize, formato: TextureFormat, dados: Vec<u8>) -> Image {
    reduzida(lado, formato, dados, None)
}

/// A mesma imagem, com os níveis de redução que o glTF não traz. Só quadradas de lado potência de
/// dois e quatro canais de oito bits; das outras, `None`.
pub fn com_mipmaps(original: &Image, recorte: Option<u8>) -> Option<Image> {
    let (lado, formato) = (original.width() as usize, original.texture_descriptor.format);
    let dados = original.data.as_ref()?;
    (original.height() as usize == lado && lado.is_power_of_two() && dados.len() == lado * lado * 4)
        .then(|| reduzida(lado, formato, dados.clone(), recorte))
}

/// Monta a imagem com todos os níveis de redução. Com `recorte`, o alfa de cada nível é
/// reforçado até cobrir a mesma área que no original: sem isso as folhas rareiam de longe.
fn reduzida(lado: usize, formato: TextureFormat, mut dados: Vec<u8>, recorte: Option<u8>) -> Image {
    let cobre = |nivel: &[u8], corte: f32, ganho: f32| nivel.chunks_exact(4).filter(|p| p[3] as f32 * ganho >= corte).count() as f32 / (nivel.len() / 4) as f32;
    let alvo = recorte.map(|corte| cobre(&dados, corte as f32, 1.0));
    let (mut inicio, mut tam, mut niveis) = (0, lado, 1);
    while tam > 1 {
        let meio = tam / 2;
        let mut menor = Vec::with_capacity(meio * meio * 4);
        for i in 0..meio * meio * 4 {
            let (k, x, y) = (i % 4, i / 4 % meio * 2, i / 4 / meio * 2);
            let p = |dx: usize, dy: usize| dados[inicio + ((y + dy) * tam + x + dx) * 4 + k] as u32;
            menor.push(((p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4) as u8);
        }
        if let (Some(corte), Some(alvo)) = (recorte, alvo) {
            let (mut pouco, mut muito) = (1.0_f32, 16.0_f32);
            for _ in 0..12 {
                let ganho = (pouco + muito) * 0.5;
                if cobre(&menor, corte as f32, ganho) < alvo { pouco = ganho } else { muito = ganho }
            }
            for p in menor.chunks_exact_mut(4) {
                p[3] = (p[3] as f32 * muito).min(255.0) as u8;
            }
        }
        inicio = dados.len();
        dados.extend(menor);
        tam = meio;
        niveis += 1;
    }
    let mut imagem = Image::new_uninit(
        Extent3d { width: lado as u32, height: lado as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        formato,
        RenderAssetUsages::RENDER_WORLD,
    );
    imagem.data = Some(dados);
    imagem.texture_descriptor.mip_level_count = niveis;
    imagem.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    imagem
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_ruido_emenda_e_usa_a_faixa_toda() {
        let r = fbm(64, 4, 4, 5);
        assert!(r.iter().any(|v| *v < 0.05) && r.iter().any(|v| *v > 0.95));
        // Vizinhos através da borda diferem tanto quanto vizinhos do meio.
        let salto = |a: usize, b: usize| (0..64).map(|y| (r[y * 64 + a] - r[y * 64 + b]).abs()).sum::<f32>() / 64.0;
        assert!(salto(63, 0) < salto(31, 32) * 2.5 + 0.01);
    }

    #[test]
    fn mipmaps_vao_ate_um_pixel() {
        let imagem = imagem(8, TextureFormat::Rgba8Unorm, vec![200; 8 * 8 * 4]);
        assert_eq!(imagem.texture_descriptor.mip_level_count, 4);
        assert_eq!(imagem.data.unwrap().len(), (64 + 16 + 4 + 1) * 4);
    }
}
