"""Pintura procedural da pelagem: cor e rugosidade por ponto da superfície, e o relevo fino.

A cor de base é clara e neutra (cinza quente), para o jogo multiplicar por uma cor e obter baio,
alazão, preto ou tordilho. O que é escuro em qualquer pelagem (cascos, olhos, narinas) já sai
escuro daqui; focinho e extremidades saem mais escuros que o corpo.

Cores em sRGB (0..1), que é como a textura é gravada.
"""
import numpy as np

import anatomia as cf
from sdf import Cone, Elip

BASE = np.array([0.800, 0.745, 0.670])
RUG_PELO = 0.62


def _hash(ix, iy, iz, semente):
    h = (ix.astype(np.int64) * 374761393 + iy.astype(np.int64) * 668265263 + iz.astype(np.int64) * 2147483647
         + semente * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    h = h ^ (h >> 16)
    return (h & 0xFFFFFF).astype(np.float64) / float(0x1000000)


def ruido(x, y, z, semente=0):
    """Ruído de valor 3D em 0..1 (interpolação suave)."""
    x0, y0, z0 = np.floor(x), np.floor(y), np.floor(z)
    fx, fy, fz = x - x0, y - y0, z - z0
    fx, fy, fz = (f * f * (3 - 2 * f) for f in (fx, fy, fz))
    x0, y0, z0 = x0.astype(np.int64), y0.astype(np.int64), z0.astype(np.int64)
    r = 0.0
    for dx in (0, 1):
        wx = fx if dx else 1 - fx
        for dy in (0, 1):
            wy = fy if dy else 1 - fy
            for dz in (0, 1):
                wz = fz if dz else 1 - fz
                r = r + wx * wy * wz * _hash(x0 + dx, y0 + dy, z0 + dz, semente)
    return r


def fbm(x, y, z, oitavas=3, semente=0):
    r, a, f, tot = 0.0, 1.0, 1.0, 0.0
    for o in range(oitavas):
        r = r + a * ruido(x * f, y * f, z * f, semente + o * 17)
        tot += a
        a *= 0.5
        f *= 2.03
    return r / tot


def degrau(a, b, v):
    t = np.clip((v - a) / (b - a), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def _mistura(cor, alvo, m):
    return cor * (1 - m[:, None]) + np.asarray(alvo)[None, :] * m[:, None]


# primitivas de referência para as máscaras
_RC = -cf.ANG_CABECA
NARINA = Elip(cf.NARINA_C, (0.013, 0.013, 0.022), rot=(_RC - 25, 20, 0))


def _fluxo(x, y, z):
    """Coordenadas ao longo e através do pelo (aproximação: para trás no tronco, para baixo nas pernas)."""
    perna = degrau(0.95, 0.70, y)            # 1 nas pernas
    dy = -(0.35 + 0.65 * perna)
    dz = -(1.0 - perna) * 0.94
    n = np.sqrt(dy * dy + dz * dz)
    dy, dz = dy / n, dz / n
    ao_longo = y * dy + z * dz
    atraves = -y * dz + z * dy
    return ao_longo, atraves


_PECAS = None


def usar_pecas(forma):
    """A forma de base sabe onde ficam os cascos e os olhos do modelo de origem (distância a cada peça)."""
    global _PECAS
    _PECAS = forma


def casco_mascara(x, y, z):
    """Máscara (0..1) do casco: perto da peça do casco do modelo de origem."""
    d = _PECAS.peca("casco", np.abs(x), y, z)
    return degrau(0.0012, -0.0012, d) * (y < 0.14)


def detalhe(x, y, z):
    """Relevo fino somado ao campo só na hora de tirar a normal (metros)."""
    ax = np.abs(x)
    lo, at = _fluxo(ax, y, z)
    d = 0.00030 * (ruido(lo / 0.045, at / 0.0055, ax / 0.0055, 5) - 0.5)
    d = d + 0.00020 * (ruido(ax / 0.012, y / 0.012, z / 0.012, 9) - 0.5)
    # costelas, quase nada: um cavalo de praça mal passado, não uma tábua de lavar
    m = degrau(0.19, 0.24, ax) * degrau(-0.22, -0.08, z) * degrau(0.34, 0.22, z) * degrau(0.92, 1.02, y) * degrau(1.30, 1.20, y)
    s = z + 0.38 * (y - 1.1) + 0.012 * ruido(ax / 0.07, y / 0.07, z / 0.07, 21)
    d = d + 0.00055 * m * (0.5 - 0.5 * np.cos(2 * np.pi * s / 0.064)) * (0.5 + 0.8 * ruido(ax / 0.11, y / 0.11, z / 0.11, 23))
    # anéis de crescimento do casco
    mc = casco_mascara(x, y, z)
    d = d + 0.00022 * mc * np.sin(2 * np.pi * y / 0.011 + 3.0 * ruido(ax / 0.03, y / 0.03, z / 0.03, 3))
    return d


def pintar(P, N, ao):
    """P, N: (n, 3) no sistema do glTF; ao: (n,). Devolve (cor sRGB (n, 3), rugosidade (n,))."""
    x, y, z = P[:, 0], P[:, 1], P[:, 2]
    ax = np.abs(x)
    n = len(x)
    cor = np.tile(BASE, (n, 1))
    rug = np.full(n, RUG_PELO)

    # --- variação do pelo ---
    lo, at = _fluxo(ax, y, z)
    manchas = fbm(ax / 0.30, y / 0.30, z / 0.30, 3, 1)
    fios = ruido(lo / 0.050, at / 0.0055, ax / 0.0055, 5)
    grao = ruido(ax / 0.004, y / 0.004, z / 0.004, 7)
    var = 1.0 + 0.10 * (manchas - 0.5) + 0.07 * (fios - 0.5) + 0.04 * (grao - 0.5)

    # --- sombreado pintado ---
    sombra = (0.30 + 0.70 * ao) * (1.0 + 0.05 * N[:, 1])
    # barriga e parte interna das coxas um pouco mais claras
    claro = degrau(-0.2, -0.85, N[:, 1]) * degrau(0.70, 0.90, y) * 0.06
    fator = var * sombra * (1.0 + claro)

    # --- extremidades mais escuras ---
    frente = z > 0
    topo = np.where(frente, cf.J["joelho"][1] + 0.10, cf.J["jarrete"][1] + 0.13)
    fundo = np.where(frente, cf.J["joelho"][1] - 0.20, cf.J["jarrete"][1] - 0.25)
    pernas = degrau(topo, fundo, y) * (y < 0.75)
    fator = fator * (1.0 - 0.36 * pernas)
    cor = cor * fator[:, None]
    cor = _mistura(cor, cor * np.array([0.93, 0.90, 0.88]), pernas * 0.8)

    # --- cabeça ---
    t, v = cf.na_cabeca(y, z)
    cabeca = (z > cf.J["atlas"][2] - 0.05) & (t > -0.1) & (ax < 0.16)
    foc = degrau(0.70, 0.90, t) * cabeca
    cor_foc = np.array([0.36, 0.32, 0.30])
    cor = _mistura(cor, cor_foc[None, :] * (0.50 + 0.50 * ao)[:, None] * (0.9 + 0.2 * grao)[:, None], foc * 0.85)
    rug = rug * (1 - foc) + 0.50 * foc
    # narina por dentro; a boca e as dobras ficam por conta da oclusão, reforçada na cabeça
    dn = NARINA.d(ax, y, z)
    nar = degrau(0.006, -0.004, dn) * cabeca
    cor = _mistura(cor, (0.07, 0.055, 0.055), nar * 0.92)
    fenda = degrau(0.66, 0.36, ao) * cabeca
    cor = _mistura(cor, cor * 0.62, fenda * 0.55)
    # olho: globo escuro e brilhante, pálpebra escura, entorno um pouco mais escuro
    do = _PECAS.peca("olho", ax, y, z)
    ro = np.sqrt((ax - cf.OLHO_C[0]) ** 2 + (y - cf.OLHO_C[1]) ** 2 + (z - cf.OLHO_C[2]) ** 2)
    globo = degrau(0.0006, -0.0006, do) * cabeca
    entorno = degrau(0.050, 0.020, ro) * (1 - globo) * cabeca
    borda = degrau(0.0045, 0.0010, do) * (1 - globo) * cabeca
    cor = _mistura(cor, cor * 0.76, entorno * 0.8)
    cor = _mistura(cor, (0.11, 0.09, 0.08), borda * 0.9)
    # íris castanha muito escura com um reflexo pintado de leve (o brilho de verdade vem da rugosidade)
    cor = _mistura(cor, (0.045, 0.030, 0.022), globo)
    rug = rug * (1 - globo) + 0.06 * globo
    # orelhas: ponta e borda escuras
    do_, to = cf.dist_seg(P * np.array([1.0, 1, 1]) * np.where(x[:, None] < 0, (-1.0, 1, 1), (1.0, 1, 1)), cf.ORELHA_A, cf.ORELHA_B)
    orelha = (do_ < 0.05) & (to > 0.2)
    ponta = degrau(0.55, 0.95, to) * orelha
    cor = _mistura(cor, cor * 0.62, ponta * 0.8)

    # --- linha da crina e sabugo da cauda (debaixo das mechas) ---
    crina = degrau(0.045, 0.012, ax) * degrau(0.25, 0.6, N[:, 1]) * degrau(cf.J["cernelha"][2] - 0.10, cf.J["cernelha"][2], z) \
        * (z < cf.J["nuca"][2] + 0.02) * (y > cf.J["cernelha"][1] - 0.10)
    cor = _mistura(cor, cor * 0.55, crina * 0.9)
    ds = np.full(n, 9.0)
    for a_, b_ in zip(cf.CAUDA[:-1], cf.CAUDA[1:]):
        ds = np.minimum(ds, cf.dist_seg(P, a_, b_)[0])
    sabugo = degrau(0.075, 0.045, ds) * degrau(cf.CAUDA[0][2] + 0.03, cf.CAUDA[0][2] - 0.01, z)
    cor = _mistura(cor, cor * 0.45, sabugo)

    # --- cascos ---
    mc = casco_mascara(x, y, z)
    ang = np.zeros(n)
    for coroa, pinca in ((cf.J["coroa_d"], cf.J["pinca_d"]), (cf.J["coroa_t"], cf.J["pinca_t"])):
        perto = np.abs(z - (pinca[2] - 0.075)) < 0.16
        ang = np.where(perto, np.arctan2(ax - coroa[0], z - (pinca[2] - 0.075)), ang)
    estrias = ruido(ang * 14.0, y / 0.20, 0 * y, 11)
    aneis = 0.5 + 0.5 * np.sin(2 * np.pi * y / 0.011 + 3.0 * ruido(ax / 0.03, y / 0.03, z / 0.03, 3))
    chifre = np.array([0.205, 0.175, 0.150])[None, :] * (0.80 + 0.30 * estrias + 0.10 * aneis)[:, None]
    poeira = degrau(0.022, 0.0, y)
    chifre = chifre * (1 - 0.5 * poeira[:, None]) + np.array([0.36, 0.33, 0.29])[None, :] * 0.5 * poeira[:, None]
    sola = degrau(-0.5, -0.9, N[:, 1]) * (y < 0.012)
    chifre = chifre * (1 - sola[:, None]) + np.array([0.23, 0.21, 0.19])[None, :] * sola[:, None]
    chifre = chifre * (0.55 + 0.45 * ao)[:, None]
    cor = cor * (1 - mc[:, None]) + chifre * mc[:, None]
    rug = rug * (1 - mc) + 0.42 * mc
    # faixa da coroa: pelo curto e claro logo acima do casco
    return np.clip(cor, 0, 1), np.clip(rug, 0.04, 1.0)
