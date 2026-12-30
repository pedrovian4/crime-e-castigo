"""Gera chuva.ogg, chuva_forte.ogg, trovao1.ogg, trovao2.ogg, trovao3.ogg e ventania.ogg.

Uso: python -I clima_gera.py <dir_trabalho> <dir_saida> [nome ...]     (sem nomes = todos)

<dir_trabalho> é o diretório usado por clima_baixa.py (lê <dir_trabalho>/baixado/<apelido>/a.<ext>).
Os pontos de corte e filtros abaixo são o registro do que foi feito com cada gravação; as fontes e licenças
estão em assets/som/real/CREDITOS.md.

Para refazer do zero (os brutos não ficam no projeto; o sufixo @bytes baixa só o começo de gravações longas):
  python -I clima_baixa.py /tmp/ec-clima-sons commons \
      "regen_straat=File:Het kletteren van regen op straat - SoundCloud - Beeld en Geluid.ogg" \
      "storm_bolts=File:Storm thunderbolts.ogg" \
      "hot4=File:Thunderstorm after hot summer day 17 minutes 04 of 04.ogg" \
      "gieren=File:Het gieren van de wind - SoundCloud - Beeld en Geluid.ogg@12000000" \
      "ijzige=File:IJzige wind - SoundCloud - Beeld en Geluid.ogg@9000000"
  python -I clima_gera.py /tmp/ec-clima-sons <pasta dos sons>
  python -I clima_verifica.py <pasta dos sons>
O servidor de arquivos do Wikimedia recusa (HTTP 429) quem baixa muita coisa em poucos minutos: depois de uns
100 MB foi preciso esperar uns 20 min.

Convenção de nível (a mesma dos outros sons da pasta): laços com RMS de -20 dBFS; sons avulsos com pico de
-3 dBFS. A exceção é o trovão distante, com pico de -6 dBFS: é um ribombo sustentado, e com pico de -3 soaria mais
forte que os outros dois. Assim os três ficam com volume percebido parecido (cerca de -23 LUFS).
"""
import sys, os, numpy as np
sys.dont_write_bytecode = True      # não deixa __pycache__ no projeto
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from clima_comum import *
from comum import decodifica, grava_laco_circular

TRAB = SAIDA = None


def fonte(apelido, af=None):
    return le_baixado(acha(TRAB, apelido), af=af)


def grava_laco(y, nome, alvo=-20.0, teto=-3.0):
    """y já é circular (fim emenda no começo). Normaliza, escolhe o ponto de emenda mais calmo e confere o RMS final."""
    y = y - np.mean(y)
    y = norm_rms(y, alvo, teto=teto)
    dest = os.path.join(SAIDA, nome + '.ogg')
    est, salto, rot = grava_laco_circular(y, dest)
    r = rms_db(decodifica(dest))
    if abs(r - alvo) > 0.3:                    # o Vorbis mexe um pouco no nível: corrige uma vez
        y = y*10**((alvo - r)/20)
        est, salto, rot = grava_laco_circular(y, dest)
    print(f'{nome}: laço de {len(y)/SR:.2f} s, emenda girada para {rot/SR:.2f} s do recorte, estalo/máx interno {est:.2f}, salto {salto:.4f}')


def grava_avulso(y, nome, alvo=-3.0, fin_ms=8):
    y = norm_pico(fade(y - np.mean(y), fin_ms, 10), alvo)
    dest = os.path.join(SAIDA, nome + '.ogg')
    grava(y, dest)
    p = pico_db(decodifica(dest))
    if abs(p - alvo) > 0.3: grava(y*10**((alvo - p)/20), dest)
    print(f'{nome}: {len(y)/SR:.2f} s')


# ---------------------------------------------------------------------------------------------------------------
# Chuva: "Het kletteren van regen op straat" (Beeld en Geluid, CC BY-SA 3.0), uma pancada inteira de 6 min que
# cresce, chega ao auge perto de 2 min 10 s e diminui. Abaixo de ~150 Hz a gravação tem um ronco contínuo de
# origem incerta (vento no microfone, talvez trânsito distante) e, perto do fim (5 min 26 s a 5 min 34 s), dois
# eventos graves fortes (trovão ou veículo); o corte de graves tira o ronco e os dois trechos usados ficam a mais
# de 1 min 50 s desses eventos.
FILTRO_CHUVA = 'highpass=f=160,highpass=f=160'


def laco_de_chuva(a, b, cf, nome):
    # nivela só a vizinhança do recorte (a referência é a mediana do próprio trecho): tira a ondulação lenta de
    # intensidade, que num laço viraria uma "respiração" repetida a cada volta
    m = 4.0
    x = fonte('regen_straat', FILTRO_CHUVA)
    ini = a - cf - m
    seg = nivela(trecho(x, ini, b + m), 4.0, 4.0)
    grava_laco(laco_crossfade(seg, a - ini, b - ini, cf), nome)


def chuva():
    # fase de diminuição, intensidade média: nível 7 dB abaixo do auge e menos agudos (gotas mais espaçadas)
    laco_de_chuva(186.0, 212.0, 3.0, 'chuva')


def chuva_forte():
    # auge do aguaceiro
    laco_de_chuva(122.0, 146.0, 3.0, 'chuva_forte')


# ---------------------------------------------------------------------------------------------------------------
# Trovões 1 e 2: "Storm, Thunderbolts" (gravado por "Jc" Guan, publicado por stephan no PDsounds.org, domínio
# público). Gravação de 5 min quase sem chuva (piso de -45 a -49 dBFS entre os trovões). O corte de 30 Hz só tira
# subgraves que alto-falante nenhum reproduz.
FILTRO_TROVAO = 'highpass=f=30'


def trovao1():
    # estalo próximo e seco: raio perto (subida de ~90 ms, o mais brilhante dos estalos isolados). O original segue
    # com um segundo ribombo a partir de 71,4 s; o fade de saída termina o som antes dele.
    x = fonte('storm_bolts', FILTRO_TROVAO)
    y = fade_longo(trecho(x, 67.80, 72.00), 0.0, 1.9)
    grava_avulso(y, 'trovao1')


def trovao2():
    # médio: estrondo em 35,0 s, segunda onda em 38,3 s, cauda até ~43 s
    x = fonte('storm_bolts', FILTRO_TROVAO)
    y = fade_longo(trecho(x, 34.30, 43.30), 0.0, 3.0)
    grava_avulso(y, 'trovao2', fin_ms=60)


def trovao3():
    # ribombo distante e longo: "Thunderstorm after hot Summer Day, 17 minutes, 04 of 04" (stephan, PDsounds.org,
    # domínio público), fim da tempestade, já quase sem chuva. Ribombo grave (40 a 250 Hz) que entra em 228,8 s,
    # se sustenta por uns 10 s e some devagar; no original ainda rola até ~245 s, o fade de saída encurta a cauda
    # para caber em 12 s. A passa-baixa em 2,5 kHz só tira chiado e artefatos de compressão do original (MP3).
    x = fonte('hot4', FILTRO_TROVAO + ',lowpass=f=2500')
    y = fade_longo(trecho(x, 228.30, 240.20), 0.30, 4.5)
    grava_avulso(y, 'trovao3', alvo=-6.0, fin_ms=0)


# ---------------------------------------------------------------------------------------------------------------
# Ventania: duas gravações do mesmo acervo (Beeld en Geluid, CC BY-SA 3.0) somadas.
#   uivo:  "Het gieren van de wind". Ressonância forte perto de 200 Hz e de 420 a 620 Hz, que sobe de tom nas
#          rajadas; quase nada acima de 1 kHz. O trecho pega uma rajada inteira: sobe, sustenta, cede e retoma.
#   leito: "IJzige wind" (vento gelado sobre uma planície de gelo). Sopro de banda larga, sem tom, que dá o corpo
#          de vento ao ar livre que falta ao uivo. Trecho mais forte da gravação, com o nível nivelado.
# Cada camada vira um laço do mesmo comprimento antes da soma, então a soma também fecha sem emenda.
def ventania():
    L, cf = 22.0, 2.5
    uivo = laco_crossfade(fonte('gieren', 'highpass=f=90,highpass=f=90'), 143.0, 143.0 + L, cf)
    x = fonte('ijzige', 'highpass=f=130,highpass=f=130')
    a, m = 76.0, 3.0
    ini = a - cf - m
    seg = nivela(trecho(x, ini, a + L + m), 3.0, 4.0)
    leito = laco_crossfade(seg, a - ini, a - ini + L, cf)
    uivo = uivo/np.sqrt(np.mean(uivo**2)); leito = leito/np.sqrt(np.mean(leito**2))
    grava_laco(uivo + 10**(-4.0/20)*leito, 'ventania')          # leito 4 dB abaixo do uivo


FUN = dict(chuva=chuva, chuva_forte=chuva_forte, trovao1=trovao1, trovao2=trovao2, trovao3=trovao3, ventania=ventania)

if __name__ == '__main__':
    TRAB, SAIDA = sys.argv[1], sys.argv[2]
    os.makedirs(SAIDA, exist_ok=True)
    for n in (sys.argv[3:] or list(FUN)): FUN[n]()
