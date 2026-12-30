#!/usr/bin/env python3
"""Folha do ritmo: lê um diário de partida (--diario) e mostra onde o jogo ficou vazio.

    python3 ferramentas/testes/ritmo.py diario/partida-N.txt [saida.png]
    python3 ferramentas/testes/ritmo.py --comparar a.txt b.txt

Três faixas na linha do tempo: decisões e ações, consciência e calor, trechos vazios.
O número que mais importa é o maior vazio: o tempo mais longo sem decisão, ação ou
acontecimento. As metas estão em workspace/plano-jogo-envolvente/01-medir-a-diversao.md.
"""
import sys

DECISAO = ("escolha", "agiu")
ACONTECE = DECISAO + ("evento",)


def ler(caminho):
    notas = []
    with open(caminho, encoding="utf-8") as arquivo:
        for linha in arquivo:
            partes = linha.rstrip("\n").split("\t")
            if len(partes) != 4:
                continue
            tipo, _, resto = partes[3].partition(" ")
            notas.append((float(partes[0]), partes[1], partes[2], tipo, resto))
    return notas


def medir(notas):
    if not notas:
        return {}
    fim = notas[-1][0]
    momentos = [0.0] + [t for t, _, _, tipo, _ in notas if tipo in ACONTECE] + [fim]
    vazios = sorted(((b - a, a) for a, b in zip(momentos, momentos[1:])), reverse=True)
    decisoes = sum(1 for n in notas if n[3] in DECISAO)
    legendas = sum(1 for n in notas if n[3] == "evento")
    puladas = sum(1 for n in notas if n[3] == "pulou")
    return {
        "minutos": fim / 60,
        "decisoes_por_10_min": decisoes / max(fim / 600, 1e-6),
        "maior_vazio_s": vazios[0][0],
        "maior_vazio_em_s": vazios[0][1],
        "vazios_acima_de_90s": sum(1 for v, _ in vazios if v > 90),
        "legendas_puladas_pct": 100 * puladas / max(legendas, 1),
        "parado_s": sum(float(n[4].rstrip("s")) for n in notas if n[3] == "parado"),
        "perdido_s": sum(float(n[4].rstrip("s")) for n in notas if n[3] == "perdido"),
    }


def desenhar(notas, saida):
    from PIL import Image, ImageDraw

    largura, altura, margem = 1600, 420, 60
    fim = max(notas[-1][0], 1.0)
    x = lambda t: margem + (largura - 2 * margem) * t / fim
    imagem = Image.new("RGB", (largura, altura), (250, 248, 242))
    d = ImageDraw.Draw(imagem)
    for k, nome in enumerate(("decisões e ações", "consciência (escuro) e calor (vermelho)", "vazios acima de 90 s")):
        d.text((margem, 14 + k * 130), nome, fill=(60, 60, 60))
        d.line((margem, 130 + k * 130, largura - margem, 130 + k * 130), fill=(200, 196, 186))
    cores = {"escolha": (30, 90, 160), "agiu": (40, 130, 70), "evento": (150, 150, 150)}
    for t, _, _, tipo, _ in notas:
        if tipo in cores:
            alto = 70 if tipo == "escolha" else 45 if tipo == "agiu" else 20
            d.line((x(t), 130 - alto, x(t), 130), fill=cores[tipo], width=2)
    estados = [(t, dict(par.split("=") for par in resto.split())) for t, _, _, tipo, resto in notas if tipo == "estado"]
    for chave, cor in (("consciencia", (40, 40, 40)), ("calor", (190, 50, 40))):
        pontos = [(x(t), 260 - float(e[chave])) for t, e in estados]
        if len(pontos) > 1:
            d.line(pontos, fill=cor, width=2)
    momentos = [0.0] + [n[0] for n in notas if n[3] in ACONTECE] + [fim]
    for a, b in zip(momentos, momentos[1:]):
        if b - a > 90:
            d.rectangle((x(a), 330, x(b), 388), fill=(215, 120, 90))
            d.text((x(a) + 4, 350), f"{b - a:.0f} s", fill=(255, 255, 255))
    for minuto in range(0, int(fim / 60) + 1, max(1, int(fim / 600))):
        d.text((x(minuto * 60) - 6, altura - 22), f"{minuto}'", fill=(110, 110, 110))
    imagem.save(saida)


def sem_tempos(caminho):
    with open(caminho, encoding="utf-8") as arquivo:
        return [linha.split("\t", 1)[1] for linha in arquivo if "\t" in linha]


def main(args):
    if len(args) == 3 and args[0] == "--comparar":
        a, b = sem_tempos(args[1]), sem_tempos(args[2])
        diferentes = [(i, x, y) for i, (x, y) in enumerate(zip(a, b)) if x != y]
        print(f"{len(a)} e {len(b)} linhas, {len(diferentes)} diferentes fora os tempos")
        for i, x, y in diferentes[:10]:
            print(f"  linha {i + 1}:\n    {x.strip()}\n    {y.strip()}")
        return 0 if len(a) == len(b) and not diferentes else 1
    if not args:
        print(__doc__)
        return 2
    notas = ler(args[0])
    for nome, valor in medir(notas).items():
        print(f"{nome:24} {valor:8.1f}")
    if len(args) > 1 and notas:
        desenhar(notas, args[1])
        print("folha em", args[1])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
