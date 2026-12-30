"""Folha de contato das imagens de divulgação baixadas (para escolher assets avulsos olhando).
Uso: python -I folha_renders.py <pasta de renders> <prefixo de saída>"""
import os
import sys
from PIL import Image, ImageDraw

pasta, saida = sys.argv[1], sys.argv[2]
arqs = sorted(os.listdir(pasta), key=lambda n: int(n.split("_")[0]))
LADO, COLS, POR_FOLHA = 250, 6, 24
for k in range(0, len(arqs), POR_FOLHA):
    lote = arqs[k:k + POR_FOLHA]
    linhas = (len(lote) + COLS - 1) // COLS
    img = Image.new("RGB", (COLS * LADO, linhas * (LADO + 16)), (30, 30, 30))
    d = ImageDraw.Draw(img)
    for i, n in enumerate(lote):
        x, y = (i % COLS) * LADO, (i // COLS) * (LADO + 16)
        try:
            t = Image.open(os.path.join(pasta, n)).convert("RGB")
            t.thumbnail((LADO, LADO))
            img.paste(t, (x + (LADO - t.width) // 2, y + (LADO - t.height) // 2))
        except Exception as e:
            d.text((x + 4, y + 40), "erro", fill=(255, 0, 0))
        d.text((x + 2, y + LADO + 2), os.path.splitext(n)[0][:40], fill=(255, 255, 120))
    img.save("%s_%d.jpg" % (saida, k // POR_FOLHA + 1), quality=85)
    print("%s_%d.jpg" % (saida, k // POR_FOLHA + 1), len(lote))
