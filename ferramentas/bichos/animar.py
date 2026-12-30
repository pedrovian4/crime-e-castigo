"""Ciclos de animação do cavalo: andar (passo), trote e parado. Cinemática feita aqui, no plano sagital.

Cada casco tem uma trajetória (apoio: anda para trás a velocidade constante, colado ao chão; balanço:
volta para a frente levantado). Daí sai a posição do boleto, e uma cinemática inversa simples resolve o
resto da perna: na dianteira o cotovelo fecha o triângulo (o joelho só dobra no balanço); na traseira
soldra e jarrete dobram juntos (aparelho recíproco). O tronco sobe e desce um pouco e a raiz não sai
do lugar.

Números complexos: c = z + i*y (z para a frente, y para cima). Multiplicar por exp(i*b) gira a ponta
de um osso que aponta para baixo para a frente. No osso, isso é uma rotação de -b em torno do X local
(que é o X do mundo em todos os ossos do eixo e das pernas).
"""
import cmath
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import esqueleto  # noqa: E402

FPS = 30

CLIPES = {
    # passada (m por ciclo), duração (s), fração de apoio, apoio dianteiro e traseiro (m à frente e atrás do repouso)
    "andar": dict(passada=1.50, quadros=33, apoio=0.62, diant=(0.44, -0.49), tras=(0.55, -0.38),
                  fases=dict(tras_l=0.0, diant_l=0.25, tras_r=0.5, diant_r=0.75),
                  levanta=(0.065, 0.075), joelho=56.0, afunda=7.0, sobe=0.014, agacha=-0.026, pescoco=2.6),
    "trote": dict(passada=2.20, quadros=21, apoio=0.40, diant=(0.42, -0.46), tras=(0.52, -0.36),
                  fases=dict(tras_l=0.0, diant_r=0.0, tras_r=0.5, diant_l=0.5),
                  levanta=(0.095, 0.110), joelho=66.0, afunda=12.0, sobe=-0.022, agacha=-0.050, pescoco=0.9),
    "parado": dict(quadros=240),
}


def _rest():
    r = {}
    for nome, _pai, a, b in esqueleto.completa():
        r[nome] = (complex(a[2], a[1]), complex(b[2], b[1]))
    return r


R = _rest()


def rot(v, b):
    return v * cmath.exp(1j * b)


def ang(v):
    return cmath.phase(v)


def dif(a, b):
    """a - b reduzido a (-pi, pi]."""
    d = (a - b + math.pi) % (2 * math.pi) - math.pi
    return d


def suave(u):
    u = min(max(u, 0.0), 1.0)
    return u * u * (3 - 2 * u)


def chaves(pts, u):
    """Interpolação cúbica (Catmull-Rom com tangentes limitadas) por pontos (u, valor), u em 0..1."""
    us = [p[0] for p in pts]
    vs = [p[1] for p in pts]
    if u <= us[0]:
        return vs[0]
    if u >= us[-1]:
        return vs[-1]
    i = max(k for k in range(len(us) - 1) if us[k] <= u)
    h = us[i + 1] - us[i]
    t = (u - us[i]) / h

    def m(k):
        if k <= 0 or k >= len(us) - 1:
            return 0.0
        return (vs[k + 1] - vs[k - 1]) / (us[k + 1] - us[k - 1])

    m0, m1 = m(i) * h, m(i + 1) * h
    return ((2 * t ** 3 - 3 * t ** 2 + 1) * vs[i] + (t ** 3 - 2 * t ** 2 + t) * m0
            + (-2 * t ** 3 + 3 * t ** 2) * vs[i + 1] + (t ** 3 - t ** 2) * m1)


# ---------------------------------------------------------------------------------------------
# Trajetória de um casco
# ---------------------------------------------------------------------------------------------
def casco(u, apoio, frente, tras, levanta, afunda, tras_perna):
    """u: fase desde o pouso (0..1). Devolve (dz da pinça, y da pinça, inclinação do casco, da quartela),
    ângulos em radianos no sentido do X local (positivo: talão sobe, ponta do osso vai para trás)."""
    g = math.radians
    psi_sai = g(34.0)
    psi_max = g(62.0 if tras_perna else 70.0)
    if u < apoio:
        us = u / apoio
        dz = frente + (tras - frente) * us
        y = 0.0
        q = suave((us - 0.80) / 0.20)              # o talão sai do chão no fim do apoio
        psi = psi_sai * q
        carga = math.sin(math.pi * min(us / 0.85, 1.0)) ** 0.8
        quart = -g(afunda) * carga * (1 - q) + 0.55 * psi
        return dz, y, psi, quart, 1.0
    uw = (u - apoio) / (1.0 - apoio)
    m = -(1.0 - apoio) / apoio                     # continuidade de velocidade com o apoio
    t = uw
    gz = (t ** 3 - 2 * t ** 2 + t) * m + (-2 * t ** 3 + 3 * t ** 2) + (t ** 3 - t ** 2) * m
    dz = tras + (frente - tras) * gz
    y = levanta * math.sin(math.pi * uw ** 0.9) ** 1.15
    psi = chaves([(0, psi_sai), (0.24, psi_max), (0.62, g(14)), (0.86, g(-7)), (1, 0)], uw)
    quart = chaves([(0, 0.55 * psi_sai), (0.24, 0.72 * psi_max), (0.62, g(10)), (0.86, g(-3)), (1, 0)], uw)
    return dz, y, psi, quart, 0.0


# ---------------------------------------------------------------------------------------------
# Cinemática inversa das pernas
# ---------------------------------------------------------------------------------------------
def _pe(lado, sufixo, T, psi, quart):
    """Da pinça T (complexo) e dos ângulos do casco e da quartela, o boleto."""
    c0, p0 = R["casco_%s_%s" % (sufixo, lado)]
    q0, _ = R["quartela_%s_%s" % (sufixo, lado)]
    C = T - rot(p0 - c0, -psi)
    F = C - rot(c0 - q0, -quart)
    return F


def dianteira(lado, tronco, T, psi, quart, dobra_joelho):
    """Ângulos (b, sentido complexo) de cada osso da perna dianteira, no mundo. tronco: função ponto -> ponto."""
    e0, s0 = R["escapula_" + lado]
    h0, c0 = R["braco_" + lado]
    a0, j0 = R["antebraco_" + lado]
    k0, f0 = R["canela_d_" + lado]
    b_tr = tronco("ang")
    F = _pe(lado, "d", T, psi, quart)
    E = tronco(e0)
    Frep = f0
    # a escápula acompanha parte do balanço do membro
    b_sc = b_tr + max(-0.20, min(0.20, 0.42 * dif(ang(F - E), ang(Frep - e0) + b_tr)))
    S = E + rot(s0 - e0, b_sc)
    umero = c0 - h0
    haste0 = (j0 - a0) + rot(f0 - k0, -dobra_joelho)        # antebraço + canela (dobrada para trás)
    L1, L2 = abs(umero), abs(haste0)
    d_real = abs(F - S)
    d = min(max(d_real, abs(L1 - L2) + 1e-4), (L1 + L2) * 0.9995)
    falta = max(0.0, d_real - (L1 + L2) * 0.9995)
    ca = (L1 * L1 + d * d - L2 * L2) / (2 * L1 * d)
    a = math.acos(max(-1.0, min(1.0, ca)))
    cot = S + L1 * cmath.exp(1j * (ang(F - S) - a))          # o cotovelo fica atrás da linha ombro-boleto
    b_um = dif(ang(cot - S), ang(umero))
    alvo = (S + (F - S) * (d / d_real) if d_real > 1e-9 else F) - cot
    b_ha = dif(ang(alvo), ang(haste0))
    return {"escapula": b_sc, "braco": b_um, "antebraco": b_ha, "canela_d": b_ha - dobra_joelho,
            "quartela_d": -quart, "casco_d": -psi}, falta


def traseira(lado, tronco, T, psi, quart, rho=1.0):
    h0, s0 = R["coxa_" + lado]
    t0, j0 = R["perna_" + lado]
    k0, f0 = R["canela_t_" + lado]
    fe, ti, ca = s0 - h0, j0 - t0, f0 - k0
    F = _pe(lado, "t", T, psi, quart)
    H = tronco(h0)

    def cadeia(s):
        return fe + rot(ti, -s) + rot(ca, -s + rho * s)

    d_real = abs(F - H)
    lo, hi = math.radians(-16.0), math.radians(95.0)
    dmax, dmin = abs(cadeia(lo)), abs(cadeia(hi))
    d = min(max(d_real, dmin), dmax)
    falta = max(0.0, d_real - dmax)
    for _ in range(40):
        mid = 0.5 * (lo + hi)
        if abs(cadeia(mid)) > d:
            lo = mid
        else:
            hi = mid
    s = 0.5 * (lo + hi)
    th = dif(ang(F - H), ang(cadeia(s)))
    return {"coxa": th, "perna": th - s, "canela_t": th - s + rho * s, "quartela_t": -quart, "casco_t": -psi}, falta


# ---------------------------------------------------------------------------------------------
# Poses
# ---------------------------------------------------------------------------------------------
PAIS = {n: p for n, p, _a, _b in esqueleto.completa()}


def _tronco(dy_b, b_tr):
    B = R["bacia"][0]

    def f(p):
        if isinstance(p, str):
            return b_tr
        return B + rot(p - B, b_tr) + 1j * dy_b
    return f


def _locais(mundo, extras=None, loc_bacia=0.0):
    """mundo: osso -> ângulo b no mundo (os que faltam herdam do pai). Devolve osso -> dict(rx=..., ...)."""
    def b_mundo(n):
        if n in mundo:
            return mundo[n]
        p = PAIS[n]
        return b_mundo(p) if p else 0.0

    pose = {}
    for n in PAIS:
        p = PAIS[n]
        bl = b_mundo(n) - (b_mundo(p) if p else 0.0)
        pose[n] = dict(rx=-bl)
    pose["bacia"]["dy"] = loc_bacia
    for n, d in (extras or {}).items():
        pose[n].update(d)
    return pose


def locomocao(nome, t):
    """Pose do ciclo `nome` na fase t (0..1). Devolve (pose, diagnóstico)."""
    c = CLIPES[nome]
    ap = c["apoio"]
    g = math.radians
    # tronco: cada ponta sobe e desce duas vezes por ciclo
    def onda(fase_meio):
        return math.cos(4 * math.pi * (t - fase_meio))

    meio_d = c["fases"]["diant_l"] + ap / 2
    meio_t = c["fases"]["tras_l"] + ap / 2
    dy_d = c["agacha"] + c["sobe"] * onda(meio_d)
    dy_t = c["agacha"] + c["sobe"] * onda(meio_t)
    zE, zH, zB = R["escapula_l"][0].real, R["coxa_l"][0].real, R["bacia"][0].real
    b_tr = (dy_d - dy_t) / (zE - zH)
    dy_b = dy_t - (zH - zB) * b_tr
    tronco = _tronco(dy_b, b_tr)
    mundo = {"bacia": b_tr}
    diag = {}
    for lado in ("l", "r"):
        u = (t - c["fases"]["diant_" + lado]) % 1.0
        dz, y, psi, quart, _no_chao = casco(u, ap, c["diant"][0], c["diant"][1], c["levanta"][0], c["afunda"], False)
        uw = max(0.0, (u - ap) / (1 - ap))
        dobra = g(c["joelho"]) * math.sin(math.pi * uw ** 0.80) ** 1.25 if u >= ap else 0.0
        T = R["casco_d_" + lado][1] + dz + 1j * y
        ang_d, falta = dianteira(lado, tronco, T, psi, quart, dobra)
        for k, v in ang_d.items():
            mundo["%s_%s" % (k, lado)] = v
        diag["diant_" + lado] = (falta, u < ap)
        u = (t - c["fases"]["tras_" + lado]) % 1.0
        dz, y, psi, quart, _no_chao = casco(u, ap, c["tras"][0], c["tras"][1], c["levanta"][1], c["afunda"], True)
        T = R["casco_t_" + lado][1] + dz + 1j * y
        ang_t, falta = traseira(lado, tronco, T, psi, quart)
        for k, v in ang_t.items():
            mundo["%s_%s" % (k, lado)] = v
        diag["tras_" + lado] = (falta, u < ap)
    # pescoço e cabeça: balanço discreto, duas vezes por ciclo; a cabeça compensa parte
    bn = g(c["pescoco"]) * math.cos(4 * math.pi * (t - meio_d) + 0.6)
    mundo["pescoco1"] = b_tr + 0.5 * bn
    mundo["pescoco2"] = b_tr + 0.8 * bn
    mundo["pescoco3"] = b_tr + 1.0 * bn
    mundo["cabeca"] = b_tr + 0.35 * bn
    for lado in ("l", "r"):
        mundo["orelha_" + lado] = mundo["cabeca"]
    # cauda: pende e balança um pouco atrasada
    for i, k in enumerate(("cauda1", "cauda2", "cauda3")):
        mundo[k] = b_tr + g(1.6 + 1.2 * i) * math.cos(4 * math.pi * (t - meio_t) - 0.9 - 0.5 * i)
    extras = {}
    if nome == "andar":
        # a cauda e a bacia oscilam de lado uma vez por ciclo
        sw = math.sin(2 * math.pi * (t - c["fases"]["tras_l"]) - 0.4)
        for i, k in enumerate(("cauda1", "cauda2", "cauda3")):
            extras[k] = dict(rz=g(2.2 + 1.0 * i) * math.sin(2 * math.pi * (t - c["fases"]["tras_l"]) - 0.4 - 0.5 * i))
        del sw
    return _locais(mundo, extras, dy_b), diag


def parado(t):
    """8 s: respira, descansa a perna traseira direita na pinça, mexe uma orelha e a cauda."""
    g = math.radians
    seg = t * 8.0
    resp = math.sin(2 * math.pi * seg / 4.0)
    # descanso da traseira direita: entra entre 1,0 e 2,4 s, sai entre 5,6 e 7,0 s
    q = suave((seg - 1.0) / 1.4) * (1.0 - suave((seg - 5.6) / 1.4))
    dy_b = 0.0015 * resp - 0.010 * q
    b_tr = g(0.15) * resp - g(0.5) * q
    tronco = _tronco(dy_b, b_tr)
    mundo = {"bacia": b_tr}
    diag = {}
    for lado in ("l", "r"):
        T = R["casco_d_" + lado][1]
        a, falta = dianteira(lado, tronco, T, 0.0, 0.0, 0.0)
        for k, v in a.items():
            mundo["%s_%s" % (k, lado)] = v
        diag["diant_" + lado] = (falta, True)
        psi = g(40.0) * q if lado == "r" else 0.0
        T = R["casco_t_" + lado][1] + (0.035 * q if lado == "r" else 0.0)
        a, falta = traseira(lado, tronco, T, psi, 0.62 * psi)
        for k, v in a.items():
            mundo["%s_%s" % (k, lado)] = v
        diag["tras_" + lado] = (falta, True)
    bn = g(0.55) * resp - g(2.2) * q
    mundo["coluna2"] = b_tr + g(0.25) * resp
    mundo["coluna3"] = b_tr + g(0.10) * resp
    mundo["pescoco1"] = mundo["coluna3"] + 0.5 * bn
    mundo["pescoco2"] = mundo["coluna3"] + 0.8 * bn
    mundo["pescoco3"] = mundo["coluna3"] + bn
    mundo["cabeca"] = mundo["coluna3"] + bn - g(1.2) * q
    for lado in ("l", "r"):
        mundo["escapula_" + lado] = mundo["escapula_" + lado]      # já no mundo
    # orelhas: a esquerda vira para trás aos 2,9 s; a direita, menos, aos 6,3 s

    def piparote(t0, dur):
        u = (seg - t0) / dur
        return math.sin(math.pi * u) ** 2 if 0.0 < u < 1.0 else 0.0

    # (ângulo positivo neste plano leva para trás a ponta de um osso que aponta para cima)
    mundo["orelha_l"] = mundo["cabeca"] + g(26.0) * piparote(2.9, 0.9)
    mundo["orelha_r"] = mundo["cabeca"] + g(15.0) * piparote(6.3, 0.7)
    # cauda: um abano aos 4,2 s
    u = (seg - 4.2) / 1.6
    ab = math.sin(2 * math.pi * 1.5 * u) * math.sin(math.pi * u) ** 2 if 0.0 < u < 1.0 else 0.0
    extras = {}
    for i, k in enumerate(("cauda1", "cauda2", "cauda3")):
        mundo[k] = b_tr + g(0.6) * resp
        extras[k] = dict(rz=g(7.0 + 3.0 * i) * ab)
    return _locais(mundo, extras, dy_b), diag


_POSE = None


def configurar(tabela, clipes, pose_fn=None, fps=None):
    """Troca o bicho: tabela de ossos (nome, pai, cabeça, cauda) dos dois lados, parâmetros dos clipes e,
    se preciso, uma função pose(nome, t) que devolve (pose, diagnóstico) ou None para usar a daqui."""
    global R, PAIS, CLIPES, _POSE, FPS
    if fps:
        FPS = fps
    R = {n: (complex(a[2], a[1]), complex(b[2], b[1])) for n, _p, a, b in tabela}
    PAIS = {n: p for n, p, _a, _b in tabela}
    CLIPES = clipes
    _POSE = pose_fn


def pose(nome, t):
    if _POSE is not None:
        r = _POSE(nome, t)
        if r is not None:
            return r
    return parado(t) if nome == "parado" else locomocao(nome, t)


def duracao(nome):
    return CLIPES[nome]["quadros"] / FPS


def relatorio(relato=print):
    """Confere o alcance das pernas ao longo dos ciclos."""
    for nome in CLIPES:
        n = CLIPES[nome]["quadros"]
        pior = {}
        for f in range(n):
            _p, diag = pose(nome, f / n)
            for k, (falta, _ap) in diag.items():
                pior[k] = max(pior.get(k, 0.0), falta)
        relato("%s: %d quadros, %.3f s; falta de alcance (m): %s" % (
            nome, n, duracao(nome), ", ".join("%s %.3f" % (k, v) for k, v in sorted(pior.items()))))


# ---------------------------------------------------------------------------------------------
# No Blender
# ---------------------------------------------------------------------------------------------
def aplicar(bpy, arm, relato=print):
    """Cria uma ação por clipe e deixa cada uma numa trilha NLA com o nome do clipe."""
    from mathutils import Quaternion, Vector
    cena = bpy.context.scene
    cena.render.fps = FPS
    cena.render.fps_base = 1.0
    arm.animation_data_create()
    ad = arm.animation_data
    bpy.context.view_layer.objects.active = arm
    for pb in arm.pose.bones:
        pb.rotation_mode = "QUATERNION"
    X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))
    inv_bacia = arm.data.bones["bacia"].matrix_local.to_3x3().inverted()
    for nome in CLIPES:
        n = CLIPES[nome]["quadros"]
        act = bpy.data.actions.new(nome)
        ad.action = act
        if hasattr(act, "slots") and ad.action_slot is None:
            ad.action_slot = act.slots.new(id_type="OBJECT", name=arm.name)
        for f in range(n + 1):
            p, _d = pose(nome, (f % n) / n)
            for osso, d in p.items():
                pb = arm.pose.bones[osso]
                q = Quaternion(X, d.get("rx", 0.0))
                if "rz" in d:
                    q = q @ Quaternion(Z, d["rz"])
                if "ry" in d:
                    q = q @ Quaternion(Y, d["ry"])
                pb.rotation_quaternion = q
                pb.keyframe_insert("rotation_quaternion", frame=f)
                if osso == "bacia":
                    # Blender: z para cima, -y para a frente
                    pb.location = inv_bacia @ Vector((0.0, -d["dz"] if "dz" in d else 0.0, d.get("dy", 0.0)))
                    pb.keyframe_insert("location", frame=f)
                if "s" in d:
                    pb.scale = (d["s"], d["s"], d["s"])
                    pb.keyframe_insert("scale", frame=f)
        trilha = ad.nla_tracks.new()
        trilha.name = nome
        tira = trilha.strips.new(nome, 0, act)
        tira.name = nome
        ad.action = None
        relato("ação %s: %d quadros" % (nome, n + 1))
    for pb in arm.pose.bones:
        pb.rotation_quaternion = (1, 0, 0, 0)
        pb.location = (0, 0, 0)
        pb.scale = (1, 1, 1)
    cena.frame_start = 0
    cena.frame_end = max(c["quadros"] for c in CLIPES.values())


if __name__ == "__main__":
    relatorio()
