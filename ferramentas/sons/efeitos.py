#!/usr/bin/env python3
"""Efeitos curtos do corpo, sintetizados do zero (numpy + ffmpeg): mãos (mordida, vidro, baque, mergulho, pano),
passos por material (madeira, terra, poça, palha), fôlego e o ronco da barriga.

Uso: python ferramentas/sons/efeitos.py [nome ...]  sem argumentos gera todos em assets/som; com nomes, só os que começam assim
Determinístico: a semente depende só do nome. Mono, 44,1 kHz, pico em -4 dBFS.
"""
import subprocess, tempfile, wave, zlib
from pathlib import Path

import numpy as np

SR = 44100
SAIDA = Path(__file__).resolve().parents[2] / 'assets' / 'som'


def tempo(n): return np.arange(n) / SR


def faixa(x, grave, agudo):
    """Passa-faixa no espectro: zera o que está fora de [grave, agudo] Hz, com bordas suaves."""
    f = np.fft.rfftfreq(len(x), 1 / SR)
    ganho = 1 / (1 + (grave / np.maximum(f, 1)) ** 4) / (1 + (f / agudo) ** 4)
    return np.fft.irfft(np.fft.rfft(x) * ganho, len(x))


def mordida(r):
    """Três estalos secos de casca e polpa, o primeiro mais forte."""
    x = np.zeros(int(0.42 * SR))
    for inicio, forca in ((0.0, 1.0), (0.13, 0.55), (0.25, 0.7)):
        n = int(0.085 * SR)
        estalo = faixa(r.standard_normal(n), 900, 5200) * np.exp(-tempo(n) / 0.016)
        # A polpa: grãos curtos depois do estalo.
        graos = faixa(r.standard_normal(n), 2500, 8000) * (r.random(n) > 0.93) * np.exp(-tempo(n) / 0.035)
        i = int(inicio * SR)
        x[i:i + n] += forca * (estalo + 2.5 * graos)
    return x


def vidro(r):
    """Garrafa no calçamento: o estouro e os cacos tilintando até parar."""
    n = int(1.3 * SR)
    t = tempo(n)
    x = faixa(r.standard_normal(n), 1800, 12000) * np.exp(-t / 0.035) * 1.4
    for _ in range(46):
        inicio = r.random() ** 2.2 * 0.75
        f = r.uniform(2200, 9500)
        dura = r.uniform(0.03, 0.22)
        i = int(inicio * SR)
        tt = t[:n - i]
        x[i:] += r.uniform(0.08, 0.4) * np.sin(2 * np.pi * f * tt + r.uniform(0, 6.28)) * np.exp(-tt / dura) * (1 - inicio * 0.7)
    return x


def baque(r):
    """Pedra ou fruta no chão: pancada grave e curta, com um resto de areia."""
    n = int(0.3 * SR)
    t = tempo(n)
    grave = np.sin(2 * np.pi * (95 * t - 110 * t * t)) * np.exp(-t / 0.05)
    areia = faixa(r.standard_normal(n), 300, 2600) * np.exp(-t / 0.022) * 0.6
    return grave + areia


def mergulho(r):
    """Coisa caindo no canal: o tapa na água, a coluna que sobe e as bolhas."""
    n = int(1.1 * SR)
    t = tempo(n)
    tapa = faixa(r.standard_normal(n), 250, 5000) * np.exp(-t / 0.05)
    chuveiro = faixa(r.standard_normal(n), 1500, 9000) * np.clip(t / 0.12, 0, 1) * np.exp(-np.maximum(t - 0.12, 0) / 0.22) * 0.5
    bolhas = np.zeros(n)
    for _ in range(14):
        i = int(r.uniform(0.08, 0.7) * SR)
        tt = t[:min(n - i, int(0.07 * SR))]
        f0 = r.uniform(260, 620)
        bolhas[i:i + len(tt)] += 0.25 * np.sin(2 * np.pi * (f0 * tt + f0 * 2.2 * tt * tt)) * np.exp(-tt / 0.02)
    ploc = np.sin(2 * np.pi * (240 * t - 300 * t * t).clip(0)) * np.exp(-t / 0.06) * 0.8
    return tapa + chuveiro + bolhas + ploc


def passo_madeira(r):
    """Sola na tábua da ponte: um toco oco, com a caixa do vão por baixo."""
    n = int(0.22 * SR)
    t = tempo(n)
    f0 = r.uniform(150, 210)
    oco = np.sin(2 * np.pi * (f0 * t - 60 * t * t)) * np.exp(-t / 0.045) + 0.5 * np.sin(2 * np.pi * 2.3 * f0 * t) * np.exp(-t / 0.02)
    salto = faixa(r.standard_normal(n), 900, 3800) * np.exp(-t / 0.006) * 0.5
    return oco + salto


def passo_terra(r):
    """Sola na terra batida: baque surdo e um pouco de areia rolando."""
    n = int(0.2 * SR)
    t = tempo(n)
    surdo = faixa(r.standard_normal(n), 60, 420) * np.exp(-t / 0.03) * 1.6
    areia = faixa(r.standard_normal(n), 1800, 6500) * (r.random(n) > 0.8) * np.exp(-t / 0.04) * 0.35
    return surdo + areia


def passo_poca(r):
    """Sola na poça: o tapa na água e os pingos que voltam."""
    n = int(0.42 * SR)
    t = tempo(n)
    tapa = faixa(r.standard_normal(n), 500, 6000) * np.exp(-t / 0.035)
    fundo = np.sin(2 * np.pi * (190 * t - 220 * t * t).clip(0)) * np.exp(-t / 0.04) * 0.6
    pingos = np.zeros(n)
    for _ in range(9):
        i = int(r.uniform(0.05, 0.3) * SR)
        tt = t[:min(n - i, int(0.03 * SR))]
        f = r.uniform(1400, 4200)
        pingos[i:i + len(tt)] += r.uniform(0.1, 0.3) * np.sin(2 * np.pi * (f * tt + f * 3 * tt * tt)) * np.exp(-tt / 0.008)
    return tapa + fundo + pingos


def passo_palha(r):
    """Sola na palha da feira: talos que estalam e cedem."""
    n = int(0.26 * SR)
    t = tempo(n)
    talos = faixa(r.standard_normal(n), 2200, 9000) * (r.random(n) > 0.9) * np.exp(-t / 0.07)
    cama = faixa(r.standard_normal(n), 500, 3000) * np.exp(-t / 0.05) * 0.35
    return 2.2 * talos + cama


def folego(r):
    """Uma respiração curta de quem correu: o ar entra áspero e sai mais grave."""
    n = int(0.75 * SR)
    t = tempo(n)
    entra = faixa(r.standard_normal(n), 900, 4200) * np.clip(np.sin(np.pi * t / 0.32), 0, None) * (t < 0.32)
    sai = faixa(r.standard_normal(n), 350, 2200) * np.clip(np.sin(np.pi * (t - 0.37) / 0.38), 0, None) * (t > 0.37)
    return 0.8 * entra + sai


def pano(r):
    """A manga cortando o ar: um sopro curto que sobe e some."""
    n = int(0.24 * SR)
    t = tempo(n)
    return faixa(r.standard_normal(n), 300, 3200) * np.sin(np.pi * t / 0.24) ** 2 * (0.4 + t / 0.24)


def ronco(r):
    """A barriga vazia: um rolar grave, irregular, que sobe e desce."""
    n = int(1.3 * SR)
    t = tempo(n)
    f = 70 + 35 * np.sin(2 * np.pi * 1.7 * t + r.uniform(0, 6.28)) + 18 * np.sin(2 * np.pi * 4.3 * t)
    rolo = np.sin(2 * np.pi * np.cumsum(f) / SR) * (0.6 + 0.4 * np.sin(2 * np.pi * 11 * t))
    bolhas = faixa(r.standard_normal(n), 120, 600) * (0.5 + 0.5 * np.sin(2 * np.pi * 6 * t)) * 0.5
    return (rolo + bolhas) * np.sin(np.pi * t / 1.3) ** 1.5


def gravar(nome, x):
    x = x - x.mean()
    borda = int(0.004 * SR)
    x[:borda] *= np.linspace(0, 1, borda)
    x[-borda:] *= np.linspace(1, 0, borda)
    x = x / np.abs(x).max() * 10 ** (-4 / 20)
    with tempfile.TemporaryDirectory() as tmp:
        with wave.open(f'{tmp}/x.wav', 'wb') as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
            w.writeframes((x * 32767).round().astype('<i2').tobytes())
        arq = SAIDA / f'{nome}.ogg'
        subprocess.run(['ffmpeg', '-y', '-v', 'error', '-i', f'{tmp}/x.wav', '-c:a', 'libvorbis', '-q:a', '4', '-fflags', '+bitexact', str(arq)], check=True)
    print(f'{nome:10s} {len(x) / SR:5.2f} s  {arq.stat().st_size / 1024:5.1f} kB')


if __name__ == '__main__':
    import sys
    unicos = (('mordida', mordida), ('vidro', vidro), ('baque', baque), ('mergulho', mergulho), ('pano', pano), ('ronco', ronco))
    # Os passos e o fôlego têm variantes, para não soarem como gravação repetida.
    variados = [(f'{nome}{k}', feito) for nome, feito, quantos in (('passo_madeira', passo_madeira, 3), ('passo_terra', passo_terra, 3), ('passo_poca', passo_poca, 3), ('passo_palha', passo_palha, 3), ('folego', folego, 2)) for k in range(1, quantos + 1)]
    for nome, feito in (*unicos, *variados):
        if len(sys.argv) > 1 and not any(nome.startswith(pedido) for pedido in sys.argv[1:]):
            continue
        gravar(nome, feito(np.random.default_rng(zlib.crc32(nome.encode()))))
