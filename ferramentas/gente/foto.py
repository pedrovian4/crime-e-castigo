"""Prévias em Cycles (CPU): corpo inteiro em 3/4 e close do rosto, lado a lado.

Uso como módulo:  foto.fotografar(bpy, objetos, destino_png)
Uso direto:       python -I foto.py <arquivo.glb|.blend> <destino.png> [amostras]
"""
import math
import os
import sys

# mathutils só existe depois de `import bpy`; por isso é importado dentro das funções.


def _limites(objs):
    """Caixa envolvente (mundo) das malhas avaliadas (com modificadores)."""
    import bpy
    from mathutils import Vector
    dg = bpy.context.evaluated_depsgraph_get()
    mn = Vector((1e9, 1e9, 1e9))
    mx = Vector((-1e9, -1e9, -1e9))
    for o in objs:
        if o.type != "MESH":
            continue
        oe = o.evaluated_get(dg)
        me = oe.to_mesh()
        for v in me.vertices:
            p = oe.matrix_world @ v.co
            for i in range(3):
                mn[i] = min(mn[i], p[i])
                mx[i] = max(mx[i], p[i])
        oe.to_mesh_clear()
    return mn, mx


def _mirar(cam, alvo):
    d = alvo - cam.location
    cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()


def preparar_cena(bpy, amostras=48):
    """Luz de estúdio simples, chão e câmera. Devolve (câmera, objetos criados)."""
    import bmesh
    cena = bpy.context.scene
    cena.render.engine = "CYCLES"
    cena.cycles.device = "CPU"
    # FIOS=4 (posto por py.sh) limita o Cycles: sem isso ele ocupa todos os núcleos da máquina
    fios = int(os.environ.get("FIOS", "0") or 0)
    if fios > 0:
        cena.render.threads_mode = "FIXED"
        cena.render.threads = fios
    cena.cycles.samples = amostras
    cena.cycles.use_denoising = True
    cena.cycles.max_bounces = 4
    cena.cycles.transparent_max_bounces = 16
    cena.render.film_transparent = False
    cena.view_settings.view_transform = "Standard"
    mundo = bpy.data.worlds.new("mundo_foto")
    mundo.use_nodes = True
    bg = mundo.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.55, 0.58, 0.62, 1)
    bg.inputs[1].default_value = 0.9
    cena.world = mundo
    extras = []
    for nome, energia, rot, cor in (("sol_foto", 3.0, (math.radians(55), 0, math.radians(35)), (1, 0.96, 0.9)),
                                    ("contra_foto", 1.0, (math.radians(60), 0, math.radians(200)), (0.8, 0.85, 1))):
        luz = bpy.data.lights.new(nome, "SUN")
        luz.energy = energia
        luz.color = cor
        luz.angle = math.radians(8)
        o = bpy.data.objects.new(nome, luz)
        o.rotation_euler = rot
        cena.collection.objects.link(o)
        extras.append(o)
    # chão claro para a sombra dar noção de apoio
    me = bpy.data.meshes.new("chao_foto")
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=30)
    bm.to_mesh(me)
    bm.free()
    chao = bpy.data.objects.new("chao_foto", me)
    cena.collection.objects.link(chao)
    mat = bpy.data.materials.new("chao_foto")
    mat.use_nodes = True
    mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.5, 0.5, 0.52, 1)
    me.materials.append(mat)
    cam_d = bpy.data.cameras.new("cam_foto")
    cam = bpy.data.objects.new("cam_foto", cam_d)
    cena.collection.objects.link(cam)
    cena.camera = cam
    extras += [chao, cam]
    return cam, extras


def fotografar(bpy, objs, destino, amostras=48, altura_px=900, frente=-1.0, limpar=True, z_olhos=None, so_corpo=False):
    """Renderiza [corpo 3/4 | rosto] em destino.

    `frente` = sinal do eixo Y do Blender para onde o rosto aponta (-1: rosto para -Y, o padrão do MPFB
    e também o de um glTF que olha para +Z depois de importado).
    """
    from PIL import Image
    from mathutils import Vector
    mn, mx = _limites(objs)
    centro = (mn + mx) / 2
    alt = mx.z - mn.z
    cam, extras = preparar_cena(bpy, amostras)
    cena = bpy.context.scene
    partes = []
    # 1) corpo inteiro, 3/4 de frente
    cena.render.resolution_x = int(altura_px * 0.66)
    cena.render.resolution_y = altura_px
    cam.data.lens = 70
    dist = alt * 2.35          # campo vertical de ~29 graus: a pessoa ocupa ~85% da altura
    ang = math.radians(28)
    cam.location = Vector((math.sin(ang) * dist, frente * math.cos(ang) * dist, mn.z + alt * 0.58))
    _mirar(cam, Vector((centro.x, centro.y, mn.z + alt * 0.5)))
    cena.render.filepath = destino + ".corpo.png"
    bpy.ops.render.render(write_still=True)
    partes.append(cena.render.filepath)
    if not so_corpo:
        # 2) close do rosto (olhos a ~7,5% da altura abaixo do topo)
        cena.render.resolution_x = int(altura_px * 0.75)
        cena.render.resolution_y = altura_px
        cam.data.lens = 100
        zo = mx.z - 0.13 if z_olhos is None else z_olhos
        ang = math.radians(18)
        dist = 1.25            # metros: enquadra uns 45 cm de altura (cabeça, chapéu e gola)
        cam.location = Vector((math.sin(ang) * dist, frente * math.cos(ang) * dist, zo + 0.03))
        _mirar(cam, Vector((centro.x, centro.y + frente * 0.03, zo - 0.01)))
        cena.render.filepath = destino + ".rosto.png"
        bpy.ops.render.render(write_still=True)
        partes.append(cena.render.filepath)
    ims = [Image.open(p).convert("RGB") for p in partes]
    folha = Image.new("RGB", (sum(i.width for i in ims), altura_px))
    x = 0
    for i in ims:
        folha.paste(i, (x, 0))
        x += i.width
    folha.save(destino)
    for p in partes:
        os.remove(p)
    if limpar:
        for o in extras:
            bpy.data.objects.remove(o, do_unlink=True)
    return destino


if __name__ == "__main__":
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import ambiente
    bpy = ambiente.iniciar()
    origem, destino = sys.argv[1], sys.argv[2]
    amostras = int(sys.argv[3]) if len(sys.argv) > 3 else 48
    if origem.endswith(".blend"):
        bpy.ops.wm.open_mainfile(filepath=origem)
    else:
        ambiente.cena_vazia()
        bpy.ops.import_scene.gltf(filepath=origem)
    # o importador de glTF cria uma "Icosphere" escondida para desenhar ossos: só contam as malhas com pele
    objs = [o for o in bpy.data.objects if o.type == "MESH" and (o.find_armature() or origem.endswith(".blend"))]
    fotografar(bpy, objs, destino, amostras)
    print("foto", destino)
