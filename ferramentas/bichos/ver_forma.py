"""Prévia em barro da forma de uma ficha (antes de reduzir, pintar e armar).

Uso: python -I ver_forma.py <nome> <destino.jpg> [vistas] [amostras]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ambiente  # noqa: E402

if __name__ == "__main__":
    nome, destino = sys.argv[1], sys.argv[2]
    vistas = sys.argv[3].split(",") if len(sys.argv) > 3 else ["perfil", "frente", "cima", "34f", "34t", "cabeca"]
    amostras = int(sys.argv[4]) if len(sys.argv) > 4 else 12
    bpy = ambiente.iniciar()
    import bicho
    import cena
    import fazer
    ficha = bicho.ficha_de(nome)
    f = ficha.forma(bpy)
    V, Q = f.malha()
    print("malha %d vértices, %d quads" % (len(V), len(Q)))
    print("caixa: x %.4f..%.4f  y %.4f..%.4f  z %.4f..%.4f" % (V[:, 0].min(), V[:, 0].max(), V[:, 1].min(),
                                                              V[:, 1].max(), V[:, 2].min(), V[:, 2].max()))
    ambiente.cena_vazia()
    o = cena.malha_de(bpy, "forma", ambiente.para_blender(V), Q)
    o.data.materials.append(cena.material_simples(bpy, "barro", (0.60, 0.55, 0.48), 0.65))
    fazer.previa(bpy, ficha, destino, vistas=vistas, amostras=amostras)
    print("prévia", destino)
