# Créditos do cavalo (assets/bichos)

Um único asset de terceiros entrou nos `.glb`, e ele é CC BY 4.0: **o crédito abaixo é obrigatório** onde o jogo listar créditos. Todo o resto foi gerado pelos scripts de `ferramentas/bichos/`.

## Modelo de base

| Item | Autor | Licença | Origem |
|---|---|---|---|
| "Horse" (na página: "FREE Horse 3D model") | DinoReplicas, https://sketchfab.com/DinoReplicas | CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ | https://sketchfab.com/3d-models/free-horse-3d-model-e4ebd72418bb4256b04d0adca6324cdd |

Linha de crédito sugerida:

> Cavalo baseado em "Horse", de DinoReplicas (https://sketchfab.com/3d-models/free-horse-3d-model-e4ebd72418bb4256b04d0adca6324cdd), licença CC BY 4.0, modificado.

A mesma informação vai gravada, em inglês, no campo `asset.copyright` dos dois `.glb`.

### De onde veio o arquivo

- O Sketchfab exige login para baixar. O arquivo usado veio do espelho Objaverse 1.0, com download direto:
  https://huggingface.co/datasets/allenai/objaverse/resolve/main/glbs/000-057/e4ebd72418bb4256b04d0adca6324cdd.glb
- SHA-256: `75ffd9c7a76d875868182fb01d0307141a80b4d0502a7c10ca1f2a8b5a1c6e69` (1.351.956 bytes), baixado em 25/12/2026.
- É a conversão automática do Sketchfab para glTF, não o arquivo original que o autor enviou.

### Conferência da licença

- Na página: a API pública do Sketchfab (`api.sketchfab.com/v3/models/<uid>`) devolve `license.label = "CC Attribution"`. A página HTML não foi aberta.
- Dentro do arquivo: `asset.extras.license = "CC-BY-4.0 (http://creativecommons.org/licenses/by/4.0/)"`, com `author = "DinoReplicas (https://sketchfab.com/DinoReplicas)"`.
- As duas batem. O montador (`ferramentas/bichos/base.py`) recusa o arquivo se o campo de dentro não disser CC-BY-4.0.
- O que não dá para conferir: que quem publicou é o autor da escultura. Vale a declaração dele na página.

### O que foi usado e o que mudou

Usadas só as posições e os triângulos de três peças: corpo, cascos e córneas. Ficaram de fora dentes, gengivas, íris, o logotipo, as UVs e os materiais do original (ele não tem texturas nem esqueleto).

Mudanças, todas feitas por script: remalha por voxels numa superfície só; redução a 0,80 do tamanho (a cernelha do original fica a 1,87 nas unidades do arquivo, a do cavalo entregue a 1,49 m); deformação de proporções (canelas mais curtas, tronco mais comprido e fundo, dorso menos selado, pescoço mais curto, grosso e baixo, cabeça mais comprida); a cauda esculpida foi cortada e trocada por um sabugo; orelhas engrossadas; solas aplainadas; redução para 8,8 mil e 1,8 mil triângulos; UV nova. É obra derivada, e a atribuição continua valendo.

## Feito neste projeto

Sem material de terceiros: textura da pelagem, mapa de normais e de rugosidade (pintura procedural sobre a forma), crina, topete e cauda com sua textura de fios, esqueleto e pesos, os clipes `andar`, `trote` e `parado` (cinemática escrita em `ferramentas/bichos/animar.py`), arreio e duga com seu atlas.

## Consultado, mas não incorporado

Nada disto está nos `.glb`. Serviu de referência visual ou de medida.

| Item | Autor | Licença | Origem | Uso |
|---|---|---|---|---|
| Fotografia de izvóztchik em drójki ("Vanka"), Moscou, 1858 | Кравери | domínio público | Wikimedia Commons, ver `dados-bichos/referencias/arreio-vanka-1858/ORIGEM.txt` | conjunto de cavalo, arreio e carro |
| "Jonge koetsier met paard en wagen bij een huis in Moskou", RP-F-F01048-K | Rijksmuseum | CC0 | Wikimedia Commons, ver `dados-bichos/referencias/arreio-cocheiro-moscou/ORIGEM.txt` | porte do cavalo, altura da duga |
| "Russischer Bauer mit Heuwagen", 1859 | Nikolai Svertchkov | domínio público | https://commons.wikimedia.org/wiki/File:Nikolai_Egorowitsch_Sverchkow_Russischer_Bauer_mit_Heuwagen_1859.jpg | coalheira e duga |
| "Vyatka Gelding 1899" | autor desconhecido | domínio público | https://commons.wikimedia.org/wiki/File:Vyatka_Gelding_1899.jpg | tipo do cavalo |
| "Animal Locomotion", cavalo Eagle ao passo e ao trote | Eadweard Muybridge | domínio público | Wikimedia Commons, ver `dados-bichos/referencias/muybridge-passo-eagle/` e `muybridge-trote-eagle/` | andaduras |
| Medidas do Viatka | FAO, *Animal genetic resources of the USSR* | texto consultado | https://www.fao.org/4/ah759e/AH759E13.htm | proporções |
| Medidas do Konik | Komosa e Frąckowiak, 2007 | texto consultado | https://asp.zut.edu.pl/pdf/asp-2007-6-4-260.pdf | proporções |
| Parâmetros de passo e trote | Gmel et al., 2024; Rhodin et al., 2022 | texto consultado | https://dspace.library.uu.nl/handle/1874/437868 ; https://pmc.ncbi.nlm.nih.gov/articles/PMC9657284/ | passada, duração, fração de apoio |

As demais imagens de referência estão em `dados-bichos/referencias/`, cada uma em sua pasta com um `ORIGEM.txt`. Quatro delas são CC BY-SA (`arreio-jarmark-duga`, `cabeca-perfil`, `diagrama-esqueleto`, `frente-cavalo-labor`) e uma é CC BY 3.0 (`diagrama-pontos-foto`). Foram só olhadas: nenhum pixel delas entrou em textura ou malha.

## Candidatos baixados e não usados

| Item | Autor | Licença | Origem | Por que não |
|---|---|---|---|---|
| "Rigged Horse" | Lyndon Daniels (esqueleto de ChadM) | CC0 na página; nada dentro do arquivo | OpenGameArt, ver `dados-bichos/baixados/oga-rigged-horse/ORIGEM.txt` | cavalo de tração pesada, tipo errado para um cavalo de praça |
| "Draft horse" | Bluemesh | CC BY 4.0 | Sketchfab via Objaverse, ver `dados-bichos/baixados/skfb-bluemesh-draft-horse/ORIGEM.txt` | também de tração pesada, e o autor avisa na página que a escultura não está terminada |

Descartados sem baixar, por licença: o cavalo do 0 A.D. e "Mossy Horse Statue" (CC BY-SA), `Horse.glb` dos exemplos do three.js (licença que não é CC0 nem CC BY).

## Ferramentas

Não entram nos arquivos entregues: Blender como módulo `bpy` (GPL), pygltflib, Pillow e NumPy.

# Créditos do cão (`cao.glb`, `cao_longe.glb`)

| Item | Autor | Licença | Origem |
|---|---|---|---|
| "Dog Base Mesh" | Vert_x | CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ | https://sketchfab.com/3d-models/dog-base-mesh-b051a00e731b4e8fbfebde9893ae97a6 |

Linha de crédito, **obrigatória** onde o jogo listar créditos:

> Cão baseado em "Dog Base Mesh", de Vert_x (https://sketchfab.com/3d-models/dog-base-mesh-b051a00e731b4e8fbfebde9893ae97a6), licença CC BY 4.0, modificado.

A mesma informação vai em inglês no `asset.copyright` dos dois arquivos. A licença está escrita dentro do arquivo de origem (`asset.extras.license`), e o resultado de busca da página do Sketchfab também a dá como Creative Commons Attribution, em 30/12/2026. O montador recusa a base se o arquivo não disser CC-BY-4.0.

Usadas só as posições e os triângulos. Mudou, por script (`ferramentas/bichos/ficha_cao.py`): remalha, focinho, crânio, tronco e barriga, olhos, nariz e boca esculpidos, UV, texturas, pelo em cascas e tufos, orelhas em pé, esqueleto, pesos e os clipes `andar`, `trote`, `galope`, `parado`, `sentado`, `cheirar`, `cocar`, `deitado` e `sacudir`.

Para refazer, da raiz do projeto: `dados-gente/venv/bin/python -I ferramentas/bichos/fazer.py cao perto` e depois `cao longe`. O resultado se confere com `ferramentas/bichos/patas.py assets/bichos/cao.glb`, que falha se alguma pata apoiada escorregar mais de 1 cm.
