"""Ambiente comum dos scripts de bichos: caminhos e o bpy como módulo.

Todo script começa com:

    import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import ambiente

(os scripts rodam com `python -I`, que não põe a pasta do script no sys.path).

O Blender guarda configuração em ~/.config/blender; aqui isso é desviado para
dados-bichos/blender-user (variável BLENDER_USER_RESOURCES), para não sujar a máquina.
"""
import os

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
DADOS = os.path.join(RAIZ, "dados-bichos")
TRABALHO = os.path.join(DADOS, "trabalho")
# BICHOS_SAIDA desvia a saída dos .glb (para refazer e comparar sem tocar em assets/)
SAIDA = os.environ.get("BICHOS_SAIDA") or os.path.join(RAIZ, "assets", "bichos")
FOTOS = os.path.join(RAIZ, "fotos", "bichos")
USUARIO_BLENDER = os.path.join(DADOS, "blender-user")


def iniciar():
    """Devolve o módulo bpy, com a cena vazia e sem acesso à rede."""
    os.environ["BLENDER_USER_RESOURCES"] = USUARIO_BLENDER
    for p in (USUARIO_BLENDER, TRABALHO, SAIDA, FOTOS):
        os.makedirs(p, exist_ok=True)
    import bpy
    bpy.context.preferences.system.use_online_access = False
    bpy.context.preferences.filepaths.use_scripts_auto_execute = False
    cena_vazia()
    return bpy


def cena_vazia():
    import bpy
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for bloco in (bpy.data.meshes, bpy.data.armatures, bpy.data.materials, bpy.data.images,
                  bpy.data.cameras, bpy.data.lights, bpy.data.node_groups, bpy.data.actions,
                  bpy.data.curves, bpy.data.textures, bpy.data.worlds):
        for d in list(bloco):
            try:
                bloco.remove(d)
            except Exception:
                pass


def para_blender(p):
    """glTF (x esquerda, y cima, z frente) -> Blender (x, -z, y). Aceita vetor ou matriz Nx3."""
    import numpy as np
    p = np.asarray(p, dtype=np.float64)
    if p.ndim == 1:
        return np.array([p[0], -p[2], p[1]])
    return np.stack([p[:, 0], -p[:, 2], p[:, 1]], axis=1)
