"""Monta folhas de miniaturas dos pacotes baixados, para escolher peças olhando.

Só lê arquivos .thumb/.png (imagens) e nomes de pasta; nada dos pacotes é executado.
Uso: python -I ferramentas/gente/catalogo.py <pasta dos pacotes> <pasta de saída> [pacote ...]
Gera <saída>/<pacote>.jpg com a miniatura e o nome de cada asset (pasta/arquivo).
"""
import os
import sys

from PIL import Image, ImageDraw


def miniaturas(pasta_pacote):
    """Lista (rótulo, caminho da miniatura) de cada .mhclo/.mhmat/.proxy do pacote."""
    achados = []
    for raiz, _dirs, arquivos in os.walk(pasta_pacote):
        for a in sorted(arquivos):
            base, ext = os.path.splitext(a)
            if ext.lower() not in (".mhclo", ".mhmat", ".proxy"):
                continue
            thumb = None
            for cand in (base + ".thumb", base + ".png"):
                p = os.path.join(raiz, cand)
                if os.path.isfile(p):
                    thumb = p
                    break
            rel = os.path.relpath(os.path.join(raiz, a), pasta_pacote)
            # .mhmat de roupa (material da própria peça) não interessa se há .mhclo ao lado
            if ext.lower() == ".mhmat" and any(x.lower().endswith(".mhclo") for x in arquivos):
                continue
            achados.append((rel, thumb))
    return achados


def folha(itens, destino, titulo, lado=160, colunas=8):
    if not itens:
        return
    linhas = (len(itens) + colunas - 1) // colunas
    alt = lado + 30
    img = Image.new("RGB", (colunas * lado, linhas * alt + 20), (40, 40, 40))
    d = ImageDraw.Draw(img)
    d.text((4, 4), titulo, fill=(255, 255, 0))
    for i, (rel, thumb) in enumerate(itens):
        x, y = (i % colunas) * lado, (i // colunas) * alt + 20
        if thumb:
            try:
                t = Image.open(thumb).convert("RGBA")
                fundo = Image.new("RGBA", t.size, (110, 110, 120, 255))
                t = Image.alpha_composite(fundo, t).convert("RGB").resize((lado, lado))
                img.paste(t, (x, y))
            except Exception:
                pass
        partes = rel.split(os.sep)
        rot = "/".join(partes[:-1])[-26:]
        d.text((x + 2, y + lado + 1), rot, fill=(255, 255, 255))
        d.text((x + 2, y + lado + 13), partes[-1][-26:], fill=(180, 220, 255))
    img.save(destino, quality=85)


def main():
    pacotes, saida = sys.argv[1], sys.argv[2]
    os.makedirs(saida, exist_ok=True)
    nomes = sys.argv[3:] or sorted(n for n in os.listdir(pacotes) if os.path.isdir(os.path.join(pacotes, n)))
    for n in nomes:
        itens = miniaturas(os.path.join(pacotes, n))
        # folhas de no máximo 48 itens para caber na tela
        for k in range(0, len(itens), 48):
            suf = "" if len(itens) <= 48 else "_%d" % (k // 48 + 1)
            folha(itens[k:k + 48], os.path.join(saida, n + suf + ".jpg"), n + suf)
        print(n, len(itens))


if __name__ == "__main__":
    main()
