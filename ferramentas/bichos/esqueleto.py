"""Esqueleto do cavalo e pesos da pele.

Ossos em minúsculas, sufixo _l no lado +X (esquerdo do animal) e _r no outro. Posições no sistema
do glTF (x esquerda, y cima, z frente). Cada osso é uma articulação: a origem fica na junta e o eixo
Y local aponta para a junta seguinte. Nos ossos das pernas e do eixo do corpo o X local é o X do
mundo, de modo que girar em X local dobra a junta no plano sagital.
"""
import math

import numpy as np

import anatomia as cf
from sdf import Cone

J = cf.J


def _sag(p):
    """Ponto no plano sagital da própria junta (mesmo x)."""
    return np.array(p, float)


def tabela():
    """Lista de (nome, pai, cabeça, cauda) no sistema do glTF, lado esquerdo e eixo; pai antes de filho."""
    T = np.array(cf._CT)        # tangente da cabeça (y, z)
    atlas = cf.P("atlas")
    c = cf.CAUDA
    ossos = [
        ("raiz", None, (0, 0, 0), (0, 0.20, 0)),
        ("bacia", "raiz", J["bacia"], J["lombo"]),
        ("coluna1", "bacia", J["lombo"], J["dorso"]),
        ("coluna2", "coluna1", J["dorso"], J["peito"]),
        ("coluna3", "coluna2", J["peito"], J["base_pescoco"]),
        ("pescoco1", "coluna3", J["pescoco_a"], J["pescoco_b"]),
        ("pescoco2", "pescoco1", J["pescoco_b"], J["pescoco_c"]),
        ("pescoco3", "pescoco2", J["pescoco_c"], J["atlas"]),
        ("cabeca", "pescoco3", tuple(atlas), (0.0, atlas[1] + T[0] * 0.45, atlas[2] + T[1] * 0.45)),
        ("cauda1", "bacia", tuple(c[0]), tuple(c[1])),
        ("cauda2", "cauda1", tuple(c[1]), tuple(c[2])),
        ("cauda3", "cauda2", tuple(c[2]), tuple(c[3])),
        ("orelha_l", "cabeca", tuple(cf.ORELHA_A), tuple(cf.ORELHA_B)),
    ]

    def perna(lista, pai0):
        pai = pai0
        for nome, a, b in lista:
            pa, pb = np.array(J[a]), np.array(J[b])
            pb = np.array([pa[0], pb[1], pb[2]])        # cauda no plano sagital da junta
            ossos.append((nome + "_l", pai, tuple(pa), tuple(pb)))
            pai = nome + "_l"

    perna([("escapula", "escapula", "ombro"), ("braco", "ombro", "cotovelo"), ("antebraco", "cotovelo", "joelho"),
           ("canela_d", "joelho", "boleto_d"), ("quartela_d", "boleto_d", "coroa_d"), ("casco_d", "coroa_d", "pinca_d")],
          "coluna3")
    perna([("coxa", "anca", "soldra"), ("perna", "soldra", "jarrete"), ("canela_t", "jarrete", "boleto_t"),
           ("quartela_t", "boleto_t", "coroa_t"), ("casco_t", "coroa_t", "pinca_t")], "bacia")
    return ossos


def completa():
    """Tabela com os dois lados: (nome, pai, cabeça, cauda)."""
    saida = []
    for nome, pai, a, b in tabela():
        saida.append((nome, pai, np.array(a, float), np.array(b, float)))
    for nome, pai, a, b in tabela():
        if nome.endswith("_l"):
            pr = pai[:-2] + "_r" if pai.endswith("_l") else pai
            saida.append((nome[:-2] + "_r", pr, np.array(a, float) * (-1, 1, 1), np.array(b, float) * (-1, 1, 1)))
    return saida


def criar(bpy, nome="esqueleto", tabela=None):
    """Cria a armadura no Blender. Devolve o objeto. tabela: lista (nome, pai, cabeça, cauda) com os dois
    lados; sem ela, a do cavalo."""
    from mathutils import Vector
    arm = bpy.data.armatures.new(nome)
    o = bpy.data.objects.new(nome, arm)
    bpy.context.scene.collection.objects.link(o)
    bpy.context.view_layer.update()
    for x in bpy.context.scene.objects:
        x.select_set(False)
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.mode_set(mode="EDIT")

    def bl(p):
        return Vector((p[0], -p[2], p[1]))

    for nome_o, pai, a, b in (tabela or completa()):
        e = arm.edit_bones.new(nome_o)
        e.head, e.tail = bl(a), bl(b)
        y = (e.tail - e.head).normalized()
        xm = Vector((1, 0, 0))
        z = xm.cross(y)
        if z.length < 1e-6:
            z = Vector((0, 0, 1))
        e.align_roll(z.normalized())
        if pai:
            e.parent = arm.edit_bones[pai]
            e.use_connect = False
    bpy.ops.object.mode_set(mode="OBJECT")
    return o


# ---------------------------------------------------------------------------------------------
# Pesos: cada osso tem um ou mais volumes que dizem que carne ele carrega. O peso de um vértice
# para um osso é exp(-s / tau), com s a distância com sinal ao volume (negativa dentro); depois
# fica com os 4 maiores e normaliza.
# ---------------------------------------------------------------------------------------------
def _dist_seg(P, a, b):
    ab = b - a
    t = np.clip(((P - a) @ ab) / max(float(ab @ ab), 1e-12), 0.0, 1.0)
    return np.linalg.norm(P - (a + t[:, None] * ab), axis=1)


def degrau(a, b, v):
    t = np.clip((v - a) / (b - a), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def volumes():
    """dict nome -> lista de (função s(P) com a distância com sinal, tau). Lado esquerdo e eixo.

    O tronco, o pescoço e a cabeça são tubos grossos repartidos ao longo do eixo entre os ossos;
    o resto usa cápsulas (segmento + raio).
    """
    c = {}

    def cap(nome, a, b, r, tau, r2=None):
        a, b = np.array(a, float), np.array(b, float)
        k = Cone(tuple(a), tuple(b), r, r if r2 is None else r2)
        c.setdefault(nome, []).append((lambda P, k=k: k.d(P[:, 0], P[:, 1], P[:, 2]), float(tau)))

    def m(nome, dx=0.0, dy=0.0, dz=0.0):
        p = J[nome]
        return (p[0] + dx, p[1] + dy, p[2] + dz)

    yb = 0.5 * (J["dorso"][1] - 0.10 + 0.80)
    tronco = Cone((0, yb + 0.04, J["bacia"][2] + 0.02), (0, yb, J["base_pescoco"][2] - 0.10), 0.31, 0.33, sx=0.86)
    pa, pb, pc, at = cf.P("pescoco_a"), cf.P("pescoco_b"), cf.P("pescoco_c"), cf.P("atlas")
    pesc = [Cone(tuple(pa + (0, -0.05, -0.02)), tuple(pb), 0.24, 0.165, sx=0.55),
            Cone(tuple(pb), tuple(pc), 0.165, 0.125, sx=0.55),
            Cone(tuple(pc), tuple(at), 0.125, 0.105, sx=0.60)]
    cabeca = [Cone(cf.cab(0.10, -0.035), cf.cab(0.55, -0.02), 0.125, 0.085, sx=0.80),
              Cone(cf.cab(0.55, -0.02), cf.cab(0.96, 0.0), 0.085, 0.055, sx=0.85)]

    def tubo(lista):
        def d(P):
            r = None
            for k in lista:
                v = k.d(np.abs(P[:, 0]), P[:, 1], P[:, 2])
                r = v if r is None else np.minimum(r, v)
            return r
        return d

    d_tronco, d_pesc, d_cab = tubo([tronco]), tubo(pesc), tubo(cabeca)

    def fatia(dist, parte, tau):
        # parte(P) em 0..1 diz quanto do tubo pertence ao osso; fora da fatia a distância cresce
        return (lambda P: dist(P) + (1.0 - parte(P)) * 0.25, tau)

    L = 0.09      # meia-largura das transições entre vértebras
    z1, z2, z3 = J["lombo"][2], J["dorso"][2], J["peito"][2]
    c["bacia"] = [fatia(d_tronco, lambda P: degrau(z1 + L, z1 - L, P[:, 2]), 0.05)]
    c["coluna1"] = [fatia(d_tronco, lambda P: degrau(z1 - L, z1 + L, P[:, 2]) * degrau(z2 + L, z2 - L, P[:, 2]), 0.05)]
    c["coluna2"] = [fatia(d_tronco, lambda P: degrau(z2 - L, z2 + L, P[:, 2]) * degrau(z3 + L, z3 - L, P[:, 2]), 0.05)]
    c["coluna3"] = [fatia(d_tronco, lambda P: degrau(z3 - L, z3 + L, P[:, 2]), 0.05)]

    def tp(P):      # posição ao longo do eixo do pescoço (0 na base, 1 no atlas)
        return cf.no_pescoco(P[:, 1], P[:, 2])

    t1 = cf.no_pescoco(pb[1], pb[2])
    t2 = cf.no_pescoco(pc[1], pc[2])
    Lp = 0.10
    c["pescoco1"] = [fatia(d_pesc, lambda P: degrau(t1 + Lp, t1 - Lp, tp(P)), 0.04)]
    c["pescoco2"] = [fatia(d_pesc, lambda P: degrau(t1 - Lp, t1 + Lp, tp(P)) * degrau(t2 + Lp, t2 - Lp, tp(P)), 0.04)]
    c["pescoco3"] = [fatia(d_pesc, lambda P: degrau(t2 - Lp, t2 + Lp, tp(P)), 0.04)]
    c["cabeca"] = [(lambda P: d_cab(P) - 0.015, 0.025)]
    # orelha
    oa, ob = cf.ORELHA_A, cf.ORELHA_B
    cap("orelha_l", oa + 0.30 * (ob - oa), ob, 0.036, 0.012)
    # cauda (o último osso leva também os fios até embaixo)
    cd = cf.CAUDA
    eixo, _r = cf.eixo_cauda()
    cap("cauda1", cd[0], cd[1], 0.050, 0.02)
    cap("cauda2", cd[1], cd[2], 0.050, 0.02)
    cap("cauda3", cd[2], cd[3], 0.050, 0.02)
    cap("cauda3", cd[3], eixo[-1], 0.060, 0.02)
    # membro dianteiro
    cap("escapula_l", m("escapula", 0.07, -0.10, 0.03), m("ombro", 0.02, 0.06, -0.04), 0.090, 0.035)
    cap("braco_l", m("ombro", 0.02, -0.03, -0.02), m("cotovelo", 0.03, 0.06, 0.0), 0.090, 0.035)
    cap("antebraco_l", J["cotovelo"], J["joelho"], 0.080, 0.03, 0.055)
    cap("antebraco_l", J["ponta_cotovelo"], J["cotovelo"], 0.055, 0.03)
    cap("canela_d_l", J["joelho"], J["boleto_d"], 0.052, 0.02)
    cap("quartela_d_l", J["boleto_d"], J["coroa_d"], 0.046, 0.012)
    cap("casco_d_l", J["coroa_d"], (J["pinca_d"][0], 0.0, J["pinca_d"][2] - 0.06), 0.058, 0.012)
    # membro traseiro
    cap("coxa_l", m("anca", 0.05, -0.04, 0.0), m("soldra", 0.0, 0.05, -0.02), 0.140, 0.04)
    cap("perna_l", J["soldra"], J["jarrete"], 0.095, 0.03, 0.065)
    cap("canela_t_l", J["jarrete"], J["boleto_t"], 0.055, 0.02)
    cap("canela_t_l", J["jarrete"], J["ponta_jarrete"], 0.040, 0.02)
    cap("quartela_t_l", J["boleto_t"], J["coroa_t"], 0.046, 0.012)
    cap("casco_t_l", J["coroa_t"], (J["pinca_t"][0], 0.0, J["pinca_t"][2] - 0.06), 0.058, 0.012)
    return c


def nomes():
    return [n for n, _p, _a, _b in completa()]


_VOL = None


def pesos(P, so=None, max_infl=4):
    """P: (n, 3) no sistema do glTF. Devolve (W (n, n_ossos), nomes). so: restringe a estes ossos (prefixos)."""
    global _VOL
    if _VOL is None:
        _VOL = volumes()
    nm = nomes()
    P = np.asarray(P, float)
    W = np.zeros((len(P), len(nm)))
    for i, nome in enumerate(nm):
        base = nome[:-2] + "_l" if nome.endswith("_r") else nome
        if base not in _VOL:
            continue
        if so is not None and not any(nome.startswith(s) for s in so):
            continue
        espelho = nome.endswith("_r")
        Pm = P * (-1, 1, 1) if espelho else P
        melhor = np.full(len(P), -1e9)
        for fs, tau in _VOL[base]:
            melhor = np.maximum(melhor, -fs(Pm) / tau)
        w = np.exp(np.clip(melhor, -60, 30))
        # ossos de um lado não puxam a carne do outro (a não ser junto do plano médio)
        if base.endswith("_l"):
            w = w * np.clip((Pm[:, 0] + 0.03) / 0.06, 0.0, 1.0)
        W[:, i] = w
    W = np.where(W < 0.02 * W.max(1, keepdims=True), 0.0, W)
    return limitar(W, max_infl), nm


def aplicar(o, W, nm, limiar=0.004):
    """Grava W como grupos de vértices no objeto do Blender."""
    for vg in list(o.vertex_groups):
        o.vertex_groups.remove(vg)
    W = np.where(W < limiar, 0.0, W)
    W /= np.maximum(W.sum(1, keepdims=True), 1e-12)
    for i, nome in enumerate(nm):
        idx = np.nonzero(W[:, i] > 0)[0]
        if len(idx) == 0:
            o.vertex_groups.new(name=nome)
            continue
        vg = o.vertex_groups.new(name=nome)
        col = W[idx, i]
        for v, w in zip(idx.tolist(), col.tolist()):
            vg.add([v], w, "REPLACE")


def suavizar(W, arestas, n_verts, passos=2, forca=0.5):
    """Média com os vizinhos (arestas: (m, 2))."""
    for _ in range(passos):
        soma = np.zeros_like(W)
        grau = np.zeros(n_verts)
        np.add.at(soma, arestas[:, 0], W[arestas[:, 1]])
        np.add.at(soma, arestas[:, 1], W[arestas[:, 0]])
        np.add.at(grau, arestas[:, 0], 1)
        np.add.at(grau, arestas[:, 1], 1)
        W = (1 - forca) * W + forca * soma / np.maximum(grau, 1)[:, None]
    return W


def limitar(W, max_infl=4):
    corte = -np.sort(-W, axis=1)[:, max_infl - 1:max_infl]
    W = np.where(W >= corte, W, 0.0)
    # empates podem deixar mais de 4: corta os excedentes
    exc = (W > 0).sum(1) > max_infl
    for i in np.nonzero(exc)[0]:
        ordem = np.argsort(-W[i])
        W[i, ordem[max_infl:]] = 0.0
    W /= np.maximum(W.sum(1, keepdims=True), 1e-12)
    return W


def vertices_gltf(me):
    co = np.zeros(len(me.vertices) * 3, np.float32)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3).astype(np.float64)
    return np.stack([co[:, 0], co[:, 2], -co[:, 1]], 1)


def arestas(me):
    e = np.zeros(len(me.edges) * 2, np.int32)
    me.edges.foreach_get("vertices", e)
    return e.reshape(-1, 2)
