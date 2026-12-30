"""Folha com dez quadros do ciclo do passo, de perfil, em palitos: o andar antigo em cima, o
novo embaixo. Defeito de andar não se vê em foto do jogo; aqui se vê o joelho e a bacia.

Uso: python ferramentas/passo/folha.py [velocidade] [saida.png]
"""
import math, sys
from PIL import Image, ImageDraw
import medir

COXA, CANELA, PE = 0.42, 0.40, 0.13
ESCALA, LARGO, ALTO = 150, 150, 300

def quadro(d, x0, y0, linhas, i, n, cor):
    chao = y0 + ALTO - 20
    pt = lambda z, y: (x0 + LARGO / 2 + z * ESCALA, chao - (y + 0.08) * ESCALA)
    d.line([x0 + 6, chao, x0 + LARGO - 6, chao], fill=(170, 170, 170))
    desce = linhas[i][3]
    quadril = (0.0, COXA + CANELA + desce)
    for s, tom in ((1, (150, 150, 150)), (0, cor)):
        _, joelho, coxa, _, pe, *_ = linhas[(i + s * n // 2) % n]
        a = math.radians(coxa)
        j = (quadril[0] + COXA * math.sin(a), quadril[1] - COXA * math.cos(a))
        b = a - math.radians(joelho)
        t = (j[0] + CANELA * math.sin(b), j[1] - CANELA * math.cos(b))
        g = math.radians(pe)
        ponta = (t[0] + PE * math.cos(g) - 0.06 * math.sin(g), t[1] - PE * math.sin(g) - 0.06 * math.cos(g))
        calc = (t[0] - 0.045 * math.cos(g) - 0.06 * math.sin(g), t[1] + 0.045 * math.sin(g) - 0.06 * math.cos(g))
        d.line([pt(*quadril), pt(*j), pt(*t)], fill=tom, width=4)
        d.line([pt(*calc), pt(*ponta)], fill=tom, width=4)
    d.line([pt(*quadril), pt(quadril[0] + 0.03, quadril[1] + 0.55)], fill=cor, width=5)
    cx, cy = pt(quadril[0] + 0.04, quadril[1] + 0.66)
    d.ellipse([cx - 11, cy - 13, cx + 11, cy + 13], outline=cor, width=3)
    d.text((x0 + 8, y0 + 22), f"{100 * i // n}%", fill=(90, 90, 90))

def folha(v, saida):
    img = Image.new("RGB", (LARGO * 10, ALTO * 2 + 30), (245, 242, 235))
    d = ImageDraw.Draw(img)
    for fila, (m, cor, nome) in enumerate(((medir.Antigo(), (150, 40, 40), "antigo"), (medir.Novo(), (30, 60, 110), "novo"))):
        linhas, passada = medir.ciclo(m, v)
        n = len(linhas)
        for k in range(10):
            quadro(d, k * LARGO, fila * ALTO + 30, linhas, k * n // 10, n, cor)
        d.text((8, fila * ALTO + 34), f"{nome}, {v} m/s, passada {passada:.2f} m", fill=cor)
    img.save(saida)
    print("folha em", saida)

if __name__ == "__main__":
    args = sys.argv[1:]
    folha(float(args[0]) if args else 1.3, args[1] if len(args) > 1 else "/tmp/folha-do-passo.png")
