"""Pinta os ramos de folhas que formam as copas: um atlas 2x2 de 1024x1024 com transparência.
Quadro 0 e 1: folha larga (tília). Quadro 2: bétula, folha miúda e pendente. Quadro 3: abeto.

No jogo cada quadro cobre uns 5 m, ou seja, 1 px por centímetro: as folhas têm o tamanho
de folhas, e não de pratos. Pinta-se no dobro do tamanho e reduz-se, para a borda sair lisa.

Uso: python ferramentas/texturas/folhas.py assets/texturas/folhas.png
"""
import math, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

LADO = 512
G = 2 * LADO  # tela de pintura, no dobro
rng = np.random.default_rng(11)


def folha(pincel, x, y, comprimento, largura, giro, cor):
    """Folha oval pontuda, com meia folha mais clara, como quem pega luz de lado."""
    c, s = math.cos(giro), math.sin(giro)
    def contorno(sinal):
        pontos = [(0.0, 0.0)]
        for i in range(1, 7):
            t = i / 7
            pontos.append((t * comprimento, sinal * largura * math.sin(math.pi * t) ** 0.7 * (1.15 - 0.5 * t)))
        pontos.append((comprimento, 0.0))
        return [(x + px * c - py * s, y + px * s + py * c) for px, py in pontos]
    clara = tuple(min(255, int(v * 1.22)) for v in cor[:3]) + (255,)
    pincel.polygon(contorno(1), fill=cor)
    pincel.polygon(contorno(-1), fill=clara)


def verde(base, claro):
    """Verde com desvio de tom: umas folhas puxam para o amarelo, outras para o azulado."""
    r, g, b = base
    f = claro * rng.uniform(0.85, 1.15)
    amarela = rng.normal(0, 0.10)
    return (int(np.clip(r * f * (1 + 1.6 * amarela), 0, 255)), int(np.clip(g * f * (1 + 0.3 * amarela), 0, 255)), int(np.clip(b * f * (1 - amarela), 0, 255)), 255)


def galhada(x, y, angulo, comprido, nivel, saida):
    """Raminhos que se dividem; devolve em `saida` os trechos (de, até, nível)."""
    passos = 4
    px, py = x, y
    for i in range(passos):
        angulo += rng.normal(0, 0.14)
        nx, ny = px + comprido / passos * math.cos(angulo), py + comprido / passos * math.sin(angulo)
        saida.append(((px, py), (nx, ny), nivel))
        if nivel < 2 and (i > 0 or nivel > 0):
            for lado in (-1, 1):
                if rng.random() < 0.78:
                    galhada(nx, ny, angulo + lado * rng.uniform(0.45, 1.0), comprido * rng.uniform(0.36, 0.6), nivel + 1, saida)
        px, py = nx, ny


def ramo_largo(base, galhos, tamanho):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    pincel = ImageDraw.Draw(im)
    trechos = []
    for k in range(galhos):
        angulo = k / galhos * math.tau + rng.normal(0, 0.25)
        galhada(G / 2, G / 2, angulo, rng.uniform(0.30, 0.47) * G, 0, trechos)
    for (a, b, nivel) in trechos:
        pincel.line([a, b], fill=(46, 34, 24, 255), width=(7, 4, 2)[nivel])
    # As folhas nascem aos pares nos raminhos finos; as primeiras pintadas ficam no fundo, escuras.
    folhas = []
    for (a, b, nivel) in trechos:
        if nivel == 0:
            continue
        rumo = math.atan2(b[1] - a[1], b[0] - a[0])
        quantas = max(2, int(math.dist(a, b) / 15))
        for i in range(quantas):
            t = (i + rng.random()) / quantas
            for lado in (-1, 1):
                folhas.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, rumo + lado * rng.uniform(0.5, 1.25)))
    ordem = rng.permutation(len(folhas))
    for n, k in enumerate(ordem):
        x, y, giro = folhas[k]
        fundo = n / len(folhas)
        comprimento = tamanho * rng.uniform(0.75, 1.25)
        folha(pincel, x + rng.normal(0, 4), y + rng.normal(0, 4), comprimento, comprimento * rng.uniform(0.34, 0.44), giro, verde(base, 0.42 + 0.72 * fundo ** 1.5))
    return im


def ramo_de_betula(base):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    pincel = ImageDraw.Draw(im)
    fios = []
    # Do alto saem galhos finos que logo se curvam e caem a prumo.
    for _ in range(44):
        x, y = rng.uniform(0.10, 0.90) * G, rng.uniform(0.02, 0.30) * G
        cai = rng.normal(0, 0.5)
        comprido = rng.uniform(0.38, 0.72) * G
        pontos = [(x, y)]
        for i in range(16):
            cai *= 0.82
            x, y = x + comprido / 16 * math.sin(cai), y + comprido / 16 * math.cos(cai)
            pontos.append((x, y))
        fios.append(pontos)
        pincel.line(pontos, fill=(54, 42, 32, 255), width=3)
    folhas = []
    for pontos in fios:
        for a, b in zip(pontos, pontos[1:]):
            rumo = math.atan2(b[1] - a[1], b[0] - a[0])
            for _ in range(3):
                t = rng.random()
                folhas.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, rumo + rng.choice([-1, 1]) * rng.uniform(0.3, 1.1)))
    ordem = rng.permutation(len(folhas))
    for n, k in enumerate(ordem):
        x, y, giro = folhas[k]
        comprimento = rng.uniform(20, 29)
        folha(pincel, x, y, comprimento, comprimento * 0.42, giro, verde(base, 0.50 + 0.65 * (n / len(folhas)) ** 1.4))
    return im


def ramo_de_abeto(base):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    pincel = ImageDraw.Draw(im)

    def agulhas(a, b, cor_de):
        rumo = math.atan2(b[1] - a[1], b[0] - a[0])
        passos = max(2, int(math.dist(a, b) / 5))
        for i in range(passos):
            t = i / passos
            x, y = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
            for lado in (-1, 1):
                giro = rumo + lado * rng.uniform(0.55, 1.05)
                n = rng.uniform(17, 27)
                pincel.line([(x, y), (x + n * math.cos(giro), y + n * math.sin(giro))], fill=verde(base, cor_de * rng.uniform(0.75, 1.25)), width=4)

    def galho(x, y, angulo, comprido, nivel):
        fx, fy = x + comprido * math.cos(angulo), y + comprido * math.sin(angulo)
        pincel.line([(x, y), (fx, fy)], fill=(44, 32, 24, 255), width=(8, 5, 3)[nivel])
        if nivel < 2:
            # Espinha de peixe: raminhos dos dois lados, mais curtos perto da ponta.
            quantos = 9 if nivel == 0 else 5
            for i in range(quantos):
                t = (i + 0.6) / quantos
                for lado in (-1, 1):
                    galho(x + (fx - x) * t, y + (fy - y) * t, angulo + lado * rng.uniform(0.5, 0.75), comprido * (0.52 - 0.34 * t) * rng.uniform(0.8, 1.2), nivel + 1)
        agulhas((x, y), (fx, fy), 0.65 + 0.3 * nivel)

    # O tronco fica à esquerda do quadro e a ponta do galho à direita.
    galho(0, G / 2, 0.0, 0.97 * G, 0)
    return im


quadros = [ramo_largo((60, 98, 34), 7, 27), ramo_largo((52, 90, 34), 6, 31), ramo_de_betula((88, 124, 40)), ramo_de_abeto((30, 60, 36))]
atlas = Image.new("RGBA", (LADO * 2, LADO * 2), (0, 0, 0, 0))
for k, quadro in enumerate(quadros):
    # Margem transparente: a redução da textura não mistura um quadro com o vizinho.
    quadro = quadro.resize((LADO - 24, LADO - 24), Image.LANCZOS)
    atlas.paste(quadro, ((k % 2) * LADO + 12, (k // 2) * LADO + 12))

# Onde é transparente, a cor vira a das folhas vizinhas: sem isso as bordas ficam com halo escuro.
dados = np.asarray(atlas, float)
alfa = dados[..., 3:4] / 255
cor = dados[..., :3]
solido = alfa > 0.5
for _ in range(12):
    peso = np.asarray(Image.fromarray((solido[..., 0] * 255).astype("u1")).filter(ImageFilter.GaussianBlur(3)), float)[..., None] / 255
    borrada = np.asarray(Image.fromarray((cor * solido).astype("u1")).filter(ImageFilter.GaussianBlur(3)), float)
    alcanca = peso > 0.02
    cor = np.where(solido, cor, np.where(alcanca, borrada / np.maximum(peso, 1e-3), cor))
    solido = solido | alcanca
media = (dados[..., :3] * (dados[..., 3:4] > 127)).sum((0, 1)) / max(1, (dados[..., 3] > 127).sum())
cor = np.where(solido, cor, media)
saida = np.concatenate([np.clip(cor, 0, 255), dados[..., 3:4]], axis=-1).astype("u1")
Image.fromarray(saida, "RGBA").save(sys.argv[1], optimize=True)
for k in range(4):
    quadro = dados[(k // 2) * LADO:(k // 2 + 1) * LADO, (k % 2) * LADO:(k % 2 + 1) * LADO, 3]
    print(f"quadro {k}: cobertura {float((quadro > 127).mean()):.2f}")
