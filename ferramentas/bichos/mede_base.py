"""Mede a forma de base (antes de reduzir a malha) e compara com um cavalo de verdade.

Uso: python -I mede_base.py [passo_m]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import ambiente  # noqa: E402


def medir(f, m, relato=print):
    V, _Q = f.malha()
    meio = np.abs(V[:, 0]) < 0.02
    r = {}

    def topo(z, dz=0.02, ymin=1.0):
        s = meio & (np.abs(V[:, 2] - z) < dz) & (V[:, 1] > ymin)
        return float(V[s, 1].max())

    def fundo(z, dz=0.02):
        s = meio & (np.abs(V[:, 2] - z) < dz) & (V[:, 1] > 0.5)
        return float(V[s, 1].min())

    zc = m["cernelha"][2]
    zs = np.arange(zc - 0.12, zc + 0.12, 0.01)
    r["cernelha"] = topo(zc, 0.012)
    # a cernelha é o ponto mais alto do dorso antes de o pescoço subir: procura o máximo local
    tops = [(z, topo(z, 0.012)) for z in np.arange(-0.3, zc + 0.05, 0.02)]
    r["dorso_min"] = min(t for _z, t in tops)
    r["garupa"] = max(topo(z) for z in np.arange(m["garupa"][2] - 0.15, m["garupa"][2] + 0.15, 0.02))
    corpo = (V[:, 1] > 0.85) & (V[:, 1] < 1.35)
    r["z_ombro"] = float(V[corpo & (V[:, 1] > 1.0) & (V[:, 1] < 1.25) & (np.abs(V[:, 0]) > 0.08) & (V[:, 2] < 1.0), 2].max())
    tras = (V[:, 1] > 0.95) & (V[:, 1] < 1.40) & (np.abs(V[:, 0]) > 0.05)
    r["z_nadega"] = float(V[tras, 2].min())
    r["tronco"] = r["z_ombro"] - r["z_nadega"]
    zp = m["cotovelo"][2] - 0.10
    r["peito_fundo"] = fundo(zp)
    r["peito_prof"] = topo(zp) - fundo(zp)
    s = (np.abs(V[:, 2] - zp) < 0.02) & (V[:, 1] > 0.8)
    r["peito_larg"] = float(2 * np.abs(V[s, 0]).max())
    r["barril_larg"] = float(2 * np.abs(V[(V[:, 2] > -0.35) & (V[:, 2] < 0.05) & (V[:, 1] > 0.8), 0]).max())
    r["anca_larg"] = float(2 * np.abs(V[(V[:, 2] < -0.25) & (V[:, 1] > 1.0), 0]).max())
    r["cabeca"] = float(np.linalg.norm(np.array(m["nuca"]) - np.array(m["focinho"])))
    r["joelho"] = m["joelho"][1]
    r["jarrete_ponta"] = m["ponta_jarrete"][1]
    r["jarrete"] = m["jarrete"][1]
    r["cotovelo"] = m["cotovelo"][1]
    r["boleto_d"] = m["boleto_d"][1]

    def perimetro(y, frente):
        s = (np.abs(V[:, 1] - y) < 0.012) & (V[:, 0] > 0) & ((V[:, 2] > -0.2) if frente else (V[:, 2] < -0.2))
        P = V[s][:, [0, 2]]
        a, b = 0.5 * float(np.ptp(P[:, 1])), 0.5 * float(np.ptp(P[:, 0]))
        return float(np.pi * (3 * (a + b) - np.sqrt((3 * a + b) * (a + 3 * b)))), 2 * a, 2 * b

    yc = 0.5 * (m["joelho"][1] + m["boleto_d"][1])
    r["canela_d"] = perimetro(yc, True)
    yc = 0.5 * (m["jarrete"][1] + m["boleto_t"][1])
    r["canela_t"] = perimetro(yc, False)
    r["nuca_alt"] = m["nuca"][1]
    r["orelhas"] = float(V[:, 1].max())
    r["caixa"] = (V.min(0), V.max(0))
    H = r["cernelha"]
    relato("cernelha %.3f m | garupa %.3f | ponto mais baixo do dorso %.3f" % (H, r["garupa"], r["dorso_min"]))
    relato("tronco (ponta do ombro à ponta da nádega) %.3f = %.2f H   [real: 1,00 a 1,06 H]" % (r["tronco"], r["tronco"] / H))
    relato("  z do ombro %.3f, z da nádega %.3f, meio %.3f" % (r["z_ombro"], r["z_nadega"], 0.5 * (r["z_ombro"] + r["z_nadega"])))
    relato("peito: fundo a %.3f, profundidade %.3f = %.2f H   [real: 0,45 a 0,48 H]" % (r["peito_fundo"], r["peito_prof"], r["peito_prof"] / H))
    relato("largura: peito %.3f, barril %.3f, ancas %.3f" % (r["peito_larg"], r["barril_larg"], r["anca_larg"]))
    relato("cabeça (nuca ao focinho) %.3f = %.2f H   [real: 0,38 a 0,41 H]" % (r["cabeca"], r["cabeca"] / H))
    relato("cotovelo %.3f = %.2f H [0,58 a 0,62] | joelho %.3f = %.2f H [0,29 a 0,32] | boleto %.3f" % (
        r["cotovelo"], r["cotovelo"] / H, r["joelho"], r["joelho"] / H, r["boleto_d"]))
    relato("jarrete: junta %.3f, ponta %.3f = %.2f H   [real: ponta a 0,38 a 0,42 H]" % (r["jarrete"], r["jarrete_ponta"], r["jarrete_ponta"] / H))
    relato("canela dianteira: perímetro %.3f (z %.3f, x %.3f) [real 0,19 a 0,21] | traseira %.3f (z %.3f, x %.3f) [0,21 a 0,23]" % (
        *r["canela_d"], *r["canela_t"]))
    relato("linha de cima (z: y): " + "  ".join("%.2f: %.3f" % (z, topo(z, 0.012)) for z in np.arange(-0.7, 0.75, 0.1)))
    relato("nuca a %.3f, orelhas a %.3f, caixa %s %s" % (r["nuca_alt"], r["orelhas"], r["caixa"][0].round(3), r["caixa"][1].round(3)))
    return r


if __name__ == "__main__":
    h = float(sys.argv[1]) if len(sys.argv) > 1 else 0.008
    bpy = ambiente.iniciar()
    import base
    f = base.campo(bpy, h)
    m = base.marcos()
    medir(f, m)
    for k in ("cernelha", "garupa", "sabugo", "nuca", "focinho", "olho", "ombro", "cotovelo", "joelho", "boleto_d", "pinca_d",
              "anca", "soldra", "jarrete", "boleto_t", "pinca_t", "ponta_ombro", "ponta_nadega"):
        print("  %-14s %s" % (k, np.round(m[k], 3)))
