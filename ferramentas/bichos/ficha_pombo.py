"""Ficha do pombo-doméstico de rua (Columba livia): forma esculpida aqui por superfícies implícitas.

Em pé, asas fechadas (é como passa quase todo o tempo). As asas abertas do voo são outra malha, no nó
`asas`, presa aos ossos asa1..3; fora do clipe `voar` elas ficam encolhidas dentro do ombro (escala).

Medidas de bicho real: 29 a 37 cm do bico à ponta da cauda, 62 a 72 cm de envergadura, 240 a 380 g.
"""
import math
import os

import numpy as np

import ambiente
import base
import bicho
import sdf
from sdf import Cone, Elip

NOME = "pombo"
CREDITO = "Modeled by script for this project (ferramentas/bichos/ficha_pombo.py); no third-party model or texture."
ESCALA = 0.14                   # tamanho em relação ao cavalo (para a oclusão e o relevo fino)
MEIO = 0.004
H = 0.00125
CAIXA_LO = (0.0, -0.004, -0.205)
CAIXA_HI = (0.080, 0.235, 0.125)
VISTA = dict(alto=0.215, meio=-0.035, cabeca=(0.188, 0.078), largo=0.40)
PREVIA = ("parado", 0)        # a pose de repouso tem as asas do voo abertas

NIVEIS = {
    "perto": dict(tris=2400, tex=512, normal=True, sufixo="", faixa=0.25),
    "longe": dict(tris=420, tex=256, normal=False, sufixo="_longe", faixa=0.25),
}

# ---------------------------------------------------------------------------------------------
# Pontos (lado esquerdo), em metros
# ---------------------------------------------------------------------------------------------
INCL = 22.0                                     # o corpo fica inclinado: peito para cima, cauda para baixo
CORPO_C = (0.0, 0.098, -0.006)
QUADRIL = (0.022, 0.092, -0.024)
JOELHO = (0.022, 0.073, 0.010)
TORNOZELO = (0.022, 0.036, -0.011)
PE = (0.022, 0.0065, 0.002)
DEDO_M = (0.022, 0.0028, 0.034)
DEDO_I = (0.008, 0.0028, 0.026)
DEDO_E = (0.037, 0.0028, 0.023)
DEDO_T = (0.019, 0.0028, -0.013)
PESCOCO_A = (0.0, 0.124, 0.036)
PESCOCO_B = (0.0, 0.154, 0.056)
NUCA = (0.0, 0.178, 0.066)
CABECA_C = (0.0, 0.189, 0.074)
BICO_A = (0.0, 0.1858, 0.088)
BICO_B = (0.0, 0.1805, 0.1055)
OLHO = (0.0122, 0.1915, 0.0775)
OMBRO = (0.031, 0.120, 0.030)
ASA_A = (0.036, 0.124, 0.040)                   # eixo da asa fechada: do encontro à ponta das primárias
ASA_PONTA = (0.010, 0.068, -0.146)
UROPIGIO = (0.0, 0.084, -0.072)
CAUDA_PONTA = (0.0, 0.049, -0.166)

_CORPO = Elip(CORPO_C, (0.040, 0.044, 0.074), rot=(-INCL, 0, 0))
_PEITO = Elip((0.0, 0.108, 0.030), (0.037, 0.041, 0.044), rot=(-INCL - 14, 0, 0))
_ANCA = Elip((0.0, 0.088, -0.052), (0.030, 0.030, 0.045), rot=(-INCL, 0, 0))
_ASA1 = Elip((0.0350, 0.1050, -0.030), (0.0125, 0.0350, 0.0800), rot=(-INCL + 2, -7, 0))
_ASA2 = Cone((0.030, 0.089, -0.085), ASA_PONTA, 0.0125, 0.0040, sx=0.55)
_CAUDA = Elip((0.0, 0.0665, -0.118), (0.0235, 0.0065, 0.052), rot=(-INCL + 2, 0, 0), n=2.6)
_CABECA = Elip(CABECA_C, (0.0138, 0.0150, 0.0185), rot=(8, 0, 0))
_BICO = Cone(BICO_A, BICO_B, 0.0036, 0.0014, sx=0.85)
_CERA = Elip((0.0020, 0.1890, 0.0900), (0.0027, 0.0024, 0.0042), rot=(15, 0, 0))
_COXA = Cone(JOELHO, TORNOZELO, 0.0175, 0.0062)
_CANELA = Cone(TORNOZELO, PE, 0.0036, 0.0034)
_DEDOS = [Cone(PE, d, r + 0.0004, r - 0.0006) for d, r in ((DEDO_M, 0.0030), (DEDO_I, 0.0028), (DEDO_E, 0.0028), (DEDO_T, 0.0026))]


def _forma():
    f = sdf.Forma()
    # tronco: ovo inclinado, mais cheio no peito
    f.mais(_CORPO, k=0.0)
    f.mais(_PEITO, k=0.020)
    f.mais(_ANCA, k=0.020)
    # pescoço e cabeça
    f.mais(Cone(PESCOCO_A, PESCOCO_B, 0.0285, 0.0205), k=0.020)
    f.mais(Cone(PESCOCO_B, NUCA, 0.0205, 0.0150), k=0.010)
    f.mais(_CABECA, k=0.006)
    # bico e cera
    f.mais(_BICO, k=0.004)
    f.mais(_CERA, k=0.002)
    # asa fechada: escapulares e coberteiras (um escudo no flanco) e a ponta das primárias sobre a cauda
    f.mais(_ASA1, k=0.006)
    f.mais(_ASA2, k=0.006)
    # cauda: leque fechado, chato
    f.mais(_CAUDA, k=0.012)
    # coxa emplumada, canela nua, dedos
    f.mais(_COXA, k=0.012)
    f.mais(_CANELA, k=0.003)
    for d in _DEDOS:
        f.mais(d, k=0.002)
    return f


def forma(bpy=None, relato=print):
    arq = os.path.join(ambiente.TRABALHO, "pombo_campo.npz")

    def construir():
        F, org = _forma().grade(H, CAIXA_LO, CAIXA_HI)
        F = bicho.chao(F, org, H)
        return dict(F=F, org=org)

    d = bicho.com_cache(arq, [os.path.abspath(__file__)], construir)
    return base.GradeSDF(d["F"], d["org"], H)


# ---------------------------------------------------------------------------------------------
# Malha de jogo: onde poupar, regiões de UV
# ---------------------------------------------------------------------------------------------
_PN = np.array([NUCA[1] - PESCOCO_A[1], NUCA[2] - PESCOCO_A[2]])
_PL = float(np.linalg.norm(_PN))
_PN = _PN / _PL


def no_pescoco(y, z):
    """Posição ao longo do pescoço: 0 na base, 1 na nuca."""
    return ((y - PESCOCO_A[1]) * _PN[0] + (z - PESCOCO_A[2]) * _PN[1]) / _PL


FATOR_POUPAR = 0.0006          # o custo extra do Decimate é comprimento de aresta x peso: num bicho pequeno, pouco


def poupar(V):
    y = V[:, 1]
    w = np.zeros(len(V))
    w = np.maximum(w, 0.6 * (no_pescoco(V[:, 1], V[:, 2]) > 0.75))
    w = np.maximum(w, 0.3 * (y < 0.040))
    return w


def rotulos(C, N):
    x, y, z = C[:, 0], C[:, 1], C[:, 2]
    r = np.full(len(C), "corpo", dtype=object)
    r[no_pescoco(y, z) > 0.10] = "cabeca"
    r[z < -0.100] = "cauda"
    r[(y < 0.046) & (z > -0.035) & (z < 0.05)] = "perna"
    return r


ILHAS = {
    "corpo": dict(escala=1.0),
    "cabeca": dict(escala=1.45),
    "cauda": dict(escala=0.9),
    "perna": dict(escala=1.1, ponta=DEDO_M, corte=lambda x, y, z: 10.0 * max(0.0, x - 0.020) / 0.004),
}

# ---------------------------------------------------------------------------------------------
# Pintura: pombo "azul de barras", em cinzas neutros para o jogo multiplicar por uma cor
# ---------------------------------------------------------------------------------------------
CINZA = np.array([0.74, 0.74, 0.75])
_EIXO = np.array([0.0, math.sin(math.radians(INCL)), math.cos(math.radians(INCL))])      # do corpo, para a frente
_AX = np.array(ASA_PONTA) - np.array(ASA_A)
_AXL = float(np.linalg.norm(_AX))
_AXU = _AX / _AXL
_ASA_CIMA = np.cross(_AXU, np.array([1.0, 0.0, 0.0]))
_ASA_CIMA = _ASA_CIMA / np.linalg.norm(_ASA_CIMA) * (1.0 if np.cross(_AXU, np.array([1.0, 0.0, 0.0]))[1] > 0 else -1.0)


_olho = None


def olho():
    """Centro do olho, na pele."""
    global _olho
    if _olho is None:
        _olho = bicho.na_pele(_forma().em, OLHO[1], OLHO[2], 0.03)
    return _olho


def _penas(L, tam):
    """Escamas de penas: 0 no meio de cada pena, 1 na borda de trás. tam: comprimento da pena (m)."""
    u = -(L @ _EIXO) / tam
    w = (L[:, 0] * 0.8 + (L[:, 1] * _EIXO[2] - L[:, 2] * _EIXO[1]) * 0.8) / (tam * 0.72)
    linha = np.floor(u)
    wv = w + 0.5 * (linha % 2)
    fu = u - linha
    fw = np.abs(wv - np.floor(wv) - 0.5) * 2.0          # 0 no meio da pena, 1 na divisa
    borda = np.clip(fu + 0.55 * fw * fw, 0.0, 1.3)
    return bicho.degrau(0.72, 1.05, borda)


def _regioes(P):
    L = bicho.lado_esq(P)
    ax, y, z = L[:, 0], L[:, 1], L[:, 2]
    d_asa = np.minimum(_ASA1.d(ax, y, z), _ASA2.d(ax, y, z))
    asa = bicho.degrau(0.0040, 0.0012, d_asa)
    cauda = bicho.degrau(0.0040, 0.0012, _CAUDA.d(ax, y, z)) * (1 - asa) * bicho.degrau(-0.085, -0.100, z)
    d_perna = _CANELA.d(ax, y, z)
    for k in _DEDOS:
        d_perna = np.minimum(d_perna, k.d(ax, y, z))
    perna = bicho.degrau(0.0022, 0.0006, d_perna) * bicho.degrau(0.041, 0.036, y)
    return L, asa, cauda, perna


def detalhe(x, y, z):
    P = np.stack([x, y, z], 1)
    L, asa, cauda, perna = _regioes(P)
    e = _penas(L, 0.0075)
    d = 0.00005 * (0.5 - e) * (1 - perna) * (0.35 + 0.65 * asa) * bicho.degrau(0.25, -0.15, no_pescoco(y_ := L[:, 1], L[:, 2]))
    del y_
    # escamas da canela
    d = d + 0.00008 * perna * np.sin(2 * np.pi * (y + z * 0.4) / 0.0022)
    return d


def pintar(P, N, ao):
    n = len(P)
    L, asa, cauda, perna = _regioes(P)
    ax, y, z = L[:, 0], L[:, 1], L[:, 2]
    cor = np.tile(CINZA, (n, 1))
    rug = np.full(n, 0.58)
    grao = bicho.ruido(ax / 0.0012, y / 0.0012, z / 0.0012, 7)
    manchas = bicho.fbm(ax / 0.03, y / 0.03, z / 0.03, 3, 1)
    penas = _penas(L, 0.0075) * (0.30 + 0.70 * asa) * bicho.degrau(0.25, -0.15, no_pescoco(y, z))
    fator = (1.0 + 0.08 * (manchas - 0.5) + 0.05 * (grao - 0.5)) * (1.0 - 0.075 * penas)
    # partes de baixo um pouco mais escuras; uropígio claro
    baixo = bicho.degrau(0.1, -0.6, N[:, 1])
    fator = fator * (1.0 - 0.14 * baixo)
    # ---- cabeça, pescoço e peito: cinza mais escuro, com o furta-cor verde e púrpura do pescoço
    s = no_pescoco(y, z)
    frente = bicho.degrau(-0.55, -0.05, s) * bicho.degrau(-0.02, 0.03, z)
    escuro = np.maximum(bicho.degrau(-0.15, 0.25, s), 0.55 * frente * bicho.degrau(0.075, 0.105, y))
    cor = bicho.mistura(cor, np.array([0.45, 0.45, 0.47]), escuro)
    lado = bicho.degrau(0.15, 0.75, np.abs(N[:, 0]) + 0.35 * np.abs(N[:, 2]))
    brilho = 0.75 + 0.5 * bicho.ruido(ax / 0.004, y / 0.004, z / 0.004, 31)
    verde = bicho.degrau(0.22, 0.42, s) * bicho.degrau(0.90, 0.68, s) * lado
    purpura = bicho.degrau(-0.28, 0.0, s) * bicho.degrau(0.42, 0.22, s) * lado * bicho.degrau(0.0, 0.025, z)
    cor = bicho.mistura(cor, np.array([0.30, 0.41, 0.36])[None, :] * brilho[:, None], verde * 0.55)
    cor = bicho.mistura(cor, np.array([0.42, 0.34, 0.45])[None, :] * brilho[:, None], purpura * 0.50)
    rug = rug - 0.16 * np.maximum(verde, purpura)
    # ---- asa fechada: duas barras pretas e as primárias escuras
    q = L - np.array(ASA_A)
    t = (q @ _AXU) / _AXL
    alt = (q - np.outer(t * _AXL, _AXU)) @ _ASA_CIMA
    tb = t + 0.30 * alt / 0.03
    barra = (bicho.degrau(0.455, 0.475, tb) * bicho.degrau(0.555, 0.535, tb)
             + bicho.degrau(0.635, 0.655, tb) * bicho.degrau(0.745, 0.725, tb)) * bicho.degrau(0.016, 0.006, alt)
    barra = barra * asa * bicho.degrau(0.30, 0.40, t)
    prim = bicho.degrau(0.74, 0.84, t) * asa
    cor = bicho.mistura(cor, np.array([0.13, 0.13, 0.14]), np.clip(barra, 0, 1) * 0.95)
    cor = bicho.mistura(cor, np.array([0.34, 0.34, 0.36]), prim * (1 - np.clip(barra, 0, 1)))
    # rêmiges: riscas ao comprido na metade de trás da asa
    risca = 0.5 + 0.5 * np.sin(2 * np.pi * alt / 0.0055)
    fator = fator * (1.0 - 0.10 * risca * asa * bicho.degrau(0.50, 0.70, t))
    # ---- cauda: cinza médio, faixa preta na ponta
    cor = bicho.mistura(cor, np.array([0.52, 0.52, 0.54]), cauda)
    faixa = bicho.degrau(-0.132, -0.141, z) * cauda
    cor = bicho.mistura(cor, np.array([0.13, 0.13, 0.14]), faixa * 0.95)
    cor = bicho.mistura(cor, np.array([0.40, 0.40, 0.42]), bicho.degrau(-0.159, -0.164, z) * cauda)
    fator = fator * (1.0 - 0.10 * (0.5 + 0.5 * np.sin(2 * np.pi * ax / 0.0048)) * cauda)
    cor = cor * (fator * (0.34 + 0.66 * ao))[:, None]
    # ---- pernas e dedos: vermelho-rosado, unhas escuras
    pele = np.array([0.74, 0.30, 0.28])[None, :] * (0.80 + 0.25 * bicho.ruido(ax / 0.0015, y / 0.0015, z / 0.0015, 3))[:, None]
    pele = pele * (0.55 + 0.45 * ao)[:, None]
    cor = bicho.mistura(cor, pele, perna)
    unha = np.zeros(n)
    for dd in (DEDO_M, DEDO_I, DEDO_E, DEDO_T):
        unha = np.maximum(unha, bicho.degrau(0.0045, 0.0025, np.linalg.norm(L - np.array(dd), axis=1)))
    cor = bicho.mistura(cor, np.array([0.12, 0.10, 0.10]), unha * perna)
    rug = rug * (1 - perna) + 0.50 * perna
    # ---- bico escuro, cera branca
    bico = bicho.degrau(0.0012, 0.0002, _BICO.d(ax, y, z)) * bicho.degrau(0.0855, 0.0885, z)
    cor = bicho.mistura(cor, np.array([0.17, 0.16, 0.17]), bico)
    cera = bicho.degrau(0.0012, 0.0002, _CERA.d(ax, y, z))
    cor = bicho.mistura(cor, np.array([0.86, 0.85, 0.83]), cera)
    rug = rug * (1 - bico) + 0.42 * bico
    # ---- olho: íris laranja, pupila preta, anel de pele cinza
    do = np.linalg.norm(L - olho(), axis=1)
    anel = bicho.degrau(0.0047, 0.0040, do)
    iris = bicho.degrau(0.0035, 0.0031, do)
    pupila = bicho.degrau(0.0019, 0.0015, do)
    cor = bicho.mistura(cor, np.array([0.50, 0.49, 0.50]), anel)
    cor = bicho.mistura(cor, np.array([0.86, 0.42, 0.10]), iris)
    cor = bicho.mistura(cor, np.array([0.03, 0.03, 0.03]), pupila)
    rug = rug * (1 - iris) + 0.08 * iris
    return np.clip(cor, 0, 1), np.clip(rug, 0.04, 1.0)


# ---------------------------------------------------------------------------------------------
# Esqueleto (20 ossos) e volumes de peso
# ---------------------------------------------------------------------------------------------
ASA_L = (0.060, 0.065, 0.185)                   # comprimento dos três ossos da asa aberta
ASA_Y = OMBRO[1] + 0.004


def tabela():
    """(nome, pai, cabeça, cauda), lado esquerdo e eixo. A bacia gira em torno dos quadris."""
    x1 = OMBRO[0] + ASA_L[0]
    x2 = x1 + ASA_L[1]
    x3 = x2 + ASA_L[2]
    az = OMBRO[2]
    return [
        ("raiz", None, (0, 0, 0), (0, 0.03, 0)),
        ("bacia", "raiz", (0, QUADRIL[1], QUADRIL[2]), (0, 0.112, 0.022)),
        ("pescoco1", "bacia", PESCOCO_A, PESCOCO_B),
        ("pescoco2", "pescoco1", PESCOCO_B, NUCA),
        ("cabeca", "pescoco2", NUCA, (0, NUCA[1] + 0.006, NUCA[2] + 0.030)),
        ("cauda1", "bacia", UROPIGIO, CAUDA_PONTA),
        ("coxa_l", "bacia", QUADRIL, JOELHO),
        ("perna_l", "coxa_l", JOELHO, TORNOZELO),
        ("canela_t_l", "perna_l", TORNOZELO, PE),
        ("dedos_l", "canela_t_l", PE, (PE[0], DEDO_M[1], DEDO_M[2])),
        ("asa1_l", "bacia", (OMBRO[0], ASA_Y, az), (x1, ASA_Y, az)),
        ("asa2_l", "asa1_l", (x1, ASA_Y, az), (x2, ASA_Y, az)),
        ("asa3_l", "asa2_l", (x2, ASA_Y, az), (x3, ASA_Y, az)),
    ]


def volumes():
    c = {}

    def tudo(prims, folga=0.0):
        def d(P):
            r = None
            for k in prims:
                v = k.d(np.abs(P[:, 0]), P[:, 1], P[:, 2])
                r = v if r is None else np.minimum(r, v)
            return r - folga
        return d

    c["bacia"] = [(tudo([_CORPO, _PEITO, _ANCA, _ASA1, _ASA2]), 0.005)]
    c["pescoco1"] = [bicho.capsula(np.array(PESCOCO_A) + (0, 0.010, 0.006), PESCOCO_B, 0.022, 0.006, 0.019)]
    c["pescoco2"] = [bicho.capsula(PESCOCO_B, NUCA, 0.019, 0.005, 0.016)]
    c["cabeca"] = [(tudo([_CABECA, _BICO, _CERA], 0.002), 0.004)]
    c["cauda1"] = [(lambda P: _CAUDA.d(np.abs(P[:, 0]), P[:, 1], P[:, 2]) + 0.25 * bicho.degrau(-0.100, -0.080, P[:, 2]), 0.005)]
    c["perna_l"] = [bicho.capsula(np.array(JOELHO) + (0, -0.012, -0.006), TORNOZELO, 0.012, 0.004, 0.006)]
    c["canela_t_l"] = [bicho.capsula(TORNOZELO, np.array(PE) + (0, 0.004, -0.001), 0.004, 0.003)]
    c["dedos_l"] = [bicho.capsula(PE, d, 0.0032, 0.0022) for d in (DEDO_M, DEDO_I, DEDO_E, DEDO_T)]
    return c


# ---------------------------------------------------------------------------------------------
# Asas abertas (nó `asas`): duas cascas finas presas a asa1..3, no mesmo material e atlas do corpo
# ---------------------------------------------------------------------------------------------
_S = [0.0, 0.20, 0.38, 0.60, 0.80, 0.93, 1.0]
_ZLE = [0.030, 0.046, 0.054, 0.042, 0.014, -0.022, -0.050]       # bordo de ataque, em relação ao ombro
_ZTE = [-0.086, -0.090, -0.088, -0.084, -0.079, -0.071, -0.060]   # bordo de fuga
ASA_COMPR = sum(ASA_L)


def _asa(ns, nc):
    """Malha da asa esquerda aberta: (V, quads, UV por canto, posição s de cada vértice)."""
    ss = np.linspace(0, 1, ns) ** 0.9
    cs = np.linspace(0, 1, nc)
    V, Sv = [], []
    idx = {}

    def ponto(i, j, cima):
        s, c = ss[i], cs[j]
        borda = i == ns - 1 or j == 0 or j == nc - 1
        ch = (i, j, True if borda else cima)
        if ch in idx:
            return idx[ch]
        zle, zte = np.interp(s, _S, _ZLE), np.interp(s, _S, _ZTE)
        esp = 0.0105 * (1.0 - 0.82 * s) * 2.6 * math.sqrt(c) * (1.0 - c)
        arco = 0.010 * (1.0 - 0.5 * s) * math.sin(math.pi * c) - 0.006 * s * s
        y = ASA_Y + arco + (0.0 if borda else (esp if cima else -0.45 * esp))
        V.append((OMBRO[0] - 0.004 + ASA_COMPR * s, y, OMBRO[2] + zle + (zte - zle) * c))
        Sv.append(s)
        idx[ch] = len(V) - 1
        return idx[ch]

    Q, UV = [], []
    for i in range(ns - 1):
        for j in range(nc - 1):
            for cima in (True, False):
                cantos = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                if cima:
                    cantos = cantos[::-1]
                Q.append([ponto(a, b, cima) for a, b in cantos])
                u0 = 0.02 if cima else 0.52
                UV.append([(u0 + 0.46 * ss[a], cs[b]) for a, b in cantos])
    return np.array(V, float), np.array(Q, np.int32), np.array(UV, float), np.array(Sv)


def extras(bpy, o, arm, nivel, tabela_, vol):
    import cena
    import esqueleto
    cfg = NIVEIS[nivel]
    ns, nc = (10, 5) if nivel == "perto" else (6, 3)
    V, Q, UV, Sv = _asa(ns, nc)
    faixa = cfg["faixa"]
    UV = UV.copy()
    UV[..., 1] = 0.014 + (faixa - 0.028) * UV[..., 1]
    Vd, Qd = V * (-1, 1, 1), Q[:, ::-1] + len(V)
    Vt = np.concatenate([V, Vd])
    Qt = np.concatenate([Q, Qd])
    UVt = np.concatenate([UV, UV[:, ::-1]])
    a = cena.malha_de(bpy, "asas", ambiente.para_blender(Vt), Qt)
    a.data.name = "asas"
    camada = a.data.uv_layers.new(name=o.data.uv_layers.active.name)
    camada.data.foreach_set("uv", UVt.reshape(-1, 2).astype(np.float32).ravel())
    a.data.materials.append(o.data.materials[0])
    nomes = [t[0] for t in tabela_]
    W = np.zeros((len(Vt), len(nomes)))
    x = (np.concatenate([Sv, Sv])) * ASA_COMPR
    l1, l2 = ASA_L[0], ASA_L[0] + ASA_L[1]
    m = 0.022
    w2 = bicho.degrau(l1 - m, l1 + m, x)
    w3 = bicho.degrau(l2 - m, l2 + m, x)
    for lado, sel in (("l", np.arange(len(Vt)) < len(V)), ("r", np.arange(len(Vt)) >= len(V))):
        W[sel, nomes.index("asa1_" + lado)] = (1 - w2)[sel]
        W[sel, nomes.index("asa2_" + lado)] = (w2 * (1 - w3))[sel]
        W[sel, nomes.index("asa3_" + lado)] = w3[sel]
    esqueleto.aplicar(a, W, nomes)
    md = a.modifiers.new("esqueleto", "ARMATURE")
    md.object = arm
    a.parent = arm
    return [a]


def pos_textura(imgs, nivel):
    """Pinta as asas abertas na faixa de baixo do atlas: de cima à esquerda, de baixo à direita."""
    faixa = NIVEIS[nivel]["faixa"]
    H, W = imgs["cor"].shape[:2]
    n = int(round(H * faixa))
    jj, ii = np.meshgrid(np.arange(W), np.arange(n))
    u = (jj + 0.5) / W
    v = (ii + 0.5) / H
    c = np.clip((v - 0.014) / (faixa - 0.028), 0, 1)
    cima = u < 0.5
    s = np.clip((np.where(cima, u, u - 0.5) - 0.02) / 0.46, 0, 1)
    g = np.full(s.shape, 0.72)
    ru = bicho.ruido(s.ravel() * 90, c.ravel() * 40, 0 * s.ravel(), 5).reshape(s.shape)
    # coberteiras em escamas na frente; rêmiges em riscas para trás
    esc = 0.5 + 0.5 * np.sin(2 * np.pi * (c * 9 + 0.5 * np.floor(s * 26) % 2)) * np.sin(2 * np.pi * s * 26)
    g = g * (1.0 - 0.10 * esc * bicho.degrau(0.42, 0.30, c))
    penas = np.abs(np.sin(np.pi * (s * 22 + 1.6 * c)))
    g = g * (1.0 - 0.16 * bicho.degrau(0.25, 0.0, penas) * bicho.degrau(0.30, 0.45, c))
    # duas barras pretas nas secundárias
    dentro = bicho.degrau(0.50, 0.42, s)
    barras = (bicho.degrau(0.44, 0.48, c) * bicho.degrau(0.60, 0.56, c) + bicho.degrau(0.74, 0.78, c) * bicho.degrau(0.93, 0.89, c)) * dentro
    g = g * (1 - 0.84 * np.clip(barras, 0, 1))
    # primárias mais escuras para a ponta, bordo de fuga escuro
    g = g * (1.0 - 0.50 * bicho.degrau(0.50, 0.95, s)) * (1.0 - 0.30 * bicho.degrau(0.90, 1.0, c))
    baixo = 0.84 * (1.0 - 0.38 * bicho.degrau(0.72, 1.0, c)) * (1.0 - 0.30 * bicho.degrau(0.70, 1.0, s))
    baixo = baixo * (1.0 - 0.08 * bicho.degrau(0.25, 0.0, penas) * bicho.degrau(0.25, 0.45, c))
    g = np.where(cima, g, baixo) * (0.96 + 0.08 * ru)
    cor = np.stack([g * 0.985, g * 0.985, g], -1)
    imgs["cor"][:n] = np.clip(cor, 0, 1)
    if "normal" in imgs:
        imgs["normal"][:n] = (0.5, 0.5, 1.0)
        imgs["orm"][:n] = (1.0, 0.60, 0.0)


# ---------------------------------------------------------------------------------------------
# Clipes: andar (com o vaivém da cabeça), parado, bicar e voar. 60 quadros por segundo.
# ---------------------------------------------------------------------------------------------
FPS = 60
CLIPES = {
    # passada: metros por ciclo (dois passos)
    "andar": dict(passada=0.140, quadros=24, apoio=0.66, pe=(0.039, -0.0534), levanta=0.014, segura=0.58),
    "parado": dict(quadros=360),
    "bicar": dict(quadros=150),
    "voar": dict(passada=2.0, quadros=8),
}
ENCOLHIDA = 0.001               # escala das asas abertas quando o pombo está no chão


def _perna(lado, tronco, F, b_dedos):
    """Cinemática inversa da perna: o fêmur acompanha parte do balanço, joelho e tornozelo fecham o
    triângulo com o tornozelo para trás. F: junta do pé (complexo z + iy). Devolve ângulos no mundo."""
    import animar as an
    R = an.R
    h0, k0 = R["coxa_" + lado]
    _k, a0 = R["perna_" + lado]
    _a, f0 = R["canela_t_" + lado]
    b_tr = tronco("ang")
    Hq = tronco(h0)
    b_fe = b_tr + max(-0.6, min(0.6, 0.55 * an.dif(an.ang(F - Hq), an.ang(f0 - h0) + b_tr)))
    K = Hq + an.rot(k0 - h0, b_fe)
    L1, L2 = abs(a0 - k0), abs(f0 - a0)
    d_real = abs(F - K)
    d = min(max(d_real, abs(L1 - L2) + 1e-5), (L1 + L2) * 0.999)
    falta = max(0.0, d_real - (L1 + L2) * 0.999)
    a = math.acos(max(-1.0, min(1.0, (L1 * L1 + d * d - L2 * L2) / (2 * L1 * d))))
    A = K + L1 * np.exp(1j * (an.ang(F - K) - a))
    alvo = K + (F - K) * (d / d_real)
    return {"coxa": b_fe, "perna": an.dif(an.ang(A - K), an.ang(a0 - k0)),
            "canela_t": an.dif(an.ang(alvo - A), an.ang(f0 - a0)), "dedos": b_dedos}, falta


def _pescoco(tronco, Nq):
    """Dois ossos do pescoço da base (no tronco) até a nuca Nq; a dobra fica para a frente."""
    import animar as an
    R = an.R
    a0, b0 = R["pescoco1"]
    _b, n0 = R["pescoco2"]
    A = tronco(a0)
    L1, L2 = abs(b0 - a0), abs(n0 - b0)
    d_real = abs(Nq - A)
    d = min(max(d_real, abs(L1 - L2) + 1e-5), (L1 + L2) * 0.9995)
    a = math.acos(max(-1.0, min(1.0, (L1 * L1 + d * d - L2 * L2) / (2 * L1 * d))))
    Bm = A + L1 * np.exp(1j * (an.ang(Nq - A) - a))
    alvo = A + (Nq - A) * (d / d_real)
    return {"pescoco1": an.dif(an.ang(Bm - A), an.ang(b0 - a0)), "pescoco2": an.dif(an.ang(alvo - Bm), an.ang(n0 - b0))}, max(0.0, d_real - (L1 + L2))


def _asas_fechadas(extras):
    for lado in ("l", "r"):
        extras.setdefault("asa1_" + lado, {})["s"] = ENCOLHIDA


def _andar(t):
    import animar as an
    c = CLIPES["andar"]
    g = math.radians
    ap = c["apoio"]
    b_tr = -g(7.0) + g(1.2) * math.cos(4 * math.pi * (t - 0.10))
    dy_b = -0.0045 + 0.0016 * math.cos(4 * math.pi * (t - 0.33))
    tronco = an._tronco(dy_b, b_tr)
    mundo = {"bacia": b_tr}
    diag = {}
    for lado, fase in (("l", 0.0), ("r", 0.5)):
        u = (t - fase) % 1.0
        frente, tras = c["pe"]
        if u < ap:
            us = u / ap
            dz, y, b_d = frente + (tras - frente) * us, 0.0, 0.0
            sai = an.suave((us - 0.80) / 0.20)
            b_canto = -g(28.0) * sai                       # o calcanhar sobe, os dedos ficam no chão
        else:
            uw = (u - ap) / (1 - ap)
            m = -(1.0 - ap) / ap
            gz = (uw ** 3 - 2 * uw ** 2 + uw) * m + (-2 * uw ** 3 + 3 * uw ** 2) + (uw ** 3 - uw ** 2) * m
            dz = tras + (frente - tras) * gz
            y = c["levanta"] * math.sin(math.pi * uw ** 0.85) ** 1.2
            b_canto = an.chaves([(0, -g(28.0)), (0.30, -g(62.0)), (0.75, g(12.0)), (1, 0)], uw)
            b_d = 0.0
        # a junta do pé: os dedos giram em torno da ponta enquanto o calcanhar sobe
        p0, d0 = an.R["dedos_" + lado]
        ponta = d0 + dz + 1j * y
        F = ponta - an.rot(d0 - p0, b_canto)
        a, falta = _perna(lado, tronco, F, b_canto)
        for k, v in a.items():
            mundo["%s_%s" % (k, lado)] = v
        diag["pe_" + lado] = (falta, u < ap)
    # cabeça: parada no mundo durante a fase de segurar, depois salta para a frente (uma vez por passo)
    w = (2.0 * (t - 0.06)) % 1.0
    S = c["passada"] / 2.0
    hold = c["segura"]
    if w < hold:
        zoff = -S * w
    else:
        uu = (w - hold) / (1 - hold)
        m = -S * (1 - hold)
        zoff = ((2 * uu ** 3 - 3 * uu ** 2 + 1) * (-S * hold) + (uu ** 3 - 2 * uu ** 2 + uu) * m + (uu ** 3 - uu ** 2) * m)
    n0 = an.R["cabeca"][0]
    Nq = n0 + 0.001 + zoff - 0.005j
    a, falta = _pescoco(tronco, Nq)
    mundo.update(a)
    diag["pescoco"] = (falta, True)
    mundo["cabeca"] = g(1.5) * math.cos(4 * math.pi * (t - 0.06))
    mundo["cauda1"] = b_tr + g(2.0) * math.cos(4 * math.pi * (t - 0.25))
    extras = {"cauda1": dict(rz=g(3.0) * math.sin(2 * math.pi * t))}
    _asas_fechadas(extras)
    return an._locais(mundo, extras, dy_b), diag


def _pes_no_chao(mundo, tronco, diag):
    import animar as an
    for lado in ("l", "r"):
        a, falta = _perna(lado, tronco, an.R["dedos_" + lado][0], 0.0)
        for k, v in a.items():
            mundo["%s_%s" % (k, lado)] = v
        diag["pe_" + lado] = (falta, True)


def _salto(seg, t0, dur):
    """0 antes de t0, 1 depois de t0 + dur (movimento brusco, como o de ave)."""
    import animar as an
    return an.suave((seg - t0) / dur)


def _parado(t):
    import animar as an
    g = math.radians
    seg = t * 6.0
    resp = math.sin(2 * math.pi * seg / 1.5)
    b_tr = g(0.5) * resp
    dy_b = 0.0004 * resp
    tronco = an._tronco(dy_b, b_tr)
    mundo = {"bacia": b_tr}
    diag = {}
    _pes_no_chao(mundo, tronco, diag)
    # a cabeça muda de posição aos trancos e fica parada entre um e outro
    vira = 40.0 * (_salto(seg, 0.9, 0.10) - _salto(seg, 2.5, 0.12)) - 30.0 * (_salto(seg, 2.5, 0.12) - _salto(seg, 4.4, 0.10))
    tomba = 16.0 * (_salto(seg, 3.2, 0.10) - _salto(seg, 4.4, 0.10))
    recolhe = 0.010 * (_salto(seg, 0.9, 0.10) - _salto(seg, 5.2, 0.14))
    n0 = an.R["cabeca"][0]
    a, falta = _pescoco(tronco, tronco(n0) - recolhe + 0.002j * recolhe / 0.010)
    mundo.update(a)
    mundo["cabeca"] = g(3.0) * (_salto(seg, 3.2, 0.10) - _salto(seg, 4.4, 0.10))
    mundo["cauda1"] = b_tr + g(1.0) * resp
    # a cabeça aponta para a frente no repouso: virar é girar em torno do eixo de cima (Z local)
    extras = {"cabeca": dict(rz=-g(vira), ry=g(tomba))}
    _asas_fechadas(extras)
    return an._locais(mundo, extras, dy_b), diag


def _bicar(t):
    import animar as an
    g = math.radians
    seg = t * 2.5

    def desce(t0):
        u = (seg - t0) / 0.42
        return math.sin(math.pi * min(max(u, 0.0), 1.0)) ** 1.6 if 0.0 < u < 1.0 else 0.0

    # o corpo tomba para a frente e fica; a cabeça vai ao chão duas vezes
    baixo = an.suave((seg - 0.15) / 0.30) * (1.0 - an.suave((seg - 1.85) / 0.40))
    bica = max(desce(0.55), desce(1.15))
    b_tr = -g(30.0) * baixo - g(8.0) * bica
    dy_b = -0.010 * baixo
    tronco = an._tronco(dy_b, b_tr)
    mundo = {"bacia": b_tr}
    diag = {}
    _pes_no_chao(mundo, tronco, diag)
    n0 = an.R["cabeca"][0]
    b0 = an.R["cabeca"][1]
    # nuca: a meia altura enquanto procura, quase no chão na bicada (o bico chega a y = 3 mm)
    alto = tronco(n0)
    procura = complex(0.094, 0.070)
    chao_ = complex(0.100, 0.030)
    Nq = alto + (procura - alto) * baixo + (chao_ - procura) * bica * baixo
    a, falta = _pescoco(tronco, Nq)
    mundo.update(a)
    diag["pescoco"] = (falta, True)
    mundo["cabeca"] = -g(38.0) * baixo - g(32.0) * bica * baixo
    del b0
    mundo["cauda1"] = b_tr + g(14.0) * baixo
    extras = {}
    _asas_fechadas(extras)
    return an._locais(mundo, extras, dy_b), diag


def _voar(t):
    import animar as an
    g = math.radians
    p = t
    bate = math.cos(2 * math.pi * p)
    sobe = max(0.0, -math.sin(2 * math.pi * p))          # 1 no meio da subida da asa
    b_tr = -g(INCL - 6.0) + g(2.0) * math.sin(2 * math.pi * p)
    dy_b = 0.005 * math.sin(2 * math.pi * (p - 0.10))
    mundo = {"bacia": b_tr}
    mundo["pescoco1"] = 0.35 * b_tr
    mundo["pescoco2"] = 0.15 * b_tr
    mundo["cabeca"] = 0.0
    mundo["cauda1"] = b_tr + g(4.0) + g(2.0) * bate
    for lado in ("l", "r"):
        mundo["coxa_" + lado] = b_tr - g(20.0)
        mundo["perna_" + lado] = b_tr - g(48.0)
        mundo["canela_t_" + lado] = b_tr - g(118.0)
        mundo["dedos_" + lado] = b_tr - g(150.0)
    pose = an._locais(mundo, {}, dy_b)
    for lado, sn in (("l", 1.0), ("r", -1.0)):
        pose["asa1_" + lado].update(rx=g(12.0 + 48.0 * bate), rz=sn * g(4.0 + 8.0 * sobe),
                                    ry=sn * g(9.0 * math.sin(2 * math.pi * p)), s=1.0)
        pose["asa2_" + lado].update(rx=g(9.0 * math.cos(2 * math.pi * (p - 0.08))), rz=sn * g(8.0 + 16.0 * sobe))
        pose["asa3_" + lado].update(rx=g(17.0 * math.cos(2 * math.pi * (p - 0.17))), rz=sn * g(10.0 + 30.0 * sobe),
                                    ry=sn * g(10.0 * math.sin(2 * math.pi * p)))
    return pose, {}


def pose(nome, t):
    return {"andar": _andar, "parado": _parado, "bicar": _bicar, "voar": _voar}[nome](t)
