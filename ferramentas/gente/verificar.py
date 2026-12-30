"""Confere as definições de personagens.py sem montar nada: cada peça existe no índice e tem licença
aceita (CC0 / CC-BY, sem cabeçalho AGPL no arquivo), cada alvo de rosto existe.

Uso:  python -I ferramentas/gente/verificar.py [nome ...]      (sem nomes: todos)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import montar  # noqa: E402  (traz o bpy e o índice)
import personagens  # noqa: E402


def pecas_de(p):
    yield "pele", p["pele"], "mhmat"
    yield "olhos", "eyes/materials:" + p.get("olhos", "brown"), "mhmat"
    for campo in ("sobrancelha", "cabelo", "cilios"):
        d = p.get(campo) if campo != "cilios" else p.get("cilios", "eyelashes/eyelashes01")
        if d:
            yield campo, d if isinstance(d, str) else d["asset"], "mhclo"
    barbas = p.get("barba") or []
    for b in ([barbas] if isinstance(barbas, (str, dict)) else barbas):
        yield "barba", b if isinstance(b, str) else b["asset"], "mhclo"
    for r in p.get("roupas") or []:
        yield "roupa", r["asset"], "mhclo"
    for m in p.get("pele_marcas") or []:
        if m[0] in ("barba", "cabelo"):
            yield "marca", (m[3] if len(m) > 3 else {}).get("asset", "av3658" if m[0] == "barba" else "hair/short04"), "mhclo"


def main():
    nomes = [a for a in sys.argv[1:] if not a.startswith("--")] or list(personagens.PERSONAGENS)
    idx = montar.Indice()
    ruins = 0
    for nome in nomes:
        p = personagens.PERSONAGENS[nome]
        erros = []
        try:
            montar.expandir_alvos(p.get("alvos"))
        except ValueError as e:
            erros.append(str(e))
        for campo, chave, tipo in pecas_de(p):
            caminho = (idx.mhclo if tipo == "mhclo" else idx.mhmat).get(chave)
            if not caminho:
                erros.append("%s: não existe %s" % (campo, chave))
                continue
            try:
                idx.creditar(chave, caminho)
            except RuntimeError as e:
                erros.append("%s: %s" % (campo, e))
        print("%-14s %s" % (nome, "ok" if not erros else "ERRO"))
        for e in erros:
            print("    ", e)
        ruins += bool(erros)
    return 1 if ruins else 0


if __name__ == "__main__":
    sys.exit(main())
