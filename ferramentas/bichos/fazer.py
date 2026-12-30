"""Monta um bicho a partir da ficha dele (ficha_<nome>.py): forma -> malha de jogo -> UV -> texturas ->
esqueleto e pele -> clipes -> .glb.

Uso: python -I fazer.py <nome> <perto|longe> [--previa destino.jpg [vistas]] [--sem-animacao]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import ambiente  # noqa: E402
import animar  # noqa: E402
import bicho  # noqa: E402
import cena  # noqa: E402
import esqueleto  # noqa: E402
import montar  # noqa: E402


def previa(bpy, ficha, destino, vistas=("perfil", "34f", "cabeca", "34t"), amostras=24, res=(800, 600)):
    """Fotos de estúdio da cena de trabalho. A ficha dá VISTA: dict(alto=altura total, meio=z do meio,
    cabeca=(y, z) da cabeça)."""
    v = ficha.VISTA
    s = v["alto"] / 1.75                      # o enquadramento do cavalo, encolhido
    zc, yc = v.get("meio", 0.0), 0.53 * v["alto"]
    cam, _ = cena.estudio(bpy, amostras)
    partes = []
    for nome in vistas:
        p = destino + "." + nome + ".png"
        if nome == "perfil":
            cena.sol(bpy, 60, 50)
            cena.foto(bpy, cam, (12, -zc, yc), (0, -zc, yc), p, res, orto=v.get("largo", 2.62 * s))
        elif nome == "34f":
            cena.sol(bpy, 20, 50)
            cena.foto(bpy, cam, (2.6 * s, -zc - 3.3 * s, 1.55 * s), (0, -zc, 0.90 * s), p, res, lente=52)
        elif nome == "34t":
            cena.sol(bpy, 110, 50)
            cena.foto(bpy, cam, (2.4 * s, -zc + 3.6 * s, 1.6 * s), (0, -zc + 0.1 * s, 0.88 * s), p, res, lente=52)
        elif nome == "cabeca":
            cy, cz = v["cabeca"]
            cena.sol(bpy, 30, 50)
            cena.foto(bpy, cam, (1.3 * s, -cz - 1.3 * s, cy + 0.15 * s), (0, -cz, cy), p, res, lente=95)
        elif nome == "frente":
            cena.sol(bpy, 30, 50)
            cena.foto(bpy, cam, (0, -12, yc), (0, 0, yc), p, res, orto=v.get("largo", 2.62 * s))
        elif nome == "cima":
            cena.sol(bpy, 60, 50)
            cena.foto(bpy, cam, (0.001, -zc, 12), (0, -zc, 0), p, res, orto=v.get("largo", 2.62 * s))
        partes.append(p)
    cena.juntar(partes, destino, colunas=2 if len(partes) > 3 else len(partes))


def posar(bpy, arm, clipe=None, quadro=0):
    """Pose de repouso (clipe None) ou um quadro de um clipe, para as fotos da cena de trabalho."""
    ad = arm.animation_data
    if ad is not None:
        for t in ad.nla_tracks:
            t.mute = True
        ad.action = None
    for pb in arm.pose.bones:
        pb.location = (0, 0, 0)
        pb.rotation_quaternion = (1, 0, 0, 0)
        pb.scale = (1, 1, 1)
    if clipe:
        act = bpy.data.actions[clipe]
        ad.action = act
        if hasattr(act, "slots") and len(act.slots) and ad.action_slot is None:
            ad.action_slot = act.slots[0]
    bpy.context.scene.frame_set(int(quadro))
    bpy.context.view_layer.update()


def main():
    args = sys.argv[1:]
    nome, nivel = args[0], args[1]
    ficha = bicho.ficha_de(nome)
    cfg = ficha.NIVEIS[nivel]
    bpy = ambiente.iniciar()
    forma = ficha.forma(bpy)
    ambiente.cena_vazia()
    o = bicho.corpo(bpy, ficha, nivel, forma)
    tabela = bicho.dois_lados(ficha.tabela())
    arm = esqueleto.criar(bpy, tabela=tabela)
    vol = ficha.volumes()
    bicho.pele(bpy, o, arm, ficha, tabela, vol, passos=getattr(ficha, "PASSOS_PELE", 2))
    extras = ficha.extras(bpy, o, arm, nivel, tabela, vol) if hasattr(ficha, "extras") else []
    for x in [o] + extras:
        print("%s: %d triângulos" % (x.name, sum(len(p.vertices) - 2 for p in x.data.polygons)))
        if x.data.validate(verbose=True):
            print("AVISO: a malha %s precisou de conserto" % x.name)
    destino = os.path.join(ambiente.SAIDA, "%s%s.glb" % (ficha.NOME, cfg["sufixo"]))
    com_anim = "--sem-animacao" not in args
    if com_anim:
        animar.configurar(tabela, ficha.CLIPES, getattr(ficha, "pose", None), fps=getattr(ficha, "FPS", None))
        animar.relatorio()
        animar.aplicar(bpy, arm)
    montar.exportar(bpy, [arm, o] + extras, destino, cfg["normal"], animacoes=com_anim, credito=ficha.CREDITO,
                    face_dupla=getattr(ficha, "FACE_DUPLA", False), cor_de_vertice=getattr(ficha, "COR_DE_VERTICE", False))
    print("exportado", destino, "%.2f MB" % (os.path.getsize(destino) / 1e6))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(ambiente.TRABALHO, "%s_%s.blend" % (ficha.NOME, nivel)))
    if "--previa" in args:
        arm.hide_render = True
        if hasattr(ficha, "preparar_previa"):
            ficha.preparar_previa(bpy)
        posar(bpy, arm, *getattr(ficha, "PREVIA", (None, 0)))
        i = args.index("--previa")
        vistas = args[i + 2].split(",") if len(args) > i + 2 and not args[i + 2].startswith("--") else ("perfil", "34f", "cabeca", "34t")
        previa(bpy, ficha, args[i + 1], vistas=vistas)


if __name__ == "__main__":
    main()
