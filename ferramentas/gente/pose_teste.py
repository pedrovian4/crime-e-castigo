"""Teste de pele: abre um .glb entregue, dobra alguns ossos e fotografa.
Serve para ver se os pesos exportados deformam direito (roupa acompanha, nada explode).

Uso: python -I pose_teste.py <arquivo.glb> <destino.png> [amostras]
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ambiente  # noqa: E402

bpy = ambiente.iniciar()
from mathutils import Matrix  # noqa: E402

import foto  # noqa: E402

# (osso, eixo no espaço da armadura do Blender, graus), sempre pai antes de filho.
# No Blender o personagem importado olha para -Y, com Z para cima e o lado _l em +X.
POSE = [
    ("spine_02", "X", 12),       # tronco um pouco para a frente
    ("head", "Z", 30),           # cabeça virada
    ("upperarm_l", "Y", 35),     # braço esquerdo desce para junto do corpo
    ("upperarm_r", "Y", 30),     # braço direito sobe
    ("lowerarm_r", "Z", 60),     # cotovelo direito dobra para a frente
    ("thigh_r", "X", -40),       # passo: coxa direita à frente
    ("calf_r", "X", 50),         # joelho dobrado
    ("thigh_l", "X", 15),        # perna esquerda atrás
]


def posar(arm):
    for nome, eixo, graus in POSE:
        pb = arm.pose.bones[nome]
        bpy.context.view_layer.update()
        m = pb.matrix.copy()
        c = m.to_translation()
        pb.matrix = Matrix.Translation(c) @ Matrix.Rotation(math.radians(graus), 4, eixo) @ Matrix.Translation(-c) @ m
        bpy.context.view_layer.update()


if __name__ == "__main__":
    origem, destino = sys.argv[1], sys.argv[2]
    amostras = int(sys.argv[3]) if len(sys.argv) > 3 else 24
    ambiente.cena_vazia()
    bpy.ops.import_scene.gltf(filepath=origem)
    malhas = [o for o in bpy.data.objects if o.type == "MESH" and o.find_armature()]
    posar(malhas[0].find_armature())
    foto.fotografar(bpy, malhas, destino, amostras)
    print("pose", destino)
