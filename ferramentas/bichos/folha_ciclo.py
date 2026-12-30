"""Folha de contato de um ciclo de animação: 8 quadros de perfil, tirados do .glb exportado.

Uso: python -I folha_ciclo.py <arquivo.glb> <clipe> <destino.jpg> [quadros] [amostras] [--sem-arreio]
         [--vista z,y,largura] [--de-cima] [--34] [--sem-pelo]
(--vista: centro do enquadramento e largura em metros, para bichos menores que o cavalo)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ambiente  # noqa: E402


def importar(bpy, caminho):
    bpy.ops.import_scene.gltf(filepath=caminho)
    arm = next(o for o in bpy.context.scene.objects if o.type == "ARMATURE")
    return arm


def acao_de(bpy, arm, clipe):
    for a in bpy.data.actions:
        if a.name == clipe or a.name.startswith(clipe + "_") or a.name.startswith(clipe + "."):
            return a
    raise SystemExit("clipe %s não está no arquivo (há: %s)" % (clipe, [a.name for a in bpy.data.actions]))


def usar(bpy, arm, act):
    ad = arm.animation_data or arm.animation_data_create()
    for t in ad.nla_tracks:
        t.mute = True
    ad.action = act
    if hasattr(act, "slots") and len(act.slots) and ad.action_slot is None:
        ad.action_slot = act.slots[0]


if __name__ == "__main__":
    caminho, clipe, destino = sys.argv[1], sys.argv[2], sys.argv[3]
    resto, vista, pula = [], (0.15, 0.98, 2.75), False
    for i_, a_ in enumerate(sys.argv[4:]):
        if pula:
            pula = False
        elif a_ == "--vista":
            vista = tuple(float(v) for v in sys.argv[5 + i_].split(","))
            pula = True
        elif not a_.startswith("--"):
            resto.append(a_)
    vz, vy, vl = vista
    n = int(resto[0]) if resto else 8
    amostras = int(resto[1]) if len(resto) > 1 else 10
    bpy = ambiente.iniciar()
    import cena
    arm = importar(bpy, caminho)
    if "--sem-arreio" in sys.argv:
        for o in bpy.context.scene.objects:
            if o.name in ("arreio", "duga"):
                o.hide_render = True
    if "--sem-pelo" in sys.argv:              # o cão pelado mostra melhor as juntas, e a folha sai rápido
        for o in bpy.context.scene.objects:
            if o.name.startswith("pelo"):
                o.hide_render = True
    act = acao_de(bpy, arm, clipe)
    usar(bpy, arm, act)
    f0, f1 = act.frame_range
    cam, _ = cena.estudio(bpy, amostras)
    cena.sol(bpy, 60, 50)
    partes, legendas = [], []
    for k in range(n):
        f = f0 + (f1 - f0) * k / n
        bpy.context.scene.frame_set(int(f), subframe=f - int(f))
        p = "%s.%02d.png" % (destino, k)
        if "--de-cima" in sys.argv:
            cena.foto(bpy, cam, (0.0005, -vz, 12), (0, -vz, 0), p, (560, 440), orto=vl)
        elif "--34" in sys.argv:
            cena.foto(bpy, cam, (vl * 1.6, -vz - vl * 2.0, vy + vl * 0.9), (0, -vz, vy), p, (560, 440), lente=70)
        else:
            cena.foto(bpy, cam, (12, -vz, vy), (0, -vz, vy), p, (560, 440), orto=vl)
        partes.append(p)
        legendas.append("%s %d/%d  (%.2f s)" % (clipe, k, n, (f - f0) / bpy.context.scene.render.fps))
    cena.juntar(partes, destino, colunas=4, legendas=legendas)
    print("folha", destino, "quadros", f0, f1)
