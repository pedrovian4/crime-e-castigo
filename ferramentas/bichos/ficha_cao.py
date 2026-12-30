"""Ficha do cão vadio: vira-lata de porte médio, 52 cm na cernelha, pelo áspero.

A forma parte de "Dog Base Mesh", de Vert_x (CC BY 4.0), afinada aqui: focinho mais raso, crânio e tronco
mais estreitos, barriga recolhida, com olhos, nariz e boca esculpidos. O resto é daqui.

O pelo são cascas: cópias da pele, cada uma mais para fora e mais deitada, gravadas numa malha só (nó
`pelo`) presa aos mesmos ossos. A textura do pelo guarda no alfa a altura de cada fio; a cor de vértice de
cada casca traz no alfa o limiar dela. O recorte (MASK 0,5) faz o resto: nenhuma conta em jogo, nenhum
shader próprio. Onde o pelo é curto há menos cascas. O nó `pelo_ralo` é o mesmo com metade das cascas.
"""
import cmath
import math
import os

import numpy as np

import ambiente
import base
import bicho
from sdf import Cone, Elip

NOME = "cao"
ORIGEM = os.path.join(ambiente.DADOS, "baixados", "skfb-vertx-dog-base-mesh", "b051a00e731b4e8fbfebde9893ae97a6.glb")
CREDITO = ('Based on "Dog Base Mesh" by Vert_x (https://sketchfab.com/3d-models/dog-base-mesh-b051a00e731b4e8fbfebde9893ae97a6), '
           "CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/), modified: remeshed, reshaped, retextured, furred, rigged and animated.")
S = 0.1365                      # metros por unidade do arquivo
CHAO = -2.762
MEIO_X = 0.2
ESCALA = 0.36
MEIO = 0.012
H = 0.0025
CAIXA_LO = (0.0, -0.006, -0.52)
CAIXA_HI = (0.135, 0.68, 0.56)
VISTA = dict(alto=0.66, meio=0.03, cabeca=(0.58, 0.42), largo=1.1)
PREVIA = ("parado", 0)
COR_DE_VERTICE = True

NIVEIS = {
    "perto": dict(tris=4200, tex=1024, normal=True, sufixo=""),
    "longe": dict(tris=1100, tex=256, normal=False, sufixo="_longe"),
}


def B(bx, by, lat=0.0):
    """Das unidades do arquivo (frente em -x, y para cima) para metros no glTF."""
    return np.array([lat * S, (by - CHAO) * S, (MEIO_X - bx) * S])


# ---------------------------------------------------------------------------------------------
# Forma
# ---------------------------------------------------------------------------------------------
def _d(a, b, v):
    return bicho.degrau(a, b, v)


def deformar(bx, by, lat):
    foc = _d(-2.55, -2.95, bx)
    lat = lat * (1 - 0.18 * _d(-1.7, -2.4, bx)) * (1 - 0.14 * foc) * (1 - 0.17 * _d(-1.9, -1.2, bx))
    by = np.where(by < 1.35, 1.35 - (1.35 - by) * (1 - 0.30 * foc), by)
    barriga = _d(-0.3, 0.75, bx) * _d(1.25, 0.85, bx) * _d(-0.1, -0.9, by)
    by = by + 0.26 * barriga
    return bx, by, lat


OLHO = B(-2.79, 1.60, 0.265)
R_OLHO = 0.0115
NARIZ = B(-3.545, 1.455)
BOCA_Y = 1.185
_NARIZ = Elip(NARIZ, (0.0165, 0.0125, 0.0120))
_BOCA = Elip(B(-3.22, BOCA_Y - 0.01), (0.060, 0.0024, 0.068), rot=(3, 0, 0))
_CORPO_FORMA = None


def forma(bpy=None, relato=print):
    global _CORPO_FORMA
    arq = os.path.join(ambiente.TRABALHO, "cao_campo.npz")

    def construir():
        pecas, extras = base.ler_pecas(ORIGEM)
        if "CC-BY-4.0" not in str(extras.get("license", "")):
            raise RuntimeError("a base do cão não diz CC-BY-4.0: %s" % extras.get("license"))
        (V, T), = pecas.values()
        lat = V[:, 0] * 0
        # depois das matrizes do arquivo: x ao comprido, y para cima, z de lado
        bx, by, lat = deformar(V[:, 0], V[:, 1], V[:, 2])
        P = np.stack([lat * S, (by - CHAO) * S, (MEIO_X - bx) * S], 1)
        V2, Q = bicho.remalhar(bpy, [(P, T)], 0.004, sub=1, relato=relato)
        F, org = bicho.campo_de_malha(V2, Q, H, CAIXA_LO, CAIXA_HI, relato)
        F = bicho.alisar(F, 2)
        # sobrancelha, para o olho não ficar numa parede lisa
        F = bicho.unir(F, org, H, Cone(B(-2.90, 1.70, 0.20), B(-2.66, 1.76, 0.33), 0.0060, 0.0070), 0.022)
        F = bicho.unir(F, org, H, _NARIZ, 0.004)
        F = bicho.cavar(F, org, H, Elip(B(-3.625, 1.45, 0.075), (0.0028, 0.0040, 0.005)), 0.002)
        # a boca é um rasgo de 13 mm de fundo; o miolo fica, e faz de língua quando a mandíbula abre
        x, y, z = bicho.eixos_da_grade(F, org, H)
        rasgo = _BOCA.d(x[:, None, None], y[None, :, None], z[None, None, :])
        F = np.maximum(F, np.minimum(-rasgo, F + 0.013)).astype(np.float32)
        F = bicho.cavar(F, org, H, Elip(OLHO + (0.006, 0, 0.004), (0.0120, 0.0088, 0.0125)), 0.003)
        F = bicho.chao(F, org, H)
        return dict(F=F, org=org)

    d = bicho.com_cache(arq, [os.path.abspath(__file__), ORIGEM] if not os.environ.get("CAO_CACHE") else [], construir)
    _CORPO_FORMA = base.GradeSDF(d["F"], d["org"], H)
    return _CORPO_FORMA


# ---------------------------------------------------------------------------------------------
# Marcos do esqueleto (metros, lado esquerdo)
# ---------------------------------------------------------------------------------------------
J = dict(
    bacia=B(1.45, 0.45), lombo=B(0.70, 0.50), dorso=B(0.0, 0.48), peito=B(-0.65, 0.55), base=B(-1.15, 0.65),
    pesc=B(-1.65, 1.02), atlas=B(-2.12, 1.45), nariz=B(-3.45, 1.40), gonzo=B(-2.45, 1.22), queixo=B(-3.35, 1.08),
    orelha_a=B(-2.33, 1.86, 0.36), orelha_b=B(-2.30, 1.24, 0.62),
    c0=B(1.95, 0.58), c1=B(2.45, 0.53), c2=B(2.95, 0.56), c3=B(3.42, 0.88), c4=B(3.76, 1.60),
    escapula=B(-0.90, 0.70, 0.40), ombro=B(-1.55, -0.15, 0.50), cotovelo=B(-1.08, -0.88, 0.50),
    carpo=B(-1.15, -2.12, 0.48), mao=B(-1.42, -2.58, 0.48), unha_d=B(-1.76, -2.70, 0.48),
    anca=B(1.35, 0.30, 0.42), soldra=B(1.22, -0.92, 0.48), jarrete=B(2.58, -1.76, 0.48),
    pe=B(2.50, -2.56, 0.48), unha_t=B(2.19, -2.70, 0.48),
)


def _un(v):
    v = np.array(v, float)
    return v / np.linalg.norm(v)


PE_BASE = J["orelha_a"] + (-0.007, -0.010, 0.0)
PE_PONTA = _un((0.30, 0.95, 0.06))         # para onde aponta a orelha em pé
PE_COSTAS = _un((0.35, 0.10, -0.90))       # para onde olha a face peluda dela


def _na_junta(a, b):
    """Ponta do osso no plano sagital da junta."""
    return (J[a][0], J[b][1], J[b][2])


def tabela():
    j = {k: tuple(v) for k, v in J.items()}
    t = [
        ("raiz", None, (0, 0, 0), (0, 0.08, 0)),
        ("bacia", "raiz", j["bacia"], j["lombo"]),
        ("coluna1", "bacia", j["lombo"], j["dorso"]),
        ("coluna2", "coluna1", j["dorso"], j["peito"]),
        ("coluna3", "coluna2", j["peito"], j["base"]),
        ("pescoco1", "coluna3", j["base"], j["pesc"]),
        ("pescoco2", "pescoco1", j["pesc"], j["atlas"]),
        ("cabeca", "pescoco2", j["atlas"], j["nariz"]),
        ("mandibula", "cabeca", j["gonzo"], j["queixo"]),
        ("orelha_l", "cabeca", j["orelha_a"], j["orelha_b"]),
        # segundo par, erguido: o jogo mostra um e encolhe o outro para dentro do crânio
        ("orelha_pe_l", "cabeca", tuple(PE_BASE), tuple(PE_BASE + 0.075 * PE_PONTA)),
        ("cauda1", "bacia", j["c0"], j["c1"]),
        ("cauda2", "cauda1", j["c1"], j["c2"]),
        ("cauda3", "cauda2", j["c2"], j["c3"]),
        ("cauda4", "cauda3", j["c3"], j["c4"]),
    ]
    for nomes, pai0 in (((("escapula", "escapula", "ombro"), ("braco", "ombro", "cotovelo"), ("antebraco", "cotovelo", "carpo"),
                          ("canela_d", "carpo", "mao"), ("pata_d", "mao", "unha_d")), "coluna3"),
                        ((("coxa", "anca", "soldra"), ("perna", "soldra", "jarrete"), ("canela_t", "jarrete", "pe"),
                          ("pata_t", "pe", "unha_t")), "bacia")):
        pai = pai0
        for nome, a, b in nomes:
            t.append((nome + "_l", pai, j[a], _na_junta(a, b)))
            pai = nome + "_l"
    return t


def volumes():
    c = {}
    cap = bicho.capsula
    tronco = Cone((0, B(0, -0.05)[1], J["bacia"][2]), (0, B(0, -0.10)[1], J["base"][2] - 0.03), 0.100, 0.122, sx=0.86)
    pesc = [Cone(tuple(J["base"] + (0, -0.02, -0.01)), tuple(J["pesc"]), 0.085, 0.076, sx=0.9),
            Cone(tuple(J["pesc"]), tuple(J["atlas"] + (0, -0.012, 0)), 0.076, 0.066, sx=0.9)]

    def d(prims, P):
        r = None
        for k in prims:
            v = k.d(np.abs(P[:, 0]), P[:, 1], P[:, 2])
            r = v if r is None else np.minimum(r, v)
        return r

    def fatia(prims, parte, tau):
        return (lambda P: d(prims, P) + (1.0 - parte(P)) * 0.09, tau)

    L = 0.035
    z1, z2, z3 = J["lombo"][2], J["dorso"][2], J["peito"][2]
    c["bacia"] = [fatia([tronco], lambda P: _d(z1 + L, z1 - L, P[:, 2]), 0.018)]
    c["coluna1"] = [fatia([tronco], lambda P: _d(z1 - L, z1 + L, P[:, 2]) * _d(z2 + L, z2 - L, P[:, 2]), 0.018)]
    c["coluna2"] = [fatia([tronco], lambda P: _d(z2 - L, z2 + L, P[:, 2]) * _d(z3 + L, z3 - L, P[:, 2]), 0.018)]
    c["coluna3"] = [fatia([tronco], lambda P: _d(z3 - L, z3 + L, P[:, 2]), 0.018)]
    eixo = J["atlas"] - J["base"]

    def tp(P):
        return ((P - J["base"]) @ eixo) / float(eixo @ eixo)

    c["pescoco1"] = [fatia(pesc, lambda P: _d(0.70, 0.35, tp(P)), 0.015)]
    c["pescoco2"] = [fatia(pesc, lambda P: _d(0.35, 0.70, tp(P)), 0.015)]
    cab = [Cone(tuple(B(-2.45, 1.50)), tuple(B(-3.40, 1.38)), 0.070, 0.040), Cone(tuple(B(-2.55, 1.28)), tuple(B(-3.15, 1.15)), 0.056, 0.040)]

    def abaixo(P):          # 1 da linha da boca para baixo, à frente do canto
        yb = B(0, BOCA_Y)[1]
        return _d(yb + 0.003, yb - 0.003, P[:, 1]) * _d(J["gonzo"][2] + 0.005, J["gonzo"][2] + 0.050, P[:, 2])

    c["cabeca"] = [(lambda P: d(cab, P) - 0.008 + 0.05 * abaixo(P), 0.010)]
    c["mandibula"] = [(lambda P: d(cab, P) - 0.008 + 0.05 * (1 - abaixo(P)), 0.010)]
    a, b = J["orelha_a"], J["orelha_b"]
    c["orelha_l"] = [cap(a + 0.22 * (b - a), b, 0.024, 0.005, 0.024)]
    for i in range(4):
        c["cauda%d" % (i + 1)] = [cap(J["c%d" % i], J["c%d" % (i + 1)], 0.026 - 0.003 * i, 0.007)]
    j = J
    c["escapula_l"] = [cap(j["escapula"] + (0.03, -0.03, 0), j["ombro"] + (0.01, 0.01, -0.01), 0.036, 0.014)]
    c["braco_l"] = [cap(j["ombro"] + (0.01, -0.01, -0.01), j["cotovelo"] + (0, 0.02, 0), 0.040, 0.012)]
    c["antebraco_l"] = [cap(j["cotovelo"], j["carpo"], 0.032, 0.010, 0.022)]
    c["canela_d_l"] = [cap(j["carpo"], j["mao"], 0.022, 0.006)]
    c["pata_d_l"] = [cap(j["mao"], j["unha_d"], 0.022, 0.005)]
    c["coxa_l"] = [cap(j["anca"] + (0.03, -0.03, 0), j["soldra"] + (0.01, 0.02, 0), 0.060, 0.015, 0.045)]
    c["perna_l"] = [cap(j["soldra"], j["jarrete"], 0.040, 0.011, 0.022)]
    c["canela_t_l"] = [cap(j["jarrete"], j["pe"], 0.022, 0.006)]
    c["pata_t_l"] = [cap(j["pe"], j["unha_t"], 0.022, 0.005)]
    return c


# ---------------------------------------------------------------------------------------------
# Malha e UV
# ---------------------------------------------------------------------------------------------
FATOR_POUPAR = 0.004


def _na_cabeca(P):
    """0 no pescoço, 1 da orelha para a frente."""
    return _d(B(-2.0, 0)[2], B(-2.45, 0)[2], P[:, 2]) * _d(B(0, 0.55)[1], B(0, 0.95)[1], P[:, 1])


def poupar(V):
    w = 0.7 * _na_cabeca(V)
    return np.maximum(w, 0.5 * (V[:, 1] < 0.07))


def rotulos(C, N):
    x, y, z = C[:, 0], C[:, 1], C[:, 2]
    r = np.full(len(C), "tronco", dtype=object)
    r[(z < B(0.75, 0)[2])] = "garupa"
    r[(z > B(-1.35, 0)[2]) & (y > B(0, 0.1)[1])] = "frente"
    a, b = J["orelha_a"], J["orelha_b"]
    P = np.stack([x, y, z], 1)
    d, t = bicho.dist_seg(P, a, b)
    r[(d < 0.032) & (t > 0.12) & (x > 0.036)] = "orelha"
    r[(y < B(0, -0.95)[1]) & (z > 0)] = "perna_d"
    r[(y < B(0, -0.95)[1]) & (z < 0)] = "perna_t"
    r[(z < B(2.05, 0)[2]) & (y > B(0, 0.3)[1])] = "cauda"
    return r


ILHAS = {
    "tronco": dict(escala=1.0),
    "garupa": dict(escala=1.0),
    "frente": dict(escala=1.15),
    "orelha": dict(escala=1.0, ponta=J["orelha_b"], corte=lambda x, y, z: 8.0 * max(0.0, x - 0.06) / 0.02),
    "perna_d": dict(escala=1.0, ponta=J["unha_d"], corte=lambda x, y, z: 10.0 * max(0.0, x - 0.055) / 0.01),
    "perna_t": dict(escala=1.0, ponta=J["unha_t"], corte=lambda x, y, z: 10.0 * max(0.0, x - 0.055) / 0.01),
    "cauda": dict(escala=1.0, ponta=J["c4"], corte=lambda x, y, z: 0.0),
}

# ---------------------------------------------------------------------------------------------
# Pelo: comprimento, sentido, cor
# ---------------------------------------------------------------------------------------------
_TRAS = np.array([0.0, 0.0, -1.0])
_BAIXO = np.array([0.0, -1.0, 0.0])


def _partes(P):
    L = bicho.lado_esq(P)
    d = {"L": L}
    cab = _na_cabeca(L)
    d["cabeca"] = cab
    d["focinho"] = _d(B(-2.62, 0)[2], B(-2.95, 0)[2], L[:, 2]) * (L[:, 1] > B(0, 0.7)[1])
    do, to = bicho.dist_seg(L, J["orelha_a"], J["orelha_b"])
    d["orelha"] = _d(0.034, 0.022, do) * _d(0.05, 0.25, to) * _d(0.034, 0.042, L[:, 0])
    dc = np.full(len(P), 9.0)
    tan = np.zeros((len(P), 3))
    for i in range(4):
        a, b = J["c%d" % i], J["c%d" % (i + 1)]
        q, _t = bicho.dist_seg(L, a, b)
        m = q < dc
        dc = np.where(m, q, dc)
        tan[m] = (b - a) / np.linalg.norm(b - a)
    d["cauda"] = _d(0.050, 0.036, dc) * _d(B(1.9, 0)[2], B(2.15, 0)[2], L[:, 2])
    d["cauda_tan"] = tan
    alto_perna = np.where(L[:, 2] > 0, B(0, -0.95)[1], B(0, -1.05)[1])
    d["perna"] = _d(alto_perna + 0.03, alto_perna - 0.05, L[:, 1])
    d["pata"] = _d(B(0, -2.30)[1], B(0, -2.50)[1], L[:, 1])
    return d


def comprimento(P, N):
    """Comprimento do pelo em metros."""
    d = _partes(P)
    L = d["L"]
    y, z = L[:, 1], L[:, 2]
    r = np.full(len(P), 0.0135)
    r = r + 0.0045 * _d(0.55, 0.95, N[:, 1])                                             # risca do lombo
    r = r - 0.004 * _d(-0.5, -0.9, N[:, 1])                                             # barriga rala
    colar = _d(B(-0.6, 0)[2], B(-1.3, 0)[2], z) * _d(B(0, -0.7)[1], B(0, -0.2)[1], y)
    r = r + 0.0095 * colar                                                              # pescoço e peito
    culote = _d(B(1.55, 0)[2], B(1.95, 0)[2], z) * _d(B(0, -1.5)[1], B(0, -0.9)[1], y) * _d(-0.1, -0.6, N[:, 2])
    r = r + 0.010 * culote
    r = r * (1 - d["perna"]) + d["perna"] * (0.0050 + 0.0060 * _d(-0.3, -0.8, N[:, 2]) * (1 - d["pata"]))
    r = r * (1 - d["pata"]) + 0.0032 * d["pata"]
    r = r * (1 - d["cabeca"]) + 0.0065 * d["cabeca"]
    r = r * (1 - d["focinho"]) + 0.0 * d["focinho"]
    r = r * (1 - d["orelha"]) + 0.0075 * d["orelha"]
    r = r * (1 - d["cauda"]) + 0.0250 * d["cauda"]
    # nada no nariz, nas pálpebras, na sola nem dentro da boca
    nu = np.maximum(_nariz(L), _d(R_OLHO + 0.0035, R_OLHO, np.linalg.norm(L - OLHO, axis=1)))
    nu = np.maximum(nu, _d(0.004, 0.001, y) * _d(-0.4, -0.8, N[:, 1]))
    nu = np.maximum(nu, _dentro_da_boca(L))
    return r * (1 - nu)


def _nariz(L):
    return _d(0.0030, 0.0005, _NARIZ.d(L[:, 0], L[:, 1], L[:, 2]))


def _dentro_da_boca(L):
    d = Elip(B(-3.22, BOCA_Y - 0.01), (0.060, 0.0048, 0.068), rot=(3, 0, 0)).d(L[:, 0], L[:, 1], L[:, 2])
    return _d(0.0012, -0.0004, d)


def sentido(P, N):
    """Para onde o pelo deita: do nariz para a cauda, para baixo nas pernas e no peito. Tangente à pele."""
    d = _partes(P)
    s = np.where(P[:, 0:1] >= 0, 1.0, -1.0)
    f = np.tile(_TRAS + 0.35 * _BAIXO, (len(P), 1))
    y = d["L"][:, 1]
    lado = _d(0.2, 0.9, np.abs(N[:, 0]))
    f = f + (0.35 * lado)[:, None] * _BAIXO
    peito = _d(0.2, 0.7, N[:, 2]) * _d(B(0, 1.0)[1], B(0, 0.6)[1], y)
    f = f * (1 - peito[:, None]) + peito[:, None] * _BAIXO
    f = f * (1 - d["perna"][:, None]) + d["perna"][:, None] * (_BAIXO + 0.25 * _TRAS)
    f = f * (1 - d["orelha"][:, None]) + d["orelha"][:, None] * (_BAIXO + 0.1 * _TRAS)
    f = f * (1 - d["cauda"][:, None]) + d["cauda"][:, None] * d["cauda_tan"]
    # redemoinhos, para não parecer penteado
    k = 1 / 0.045
    f[:, 0] += s[:, 0] * 0.55 * (bicho.ruido(d["L"][:, 0] * k, d["L"][:, 1] * k, d["L"][:, 2] * k, 5) - 0.5)
    f[:, 1] += 0.55 * (bicho.ruido(d["L"][:, 0] * k, d["L"][:, 1] * k, d["L"][:, 2] * k, 9) - 0.5)
    f = f - (f * N).sum(1, keepdims=True) * N
    return f / np.maximum(np.linalg.norm(f, axis=1, keepdims=True), 1e-6)


def _fios(P, tam, semente, f=None, estica=0.52):
    """Com f (sentido do pelo), o fio é mais comprido que largo.
    Fio mais próximo numa grade de pontos sacudidos: (distância / tam, sorteio 0..1 do fio)."""
    q = P / tam
    b0 = np.floor(q).astype(np.int64)
    melhor = np.full(len(P), 9.0)
    sorte = np.zeros(len(P))
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for dz in (-1, 0, 1):
                c = b0 + (dx, dy, dz)
                j = np.stack([bicho._hash(c[:, 0], c[:, 1], c[:, 2], semente + k) for k in range(3)], 1)
                v = c + j - q
                if f is not None:
                    v = v - (estica * (v * f).sum(1))[:, None] * f
                d = np.linalg.norm(v, axis=1)
                m = d < melhor
                melhor = np.where(m, d, melhor)
                sorte = np.where(m, bicho._hash(c[:, 0], c[:, 1], c[:, 2], semente + 7), sorte)
    return melhor, sorte


def _cor_do_pelo(P, N):
    """Desenho da pelagem em tons claros, que o jogo multiplica por uma cor."""
    d = _partes(P)
    L = d["L"]
    y = L[:, 1]
    cor = np.tile(np.array([0.78, 0.76, 0.73]), (len(P), 1))
    manto = _d(0.10, 0.85, N[:, 1]) * (1 - d["perna"])
    cor = bicho.mistura(cor, [0.50, 0.48, 0.46], manto * 0.85)
    claro = np.maximum(_d(-0.2, -0.8, N[:, 1]), 0.9 * _d(0.35, 0.8, N[:, 2]) * _d(B(0, 0.7)[1], B(0, 0.3)[1], y) * (L[:, 0] < 0.06))
    cor = bicho.mistura(cor, [0.98, 0.97, 0.94], claro * 0.8)
    cor = bicho.mistura(cor, [0.90, 0.88, 0.84], d["perna"] * 0.6)
    cor = bicho.mistura(cor, [0.42, 0.40, 0.39], d["orelha"] * 0.8)
    cor = bicho.mistura(cor, [0.36, 0.34, 0.33], d["focinho"] * 0.75 * _d(B(0, 1.05)[1], B(0, 1.35)[1], y))
    cor = bicho.mistura(cor, [0.44, 0.42, 0.40], d["cauda"] * _d(-0.2, 0.6, N[:, 1]) * 0.7)
    m = bicho.fbm(L[:, 0] / 0.05, y / 0.05, L[:, 2] / 0.05, 3, 2)
    return cor * (0.86 + 0.28 * m)[:, None]


FIO = 0.0025            # mais grosso que o real: a dois metros, um fio de verdade é menor que um pixel
TUFO = 0.0095


def pintar(P, N, ao):
    """A pele por baixo: a mesma pelagem, mais escura, com riscos no sentido do pelo."""
    L = bicho.lado_esq(P)
    cor = _cor_do_pelo(P, N)
    f = sentido(P, N)
    k = np.cross(N, f)
    ao_longo, atraves = (P * f).sum(1), (P * k).sum(1)
    risco = bicho.ruido(atraves / 0.0011, ao_longo / 0.010, L[:, 1] / 0.03, 3)
    dist, sorte = _fios(L, FIO, 11)
    curto = _d(0.009, 0.002, comprimento(P, N))
    cor = cor * ((0.52 + 0.44 * curto) * (0.80 + 0.40 * risco) * (0.90 + 0.2 * sorte))[:, None]
    cor = cor * (0.35 + 0.65 * ao)[:, None]
    rug = np.full(len(P), 0.82)
    nariz = _nariz(L)
    pele_n = np.array([0.055, 0.050, 0.050]) * (0.7 + 0.6 * bicho.ruido(L[:, 0] / 0.0011, L[:, 1] / 0.0011, L[:, 2] / 0.0011, 4))[:, None]
    cor = bicho.mistura(cor, pele_n, nariz)
    rug = rug * (1 - nariz) + 0.30 * nariz
    borda = _d(R_OLHO + 0.0040, R_OLHO + 0.0012, np.linalg.norm(L - OLHO, axis=1))
    cor = bicho.mistura(cor, [0.05, 0.045, 0.045], borda)
    rug = rug * (1 - borda) + 0.45 * borda
    boca = _dentro_da_boca(L)
    cor = bicho.mistura(cor, [0.10, 0.045, 0.045], boca)
    # almofadas e unhas
    sola = _d(0.005, 0.0015, L[:, 1]) * _d(-0.3, -0.7, N[:, 1])
    unha = np.maximum(_d(0.020, 0.012, np.linalg.norm(L - (J["unha_d"] + (0, -0.006, 0.004)), axis=1)),
                      _d(0.020, 0.012, np.linalg.norm(L - (J["unha_t"] + (0, -0.006, 0.004)), axis=1)))
    vao = _d(0.70, 0.95, np.abs(np.sin(np.pi * (L[:, 0] - J["unha_d"][0]) / 0.0105)))
    cor = bicho.mistura(cor, [0.10, 0.09, 0.09], np.maximum(sola, unha * 0.55 * vao))
    return np.clip(cor, 0, 1), np.clip(rug, 0.04, 1)


def pos_textura(imgs, nivel):
    """Debaixo do pelo ninguém vê relevo: normal e rugosidade ficam com um quarto do tamanho."""
    if nivel == "perto":
        for k in ("normal", "orm"):
            a = imgs[k]
            imgs[k] = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4


def detalhe(x, y, z):
    P = np.abs(np.stack([x, y, z], 1) * (1, 1, 1))
    return 0.00022 * (bicho.ruido(P[:, 0] / 0.0022, P[:, 1] / 0.0022, P[:, 2] / 0.0045, 21) - 0.5)


def pintar_fios(P, N, ao):
    """Textura das cascas: cor do fio e, no lugar da rugosidade, a altura dele (0 a 1)."""
    L = bicho.lado_esq(P)
    cor = _cor_do_pelo(P, N)
    f = sentido(P, N)
    f[:, 0] *= np.where(P[:, 0] >= 0, 1.0, -1.0)
    dist, sorte = _fios(L, FIO, 11, f)
    # tufos: fios vizinhos crescem juntos e têm a mesma cor. É o que se vê de longe, e o que quebra o contorno
    d2, s2 = _fios(L, TUFO, 41, f, 0.74)
    alto = (0.60 + 0.40 * sorte) * np.clip(1.30 - 0.85 * d2, 0.25, 1) * (0.55 + 0.45 * s2)
    h = np.clip(alto * np.clip(1.35 - 1.25 * dist, 0, 1) * 1.12, 0, 1)
    cor = cor * ((0.86 + 0.28 * sorte) * (0.68 + 0.50 * s2) * np.clip(1.25 - 0.55 * d2, 0.55, 1.1))[:, None] * (0.72 + 0.28 * ao)[:, None]
    return np.clip(cor, 0, 1), h


# ---------------------------------------------------------------------------------------------
# Orelhas em pé
# ---------------------------------------------------------------------------------------------
def _orelhas_em_pe(bpy, o, nomes):
    """Copia as orelhas caídas, vira a cópia para cima e a prende aos ossos `orelha_pe`. A textura é a mesma.
    Junta a cópia a `o` e devolve (posição de antes, giro) de cada vértice novo, para o pelo."""
    import bmesh
    import esqueleto
    import montar
    W = _pesos_de(o, nomes)
    copias, antes, giros = [], [], []
    for lado, sn in (("l", 1.0), ("r", -1.0)):
        d = o.copy()
        d.data = o.data.copy()
        bpy.context.scene.collection.objects.link(d)
        fora = W[:, nomes.index("orelha_" + lado)] <= 0.55
        bm = bmesh.new()
        bm.from_mesh(d.data)
        bm.verts.ensure_lookup_table()
        bmesh.ops.delete(bm, geom=[bm.verts[i] for i in np.nonzero(fora)[0]], context="VERTS")
        bm.to_mesh(d.data)
        bm.free()
        P = esqueleto.vertices_gltf(d.data)
        esp = np.array([sn, 1.0, 1.0])
        def base3(eixo, costas):
            e = _un(eixo)
            c = _un(np.array(costas, float) - e * float(np.dot(costas, e)))
            return np.stack([e, c, np.cross(e, c)], 1)
        a = J["orelha_a"] * esp
        # no lado direito tudo é espelho: o giro continua sendo giro
        G = base3(PE_PONTA * esp, PE_COSTAS * esp) @ base3((J["orelha_b"] - J["orelha_a"]) * esp, np.array([1.0, 0.3, 0.0]) * esp).T
        Q = (P - a) @ G.T
        ao_longo = Q @ (PE_PONTA * esp)
        # afina para a ponta: orelha em pé é triângulo
        afina = 1.0 - 0.45 * np.clip(ao_longo / 0.085, 0, 1)
        Q = (Q - ao_longo[:, None] * (PE_PONTA * esp)) * (1.05 * afina)[:, None] + ao_longo[:, None] * (PE_PONTA * esp) * 0.92
        d.data.vertices.foreach_set("co", ambiente.para_blender(Q + PE_BASE * esp).astype(np.float32).ravel())
        d.data.update()
        W2 = np.zeros((len(P), len(nomes)))
        W2[:, nomes.index("orelha_pe_" + lado)] = 1.0
        esqueleto.aplicar(d, W2, nomes)
        copias.append(d)
        antes.append(P)
        giros.append(np.tile(G, (len(P), 1, 1)))
    n = len(o.data.vertices)
    montar.juntar_em(bpy, o, copias)
    if len(o.data.vertices) != n + sum(len(a) for a in antes):
        raise RuntimeError("a junção das orelhas perdeu vértices")
    print("orelhas em pé: %d vértices" % (len(o.data.vertices) - n))
    return np.concatenate(antes), np.concatenate(giros)


# ---------------------------------------------------------------------------------------------
# Cascas
# ---------------------------------------------------------------------------------------------
PASSO_CASCA = 0.0016
MAX_CASCAS = 16


def _malha(me):
    """(P, N, triângulos, UV por canto) no glTF."""
    import esqueleto
    P = esqueleto.vertices_gltf(me)
    N = np.zeros(len(me.vertices) * 3, np.float32)
    me.vertices.foreach_get("normal", N)
    N = N.reshape(-1, 3).astype(float)
    N = np.stack([N[:, 0], N[:, 2], -N[:, 1]], 1)
    T = np.zeros(len(me.loops), np.int32)
    me.loops.foreach_get("vertex_index", T)
    uv = np.zeros(len(me.loops) * 2, np.float32)
    me.uv_layers.active.data.foreach_get("uv", uv)
    return P, N, T.reshape(-1, 3), uv.reshape(-1, 3, 2)


def _pesos_de(o, nomes):
    W = np.zeros((len(o.data.vertices), len(nomes)))
    idx = {g.index: nomes.index(g.name) for g in o.vertex_groups}
    for v in o.data.vertices:
        for g in v.groups:
            W[v.index, idx[g.group]] = g.weight
    return W


def _lascas(P, N, T, UV, W, comp, pente, alto, quantas, semente):
    """Tufos soltos: triângulos finos espetados no sentido do pelo. De frente somem no meio das cascas; no
    contorno, onde as cascas estão de perfil e só se vê o vão entre elas, são eles que fazem a franja."""
    rng = np.random.default_rng(semente)
    A, Bv, C = P[T[:, 0]], P[T[:, 1]], P[T[:, 2]]
    area = np.linalg.norm(np.cross(Bv - A, C - A), axis=1)
    c = comp[T].mean(1)
    peso = area * _d(0.0055, 0.0125, c)
    qual = rng.choice(len(T), quantas * 5, p=peso / peso.sum())
    bar = rng.dirichlet((1, 1, 1), len(qual))
    uv = (UV[qual] * bar[:, :, None]).sum(1)
    # só onde a textura tem fio alto, e na cor dele
    lado = alto.shape[0]
    h = alto[np.clip((uv[:, 1] * lado).astype(int), 0, lado - 1), np.clip((uv[:, 0] * lado).astype(int), 0, lado - 1)]
    bons = np.nonzero(h > 0.45)[0][:quantas]
    qual, bar, uv = qual[bons], bar[bons], uv[bons]
    n = len(bons)

    def em(X):
        return (X[T[qual]] * bar.reshape((n, 3) + (1,) * (X.ndim - 1))).sum(1)

    p, nn, f, comp1, w = em(P), em(N), em(pente), em(comp), em(W)
    nn /= np.maximum(np.linalg.norm(nn, axis=1, keepdims=True), 1e-6)
    d = f * 0.85 + nn * rng.uniform(0.25, 0.60, (n, 1)) + rng.normal(0, 0.13, (n, 3))
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    lat = np.cross(d, nn)
    lat /= np.maximum(np.linalg.norm(lat, axis=1, keepdims=True), 1e-6)
    g_ = rng.uniform(0, math.pi, (n, 1))
    lat = lat * np.cos(g_) + np.cross(d, lat) * np.sin(g_)
    larg = 0.0021 * rng.uniform(0.7, 1.3, (n, 1))
    raiz = p + nn * (0.22 * comp1)[:, None]
    ponta = raiz + d * (comp1 * rng.uniform(0.85, 1.35, n))[:, None]
    # os dois lados: a placa só pinta a frente do triângulo
    V = np.stack([raiz + lat * larg, raiz - lat * larg, ponta, raiz - lat * larg, raiz + lat * larg, ponta], 1).reshape(-1, 3)
    luz = np.tile([0.72, 0.72, 1.0], 2 * n)
    cor = np.stack([luz, luz, luz, np.full(6 * n, 0.92)], 1)
    return (V, np.arange(6 * n).reshape(-1, 3), np.repeat(uv[:, None], 6, 1).reshape(-1, 3, 2), cor,
            np.repeat(w, 6, 0), np.repeat(nn, 6, 0))


def _cascas(bpy, o, arm, nomes, W, material, nome, pula, comp, pente, alto, lascas):
    import cena
    import esqueleto
    P, N, T, UV = _malha(o.data)
    VV, TT, UU, CC, WW, NN, n = [], [], [], [], [], [], 0
    camadas = 0
    passo = PASSO_CASCA * pula
    for k in range(MAX_CASCAS // pula):
        # altura da casca acima da pele; em cada ponto, tau diz em que altura do fio local isso cai
        h = (k + 0.55) * passo
        tau = h / np.maximum(comp * 0.74, 1e-5)
        fica = (tau[T] < 0.97).any(1)
        if not fica.any():
            break
        camadas += 1
        usados, inv = np.unique(T[fica], return_inverse=True)
        t = np.clip(tau[usados], 0, 1.3)
        c = comp[usados]
        V = P[usados] + N[usados] * np.minimum(h, c * 0.74)[:, None] + pente[usados] * (0.85 * c * t ** 1.7)[:, None]
        # raiz escura, ponta clara: a sombra de um fio no outro
        luz = 0.50 + 0.50 * np.clip(t, 0, 1) ** 0.8
        alfa = 1.0 / (1.0 + np.clip(tau[usados], 0, 4))
        VV.append(V)
        TT.append(inv.reshape(-1, 3) + n)
        UU.append(UV[fica])
        CC.append(np.stack([luz, luz, luz, alfa], 1))
        WW.append(W[usados])
        NN.append(N[usados])
        n += len(usados)
    # as cascas de fora vêm antes na lista: o que elas tapam a placa nem chega a pintar
    TT, UU = TT[::-1], UU[::-1]
    lv, lt, lu, lc, lw, ln = _lascas(P, N, T, UV, W, comp, pente, alto, lascas, 7 + pula)
    VV.append(lv)
    TT.insert(0, lt + n)
    UU.insert(0, lu)
    CC.append(lc)
    WW.append(lw)
    NN.append(ln)
    n += len(lv)
    V, T2, U, C, W2 = (np.concatenate(a) for a in (VV, TT, UU, CC, WW))
    a = cena.malha_de(bpy, nome, ambiente.para_blender(V), T2)
    a.data.name = nome
    if len(a.data.polygons) != len(T2):
        raise RuntimeError("a malha do pelo perdeu faces na validação")
    # a luz do fio é a da pele de onde ele sai: a normal própria da casca vira do avesso onde ela dobra
    a.data.normals_split_custom_set_from_vertices(ambiente.para_blender(np.concatenate(NN)).tolist())
    camada = a.data.uv_layers.new(name=o.data.uv_layers.active.name)
    camada.data.foreach_set("uv", U.astype(np.float32).ravel())
    cor = a.data.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    cor.data.foreach_set("color", np.clip(C, 0, 1).astype(np.float32).ravel())
    a.data.color_attributes.active_color = cor
    a.data.materials.append(material)
    esqueleto.aplicar(a, W2, nomes)
    md = a.modifiers.new("esqueleto", "ARMATURE")
    md.object = arm
    a.parent = arm
    print("%s: %d cascas, %d triângulos, %d vértices" % (nome, camadas, len(T2), n))
    return a


def _material_pelo(bpy, arq):
    m = bpy.data.materials.new("pelo")
    m.use_nodes = True
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    b.inputs["Metallic"].default_value = 0.0
    b.inputs["Roughness"].default_value = 0.78
    tx = nt.nodes.new("ShaderNodeTexImage")
    tx.image = bpy.data.images.load(arq)
    nt.links.new(tx.outputs["Color"], b.inputs["Base Color"])
    nt.links.new(tx.outputs["Alpha"], b.inputs["Alpha"])
    return m


def preparar_previa(bpy):
    """O exportador só entende textura ligada direto; para a foto, liga também a cor de vértice e o recorte,
    como o jogo faz."""
    m = bpy.data.materials.get("pelo")
    if m is None:
        return
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    tx = next(n for n in nt.nodes if n.type == "TEX_IMAGE")
    vc = nt.nodes.new("ShaderNodeVertexColor")
    vc.layer_name = "Color"
    mc = nt.nodes.new("ShaderNodeVectorMath")
    mc.operation = "MULTIPLY"
    nt.links.new(tx.outputs["Color"], mc.inputs[0])
    nt.links.new(vc.outputs["Color"], mc.inputs[1])
    nt.links.new(mc.outputs[0], b.inputs["Base Color"])
    ma = nt.nodes.new("ShaderNodeMath")
    ma.operation = "MULTIPLY"
    nt.links.new(tx.outputs["Alpha"], ma.inputs[0])
    nt.links.new(vc.outputs["Alpha"], ma.inputs[1])
    corte = nt.nodes.new("ShaderNodeMath")
    corte.operation = "GREATER_THAN"
    corte.inputs[1].default_value = 0.5
    nt.links.new(ma.outputs[0], corte.inputs[0])
    nt.links.new(corte.outputs[0], b.inputs["Alpha"])
    bpy.context.scene.cycles.transparent_max_bounces = 40


def _olhos(bpy, arm, nomes, simples):
    import cena
    import esqueleto
    nl, na = (6, 8) if simples else (12, 20)
    V, T = [], []
    for s in (1.0, -1.0):
        ini = len(V)
        for i in range(nl + 1):
            th = math.pi * i / nl
            for j in range(na):
                ph = 2 * math.pi * j / na
                V.append((s * OLHO[0] + R_OLHO * math.sin(th) * math.cos(ph) - s * 0.0012, OLHO[1] + R_OLHO * math.cos(th),
                          OLHO[2] + R_OLHO * math.sin(th) * math.sin(ph) - 0.001))
        for i in range(nl):
            for j in range(na):
                a, b = ini + i * na + j, ini + i * na + (j + 1) % na
                c, d = b + na, a + na
                if i > 0:
                    T.append((a, b, c))
                if i < nl - 1:
                    T.append((a, c, d))
    o = cena.malha_de(bpy, "olhos", ambiente.para_blender(np.array(V)), np.array(T))
    o.data.name = "olhos"
    m = bpy.data.materials.new("olho")
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (0.022, 0.011, 0.006, 1)
    b.inputs["Roughness"].default_value = 0.06
    o.data.materials.append(m)
    W = np.zeros((len(V), len(nomes)))
    W[:, nomes.index("cabeca")] = 1.0
    esqueleto.aplicar(o, W, nomes)
    md = o.modifiers.new("esqueleto", "ARMATURE")
    md.object = arm
    o.parent = arm
    return o


def extras(bpy, o, arm, nivel, tabela_, vol):
    import assar
    import montar
    from PIL import Image
    nomes = [t[0] for t in tabela_]
    olhos = _olhos(bpy, arm, nomes, nivel != "perto")
    if nivel != "perto":
        _orelhas_em_pe(bpy, o, nomes)
        return [olhos]
    lado = NIVEIS[nivel]["tex"]
    q = assar.quadros(o.data)
    imgs = assar.assar(_CORPO_FORMA, q, lado, lado, pintar_fios, detalhe=None, dilatacao=16, escala=ESCALA)
    # recorte em 0,5: a altura do fio ocupa de 0,5 a 1
    alfa = 0.5 + 0.5 * imgs["orm"][..., 1]
    rgba = np.concatenate([imgs["cor"], alfa[..., None]], -1)
    arq = os.path.join(montar.TEX, "cao_pelo.png")
    Image.fromarray((np.clip(rgba[::-1], 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA").save(arq)
    m = _material_pelo(bpy, arq)
    # o pelo da orelha em pé é o da caída, virado junto com ela
    P0, N0, _t, _u = _malha(o.data)
    antes, giros = _orelhas_em_pe(bpy, o, nomes)
    P1, N1, _t, _u = _malha(o.data)
    k = len(P0)
    N_antes = np.einsum("nji,nj->ni", giros, N1[k:])
    comp = np.concatenate([comprimento(P0, N0), comprimento(antes, N_antes) * 0.75])
    pente = np.concatenate([sentido(P0, N0), np.einsum("nij,nj->ni", giros, sentido(antes, N_antes))])
    W = _pesos_de(o, nomes)
    alto = imgs["orm"][..., 1]
    cheio = _cascas(bpy, o, arm, nomes, W, m, "pelo", 1, comp, pente, alto, 1700)
    ralo = _cascas(bpy, o, arm, nomes, W, m, "pelo_ralo", 2, comp, pente, alto, 800)
    ralo.hide_render = True
    return [olhos, cheio, ralo]


# ---------------------------------------------------------------------------------------------
# Clipes. Números complexos: c = z + iy; girar por +b leva para a frente a ponta de um osso que pende.
# ---------------------------------------------------------------------------------------------
FPS = 60
g = math.radians
CLIPES = {
    # passada em metros por ciclo; fases: quando cada pata pousa; pe: (à frente, atrás) do ponto neutro
    "andar": dict(passada=0.66, quadros=42, apoio=0.62, levanta=(0.040, 0.034), fases=dict(tl=0.0, dl=0.25, tr=0.5, dr=0.75)),
    "trote": dict(passada=0.98, quadros=28, apoio=0.44, levanta=(0.060, 0.050), fases=dict(tl=0.0, dr=0.0, tr=0.5, dl=0.5)),
    "galope": dict(passada=1.75, quadros=22, apoio=0.25, levanta=(0.085, 0.080), fases=dict(tl=0.0, tr=0.09, dr=0.42, dl=0.53)),
    "parado": dict(quadros=360),
    "sentado": dict(quadros=300),
    "cheirar": dict(quadros=240),
    "cocar": dict(quadros=120),
    "deitado": dict(quadros=360),
    "sacudir": dict(quadros=78),
}
NEUTRO_D, NEUTRO_T = -0.030, 0.062        # onde as patas ficam em pé, em relação à pose do arquivo


class _Corpo:
    """Cadeia da bacia até a base do pescoço, com um ângulo por osso."""

    def __init__(self, dz, dy, angulos):
        import animar as an
        self.a = angulos
        self.o = {}
        pos = an.R["bacia"][0] + complex(dz, dy)
        ant = None
        for n in ("bacia", "coluna1", "coluna2", "coluna3"):
            if ant is not None:
                pos = self.p(ant, an.R[n][0])
            self.o[n] = (an.R[n][0], pos)
            ant = n

    def p(self, osso, ponto):
        r0, w0 = self.o[osso]
        return w0 + (ponto - r0) * cmath.exp(1j * self.a[osso])


def _dois(A, C, L1, L2, sinal):
    import animar as an
    d_real = abs(C - A)
    d = min(max(d_real, abs(L1 - L2) + 1e-5), (L1 + L2) * 0.998)
    a = math.acos(max(-1.0, min(1.0, (L1 * L1 + d * d - L2 * L2) / (2 * L1 * d))))
    M = A + L1 * cmath.exp(1j * (an.ang(C - A) + sinal * a))
    return M, A + (C - A) * (d / max(d_real, 1e-9)), max(0.0, d_real - (L1 + L2) * 0.998)


def _diant(lado, corpo, T, b_pata, b_ca):
    import animar as an
    R = an.R
    e0, s0 = R["escapula_" + lado]
    h0, c0 = R["braco_" + lado]
    a0, k0 = R["antebraco_" + lado]
    m0, f0 = R["canela_d_" + lado]
    p0, t0 = R["pata_d_" + lado]
    F = T - an.rot(t0 - p0, b_pata)
    C = F - an.rot(f0 - m0, b_ca)
    b3 = corpo.a["coluna3"]
    E = corpo.p("coluna3", e0)
    b_sc = b3 + max(-0.30, min(0.30, 0.45 * an.dif(an.ang(F - E), an.ang(f0 + NEUTRO_D - e0))))
    S_ = E + an.rot(s0 - e0, b_sc)
    M, C, falta = _dois(S_, C, abs(c0 - h0), abs(k0 - a0), -1)
    return {"escapula": b_sc, "braco": an.dif(an.ang(M - S_), an.ang(c0 - h0)), "antebraco": an.dif(an.ang(C - M), an.ang(k0 - a0)),
            "canela_d": b_ca, "pata_d": b_pata}, falta


def _tras(lado, corpo, T, b_pata, b_mt):
    import animar as an
    R = an.R
    h0, s0 = R["coxa_" + lado]
    p0, j0 = R["perna_" + lado]
    m0, f0 = R["canela_t_" + lado]
    q0, t0 = R["pata_t_" + lado]
    F = T - an.rot(t0 - q0, b_pata)
    K = F - an.rot(f0 - m0, b_mt)
    Q = corpo.p("bacia", h0)
    M, K, falta = _dois(Q, K, abs(s0 - h0), abs(j0 - p0), +1)
    return {"coxa": an.dif(an.ang(M - Q), an.ang(s0 - h0)), "perna": an.dif(an.ang(K - M), an.ang(j0 - p0)),
            "canela_t": b_mt, "pata_t": b_pata}, falta


CA0, MT0 = -g(14.0), g(4.0)          # inclinação da canela em pé


def _passo(u, ap, meio, levanta, tras):
    """Pata na fase u desde o pouso: (dz da unha, y da unha, ângulo da pata, ângulo da canela)."""
    import animar as an
    em_pe, sai = (MT0, -g(38.0)) if tras else (CA0, -g(52.0))
    pousa = em_pe + (g(12.0) if tras else g(20.0))
    if u < ap:
        us = u / ap
        q = an.suave((us - 0.62) / 0.38)
        entra = 1 - an.suave(us / 0.30)
        return meio * (1 - 2 * us), 0.0, -g(48.0) * q, em_pe + (pousa - em_pe) * entra + (sai - em_pe) * q
    uw = (u - ap) / (1 - ap)
    m = -(1.0 - ap) / ap
    gz = (uw ** 3 - 2 * uw ** 2 + uw) * m + (-2 * uw ** 3 + 3 * uw ** 2) + (uw ** 3 - uw ** 2) * m
    dz = -meio + 2 * meio * gz
    y = levanta * math.sin(math.pi * uw ** 0.85) ** 1.2
    b_p = an.chaves([(0, -g(48.0)), (0.25, -g(80.0)), (0.62, -g(28.0)), (0.88, g(6.0)), (1, 0)], uw)
    dobra = -g(62.0) if tras else -g(98.0)
    b_c = an.chaves([(0, sai), (0.32, dobra), (0.68, em_pe + (g(2.0) if tras else -g(18.0))), (1, pousa)], uw)
    return dz, y, b_p, b_c


def _pernas(mundo, diag, corpo, nome, t):
    import animar as an
    c = CLIPES[nome]
    ap = c["apoio"]
    meio = c["passada"] * ap / 2
    for lado in ("l", "r"):
        for tras in (False, True):
            f = c["fases"][("t" if tras else "d") + lado]
            u = (t - f) % 1.0
            dz, y, b_p, b_c = _passo(u, ap, meio, c["levanta"][int(tras)], tras)
            osso = "pata_t_" if tras else "pata_d_"
            T = an.R[osso + lado][1] + (NEUTRO_T if tras else NEUTRO_D) + dz + 1j * y
            a, falta = (_tras if tras else _diant)(lado, corpo, T, b_p, b_c)
            for k, v in a.items():
                mundo["%s_%s" % (k, lado)] = v
            diag[osso + lado] = (falta, u < ap)


def _pose(mundo, extras, dz, dy):
    import animar as an
    p = an._locais(mundo, extras, dy)
    p["bacia"]["dz"] = dz
    for lado in ("l", "r"):
        p["orelha_pe_" + lado]["s"] = 0.02        # guardadas; quem as quer é o jogo
    return p


def _cauda(mundo, b, onda):
    for i in range(4):
        mundo["cauda%d" % (i + 1)] = b + onda(i)


def _locomocao(nome, t):
    c = CLIPES[nome]
    ap = c["apoio"]
    diag = {}
    w = 2 * math.pi
    ex = {}
    if nome == "galope":
        # encolhido aos 0,86 do ciclo, esticado aos 0,38
        f = math.cos(w * (t - 0.86))
        a0 = g(15.0) * f
        inc = g(5.0) * math.cos(w * (t - 0.66))
        ang = {"bacia": inc + a0, "coluna1": inc + 0.35 * a0, "coluna2": inc - 0.35 * a0, "coluna3": inc - 0.80 * a0}
        dy = -0.066 + 0.012 * math.cos(2 * w * (t - 0.86)) + 0.010 * f
        corpo = _Corpo(-0.012 * f, dy, ang)
        dz = -0.012 * f
        pesc, cab = -g(24.0) + g(5.0) * f, -g(4.0)
        _cauda_onda = lambda i: g(6.0) + g(9.0) * math.cos(w * (t - 0.30) - 0.7 * i)
    else:
        trote = nome == "trote"
        meio_d, meio_t = c["fases"]["dl"] + ap / 2, c["fases"]["tl"] + ap / 2
        sobe = -0.010 if trote else 0.006
        base_y = -0.040 if trote else -0.028
        dy_d = base_y + sobe * math.cos(2 * w * (t - meio_d))
        dy_t = base_y + sobe * math.cos(2 * w * (t - meio_t))
        b = (dy_d - dy_t) / 0.34
        ang = {k: b for k in ("bacia", "coluna1", "coluna2", "coluna3")}
        dy, dz = dy_t, 0.0
        corpo = _Corpo(dz, dy, ang)
        pesc = -g(14.0 if trote else 12.0) + g(1.0 if trote else 3.2) * math.cos(2 * w * (t - meio_d) + 0.5)
        cab = 0.3 * pesc
        _cauda_onda = lambda i: g(1.5) * math.cos(2 * w * t - 0.6 * i)
        # a bacia rola e a coluna serpenteia uma vez por ciclo
        s = math.sin(w * (t - c["fases"]["tl"]))
        amp = 1.6 if trote else 1.8            # mais que isto o ombro arrasta a pata apoiada
        ex["coluna1"] = dict(rz=g(amp) * s)
        ex["coluna3"] = dict(rz=-g(amp) * s)
        for i in range(4):
            ex["cauda%d" % (i + 1)] = dict(rz=g(3.0 + i) * math.sin(w * t - 0.5 * i))
    mundo = dict(ang)
    _pernas(mundo, diag, corpo, nome, t)
    b3 = ang["coluna3"]
    mundo["pescoco1"] = 0.4 * b3 + 0.7 * pesc
    mundo["pescoco2"] = 0.2 * b3 + pesc
    mundo["cabeca"] = cab
    _cauda(mundo, ang["bacia"], _cauda_onda)
    if nome != "andar":
        bate = math.cos((w if nome == "galope" else 2 * w) * t - 1.0)
        for lado, sn in (("l", 1), ("r", -1)):
            mundo["orelha_" + lado] = cab + g(-10.0 if nome == "galope" else 0) + g(8.0) * bate
    return _pose(mundo, ex, dz, dy), diag


def _parado(t):
    import animar as an
    w = 2 * math.pi
    diag = {}
    resp = math.sin(w * t * 3)
    peso = math.sin(w * t)
    dy = -0.020 + 0.0012 * resp
    ang = {"bacia": g(0.4) * peso, "coluna1": g(0.4) * peso + g(0.5) * resp, "coluna2": g(0.3) * resp, "coluna3": g(0.2) * peso}
    corpo = _Corpo(0.004 * peso, dy, ang)
    mundo = dict(ang)
    for lado, k in (("l", 0.012), ("r", -0.010)):
        T = an.R["pata_d_" + lado][1] + NEUTRO_D + k
        a, falta = _diant(lado, corpo, T, 0.0, CA0)
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_d_" + lado] = (falta, True)
        T = an.R["pata_t_" + lado][1] + NEUTRO_T - 1.6 * k
        a, falta = _tras(lado, corpo, T, 0.0, MT0)
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_t_" + lado] = (falta, True)
    mundo["pescoco1"] = -g(5.0) + g(1.0) * resp
    mundo["pescoco2"] = -g(6.0) + g(1.2) * resp
    mundo["cabeca"] = -g(3.0) + g(0.6) * resp
    _cauda(mundo, 0.0, lambda i: -g(14.0) - g(5.0) * i)
    return _pose(mundo, {}, 0.004 * peso, dy), diag


def _sentado(t):
    import animar as an
    w = 2 * math.pi
    diag = {}
    resp = math.sin(w * t * 3)
    b = g(41.0)
    ang = {"bacia": b + g(6.0), "coluna1": b + g(2.0) + g(0.4) * resp, "coluna2": b - g(3.0) + g(0.3) * resp, "coluna3": b - g(9.0)}
    # a anca desce até quase o chão; as dianteiras ficam onde estavam
    dz, dy = 0.082, -0.268
    corpo = _Corpo(dz, dy, ang)
    mundo = dict(ang)
    for lado in ("l", "r"):
        T = an.R["pata_d_" + lado][1] + NEUTRO_D - 0.012
        a, falta = _diant(lado, corpo, T, 0.0, CA0)
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_d_" + lado] = (falta, True)
        # jarrete no chão, canela deitada
        T = complex(corpo.p("bacia", an.R["coxa_" + lado][0]).real + 0.135, an.R["pata_t_" + lado][1].imag)
        a, falta = _tras(lado, corpo, T, 0.0, g(70.0))
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_t_" + lado] = (falta, True)
    mundo["pescoco1"] = g(16.0) + g(0.8) * resp
    mundo["pescoco2"] = g(6.0) + g(0.8) * resp
    mundo["cabeca"] = -g(2.0) + g(0.5) * resp
    for i, v in enumerate((66.0, 8.0, -4.0, -34.0)):
        mundo["cauda%d" % (i + 1)] = g(v)
    ex = {"coxa_l": dict(ry=-g(10.0)), "coxa_r": dict(ry=g(10.0))}
    return _pose(mundo, ex, dz, dy), diag


def _em_pe(corpo, mundo, diag, avanca=0.0, abre=0.0):
    """As quatro patas no chão, no lugar de sempre."""
    import animar as an
    for lado in ("l", "r"):
        T = an.R["pata_d_" + lado][1] + NEUTRO_D + avanca
        a, falta = _diant(lado, corpo, T, 0.0, CA0)
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_d_" + lado] = (falta, True)
        T = an.R["pata_t_" + lado][1] + NEUTRO_T - abre
        a, falta = _tras(lado, corpo, T, 0.0, MT0)
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_t_" + lado] = (falta, True)


def _cheirar(t):
    """Peito baixo, focinho rente à pedra, varrendo de um lado para o outro; fungadas curtas."""
    w = 2 * math.pi
    diag, ex = {}, {}
    varre = math.sin(w * t) + 0.35 * math.sin(2 * w * t + 0.8)
    funga = math.sin(w * t * 14) * (0.5 + 0.5 * math.sin(w * t * 2))
    b = -g(16.0)
    ang = {"bacia": 0.5 * b, "coluna1": 0.9 * b, "coluna2": 1.2 * b, "coluna3": 1.7 * b}
    dy = -0.030
    corpo = _Corpo(0.0, dy, ang)
    mundo = dict(ang)
    _em_pe(corpo, mundo, diag, 0.030)
    mundo["pescoco1"] = -g(72.0) + g(1.5) * math.sin(2 * w * t)
    mundo["pescoco2"] = -g(102.0) + g(2.0) * math.sin(2 * w * t)
    mundo["cabeca"] = -g(62.0) + g(0.9) * funga
    ex["pescoco1"] = dict(rz=g(7.0) * varre)
    ex["pescoco2"] = dict(rz=g(6.0) * varre)
    ex["cabeca"] = dict(rz=g(4.0) * varre)
    _cauda(mundo, 0.0, lambda i: -g(18.0) - g(6.0) * i)
    for i in range(4):
        ex["cauda%d" % (i + 1)] = dict(rz=g(5.0) * math.sin(w * t * 2 - 0.6 * i))
    return _pose(mundo, ex, 0.0, dy), diag


ABRE_COXA, FECHA_PERNA = -g(32.0), g(15.0)      # a perna que coça passa por fora das costelas


def _cocar(t):
    """Sentado, a traseira esquerda bate no pescoço cinco vezes por segundo, em duas rajadas."""
    import animar as an
    p, diag = _sentado(0.0)
    w = 2 * math.pi
    forca = 0.35 + 0.65 * abs(math.sin(w * t)) ** 0.6
    bate = math.sin(w * t * 10) * forca
    b = g(41.0)
    ang = {"bacia": b + g(6.0), "coluna1": b + g(2.0), "coluna2": b - g(3.0), "coluna3": b - g(9.0)}
    dz, dy = 0.082, -0.268
    corpo = _Corpo(dz, dy, ang)
    mundo = dict(ang)
    for lado in ("l", "r"):
        T = an.R["pata_d_" + lado][1] + NEUTRO_D - 0.012
        a, falta = _diant(lado, corpo, T, 0.0, CA0)
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_d_" + lado] = (falta, True)
    anca = corpo.p("bacia", an.R["coxa_l"][0])
    T = complex(anca.real + 0.135, an.R["pata_t_r"][1].imag)
    a, falta = _tras("r", corpo, T, 0.0, g(70.0))
    mundo.update({"%s_r" % n: v for n, v in a.items()})
    diag["pata_t_r"] = (falta, True)
    # a pata vai ao lado do pescoço
    T = corpo.p("coluna3", an.R["pescoco1"][0]) + complex(0.000 + 0.012 * bate, -0.050 + 0.022 * bate)
    a, falta = _tras("l", corpo, T, g(150.0) + g(12.0) * bate, g(150.0) + g(9.0) * bate)
    mundo.update({"%s_l" % n: v for n, v in a.items()})
    diag["pata_t_l"] = (falta, False)
    mundo["pescoco1"] = g(8.0)
    mundo["pescoco2"] = -g(4.0)
    mundo["cabeca"] = -g(12.0) + g(1.5) * bate
    for i, v in enumerate((66.0, 8.0, -4.0, -34.0)):
        mundo["cauda%d" % (i + 1)] = g(v)
    ex = {"coxa_l": dict(rz=ABRE_COXA), "perna_l": dict(rz=FECHA_PERNA), "coxa_r": dict(ry=g(14.0)),
          "coluna2": dict(ry=-g(5.0)), "pescoco1": dict(rz=-g(12.0), ry=g(8.0)), "pescoco2": dict(rz=-g(12.0), ry=g(10.0)),
          "cabeca": dict(rz=-g(6.0), ry=g(14.0) + g(1.5) * bate)}
    return _pose(mundo, ex, dz, dy), diag


def _deitado(t):
    """De esfinge: cotovelos no chão, antebraços para a frente, traseiras dobradas debaixo do corpo."""
    import animar as an
    w = 2 * math.pi
    diag = {}
    resp = math.sin(w * t * 2)
    ang = {"bacia": g(3.0), "coluna1": g(3.0) + g(0.6) * resp, "coluna2": g(3.0) + g(0.4) * resp, "coluna3": g(2.0)}
    dz, dy = 0.0, -0.232 + 0.0012 * resp
    corpo = _Corpo(dz, dy, ang)
    mundo = dict(ang)
    for lado, k in (("l", 0.0), ("r", 0.022)):
        ombro = corpo.p("coluna3", an.R["braco_" + lado][0])
        T = complex(ombro.real + 0.200 + k, 0.012)
        a, falta = _diant(lado, corpo, T, g(12.0), g(62.0))
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_d_" + lado] = (falta, True)
        anca = corpo.p("bacia", an.R["coxa_" + lado][0])
        T = complex(anca.real + 0.150, an.R["pata_t_" + lado][1].imag)
        a, falta = _tras(lado, corpo, T, 0.0, g(72.0))
        mundo.update({"%s_%s" % (n, lado): v for n, v in a.items()})
        diag["pata_t_" + lado] = (falta, True)
    mundo["pescoco1"] = g(2.0) + g(0.8) * resp
    mundo["pescoco2"] = -g(6.0) + g(0.8) * resp
    mundo["cabeca"] = -g(6.0) + g(0.5) * resp
    ex = {"coxa_l": dict(ry=-g(16.0)), "coxa_r": dict(ry=g(16.0))}
    for i, v in enumerate((56.0, 48.0, 48.0, 64.0)):
        mundo["cauda%d" % (i + 1)] = g(v)
        ex["cauda%d" % (i + 1)] = dict(rz=g((4.0, 10.0, 16.0, 18.0)[i]))
    return _pose(mundo, ex, dz, dy), diag


def _sacudir(t):
    """A onda sai da cabeça e corre até o rabo; as patas ficam."""
    w = 2 * math.pi
    diag = {}
    forca = math.sin(math.pi * t) ** 0.7
    onda = lambda atraso: math.sin(w * (t * 6 - atraso)) * forca
    dy = -0.045 * forca - 0.020 * (1 - forca)
    ang = {k: 0.0 for k in ("bacia", "coluna1", "coluna2", "coluna3")}
    corpo = _Corpo(0.0, dy, ang)
    mundo = dict(ang)
    _em_pe(corpo, mundo, diag)
    mundo["pescoco1"] = -g(5.0) - g(16.0) * forca
    mundo["pescoco2"] = -g(6.0) - g(16.0) * forca
    mundo["cabeca"] = -g(3.0) - g(14.0) * forca
    _cauda(mundo, 0.0, lambda i: -g(14.0) - g(5.0) * i)
    tronco = g(9.0) * onda(0.30)
    ex = {"cabeca": dict(ry=g(24.0) * onda(0.0)), "pescoco2": dict(ry=g(17.0) * onda(0.05)), "pescoco1": dict(ry=g(13.0) * onda(0.12)),
          # o que a coluna gira de um lado desgira do outro: assim ombro e bacia não arrastam as patas
          "coluna1": dict(ry=tronco), "coluna3": dict(ry=-tronco)}
    for i in range(4):
        ex["cauda%d" % (i + 1)] = dict(rz=g(9.0 + 5.0 * i) * onda(0.45 + 0.12 * i))
    for lado, sn in (("l", 1), ("r", -1)):
        mundo["orelha_" + lado] = mundo["cabeca"] + g(28.0) * onda(0.15) * sn
    return _pose(mundo, ex, 0.0, dy), diag


PARADAS = {"parado": _parado, "sentado": _sentado, "cheirar": _cheirar, "cocar": _cocar, "deitado": _deitado, "sacudir": _sacudir}


def pose(nome, t):
    return PARADAS[nome](t) if nome in PARADAS else _locomocao(nome, t)
