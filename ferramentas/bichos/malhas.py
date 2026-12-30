"""Da escultura implícita às malhas de jogo: malha fina (surface nets), redução, UV e espelho.

Tudo no sistema do Blender (Z para cima, cavalo olhando para -Y, lado esquerdo em +X), a não ser
onde se diz glTF.
"""
import math
import os
import time

import numpy as np

import ambiente
import cena
import sdf


def _ativar(bpy, o):
    bpy.context.view_layer.update()
    for x in bpy.context.scene.objects:
        if x is not None:
            x.select_set(False)
    o.select_set(True)
    bpy.context.view_layer.objects.active = o


def maior_componente(V, Q, relato=print):
    """Fica só com o maior pedaço ligado da malha. A remalha por voxels deixa bolhas fechadas nas dobras
    (axila), que ficam escondidas no repouso e aparecem quando a perna se mexe."""
    Q = np.asarray(Q)
    rot = np.arange(len(V))
    while True:
        m = rot[Q].min(1)
        novo = rot.copy()
        for k in range(Q.shape[1]):
            np.minimum.at(novo, Q[:, k], m)
        novo = novo[novo]
        if np.array_equal(novo, rot):
            break
        rot = novo
    rf = rot[Q[:, 0]]
    ids, cont = np.unique(rf, return_counts=True)
    if len(ids) == 1:
        return V, Q
    fica = rf == ids[np.argmax(cont)]
    relato("pedaços soltos removidos: %d (faces: %s)" % (len(ids) - 1, sorted(cont.tolist())[:-1]))
    Q = Q[fica]
    usados = np.unique(Q)
    mapa = np.full(len(V), -1)
    mapa[usados] = np.arange(len(usados))
    return np.asarray(V)[usados], mapa[Q]


def reduzir(bpy, V, Q, tris, nome, pesos=None, fator=1.0):
    """Reduz a malha fina a ~tris triângulos (simétrica em X). Devolve o objeto.

    pesos: função (V_gltf Nx3) -> (N,) em 0..1; onde for maior a redução poupa mais (cabeça, juntas).
    """
    V, Q = maior_componente(V, Q)
    o = cena.malha_de(bpy, nome + "_alta", ambiente.para_blender(V), Q)
    m = o.modifiers.new("dec", "DECIMATE")
    m.decimate_type = "COLLAPSE"
    m.ratio = tris / (2.0 * len(Q))
    m.use_symmetry = True
    m.symmetry_axis = "X"
    m.use_collapse_triangulate = True
    if pesos is not None:
        vg = o.vertex_groups.new(name="poupar")
        w = pesos(V)
        for nivel in np.unique(np.round(w, 1)):
            idx = np.nonzero(np.round(w, 1) == nivel)[0]
            if nivel > 0 and len(idx):
                vg.add(idx.tolist(), float(nivel), "REPLACE")
        m.vertex_group = "poupar"
        m.invert_vertex_group = True
        m.vertex_group_factor = fator      # custo extra = comprimento da aresta x peso x fator
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
    bpy.data.objects.remove(o, do_unlink=True)
    me.name = nome
    b = bpy.data.objects.new(nome, me)
    bpy.context.scene.collection.objects.link(b)
    for vg in list(b.vertex_groups):
        b.vertex_groups.remove(vg)
    return b


def metade_uv_espelho(bpy, o, angulo=66.0, margem=0.004, relato=print, desdobra=None):
    """Corta em x = 0, desdobra a metade esquerda e espelha (as duas metades usam os mesmos texels)."""
    import bmesh
    me = o.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], dist=1e-5,
                           plane_co=(0, 0, 0), plane_no=(1, 0, 0), clear_inner=True)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    for v in bm.verts:
        if abs(v.co.x) < 2e-5:
            v.co.x = 0.0
    bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-5)
    # faces deitadas no plano de simetria são membranas sem volume (sobram da redução): fora
    membranas = [f for f in bm.faces if all(v.co.x == 0.0 for v in f.verts)]
    if membranas:
        bmesh.ops.delete(bm, geom=membranas, context="FACES")
        relato("membranas no plano de simetria removidas: %d" % len(membranas))
    # tira triângulos degenerados do corte
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges[:], dist=1e-5)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    # duas faces sobre os mesmos três vértices são uma aba sem volume que a redução deixou: saem as duas
    bm.verts.index_update()
    vistas = {}
    for f in bm.faces:
        vistas.setdefault(frozenset(v.index for v in f.verts), []).append(f)
    repetidas = [f for fs in vistas.values() if len(fs) > 1 for f in fs]
    if repetidas:
        bmesh.ops.delete(bm, geom=repetidas, context="FACES")
        relato("abas sem volume removidas: %d faces" % len(repetidas))
    bm.to_mesh(me)
    bm.free()
    me.update()
    (desdobra or desdobrar)(bpy, o, margem, relato)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.mirror(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], merge_dist=1e-5, axis="X")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    bm.to_mesh(me)
    bm.free()
    me.polygons.foreach_set("use_smooth", np.ones(len(me.polygons), bool))
    me.update()
    if me.validate(verbose=True):
        relato("AVISO: a malha espelhada precisou de conserto")
    relato("%s: %d vértices, %d triângulos" % (o.name, len(me.vertices), len(me.polygons)))
    return o


def _rotulos(bm):
    """Rótulo de cada face da metade esquerda: tronco, garupa, frente (pescoço e cabeça), orelha, pernas, solas."""
    import anatomia as cf
    rot = []
    oa, ob = cf.ORELHA_A, cf.ORELHA_B
    od = (ob - oa) / np.linalg.norm(ob - oa)
    y_d = cf.J["cotovelo"][1] - 0.035
    y_t = cf.J["soldra"][1] - 0.07
    z_g = cf.J["lombo"][2] + 0.06
    for f in bm.faces:
        c = f.calc_center_median()
        x, y, z = c.x, c.z, -c.y                 # glTF
        ny = f.normal.z
        tp = cf.no_pescoco(y, z)
        p = np.array([x, y, z]) - oa
        ao_longo = float(p @ od)
        fora = float(np.linalg.norm(p - ao_longo * od))
        if y < 0.004 and ny < -0.6:
            r = "sola_d" if z > 0 else "sola_t"
        elif y < y_d and z > 0.25:
            r = "perna_d"
        elif y < y_t and z < -0.30:
            r = "perna_t"
        elif ao_longo > 0.022 and fora < 0.055 and x > 0.015:
            r = "orelha"
        elif tp > 0.22 and z > cf.J["base_pescoco"][2] + 0.10:
            r = "frente"
        elif z < z_g:
            r = "garupa"
        else:
            r = "tronco"
        rot.append(r)
    return rot


def _limpar_rotulos(bm, rot, passos=4):
    """Tira fragmentos: cada rótulo fica com uma só região ligada (a maior); o resto vira o vizinho."""
    viz = []
    for f in bm.faces:
        viz.append([g.index for e in f.edges for g in e.link_faces if g is not f])
    for _ in range(passos):
        mudou = 0
        for i, vs in enumerate(viz):
            outros = [rot[j] for j in vs if rot[j] != rot[i]]
            if len(outros) >= 2 and outros.count(outros[0]) >= 2:
                rot[i] = outros[0]
                mudou += 1
        if not mudou:
            break
    # componentes ligadas por rótulo
    comp = [-1] * len(rot)
    grupos = []
    for i in range(len(rot)):
        if comp[i] >= 0:
            continue
        pilha, membros = [i], []
        comp[i] = len(grupos)
        while pilha:
            a = pilha.pop()
            membros.append(a)
            for b in viz[a]:
                if comp[b] < 0 and rot[b] == rot[i]:
                    comp[b] = len(grupos)
                    pilha.append(b)
        grupos.append(membros)
    maior = {}
    for gi, m in enumerate(grupos):
        r = rot[m[0]]
        if r not in maior or len(m) > len(grupos[maior[r]]):
            maior[r] = gi
    for gi, m in sorted(enumerate(grupos), key=lambda t: len(t[1])):
        r = rot[m[0]]
        if maior[r] == gi:
            continue
        cont = {}
        for a in m:
            for b in viz[a]:
                if comp[b] != gi:
                    cont[rot[b]] = cont.get(rot[b], 0) + 1
        if cont:
            novo = max(cont, key=cont.get)
            for a in m:
                rot[a] = novo
    return rot


def _corte(bm, faces, custo, origem, destino):
    """Caminho de arestas (Dijkstra) entre dois conjuntos de vértices, só por arestas dessas faces."""
    import heapq
    dentro = set()
    for f in faces:
        for e in f.edges:
            dentro.add(e)
    dist = {v: 0.0 for v in origem}
    ant = {}
    fila = [(0.0, v.index, v) for v in origem]
    heapq.heapify(fila)
    destino = set(destino)
    fim = None
    while fila:
        d, _i, v = heapq.heappop(fila)
        if d > dist.get(v, 1e18):
            continue
        if v in destino:
            fim = v
            break
        for e in v.link_edges:
            if e not in dentro:
                continue
            w = e.other_vert(v)
            nd = d + custo(e)
            if nd < dist.get(w, 1e18):
                dist[w] = nd
                ant[w] = (v, e)
                heapq.heappush(fila, (nd, w.index, w))
    caminho = []
    while fim is not None and fim in ant:
        fim, e = ant[fim]
        caminho.append(e)
    return caminho


def desdobrar(bpy, o, margem=0.006, relato=print):
    """UV da metade esquerda em poucas ilhas: tronco, pescoço+cabeça, orelha, cada perna aberta por dentro, solas."""
    import bmesh
    import anatomia as cf
    me = o.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.faces.ensure_lookup_table()
    bm.faces.index_update()
    rot = _limpar_rotulos(bm, _rotulos(bm))
    for e in bm.edges:
        fs = e.link_faces
        e.seam = len(fs) == 2 and rot[fs[0].index] != rot[fs[1].index]
    # cortes: pernas por dentro (lado medial), orelha por trás
    for r, eixo_x in (("perna_d", cf.J["joelho"][0]), ("perna_t", cf.J["jarrete"][0])):
        faces = [f for f in bm.faces if rot[f.index] == r]
        if not faces:
            continue
        vs = {v for f in faces for v in f.verts}
        borda = {v for v in vs if any(rot[g.index] != r for g in v.link_faces)}
        topo = [v for v in borda if v.co.z > 0.5]
        baixo = [v for v in borda if v.co.z < 0.05]

        def custo(e, eixo_x=eixo_x):
            xm = 0.5 * (e.verts[0].co.x + e.verts[1].co.x)
            return e.calc_length() * (1.0 + 12.0 * max(0.0, xm - eixo_x + 0.03) / 0.05)

        if topo and baixo:
            ini = sorted(topo, key=lambda v: v.co.x)[:3]
            for e in _corte(bm, faces, custo, ini, baixo):
                e.seam = True
    faces = [f for f in bm.faces if rot[f.index] == "orelha"]
    if faces:
        vs = {v for f in faces for v in f.verts}
        borda = [v for v in vs if any(rot[g.index] != "orelha" for g in v.link_faces)]
        ponta = max(vs, key=lambda v: v.co.z)

        def custo_o(e):
            ym = 0.5 * (e.verts[0].co.y + e.verts[1].co.y)      # Blender: +y é para trás
            return e.calc_length() * (1.0 + 10.0 * max(0.0, -ym - 1.06) / 0.03)

        if borda:
            for e in _corte(bm, faces, custo_o, [ponta], borda):
                e.seam = True
    cam = bm.faces.layers.int.new("rotulo")
    ordem = ["tronco", "garupa", "frente", "orelha", "perna_d", "perna_t", "sola_d", "sola_t"]
    for f in bm.faces:
        f[cam] = ordem.index(rot[f.index])
    bm.to_mesh(me)
    bm.free()
    _ativar(bpy, o)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", margin=margem)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    # mais texels na cabeça e no pescoço, onde o jogador olha; menos nas solas
    uv = me.uv_layers.active.data
    rl = np.zeros(len(me.polygons), np.int32)
    me.attributes["rotulo"].data.foreach_get("value", rl)
    escala = {"frente": 1.30, "orelha": 1.3, "sola_d": 0.6, "sola_t": 0.6, "perna_d": 1.1, "perna_t": 1.1}
    for nome, k in escala.items():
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


def contar_ilhas(me):
    """Número de ilhas de UV (componentes ligadas por arestas com UV igual) nas faces de x > 0."""
    uv = np.zeros(len(me.loops) * 2, np.float32)
    me.uv_layers.active.data.foreach_get("uv", uv)
    uv = np.round(uv.reshape(-1, 2) * 8192).astype(np.int64)
    chave = uv[:, 0] * 100003 + uv[:, 1]
    _, inv = np.unique(chave, return_inverse=True)
    pai = np.arange(inv.max() + 1)

    def acha(a):
        while pai[a] != a:
            pai[a] = pai[pai[a]]
            a = pai[a]
        return a

    for p in me.polygons:
        ls = [inv[i] for i in p.loop_indices]
        for a, b in zip(ls, ls[1:]):
            ra, rb = acha(a), acha(b)
            if ra != rb:
                pai[ra] = rb
    return len({acha(a) for a in range(len(pai))})
