"""Arreio russo de um cavalo só, de varais e duga: coalheira (khomut), selote com barrigueira
(sedelka e podpruga), cabeçada (uzda) e, à parte, a duga.

Tudo é gerado sobre a pele do cavalo (a forma de base): correias são fitas que seguem um corte
plano do corpo; a coalheira é um rolo em volta da base do pescoço. Sistema do glTF. As funções
devolvem dicts como os de pelos.py (V, N, Q, UV) mais R: o ponto da pele de onde cada vértice tira
os pesos (ou None quando a peça é rígida).
"""
import math

import numpy as np

import anatomia as cf
from pelos import _Malha, _empurrar, _normal
from pintura import ruido

# regiões do atlas do arreio (u0, v0, u1, v1), v = 0 embaixo
COURO = (0.02, 0.77, 0.98, 0.98)        # correias
ROLO = (0.02, 0.52, 0.98, 0.73)         # couro da coalheira
FELTRO = (0.02, 0.27, 0.98, 0.48)       # almofada do selote
MADEIRA = (0.02, 0.02, 0.48, 0.23)      # duga
METAL = (0.52, 0.02, 0.98, 0.23)        # argolas


def textura(W=256, H=256):
    """Atlas do arreio, RGB float [H, W, 3] (linha 0 embaixo)."""
    img = np.zeros((H, W, 3), np.float32)
    yy, xx = np.meshgrid(np.arange(H), np.arange(W), indexing="ij")
    u, v = (xx + 0.5) / W, (yy + 0.5) / H
    g = ruido(u * 90, v * 90, 0 * u, 3)
    g2 = ruido(u * 14, v * 14, 0 * u, 5)

    def faixa(r, cor, f):
        m = (v >= r[1] - 0.02) & (v < r[3] + 0.02) & (u >= r[0] - 0.02) & (u < r[2] + 0.02)
        img[m] = (np.array(cor)[None, :] * f[m][:, None]).astype(np.float32)
        return m

    vc = (v - COURO[1]) / (COURO[3] - COURO[1])
    borda = 1.0 - 0.35 * (np.abs(vc - 0.5) > 0.36) + 0.25 * ((np.abs(np.abs(vc - 0.5) - 0.30) < 0.03) & (np.sin(u * 260) > 0.2))
    faixa(COURO, (0.115, 0.080, 0.058), (0.78 + 0.30 * g + 0.25 * g2) * borda)
    vr = (v - ROLO[1]) / (ROLO[3] - ROLO[1])
    faixa(ROLO, (0.150, 0.098, 0.066), (0.70 + 0.30 * g + 0.35 * g2) * (0.75 + 0.35 * np.sin(np.pi * np.clip(vr, 0, 1))))
    faixa(FELTRO, (0.200, 0.150, 0.110), 0.75 + 0.5 * ruido(u * 200, v * 200, 0 * u, 9))
    veio = ruido(u * 8, v * 160, 0 * u, 11)
    m = faixa(MADEIRA, (0.300, 0.170, 0.085), 0.70 + 0.45 * veio + 0.15 * g)
    img[m & (u >= 0.5)] = 0.0
    m = faixa(METAL, (0.420, 0.390, 0.330), 0.75 + 0.35 * g2 + 0.2 * g)
    img[m & (u < 0.5)] = (np.array((0.300, 0.170, 0.085))[None, :] * (0.70 + 0.45 * veio + 0.15 * g)[m & (u < 0.5)][:, None])
    return np.clip(img, 0, 1)


# ---------------------------------------------------------------------------------------------
def corte(forma, centro, eu, ev, n, alcance=0.75, folga=0.004, passo=0.003):
    """Contorno do corpo num plano (centro, eixos eu e ev): n pontos, em ângulo crescente de eu para ev,
    cada um no primeiro encontro com a pele de quem vem de fora."""
    centro, eu, ev = np.asarray(centro, float), np.asarray(eu, float), np.asarray(ev, float)
    pts = []
    s_ = np.arange(alcance, 0.0, -passo)
    for a in np.linspace(0.0, 2 * np.pi, n, endpoint=False):
        d = math.cos(a) * eu + math.sin(a) * ev
        Pr = centro[None, :] + s_[:, None] * d[None, :]
        f = forma.em(Pr[:, 0], Pr[:, 1], Pr[:, 2]) - folga
        dentro = np.nonzero(f < 0)[0]
        if len(dentro) == 0:
            pts.append(centro.copy())
            continue
        i = max(dentro[0], 1)
        k = f[i - 1] / max(f[i - 1] - f[i], 1e-9)
        pts.append(Pr[i - 1] + (Pr[i] - Pr[i - 1]) * np.clip(k, 0, 1))
    return np.array(pts)


def _uv(r, u, v):
    return (r[0] + (r[2] - r[0]) * u, r[1] + (r[3] - r[1]) * v)


class _Arreio(_Malha):
    def __init__(self, forma, simples=False, folga=0.004):
        super().__init__()
        self.forma, self.simples, self.folga = forma, simples, folga
        self.R = []

    def _quad(self, P4, n, uv4, R4):
        b = len(self.V)
        for p, r in zip(P4, R4):
            self.V.append(p)
            self.N.append(n)
            self.R.append(r)
        self.Q.append((b, b + 1, b + 2, b + 3))
        self.UV.append(uv4)

    def fita(self, pts, larg, esp, fechada, reg=COURO, periodo=0.25):
        """Correia sobre a pele: pts (k, 3) já na pele; larg e esp escalares ou (k,)."""
        pts = np.asarray(pts, float)
        k = len(pts)
        larg = np.broadcast_to(np.asarray(larg, float), (k,))
        esp = np.broadcast_to(np.asarray(esp, float), (k,))
        nor = _normal(self.forma, pts)
        tg = (np.roll(pts, -1, 0) - np.roll(pts, 1, 0)) if fechada else np.gradient(pts, axis=0)
        tg /= np.maximum(np.linalg.norm(tg, axis=1, keepdims=True), 1e-9)
        bi = np.cross(nor, tg)
        bi /= np.maximum(np.linalg.norm(bi, axis=1, keepdims=True), 1e-9)
        E, D = [], []
        for sinal, lista in ((+1, E), (-1, D)):
            b0, _ = _empurrar(self.forma, pts + sinal * bi * (larg[:, None] / 2), self.folga)
            lista.append(b0)
            lista.append(b0 + _normal(self.forma, b0) * esp[:, None])
        comp = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1))])
        if fechada:
            comp = np.append(comp, comp[-1] + np.linalg.norm(pts[0] - pts[-1]))
        fim = k if fechada else k - 1
        for i in range(fim):
            j = (i + 1) % k
            ua, ub = comp[i] / periodo, comp[i + 1] / periodo
            base_u = math.floor(ua)
            ua, ub = ua - base_u, ub - base_u
            if ub > 1.0:
                ua, ub = 0.0, ub - ua
            nt = nor[i] + nor[j]
            nt /= np.linalg.norm(nt)
            Rq = (pts[i], pts[j], pts[j], pts[i])
            self._quad((E[1][i], E[1][j], D[1][j], D[1][i]), nt,
                       (_uv(reg, ua, 0.08), _uv(reg, ub, 0.08), _uv(reg, ub, 0.92), _uv(reg, ua, 0.92)), Rq)
            if not self.simples:
                be = bi[i] + bi[j]
                be /= np.linalg.norm(be)
                self._quad((E[0][i], E[0][j], E[1][j], E[1][i]), be,
                           (_uv(reg, ua, 0.0), _uv(reg, ub, 0.0), _uv(reg, ub, 0.08), _uv(reg, ua, 0.08)), Rq)
                self._quad((D[1][i], D[1][j], D[0][j], D[0][i]), -be,
                           (_uv(reg, ua, 0.92), _uv(reg, ub, 0.92), _uv(reg, ub, 1.0), _uv(reg, ua, 1.0)), Rq)

    def rolo(self, pts, ra, rb, lados, reg=ROLO, afunda=0.35, periodo=0.5):
        """Rolo fechado sobre a pele (coalheira): seção elíptica, ra para fora da pele e rb ao longo dela."""
        pts = np.asarray(pts, float)
        k = len(pts)
        ra = np.broadcast_to(np.asarray(ra, float), (k,))
        rb = np.broadcast_to(np.asarray(rb, float), (k,))
        nor = _normal(self.forma, pts)
        tg = np.roll(pts, -1, 0) - np.roll(pts, 1, 0)
        tg /= np.maximum(np.linalg.norm(tg, axis=1, keepdims=True), 1e-9)
        bi = np.cross(nor, tg)
        bi /= np.maximum(np.linalg.norm(bi, axis=1, keepdims=True), 1e-9)
        nor = np.cross(tg, bi)
        cen = pts + nor * (ra * (1.0 - afunda))[:, None]
        aneis, nan = [], []
        for q in range(lados + 1):
            a = 2 * np.pi * q / lados
            d = math.cos(a) * nor + math.sin(a) * bi
            aneis.append(cen + math.cos(a) * nor * ra[:, None] + math.sin(a) * bi * rb[:, None])
            nan.append(d)
        base = len(self.V)
        comp = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(np.vstack([pts, pts[:1]]), axis=0), axis=1))])
        for i in range(k + 1):
            for q in range(lados + 1):
                self.V.append(aneis[q][i % k])
                self.N.append(nan[q][i % k])
                self.R.append(pts[i % k])
        for i in range(k):
            ua, ub = comp[i] / comp[-1] * round(comp[-1] / periodo), comp[i + 1] / comp[-1] * round(comp[-1] / periodo)
            ua, ub = ua - math.floor(ua + 1e-9), ub - math.floor(ua + 1e-9)
            for q in range(lados):
                a, b = base + i * (lados + 1) + q, base + (i + 1) * (lados + 1) + q
                self.Q.append((a, b, b + 1, a + 1))
                va, vb = q / lados, (q + 1) / lados
                self.UV.append((_uv(reg, ua, va), _uv(reg, ub, va), _uv(reg, ub, vb), _uv(reg, ua, vb)))

    def barra(self, pts, larg, esp, reg=MADEIRA, eixo_larg=(0, 0, 1.0), periodo=0.6, tampas=True):
        """Barra rígida de seção retangular ao longo de pts (a duga). Não toca a pele: R fica None."""
        pts = np.asarray(pts, float)
        k = len(pts)
        larg = np.broadcast_to(np.asarray(larg, float), (k,))
        esp = np.broadcast_to(np.asarray(esp, float), (k,))
        tg = np.gradient(pts, axis=0)
        tg /= np.linalg.norm(tg, axis=1, keepdims=True)
        w = np.tile(np.asarray(eixo_larg, float), (k, 1))
        w -= tg * (w * tg).sum(1, keepdims=True)
        w /= np.linalg.norm(w, axis=1, keepdims=True)
        e = np.cross(tg, w)
        cantos = [pts + w * larg[:, None] / 2 + e * esp[:, None] / 2, pts - w * larg[:, None] / 2 + e * esp[:, None] / 2,
                  pts - w * larg[:, None] / 2 - e * esp[:, None] / 2, pts + w * larg[:, None] / 2 - e * esp[:, None] / 2]
        nface = [e, -w, -e, w]
        comp = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1))]) / periodo
        for i in range(k - 1):
            ua, ub = comp[i] - math.floor(comp[i]), comp[i + 1] - math.floor(comp[i])
            ub = min(ub, 1.0)
            for q in range(4):
                a, b = cantos[q], cantos[(q + 1) % 4]
                nn = nface[q][i] + nface[q][i + 1]
                self._quad((a[i], a[i + 1], b[i + 1], b[i]), nn / np.linalg.norm(nn),
                           (_uv(reg, ua, 0.05), _uv(reg, ub, 0.05), _uv(reg, ub, 0.95), _uv(reg, ua, 0.95)), (None,) * 4)
        if tampas:
            for i, sinal in ((0, -1.0), (k - 1, 1.0)):
                self._quad(tuple(c[i] for c in cantos), sinal * tg[i],
                           (_uv(reg, 0.1, 0.1), _uv(reg, 0.2, 0.1), _uv(reg, 0.2, 0.9), _uv(reg, 0.1, 0.9)), (None,) * 4)

    def argola(self, centro, normal, r0, r1, lados=8, reg=METAL):
        centro, normal = np.asarray(centro, float), np.asarray(normal, float)
        normal = normal / np.linalg.norm(normal)
        a = np.cross(normal, (0, 1.0, 0))
        a /= np.linalg.norm(a)
        b = np.cross(normal, a)
        for q in range(lados):
            t0, t1 = 2 * np.pi * q / lados, 2 * np.pi * (q + 1) / lados
            d0, d1 = math.cos(t0) * a + math.sin(t0) * b, math.cos(t1) * a + math.sin(t1) * b
            self._quad((centro + d0 * r0, centro + d1 * r0, centro + d1 * r1, centro + d0 * r1), normal,
                       (_uv(reg, 0.1, 0.2), _uv(reg, 0.3, 0.2), _uv(reg, 0.3, 0.8), _uv(reg, 0.1, 0.8)), (centro,) * 4)

    def pronto(self):
        d = super().pronto()
        d["R"] = self.R
        return d


# ---------------------------------------------------------------------------------------------
def plano_coalheira():
    """Dois pontos (alto e baixo) que definem o plano da coalheira, que contém o eixo x."""
    J = cf.J
    alto = np.array([0.0, J["cernelha"][1] + 0.04, J["cernelha"][2] + 0.035])
    baixo = np.array([0.0, J["ponta_ombro"][1] - 0.030, J["ponta_ombro"][2] + 0.010])
    return alto, baixo


def _reamostrar(pts, n, fechada=True):
    P = np.vstack([pts, pts[:1]]) if fechada else pts
    d = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))])
    alvo = np.linspace(0.0, d[-1], n, endpoint=not fechada)
    return np.stack([np.interp(alvo, d, P[:, k]) for k in range(3)], 1)


def _simetrico(pts):
    """Força a simetria esquerda-direita de um contorno fechado amostrado por ângulo (ponto 0 em +x)."""
    n = len(pts)
    out = pts.copy()
    for i in range(n):
        j = (n // 2 - i) % n            # ângulo espelhado em torno do eixo ev
        m = 0.5 * (pts[i] + pts[j] * (-1, 1, 1))
        out[i] = m
    return out


def pontos_duga():
    """Linha do meio da duga (n, 3), dos pés (junto aos varais) ao alto. Simétrica em x."""
    alto, baixo = plano_coalheira()
    zc = 0.5 * (alto[2] + baixo[2]) - 0.01
    y0 = cf.J["ponta_ombro"][1] + 0.09
    b = 0.80
    t = np.linspace(0.0, np.pi, 17)
    # ferradura: mais larga a um terço da altura do que nos pés
    a = 0.325 + 0.085 * np.sin(t) * (1.0 - np.sin(t)) * 4.0 * 0.5
    x = a * np.sign(np.cos(t)) * np.abs(np.cos(t)) ** 0.74
    y = y0 + b * np.sin(t) ** 0.88
    z = zc + 0.07 * (y - y0) / b          # um pouco inclinada para a frente
    return np.stack([x, y, z], 1)


def montar(forma, simples=False):
    """Devolve (arreio, duga): dois dicts de malha. simples=True para o modelo de longe."""
    J = cf.J
    X = np.array([1.0, 0, 0])
    folga = 0.022 if simples else 0.004
    m = _Arreio(forma, simples, folga)
    # --- coalheira: rolo em volta da base do pescoço, deitado ao longo da espádua
    alto, baixo = plano_coalheira()
    ev = (alto - baixo) / np.linalg.norm(alto - baixo)
    c = 0.5 * (alto + baixo)
    laco = _simetrico(corte(forma, c, X, ev, 64, folga=folga))
    laco = _reamostrar(laco, 12 if simples else 26)
    ang = np.arctan2((laco - c) @ ev, (laco - c) @ X)
    # mais grossa embaixo e dos lados do que no alto
    gros = 0.031 + 0.009 * np.clip(-np.sin(ang), 0, 1) + 0.005 * np.abs(np.cos(ang))
    m.rolo(laco, gros, gros * 1.25, 5 if simples else 8)
    lado_e = laco[np.argmax(laco[:, 0])]
    # --- selote e barrigueira: uma volta só, larga e almofadada em cima, correia embaixo
    zs = J["cernelha"][2] - 0.235
    volta = _simetrico(corte(forma, (0, 1.12, zs), X, (0, 1.0, 0), 72, folga=folga))
    volta = _reamostrar(volta, 16 if simples else 40)
    em_cima = np.clip((volta[:, 1] - (J["cernelha"][1] - 0.36)) / 0.07, 0, 1)
    m.fita(volta, 0.048 + 0.062 * em_cima, 0.007 + 0.018 * em_cima, True, reg=COURO, periodo=0.30)
    if not simples:
        # almofada de feltro por baixo do selote, um pouco mais larga
        topo = volta[em_cima > 0.5]
        topo = topo[np.argsort(-np.arctan2(topo[:, 1] - 1.12, topo[:, 0]))]
        m.fita(topo, 0.150, 0.006, False, reg=FELTRO, periodo=0.30)
        for sx in (1, -1):
            p = topo[np.argmax(topo[:, 0] * sx)]
            n_ = _normal(forma, p[None, :])[0]
            m.argola(p + n_ * 0.034 + (0, -0.03, 0), n_, 0.012, 0.024)
    # --- cabeçada
    def cab3(t, v):
        return np.array(cf.cab(t, v, 0.0))

    p_alto = cab3(-0.035, -0.085)
    p_freio = cab3(0.715, -0.050)
    ev = (p_alto - p_freio) / np.linalg.norm(p_alto - p_freio)
    cc = 0.5 * (p_alto + p_freio)
    laco = _simetrico(corte(forma, cc, X, ev, 96, alcance=0.5, folga=folga))
    alt = (laco - p_freio) @ ev
    acima = np.nonzero(alt > 0.0)[0]
    arco = laco[acima]                                   # de um freio ao outro, por cima da nuca
    arco = arco[np.argsort(-np.arctan2((arco - cc) @ ev, (arco - cc) @ X))]
    arco = _reamostrar(arco, 9 if simples else 25, fechada=False)
    m.fita(arco, 0.020, 0.005, False)
    freio_e = arco[np.argmax(arco[:, 0] - 10 * ((arco - p_freio) @ ev))]
    # focinheira: volta inteira em torno do chanfro
    pf = cab3(0.565, -0.02)
    nariz = _simetrico(corte(forma, pf, X, (0, cf._CN[0], cf._CN[1]), 48, alcance=0.35, folga=folga))
    m.fita(_reamostrar(nariz, 8 if simples else 18), 0.020, 0.005, True)
    if not simples:
        # testeira: de uma faceira à outra, pela testa, abaixo das orelhas
        i_e = int(np.argmin(np.abs(((arco - p_alto) @ ev) + 0.085) + 9.0 * (arco[:, 0] < 0)))
        pe = arco[i_e]
        pt = cab3(0.0, 0.0) + ev * 0.0
        tb, vb = cf.na_cabeca(pe[1], pe[2])
        testa = _simetrico(corte(forma, cab3(tb, vb), X, (0, cf._CN[0], cf._CN[1]), 64, alcance=0.4, folga=folga))
        frente = testa[(testa - pe) @ np.array([0, cf._CN[0], cf._CN[1]]) > -0.002]
        frente = frente[np.argsort(-frente[:, 0])]
        m.fita(_reamostrar(frente, 9, fechada=False), 0.018, 0.005, False)
        # cisgola: da nuca, por trás da ganacha, por baixo da garganta
        g = np.array(J["garganta"]) + (0, -0.01, 0.03)
        ev2 = (p_alto - g) / np.linalg.norm(p_alto - g)
        c2 = 0.5 * (p_alto + g)
        gola = _simetrico(corte(forma, c2, X, ev2, 64, alcance=0.45, folga=folga))
        baixo_ = gola[(gola - p_alto) @ ev2 < -0.040]
        baixo_ = baixo_[np.argsort(np.arctan2((baixo_ - c2) @ ev2, (baixo_ - c2) @ X) % (2 * np.pi))]
        baixo_ = baixo_[np.argsort(-((np.arctan2((baixo_ - c2) @ (-ev2), (baixo_ - c2) @ X))))]
        m.fita(_reamostrar(baixo_, 15, fechada=False), 0.016, 0.004, False)
        for sx in (1, -1):
            p = freio_e * (sx, 1, 1)
            n_ = _normal(forma, p[None, :])[0]
            m.argola(p + n_ * 0.006 - ev * 0.018, n_, 0.014, 0.027)
    arreio = m.pronto()
    # --- duga: arco de madeira, dos pés (junto aos varais) por cima da cernelha
    d = _Arreio(forma, simples)
    eixo = pontos_duga()
    if simples:
        eixo = eixo[::2]
    s = np.linspace(-1, 1, len(eixo))
    d.barra(eixo, 0.062 - 0.012 * np.abs(s) ** 3, 0.034 - 0.006 * np.abs(s) ** 3)
    duga = d.pronto()
    return arreio, duga, dict(lado_coalheira=lado_e, freio=freio_e, pes_duga=(eixo[0], eixo[-1]), alto_duga=eixo[len(eixo) // 2])
