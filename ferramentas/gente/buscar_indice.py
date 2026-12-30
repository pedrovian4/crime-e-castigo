"""Procura peças no índice do repositório da comunidade MakeHuman (dados-gente/baixados/indice/assets.json).

Só lê o índice (dado não confiável: nada dele é executado) e mostra, para cada asset de roupa CC0/CC-BY
cujo título ou descrição contém alguma das palavras: nid, categoria, licença, autor, título.

Uso: python -I buscar_indice.py <palavra> [palavra ...]        (ex.: vest waistcoat shawl cane)
     python -I buscar_indice.py --cat "Gown/Robe"              (lista uma categoria inteira)
"""
import json
import os
import re
import sys

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
INDICE = os.path.join(RAIZ, "dados-gente", "baixados", "indice", "assets.json")


def limpo(txt, n=70):
    """Texto do índice vai para o terminal: só caracteres imprimíveis, uma linha, tamanho limitado."""
    return re.sub(r"[^\x20-\x7e\u00a0-\u024f]", " ", str(txt or "")).strip()[:n]


def main():
    args = sys.argv[1:]
    with open(INDICE, encoding="utf-8") as f:
        indice = json.load(f)
    cat = None
    if args and args[0] == "--cat":
        cat, args = args[1].lower(), args[2:]
    palavras = [a.lower() for a in args]
    for nid, a in sorted(indice.items(), key=lambda kv: int(kv[0])):
        if a.get("type") != "clothes" or a.get("license") not in ("CC0", "CC-BY"):
            continue
        if cat and cat not in str(a.get("category", "")).lower():
            continue
        texto = (str(a.get("title", "")) + " " + str(a.get("description", ""))).lower()
        if palavras and not any(p in texto for p in palavras):
            continue
        print("%5s | %-22s | %-5s | %-18s | %s" % (nid, limpo(a.get("category"), 22), a.get("license"),
                                                   limpo(a.get("username"), 18), limpo(a.get("title"))))


if __name__ == "__main__":
    main()
