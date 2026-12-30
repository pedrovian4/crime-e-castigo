"""Cena de estúdio para as prévias (Cycles, CPU, poucas amostras) e utilitários de malha.

Tudo aqui trabalha no sistema do Blender: Z para cima, o cavalo olhando para -Y, lado esquerdo em +X.
"""
import math
import os

import numpy as np


def malha_de(bpy, nome, V, F, suave=True):
    """Cria um objeto de malha a partir de vértices (Nx3, já no sistema do Blender) e faces (MxK)."""
    me = bpy.data.meshes.new(nome)
    V = np.asarray(V, np.float32)
    F = np.asarray(F, np.int32)
    n, k = F.shape
    me.vertices.add(len(V))
    me.vertices.foreach_set("co", V.ravel())
    me.loops.add(n * k)
    me.loops.foreach_set("vertex_index", F.ravel())
    me.polygons.add(n)
    me.polygons.foreach_set("loop_start", np.arange(0, n * k, k, dtype=np.int32))
    if suave:
        me.polygons.foreach_set("use_smooth", np.ones(n, bool))
    me.update(calc_edges=True)
    me.validate()
    o = bpy.data.objects.new(nome, me)
    bpy.context.scene.collection.objects.link(o)
    return o


def material_simples(bpy, nome, cor=(0.62, 0.56, 0.48), rug=0.7):
    m = bpy.data.materials.new(nome)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*cor, 1)
    b.inputs["Roughness"].default_value = rug
    return m


def estudio(bpy, amostras=16, chao=True, cor_chao=(0.42, 0.42, 0.44)):
    import bmesh
    cena = bpy.context.scene
    cena.render.engine = "CYCLES"
    cena.cycles.device = "CPU"
    cena.cycles.samples = amostras
    cena.cycles.use_denoising = True
    cena.cycles.max_bounces = 3
    cena.cycles.transparent_max_bounces = 12
    cena.render.film_transparent = False
    cena.view_settings.view_transform = "Standard"
    cena.render.image_settings.file_format = "PNG"
    mundo = bpy.data.worlds.new("mundo_foto")
    mundo.use_nodes = True
    bg = mundo.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.60, 0.63, 0.67, 1)
    bg.inputs[1].default_value = 0.85
    cena.world = mundo
    extras = []
    for nome, energia, rot, cor in (("sol_foto", 3.2, (math.radians(52), 0, math.radians(40)), (1, 0.96, 0.9)),
                                    ("contra_foto", 1.2, (math.radians(62), 0, math.radians(215)), (0.8, 0.85, 1))):
        luz = bpy.data.lights.new(nome, "SUN")
        luz.energy = energia
        luz.color = cor
        luz.angle = math.radians(6)
        o = bpy.data.objects.new(nome, luz)
        o.rotation_euler = rot
        cena.collection.objects.link(o)
        extras.append(o)
    if chao:
        me = bpy.data.meshes.new("chao_foto")
        bm = bmesh.new()
        bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=40)
        bm.to_mesh(me)
        bm.free()
        ch = bpy.data.objects.new("chao_foto", me)
        cena.collection.objects.link(ch)
        me.materials.append(material_simples(bpy, "chao_foto", cor_chao, 0.9))
        extras.append(ch)
    cam_d = bpy.data.cameras.new("cam_foto")
    cam = bpy.data.objects.new("cam_foto", cam_d)
    cena.collection.objects.link(cam)
    cena.camera = cam
    return cam, extras


def sol(bpy, azimute, elevacao=52):
    """Gira o sol principal (graus): azimute 0 = luz vindo de -Y (da frente do cavalo)."""
    o = bpy.data.objects["sol_foto"]
    o.rotation_euler = (math.radians(90 - elevacao), 0, math.radians(azimute))


def mirar(cam, alvo):
    from mathutils import Vector
    d = Vector(alvo) - cam.location
    cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()


def foto(bpy, cam, pos, alvo, destino, res=(800, 600), orto=None, lente=60):
    """Renderiza uma vista. orto = largura em metros (câmera ortográfica) ou None (perspectiva)."""
    from mathutils import Vector
    cena = bpy.context.scene
    cena.render.resolution_x, cena.render.resolution_y = res
    cena.render.resolution_percentage = 100
    if orto:
        cam.data.type = "ORTHO"
        cam.data.ortho_scale = orto
    else:
        cam.data.type = "PERSP"
        cam.data.lens = lente
    cam.data.clip_start, cam.data.clip_end = 0.05, 200
    cam.location = Vector(pos)
    mirar(cam, alvo)
    cena.render.filepath = destino
    bpy.ops.render.render(write_still=True)
    return destino


def juntar(caminhos, destino, colunas=None, qualidade=90, apagar=True, legendas=None):
    """Monta uma folha com as imagens (todas do mesmo tamanho ou não) em grade."""
    from PIL import Image, ImageDraw
    ims = [Image.open(p).convert("RGB") for p in caminhos]
    colunas = colunas or len(ims)
    linhas = (len(ims) + colunas - 1) // colunas
    lw = [max(im.width for im in ims[c::colunas]) for c in range(colunas)]
    lh = [max(im.height for im in ims[l * colunas:(l + 1) * colunas]) for l in range(linhas)]
    folha = Image.new("RGB", (sum(lw), sum(lh)), (30, 30, 30))
    des = ImageDraw.Draw(folha)
    for i, im in enumerate(ims):
        l, c = divmod(i, colunas)
        x, y = sum(lw[:c]), sum(lh[:l])
        folha.paste(im, (x, y))
        if legendas:
            des.text((x + 6, y + 4), legendas[i], fill=(255, 255, 255))
    folha.save(destino, quality=qualidade)
    if apagar:
        for p in caminhos:
            if os.path.abspath(p) != os.path.abspath(destino):
                os.remove(p)
    return destino
