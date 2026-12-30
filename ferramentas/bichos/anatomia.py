"""Pontos anatômicos e eixos do cavalo final, tirados dos marcos feitos sobre o modelo de base.

Sistema do glTF: x para a esquerda do animal, y para cima, z para a frente; metros. Só o lado
esquerdo (x > 0); o outro é espelho. Não precisa do Blender.
"""
import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import base  # noqa: E402

J = base.marcos()


def P(nome):
    return np.array(J[nome], float)


# Eixo da cabeça: da nuca ao focinho. cab(t, v, x) -> ponto; v > 0 é o lado da testa e do chanfro.
_NUCA = np.array([J["nuca"][1], J["nuca"][2]])
_FOC = np.array([J["focinho"][1], J["focinho"][2]])
_CL = float(np.linalg.norm(_FOC - _NUCA))
_CT = (_FOC - _NUCA) / _CL                    # tangente (y, z)
_CN = np.array([_CT[1], -_CT[0]])             # normal (y, z): para cima e para a frente
ANG_CABECA = math.degrees(math.atan2(-_CT[0], _CT[1]))   # graus abaixo da horizontal


def cab(t, v=0.0, x=0.0):
    p = _NUCA + _CT * (t * _CL) + _CN * v
    return (x, float(p[0]), float(p[1]))


def na_cabeca(y, z):
    """(t, v) de um ponto no referencial da cabeça: t de 0 (nuca) a 1 (focinho), v em metros."""
    py, pz = y - _NUCA[0], z - _NUCA[1]
    return (py * _CT[0] + pz * _CT[1]) / _CL, py * _CN[0] + pz * _CN[1]


OLHO_C = J["olho"]
NARINA_C = J["narina"]
ORELHA_A = P("orelha_base")
ORELHA_B = P("orelha_ponta")

# Eixo do pescoço: da base (dentro do tronco) ao atlas.
_PA = np.array([J["pescoco_a"][1], J["pescoco_a"][2]])
_PB = np.array([J["atlas"][1], J["atlas"][2]])
_PL = float(np.linalg.norm(_PB - _PA))
_PT = (_PB - _PA) / _PL
_PN = np.array([_PT[1], -_PT[0]])
ANG_PESCOCO = math.degrees(math.atan2(_PT[0], _PT[1]))


def pes(t, v=0.0, x=0.0):
    p = _PA + _PT * (t * _PL) + _PN * v
    return (x, float(p[0]), float(p[1]))


def no_pescoco(y, z):
    """Posição ao longo do eixo do pescoço: 0 na base, 1 no atlas."""
    return ((y - _PA[0]) * _PT[0] + (z - _PA[1]) * _PT[1]) / _PL


# Sabugo da cauda: 4 pontos (três ossos).
CAUDA = [np.array(p) for p in base.cauda_final()]


def eixo_cauda():
    """Eixo do feixe de fios da cauda (do sabugo até perto do chão) e o raio do feixe em cada ponto."""
    c = CAUDA
    zf = c[3][2] - 0.045
    pts = [c[0] + (0, 0.012, 0.008), c[1], c[2], c[3] + (0, 0, -0.012)]
    for y in (0.80, 0.62, 0.45, 0.31, 0.22):
        pts.append(np.array([0.0, y, zf - 0.02 * (0.80 - y)]))
    raio = np.array([0.046, 0.062, 0.074, 0.084, 0.094, 0.098, 0.090, 0.066, 0.032])
    return np.array(pts), raio


def dist_seg(Pt, a, b):
    """Distância de cada ponto (n, 3) ao segmento a-b, e o parâmetro 0..1 ao longo dele."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    ab = b - a
    t = np.clip(((Pt - a) @ ab) / max(float(ab @ ab), 1e-12), 0.0, 1.0)
    return np.linalg.norm(Pt - (a + t[:, None] * ab), axis=1), t


if __name__ == "__main__":
    for k, v in J.items():
        print("%-15s %s" % (k, np.round(v, 3)))
    print("cabeça: %.3f m, %.1f graus abaixo da horizontal" % (_CL, ANG_CABECA))
    print("pescoço: %.3f m, %.1f graus acima da horizontal" % (_PL, ANG_PESCOCO))
