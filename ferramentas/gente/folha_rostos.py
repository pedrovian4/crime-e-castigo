"""Folha de prévia dos rostos vivos: cada personagem numa linha, com o rosto neutro e cada alvo de forma
a 100%, renderizado a partir do .glb exportado (não da cena de montagem).

Uso:  python -I folha_rostos.py <destino.jpg> [amostras] <nome> [nome ...]
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ambiente  # noqa: E402

bpy = ambiente.iniciar()

import numpy as np  # noqa: E402
from mathutils import Vector  # noqa: E402
from PIL import Image, ImageDraw  # noqa: E402

import foto  # noqa: E402
import rostos  # noqa: E402

LARG, ALT = 300, 380


def altura_dos_olhos(malha):
    """Altura (z) dos olhos: os vértices do material <nome>_rosto são olhos, cílios e sobrancelhas
    (e dentes, mais abaixo); o quartil de cima cai na linha dos olhos."""
    me = malha.data
    i_rosto = next((i for i, s in enumerate(malha.material_slots) if s.material and s.material.name.endswith("_rosto")), None)
    zs, ys, xs = [], [], []
    for pol in me.polygons:
        if pol.material_index == i_rosto:
            for vi in pol.vertices:
                c = malha.matrix_world @ me.vertices[vi].co
                zs.append(c.z)
                ys.append(c.y)
                xs.append(c.x)
    if not zs:
        mx = max((malha.matrix_world @ v.co).z for v in me.vertices)
        return Vector((0, 0, mx - 0.13))
    z = float(np.percentile(zs, 70))
    return Vector((float(np.mean(xs)), float(np.percentile(ys, 20)), z))


def imitar_o_jogo(malha):
    """O jogo não desenha o verso das faces dos materiais de face simples (pele, roupa lisa); o Cycles
    desenha. Aqui o verso desses materiais fica transparente, para a folha mostrar o que o jogo mostra:
    se a boca aberta deixasse ver através da cabeça, apareceria."""
    n = 0
    for vaga in malha.material_slots:
        mat = vaga.material
        if not mat or not mat.use_backface_culling or not mat.use_nodes:
            continue
        nt = mat.node_tree
        saida = next((x for x in nt.nodes if x.type == "OUTPUT_MATERIAL" and x.is_active_output), None)
        if not saida or not saida.inputs["Surface"].links:
            continue
        origem = saida.inputs["Surface"].links[0].from_socket
        geo = nt.nodes.new("ShaderNodeNewGeometry")
        vazio = nt.nodes.new("ShaderNodeBsdfTransparent")
        mix = nt.nodes.new("ShaderNodeMixShader")
        nt.links.new(geo.outputs["Backfacing"], mix.inputs[0])
        nt.links.new(origem, mix.inputs[1])
        nt.links.new(vazio.outputs[0], mix.inputs[2])
        nt.links.new(mix.outputs[0], saida.inputs["Surface"])
        n += 1
    return n


def uma_linha(nome, amostras, pasta_tmp):
    ambiente.cena_vazia()
    bpy.ops.import_scene.gltf(filepath=os.path.join(ambiente.SAIDA, nome + ".glb"))
    malhas = [o for o in bpy.data.objects if o.type == "MESH" and o.find_armature()]
    malha = next(o for o in malhas if o.data.shape_keys)      # o rosto; o corpo vem noutra malha
    for o in malhas:
        imitar_o_jogo(o)
    chaves = malha.data.shape_keys.key_blocks if malha.data.shape_keys else {}
    faltam = [n for n in rostos.NOMES if n not in chaves]
    if faltam:
        raise RuntimeError("%s.glb não tem os alvos %s" % (nome, faltam))
    olhos = altura_dos_olhos(malha)
    cam, _extras = foto.preparar_cena(bpy, amostras)
    cena = bpy.context.scene
    cena.render.resolution_x, cena.render.resolution_y = LARG, ALT
    cam.data.lens = 100
    ang = math.radians(14)
    dist = 0.86
    cam.location = Vector((olhos.x + math.sin(ang) * dist, olhos.y - math.cos(ang) * dist, olhos.z - 0.015))
    d = Vector((olhos.x, olhos.y + 0.02, olhos.z - 0.045)) - cam.location
    cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    ims = []
    for expr in ("neutro",) + rostos.NOMES:
        for k in rostos.NOMES:
            chaves[k].value = 1.0 if k == expr else 0.0
        cena.render.filepath = os.path.join(pasta_tmp, "%s_%s.png" % (nome, expr))
        bpy.ops.render.render(write_still=True)
        ims.append(Image.open(cena.render.filepath).convert("RGB"))
    return ims


def main():
    args = sys.argv[1:]
    destino = args[0]
    amostras = 24
    if len(args) > 1 and args[1].isdigit():
        amostras = int(args[1])
        nomes = args[2:]
    else:
        nomes = args[1:]
    pasta_tmp = os.path.join(ambiente.TRABALHO, "rostos")
    os.makedirs(pasta_tmp, exist_ok=True)
    colunas = ("neutro",) + rostos.NOMES
    folha = Image.new("RGB", (LARG * len(colunas), (ALT + 24) * len(nomes)), (25, 25, 28))
    des = ImageDraw.Draw(folha)
    for i, nome in enumerate(nomes):
        for j, im in enumerate(uma_linha(nome, amostras, pasta_tmp)):
            folha.paste(im, (j * LARG, i * (ALT + 24)))
            des.text((j * LARG + 6, i * (ALT + 24) + ALT + 5), "%s: %s%s" % (nome, colunas[j], "" if j == 0 else " 100%"),
                     fill=(255, 230, 150))
        print("rostos de", nome, flush=True)
    os.makedirs(os.path.dirname(destino), exist_ok=True)
    folha.save(destino, quality=90)
    print(destino, folha.size)


if __name__ == "__main__":
    main()
