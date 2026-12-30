"""Pinta as tabuletas das lojas: letras douradas em tábua pintada, na ortografia russa de 1865.
Sai um atlas de 2048x2048 com 32 faixas de 1024x128 em duas colunas: a faixa k fica na
coluna k // 16, linha k % 16. As oito primeiras são dos lugares do romance; as outras, do
comércio miúdo que o jogo espalha pelas ruas.

Uso: python ferramentas/texturas/tabuletas.py assets/fontes/NotoSerif-Regular.ttf assets/texturas/tabuletas.png
"""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OURO, CREME, PRETO = (226, 192, 110), (224, 204, 150), (24, 24, 26)
FAIXAS = [
    # (texto, fundo, letra)
    ("РАСПИВОЧНАЯ", (26, 58, 40), (222, 184, 96)),
    ("ХРУСТАЛЬНЫЙ ДВОРЕЦЪ", (30, 48, 92), OURO),
    ("КНОПЪ · ГАЛАНТЕРЕЙНЫЕ ТОВАРЫ", (28, 62, 44), OURO),
    ("АНГЛІЙСКІЙ МАГАЗИНЪ", (92, 26, 30), (230, 198, 120)),
    ("РЕСТОРАНЪ ДЮССО", (18, 18, 20), (226, 190, 104)),
    ("КОНТОРА КВАРТАЛЬНАГО НАДЗИРАТЕЛЯ", (226, 220, 204), PRETO),
    ("ТРАКТИРЪ", (70, 44, 24), (228, 196, 118)),
    ("МЕЛОЧНАЯ ЛАВКА", (44, 52, 60), CREME),
    # Frentes de loja (8 a 19).
    ("БУЛОЧНАЯ", (96, 60, 22), CREME),
    ("ВИННЫЙ ПОГРЕБЪ", (64, 20, 26), OURO),
    ("ЧАЙ · САХАРЪ · КОФЕ", (24, 40, 30), OURO),
    ("АПТЕКА", (222, 216, 198), PRETO),
    ("МАНУФАКТУРНЫЕ ТОВАРЫ", (26, 40, 74), OURO),
    ("ШЛЯПЫ И ПЕРЧАТКИ", (20, 20, 22), OURO),
    ("КНИЖНАЯ ЛАВКА", (54, 34, 22), CREME),
    ("КУХМИСТЕРСКАЯ", (84, 30, 22), CREME),
    ("ТАБАКЪ И СИГАРЫ", (60, 44, 20), OURO),
    ("СВѢЧИ И МЫЛО", (40, 46, 54), CREME),
    ("КОНДИТЕРСКАЯ", (100, 36, 50), (236, 216, 170)),
    ("ПОРТЕРНАЯ", (30, 44, 26), (222, 184, 96)),
    # Tabuletas de porta (20 a 31).
    ("ЦИРЮЛЬНЯ", (26, 44, 80), CREME),
    ("ПОРТНОЙ", (20, 20, 22), OURO),
    ("САПОЖНИКЪ", (70, 44, 24), CREME),
    ("ССУДНАЯ КАССА", (22, 36, 28), OURO),
    ("МЕБЛИРОВАННЫЯ КОМНАТЫ", (214, 206, 186), PRETO),
    ("ЧАСОВЫХЪ ДѢЛЪ МАСТЕРЪ", (18, 18, 20), OURO),
    ("ПИТЕЙНЫЙ ДОМЪ", (30, 54, 38), (222, 184, 96)),
    ("ГРОБОВЩИКЪ", (16, 16, 18), (198, 198, 190)),
    ("МОЛОЧНАЯ", (206, 204, 190), (30, 50, 84)),
    ("МЯСНАЯ ТОРГОВЛЯ", (92, 24, 22), CREME),
    ("ОВОЩНАЯ ЛАВКА", (34, 62, 34), CREME),
    ("ЖЕЛѢЗНЫЯ ИЗДѢЛІЯ", (46, 46, 50), CREME),
]
LARGURA, ALTURA = 1024, 128

fonte_ttf, saida = sys.argv[1], sys.argv[2]
rng = np.random.default_rng(7)
LINHAS = 16
assert len(FAIXAS) == 2 * LINHAS
atlas = Image.new("RGB", (2 * LARGURA, ALTURA * LINHAS))
for k, (texto, fundo, letra) in enumerate(FAIXAS):
    faixa = Image.new("RGB", (LARGURA, ALTURA), fundo)
    pincel = ImageDraw.Draw(faixa)
    # Filete em volta, como nas tabuletas pintadas à mão.
    pincel.rectangle((10, 10, LARGURA - 11, ALTURA - 11), outline=letra, width=3)
    tamanho = 84
    while True:
        fonte = ImageFont.truetype(fonte_ttf, tamanho)
        x0, y0, x1, y1 = pincel.textbbox((0, 0), texto, font=fonte)
        if x1 - x0 <= LARGURA - 90 or tamanho <= 20:
            break
        tamanho -= 2
    em = ((LARGURA - (x1 - x0)) // 2 - x0, (ALTURA - (y1 - y0)) // 2 - y0)
    sombra = tuple(int(c * 0.35) for c in fundo)
    pincel.text((em[0] + 3, em[1] + 3), texto, font=fonte, fill=sombra)
    pincel.text(em, texto, font=fonte, fill=letra)
    # Tinta gasta: manchas largas e um grão fino, mais forte nas bordas da tábua.
    grao = rng.normal(0, 1, (ALTURA // 4, LARGURA // 4))
    mancha = np.asarray(Image.fromarray(((grao - grao.min()) / np.ptp(grao) * 255).astype("u1")).resize((LARGURA, ALTURA), Image.BICUBIC).filter(ImageFilter.GaussianBlur(6)), float) / 255
    fino = rng.normal(0, 0.035, (ALTURA, LARGURA))
    y = np.linspace(-1, 1, ALTURA)[:, None]
    desgaste = 0.86 + 0.22 * mancha + fino - 0.10 * y**4
    pixels = np.asarray(faixa, float) * desgaste[..., None]
    atlas.paste(Image.fromarray(np.clip(pixels, 0, 255).astype("u1")), (k // LINHAS * LARGURA, k % LINHAS * ALTURA))
atlas.convert("RGBA").save(saida, optimize=True)
print(saida, atlas.size)
