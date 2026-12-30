"""Monta o cavalo: escultura -> malha de jogo -> UV -> texturas -> esqueleto e pele -> .glb.

Uso: python -I montar.py [perto|longe|tudo] [--h 0.006] [--previa destino.jpg]
"""
import math
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import ambiente  # noqa: E402
import assar  # noqa: E402
import anatomia  # noqa: E402
import animar  # noqa: E402
import arreio as arreio_mod  # noqa: E402
import base  # noqa: E402
import cena  # noqa: E402
import esqueleto  # noqa: E402
import malhas  # noqa: E402
import pelos  # noqa: E402
import pintura  # noqa: E402

TEX = os.path.join(ambiente.TRABALHO, "tex")

NIVEIS = {
    "perto": dict(tris=8800, tex=1024, normal=True, sufixo=""),
    "longe": dict(tris=1800, tex=512, normal=False, sufixo="_longe"),
}


def poupar(V):
    """Onde a redução de polígonos deve poupar: cabeça (olhos, narinas, orelhas) e juntas das pernas."""
    y, z = V[:, 1], V[:, 2]
    J = anatomia.J
    w = np.zeros(len(V))
    cabeca = (z > J["atlas"][2] - 0.04) & (y > J["focinho"][1] - 0.08)
    w = np.maximum(w, 0.6 * cabeca)
    do, to = anatomia.dist_seg(np.abs(V) * (1, 0, 0) + V * (0, 1, 1), anatomia.ORELHA_A, anatomia.ORELHA_B)
    w = np.maximum(w, 0.85 * ((do < 0.06) & (to > 0.05)))                  # orelhas
    olho = np.linalg.norm(np.abs(V) * (1, 0, 0) + V * (0, 1, 1) - np.array(J["olho"]), axis=1) < 0.06
    w = np.maximum(w, 0.9 * olho)
    w = np.maximum(w, 0.5 * (y < 0.26))                                    # boleto, quartela, casco
    w = np.maximum(w, 0.3 * ((y > 0.38) & (y < 0.66)))                     # joelho e jarrete
    return w


def texturas(bpy, o, nivel, forma, relato=print):
    """Calcula e grava as texturas do corpo para a malha o. Devolve dict nome -> caminho."""
    os.makedirs(TEX, exist_ok=True)
    cfg = NIVEIS[nivel]
    me = o.data
    me.calc_tangents()
    q = assar.quadros(me)
    t = time.time()
    W = H = cfg["tex"]
    imgs = assar.assar(forma, q, W, H, pintura.pintar, detalhe=pintura.detalhe, relato=relato,
                       dilatacao=16 if W >= 1024 else 10)
    relato("texturas %s: %.1f s" % (nivel, time.time() - t))
    if nivel == "longe":
        # faixa da crina e da cauda: fios densos, mais escuros que a pelagem (o jogo tinge tudo junto)
        fios = pelos.textura(512, 512)
        n = int(H * FAIXA_PELO)
        trecho = fios[int(512 * 0.55):int(512 * 0.95), 0:256, :3]
        yy = (np.arange(n) * trecho.shape[0] / n).astype(int)
        xx = (np.arange(W) * trecho.shape[1] / W).astype(int)
        imgs["cor"][:n] = trecho[yy][:, xx] * 0.60
    arqs = {"cor": assar.salvar(imgs["cor"], os.path.join(TEX, "pelagem_%s_cor.png" % nivel))}
    if cfg["normal"]:
        arqs["normal"] = assar.salvar(imgs["normal"], os.path.join(TEX, "pelagem_%s_normal.png" % nivel))
        arqs["orm"] = assar.salvar(imgs["orm"], os.path.join(TEX, "pelagem_%s_orm.png" % nivel))
    return arqs


def material_pelagem(bpy, nome, arqs):
    m = bpy.data.materials.new(nome)
    m.use_nodes = True
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    b.inputs["Metallic"].default_value = 0.0
    b.inputs["Roughness"].default_value = pintura.RUG_PELO
    tc = nt.nodes.new("ShaderNodeTexImage")
    tc.image = bpy.data.images.load(arqs["cor"])
    tc.location = (-600, 300)
    nt.links.new(tc.outputs["Color"], b.inputs["Base Color"])
    if "normal" in arqs:
        tn = nt.nodes.new("ShaderNodeTexImage")
        tn.image = bpy.data.images.load(arqs["normal"])
        tn.image.colorspace_settings.name = "Non-Color"
        tn.location = (-600, -300)
        nm = nt.nodes.new("ShaderNodeNormalMap")
        nm.location = (-250, -300)
        nt.links.new(tn.outputs["Color"], nm.inputs["Color"])
        nt.links.new(nm.outputs["Normal"], b.inputs["Normal"])
    if "orm" in arqs:
        to = nt.nodes.new("ShaderNodeTexImage")
        to.image = bpy.data.images.load(arqs["orm"])
        to.image.colorspace_settings.name = "Non-Color"
        to.location = (-600, 0)
        sep = nt.nodes.new("ShaderNodeSeparateColor")
        sep.location = (-250, 0)
        nt.links.new(to.outputs["Color"], sep.inputs["Color"])
        nt.links.new(sep.outputs["Green"], b.inputs["Roughness"])
        nt.links.new(sep.outputs["Blue"], b.inputs["Metallic"])
    return m


FAIXA_PELO = 0.125      # no atlas de longe, a faixa de baixo (v < 0,125) guarda a cor da crina e da cauda


def corpo(bpy, nivel, h, forma, relato=print):
    cfg = NIVEIS[nivel]
    V, Q = forma.malha()
    relato("malha fina: %d vértices, %d quads" % (len(V), len(Q)))
    o = malhas.reduzir(bpy, V, Q, cfg["tris"], "cavalo", pesos=poupar)
    malhas.metade_uv_espelho(bpy, o, relato=relato)
    relato("ilhas de UV: %d" % malhas.contar_ilhas(o.data))
    if nivel == "longe":
        uv = np.zeros(len(o.data.loops) * 2, np.float32)
        o.data.uv_layers.active.data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        uv[:, 1] = FAIXA_PELO + 0.012 + (1.0 - FAIXA_PELO - 0.012) * uv[:, 1]
        o.data.uv_layers.active.data.foreach_set("uv", uv.ravel())
    arqs = texturas(bpy, o, nivel, forma, relato)
    o.data.materials.append(material_pelagem(bpy, "pelagem", arqs))
    return o


def objeto_de(bpy, nome, d, material, uv_nome):
    """Objeto de malha a partir de um dict de pelos.py (V, N, Q, UV no sistema do glTF)."""
    o = cena.malha_de(bpy, nome, ambiente.para_blender(d["V"]), d["Q"])
    me = o.data
    camada = me.uv_layers.new(name=uv_nome)
    camada.data.foreach_set("uv", d["UV"].reshape(-1, 2).astype(np.float32).ravel())
    nb = ambiente.para_blender(d["N"])
    nb /= np.maximum(np.linalg.norm(nb, axis=1, keepdims=True), 1e-9)
    me.normals_split_custom_set_from_vertices([tuple(v) for v in nb])
    me.materials.append(material)
    return o


def material_crina(bpy, arq):
    m = bpy.data.materials.new("crina")
    m.use_nodes = True
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    b.inputs["Metallic"].default_value = 0.0
    b.inputs["Roughness"].default_value = 0.55
    t = nt.nodes.new("ShaderNodeTexImage")
    t.image = bpy.data.images.load(arq)
    nt.links.new(t.outputs["Color"], b.inputs["Base Color"])
    nt.links.new(t.outputs["Alpha"], b.inputs["Alpha"])
    m.use_backface_culling = False
    try:
        m.surface_render_method = "DITHERED"
    except Exception:      # noqa: BLE001
        pass
    return m


def textura_crina():
    from PIL import Image
    os.makedirs(TEX, exist_ok=True)
    arq = os.path.join(TEX, "crina.png")
    img = pelos.textura(512, 512)
    a = (np.clip(img, 0, 1) * 255 + 0.5).astype(np.uint8)[::-1]
    Image.fromarray(a, "RGBA").save(arq, optimize=True)
    return arq, img


def juntar_em(bpy, alvo, outros):
    bpy.context.view_layer.update()
    for x in bpy.context.scene.objects:
        x.select_set(x in outros or x is alvo)
    bpy.context.view_layer.objects.active = alvo
    bpy.ops.object.join()
    return alvo


def pelos_perto(bpy, o, arm, forma):
    """Crina, topete e cauda em placas (material crina, alfa em MASK), unidos à malha do cavalo."""
    arq, _ = textura_crina()
    mat = material_crina(bpy, arq)
    uv_nome = o.data.uv_layers.active.name
    partes = []
    for nome, d, so in (("crina_tmp", pelos.crina(forma), ["pescoco", "coluna3", "cabeca"]),
                        ("cauda_tmp", pelos.cauda(), ["cauda"])):
        p = objeto_de(bpy, nome, d, mat, uv_nome)
        W, nm = esqueleto.pesos(d["V"] * (0, 1, 1) if nome == "cauda_tmp" else d["V"], so=so)
        esqueleto.aplicar(p, W, nm)
        partes.append(p)
    return juntar_em(bpy, o, partes)


def pelos_longe(bpy, o, arm, forma):
    """Crina e cauda sólidas, no mesmo material e atlas do corpo (faixa de baixo da textura)."""
    uv_nome = o.data.uv_layers.active.name
    mat = o.data.materials[0]
    partes = []
    for nome, d, so in (("crina_tmp", pelos.crina_longe(forma), ["pescoco", "coluna3", "cabeca"]),
                        ("cauda_tmp", pelos.cauda_longe(), ["cauda"])):
        d = dict(d)
        uv = d["UV"].copy()
        uv[..., 0] = 0.03 + 0.94 * uv[..., 0]
        uv[..., 1] = 0.012 + (FAIXA_PELO - 0.024) * uv[..., 1]
        d["UV"] = uv
        p = objeto_de(bpy, nome, d, mat, uv_nome)
        W, nm = esqueleto.pesos(d["V"] * (0, 1, 1) if nome == "cauda_tmp" else d["V"], so=so)
        esqueleto.aplicar(p, W, nm)
        partes.append(p)
    return juntar_em(bpy, o, partes)


def material_arreio(bpy):
    os.makedirs(TEX, exist_ok=True)
    arq = assar.salvar(arreio_mod.textura(), os.path.join(TEX, "arreio.png"))
    m = bpy.data.materials.new("arreio")
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Metallic"].default_value = 0.0
    b.inputs["Roughness"].default_value = 0.62
    t = m.node_tree.nodes.new("ShaderNodeTexImage")
    t.image = bpy.data.images.load(arq)
    m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
    return m


def arreios(bpy, arm, forma, simples, relato=print):
    """Cria os objetos `arreio` e `duga`, cada um preso ao esqueleto. Devolve (lista de objetos, pontos úteis)."""
    a, d, info = arreio_mod.montar(forma, simples)
    mat = material_arreio(bpy)
    nm = esqueleto.nomes()
    objs = []
    for nome, malha in (("arreio", a), ("duga", d)):
        o = objeto_de(bpy, nome, malha, mat, "UVMap")
        o.data.name = nome
        V = malha["V"]
        W = np.zeros((len(V), len(nm)))
        rig = [i for i, r in enumerate(malha["R"]) if r is None]
        mole = [i for i, r in enumerate(malha["R"]) if r is not None]
        W[rig, nm.index("coluna3")] = 1.0
        if mole:
            R = np.array([malha["R"][i] for i in mole])
            Wm, _ = esqueleto.pesos(R)
            # o que está na cabeça é rígido com ela
            t, _v = anatomia.na_cabeca(R[:, 1], R[:, 2])
            na_cabeca = (R[:, 2] > anatomia.J["atlas"][2] - 0.09) & (t > -0.2)
            Wm[na_cabeca] = 0.0
            Wm[na_cabeca, nm.index("cabeca")] = 1.0
            W[mole] = Wm
        esqueleto.aplicar(o, W, nm)
        mod = o.modifiers.new("esqueleto", "ARMATURE")
        mod.object = arm
        o.parent = arm
        relato("%s: %d triângulos" % (nome, 2 * len(malha["Q"])))
        objs.append(o)
    return objs, info


def pele(bpy, o, arm, so=None, passos=2):
    """Calcula os pesos da malha o e prende-a à armadura."""
    P = esqueleto.vertices_gltf(o.data)
    W, nm = esqueleto.pesos(P, so=so)
    if passos:
        W = esqueleto.suavizar(W, esqueleto.arestas(o.data), len(P), passos=passos)
        W = esqueleto.limitar(W)
    esqueleto.aplicar(o, W, nm)
    m = o.modifiers.new("esqueleto", "ARMATURE")
    m.object = arm
    o.parent = arm
    return W


def exportar(bpy, objetos, destino, tangentes, animacoes=False, credito=None, face_dupla=None, cor_de_vertice=False):
    bpy.context.view_layer.update()
    for x in bpy.context.scene.objects:
        x.select_set(x in objetos)
    bpy.context.view_layer.objects.active = objetos[0]
    bpy.ops.export_scene.gltf(
        filepath=destino, export_format="GLB", use_selection=True, export_yup=True,
        export_apply=False, export_skins=True, export_animations=animacoes, export_morph=False,
        export_cameras=False, export_lights=False, export_extras=False,
        export_image_format="AUTO", export_materials="EXPORT", export_tangents=tangentes,
        export_texcoords=True, export_normals=True, export_all_influences=False, export_influence_nb=4,
        export_def_bones=False, export_rest_position_armature=True, export_vertex_color="ACTIVE" if cor_de_vertice else "NONE",
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
        export_use_gltfpack=False, export_attributes=False, export_leaf_bone=False,
        export_animation_mode="NLA_TRACKS", export_force_sampling=True, export_optimize_animation_size=False,
        export_frame_range=False, export_anim_slide_to_zero=False, export_bake_animation=False,
        check_existing=False)
    consertar_glb(destino, credito, face_dupla)


def consertar_glb(caminho, credito=None, face_dupla=None):
    """Pós-exportação: alphaMode MASK nos materiais de recorte (o exportador marcaria BLEND), OPAQUE
    no resto, e nenhuma extensão (PBR metallic-roughness puro)."""
    from pygltflib import GLTF2
    g = GLTF2().load(caminho)
    for m in g.materials:
        if m.name in MATERIAIS_MASK:
            m.alphaMode = "MASK"
            m.alphaCutoff = 0.5
            m.doubleSided = m.name != "pelo"     # as cascas do pelo só se veem de fora
        else:
            m.alphaMode = None
            m.alphaCutoff = None
        m.extensions = {}
        if m.pbrMetallicRoughness is not None:
            m.pbrMetallicRoughness.metallicFactor = 0.0      # com ou sem textura ORM (cujo azul já é zero)
    # no de perto o corpo é fechado e os pelos têm material próprio: a pelagem não precisa de face dupla.
    # no de longe a crina sólida é uma faixa aberta no mesmo material, então lá fica dupla.
    tem_placas = any(m.name in MATERIAIS_MASK for m in g.materials)
    for m in g.materials:
        if m.name == "pelagem":
            m.doubleSided = (not tem_placas) if face_dupla is None else face_dupla
    # as cascas do pelo não têm mapa de normais: a tangente seria peso morto em cada vértice
    for m in g.meshes:
        for p in m.primitives:
            if g.materials[p.material].name == "pelo":
                p.attributes.TANGENT = None
    g.extensionsUsed = []
    g.extensionsRequired = []
    from pygltflib import Asset
    # (o save do pygltflib troca o asset pelo que recebe; por isso vai como argumento)
    g.save(caminho, asset=Asset(generator="ferramentas/bichos (Blender glTF + pygltflib)", copyright=credito or CREDITO))


MATERIAIS_MASK = {"crina", "pelo"}
CREDITO = ('Based on "Horse" by DinoReplicas (https://sketchfab.com/3d-models/free-horse-3d-model-e4ebd72418bb4256b04d0adca6324cdd), '
           "CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/), modified: remeshed, reshaped, retextured, rigged and animated.")


def previa(bpy, destino, amostras=24, vistas=("perfil", "34f", "cabeca", "34t")):
    cam, _ = cena.estudio(bpy, amostras)
    R = (800, 600)
    partes = []
    for v in vistas:
        p = destino + "." + v + ".png"
        if v == "perfil":
            cena.sol(bpy, 60, 50)
            cena.foto(bpy, cam, (12, -0.2, 0.93), (0, -0.2, 0.93), p, R, orto=2.62)
        elif v == "34f":
            cena.sol(bpy, 20, 50)
            cena.foto(bpy, cam, (2.6, -3.4, 1.55), (0, -0.2, 0.90), p, R, lente=52)
        elif v == "34t":
            cena.sol(bpy, 110, 50)
            cena.foto(bpy, cam, (2.4, 3.6, 1.6), (0, 0.1, 0.88), p, R, lente=52)
        elif v == "cabeca":
            cena.sol(bpy, 30, 50)
            cena.foto(bpy, cam, (1.3, -2.5, 1.55), (0, -1.2, 1.45), p, R, lente=95)
        elif v == "frente":
            cena.sol(bpy, 30, 50)
            cena.foto(bpy, cam, (0, -12, 0.93), (0, 0, 0.93), p, R, orto=2.62)
        elif v == "pernas":
            cena.sol(bpy, 60, 50)
            cena.foto(bpy, cam, (12, -0.3, 0.42), (0, -0.3, 0.42), p, R, orto=1.25)
        elif v == "cabeca_perfil":
            cena.sol(bpy, 50, 45)
            cena.foto(bpy, cam, (12, -1.25, 1.40), (0, -1.25, 1.40), p, R, orto=0.95)
        partes.append(p)
    cena.juntar(partes, destino, colunas=2 if len(partes) > 3 else len(partes))


if __name__ == "__main__":
    args = sys.argv[1:]
    nivel = args[0] if args and not args[0].startswith("--") else "perto"
    h = float(args[args.index("--h") + 1]) if "--h" in args else 0.006
    bpy = ambiente.iniciar()
    forma = base.campo(bpy, h)
    pintura.usar_pecas(forma)
    ambiente.cena_vazia()
    o = corpo(bpy, nivel, h, forma)
    arm = esqueleto.criar(bpy)
    pele(bpy, o, arm)
    if nivel == "perto":
        pelos_perto(bpy, o, arm, forma)
    else:
        pelos_longe(bpy, o, arm, forma)
    print("malha final: %d triângulos" % sum(len(p.vertices) - 2 for p in o.data.polygons))
    extras, info = ([], {}) if "--sem-arreio" in args else arreios(bpy, arm, forma, nivel == "longe")
    for k_, v_ in info.items():
        print("  ponto %s: %s" % (k_, np.round(np.array(v_), 3).tolist()))
    for x in [o] + extras:
        if x.data.validate(verbose=True):
            print("AVISO: a malha %s precisou de conserto" % x.name)
    destino = os.path.join(ambiente.SAIDA, "cavalo%s.glb" % NIVEIS[nivel]["sufixo"])
    com_anim = "--sem-animacao" not in args
    if com_anim:
        animar.relatorio()
        animar.aplicar(bpy, arm)
    exportar(bpy, [arm, o] + extras, destino, NIVEIS[nivel]["normal"], animacoes=com_anim)
    print("exportado", destino, "%.2f MB" % (os.path.getsize(destino) / 1e6))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(ambiente.TRABALHO, "cavalo_%s.blend" % nivel))
    if "--previa" in args:
        arm.hide_render = True
        i = args.index("--previa")
        vistas = args[i + 2].split(",") if len(args) > i + 2 and not args[i + 2].startswith("--") else ("perfil", "34f", "cabeca", "34t")
        previa(bpy, args[i + 1], vistas=vistas)
