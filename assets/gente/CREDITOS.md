# Créditos dos personagens (assets/gente)

Tudo o que entrou nos `.glb` é CC0 ou CC-BY. Esta lista é gerada por `ferramentas/gente/creditos.py` a partir do que cada personagem usou de fato: 83 assets, 36 deles CC-BY (exigem a atribuição abaixo), o resto CC0.

A coluna "Licença" vem do índice (JSON do pacote oficial de assets do MakeHuman ou índice do repositório da comunidade). A coluna "No arquivo" é o que está escrito dentro do próprio asset (`.mhclo`, `.mhmat`, `.obj`); muitos assets da comunidade não trazem a licença no arquivo, só na página.

Ficaram de fora, mesmo publicados como CC0 ou CC-BY, os assets cujo arquivo traz o cabeçalho `license AGPL3 (see also http://www.makehuman.org/...)`. É o texto que o exportador antigo MakeClothes gravava por padrão, quase sempre com `author Unknown`, e contradiz a licença da página. Como a regra do projeto é não ter nada AGPL nos assets, o montador (`montar.py`) recusa qualquer asset com essa linha e o pipeline só usa os que não têm a contradição.

As texturas foram recoloridas e reduzidas, e as malhas decimadas e unidas, pelo pipeline em `ferramentas/gente/`. Isso conta como obra derivada: nos itens CC-BY a atribuição ao autor original continua valendo.

## Base

| Item | Autor | Licença | Origem |
|---|---|---|---|
| Malha base humana, alvos de forma (rosto, idade, peso) e pesos do rig "game engine" | MakeHuman Community (Data Collection AB, Joel Palmius, Jonas Hauquier e colaboradores) | CC0 | distribuídos com o MPFB 2, https://github.com/makehumancommunity/mpfb2 |

O cabeçalho de `base.obj` e o campo `license` do arquivo de pesos declaram CC0. Os alvos `.target` não trazem cabeçalho no pacote; valem os termos gerais do projeto ("All core assets are shared under Creative Commons, CC0", http://static.makehumancommunity.org/about/license.html).

Ferramentas (não entram nos arquivos entregues): Blender como módulo `bpy` (GPL), extensão MPFB 2 (GPL-3.0), pygltflib, Pillow e NumPy.

## Assets usados

| Asset | Tipo | Autor | Licença | No arquivo | URL | Usado em |
|---|---|---|---|---|---|---|
| Beard | barba/bigode | WojackOWL | CC-BY | CC-BY | http://www.makehumancommunity.org/node/3658 | operario1, operario3, mercador2, guarda1, marmieladov, razumikhin, lujin |
| elvs_scruffy_beard1 | barba/bigode | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/2611 | operario2, mercador1, velho1, svidrigailov |
| Moustace Light | barba/bigode | WojackOWL | CC-BY | CC-BY | http://www.makehumancommunity.org/node/3654 | velho1 |
| Moustache Thick | barba/bigode | WojackOWL | CC-BY | CC-BY | http://www.makehumancommunity.org/node/3655 | operario1, operario3, mercador1, mercador2, guarda1, svidrigailov, porokh |
| Mutton Chops | barba/bigode | WojackOWL | CC-BY | CC-BY | http://www.makehumancommunity.org/node/3659 | mercador2, guarda1, lujin |
| braid01 | cabelo | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | sonia, aliona |
| elvs_50s_updo | cabelo | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/2001 | mulher2, senhora1, pulkheria |
| elvs_braid_bun | cabelo | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/2177 | mulher1, lizavieta, nastacia, katerina |
| elvs_grump_hair | cabelo | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/2796 | mercador2, estudante2, svidrigailov |
| elvs_reverse_french_braid_bun | cabelo | Elvaerwyn | CC0 | CC-BY | http://www.makehumancommunity.org/node/1337 | dunia |
| short02 | cabelo | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario2, mercador1, velho1, menino1, marmieladov, porokh, mikolka |
| short04 | cabelo | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario1, operario3, estudante1, guarda1, raskolnikov, porfiri, lujin |
| eyelashes01 | cílios | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario1, operario2, operario3, mercador1, mercador2, estudante1, estudante2, guarda1, mulher1, mulher2, senhora1, velho1, menino1, raskolnikov, sonia, porfiri, svidrigailov, marmieladov, aliona, lizavieta, razumikhin, dunia, pulkheria, lujin, nastacia, porokh, katerina, mikolka |
| eyes/blue | olhos | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario2, menino1, sonia, svidrigailov |
| eyes/brown | olhos | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario1, mercador2, estudante1, mulher2, raskolnikov, lizavieta, razumikhin, dunia, pulkheria, katerina |
| eyes/brownlight | olhos | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario3, lujin |
| eyes/green | olhos | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | senhora1 |
| eyes/grey | olhos | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | mercador1, guarda1, mulher1, porfiri, marmieladov, aliona, nastacia |
| eyes/lightblue | olhos | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | estudante2, velho1, porokh, mikolka |
| eyes/low-poly | olhos | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario1, operario2, operario3, mercador1, mercador2, estudante1, estudante2, guarda1, mulher1, mulher2, senhora1, velho1, menino1, raskolnikov, sonia, porfiri, svidrigailov, marmieladov, aliona, lizavieta, razumikhin, dunia, pulkheria, lujin, nastacia, porokh, katerina, mikolka |
| jartur69_middleage_slavic_male_with_genitals_and_beard | pele | jartur69 | CC0 | não declara | http://www.makehumancommunity.org/node/1508 | operario3 |
| middleage_caucasian_female | pele | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | mulher2, senhora1, lizavieta, pulkheria |
| middleage_caucasian_male | pele | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario1, mercador1, guarda1, porfiri, svidrigailov, lujin |
| old_caucasian_female | pele | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | aliona |
| old_caucasian_male | pele | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | mercador2, velho1, marmieladov |
| toigo_light_skin_male_freckles | pele | MargaretToigo | CC0 | não declara | http://www.makehumancommunity.org/node/1137 | porokh |
| young_caucasian_female | pele | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | mulher1, sonia, nastacia, katerina |
| young_caucasian_female2 | pele | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | dunia |
| young_caucasian_male | pele | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario2, estudante1, menino1, razumikhin, mikolka |
| young_caucasian_male2 | pele | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | estudante2, raskolnikov |
| aethelraed_unraed_cloche_hat | roupa | Aethelraed_Unraed | CC0 | CC0 | http://www.makehumancommunity.org/node/582 | sonia |
| Crude gown | roupa | Joel Palmius | CC0 | CC0 | http://www.makehumancommunity.org/node/137 | mulher1, lizavieta |
| Crude Loose Pants | roupa | Joel Palmius | CC0 | CC0 | http://www.makehumancommunity.org/node/27 | operario1, menino1, mikolka |
| Elvs Canadian Airforce Jacket Vintage~Male | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/2501 | porokh |
| Elvs Long Cardigan1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1958 | marmieladov |
| Elvs Male Trench Coat1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1815 | mercador1, estudante1, raskolnikov |
| Elvs Mens Apron1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/2542 | operario3, mikolka |
| Elvs Mens sweater pant set1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/2496 | porfiri |
| elvs_charity_veil1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/2610 | mulher1, lizavieta, nastacia |
| elvs_dirty_lil_maid_bonnet | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1575 | mulher2 |
| elvs_ladies_apron | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1446 | mulher1, nastacia |
| elvs_male_boho_top1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1808 | operario1, operario2, mikolka |
| elvs_male_flat_cap1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1814 | operario1, operario2, mercador1, velho1, menino1 |
| elvs_male_shirt_untucked_bd1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1800 | operario3, mercador1, mercador2, estudante1, mulher1, velho1, raskolnikov, marmieladov, lizavieta, katerina |
| elvs_male_trouser | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1796 | mercador1, estudante1, raskolnikov |
| elvs_ruffle_sleeve_peasant_blouse_1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1256 | nastacia |
| elvs_tophat1 | roupa | Elvaerwyn | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1360 | estudante1, raskolnikov, lujin |
| Hair Bonnet | roupa | WojackOWL | CC-BY | CC-BY | http://www.makehumancommunity.org/node/3640 | pulkheria |
| janexx_old_female_sweater | roupa | janexx | CC-BY | CC0 | http://www.makehumancommunity.org/node/2767 | mulher2 |
| Male Crude Labcoat | roupa | Elvaerwyn | CC0 | CC0 | http://www.makehumancommunity.org/node/1412 | mercador2, velho1, porfiri |
| Medieval Dress (non-historical) | roupa | punkduck | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1379 | senhora1 |
| mindfront_f_dress_09 | roupa | Mindfront | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1424 | sonia, aliona, dunia, pulkheria, katerina |
| mindfront_male_trousers_1 | roupa | Mindfront | CC-BY | CC-BY | http://www.makehumancommunity.org/node/746 | velho1, marmieladov |
| mindfront_male_trousers_2 | roupa | Mindfront | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1497 | operario2, operario3, mercador2 |
| mindfront_shoes_oxford_male | roupa | Mindfront | CC-BY | CC-BY | http://www.makehumancommunity.org/node/620 | estudante2, porfiri, svidrigailov, lujin |
| Mono de nen | roupa | jpujolar | CC0 | CC0 | http://www.makehumancommunity.org/node/2771 | menino1 |
| punkduck_medieval_boots | roupa | punkduck | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1381 | operario1, operario3, velho1, mikolka |
| punkduck_riding_boots | roupa | punkduck | CC-BY | CC-BY | http://www.makehumancommunity.org/node/1566 | operario2, mercador1, mercador2, guarda1, porokh |
| punkduck_winter_coat | roupa | punkduck | CC-BY | CC-BY | http://www.makehumancommunity.org/node/443 | aliona |
| Short Hair B | roupa | WojackOWL | CC-BY | CC-BY | http://www.makehumancommunity.org/node/3677 | razumikhin |
| toigo_ankle_boots_female | roupa | MargaretToigo | CC0 | CC0 | http://www.makehumancommunity.org/node/1738 | mulher1, mulher2, senhora1, sonia, aliona, lizavieta, dunia, pulkheria, nastacia, katerina |
| toigo_ankle_boots_male | roupa | MargaretToigo | CC0 | CC0 | http://www.makehumancommunity.org/node/1743 | estudante1, menino1, raskolnikov, marmieladov, razumikhin |
| toigo_gloves_short | roupa | MargaretToigo | CC0 | CC0 | http://www.makehumancommunity.org/node/1852 | svidrigailov, lujin |
| toigo_long_full_skirt | roupa | MargaretToigo | CC0 | CC0 | http://www.makehumancommunity.org/node/1727 | mulher2, nastacia |
| toigo_male_double-breasted_suit | roupa | MargaretToigo | CC0 | CC0 | http://www.makehumancommunity.org/node/1740 | svidrigailov |
| toigo_male_suit_3 | roupa | MargaretToigo | CC0 | CC0 | http://www.makehumancommunity.org/node/1733 | estudante2 |
| toigo_male_suit_tie_and_jacket | roupa | MargaretToigo | CC0 | CC0 | http://www.makehumancommunity.org/node/1265 | razumikhin |
| toigo_suit_with_dinner_jacket | roupa | MargaretToigo | CC0 | CC0 | http://www.makehumancommunity.org/node/1746 | lujin |
| uniform cap (train driver) | roupa | punkduck | CC-BY | CC-BY | http://www.makehumancommunity.org/node/631 | guarda1 |
| uniform jacket (train driver) | roupa | punkduck | CC-BY | CC-BY | http://www.makehumancommunity.org/node/629 | guarda1 |
| uniform pants (train driver) | roupa | punkduck | CC-BY | CC-BY | http://www.makehumancommunity.org/node/630 | guarda1, porokh |
| eyebrow001 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | senhora1, dunia, pulkheria |
| eyebrow002 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | estudante1, lujin |
| eyebrow003 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | mulher1, sonia, nastacia |
| eyebrow004 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario2 |
| eyebrow005 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | menino1, porfiri, mikolka |
| eyebrow006 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | estudante2, katerina |
| eyebrow007 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | raskolnikov |
| eyebrow008 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | mulher2, aliona |
| eyebrow009 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario1, razumikhin |
| eyebrow010 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | operario3, guarda1, lizavieta, porokh |
| eyebrow011 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | mercador1, svidrigailov |
| eyebrow012 | sobrancelha | makehuman_system | CC0 | não declara | http://www.makehumancommunity.org | mercador2, velho1, marmieladov |

## Atribuição (CC-BY)

- Elvaerwyn: Elvs Canadian Airforce Jacket Vintage~Male, Elvs Long Cardigan1, Elvs Male Trench Coat1, Elvs Mens Apron1, Elvs Mens sweater pant set1, elvs_50s_updo, elvs_braid_bun, elvs_charity_veil1, elvs_dirty_lil_maid_bonnet, elvs_grump_hair, elvs_ladies_apron, elvs_male_boho_top1, elvs_male_flat_cap1, elvs_male_shirt_untucked_bd1, elvs_male_trouser, elvs_ruffle_sleeve_peasant_blouse_1, elvs_scruffy_beard1, elvs_tophat1
- janexx: janexx_old_female_sweater
- Mindfront: mindfront_f_dress_09, mindfront_male_trousers_1, mindfront_male_trousers_2, mindfront_shoes_oxford_male
- punkduck: Medieval Dress (non-historical), punkduck_medieval_boots, punkduck_riding_boots, punkduck_winter_coat, uniform cap (train driver), uniform jacket (train driver), uniform pants (train driver)
- WojackOWL: Beard, Hair Bonnet, Moustace Light, Moustache Thick, Mutton Chops, Short Hair B

Origem: repositório de assets da MakeHuman Community, http://www.makehumancommunity.org (página de cada asset na coluna URL). Licença Creative Commons Atribuição; o índice diz só "CC-BY", sem número de versão. Os assets foram modificados (cor, resolução, malha).
