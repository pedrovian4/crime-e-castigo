"""Teste de pele: abre um .glb entregue, dobra alguns ossos e fotografa de perfil e de três quartos.

Uso: python -I pose_teste.py <arquivo.glb> <destino.jpg> [amostras]
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ambiente  # noqa: E402

bpy = ambiente.iniciar()
from mathutils import Matrix  # noqa: E402

import cena  # noqa: E402

# (osso, graus em torno do eixo X, que é o eixo lateral), sempre pai antes de filho.
# Mesmo sentido do LEIA.md: positivo leva para trás a ponta de um osso que aponta para baixo.
POSE = [
    ("pescoco1", 20),        # pescoço desce
    ("pescoco2", 12),
    ("cabeca", -20),         # focinho para a frente
    ("escapula_l", -5),
    ("braco_l", -14),        # cotovelo esquerdo à frente
    ("antebraco_l", -30),    # cotovelo flexiona
    ("canela_d_l", 85),      # joelho dobrado
    ("quartela_d_l", 40),    # boleto flexiona
    ("coxa_r", -12),         # soldra direita à frente
    ("perna_r", 34),         # soldra flexiona
    ("canela_t_r", -52),     # jarrete flexiona
    ("quartela_t_r", 35),
    ("cauda1", 14),          # cauda levanta
    ("cauda2", 22),
    ("cauda3", 16),
]


def posar(arm, pose):
    for nome, graus in pose:
        pb = arm.pose.bones[nome]
        bpy.context.view_layer.update()
        m = pb.matrix.copy()
        c = m.to_translation()
        pb.matrix = Matrix.Translation(c) @ Matrix.Rotation(math.radians(graus), 4, "X") @ Matrix.Translation(-c) @ m
        bpy.context.view_layer.update()


if __name__ == "__main__":
    origem, destino = sys.argv[1], sys.argv[2]
    amostras = int(sys.argv[3]) if len(sys.argv) > 3 else 20
    bpy.ops.import_scene.gltf(filepath=origem)
    arm = [o for o in bpy.data.objects if o.type == "ARMATURE"][0]
    import previas
    previas.repouso([arm])          # desliga o clipe que o importador deixa ligado
    posar(arm, POSE)
    cam, _ = cena.estudio(bpy, amostras)
    R = (800, 600)
    a = destino + ".a.png"
    b = destino + ".b.png"
    c = destino + ".c.png"
    cena.sol(bpy, 60, 50)
    cena.foto(bpy, cam, (12, -0.2, 1.02), (0, -0.2, 1.02), a, R, orto=2.9)
    cena.sol(bpy, 20, 50)
    cena.foto(bpy, cam, (2.6, -3.4, 1.55), (0, -0.2, 0.90), b, R, lente=52)
    cena.sol(bpy, 250, 50)
    cena.foto(bpy, cam, (-2.6, 3.4, 1.3), (0, 0.2, 0.80), c, R, lente=52)
    cena.juntar([a, b, c], destino)
    print("pose", destino)
