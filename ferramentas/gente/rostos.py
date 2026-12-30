"""Rostos vivos: os alvos de forma dos modelos de perto.

    piscar   as duas pálpebras fechadas
    boca     boca aberta como em A, queixo um pouco caído
    sorriso  cantos da boca puxados, bochechas sobem
    cenho    sobrancelhas franzidas
    bico     lábios juntos e para a frente, como em O e U
    larga    lábios esticados, como em E, I e S
    fechada  lábios apertados, como em M, B e P
    aflicao  testa erguida no meio e cantos da boca caídos
    espanto  sobrancelhas no alto e olhos arregalados
    nojo     nariz franzido e lábio de cima erguido
    olho_*   o globo do olho virado para a esquerda e a direita (da própria pessoa), para cima e para baixo

O giro do olho é alvo de forma, e não osso: não cria entidade no jogo nem pede shader próprio, e vale
sozinho no passe de profundidade. Ver girar_olhos().

Cada alvo do rosto é uma soma de "unidades" de expressão do próprio MakeHuman (um arquivo .target por músculo,
que vem com o MPFB). O caminho dentro do montador:

  1. medir(base): logo depois de criar o humano, lê as unidades como deslocamento por vértice da malha
     base e combina nas expressões (com a pálpebra ajustada ao olho de cada personagem).
  2. gravar(obj, desl): guarda os deslocamentos como atributos por vértice. Atributo sobrevive a corte
     de faces, decimação e junção de malhas; shape key não (o decimador recusa malha com shape key).
  3. da_ligacao(mhclo, D): as peças (sobrancelha, cílios, barba, dentes, língua, lenço amarrado no
     queixo) seguem a pele pela mesma ligação .mhclo que as prende ao corpo. A língua é exceção na
     boca aberta: seguir_maxilar() a faz cair com os dentes de baixo.
  4. protegidos(obj): vértices que se mexem; o decimador não toca neles.
  5. virar_alvos(malha, escala): já com tudo junto e na altura final, os atributos viram shape keys
     na ordem de NOMES e somem. O exportador glTF grava cada um como morph target (só POSITION).
"""
import os

import numpy as np

EXPRESSOES = ("piscar", "boca", "sorriso", "cenho", "bico", "larga", "fechada", "aflicao", "espanto", "nojo")
# giro do olho com peso 1, em graus; os mesmos números estão em src/povo/rosto.rs
GIRO_LADO, GIRO_ALTO = 30.0, 22.0
OLHOS = ("olho_esq", "olho_dir", "olho_cima", "olho_baixo")
NOMES = EXPRESSOES + OLHOS
PREFIXO = "expr_"

# expressão -> unidades do MakeHuman (expression/units/caucasian/<nome>.target.gz) e peso de cada uma
RECEITA = {
    "piscar": (("eye-left-closure", 1.0), ("eye-right-closure", 1.0)),
    "boca": (("mouth-open", 0.55),),
    "sorriso": (("mouth-corner-puller", 0.9), ("mouth-elevation", 0.25)),
    "cenho": (("eyebrows-left-down", 1.0), ("eyebrows-right-down", 1.0), ("nose-compression", 0.35)),
    "bico": (("mouth-pursing", 0.7), ("mouth-protusion", 0.4)),
    "larga": (("mouth-retraction", 0.5), ("mouth-part-later", 0.4)),
    "fechada": (("mouth-compression", 0.8),),
    "aflicao": (("eyebrows-left-inner-up", 1.0), ("eyebrows-right-inner-up", 1.0), ("mouth-depression", 0.3)),
    "espanto": (("eyebrows-left-up", 0.8), ("eyebrows-right-up", 0.8), ("eye-left-opened-up", 0.9), ("eye-right-opened-up", 0.9)),
    "nojo": (("nose-left-elevation", 0.7), ("nose-right-elevation", 0.7), ("mouth-elevation", 0.4)),
}
MINIMO = 5e-5        # deslocamento menor que 0,05 mm é ruído: vira zero (o alvo fica esparso)


def _coords(bloco, n):
    a = np.zeros(n * 3, np.float32)
    bloco.foreach_get("co", a)
    return a.reshape(-1, 3)


def _posicoes(base):
    """(malha padrão, malha deste personagem com todos os alvos de corpo e rosto ligados)."""
    n = len(base.data.vertices)
    if not base.data.shape_keys:
        p = _coords(base.data.vertices, n)
        return p, p
    p0 = _coords(base.data.shape_keys.reference_key.data, n)
    k = base.shape_key_add(name="tmp_mistura", from_mix=True)
    p = _coords(k.data, n)
    base.shape_key_remove(k)
    return p0, p


def _unidade(base, TargetService, caminho):
    """Deslocamento (n, 3) de uma unidade de expressão, lido pelo próprio MPFB (mesmos eixos e escala
    dos outros alvos) e sem deixar rastro na malha."""
    n = len(base.data.vertices)
    k = TargetService.load_target(base, caminho, weight=0.0, name="tmp_expr")
    d = _coords(k.data, n) - _coords(base.data.shape_keys.reference_key.data, n)
    base.shape_key_remove(k)
    return d


def _fator_palpebra(p0, p, du, pele):
    """Quanto da unidade "fechar o olho" este olho precisa. A unidade foi feita para o olho padrão; num
    olho menor ou mais aberto ela sobraria ou faltaria. Acha na malha padrão os pares (borda de cima,
    borda de baixo) que se encontram com o olho fechado e resolve, por mínimos quadrados, o fator que
    faz os mesmos pares se encontrarem neste rosto. Devolve (fator, nº de pares)."""
    mag = np.linalg.norm(du, axis=1)
    mx = float(mag[pele].max()) if pele.any() else 0.0      # só a pele: os cílios auxiliares mexem mais que ela
    if mx < 1e-6:
        return 1.0, 0
    cima = np.nonzero((mag > 0.75 * mx) & pele)[0]
    fechado = p0 + du
    centro = fechado[cima].mean(0)
    perto = np.nonzero((mag < 0.4 * mx) & pele & (np.linalg.norm(fechado - centro, axis=1) < 0.03))[0]
    if len(cima) < 3 or len(perto) < 3:
        return 1.0, 0
    num = den = 0.0
    pares = 0
    for s in cima:
        dist = np.linalg.norm(fechado[perto] - fechado[s], axis=1)
        j = int(dist.argmin())
        if dist[j] > 0.0025:
            continue
        c = perto[j]
        a = p[s] - p[c]
        b = du[s] - du[c]
        num += float(a @ b)
        den += float(b @ b)
        pares += 1
    if pares < 3 or den < 1e-12:
        return 1.0, pares
    return float(min(1.7, max(0.45, -num / den))), pares


def medir(base, TargetService, pasta_unidades, registrar=print):
    """{expressão: deslocamento (n, 3) por vértice da malha base inteira, em metros da malha}.
    A malha base inclui as malhas auxiliares (a dos cílios, a dos dentes, a da língua), que os alvos do
    MakeHuman também mexem: é por elas que as peças acompanham."""
    p0, p = _posicoes(base)
    n = len(base.data.vertices)
    i_pele = base.vertex_groups["body"].index
    pele = np.array([any(g.group == i_pele for g in v.groups) for v in base.data.vertices])
    cache = {}

    def unidade(nome):
        if nome not in cache:
            caminho = os.path.join(pasta_unidades, nome + ".target.gz")
            if not os.path.isfile(caminho):
                raise FileNotFoundError("unidade de expressão não encontrada: %s" % caminho)
            cache[nome] = _unidade(base, TargetService, caminho)
        return cache[nome]

    # régua do rosto: distância entre os olhos, neste personagem e na malha padrão (criança tem cabeça
    # menor; as unidades são do tamanho de um adulto)
    def olho(nome, pos):
        d = np.linalg.norm(unidade(nome), axis=1) * pele
        mais = np.argsort(-d)[:10]
        return pos[mais].mean(0)

    regua0 = float(np.linalg.norm(olho("eye-left-closure", p0) - olho("eye-right-closure", p0)))
    regua = float(np.linalg.norm(olho("eye-left-closure", p) - olho("eye-right-closure", p)))
    geral = regua / max(regua0, 1e-6)
    notas = ["rosto %.2f× o padrão" % geral]
    desl = {}
    for nome in EXPRESSOES:
        d = np.zeros((n, 3), np.float32)
        for un, peso in RECEITA[nome]:
            du = unidade(un)
            f = geral
            if un.endswith("-closure"):
                f, pares = _fator_palpebra(p0, p, du, pele)
                notas.append("%s ×%.2f (%d pares)" % (un, f, pares))
            d += du * (peso * f)
        desl[nome] = d
    registrar("expressões: " + ", ".join(notas))
    return desl


def girar_olhos(obj):
    """Grava em `obj` (os dois globos) o deslocamento de cada giro de OLHOS. O centro de cada olho sai de
    uma esfera ajustada aos seus vértices. Devolve [(centro, raio, maior desvio da esfera)], em metros."""
    x = _coords(obj.data.vertices, len(obj.data.vertices)).astype(np.float64)
    meio = (x[:, 0].min() + x[:, 0].max()) / 2
    desl = {nome: np.zeros((len(x), 3), np.float32) for nome in OLHOS}
    medidas = []
    for lado in (x[:, 0] > meio, x[:, 0] <= meio):
        q = x[lado]
        w, *_ = np.linalg.lstsq(np.c_[2 * q, np.ones(len(q))], (q ** 2).sum(1), rcond=None)
        centro = w[:3]
        raio = float(np.sqrt(w[3] + centro @ centro))
        v = q - centro
        medidas.append((centro, raio, float(np.abs(np.linalg.norm(v, axis=1) - raio).max())))
        # a pessoa olha para -Y, com +X à sua esquerda e Z para cima
        for nome, eixo, graus in (("olho_esq", "z", GIRO_LADO), ("olho_dir", "z", -GIRO_LADO),
                                  ("olho_cima", "x", -GIRO_ALTO), ("olho_baixo", "x", GIRO_ALTO)):
            c, s = np.cos(np.radians(graus)), np.sin(np.radians(graus))
            m = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]] if eixo == "z" else [[1, 0, 0], [0, c, -s], [0, s, c]])
            desl[nome][lado] = v @ m.T - v
    gravar(obj, desl)
    return medidas


def gravar(obj, desl):
    """Guarda os deslocamentos (dict nome -> (n, 3)) como atributos por vértice de `obj`."""
    me = obj.data
    n = len(me.vertices)
    for nome in NOMES:
        d = desl.get(nome)
        if d is None:
            continue
        assert d.shape == (n, 3), "deslocamento de %s não bate com %s" % (nome, obj.name)
        a = me.attributes.get(PREFIXO + nome) or me.attributes.new(PREFIXO + nome, "FLOAT_VECTOR", "POINT")
        a.data.foreach_set("vector", np.ascontiguousarray(d, np.float32).ravel())


def ler(obj, nome):
    """Deslocamento (n, 3) gravado em `obj` para a expressão, ou zeros."""
    me = obj.data
    n = len(me.vertices)
    d = np.zeros(n * 3, np.float32)
    a = me.attributes.get(PREFIXO + nome)
    if a is not None and a.domain == "POINT" and len(a.data) == n:
        a.data.foreach_get("vector", d)
    return d.reshape(-1, 3)


def limpar(obj):
    me = obj.data
    for nome in NOMES:
        a = me.attributes.get(PREFIXO + nome)
        if a is not None:
            me.attributes.remove(a)


def ligacao(caminho_mhclo):
    """Lê a seção "verts" de um .mhclo: para cada vértice da peça, os três vértices do corpo a que ele
    está preso e os pesos. Devolve (índices (n, 3), pesos (n, 3))."""
    idx, pesos = [], []
    lendo = False
    with open(caminho_mhclo, encoding="utf-8", errors="replace") as f:
        for linha in f:
            w = linha.split()
            if not w:
                lendo = False
                continue
            if lendo:
                if not w[0].isnumeric():
                    lendo = False
                    continue
                if len(w) == 1:
                    v = int(w[0])
                    idx.append((v, v, v))
                    pesos.append((1.0, 0.0, 0.0))
                else:
                    idx.append((int(w[0]), int(w[1]), int(w[2])))
                    pesos.append((float(w[3]), float(w[4]), float(w[5])))
            elif w[0] == "verts" and len(w) > 1:
                lendo = True
    return np.array(idx, np.int64).reshape(-1, 3), np.array(pesos, np.float32).reshape(-1, 3)


def da_ligacao(caminho_mhclo, desl_base, n_vertices):
    """Deslocamento de cada vértice de uma peça, herdado do corpo pela ligação .mhclo.
    Devolve {nome: (n, 3)} só com as expressões que mexem a peça (vazio se nenhuma mexe)."""
    idx, pesos = ligacao(caminho_mhclo)
    if len(idx) != n_vertices:
        return {}
    n_base = len(next(iter(desl_base.values())))
    if idx.max() >= n_base:
        return {}
    saida = {}
    for nome, d in desl_base.items():
        m = (d[idx[:, 0]] * pesos[:, 0:1] + d[idx[:, 1]] * pesos[:, 1:2] + d[idx[:, 2]] * pesos[:, 2:3]).astype(np.float32)
        if float(np.abs(m).max()) > MINIMO:
            saida[nome] = m
    return saida


def seguir_maxilar(obj, guia, nome="boca"):
    """Faz `obj` (a língua) cair junto com os dentes de baixo de `guia` na expressão `nome`.
    A unidade "mouth-open" do MakeHuman abaixa o maxilar e os dentes de baixo, mas deixa a língua onde
    estava: com a boca aberta ela ficava flutuando na altura dos dentes de cima. O movimento do maxilar é
    uma rotação pequena, ou seja, um campo afim d(x) = x·M + t: ajusta M e t nos vértices do guia que
    mais descem e aplica aos vértices de `obj`. Devolve o deslocamento máximo aplicado (0 se não deu)."""
    d = ler(guia, nome)
    mag = np.linalg.norm(d, axis=1)
    teto = float(mag.max()) if len(mag) else 0.0
    if teto < 20 * MINIMO:
        return 0.0
    sel = mag > 0.5 * teto
    if int(sel.sum()) < 12:
        return 0.0
    x = _coords(guia.data.vertices, len(guia.data.vertices))
    a = np.c_[x[sel], np.ones(int(sel.sum()), np.float32)].astype(np.float64)
    w, *_ = np.linalg.lstsq(a, d[sel].astype(np.float64), rcond=None)
    xo = _coords(obj.data.vertices, len(obj.data.vertices))
    novo = (np.c_[xo, np.ones(len(xo), np.float32)].astype(np.float64) @ w).astype(np.float32)
    m = np.linalg.norm(novo, axis=1)
    passa = m > teto                       # longe do guia a extrapolação não pode passar do próprio maxilar
    novo[passa] *= (teto / m[passa])[:, None]
    gravar(obj, {nome: novo})
    return float(np.linalg.norm(novo, axis=1).max())


def protegidos(obj, aneis=2):
    """Índices dos vértices que alguma expressão mexe, mais `aneis` voltas de vizinhos."""
    me = obj.data
    n = len(me.vertices)
    mexe = np.zeros(n, bool)
    for nome in NOMES:
        mexe |= np.linalg.norm(ler(obj, nome), axis=1) > MINIMO
    if not mexe.any():
        return []
    arestas = np.zeros(len(me.edges) * 2, np.int64)
    me.edges.foreach_get("vertices", arestas)
    arestas = arestas.reshape(-1, 2)
    for _ in range(aneis):
        toca = mexe[arestas[:, 0]] | mexe[arestas[:, 1]]
        mexe[arestas[toca].ravel()] = True
    return np.nonzero(mexe)[0].tolist()


def faces_vivas(malha, miudo=1500):
    """Máscara por face: quem entra na malha com alvos. Só as faces que alguma expressão mexe; o que
    sobra do mesmo material vai com elas se for pouco (menos de `miudo` triângulos), porque não paga um
    desenho a mais."""
    me = malha.data
    mexe = np.zeros(len(me.vertices), bool)
    for nome in NOMES:
        mexe |= np.linalg.norm(ler(malha, nome), axis=1) > MINIMO
    viva = np.array([any(mexe[i] for i in pol.vertices) for pol in me.polygons], bool)
    material = np.array([pol.material_index for pol in me.polygons])
    tris = np.array([len(pol.vertices) - 2 for pol in me.polygons])
    for m in np.unique(material):
        dele = material == m
        if tris[dele & viva].sum() < 150:
            viva &= ~dele                  # a ponta do xale que o queixo mal empurra não vale um desenho
        elif tris[dele & ~viva].sum() < miudo:
            viva |= dele
    return viva


def virar_alvos(malha, escala=1.0):
    """Atributos -> shape keys, na ordem de NOMES (é a ordem dos morph targets no glTF).
    Devolve {nome: (vértices que mexem, deslocamento máximo em metros)}."""
    me = malha.data
    n = len(me.vertices)
    base = np.zeros(n * 3, np.float32)
    me.vertices.foreach_get("co", base)
    base = base.reshape(-1, 3)
    desl = {}
    for nome in NOMES:
        d = ler(malha, nome) * float(escala)
        d[np.linalg.norm(d, axis=1) < MINIMO] = 0.0
        desl[nome] = d
    limpar(malha)
    if me.shape_keys is None:
        malha.shape_key_add(name="Basis", from_mix=False)
    medidas = {}
    for nome in NOMES:
        k = malha.shape_key_add(name=nome, from_mix=False)
        k.data.foreach_set("co", (base + desl[nome]).ravel())
        k.value = 0.0
        mag = np.linalg.norm(desl[nome], axis=1)
        medidas[nome] = (int((mag > 0).sum()), float(mag.max()) if n else 0.0)
    me.update()
    return medidas
