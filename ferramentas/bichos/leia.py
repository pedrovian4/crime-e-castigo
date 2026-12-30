"""Escreve assets/bichos/LEIA.md com as medidas que conferir.py tirou dos .glb exportados."""
import os

import numpy as np

import ambiente


def v3(p, casas=3):
    return "(" + "; ".join(n(float(x), casas) for x in p) + ")"


def n(x, casas=3):
    if round(x, casas) == 0:
        x = 0.0
    return (("%." + str(casas) + "f") % x).replace(".", ",")


def arvore(ossos):
    filhos = {}
    for o in ossos:
        filhos.setdefault(o["pai"], []).append(o["nome"])
    linhas = []

    def desce(nome, nivel):
        linhas.append("  " * nivel + nome)
        for f in filhos.get(nome, []):
            desce(f, nivel + 1)
    for r in filhos.get(None, []):
        desce(r, 0)
    return "\n".join(linhas)


def tabela_ossos(ossos):
    pos = {o["nome"]: o["pos"] for o in ossos}
    filho = {}
    for o in ossos:
        if o["pai"] and o["pai"] not in filho:
            filho[o["pai"]] = o["nome"]
    principal = {"bacia": "coluna1", "coluna3": "pescoco1", "cabeca": None}
    linhas = ["| osso | pai | origem (x, y, z) | aponta para (+Y local) | até o filho |", "|---|---|---|---|---|"]
    for o in ossos:
        if o["nome"].endswith("_r"):
            continue
        f = principal.get(o["nome"], filho.get(o["nome"]))
        comp = "%s m até `%s`" % (n(float(np.linalg.norm(pos[f] - o["pos"]))), f) if f else "ponta"
        linhas.append("| `%s` | %s | %s | %s | %s |" % (o["nome"], "`%s`" % o["pai"] if o["pai"] else "n/a", v3(o["pos"]), v3(o["eixo_y"], 2), comp))
    return "\n".join(linhas)


def escrever(res):
    a = res[0]
    b = res[1] if len(res) > 1 else None
    H = a["cernelha"]
    L = []
    w = L.append
    w("# Cavalo de praça (izvóztchik, São Petersburgo, 1865)")
    w("")
    w("Cavalo de tiro leve, pequeno e rústico, com esqueleto, três ciclos de animação e arreio russo de varais.")
    w("Os números deste arquivo foram medidos nos `.glb` já exportados por `ferramentas/bichos/conferir.py`,")
    w("que os reabre com pygltflib. Nada aqui vem da cena do Blender.")
    w("")
    w("## Arquivos")
    w("")
    w("| arquivo | uso | tamanho | triângulos (cavalo + arreio + duga) |")
    w("|---|---|---|---|")
    for r, uso in ((a, "perto, até uns 15 m"), (b, "de 15 m em diante")):
        if r:
            w("| `%s` | %s | %s MB | %d + %d + %d = %d |" % (r["arquivo"], uso, n(r["bytes"] / 1e6, 2), r["tris_cavalo"], r["tris_arreio"], r["tris_duga"], r["tris_total"]))
    w("")
    w("A origem de cada coisa e as licenças estão em `CREDITOS.md`. O modelo de base é CC BY 4.0: o crédito é obrigatório,")
    w("e vai repetido no campo `asset.copyright` dos dois arquivos.")
    w("")
    w("## Convenções")
    w("")
    w("- glTF binário, metros, Y para cima. O cavalo olha para **+Z** (osso `cabeca` em z = %s, `bacia` em z = %s)." % (n(a["z_cabeca"]), n(a["z_bacia"])))
    w("- Lado esquerdo do animal em +X. Ossos do lado esquerdo terminam em `_l`, os do direito em `_r`.")
    w("- Cascos em y = 0 (y mínimo da malha: %s m). Origem no chão, debaixo do meio do tronco: a ponta do ombro fica em z = %s e a ponta da nádega em z = %s." % (
        n(a["y_min"], 4), n(a["z_ombro"]), n(a["z_nadega"])))
    w("- Sem extensões glTF, sem câmeras, sem luzes. PBR metallic-roughness, `metallicFactor` 0 em todos os materiais.")
    w("- Uma cena, um nó de topo (`%s`), que é pai dos ossos e das malhas." % a["nos_raiz"][0])
    w("")
    w("## Medidas")
    w("")
    w("Altura na cernelha: **%s m** no de perto%s. A cernelha foi medida no plano médio, em z = %s, logo à frente do alto da escápula. Crina e cauda não entram nas medidas." % (
        n(H), (" e %s m no de longe" % n(b["cernelha"])) if b else "", n(a["cernelha_z"])))
    w("")
    w("| medida | perto (m) | fração da altura | cavalo rústico real de 1,50 m | longe (m) |")
    w("|---|---|---|---|---|")

    def lin(nome, chave, real, f=lambda r, k: r[k]):
        va = f(a, chave)
        vb = f(b, chave) if b else None
        w("| %s | %s | %s | %s | %s |" % (nome, n(va), n(va / H, 2), real, n(vb) if vb is not None else "n/a"))

    lin("altura na cernelha", "cernelha", "1,50 (o Viatka da FAO tem 1,40)")
    lin("altura na garupa", "garupa", "1,00 a 1,015 da altura")
    lin("ponto mais baixo do dorso", "dorso_min", "n/a")
    lin("comprimento do tronco (ponta do ombro à ponta da nádega)", "tronco", "1,04 a 1,07 da altura")
    lin("perímetro torácico (fita atrás do cotovelo)", "perimetro_peito", "1,22 a 1,29 da altura")
    lin("profundidade do peito (atrás do cotovelo)", "peito_prof", "0,47 a 0,49 (estimativa)")
    lin("esterno ao chão", "peito_fundo", "0,51 a 0,53 (estimativa)")
    lin("cabeça, da nuca à ponta do focinho", "cabeca", "0,375 a 0,39 no tipo rústico")
    lin("pescoço, linha de cima da cernelha à nuca", "pescoco_linha", "0,62 a 0,64 (com a cabeça nivelada)")
    lin("cotovelo (articulação)", "cotovelo", "cerca de 0,54 (estimativa)")
    lin("joelho (centro do carpo)", "joelho", "0,28 a 0,31")
    lin("jarrete (centro da articulação)", "jarrete", "n/a")
    lin("ponta do jarrete", "ponta_jarrete", "cerca de 0,37")
    lin("soldra (articulação)", "soldra", "cerca de 0,55 (estimativa)")
    lin("boleto dianteiro (articulação)", "boleto_d", "cerca de 0,10 (estimativa)")
    lin("largura máxima do posterior", "largura_garupa", "0,34 entre as pontas das ancas, que é medida mais estreita")
    lin("canela dianteira, perímetro a meia altura", "canela_d", "0,197 a 0,203 m", lambda r, k: r[k][2])
    lin("canela traseira, perímetro a meia altura", "canela_t", "0,217 a 0,223 m", lambda r, k: r[k][2])
    w("")
    w("Caixa do cavalo com crina e cauda, no de perto: de %s a %s. Ponta das orelhas a %s m." % (v3(a["caixa_cavalo"][0]), v3(a["caixa_cavalo"][1]), n(a["orelhas_y"])))
    w("Volume do corpo: %s m³, uns %d kg a 1 kg por litro. Para comparar: a FAO dá 400 kg ao Viatka de 1,40 m, o que" % (n(a["volume"]), round(a["volume"] * 1000 / 10) * 10))
    w("na mesma proporção seria perto de 490 kg a 1,50 m.")
    w("")
    w("Onde foge do real, e por quê: o modelo de base é um cavalo de sela leve, que foi encolhido e deformado")
    w("para o tipo rústico. Sobrou dele a canela grossa em perímetro (uns 15 a 20 % acima do medido em cavalos")
    w("desse porte), a garupa mais baixa que a cernelha, o boleto alto (quartela comprida) e o peito raso, com")
    w("perímetro torácico uns 5 % abaixo do real. O pescoço saiu curto, 0,53 da altura contra 0,62 a 0,64: foi")
    w("encurtado de propósito, olhando o Viatka fotografado em 1899, e pode ter passado do ponto.")
    w("Os valores reais da tabela vêm de medidas publicadas de Viatka, Konik e de uma base")
    w("morfométrica de várias raças (fontes no fim). As marcadas como estimativa foram lidas de fotografia antiga,")
    w("com erro de uns 3 %.")
    w("")
    w("## Malhas, materiais e texturas")
    w("")
    w("Nós de malha: %s. Os três são filhos do nó `%s` e usam o mesmo esqueleto (um `skin` só)." % (
        ", ".join("`%s`" % x for x in a["nos_malha"]), a["pai_malhas"].get("cavalo")))
    w("")
    for r in (a, b):
        if not r:
            continue
        w("**%s**" % r["arquivo"])
        w("")
        w("| nó | material | triângulos | vértices | influências por vértice (máx.) |")
        w("|---|---|---|---|---|")
        for p in r["primitivas"]:
            w("| `%s` | `%s` | %d | %d | %d |" % (p["no"], p["material"], p["tris"], p["vertices"], p["influencias"]))
        w("")
        w("| material | alfa | face dupla | textura de cor | mapa de normais | rugosidade |")
        w("|---|---|---|---|---|---|")
        for m in r["materiais"]:
            w("| `%s` | %s%s | %s | %s | %s | %s |" % (m["nome"], m["alpha"], (" (corte %s)" % n(m["corte"], 1)) if m["corte"] else "",
                                                  "sim" if m["dupla_face"] else "não", "sim" if m["cor"] else "não", "sim" if m["normal"] else "não",
                                                  "textura (canal G)" if m["orm"] else "fator %s" % n(m["rugosidade"] if m["rugosidade"] is not None else 1.0, 2)))
        w("")
        w("Texturas embutidas: " + "; ".join("`%s` %d x %d" % (im[0], im[1][0], im[1][1]) for im in r["imagens"]) + ".")
        w("")
    w("- `pelagem`: tom claro e neutro (creme acinzentado), com sombreado pintado, focinho, cascos, olhos e")
    w("  extremidades mais escuros. É para multiplicar por uma cor (`base_color` no Bevy). A prévia")
    w("  `fotos/bichos/folha.jpg` mostra o resultado com um baio, (0,46, 0,25, 0,13).")
    w("- `crina` (só no de perto): placas de crina, topete e cauda com alfa em MASK, corte 0,5, dupla face.")
    w("  Tem cor própria (cinza-pardo) e pode ser tingida à parte, mais escura que a pelagem.")
    w("- No de longe a crina e a cauda são sólidas e usam o material `pelagem`: a cor delas está numa faixa")
    w("  reservada do atlas e já vem mais escura. Tingir a pelagem tinge as duas juntas.")
    w("- `arreio`: couro, feltro, madeira e ferro num atlas de 256 x 256. Não é para tingir.")
    w("- As duas metades do corpo usam os mesmos texels (UV espelhada). O mapa de normais do de perto está em")
    w("  espaço tangente e o arquivo traz tangentes.")
    w("- A textura `pelagem_perto_orm` só tem a rugosidade (canal G). O canal de oclusão vai todo em 1 e não está")
    w("  ligado: a sombra das dobras já está pintada na cor.")
    w("- No de perto o corpo é uma superfície fechada (%d bordas abertas) e a pelagem é de face simples." % a["bordas_abertas"])
    w("")
    w("## Esqueleto")
    w("")
    w("%d ossos, os mesmos nomes e a mesma hierarquia nos dois arquivos%s." % (
        len(a["juntas"]), (" (conferido; maior diferença de posição de repouso: %s m)" % n(a["mesmo_esqueleto"][1], 6)) if a.get("mesmo_esqueleto") and a["mesmo_esqueleto"][0] else ""))
    w("")
    w("```")
    w(arvore(a["ossos"]))
    w("```")
    w("")
    w("Posição de repouso de cada osso do lado esquerdo e do eixo (os `_r` são o espelho em x). A coluna")
    w("\"aponta para\" é a direção do +Y local no mundo, isto é, para onde o osso aponta no repouso.")
    w("")
    w(tabela_ossos(a["ossos"]))
    w("")
    w("O que cada osso é:")
    w("")
    w("- `raiz`: no chão, na origem. Nenhum clipe mexe nela.")
    w("- `bacia`: garupa e lombo. É pai das coxas, da cauda e da coluna. Os clipes sobem e descem o tronco")
    w("  por ela (única translação animada).")
    w("- `coluna1` a `coluna3`: lombo, dorso, cernelha. `coluna3` é pai das escápulas e do pescoço.")
    w("- `pescoco1` a `pescoco3`, `cabeca` (gira na articulação com o pescoço, logo atrás da nuca), `orelha_l`, `orelha_r`.")
    w("- `cauda1` a `cauda3`: o sabugo. Os fios compridos acompanham `cauda3`.")
    w("- Perna dianteira: `escapula` (do alto da espádua ao ombro), `braco` (úmero, do ombro ao cotovelo),")
    w("  `antebraco` (do cotovelo ao joelho), `canela_d` (do joelho ao boleto), `quartela_d` (do boleto à coroa),")
    w("  `casco_d` (da coroa à pinça).")
    w("- Perna traseira: `coxa` (fêmur, da anca à soldra), `perna` (tíbia, da soldra ao jarrete), `canela_t`")
    w("  (do jarrete ao boleto), `quartela_t`, `casco_t`.")
    w("")
    w("### Para animar")
    w("")
    w("- Em todos os ossos menos as orelhas, o **X local é o X do mundo** (desvio máximo medido: %s) e o Y local" % n(a["eixo_x_desvio"], 6))
    w("  corre ao longo do osso. Girar em torno do X local dobra a junta no plano sagital, sem abrir a perna para o lado.")
    w("- A rotação de um canal glTF substitui a de repouso. Para girar um osso de `t` radianos a partir do repouso:")
    w("  `rotacao = rotacao_de_repouso * Quat::from_rotation_x(t)`.")
    sx = a["sentido_x"]
    w("- Sentido: **t positivo leva a ponta do osso para trás (-Z) se ele aponta para baixo, e para baixo se ele aponta")
    w("  para a frente**. Conferido no arquivo: +0,1 rad em `antebraco_l` desloca o joelho em %s m; em `pescoco1`" % v3(sx["antebraco_l"][1]))
    w("  desloca `pescoco2` em %s m." % v3(sx["pescoco1"][1]))
    w("")
    w("| junta (osso que gira) | t positivo | t negativo |")
    w("|---|---|---|")
    w("| espádua (`escapula`) | ombro para trás | ombro para a frente (protração) |")
    w("| ombro (`braco`) | cotovelo para trás | cotovelo para a frente |")
    w("| cotovelo (`antebraco`) | estende | **flexiona** (antebraço para a frente) |")
    w("| joelho (`canela_d`) | **flexiona** (canela dobra para trás) | não use: o joelho não dobra para a frente |")
    w("| boleto (`quartela_d`, `quartela_t`) | flexiona (quartela dobra para trás) | afunda sob o peso |")
    w("| casco (`casco_d`, `casco_t`) | talão sobe, pinça para baixo | pinça sobe |")
    w("| anca (`coxa`) | soldra para trás (perna empurra) | soldra para a frente |")
    w("| soldra (`perna`) | **flexiona** (jarrete sobe para trás) | estende |")
    w("| jarrete (`canela_t`) | estende | **flexiona** (canela vem para a frente) |")
    w("| pescoço (`pescoco1` a `3`) | desce | sobe |")
    w("| cabeça (`cabeca`) | focinho para trás (encapota) | focinho para a frente |")
    w("| cauda (`cauda1` a `3`) | levanta para trás | cola na garupa |")
    w("| coluna, `bacia` | a frente desce | a frente sobe |")
    w("")
    w("- Soldra e jarrete dobram juntos no cavalo (aparelho recíproco): quando a `perna` gira +t, a `canela_t`")
    w("  gira cerca de -t. Os clipes fazem exatamente isso.")
    w("- No apoio o joelho fica reto. Quem encurta a perna dianteira é o cotovelo.")
    w("- Para balançar a cauda de lado, gire `cauda1` a `cauda3` em torno do Z local.")
    w("- As orelhas apontam para cima e para a frente, um pouco abertas. Girar `orelha_l` de t negativo em torno do X local")
    w("  a deita para trás (conferido: -0,3 rad leva a ponta, a 12 cm, em %s m)." % v3(a["orelha_tras"]))
    w("")
    w("## Clipes de animação")
    w("")
    w("Os dois arquivos trazem os mesmos três clipes. São laços: a última chave repete a primeira. A raiz não")
    w("se desloca em nenhum deles; o tronco sobe e desce por uma translação de `bacia`. Amostrados a 30 quadros por segundo.")
    w("")
    w("| clipe | duração | metros por ciclo | velocidade em tempo normal | o que é |")
    w("|---|---|---|---|---|")
    desc = {"andar": "passo, quatro tempos", "trote": "trote, diagonais juntas", "parado": "respira, descansa a traseira direita na pinça, mexe as orelhas, abana a cauda"}
    for nome in ("andar", "trote", "parado"):
        c = a["clipes"].get(nome)
        if not c:
            continue
        m = float(np.mean([-k["vel"] * c["duracao"] for k in c["cascos"].values()]))
        if nome == "parado":
            w("| `%s` | %s s | 0 | 0 | %s |" % (nome, n(c["duracao"], 2), desc[nome]))
        else:
            w("| `%s` | %s s | **%s m** | %s m/s | %s |" % (nome, n(c["duracao"], 2), n(m, 2), n(m / c["duracao"], 2), desc[nome]))
    w("")
    w("Para os cascos não patinarem, toque o clipe na velocidade `v / (metros por ciclo / duração)`, com `v` a")
    w("velocidade do cavalo no chão. O trote serve bem de 2,8 a 3,6 m/s e o passo de 1,0 a 1,7 m/s. Fora disso a")
    w("cadência fica falsa.")
    w("")
    w("Medido nos clipes exportados (ponta de cada casco seguida ao longo do ciclo, 120 amostras):")
    w("")
    w("| clipe | casco | pousa em (fração do ciclo) | fração do ciclo com a pinça no chão | velocidade média no apoio (m/s) | deslize no apoio (mm) | ponto mais baixo (mm) | ponto mais alto (mm) |")
    w("|---|---|---|---|---|---|---|---|")
    nomes = {"casco_t_l": "traseiro esquerdo", "casco_d_l": "dianteiro esquerdo", "casco_t_r": "traseiro direito", "casco_d_r": "dianteiro direito"}
    for nome in ("andar", "trote"):
        c = a["clipes"].get(nome)
        if not c:
            continue
        for k in ("casco_t_l", "casco_d_l", "casco_t_r", "casco_d_r"):
            q = c["cascos"][k]
            po = q["pouso"]
            if po is not None and po > 0.97:
                po -= 1.0          # pousa um nada antes do começo do ciclo
            w("| `%s` | %s | %s | %s | %s | %s | %s | %s |" % (nome, nomes[k], n(po, 2) if po is not None else "n/a", n(q["apoio"], 2),
                                                          n(-q["vel"], 2), n(q["deslize"] * 1000, 0), n(q["y_min"] * 1000, 1), n(q["y_max"] * 1000, 0)))
    w("")
    def deslizes(nome):
        d = [q["deslize"] * 1000 for q in a["clipes"][nome]["cascos"].values()]
        return "%d a %d mm" % (round(min(d)), round(max(d)))

    w("\"No chão\" quer dizer a pinça a menos de 4 mm do chão. O casco pousa com o talão um instante antes, por isso a fração")
    w("medida na pinça fica um pouco abaixo da que o clipe usa para o apoio inteiro (0,62 no passo e 0,40 no trote).")
    w("O deslize é o quanto a pinça sai, no chão, da reta de velocidade constante: %s no passo, %s no trote." % (deslizes("andar"), deslizes("trote")))
    w("Vem quase todo da saída, quando o casco roda sobre a pinça.")
    w("No trote cada diagonal fica no chão menos de metade do ciclo, e há um instante sem casco nenhum apoiado.")
    sd = lambda nome, onde: n(a["clipes"][nome]["dorso"][onde]["sobe_desce"] * 1000, 0)
    w("A cernelha sobe e desce %s mm no passo (em cavalos medidos, 27 a 36 mm) e %s mm no trote; a garupa, %s e %s mm." % (
        sd("andar", "cernelha"), sd("trote", "cernelha"), sd("andar", "garupa"), sd("trote", "garupa")))
    w("Os clipes são feitos por conta (cinemática no plano sagital), não por captura: não há balanço lateral do tronco nem torção da coluna.")
    w("")
    w("## Arreio")
    w("")
    w("Arreio russo de um cavalo, de varais. Vem em dois nós separados, cada um com o material `arreio` e preso ao mesmo esqueleto:")
    w("")
    w("- `arreio`: coalheira (khomut), selote com barrigueira (sedelka e cilha) e cabeçada com testeira, focinheira,")
    w("  cisgola e as argolas do freio. A coalheira e o selote acompanham a pele (mesmos pesos dela); a cabeçada é")
    w("  rígida com `cabeca`.")
    w("- `duga`: o arco de madeira, rígido com `coluna3`.")
    w("")
    w("Para esconder, basta tornar invisível o nó pelo nome. Sem os dois, o cavalo está completo e nu.")
    ar = a.get("arreio", {})
    if "pe_duga_l" in ar:
        w("")
        w("Pontos para atrelar o drójki (repouso, no de perto):")
        w("")
        w("- pés da duga, onde chegam as pontas dos varais: %s e %s;" % (v3(ar["pe_duga_l"]), v3(ar["pe_duga_r"])))
        w("- alto da duga, face de cima: %s; a duga ocupa de %s a %s;" % (v3(ar["alto_duga"]), v3(ar["caixa_duga"][0]), v3(ar["caixa_duga"][1])))
        if "argola_freio_l" in ar:
            w("- argola do freio esquerda, de onde sai a rédea: %s (a direita é o espelho);" % v3(ar["argola_freio_l"]))
        if "argola_selote_l" in ar:
            w("- argola do selote esquerda, por onde a rédea passa: %s." % v3(ar["argola_selote_l"]))
    w("")
    w("Ficou de fora: retranca (chleia), rédeas, tirantes entre a coalheira e os varais (gúji), sino. Os varais são do carro.")
    w("")
    w("## Limitações conhecidas")
    w("")
    w("- A crina é de placas e, de muito perto, parece franja penteada. A 3 m ou mais passa.")
    w("- A coalheira é um rolo liso, sem as hastes de madeira (kleschi) nem a correia que a fecha embaixo.")
    w("- As correias da cabeçada são fitas simples, sem fivelas, e não há embocadura dentro da boca.")
    w("- O olho é pintado na pelagem (globo escuro e liso), não uma peça à parte.")
    w("- O de longe tem cabeça e pernas angulosas: é para 15 m ou mais.")
    w("- A respiração do clipe `parado` é quase invisível: não há osso de costela, só um leve sobe-desce do tronco.")
    w("- Não foi testado dentro do Bevy. O que está conferido é o conteúdo dos arquivos e o que o Blender mostra ao reabri-los.")
    w("")
    w("## Como refazer")
    w("")
    w("`ferramentas/bichos/tudo.sh` refaz os dois `.glb`, este arquivo e as prévias em `fotos/bichos/`. Leva uns seis")
    w("minutos num notebook. Precisa do ambiente `dados-gente/venv` e do modelo de base, que não vai no repositório, em")
    w("`dados-bichos/baixados/skfb-dinoreplicas-horse/e4ebd72418bb4256b04d0adca6324cdd.glb` (endereço e SHA-256 em `CREDITOS.md`).")
    w("O arquivo baixado é só lido, com pygltflib, e o montador o recusa se a licença gravada nele não for CC BY 4.0.")
    w("")
    w("| script | o que faz |")
    w("|---|---|")
    w("| `base.py` | lê o modelo de base, remalha, deforma as proporções, guarda o campo de distância |")
    w("| `anatomia.py`, `esqueleto.py` | marcos anatômicos, ossos e pesos |")
    w("| `malhas.py`, `assar.py`, `pintura.py` | redução, UV, texturas |")
    w("| `pelos.py`, `arreio.py` | crina e cauda; coalheira, selote, cabeçada e duga |")
    w("| `animar.py` | os três clipes |")
    w("| `montar.py` | junta tudo e exporta um `.glb` (`perto` ou `longe`) |")
    w("| `conferir.py`, `leia.py` | reabrem os `.glb`, conferem a especificação e escrevem este arquivo |")
    w("| `previas.py`, `pose_teste.py`, `folha_ciclo.py` | fotos em `fotos/bichos/`, tiradas dos `.glb` |")
    w("| `mede_base.py`, `previa_base.py` | medidas e prévia em barro da forma, para afinar as proporções |")
    w("")
    w("## Fontes das medidas reais")
    w("")
    w("- Viatka: FAO, *Animal genetic resources of the USSR*, https://www.fao.org/4/ah759e/AH759E13.htm")
    w("- Konik: Komosa e Frąckowiak, 2007, https://asp.zut.edu.pl/pdf/asp-2007-6-4-260.pdf (escalado de 1,353 m para 1,50 m)")
    w("- Várias raças: Brooks et al., 2010, dados brutos em https://raw.githubusercontent.com/srvanderplas/stat-computing-r-python/main/data/bonus_horse_morphometric_dataset/Brooks%20Sutter%20Horse%20Morphometrics.txt (médias dos 384 adultos de 1,45 a 1,55 m)")
    w("- Andaduras: Gmel et al., 2024, https://dspace.library.uu.nl/handle/1874/437868 ; Rhodin et al., 2022, https://pmc.ncbi.nlm.nih.gov/articles/PMC9657284/")
    w("")
    destino = os.path.join(ambiente.SAIDA, "LEIA.md")
    with open(destino, "w") as f:
        f.write("\n".join(L))
    print("escrito", destino)
