"""Quem é quem: os personagens de rua de São Petersburgo, 1865.

Cada entrada descreve UMA pessoa em dados (nada de código): corpo (macros do MakeHuman), rosto
(alvos de detalhe), pele, cabelo, barba e as roupas com a recoloração de cada uma.
`montar.py` lê este arquivo; para mudar um personagem basta mexer aqui e rodar de novo.

Macros (0..1): gender 0 = mulher, 1 = homem; age 0.1875 = 10 anos, 0.5 = 25, 1.0 = 90
(linear entre os pontos); weight 0.5 = médio; muscle 0.5 = médio.
Alvos: nome sem o sufixo de sentido; valor negativo = "decr/down/in/backward".
Cores em sRGB 0..1. Operações de textura: ver texturas.aplicar_ops.
Camada: peça de número maior cobre as de número menor (corpo = 0, cabelo = 1, roupa = 3 por padrão).
"""


def idade(anos):
    """Anos -> macro "age" do MakeHuman (1 ano = 0, 10 = 0.1875, 25 = 0.5, 90 = 1)."""
    if anos <= 10:
        return 0.1875 * (anos - 1) / 9.0
    if anos <= 25:
        return 0.1875 + (0.5 - 0.1875) * (anos - 10) / 15.0
    return 0.5 + 0.5 * (anos - 25) / 65.0


# --- paleta da época: lã escura, linho cru, marrons e cinzas -----------------------------------
LINHO = (0.72, 0.66, 0.54)
LINHO_SUJO = (0.58, 0.53, 0.44)
LA_PRETA = (0.075, 0.075, 0.085)
LA_CINZA = (0.23, 0.23, 0.24)
LA_MARROM = (0.22, 0.155, 0.11)
LA_AZUL = (0.07, 0.09, 0.15)
LA_VERDE = (0.09, 0.14, 0.11)
COURO_PRETO = (0.06, 0.055, 0.05)
COURO_MARROM = (0.20, 0.13, 0.08)
VERMELHO_CAMISA = (0.42, 0.10, 0.08)

# cabelos
CASTANHO = (0.20, 0.13, 0.08)
CASTANHO_CLARO = (0.36, 0.25, 0.15)
PRETO = (0.06, 0.05, 0.05)
LOIRO_ESCURO = (0.47, 0.36, 0.20)
RUIVO = (0.42, 0.19, 0.08)
GRISALHO = (0.42, 0.41, 0.40)
BRANCO = (0.80, 0.79, 0.76)

PERSONAGENS = {}

# peças que se repetem
BONE = "clothes/elvs_male_flat_cap1"
BOTA_ALTA = "clothes/punkduck_riding_boots"     # cano alto liso (sapogi)
BARBA_LONGA = "clothes/elvs_scruffy_beard1"      # barba comprida ondulada
BARBA_CURTA, BIGODE, BIGODE_FINO, COSTELETAS, CAVANHAQUE = "av3658", "av3655", "av3654", "av3659", "av3657"   # (o cavanhaque comprido ficou sem uso)
BOTINA_M, BOTINA_F = "clothes/toigo_ankle_boots_male", "clothes/toigo_ankle_boots_female"
CAMISA = "clothes/elvs_male_shirt_untucked_bd1"   # camisa de botão com colarinho, para fora da calça
BOTA_CURTA = "clothes/punkduck_medieval_boots"   # bota rústica de cano médio
TEX_PELOS_BHL = "3658_beard/BHL_FacialHair_Test_BaseColor_Alpha.png"   # as costeletas (3659) usam a textura da barba (3658)
PRETO_BOTA = [("tingir", COURO_PRETO, {"contraste": 1.3})]

# ------------------------------------------------------------------------------------- operários
PERSONAGENS["operario1"] = dict(
    descricao="mujique de uns 35 anos, barba castanha, camisa de linho bordada na gola, calça larga, botas, boné",
    altura=1.76,
    fenotipo=dict(gender=1.0, age=idade(36), muscle=0.68, weight=0.56, height=0.55, proportions=0.45),
    alvos={"head-square": 0.45, "nose-width2": 0.5, "nose-hump": 0.3, "chin-width": 0.4, "cheek-bones": 0.4,
           "mouth-scale-horiz": 0.2, "eye-scale": -0.2, "forehead-scale-vert": -0.2},
    pele="skins/middleage_caucasian_male",
    pele_ops=[("multiplicar", (0.97, 0.93, 0.90))],
    olhos="brown",
    sobrancelha="eyebrows/eyebrow009",
    cabelo=dict(asset="hair/short04", cor=CASTANHO),
    barba=[dict(asset=BARBA_CURTA, cor=CASTANHO), dict(asset=BIGODE, cor=CASTANHO)],
    roupas=[
        dict(asset="clothes/elvs_male_boho_top1", ops=[("tingir", LINHO, {"contraste": 1.1}), ("sujar", 0.6)], camada=3),
        dict(asset="av27", ops=[("tingir", LA_MARROM), ("sujar", 0.6)], camada=2, cortar_abaixo_de=BOTA_CURTA),
        dict(asset=BOTA_CURTA, ops=[("tingir", COURO_MARROM), ("sujar", 0.6)], camada=4, max_tris=2600),
        dict(asset=BONE, ops=[("tingir", LA_MARROM), ("trama", 0.15)], camada=6, max_tris=1200),
    ],
)

PERSONAGENS["operario2"] = dict(
    descricao="operário de uns 28 anos, alto e seco, camisa vermelha desbotada, calça larga, botas, boné chato",
    altura=1.80,
    fenotipo=dict(gender=1.0, age=idade(28), muscle=0.6, weight=0.42, height=0.6, proportions=0.55),
    alvos={"head-oval": 0.4, "nose-scale-vert": 0.4, "nose-point": -0.3, "chin-height": 0.4, "cheek-volume": -0.5,
           "cheek-bones": 0.5, "mouth-scale-horiz": -0.2, "eye-height2": -0.3},
    pele="skins/young_caucasian_male",
    pele_ops=[("multiplicar", (0.98, 0.94, 0.90))],
    olhos="blue",
    sobrancelha="eyebrows/eyebrow004",
    cabelo=dict(asset="hair/short02", cor=LOIRO_ESCURO),
    barba=[dict(asset=BARBA_LONGA, cor=LOIRO_ESCURO)],
    roupas=[
        dict(asset="clothes/elvs_male_boho_top1", ops=[("tingir", VERMELHO_CAMISA, {"contraste": 0.9}), ("sujar", 0.6)]),
        dict(asset="clothes/mindfront_male_trousers_2", ops=[("tingir", LA_CINZA), ("sujar", 0.5)], camada=2, cortar_abaixo_de=BOTA_ALTA),
        dict(asset=BOTA_ALTA, ops=[("tingir", COURO_PRETO, {"contraste": 1.3})], camada=4, rug=0.5, max_tris=2600),
        dict(asset="clothes/elvs_male_flat_cap1", ops=[("tingir", LA_PRETA), ("trama", 0.12)], camada=6, max_tris=1200),
    ],
)

PERSONAGENS["operario3"] = dict(
    descricao="artesão atarracado de uns 45, barba preta curta, camisa de linho, avental de couro, botas",
    altura=1.70,
    fenotipo=dict(gender=1.0, age=idade(46), muscle=0.75, weight=0.68, height=0.42, proportions=0.4),
    alvos={"head-rectangular": 0.5, "nose-width1": 0.5, "nose-width3": 0.5, "nose-scale-depth": 0.3, "chin-prominent": 0.3,
           "chin-width": 0.5, "eyebrows-trans": -0.4, "mouth-scale-horiz": 0.3, "neck-scale-horiz": 0.5, "forehead-nubian": 0.3},
    pele="skins/jartur69_middleage_slavic_male_with_genitals_and_beard",
    olhos="brownlight",
    sobrancelha="eyebrows/eyebrow010",
    cabelo=dict(asset="hair/short04", cor=PRETO),
    barba=[dict(asset="av3658", cor=PRETO), dict(asset="av3655", cor=PRETO)],
    roupas=[
        dict(asset="clothes/elvs_male_shirt_untucked_bd1", ops=[("tingir", LINHO_SUJO), ("sujar", 0.5)], camada=2),
        dict(asset="clothes/mindfront_male_trousers_2", ops=[("tingir", LA_MARROM), ("sujar", 0.5)], camada=2,
             cortar_abaixo_de=BOTA_CURTA),
        dict(asset="av2542", ops=[("tingir", COURO_MARROM, {"contraste": 1.1}), ("sujar", 0.5)], camada=5, rug=0.7),
        dict(asset=BOTA_CURTA, ops=PRETO_BOTA + [("sujar", 0.5)], camada=4, rug=0.55, max_tris=2600),
    ],
)

# ------------------------------------------------------------------------------------- mercadores
PERSONAGENS["mercador1"] = dict(
    descricao="comerciante corpulento de uns 50, barba castanha cheia, casaco comprido azul-escuro, camisa vermelha, botas, boné",
    altura=1.74,
    fenotipo=dict(gender=1.0, age=idade(50), muscle=0.5, weight=0.92, height=0.5, proportions=0.4),
    alvos={"head-round": 0.6, "nose-width2": 0.6, "nose-volume": 0.5, "cheek-volume": 0.7, "neck-double": 0.8,
           "chin-width": 0.4, "eye-scale": -0.3, "mouth-scale-horiz": 0.3, "stomach-tone": -0.8},
    pele="skins/middleage_caucasian_male",
    pele_ops=[("multiplicar", (1.0, 0.92, 0.88))],
    olhos="grey",
    sobrancelha="eyebrows/eyebrow011",
    cabelo=dict(asset="hair/short02", cor=CASTANHO),
    barba=[dict(asset=BARBA_LONGA, cor=(0.13, 0.08, 0.05)), dict(asset=BIGODE, cor=(0.13, 0.08, 0.05))],
    roupas=[
        dict(asset="av1815", ops=[("tingir", LA_AZUL, {"contraste": 1.2}), ("trama", 0.12)], camada=5, por_fora=True),
        dict(asset=CAMISA, ops=[("tingir", VERMELHO_CAMISA, {"contraste": 0.8})], camada=2),
        dict(asset="clothes/elvs_male_trouser", ops=[("tingir", LA_PRETA)], camada=1.5, cortar_abaixo_de=BOTA_ALTA),
        dict(asset=BOTA_ALTA, ops=PRETO_BOTA, camada=4, rug=0.45, max_tris=2600),
        dict(asset=BONE, ops=[("tingir", LA_AZUL), ("trama", 0.12)], camada=6, max_tris=1200),
    ],
)

PERSONAGENS["mercador2"] = dict(
    descricao="comerciante gordo de quase 60, barba grisalha larga, casaco preto comprido aberto sobre a camisa, botas",
    altura=1.71,
    fenotipo=dict(gender=1.0, age=idade(59), muscle=0.4, weight=1.0, height=0.45, proportions=0.35),
    alvos={"head-square": 0.5, "nose-hump": 0.5, "nose-scale-horiz": 0.4, "nose-point": -0.4, "cheek-volume": 0.6,
           "neck-double": 1.0, "chin-prominent": -0.3, "eye-bag": 0.6, "eyebrows-angle": -0.4, "stomach-tone": -1.0,
           "forehead-scale-vert": 0.3},
    pele="skins/old_caucasian_male",
    pele_ops=[("multiplicar", (1.0, 0.93, 0.90))],
    olhos="brown",
    sobrancelha=dict(asset="eyebrows/eyebrow012", cor=GRISALHO),
    cabelo=dict(asset="hair/elvs_grump_hair", cor=GRISALHO),
    barba=[dict(asset=BARBA_CURTA, cor=GRISALHO), dict(asset=COSTELETAS, cor=GRISALHO, tex=TEX_PELOS_BHL), dict(asset=BIGODE, cor=GRISALHO)],
    roupas=[
        dict(asset="av1412", ops=[("tingir", LA_PRETA, {"contraste": 1.3}), ("trama", 0.10)], camada=5, por_fora=True),
        dict(asset=CAMISA, ops=[("tingir", (0.62, 0.60, 0.55))], camada=2),
        dict(asset="clothes/mindfront_male_trousers_2", ops=[("tingir", LA_CINZA)], camada=1.5, cortar_abaixo_de=BOTA_ALTA),
        dict(asset=BOTA_ALTA, ops=PRETO_BOTA, camada=4, rug=0.45, max_tris=2600),
    ],
)

# ------------------------------------------------------------------------------------- estudantes
PERSONAGENS["estudante1"] = dict(
    descricao="estudante de uns 23, magro e pálido, cabelo escuro, sobretudo surrado, cartola gasta",
    altura=1.79,
    fenotipo=dict(gender=1.0, age=idade(23), muscle=0.35, weight=0.22, height=0.6, proportions=0.6),
    alvos={"head-oval": 0.5, "head-triangular": 0.3, "nose-scale-vert": 0.3, "nose-width2": -0.4, "nose-point": -0.2,
           "cheek-volume": -0.8, "cheek-bones": 0.6, "chin-width": -0.4, "eye-scale": 0.3, "eye-bag": 0.5,
           "mouth-scale-horiz": -0.2, "forehead-temple": -0.3},
    pele="skins/young_caucasian_male",
    pele_ops=[("dessaturar", 0.35), ("clarear", 0.10)],
    olhos="brown",
    sobrancelha="eyebrows/eyebrow002",
    cabelo=dict(asset="hair/short04", cor=(0.10, 0.07, 0.05)),
    roupas=[
        dict(asset="av1815", ops=[("tingir", (0.20, 0.17, 0.13), {"contraste": 1.2}), ("sujar", 1.0), ("trama", 0.14)], camada=5, por_fora=True),
        dict(asset=CAMISA, ops=[("tingir", (0.60, 0.57, 0.50)), ("sujar", 0.7)], camada=2),
        dict(asset="clothes/elvs_male_trouser", ops=[("tingir", LA_CINZA), ("sujar", 0.7)], camada=1.5),
        dict(asset="clothes/toigo_ankle_boots_male", ops=[("tingir", COURO_MARROM), ("sujar", 0.6)], camada=3, max_tris=2400),
        dict(asset="clothes/elvs_tophat1", ops=[("tingir", (0.10, 0.09, 0.09)), ("sujar", 0.8)], camada=6, max_tris=1400),
    ],
)

PERSONAGENS["estudante2"] = dict(
    descricao="estudante de uns 21, magro, loiro, paletó escuro puído, sem chapéu",
    altura=1.72,
    fenotipo=dict(gender=1.0, age=idade(21), muscle=0.4, weight=0.30, height=0.5, proportions=0.55),
    alvos={"head-round": 0.2, "head-invertedtriangular": 0.3, "nose-curve": -0.4, "nose-point": 0.4, "nose-scale-vert": -0.2,
           "cheek-volume": -0.3, "chin-height": -0.3, "eye-scale": 0.2, "mouth-upperlip-volume": 0.3, "ear-wing": 0.5},
    pele="skins/young_caucasian_male2",
    pele_ops=[("dessaturar", 0.25), ("clarear", 0.08)],
    olhos="lightblue",
    sobrancelha=dict(asset="eyebrows/eyebrow006", cor=LOIRO_ESCURO),
    cabelo=dict(asset="hair/elvs_grump_hair", cor=LOIRO_ESCURO),
    roupas=[
        dict(asset="clothes/toigo_male_suit_3", ops=[("tingir", (0.12, 0.12, 0.13), {"contraste": 1.2}), ("sujar", 0.8), ("trama", 0.12)], camada=4),
        dict(asset="clothes/mindfront_shoes_oxford_male", ops=[("tingir", COURO_PRETO), ("sujar", 0.5)], camada=3, max_tris=2400),
    ],
)

# ------------------------------------------------------------------------------------- guarda
PERSONAGENS["guarda1"] = dict(
    descricao="policial de uns 40, bigode grosso e costeletas, uniforme verde-escuro abotoado, quepe, botas",
    altura=1.80,
    fenotipo=dict(gender=1.0, age=idade(41), muscle=0.7, weight=0.62, height=0.62, proportions=0.45),
    alvos={"head-rectangular": 0.4, "head-square": 0.3, "nose-scale-horiz": 0.3, "nose-hump": 0.2, "chin-prominent": 0.5,
           "chin-width": 0.3, "eyebrows-angle": 0.4, "eyebrows-trans": -0.3, "mouth-scale-horiz": 0.2, "neck-scale-horiz": 0.4},
    pele="skins/middleage_caucasian_male",
    pele_ops=[("multiplicar", (1.0, 0.94, 0.90))],
    olhos="grey",
    sobrancelha="eyebrows/eyebrow010",
    cabelo=dict(asset="hair/short04", cor=CASTANHO),
    barba=[dict(asset="av3655", cor=CASTANHO), dict(asset="av3659", cor=CASTANHO, tex=TEX_PELOS_BHL)],
    roupas=[
        dict(asset="av629", ops=[("trocar_matiz", 0.0, (0.55, 0.42, 0.12), {"largura": 0.06, "sat_min": 0.5}),
                                 ("trocar_matiz", 0.62, LA_VERDE, {"largura": 0.14, "sat_min": 0.12})], camada=4),
        dict(asset="av630", ops=[("tingir", LA_VERDE)], camada=2),
        dict(asset=BOTA_ALTA, ops=PRETO_BOTA, camada=3, rug=0.4, max_tris=2600),
        # sai o emblema moderno da frente do quepe (ilha 4)
        dict(asset="av631", remover_ilhas=[4],  ops=[("trocar_matiz", 0.0, (0.55, 0.42, 0.12), {"largura": 0.06, "sat_min": 0.5}),
                                 ("trocar_matiz", 0.62, LA_VERDE, {"largura": 0.14, "sat_min": 0.12})], camada=6, max_tris=1800),
    ],
)

# ------------------------------------------------------------------------------------- mulheres
PERSONAGENS["mulher1"] = dict(
    descricao="mulher do povo de uns 30 anos, sarafan marrom sobre camisa de linho, avental, lenço vermelho na cabeça",
    altura=1.61,
    fenotipo=dict(gender=0.0, age=idade(32), muscle=0.45, weight=0.58, height=0.45, proportions=0.5, cupsize=0.5),
    alvos={"head-round": 0.4, "nose-width2": 0.3, "cheek-volume": 0.3, "chin-height": -0.2, "nose-point": 0.3,
           "mouth-scale-horiz": 0.2},
    pele="skins/young_caucasian_female",
    pele_ops=[("multiplicar", (0.98, 0.95, 0.93))],
    olhos="grey",
    sobrancelha="eyebrows/eyebrow003",
    cabelo=dict(asset="hair/elvs_braid_bun", cor=LOIRO_ESCURO),
    roupas=[
        # sarafan (vestido sem manga) por cima de camisa de linho
        dict(asset=CAMISA, ops=[("liso", (0.66, 0.62, 0.54)), ("sujar", 0.4)], camada=2),
        dict(asset="av137", ops=[("tingir", LA_MARROM, {"contraste": 1.2}), ("trama", 0.12), ("sujar", 0.4)], camada=3, por_fora=True),
        dict(asset="clothes/elvs_ladies_apron", ops=[("liso", LINHO), ("trama", 0.10), ("sujar", 0.6)], camada=4, por_fora=True, max_tris=6000),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_MARROM), ("sujar", 0.5)], camada=2, max_tris=2000),
        dict(asset="clothes/elvs_charity_veil1", ops=[("liso", (0.50, 0.11, 0.09)), ("trama", 0.12)], camada=6),
    ],
)

PERSONAGENS["mulher2"] = dict(
    descricao="mulher do povo de uns 45, mais pesada, blusa clara surrada por fora da saia escura comprida, touca de linho",
    altura=1.57,
    fenotipo=dict(gender=0.0, age=idade(46), muscle=0.4, weight=0.78, height=0.4, proportions=0.4, cupsize=0.6, firmness=0.3),
    alvos={"head-square": 0.3, "nose-width1": 0.4, "nose-hump": 0.3, "cheek-volume": 0.5, "chin-width": 0.3,
           "neck-double": 0.5, "eye-scale": -0.2, "mouth-angles": -0.4, "eye-bag": 0.4},
    pele="skins/middleage_caucasian_female",
    olhos="brown",
    sobrancelha="eyebrows/eyebrow008",
    cabelo=dict(asset="hair/elvs_50s_updo", cor=CASTANHO_CLARO),
    roupas=[
        dict(asset="clothes/janexx_old_female_sweater", ops=[("tingir", LINHO_SUJO), ("sujar", 0.5)], camada=4, por_fora=True),
        dict(asset="clothes/toigo_long_full_skirt", ops=[("liso", (0.13, 0.13, 0.17)), ("trama", 0.12), ("sujar", 0.5)], camada=3),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_PRETO), ("sujar", 0.5)], camada=2, max_tris=2000),
        dict(asset="clothes/elvs_dirty_lil_maid_bonnet", ops=[("liso", LINHO), ("trama", 0.12)], camada=6),
    ],
)

PERSONAGENS["senhora1"] = dict(
    descricao="senhora de uns 40, vestido longo verde-escuro de mangas largas com debrum, cabelo preso",
    altura=1.63,
    fenotipo=dict(gender=0.0, age=idade(40), muscle=0.4, weight=0.5, height=0.5, proportions=0.6, cupsize=0.55),
    alvos={"head-oval": 0.5, "nose-scale-vert": 0.2, "nose-width2": -0.3, "cheek-bones": 0.4, "chin-height": 0.2,
           "mouth-scale-horiz": -0.2, "eyebrows-angle": 0.3},
    pele="skins/middleage_caucasian_female",
    pele_ops=[("clarear", 0.05)],
    olhos="green",
    sobrancelha="eyebrows/eyebrow001",
    cabelo=dict(asset="hair/elvs_50s_updo", cor=(0.16, 0.10, 0.06)),
    roupas=[
        dict(asset="av1379", ops=[("tingir", (0.07, 0.16, 0.12), {"contraste": 1.3})], camada=3, rug=0.6),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_PRETO)], camada=2, max_tris=2000),
    ],
)

# ------------------------------------------------------------------------------------- velho e menino
PERSONAGENS["velho1"] = dict(
    descricao="velho de uns 72, magro, barba branca, casaco comprido cinza gasto sobre camisa, boné",
    altura=1.68,
    fenotipo=dict(gender=1.0, age=idade(74), muscle=0.3, weight=0.25, height=0.42, proportions=0.4),
    alvos={"head-oval": 0.3, "nose-hump": 0.6, "nose-scale-vert": 0.4, "nose-point": -0.5, "cheek-volume": -0.7,
           "cheek-bones": 0.5, "eye-bag": 0.8, "chin-prominent": 0.3, "ear-scale": 0.4, "mouth-angles": -0.5,
           "neck-scale-horiz": -0.4},
    pele="skins/old_caucasian_male",
    pele_ops=[("dessaturar", 0.15)],
    olhos="lightblue",
    sobrancelha=dict(asset="eyebrows/eyebrow012", cor=BRANCO),
    cabelo=dict(asset="hair/short02", cor=BRANCO),
    barba=[dict(asset=BARBA_LONGA, cor=BRANCO), dict(asset=BIGODE_FINO, cor=BRANCO)],
    roupas=[
        dict(asset="av1412", ops=[("tingir", LA_CINZA, {"contraste": 1.2}), ("sujar", 0.9), ("trama", 0.14)], camada=5, por_fora=True),
        dict(asset=CAMISA, ops=[("tingir", LINHO_SUJO), ("sujar", 0.7)], camada=2),
        dict(asset="clothes/mindfront_male_trousers_1", ops=[("tingir", LA_MARROM), ("sujar", 0.7)], camada=1.5, cortar_abaixo_de=BOTA_CURTA),
        dict(asset=BOTA_CURTA, ops=[("tingir", COURO_MARROM), ("sujar", 0.5)], camada=3, max_tris=2400),
        dict(asset=BONE, ops=[("tingir", LA_PRETA), ("sujar", 0.6)], camada=6, max_tris=1200),
    ],
)

PERSONAGENS["menino1"] = dict(
    descricao="menino de uns 10 anos, loiro, camisa de linho, calça larga, boné grande demais",
    altura=1.36,
    fenotipo=dict(gender=1.0, age=idade(10), muscle=0.4, weight=0.4, height=0.5, proportions=0.5),
    alvos={"head-round": 0.4, "nose-point": 0.4, "cheek-volume": 0.3, "ear-wing": 0.4},
    pele="skins/young_caucasian_male",
    olhos="blue",
    sobrancelha=dict(asset="eyebrows/eyebrow005", cor=LOIRO_ESCURO),
    cabelo=dict(asset="hair/short02", cor=(0.55, 0.43, 0.25)),
    roupas=[
        dict(asset="av2771", ops=[("tingir", LINHO), ("sujar", 0.5)], camada=3),
        dict(asset="av27", ops=[("tingir", LA_MARROM), ("sujar", 0.6)], camada=2),
        dict(asset=BOTINA_M, ops=[("tingir", COURO_MARROM), ("sujar", 0.5)], camada=4, max_tris=2400),
        dict(asset=BONE, ops=[("tingir", LA_CINZA), ("sujar", 0.5)], camada=6, max_tris=1200),
    ],
)

# ======================================================================================= o elenco
# As pessoas do romance, pela descrição do livro (roteiro/*.md) e pela roupa de Petersburgo em julho
# de 1865. Onde não há peça livre (CC0 / CC-BY) a roupa é a mais próxima; o rosto vem sempre dos alvos.
PARDO = (0.36, 0.31, 0.25)              # o que já foi preto ou castanho e desbotou
BRANCO_CAMISA = (0.84, 0.83, 0.80)
CANELA = (0.60, 0.46, 0.33)
CREME = (0.78, 0.74, 0.64)
LILAS = (0.60, 0.48, 0.72)
LOIRO = (0.64, 0.50, 0.28)
LOIRO_CLARO = (0.76, 0.65, 0.42)
CASTANHO_ESCURO = (0.12, 0.08, 0.05)
OLHO_ESCURO = [("trocar_matiz", 0.02, (0.17, 0.10, 0.06), {"largura": 0.09, "sat_min": 0.25})]
SAPATO = "clothes/mindfront_shoes_oxford_male"
VESTIDO = "clothes/mindfront_f_dress_09"      # vestido comprido de manga longa
LENCO = "clothes/elvs_charity_veil1"
CARTOLA = "clothes/elvs_tophat1"

PERSONAGENS["raskolnikov"] = dict(
    descricao="Raskólnikov: 23 anos, bonito, magro, mais alto que a média, olhos escuros, cabelo castanho-claro; "
              "sobretudo de verão em farrapos, chapéu alto e redondo, pardo de tão desbotado",
    altura=1.81,
    fenotipo=dict(gender=1.0, age=idade(23), muscle=0.42, weight=0.2, height=0.68, proportions=0.8),
    alvos={"head-oval": 0.5, "nose-greek": 0.4, "nose-width2": -0.3, "nose-scale-vert": 0.15, "cheek-volume": -0.7,
           "cheek-bones": 0.5, "chin-width": -0.2, "chin-prominent": 0.2, "eye-scale": 0.3, "eye-height2": 0.2,
           "mouth-scale-horiz": -0.15, "mouth-lowerlip-volume": 0.2, "forehead-scale-vert": 0.2, "eyebrows-angle": 0.2},
    pele="skins/young_caucasian_male2",
    pele_ops=[("dessaturar", 0.3), ("clarear", 0.08)],
    pele_marcas=[("olheiras", (0.36, 0.26, 0.30), 0.30)],
    olhos="brown", olhos_ops=OLHO_ESCURO,
    sobrancelha=dict(asset="eyebrows/eyebrow007", cor=CASTANHO),
    cabelo=dict(asset="hair/short04", cor=(0.34, 0.25, 0.16), contraste=0.7),
    roupas=[
        dict(asset="av1815", ops=[("tingir", PARDO, {"contraste": 1.2}), ("sujar", 1.0), ("trama", 0.16)], camada=5,
             por_fora=True, farrapos=dict(altura=0.13, buracos=5)),
        dict(asset=CAMISA, ops=[("tingir", (0.55, 0.52, 0.45)), ("sujar", 0.9)], camada=2),
        dict(asset="clothes/elvs_male_trouser", ops=[("tingir", (0.19, 0.18, 0.17)), ("sujar", 0.8)], camada=1.5),
        dict(asset=BOTINA_M, ops=[("tingir", COURO_MARROM), ("sujar", 0.8)], camada=3, max_tris=2400),
        # o chapéu do livro: alto, redondo, sem aba, amassado para um lado, pardo de tão desbotado
        dict(asset=CARTOLA, ops=[("liso", (0.33, 0.28, 0.22), {"resto": 0.5}), ("sujar", 0.7), ("trama", 0.10)], camada=6, max_tris=1400,
             sem_aba=True, amassar=0.10, desloca=(0.0, 0.004, 0.0)),
    ],
)

PERSONAGENS["sonia"] = dict(
    descricao="Sônia: 18 anos, baixa, magra, pálida, loira de olhos azuis, rosto miúdo de nariz e queixo pontudos; "
              "vestido barato e simples, xale verde, chapeuzinho velho",
    altura=1.55,
    fenotipo=dict(gender=0.0, age=idade(18), muscle=0.3, weight=0.22, height=0.3, proportions=0.6, cupsize=0.35, firmness=0.6),
    alvos={"head-invertedtriangular": 0.5, "nose-point": 0.4, "nose-scale-horiz": -0.4, "nose-scale-vert": -0.2,
           "nose-width3": -0.4, "chin-width": -0.6, "chin-triangle": 0.5, "cheek-volume": -0.4, "eye-scale": 0.5,
           "eye-height2": 0.3, "mouth-scale-horiz": -0.35, "mouth-upperlip-volume": 0.2, "forehead-scale-vert": 0.1},
    pele="skins/young_caucasian_female",
    pele_ops=[("dessaturar", 0.25), ("clarear", 0.12)],
    olhos="blue",
    sobrancelha=dict(asset="eyebrows/eyebrow003", cor=(0.50, 0.40, 0.24)),
    cabelo=dict(asset="hair/braid01", cor=(0.62, 0.52, 0.34), contraste=0.6),
    roupas=[
        dict(asset=VESTIDO, ops=[("liso", (0.34, 0.36, 0.41)), ("trama", 0.14), ("sujar", 0.4)], camada=3),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_PRETO), ("sujar", 0.6)], camada=2, max_tris=2000),
        dict(asset="clothes/aethelraed_unraed_cloche_hat", ops=[("liso", (0.50, 0.43, 0.29), {"resto": 0.35}), ("trama", 0.18, 90), ("sujar", 0.35)],
             camada=6, max_tris=1400),
    ],
    xale=dict(cor=(0.12, 0.25, 0.16), frente=0.62, costas=0.9, braco=0.78, ops=[("sujar", 0.3)]),
)

PERSONAGENS["porfiri"] = dict(
    descricao="Porfíri Petróvitch: 35 anos, baixo, gordo e barrigudo, cabeça grande e redonda, cara raspada, cabelo rente, "
              "tez amarelada, cílios quase brancos; sobrecasaca escura aberta, colete, camisa muito limpa",
    altura=1.63,
    fenotipo=dict(gender=1.0, age=idade(35), muscle=0.3, weight=0.92, height=0.3, proportions=0.35),
    alvos={"head-round": 1.0, "head-back-scale-depth": 0.6, "head-fat": 0.5, "nose-point": 0.6, "nose-scale-vert": -0.4,
           "nose-width2": 0.3, "cheek-volume": 0.8, "neck-double": 0.7, "chin-height": -0.3, "chin-width": 0.3,
           "eye-scale": -0.35, "mouth-scale-horiz": -0.2, "mouth-angles": 0.3, "stomach-tone": -1.0, "stomach-pregnant": 0.3},
    pele="skins/middleage_caucasian_male",
    pele_ops=[("multiplicar", (1.0, 0.93, 0.74)), ("dessaturar", 0.1)],
    # cabelo rente: pintado no couro cabeludo (as peças de corte rente livres ou usam outra malha base
    # ou viram um gorro)
    pele_marcas=[("cabelo", (0.30, 0.24, 0.18), 0.62, {"asset": "hair/short04"})],
    olhos="grey",
    sobrancelha=dict(asset="eyebrows/eyebrow005", cor=(0.62, 0.55, 0.42)),
    roupas=[
        # camisa, colete, gravata e calça numa peça só; cada parte da textura recebe a sua cor
        dict(asset="av2496", ops=[("tingir", BRANCO_CAMISA, {"caixa": (0.0, 0.0, 0.465, 1.0)}),
                                  ("tingir", (0.09, 0.07, 0.07), {"caixa": (0.465, 0.0, 0.60, 0.43), "contraste": 0.3}),
                                  ("tingir", (0.21, 0.19, 0.18), {"caixa": (0.60, 0.0, 1.0, 0.42)}),
                                  ("tingir", (0.27, 0.27, 0.29), {"caixa": (0.60, 0.42, 1.0, 1.0)}), ("trama", 0.08)], camada=2),
        dict(asset="av1412", ops=[("tingir", (0.07, 0.07, 0.08), {"contraste": 1.3}), ("trama", 0.10)], camada=5, por_fora=True),
        dict(asset=SAPATO, ops=[("tingir", COURO_PRETO)], camada=3, max_tris=2400),
    ],
)

PERSONAGENS["svidrigailov"] = dict(
    descricao="Svidrigáilov: 50 anos, alto, ombros largos, cabelo loiro basto, barba loira larga mais clara que o cabelo, "
              "olhos azuis, rosto corado; roupa clara de verão, elegante, luvas",
    altura=1.84,
    fenotipo=dict(gender=1.0, age=idade(50), muscle=0.72, weight=0.6, height=0.7, proportions=0.7),
    alvos={"head-square": 0.3, "head-scale-horiz": 0.3, "cheek-bones": 0.7, "cheek-volume": 0.2, "nose-scale-vert": 0.2,
           "nose-width1": 0.2, "chin-width": 0.4, "eye-scale": -0.1, "eye-height3": -0.3, "mouth-upperlip-volume": 0.4,
           "mouth-lowerlip-volume": 0.4, "eyebrows-angle": -0.2, "measure-shoulder-dist": 0.6, "torso-vshape": 0.4},
    pele="skins/middleage_caucasian_male",
    pele_ops=[("multiplicar", (1.0, 0.95, 0.93))],
    pele_marcas=[("faces", (0.72, 0.30, 0.26), 0.22), ("labios", (0.62, 0.16, 0.16), 0.35)],
    olhos="blue",
    sobrancelha=dict(asset="eyebrows/eyebrow011", cor=LOIRO),
    cabelo=dict(asset="hair/elvs_grump_hair", cor=(0.50, 0.41, 0.25), contraste=0.6),
    barba=[dict(asset=BARBA_LONGA, cor=(0.63, 0.55, 0.38), contraste=0.7, escala=(1.18, 1.0, 0.9)),
           dict(asset=BIGODE, cor=(0.60, 0.52, 0.36), contraste=0.7)],
    roupas=[
        dict(asset="clothes/toigo_male_double-breasted_suit", ops=[("tingir", CREME, {"contraste": 0.9}), ("trama", 0.10)], camada=4),
        dict(asset="clothes/toigo_gloves_short", ops=[("tingir", (0.72, 0.66, 0.52))], camada=5, max_tris=2400),
        dict(asset=SAPATO, ops=[("tingir", COURO_MARROM)], camada=3, max_tris=2400),
    ],
)

PERSONAGENS["marmieladov"] = dict(
    descricao="Marmieládov: mais de 50, estatura média, atarracado, grisalho com calva, rosto inchado e amarelado de bebida, "
              "pálpebras inchadas, barba por fazer; fraque preto esfarrapado",
    altura=1.69,
    fenotipo=dict(gender=1.0, age=idade(53), muscle=0.42, weight=0.74, height=0.42, proportions=0.35),
    alvos={"head-fat": 0.6, "head-round": 0.4, "cheek-volume": 0.7, "eye-bag": 1.0, "eye-bag-height": 0.5, "eye-scale": -0.4,
           "eye-eyefold": 0.6, "nose-volume": 0.7, "nose-width3": 0.5, "nose-point": -0.3, "neck-double": 0.5,
           "mouth-angles": -0.5, "chin-prominent": -0.2, "stomach-tone": -0.7},
    pele="skins/old_caucasian_male",
    pele_ops=[("multiplicar", (1.0, 0.93, 0.76))],
    pele_marcas=[("nariz", (0.66, 0.18, 0.16), 0.50, {"raio": 1.2}), ("faces", (0.64, 0.24, 0.20), 0.30),
                 ("barba", (0.44, 0.44, 0.47), 0.50, {"asset": BARBA_CURTA})],
    olhos="grey",
    sobrancelha=dict(asset="eyebrows/eyebrow012", cor=GRISALHO),
    cabelo=dict(asset="hair/short02", cor=GRISALHO, calva=0.032, entradas=0.6),
    roupas=[
        dict(asset="av1958", ops=[("tingir", (0.06, 0.06, 0.065), {"contraste": 1.3}), ("sujar", 1.0)], camada=5, por_fora=True,
             farrapos=dict(altura=0.08, buracos=4)),
        dict(asset=CAMISA, ops=[("tingir", (0.60, 0.56, 0.46)), ("sujar", 1.0)], camada=2),
        dict(asset="clothes/mindfront_male_trousers_1", ops=[("tingir", (0.10, 0.10, 0.11)), ("sujar", 0.9)], camada=1.5),
        dict(asset=BOTINA_M, ops=[("tingir", COURO_PRETO), ("sujar", 0.9)], camada=3, max_tris=2400),
    ],
)

PERSONAGENS["aliona"] = dict(
    descricao="Aliona Ivánovna, a velha agiota: 60 anos, miúda e seca, olhos pequenos e maus, nariz pontudo, cabeça descoberta, "
              "cabelo claro pouco grisalho untado de óleo e preso em trança fina; trapo de flanela no pescoço fino, peliça "
              "surrada e amarelada nos ombros",
    altura=1.50,
    fenotipo=dict(gender=0.0, age=idade(62), muscle=0.25, weight=0.16, height=0.2, proportions=0.35, cupsize=0.3, firmness=0.2),
    alvos={"head-triangular": 0.4, "nose-point": -0.4, "nose-scale-depth": 0.6, "nose-scale-horiz": -0.5, "nose-hump": 0.5,
           "nose-point-width": -0.8, "chin-triangle": 0.6, "chin-prominent": 0.4, "cheek-volume": -0.9, "cheek-bones": 0.5,
           "eye-scale": -0.5, "eye-bag": 0.6, "mouth-scale-horiz": -0.4, "mouth-upperlip-volume": -0.7,
           "mouth-lowerlip-volume": -0.6, "mouth-angles": -0.6, "neck-scale-horiz": -0.7, "neck-scale-vert": 0.5},
    pele="skins/old_caucasian_female",
    pele_ops=[("dessaturar", 0.15), ("multiplicar", (1.0, 0.96, 0.88))],
    olhos="grey",
    sobrancelha=dict(asset="eyebrows/eyebrow008", cor=(0.45, 0.40, 0.33)),
    cabelo=dict(asset="hair/braid01", cor=(0.50, 0.45, 0.35), contraste=0.3, rug=0.38),
    roupas=[
        dict(asset=VESTIDO, ops=[("liso", (0.12, 0.10, 0.10)), ("trama", 0.12), ("sujar", 0.6)], camada=3),
        dict(asset="clothes/punkduck_winter_coat", ops=[("tingir", (0.55, 0.47, 0.30), {"contraste": 1.1}), ("sujar", 1.0)],
             camada=5, por_fora=True, cortar_z=(-1.0, 0.72)),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_PRETO), ("sujar", 0.6)], camada=2, max_tris=2000),
    ],
    xale=dict(nome="trapo", cor=(0.52, 0.42, 0.36), frente=0.10, costas=0.10, braco=-1.0, pescoco=0.8, folga=0.012,
              camada=5.5, max_tris=700, ops=[("sujar", 0.8)]),
)

PERSONAGENS["lizavieta"] = dict(
    descricao="Lizavieta: 35 anos, alta, desajeitada, mansa, morena de olhos grandes e bons; sarafã escuro sobre camisa de "
              "linho, lenço na cabeça",
    altura=1.75,
    fenotipo=dict(gender=0.0, age=idade(35), muscle=0.6, weight=0.62, height=0.78, proportions=0.3, cupsize=0.55, firmness=0.4),
    alvos={"head-rectangular": 0.4, "head-scale-vert": 0.3, "nose-width2": 0.4, "nose-scale-vert": 0.3, "nose-base": 0.3,
           "cheek-volume": 0.2, "chin-height": 0.4, "chin-width": 0.3, "eye-scale": 0.4, "eye-corner1": -0.4,
           "eyebrows-angle": -0.5, "mouth-scale-horiz": 0.3, "mouth-lowerlip-volume": 0.3, "ear-scale": 0.3,
           "measure-shoulder-dist": 0.4},
    pele="skins/middleage_caucasian_female",
    pele_ops=[("multiplicar", (0.90, 0.80, 0.70))],
    olhos="brown",
    sobrancelha=dict(asset="eyebrows/eyebrow010", cor=CASTANHO_ESCURO),
    cabelo=dict(asset="hair/elvs_braid_bun", cor=CASTANHO_ESCURO),
    roupas=[
        dict(asset=CAMISA, ops=[("liso", (0.62, 0.58, 0.50)), ("sujar", 0.5)], camada=2),
        dict(asset="av137", ops=[("tingir", (0.10, 0.12, 0.19), {"contraste": 1.2}), ("trama", 0.12), ("sujar", 0.5)], camada=3, por_fora=True),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_MARROM), ("sujar", 0.6)], camada=2, max_tris=2000),
        dict(asset=LENCO, ops=[("liso", (0.60, 0.57, 0.50)), ("trama", 0.12), ("sujar", 0.3)], camada=6),
    ],
)

PERSONAGENS["razumikhin"] = dict(
    descricao="Razumíkhin: estudante alto e magro, forte, cabelo preto, sempre mal barbeado, cara aberta; roupa surrada",
    altura=1.87,
    fenotipo=dict(gender=1.0, age=idade(24), muscle=0.62, weight=0.34, height=0.82, proportions=0.6),
    alvos={"head-rectangular": 0.5, "head-scale-vert": 0.2, "nose-width1": 0.3, "nose-scale-horiz": 0.3, "nose-hump": 0.2,
           "chin-prominent": 0.4, "chin-width": 0.5, "chin-cleft": 0.5, "cheek-bones": 0.3, "cheek-volume": -0.3,
           "eye-scale": 0.1, "eyebrows-trans": -0.3, "mouth-scale-horiz": 0.5, "mouth-angles": 0.5, "mouth-dimples": 0.5,
           "ear-wing": 0.3, "neck-scale-horiz": 0.3},
    pele="skins/young_caucasian_male",
    pele_ops=[("multiplicar", (0.97, 0.92, 0.88))],
    pele_marcas=[("barba", (0.28, 0.27, 0.30), 0.60, {"asset": BARBA_CURTA})],
    olhos="brown",
    sobrancelha=dict(asset="eyebrows/eyebrow009", cor=PRETO),
    cabelo=dict(asset="av3677", cor=PRETO),
    roupas=[
        dict(asset="clothes/toigo_male_suit_tie_and_jacket", ops=[("tingir", (0.17, 0.14, 0.11), {"contraste": 1.2, "lum_max": 0.5}),
                                                                  ("sujar", 0.9), ("trama", 0.12)], camada=4),
        dict(asset=BOTINA_M, ops=[("tingir", COURO_MARROM), ("sujar", 0.8)], camada=3, max_tris=2400),
    ],
)

PERSONAGENS["dunia"] = dict(
    descricao="Dúnia: 22 anos, alta, muito bonita, cabelo castanho-claro, olhos escuros e orgulhosos, lábio inferior um pouco "
              "saliente; vestido escuro modesto, lenço branco no pescoço",
    altura=1.72,
    fenotipo=dict(gender=0.0, age=idade(22), muscle=0.5, weight=0.42, height=0.72, proportions=0.9, cupsize=0.55, firmness=0.7),
    alvos={"head-oval": 0.5, "nose-greek": 0.3, "nose-width2": -0.3, "nose-scale-vert": 0.1, "cheek-bones": 0.4,
           "chin-prominent": 0.35, "chin-width": -0.1, "eye-scale": 0.3, "eye-height2": 0.2, "eyebrows-angle": 0.3,
           "mouth-lowerlip-volume": 0.5, "mouth-lowerlip-ext": 0.4, "mouth-scale-horiz": -0.1, "forehead-scale-vert": 0.2},
    pele="skins/young_caucasian_female2",
    pele_ops=[("dessaturar", 0.15), ("clarear", 0.06)],
    olhos="brown", olhos_ops=OLHO_ESCURO,
    sobrancelha=dict(asset="eyebrows/eyebrow001", cor=CASTANHO),
    cabelo=dict(asset="hair/elvs_reverse_french_braid_bun", cor=(0.33, 0.24, 0.15), contraste=0.3),
    roupas=[
        dict(asset=VESTIDO, ops=[("liso", (0.09, 0.10, 0.15)), ("trama", 0.10)], camada=3),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_PRETO)], camada=2, max_tris=2000),
    ],
    xale=dict(nome="lenco", cor=(0.86, 0.85, 0.82), frente=0.34, costas=0.22, braco=0.05, pescoco=0.25, folga=0.012,
              max_tris=1200),
)

PERSONAGENS["pulkheria"] = dict(
    descricao="Pulkhéria Aleksándrovna: 43 anos, ainda bonita, cabelo começando a embranquecer, rosto cansado; vestido "
              "modesto, xale escuro, touca",
    altura=1.63,
    fenotipo=dict(gender=0.0, age=idade(43), muscle=0.4, weight=0.48, height=0.5, proportions=0.7, cupsize=0.5, firmness=0.4),
    alvos={"head-oval": 0.4, "nose-greek": 0.2, "nose-width2": -0.2, "cheek-bones": 0.3, "cheek-volume": -0.5,
           "chin-width": -0.1, "eye-scale": 0.2, "eye-bag": 0.3, "eyebrows-angle": 0.25, "mouth-angles": -0.2,
           "mouth-scale-horiz": -0.1, "forehead-scale-vert": 0.2},
    pele="skins/middleage_caucasian_female",
    pele_ops=[("dessaturar", 0.1), ("clarear", 0.05)],
    olhos="brown",
    sobrancelha=dict(asset="eyebrows/eyebrow001", cor=(0.30, 0.24, 0.18)),
    cabelo=dict(asset="hair/elvs_50s_updo", cor=(0.40, 0.35, 0.30)),
    roupas=[
        dict(asset=VESTIDO, ops=[("liso", (0.20, 0.15, 0.13)), ("trama", 0.12)], camada=3),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_PRETO)], camada=2, max_tris=2000),
        dict(asset="av3640", ops=[("liso", (0.82, 0.80, 0.75)), ("trama", 0.08)], camada=6),
    ],
    xale=dict(cor=(0.07, 0.07, 0.08), frente=0.46, costas=0.7, braco=0.6),
)

PERSONAGENS["lujin"] = dict(
    descricao="Lújin: 45 anos, empertigado, costeletas escuras cheias, queixo raspado; roupa nova de alfaiate, paletó claro "
              "de verão, calça clara, luvas lilás, cartola",
    altura=1.76,
    fenotipo=dict(gender=1.0, age=idade(45), muscle=0.5, weight=0.58, height=0.6, proportions=0.6),
    alvos={"head-rectangular": 0.4, "head-scale-vert": 0.3, "nose-scale-vert": 0.4, "nose-hump": 0.3, "nose-point": -0.3,
           "nose-width2": -0.2, "chin-height": 0.4, "chin-width": 0.2, "cheek-volume": 0.1, "eye-scale": -0.2,
           "eyebrows-angle": 0.5, "eyebrows-trans": 0.3, "mouth-scale-horiz": -0.4, "mouth-angles": -0.4,
           "mouth-upperlip-volume": -0.4, "forehead-scale-vert": 0.3},
    pele="skins/middleage_caucasian_male",
    pele_ops=[("multiplicar", (1.0, 0.95, 0.92))],
    olhos="brownlight",
    sobrancelha=dict(asset="eyebrows/eyebrow002", cor=CASTANHO_ESCURO),
    cabelo=dict(asset="hair/short04", cor=CASTANHO_ESCURO, contraste=0.6),
    barba=[dict(asset=COSTELETAS, cor=CASTANHO_ESCURO, tex=TEX_PELOS_BHL)],
    roupas=[
        dict(asset="clothes/toigo_suit_with_dinner_jacket", ops=[("tingir", CANELA, {"lum_min": 0.55}),
                                                                 ("tingir", (0.66, 0.62, 0.52), {"lum_max": 0.4}), ("trama", 0.08)], camada=4),
        dict(asset="clothes/toigo_gloves_short", ops=[("tingir", LILAS)], camada=5, max_tris=2400),
        dict(asset=SAPATO, ops=[("tingir", COURO_PRETO)], camada=3, rug=0.4, max_tris=2400),
        dict(asset=CARTOLA, ops=[("tingir", (0.05, 0.05, 0.055))], camada=6, rug=0.45, max_tris=1400, desloca=(0.0, 0.012, 0.035), inclina=4.0),
    ],
)

PERSONAGENS["nastacia"] = dict(
    descricao="Nastácia: criada aldeã de uns 30, corada e risonha; blusa de linho, saia, avental, lenço na cabeça",
    altura=1.60,
    fenotipo=dict(gender=0.0, age=idade(30), muscle=0.5, weight=0.68, height=0.45, proportions=0.45, cupsize=0.65, firmness=0.5),
    alvos={"head-round": 0.7, "nose-point": 0.5, "nose-scale-vert": -0.3, "nose-width2": 0.4, "cheek-volume": 0.7,
           "cheek-bones": 0.2, "chin-height": -0.3, "eye-scale": 0.1, "eye-corner1": 0.3, "mouth-scale-horiz": 0.4,
           "mouth-angles": 0.6, "mouth-dimples": 0.6, "mouth-lowerlip-volume": 0.3, "eyebrows-angle": 0.35},
    pele="skins/young_caucasian_female",
    pele_ops=[("multiplicar", (1.0, 0.93, 0.90))],
    pele_marcas=[("faces", (0.78, 0.28, 0.24), 0.36, {"raio": 1.2})],
    olhos="grey",
    sobrancelha=dict(asset="eyebrows/eyebrow003", cor=CASTANHO),
    cabelo=dict(asset="hair/elvs_braid_bun", cor=CASTANHO),
    roupas=[
        dict(asset="clothes/elvs_ruffle_sleeve_peasant_blouse_1", ops=[("liso", (0.70, 0.66, 0.56)), ("trama", 0.12), ("sujar", 0.4)], camada=2.5),
        dict(asset="clothes/toigo_long_full_skirt", ops=[("liso", (0.30, 0.11, 0.09)), ("trama", 0.12), ("sujar", 0.5)], camada=3),
        dict(asset="clothes/elvs_ladies_apron", ops=[("liso", (0.66, 0.63, 0.55)), ("trama", 0.10), ("sujar", 0.8)], camada=4, por_fora=True, max_tris=6000),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_MARROM), ("sujar", 0.5)], camada=2, max_tris=2000),
        dict(asset=LENCO, ops=[("liso", (0.62, 0.48, 0.16)), ("trama", 0.12)], camada=6),
    ],
)

PERSONAGENS["porokh"] = dict(
    descricao="Iliá Petróvitch, o tenente Pólvora: bigode ruivo espetado para os lados, traços miúdos e insolentes; uniforme "
              "de polícia verde-escuro, botas",
    altura=1.76,
    fenotipo=dict(gender=1.0, age=idade(33), muscle=0.6, weight=0.5, height=0.6, proportions=0.55),
    alvos={"head-rectangular": 0.3, "head-scale-horiz": 0.3, "nose-scale-vert": -0.5, "nose-scale-horiz": -0.5,
           "nose-scale-depth": -0.3, "nose-point": 0.4, "mouth-scale-horiz": -0.6, "mouth-scale-vert": -0.3,
           "eye-scale": -0.5, "eye-trans": -0.2, "chin-height": -0.3, "chin-prominent": 0.3, "eyebrows-angle": 0.6,
           "eyebrows-trans": -0.4, "cheek-volume": 0.2, "ear-scale": -0.3, "forehead-scale-vert": 0.3},
    pele="skins/toigo_light_skin_male_freckles",
    pele_ops=[("multiplicar", (1.0, 0.92, 0.88))],
    olhos="lightblue",
    sobrancelha=dict(asset="eyebrows/eyebrow010", cor=RUIVO),
    cabelo=dict(asset="hair/short02", cor=RUIVO),
    barba=[dict(asset=BIGODE, cor=(0.50, 0.22, 0.08), escala=(1.55, 1.0, 0.85))],
    roupas=[
        dict(asset="av2501", ops=[("tingir", (0.08, 0.13, 0.10), {"contraste": 1.2})], camada=4),
        dict(asset="av630", ops=[("tingir", (0.08, 0.13, 0.10))], camada=2, cortar_abaixo_de=BOTA_ALTA),
        dict(asset=BOTA_ALTA, ops=PRETO_BOTA, camada=3, rug=0.35, max_tris=2600),
    ],
)

PERSONAGENS["katerina"] = dict(
    descricao="Katierina Ivánovna: uns 30, alta, magra, tísica, manchas vermelhas nas faces, olhos brilhantes, cabelo "
              "castanho-escuro; vestido de algodão escuro, gasto",
    altura=1.70,
    fenotipo=dict(gender=0.0, age=idade(30), muscle=0.3, weight=0.1, height=0.7, proportions=0.7, cupsize=0.35, firmness=0.4),
    alvos={"head-oval": 0.3, "head-diamond": 0.5, "nose-scale-vert": 0.3, "nose-width2": -0.5, "nose-hump": 0.2,
           "cheek-volume": -1.0, "cheek-bones": 0.8, "cheek-inner": -0.5, "chin-height": 0.3, "chin-triangle": 0.3,
           "eye-scale": 0.4, "eye-bag": 0.6, "eyebrows-angle": 0.2, "mouth-scale-horiz": -0.2, "mouth-upperlip-volume": -0.3,
           "neck-scale-horiz": -0.5, "forehead-temple": -0.5},
    pele="skins/young_caucasian_female",
    pele_ops=[("dessaturar", 0.25), ("clarear", 0.03)],
    pele_marcas=[("faces", (0.72, 0.16, 0.17), 0.30, {"raio": 0.8}), ("olheiras", (0.34, 0.24, 0.30), 0.40)],
    olhos="brown",
    sobrancelha=dict(asset="eyebrows/eyebrow006", cor=CASTANHO_ESCURO),
    cabelo=dict(asset="hair/elvs_braid_bun", cor=(0.14, 0.09, 0.06), contraste=0.5),
    roupas=[
        dict(asset=CAMISA, ops=[("liso", (0.60, 0.57, 0.50)), ("sujar", 0.5)], camada=2),
        dict(asset=VESTIDO, ops=[("liso", (0.15, 0.14, 0.18)), ("trama", 0.22, 36), ("sujar", 0.8)], camada=3, por_fora=True,
             farrapos=dict(altura=0.06)),
        dict(asset=BOTINA_F, ops=[("tingir", COURO_PRETO), ("sujar", 0.7)], camada=2, max_tris=2000),
    ],
)

PERSONAGENS["mikolka"] = dict(
    descricao="Mikolka, o pintor de paredes: camponês de uns 22 anos, loiro, cabelo em tigela; camisa e calça de linho, "
              "avental, tudo manchado de tinta",
    altura=1.72,
    fenotipo=dict(gender=1.0, age=idade(22), muscle=0.6, weight=0.45, height=0.5, proportions=0.5),
    alvos={"head-round": 0.4, "head-square": 0.3, "nose-point": 0.5, "nose-width2": 0.5, "nose-scale-vert": -0.3,
           "nose-nostrils-width": 0.4, "cheek-bones": 0.5, "cheek-volume": 0.2, "chin-width": 0.3, "eye-scale": 0.2,
           "eye-trans": 0.3, "mouth-scale-horiz": 0.3, "mouth-upperlip-volume": 0.4, "mouth-lowerlip-volume": 0.4,
           "ear-wing": 0.6, "forehead-scale-vert": -0.3},
    pele="skins/young_caucasian_male",
    pele_ops=[("multiplicar", (1.0, 0.93, 0.87))],
    olhos="lightblue",
    sobrancelha=dict(asset="eyebrows/eyebrow005", cor=LOIRO_ESCURO),
    cabelo=dict(asset="hair/short02", cor=LOIRO_ESCURO),
    roupas=[
        dict(asset="clothes/elvs_male_boho_top1", ops=[("tingir", LINHO, {"contraste": 1.1}), ("sujar", 0.7),
                                                       ("respingar", [(0.88, 0.87, 0.82), (0.72, 0.60, 0.25), (0.40, 0.50, 0.58)], {"n": 150})], camada=3),
        dict(asset="av27", ops=[("tingir", (0.42, 0.38, 0.30)), ("sujar", 0.7),
                                ("respingar", [(0.88, 0.87, 0.82), (0.72, 0.60, 0.25), (0.40, 0.50, 0.58)], {"n": 130})], camada=2,
             cortar_abaixo_de=BOTA_CURTA),
        dict(asset="av2542", ops=[("tingir", (0.50, 0.46, 0.38), {"contraste": 1.1}), ("sujar", 0.6),
                                  ("respingar", [(0.90, 0.89, 0.84), (0.72, 0.60, 0.25), (0.40, 0.50, 0.58), (0.45, 0.20, 0.14)], {"n": 260, "raio": (0.006, 0.035)})],
             camada=5, rug=0.85),
        dict(asset=BOTA_CURTA, ops=[("tingir", COURO_MARROM), ("sujar", 0.7),
                                    ("respingar", [(0.88, 0.87, 0.82)], {"n": 40})], camada=4, max_tris=2600),
    ],
)

RUA = ["operario1", "operario2", "operario3", "mercador1", "mercador2", "estudante1", "estudante2", "guarda1",
       "mulher1", "mulher2", "senhora1", "velho1", "menino1"]
ELENCO = ["raskolnikov", "sonia", "porfiri", "svidrigailov", "marmieladov", "aliona", "lizavieta", "razumikhin",
          "dunia", "pulkheria", "lujin", "nastacia", "porokh", "katerina", "mikolka"]
ORDEM = RUA + ELENCO
