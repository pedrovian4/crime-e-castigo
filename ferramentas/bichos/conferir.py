"""Reabre os .glb exportados (pygltflib, sem Blender), confere a especificação e mede o cavalo.

Uso: python -I conferir.py [--leia]     (--leia regrava assets/bichos/LEIA.md com as medidas)

Tudo o que sai daqui foi lido dos arquivos em assets/bichos/, não da cena do Blender.
"""
import io
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402
from pygltflib import GLTF2  # noqa: E402

import ambiente  # noqa: E402

TIPO = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
NC = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
LIMITES = {"cavalo.glb": dict(tris=12000, materiais=2, tex=1024), "cavalo_longe.glb": dict(tris=2500, materiais=1, tex=512)}
ESPERADOS = ["raiz", "bacia", "coluna1", "coluna2", "coluna3", "pescoco1", "pescoco2", "pescoco3", "cabeca",
             "cauda1", "cauda2", "cauda3", "orelha_l", "orelha_r"] + [
    b + s for s in ("_l", "_r") for b in ("escapula", "braco", "antebraco", "canela_d", "quartela_d", "casco_d",
                                           "coxa", "perna", "canela_t", "quartela_t", "casco_t")]


def quat_m(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


class Arquivo:
    def __init__(self, caminho):
        self.caminho = caminho
        self.g = GLTF2().load(caminho)
        self.blob = self.g.binary_blob()
        g = self.g
        self.pai = {}
        for i, n in enumerate(g.nodes):
            for c in n.children or []:
                self.pai[c] = i
        self.nome = {i: n.name for i, n in enumerate(g.nodes)}
        self.idx = {n.name: i for i, n in enumerate(g.nodes)}

    def ac(self, i):
        g = self.g
        a = g.accessors[i]
        bv = g.bufferViews[a.bufferView]
        dt = np.dtype(TIPO[a.componentType])
        n = NC[a.type]
        ini = (bv.byteOffset or 0) + (a.byteOffset or 0)
        st = bv.byteStride or dt.itemsize * n
        if st == dt.itemsize * n:
            return np.frombuffer(self.blob, dt, a.count * n, ini).reshape(a.count, n)
        return np.stack([np.frombuffer(self.blob, dt, n, ini + k * st) for k in range(a.count)])

    def trs(self, i):
        n = self.g.nodes[i]
        t = np.array(n.translation or [0, 0, 0], float)
        r = np.array(n.rotation or [0, 0, 0, 1], float)
        s = np.array(n.scale or [1, 1, 1], float)
        return t, r, s

    def local(self, i, pose=None):
        t, r, s = self.trs(i)
        if pose and i in pose:
            t = pose[i].get("translation", t)
            r = pose[i].get("rotation", r)
            s = pose[i].get("scale", s)
        m = np.eye(4)
        m[:3, :3] = quat_m(r) * np.asarray(s)[None, :]
        m[:3, 3] = t
        return m

    def mundo(self, pose=None):
        """dict nó -> matriz 4x4 no mundo."""
        memo = {}

        def f(i):
            if i not in memo:
                m = self.local(i, pose)
                memo[i] = f(self.pai[i]) @ m if i in self.pai else m
            return memo[i]
        return {i: f(i) for i in range(len(self.g.nodes))}

    def imagens(self):
        from PIL import Image
        out = []
        for im in self.g.images:
            bv = self.g.bufferViews[im.bufferView]
            dados = self.blob[bv.byteOffset or 0:(bv.byteOffset or 0) + bv.byteLength]
            p = Image.open(io.BytesIO(dados))
            out.append((im.name, p.size, im.mimeType, bv.byteLength))
        return out

    def malhas(self):
        """Lista de dicts por primitiva: nó, material, P (no mundo, pose de repouso), tri, J, W."""
        g = self.g
        M = self.mundo()
        out = []
        for i, n in enumerate(g.nodes):
            if n.mesh is None:
                continue
            skin = g.skins[n.skin] if n.skin is not None else None
            for pr in g.meshes[n.mesh].primitives:
                P = self.ac(pr.attributes.POSITION).astype(np.float64)
                tri = self.ac(pr.indices).ravel().reshape(-1, 3)
                d = dict(no=n.name, material=g.materials[pr.material].name if pr.material is not None else None,
                         tri=tri, atributos=[k for k, v in json.loads(pr.attributes.to_json()).items() if v is not None],
                         UV=self.ac(pr.attributes.TEXCOORD_0).astype(np.float64) if pr.attributes.TEXCOORD_0 is not None else None)
                if skin is not None and pr.attributes.JOINTS_0 is not None:
                    J = self.ac(pr.attributes.JOINTS_0).astype(np.int64)
                    W = self.ac(pr.attributes.WEIGHTS_0).astype(np.float64)
                    ibm = self.ac(skin.inverseBindMatrices).reshape(-1, 4, 4).transpose(0, 2, 1).astype(np.float64)
                    G = np.stack([M[j] @ ibm[k] for k, j in enumerate(skin.joints)])
                    Ph = np.concatenate([P, np.ones((len(P), 1))], 1)
                    Pm = np.zeros((len(P), 3))
                    for c in range(4):
                        Pm += W[:, c:c + 1] * np.einsum("nij,nj->ni", G[J[:, c]], Ph)[:, :3]
                    d.update(P=Pm, J=J, W=W, juntas=[self.nome[j] for j in skin.joints], P_malha=P)
                else:
                    Ph = np.concatenate([P, np.ones((len(P), 1))], 1)
                    d.update(P=(Ph @ M[i].T)[:, :3], J=None, W=None, juntas=[])
                out.append(d)
        return out

    # ---- animação
    def clipes(self):
        g = self.g
        out = {}
        for a in g.animations:
            canais = []
            for ch in a.channels:
                s = a.samplers[ch.sampler]
                canais.append((ch.target.node, ch.target.path, self.ac(s.input).ravel().astype(np.float64),
                               self.ac(s.output).astype(np.float64), s.interpolation))
            out[a.name] = canais
        return out

    def pose_em(self, canais, t):
        pose = {}
        for no, caminho, tempos, vals, _interp in canais:
            if t <= tempos[0]:
                v = vals[0]
            elif t >= tempos[-1]:
                v = vals[-1]
            else:
                k = int(np.searchsorted(tempos, t) - 1)
                u = (t - tempos[k]) / (tempos[k + 1] - tempos[k])
                a, b = vals[k], vals[k + 1]
                if caminho == "rotation":
                    if a @ b < 0:
                        b = -b
                    v = a * (1 - u) + b * u
                    v = v / np.linalg.norm(v)
                else:
                    v = a * (1 - u) + b * u
            pose.setdefault(no, {})[caminho] = v
        return pose


def altura_em(P, tri, x, z):
    """Maior y da malha na vertical que passa por (x, z)."""
    A, B, C = P[tri[:, 0]], P[tri[:, 1]], P[tri[:, 2]]
    d = (B[:, 2] - C[:, 2]) * (A[:, 0] - C[:, 0]) + (C[:, 0] - B[:, 0]) * (A[:, 2] - C[:, 2])
    ok = np.abs(d) > 1e-12
    d = np.where(ok, d, 1.0)
    u = ((B[:, 2] - C[:, 2]) * (x - C[:, 0]) + (C[:, 0] - B[:, 0]) * (z - C[:, 2])) / d
    v = ((C[:, 2] - A[:, 2]) * (x - C[:, 0]) + (A[:, 0] - C[:, 0]) * (z - C[:, 2])) / d
    w = 1 - u - v
    dentro = ok & (u >= -1e-9) & (v >= -1e-9) & (w >= -1e-9)
    y = u * A[:, 1] + v * B[:, 1] + w * C[:, 1]
    return y[dentro]


def conferir(caminho, relato=print):
    nome = os.path.basename(caminho)
    lim = LIMITES[nome]
    a = Arquivo(caminho)
    g = a.g
    r = dict(arquivo=nome, bytes=os.path.getsize(caminho), erros=[])
    erro = r["erros"].append
    r["extensoes"] = list(g.extensionsUsed or []) + list(g.extensionsRequired or [])
    r["cameras"], r["luzes"] = len(g.cameras or []), 0
    r["direitos"] = g.asset.copyright
    def acha_ext(x, onde=""):
        if isinstance(x, dict):
            for k, v in x.items():
                if k == "extensions" and v:
                    r["extensoes"].append("%s: %s" % (onde, list(v)))
                else:
                    acha_ext(v, onde + "/" + k)
        elif isinstance(x, list):
            for i, v in enumerate(x):
                acha_ext(v, "%s[%d]" % (onde, i))
    acha_ext(json.loads(g.to_json()))
    if r["extensoes"]:
        erro("extensões: %s" % r["extensoes"])
    if r["cameras"]:
        erro("câmeras no arquivo")
    r["materiais"] = []
    for m in g.materials:
        p = m.pbrMetallicRoughness
        r["materiais"].append(dict(nome=m.name, alpha=m.alphaMode or "OPAQUE", corte=m.alphaCutoff, dupla_face=bool(m.doubleSided),
                                   metallic=p.metallicFactor, rugosidade=p.roughnessFactor,
                                   cor=p.baseColorTexture is not None, orm=p.metallicRoughnessTexture is not None,
                                   normal=m.normalTexture is not None, ext=dict(m.extensions or {})))
        if m.extensions:
            erro("material %s com extensões" % m.name)
    r["imagens"] = a.imagens()
    prims = a.malhas()
    r["primitivas"] = []
    for d in prims:
        infl = int((d["W"] > 0).sum(1).max()) if d["W"] is not None else 0
        soma = (float(d["W"].sum(1).min()), float(d["W"].sum(1).max())) if d["W"] is not None else (0, 0)
        r["primitivas"].append(dict(no=d["no"], material=d["material"], tris=len(d["tri"]), vertices=len(d["P"]),
                                    influencias=infl, soma_pesos=soma, atributos=d["atributos"]))
        if d["W"] is None:
            erro("primitiva %s/%s sem esqueleto" % (d["no"], d["material"]))
        elif infl > 4 or abs(soma[0] - 1) > 1e-3 or abs(soma[1] - 1) > 1e-3:
            erro("pesos ruins em %s/%s" % (d["no"], d["material"]))
    cav = [d for d in prims if d["no"] == "cavalo"]
    r["tris_cavalo"] = sum(len(d["tri"]) for d in cav)
    r["tris_arreio"] = sum(len(d["tri"]) for d in prims if d["no"] == "arreio")
    r["tris_duga"] = sum(len(d["tri"]) for d in prims if d["no"] == "duga")
    r["tris_total"] = sum(len(d["tri"]) for d in prims)
    mats_cavalo = sorted({d["material"] for d in cav})
    r["materiais_cavalo"] = mats_cavalo
    if r["tris_total"] > lim["tris"]:
        erro("triângulos demais: %d > %d" % (r["tris_total"], lim["tris"]))
    if len(mats_cavalo) > lim["materiais"]:
        erro("materiais demais na malha do cavalo: %s" % mats_cavalo)
    r["nos_malha"] = sorted({d["no"] for d in prims})
    # ---- esqueleto
    skin = g.skins[0]
    juntas = [a.nome[j] for j in skin.joints]
    r["n_skins"] = len(g.skins)
    r["juntas"] = juntas
    if sorted(juntas) != sorted(ESPERADOS):
        erro("ossos diferentes do esperado: faltam %s, sobram %s" % (sorted(set(ESPERADOS) - set(juntas)), sorted(set(juntas) - set(ESPERADOS))))
    M = a.mundo()
    ossos = []
    for j in skin.joints:
        m = M[j]
        p = a.pai.get(j)
        t, q, s = a.trs(j)
        ossos.append(dict(nome=a.nome[j], pai=a.nome[p] if p in skin.joints else None, pos=m[:3, 3].copy(),
                          eixo_x=m[:3, 0].copy(), eixo_y=m[:3, 1].copy(), eixo_z=m[:3, 2].copy(),
                          t_local=t, q_local=q, s_local=s))
    r["ossos"] = ossos
    pos = {o["nome"]: o["pos"] for o in ossos}
    # ---- medidas (só a pelagem conta como corpo)
    pel = next(d for d in cav if d["material"] == "pelagem")
    P, tri = pel["P"], pel["tri"]
    # ---- pedaços ligados: o maior é o corpo; no de longe crina, topete e cauda sólidos são os outros
    chave, ident = {}, np.zeros(len(P), int)
    for i, q in enumerate(np.round(P, 5)):
        ident[i] = chave.setdefault(tuple(q), len(chave))
    T = ident[tri]
    paiu = np.arange(len(chave))
    while True:
        m = paiu[T].min(1)
        nv = paiu.copy()
        for k in range(3):
            np.minimum.at(nv, T[:, k], m)
        nv = nv[nv]
        if np.array_equal(nv, paiu):
            break
        paiu = nv
    rf = paiu[T[:, 0]]
    ids, cont = np.unique(rf, return_counts=True)
    r["pedacos_pelagem"] = sorted(cont.tolist(), reverse=True)
    corpo_t = rf == ids[np.argmax(cont)]
    tri_todos = tri
    tri = tri[corpo_t]          # as medidas do corpo não contam crina nem cauda
    todos = np.concatenate([d["P"] for d in cav])
    r["caixa_cavalo"] = (todos.min(0), todos.max(0))
    r["caixa_pelagem"] = (P.min(0), P.max(0))
    r["y_min"] = float(todos.min(0)[1])
    jn = pel["juntas"]

    def peso_de(prefixos):
        w = np.zeros(len(P))
        for c in range(4):
            nomes = np.array([any(jn[j].startswith(p) for p in prefixos) for j in pel["J"][:, c]])
            w += pel["W"][:, c] * nomes
        return w

    cascos = peso_de(["casco"]) > 0.5
    r["cascos_y"] = {}
    for lado, sx in (("l", 1), ("r", -1)):
        for nm, frente in (("d", True), ("t", False)):
            s = cascos & (P[:, 0] * sx > 0) & ((P[:, 2] > 0) == frente)
            r["cascos_y"]["casco_%s_%s" % (nm, lado)] = float(P[s, 1].min()) if s.any() else None
    zc = float(pos["escapula_l"][2]) + 0.017          # a cernelha fica logo à frente do alto da escápula
    hs = altura_em(P, tri, 0.004, zc)
    r["cernelha"] = float(hs.max())
    r["cernelha_z"] = zc
    linha = [(z, altura_em(P, tri, 0.004, z)) for z in np.arange(-0.75, zc + 0.001, 0.01)]
    linha = [(z, float(h.max())) for z, h in linha if len(h)]
    r["garupa"] = max(h for z, h in linha if z < -0.15)
    r["garupa_z"] = max((h, z) for z, h in linha if z < -0.15)[1]
    r["dorso_min"] = min(h for z, h in linha if -0.15 <= z < zc - 0.05)
    cauda = peso_de(["cauda"]) > 0.15
    vc = np.zeros(len(P), bool)
    vc[np.unique(tri)] = True          # vértices do corpo (sem crina nem cauda sólidas)
    corpo = ~cauda & vc
    s = corpo & (P[:, 1] > 1.0) & (P[:, 1] < 1.25) & (np.abs(P[:, 0]) > 0.08) & (P[:, 2] < 1.0)
    r["z_ombro"] = float(P[s, 2].max())
    s = corpo & (P[:, 1] > 0.95) & (P[:, 1] < 1.40) & (np.abs(P[:, 0]) > 0.05)
    r["z_nadega"] = float(P[s, 2].min())
    r["tronco"] = r["z_ombro"] - r["z_nadega"]
    zp = float(pos["antebraco_l"][2]) - 0.10
    hp = altura_em(P, tri, 0.004, zp)
    r["peito_fundo"], r["peito_prof"] = float(hp.min()), float(hp.max() - hp.min())
    r["largura_max"] = float(2 * np.abs(P[:, 0]).max())
    # perímetro torácico: fita em volta do tronco logo atrás do cotovelo (casco convexo do corte, como a fita)
    cortes = []
    for t in tri:
        q = P[t]
        for i in range(3):
            a_, b_ = q[i], q[(i + 1) % 3]
            if (a_[2] - zp) * (b_[2] - zp) < 0:
                cortes.append((a_ + (b_ - a_) * (zp - a_[2]) / (b_[2] - a_[2]))[:2])
    cortes = np.array(sorted(map(tuple, np.round(cortes, 5))))

    def metade(pts):
        h = []
        for q in pts:
            while len(h) >= 2 and (h[-1][0] - h[-2][0]) * (q[1] - h[-2][1]) - (h[-1][1] - h[-2][1]) * (q[0] - h[-2][0]) <= 0:
                h.pop()
            h.append(q)
        return h
    casco_cv = np.array(metade(cortes)[:-1] + metade(cortes[::-1])[:-1])
    r["perimetro_peito"] = float(np.linalg.norm(casco_cv - np.roll(casco_cv, -1, 0), axis=1).sum())
    r["peito_corte_ymin"] = float(cortes[:, 1].min())
    r["joelho"] = float(pos["canela_d_l"][1])
    r["jarrete"] = float(pos["canela_t_l"][1])
    # ponta do jarrete: o alto da saliência que fica mais de 5,5 cm atrás do centro da articulação
    zj = float(pos["canela_t_l"][2])
    s = (P[:, 0] > 0.05) & (P[:, 2] < zj - 0.055) & (P[:, 1] > r["jarrete"] - 0.05) & (P[:, 1] < r["jarrete"] + 0.15)
    r["ponta_jarrete"] = float(P[s, 1].max()) if s.any() else float("nan")
    r["cotovelo"] = float(pos["antebraco_l"][1])
    r["boleto_d"], r["boleto_t"] = float(pos["quartela_d_l"][1]), float(pos["quartela_t_l"][1])
    r["soldra"] = float(pos["perna_l"][1])
    r["anca"] = float(pos["coxa_l"][1])
    # cabeça: vértices da pelagem presos à cabeça, medidos ao longo do osso
    wc = (peso_de(["cabeca"]) > 0.6) & vc
    eixo = next(o for o in ossos if o["nome"] == "cabeca")["eixo_y"]
    proj = (P[wc] - pos["cabeca"]) @ eixo
    r["focinho"] = P[wc][np.argmax(proj)].copy()
    r["orelhas_y"] = float(P[vc, 1].max())
    # nuca: o alto da cabeça entre as orelhas, logo à frente da articulação com o pescoço
    zn = float(pos["cabeca"][2]) + 0.043
    r["nuca_y"] = float(altura_em(P, tri, 0.004, zn).max())
    r["cabeca"] = float(np.hypot(r["focinho"][1] - r["nuca_y"], r["focinho"][2] - zn))
    # linha de cima do pescoço, da cernelha à nuca (sem a crina, que é outro material ou outra peça presa aos mesmos ossos)
    zs = np.linspace(zc, zn, 60)
    ys = []
    for z in zs:
        hh = altura_em(P, tri, 0.004, float(z))
        ys.append(float(hh.max()) if len(hh) else np.nan)
    ys = np.array(ys)
    r["pescoco_linha"] = float(np.nansum(np.hypot(np.diff(zs), np.diff(ys))))
    r["pescoco_corda"] = float(np.hypot(zn - zc, r["nuca_y"] - r["cernelha"]))
    # frente: a cabeça tem de estar em +Z em relação à garupa
    r["z_cabeca"], r["z_bacia"] = float(pos["cabeca"][2]), float(pos["bacia"][2])
    if not r["z_cabeca"] > r["z_bacia"] + 0.5:
        erro("o cavalo não olha para +Z")
    if abs(r["y_min"]) > 0.003:
        erro("cascos fora do chão: y mínimo %.4f" % r["y_min"])
    if not 1.45 <= r["cernelha"] <= 1.55:
        erro("cernelha fora de 1,45 a 1,55: %.3f" % r["cernelha"])
    for im in r["imagens"]:
        if max(im[1]) > lim["tex"]:
            erro("textura %s maior que %d" % (im[0], lim["tex"]))
    # espessura das canelas: seção a meia altura
    def secao(y, frente):
        """Corte horizontal da perna esquerda: (comprimento em z, largura em x, perímetro da elipse equivalente)."""
        pts = []
        for t in tri:
            q = P[t]
            if q[:, 0].min() < 0 or (q[:, 2].mean() > 0) != frente or cauda[t].any():
                continue
            for i in range(3):
                a_, b_ = q[i], q[(i + 1) % 3]
                if (a_[1] - y) * (b_[1] - y) < 0:
                    pts.append(a_ + (b_ - a_) * (y - a_[1]) / (b_[1] - a_[1]))
        q = np.array(pts)
        ea, eb = 0.5 * float(np.ptp(q[:, 2])), 0.5 * float(np.ptp(q[:, 0]))
        return 2 * ea, 2 * eb, float(np.pi * (3 * (ea + eb) - np.sqrt((3 * ea + eb) * (ea + 3 * eb))))

    r["canela_d"] = secao(0.5 * (r["joelho"] + r["boleto_d"]), True)
    r["canela_t"] = secao(0.5 * (r["jarrete"] + r["boleto_t"]), False)
    s = (P[:, 2] < -0.2) & (P[:, 1] > 1.0) & corpo
    r["largura_garupa"] = float(2 * np.abs(P[s, 0]).max())
    r["largura_garupa_em"] = P[s][np.argmax(np.abs(P[s, 0]))].copy()
    # ---- o corpo é fechado e está do lado certo? (volume com sinal e bordas abertas, só o maior pedaço)
    A_, B_, C_ = P[tri[:, 0]], P[tri[:, 1]], P[tri[:, 2]]
    r["volume"] = float(np.einsum("ij,ij->i", A_, np.cross(B_, C_)).sum() / 6.0)
    ar_ = np.sort(np.concatenate([T[corpo_t][:, [0, 1]], T[corpo_t][:, [1, 2]], T[corpo_t][:, [2, 0]]]), 1)
    _, usos = np.unique(ar_, axis=0, return_counts=True)
    r["bordas_abertas"] = int((usos == 1).sum())
    r["arestas_ruins"] = int((usos > 2).sum())
    area = 0.5 * np.linalg.norm(np.cross(P[tri[:, 1]] - P[tri[:, 0]], P[tri[:, 2]] - P[tri[:, 0]]), axis=1)
    r["tris_nulos"] = int((area < 1e-9).sum())
    r["area"] = float(area.sum())
    if r["volume"] <= 0:
        erro("o corpo está do avesso (volume %.3f)" % r["volume"])
    # ---- pontas dos cascos (para conferir as animações): ponto mais à frente da sola de cada casco
    pontas = {}
    for lado, sx in (("l", 1), ("r", -1)):
        for nm, frente in (("d", True), ("t", False)):
            s = cascos & (P[:, 0] * sx > 0) & ((P[:, 2] > 0) == frente) & (P[:, 1] < 0.004)
            q = P[s]
            pontas["casco_%s_%s" % (nm, lado)] = q[np.argmax(q[:, 2])].copy()
    r["pontas"] = pontas
    # ---- arreio: pontos úteis, achados na própria malha
    r["arreio"] = {}
    dg = [d for d in prims if d["no"] == "duga"]
    if dg:
        Pd = dg[0]["P"]
        base = Pd[:, 1] < Pd[:, 1].min() + 0.015           # as quatro pontas de cada pé (a barra é inclinada)
        r["arreio"]["pe_duga_l"] = Pd[base & (Pd[:, 0] > 0)].mean(0)
        r["arreio"]["pe_duga_r"] = Pd[base & (Pd[:, 0] < 0)].mean(0)
        r["arreio"]["alto_duga"] = np.array([0.0, Pd[:, 1].max(), Pd[np.argmax(Pd[:, 1]), 2]])
        r["arreio"]["caixa_duga"] = (Pd.min(0), Pd.max(0))
    ar = [d for d in prims if d["no"] == "arreio"]
    if ar:
        Pa, uv = ar[0]["P"], ar[0]["UV"]
        r["arreio"]["caixa_arreio"] = (Pa.min(0), Pa.max(0))
        metal = (uv[:, 0] > 0.5) & (uv[:, 1] > 0.75)          # no arquivo o v vem invertido (0 em cima)
        for nome_p, sel in (("argola_freio_l", metal & (Pa[:, 2] > 1.0) & (Pa[:, 0] > 0)),
                            ("argola_selote_l", metal & (Pa[:, 2] < 1.0) & (Pa[:, 0] > 0))):
            if sel.any():
                r["arreio"][nome_p] = Pa[sel].mean(0)
    # ---- sentido da rotação em torno do X local: +0,1 rad no antebraço leva o joelho para trás?
    def rot_x_local(no_nome, ang_):
        i = a.idx[no_nome]
        t, q, s_ = a.trs(i)
        dq = np.array([np.sin(ang_ / 2), 0, 0, np.cos(ang_ / 2)])
        x1, y1, z1, w1 = q
        x2, y2, z2, w2 = dq
        qq = np.array([w1 * x2 + x1 * w2 + y1 * z2 - z1 * y2, w1 * y2 - x1 * z2 + y1 * w2 + z1 * x2,
                       w1 * z2 + x1 * y2 - y1 * x2 + z1 * w2, w1 * w2 - x1 * x2 - y1 * y2 - z1 * z2])
        return {i: {"rotation": qq}}

    r["sentido_x"] = {}
    for osso, filho in (("antebraco_l", "canela_d_l"), ("perna_r", "canela_t_r"), ("pescoco1", "pescoco2"), ("cauda1", "cauda2")):
        Mp = a.mundo(rot_x_local(osso, 0.1))
        r["sentido_x"][osso] = (filho, Mp[a.idx[filho]][:3, 3] - M[a.idx[filho]][:3, 3])
    Mp = a.mundo(rot_x_local("orelha_l", -0.3))
    io = a.idx["orelha_l"]
    r["orelha_tras"] = (Mp[io][:3, 1] - M[io][:3, 1]) * 0.12        # ponta a 12 cm, com -0,3 rad
    r["eixo_x_desvio"] = max(float(np.abs(o["eixo_x"] - (1, 0, 0)).max()) for o in ossos if not o["nome"].startswith("orelha"))
    r["nos_raiz"] = [a.nome[i] for i in (g.scenes[g.scene or 0].nodes or [])]
    r["pai_malhas"] = {a.nome[i]: a.nome.get(a.pai.get(i)) for i, n in enumerate(g.nodes) if n.mesh is not None}
    # ---- animações
    r["clipes"] = {}
    # vértices do alto da cernelha e do alto da garupa, para ver o sobe-desce do tronco
    meio = np.abs(P[:, 0]) < 0.03
    marcas = {}
    for nome_m, alvo in (("cernelha", (0.0, r["cernelha"], zc)), ("garupa", (0.0, r["garupa"], r["garupa_z"]))):
        dist = np.linalg.norm(P - np.array(alvo), axis=1) + np.where(meio & vc, 0.0, 9.0)
        marcas[nome_m] = int(np.argmin(dist))
    ibm = a.ac(skin.inverseBindMatrices).reshape(-1, 4, 4).transpose(0, 2, 1).astype(np.float64)
    ibm_de = {a.nome[j]: ibm[k] for k, j in enumerate(skin.joints)}
    for nome_c, canais in a.clipes().items():
        dur = max(c[2][-1] for c in canais)
        ini = min(c[2][0] for c in canais)
        d = dict(duracao=float(dur - ini), canais=len(canais), quadros=max(len(c[2]) for c in canais))
        move = {}
        for no, caminho, tempos, vals, interp in canais:
            if caminho in ("translation", "scale"):
                v = float(np.abs(vals - vals[0]).max())
                if v > 1e-6:
                    move[(a.nome[no], caminho)] = v
        d["translacoes"] = move
        if any(k[0] == "raiz" for k in move):
            erro("%s desloca a raiz" % nome_c)
        d["raiz_animada"] = any(a.nome[c[0]] == "raiz" and float(np.abs(c[3] - c[3][0]).max()) > 1e-6 for c in canais)
        if d["raiz_animada"]:
            erro("%s mexe na raiz" % nome_c)
        # laço: primeira e última chave iguais
        d["laco"] = max(float(np.abs(np.abs(c[3][0] @ c[3][-1]) - 1.0)) if c[1] == "rotation" else float(np.abs(c[3][0] - c[3][-1]).max())
                        for c in canais)
        # cascos: trajetória da ponta de cada um
        n = 120
        ts = ini + (dur - ini) * np.arange(n) / n
        traj = {k: [] for k in pontas}
        dorso = {k: [] for k in marcas}
        for t in ts:
            Mt = a.mundo(a.pose_em(canais, t))
            for k, p0 in pontas.items():
                G = Mt[a.idx[k]] @ ibm_de[k]
                traj[k].append((G @ np.append(p0, 1.0))[:3])
            for k, vi in marcas.items():
                q = np.zeros(3)
                for c in range(4):
                    if pel["W"][vi, c] > 0:
                        nj = jn[pel["J"][vi, c]]
                        q += pel["W"][vi, c] * (Mt[a.idx[nj]] @ ibm_de[nj] @ np.append(pel["P_malha"][vi], 1.0))[:3]
                dorso[k].append(q)
        d["dorso"] = {}
        for k, v in dorso.items():
            v = np.array(v)
            d["dorso"][k] = dict(sobe_desce=float(np.ptp(v[:, 1])), vai_vem=float(np.ptp(v[:, 2])), lado=float(np.ptp(v[:, 0])),
                                 mais_alto=float(np.argmax(v[:, 1]) / n), mais_baixo=float(np.argmin(v[:, 1]) / n))
        d["cascos"] = {}
        for k, v in traj.items():
            v = np.array(v)
            chao = v[:, 1] < 0.004
            dz = np.diff(np.concatenate([v[:, 2], v[:1, 2]])) / ((dur - ini) / n)
            ap = chao & np.roll(chao, -1)
            # deslize: quanto a pinça sai da reta de velocidade constante enquanto está no chão
            desl = 0.0
            if chao.any() and not chao.all():
                k0 = int(np.argmax(chao & ~np.roll(chao, 1)))
                ordem = (k0 + np.arange(n)) % n
                corr = ordem[: int(np.argmin(chao[ordem])) if not chao[ordem].all() else n]
                tt = np.arange(len(corr)) * (dur - ini) / n
                vm = (v[corr[-1], 2] - v[corr[0], 2]) / max(tt[-1], 1e-9)
                desl = float(np.ptp(v[corr, 2] - vm * tt))
            d["cascos"][k] = dict(y_min=float(v[:, 1].min()), y_max=float(v[:, 1].max()), apoio=float(chao.mean()), deslize=desl,
                                  vel=float(dz[ap].mean()) if ap.any() else 0.0,
                                  vel_desvio=float(dz[ap].std()) if ap.any() else 0.0,
                                  pouso=float(ts[np.argmax(chao & ~np.roll(chao, 1))] - ini) / float(dur - ini) if chao.any() and not chao.all() else None,
                                  z=(float(v[:, 2].min()), float(v[:, 2].max())))
        r["clipes"][nome_c] = d
    return r


def imprimir(r, relato=print):
    relato("== %s (%.2f MB)" % (r["arquivo"], r["bytes"] / 1e6))
    relato("  nós de malha: %s; skins: %d; extensões: %s; câmeras: %d" % (r["nos_malha"], r["n_skins"], r["extensoes"], r["cameras"]))
    for p in r["primitivas"]:
        relato("  %-7s %-8s %5d triângulos, %5d vértices, até %d influências, soma dos pesos %.4f..%.4f" % (
            p["no"], p["material"], p["tris"], p["vertices"], p["influencias"], *p["soma_pesos"]))
    relato("  triângulos: cavalo %d, arreio %d, duga %d, total %d" % (r["tris_cavalo"], r["tris_arreio"], r["tris_duga"], r["tris_total"]))
    for m in r["materiais"]:
        relato("  material %-8s %s corte=%s metallic=%s rugosidade=%.2f dupla_face=%s cor=%s orm=%s normal=%s" % (
            m["nome"], m["alpha"], m["corte"], m["metallic"], m["rugosidade"] if m["rugosidade"] is not None else 1.0, m["dupla_face"], m["cor"], m["orm"], m["normal"]))
    for im in r["imagens"]:
        relato("  imagem %-24s %s %s %d kB" % (im[0], im[1], im[2], im[3] // 1024))
    relato("  ossos: %d" % len(r["juntas"]))
    relato("  cernelha %.3f (z %.3f) | garupa %.3f (z %.2f) | dorso mín. %.3f | y mínimo %.4f" % (
        r["cernelha"], r["cernelha_z"], r["garupa"], r["garupa_z"], r["dorso_min"], r["y_min"]))
    relato("  cascos (y mínimo): %s" % {k: round(v, 4) for k, v in r["cascos_y"].items()})
    relato("  tronco %.3f (ombro z %.3f, nádega z %.3f, meio %.3f) | peito: fundo %.3f, profundidade %.3f" % (
        r["tronco"], r["z_ombro"], r["z_nadega"], 0.5 * (r["z_ombro"] + r["z_nadega"]), r["peito_fundo"], r["peito_prof"]))
    relato("  perímetro torácico %.3f (corte desce até y %.3f) | pescoço: linha de cima %.3f, corda %.3f" % (
        r["perimetro_peito"], r["peito_corte_ymin"], r["pescoco_linha"], r["pescoco_corda"]))
    relato("  cabeça %.3f | joelho %.3f | jarrete %.3f (ponta %.3f) | cotovelo %.3f | soldra %.3f" % (
        r["cabeca"], r["joelho"], r["jarrete"], r["ponta_jarrete"], r["cotovelo"], r["soldra"]))
    relato("  corpo: pedaços %s, volume %.3f m3, bordas abertas %d, arestas com mais de 2 faces %d, triângulos de área nula %d" % (
        r["pedacos_pelagem"], r["volume"], r["bordas_abertas"], r["arestas_ruins"], r["tris_nulos"]))
    relato("  direitos: %s" % r["direitos"])
    relato("  cabeça em z %.3f, bacia em z %.3f -> olha para %sZ" % (r["z_cabeca"], r["z_bacia"], "+" if r["z_cabeca"] > r["z_bacia"] else "-"))
    for nome_c, d in r["clipes"].items():
        relato("  clipe %-6s %.3f s, %d canais, %d chaves; laço %.2e; translações: %s" % (
            nome_c, d["duracao"], d["canais"], d["quadros"], d["laco"], {"%s.%s" % k: round(v, 4) for k, v in d["translacoes"].items()}))
        for k, c in d["dorso"].items():
            relato("     %-10s sobe e desce %.1f mm (mais alto em %.2f, mais baixo em %.2f), vai e vem %.1f mm" % (
                k, c["sobe_desce"] * 1000, c["mais_alto"], c["mais_baixo"], c["vai_vem"] * 1000))
        for k, c in d["cascos"].items():
            relato("     %-10s y %.4f..%.3f  apoio %.2f  pouso %s  vel. no apoio %.3f ± %.3f m/s -> %.3f m por ciclo, deslize %.1f mm" % (
                k, c["y_min"], c["y_max"], c["apoio"], "%.2f" % c["pouso"] if c["pouso"] is not None else "-",
                c["vel"], c["vel_desvio"], -c["vel"] * d["duracao"], c["deslize"] * 1000))
    relato("  ERROS: %s" % (r["erros"] or "nenhum"))


if __name__ == "__main__":
    res = []
    for nome in ("cavalo.glb", "cavalo_longe.glb"):
        c = os.path.join(ambiente.SAIDA, nome)
        if os.path.isfile(c):
            r = conferir(c)
            imprimir(r)
            res.append(r)
    if len(res) == 2:
        a, b = res
        iguais = [(o["nome"], o["pai"]) for o in a["ossos"]] == [(o["nome"], o["pai"]) for o in b["ossos"]]
        dif = max(float(np.abs(x["pos"] - y["pos"]).max()) for x, y in zip(a["ossos"], b["ossos"])) if iguais else None
        print("mesmo esqueleto nos dois (nomes, ordem, hierarquia): %s; maior diferença de posição de repouso: %s" % (iguais, dif))
        res[0]["mesmo_esqueleto"] = (iguais, dif)
    if "--leia" in sys.argv and res:
        import leia
        leia.escrever(res)
    if any(r["erros"] for r in res):
        sys.exit(1)
