"""Apoio dos scripts de chuva/trovão/ventania: decodificação restrita de arquivos baixados e medidas de espectro.

Reaproveita comum.py (grava, normalizações, emenda). A diferença é a leitura dos arquivos baixados, que são dados
não confiáveis: o demuxer é fixado pela extensão (nada de detecção automática, que aceitaria uma playlist ou um
script de concatenação disfarçado de .ogg) e o ffmpeg só pode abrir 'file' e 'pipe' (sem rede).
"""
import os, sys, subprocess, numpy as np

sys.dont_write_bytecode = True      # não deixa __pycache__ no projeto
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from comum import *  # noqa: F401,F403  (SR, FF, grava, filtra, norm_rms, norm_pico, fade, db, pico_db, rms_db, ...)
from comum import SR, FF

DEMUXER = {'.ogg': 'ogg', '.oga': 'ogg', '.opus': 'ogg', '.wav': 'wav', '.flac': 'flac', '.mp3': 'mp3'}


def le_baixado(caminho, af=None, ss=None, t=None):
    """Decodifica um arquivo baixado para mono 44,1 kHz float64."""
    ext = os.path.splitext(caminho)[1].lower()
    cmd = [FF, '-v', 'error', '-nostdin', '-protocol_whitelist', 'file,pipe', '-f', DEMUXER[ext]]
    if ss is not None: cmd += ['-ss', str(ss)]
    if t is not None: cmd += ['-t', str(t)]
    cmd += ['-i', os.path.abspath(caminho), '-map', '0:a:0', '-vn', '-sn', '-dn']
    if af: cmd += ['-af', af]
    cmd += ['-f', 'f32le', '-ac', '1', '-ar', str(SR), '-']
    r = subprocess.run(cmd, capture_output=True)
    x = np.frombuffer(r.stdout, dtype=np.float32).astype(np.float64)
    if len(x) == 0: raise RuntimeError(f'ffmpeg não decodificou {caminho}: {r.stderr[-300:]!r}')
    return x  # um arquivo truncado (download parcial) termina com erro no fim, mas o que veio antes vale


def acha(trab, apelido):
    """Caminho do arquivo baixado com esse apelido (<trab>/baixado/<apelido>/a.<ext>)."""
    d = os.path.join(trab, 'baixado', apelido)
    for ext in DEMUXER:
        p = os.path.join(d, 'a' + ext)
        if os.path.isfile(p): return p
    raise FileNotFoundError(d)


def trecho(x, a, b):
    return x[int(a*SR):int(b*SR)].copy()


def fade_longo(x, s_in=0.0, s_out=0.0, pot=2.0):
    """Fades em segundos; 'pot' maior dá uma saída mais côncava (some mais cedo), boa para caudas de trovão."""
    x = x.copy(); ni, no = int(s_in*SR), int(s_out*SR)
    if ni: x[:ni] *= np.sin(np.linspace(0, np.pi/2, ni))**2
    if no: x[-no:] *= np.cos(np.linspace(0, np.pi/2, no))**pot
    return x


def env_db(x, passo=0.01):
    """Envelope RMS em dB a cada 'passo' segundos."""
    n = int(passo*SR); m = len(x)//n
    return 10*np.log10(np.mean(x[:m*n].reshape(m, n)**2, axis=1) + 1e-12)


def nivela(x, jan=2.0, max_db=6.0):
    """Achata variações lentas de nível (rajadas, aproximação) sem mexer na dinâmica curta."""
    n = int(jan*SR)
    p = np.concatenate([x[n//2:0:-1], x, x[-2:-n//2-2:-1]])**2
    c = np.cumsum(np.concatenate([[0.0], p]))
    env = np.sqrt((c[n:] - c[:-n])[:len(x)]/n + 1e-12)
    g = np.clip(np.median(env)/env, 10**(-max_db/20), 10**(max_db/20))
    return x*g


def laco_crossfade(x, a, b, cf):
    """Laço x[a:b] cuja cauda é misturada (potência constante) com o trecho imediatamente anterior a 'a':
    ao chegar ao fim, o som já é o que vinha logo antes do começo, e a volta ao início não tem emenda."""
    ia, ib, n = int(a*SR), int(b*SR), int(cf*SR)
    assert ia - n >= 0 and ib <= len(x), (ia, ib, n, len(x))
    y = x[ia:ib].copy()
    t = np.linspace(0, np.pi/2, n)
    y[-n:] = y[-n:]*np.cos(t) + x[ia-n:ia]*np.sin(t)
    return y


BANDAS = [(20, 80), (80, 250), (250, 1000), (1000, 4000), (4000, 10000), (10000, 20000)]


def bandas_db(seg, bandas=BANDAS):
    """Energia por banda (dB re fundo de escala) de um trecho."""
    F = np.abs(np.fft.rfft(seg*np.hanning(len(seg))))**2; fr = np.fft.rfftfreq(len(seg), 1/SR)
    tot = np.sum(seg**2)/len(seg) + 1e-20
    k = tot/(F.sum() + 1e-20)
    return [10*np.log10(F[(fr >= lo) & (fr < hi)].sum()*k + 1e-20) for lo, hi in bandas]


def stft_pot(x, n=2048, h=1024):
    """Espectrograma de potência (quadros x bins) e eixo de frequências."""
    m = 1 + (len(x) - n)//h
    idx = np.arange(n)[None, :] + h*np.arange(m)[:, None]
    P = np.abs(np.fft.rfft(x[idx]*np.hanning(n), axis=1))**2
    return P, np.fft.rfftfreq(n, 1/SR)


def tonalidade(x, lo=1500, hi=9000, n=2048, h=1024):
    """Por quadro de 46 ms: fração da energia da banda [lo, hi] contida nos 4 bins mais fortes. Ruído (chuva,
    vento) fica perto de 0,05 a 0,12; assobio de pássaro, voz aguda, sirene ou apito passam de 0,3."""
    P, fr = stft_pot(x, n, h)
    B = P[:, (fr >= lo) & (fr < hi)]
    top = np.sort(B, axis=1)[:, -4:].sum(axis=1)
    return top/(B.sum(axis=1) + 1e-20)


def centroide(seg, lo=20, hi=20000):
    F = np.abs(np.fft.rfft(seg))**2; fr = np.fft.rfftfreq(len(seg), 1/SR)
    k = (fr >= lo) & (fr < hi)
    return float((F[k]*fr[k]).sum()/(F[k].sum() + 1e-20))


def planicidade(seg, lo=300, hi=10000, nb=1024):
    """Planicidade espectral (média geométrica / aritmética) do espectro médio (Welch) na banda: 1 = ruído branco."""
    P, fr = stft_pot(seg, nb, nb//2)
    S = P.mean(axis=0)[(fr >= lo) & (fr < hi)] + 1e-20
    return float(np.exp(np.mean(np.log(S)))/np.mean(S))
