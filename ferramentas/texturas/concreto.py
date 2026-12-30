"""Gera o concreto desgastado: fissuras finas, manchas de umidade e musgo leve nas bordas delas.

Tudo é calculado sobre um toro (ruído filtrado por FFT, traços que dão a volta), então o ladrilho
emenda por construção. A cor é só pigmento: relevo e oclusão ficam no normal e no orm, sem luz
nem sombra pintada. O musgo segue as fissuras e as manchas, nunca a borda da imagem, para a
repetição não desenhar uma grade.

Saída (1024x1024, RGB, 8 bits): cor.png em sRGB, normal.png em OpenGL (+Y para cima) e
orm.png com R = oclusão, G = rugosidade, B = 0. O ladrilho representa 2 x 2 m.

Uso: python ferramentas/texturas/concreto.py assets/texturas/concreto
"""
import math, sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

LADO = 1024
METROS = 2.0
rng = np.random.default_rng(1866)
FX = np.fft.rfftfreq(LADO) * LADO
FY = np.fft.fftfreq(LADO) * LADO
RAIO = np.hypot(FX[None, :], FY[:, None])  # ciclos por ladrilho


def ruido(de, ate, queda=1.0):
    """Ruído periódico com ciclos entre `de` e `ate`, média 0 e desvio 1."""
    f = np.fft.rfft2(rng.standard_normal((LADO, LADO)))
    r = np.maximum(RAIO, 1.0)
    f *= r ** -queda / (1 + (de / r) ** 6) / (1 + (r / ate) ** 6)
    f[0, 0] = 0
    v = np.fft.irfft2(f, (LADO, LADO))
    return v / v.std()


def borrar(v, sigma):
    """Gaussiana periódica, sigma em pixels."""
    return np.fft.irfft2(np.fft.rfft2(v) * np.exp(-2 * (math.pi * sigma * RAIO / LADO) ** 2), (LADO, LADO))


def degrau(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def misturar(cor, outra, peso):
    return cor + (np.asarray(outra) - cor) * peso[..., None]


def fissuras():
    """Traços que vagueiam, afinam e se ramificam. Pintados no dobro do tamanho, com repetição."""
    g = LADO * 2
    tela = Image.new("L", (g, g))
    pincel = ImageDraw.Draw(tela)

    def traco(x, y, rumo, passos, largura, nivel):
        desvio = 0.0
        for i in range(passos):
            desvio = desvio * 0.86 + rng.normal(0, 0.13)
            giro = rumo + desvio + rng.normal(0, 0.30)
            nx, ny = x + math.cos(giro) * 11, y + math.sin(giro) * 11
            resto = 1 - i / passos
            if nivel == 0:  # a principal nasce fina, engrossa e some
                resto = math.sin(math.pi * (i + 1) / (passos + 1))
            grossura = largura * resto ** 0.6 * rng.uniform(0.7, 1.2)
            tom = int(255 * min(1.0, 0.35 + resto))
            for dx in (-g, 0, g):
                for dy in (-g, 0, g):
                    pincel.line((x % g + dx, y % g + dy, nx - x + x % g + dx, ny - y + y % g + dy), fill=tom, width=max(1, round(grossura)))
            x, y = nx, ny
            if nivel < 2 and rng.random() < 0.028:
                traco(x, y, giro + rng.choice([-1, 1]) * rng.uniform(0.5, 1.2), int(passos * resto * 0.55) + 6, largura * 0.6, nivel + 1)

    for i in range(5):
        traco(*rng.uniform(0, g, 2), i * 1.31 + rng.uniform(-0.4, 0.4), int(rng.integers(75, 150)), rng.uniform(3.0, 4.6), 0)
    for _ in range(12):
        traco(*rng.uniform(0, g, 2), rng.uniform(0, math.tau), int(rng.integers(10, 32)), 1.8, 1)
    return np.asarray(tela, dtype=float).reshape(LADO, 2, LADO, 2).mean((1, 3)) / 255


def poros():
    """Bolhas de ar da fôrma: furos redondos de 2 a 10 mm, quase todos pequenos."""
    v = np.zeros((LADO, LADO))
    for _ in range(620):
        x, y = rng.integers(0, LADO, 2)
        r = 0.8 + rng.pareto(3.2) * 0.7
        r = min(r, 3.2)
        k = int(r + 2)
        j, i = np.mgrid[-k:k + 1, -k:k + 1]
        furo = np.clip(r + 0.5 - np.hypot(i, j), 0, 1)
        jj, ii = (y + j) % LADO, (x + i) % LADO
        v[jj, ii] = np.maximum(v[jj, ii], furo)
    return v


def gerar():
    fissura, poro = fissuras(), poros()
    largo, medio, fino, grao = ruido(1, 7, 1.0), ruido(5, 40, 1.0), ruido(30, 200, 0.8), ruido(140, 480, 0.0)

    # Desgaste: a nata de cimento saiu em placas e deixou a areia grossa à mostra.
    gasto = 0.75 * degrau(0.2, 1.7, ruido(3, 60, 1.25))
    # Umidade: manchas largas de contorno irregular, com o halo de sais na beira.
    campo = ruido(1.5, 60, 1.75)
    umido = degrau(-0.1, 1.7, campo + 0.10 * medio) * (0.88 + 0.06 * medio)
    halo = np.exp(-((campo - 0.05) / 0.16) ** 2)
    # Musgo: perto das fissuras e na beira das manchas, só onde a umidade chega, em tufos.
    junto = np.clip(borrar(fissura, 7) * 7.5, 0, 1)
    beira = np.exp(-((campo - 0.75) / 0.30) ** 2)
    tufos = ruido(18, 170, 0.75)
    chance = junto * (0.45 + 0.75 * degrau(-0.4, 0.8, campo)) + 0.62 * beira * degrau(-0.2, 1.1, medio)
    musgo = degrau(0.42, 1.05, chance + 0.24 * tufos) * 0.85

    # Relevo em milímetros.
    altura = 0.55 * largo + 0.28 * medio + 0.10 * fino + 0.05 * grao
    altura -= gasto * (0.55 + 0.16 * grao)
    altura -= 2.6 * fissura + 0.35 * np.clip(borrar(fissura, 2.5) * 2, 0, 1)
    altura -= 1.5 * poro
    altura += musgo * (0.9 + 0.30 * tufos + 0.22 * grao)

    # Pigmento. Nada aqui depende da inclinação do relevo.
    tom = 0.565 + 0.022 * largo + 0.020 * medio + 0.013 * fino + 0.012 * grao
    cor = tom[..., None] * np.array([1.0, 0.985, 0.95])
    cor = misturar(cor, cor * [0.945, 0.935, 0.915] + 0.018 * grao[..., None], gasto)
    cor = misturar(cor, [0.70, 0.695, 0.67], halo * 0.16)
    cor = cor * (1 - umido[..., None] * [0.27, 0.262, 0.250])
    cor = misturar(cor, [0.27, 0.255, 0.225], np.clip(fissura * 0.80 + poro * 0.42, 0, 0.8))
    claro = np.clip(0.5 + 0.20 * tufos + 0.10 * grao, 0, 1)[..., None]
    verde = np.array([0.255, 0.300, 0.155]) * (1 - claro) + np.array([0.440, 0.475, 0.255]) * claro
    cor = misturar(cor, verde, musgo * 0.82)

    # Normal: 1 px = METROS / LADO; a linha da imagem cresce para baixo, por isso o sinal de Y.
    escala = 1 / (METROS * 1000 / LADO)
    dx = (np.roll(altura, -1, 1) - np.roll(altura, 1, 1)) * 0.5 * escala
    dy = (np.roll(altura, -1, 0) - np.roll(altura, 1, 0)) * 0.5 * escala
    n = np.stack([-dx, dy, np.ones_like(dx)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)

    fundo = sum(np.clip(borrar(altura, s) - altura, 0, None) * p for s, p in ((2, 0.30), (6, 0.18), (16, 0.10)))
    oclusao = np.clip(1 - fundo, 0.25, 1)
    rugosidade = 0.86 + 0.02 * fino + 0.02 * grao + 0.05 * gasto - 0.30 * umido * (1 - 0.5 * gasto)
    rugosidade = np.clip(rugosidade + (0.95 - rugosidade) * np.maximum(musgo, fissura), 0.35, 1)
    return cor, n * 0.5 + 0.5, np.stack([oclusao, rugosidade, np.zeros_like(oclusao)], -1), altura, musgo, umido


def conferir(cor, normal, altura, musgo, umido):
    def emenda(eixo):
        v = np.moveaxis(cor.astype(float), eixo, 0)
        return np.abs(v[0] - v[-1]).mean() / np.abs(np.diff(v, axis=0)).mean()

    def par(a, b):
        return np.corrcoef(a.ravel(), b.ravel())[0, 1]

    lum = cor.astype(float) @ [0.2126, 0.7152, 0.0722] / 255
    dx = np.roll(altura, -1, 1) - np.roll(altura, 1, 1)
    dy = np.roll(altura, -1, 0) - np.roll(altura, 1, 0)
    print(f"cor: média {lum.mean():.3f}, desvio {lum.std():.3f}")
    print(f"emenda (perto de 1 é bom): colunas {emenda(1):.2f}, linhas {emenda(0):.2f}")
    print(f"normal x altura (positivo é OpenGL): R {par(normal[..., 0], -dx):.2f}, G {par(normal[..., 1], dy):.2f}")
    print(f"luz pintada na cor (perto de 0 é bom): X {par(lum, dx):+.3f}, Y {par(lum, dy):+.3f}")
    blocos = lum.reshape(4, LADO // 4, 4, LADO // 4).mean((1, 3))
    print(f"brilho médio por quadrante: {blocos.min():.3f} a {blocos.max():.3f}")
    print(f"cobertura: musgo {(musgo > 0.3).mean():.1%}, umidade {(umido > 0.5).mean():.1%}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    destino = Path(sys.argv[1])
    destino.mkdir(parents=True, exist_ok=True)
    cor, normal, orm, altura, musgo, umido = gerar()
    cor, normal, orm = ((np.clip(v, 0, 1) * 255 + 0.5).astype(np.uint8) for v in (cor, normal, orm))
    for nome, dados in (("cor", cor), ("normal", normal), ("orm", orm)):
        Image.fromarray(dados).save(destino / f"{nome}.png", optimize=True)
    conferir(cor, normal, altura, musgo, umido)
