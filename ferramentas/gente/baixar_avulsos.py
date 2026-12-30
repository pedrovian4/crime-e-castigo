"""Baixa assets avulsos do repositório da comunidade MakeHuman (os que não vêm em nenhum pacote).

O índice público (assets.json) lista, para cada asset: título, autor, licença e os arquivos
hospedados em files.makehumancommunity.org. Só entram assets CC0 ou CC-BY.

Uso:
  python -I baixar_avulsos.py indice                 # baixa/atualiza o índice
  python -I baixar_avulsos.py renders <nid> [...]    # só a imagem de divulgação (para escolher olhando)
  python -I baixar_avulsos.py renders@<pasta> <nid> [...]   # idem, numa pasta nova dentro de baixados/
  python -I baixar_avulsos.py baixar [<nid> ...]     # os arquivos do asset; sem ids, usa avulsos.txt
Cada asset fica na SUA pasta: dados-gente/baixados/avulsos/<nid>_<nome>/ com um meta.json
(título, autor, licença, página). Os arquivos são dados: nada deles é executado.
"""
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

AQUI = os.path.dirname(os.path.abspath(__file__))
RAIZ = os.path.abspath(os.path.join(AQUI, "..", ".."))
BAIXADOS = os.path.join(RAIZ, "dados-gente", "baixados")
INDICE = os.path.join(BAIXADOS, "indice", "assets.json")
AVULSOS = os.path.join(BAIXADOS, "avulsos")
RENDERS = os.path.join(BAIXADOS, "renders")
LISTA = os.path.join(AQUI, "avulsos.txt")
URL_INDICE = "http://www.makehumancommunity.org/sites/default/files/assets.json"
AGENTE = "asset-pipeline-script/1.0"
LICENCAS_OK = ("CC0", "CC-BY")
HOSPEDEIROS_OK = ("files.makehumancommunity.org", "files2.makehumancommunity.org", "www.makehumancommunity.org")


def baixa(url, destino, tentativas=5):
    """GET com agente genérico; espera e repete em 429/5xx; devolve True/False."""
    m = re.match(r"https?://([^/]+)/", url)
    if not m or m.group(1) not in HOSPEDEIROS_OK:
        print("  hospedeiro fora da lista, pulando:", url)
        return False
    # o índice traz http://; o servidor atende em https
    url = url.replace("http://files.", "https://files.")
    url = urllib.request.quote(url, safe=":/%?=&")
    for t in range(1, tentativas + 1):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": AGENTE})
            with urllib.request.urlopen(req, timeout=120) as r:
                dados = r.read()
            with open(destino + ".parte", "wb") as f:
                f.write(dados)
            os.replace(destino + ".parte", destino)
            return True
        except urllib.error.HTTPError as e:
            if e.code in (403, 404, 410):
                print("  %d: %s" % (e.code, url))
                return False
            print("  http %d, esperando %ds" % (e.code, 15 * t))
        except Exception as e:  # queda de rede, tempo esgotado
            print("  erro %s, esperando %ds" % (e, 15 * t))
        time.sleep(15 * t)
    return False


def nome_seguro(texto):
    return re.sub(r"[^a-z0-9]+", "_", texto.lower()).strip("_")[:40] or "asset"


def carrega_indice():
    with open(INDICE, encoding="utf-8") as f:
        return json.load(f)


def ids_da_lista():
    ids = []
    with open(LISTA, encoding="utf-8") as f:
        for linha in f:
            linha = linha.split("#")[0].strip()
            if linha:
                ids.append(linha.split()[0])
    return ids


def main():
    modo = sys.argv[1] if len(sys.argv) > 1 else "baixar"
    pasta_renders = RENDERS
    if modo.startswith("renders@"):       # cada leva de imagens na sua pasta: renders@renders-elenco
        pasta_renders = os.path.join(BAIXADOS, nome_seguro(modo.split("@", 1)[1]))
        modo = "renders"
    if modo == "indice":
        os.makedirs(os.path.dirname(INDICE), exist_ok=True)
        print("índice:", baixa(URL_INDICE, INDICE))
        return 0
    indice = carrega_indice()
    ids = sys.argv[2:] or ids_da_lista()
    falhas = 0
    for nid in ids:
        a = indice.get(str(nid))
        if not a:
            print(nid, "não está no índice")
            falhas += 1
            continue
        if a.get("license") not in LICENCAS_OK:
            print(nid, "licença não aceita:", a.get("license"))
            falhas += 1
            continue
        arquivos = a.get("files", {})
        if modo == "renders":
            os.makedirs(pasta_renders, exist_ok=True)
            url = arquivos.get("render") or arquivos.get("thumb")
            if not url:
                continue
            ext = os.path.splitext(url)[1].lower() or ".png"
            if ext == ".thumb":
                ext = ".png"
            dest = os.path.join(pasta_renders, "%s_%s%s" % (nid, nome_seguro(a.get("title", "")), ext))
            if not os.path.exists(dest):
                baixa(url, dest)
                time.sleep(0.4)
            continue
        pasta = os.path.join(AVULSOS, "%s_%s" % (nid, nome_seguro(a.get("title", ""))))
        os.makedirs(pasta, exist_ok=True)
        ok = True
        for chave, url in sorted(arquivos.items()):
            if chave in ("render", "illustration"):
                continue
            nome = os.path.basename(url.split("?")[0])
            nome = urllib.request.unquote(nome)
            if "/" in nome or nome.startswith("."):
                continue
            dest = os.path.join(pasta, nome)
            if os.path.exists(dest):
                continue
            if not baixa(url, dest):
                ok = False
            time.sleep(0.4)
        meta = {"nid": a.get("nid"), "titulo": a.get("title", "").strip(), "autor": a.get("username"),
                "licenca": a.get("license"), "categoria": a.get("category"),
                "pagina": "http://www.makehumancommunity.org/node/%s" % a.get("nid"),
                "arquivos": {k: os.path.basename(v) for k, v in arquivos.items()}}
        with open(os.path.join(pasta, "meta.json"), "w", encoding="utf-8") as f:
            json.dump(meta, f, ensure_ascii=False, indent=1)
        print(("ok   " if ok else "FALTA"), nid, meta["titulo"], "|", meta["autor"], "|", meta["licenca"])
        if not ok:
            falhas += 1
    return falhas


if __name__ == "__main__":
    sys.exit(main())
