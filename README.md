<div align="center">

# Crime e Castigo

**O romance de Dostoiévski em jogo: mundo aberto em primeira pessoa na São Petersburgo de 1865.**

[![Rust](https://img.shields.io/badge/Rust-2024-b7410e?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Bevy](https://img.shields.io/badge/Bevy-0.20-3a3a3a)](https://bevyengine.org)
[![Código: MIT](https://img.shields.io/badge/c%C3%B3digo-MIT-2f6f4e)](LICENSE)
[![Mapa: OpenStreetMap](https://img.shields.io/badge/mapa-OpenStreetMap-7ebc6f?logo=openstreetmap&logoColor=white)](https://www.openstreetmap.org/copyright)

<img src=".github/imagens/siennaia.jpg" alt="Praça Siénnaia no fim da tarde, com cavalo de praça, guarda e pedestres" width="100%">

</div>

Você é Raskólnikov. Tem nove copeques, o relógio do pai e uma ideia ruim na cabeça. Está calor, a cidade fede a cal, e a casa da velha agiota fica à beira do canal.

- **A cidade é a de verdade.** Ruas, canais e quarteirões saem do OpenStreetMap, com 38 lugares do romance no mapa.
- **A história tem cinco fins.** São onze missões, mais as secundárias, até a confissão, a fuga, a prisão, o suicídio ou o colapso.
- **O tempo não se repete.** Um modelo caótico da atmosfera decide quando abafa, chove ou venta, e isso mexe na rua, na multidão e no seu corpo.
- **A rua repara em você.** Furto e agressão têm testemunha. Quem vê grita, e o guarda de ronda vem tirar satisfação.
- **Tudo tem preço.** Comer, beber, penhorar, pedir emprestado, dormir. A fome e a consciência cobram depois.

| | |
|:---:|:---:|
| <img src=".github/imagens/canal.jpg" alt="Canal de Iecaterina de dia"><br>O canal de Iecaterina | <img src=".github/imagens/tempestade.jpg" alt="Tempestade na praça Siénnaia"><br>Tempestade na Siénnaia |
| <img src=".github/imagens/coche.jpg" alt="Coche de praça puxado por cavalo"><br>Coche de praça | <img src=".github/imagens/delegacia.jpg" alt="Porfíri Pietróvitch na porta da delegacia"><br>Porfíri espera na delegacia |

> O projeto está em desenvolvimento. Jogo, código e comentários são em português.

## Jogar

Precisa do [Rust](https://rustup.rs) estável e recente. No Linux, também dos [pacotes de sistema do Bevy](https://github.com/bevyengine/bevy/blob/latest/docs/linux_dependencies.md) (ALSA, udev e Wayland ou X11).

```bash
git clone https://github.com/pedrovian4/crime-e-castigo.git
cd crime-e-castigo
./jogar
```

A primeira compilação demora alguns minutos. O `./jogar` é um script de shell; onde não houver um, use `cargo run --release`. O desenvolvimento e os testes são feitos no Linux.

```bash
./jogar --hora noite            # tarde, noite, manha, dia ou 0 a 24
./jogar --em siennaia           # começa em outro lugar do mapa
./jogar --clima tempestade      # abafado, limpo, nublado, garoa, chuva, tempestade, neblina, ventania
./jogar --semente 1865          # repete o mesmo verão
./jogar --capitulo crime        # abre a história num evento, com o que vem antes já feito
./jogar --sem-oclusao           # ganha alguns FPS em placa fraca
./jogar --ajuda                 # todas as opções
```

### Controles

O jogo aceita teclado e qualquer controle que o sistema reconheça. As dicas na tela seguem o último aparelho usado.

| Ação | Teclado | Controle |
|---|---|---|
| Andar / olhar | WASD / mouse | Analógicos |
| Correr | Shift | LB ou L3 |
| Interagir, falar, pegar, comprar | E | A |
| Furtar, bater a carteira | Q | X |
| Usar o que está na mão | Botão esquerdo | RT |
| Atirar o que está na mão | Botão direito | RB |
| Guardar no bolso / tirar | R | Direcional para baixo |
| Empurrar | F | B |
| Escolher resposta | 1 a 7, ou setas e E | Direcional e A |
| Deixar a conversa | Tab | B |
| Mapa de papel | M | Select |
| Escolher destino no mapa | N / B | Direcional para os lados |
| Adiantar duas horas | T | Direcional para cima |
| Pausar e soltar o mouse | Esc | Start |

## Como se vive na cidade

**Mãos e bolsos.** Dá para comprar ou furtar nas bancas da Siénnaia, apanhar pedra, garrafa e moeda da sarjeta e guardar até quatro peças. A garrafa atirada quebra. A pedra espanta gente, cachorro e pombo. O pão jogado no chão chama o cachorro, que passa a seguir você.

**Conversa.** Qualquer um na rua responde. A pessoa aponta o caminho, conta um boato, vende, recebe esmola, empresta uns copeques ou se ofende.

<img src=".github/imagens/mapa.jpg" alt="Mapa de papel de São Petersburgo aberto no jogo" align="right" width="46%">

**Coche de praça.** Abra o mapa, marque um destino e fale com um cocheiro. Ele cobra pela distância e leva você pelas ruas, sentado atrás dele. Dá para saltar no meio do caminho ou cochilar até chegar.

**O tempo.** O calor se acumula nos dias parados, a frente chega do mar, chove, a rua seca e tudo recomeça sem hora marcada. Por baixo está o modelo de Lorenz de 1984, em `src/atmosfera/clima.rs`. Raskólnikov cansa no calor e se encharca na chuva.

<br clear="both">

## Por dentro

```
src/
├── mundo/        o mapa, as malhas, os prédios, os monumentos e as lojas
├── atmosfera/    sol, céu, hora, tempo, chuva e fumaça
├── povo/         multidão, elenco do romance, corpos com esqueleto, cavalos e bichos
├── jogo/         jogador, mãos, conversa, sobrevivência e o motor da história
├── interface/    controles, tela, mapa de papel e som
├── config.rs     opções da linha de comando
└── medicao.rs    medição de FPS e fotos automáticas
assets/
├── eventos.ron   a história inteira, em texto
├── falas.ron     o que a gente da rua diz
└── ...           mapa, modelos, texturas, shaders, música e sons
ferramentas/      scripts que geram mapa, texturas, sons, gente e cavalos
```

A história e as falas são arquivos de texto: mude `assets/eventos.ron`, abra o jogo de novo e pronto, sem recompilar. O começo do arquivo explica o formato.

```bash
cargo test                      # a história, o mapa, o tempo e a multidão têm testes
cargo run --features dev        # recompila mais rápido durante o desenvolvimento
./jogar --bench                 # percorre um trajeto sozinho e imprime o FPS
./jogar --lugares               # fotografa os lugares do romance em ./fotos
```

Os recursos prontos já estão no repositório. Só rode `ferramentas/` se quiser refazê-los; o pipeline de personagens (`ferramentas/gente/tudo.sh`) baixa uns 5 GB.

## Contribuir

Issues e pull requests são bem-vindos. Rode `cargo test` antes de enviar. Se trouxer um recurso de terceiros, registre autor, licença e endereço no `CREDITOS.md` da pasta dele.

## Licenças e créditos

O **código** é [MIT](LICENSE). Os **recursos de terceiros** em `assets/` mantêm a licença de origem, e quem redistribuir o jogo precisa levar os créditos junto:

| Recurso | Origem | Licença |
|---|---|---|
| Mapa | © colaboradores do [OpenStreetMap](https://www.openstreetmap.org/copyright) | ODbL |
| Gente | MakeHuman/MPFB e comunidade | CC0 e CC BY, [créditos](assets/gente/CREDITOS.md) |
| Cavalo | baseado em ["Horse"](https://sketchfab.com/3d-models/free-horse-3d-model-e4ebd72418bb4256b04d0adca6324cdd), de DinoReplicas, modificado | CC BY 4.0, [créditos](assets/bichos/CREDITOS.md) |
| Texturas | Poly Haven | CC0, [créditos](assets/texturas/CREDITOS.md) |
| Músicas gravadas | Wikimedia Commons e Internet Archive | domínio público e CC BY-SA, [créditos](assets/musica/achadas/CREDITOS.md) |
| Sons gravados | Beeld en Geluid, LibriVox e outros | domínio público, CC0 e CC BY-SA 3.0, [créditos](assets/som/real/CREDITOS.md) |
| Fonte | Noto Serif | [OFL](assets/fontes/LICENSE-NotoSerif.txt) |

As demais músicas e sons são sintetizados por `ferramentas/sons/`.

Baseado no romance de Fiódor Dostoiévski, de 1866, em domínio público. Os textos do jogo são adaptações próprias; nenhuma tradução publicada acompanha o repositório.
