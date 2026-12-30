"""Reabre cada .glb entregue em assets/gente/, mede e escreve assets/gente/LEIA.md.

Lê o arquivo exportado (não a cena do Blender): triângulos, materiais, ossos, texturas embutidas
com resolução, tamanho, altura, pesos, extensões. Confere também o que o jogo exige: mesmo
esqueleto em todos, no máximo 4 influências, nada de câmera, luz ou animação.

Alvos de forma (morph targets): o arquivo de perto tem de ter exatamente os de rostos.NOMES, na ordem,
em todas as primitivas, só com POSITION e com os nomes em mesh.extras.targetNames; mede o deslocamento
máximo de cada um. Os arquivos _medio e _longe não podem ter nenhum.

Uso: python -I conferir.py            (sai com código 1 se alguma exigência falhar)
"""
import io
import json
import math
import os
import sys

import numpy as np
from PIL import Image
from pygltflib import GLTF2

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import personagens  # noqa: E402

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SAIDA = os.path.join(RAIZ, "assets", "gente")

LIMITE = {"perto": dict(tris=30000, mats=5, tex=2048),
          "medio": dict(tris=9000, tris_min=7000, mats=1, tex=1024),
          "longe": dict(tris=4000, mats=4, tex=512)}
SUFIXOS = ("", "_medio", "_longe")
ALVOS = ("piscar", "boca", "sorriso", "cenho", "bico", "larga", "fechada", "aflicao", "espanto", "nojo",
         "olho_esq", "olho_dir", "olho_cima", "olho_baixo")      # = rostos.NOMES (rostos.py não é importado: ele puxa o bpy)
# enquanto os rostos vivos não tiverem sido gerados para todos, a falta de alvos é só anotada
ALVOS_OBRIGATORIOS = True


def nivel_de(arquivo):
    return "longe" if arquivo.endswith("_longe.glb") else "medio" if arquivo.endswith("_medio.glb") else "perto"
OSSOS_PRINCIPAIS = ["pelvis", "spine_01", "neck_01", "head", "clavicle_l", "upperarm_l", "lowerarm_l", "hand_l",
                    "thigh_l", "calf_l", "foot_l", "clavicle_r", "upperarm_r", "lowerarm_r", "hand_r",
                    "thigh_r", "calf_r", "foot_r"]
TIPO = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
NCOMP = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def _bloco(g, blob, i_view, desloc, tipo_comp, n, quantos):
    bv = g.bufferViews[i_view]
    dt = np.dtype(TIPO[tipo_comp])
    ini = (bv.byteOffset or 0) + (desloc or 0)
    passo = bv.byteStride or dt.itemsize * n
    if passo == dt.itemsize * n:
        return np.frombuffer(blob, dt, quantos * n, ini).reshape(quantos, n)
    return np.stack([np.frombuffer(blob, dt, n, ini + k * passo) for k in range(quantos)])


def acessor(g, blob, i):
    """Lê um acessor, inclusive esparso (é como o exportador grava alvos de forma que mexem poucos
    vértices: uma lista de índices e os valores só deles; o resto vale zero ou o que estiver na base)."""
    a = g.accessors[i]
    dt = np.dtype(TIPO[a.componentType])
    n = NCOMP[a.type]
    if a.bufferView is not None:
        arr = _bloco(g, blob, a.bufferView, a.byteOffset, a.componentType, n, a.count)
    else:
        arr = np.zeros((a.count, n), dt)
    if a.sparse is not None and a.sparse.count:
        sp = a.sparse
        ind = _bloco(g, blob, sp.indices.bufferView, sp.indices.byteOffset, sp.indices.componentType, 1, sp.count).ravel()
        val = _bloco(g, blob, sp.values.bufferView, sp.values.byteOffset, a.componentType, n, sp.count)
        arr = np.array(arr)
        arr[ind.astype(np.int64)] = val
    if a.normalized:
        arr = arr.astype(np.float32) / np.iinfo(dt).max
    return arr


def quat_mat(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def local(no):
    m = np.eye(4)
    if no.matrix:
        return np.array(no.matrix, float).reshape(4, 4).T
    r = quat_mat(no.rotation) if no.rotation else np.eye(3)
    s = np.array(no.scale if no.scale else [1, 1, 1], float)
    m[:3, :3] = r * s[None, :]
    if no.translation:
        m[:3, 3] = no.translation
    return m


def medir(caminho):
    g = GLTF2().load(caminho)
    blob = g.binary_blob()
    r = {"arquivo": os.path.basename(caminho), "mb": os.path.getsize(caminho) / 1e6, "erros": []}
    # hierarquia e matrizes de mundo
    pai = {}
    for i, n in enumerate(g.nodes):
        for c in n.children or []:
            pai[c] = i
    mundo = {}

    def mat(i):
        if i not in mundo:
            mundo[i] = (mat(pai[i]) if i in pai else np.eye(4)) @ local(g.nodes[i])
        return mundo[i]

    # malha
    tris, vmin, vmax = 0, np.full(3, 1e9), np.full(3, -1e9)
    max_infl, erro_peso, conj_extra, morph = 0, 0.0, False, False
    malhas_com_alvos = 0
    alvos_por_prim, attrs_alvo, desl_max, mexem, esparsos = [], set(), {}, {}, 0
    nomes_alvo, pesos_alvo = None, None
    nos_malha = [i for i, n in enumerate(g.nodes) if n.mesh is not None]
    for i in nos_malha:
        n = g.nodes[i]
        extras = g.meshes[n.mesh].extras or {}
        if "targetNames" in extras:
            nomes_alvo = list(extras["targetNames"])
        # só a malha do rosto traz alvos; a do corpo (roupa, mãos) vem sem nenhum
        tem_alvos = any(pr.targets for pr in g.meshes[n.mesh].primitives)
        malhas_com_alvos += tem_alvos
        if g.meshes[n.mesh].weights:
            pesos_alvo = list(g.meshes[n.mesh].weights)
        for pr in g.meshes[n.mesh].primitives:
            if tem_alvos:
                alvos_por_prim.append(len(pr.targets or []))
            for k, alvo in enumerate(pr.targets or []):
                alvo = alvo if isinstance(alvo, dict) else {a: getattr(alvo, a) for a in ("POSITION", "NORMAL", "TANGENT") if getattr(alvo, a, None) is not None}
                attrs_alvo.update(alvo.keys())
                if "POSITION" in alvo:
                    if g.accessors[alvo["POSITION"]].sparse is not None:
                        esparsos += 1
                    d = np.linalg.norm(acessor(g, blob, alvo["POSITION"]).astype(np.float64), axis=1)
                    desl_max[k] = max(desl_max.get(k, 0.0), float(d.max()) if len(d) else 0.0)
                    mexem[k] = mexem.get(k, 0) + int((d > 1e-6).sum())
            if pr.mode not in (None, 4):
                r["erros"].append("primitiva que não é lista de triângulos")
            pos = acessor(g, blob, pr.attributes.POSITION)
            tris += (g.accessors[pr.indices].count if pr.indices is not None else len(pos)) // 3
            # malha com pele: a posição já está no espaço do esqueleto em repouso
            vmin = np.minimum(vmin, pos.min(0))
            vmax = np.maximum(vmax, pos.max(0))
            if pr.targets:
                morph = True
            if getattr(pr.attributes, "JOINTS_1", None) is not None:
                conj_extra = True
            if pr.attributes.WEIGHTS_0 is not None:
                w = acessor(g, blob, pr.attributes.WEIGHTS_0).astype(np.float64)
                max_infl = max(max_infl, int((w > 0).sum(1).max()))
                erro_peso = max(erro_peso, float(np.abs(w.sum(1) - 1).max()))
            else:
                r["erros"].append("primitiva sem pesos")
            if pr.extensions:
                r["erros"].append("extensão em primitiva: %s" % list(pr.extensions))
    r["malhas"], r["malhas_com_alvos"] = len(nos_malha), malhas_com_alvos
    r["alvos"] = dict(por_primitiva=alvos_por_prim, nomes=nomes_alvo, pesos=pesos_alvo, atributos=sorted(attrs_alvo),
                      desl_max=[desl_max.get(k, 0.0) for k in range(max(alvos_por_prim or [0]))],
                      mexem=[mexem.get(k, 0) for k in range(max(alvos_por_prim or [0]))], esparsos=esparsos)
    r.update(tris=tris, altura=float(vmax[1] - vmin[1]), chao=float(vmin[1]),
             centro=(float((vmin[0] + vmax[0]) / 2), float((vmin[2] + vmax[2]) / 2)),
             max_infl=max_infl, erro_peso=erro_peso)
    # materiais e texturas
    r["materiais"] = [(m.name, m.alphaMode or "OPAQUE", m.alphaCutoff) for m in g.materials]
    texs = []
    for im in g.images:
        bv = g.bufferViews[im.bufferView]
        dados = blob[bv.byteOffset or 0:(bv.byteOffset or 0) + bv.byteLength]
        w, h = Image.open(io.BytesIO(dados)).size
        texs.append((im.name or "?", w, h, (im.mimeType or "?").split("/")[-1], bv.byteLength / 1024))
    r["texturas"] = texs
    # esqueleto
    r["n_skins"] = len(g.skins)
    juntas = g.skins[0].joints if g.skins else []
    nomes = [g.nodes[j].name for j in juntas]
    r["ossos"] = nomes
    conj = set(juntas)
    raizes = [j for j in juntas if pai.get(j) not in conj]
    linhas = []

    def desce(j, nivel):
        linhas.append((nivel, g.nodes[j].name))
        for c in g.nodes[j].children or []:
            if c in conj:
                desce(c, nivel + 1)

    for j in raizes:
        desce(j, 0)
    r["hierarquia"] = linhas
    pos = {g.nodes[j].name: mat(j)[:3, 3] for j in juntas}
    r["pos"] = pos
    if "upperarm_l" in pos and "lowerarm_l" in pos:
        v = pos["lowerarm_l"] - pos["upperarm_l"]
        r["ang_braco"] = math.degrees(math.acos(float(-v[1] / np.linalg.norm(v))))
        r["lado_l"] = "+X" if pos["upperarm_l"][0] > 0 else "-X"
    if "foot_l" in pos and "ball_l" in pos:
        r["frente"] = "+Z" if (pos["ball_l"] - pos["foot_l"])[2] > 0 else "-Z"
    # estrutura de nós, para quem for carregar no jogo
    cena = g.scenes[g.scene or 0]
    r["raizes"] = [g.nodes[i].name for i in cena.nodes]
    r["no_malha"] = [(g.nodes[i].name, g.nodes[pai[i]].name if i in pai else "(raiz)") for i in nos_malha]
    r["no_raiz_ossos"] = [(g.nodes[j].name, g.nodes[pai[j]].name if j in pai else "(raiz)") for j in raizes]
    # o que não pode existir
    ext = sorted(set(g.extensionsUsed or []) | set(g.extensionsRequired or []))
    for m in g.materials:
        ext += list((m.extensions or {}).keys())
    r["extensoes"] = sorted(set(ext))
    extras = [n.name for i, n in enumerate(g.nodes) if i not in conj and n.mesh is None and (n.children or []) == []]
    r["nos_soltos"] = extras
    if g.cameras:
        r["erros"].append("tem câmera")
    if g.animations:
        r["erros"].append("tem animação")
    nivel = nivel_de(r["arquivo"])
    al = r["alvos"]
    if nivel != "perto":
        if morph:
            r["erros"].append("modelo %s com alvos de forma (%s por primitiva)" % (nivel, al["por_primitiva"]))
    elif morph or ALVOS_OBRIGATORIOS:
        if set(al["por_primitiva"]) != {len(ALVOS)}:
            r["erros"].append("alvos de forma por primitiva: %s (todas deveriam ter %d)" % (al["por_primitiva"], len(ALVOS)))
        if al["nomes"] != list(ALVOS):
            r["erros"].append("extras.targetNames = %s (esperado %s)" % (al["nomes"], list(ALVOS)))
        if al["atributos"] != ["POSITION"]:
            r["erros"].append("alvos com atributos %s (só POSITION)" % al["atributos"])
        for k, nome in enumerate(ALVOS):
            d = al["desl_max"][k] if k < len(al["desl_max"]) else 0.0
            if not 0.002 <= d <= 0.06:
                r["erros"].append("alvo %s com deslocamento máximo de %.1f mm (esperado entre 2 e 60 mm)" % (nome, d * 1000))
    if conj_extra:
        r["erros"].append("mais de 4 influências (JOINTS_1)")
    if r["extensoes"]:
        r["erros"].append("extensões: %s" % r["extensoes"])
    if any("KHR_lights" in e for e in r["extensoes"]):
        r["erros"].append("tem luz")
    if extras:
        r["erros"].append("nós soltos: %s" % extras)
    if r["n_skins"] != 1:
        r["erros"].append("%d esqueletos" % r["n_skins"])
    if len(nos_malha) != 1 and not (nivel == "perto" and len(nos_malha) == 2 and malhas_com_alvos == 1):
        r["erros"].append("%d malhas" % len(nos_malha))
    return r


def conferir_limites(r, ref_ossos, altura_pedida):
    e = r["erros"]
    lim = LIMITE[nivel_de(r["arquivo"])]
    if r["tris"] > lim["tris"]:
        e.append("%d triângulos (teto %d)" % (r["tris"], lim["tris"]))
    if r["tris"] < lim.get("tris_min", 0):
        e.append("%d triângulos (piso %d)" % (r["tris"], lim["tris_min"]))
    if nivel_de(r["arquivo"]) == "medio":
        nome = r["arquivo"][:-len(".glb")]
        if [m[0] for m in r["materiais"]] != [nome] or r["materiais"][0][1] != "MASK":
            e.append("material do nível médio deveria ser um só, `%s`, em MASK: %s" % (nome, r["materiais"]))
    if len(r["materiais"]) > lim["mats"]:
        e.append("%d materiais (teto %d)" % (len(r["materiais"]), lim["mats"]))
    for nome, w, h, _f, _k in r["texturas"]:
        if max(w, h) > lim["tex"]:
            e.append("textura %s %dx%d (teto %d)" % (nome, w, h, lim["tex"]))
    for nome, modo, _c in r["materiais"]:
        if modo == "BLEND":
            e.append("material %s em BLEND" % nome)
    if r["max_infl"] > 4 or r["erro_peso"] > 0.01:
        e.append("pesos: %d influências, erro de soma %.4f" % (r["max_infl"], r["erro_peso"]))
    if abs(r["chao"]) > 0.005:
        e.append("pés fora do chão: y mínimo %.3f" % r["chao"])
    if abs(r["centro"][0]) > 0.05 or abs(r["centro"][1]) > 0.25:
        e.append("fora do centro: x %.3f z %.3f" % r["centro"])
    if r["ossos"] != ref_ossos:
        e.append("esqueleto diferente do de referência")
    falta = [o for o in OSSOS_PRINCIPAIS if o not in r["ossos"]]
    if falta:
        e.append("faltam ossos: %s" % falta)
    if altura_pedida and abs(r["pos"]["head"][1] / altura_pedida - 0.87) > 0.06:
        e.append("altura estranha: osso head a %.2f m para %.2f m de altura" % (r["pos"]["head"][1], altura_pedida))


# o que ficou longe do livro em cada pessoa do elenco (vai para o LEIA.md)
NOTAS_ELENCO = [
    ("raskolnikov", "o sobretudo é um trench coat tingido de pardo com a barra cortada em farrapos (sem buracos no "
                    "pano); o chapéu é a cartola do acervo com a aba recolhida e a copa entortada."),
    ("sonia", "o xale é uma capa curta fabricada pelo montador a partir da pele dos ombros (sem franja, sem pontas "
              "cruzadas no peito); o chapeuzinho é um cloche, modelo de 1920."),
    ("porfiri", "a sobrecasaca é um guarda-pó preto aberto, o colete é um colete de tricô tingido; o cabelo rente é "
                "pintado no couro cabeludo, não tem malha."),
    ("svidrigailov", "terno trespassado moderno tingido de creme. Sem bengala: a única do acervo (nid 2119) traz "
                     "cabeçalho AGPL3. A barba larga é a barba comprida do acervo alargada em 18%."),
    ("marmieladov", "o fraque é um cardigã comprido com abas, tingido de preto e esfarrapado na barra; não há colete. "
                    "A calva é um corte nas placas do cabelo, de borda dura. A barba por fazer é pintada na pele."),
    ("aliona", "a peliça é um casaco de inverno com debrum de pele, cortado na cintura e amarelado; o trapo de flanela é "
               "uma gola fabricada a partir da pele do pescoço; a trança é mais grossa que um rabo de rato e não tem "
               "o pente de chifre."),
    ("lizavieta", "sarafã liso (o mesmo de `mulher1` em azul-escuro) e lenço; nada que a mostre desajeitada além "
                  "da altura e dos ombros largos."),
    ("razumikhin", "terno moderno com gravata estampada, sujo e desbotado; a barba por fazer é pintada na pele."),
    ("dunia", "o vestido escuro tem um decote em fenda (peça moderna); o lenço branco do pescoço, fabricado pelo "
              "montador, cobre a maior parte."),
    ("pulkheria", "mesmo vestido de Dúnia em castanho, com xale preto fabricado e touca."),
    ("lujin", "o paletó é um paletó de smoking tingido de canela, com lapela clara; a cartola é a mesma de "
              "`estudante1`, preta e limpa."),
    ("nastacia", "blusa de babados e saia do acervo moderno; o avental tem a barra recortada."),
    ("porokh", "o uniforme é uma jaqueta de aviador (com divisas de sargento na manga) tingida de verde-escuro, sem "
               "quepe e sem dragonas. Bigode espetado livre não existe no acervo (os dois que há trazem AGPL3): é o "
               "bigode grosso esticado para os lados."),
    ("katerina", "mesmo vestido de Dúnia sobre uma camisa de colarinho; as manchas vermelhas e as olheiras são "
                 "pintadas na pele."),
    ("mikolka", "camisa, calça e avental do acervo; os respingos de tinta são gerados na textura."),
]


def tabela_quem(L, nomes):
    L.append("| Arquivo | Descrição | Altura pedida |")
    L.append("|---|---|---|")
    for n in nomes:
        p = personagens.PERSONAGENS[n]
        L.append("| `%s` | %s | %.2f m |" % (n, p["descricao"], p["altura"]))
    L.append("")


def main():
    nomes = [n for n in personagens.ORDEM if os.path.isfile(os.path.join(SAIDA, n + ".glb"))]
    faltam = [n for n in personagens.ORDEM if n not in nomes]
    res = []
    for n in nomes:
        for suf in SUFIXOS:
            c = os.path.join(SAIDA, n + suf + ".glb")
            if os.path.isfile(c):
                res.append((n, medir(c)))
            elif suf != "_medio":
                print("FALTA", c)
    if not res:
        sys.exit("nenhum .glb em " + SAIDA)
    ref = res[0][1]
    for n, r in res:
        conferir_limites(r, ref["ossos"], personagens.PERSONAGENS[n]["altura"])
    ruins = [(r["arquivo"], r["erros"]) for _n, r in res if r["erros"]]
    perto = [(n, r) for n, r in res if nivel_de(r["arquivo"]) == "perto"]
    medio = [(n, r) for n, r in res if nivel_de(r["arquivo"]) == "medio"]
    longe = [(n, r) for n, r in res if nivel_de(r["arquivo"]) == "longe"]
    com_alvos = [(n, r) for n, r in perto if any(r["alvos"]["por_primitiva"])]
    rua = [n for n in nomes if n in getattr(personagens, "RUA", nomes)]
    elenco = [n for n in nomes if n in getattr(personagens, "ELENCO", [])]

    L = []
    L.append("# Gente: personagens humanos para o jogo\n")
    L.append("%d personagens: %d de rua e %d do elenco do romance. Cada um vem em %s. "
             "Malha e texturas vêm do MakeHuman/MPFB com roupas da comunidade, recoloridas para lã escura, linho "
             "e couro. Os créditos e licenças estão em `CREDITOS.md`.\n" % (
                 len(nomes), len(rua), len(elenco),
                 "três arquivos: `<nome>.glb` (perto), `<nome>_medio.glb` (de uns 5 a uns 20 m) e `<nome>_longe.glb` (12 a 60 m)"
                 if len(medio) == len(perto) else
                 "dois arquivos: `<nome>.glb` (perto) e `<nome>_longe.glb` (12 a 60 m)" + (
                     "; %d já têm também `<nome>_medio.glb`" % len(medio) if medio else "")))
    if faltam:
        L.append("Não gerados: %s.\n" % ", ".join(faltam))
    L.append("Esta página é escrita por `ferramentas/gente/conferir.py`, que reabre cada `.glb` exportado e mede. "
             "Os números abaixo saem do arquivo, não da cena do Blender.\n")
    L.append("## Quem é quem\n")
    L.append("### Gente de rua\n")
    tabela_quem(L, rua)
    if elenco:
        L.append("### Elenco do romance\n")
        L.append("Pela descrição do livro e pela roupa de Petersburgo em julho de 1865. O que ficou longe do livro "
                 "está em \"Limitações conhecidas\".\n")
        tabela_quem(L, elenco)
    L.append("## Medidas dos arquivos\n")
    L.append("Altura = caixa da malha no eixo Y, do chão ao ponto mais alto (inclui chapéu e cabelo). "
             "A altura pedida na tabela acima é do chão ao topo do crânio.\n")
    L.append("| Arquivo | Triângulos | Materiais | Ossos | Alvos de forma | Texturas embutidas | Tamanho | Altura | Influências máx. |")
    L.append("|---|---:|---:|---:|---:|---|---:|---:|---:|")
    for _n, r in res:
        tex = ", ".join("%dx%d %s" % (w, h, f) for _nm, w, h, f, _k in r["texturas"])
        L.append("| `%s` | %d | %d | %d | %d | %s | %.2f MB | %.2f m | %d |" % (
            r["arquivo"], r["tris"], len(r["materiais"]), len(r["ossos"]), max(r["alvos"]["por_primitiva"] or [0]),
            tex, r["mb"], r["altura"], r["max_infl"]))
    L.append("")
    if com_alvos:
        L.append("## Rostos vivos\n")
        L.append("O arquivo de perto traz alvos de forma (morph targets do glTF), com estes nomes em "
                 "`extras.targetNames` da malha do rosto (o jogo os acha pelo nome):\n")
        L.append("| Índice | Nome | O que faz |")
        L.append("|---:|---|---|")
        for k, (nome, que) in enumerate((("piscar", "as duas pálpebras fechadas"),
                                         ("boca", "boca aberta como numa vogal, queixo um pouco caído"),
                                         ("sorriso", "cantos da boca puxados para cima e para os lados"),
                                         ("cenho", "sobrancelhas franzidas"),
                                         ("bico", "lábios juntos e para a frente: O, U"),
                                         ("larga", "lábios esticados: E, I, S"),
                                         ("fechada", "lábios apertados: M, B, P"),
                                         ("aflicao", "testa erguida no meio, cantos da boca caídos"),
                                         ("espanto", "sobrancelhas no alto, olhos arregalados"),
                                         ("nojo", "nariz franzido, lábio de cima erguido"),
                                         ("olho_esq", "globos dos olhos 30° para a esquerda da pessoa"),
                                         ("olho_dir", "globos dos olhos 30° para a direita da pessoa"),
                                         ("olho_cima", "globos dos olhos 22° para cima"),
                                         ("olho_baixo", "globos dos olhos 22° para baixo"))):
            L.append("| %d | `%s` | %s |" % (k, nome, que))
        L.append("")
        L.append("- Peso 0 é o rosto em repouso, peso 1 é a expressão inteira. Todos podem ser somados (piscar "
                 "sorrindo, falar de cenho franzido).")
        L.append("- O arquivo tem duas malhas: a do rosto, com os alvos, e a do corpo (roupa, mãos), sem nenhum. Os alvos só têm POSITION, sem NORMAL nem TANGENT: a luz do "
                 "rosto não acompanha a expressão, o que em deslocamentos deste tamanho não se nota.")
        L.append("- São unidades de expressão do próprio MakeHuman (fechar o olho, abrir a boca, puxar o canto da "
                 "boca, baixar a sobrancelha), somadas por `ferramentas/gente/rostos.py`. Cílios e sobrancelhas "
                 "(`_rosto`) e barba e bigode (`_pelos`) acompanham a pele pela mesma ligação que os prende ao corpo; "
                 "dentes e língua do MakeHuman entram no `_rosto` e aparecem quando a boca abre. A malha dos dentes "
                 "traz gengivas, céu da boca e garganta, então a boca aberta não deixa ver através da cabeça. A "
                 "língua desce junto com os dentes de baixo (a unidade do MakeHuman a deixava parada).")
        L.append("- Cada alvo é gravado como acessor esparso (`sparse`): só os vértices que se mexem ocupam espaço. "
                 "%s" % ("Nos %d arquivos, %d dos %d acessores de alvo são esparsos." % (
                     len(com_alvos), sum(r["alvos"]["esparsos"] for _n, r in com_alvos),
                     sum(sum(r["alvos"]["por_primitiva"]) for _n, r in com_alvos))))
        L.append("- Os arquivos `_medio` e `_longe` não têm alvos.\n")
        L.append("Deslocamento máximo de cada alvo, medido no `.glb` (milímetros), e quantos vértices exportados "
                 "ele mexe:\n")
        L.append("| Arquivo | Alvos por primitiva | piscar | boca | sorriso | cenho | Vértices que mexem |")
        L.append("|---|---|---:|---:|---:|---:|---|")
        for _n, r in com_alvos:
            al = r["alvos"]
            d = (al["desl_max"] + [0.0] * 4)[:4]
            L.append("| `%s` | %s | %.1f | %.1f | %.1f | %.1f | %s |" % (
                r["arquivo"], " ".join(str(x) for x in al["por_primitiva"]), d[0] * 1000, d[1] * 1000, d[2] * 1000,
                d[3] * 1000, " / ".join(str(x) for x in (al["mexem"] + [0] * 4)[:4])))
        L.append("")
        L.append("### No jogo (Bevy)\n")
        L.append("- O carregador de glTF do Bevy lê os nomes de `extras.targetNames` e põe `MorphWeights` na entidade "
                 "do nó da malha e `MeshMorphWeights` em cada primitiva. Quem monta as próprias entidades a partir do "
                 "`Handle<Mesh>` de cada primitiva, como `src/povo/corpos.rs` faz hoje, precisa inserir "
                 "`MeshMorphWeights` com quatro pesos em cada uma.")
        L.append("- Pela leitura do código do Bevy 0.20.1 (`bevy_pbr`, `render/mesh.rs` e `render/morph.rs`), uma malha "
                 "que tem alvos entra no pipeline com a chave `MORPH_TARGETS` e, sem `MeshMorphWeights` na entidade, "
                 "não é desenhada. Isso não foi testado rodando o jogo. Se as pessoas de perto sumirem depois desta "
                 "troca, é isso; os modelos anteriores, sem alvos, estão guardados em `dados-gente/antes-dos-rostos/`.")
        L.append("- Não há osso de mandíbula: a boca abre só pelo alvo `boca`.\n")
    L.append("## Materiais\n")
    L.append("PBR metallic-roughness simples (metallic 0), sem extensões glTF. Cabelo, barba, sobrancelha e cílios "
             "usam alfa em modo MASK (corte 0,5); o resto é OPAQUE. Nenhum material usa BLEND.\n")
    L.append("No arquivo de perto os materiais se chamam `<nome>_pele` (corpo), `<nome>_rosto` (olhos, sobrancelha, "
             "cílios%s; MASK), `<nome>_pelos` (cabelo e barba; MASK, dupla face) e `<nome>_roupa1..4`. %s"
             "O de longe tem um material só, `<nome>_longe`, com tudo num atlas 512.\n" % (
                 ", dentes e língua" if com_alvos else "",
                 "O intermediário tem um material só, `<nome>_medio`, com tudo num atlas 1024 em MASK. " if medio else ""))
    L.append("| Arquivo | Material | alphaMode |")
    L.append("|---|---|---|")
    for _n, r in res:
        for nome, modo, corte in r["materiais"]:
            L.append("| `%s` | `%s` | %s%s |" % (r["arquivo"], nome, modo, " (%.2f)" % corte if modo == "MASK" and corte else ""))
    L.append("\n## Esqueleto\n")
    iguais = all(r["ossos"] == ref["ossos"] for _n, r in res)
    L.append("Rig \"game engine\" do MPFB, %d ossos, um esqueleto por arquivo (nó `esqueleto`). %s\n" % (
        len(ref["ossos"]),
        "Os %d arquivos têm exatamente os mesmos ossos, na mesma ordem e hierarquia." % len(res) if iguais
        else "ATENÇÃO: há arquivos com esqueleto diferente (veja Problemas)."))
    angs = [r["ang_braco"] for _n, r in res if "ang_braco" in r]
    frentes = sorted({r.get("frente", "?") for _n, r in res})
    L.append("- Nós do arquivo: raiz(es) da cena %s; malha `%s` (filha de `%s`); osso raiz `%s` (filho de `%s`)." % (
        ", ".join("`%s`" % x for x in ref["raizes"]), ref["no_malha"][0][0], ref["no_malha"][0][1],
        ref["no_raiz_ossos"][0][0], ref["no_raiz_ossos"][0][1]))
    L.append("- Pose de repouso: pose em A. O braço (`upperarm_l` → `lowerarm_l`) faz de %.0f° a %.0f° com a vertical "
             "(0° seria braço caído ao lado do corpo, 90° seria pose em T). Pernas levemente afastadas." % (min(angs), max(angs)))
    L.append("- Frente do personagem no glTF: %s (medido pelo pé: `foot_l` → `ball_l`). O lado `_l` fica em %s." % (
        " / ".join(frentes), ref.get("lado_l", "?")))
    L.append("- Unidades em metros, Y para cima, pés em y = 0, centrado em x e z. Sem animação, câmera ou luz.")
    L.append("- Pesos: no máximo 4 influências por vértice, normalizados.")
    L.append("- A escala de cada personagem está aplicada nos ossos, então as posições de repouso mudam de um para o "
             "outro (o menino tem ossos mais curtos). Os nomes e a hierarquia são os mesmos; animações por rotação "
             "servem para todos, translações precisam de retarget.")
    L.append("- Não há osso de mandíbula nem de olhos neste rig.%s" % (
        "" if com_alvos else " A boca fica fechada e os dentes não foram incluídos."))
    L.append("- `velho1` não vem curvado: a pose de repouso é igual à dos outros para o esqueleto não divergir. "
             "Para curvá-lo, gire `spine_02` e `spine_03` uns 10° a 15° para a frente e `neck_01` um pouco para trás.\n")
    L.append("Hierarquia completa (posição do osso em repouso no primeiro arquivo, em metros):\n")
    L.append("```")
    for nivel, nome in ref["hierarquia"]:
        x, y, z = ref["pos"][nome]
        L.append("%s%-22s %s(%+.3f, %+.3f, %+.3f)" % ("  " * nivel, nome, " " * max(0, 12 - 2 * nivel), x, y, z))
    L.append("```\n")
    L.append("## Como regenerar\n")
    L.append("Um comando refaz tudo a partir dos downloads (baixa o que faltar, monta os %d um por vez, fotografa, "
             "confere e reescreve esta página e os créditos):\n" % len(personagens.ORDEM))
    L.append("```\nferramentas/gente/tudo.sh\n```\n")
    L.append("Precisa de `uv` no PATH e de rede na primeira vez (uns 5 GB em `dados-gente/`, que fica fora do git). "
             "Para um personagem só: `ferramentas/gente/um.sh <nome>`; para alguns, em fila: "
             "`ferramentas/gente/fila.sh <nome> <nome>`. O Blender roda sempre por `ferramentas/gente/py.sh` "
             "(prioridade baixa, 4 núcleos). As definições (rosto, idade, peso, roupas, cores) estão em "
             "`ferramentas/gente/personagens.py`; o montador é `ferramentas/gente/montar.py`; as expressões, "
             "`ferramentas/gente/rostos.py`. `ferramentas/gente/verificar.py` confere peças e licenças de uma "
             "definição sem montar nada. Prévias em `fotos/gente/<nome>.png`, `fotos/gente/<nome>_longe.png`, "
             "`fotos/gente/folha.jpg` e `fotos/gente/folha_longe.jpg`%s%s, todas renderizadas a partir do `.glb` "
             "exportado.\n" % (
                 ", `fotos/gente/<nome>_medio.png` e `fotos/gente/folha_medio.jpg`" if medio else "",
                 ", `fotos/gente/rostos.jpg` (cada alvo a 100%)" if com_alvos else ""))
    L.append("## Limitações conhecidas\n")
    L.append("- Cabelo, barba e sobrancelha são placas com alfa em MASK: de perto a borda é dura e as mechas parecem "
             "recortadas. É o preço de não usar BLEND.")
    L.append("- As roupas vêm de um acervo quase todo moderno ou de fantasia, recolorido. De perto dá para notar: o "
             "paletó de `estudante2` tem gravata e corte atual, o uniforme de `guarda1` é um uniforme ferroviário "
             "tingido de verde-escuro, o casaco de `mercador2` e `velho1` é um guarda-pó, o vestido de `senhora1` é de "
             "fantasia medieval (mangas largas), sem crinolina.")
    L.append("- Vários personagens repetem a mesma peça em outra cor (boné, casaco, camisa, botas, barba comprida, "
             "o vestido das três mulheres da família).")
    L.append("- Os dois mercadores foram gerados com peso alto, mas o casaco reto esconde a barriga: leem como homens "
             "fortes, não como gordos.")
    L.append("- Sob a roupa não existe corpo: as faces escondidas foram removidas. Não dá para tirar peças no jogo.")
    L.append("- As calças enfiadas na bota foram cortadas um pouco abaixo do cano; com a perna muito dobrada pode "
             "aparecer o vão.")
    L.append("- Os pesos das roupas foram interpolados do corpo pelo MPFB. Saias e casacos longos acompanham as pernas "
             "sem simulação de tecido: a saia vira uma tenda entre as pernas em passadas largas. O único teste de "
             "deformação foi uma pose estática (`fotos/gente/pose_*.png`, feita por `pose_teste.py`); com animação "
             "de verdade nada foi testado.")
    if com_alvos:
        L.append("- As expressões são as do rosto padrão do MakeHuman aplicadas a cada rosto, com a pálpebra ajustada "
                 "ao tamanho do olho. Em rostos muito mudados (o menino, os muito gordos, os muito magros) o sorriso "
                 "e o cenho saem mais fracos ou mais fortes que nos outros. Só foram vistos a 100% e parados "
                 "(`fotos/gente/rostos.jpg`, em que o verso das faces de face simples fica transparente, como no "
                 "jogo); pesos intermediários e combinações não foram renderizados.")
        L.append("- Os olhos não têm osso próprio: o olhar é fixo.")
    else:
        L.append("- Sem dentes, língua ou osso de mandíbula; os olhos não têm osso próprio.")
    if medio:
        L.append("- No modelo intermediário (um atlas 1024 para tudo) o rosto tem menos textura que no de perto e as "
                 "mãos são simplificadas; a troca de perto para ele a menos de uns 5 m aparece.")
    L.append("- No modelo de longe (atlas 512) o rosto fica borrado e as mãos têm poucos polígonos. Serve acima de uns 12 m.\n")
    if elenco:
        L.append("### O elenco e o livro\n")
        L.append("Só entram peças CC0 ou CC-BY. Onde o acervo não tem a roupa do livro, a peça mais próxima foi "
                 "recolorida ou o montador fabricou a que faltava (xale, lenço de pescoço, trapo). O rosto de cada um "
                 "vem dos alvos de detalhe do MakeHuman; marcas como barba por fazer, rubor, olheiras e nariz vermelho "
                 "são pintadas na textura da pele.\n")
        for n, nota in NOTAS_ELENCO:
            if n in elenco:
                L.append("- `%s`: %s" % (n, nota))
        L.append("")
    L.append("## Problemas encontrados na conferência\n")
    if ruins:
        for arq, erros in ruins:
            for e in erros:
                L.append("- `%s`: %s" % (arq, e))
    else:
        L.append("Nenhum: os %d arquivos passaram em todos os testes (tetos de triângulos, materiais e texturas, "
                 "esqueleto igual, pesos, chão, extensões, nós soltos%s)." % (
                     len(res), ", alvos de forma" if com_alvos else ""))
    L.append("")
    with open(os.path.join(SAIDA, "LEIA.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(L))
    with open(os.path.join(RAIZ, "dados-gente", "trabalho", "medidas.json"), "w", encoding="utf-8") as f:
        json.dump([{k: v for k, v in r.items() if k not in ("pos", "hierarquia")} for _n, r in res], f, ensure_ascii=False, indent=1)

    print("%-26s %6s %4s %5s %5s %7s %6s  %s" % ("arquivo", "tris", "mat", "ossos", "alvos", "MB", "alt", "texturas"))
    for _n, r in res:
        print("%-26s %6d %4d %5d %5d %7.2f %6.2f  %s" % (
            r["arquivo"], r["tris"], len(r["materiais"]), len(r["ossos"]), max(r["alvos"]["por_primitiva"] or [0]),
            r["mb"], r["altura"], " ".join("%dx%d%s" % (w, h, f[0]) for _nm, w, h, f, _k in r["texturas"])))
    for _n, r in com_alvos:
        al = r["alvos"]
        print("alvos %-20s prim %s nomes %s máx(mm) %s esparsos %d" % (
            r["arquivo"], al["por_primitiva"], al["nomes"], ["%.1f" % (x * 1000) for x in al["desl_max"]], al["esparsos"]))
    print("braço x vertical: %.1f°..%.1f°; frente %s; ossos iguais em todos: %s" % (min(angs), max(angs), frentes, iguais))
    for arq, erros in ruins:
        print("PROBLEMA", arq, erros)
    print("LEIA.md escrito;", "%d arquivo(s) com problema" % len(ruins) if ruins else "tudo dentro das exigências")
    sys.exit(1 if ruins else 0)


if __name__ == "__main__":
    main()
