"""Operações de textura do pipeline de gente (PIL + numpy, sem bpy).

Tudo trabalha com arrays float32 RGBA em 0..1 (espaço sRGB, como os arquivos vêm).
- ler/gravar com redimensionamento;
- recolorir roupa moderna para lã escura, linho cru etc. (tingir, multiplicar, sujar, trocar matiz);
- montar atlas em grade (várias peças num material só) devolvendo o retângulo UV de cada célula.
"""
import math
import os

import numpy as np
from PIL import Image

Image.MAX_IMAGE_PIXELS = 400_000_000   # texturas de 8k existem nos pacotes


# ------------------------------------------------------------------ entrada e saída

def ler(caminho, lado=None):
    """Lê imagem como RGBA float 0..1, opcionalmente reduzida para caber em lado×lado."""
    im = Image.open(caminho)
    im = im.convert("RGBA")
    if lado and (im.width > lado or im.height > lado):
        im = im.resize((lado, lado), Image.LANCZOS)
    return np.asarray(im, dtype=np.float32) / 255.0


def redimensionar(arr, largura, altura):
    im = Image.fromarray((np.clip(arr, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA")
    im = im.resize((int(largura), int(altura)), Image.LANCZOS)
    return np.asarray(im, dtype=np.float32) / 255.0


def gravar(arr, caminho, alfa=False, qualidade=88):
    """Grava PNG (com alfa) ou JPEG (opaco), conforme a extensão do caminho."""
    u8 = (np.clip(arr, 0, 1) * 255 + 0.5).astype(np.uint8)
    os.makedirs(os.path.dirname(caminho), exist_ok=True)
    if caminho.lower().endswith((".jpg", ".jpeg")):
        Image.fromarray(u8[..., :3], "RGB").save(caminho, quality=qualidade, subsampling=1)
    elif alfa:
        Image.fromarray(u8, "RGBA").save(caminho, optimize=True)
    else:
        Image.fromarray(u8[..., :3], "RGB").save(caminho, optimize=True)
    return caminho


def cor_solida(cor, lado=8):
    a = np.ones((lado, lado, 4), np.float32)
    a[..., :3] = cor[:3]
    return a


def normal_plano(lado=8):
    a = np.ones((lado, lado, 4), np.float32)
    a[..., 0] = 0.5
    a[..., 1] = 0.5
    a[..., 2] = 1.0
    return a


def tem_alfa(arr, limiar=0.98, fracao=0.003):
    """A textura usa transparência de verdade? (mais que `fracao` dos pixels abaixo de `limiar`)"""
    return float((arr[..., 3] < limiar).mean()) > fracao


# ------------------------------------------------------------------ cor

def _lum(rgb):
    return rgb[..., 0] * 0.299 + rgb[..., 1] * 0.587 + rgb[..., 2] * 0.114


def tingir(arr, cor, forca=1.0, contraste=1.0, mascara=None, uso=None, lum_max=None, lum_min=None):
    """Troca a cor mantendo o sombreado: luminância relativa × cor alvo.

    `cor` é sRGB 0..1. `contraste` >1 acentua dobras pintadas, <1 achata.
    `mascara` (HxW 0..1) limita onde a troca acontece.
    `uso` (HxW 0..1) diz que parte da imagem a malha usa: a luminância de referência é medida só ali
    (senão o fundo branco/preto da textura puxa a cor para o lado errado).
    `lum_max` / `lum_min` restringem a troca aos pixels mais escuros / mais claros que o valor (borda
    suave): é como se tinge o pano escuro de um terno sem escurecer a camisa branca, ou o contrário.
    """
    rgb = arr[..., :3]
    lum = _lum(rgb)
    if lum_max is not None or lum_min is not None:
        m = np.ones_like(lum)
        if lum_max is not None:
            m = m * np.clip((lum_max + 0.04 - lum) / 0.08, 0, 1)
        if lum_min is not None:
            m = m * np.clip((lum - lum_min + 0.04) / 0.08, 0, 1)
        mascara = m if mascara is None else mascara * m
    peso = arr[..., 3] if arr.shape[-1] == 4 else np.ones_like(lum)
    if uso is not None and uso.shape == lum.shape and uso.sum() > 16:
        peso = peso * uso
    if mascara is not None and float((peso * mascara).sum()) > 16:
        peso = peso * mascara
    ref = float((lum * peso).sum() / max(peso.sum(), 1e-6))
    ref = max(ref, 0.04)
    rel = lum / ref
    rel = 1.0 + (rel - 1.0) * contraste
    rel = np.clip(rel, 0.0, 2.2)
    novo = np.clip(rel[..., None] * np.asarray(cor, np.float32)[None, None, :3], 0, 1)
    f = forca if mascara is None else forca * mascara[..., None]
    out = arr.copy()
    out[..., :3] = rgb * (1 - f) + novo * f
    return out


def multiplicar(arr, cor):
    out = arr.copy()
    out[..., :3] = np.clip(out[..., :3] * np.asarray(cor, np.float32)[None, None, :3], 0, 1)
    return out


def dessaturar(arr, quanto):
    out = arr.copy()
    lum = _lum(arr[..., :3])[..., None]
    out[..., :3] = arr[..., :3] * (1 - quanto) + lum * quanto
    return out


def clarear(arr, quanto):
    """quanto>0 mistura com branco; <0 com preto."""
    out = arr.copy()
    if quanto >= 0:
        out[..., :3] = arr[..., :3] * (1 - quanto) + quanto
    else:
        out[..., :3] = arr[..., :3] * (1 + quanto)
    return out


def _hsv(rgb):
    mx = rgb.max(-1)
    mn = rgb.min(-1)
    d = mx - mn
    h = np.zeros_like(mx)
    m = d > 1e-6
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    i = m & (mx == r)
    h[i] = ((g - b)[i] / d[i]) % 6
    i = m & (mx == g) & ~(mx == r)
    h[i] = (b - r)[i] / d[i] + 2
    i = m & (mx == b) & ~(mx == r) & ~(mx == g)
    h[i] = (r - g)[i] / d[i] + 4
    s = np.where(mx > 1e-6, d / np.maximum(mx, 1e-6), 0)
    return h / 6.0, s, mx


def mascara_matiz(arr, matiz, largura=0.08, sat_min=0.35, val_min=0.15):
    """Máscara (0..1, borda suave) dos pixels de um matiz (0..1; vermelho=0, verde=0.33, azul=0.66)
    com saturação acima de sat_min. Serve para trocar só a cor principal de uma peça e deixar o resto
    (cinto, botões, filetes), ou só os emblemas coloridos de um uniforme."""
    h, s, v = _hsv(arr[..., :3])
    dh = np.abs(((h - matiz + 0.5) % 1.0) - 0.5)
    m_h = np.clip((largura * 1.25 - dh) / max(largura * 0.25, 1e-4), 0, 1)
    m_s = np.clip((s - sat_min * 0.75) / max(sat_min * 0.25, 1e-4), 0, 1)
    m_v = np.clip((v - val_min * 0.75) / max(val_min * 0.25, 1e-4), 0, 1)
    return (m_h * m_s * m_v).astype(np.float32)


def ruido(lado, semente=0, oitavas=(4, 9, 21, 47), pesos=(0.4, 0.3, 0.2, 0.1)):
    """Ruído de valor suave em 0..1 (grades aleatórias ampliadas e somadas)."""
    rng = np.random.default_rng(semente)
    tot = np.zeros((lado, lado), np.float32)
    for n, p in zip(oitavas, pesos):
        g = rng.random((n, n)).astype(np.float32)
        im = Image.fromarray((g * 255).astype(np.uint8), "L").resize((lado, lado), Image.BICUBIC)
        tot += np.asarray(im, np.float32) / 255.0 * p
    tot -= tot.min()
    tot /= max(tot.max(), 1e-6)
    return tot


def sujar(arr, intensidade=0.3, semente=0, cor=(0.42, 0.36, 0.28), mapa=None):
    """Roupa surrada: manchas largas mais escuras e amarronzadas, desbotado geral e um grão fino.

    `mapa` (0..1, mesmo tamanho da imagem) diz onde vai a mancha. Ele vem da malha (ruído em 3D
    levado para o espaço UV), porque mancha gerada direto na textura quebra nas costuras UV.
    """
    h, w = arr.shape[:2]
    if mapa is not None and mapa.shape == (h, w):
        manchas = np.clip(mapa, 0, 1) * min(1.0, intensidade)
    else:
        manchas = np.zeros((h, w), np.float32)
    out = dessaturar(arr, 0.25 * min(1.0, intensidade))
    rgb = out[..., :3]
    alvo = rgb * np.asarray(cor, np.float32)[None, None, :] * 1.3
    rgb = rgb * (1 - manchas[..., None]) + alvo * manchas[..., None]
    rng = np.random.default_rng(semente + 7)
    grao = (rng.random((h, w)).astype(np.float32) - 0.5) * 0.06 * intensidade
    out[..., :3] = np.clip(rgb + grao[..., None], 0, 1)
    return out


def respingar(arr, cores, n=70, raio=(0.004, 0.022), semente=0, forca=0.92):
    """Respingos e pinceladas de tinta (roupa de pintor de paredes): manchas redondas e alguns
    borrões alongados, em cores sorteadas de `cores`. `raio` é fração do lado da textura."""
    from PIL import ImageDraw, ImageFilter
    h, w = arr.shape[:2]
    rng = np.random.default_rng(semente + 31)
    out = arr.copy()
    for cor in cores:
        m = Image.new("L", (w, h), 0)
        d = ImageDraw.Draw(m)
        for _ in range(max(1, n // len(cores))):
            x, y = rng.random() * w, rng.random() * h
            r = (raio[0] + (raio[1] - raio[0]) * rng.random() ** 2.5) * w
            if rng.random() < 0.25:          # pincelada: várias bolhas em fila
                ang = rng.random() * 6.283
                for k in range(int(4 + rng.random() * 8)):
                    cx, cy = x + math.cos(ang) * k * r * 0.9, y + math.sin(ang) * k * r * 0.9
                    rr = r * (0.6 + 0.5 * rng.random())
                    d.ellipse((cx - rr, cy - rr, cx + rr, cy + rr), fill=255)
            else:
                d.ellipse((x - r, y - r, x + r, y + r), fill=255)
                for _k in range(int(rng.random() * 5)):       # gotas em volta
                    gx, gy = x + rng.normal() * r * 2.5, y + rng.normal() * r * 2.5
                    gr = r * (0.12 + 0.25 * rng.random())
                    d.ellipse((gx - gr, gy - gr, gx + gr, gy + gr), fill=255)
        a = np.asarray(m.filter(ImageFilter.GaussianBlur(max(0.6, w / 1400.0))), np.float32) / 255.0 * forca
        out[..., :3] = out[..., :3] * (1 - a[..., None]) + np.asarray(cor, np.float32)[None, None, :3] * a[..., None]
    return out


def marcar(arr, mapa, cor, forca=0.5, modo="misturar"):
    """Pinta uma marca na pele (rubor, nariz vermelho, barba por fazer) onde `mapa` (0..1) manda.
    modo "misturar": mistura com a cor; "multiplicar": escurece multiplicando pela cor."""
    h, w = arr.shape[:2]
    if mapa.shape != (h, w):
        mapa = np.asarray(Image.fromarray((np.clip(mapa, 0, 1) * 255).astype(np.uint8)).resize((w, h), Image.BILINEAR),
                          np.float32) / 255.0
    m = (np.clip(mapa, 0, 1) * forca)[..., None]
    c = np.asarray(cor, np.float32)[None, None, :3]
    out = arr.copy()
    if modo == "multiplicar":
        out[..., :3] = arr[..., :3] * (1 - m) + arr[..., :3] * c * m
    else:
        out[..., :3] = arr[..., :3] * (1 - m) + c * m
    return out


def tecido(lado, cor, semente=0, xadrez=None, fios=150):
    """Textura de pano gerada do zero (para peças que o pipeline fabrica, como o xale): cor lisa com
    trama, leve variação de tom e, com `xadrez`=(cor2, n), riscas cruzadas."""
    rng = np.random.default_rng(semente)
    a = np.ones((lado, lado, 4), np.float32)
    a[..., :3] = np.asarray(cor, np.float32)[None, None, :3]
    a[..., :3] *= (0.88 + 0.24 * ruido(lado, semente + 3))[..., None]
    if xadrez:
        cor2, n = xadrez
        y = np.arange(lado, dtype=np.float32)[:, None] / lado
        x = np.arange(lado, dtype=np.float32)[None, :] / lado
        fx = (np.abs(((x * n) % 1.0) - 0.5) < 0.09).astype(np.float32)
        fy = (np.abs(((y * n) % 1.0) - 0.5) < 0.09).astype(np.float32)
        m = np.clip(fx + fy, 0, 1)[..., None] * 0.75
        a[..., :3] = a[..., :3] * (1 - m) + np.asarray(cor2, np.float32)[None, None, :3] * m
    a = trama(a, 0.22, fios, semente)
    a[..., :3] = np.clip(a[..., :3] + (rng.random((lado, lado, 1)).astype(np.float32) - 0.5) * 0.03, 0, 1)
    return a


def trama(arr, forca=0.10, fios=180, semente=0):
    """Sobrepõe uma trama de tecido (urdidura × trama) para pano liso não parecer plástico."""
    h, w = arr.shape[:2]
    y = np.arange(h, dtype=np.float32)[:, None] / h
    x = np.arange(w, dtype=np.float32)[None, :] / w
    t = (np.sin(x * fios * 2 * math.pi) * 0.5 + 0.5) * (np.sin(y * fios * 2 * math.pi) * 0.5 + 0.5)
    rng = np.random.default_rng(semente)
    t = t + (rng.random((h, w)).astype(np.float32) - 0.5) * 0.6
    out = arr.copy()
    out[..., :3] = np.clip(arr[..., :3] * (1 + (t[..., None] - 0.5) * forca), 0, 1)
    return out


def achatar_alfa(arr, fundo=None):
    """Compõe sobre a cor média (ou `fundo`) e devolve opaco. Para peças que não precisam de recorte."""
    a = arr[..., 3:4]
    if fundo is None:
        peso = max(float(a.sum()), 1e-6)
        fundo = (arr[..., :3] * a).sum((0, 1)) / peso
    out = arr.copy()
    out[..., :3] = arr[..., :3] * a + np.asarray(fundo, np.float32)[None, None, :3] * (1 - a)
    out[..., 3] = 1.0
    return out


def _dilatar(rgb, valido, passos):
    """Espalha a cor dos pixels válidos para os vizinhos inválidos, `passos` pixels para fora."""
    rgb = rgb.copy()
    a = valido.astype(np.float32)
    for _ in range(passos):
        soma = np.zeros_like(rgb)
        cont = np.zeros_like(a)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)):
            soma += np.roll(rgb * a[..., None], (dy, dx), (0, 1))
            cont += np.roll(a, (dy, dx), (0, 1))
        novo = (a < 0.5) & (cont > 0)
        if not novo.any():
            break
        rgb[novo] = soma[novo] / cont[novo][:, None]
        a = np.maximum(a, novo.astype(np.float32))
    return rgb, a


def sangrar(arr, passos=6):
    """Espalha a cor dos pixels opacos para dentro dos transparentes (evita halo escuro no recorte
    e nos mipmaps de cabelo/barba). Não mexe no alfa."""
    rgb, a = _dilatar(arr[..., :3], arr[..., 3] > 0.05, passos)
    falta = a < 0.5
    if falta.any() and (~falta).any():
        rgb[falta] = rgb[~falta].mean(0)
    out = arr.copy()
    out[..., :3] = rgb
    return out


def expandir_ilhas(arr, uso, passos=10):
    """Estende a cor das ilhas UV para o fundo não usado da textura. Sem isso o fundo (branco, preto)
    vaza nas costuras quando a textura é reduzida, entra num atlas ou a malha é decimada."""
    if uso is None or uso.shape != arr.shape[:2] or uso.sum() < 16:
        return arr
    valido = uso > 0.5
    rgb, a = _dilatar(arr[..., :3], valido, passos)
    falta = a < 0.5
    if falta.any():
        rgb[falta] = rgb[valido].mean(0)
    out = arr.copy()
    out[..., :3] = rgb
    return out


def aplicar_ops(arr, ops, semente=0, uso=None, mapa_sujo=None):
    """Aplica uma lista de operações declaradas nos personagens: [("tingir", cor, {...}), ...]."""
    for op in ops or ():
        nome, args = op[0], op[1:]
        kw = {}
        if args and isinstance(args[-1], dict):
            kw = dict(args[-1])
            args = args[:-1]
        if "caixa" in kw:
            # {"caixa": (u0, v0, u1, v1)}: a operação de cor só vale nesse retângulo da imagem
            # (0,0 = canto de cima à esquerda); serve para gravata, colarinho, botões
            u0, v0, u1, v1 = kw.pop("caixa")
            h, w = arr.shape[:2]
            cx = np.zeros((h, w), np.float32)
            cx[int(v0 * h):int(v1 * h), int(u0 * w):int(u1 * w)] = 1.0
            kw["mascara"] = cx
        if nome == "tingir":
            arr = tingir(arr, *args, uso=uso, **kw)
        elif nome == "multiplicar":
            arr = multiplicar(arr, *args)
        elif nome == "dessaturar":
            arr = dessaturar(arr, *args)
        elif nome == "clarear":
            arr = clarear(arr, *args)
        elif nome == "sujar":
            kw.setdefault("semente", semente)
            kw.setdefault("mapa", mapa_sujo)
            arr = sujar(arr, *args, **kw)
        elif nome == "trama":
            kw.setdefault("semente", semente)
            arr = trama(arr, *args, **kw)
        elif nome == "respingar":
            # ("respingar", [cor1, cor2...], {n, raio}): tinta de parede na roupa
            kw.setdefault("semente", semente)
            arr = respingar(arr, *args, **kw)
        elif nome == "trocar_matiz":
            # ("trocar_matiz", matiz, cor_nova, {largura, sat_min})
            matiz, cor = args[0], args[1]
            contraste = kw.pop("contraste", 1.0)
            m = mascara_matiz(arr, matiz, **kw)
            arr = tingir(arr, cor, mascara=m, uso=uso, contraste=contraste)
        elif nome == "liso":
            # ("liso", cor, {"resto": 0.2}): apaga a estampa. Fica a cor lisa com um resto do
            # sombreado original (dobras pintadas), medido em relação à média da área usada.
            cor = np.asarray(args[0], np.float32)
            resto = kw.get("resto", 0.2)
            lum = arr[..., :3].mean(-1)
            ref = float(lum[uso > 0.5].mean()) if uso is not None and (uso > 0.5).any() else float(lum.mean())
            fator = 1.0 + resto * (np.clip(lum / max(ref, 1e-3), 0.3, 1.7) - 1.0)
            arr = arr.copy()
            arr[..., :3] = np.clip(cor[None, None, :] * fator[..., None], 0, 1)
        elif nome == "tingir_faixa_v":
            # ("tingir_faixa_v", v0, v1, cor): só as linhas entre v0 e v1 da imagem (0 = topo)
            v0, v1, cor = args[0], args[1], args[2]
            h = arr.shape[0]
            m = np.zeros(arr.shape[:2], np.float32)
            m[int(v0 * h):int(v1 * h), :] = 1.0
            arr = tingir(arr, cor, mascara=m, uso=uso, **kw)
        else:
            raise ValueError("operação de textura desconhecida: %r" % (nome,))
    return arr


# ------------------------------------------------------------------ atlas

def grade(n):
    """(colunas, linhas) de uma grade para n peças."""
    if n <= 1:
        return 1, 1
    if n == 2:
        return 2, 1
    if n <= 4:
        return 2, 2
    if n <= 6:
        return 3, 2
    if n <= 9:
        return 3, 3
    return 4, int(math.ceil(n / 4))


def montar_atlas(imagens, lado, margem=3, layout=None, alto=None):
    """Junta imagens numa textura lado×lado (ou lado×alto).

    `layout` opcional: lista de retângulos (x0, y0, x1, y1) em fração 0..1 com origem no canto
    superior esquerdo, um por imagem; sem ele usa grade uniforme.
    Devolve (atlas, [retângulo UV (u0, v0, u1, v1) de cada imagem, origem embaixo como no glTF/Blender]).
    Cada célula é preenchida inteira (a imagem é esticada para ela), com `margem` pixels de borda
    repetida para o mipmap não puxar cor do vizinho.
    """
    n = len(imagens)
    if layout is None:
        cols, lins = grade(n)
        layout = []
        for i in range(n):
            c, l = i % cols, i // cols
            layout.append((c / cols, l / lins, (c + 1) / cols, (l + 1) / lins))
    alto = alto or lado
    atlas = np.zeros((alto, lado, 4), np.float32)
    atlas[..., 3] = 1.0
    uvs = []
    for im, (fx0, fy0, fx1, fy1) in zip(imagens, layout):
        x0, y0, x1, y1 = int(round(fx0 * lado)), int(round(fy0 * alto)), int(round(fx1 * lado)), int(round(fy1 * alto))
        w, h = x1 - x0, y1 - y0
        mi = margem if (w < lado or h < alto) else 0
        wi, hi = max(w - 2 * mi, 1), max(h - 2 * mi, 1)
        r = redimensionar(im, wi, hi)
        if mi:
            r = np.pad(r, ((mi, mi), (mi, mi), (0, 0)), mode="edge")
        atlas[y0:y0 + h, x0:x0 + w] = r[:h, :w]
        u0 = (x0 + mi) / lado
        u1 = (x0 + mi + wi) / lado
        v1 = 1.0 - (y0 + mi) / alto
        v0 = 1.0 - (y0 + mi + hi) / alto
        uvs.append((u0, v0, u1, v1))
    return atlas, uvs
