"""Encanamento comum dos bichos menores (cão, pombo, lebre): o que não depende do animal.

Cada bicho tem uma ficha (ficha_<nome>.py) com a forma, os rótulos de UV, a pintura, a tabela de ossos,
os volumes de peso e os clipes. Quem junta tudo é fazer.py. O cavalo foi o primeiro e tem os módulos
dele (base, anatomia, esqueleto, pintura, montar); daqui só se usa deles o que é genérico.

Sistema do glTF: x para a esquerda do animal, y para cima, z para a frente; metros.
"""
import importlib
import math
import os
import time

import numpy as np

import ambiente
import assar
import base
import cena
import esqueleto
import malhas
import montar
import sdf

TEX = montar.TEX


def ficha_de(nome):
    return importlib.import_module("ficha_" + nome)


def degrau(a, b, v):
    t = np.clip((v - a) / (b - a), 0.0, 1.0)
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------------------------------------
# Forma
# ---------------------------------------------------------------------------------------------
def com_cache(arq, fontes, construir, relato=print):
    """Dict de matrizes guardado em disco; refaz se alguma das fontes for mais nova."""
    if os.path.isfile(arq) and all(os.path.getmtime(arq) > os.path.getmtime(f) for f in fontes):
        d = np.load(arq)
        return {k: d[k] for k in d.files}
    d = construir()
    os.makedirs(os.path.dirname(arq), exist_ok=True)
    np.savez_compressed(arq, **d)
    return d


def remalhar(bpy, pecas, voxel, sub=1, relato=print):
    """Junta as peças (lista de (V no glTF, triângulos)) numa superfície só, fechada, por voxels.
    Devolve (V no glTF, quads), nas unidades das peças."""
    import bmesh
    objs = []
    for i, (V, T) in enumerate(pecas):
        o = cena.malha_de(bpy, "peca%d" % i, ambiente.para_blender(V), T, suave=False)
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-6)
        if sub:
            bmesh.ops.join_triangles(bm, faces=bm.faces[:], angle_face_threshold=0.7, angle_shape_threshold=0.7)
        bm.to_mesh(o.data)
        bm.free()
        if sub:
            m = o.modifiers.new("sub", "SUBSURF")
            m.levels = sub
            m.boundary_smooth = "PRESERVE_CORNERS"
            dg = bpy.context.evaluated_depsgraph_get()
            me2 = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
            o.modifiers.remove(m)
            o.data = me2
        objs.append(o)
    bpy.context.view_layer.update()
    for x in bpy.context.scene.objects:
        x.select_set(x in objs)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1:
        bpy.ops.object.join()
    o = objs[0]
    m = o.modifiers.new("vox", "REMESH")
    m.mode = "VOXEL"
    m.voxel_size = voxel
    m.adaptivity = 0.0
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
    V = np.zeros(len(me.vertices) * 3, np.float32)
    me.vertices.foreach_get("co", V)
    V = V.reshape(-1, 3).astype(np.float64)
    V = np.stack([V[:, 0], V[:, 2], -V[:, 1]], 1)
    Q = np.zeros(len(me.loops), np.int32)
    me.loops.foreach_get("vertex_index", Q)
    tot = np.zeros(len(me.polygons), np.int32)
    me.polygons.foreach_get("loop_total", tot)
    if not (tot == 4).all():
        raise RuntimeError("a remalha não saiu toda em quads")
    Q = Q.reshape(-1, 4)
    bpy.data.objects.remove(o, do_unlink=True)
    relato("remalha da base: %d vértices, %d quads" % (len(V), len(Q)))
    return V, Q


def campo_de_malha(V, Q, h, lo, hi, relato=print):
    """Distância com sinal à malha fechada (V, Q) numa grade de passo h, só x > 0. Devolve (F, origem)."""
    from mathutils.bvhtree import BVHTree
    bvh = BVHTree.FromPolygons([tuple(v) for v in V.tolist()], [tuple(q) for q in Q.tolist()])
    lo, hi = np.array(lo, float), np.array(hi, float)

    def eixos(passo):
        nx = int(math.ceil(hi[0] / passo))
        ny = int(math.ceil((hi[1] - lo[1]) / passo)) + 1
        nz = int(math.ceil((hi[2] - lo[2]) / passo)) + 1
        return (np.arange(nx) + 0.5) * passo, lo[1] + np.arange(ny) * passo, lo[2] + np.arange(nz) * passo

    def dist(pts):
        out = np.empty(len(pts), np.float32)
        acha = bvh.find_nearest
        for n, p in enumerate(pts):
            loc, nrm, _i, d = acha(p)
            out[n] = d if (p[0] - loc[0]) * nrm[0] + (p[1] - loc[1]) * nrm[1] + (p[2] - loc[2]) * nrm[2] >= 0 else -d
        return out

    t = time.time()
    hc = 4 * h
    xc, yc, zc = eixos(hc)
    G = np.stack(np.meshgrid(xc, yc, zc, indexing="ij"), -1).reshape(-1, 3)
    Fg = dist(G.tolist()).reshape(len(xc), len(yc), len(zc))
    grossa = base.GradeSDF(Fg, (xc[0], yc[0], zc[0]), hc)
    xf, yf, zf = eixos(h)
    X, Y, Z = np.meshgrid(xf, yf, zf, indexing="ij")
    F = grossa.em(X.ravel(), Y.ravel(), Z.ravel()).astype(np.float32)
    perto = np.nonzero(np.abs(F) < 1.9 * hc)[0]
    pts = np.stack([X.ravel()[perto], Y.ravel()[perto], Z.ravel()[perto]], 1)
    F[perto] = dist(pts.tolist())
    F = np.minimum(F, sdf.LONGE_VAL).reshape(X.shape)
    relato("campo: grade %s, %d nós exatos, %.0f s" % (F.shape, len(perto), time.time() - t))
    return F, np.array([xf[0], yf[0], zf[0]])


def eixos_da_grade(F, org, h):
    return (org[0] + np.arange(F.shape[0]) * h, org[1] + np.arange(F.shape[1]) * h, org[2] + np.arange(F.shape[2]) * h)


def chao(F, org, h):
    """Nada passa abaixo de y = 0."""
    y = org[1] + np.arange(F.shape[1]) * h
    return np.maximum(F, -y[None, :, None].astype(np.float32))


def unir(F, org, h, prim, k, par=True):
    """União suave de uma primitiva de sdf.py num campo em grade (metade x > 0)."""
    x, y, z = eixos_da_grade(F, org, h)
    m = k + 2 * h + 0.01
    i0, i1 = np.searchsorted(x, prim.lo[0] - m), np.searchsorted(x, prim.hi[0] + m)
    j0, j1 = np.searchsorted(y, prim.lo[1] - m), np.searchsorted(y, prim.hi[1] + m)
    k0, k1 = np.searchsorted(z, prim.lo[2] - m), np.searchsorted(z, prim.hi[2] + m)
    if i1 <= i0 or j1 <= j0 or k1 <= k0:
        return F
    X, Y, Z = x[i0:i1, None, None], y[None, j0:j1, None], z[None, None, k0:k1]
    d = prim.d(X, Y, Z)
    if par and prim.lo[0] - k - 0.02 < 0:
        d = sdf.smin(d, prim.d(-X, Y, Z), k)
    F = F.copy()
    F[i0:i1, j0:j1, k0:k1] = sdf.smin(F[i0:i1, j0:j1, k0:k1], d, k).astype(np.float32)
    return F


def cavar(F, org, h, prim, k):
    """Subtração suave de uma primitiva."""
    x, y, z = eixos_da_grade(F, org, h)
    m = k + 2 * h + 0.01
    i0, i1 = np.searchsorted(x, prim.lo[0] - m), np.searchsorted(x, prim.hi[0] + m)
    j0, j1 = np.searchsorted(y, prim.lo[1] - m), np.searchsorted(y, prim.hi[1] + m)
    k0, k1 = np.searchsorted(z, prim.lo[2] - m), np.searchsorted(z, prim.hi[2] + m)
    if i1 <= i0 or j1 <= j0 or k1 <= k0:
        return F
    X, Y, Z = x[i0:i1, None, None], y[None, j0:j1, None], z[None, None, k0:k1]
    F = F.copy()
    F[i0:i1, j0:j1, k0:k1] = sdf.smax(F[i0:i1, j0:j1, k0:k1], -prim.d(X, Y, Z), k).astype(np.float32)
    return F


def alisar(F, passos=1):
    """Média com os seis vizinhos (tira degraus de voxel e arestas duras de uma malha facetada)."""
    F = F.astype(np.float32)
    for _ in range(passos):
        G = F.copy()
        G[1:-1, 1:-1, 1:-1] = (F[1:-1, 1:-1, 1:-1] * 2 + F[2:, 1:-1, 1:-1] + F[:-2, 1:-1, 1:-1] + F[1:-1, 2:, 1:-1]
                              + F[1:-1, :-2, 1:-1] + F[1:-1, 1:-1, 2:] + F[1:-1, 1:-1, :-2]) / 8.0
        # o plano de simetria: o vizinho de lá é o espelho, igual ao próprio nó
        G[0, 1:-1, 1:-1] = (F[0, 1:-1, 1:-1] * 3 + F[1, 1:-1, 1:-1] + F[0, 2:, 1:-1] + F[0, :-2, 1:-1]
                            + F[0, 1:-1, 2:] + F[0, 1:-1, :-2]) / 8.0
        F = G
    return F


# ---------------------------------------------------------------------------------------------
# Malha de jogo e UV
# ---------------------------------------------------------------------------------------------
def desdobrar(bpy, o, ficha, margem=0.006, relato=print):
    """UV da metade esquerda por regiões. A ficha dá rotulos(C, N) -> nome por face (centros e normais
    no glTF) e ILHAS: nome -> dict(escala=1.0, corte=None ou função(x, y, z) -> custo extra, ponta=(x, y, z))."""
    import bmesh
    from mathutils import Vector
    me = o.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.faces.ensure_lookup_table()
    bm.faces.index_update()
    bm.verts.index_update()
    C = np.array([f.calc_center_median()[:] for f in bm.faces])
    N = np.array([f.normal[:] for f in bm.faces])

    def g(v):
        return np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1)

    rot = [str(r) for r in ficha.rotulos(g(C), g(N))]
    rot = malhas._limpar_rotulos(bm, rot)
    for e in bm.edges:
        fs = e.link_faces
        e.seam = len(fs) == 2 and rot[fs[0].index] != rot[fs[1].index]
    for r, cfg in ficha.ILHAS.items():
        if cfg.get("corte") is None:
            continue
        faces = [f for f in bm.faces if rot[f.index] == r]
        if not faces:
            continue
        vs = {v for f in faces for v in f.verts}
        borda = [v for v in vs if any(rot[f.index] != r for f in v.link_faces)]
        if not borda:
            continue
        if cfg.get("ponta") is not None:
            p = cfg["ponta"]
            alvo = Vector((p[0], -p[2], p[1]))
            ponta = min(vs, key=lambda v: (v.co - alvo).length)
        else:
            cb = sum((v.co for v in borda), Vector()) / len(borda)
            ponta = max(vs, key=lambda v: (v.co - cb).length)
        prefere = cfg["corte"]

        def custo(e, prefere=prefere):
            m = 0.5 * (e.verts[0].co + e.verts[1].co)
            return e.calc_length() * (1.0 + float(prefere(m.x, m.z, -m.y)))

        for e in malhas._corte(bm, faces, custo, [ponta], borda):
            e.seam = True
    ordem = sorted(set(rot))
    cam = bm.faces.layers.int.new("rotulo")
    for f in bm.faces:
        f[cam] = ordem.index(rot[f.index])
    bm.to_mesh(me)
    bm.free()
    malhas._ativar(bpy, o)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", margin=margem)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    uv = me.uv_layers.active.data
    rl = np.zeros(len(me.polygons), np.int32)
    me.attributes["rotulo"].data.foreach_get("value", rl)
    for nome, cfg in ficha.ILHAS.items():
        k = cfg.get("escala", 1.0)
        if k == 1.0 or nome not in ordem:
            continue
        li = [i for p in me.polygons if rl[p.index] == ordem.index(nome) for i in p.loop_indices]
        if not li:
            continue
        c = np.mean([uv[i].uv[:] for i in li], axis=0)
        for i in li:
            u = np.array(uv[i].uv[:])
            uv[i].uv = tuple(c + (u - c) * k)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, margin=margem, scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")
    me.attributes.remove(me.attributes["rotulo"])
    relato("regiões de UV: %s" % ", ".join("%s %d" % (n, rot.count(n)) for n in ordem))


def espremer_uv(me, v0):
    """Encolhe as UV para v em [v0, 1], deixando a faixa de baixo livre para outras peças."""
    uv = np.zeros(len(me.loops) * 2, np.float32)
    me.uv_layers.active.data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    uv[:, 1] = v0 + (1.0 - v0) * uv[:, 1]
    me.uv_layers.active.data.foreach_set("uv", uv.ravel())


def corpo(bpy, ficha, nivel, forma, relato=print):
    """Malha de jogo do corpo, com UV, texturas e o material pelagem."""
    cfg = ficha.NIVEIS[nivel]
    V, Q = forma.malha()
    relato("malha fina: %d vértices, %d quads" % (len(V), len(Q)))
    o = malhas.reduzir(bpy, V, Q, cfg["tris"], ficha.NOME, pesos=getattr(ficha, "poupar", None),
                       fator=getattr(ficha, "FATOR_POUPAR", 1.0))
    malhas.metade_uv_espelho(bpy, o, relato=relato,
                             desdobra=lambda b, ob, margem, rel: desdobrar(b, ob, ficha, margem, rel))
    relato("ilhas de UV: %d" % malhas.contar_ilhas(o.data))
    faixa = cfg.get("faixa", 0.0)
    if faixa:
        espremer_uv(o.data, faixa)
    arqs = texturas(bpy, o, ficha, nivel, forma, relato)
    o.data.materials.append(montar.material_pelagem(bpy, "pelagem", arqs))
    return o


def texturas(bpy, o, ficha, nivel, forma, relato=print):
    os.makedirs(TEX, exist_ok=True)
    cfg = ficha.NIVEIS[nivel]
    me = o.data
    me.calc_tangents()
    q = assar.quadros(me)
    t = time.time()
    W = H = cfg["tex"]
    imgs = assar.assar(forma, q, W, H, ficha.pintar, detalhe=getattr(ficha, "detalhe", None), relato=relato,
                       dilatacao=16 if W >= 1024 else (10 if W >= 512 else 6), escala=ficha.ESCALA)
    if hasattr(ficha, "pos_textura"):
        ficha.pos_textura(imgs, nivel)
    relato("texturas %s: %.1f s" % (nivel, time.time() - t))
    pref = os.path.join(TEX, "%s_%s" % (ficha.NOME, nivel))
    arqs = {"cor": assar.salvar(imgs["cor"], pref + "_cor.png")}
    if cfg["normal"]:
        arqs["normal"] = assar.salvar(imgs["normal"], pref + "_normal.png")
        arqs["orm"] = assar.salvar(imgs["orm"], pref + "_orm.png")
    return arqs


# ---------------------------------------------------------------------------------------------
# Esqueleto e pesos
# ---------------------------------------------------------------------------------------------
def dois_lados(tabela):
    """Tabela (nome, pai, cabeça, cauda) do lado esquerdo e do eixo -> com os dois lados."""
    saida = [(n, p, np.array(a, float), np.array(b, float)) for n, p, a, b in tabela]
    for n, p, a, b in tabela:
        if n.endswith("_l"):
            pr = p[:-2] + "_r" if p.endswith("_l") else p
            saida.append((n[:-2] + "_r", pr, np.array(a, float) * (-1, 1, 1), np.array(b, float) * (-1, 1, 1)))
    return saida


def capsula(a, b, r, tau, r2=None, sx=1.0):
    k = sdf.Cone(tuple(np.array(a, float)), tuple(np.array(b, float)), r, r if r2 is None else r2, sx=sx)
    return (lambda P, k=k: k.d(P[:, 0], P[:, 1], P[:, 2]), float(tau))


def pesos(P, vol, nomes, so=None, max_infl=4, meio=0.03):
    """Peso de cada vértice para cada osso: exp(-s / tau), com s a distância com sinal ao volume do osso.
    vol: nome (lado esquerdo e eixo) -> lista de (função s(P), tau). Devolve W (n, n_ossos)."""
    P = np.asarray(P, float)
    W = np.zeros((len(P), len(nomes)))
    for i, nome in enumerate(nomes):
        b = nome[:-2] + "_l" if nome.endswith("_r") else nome
        if b not in vol:
            continue
        if so is not None and not any(nome.startswith(s) for s in so):
            continue
        Pm = P * (-1, 1, 1) if nome.endswith("_r") else P
        melhor = np.full(len(P), -1e9)
        for fs, tau in vol[b]:
            melhor = np.maximum(melhor, -fs(Pm) / tau)
        w = np.exp(np.clip(melhor, -60, 30))
        if b.endswith("_l"):
            w = w * np.clip((Pm[:, 0] + meio) / (2 * meio), 0.0, 1.0)
        W[:, i] = w
    W = np.where(W < 0.02 * W.max(1, keepdims=True), 0.0, W)
    return esqueleto.limitar(W, max_infl)


def pele(bpy, o, arm, ficha, tabela, vol, passos=2, so=None, P=None):
    """Calcula os pesos da malha o e prende-a à armadura."""
    nomes = [t[0] for t in tabela]
    if P is None:
        P = esqueleto.vertices_gltf(o.data)
    W = pesos(P, vol, nomes, so=so, meio=getattr(ficha, "MEIO", 0.03))
    if passos:
        W = esqueleto.suavizar(W, esqueleto.arestas(o.data), len(P), passos=passos)
        W = esqueleto.limitar(W)
    sem = int((W.sum(1) < 0.5).sum())
    if sem:
        raise RuntimeError("%d vértices de %s ficaram sem osso" % (sem, o.name))
    esqueleto.aplicar(o, W, nomes)
    m = o.modifiers.new("esqueleto", "ARMATURE")
    m.object = arm
    o.parent = arm
    return W


# ---------------------------------------------------------------------------------------------
# Pintura: o que serve a qualquer pelo
# ---------------------------------------------------------------------------------------------
def _hash(ix, iy, iz, semente):
    h = (ix.astype(np.int64) * 374761393 + iy.astype(np.int64) * 668265263 + iz.astype(np.int64) * 2147483647
         + semente * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    h = h ^ (h >> 16)
    return (h & 0xFFFFFF).astype(np.float64) / float(0x1000000)


def ruido(x, y, z, semente=0):
    """Ruído de valor 3D em 0..1."""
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


def mistura(cor, alvo, m):
    alvo = np.asarray(alvo, float)
    if alvo.ndim == 1:
        alvo = alvo[None, :]
    return cor * (1 - m[:, None]) + alvo * m[:, None]


def dist_seg(P, a, b):
    """Distância de pontos (n, 3) ao segmento ab e a posição ao longo dele (0..1)."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    ab = b - a
    t = np.clip(((P - a) @ ab) / float(ab @ ab), 0.0, 1.0)
    return np.linalg.norm(P - (a + t[:, None] * ab), axis=1), t


def na_pele(em, y, z, x_fora, n=600):
    """Ponto da pele com esse y e esse z, vindo de fora (x_fora) para o plano do meio. em: campo(x, y, z)."""
    xs = np.linspace(x_fora, 0.0, n)
    v = em(xs, np.full(n, float(y)), np.full(n, float(z)))
    dentro = np.nonzero(v < 0)[0]
    if len(dentro) == 0:
        raise RuntimeError("não há pele em y=%.4f z=%.4f" % (y, z))
    i = int(dentro[0])
    if i == 0:
        return np.array([xs[0], y, z])
    x = xs[i - 1] + (xs[i] - xs[i - 1]) * v[i - 1] / (v[i - 1] - v[i])
    return np.array([x, y, z])


def lado_esq(P):
    """Pontos rebatidos para o lado esquerdo (x >= 0)."""
    return np.stack([np.abs(P[:, 0]), P[:, 1], P[:, 2]], 1)
