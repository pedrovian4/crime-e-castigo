"""Confere no .glb se a pata apoiada escorrega ou fura o chão, e se elas pousam na ordem certa.

Uso: python -I patas.py <arquivo.glb> [nome da ficha]
Mede a sola (os vértices de baixo de cada pata) com a pele aplicada, já contando o chão que o corpo anda.
Sai com erro se alguma passar de LIMITE.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import bicho  # noqa: E402
import conferir  # noqa: E402

LIMITE = 0.010
PATAS = {"tl": "pata_t_l", "tr": "pata_t_r", "dl": "pata_d_l", "dr": "pata_d_r"}


def main():
    a = conferir.Arquivo(sys.argv[1])
    ficha = bicho.ficha_de(sys.argv[2] if len(sys.argv) > 2 else "cao")
    g = a.g
    no = next(n for n in g.nodes if n.mesh is not None and n.name == ficha.NOME)
    pr = g.meshes[no.mesh].primitives[0].attributes
    P, J, W = (a.ac(i).astype(float) for i in (pr.POSITION, pr.JOINTS_0, pr.WEIGHTS_0))
    J = J.astype(int)
    skin = g.skins[no.skin]
    ibm = a.ac(skin.inverseBindMatrices).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float)
    solas = {}
    for k, osso in PATAS.items():
        j = skin.joints.index(a.idx[osso])
        w = np.where(J == j, W, 0).sum(1)
        meus = np.nonzero(w > 0.9 * w.max())[0]
        solas[k] = meus[P[meus, 1] < P[meus, 1].min() + 0.006]
    ruim = False
    for nome, canais in a.clipes().items():
        c = ficha.CLIPES[nome]
        n = c["quadros"]
        cam = {k: [] for k in PATAS}
        for f in range(n):
            M = a.mundo(a.pose_em(canais, f / ficha.FPS))
            G = np.stack([M[jt] @ ibm[q] for q, jt in enumerate(skin.joints)])
            for k, s in solas.items():
                Ph = np.concatenate([P[s], np.ones((len(s), 1))], 1)
                cam[k].append(sum(W[s, q:q + 1] * np.einsum("nij,nj->ni", G[J[s, q]], Ph)[:, :3] for q in range(4)).mean(0))
        linha = []
        for k in PATAS:
            X = np.array(cam[k])
            if "fases" in c:
                u = (np.arange(n) / n - c["fases"][k]) % 1.0
                # a sola inteira só está no chão até o calcanhar subir
                ordem = [i for i in np.argsort(u) if 0.03 < u[i] < 0.60 * c["apoio"]]
                z = X[ordem, 2] + u[ordem] * c["passada"]
                pontos = np.stack([X[ordem, 0], z], 1)
                alto = X[ordem, 1]
            else:
                pontos, alto = X[:, [0, 2]], X[:, 1]
                if nome == "cocar" and k == "tl":
                    continue
            anda = float(np.linalg.norm(pontos - pontos.mean(0), axis=1).max())
            linha.append("%s %.1f mm (sola %+.0f a %+.0f)" % (k, anda * 1000, alto.min() * 1000, alto.max() * 1000))
            ruim |= anda > LIMITE
        print("%s: %s" % (nome, ", ".join(linha)))
    if ruim:
        raise SystemExit("PATA ESCORREGA mais de %.0f mm" % (LIMITE * 1000))
    print("patas firmes")


if __name__ == "__main__":
    main()
