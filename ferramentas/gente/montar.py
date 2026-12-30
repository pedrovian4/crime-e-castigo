"""Monta UM personagem e exporta <nome>.glb (perto, com os alvos de forma do rosto) e <nome>_longe.glb
(12 a 60 m).

Uso:  python -I ferramentas/gente/montar.py <nome> [--blend] [--sem-longe]

Etapas (cada função abaixo é uma):
  1. MPFB cria o humano (macros de idade/peso/sexo + alvos de rosto), o esqueleto "game_engine" e veste
     as peças (.mhclo), já ajustadas ao corpo e com pesos interpolados do corpo.
  2. Corpo: assa os alvos, tira a malha auxiliar e o que as peças mandam esconder (grupos Delete.*).
  3. Oclusão por raios: face de camada de baixo que nenhuma direção vê (ou que fura a peça de cima)
     é removida; é o que acaba com corpo atravessando roupa e cabelo atravessando chapéu.
  4. Decimação até o orçamento de triângulos.
  5. Texturas: recolore (personagens.py), agrupa peças em atlas, cria materiais PBR simples.
  6. Junta tudo numa malha, limita a 4 influências, normaliza, põe na altura certa com os pés em z=0.
  7. Exporta GLB e conserta o que o exportador não decide sozinho (alphaMode MASK, sem extensões).
"""
import glob
import json
import math
import os
import sys
import time
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ambiente  # noqa: E402

bpy = ambiente.iniciar()

import bmesh  # noqa: E402
import numpy as np  # noqa: E402
from mathutils import Matrix, Vector  # noqa: E402
from mathutils.bvhtree import BVHTree  # noqa: E402

import creditos  # noqa: E402
import personagens  # noqa: E402
import rostos  # noqa: E402
import texturas as tx  # noqa: E402

HumanService = ambiente.servico("humanservice", "HumanService")
TargetService = ambiente.servico("targetservice", "TargetService")

ORC_PERTO = 29500      # triângulos (teto pedido: ~30 mil)
ORC_LONGE = 3900       # (teto pedido: ~4 mil)
LADO_PERTO = 1024
LADO_LONGE = 512
RIG = "game_engine"

# camada padrão de cada tipo de peça (quem tem número maior cobre quem tem menor)
CAMADA = {"corpo": 0, "olhos": 0, "sobrancelha": 0, "cilios": 0, "boca": 0, "cabelo": 1, "barba": 1, "roupa": 3}
RUGOSIDADE = {"corpo": 0.62, "olhos": 0.12, "sobrancelha": 0.7, "cilios": 0.7, "boca": 0.35, "cabelo": 0.55, "barba": 0.6,
              "roupa": 0.9}
DENTES, LINGUA = "teeth/teeth_base", "tongue/tongue01"      # peças do próprio MakeHuman (CC0), para a boca aberta
TIPOS_ALFA = ("cabelo", "barba", "sobrancelha", "cilios")


def registrar(*a):
    print("[montar]", *a, flush=True)


def semente_de(*partes):
    """Semente estável entre execuções (o hash() do Python muda a cada processo)."""
    return zlib.crc32("|".join(partes).encode("utf-8")) % 9973


# ====================================================================== índice de assets

class Indice:
    """Acha .mhclo e .mhmat por um nome curto e sabe de quem é cada asset (para os créditos).

    Nomes: "clothes/elvs_tophat1", "hair/short02", "eyebrows/eyebrow006", "skins/old_caucasian_male",
    "av1815" (asset avulso pelo nid). Com mais de um arquivo na pasta: "pasta:arquivo".
    """

    def __init__(self):
        self.mhclo, self.mhmat, self.meta = {}, {}, {}
        dados = ambiente.pasta_dados_mpfb()
        for sub in ("clothes", "hair", "eyes", "eyebrows", "eyelashes", "teeth", "tongue", "proxymeshes"):
            for raiz, _d, arqs in os.walk(os.path.join(dados, sub)):
                pasta = os.path.basename(raiz)
                for a in sorted(arqs):
                    base, ext = os.path.splitext(a)
                    if ext == ".mhclo":
                        self.mhclo.setdefault("%s/%s" % (sub, pasta), os.path.join(raiz, a))
                        self.mhclo["%s/%s:%s" % (sub, pasta, base)] = os.path.join(raiz, a)
        for sub in ("skins", "eyes"):
            for raiz, _d, arqs in os.walk(os.path.join(dados, sub)):
                pasta = os.path.basename(raiz)
                for a in sorted(arqs):
                    base, ext = os.path.splitext(a)
                    if ext == ".mhmat":
                        self.mhmat.setdefault("%s/%s" % (sub, pasta), os.path.join(raiz, a))
                        self.mhmat["%s/%s:%s" % (sub, pasta, base)] = os.path.join(raiz, a)
        # metadados dos pacotes: packs/<pacote>.json -> {nome do asset: {author, license, source}}
        for jp in glob.glob(os.path.join(dados, "packs", "*.json")):
            pacote = os.path.splitext(os.path.basename(jp))[0]
            try:
                with open(jp, encoding="utf-8") as f:
                    for nome, m in json.load(f).items():
                        m = dict(m)
                        m["pacote"] = pacote
                        self.meta.setdefault(nome, m)
            except Exception as e:  # pacote sem json legível: segue sem metadado
                registrar("aviso: metadado ilegível", jp, e)
        avulsos = os.path.join(ambiente.BAIXADOS, "avulsos")
        if os.path.isdir(avulsos):
            for pasta in sorted(os.listdir(avulsos)):
                nid = pasta.split("_")[0]
                p = os.path.join(avulsos, pasta)
                mh = sorted(glob.glob(os.path.join(p, "*.mhclo")))
                if mh:
                    self.mhclo["av" + nid] = mh[0]
                    for m in mh:
                        self.mhclo["av%s:%s" % (nid, os.path.splitext(os.path.basename(m))[0])] = m
                mj = os.path.join(p, "meta.json")
                if os.path.isfile(mj):
                    with open(mj, encoding="utf-8") as f:
                        m = json.load(f)
                    self.meta["av" + nid] = {"author": m["autor"], "license": m["licenca"], "source": m["pagina"],
                                             "titulo": m["titulo"], "pacote": "avulso"}

    def creditar(self, chave, caminho):
        """Devolve {asset, autor, licenca, url, pacote} para o CREDITOS.md."""
        if chave.startswith("av"):
            m = self.meta.get(chave.split(":")[0], {})
            titulo = m.get("titulo", chave)
        else:
            pasta = os.path.basename(os.path.dirname(caminho))
            base = os.path.splitext(os.path.basename(caminho))[0]
            m = self.meta.get(pasta) or self.meta.get(base) or {}
            titulo = pasta if not chave.startswith("eyes/") else "eyes/" + base
        if not m and ("/eyes/" in caminho or chave.startswith("eyes/")):
            m = {"author": "makehuman_system", "license": "CC0", "pacote": "makehuman_system_assets",
                 "source": "http://www.makehumancommunity.org"}
        # regra do projeto: só CC0 e CC-BY. Além do índice, vale o que o próprio arquivo declara: muitos
        # assets publicados como CC0 trazem no .mhclo/.obj o cabeçalho "license AGPL3" do MakeClothes
        # antigo. Na dúvida ficam de fora.
        lic = creditos.normalizar(m.get("license", "?"))
        no_arq = creditos.licenca_no_arquivo(os.path.relpath(caminho, ambiente.DADOS))
        if lic not in creditos.ACEITAS or (no_arq - creditos.ACEITAS):
            raise RuntimeError("licença não aceita em %s: índice=%s, arquivo=%s" % (chave, lic, sorted(no_arq) or "não declara"))
        return {"asset": titulo, "chave": chave, "autor": m.get("author", "?"), "licenca": m.get("license", "?"),
                "url": m.get("source", ""), "pacote": m.get("pacote", "?"),
                "arquivo": os.path.relpath(caminho, ambiente.DADOS)}


def ler_chaves(caminho, chaves):
    """Lê linhas "chave valor" de um .mhclo/.mhmat (formato texto do MakeHuman).
    Varre o arquivo todo: em alguns .mhclo a linha "material" vem depois de "verts 0"."""
    achado = {}
    with open(caminho, encoding="utf-8", errors="replace") as f:
        for linha in f:
            if not linha or not linha[0].isalpha():
                continue
            p = linha.strip().split(None, 1)
            if len(p) == 2 and p[0] in chaves and p[0] not in achado:
                achado[p[0]] = p[1].strip()
    return achado


def texturas_do_mhmat(mhmat):
    """(difusa, normal, cor difusa) de um .mhmat; caminhos absolutos ou None."""
    if not mhmat or not os.path.isfile(mhmat):
        return None, None, (0.8, 0.8, 0.8)
    k = ler_chaves(mhmat, ("diffuseTexture", "normalmapTexture", "diffuseColor"))
    pasta = os.path.dirname(mhmat)

    def abs_(rel):
        if not rel:
            return None
        p = os.path.normpath(os.path.join(pasta, rel))
        if os.path.isfile(p):
            return p
        # alguns .mhmat apontam com caixa diferente
        alvo = os.path.basename(rel).lower()
        for a in os.listdir(pasta):
            if a.lower() == alvo:
                return os.path.join(pasta, a)
        return None

    cor = (0.8, 0.8, 0.8)
    if "diffuseColor" in k:
        try:
            cor = tuple(float(x) for x in k["diffuseColor"].split()[:3])
        except ValueError:
            pass
    return abs_(k.get("diffuseTexture")), abs_(k.get("normalmapTexture")), cor


# ====================================================================== 1. humano + peças

class Peca:
    """Uma malha do personagem (corpo, olhos, cabelo, cada roupa) e como tratá-la."""

    def __init__(self, obj, tipo, nome, **kw):
        self.obj, self.tipo, self.nome = obj, tipo, nome
        self.tex = kw.get("tex")
        self.normal = kw.get("normal")
        self.cor = kw.get("cor", (0.8, 0.8, 0.8))
        self.ops = kw.get("ops") or []
        self.camada = kw.get("camada", CAMADA[tipo])
        self.cobre = kw.get("cobre", tipo == "roupa")
        self.alfa = kw.get("alfa", tipo in TIPOS_ALFA)
        self.grupo = kw.get("grupo")
        self.rug = kw.get("rug", RUGOSIDADE[tipo])
        self.max_tris = kw.get("max_tris")
        self.ganho_alfa = kw.get("ganho_alfa", 1.7 if tipo in ("cabelo", "barba") else 1.0)
        self.sem_oclusao = kw.get("sem_oclusao", False)
        self.marcas = []      # só na pele: [(máscara no UV, cor, força, modo)]

    def copia(self):
        o = self.obj.copy()
        o.data = self.obj.data.copy()
        bpy.context.scene.collection.objects.link(o)
        p = Peca(o, self.tipo, self.nome)
        p.__dict__.update({k: v for k, v in self.__dict__.items() if k != "obj"})
        p.obj = o
        return p


def nomes_de_alvos():
    raiz = os.path.join(ambiente.USUARIO_BLENDER, "extensions", "user_default", "mpfb", "data", "targets")
    nomes = set()
    for p in glob.glob(os.path.join(raiz, "*", "*.target.gz")):
        nomes.add(os.path.basename(p)[:-len(".target.gz")])
    return nomes


PARES = (("decr", "incr"), ("down", "up"), ("in", "out"), ("backward", "forward"),
         ("concave", "convex"), ("compress", "uncompress"))


def expandir_alvos(alvos):
    """{"nose-hump": 0.6, "chin-width": -0.4, "cheek-bones": 0.5} -> lista de alvos do MakeHuman.

    Valor negativo escolhe o lado "decr/down/in/backward" do par; alvos com lado (olho, bochecha,
    orelha) são aplicados nos dois lados.
    """
    existentes = nomes_de_alvos()
    saida = []
    for nome, val in (alvos or {}).items():
        if abs(val) < 1e-4:
            continue
        achou = []
        if nome in existentes:
            achou = [nome]
        elif "l-" + nome in existentes:
            achou = ["l-" + nome, "r-" + nome]
        else:
            for neg, pos in PARES:
                a = "%s-%s" % (nome, pos if val > 0 else neg)
                if a in existentes:
                    achou = [a]
                    break
                if "l-" + a in existentes:
                    achou = ["l-" + a, "r-" + a]
                    break
        if not achou:
            raise ValueError("alvo de rosto/corpo desconhecido: %s" % nome)
        for a in achou:
            saida.append({"target": a, "value": float(abs(val))})
    return saida


def criar_humano(p, idx, usados):
    """MPFB: corpo com macros e alvos + esqueleto. Devolve (malha base, armadura)."""
    f = dict(p["fenotipo"])
    info = HumanService._create_default_human_info_dict()
    info["phenotype"] = {
        "gender": f.get("gender", 1.0), "age": f.get("age", 0.5), "muscle": f.get("muscle", 0.5),
        "weight": f.get("weight", 0.5), "proportions": f.get("proportions", 0.5), "height": f.get("height", 0.5),
        "cupsize": f.get("cupsize", 0.5), "firmness": f.get("firmness", 0.5),
        "race": {"asian": f.get("asian", 0.0), "caucasian": f.get("caucasian", 1.0), "african": f.get("african", 0.0)},
    }
    info["targets"] = expandir_alvos(p.get("alvos"))
    info["rig"] = RIG
    cfg = HumanService.get_default_deserialization_settings()
    cfg["subdiv_levels"] = 0
    base = HumanService.deserialize_from_dict(info, cfg)
    arm = base.parent
    assert arm and arm.type == "ARMATURE", "o MPFB não criou a armadura"
    return base, arm


def vestir(base, idx, chave, tipo_mpfb):
    caminho = idx.mhclo.get(chave)
    if not caminho:
        raise KeyError("asset não encontrado: %s" % chave)
    obj = HumanService.add_mhclo_asset(caminho, base, asset_type=tipo_mpfb, subdiv_levels=0, material_type="NONE",
                                       set_up_rigging=True, interpolate_weights=True, import_subrig=False,
                                       import_weights=True)
    k = ler_chaves(caminho, ("material",))
    mhmat = os.path.normpath(os.path.join(os.path.dirname(caminho), k["material"])) if "material" in k else None
    return obj, caminho, mhmat


def montar_pecas(p, idx, nome="", pasta_tex=None):
    """Cria corpo e veste tudo. Devolve (armadura, [Peca], usados)."""
    usados = []
    base, arm = criar_humano(p, idx, usados)
    pecas = []
    # rostos vivos: deslocamento de cada expressão em cada vértice da malha base (com as auxiliares)
    desl = rostos.medir(base, TargetService, DIR_EXPRESSAO, registrar)
    rostos.gravar(base, desl)

    # pele
    chave_pele = p["pele"]
    mhmat = idx.mhmat.get(chave_pele)
    if not mhmat:
        raise KeyError("pele não encontrada: %s" % chave_pele)
    dif, nor, cor = texturas_do_mhmat(mhmat)
    usados.append(idx.creditar(chave_pele, mhmat))
    pecas.append(Peca(base, "corpo", "corpo", tex=dif, normal=None, cor=cor, ops=p.get("pele_ops"), grupo="pele"))
    pecas[0].marcas = marcas_da_pele(p, base, idx, usados)

    # olhos (malha low-poly do sistema + textura da íris escolhida)
    obj, cam, _m = vestir(base, idx, "eyes/low-poly", "Eyes")
    mhmat = idx.mhmat.get("eyes/materials:" + p.get("olhos", "brown"))
    dif, _n, cor = texturas_do_mhmat(mhmat)
    usados.append(idx.creditar("eyes/low-poly", cam))
    usados.append(idx.creditar("eyes/materials:" + p.get("olhos", "brown"), mhmat))
    # o castanho do MakeHuman puxa para o vermelho: corrige para castanho de verdade
    ops_olhos = p.get("olhos_ops")
    if ops_olhos is None and p.get("olhos", "brown") == "brown":
        ops_olhos = [("trocar_matiz", 0.02, (0.36, 0.22, 0.12), {"largura": 0.09, "sat_min": 0.25})]
    # a órbita faz sombra no globo, e nenhuma sombra do jogo tem resolução para isso: vai pintada
    ops_olhos = list(ops_olhos or []) + [("multiplicar", (0.84, 0.80, 0.77))]
    registrar("olhos: " + ", ".join("raio %.1f mm, desvio da esfera %.2f mm" % (r * 1000, d * 1000)
                                    for _c, r, d in rostos.girar_olhos(obj)))
    pecas.append(Peca(obj, "olhos", "olhos", tex=dif, cor=cor, ops=ops_olhos, grupo="rosto", alfa=False))

    def veste_simples(defn, tipo, tipo_mpfb, grupo, cor_padrao=None):
        if not defn:
            return
        if isinstance(defn, str):
            defn = {"asset": defn}
        obj, cam, mhmat = vestir(base, idx, defn["asset"], tipo_mpfb)
        # a peça segue a pele nas expressões pela mesma ligação que a prende ao corpo (antes de qualquer
        # corte: a ligação é por índice de vértice)
        segue = rostos.da_ligacao(cam, desl, len(obj.data.vertices))
        if segue:
            rostos.gravar(obj, segue)
        dif, nor, cor = texturas_do_mhmat(mhmat)
        if defn.get("tex"):       # textura alternativa dentro da pasta do asset
            # (ou de outro avulso do mesmo autor: "pasta_do_avulso/arquivo.png")
            for alt in (os.path.join(os.path.dirname(cam), defn["tex"]),
                        os.path.join(ambiente.BAIXADOS, "avulsos", defn["tex"])):
                if os.path.isfile(alt):
                    dif = alt
                    break
            nid = os.path.normpath(defn["tex"]).split(os.sep)[0].split("_")[0]
            if nid.isdigit() and ("av" + nid) in idx.mhclo:
                usados.append(idx.creditar("av" + nid, idx.mhclo["av" + nid]))   # textura emprestada de outro avulso
        ops = list(defn.get("ops") or [])
        c = defn.get("cor", cor_padrao)
        if c and not defn.get("ops"):
            ops = [("tingir", c, {"contraste": defn.get("contraste", 1.0)})]
        usados.append(idx.creditar(defn["asset"], cam))
        nome = defn.get("nome") or os.path.splitext(os.path.basename(cam))[0]
        extras = {k: defn[k] for k in ("camada", "cobre", "alfa", "rug", "max_tris", "ganho_alfa", "sem_oclusao") if k in defn}
        if defn.get("sem_normal"):
            nor = None
        if tipo == "roupa":
            descrever_ilhas(obj, nome)
            if any(k in defn for k in ("manter_ilhas", "remover_ilhas", "remover_caixa")):
                n = filtrar_ilhas(obj, defn.get("manter_ilhas"), defn.get("remover_ilhas"), defn.get("remover_caixa"))
                registrar("ilhas removidas de %s: %d vértices" % (nome, n))
        ajeitar_peca(obj, defn)
        if defn.get("calva"):
            n = abrir_calva(obj, base, defn["calva"], defn.get("entradas", 0.0))
            registrar("calva em %s: -%d faces" % (nome, n))
        pc = Peca(obj, tipo, nome, tex=dif, normal=nor, cor=cor, ops=ops, grupo=defn.get("grupo", grupo), **extras)
        pc.defn = defn
        pc.mhclo = cam
        pecas.append(pc)

    cor_cabelo = (p.get("cabelo") or {}).get("cor") if isinstance(p.get("cabelo"), dict) else None
    sobr = p.get("sobrancelha")
    if sobr:
        d = {"asset": sobr} if isinstance(sobr, str) else dict(sobr)
        d.setdefault("cor", tuple(c * 0.75 for c in cor_cabelo) if cor_cabelo else None)
        veste_simples(d, "sobrancelha", "Eyebrows", "rosto")
    cil = p.get("cilios", "eyelashes/eyelashes01")
    if cil:
        veste_simples(cil, "cilios", "Eyelashes", "rosto")
    # dentes e língua: escondidos com a boca fechada, aparecem no alvo "boca"
    veste_simples({"asset": p.get("dentes", DENTES), "max_tris": 1100, "ops": [("multiplicar", (0.68, 0.60, 0.46))], "sem_oclusao": True, "alfa": False, "sem_normal": True},
                  "boca", "Teeth", "rosto")
    veste_simples({"asset": LINGUA, "max_tris": 260, "ops": [("multiplicar", (0.6, 0.5, 0.5))], "sem_oclusao": True, "alfa": False, "sem_normal": True},
                  "boca", "Tongue", "rosto")
    da_boca = [q for q in pecas if q.tipo == "boca"]
    if len(da_boca) == 2:
        registrar("língua segue o maxilar: até %.1f mm" % (rostos.seguir_maxilar(da_boca[1].obj, da_boca[0].obj) * 1000))
    veste_simples(p.get("cabelo"), "cabelo", "Hair", "pelos")
    barbas = p.get("barba") or []
    if isinstance(barbas, (str, dict)):
        barbas = [barbas]
    for b in barbas:
        veste_simples(b, "barba", "Clothes", "pelos", cor_padrao=cor_cabelo)
    for r in p.get("roupas") or []:
        veste_simples(r, "roupa", "Clothes", None)
    xales = p.get("xale") or []
    for x in ([xales] if isinstance(xales, dict) else xales):
        pecas.append(fazer_xale(base, arm, x, pasta_tex, nome))
    ajustar_roupas(pecas)
    return arm, pecas, usados


def _peca_do_asset(pecas, chave):
    return next((q for q in pecas if getattr(q, "defn", None) and q.defn.get("asset") == chave), None)


def ajustar_roupas(pecas):
    """Ajustes entre peças pedidos nas definições:
    - cortar_abaixo_de=<asset>: corta a peça (calça) um pouco abaixo do topo da outra (bota), para a
      calça entrar no cano em vez de atravessá-lo;
    - cortar_z=(z0, z1): apaga as faces inteiramente dentro dessa faixa de altura (metros);
    - por_fora=True: empurra a peça para fora das roupas de camada inferior que a engolem."""
    for q in pecas:
        d = getattr(q, "defn", None) or {}
        alvo = d.get("cortar_abaixo_de")
        if alvo:
            ref = _peca_do_asset(pecas, alvo)
            if ref is not None:
                topo = max((ref.obj.matrix_world @ v.co).z for v in ref.obj.data.vertices)
                n = cortar_faixa(q.obj, -1.0, topo - d.get("folga_corte", 0.05))
                registrar("corte de %s abaixo de z=%.2f: -%d faces" % (q.nome, topo - 0.05, n))
        if d.get("cortar_z"):
            n = cortar_faixa(q.obj, d["cortar_z"][0], d["cortar_z"][1])
            registrar("corte de %s na faixa %s: -%d faces" % (q.nome, d["cortar_z"], n))
        if d.get("farrapos"):
            f = d["farrapos"] if isinstance(d["farrapos"], dict) else {"altura": float(d["farrapos"])}
            n = esfarrapar(q.obj, f.get("altura", 0.07), semente_de(q.nome, "farrapos"), f.get("buracos", 0))
            registrar("farrapos em %s: -%d faces" % (q.nome, n))
    for q in pecas:
        d = getattr(q, "defn", None) or {}
        if d.get("por_fora"):
            baixo = [r.obj for r in pecas if r.tipo == "roupa" and r.camada < q.camada]
            n = empurrar_para_fora(q.obj, baixo, folga=d.get("folga", 0.006))
            registrar("%s empurrada para fora: %d vértices" % (q.nome, n))


def esfarrapar(obj, altura=0.07, semente=0, buracos=0):
    """Barra em farrapos: apaga as faces de baixo da peça até uma altura que varia ao redor do corpo
    (dentes irregulares), e opcionalmente abre `buracos` fendas que sobem da barra."""
    rng = np.random.default_rng(semente + 5)
    fases = rng.random(5) * 6.283
    freqs = (3, 5, 8, 13, 21)
    mw = obj.matrix_world
    zs = [(mw @ v.co).z for v in obj.data.vertices]
    if not zs:
        return 0
    z0, z1 = min(zs), max(zs)
    # rasgões: fendas estreitas que sobem da barra (ângulo em volta do corpo, meia-largura, até que altura)
    rasgos = [(rng.random() * 6.283 - 3.1416, 0.018 + 0.03 * rng.random(), z0 + altura * (1.2 + 2.2 * rng.random()))
              for _ in range(buracos)]
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    fora = []
    for f in bm.faces:
        c = mw @ f.calc_center_median()
        ang = math.atan2(c.y, c.x)
        r = sum(math.sin(ang * k + ph) / (i + 1.5) for i, (k, ph) in enumerate(zip(freqs, fases)))
        r = min(1.0, max(0.0, 0.5 + 0.55 * r))
        if c.z < z0 + altura * r:
            fora.append(f)
            continue
        for a0, da, zt in rasgos:
            d = abs((ang - a0 + 3.1416) % 6.2832 - 3.1416)
            if d < da * (1.0 - 0.6 * (c.z - z0) / max(zt - z0, 1e-6)) and c.z < zt:      # a fenda afina para cima
                fora.append(f)
                break
    n = len(fora)
    if n:
        bmesh.ops.delete(bm, geom=fora, context="FACES")
        soltos = [v for v in bm.verts if not v.link_faces]
        if soltos:
            bmesh.ops.delete(bm, geom=soltos, context="VERTS")
        bm.to_mesh(obj.data)
        obj.data.update()
    bm.free()
    return n


def cortar_faixa(obj, z0, z1):
    mw = obj.matrix_world
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    faces = [f for f in bm.faces if all(z0 <= (mw @ v.co).z <= z1 for v in f.verts)]
    n = len(faces)
    if n:
        bmesh.ops.delete(bm, geom=faces, context="FACES")
        soltos = [v for v in bm.verts if not v.link_faces]
        if soltos:
            bmesh.ops.delete(bm, geom=soltos, context="VERTS")
        bm.to_mesh(obj.data)
        obj.data.update()
    bm.free()
    return n


def empurrar_para_fora(obj, inferiores, folga=0.006, alcance=0.09):
    """Vértices da peça que estão por dentro de uma roupa de baixo (o raio pela normal bate no avesso
    dela a menos de `alcance`) são levados para fora dela, com `folga`. O deslocamento é espalhado
    pelos vizinhos para a peça não ficar espetada."""
    bvh = bvh_de(inferiores)
    if bvh is None:
        return 0
    mw = obj.matrix_world
    imw = mw.inverted()
    m3 = mw.to_3x3()
    me = obj.data
    nv = len(me.vertices)
    desl = np.zeros(nv, np.float32)
    normais = []
    for v in me.vertices:
        n = m3 @ v.normal
        if n.length < 1e-6:
            normais.append(None)
            continue
        n.normalize()
        normais.append(n)
        pt = mw @ v.co
        ini, soma = pt, 0.0
        for _ in range(3):                    # pode haver mais de uma camada por cima
            loc, nor, _i, dist = bvh.ray_cast(ini + n * 0.0005, n, alcance - soma)
            if loc is None:
                break
            soma += dist + 0.0005
            if nor.dot(n) > 0.0:              # bateu no avesso: estava por dentro
                desl[v.index] = soma + folga
            ini = loc
    movidos = int((desl > 0).sum())
    if not movidos:
        return 0
    viz = [[] for _ in range(nv)]
    for e in me.edges:
        a, b = e.vertices
        viz[a].append(b)
        viz[b].append(a)
    for _ in range(4):
        novo = desl.copy()
        for i in range(nv):
            if viz[i]:
                novo[i] = max(desl[i], 0.7 * float(np.mean(desl[viz[i]])))
        desl = novo
    for v in me.vertices:
        n = normais[v.index]
        if n is not None and desl[v.index] > 0:
            v.co = imw @ ((mw @ v.co) + n * float(desl[v.index]))
    me.update()
    return movidos


# ====================================================================== 1b. marcas na pele, calva, xale

DIR_ALVOS = os.path.join(ambiente.USUARIO_BLENDER, "extensions", "user_default", "mpfb", "data", "targets")
DIR_EXPRESSAO = os.path.join(DIR_ALVOS, "expression", "units", "caucasian")


def ler_alvo(caminho):
    """Lê um .target(.gz) do MakeHuman: {índice do vértice da malha base: (dx, dy, dz)} já no sistema
    do Blender (o arquivo vem em decímetros com Y para cima; a malha do MPFB está em metros, Z para cima)."""
    import gzip
    abre = gzip.open if caminho.endswith(".gz") else open
    desl = {}
    with abre(caminho, "rt", encoding="utf-8", errors="replace") as f:
        for linha in f:
            p = linha.split()
            if len(p) < 4 or p[0].startswith("#"):
                continue
            try:
                i, x, y, z = int(p[0]), float(p[1]), float(p[2]), float(p[3])
            except ValueError:
                continue
            desl[i] = (x * 0.1, -z * 0.1, y * 0.1)
    return desl


def posicoes_atuais(base):
    """Posição de cada vértice da malha base com todos os alvos ligados (sem assar nada)."""
    n = len(base.data.vertices)
    co = np.zeros(n * 3, np.float32)
    if base.data.shape_keys:
        k = base.shape_key_add(name="tmp_mistura", from_mix=True)
        k.data.foreach_get("co", co)
        base.shape_key_remove(k)
    else:
        base.data.vertices.foreach_get("co", co)
    return co.reshape(-1, 3)


def marcos_do_rosto(base):
    """Pontos do rosto achados pelos alvos de expressão do MakeHuman (os vértices que cada músculo mais
    mexe): cantos da boca, pálpebras, asas do nariz. Devolve {nome: [pontos 3D]} na malha atual."""
    co = posicoes_atuais(base)
    i_pele = base.vertex_groups["body"].index
    pele = np.array([any(g.group == i_pele for g in v.groups) for v in base.data.vertices])

    def mais_mexidos(alvo, k=1):
        d = ler_alvo(os.path.join(DIR_EXPRESSAO, alvo + ".target.gz"))
        ordem = sorted((i for i in d if i < len(co) and pele[i]), key=lambda i: -(d[i][0] ** 2 + d[i][1] ** 2 + d[i][2] ** 2))[:k]
        return [co[i] for i in ordem]

    canto = mais_mexidos("mouth-corner-puller", 40)
    esq = [c for c in canto if c[0] > 0.004]
    dir_ = [c for c in canto if c[0] < -0.004]
    canto_e = np.mean(esq[:6], 0) if esq else None
    canto_d = np.mean(dir_[:6], 0) if dir_ else None
    palp_e = np.mean(mais_mexidos("eye-left-closure", 8), 0)
    palp_d = np.mean(mais_mexidos("eye-right-closure", 8), 0)
    if palp_e[0] < palp_d[0]:        # "left" é a esquerda do personagem (+X); garante a ordem
        palp_e, palp_d = palp_d, palp_e
    asa_e = np.mean(mais_mexidos("nose-left-dilatation", 6), 0)
    asa_d = np.mean(mais_mexidos("nose-right-dilatation", 6), 0)
    centro_nariz = (asa_e + asa_d) / 2
    # ponta do nariz: o vértice mais à frente (menor Y) perto do plano do meio, na altura das asas
    perto = pele & (np.abs(co[:, 0]) < 0.006) & (np.abs(co[:, 2] - centro_nariz[2]) < 0.018) & (np.abs(co[:, 1] - centro_nariz[1]) < 0.05)
    ponta = co[perto][np.argmin(co[perto][:, 1])] if perto.any() else centro_nariz
    larg = float(abs(palp_e[0] - palp_d[0]))          # distância entre os olhos: a régua do rosto
    m = {"olho_e": palp_e, "olho_d": palp_d, "nariz": ponta, "regua": larg}
    if canto_e is not None and canto_d is not None:
        m["canto_e"], m["canto_d"] = canto_e, canto_d
        m["boca"] = (canto_e + canto_d) / 2
    return m


def _superficie(bvh, p):
    loc = bvh.find_nearest(Vector([float(x) for x in p]))[0]
    return np.array(loc, np.float32) if loc is not None else np.asarray(p, np.float32)


def pontos_da_marca(lugar, m, bvh):
    """Onde pintar cada marca: [(ponto 3D na pele, raio em metros)]."""
    r = m["regua"]                      # ~6,5 cm num adulto
    oe, od, nz = m["olho_e"], m["olho_d"], m["nariz"]
    if lugar == "faces":                # maçãs do rosto: mancha oval, abaixo e para fora de cada olho
        dz = (oe[2] - nz[2])
        return [(_superficie(bvh, (o[0] * fx, o[1], nz[2] + dz * fz)), r * fr)
                for o in (oe, od) for fx, fz, fr in ((1.20, 0.12, 0.34), (1.55, 0.02, 0.30))]
    if lugar == "nariz":
        return [(nz, r * 0.26)]
    if lugar == "olheiras":
        return [(_superficie(bvh, (o[0], o[1], o[2] - r * 0.24)), r * 0.24) for o in (oe, od)]
    if lugar == "labios" and "boca" in m:
        ce, cd = m["canto_e"], m["canto_d"]
        return [(_superficie(bvh, ce + (cd - ce) * t + np.array([0, -0.004, 0])), r * 0.16) for t in (0.2, 0.4, 0.6, 0.8)]
    raise ValueError("lugar de marca desconhecido: %s" % lugar)


def desenhar_no_uv(obj, valores, lado, minimo=0.02):
    """Desenha um valor por face (0..1) no espaço UV de `obj` e suaviza. Devolve imagem lado×lado."""
    from PIL import Image, ImageDraw, ImageFilter
    me = obj.data
    uv = uv_ativo(obj).data
    arr = np.zeros(len(uv) * 2, np.float32)
    uv.foreach_get("uv", arr)
    arr = arr.reshape(-1, 2)
    arr = arr - np.floor(arr.min(0)) if arr.size else arr
    im = Image.new("L", (lado, lado), 0)
    d = ImageDraw.Draw(im)
    for i in np.nonzero(valores > minimo)[0]:
        pol = me.polygons[int(i)]
        pts = [(float(arr[k][0]) * lado, (1.0 - float(arr[k][1])) * lado)
               for k in range(pol.loop_start, pol.loop_start + pol.loop_total)]
        c = int(min(1.0, float(valores[i])) * 255)
        d.polygon(pts, fill=c, outline=c)
    return np.asarray(im.filter(ImageFilter.GaussianBlur(max(1.5, lado / 170.0))), np.float32) / 255.0


def marcas_da_pele(p, base, idx, usados, lado=512):
    """Calcula, com a malha base ainda inteira, as máscaras das marcas pedidas em p["pele_marcas"]:
        ("faces" | "nariz" | "olheiras" | "labios", cor, força[, {"raio": fator}])
        ("barba", cor, força, {"asset": <barba>})      barba por fazer onde a peça cobriria a pele
        ("cabelo", cor, força, {"asset": <cabelo>})    cabelo cortado rente, pintado no couro cabeludo
    Devolve [(máscara no UV do corpo, cor, força, modo)] para textura_da_peca aplicar na pele."""
    pedidos = p.get("pele_marcas") or []
    if not pedidos:
        return []
    co = posicoes_atuais(base)
    me = base.data
    n = len(me.polygons)
    cen = np.zeros((n, 3), np.float32)
    nor = np.zeros((n, 3), np.float32)
    for pol in me.polygons:
        vs = co[list(pol.vertices)]
        cen[pol.index] = vs.mean(0)
        a, b, c = vs[0], vs[1], vs[2]
        nn = np.cross(b - a, c - a)
        nor[pol.index] = nn / max(float(np.linalg.norm(nn)), 1e-9)
    # só a pele de verdade (grupo "body"): a malha base traz também as malhas auxiliares
    i_corpo = base.vertex_groups["body"].index
    no_corpo = np.array([any(g.group == i_corpo for g in v.groups) for v in me.vertices])
    face_pele = np.array([all(no_corpo[i] for i in pol.vertices) for pol in me.polygons])
    bvh = BVHTree.FromPolygons([Vector(c) for c in co.tolist()],
                               [list(pol.vertices) for pol in me.polygons if face_pele[pol.index]])
    marcos = marcos_do_rosto(base)
    saida = []
    for pedido in pedidos:
        lugar, cor, forca = pedido[0], pedido[1], pedido[2]
        kw = pedido[3] if len(pedido) > 3 else {}
        if lugar in ("barba", "cabelo"):
            molde = kw.get("asset", "av3658" if lugar == "barba" else "hair/short04")
            grupos_antes = {g.name for g in base.vertex_groups}
            mods_antes = {m.name for m in base.modifiers}
            obj, cam, _m = vestir(base, idx, molde, "Clothes" if lugar == "barba" else "Hair")
            usados.append(idx.creditar(molde, cam))
            bv = bvh_de([obj])
            val = np.zeros(n, np.float32)
            for i in np.nonzero(face_pele)[0]:
                c, nn = Vector(cen[i].tolist()), Vector(nor[i].tolist())
                if bv.ray_cast(c - nn * 0.004, nn, 0.03)[0] is not None:
                    val[i] = 1.0
            bpy.data.objects.remove(obj, do_unlink=True)
            # a peça só serviu de molde: não pode deixar no corpo o grupo "Delete" nem a máscara dela
            for m in [m for m in base.modifiers if m.name not in mods_antes]:
                base.modifiers.remove(m)
            for g in [g for g in base.vertex_groups if g.name not in grupos_antes]:
                base.vertex_groups.remove(g)
            mapa = desenhar_no_uv(base, val, lado)
            rng = np.random.default_rng(semente_de(lugar, str(cor)))
            mapa = mapa * (0.55 + 0.45 * rng.random(mapa.shape).astype(np.float32))    # pontilhado de pelos
            saida.append((mapa, cor, forca, "multiplicar"))
            continue
        val = np.zeros(n, np.float32)
        for ponto, raio in pontos_da_marca(lugar, marcos, bvh):
            raio *= kw.get("raio", 1.0)
            d2 = ((cen - np.asarray(ponto, np.float32)[None, :]) ** 2).sum(1)
            val = np.maximum(val, np.exp(-d2 / (raio * raio)))
        val[~face_pele] = 0
        saida.append((desenhar_no_uv(base, val, lado), cor, forca, kw.get("modo", "misturar")))
    return saida


def abrir_calva(cabelo_obj, corpo_obj, quanto, frente=0.0):
    """Calva: apaga as faces do cabelo no alto da cabeça (a menos de `quanto` metros abaixo do topo do
    cabelo). `frente` > 0 avança a calva para a testa (entradas)."""
    mw = cabelo_obj.matrix_world
    topo = max((mw @ v.co).z for v in cabelo_obj.data.vertices)      # o alto do próprio cabelo
    ys = [(mw @ v.co).y for v in cabelo_obj.data.vertices]
    y_frente, y_tras = min(ys), max(ys)
    bm = bmesh.new()
    bm.from_mesh(cabelo_obj.data)
    fora = []
    for f in bm.faces:
        c = mw @ f.calc_center_median()
        t = (c.y - y_frente) / max(y_tras - y_frente, 1e-6)      # 0 = testa, 1 = nuca
        limite = quanto * (1.0 + frente * max(0.0, 1.0 - t * 2.0))
        if c.z > topo - limite:
            fora.append(f)
    n = len(fora)
    if n:
        bmesh.ops.delete(bm, geom=fora, context="FACES")
        soltos = [v for v in bm.verts if not v.link_faces]
        if soltos:
            bmesh.ops.delete(bm, geom=soltos, context="VERTS")
        bm.to_mesh(cabelo_obj.data)
        cabelo_obj.data.update()
    bm.free()
    return n


def escalar_peca(obj, fator):
    """Estica/achata uma peça em torno do próprio centro (bigode espetado, barba mais larga)."""
    cs = np.array([v.co[:] for v in obj.data.vertices], np.float32)
    c = (cs.min(0) + cs.max(0)) / 2
    for v in obj.data.vertices:
        v.co = Vector(((v.co.x - c[0]) * fator[0] + c[0], (v.co.y - c[1]) * fator[1] + c[1], (v.co.z - c[2]) * fator[2] + c[2]))
    obj.data.update()


def ajeitar_peca(obj, defn):
    """Ajustes de forma pedidos na definição da peça, antes de qualquer corte:
    escala=(x, y, z) em torno do centro; desloca=(dx, dy, dz) em metros; inclina=graus (gira em torno do
    eixo X pelo pé da peça: positivo joga o alto para trás); amassar=k (entorta o alto para o lado, como
    chapéu velho); sem_aba=True (tira do chapéu o que passa do diâmetro da copa)."""
    if defn.get("escala"):
        escalar_peca(obj, defn["escala"])
    me = obj.data
    if defn.get("sem_aba"):
        cs = np.array([v.co[:] for v in me.vertices], np.float32)
        z0, z1 = float(cs[:, 2].min()), float(cs[:, 2].max())
        copa = cs[cs[:, 2] > z0 + 0.55 * (z1 - z0)]
        cx, cy = (copa[:, 0].min() + copa[:, 0].max()) / 2, (copa[:, 1].min() + copa[:, 1].max()) / 2
        rx, ry = (copa[:, 0].max() - copa[:, 0].min()) / 2, (copa[:, 1].max() - copa[:, 1].min()) / 2
        # saem as faces que são só aba (em cima e embaixo dela); os vértices da aba que sobram presos à
        # copa são recolhidos para a parede dela, senão a boca do chapéu ficaria em dentes
        folga = defn.get("folga_aba", 1.04)

        def fora(co):
            return math.sqrt(((co.x - cx) / (rx * folga)) ** 2 + ((co.y - cy) / (ry * folga)) ** 2) if co.z <= z0 + 0.5 * (z1 - z0) else 0.0

        bm = bmesh.new()
        bm.from_mesh(me)
        so_aba = [f for f in bm.faces if all(fora(v.co) > 1.0 for v in f.verts)]
        bmesh.ops.delete(bm, geom=so_aba, context="FACES")
        soltos = [v for v in bm.verts if not v.link_faces]
        if soltos:
            bmesh.ops.delete(bm, geom=soltos, context="VERTS")
        n = 0
        for v in bm.verts:
            q = fora(v.co)
            if q > 1.0:
                v.co.x = cx + (v.co.x - cx) / q
                v.co.y = cy + (v.co.y - cy) / q
                n += 1
        bm.to_mesh(me)
        bm.free()
        registrar("aba tirada de %s: %d faces, %d vértices recolhidos" % (obj.name, len(so_aba), n))
    if defn.get("amassar") or defn.get("inclina") or defn.get("desloca"):
        cs = np.array([v.co[:] for v in me.vertices], np.float32)
        z0, z1 = float(cs[:, 2].min()), float(cs[:, 2].max())
        cy = float((cs[:, 1].min() + cs[:, 1].max()) / 2)
        k = defn.get("amassar", 0.0)
        ang = math.radians(defn.get("inclina", 0.0))
        d = defn.get("desloca", (0.0, 0.0, 0.0))
        for v in me.vertices:
            x, y, z = v.co
            t = (z - z0) / max(z1 - z0, 1e-6)
            if k:
                x += k * (z1 - z0) * t * t                    # o alto cai para um lado
                z -= k * 0.5 * (z1 - z0) * t * max(0.0, x - float(cs[:, 0].mean())) / max(float(np.ptp(cs[:, 0])), 1e-6)
            if ang:
                yy, zz = y - cy, z - z0
                y = cy + yy * math.cos(ang) + zz * math.sin(ang)
                z = z0 - yy * math.sin(ang) + zz * math.cos(ang)
            v.co = Vector((x + d[0], y + d[1], z + d[2]))
    me.update()


def fazer_xale(base, arm, defn, pasta_tex, nome):
    """Fabrica um xale: copia a pele dos ombros, do alto das costas e do peito e dos braços até perto
    do cotovelo, alisa e engorda para fora. Herda os pesos do corpo, então acompanha os ombros.
    A malha vem da malha base do MakeHuman (CC0); a textura é gerada aqui."""
    ossos = arm.data.bones
    ombro = {s: arm.matrix_world @ ossos["upperarm_" + s].head_local for s in ("l", "r")}
    cotov = {s: arm.matrix_world @ ossos["lowerarm_" + s].head_local for s in ("l", "r")}
    z_pescoco = (arm.matrix_world @ ossos["neck_01"].head_local).z
    z_cabeca = (arm.matrix_world @ ossos["head"].head_local).z
    sobe = defn.get("pescoco", 0.0)                 # 0..1: quanto do pescoço a peça enrola
    z_gola = z_pescoco + 0.012 + sobe * (z_cabeca - z_pescoco)
    z_ombro = (ombro["l"].z + ombro["r"].z) / 2
    larg = abs(ombro["l"].x - ombro["r"].x)
    desce_frente = defn.get("frente", 0.42) * larg
    desce_costas = defn.get("costas", 0.78) * larg
    ate_braco = defn.get("braco", 0.72)

    copia = base.copy()
    copia.data = base.data.copy()
    bpy.context.scene.collection.objects.link(copia)
    if copia.data.shape_keys:
        TargetService.bake_targets(copia)
    so_armadura(copia)
    bm = bmesh.new()
    bm.from_mesh(copia.data)
    dl = bm.verts.layers.deform.verify()
    i_corpo = copia.vertex_groups["body"].index
    y_meio = (ombro["l"].y + ombro["r"].y) / 2
    i_pesc = copia.vertex_groups["neck_01"].index if "neck_01" in copia.vertex_groups else None

    def dentro(v):
        if i_corpo not in v[dl]:
            return False
        c = v.co
        lado_ = "l" if c.x > 0 else "r"
        eixo = cotov[lado_] - ombro[lado_]
        t = (c - ombro[lado_]).dot(eixo) / eixo.length_squared
        if abs(c.x) > abs(ombro[lado_].x) - 0.015:       # ombro e braço: até um pouco antes do cotovelo
            return -0.6 < t < ate_braco
        if c.z > z_pescoco + 0.012:
            # acima da base do pescoço só entra o que é pescoço mesmo (pelo peso do osso), até a gola
            return sobe > 0 and i_pesc is not None and c.z < z_gola and v[dl].get(i_pesc, 0.0) > 0.3
        # tronco: a barra desce em bico no meio das costas e menos no peito
        meio = 1.0 - min(1.0, abs(c.x) / (larg * 0.5))
        desce = (desce_costas if c.y > y_meio else desce_frente) * (0.62 + 0.38 * meio)
        return c.z > z_ombro - desce

    marc = {v.index for v in bm.verts if dentro(v)}
    fora = [f for f in bm.faces if not all(v.index in marc for v in f.verts)]
    bmesh.ops.delete(bm, geom=fora, context="FACES")
    soltos = [v for v in bm.verts if not v.link_faces]
    if soltos:
        bmesh.ops.delete(bm, geom=soltos, context="VERTS")
    # fica só o maior pedaço (a seleção por altura pode deixar farelos)
    bm.verts.ensure_lookup_table()
    for _ in range(defn.get("alisar", 10)):
        bmesh.ops.smooth_vert(bm, verts=[v for v in bm.verts if not v.is_boundary], factor=0.5,
                              use_axis_x=True, use_axis_y=True, use_axis_z=True)
    for _ in range(3):      # a barra recortada em degraus pelos quadrados da malha fica mais corrida
        bmesh.ops.smooth_vert(bm, verts=[v for v in bm.verts if v.is_boundary], factor=0.5,
                              use_axis_x=True, use_axis_y=True, use_axis_z=True)
    bm.normal_update()
    folga = defn.get("folga", 0.022)
    for v in bm.verts:
        v.co += v.normal * folga
    bm.to_mesh(copia.data)
    bm.free()
    copia.data.update()
    copia.data.materials.clear()
    copia.name = "xale"
    grandes = ilhas(copia)
    if len(grandes) > 1:
        filtrar_ilhas(copia, manter=[0])
    tex = os.path.join(pasta_tex, "%s_%s_base.png" % (nome, defn.get("nome", "xale")))
    tx.gravar(tx.tecido(512, defn.get("cor", (0.16, 0.30, 0.20)), semente_de(nome, defn.get("nome", "xale")),
                        xadrez=defn.get("xadrez")), tex, alfa=False)
    rotulo = defn.get("nome", "xale")
    copia.name = rotulo
    pc = Peca(copia, "roupa", rotulo, tex=tex, cor=defn.get("cor", (0.16, 0.30, 0.20)), ops=defn.get("ops"),
              camada=defn.get("camada", 5.5), rug=0.95, max_tris=defn.get("max_tris", 2600))
    pc.defn = {"asset": rotulo, "por_fora": True, "folga": defn.get("folga_roupa", 0.009)}
    return pc


# ====================================================================== 2. corpo e ilhas

def ilhas(obj):
    """Partes soltas da malha, maiores primeiro (empate: menor índice de vértice). Lista de listas de índices."""
    me = obj.data
    pai = list(range(len(me.vertices)))

    def raiz(a):
        while pai[a] != a:
            pai[a] = pai[pai[a]]
            a = pai[a]
        return a

    for e in me.edges:
        a, b = raiz(e.vertices[0]), raiz(e.vertices[1])
        if a != b:
            pai[b] = a
    grupos = {}
    for i in range(len(me.vertices)):
        grupos.setdefault(raiz(i), []).append(i)
    return sorted(grupos.values(), key=lambda g: (-len(g), g[0]))


def descrever_ilhas(obj, nome, limite=45):
    lista = ilhas(obj)
    if len(lista) < 2:
        return
    registrar("ilhas de %s (%d):" % (nome, len(lista)))
    for i, g in enumerate(lista[:limite]):
        cs = [obj.data.vertices[v].co for v in g]
        registrar("   %2d %5dv  x %+.2f..%+.2f  y %+.2f..%+.2f  z %.2f..%.2f" % (
            i, len(g), min(c.x for c in cs), max(c.x for c in cs), min(c.y for c in cs), max(c.y for c in cs),
            min(c.z for c in cs), max(c.z for c in cs)))


def filtrar_ilhas(obj, manter=None, remover=None, remover_caixa=None):
    """Fica só com as ilhas de `manter`, ou tira as de `remover`; `remover_caixa` tira ilhas cujo centro
    cai numa caixa (xmin, xmax, zmin, zmax) em metros (x do personagem: + é a esquerda dele)."""
    lista = ilhas(obj)
    fora = set()
    for i, g in enumerate(lista):
        tira = False
        if manter is not None and i not in manter:
            tira = True
        if remover is not None and i in remover:
            tira = True
        if remover_caixa is not None and not tira:
            cs = [obj.data.vertices[v].co for v in g]
            cx = sum(c.x for c in cs) / len(cs)
            cz = sum(c.z for c in cs) / len(cs)
            for (x0, x1, z0, z1, max_v) in remover_caixa:
                if x0 <= cx <= x1 and z0 <= cz <= z1 and len(g) <= max_v:
                    tira = True
        if tira:
            fora.update(g)
    if not fora:
        return 0
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.verts.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[bm.verts[i] for i in fora], context="VERTS")
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    return len(fora)


def so_armadura(obj):
    for m in list(obj.modifiers):
        if m.type != "ARMATURE":
            obj.modifiers.remove(m)


def finalizar_corpo(peca, manter_delete=()):
    """Assa os alvos e apaga malha auxiliar + vértices que as peças mandam esconder."""
    base = peca.obj
    if base.data.shape_keys:
        TargetService.bake_targets(base)
    so_armadura(base)
    bm = bmesh.new()
    bm.from_mesh(base.data)
    dl = bm.verts.layers.deform.verify()
    i_corpo = base.vertex_groups["body"].index
    i_del = [g.index for g in base.vertex_groups
             if g.name.startswith("Delete.") and not any(k in g.name for k in manter_delete)]
    apagar = []
    for v in bm.verts:
        d = v[dl]
        if i_corpo not in d or any(d.get(i, 0.0) > 0.0 for i in i_del):
            apagar.append(v)
    bmesh.ops.delete(bm, geom=apagar, context="VERTS")
    bm.to_mesh(base.data)
    bm.free()
    base.data.update()


# ====================================================================== 3. oclusão por raios

def _direcoes(k=28):
    """Direções num hemisfério (z = normal), espiral de Fibonacci, mais a própria normal."""
    ds = [Vector((0, 0, 1))]
    ouro = math.pi * (3 - math.sqrt(5))
    for i in range(k):
        z = 1 - (i + 0.5) / k          # 1..0
        r = math.sqrt(max(0.0, 1 - z * z))
        a = i * ouro
        ds.append(Vector((math.cos(a) * r, math.sin(a) * r, z)))
    return ds


DIRECOES = _direcoes()
ELEV_MIN = math.sin(math.radians(-25))   # ninguém olha o personagem muito de baixo


def bvh_de(objs):
    verts, polis = [], []
    for o in objs:
        base = len(verts)
        m = o.matrix_world
        verts.extend(m @ v.co for v in o.data.vertices)
        polis.extend([base + i for i in pol.vertices] for pol in o.data.polygons)
    if not polis:
        return None
    return BVHTree.FromPolygons(verts, polis, all_triangles=False, epsilon=0.0)


def vertices_cobertos(obj, bvh, centro=None, d_dentro=0.02):
    """Índices dos vértices que ninguém vê: todas as direções do hemisfério batem numa peça de cima,
    ou o vértice está do lado de fora dela a menos de d_dentro (furando).

    Com `centro` (cabelo), "para fora" é a direção centro→vértice em vez da normal.
    """
    mw = obj.matrix_world
    m3 = mw.to_3x3()
    cobertos = set()
    furando = set()      # só no modo `centro`: vértices do lado de fora da peça de cima
    for v in obj.data.vertices:
        pt = mw @ v.co
        if centro is not None:
            para_fora = pt - centro
            dist_c = para_fora.length
            if dist_c < 1e-6:
                continue
            n = para_fora / dist_c
            # do lado de fora da peça de cima (cabelo furando o chapéu)?
            if bvh.ray_cast(pt - n * 0.001, -n, dist_c)[0] is not None:
                cobertos.add(v.index)
                furando.add(v.index)
                continue
        else:
            n = (m3 @ v.normal)
            if n.length < 1e-6:
                continue
            n.normalize()
            if bvh.ray_cast(pt - n * 0.0005, -n, d_dentro)[0] is not None:
                cobertos.add(v.index)
                continue
        t = n.orthogonal().normalized()
        b = n.cross(t)
        livre = False
        testou = False
        for d in DIRECOES:
            w = t * d.x + b * d.y + n * d.z
            if w.z < ELEV_MIN:
                continue
            testou = True
            if bvh.ray_cast(pt + w * 0.002, w, 4.0)[0] is None:
                livre = True
                break
        if testou and not livre:
            cobertos.add(v.index)
    return cobertos, furando


def apagar_faces_cobertas(obj, cobertos, furando=()):
    """Apaga as faces com todos os vértices cobertos e as que têm algum vértice em `furando`
    (mecha de cabelo com uma ponta para fora do chapéu ou do lenço)."""
    if not cobertos:
        return 0
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    faces = [f for f in bm.faces if all(v.index in cobertos for v in f.verts)
             or any(v.index in furando for v in f.verts)]
    n = len(faces)
    if n:
        bmesh.ops.delete(bm, geom=faces, context="FACES")
        bm.to_mesh(obj.data)
        obj.data.update()
    bm.free()
    return n


def centro_da_cabeca(arm):
    b = arm.data.bones["head"]
    return arm.matrix_world @ ((b.head_local + b.tail_local) / 2)


def oclusao(pecas, arm, d_corpo=0.02, d_roupa=0.012, recuo_corpo=0.0):
    """Remove de cada peça as faces escondidas pelas peças de camada superior.

    d_corpo/d_roupa: até que distância um vértice que fura a peça de cima é tratado como escondido.
    recuo_corpo: quanto a pele escondida recua para dentro (usado no modelo de longe, já decimado)."""
    centro = centro_da_cabeca(arm)
    camadas = sorted({p.camada for p in pecas})
    # as árvores são montadas antes de qualquer remoção
    arvores = {c: bvh_de([q.obj for q in pecas if q.cobre and q.camada > c]) for c in camadas}
    for p in pecas:
        if p.tipo in ("olhos", "sobrancelha", "cilios") or p.sem_oclusao:
            continue
        bvh = arvores.get(p.camada)
        if bvh is None:
            continue
        cob, fur = vertices_cobertos(p.obj, bvh, centro=centro if p.tipo in ("cabelo", "barba") else None,
                                     d_dentro=d_corpo if p.tipo == "corpo" else d_roupa)
        recuo = 0.007 if p.tipo == "roupa" else (recuo_corpo if p.tipo == "corpo" else 0.0)
        if recuo and cob:
            # o que sobra da roupa de baixo (faces meio cobertas) recua uns milímetros nos vértices
            # escondidos, senão volta a furar a peça de cima depois da decimação
            mw = p.obj.matrix_world
            imw, m3 = mw.inverted(), mw.to_3x3()
            for i in cob:
                v = p.obj.data.vertices[i]
                nrm = m3 @ v.normal
                if nrm.length > 1e-6:
                    v.co = imw @ ((mw @ v.co) - nrm.normalized() * recuo)
            p.obj.data.update()
        n = apagar_faces_cobertas(p.obj, cob, fur if p.tipo == "cabelo" else ())
        registrar("oclusão %-22s -%d faces" % (p.nome, n))


# ====================================================================== 4. decimação

OSSOS_MAO = ("hand_", "index_", "middle_", "ring_", "pinky_", "thumb_")
TETO_PADRAO = {"cabelo": 5000, "barba": 2600, "roupa": 9000}


def n_tris(obj):
    return sum(len(pol.vertices) - 2 for pol in obj.data.polygons)


def decimar(obj, razao, grupo=None):
    """Colapso de arestas até `razao` dos triângulos. Com `grupo`, só os vértices do grupo são candidatos."""
    if razao >= 0.995 or n_tris(obj) < 40:
        return
    m = obj.modifiers.new("decimar", "DECIMATE")
    m.decimate_type = "COLLAPSE"
    m.ratio = max(0.02, min(1.0, razao))
    m.use_collapse_triangulate = True
    if grupo:
        m.vertex_group = grupo
    # o decimador precisa ser o primeiro da pilha para ser aplicado sozinho
    while obj.modifiers.find(m.name) > 0:
        obj.modifiers.move(obj.modifiers.find(m.name), obj.modifiers.find(m.name) - 1)
    with bpy.context.temp_override(object=obj, active_object=obj, selected_objects=[obj]):
        bpy.ops.object.modifier_apply(modifier=m.name)


def tris_das_maos(obj):
    """(triângulos das mãos, índices dos vértices das mãos): vértices pesados em ossos de mão/dedo."""
    idx_mao = {g.index for g in obj.vertex_groups if g.name.startswith(OSSOS_MAO)}
    vs = set()
    for v in obj.data.vertices:
        w = sum(ge.weight for ge in v.groups if ge.group in idx_mao)
        if w > 0.5:
            vs.add(v.index)
    t = sum(len(pol.vertices) - 2 for pol in obj.data.polygons if all(i in vs for i in pol.vertices))
    return t, vs


def decimar_maos(corpo, fator):
    """As mãos do MakeHuman têm ~3 mil triângulos cada: reduz só elas, o rosto fica intacto."""
    t_mao, vs = tris_das_maos(corpo)
    total = n_tris(corpo)
    if t_mao < 200 or fator >= 0.99:
        return
    g = corpo.vertex_groups.get("dec_maos") or corpo.vertex_groups.new(name="dec_maos")
    g.add(list(vs), 1.0, "REPLACE")
    decimar(corpo, 1.0 - t_mao * (1.0 - fator) / total, grupo="dec_maos")
    corpo.vertex_groups.remove(corpo.vertex_groups["dec_maos"])


def decimar_fora_do_rosto(corpo, razao):
    """Decima o corpo sem tocar nos vértices que as expressões mexem (pálpebras, boca, sobrancelhas):
    são eles que fazem o piscar fechar direito. Sem expressões gravadas, decima tudo."""
    presos = set(rostos.protegidos(corpo))
    if not presos:
        return decimar(corpo, razao)
    livres = [v.index for v in corpo.data.vertices if v.index not in presos]
    g = corpo.vertex_groups.get("dec_livre") or corpo.vertex_groups.new(name="dec_livre")
    g.add(livres, 1.0, "REPLACE")
    decimar(corpo, razao, grupo="dec_livre")
    corpo.vertex_groups.remove(corpo.vertex_groups["dec_livre"])


def ajustar_ao_orcamento(pecas, orcamento, fator_maos=0.5, piso_corpo=0.55, piso_resto=0.30):
    """Decima para caber no orçamento: tetos por peça, mãos, depois roupa/cabelo/barba; o rosto só se faltar."""
    for p in pecas:
        teto = p.max_tris or TETO_PADRAO.get(p.tipo)
        if teto and n_tris(p.obj) > teto:
            decimar(p.obj, teto / n_tris(p.obj))
    fixos = [p for p in pecas if p.tipo in ("olhos", "sobrancelha", "cilios", "boca")]
    corpo = [p for p in pecas if p.tipo == "corpo"]
    resto = [p for p in pecas if p not in fixos and p not in corpo]
    for p in corpo:
        decimar_maos(p.obj, fator_maos)
    for volta in range(9):
        t_fix = sum(n_tris(p.obj) for p in fixos)
        t_corpo = sum(n_tris(p.obj) for p in corpo)
        t_resto = sum(n_tris(p.obj) for p in resto)
        if t_fix + t_corpo + t_resto <= orcamento:
            return
        r_resto = (orcamento - t_fix - t_corpo) / max(t_resto, 1)
        r_corpo = 1.0
        if r_resto < piso_resto:
            # roupa no piso não basta: divide o aperto com o corpo
            r_resto = piso_resto
            r_corpo = (orcamento - t_fix - t_resto * r_resto) / max(t_corpo, 1)
            if r_corpo < piso_corpo:
                # ainda não cabe: aperto proporcional em tudo
                r_corpo = r_resto = (orcamento - t_fix) / max(t_corpo + t_resto, 1)
        if volta >= 3:
            # o decimador não acerta a conta exata (bordas, ilhas pequenas): nas últimas voltas aperta tudo junto
            r_corpo = r_resto = min(r_corpo, r_resto, (orcamento - t_fix) / max(t_corpo + t_resto, 1))
        for p in resto:
            decimar(p.obj, r_resto * 0.97)
        for p in corpo:
            decimar_fora_do_rosto(p.obj, r_corpo * 0.97)


# ---------------------------------------------------------------------- modelo de longe

ALVO_LONGE = {"corpo": 1300, "cabelo": 380, "barba": 320}


def limpar_miudezas(pecas, diag_min=0.07):
    """No modelo de longe, botões, cadarços e fivelas (ilhas pequenas da roupa) só atrapalham a decimação."""
    for p in pecas:
        if p.tipo != "roupa":
            continue
        obj = p.obj
        mw = obj.matrix_world
        grupos = ilhas(obj)
        if len(grupos) < 2:
            continue
        maior = max(len(g) for g in grupos)
        fora = set()
        for g in grupos:
            if len(g) == maior:
                continue
            pts = [mw @ obj.data.vertices[i].co for i in g]
            diag = (Vector((max(q.x for q in pts), max(q.y for q in pts), max(q.z for q in pts))) -
                    Vector((min(q.x for q in pts), min(q.y for q in pts), min(q.z for q in pts)))).length
            if diag < diag_min:
                fora.update(g)
        if fora:
            bm = bmesh.new()
            bm.from_mesh(obj.data)
            bm.verts.ensure_lookup_table()
            bmesh.ops.delete(bm, geom=[bm.verts[i] for i in fora], context="VERTS")
            bm.to_mesh(obj.data)
            bm.free()
            obj.data.update()


def ajustar_longe(pecas, orcamento):
    """Orçamento do modelo de longe repartido por peça: corpo, cabelo e barba têm alvo fixo e as roupas
    dividem o resto pela área. (Uma razão única para tudo acabava com botas e barbas.)"""
    def area(o):
        return sum(pol.area for pol in o.data.polygons)

    fixos = [p for p in pecas if p.tipo in ("olhos", "sobrancelha")]
    corpo = [p for p in pecas if p.tipo == "corpo"]
    for p in corpo:
        decimar_maos(p.obj, 0.12)
    alvo = {}
    for tipo in ("corpo", "cabelo", "barba"):
        grupo = [p for p in pecas if p.tipo == tipo]
        tot = sum(area(p.obj) for p in grupo) or 1.0
        for p in grupo:
            alvo[p] = min(n_tris(p.obj), max(60, int(ALVO_LONGE[tipo] * area(p.obj) / tot)))
    roupas = [p for p in pecas if p.tipo == "roupa"]
    resto = orcamento - sum(n_tris(p.obj) for p in fixos) - sum(alvo.values())
    if not roupas:
        for p in corpo:
            alvo[p] = min(n_tris(p.obj), alvo[p] + resto)
    tot = sum(area(p.obj) for p in roupas) or 1.0
    for p in roupas:
        alvo[p] = min(n_tris(p.obj), max(200, int(resto * area(p.obj) / tot)))
    for volta in range(8):
        for p, a in alvo.items():
            n = n_tris(p.obj)
            if n > a * 1.04:
                decimar(p.obj, a / n)
        total = sum(n_tris(p.obj) for p in pecas)
        if total <= orcamento:
            break
        aperto = (orcamento - sum(n_tris(p.obj) for p in fixos)) / max(1, total - sum(n_tris(p.obj) for p in fixos))
        alvo = {p: max(40, int(n_tris(p.obj) * aperto * 0.97)) for p in alvo}
    registrar("longe por peça:", ", ".join("%s(%d)" % (p.nome, n_tris(p.obj)) for p in pecas))


def inflar_roupas(pecas, passo=0.003):
    """Depois de decimada a roupa fica mais grossa de malha e fura a de baixo. De longe não se nota
    engordar cada camada uns milímetros a mais que a anterior."""
    for p in pecas:
        if p.tipo != "roupa":
            continue
        mw = p.obj.matrix_world
        imw, m3 = mw.inverted(), mw.to_3x3()
        d = min(0.012, passo * max(1.0, float(p.camada)))
        for v in p.obj.data.vertices:
            n = m3 @ v.normal
            if n.length > 1e-6:
                v.co = imw @ ((mw @ v.co) + n.normalized() * d)
        p.obj.data.update()


def mapa_pelos(pecas, nome, lado=LADO_LONGE):
    """Para o modelo de longe: onde a pele fica debaixo de cabelo ou barba, e de que cor eles são.
    A pele é pintada dessa cor no atlas, porque placas de fios decimadas deixam a barba rala.
    Devolve [(máscara lado×lado em 0..1 no UV do corpo, cor)], calculado com as malhas ainda inteiras."""
    from PIL import Image, ImageDraw, ImageFilter
    corpo = next((p for p in pecas if p.tipo == "corpo"), None)
    if corpo is None:
        return []
    me = corpo.obj.data
    mw = corpo.obj.matrix_world
    m3 = mw.to_3x3()
    uv = uv_ativo(corpo.obj).data
    arr = np.zeros(len(uv) * 2, np.float32)
    uv.foreach_get("uv", arr)
    arr = arr.reshape(-1, 2)
    saida = []
    for p in pecas:
        if p.tipo not in ("cabelo", "barba") or len(p.obj.data.polygons) == 0:
            continue
        bvh = bvh_de([p.obj])
        im = Image.new("L", (lado, lado), 0)
        d = ImageDraw.Draw(im)
        achou = 0
        for pol in me.polygons:
            c = mw @ pol.center
            n = (m3 @ pol.normal)
            if n.length < 1e-6:
                continue
            n.normalize()
            if bvh.ray_cast(c - n * 0.004, n, 0.03)[0] is None:
                continue
            achou += 1
            pts = [(float(arr[i][0]) * lado, (1.0 - float(arr[i][1])) * lado)
                   for i in range(pol.loop_start, pol.loop_start + pol.loop_total)]
            d.polygon(pts, fill=255, outline=255)
        if not achou:
            continue
        mask = np.asarray(im.filter(ImageFilter.GaussianBlur(max(1.0, lado / 250.0))), np.float32) / 255.0
        t = textura_da_peca(p, 128, semente_de(nome, p.nome))
        fios = t[..., 3] > 0.35
        cor = t[..., :3][fios].mean(0) if fios.sum() > 16 else np.asarray(p.cor[:3], np.float32)
        saida.append((mask, cor * 0.9))
    return saida


# ====================================================================== 5. texturas e materiais

def uv_ativo(obj):
    me = obj.data
    if not me.uv_layers:
        me.uv_layers.new(name="UVMap")
    camada = me.uv_layers.active or me.uv_layers[0]
    for outra in [c for c in me.uv_layers if c != camada]:
        me.uv_layers.remove(outra)
    me.uv_layers[0].name = "UVMap"
    return me.uv_layers[0]


def normalizar_uv(obj):
    """Traz cada face para o ladrilho 0..1 (alguns assets usam UV deslocado em inteiros).
    Devolve quantas faces continuam fora (ladrilhamento de verdade)."""
    me = obj.data
    uv = uv_ativo(obj).data
    n = len(uv)
    if n == 0:
        return 0
    arr = np.zeros(n * 2, np.float32)
    uv.foreach_get("uv", arr)
    arr = arr.reshape(-1, 2)
    fora = 0
    for pol in me.polygons:
        sl = slice(pol.loop_start, pol.loop_start + pol.loop_total)
        c = arr[sl].mean(0)
        arr[sl] -= np.floor(c)
        if (arr[sl] < -0.01).any() or (arr[sl] > 1.01).any():
            fora += 1
    np.clip(arr, 0.0, 1.0, out=arr)
    uv.foreach_set("uv", arr.reshape(-1))
    return fora


def remapear_uv(obj, ret):
    u0, v0, u1, v1 = ret
    uv = uv_ativo(obj).data
    arr = np.zeros(len(uv) * 2, np.float32)
    uv.foreach_get("uv", arr)
    arr = arr.reshape(-1, 2)
    arr[:, 0] = u0 + arr[:, 0] * (u1 - u0)
    arr[:, 1] = v0 + arr[:, 1] * (v1 - v0)
    uv.foreach_set("uv", arr.reshape(-1))


def mascara_uv(obj, lado):
    """Imagem lado×lado com 1 onde alguma face usa a textura (para medir cor só no que aparece)."""
    from PIL import Image, ImageDraw
    me = obj.data
    uv = uv_ativo(obj).data
    arr = np.zeros(len(uv) * 2, np.float32)
    uv.foreach_get("uv", arr)
    arr = arr.reshape(-1, 2)
    im = Image.new("L", (lado, lado), 0)
    d = ImageDraw.Draw(im)
    for pol in me.polygons:
        pts = [(float(arr[i][0]) * lado, (1.0 - float(arr[i][1])) * lado)
               for i in range(pol.loop_start, pol.loop_start + pol.loop_total)]
        d.polygon(pts, fill=255, outline=255)
    return np.asarray(im, np.float32) / 255.0


def mapa_sujeira(obj, lado, semente):
    """Manchas de sujeira contínuas na superfície: ruído avaliado na posição 3D de cada face
    (mais barro perto do chão) e desenhado no espaço UV. Devolve imagem lado×lado em 0..1."""
    from PIL import Image, ImageDraw, ImageFilter
    me = obj.data
    mw = obj.matrix_world
    n = len(me.polygons)
    if n == 0:
        return None
    cen = np.zeros(n * 3, np.float32)
    me.polygons.foreach_get("center", cen)
    cen = cen.reshape(-1, 3)
    m = np.array(mw, np.float32)
    P = cen @ m[:3, :3].T + m[:3, 3]
    rng = np.random.default_rng(semente)
    v = np.zeros(n, np.float32)
    amp, tot = 1.0, 0.0
    for oitava in range(4):
        for _ in range(3):
            d = rng.normal(size=3)
            d /= np.linalg.norm(d)
            v += amp * np.sin(P @ d.astype(np.float32) * (7.0 * 2 ** oitava) + rng.uniform(0, 6.283))
        tot += amp * 3
        amp *= 0.6
    v = v / tot                                   # ~ -0.5..0.5, concentrado perto de 0
    manchas = np.clip(v * 2.6 + 0.30, 0, 1)
    barro = np.clip(1.0 - P[:, 2] / 0.30, 0, 1) * 0.8   # barra da saia, botas, boca da calça
    val = np.clip(np.maximum(manchas, barro * (0.6 + manchas)), 0, 1)
    uv = uv_ativo(obj).data
    arr = np.zeros(len(uv) * 2, np.float32)
    uv.foreach_get("uv", arr)
    arr = arr.reshape(-1, 2)
    im = Image.new("L", (lado, lado), 0)
    ms = Image.new("L", (lado, lado), 0)
    d1, d2 = ImageDraw.Draw(im), ImageDraw.Draw(ms)
    for pol in me.polygons:
        pts = [(float(arr[i][0]) * lado, (1.0 - float(arr[i][1])) * lado)
               for i in range(pol.loop_start, pol.loop_start + pol.loop_total)]
        c = int(val[pol.index] * 255)
        d1.polygon(pts, fill=c, outline=c)
        d2.polygon(pts, fill=255, outline=255)
    # suaviza o facetado sem puxar o fundo vazio para dentro das ilhas
    r = max(1.5, lado / 300.0)
    a = np.asarray(im.filter(ImageFilter.GaussianBlur(r)), np.float32)
    b = np.asarray(ms.filter(ImageFilter.GaussianBlur(r)), np.float32)
    return np.where(b > 1, a / np.maximum(b, 1), 0).astype(np.float32)


def ler_com_blender(caminho, lado):
    """Plano B de leitura de imagem: o Blender abre formatos que o PIL não reconhece."""
    try:
        img = bpy.data.images.load(caminho, check_existing=False)
        w, h = img.size
        if w == 0 or h == 0:
            return None
        if w > lado or h > lado:
            img.scale(lado, lado)
            w, h = img.size
        px = np.empty(w * h * 4, np.float32)
        img.pixels.foreach_get(px)
        bpy.data.images.remove(img)
        return np.ascontiguousarray(px.reshape(h, w, 4)[::-1])
    except Exception:
        return None


def ler_normal(caminho, lado):
    """Mapa de normais da peça, ou um plano neutro se não houver ou não der para ler."""
    if not caminho or not os.path.isfile(caminho):
        return tx.normal_plano()
    try:
        return tx.ler(caminho, lado)
    except Exception:
        arr = ler_com_blender(caminho, lado)
        return arr if arr is not None else tx.normal_plano()


def textura_da_peca(p, lado, semente):
    """Lê a difusa da peça, aplica as operações de cor e resolve o alfa."""
    arr = None
    if p.tex and os.path.isfile(p.tex):
        try:
            arr = tx.ler(p.tex, lado)
        except Exception as e:     # arquivo com extensão trocada (TGA/DDS chamado de .png etc.)
            arr = ler_com_blender(p.tex, lado)
            registrar("aviso: %s não abre no PIL (%s); %s" % (
                os.path.basename(p.tex), type(e).__name__, "lida pelo Blender" if arr is not None else "usando cor lisa"))
    if arr is None:
        arr = tx.cor_solida(p.cor, 16)
    if not p.alfa:
        arr = tx.achatar_alfa(arr)
    tem_tex = arr.shape[0] >= 64
    uso = mascara_uv(p.obj, arr.shape[0]) if tem_tex else None
    ref = uso
    if tem_tex and p.alfa:
        # em cabelo/barba/sobrancelha a cor de referência é a dos fios, não a do fundo transparente
        ref = uso * (arr[..., 3] > 0.35)
        if ref.sum() < 32:
            ref = uso
    sujo = None
    if tem_tex and any(op[0] == "sujar" for op in (p.ops or ())):
        sujo = mapa_sujeira(p.obj, arr.shape[0], semente)
    arr = tx.aplicar_ops(arr, p.ops, semente, uso=ref, mapa_sujo=sujo)
    for mapa, cor_m, forca, modo in getattr(p, "marcas", None) or ():
        arr = tx.marcar(arr, mapa, cor_m, forca, modo)
    if tem_tex and not p.alfa:
        arr = tx.expandir_ilhas(arr, uso, passos=max(4, arr.shape[0] // 100))
    if p.alfa:
        if p.ganho_alfa != 1.0:
            arr[..., 3] = np.clip(arr[..., 3] * p.ganho_alfa, 0, 1)
        arr = tx.sangrar(arr)
    return arr


def criar_material(nome, cor_png, normal_png, alfa, rug, dupla_face, rug_png=None):
    mat = bpy.data.materials.new(nome)
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["Roughness"].default_value = rug
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(cor_png, check_existing=True)
    tex.location = (-400, 300)
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    if alfa:
        nt.links.new(tex.outputs["Alpha"], bsdf.inputs["Alpha"])
    if normal_png:
        tn = nt.nodes.new("ShaderNodeTexImage")
        tn.image = bpy.data.images.load(normal_png, check_existing=True)
        tn.image.colorspace_settings.name = "Non-Color"
        tn.location = (-700, -100)
        nm = nt.nodes.new("ShaderNodeNormalMap")
        nm.location = (-300, -100)
        nt.links.new(tn.outputs["Color"], nm.inputs["Color"])
        nt.links.new(nm.outputs["Normal"], bsdf.inputs["Normal"])
    if rug_png:
        tr = nt.nodes.new("ShaderNodeTexImage")
        tr.image = bpy.data.images.load(rug_png, check_existing=True)
        tr.image.colorspace_settings.name = "Non-Color"
        tr.location = (-700, -400)
        sep = nt.nodes.new("ShaderNodeSeparateColor")
        sep.location = (-300, -400)
        nt.links.new(tr.outputs["Color"], sep.inputs["Color"])
        nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
        nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    mat.use_backface_culling = not dupla_face
    mat["alfa_mask"] = bool(alfa)
    return mat


def agrupar_roupas(pecas, max_grupos=4):
    """Dá um grupo de material a cada roupa que não declarou o seu: as maiores ficam sozinhas
    (textura inteira), as menores dividem um atlas."""
    def area(o):
        return sum(pol.area for pol in o.data.polygons)

    livres = [p for p in pecas if p.tipo == "roupa" and not p.grupo]
    declarados = {p.grupo for p in pecas if p.tipo == "roupa" and p.grupo}
    vagas = max(1, max_grupos - len(declarados))
    livres.sort(key=lambda p: -area(p.obj))
    for i, p in enumerate(livres):
        if len(livres) <= vagas:
            p.grupo = "roupa%d" % (i + 1)
        else:
            p.grupo = "roupa%d" % (i + 1) if i < vagas - 1 else "roupa%d" % vagas


def arrumar_grupo(lista):
    """(peças em ordem, retângulo de cada uma em 0..1) dentro da textura do grupo. Dentes e língua quase não
    aparecem: dividem UMA célula, para olhos, sobrancelhas e cílios não perderem resolução por causa deles."""
    miudos = [p for p in lista if p.tipo == "boca"]
    if len(miudos) == len(lista):
        miudos = []
    lista = [p for p in lista if p not in miudos] + miudos
    n = len(lista) - len(miudos) + bool(miudos)
    cols, lins = tx.grade(n)
    celulas = [((i % cols) / cols, (i // cols) / lins, (i % cols + 1) / cols, (i // cols + 1) / lins) for i in range(n)]
    if miudos:
        x0, y0, x1, y1 = celulas.pop()
        passo = (y1 - y0) / len(miudos)
        celulas += [(x0, y0 + k * passo, x1, y0 + (k + 1) * passo) for k in range(len(miudos))]
    return lista, celulas


def materiais_perto(pecas, nome, pasta_tex, lado=LADO_PERTO):
    """Quatro materiais por pessoa: pele, rosto, pelos e roupa. Cada material é um desenho a mais por
    pessoa na placa, então os grupos de roupa dividem um atlas só, cada um com a resolução que teria
    sozinho. Peça com recorte (renda, franja) fica à parte: levaria o casaco inteiro para o caminho lento."""
    agrupar_roupas(pecas)
    grupos = {}
    for p in pecas:
        grupos.setdefault(p.grupo, []).append(p)
    materiais = {}
    for g, lista in grupos.items():
        alfa = any(p.alfa for p in lista)
        chave = g
        if all(p.tipo == "roupa" for p in lista):
            chave = "roupa_recorte" if alfa else "roupa"
        materiais.setdefault(chave, []).append(lista)
    resumo = []
    for g, partes in materiais.items():
        # onde fica cada grupo no atlas: dois lado a lado, três com o maior na largura toda, quatro em 2×2
        k = len(partes)
        cols, lins = {1: (1, 1), 2: (2, 1), 3: (2, 2)}.get(k) or tx.grade(k)
        areas = [((i % cols) / cols, (i // cols) / lins, (i % cols + 1) / cols, (i // cols + 1) / lins) for i in range(k)]
        if k == 3:
            areas = [(0.0, 0.0, 1.0, 0.5), (0.0, 0.5, 0.5, 1.0), (0.5, 0.5, 1.0, 1.0)]
        lista, layout = [], []
        for parte, (ax0, ay0, ax1, ay1) in zip(partes, areas):
            ordem, celulas = arrumar_grupo(parte)
            lista += ordem
            layout += [(ax0 + x0 * (ax1 - ax0), ay0 + y0 * (ay1 - ay0), ax0 + x1 * (ax1 - ax0), ay0 + y1 * (ay1 - ay0))
                       for x0, y0, x1, y1 in celulas]
        larg, alto = lado * cols, lado * lins
        alfa = any(p.alfa for p in lista)
        imgs = [textura_da_peca(p, lado, semente=semente_de(nome, p.nome)) for p in lista]
        atlas, rets = tx.montar_atlas(imgs, larg, layout=layout, alto=alto)
        if len(lista) > 1:
            for p, r in zip(lista, rets):
                remapear_uv(p.obj, r)
        cor_arq = os.path.join(pasta_tex, "%s_%s.%s" % (nome, g, "png" if alfa else "jpg"))
        tx.gravar(atlas, cor_arq, alfa=alfa)
        nor_arq = None
        if any(p.normal for p in lista):
            ns = [ler_normal(p.normal, lado) for p in lista]
            for n_ in ns:
                n_[..., 3] = 1.0
            natlas, _ = tx.montar_atlas(ns, larg, layout=layout, alto=alto)
            nor_arq = tx.gravar(natlas, os.path.join(pasta_tex, "%s_%s_normal.png" % (nome, g)), alfa=False)
        # olho molhado ao lado de sobrancelha seca, bota ao lado de casaco: a aspereza de cada peça vai
        # numa texturinha (canal G, como manda o glTF)
        rug = sum(p.rug for p in lista) / len(lista)
        rug_arq = None
        if max(p.rug for p in lista) - min(p.rug for p in lista) > 0.02:
            lisas = [tx.cor_solida((1.0, p.rug, 0.0), 4) for p in lista]
            ratlas, _ = tx.montar_atlas(lisas, 64 * cols, margem=0, layout=layout, alto=64 * lins)
            rug_arq = tx.gravar(ratlas, os.path.join(pasta_tex, "%s_%s_aspereza.png" % (nome, g)), alfa=False)
        dupla = any(p.tipo != "corpo" and p.tipo != "olhos" for p in lista)
        mat = criar_material("%s_%s" % (nome, g), cor_arq, nor_arq, alfa, rug, dupla, rug_arq)
        for p in lista:
            p.obj.data.materials.clear()
            p.obj.data.materials.append(mat)
        resumo.append((g, [p.nome for p in lista], alfa, bool(nor_arq)))
    return resumo


def material_longe(pecas, nome, pasta_tex, lado=LADO_LONGE, pintura=()):
    """Tudo num atlas só: pele e a roupa maior com um quarto da textura cada, o resto em células menores."""
    def area(o):
        return sum(pol.area for pol in o.data.polygons)

    corpo = [p for p in pecas if p.tipo == "corpo"]
    outros = sorted([p for p in pecas if p.tipo != "corpo"], key=lambda p: -area(p.obj))
    ordem = corpo + outros
    grandes = ordem[:2]
    pequenos = ordem[2:]
    layout = [(0.0, 0.0, 0.5, 0.5), (0.5, 0.0, 1.0, 0.5)][:len(grandes)]
    if pequenos:
        cols = 4 if len(pequenos) > 2 else len(pequenos)
        lins = int(math.ceil(len(pequenos) / cols))
        for i in range(len(pequenos)):
            c, l = i % cols, i // cols
            layout.append((c / cols, 0.5 + 0.5 * l / lins, (c + 1) / cols, 0.5 + 0.5 * (l + 1) / lins))
    imgs = [textura_da_peca(p, lado, semente=semente_de(nome, p.nome)) for p in ordem]
    if corpo and pintura:
        from PIL import Image
        pele = imgs[0]
        for mask, cor in pintura:
            if mask.shape != pele.shape[:2]:
                mask = np.asarray(Image.fromarray((mask * 255).astype(np.uint8)).resize(
                    (pele.shape[1], pele.shape[0]), Image.BILINEAR), np.float32) / 255.0
            m = (mask * 0.92)[..., None]
            pele[..., :3] = pele[..., :3] * (1 - m) + np.asarray(cor, np.float32)[None, None, :] * m
    alfa = any(p.alfa for p in ordem)
    atlas, rets = tx.montar_atlas(imgs, lado, margem=2, layout=layout)
    for p, r in zip(ordem, rets):
        remapear_uv(p.obj, r)
    cor_arq = tx.gravar(atlas, os.path.join(pasta_tex, "%s_longe.%s" % (nome, "png" if alfa else "jpg")), alfa=alfa)
    mat = criar_material("%s_longe" % nome, cor_arq, None, alfa, 0.8, True)
    for p in ordem:
        p.obj.data.materials.clear()
        p.obj.data.materials.append(mat)
    return alfa


# ====================================================================== 6. juntar, pesos, escala

def juntar(pecas, nome):
    objs = [p.obj for p in pecas]
    for o in objs:
        so_armadura(o)
        uv_ativo(o)
        for pol in o.data.polygons:
            pol.use_smooth = True
        for attr in list(o.data.color_attributes):
            o.data.color_attributes.remove(attr)
    corpo = next(p.obj for p in pecas if p.tipo == "corpo")
    for o in bpy.context.scene.objects:
        o.select_set(False)
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = corpo
    with bpy.context.temp_override(active_object=corpo, object=corpo, selected_objects=objs,
                                   selected_editable_objects=objs):
        bpy.ops.object.join()
    corpo.name = nome
    corpo.data.name = nome
    corpo.data.validate(verbose=False)   # a decimação forte pode deixar faces degeneradas
    corpo.data.update()
    return corpo


def limpar_pesos(obj, arm, max_infl=4):
    """Só grupos que são ossos; no máximo 4 influências por vértice, somando 1.
    Vértice sem peso herda o do vértice pesado mais próximo. Devolve estatísticas."""
    ossos = {b.name for b in arm.data.bones}
    for g in list(obj.vertex_groups):
        if g.name not in ossos:
            obj.vertex_groups.remove(g)
    grupos = {g.index: g for g in obj.vertex_groups}
    me = obj.data
    sem_peso = []
    cortados = 0
    for v in me.vertices:
        ws = [(ge.group, ge.weight) for ge in v.groups if ge.weight > 1e-5 and ge.group in grupos]
        if not ws:
            sem_peso.append(v.index)
            continue
        ws.sort(key=lambda t: -t[1])
        manter = ws[:max_infl]
        if len(ws) > max_infl:
            cortados += 1
        soma = sum(w for _g, w in manter)
        atuais = {ge.group for ge in v.groups}
        mant = {g for g, _w in manter}
        for g in atuais - mant:
            grupos[g].remove([v.index]) if g in grupos else None
        if abs(soma - 1.0) > 1e-4 or len(atuais) != len(mant):
            for g, w in manter:
                grupos[g].add([v.index], w / soma, "REPLACE")
    if sem_peso:
        from mathutils.kdtree import KDTree
        bons = [v for v in me.vertices if v.groups]
        kd = KDTree(len(bons))
        for i, v in enumerate(bons):
            kd.insert(v.co, i)
        kd.balance()
        for vi in sem_peso:
            _co, i, _d = kd.find(me.vertices[vi].co)
            for ge in bons[i].groups:
                grupos[ge.group].add([vi], ge.weight, "REPLACE")
    # grupos de ossos que ficaram vazios podem sair (o osso continua no esqueleto)
    return {"sem_peso": len(sem_peso), "cortados": cortados}


def conferir_pesos(obj, max_infl=4):
    pior_soma, pior_n = 0.0, 0
    for v in obj.data.vertices:
        ws = [ge.weight for ge in v.groups if ge.weight > 0]
        pior_n = max(pior_n, len(ws))
        pior_soma = max(pior_soma, abs(sum(ws) - 1.0))
    return pior_n, pior_soma


def identidade(o):
    return all(abs(o.matrix_world[i][j] - (1.0 if i == j else 0.0)) < 1e-6 for i in range(4) for j in range(4))


def por_na_altura(arm, malhas, z_cranio, altura):
    """Escala uniforme para a altura pedida (chão até o topo do crânio, sem cabelo/chapéu) e pés em z=0."""
    for o in [arm] + malhas:
        if not identidade(o):
            raise RuntimeError("transformação de objeto não aplicada em %s" % o.name)
    zmin = min(min(v.co.z for v in m.data.vertices) for m in malhas)
    s = altura / (z_cranio - zmin)
    mat = Matrix.Scale(s, 4) @ Matrix.Translation((0, 0, -zmin))
    for m in malhas:
        m.data.transform(mat)
        m.data.update()
    arm.data.transform(mat)
    arm.data.update_tag()
    # a decimação (principalmente a do "longe") come a sola: assenta de volta no chão o que sobrou
    for m in malhas:
        mz = min(v.co.z for v in m.data.vertices)
        if mz > 0.001:
            for v in m.data.vertices:
                if v.co.z < mz + 0.05:
                    v.co.z -= mz * (1.0 - (v.co.z - mz) / 0.05)
            m.data.update()
    bpy.context.view_layer.update()
    return s


# ====================================================================== 7. exportar

def separar_vivas(malha):
    """Parte a malha em duas: a que as expressões mexem (com alvos) e o resto. A placa soma os alvos em cada
    vértice da malha, e não há por que fazer isso em casaco e bota. As normais da divisa são as de antes do
    corte, para a emenda não aparecer. Devolve (viva, quieta ou None)."""
    viva = rostos.faces_vivas(malha)
    if viva.all():
        return malha, None
    me = malha.data
    normais = np.zeros(len(me.loops) * 3, np.float32)
    me.corner_normals.foreach_get("vector", normais)
    me.attributes.new("normal_antiga", "FLOAT_VECTOR", "CORNER").data.foreach_set("vector", normais)
    quieta = malha.copy()
    quieta.data = me.copy()
    quieta.name = quieta.data.name = malha.name + "_corpo"
    bpy.context.scene.collection.objects.link(quieta)
    for obj, fora in ((malha, ~viva), (quieta, viva)):
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bm.faces.ensure_lookup_table()
        bmesh.ops.delete(bm, geom=[bm.faces[int(i)] for i in np.nonzero(fora)[0]], context="FACES")
        bm.to_mesh(obj.data)
        bm.free()
        # material que ficou sem faces não pode ir para o arquivo
        usados = {pol.material_index for pol in obj.data.polygons}
        for i in reversed(range(len(obj.data.materials))):
            if i not in usados:
                obj.data.materials.pop(index=i)
        a = obj.data.attributes["normal_antiga"]
        n = np.zeros(len(obj.data.loops) * 3, np.float32)
        a.data.foreach_get("vector", n)
        obj.data.attributes.remove(a)
        obj.data.normals_split_custom_set(n.reshape(-1, 3).tolist())
        obj.data.update()
    rostos.limpar(quieta)
    return malha, quieta


def exportar(arm, malhas, destino, alvos=False):
    for o in bpy.context.scene.objects:
        o.select_set(False)
    arm.select_set(True)
    for malha in malhas:
        malha.select_set(True)
    bpy.context.view_layer.objects.active = arm
    tem_normal = any(any(n.type == "NORMAL_MAP" for n in s.material.node_tree.nodes) for m in malhas for s in m.material_slots)
    bpy.ops.export_scene.gltf(
        filepath=destino, export_format="GLB", use_selection=True, export_yup=True,
        export_apply=False, export_skins=True, export_animations=False,
        # alvos de forma: só POSITION (sem normal nem tangente), esparsos quando mexem poucos vértices
        export_morph=alvos, export_morph_normal=False, export_morph_tangent=False,
        export_try_sparse_sk=True, export_try_omit_sparse_sk=False,
        export_cameras=False, export_lights=False, export_extras=False,
        export_image_format="AUTO", export_materials="EXPORT", export_tangents=tem_normal,
        export_texcoords=True, export_normals=True, export_all_influences=False, export_influence_nb=4,
        export_def_bones=False, export_rest_position_armature=True, export_vertex_color="NONE",
        export_draco_mesh_compression_enable=False, export_meshopt_compression_enable=False,
        export_use_gltfpack=False, export_attributes=False, export_leaf_bone=False,
        check_existing=False)
    consertar_glb(destino, {s.material.name: bool(s.material.get("alfa_mask")) for m in malhas for s in m.material_slots})


def consertar_glb(caminho, alfa_por_material):
    """Pós-exportação: alphaMode MASK onde há recorte (o exportador marcaria BLEND), OPAQUE no resto,
    e nenhuma extensão (PBR metallic-roughness puro, que o Bevy abre direto)."""
    from pygltflib import GLTF2
    g = GLTF2().load(caminho)
    for m in g.materials:
        if alfa_por_material.get(m.name):
            m.alphaMode = "MASK"
            m.alphaCutoff = 0.5
        else:
            m.alphaMode = "OPAQUE"
            m.alphaCutoff = None
        m.extensions = {}
        if m.pbrMetallicRoughness is not None:
            m.pbrMetallicRoughness.metallicFactor = 0.0
    g.extensionsUsed = []
    g.extensionsRequired = []
    g.save(caminho)


# ====================================================================== principal

def montar(nome, salvar_blend=False, fazer_longe=True):
    t0 = time.time()
    p = personagens.PERSONAGENS[nome]
    ambiente.cena_vazia()
    idx = Indice()
    pasta = os.path.join(ambiente.TRABALHO, nome)
    pasta_tex = os.path.join(pasta, "tex")
    os.makedirs(pasta_tex, exist_ok=True)
    os.makedirs(ambiente.SAIDA, exist_ok=True)

    arm, pecas, usados = montar_pecas(p, idx, nome, pasta_tex)
    corpo = next(q for q in pecas if q.tipo == "corpo")
    finalizar_corpo(corpo, manter_delete=p.get("manter_delete", ()))
    for q in pecas:
        so_armadura(q.obj)
        fora = normalizar_uv(q.obj)
        if fora:
            registrar("aviso: %s tem %d faces com UV fora de 0..1" % (q.nome, fora))
    z_cranio = max(v.co.z for v in corpo.obj.data.vertices)
    registrar("peças:", ", ".join("%s(%d)" % (q.nome, n_tris(q.obj)) for q in pecas))
    oclusao(pecas, arm)
    registrar("após oclusão:", ", ".join("%s(%d)" % (q.nome, n_tris(q.obj)) for q in pecas))
    pecas = [q for q in pecas if len(q.obj.data.polygons) > 0]

    # ramo "longe": cópias das peças antes de decimar/atlas do "perto"
    longe, pintura = [], []
    if fazer_longe:
        longe = [q.copia() for q in pecas if q.tipo not in ("cilios", "boca")]
        for q in longe:
            rostos.limpar(q.obj)
        pintura = mapa_pelos(longe, nome)

    ajustar_ao_orcamento(pecas, ORC_PERTO)
    resumo = materiais_perto(pecas, nome, pasta_tex)
    malha = juntar(pecas, nome)
    est = limpar_pesos(malha, arm)
    malhas = [malha]

    malha_longe = None
    if longe:
        limpar_miudezas(longe)
        ajustar_longe(longe, ORC_LONGE)
        inflar_roupas(longe)
        oclusao(longe, arm, d_corpo=0.05, d_roupa=0.03, recuo_corpo=0.012)
        longe = [q for q in longe if len(q.obj.data.polygons) > 0]
        material_longe(longe, nome, pasta_tex, pintura=pintura)
        malha_longe = juntar(longe, nome + "_longe")
        limpar_pesos(malha_longe, arm)
        malhas.append(malha_longe)

    arm.name = "esqueleto"
    arm.data.name = "esqueleto"
    s = por_na_altura(arm, malhas, z_cranio, p["altura"])
    for m in malhas:
        m.parent = arm
        mod = next((x for x in m.modifiers if x.type == "ARMATURE"), None) or m.modifiers.new("Armature", "ARMATURE")
        mod.object = arm
    infl, erro = conferir_pesos(malha)
    registrar("perto: %d tris, %d materiais, influências máx %d, erro de soma %.5f, escala %.4f, sem peso %d" % (
        n_tris(malha), len(malha.material_slots), infl, erro, s, est["sem_peso"]))
    for g, nomes, alfa, nor in resumo:
        registrar("  material %-8s alfa=%s normal=%s: %s" % (g, alfa, nor, ", ".join(nomes)))
    # rostos vivos: os deslocamentos guardados viram alvos de forma, já na escala final
    total = n_tris(malha)
    malha, quieta = separar_vivas(malha)
    registrar("com alvos: %d de %d tris" % (n_tris(malha), total))
    medidas = rostos.virar_alvos(malha, s)
    registrar("alvos: " + ", ".join("%s %d vértices, máx %.1f mm" % (k, medidas[k][0], medidas[k][1] * 1000) for k in rostos.NOMES))

    destino = os.path.join(ambiente.SAIDA, nome + ".glb")
    exportar(arm, [malha] + ([quieta] if quieta else []), destino, alvos=True)
    registrar("exportado", destino, "%.2f MB" % (os.path.getsize(destino) / 1e6))
    if malha_longe is not None:
        destino_l = os.path.join(ambiente.SAIDA, nome + "_longe.glb")
        exportar(arm, [malha_longe], destino_l)
        registrar("longe: %d tris; exportado %s %.2f MB" % (n_tris(malha_longe), destino_l, os.path.getsize(destino_l) / 1e6))

    with open(os.path.join(pasta, "usados.json"), "w", encoding="utf-8") as f:
        json.dump(usados, f, ensure_ascii=False, indent=1)
    if salvar_blend:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(pasta, nome + ".blend"))
    registrar("pronto em %.1fs" % (time.time() - t0))


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if not args:
        print(__doc__)
        sys.exit(2)
    montar(args[0], salvar_blend="--blend" in sys.argv, fazer_longe="--sem-longe" not in sys.argv)
