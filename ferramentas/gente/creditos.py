"""Escreve assets/gente/CREDITOS.md a partir do que cada personagem usou de fato
(dados-gente/trabalho/<nome>/usados.json, gravado pelo montar.py).

Para cada asset confere duas fontes: a licença do índice (JSON do pacote oficial ou índice do
repositório da comunidade) e a licença escrita dentro dos arquivos do próprio asset (.mhclo, .mhmat,
.obj). Recusa (código de saída 1) se aparecer qualquer coisa fora de CC0 / CC-BY.

Uso: python -I creditos.py
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import personagens  # noqa: E402

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
DADOS = os.path.join(RAIZ, "dados-gente")
SAIDA = os.path.join(RAIZ, "assets", "gente")
ACEITAS = {"CC0", "CC-BY"}
RE_LIC = re.compile(r"licen[sc]e\W{1,4}([A-Za-z0-9][A-Za-z0-9 ._\-]{1,30})", re.I)
TIPOS = {"skins": "pele", "eyes": "olhos", "eyebrows": "sobrancelha", "eyelashes": "cílios", "hair": "cabelo"}


def normalizar(txt):
    t = txt.strip().upper().replace("_", "-").replace(" ", "-")
    if "AGPL" in t or "GPL" in t:
        return "GPL/AGPL"
    if "NC" in t.split("-") or "ND" in t.split("-") or "NONCOMMERCIAL" in t:
        return "NC/ND"
    if t.startswith("CC0") or "PUBLIC-DOMAIN" in t or t.startswith("CC-0"):
        return "CC0"
    if t.startswith("CC-BY") or t.startswith("CCBY") or t == "BY":
        return "CC-BY"
    if t.startswith("MIT"):
        return "MIT"
    return txt.strip()


def licenca_no_arquivo(rel):
    """Licenças declaradas dentro dos arquivos de texto da pasta do asset (linhas 'license ...')."""
    caminho = os.path.join(DADOS, rel)
    pasta = os.path.dirname(caminho)
    achadas = set()
    if not os.path.isdir(pasta):
        return achadas
    nomes = [os.path.basename(caminho)] + [n for n in sorted(os.listdir(pasta)) if n.lower().endswith((".mhclo", ".mhmat", ".obj"))]
    # pasta de materiais de olhos junta todas as cores: só o arquivo usado conta
    if os.sep + "eyes" + os.sep in caminho:
        nomes = [os.path.basename(caminho)]
    for n in dict.fromkeys(nomes):
        try:
            with open(os.path.join(pasta, n), "r", encoding="utf-8", errors="replace") as f:
                for i, linha in enumerate(f):
                    if i > 400:
                        break
                    if "licen" in linha.lower() and len(linha) < 300:
                        m = RE_LIC.search(linha)
                        if m:
                            achadas.add(normalizar(m.group(1)))
        except OSError:
            pass
    return achadas


def tipo_de(chave, nome):
    if chave.startswith("av") or chave.startswith("clothes/"):
        n = nome.lower() + chave.lower()
        if any(k in n for k in ("beard", "moustache", "moustace", "chops", "goatee")):
            return "barba/bigode"
        return "roupa"
    return TIPOS.get(chave.split("/")[0], "?")


def main():
    itens = {}
    for nome in personagens.ORDEM:
        arq = os.path.join(DADOS, "trabalho", nome, "usados.json")
        if not os.path.isfile(arq) or not os.path.isfile(os.path.join(SAIDA, nome + ".glb")):
            continue
        for u in json.load(open(arq, encoding="utf-8")):
            it = itens.setdefault(u["chave"], dict(u, quem=[]))
            if nome not in it["quem"]:
                it["quem"].append(nome)
    ruins = []          # impede a entrega: índice fora de CC0/CC-BY, ou arquivo declarando NC/ND
    divergentes = []    # índice diz CC0/CC-BY, mas o cabeçalho dentro do arquivo diz AGPL3
    linhas = []
    for chave, it in sorted(itens.items(), key=lambda kv: (tipo_de(kv[0], kv[1]["asset"]), kv[1]["asset"].lower())):
        lic = normalizar(it["licenca"])
        no_arq = licenca_no_arquivo(it.get("arquivo", ""))
        if lic not in ACEITAS:
            ruins.append("%s: licença do índice é %r" % (it["asset"], it["licenca"]))
        for x in sorted(no_arq):
            if x == "GPL/AGPL":
                divergentes.append(it)
            elif x not in ACEITAS:
                ruins.append("%s: o arquivo declara %r" % (it["asset"], x))
        linhas.append("| %s | %s | %s | %s | %s | %s | %s |" % (
            it["asset"], tipo_de(chave, it["asset"]), it["autor"], lic,
            ", ".join(sorted(no_arq)).replace("GPL/AGPL", "**AGPL3 (cabeçalho)**") if no_arq else "não declara",
            it["url"] or "-", ", ".join(it["quem"])))

    n_by = sum(1 for it in itens.values() if normalizar(it["licenca"]) == "CC-BY")
    L = ["# Créditos dos personagens (assets/gente)\n",
         "Tudo o que entrou nos `.glb` é CC0 ou CC-BY. Esta lista é gerada por `ferramentas/gente/creditos.py` a partir "
         "do que cada personagem usou de fato: %d assets, %d deles CC-BY (exigem a atribuição abaixo), o resto CC0.\n" % (len(itens), n_by),
         "A coluna \"Licença\" vem do índice (JSON do pacote oficial de assets do MakeHuman ou índice do repositório da "
         "comunidade). A coluna \"No arquivo\" é o que está escrito dentro do próprio asset (`.mhclo`, `.mhmat`, `.obj`); "
         "muitos assets da comunidade não trazem a licença no arquivo, só na página.\n",
         "Ficaram de fora, mesmo publicados como CC0 ou CC-BY, os assets cujo arquivo traz o cabeçalho "
         "`license AGPL3 (see also http://www.makehuman.org/...)`. É o texto que o exportador antigo MakeClothes gravava "
         "por padrão, quase sempre com `author Unknown`, e contradiz a licença da página. Como a regra do projeto é "
         "não ter nada AGPL nos assets, o montador (`montar.py`) recusa qualquer asset com essa linha e o pipeline "
         "só usa os que não têm a contradição.\n",
         "As texturas foram recoloridas e reduzidas, e as malhas decimadas e unidas, pelo pipeline em `ferramentas/gente/`. "
         "Isso conta como obra derivada: nos itens CC-BY a atribuição ao autor original continua valendo.\n",
         "## Base\n",
         "| Item | Autor | Licença | Origem |",
         "|---|---|---|---|",
         "| Malha base humana, alvos de forma (rosto, idade, peso) e pesos do rig \"game engine\" | MakeHuman Community "
         "(Data Collection AB, Joel Palmius, Jonas Hauquier e colaboradores) | CC0 | distribuídos com o MPFB 2, "
         "https://github.com/makehumancommunity/mpfb2 |",
         "",
         "O cabeçalho de `base.obj` e o campo `license` do arquivo de pesos declaram CC0. Os alvos `.target` não trazem "
         "cabeçalho no pacote; valem os termos gerais do projeto (\"All core assets are shared under Creative Commons, CC0\", "
         "http://static.makehumancommunity.org/about/license.html).\n",
         "Ferramentas (não entram nos arquivos entregues): Blender como módulo `bpy` (GPL), extensão MPFB 2 (GPL-3.0), "
         "pygltflib, Pillow e NumPy.\n",
         "## Assets usados\n",
         "| Asset | Tipo | Autor | Licença | No arquivo | URL | Usado em |",
         "|---|---|---|---|---|---|---|"] + linhas + [""]
    if divergentes:
        L.append("## Pendência: cabeçalho AGPL3 dentro de %d assets\n" % len(divergentes))
        L.append("Estes assets estão publicados como CC0 ou CC-BY, mas o `.mhclo`/`.obj` traz a linha "
                 "`license AGPL3`. Não deveriam ter entrado (o montador recusa): troque as peças.\n")
        for it in sorted(divergentes, key=lambda i: i["asset"].lower()):
            L.append("- %s (%s), usado em %s" % (it["asset"], it["autor"], ", ".join(it["quem"])))
        L.append("")
    L.append("## Atribuição (CC-BY)\n")
    por_autor = {}
    for it in itens.values():
        if normalizar(it["licenca"]) == "CC-BY":
            por_autor.setdefault(it["autor"], []).append(it["asset"])
    for autor in sorted(por_autor, key=str.lower):
        L.append("- %s: %s" % (autor, ", ".join(sorted(set(por_autor[autor]), key=str.lower))))
    L.append("\nOrigem: repositório de assets da MakeHuman Community, http://www.makehumancommunity.org (página de cada "
             "asset na coluna URL). Licença Creative Commons Atribuição; o índice diz só \"CC-BY\", sem número de versão. "
             "Os assets foram modificados (cor, resolução, malha).\n")
    with open(os.path.join(SAIDA, "CREDITOS.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(L))
    print("CREDITOS.md: %d assets (%d CC-BY, %d CC0)" % (len(itens), n_by, len(itens) - n_by))
    for r in ruins:
        print("LICENÇA FORA DA REGRA:", r)
    if divergentes:
        print("LICENÇA FORA DA REGRA: %d assets têm cabeçalho 'license AGPL3' no arquivo embora publicados como CC0/CC-BY: %s" % (
            len(divergentes), ", ".join(sorted(it["asset"] for it in divergentes))))
        ruins.append("cabeçalho AGPL3")
    sys.exit(1 if ruins else 0)


if __name__ == "__main__":
    main()
