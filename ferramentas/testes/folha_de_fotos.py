"""Junta as fotos de ./fotos em folhas de contato: python ferramentas/testes/folha_de_fotos.py [prefixo]"""
import glob, sys
from pathlib import Path
from PIL import Image, ImageDraw

raiz = Path(__file__).resolve().parents[2] / "fotos"
fotos = sorted(f for f in glob.glob(str(raiz / "*.png")) if not Path(f).name.startswith("folha"))
prefixo = sys.argv[1] if len(sys.argv) > 1 else "folha"
COLUNAS, LINHAS, L, A = 3, 3, 640, 360
for n in range(0, len(fotos), COLUNAS * LINHAS):
    folha = Image.new("RGB", (COLUNAS * L, LINHAS * A))
    for i, f in enumerate(fotos[n:n + COLUNAS * LINHAS]):
        folha.paste(Image.open(f).convert("RGB").resize((L, A)), (i % COLUNAS * L, i // COLUNAS * A))
        ImageDraw.Draw(folha).text((i % COLUNAS * L + 8, i // COLUNAS * A + A - 18), Path(f).stem, fill="white")
    folha.save(raiz / f"{prefixo}-{n // (COLUNAS * LINHAS) + 1}.jpg", quality=88)
    print(raiz / f"{prefixo}-{n // (COLUNAS * LINHAS) + 1}.jpg")
