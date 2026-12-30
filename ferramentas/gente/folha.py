"""Folha de contato com as prévias de todos os personagens: fotos/gente/folha.jpg.
Uso: python -I folha.py [pasta das fotos] [sufixo] [grupo]
     sufixo "_longe" ou "_medio" monta a folha desses modelos ("" = os de perto);
     grupo "rua" ou "elenco" monta só essa parte, em folha<sufixo>_<grupo>.jpg."""
import os
import sys

from PIL import Image, ImageDraw

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import personagens  # noqa: E402

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
pasta = sys.argv[1] if len(sys.argv) > 1 else os.path.join(RAIZ, "fotos", "gente")
sufixo = sys.argv[2] if len(sys.argv) > 2 else ""
grupo = sys.argv[3] if len(sys.argv) > 3 else ""
ALT = 420
COLS = 3 if not sufixo else 5
itens = []
for nome in {"rua": personagens.RUA, "elenco": personagens.ELENCO}.get(grupo, personagens.ORDEM):
    p = os.path.join(pasta, nome + sufixo + ".png")
    if os.path.isfile(p):
        im = Image.open(p).convert("RGB")
        im = im.resize((int(im.width * ALT / im.height), ALT), Image.LANCZOS)
        itens.append((nome + sufixo, im))
if not itens:
    sys.exit("nenhuma foto em " + pasta)
larg = max(im.width for _n, im in itens)
linhas = (len(itens) + COLS - 1) // COLS
folha = Image.new("RGB", (COLS * larg, linhas * (ALT + 22)), (25, 25, 28))
d = ImageDraw.Draw(folha)
for i, (nome, im) in enumerate(itens):
    x, y = (i % COLS) * larg, (i // COLS) * (ALT + 22)
    folha.paste(im, (x, y))
    d.text((x + 6, y + ALT + 4), nome, fill=(255, 230, 150))
destino = os.path.join(pasta, "folha%s%s.jpg" % (sufixo, "_" + grupo if grupo else ""))
folha.save(destino, quality=88)
print(destino, folha.size, len(itens))
