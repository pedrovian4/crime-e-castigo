"""Crina, topete e cauda: placas com textura de fios (alfa em MASK) para o modelo de perto,
e versões sólidas, sem alfa, para o de longe.

Tudo no sistema do glTF (x esquerda, y cima, z frente). As funções devolvem dicts com
V (n, 3), N (n, 3) normais por vértice, Q (m, 4) quads e UV (m, 4, 2) por canto.
"""
import numpy as np

import anatomia as cf
from pintura import ruido

# Regiões da textura de pelos (u0, u1): crina à esquerda, cauda à direita. v = 1 na raiz, 0 na ponta.
TILE_CRINA = (0.0, 0.5)
TILE_CAUDA = (0.5, 1.0)
COR_PELO = np.array([0.74, 0.70, 0.64])


def textura(W=512, H=512, semente=3):
    """RGBA float [H, W, 4] (linha 0 embaixo). Fios que nascem em cima (v = 1) e acabam em pontas irregulares."""
    img = np.zeros((H, W, 4), np.float32)
    yy, xx = np.meshgrid(np.arange(H), np.arange(W), indexing="ij")
    v = (yy + 0.5) / H                 # 0 embaixo
    topo = 1.0 - v                     # 0 na raiz, 1 na ponta
    for (u0, u1), sem, comprido in ((TILE_CRINA, semente, False), (TILE_CAUDA, semente + 40, True)):
        x0, x1 = int(u0 * W), int(u1 * W)
        larg = x1 - x0
        X = (xx[:, x0:x1] - x0).astype(np.float64)
        T = topo[:, x0:x1]
        # ondulação lateral dos fios, por mecha
        mecha = ruido(X / 46.0, T * 0.6, 0 * X, sem)
        ond = (mecha - 0.5) * 26.0 * T + 5.0 * np.sin(T * (7.0 if comprido else 4.0) + mecha * 9.0) * T
        Xs = X + ond
        fio = np.floor(Xs / 2.6)
        r1 = ruido(fio * 0.731, 0 * X + 3.3, 0 * X, sem + 1)          # por fio
        r2 = ruido(fio * 0.317 + 11.0, 0 * X + 7.1, 0 * X, sem + 2)
        clump = ruido(Xs / 30.0, 0 * X + 1.7, 0 * X, sem + 3)
        comp = (0.62 + 0.38 * clump) * (0.80 + 0.20 * r1)
        if comprido:
            comp = 0.70 + 0.30 * clump * (0.6 + 0.4 * r1)
        # bordas laterais da região: fios mais curtos, para a placa não acabar em linha reta
        borda = np.minimum(X, larg - 1 - X) / (larg * 0.16)
        comp = comp * np.clip(0.35 + 0.65 * borda, 0.0, 1.0)
        rel = T / np.maximum(comp, 1e-3)
        vivo = rel < 1.0
        # mechas: cada uma afina até a ponta, e entre elas aparece o que está atrás
        lm = 17.0 if comprido else 21.0
        im = np.floor(Xs / lm)
        cm = ruido(im * 0.53 + 5.0, 0 * X + 9.2, 0 * X, sem + 7)          # por mecha
        comp_m = np.clip(comp * (0.72 + 0.50 * cm), 0.05, 1.0)
        centro = np.abs((Xs / lm - im) - 0.5) * 2.0                           # 0 no meio da mecha, 1 na borda
        rel_m = T / comp_m
        ini = 0.30 if comprido else 0.42
        aberta = np.clip((rel_m - ini) / (1.0 - ini), 0.0, 1.0) ** (1.35 if comprido else 1.9)       # quanto a mecha já afinou
        vivo &= centro < 1.0 - aberta
        # rarefaz para a ponta
        ralo = np.clip((rel - 0.60) / 0.40, 0.0, 1.0)
        vivo &= r2 > ralo * 0.6
        vivo &= np.minimum(X, larg - 1 - X) > 1.5
        tom = 0.72 + 0.28 * r1
        tom = tom * (0.82 + 0.18 * clump) * (0.90 + 0.10 * T)
        # sombra entre mechas
        tom = tom * (0.80 + 0.20 * np.clip(np.abs(ruido(Xs / 9.0, T * 3.0, 0 * X, sem + 5) - 0.5) * 4.0, 0, 1))
        img[:, x0:x1, :3] = (COR_PELO[None, None, :] * tom[:, :, None]).astype(np.float32)
        img[:, x0:x1, 3] = vivo.astype(np.float32)
    # onde não há fio, a cor continua (para os mipmaps não puxarem preto)
    return img


def _normal(forma, P):
    g = forma.grad(P[:, 0], P[:, 1], P[:, 2])
    return g / np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-9)


def _nivel(forma, P, folga, passos=3):
    """Leva P para a superfície de nível F = folga (um pouco fora da pele)."""
    P = np.array(P, float)
    for _ in range(passos):
        f = forma.em(P[:, 0], P[:, 1], P[:, 2]) - folga
        g = forma.grad(P[:, 0], P[:, 1], P[:, 2])
        n2 = np.maximum((g * g).sum(1), 1e-6)
        P -= (np.clip(f, -0.03, 0.03) / n2)[:, None] * g
    return P


def _raio(forma, y0, z0, dy, dz, alcance=0.50, passo=0.002):
    """Do ponto (y0, z0) no plano médio, anda na direção (dy, dz) até entrar na pele. Devolve o ponto."""
    s_ = np.arange(0.0, alcance, passo)
    f = forma.em(np.zeros_like(s_), y0 + dy * s_, z0 + dz * s_)
    dentro = np.nonzero(f < 0)[0]
    if len(dentro) == 0 or dentro[0] == 0:
        return None
    i = dentro[0]
    sc = s_[i - 1] + passo * f[i - 1] / (f[i - 1] - f[i])
    return np.array([0.0, y0 + dy * sc, z0 + dz * sc])


def _linha_crina(forma, n):
    """n pontos ao longo do alto do pescoço, de trás das orelhas até a cernelha (x = 0), espaçados por igual."""
    pts = []
    for t in np.linspace(0.99, 0.16, 40):
        _x, y, z = cf.pes(t, 0.42, 0.0)
        p = _raio(forma, y, z, -cf._PN[0], -cf._PN[1])
        if p is not None:
            pts.append(p)
    zc = cf.J["cernelha"][2]
    for z in np.linspace(pts[-1][2] - 0.02, zc - 0.03, 8):
        if z < pts[-1][2] - 0.005:
            p = _raio(forma, 1.85, z, -1.0, 0.0, alcance=0.8)
            if p is not None:
                pts.append(p)
    pts = np.array(pts)
    d = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1))])
    alvo = np.linspace(0.0, d[-1], n)
    return np.stack([np.interp(alvo, d, pts[:, k]) for k in range(3)], 1)


def _empurrar(forma, P, folga, passos=10):
    """Tira para fora da pele (até o nível F = folga) os pontos que ficaram por dentro; devolve também
    quem foi empurrado."""
    P = np.array(P, float)
    tocou = np.zeros(len(P), bool)
    for _ in range(passos):
        f = forma.em(P[:, 0], P[:, 1], P[:, 2]) - folga
        dentro = f < 0
        if not dentro.any():
            break
        tocou |= dentro
        g = forma.grad(P[:, 0], P[:, 1], P[:, 2])
        g /= np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-9)
        P += np.where(dentro[:, None], g * np.clip(-f, 0.0, 0.03)[:, None], 0.0)
    return P, tocou


def _cair(forma, R, lado, comprimento, n, folga, vies=(0, 0, 0), frente=None):
    """Mecha que cai de cada raiz R (k, 3): desce n passos, deitada sobre a pele onde encosta e solta
    onde a pele acaba. lado: +1 esquerda, -1 direita, 0 para a frente (topete, com a direção `frente`).
    comprimento: escalar ou (k,). Devolve os pontos (n + 1, k, 3) e as normais (n + 1, k, 3)."""
    R = np.asarray(R, float)
    comp = np.broadcast_to(np.asarray(comprimento, float), (len(R),))
    vies = np.asarray(vies, float)
    pts, nors = [], []
    for i in range(n + 1):
        s_ = comp * i / n
        if lado:
            # nasce do outro lado da crista e passa por cima dela
            alvo = R + np.outer(np.minimum(s_, 0.05) - 0.016, (lado, 0, 0)) + np.outer(np.maximum(s_ - 0.035, 0.0), (0, -1.0, 0)) \
                + np.outer(s_, vies)
            solta = np.array([lado, 0.12, 0.0])
        else:
            alvo = R + np.outer(s_, frente) + np.outer(s_, vies)
            solta = np.array([0.0, cf._CN[0], cf._CN[1]])
        P, tocou = _empurrar(forma, alvo, folga)
        g = _normal(forma, P)
        solta = solta / np.linalg.norm(solta)
        perto = forma.em(P[:, 0], P[:, 1], P[:, 2]) < folga + 0.02
        nn = np.where((tocou | perto)[:, None], g, solta[None, :])
        pts.append(P)
        nors.append(nn)
    return np.array(pts), np.array(nors)


class _Malha:
    def __init__(self):
        self.V, self.N, self.Q, self.UV = [], [], [], []

    def tira(self, pts, nors, u0, u1, v0=1.0, v1=0.0):
        """pts: (linhas, colunas, 3). Uma tira de quads com UV de (u0..u1, v0..v1)."""
        L, C = pts.shape[:2]
        base = len(self.V)
        for i in range(L):
            for j in range(C):
                self.V.append(pts[i, j])
                self.N.append(nors[i, j])
        for i in range(L - 1):
            va, vb = v0 + (v1 - v0) * i / (L - 1), v0 + (v1 - v0) * (i + 1) / (L - 1)
            for j in range(C - 1):
                ua, ub = u0 + (u1 - u0) * j / (C - 1), u0 + (u1 - u0) * (j + 1) / (C - 1)
                a, b = base + i * C + j, base + i * C + j + 1
                c, d = base + (i + 1) * C + j + 1, base + (i + 1) * C + j
                self.Q.append((a, b, c, d))
                self.UV.append(((ua, va), (ub, va), (ub, vb), (ua, vb)))

    def pronto(self):
        V, N = np.array(self.V, float), np.array(self.N, float)
        Q, UV = np.array(self.Q, np.int32), np.array(self.UV, float)
        # a ordem dos cantos tem de concordar com a normal pedida (senão a face sai escura)
        geo = np.cross(V[Q[:, 1]] - V[Q[:, 0]], V[Q[:, 3]] - V[Q[:, 0]])
        contra = (geo * N[Q].mean(1)).sum(1) < 0
        Q[contra] = Q[contra][:, ::-1]
        UV[contra] = UV[contra][:, ::-1]
        return dict(V=V, N=N, Q=Q, UV=UV)


def _raizes_topete(forma, xs):
    """Raízes do topete: entre as orelhas, no alto da nuca."""
    pts = []
    for x in xs:
        _x, y, z = cf.cab(0.035, 0.30, 0.0)
        p = _raio(forma, y, z, -cf._CN[0], -cf._CN[1])
        pts.append(np.array([x, p[1], p[2]]))
    return _empurrar(forma, np.array(pts), 0.002)[0]


def crina(forma, semente=7):
    """Placas da crina (dos dois lados; a queda maior é para a esquerda) e do topete."""
    rng = np.random.default_rng(semente)
    m = _Malha()
    nseg = 12
    linha = _linha_crina(forma, nseg * 2 + 1)
    for lado, comp, camadas, linhas in ((+1, 0.36, 2, 5), (-1, 0.16, 1, 3)):
        for cam in range(camadas):
            for s_ in range(nseg):
                i0 = s_ * 2 - (1 if cam else 0)
                i1 = i0 + 3
                i0, i1 = max(i0, 0), min(i1, len(linha) - 1)
                if i1 - i0 < 2:
                    continue
                R = linha[[i0, (i0 + i1) // 2, i1]]
                c = comp * (0.85 + 0.3 * rng.random()) * (0.74 if cam else 1.0)
                # mais curta junto à nuca e à cernelha
                pos = s_ / (nseg - 1)
                c *= 0.55 + 0.45 * np.sin(np.pi * np.clip(pos * 0.86 + 0.10, 0, 1)) ** 0.6
                cc = c * np.array([1.0, 0.93 + 0.12 * rng.random(), 1.0])
                pts, nors = _cair(forma, R, lado, cc, linhas, 0.006 + 0.008 * cam, vies=(0, 0, -0.16))
                u0, u1 = TILE_CRINA
                larg = (u1 - u0) * (0.42 + 0.2 * rng.random())
                ua = u0 + 0.01 + (u1 - u0 - larg - 0.02) * rng.random()
                if lado < 0:
                    pts, nors = pts[:, ::-1], nors[:, ::-1]
                m.tira(pts, nors, ua, ua + larg)
    # topete: da nuca para a testa
    base = _raizes_topete(forma, (0.045, 0.0, -0.045))
    frente = np.array([0.0, cf._CT[0], cf._CT[1]])
    for k, (comp, folga) in enumerate(((0.21, 0.006), (0.15, 0.012))):
        pts, nors = _cair(forma, base, 0, comp, 3, folga, frente=frente)
        u0, u1 = TILE_CRINA
        m.tira(pts[:, ::-1], nors[:, ::-1], u0 + 0.03 + 0.2 * k, u0 + 0.26 + 0.2 * k)
    return m.pronto()


def _eixo_cauda():
    """Pontos do eixo da cauda (do sabugo à ponta dos fios) e o raio do feixe em cada um."""
    return cf.eixo_cauda()


def cauda(semente=11, lados=8):
    """Feixe da cauda: uma saia de placas em volta do eixo, mais duas placas cruzadas por dentro."""
    rng = np.random.default_rng(semente)
    eixo, raio = _eixo_cauda()
    m = _Malha()
    n = len(eixo)
    # referencial em cada ponto: tangente, lateral (x) e a normal no plano sagital
    tang = np.gradient(eixo, axis=0)
    tang /= np.linalg.norm(tang, axis=1, keepdims=True)
    lat = np.array([1.0, 0, 0])
    nor = np.cross(tang, lat)
    v = np.linspace(1.0, 0.0, n)
    u0, u1 = TILE_CAUDA
    for k in range(lados):
        a0 = 2 * np.pi * (k - 0.62) / lados
        a1 = 2 * np.pi * (k + 0.62) / lados
        col = []
        ncol = []
        for a in (a0, a1):
            d = np.cos(a)[None] * lat[None, :] + np.sin(a) * nor
            # achatada de frente para trás, como uma cauda de verdade
            esc = raio[:, None] * (0.80 + 0.20 * np.abs(np.cos(a)))
            col.append(eixo + d * esc)
            ncol.append(d / np.linalg.norm(d, axis=1, keepdims=True))
        pts = np.stack(col, 1)
        nors = np.stack(ncol, 1)
        larg = (u1 - u0) * (0.40 + 0.15 * rng.random())
        ua = u0 + 0.01 + (u1 - u0 - larg - 0.02) * rng.random()
        m.tira(pts, nors, ua, ua + larg)
    for a in (0.3, 0.3 + np.pi / 2):
        d = np.cos(a) * lat[None, :] + np.sin(a) * nor
        col = [eixo - d * raio[:, None] * 0.9, eixo, eixo + d * raio[:, None] * 0.9]
        pts = np.stack(col, 1)[2:]
        nors = np.stack([np.cross(tang, d)] * 3, 1)[2:]
        m.tira(pts, nors, u0 + 0.04, u1 - 0.04, v[2], v[-1])
    return m.pronto()


def crina_longe(forma):
    """Crina e topete sólidos para o modelo de longe: uma faixa deitada sobre o alto do pescoço."""
    m = _Malha()
    linha = _linha_crina(forma, 9)
    comp = 0.30 * (0.60 + 0.40 * np.sin(np.pi * np.linspace(0.08, 0.94, len(linha))) ** 0.6)
    esq, ne = _cair(forma, linha, +1, comp, 4, 0.024, vies=(0, 0, -0.16))
    dir_, nd = _cair(forma, linha, -1, 0.10, 2, 0.024, vies=(0, 0, -0.16))
    pts = np.stack([dir_[2], dir_[1], esq[1], esq[2], esq[3], esq[4]], 0)          # atravessa o pescoço
    nors = np.stack([nd[2], nd[1], ne[1], ne[2], ne[3], ne[4]], 0)
    m.tira(np.transpose(pts, (1, 0, 2)), np.transpose(nors, (1, 0, 2)), 0.0, 1.0)
    base = _raizes_topete(forma, (0.04, -0.04))
    pts, nors = _cair(forma, base, 0, 0.18, 2, 0.016, frente=np.array([0.0, cf._CT[0], cf._CT[1]]))
    m.tira(pts[:, ::-1], nors[:, ::-1], 0.0, 1.0)
    return m.pronto()


def cauda_longe(lados=6):
    """Cauda sólida para o modelo de longe: um tubo afilado, fechado na ponta."""
    eixo, raio = _eixo_cauda()
    sel = [0, 2, 4, 6, 7, 8]
    eixo, raio = eixo[sel], raio[sel] * 0.92
    m = _Malha()
    tang = np.gradient(eixo, axis=0)
    tang /= np.linalg.norm(tang, axis=1, keepdims=True)
    lat = np.array([1.0, 0, 0])
    nor = np.cross(tang, lat)
    aneis, nan = [], []
    for k in range(lados + 1):
        a = 2 * np.pi * k / lados
        d = np.cos(a) * lat[None, :] + np.sin(a) * nor
        aneis.append(eixo + d * raio[:, None] * (0.80 + 0.20 * abs(np.cos(a))))
        nan.append(d)
    pts = np.stack(aneis, 1)
    nors = np.stack(nan, 1)
    m.tira(pts, nors, 0.0, 1.0)
    return m.pronto()
