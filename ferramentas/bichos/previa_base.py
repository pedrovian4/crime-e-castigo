"""Prévia da forma de base (modelo achado, remalhado e deformado), em barro.

Uso: python -I previa_base.py <destino.jpg> [passo_m] [amostras] [vistas]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import ambiente  # noqa: E402

if __name__ == "__main__":
    destino = sys.argv[1]
    h = float(sys.argv[2]) if len(sys.argv) > 2 else 0.008
    amostras = int(sys.argv[3]) if len(sys.argv) > 3 else 12
    vistas = sys.argv[4].split(",") if len(sys.argv) > 4 else ["perfil", "frente", "cima", "34f", "34t", "tras"]
    bpy = ambiente.iniciar()
    import base
    import cena
    f = base.campo(bpy, h)
    V, Q = f.malha()
    print("malha %d vértices, %d quads" % (len(V), len(Q)))
    print("caixa: x %.3f..%.3f  y %.3f..%.3f  z %.3f..%.3f" % (V[:, 0].min(), V[:, 0].max(), V[:, 1].min(),
                                                              V[:, 1].max(), V[:, 2].min(), V[:, 2].max()))
    ambiente.cena_vazia()
    o = cena.malha_de(bpy, "forma", ambiente.para_blender(V), Q)
    o.data.materials.append(cena.material_simples(bpy, "barro", (0.60, 0.55, 0.48), 0.65))
    cam, _ = cena.estudio(bpy, amostras)
    partes = []
    R = (800, 600)
    for v in vistas:
        p = destino + "." + v + ".png"
        if v == "perfil":
            cena.sol(bpy, 60, 50)
            cena.foto(bpy, cam, (12, -0.2, 0.93), (0, -0.2, 0.93), p, R, orto=2.62)
        elif v == "frente":
            cena.sol(bpy, 30, 50)
            cena.foto(bpy, cam, (0, -12, 0.93), (0, 0, 0.93), p, R, orto=2.62)
        elif v == "tras":
            cena.sol(bpy, 150, 50)
            cena.foto(bpy, cam, (0, 12, 0.93), (0, 0, 0.93), p, R, orto=2.62)
        elif v == "cima":
            cena.sol(bpy, 60, 60)
            cena.foto(bpy, cam, (0, -0.2, 12), (0, -0.2, 0), p, R, orto=2.62)
            cam.rotation_euler = (0, 0, 1.5707963)
            bpy.ops.render.render(write_still=True)
        elif v == "34f":
            cena.sol(bpy, 20, 50)
            cena.foto(bpy, cam, (2.6, -3.4, 1.55), (0, -0.2, 0.90), p, R, lente=52)
        elif v == "34t":
            cena.sol(bpy, 110, 50)
            cena.foto(bpy, cam, (2.4, 3.6, 1.6), (0, 0.1, 0.88), p, R, lente=52)
        elif v == "cabeca":
            cena.sol(bpy, 30, 50)
            cena.foto(bpy, cam, (1.5, -2.6, 1.55), (0, -1.2, 1.45), p, R, lente=95)
        elif v == "cabeca_perfil":
            cena.sol(bpy, 60, 50)
            cena.foto(bpy, cam, (12, -1.2, 1.45), (0, -1.2, 1.45), p, R, orto=1.1)
        elif v == "pernas":
            cena.sol(bpy, 60, 50)
            cena.foto(bpy, cam, (12, -0.0, 0.55), (0, -0.0, 0.55), p, R, orto=2.0)
        partes.append(p)
    cena.juntar(partes, destino, colunas=3 if len(partes) > 3 else len(partes))
    print("prévia", destino)
