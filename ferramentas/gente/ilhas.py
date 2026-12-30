"""Lista as ilhas (partes soltas) de um asset .obj, para decidir quais remover (faca, emblema...).
Uso: python -I ilhas.py <arquivo.obj>   -> índice, nº de vértices e caixa envolvente de cada ilha
(o índice é o que vai em `remover_ilhas` no personagens.py; coordenadas em decímetros do MakeHuman)."""
import sys


def ilhas_do_obj(caminho):
    verts, faces = [], []
    with open(caminho, encoding="utf-8", errors="replace") as f:
        for l in f:
            if l.startswith("v "):
                verts.append(tuple(float(x) for x in l.split()[1:4]))
            elif l.startswith("f "):
                faces.append([int(t.split("/")[0]) - 1 for t in l.split()[1:]])
    pai = list(range(len(verts)))

    def raiz(a):
        while pai[a] != a:
            pai[a] = pai[pai[a]]
            a = pai[a]
        return a

    for f in faces:
        r = raiz(f[0])
        for v in f[1:]:
            pai[raiz(v)] = r
    grupos = {}
    for i in range(len(verts)):
        grupos.setdefault(raiz(i), []).append(i)
    # ordem estável: maiores primeiro, empate pelo menor índice de vértice
    lista = sorted(grupos.values(), key=lambda g: (-len(g), g[0]))
    return verts, lista


if __name__ == "__main__":
    verts, lista = ilhas_do_obj(sys.argv[1])
    for i, g in enumerate(lista):
        xs = [verts[v][0] for v in g]; ys = [verts[v][1] for v in g]; zs = [verts[v][2] for v in g]
        print("%2d  %5d verts  x %6.2f..%6.2f  y(altura) %6.2f..%6.2f  z %6.2f..%6.2f" % (
            i, len(g), min(xs), max(xs), min(ys), max(ys), min(zs), max(zs)))
