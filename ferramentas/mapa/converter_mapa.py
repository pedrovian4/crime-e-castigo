"""Converte o OpenStreetMap de hoje no mapa do jogo (Petersburgo, julho de 1865).

Uso: python -m venv .venv && .venv/bin/pip install shapely
     ferramentas/mapa/baixar_mapa.sh && .venv/bin/python ferramentas/mapa/converter_mapa.py
"""
import glob, heapq, json, math, struct
from collections import defaultdict
from pathlib import Path

import shapely
from shapely import STRtree
from shapely.geometry import LineString, MultiLineString, Point, Polygon, box
from shapely.ops import linemerge, polygonize, unary_union

RAIZ = Path(__file__).resolve().parents[2]
LAT0, LON0 = 59.9265, 30.3105
KX, KZ = 111320 * math.cos(math.radians(LAT0)), 111320
BLOCO = 128.0
Q = 0.05  # metros por unidade no arquivo


def xz(lat, lon):
    return (lon - LON0) * KX, -(lat - LAT0) * KZ


MUNDO = box(*xz(59.898, 30.262)[:1], xz(59.960, 0)[1], xz(0, 30.386)[0], xz(59.898, 0)[1])

# id: (nome, alvo do olhar, ponto de vista). O ponto de vista é puxado para a rua mais próxima.
LUGARES = {
    "stoliarny": ("Travessa S., casa de Raskólnikov", (59.92768, 30.31095), (59.92742, 30.31150)),
    "ponte_kokushkin": ("Ponte Kokúchkin", (59.92582, 30.31363), (59.92625, 30.31330)),
    "siennaia": ("Praça Siénnaia", (59.92690, 30.31850), (59.92640, 30.31735)),
    "sadovaia": ("Rua Sadóvaia", (59.92640, 30.31720), (59.92480, 30.31430)),
    "beco_k": ("Beco K.", (59.92520, 30.31480), (59.92570, 30.31370)),
    "tairov": ("Beco Tairov", (59.92530, 30.31640), (59.92585, 30.31530)),
    "canal": ("Canal de Iecaterina", (59.92560, 30.30560), (59.92640, 30.30750)),
    "ponte_vozniessienski": ("Ponte Vozniessiénski", (59.92648, 30.30812), (59.92600, 30.30830)),
    "velha": ("Casa da velha agiota", (59.92480, 30.30310), (59.92520, 30.30330)),
    "sonia": ("Casa de Sônia", (59.92690, 30.31030), (59.92660, 30.31030)),
    "delegacia": ("Delegacia", (59.92525, 30.31520), (59.92500, 30.31560)),
    "taberna": ("Taberna de Marmieládov", (59.92760, 30.31720), (59.92730, 30.31690)),
    "palais": ("Palais de Cristal", (59.92620, 30.31850), (59.92640, 30.31790)),
    "vozniessienski": ("Avenida Vozniessiénski", (59.93740, 30.30850), (59.92950, 30.30830)),
    "esconderijo": ("Pátio da pedra", (59.93080, 30.30800), (59.93080, 30.30840)),
    "iussupov": ("Jardim de Iussúpov", (59.92298, 30.31312), (59.92420, 30.31370)),
    "isaac": ("Catedral de São Isaac", (59.93408, 30.30616), (59.93190, 30.30720)),
    "nieva": ("Rio Nievá", (59.93408, 30.30616), (59.93560, 30.28950)),
    "inverno": ("Palácio de Inverno", (59.94047, 30.31379), (59.93850, 30.31530)),
    "nievski": ("Avenida Niévski", (59.93740, 30.30850), (59.93560, 30.32150)),
    "knop": ("Armarinho de Knop", (59.93600, 30.31950), (59.93590, 30.32020)),
    "loja_inglesa": ("Loja inglesa", (59.93800, 30.31710), (59.93770, 30.31750)),
    "dussot": ("Restaurante Dussot", (59.93560, 30.31430), (59.93590, 30.31470)),
    "mikhailovski": ("Palácio de Mikháilovski", (59.93872, 30.33231), (59.93720, 30.33200)),
    "campo_marte": ("Campo de Marte", (59.94359, 30.33166), (59.94250, 30.32920)),
    "jardim_verao": ("Jardim de Verão", (59.94459, 30.33510), (59.94430, 30.33300)),
    "ponte_egito": ("Ponte do Egito", (59.91691, 30.29726), (59.91740, 30.29800)),
    "cinco_esquinas": ("As Cinco Esquinas", (59.92740, 30.34490), (59.92790, 30.34560)),
    "areias": ("Nas Areias", (59.93780, 30.37450), (59.93620, 30.37300)),
    "vassilievski": ("Ilha de São Basílio", (59.94350, 30.28350), (59.94200, 30.28000)),
    "tutchkov": ("Ponte Tutchkov, Pequeno Nievá", (59.95150, 30.28750), (59.94800, 30.28450)),
    "petersburgskaia": ("Flanco de Petersburgo", (59.95400, 30.30250), (59.95410, 30.29950)),
    "grande_avenida": ("Grande Avenida", (59.95760, 30.29900), (59.95350, 30.29250)),
    "torre_bombeiros": ("Torre dos bombeiros", (59.95440, 30.29500), (59.95400, 30.29420)),
    # Fora do recorte na vida real: comprimidos para a borda do mapa.
    "cemiterio": ("Cemitério São Mitrofan", (59.90300, 30.29720), (59.90330, 30.29960)),
    "aguas_minerais": ("Jardim Águas Minerais", (59.95840, 30.30700), (59.95780, 30.30700)),
    "udielnaia": ("Udiélnaia", (59.95750, 30.37700), (59.95650, 30.37700)),
    "vladimirka": ("Vladímirka", (59.90100, 30.38200), (59.90300, 30.37950)),
}
# Terreno aberto para os cenários modelados à mão: (lugar ou coordenada, raio, vira grama).
CLAREIRAS = [
    ("cemiterio", 95, True), ("aguas_minerais", 75, True), ("udielnaia", 100, True),
    ("vladimirka", 170, True), ((59.92690, 30.31850), 52, False), ((59.95440, 30.29500), 16, False),
    ((59.92712, 30.32035), 30, False),
]
# Altura do ponto para onde a câmera olha em cada lugar (padrão: 6 m).
ALTURAS = {"isaac": 50, "nieva": 60, "inverno": 12, "torre_bombeiros": 16, "iussupov": 30, "vozniessienski": 40,
           "nievski": 40, "mikhailovski": 10, "siennaia": 14, "cemiterio": 9, "palais": 14}
MARCOS_FIXOS = {"almirantado": (59.93752, 30.30857), "coluna": (59.93903, 30.31580), "salvador": (59.92712, 30.32035),
                "pedro_paulo": (59.95020, 30.31647)}
MARCOS_OSM = {3229838: "isaac"}
MURALHA = {227969}
OMITIR = {3229838, 2594681, 2594682}  # São Isaac e catedral de Pedro e Paulo: modeladas em código
PALACIOS = {69424, 2612859, 1502547, 11763697, 1147588, 238571}
FORA_DE_EPOCA = {"service", "garage", "garages", "roof", "kiosk", "storage_tank", "construction",
                 "guardhouse", "industrial", "hangar", "toilets", "carport", "shed", "ruins"}
MEIA_LARGURA = {"primary": 8.5, "trunk": 8.5, "secondary": 7.0, "tertiary": 6.0, "primary_link": 4.0}


def carregar(padrao):
    vistos = {}
    for f in sorted(glob.glob(str(RAIZ / "dados-osm" / padrao))):
        for e in json.load(open(f, encoding="utf8"))["elements"]:
            vistos[e["type"], e["id"]] = e
    return list(vistos.values())


def linha(pontos):
    return [xz(p["lat"], p["lon"]) for p in pontos if p]


def area(e):
    """Contorno de um way fechado ou de uma relation multipolígono."""
    if e["type"] == "way":
        p = linha(e["geometry"])
        return shapely.make_valid(Polygon(p)) if len(p) >= 4 else None
    partes = {"outer": [], "inner": []}
    for m in e["members"]:
        p = linha(m.get("geometry") or [])
        if len(p) >= 2:
            partes["inner" if m.get("role") == "inner" else "outer"].append(LineString(p))
    fora = unary_union(list(polygonize(unary_union(partes["outer"])))) if partes["outer"] else None
    if fora is None or fora.is_empty:
        return None
    dentro = unary_union(list(polygonize(unary_union(partes["inner"])))) if partes["inner"] else Polygon()
    return shapely.make_valid(fora.difference(dentro))


def poligonos(g, minimo=0.5):
    if g is None or g.is_empty:
        return []
    return [p for p in getattr(g, "geoms", [g]) for p in (poligonos(p, minimo) if hasattr(p, "geoms") else [p])
            if p.geom_type == "Polygon" and p.area > minimo]


def linhas(g):
    if g.is_empty:
        return []
    if g.geom_type == "LineString":
        return [g]
    return [l for p in getattr(g, "geoms", []) for l in linhas(p)]


def cortar(g, caixa):
    return g.intersection(caixa) if g.intersects(caixa) else Polygon()


def main():
    bruto = carregar("ruas.json")
    tem = lambda k, v=None: [e for e in bruto if k in e["tags"] and (v is None or e["tags"][k] in v)]
    vias = [e for e in tem("highway") if e["type"] == "way" and e["tags"].get("tunnel", "no") == "no"
            and e["tags"].get("area") != "yes"]
    print("lendo áreas")
    agua = unary_union([a for e in tem("natural", {"water"}) if (a := area(e))]).intersection(MUNDO)
    agua = agua.buffer(0.2).buffer(-0.2).simplify(0.25)
    clareiras = [(Point(xz(*(LUGARES[c][1] if isinstance(c, str) else c))).buffer(r), g) for c, r, g in CLAREIRAS]
    mata = unary_union([c for c, g in clareiras if g]).difference(agua)

    meia = lambda e: MEIA_LARGURA.get(e["tags"]["highway"], 4.5)
    ruas = unary_union([LineString(linha(e["geometry"])).buffer(meia(e), quad_segs=3) for e in vias])
    faixas = [LineString(linha(e["geometry"])).buffer(2.6, quad_segs=2) for e in vias]
    corredor = unary_union(faixas)
    faixa_arv = STRtree(faixas)
    pracas = unary_union([a for e in tem("place", {"square"}) if (a := area(e))] + [c for c, g in clareiras if not g])
    pontes = unary_union(
        [LineString(linha(e["geometry"])).buffer(meia(e) + 1.5, cap_style="square") for e in vias
         if e["tags"].get("bridge", "no") != "no"]
        + [a for e in tem("man_made", {"bridge"}) if (a := area(e))]
        + [corredor.buffer(0.6)]).intersection(agua).buffer(0.3)

    print("lendo prédios")
    abertas = unary_union([c for c, _ in clareiras])
    predios, marcos = [], {}
    for e in carregar("predios-*.json"):
        t = e["tags"]
        if e["id"] in MARCOS_OSM:
            q = list(area(e).minimum_rotated_rectangle.exterior.coords)
            a, b = math.dist(q[0], q[1]), math.dist(q[1], q[2])
            i = 0 if a >= b else 1
            marcos[MARCOS_OSM[e["id"]]] = ((q[0][0] + q[2][0]) / 2, (q[0][1] + q[2][1]) / 2, max(a, b) / 2, min(a, b) / 2,
                                           math.atan2(q[i + 1][1] - q[i][1], q[i + 1][0] - q[i][0]))
        if t["building"] in FORA_DE_EPOCA or e["id"] in OMITIR:
            continue
        g = area(e)
        if g is None or g.is_empty or g.intersects(abertas):
            continue
        cortes = faixa_arv.query(g, "intersects")
        if len(cortes):  # toda rua fica com pelo menos 5 m livres, mesmo sob arcos
            g = g.difference(unary_union([faixas[i] for i in cortes]))
        for p in poligonos(g.simplify(0.35), 30):
            c = p.representative_point()
            if not MUNDO.contains(c):
                continue
            try:
                andares = int(float(t.get("building:levels", 0)))
            except ValueError:
                andares = 0
            sorte = (e["id"] * 2654435761 >> 7) & 0xFFFF
            lado_norte = c.y < -2560 and c.x < 1100
            areias = c.x > 3200 and c.y < -500
            if e["id"] in MURALHA:
                estilo, andares = 4, 3
            elif e["id"] in PALACIOS:
                estilo, andares = 3, 3
            elif lado_norte or areias:  # casinhas de madeira, como na caminhada de Svidrigáilov
                estilo, andares = (2, 1 + sorte % 2) if sorte % 5 or lado_norte else (0, 3)
            elif -2300 < c.y < -780 and c.x > -500:
                estilo, andares = 1, min(max(andares, 3), 4)
            else:
                estilo, andares = 0, min(andares or 3 + sorte % 3, 5)
            predios.append((p, max(andares, 1), estilo, sorte % 251))
    arvore = STRtree([p[0] for p in predios])
    # Construções dentro d'água ou no meio da rua são de outra época.
    predios = [p for p in predios if p[0].intersection(ruas).area < 0.35 * p[0].area
               and not agua.contains(p[0].representative_point())]
    arvore = STRtree([p[0] for p in predios])
    print(len(predios), "prédios")

    terra = MUNDO.difference(agua)
    rua = unary_union([ruas, pracas]).intersection(terra).simplify(0.15)
    marte = unary_union([a for e in tem("leisure") if "Марсово" in e["tags"].get("name", "") and (a := area(e))])
    estrada = LineString([xz(*LUGARES["vladimirka"][2]), xz(*LUGARES["vladimirka"][1])]).buffer(8)
    areia = unary_union([marte, estrada]).intersection(terra).difference(rua).simplify(0.3)
    verde = unary_union([unary_union([a for e in tem("leisure") if (a := area(e)) and a.area > 900]),
                         mata]).intersection(terra).difference(rua).difference(areia).buffer(-0.4).simplify(0.4)
    alto = terra.difference(rua).difference(verde).difference(areia)
    margem = agua.boundary.difference(pontes.buffer(0.05)).difference(MUNDO.boundary.buffer(1)).difference(corredor)
    guarda = pontes.boundary.intersection(agua.buffer(-0.35))
    meio_fio = rua.boundary.intersection(unary_union([alto.buffer(0.05)]))

    print("grafo de ruas")
    nos, ids, arestas = [], {}, []

    def no(p):
        k = round(p[0], 1), round(p[1], 1)
        if k not in ids:
            ids[k] = len(nos)
            nos.append(k)
        return ids[k]

    dentro = MUNDO.buffer(-12)
    shapely.prepare(dentro)
    for e in vias:
        p = linha(e["geometry"])
        for a, b in zip(p, p[1:]):
            if a != b and dentro.contains(Point(a)) and dentro.contains(Point(b)):
                arestas.append((no(a), no(b), meia(e)))
    viz = defaultdict(list)
    for a, b, _ in arestas:
        d = math.dist(nos[a], nos[b])
        viz[a].append((b, d)); viz[b].append((a, d))
    # Só a componente principal: pedestre nenhum nasce numa rua solta.
    grupo, resto = set(), set(viz)
    while resto:
        pilha, atual = [resto.pop()], set()
        while pilha:
            n = pilha.pop(); atual.add(n)
            for v, _ in viz[n]:
                if v in resto:
                    resto.discard(v); pilha.append(v)
        grupo = max(grupo, atual, key=len)
    arestas = [a for a in arestas if a[0] in grupo]
    segs = [LineString([nos[a], nos[b]]) for a, b, _ in arestas]
    indice = STRtree(segs)

    def na_rua(p):
        ponto = Point(p)
        i = int(indice.nearest(ponto))
        return segs[i].interpolate(segs[i].project(ponto)), i

    def rota(p, q):
        (pa, ia), (pb, ib) = na_rua(p), na_rua(q)
        fim = {n: pb.distance(Point(nos[n])) for n in arestas[ib][:2]}
        dist = {n: pa.distance(Point(nos[n])) for n in arestas[ia][:2]}
        antes, fila = {}, [(d, n) for n, d in dist.items()]
        heapq.heapify(fila)
        melhor, ultimo = math.inf, None
        while fila:
            d, n = heapq.heappop(fila)
            if d > dist[n] or d >= melhor:
                continue
            if n in fim and d + fim[n] < melhor:
                melhor, ultimo = d + fim[n], n
            for v, w in viz[n]:
                if d + w < dist.get(v, math.inf):
                    dist[v], antes[v] = d + w, n
                    heapq.heappush(fila, (d + w, v))
        c = [ultimo]
        while c[-1] in antes:
            c.append(antes[c[-1]])
        return [pa.coords[0]] + [nos[n] for n in reversed(c)] + [pb.coords[0]]

    lugares = {}
    for k, (nome, alvo, vista) in LUGARES.items():
        p = na_rua(xz(*vista))[0]
        lugares[k] = (nome, xz(*alvo), (p.x, p.y))
    caminho = rota(lugares["stoliarny"][2], lugares["velha"][2])
    comprimento = LineString(caminho).length
    print(f"rota do ensaio: {comprimento:.0f} m, passo de {comprimento / 730:.3f} m")

    print("cortando em blocos")
    x0, z0, x1, z1 = MUNDO.bounds
    blocos = defaultdict(lambda: {"sup": [[] for _ in range(6)], "lin": [[] for _ in range(3)],
                                  "pre": [], "arv": [], "lam": []})
    ch = lambda x, z: (math.floor(x / BLOCO), math.floor(z / BLOCO))
    for p in predios:
        c = p[0].centroid
        blocos[ch(c.x, c.y)]["pre"].append(p)
    camadas = [rua, alto, verde, agua, pontes, areia]
    partes = [poligonos(c) for c in camadas]
    arvs = [STRtree(p) for p in partes]
    tracos = [linhas(shapely.line_merge(g) if g.geom_type != "LineString" else g) for g in (meio_fio, margem, guarda)]
    targ = [STRtree(t) for t in tracos]
    for i in range(ch(x0, 0)[0], ch(x1, 0)[0] + 1):
        for j in range(ch(0, z0)[1], ch(0, z1)[1] + 1):
            caixa = box(i * BLOCO, j * BLOCO, (i + 1) * BLOCO, (j + 1) * BLOCO)
            b = blocos[i, j]
            for k in range(6):
                for n in arvs[k].query(caixa):
                    b["sup"][k] += poligonos(cortar(partes[k][n], caixa), 0.3)
            for k in range(3):
                for n in targ[k].query(caixa):
                    b["lin"][k] += [l for l in linhas(cortar(tracos[k][n], caixa)) if l.length > 0.1]

    print("árvores e lampiões")
    passo_arv = 11.0
    livres = verde.buffer(-2.0)
    campo = Point(xz(59.94359, 30.33166)).buffer(230)   # praça de armas: sem árvores
    livres = livres.difference(campo.intersection(box(xz(0, 30.3290)[0], xz(59.9452, 0)[1], xz(0, 30.3338)[0], xz(59.9420, 0)[1])))
    livres = livres.difference(unary_union([Point(xz(*LUGARES[k][1])).buffer(r) for k, r in
                                            (("cemiterio", 60), ("aguas_minerais", 45), ("udielnaia", 62))]))
    livres = livres.difference(LineString([lugares["vladimirka"][2], lugares["vladimirka"][1]]).buffer(9))
    for p in poligonos(livres, 20):
        ax, az, bx, bz = p.bounds
        shapely.prepare(p)
        for i in range(math.floor(ax / passo_arv), math.ceil(bx / passo_arv) + 1):
            for j in range(math.floor(az / passo_arv), math.ceil(bz / passo_arv) + 1):
                h = (i * 73856093 ^ j * 19349663) & 0xFFFFFF
                x, z = (i + (h % 100) / 140) * passo_arv, (j + (h // 100 % 100) / 140) * passo_arv
                if h % 7 and p.contains(Point(x, z)) and not len(arvore.query(Point(x, z).buffer(3), "intersects")):
                    blocos[ch(x, z)]["arv"].append((x, z, h % 256))
    ocupado = set()
    for a, b, m in arestas:
        s = LineString([nos[a], nos[b]])
        if s.length < 14:
            continue
        ux, uz = (nos[b][0] - nos[a][0]) / s.length, (nos[b][1] - nos[a][1]) / s.length
        for n in range(1, int(s.length // 32) + 1 or 2):
            q = s.interpolate(n * s.length / (int(s.length // 32) + 1 or 2))
            lado = 1 if n % 2 else -1
            x, z = q.x - uz * (m + 0.5) * lado, q.y + ux * (m + 0.5) * lado
            cel = round(x / 20), round(z / 20)
            pt = Point(x, z)
            if cel in ocupado or not alto.intersects(pt) or len(arvore.query(pt.buffer(0.6), "intersects")):
                continue
            ocupado.add(cel)
            blocos[ch(x, z)]["lam"].append((x, z, math.atan2(uz * lado, -ux * lado) + math.pi / 2))

    print("gravando")
    s = bytearray(b"SPB2")

    def pts(cs, ox, oz):
        cs = list(cs)
        s.extend(struct.pack("<H", len(cs)))
        for x, z, *_ in cs:
            s.extend(struct.pack("<hh", round((x - ox) / Q), round((z - oz) / Q)))

    def poli(p, ox, oz):
        p = shapely.geometry.polygon.orient(p)
        s.append(min(1 + len(p.interiors), 255))
        for r in [p.exterior, *list(p.interiors)[:254]]:
            pts(r.coords[:-1], ox, oz)

    cheios = {k: b for k, b in sorted(blocos.items()) if any(b["sup"]) or b["pre"]}
    s += struct.pack("<I", len(cheios))
    for (i, j), b in cheios.items():
        ox, oz = i * BLOCO, j * BLOCO
        s += struct.pack("<hh", i, j)
        for classe in b["sup"]:
            s += struct.pack("<H", len(classe))
            for p in classe:
                poli(p, ox, oz)
        for classe in b["lin"]:
            s += struct.pack("<H", len(classe))
            for l in classe:
                pts(l.coords, ox, oz)
        s += struct.pack("<H", len(b["pre"]))
        for p, andares, estilo, cor in b["pre"]:
            s += struct.pack("<BBB", andares, estilo, cor)
            poli(p, ox, oz)
        s += struct.pack("<H", len(b["arv"]))
        for x, z, h in b["arv"]:
            s += struct.pack("<hhB", round((x - ox) / Q), round((z - oz) / Q), h)
        s += struct.pack("<H", len(b["lam"]))
        for x, z, a in b["lam"]:
            s += struct.pack("<hhf", round((x - ox) / Q), round((z - oz) / Q), a)
    s += struct.pack("<I", len(nos)) + b"".join(struct.pack("<ff", *n) for n in nos)
    s += struct.pack("<I", len(arestas)) + b"".join(struct.pack("<IIf", *a) for a in arestas)
    s += struct.pack("<H", len(caminho)) + b"".join(struct.pack("<ff", *p) for p in caminho)
    destino = RAIZ / "assets/mapa"
    destino.mkdir(parents=True, exist_ok=True)
    (destino / "petersburgo.spb").write_bytes(s)
    with open(destino / "lugares.ron", "w", encoding="utf8") as f:
        f.write("// Gerado por ferramentas/mapa/converter_mapa.py. Metros a partir de 59.9265, 30.3105 (x leste, z sul).\n(\n    lugares: [\n")
        for k, (nome, a, v) in lugares.items():
            f.write(f'        (id: "{k}", nome: "{nome}", alvo: ({a[0]:.1f}, {a[1]:.1f}), vista: ({v[0]:.1f}, {v[1]:.1f}), '
                    f'altura: {float(ALTURAS.get(k, 6)):.1f}),\n')
        f.write("    ],\n    marcos: [\n")
        angulo = marcos["isaac"][4]
        for k, c in MARCOS_FIXOS.items():
            marcos[k] = (*xz(*c), 0.0, 0.0, angulo)
        for k, m in marcos.items():
            f.write(f'        (id: "{k}", centro: ({m[0]:.1f}, {m[1]:.1f}), meio: ({m[2]:.1f}, {m[3]:.1f}), angulo: {m[4]:.4f}),\n')
        f.write("    ],\n)\n")
    print(f"{len(s) / 1e6:.1f} MB, {len(cheios)} blocos, {sum(len(b['arv']) for b in cheios.values())} árvores, "
          f"{sum(len(b['lam']) for b in cheios.values())} lampiões, {len(nos)} nós")


main()
