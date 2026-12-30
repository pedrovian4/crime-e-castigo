"""Prévias finais, tiradas dos .glb entregues (não da cena de trabalho): fotos/bichos/folha.jpg.

Uso: python -I previas.py [amostras]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ambiente  # noqa: E402

BAIO = (0.46, 0.25, 0.13)
CRINA_PRETA = (0.07, 0.06, 0.055)


def repouso(objetos):
    """O importador deixa o primeiro clipe ligado. Aqui queremos a pose de repouso do arquivo."""
    for o in objetos:
        if o.type == "ARMATURE":
            o.animation_data_clear()
            for pb in o.pose.bones:
                pb.location = (0, 0, 0)
                pb.rotation_quaternion = (1, 0, 0, 0)
                pb.rotation_euler = (0, 0, 0)
                pb.scale = (1, 1, 1)


def importar(bpy, caminho, sufixo, desloca_y=0.0):
    antes = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=caminho)
    novos = [o for o in bpy.data.objects if o not in antes]
    repouso(novos)
    for o in novos:
        o.name = o.name.split(".")[0] + sufixo
        if o.parent is None:
            o.location.y += desloca_y
    return novos


def tingir(bpy, objetos, cores):
    """Multiplica a cor de base dos materiais (como o jogo faz). cores: nome do material -> (r, g, b) ou None."""
    feitos = set()
    for o in objetos:
        if o.type != "MESH":
            continue
        for m in o.data.materials:
            base = m.name.split(".")[0]
            if m.name in feitos or base not in cores:
                continue
            feitos.add(m.name)
            nt = m.node_tree
            b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
            ent = b.inputs["Base Color"]
            velho = nt.nodes.get("tinta")
            if velho is not None:
                origem = velho.inputs[6].links[0].from_socket
                nt.links.new(origem, ent)
                nt.nodes.remove(velho)
            if cores[base] is None or not ent.links:
                continue
            origem = ent.links[0].from_socket
            mx = nt.nodes.new("ShaderNodeMix")
            mx.name = "tinta"
            mx.data_type = "RGBA"
            mx.blend_type = "MULTIPLY"
            mx.inputs[0].default_value = 1.0
            mx.inputs[7].default_value = (*cores[base], 1.0)
            nt.links.new(origem, mx.inputs[6])
            nt.links.new(mx.outputs[2], ent)


if __name__ == "__main__":
    amostras = int(sys.argv[1]) if len(sys.argv) > 1 else 24
    bpy = ambiente.iniciar()
    import cena
    os.makedirs(ambiente.FOTOS, exist_ok=True)
    perto = importar(bpy, os.path.join(ambiente.SAIDA, "cavalo.glb"), "")
    cam, _ = cena.estudio(bpy, amostras)
    R = (900, 680)
    t = os.path.join(ambiente.FOTOS, "folha")
    partes, leg = [], []

    def arreio(mostra, objs=perto):
        for o in objs:
            if o.name.split(".")[0].split("_longe")[0] in ("arreio", "duga"):
                o.hide_render = not mostra

    def tira(nome, legenda, *a, **k):
        p = "%s.%s.png" % (t, nome)
        cena.foto(bpy, cam, *a, p, R, **k)
        partes.append(p)
        leg.append(legenda)

    arreio(True)
    cena.sol(bpy, 60, 50)
    tira("perfil", "perto, pose de repouso, como sai do arquivo (pelagem neutra), com arreio e duga", (12, -0.2, 1.02), (0, -0.2, 1.02), orto=2.9)
    cena.sol(bpy, 20, 50)
    tira("34f", "perto, tres quartos de frente", (2.7, -3.6, 1.6), (0, -0.25, 0.98), lente=50)
    arreio(False)
    cena.sol(bpy, 30, 50)
    tira("cabeca", "perto, cabeca (sem arreio)", (1.25, -2.65, 1.55), (0, -1.28, 1.40), lente=72)
    tingir(bpy, perto, {"pelagem": BAIO, "crina": CRINA_PRETA})
    cena.sol(bpy, 60, 50)
    tira("baio", "perto, pelagem multiplicada por (0.46, 0.25, 0.13) e crina por preto, sem arreio", (12, -0.2, 0.93), (0, -0.2, 0.93), orto=2.62)
    cena.sol(bpy, 110, 50)
    arreio(True)
    tira("34t", "perto, tres quartos de tras, tingido, com arreio", (2.5, 3.8, 1.7), (0, 0.1, 0.95), lente=50)
    longe = importar(bpy, os.path.join(ambiente.SAIDA, "cavalo_longe.glb"), "_longe", desloca_y=-2.7)
    tingir(bpy, longe, {"pelagem": BAIO})
    cena.sol(bpy, 60, 50)
    tira("lado", "longe (esquerda) ao lado de perto (direita), os dois tingidos", (14, -1.35, 1.05), (0, -1.35, 1.05), orto=5.6)
    cena.juntar(partes, t + ".jpg", colunas=3, legendas=leg)
    # como se vê a 15 e a 30 m (campo de visão de jogo, 1280 px de largura): recortes ampliados 2x
    from PIL import Image
    dist = []
    for d in (15.0, 30.0):
        p = "%s.d%d.png" % (t, int(d))
        cena.sol(bpy, 40, 50)
        cena.foto(bpy, cam, (d * 0.78, -1.35 - d * 0.62, 1.6), (0, -1.35, 0.95), p, (1280, 720), lente=18)
        im = Image.open(p).convert("RGB")
        w = int(1280 * 7.5 / d)
        h = int(w * 0.45)
        im = im.crop((640 - w // 2, 360 - h // 2 - 10, 640 + w // 2, 360 + h // 2 - 10)).resize((900, int(900 * 0.45)), Image.LANCZOS)
        im.save(p)
        dist.append(p)
    cena.juntar(dist, os.path.join(ambiente.FOTOS, "distancia.jpg"), colunas=2,
                legendas=["a 15 m: longe (esq.) e perto (dir.), recorte de um quadro de 1280 px", "a 30 m, mesmo quadro"])
    print("prévias em", ambiente.FOTOS)
