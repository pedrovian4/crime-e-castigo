"""Texturas do cavalo calculadas direto da escultura implícita, sem render.

Para cada texel do mapa UV da malha de jogo: acha o ponto correspondente na malha, leva-o para a
superfície da escultura, e dali tira a normal fina (mapa de normais em espaço tangente), a oclusão
(sombreado pintado) e a cor (regras por região: focinho, olhos, cascos, extremidades).

O espaço tangente é o da própria malha exportada (MikkTSpace, lido de mesh.calc_tangents()), e a
codificação é a inversa exata do que o jogo faz: n = x*T + y*sinal*cross(N, T) + z*N, com T e N
interpolados sem normalizar.

Convenção de imagem do Blender: linha 0 embaixo; texel (i, j) tem uv = ((j + .5) / W, (i + .5) / H).
"""
import numpy as np


def rasterizar(uv, W, H, folga=0.0):
    """uv: (T, 3, 2). Devolve (face[H, W] int32 com -1 no vazio, bary[H, W, 3] float32)."""
    face = np.full((H, W), -1, np.int32)
    bary = np.zeros((H, W, 3), np.float32)
    px = uv[:, :, 0] * W - 0.5
    py = uv[:, :, 1] * H - 0.5
    for t in range(len(uv)):
        x0, x1 = int(np.floor(px[t].min() - folga)), int(np.ceil(px[t].max() + folga))
        y0, y1 = int(np.floor(py[t].min() - folga)), int(np.ceil(py[t].max() + folga))
        x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, W - 1), min(y1, H - 1)
        if x1 < x0 or y1 < y0:
            continue
        ax, ay, bx, by, cx, cy = px[t, 0], py[t, 0], px[t, 1], py[t, 1], px[t, 2], py[t, 2]
        den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(den) < 1e-12:
            continue
        X, Y = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
        l0 = ((by - cy) * (X - cx) + (cx - bx) * (Y - cy)) / den
        l1 = ((cy - ay) * (X - cx) + (ax - cx) * (Y - cy)) / den
        l2 = 1 - l0 - l1
        e = folga / max(1.0, np.sqrt(abs(den)))
        m = (l0 >= -e) & (l1 >= -e) & (l2 >= -e)
        # não sobrescreve texel já coberto por dentro de outro triângulo
        dentro = (l0 >= 0) & (l1 >= 0) & (l2 >= 0)
        sub = face[y0:y1 + 1, x0:x1 + 1]
        escreve = m & ((sub < 0) | dentro)
        sub[escreve] = t
        bsub = bary[y0:y1 + 1, x0:x1 + 1]
        bsub[escreve] = np.stack([l0, l1, l2], -1)[escreve]
    return face, bary


def dilatar(img, cheio, passos=12):
    """Espalha as cores das ilhas para o vazio em volta (evita vazamento nas emendas e nos mipmaps)."""
    img = img.copy()
    cheio = cheio.copy()
    for _ in range(passos):
        if cheio.all():
            break
        soma = np.zeros_like(img, dtype=np.float32)
        cont = np.zeros(cheio.shape, np.float32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)):
            c = np.roll(np.roll(cheio, dy, 0), dx, 1)
            v = np.roll(np.roll(img, dy, 0), dx, 1)
            if dy == 1:
                c[0] = False
            if dy == -1:
                c[-1] = False
            if dx == 1:
                c[:, 0] = False
            if dx == -1:
                c[:, -1] = False
            soma += v * c[..., None]
            cont += c
        novo = (~cheio) & (cont > 0)
        img[novo] = (soma[novo] / cont[novo][:, None]).astype(img.dtype)
        cheio |= novo
    return img


def quadros(me, lado_esquerdo=True):
    """Lê da malha do Blender (triangulada, com UV e calc_tangents feito) o que o assador precisa.

    Devolve dict com, por triângulo (só os do lado x > 0 se lado_esquerdo): P (T,3,3) no sistema do
    glTF, N, Tg (T,3,3), sinal (T,3), uv (T,3,2).
    """
    nl = len(me.loops)
    co = np.zeros(len(me.vertices) * 3, np.float32)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    vi = np.zeros(nl, np.int32)
    me.loops.foreach_get("vertex_index", vi)
    nor = np.zeros(nl * 3, np.float32)
    me.loops.foreach_get("normal", nor)
    tan = np.zeros(nl * 3, np.float32)
    me.loops.foreach_get("tangent", tan)
    sig = np.zeros(nl, np.float32)
    me.loops.foreach_get("bitangent_sign", sig)
    uv = np.zeros(nl * 2, np.float32)
    me.uv_layers.active.data.foreach_get("uv", uv)
    ls = np.zeros(len(me.polygons), np.int32)
    me.polygons.foreach_get("loop_start", ls)
    li = ls[:, None] + np.arange(3)[None, :]

    def g(v):   # Blender -> glTF
        return np.stack([v[..., 0], v[..., 2], -v[..., 1]], -1)

    P = g(co[vi[li]])
    d = dict(P=P, N=g(nor.reshape(-1, 3)[li]), T=g(tan.reshape(-1, 3)[li]), s=sig[li], uv=uv.reshape(-1, 2)[li])
    if lado_esquerdo:
        m = P[:, :, 0].mean(1) > 0
        d = {k: v[m] for k, v in d.items()}
    return d


def assar(forma, q, W, H, pintar, detalhe=None, passos_proj=4, dilatacao=12, relato=print, escala=1.0):
    """Devolve dict de imagens float32 [H, W, C] em 0..1: cor (RGB linear->sRGB já aplicado pelo pintor),
    normal (RGB), orm (RGB) e a máscara 'cheio'. escala: tamanho do bicho em relação ao cavalo (encolhe
    as distâncias da oclusão e o passo do relevo fino)."""
    face, bary = rasterizar(q["uv"], W, H, folga=1.0)
    cheio = face >= 0
    ii, jj = np.nonzero(cheio)
    f = face[ii, jj]
    b = bary[ii, jj].astype(np.float64)
    b = np.clip(b, -0.3, 1.3)
    b /= b.sum(1, keepdims=True)

    def interp(a):
        return (a[f] * b[:, :, None]).sum(1)

    P = interp(q["P"].astype(np.float64))
    N = interp(q["N"].astype(np.float64))
    T = interp(q["T"].astype(np.float64))
    s = np.sign((q["s"][f] * b).sum(1))
    relato("texels: %d de %d (%.0f%%)" % (len(ii), W * H, 100.0 * len(ii) / (W * H)))
    Ph = forma.projetar(P, passos=passos_proj)
    # pontos que não convergiram (longe demais): ficam onde estavam
    longe = np.linalg.norm(Ph - P, axis=1) > 0.05 * escala
    Ph[longe] = P[longe]
    e = 0.0015 * escala
    x, y, z = Ph[:, 0], Ph[:, 1], Ph[:, 2]
    # normal fina: o gradiente da forma (com o passo que a forma pede: numa grade, o passo da grade)
    # mais o gradiente do relevo fino, que é analítico e aguenta um passo pequeno
    g = forma.grad(x, y, z, e=getattr(forma, "e_normal", e))
    g = g / np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-9)
    if detalhe is not None:
        g = g + np.stack([detalhe(x + e, y, z) - detalhe(x - e, y, z),
                          detalhe(x, y + e, z) - detalhe(x, y - e, z),
                          detalhe(x, y, z + e) - detalhe(x, y, z - e)], 1) / (2 * e)
    nh = g / np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-9)
    # normal lisa (sem detalhe) para a oclusão
    gl = forma.grad(x, y, z)
    nl = gl / np.maximum(np.linalg.norm(gl, axis=1, keepdims=True), 1e-9)
    # espaço tangente: resolve n = a*T + b*B + c*N
    B = s[:, None] * np.cross(N, T)
    M = np.stack([T, B, N], axis=2)             # colunas
    det = np.linalg.det(M)
    ruim = np.abs(det) < 1e-6
    M[ruim] = np.eye(3)
    nts = np.linalg.solve(M, nh[:, :, None])[:, :, 0]
    nts[ruim] = (0, 0, 1)
    nts[:, 2] = np.maximum(nts[:, 2], 0.05)
    nts /= np.linalg.norm(nts, axis=1, keepdims=True)
    # oclusão pelo campo
    occ = np.zeros(len(x))
    for h, w in ((0.015, 0.5), (0.04, 0.7), (0.09, 0.8), (0.17, 0.7), (0.28, 0.5)):
        h = h * escala
        d = forma.em(x + nl[:, 0] * h, y + nl[:, 1] * h, z + nl[:, 2] * h)
        occ += w * np.clip((h - d) / h, 0, 1)
    ao = np.clip(1.0 - 0.42 * occ, 0, 1)
    cor, rug = pintar(Ph, nl, ao)
    imgs = {}
    c = np.zeros((H, W, 3), np.float32)
    c[ii, jj] = cor
    imgs["cor"] = dilatar(c, cheio, dilatacao)
    n = np.zeros((H, W, 3), np.float32)
    n[..., :] = (0.5, 0.5, 1.0)
    n[ii, jj] = nts * 0.5 + 0.5
    imgs["normal"] = dilatar(n, cheio, dilatacao)
    o = np.zeros((H, W, 3), np.float32)
    o[..., 0] = 1.0
    o[ii, jj, 0] = 1.0
    o[ii, jj, 1] = rug
    o[ii, jj, 2] = 0.0
    imgs["orm"] = dilatar(o, cheio, dilatacao)
    imgs["cheio"] = cheio
    imgs["ao"] = np.zeros((H, W), np.float32)
    imgs["ao"][ii, jj] = ao
    return imgs


def salvar(img, caminho, qualidade=None):
    """Salva float [H, W, C] (linha 0 embaixo) em PNG ou JPEG."""
    from PIL import Image
    a = (np.clip(img, 0, 1) * 255 + 0.5).astype(np.uint8)[::-1]
    im = Image.fromarray(a)
    if caminho.lower().endswith((".jpg", ".jpeg")):
        im.save(caminho, quality=qualidade or 92, subsampling=0)
    else:
        im.save(caminho, optimize=True)
    return caminho
