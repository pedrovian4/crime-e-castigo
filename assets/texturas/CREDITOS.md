# Texturas PBR

Sete conjuntos de textura escaneada, todos do Poly Haven, licença CC0. Cada pasta tem três PNG de 1024×1024, RGB, 8 bits:

- `cor.png`: cor de base em sRGB.
- `normal.png`: mapa normal na convenção OpenGL (+Y para cima, canal G claro nas faces viradas para cima).
- `orm.png`: R = oclusão de ambiente, G = rugosidade, B = 0. Dados lineares.

## Origem e tamanho real

O tamanho é o lado do ladrilho em metros, lido do campo `dimensions` da API do Poly Haven (vem em milímetros). Nenhum valor é estimativa. Todos os ladrilhos são quadrados.

| Pasta | Asset de origem | Página | Licença | Tamanho real (m) |
|---|---|---|---|---|
| `calcamento/` | `cobblestone_pavement` | https://polyhaven.com/a/cobblestone_pavement | CC0 1.0 | 2,5 × 2,5 |
| `calcada/` | `large_grey_tiles` | https://polyhaven.com/a/large_grey_tiles | CC0 1.0 | 3,0 × 3,0 |
| `reboco/` | `painted_plaster_wall` | https://polyhaven.com/a/painted_plaster_wall | CC0 1.0 | 2,0 × 2,0 |
| `madeira/` | `old_planks_02` | https://polyhaven.com/a/old_planks_02 | CC0 1.0 | 2,0 × 2,0 |
| `telhado/` | `blue_metal_plate` | https://polyhaven.com/a/blue_metal_plate | CC0 1.0 | 2,5 × 2,5 |
| `terra/` | `grass_path_2` | https://polyhaven.com/a/grass_path_2 | CC0 1.0 | 1,0 × 1,0 |
| `pedra/` | `stone_block_wall` | https://polyhaven.com/a/stone_block_wall | CC0 1.0 | 2,1 × 2,1 |

Para a repetição no jogo: escala de UV = tamanho da face em metros ÷ tamanho real da tabela.

A licença foi conferida em 24/12/2026 na página de cada asset: todas mostram o selo "CC0" e declaram `creativecommons.org/publicdomain/zero/1.0` nos metadados. CC0 dispensa crédito. Autores, por cortesia: Charlotte Baglioni (`cobblestone_pavement`), Amal Kumar (`painted_plaster_wall`, `stone_block_wall`), Rob Tuytel (os demais).

## O que cada conjunto mostra

| Pasta | Conteúdo | Referência de escala (medida a olho na imagem) |
|---|---|---|
| `calcamento/` | Paralelepípedos retangulares gastos, cinza-acastanhados, juntas estreitas, sem musgo | pedras de uns 15 cm |
| `calcada/` | Lajes grandes de pedra cinza, com trincas e juntas escuras | lajes de 0,75 a 1 m |
| `reboco/` | Reboco pintado com manchas leves e desgaste discreto | sem padrão visível |
| `madeira/` | Tábuas largas envelhecidas, na horizontal, com nós e furos de prego | 9 tábuas no ladrilho, uns 22 cm cada |
| `telhado/` | Chapa de aço pintada e gasta, com duas emendas verticais e riscos | emendas a cada 1,25 m, correndo ao longo de V |
| `terra/` | Terra batida com pedrinhas e tufos de vegetação rasteira | tufos de uns 5 cm |
| `pedra/` | Blocos de pedra aparelhada em fiadas regulares, face granulada, juntas finas | fiadas de 35 a 40 cm |

## Tratamento aplicado

Fonte: mapas de 1k em JPG (`diff`, `nor_gl`, `rough`, `ao`). Nada foi recortado, então as bordas continuam emendando. Todos os assets tinham mapa de oclusão.

**Cor natural** (`calcamento`, `calcada`): saturação reduzida (85% e 70% da original) e ganho até a luminância média pedida. Em `calcada` o verde do musgo nas juntas foi rebaixado para tom de terra; pegava 0,5% dos pixels.

**Neutralizados** (`reboco`, `madeira`, `telhado`, `terra`, `pedra`): a cor virou luminância (Rec. 709 sobre os valores sRGB), com R = G = B. O ganho leva a média ao alvo e, se o desvio passar do teto, o contraste é comprimido em torno da média. O jogo multiplica pela cor final.

**Girado**: só `madeira`. As tábuas vinham na vertical e os quatro mapas foram girados 90° no sentido anti-horário. No normal, os vetores giraram junto: R' = 1 − G e G' = R. Os demais conjuntos estão na orientação da fonte.

| Pasta | Tipo | Média | Desvio | Teto do desvio |
|---|---|---|---|---|
| `calcamento/` | natural | 0,420 | 0,047 | livre |
| `calcada/` | natural | 0,480 | 0,089 | livre |
| `reboco/` | neutralizado | 0,800 | 0,033 | 0,07 |
| `madeira/` | neutralizado, girado | 0,720 | 0,081 | 0,10 |
| `telhado/` | neutralizado | 0,720 | 0,080 | 0,08 (escolha minha) |
| `terra/` | neutralizado | 0,720 | 0,100 | 0,10 |
| `pedra/` | neutralizado | 0,700 | 0,076 | 0,10 (escolha minha) |

Média e desvio são da luminância em sRGB, escala 0 a 1.

## Verificação

Medido nos PNG finais:

| Pasta | Normal, médias R / G / B | Normal × altura, R / G | Emenda, colunas / linhas |
|---|---|---|---|
| `calcamento/` | 0,500 / 0,499 / 0,998 | 0,96 / 0,95 | 0,95 / 1,24 |
| `calcada/` | 0,500 / 0,500 / 0,997 | 0,84 / 0,81 | 1,20 / 1,07 |
| `reboco/` | 0,499 / 0,499 / 0,998 | 0,94 / 0,96 | 1,00 / 1,10 |
| `madeira/` | 0,486 / 0,509 / 0,988 | 0,86 / 0,87 | 1,41 / 0,98 |
| `telhado/` | 0,503 / 0,499 / 1,000 | 0,85 / 0,19 | 0,81 / 1,15 |
| `terra/` | 0,501 / 0,499 / 0,983 | 0,84 / 0,80 | 1,29 / 1,13 |
| `pedra/` | 0,496 / 0,495 / 0,987 | 0,91 / 0,86 | 0,86 / 0,93 |

- **Normal × altura**: coerência entre os canais R e G do normal e a inclinação do mapa de altura da própria fonte. Positivo nos dois quer dizer OpenGL; com o G invertido (DirectX) o segundo número sairia negativo. Em `madeira` a conta foi feita depois do giro, contra a altura girada.
- **Emenda**: diferença média entre a primeira e a última coluna (ou linha) da cor, dividida pela diferença média entre vizinhas. Perto de 1 quer dizer que a borda emenda como qualquer outro ponto da imagem.

## Ressalvas

- `telhado/`: nenhuma das duas fontes tem telhado de chapa com junta em pé (standing seam). O asset é uma chapa pintada gasta com emendas planas. O relevo do normal é quase nulo e o canal G guarda pouco sinal, por isso a coerência de 0,19. Se quiser a junta saliente, ela precisa vir da geometria.
- `pedra/`: pedra aparelhada genérica, não granito identificado. Como a cor foi neutralizada, o tom de granito fica por conta do jogo.
- `terra/`: os tufos da fonte são verdes, não secos. Depois de neutralizados viram manchas mais escuras.
- `terra/` cobre só 1 m. Em áreas grandes a repetição aparece; vale variar a escala ou girar o UV por trecho.

## Acréscimos

- `casca/`: `bark_brown_02` (https://polyhaven.com/a/bark_brown_02), Poly Haven, CC0 1.0. Casca de árvore, 1024×1024, mesmos três mapas. Baixada em 24/12/2026 dos arquivos de 1k em JPEG e regravada em PNG.
- `folhas.png`: pintada por `ferramentas/texturas/folhas.py`. Quatro ramos num atlas 2×2 com transparência: dois de folha larga, um de bétula, um de abeto.
- `tabuletas.png`: pintada por `ferramentas/texturas/tabuletas.py` com a fonte Noto Serif (OFL). Oito tabuletas de loja em russo de 1865.
- `concreto/`: gerada por `ferramentas/texturas/concreto.py`, sem material de terceiros. Concreto gasto com fissuras finas, manchas de umidade e musgo leve na beira delas. Cor natural, 2,0 × 2,0 m, 1024×1024, mesmos três mapas. A cor não leva luz nem sombra: relevo e oclusão ficam só no normal e no orm.
