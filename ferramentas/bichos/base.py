"""A forma do cavalo a partir de um modelo achado, livre: "Horse", de DinoReplicas (CC BY 4.0).

O arquivo baixado é só lido (pygltflib): posições e triângulos de três peças (corpo, cascos, córneas).
Daí em diante tudo é refeito aqui:

  1. remalha por voxels (uma superfície só, fechada);
  2. deformação de proporções, de cavalo de sela alto e leve para cavalo de praça pequeno e rústico:
     escala para 1,50 m de cernelha, canelas mais curtas, tronco mais comprido e fundo, pescoço mais
     curto e mais baixo, cabeça mais comprida;
  3. campo de distância com sinal numa grade (GradeSDF), que dá a malha fina simétrica, as normais,
     a oclusão e a projeção de pontos na pele. É a mesma interface da escultura implícita (sdf.Forma).

Sistema do glTF: x para a esquerda do animal, y para cima, z para a frente; metros.
"""
import math
import os
import time

import numpy as np

import ambiente
import sdf

ORIGEM = os.path.join(ambiente.DADOS, "baixados", "skfb-dinoreplicas-horse", "e4ebd72418bb4256b04d0adca6324cdd.glb")
PECAS = ("horse_body", "horse_hooves", "horse_cornea")     # ficam de fora: gengivas, dentes, íris e o logotipo
VOXEL_ORIGEM = 0.0045
VERSAO_REMALHA = 3              # muda quando a preparação da malha de origem muda           # passo da remalha, nas unidades do arquivo (o cavalo de lá tem 1,87 m de cernelha)

# ---------------------------------------------------------------------------------------------
# Deformação: do arquivo (unidades de lá) para o cavalo de praça (metros). Cada etapa é monótona.
# ---------------------------------------------------------------------------------------------
ESCALA = 0.802
# alturas (depois da escala): chão, boleto, joelho ou jarrete, cotovelo, cernelha, acima
ALT_DIANT = [(-0.5, -0.5), (0.0, 0.0), (0.164, 0.170), (0.497, 0.462), (0.826, 0.800), (1.504, 1.500), (2.6, 2.596)]
ALT_TRAS = [(-0.5, -0.5), (0.0, 0.0), (0.164, 0.172), (0.561, 0.540), (0.826, 0.800), (1.504, 1.500), (2.6, 2.596)]
Z_MEIO = -0.42                  # entre as pernas da frente e as de trás
# comprimento: garupa, barril e espádua esticados (ancorado na ponta do ombro)
Z_NOS = [(-2.0, None), (-1.03, 1.025), (-0.62, 1.070), (0.10, 1.025), (0.46, 1.0), (2.0, None)]
# barriga um pouco mais caída (m) no meio do barril
BARRIGA = 0.038
# dorso menos selado (m): o modelo de origem tem cernelha alta de cavalo de sela
DORSO = 0.030
# pescoço: plano da base (da frente da cernelha ao peito), dobra para baixo e encurta
PESC_C = (1.36, 0.35)           # (y, z) do meio do plano da base
PESC_N = (0.567, 0.824)         # normal do plano, para o lado da cabeça (y, z)
PESC_ANG = 19.0                 # graus para baixo
PESC_DOBRA = 0.32               # a dobra se espalha por este comprimento a partir da base
PESC_ENCURTA = 0.90
PESC_ENGROSSA = 1.20            # em torno do eixo do pescoço
PESC_EIXO_A = (1.243, 0.321)    # (y, z) depois da escala: base e atlas
PESC_EIXO_B = (1.764, 0.786)
# cabeça: estica ao longo do eixo nuca-focinho
CAB_NUCA = (2.30, 1.01)         # (y, z) no arquivo
CAB_FOC = (1.86, 1.40)
CAB_ALONGA = 1.22
CAB_ENGROSSA = 1.06
DZ = 0.0                        # calculado em deformar(): origem debaixo do meio do tronco

# Pontos anatômicos marcados à mão sobre o modelo de origem (unidades de lá, lado esquerdo).
MARCOS = {
    "cernelha": (0, 1.875, 0.22), "garupa": (0, 1.835, -0.85), "sabugo": (0, 1.67, -1.29),
    "bacia": (0, 1.62, -1.05), "lombo": (0, 1.70, -0.72), "dorso": (0, 1.64, -0.35), "peito": (0, 1.63, 0.0),
    "base_pescoco": (0, 1.62, 0.28),
    "pescoco_a": (0, 1.55, 0.40), "pescoco_b": (0, 1.78, 0.62), "pescoco_c": (0, 2.02, 0.83), "atlas": (0, 2.20, 0.98),
    "nuca": (0, 2.30, 1.01), "focinho": (0, 1.86, 1.40),
    "olho": (0.105, 2.125, 1.088), "narina": (0.055, 1.935, 1.365),
    "orelha_base": (0.07, 2.29, 0.97), "orelha_ponta": (0.08, 2.41, 1.045),
    "escapula": (0.07, 1.80, 0.20), "ombro": (0.19, 1.34, 0.50), "cotovelo": (0.175, 1.03, 0.29),
    "joelho": (0.178, 0.62, 0.300), "boleto_d": (0.19, 0.205, 0.292), "coroa_d": (0.19, 0.075, 0.37), "pinca_d": (0.19, 0.0, 0.472),
    "ponta_ombro": (0.20, 1.36, 0.585), "ponta_cotovelo": (0.19, 1.07, 0.215),
    "anca": (0.14, 1.46, -1.07), "soldra": (0.25, 1.12, -0.96), "jarrete": (0.225, 0.70, -1.32),
    "boleto_t": (0.215, 0.205, -1.345), "coroa_t": (0.215, 0.075, -1.27), "pinca_t": (0.215, 0.0, -1.157),
    "ponta_anca": (0.27, 1.72, -0.74), "ponta_nadega": (0.12, 1.50, -1.28), "ponta_jarrete": (0.225, 0.75, -1.41),
    "garganta": (0, 1.86, 0.875),
}
# linha do meio da cauda esculpida no modelo de origem (y, z): é cortada e trocada por um sabugo nosso
CAUDA_ORIGEM = [(1.640, -1.318), (1.553, -1.370), (1.430, -1.410), (1.330, -1.445), (1.255, -1.452)]
CAUDA_RAIO_CORTE = 0.046        # m, já no cavalo final
SABUGO_COMPR = (0.11, 0.15, 0.12)   # três trechos do sabugo (ossos cauda1..3), m


def _pchip(nos, v):
    ts = [a for a, _ in nos]
    vs = [b for _, b in nos]
    return sdf._spline(ts, vs, v)


def _degrau(a, b, v):
    t = np.clip((v - a) / (b - a), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def _mapa_z(z):
    """Estica por trechos, ancorado em z = 0,46 (dali para a frente nada muda)."""
    zs = [a for a, _ in Z_NOS]
    ks = [k for _, k in Z_NOS]
    # integra os fatores de trás para a frente a partir da âncora
    pts = [(0.46, 0.46)]
    i = zs.index(0.46)
    atual = 0.46
    for j in range(i - 1, 0, -1):
        k = ks[j]
        atual -= (zs[j + 1] - zs[j]) * k
        pts.append((zs[j], atual))
    pts.append((zs[0], atual - (zs[1] - zs[0])))
    pts.append((zs[-1], zs[-1]))
    pts.sort()
    return np.interp(z, [p[0] for p in pts], [p[1] for p in pts])


def _etapas(P):
    """Aplica a deformação sem a translação final. P no arquivo (n, 3) -> (n, 3)."""
    Q = np.array(P, np.float64) * ESCALA
    x, y, z = Q[:, 0].copy(), Q[:, 1].copy(), Q[:, 2].copy()
    # 1. alturas: canelas mais curtas, tronco mais fundo
    frente = _degrau(Z_MEIO - 0.15, Z_MEIO + 0.15, z)
    y = frente * _pchip(ALT_DIANT, y) + (1 - frente) * _pchip(ALT_TRAS, y)
    # 2. barriga
    m = _degrau(-0.75, -0.35, z) * _degrau(0.22, -0.05, z) * _degrau(1.12, 0.86, y) * (y > 0.70)
    y = y - BARRIGA * m
    m = _degrau(-0.80, -0.45, z) * _degrau(0.12, -0.15, z) * _degrau(1.10, 1.32, y)
    y = y + DORSO * m
    # 3. comprimento do tronco
    z = _mapa_z(z)
    # 4. pescoço: dobra para baixo e encurta
    cy, cz = PESC_C
    ny, nz = PESC_N
    s = (y - cy) * ny + (z - cz) * nz
    sp = np.maximum(s, 0.0)
    # engrossa em torno do eixo (só o pescoço: some antes da cabeça)
    ea, eb = np.array(PESC_EIXO_A), np.array(PESC_EIXO_B)
    et = (eb - ea) / np.linalg.norm(eb - ea)
    en = np.array([et[1], -et[0]])
    qt = (y - ea[0]) * et[0] + (z - ea[1]) * et[1]
    qv = (y - ea[0]) * en[0] + (z - ea[1]) * en[1]
    La = float(np.linalg.norm(eb - ea))
    # a cabeça fica de fora: tudo o que está à frente da linha nuca-garganta
    ha, hb = np.array([2.27, 0.955]) * ESCALA, np.array([1.86, 0.875]) * ESCALA
    hd = (hb - ha) / np.linalg.norm(hb - ha)
    hn = np.array([hd[1], -hd[0]])
    if hn[1] < 0:
        hn = -hn
    frente_da_linha = (y - ha[0]) * hn[0] + (z - ha[1]) * hn[1]
    wg = _degrau(0.0, 0.16, sp) * _degrau(0.0, -0.09, frente_da_linha) * _degrau(0.36, 0.24, np.abs(qv))
    kg = 1.0 + (PESC_ENGROSSA - 1.0) * wg
    y = ea[0] + qt * et[0] + qv * kg * en[0]
    z = ea[1] + qt * et[1] + qv * kg * en[1]
    x = x * kg
    enc = (1.0 - PESC_ENCURTA) * sp * _degrau(0.0, 0.15, sp)
    y, z = y - ny * enc, z - nz * enc
    ang = math.radians(PESC_ANG) * _degrau(0.0, PESC_DOBRA, sp)
    ca, sa = np.cos(ang), np.sin(ang)
    ry, rz = y - cy, z - cz
    y = cy + ry * ca - rz * sa
    z = cz + rz * ca + ry * sa
    Q = np.stack([x, y, z], 1)
    return Q


def _cabeca(Q, nuca, foc):
    """Estica a cabeça ao longo do eixo nuca-focinho (pontos já deformados pelas outras etapas)."""
    a = foc - nuca
    L = np.linalg.norm(a)
    a = a / L
    n = np.array([a[1], -a[0]])           # normal no plano sagital (y, z)
    ry, rz = Q[:, 1] - nuca[0], Q[:, 2] - nuca[1]
    t = ry * a[0] + rz * a[1]
    v = ry * n[0] + rz * n[1]
    w = _degrau(-0.10, 0.06, t)
    # só o que está na cabeça: à frente da nuca, perto do eixo
    perto = _degrau(0.34, 0.22, np.abs(v)) * (np.abs(Q[:, 0]) < 0.25)
    w = w * perto
    tt = t + w * (CAB_ALONGA - 1.0) * np.maximum(t, -0.10)
    vv = v * (1.0 + w * (CAB_ENGROSSA - 1.0))
    x = Q[:, 0] * (1.0 + w * (CAB_ENGROSSA - 1.0))
    y = nuca[0] + tt * a[0] + vv * n[0]
    z = nuca[1] + tt * a[1] + vv * n[1]
    return np.stack([x, y, z], 1)


def _marco(p):
    return _etapas(np.array([p], float))[0]


_NUCA = _FOC = None


def marcos():
    """Pontos anatômicos no cavalo final (dict nome -> (x, y, z)), lado esquerdo."""
    nomes = list(MARCOS)
    Q = deformar(np.array([MARCOS[n] for n in nomes], float))
    return {n: tuple(float(v) for v in q) for n, q in zip(nomes, Q)}


def cauda_final():
    """Eixo do sabugo no cavalo final: 4 pontos (x, y, z), da raiz à ponta do último osso."""
    m = marcos()
    p = np.array(m["sabugo"]) + (0.0, -0.012, -0.012)
    pts = [p]
    for comp, ang in zip(SABUGO_COMPR, (52.0, 76.0, 86.0)):     # graus abaixo da horizontal, para trás
        a = math.radians(ang)
        p = p + comp * np.array([0.0, -math.sin(a), -math.cos(a)])
        pts.append(p)
    return [tuple(float(v) for v in q) for q in pts]


def deformar(P):
    """Do arquivo para o cavalo de praça. P: (n, 3)."""
    global _NUCA, _FOC, DZ
    if _NUCA is None:
        _NUCA = _marco((0.0, CAB_NUCA[0], CAB_NUCA[1]))[1:]
        _FOC = _marco((0.0, CAB_FOC[0], CAB_FOC[1]))[1:]
        # origem debaixo do meio do tronco: entre a ponta do ombro e a ponta da nádega
        ombro = _marco((0.0, 1.46, 0.575))[2]
        nadega = _marco((0.0, 1.50, -1.285))[2]
        DZ = -0.5 * (ombro + nadega)
    Q = _cabeca(_etapas(P), _NUCA, _FOC)
    Q[:, 2] += DZ
    return Q


# ---------------------------------------------------------------------------------------------
# Leitura do arquivo e remalha
# ---------------------------------------------------------------------------------------------
def ler_pecas(caminho=ORIGEM):
    """Lê posições e triângulos das peças do .glb (sistema do glTF, unidades do arquivo)."""
    from pygltflib import GLTF2
    TIPO = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
    NC = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
    g = GLTF2().load(caminho)
    blob = g.binary_blob()

    def ac(i):
        a = g.accessors[i]
        bv = g.bufferViews[a.bufferView]
        dt = np.dtype(TIPO[a.componentType])
        n = NC[a.type]
        ini = (bv.byteOffset or 0) + (a.byteOffset or 0)
        st = bv.byteStride or dt.itemsize * n
        if st == dt.itemsize * n:
            return np.frombuffer(blob, dt, a.count * n, ini).reshape(a.count, n)
        return np.stack([np.frombuffer(blob, dt, n, ini + k * st) for k in range(a.count)])

    def quat(q):
        x, y, z, w = q
        return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                         [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                         [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])

    def local(n):
        if n.matrix:
            return np.array(n.matrix, float).reshape(4, 4).T
        m = np.eye(4)
        r = quat(n.rotation) if n.rotation else np.eye(3)
        s = np.array(n.scale or [1, 1, 1], float)
        m[:3, :3] = r * s[None, :]
        if n.translation:
            m[:3, 3] = n.translation
        return m

    pai = {}
    for i, n in enumerate(g.nodes):
        for c in n.children or []:
            pai[c] = i

    def mundo(i):
        return (mundo(pai[i]) if i in pai else np.eye(4)) @ local(g.nodes[i])

    pecas = {}
    for i, n in enumerate(g.nodes):
        if n.mesh is None:
            continue
        M = mundo(i)
        for pr in g.meshes[n.mesh].primitives:
            nome = g.materials[pr.material].name
            P = ac(pr.attributes.POSITION).astype(np.float64) @ M[:3, :3].T + M[:3, 3]
            pecas[nome] = (P, ac(pr.indices).ravel().reshape(-1, 3).astype(np.int32))
    extras = dict(g.asset.extras or {})
    return pecas, extras


def remalhar(bpy, relato=print):
    """Corpo + cascos + córneas numa superfície só, fechada (voxels). Devolve (V no arquivo, quads, peças
    subdivididas: nome -> (V, quads))."""
    import cena
    arq = os.path.join(ambiente.TRABALHO, "base_voxels.npz")
    if os.path.isfile(arq) and os.path.getmtime(arq) > os.path.getmtime(ORIGEM):
        d = np.load(arq)
        if abs(float(d["voxel"]) - VOXEL_ORIGEM) < 1e-9 and int(d["versao"]) == VERSAO_REMALHA:
            return d["V"], d["Q"], {n: (d["p_%s_V" % n], d["p_%s_Q" % n]) for n in PECAS}
    pecas, extras = ler_pecas()
    lic = str(extras.get("license", ""))
    if "CC-BY-4.0" not in lic:
        raise RuntimeError("licença inesperada dentro do arquivo: %r" % lic)
    import bmesh
    objs = []
    sub_pecas = {}
    for n in PECAS:
        o = cena.malha_de(bpy, n, ambiente.para_blender(pecas[n][0]), pecas[n][1], suave=False)
        # a conversão do Sketchfab triangulou tudo: refaz os quads e subdivide, para a remalha não
        # copiar as facetas do modelo de origem
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-5)
        bmesh.ops.join_triangles(bm, faces=bm.faces[:], angle_face_threshold=0.7, angle_shape_threshold=0.7)
        bm.to_mesh(o.data)
        bm.free()
        sub = o.modifiers.new("sub", "SUBSURF")
        sub.levels = 2
        sub.boundary_smooth = "PRESERVE_CORNERS"
        dg = bpy.context.evaluated_depsgraph_get()
        me2 = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
        o.modifiers.remove(sub)
        o.data = me2
        objs.append(o)
        pv = np.zeros(len(me2.vertices) * 3, np.float32)
        me2.vertices.foreach_get("co", pv)
        pv = pv.reshape(-1, 3)
        pq = np.zeros(len(me2.loops), np.int32)
        me2.loops.foreach_get("vertex_index", pq)
        sub_pecas[n] = (np.stack([pv[:, 0], pv[:, 2], -pv[:, 1]], 1).astype(np.float64), pq.reshape(-1, 4))
    bpy.context.view_layer.update()
    for x in bpy.context.scene.objects:
        x.select_set(x in objs)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.join()
    o = objs[0]
    m = o.modifiers.new("vox", "REMESH")
    m.mode = "VOXEL"
    m.voxel_size = VOXEL_ORIGEM
    m.adaptivity = 0.0
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
    V = np.zeros(len(me.vertices) * 3, np.float32)
    me.vertices.foreach_get("co", V)
    V = V.reshape(-1, 3)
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
    extra = {}
    for n, (pv, pq) in sub_pecas.items():
        extra["p_%s_V" % n] = pv
        extra["p_%s_Q" % n] = pq
    np.savez(arq, V=V, Q=Q, voxel=VOXEL_ORIGEM, versao=VERSAO_REMALHA, **extra)
    return V, Q, sub_pecas


# ---------------------------------------------------------------------------------------------
# Campo de distância numa grade
# ---------------------------------------------------------------------------------------------
CAIXA_LO = (0.0, -0.03, -1.20)
CAIXA_HI = (0.38, 1.92, 1.50)


class GradeSDF:
    """Campo de distância com sinal amostrado numa grade (metade x > 0, simétrico)."""

    def __init__(self, F, origem, h, pecas=None):
        self.F = F.astype(np.float32)
        self.org = np.asarray(origem, float)
        self.h = float(h)
        self.e_normal = float(h)
        self.pecas = pecas or {}        # nome -> (grade de distância sem sinal, origem)

    def peca(self, nome, x, y, z):
        """Quanto um ponto da pele é da peça "casco" ou "olho" do modelo de origem e não do corpo:
        distância à peça menos distância ao corpo (m). Negativo: é da peça. Longe dela, 0,3."""
        G, o, h = self.pecas[nome]
        x = np.abs(np.asarray(x, np.float64))
        fx, fy, fz = (x - o[0]) / h, (np.asarray(y, np.float64) - o[1]) / h, (np.asarray(z, np.float64) - o[2]) / h
        nx, ny, nz = G.shape
        fora = (fx > nx - 1) | (fx < 0) | (fy < 0) | (fy > ny - 1) | (fz < 0) | (fz > nz - 1)
        fx, fy, fz = np.clip(fx, 0, nx - 1.001), np.clip(fy, 0, ny - 1.001), np.clip(fz, 0, nz - 1.001)
        i, j, k = fx.astype(np.int64), fy.astype(np.int64), fz.astype(np.int64)
        u, v, w = fx - i, fy - j, fz - k
        r = 0.0
        for di, wu in ((0, 1 - u), (1, u)):
            for dj, wv in ((0, 1 - v), (1, v)):
                for dk, ww in ((0, 1 - w), (1, w)):
                    r = r + wu * wv * ww * G[i + di, j + dj, k + dk]
        return np.where(fora, sdf.LONGE_VAL, r)

    def em(self, x, y, z, grupos=None):
        x = np.abs(np.asarray(x, np.float64))
        y = np.asarray(y, np.float64)
        z = np.asarray(z, np.float64)
        F, h, o = self.F, self.h, self.org
        nx, ny, nz = F.shape
        fx = (x - o[0]) / h
        fy = (y - o[1]) / h
        fz = (z - o[2]) / h
        fora = (fx > nx - 1) | (fy < 0) | (fy > ny - 1) | (fz < 0) | (fz > nz - 1)
        # à esquerda do primeiro nó (|x| < h/2) o espelho dá o mesmo valor do nó 0
        fx = np.clip(fx, 0, nx - 1.001)
        fy = np.clip(fy, 0, ny - 1.001)
        fz = np.clip(fz, 0, nz - 1.001)
        i, j, k = fx.astype(np.int64), fy.astype(np.int64), fz.astype(np.int64)
        u, v, w = fx - i, fy - j, fz - k
        r = 0.0
        for di, wu in ((0, 1 - u), (1, u)):
            for dj, wv in ((0, 1 - v), (1, v)):
                for dk, ww in ((0, 1 - w), (1, w)):
                    r = r + wu * wv * ww * F[i + di, j + dj, k + dk]
        return np.where(fora, sdf.LONGE_VAL, r)

    def grad(self, x, y, z, e=None, grupos=None):
        e = e or self.e_normal
        gx = self.em(x + e, y, z) - self.em(x - e, y, z)
        gy = self.em(x, y + e, z) - self.em(x, y - e, z)
        gz = self.em(x, y, z + e) - self.em(x, y, z - e)
        return np.stack([gx, gy, gz], axis=1) / (2 * e)

    def projetar(self, P, passos=4, grupos=None):
        P = np.array(P, np.float64)
        for _ in range(passos):
            f = self.em(P[:, 0], P[:, 1], P[:, 2])
            g = self.grad(P[:, 0], P[:, 1], P[:, 2])
            n2 = np.maximum((g * g).sum(1), 1e-6)
            P -= (np.clip(f, -0.03, 0.03) / n2)[:, None] * g
        return P

    def malha(self):
        """Malha fina simétrica (surface nets) do campo: (V, Q)."""
        Fc = sdf.espelhar(self.F)
        org = self.org.copy()
        org[0] = -org[0] - (self.F.shape[0] - 1) * self.h
        return sdf.redes(Fc, org, self.h)


def _campo_de_malha(V, Q, h, relato=print):
    """Distância com sinal à malha fechada (V, Q), numa grade de passo h, só x > 0."""
    from mathutils.bvhtree import BVHTree
    bvh = BVHTree.FromPolygons([tuple(v) for v in V.tolist()], [tuple(q) for q in Q.tolist()])
    lo, hi = np.array(CAIXA_LO), np.array(CAIXA_HI)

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
    # grade grossa inteira
    hc = 4 * h
    xc, yc, zc = eixos(hc)
    G = np.stack(np.meshgrid(xc, yc, zc, indexing="ij"), -1).reshape(-1, 3)
    Fg = dist(G.tolist()).reshape(len(xc), len(yc), len(zc))
    grossa = GradeSDF(Fg, (xc[0], yc[0], zc[0]), hc)
    # grade fina: interpola a grossa e recalcula só perto da superfície
    xf, yf, zf = eixos(h)
    X, Y, Z = np.meshgrid(xf, yf, zf, indexing="ij")
    F = grossa.em(X.ravel(), Y.ravel(), Z.ravel()).astype(np.float32)
    perto = np.nonzero(np.abs(F) < 1.9 * hc)[0]
    pts = np.stack([X.ravel()[perto], Y.ravel()[perto], Z.ravel()[perto]], 1)
    F[perto] = dist(pts.tolist())
    F = np.minimum(F, sdf.LONGE_VAL).reshape(X.shape)
    relato("campo da base: grade %s, %d nós exatos, %.0f s" % (F.shape, len(perto), time.time() - t))
    return F, np.array([xf[0], yf[0], zf[0]])


def campo(bpy, h=0.006, relato=print):
    """GradeSDF do cavalo deformado. Guarda em disco; refaz se este arquivo mudar."""
    arq = os.path.join(ambiente.TRABALHO, "base_campo_%04d.npz" % round(h * 10000))
    fonte = os.path.abspath(__file__)
    if os.path.isfile(arq) and os.path.getmtime(arq) > os.path.getmtime(fonte):
        d = np.load(arq)
        return GradeSDF(d["F"], d["org"], float(d["h"]),
                        {n: (d[n], d[n + "_org"], float(d[n + "_h"])) for n in ("casco", "olho")})
    V, Q, sub = remalhar(bpy, relato)
    Vd = deformar(V)
    F, org = _campo_de_malha(Vd, Q, h, relato)
    F = _trocar_cauda(F, org, h)
    F = _engrossar_orelhas(F, org, h)
    F = _solas(F, org, h)
    f = GradeSDF(F, org, h)
    m = marcos()
    o = np.array(m["olho"])
    t = time.time()
    f.pecas["casco"] = _dif_peca(f, sub["horse_hooves"], sub["horse_body"], (0.03, 0.0, CAIXA_LO[2]), (CAIXA_HI[0], 0.15, CAIXA_HI[2]), 0.003)
    f.pecas["olho"] = _dif_peca(f, sub["horse_cornea"], sub["horse_body"], o - 0.06, o + 0.06, 0.0015)
    relato("campos das peças (casco, olho): %.0f s" % (time.time() - t))
    extra = {}
    for n, (G, go, gh) in f.pecas.items():
        extra[n], extra[n + "_org"], extra[n + "_h"] = G, go, gh
    np.savez_compressed(arq, F=F, org=org, h=h, **extra)
    return f


def _dif_peca(f, peca, corpo, lo, hi, hp):
    """Grade de passo hp em lo..hi com (distância à peça) - (distância ao corpo), as duas do modelo de
    origem já deformado. Só perto da pele; no resto fica 0,3."""
    from mathutils.bvhtree import BVHTree
    arv = []
    for V, Q in (peca, corpo):
        Vd = deformar(V)
        perto = ((Vd > np.array(lo) - 0.05) & (Vd < np.array(hi) + 0.05)).all(1)
        Qs = Q[perto[Q].any(1)]
        arv.append(BVHTree.FromPolygons([tuple(v) for v in Vd.tolist()], [tuple(q) for q in Qs.tolist()]))
    eixos = [np.arange(lo[e], hi[e] + hp, hp) for e in range(3)]
    X, Y, Z = np.meshgrid(*eixos, indexing="ij")
    G = np.full(X.shape, sdf.LONGE_VAL, np.float32)
    sel = np.nonzero(np.abs(f.em(X.ravel(), Y.ravel(), Z.ravel())) < 0.012)[0]
    pts = np.stack([X.ravel()[sel], Y.ravel()[sel], Z.ravel()[sel]], 1).tolist()
    a, b = arv[0].find_nearest, arv[1].find_nearest
    G.ravel()[sel] = [(a(p)[3] or 0.0) - (b(p)[3] or 0.0) for p in pts]
    return G, np.array([eixos[0][0], eixos[1][0], eixos[2][0]]), hp


def _solas(F, org, h, y_ref=0.016):
    """Sola plana em y = 0: a seção do casco a 1,6 cm do chão desce reta até o chão; nada passa abaixo."""
    y = org[1] + np.arange(F.shape[1]) * h
    j = int(np.searchsorted(y, y_ref))
    F = F.copy()
    F[:, :j, :] = np.minimum(F[:, :j, :], F[:, j:j + 1, :])
    return np.maximum(F, -y[None, :, None])


def _engrossar_orelhas(F, org, h, folga=0.0055):
    """A orelha do modelo de origem é uma casca fina, que a grade não resolve: engrossa uns milímetros."""
    m = marcos()
    a, b = np.array(m["orelha_base"]), np.array(m["orelha_ponta"])
    lo = np.minimum(a, b) - 0.07
    hi = np.maximum(a, b) + 0.07
    i0, i1 = [int(np.clip(round((v - org[0]) / h), 0, F.shape[0])) for v in (max(lo[0], 0.0), hi[0])]
    j0, j1 = [int(np.clip(round((v - org[1]) / h), 0, F.shape[1])) for v in (lo[1], hi[1])]
    k0, k1 = [int(np.clip(round((v - org[2]) / h), 0, F.shape[2])) for v in (lo[2], hi[2])]
    x = org[0] + np.arange(i0, i1) * h
    y = org[1] + np.arange(j0, j1) * h
    z = org[2] + np.arange(k0, k1) * h
    X, Y, Z = np.meshgrid(x, y, z, indexing="ij")
    # só em volta do pavilhão (da metade da orelha para cima pesa tudo; some junto da cabeça)
    d = sdf.Cone(tuple(a + 0.15 * (b - a)), tuple(b + 0.1 * (b - a)), 0.06, 0.045).d(X, Y, Z)
    w = _degrau(0.0, -0.02, d)
    G = F[i0:i1, j0:j1, k0:k1]
    F = F.copy()
    F[i0:i1, j0:j1, k0:k1] = np.minimum(G, np.abs(G) - folga * w) * w + G * (1 - w)
    return F


def _trocar_cauda(F, org, h):
    """Corta a cauda esculpida do modelo de origem e põe no lugar o sabugo (que os ossos da cauda movem)."""
    nx, ny, nz = F.shape
    x = org[0] + np.arange(nx) * h
    y = org[1] + np.arange(ny) * h
    z = org[2] + np.arange(nz) * h
    k1 = int(np.searchsorted(z, -0.70))          # só a parte de trás da grade
    X, Y, Z = np.meshgrid(x, y, z[:k1], indexing="ij")
    eixo = deformar(np.array([(0.0, a, b) for a, b in CAUDA_ORIGEM]))
    corte = None
    for a, b in zip(eixo[:-1], eixo[1:]):
        d = sdf.Cone(tuple(a), tuple(b), CAUDA_RAIO_CORTE, CAUDA_RAIO_CORTE).d(X, Y, Z)
        corte = d if corte is None else np.minimum(corte, d)
    G = sdf.smax(F[:, :, :k1], -corte, 0.012)
    pts = cauda_final()
    raios = (0.038, 0.031, 0.023, 0.013)
    for i in range(3):
        d = sdf.Cone(pts[i], pts[i + 1], raios[i], raios[i + 1]).d(X, Y, Z)
        G = sdf.smin(G, d, 0.02)
    F = F.copy()
    F[:, :, :k1] = G
    return F
