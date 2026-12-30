#!/usr/bin/env python3
"""Sintetiza do zero (só numpy + ffmpeg) a trilha e os efeitos sonoros do jogo: São Petersburgo, julho de 1865.

Uso: python ferramentas/sons/compor.py [faixa ...]     sem argumentos gera tudo; ex.: compor.py realejo passo1
Saída: assets/musica/*.ogg e assets/som/*.ogg (OGG Vorbis, 44,1 kHz). Determinístico: a semente depende só do nome.
Os laços são compostos num buffer circular (notas, filtros e reverberação dão a volta), então emendam sem corte.
Cada faixa é conferida depois de codificada (duração, pico, RMS, emenda do laço); a tabela sai no terminal.
"""
import multiprocessing, os, subprocess, sys, tempfile, time, wave, zlib
from pathlib import Path
import numpy as np

SR = 44100
SEMENTE = 1865
RAIZ = Path(__file__).resolve().parents[2]
R = np.random.default_rng(SEMENTE)          # ressemeado por faixa em gerar()
PI2 = 2*np.pi


# ───────────────────────── utilitários ─────────────────────────
def db(x): return 20*np.log10(max(float(x), 1e-12))
def hz(m): return 440.0*2**((m - 69)/12)
def tempo(n): return np.arange(n)/SR
def ruido(n): return R.standard_normal(n)
def norm(x): return x/(np.abs(x).max() + 1e-12)
def impacto(dur, tau): return ruido(int(dur*SR))*np.exp(-tempo(int(dur*SR))/tau)
def curva(n, *pontos): return np.interp(np.linspace(0, 1, n), *zip(*pontos))   # pontos (posição 0–1, valor)


def rampa(n, ataque, soltura):
    """Envelope: sobe em cosseno durante `ataque` s, sustenta e desce nos últimos `soltura` s."""
    e = np.ones(n); a = min(int(ataque*SR), n//2); s = min(int(soltura*SR), n - a)
    if a: e[:a] = .5 - .5*np.cos(np.pi*np.arange(a)/a)
    if s: e[n - s:] = .5 + .5*np.cos(np.pi*np.arange(s)/s)
    return e


def suave(x, seg):
    """Média móvel dupla (janela triangular): alisa curvas de controle."""
    k = max(1, int(seg*SR/2))
    for _ in range(2):
        c = np.cumsum(np.pad(x, [(k, k)] + [(0, 0)]*(x.ndim - 1), mode='edge'), axis=0)
        x = (c[2*k:] - c[:-2*k])/(2*k)
    return x


def lento(n, fc):
    """Ruído lento e periódico (média 0, desvio 1): LFO irregular que fecha em laço."""
    X = np.fft.rfft(ruido(n))*np.exp(-(np.fft.rfftfreq(n, 1/SR)/fc)**2); X[0] = 0
    y = np.fft.irfft(X, n)
    return y/(y.std() + 1e-12)


def somar(buf, x, t0=0.0, ganho=1.0, pan=0.5):
    """Soma x em buf a partir de t0 s, dando a volta no fim (laço). Mono em estéreo usa pan de potência constante."""
    n = len(buf)
    if len(x) > n: x = np.pad(x, [(0, -len(x) % n)] + [(0, 0)]*(x.ndim - 1)).reshape(-1, n, *x.shape[1:]).sum(0)
    if buf.ndim == 2 and x.ndim == 1: x = x[:, None]*np.array([np.cos(pan*np.pi/2), np.sin(pan*np.pi/2)])
    buf[(int(round(t0*SR)) + np.arange(len(x))) % n] += ganho*x


# Filtros por FFT. Cada curva é f(Hz) -> ganho complexo de um protótipo analógico (causal, sem pré-eco).
def pb(fc, q=.707): return lambda f: 1/(1 - (f/fc)**2 + 1j*f/(fc*q))                  # passa-baixa (q alto = formante)
def pa(fc, q=.707): return lambda f: -(f/fc)**2/(1 - (f/fc)**2 + 1j*f/(fc*q))         # passa-alta
def pf(fc, q=1.0): return lambda f: (1j*f/(fc*q))/(1 - (f/fc)**2 + 1j*f/(fc*q))       # passa-faixa (ganho 1 em fc)
def corpo(*picos): return lambda f: 1 + sum(g*pf(fc, q)(f) for fc, q, g in picos)     # ressonâncias de caixa
def banco(*picos): return lambda f: sum(g*pf(fc, q)(f) for fc, q, g in picos)         # só as ressonâncias


def filtrar(x, *curvas, laco=False):
    """Aplica as curvas em cascata. laco=True: filtragem circular (o sinal continua emendando)."""
    n = len(x); m = n if laco else 1 << (n + SR//4 - 1).bit_length()
    f = np.fft.rfftfreq(m, 1/SR); H = np.ones(len(f), complex)
    for c in curvas: H *= c(f)
    return np.fft.irfft(np.fft.rfft(x, m, axis=0)*(H if x.ndim == 1 else H[:, None]), m, axis=0)[:n]


def reverb(x, t60=2.0, molhado=.3, seco=1.0, brilho=4000, laco=False):
    """Reverberação por convolução (FFT) com ruído de decaimento exponencial; um impulso por canal.
    Fora de laço a cauda é cortada no tamanho de x: deixe silêncio no fim."""
    n = len(x); k = int(1.2*t60*SR); m = n if laco else 1 << (n + k - 1).bit_length()
    X = np.fft.rfft(x, m, axis=0); y = seco*x
    for c in range(x.ndim == 2 and 2 or 1):
        h = ruido(k)*10**(-3*tempo(k)/t60); h[:int(.012*SR)] = 0
        h = filtrar(h, pb(brilho), pa(180)); h /= np.sqrt((h*h).sum())
        if k > m: h = np.pad(h, (0, -k % m)).reshape(-1, m).sum(0)
        w = np.fft.irfft((X if x.ndim == 1 else X[:, c])*np.fft.rfft(h, m), m)[:n]
        if x.ndim == 1: y = y + molhado*w
        else: y[:, c] += molhado*w
    return y


def ondular(x, prof=.0015, ciclos=7):
    """Oscilação de altura (manivela, fole): reamostragem com atraso senoidal periódico; fecha em laço."""
    n = len(x); i = np.arange(n)
    return np.interp(i + prof*n/(PI2*ciclos)*np.sin(PI2*ciclos*i/n), i, x, period=n)


def limitar(x, teto, bloco=64):
    """Limitador com antecipação: ganho por blocos, dilatado e alisado; nunca passa do teto."""
    n = len(x); nb = -(-n//bloco)
    a = np.abs(x) if x.ndim == 1 else np.maximum(np.abs(x).max(1), np.abs(x.sum(1))/np.sqrt(2))   # canais e soma mono
    a = np.pad(a, (0, nb*bloco - n)).reshape(nb, bloco).max(1)
    g = np.minimum(1, teto/np.maximum(a, 1e-9))
    g = np.min([np.roll(g, k) for k in range(-8, 9)], 0)
    g = np.mean([np.roll(g, k) for k in range(-6, 7)], 0)
    g = np.interp(np.arange(n), np.arange(nb)*bloco + bloco/2, g)
    return x*(g if x.ndim == 1 else g[:, None])


# ───────────────────────── notas, frases e andamento ─────────────────────────
NOTAS = dict(c=0, d=2, e=4, f=5, g=7, a=9, b=11)
def midi(nome): return NOTAS[nome[0]] + nome.count('#') - nome[1:].count('b') + 12*(int(nome[-1]) + 1)   # 'c#4', 'bb3'


def frase(txt, comp=None):
    """'a4:1 d5 f5:2! | -:1 d3+f3+a3:2,' -> ([(batida, duração, [midis], intensidade)], total de batidas).
    A duração vale até ser trocada; '-' é pausa; '!' acentua, ',' suaviza; '|' separa compassos (conferidos se comp)."""
    notas, t, dur = [], 0.0, 1.0
    for k, compasso in enumerate(txt.split('|')):
        t0 = t
        for tok in compasso.split():
            v = {'!': 1.25, ',': .75}.get(tok[-1], 1.0); tok = tok.rstrip('!,')
            if ':' in tok: tok, d = tok.split(':'); dur = float(d)
            if tok != '-': notas.append((t, dur, [midi(x) for x in tok.split('+')], v))
            t += dur
        if comp and abs(t - t0 - comp) > 1e-6: raise ValueError(f'compasso {k + 1} tem {t - t0} tempos: {compasso}')
    return notas, t


def acorde(cifra, base=55):
    """'Dm', 'A7', 'Gm/D' -> (classe de altura do baixo, notas do acorde na oitava a partir de base)."""
    nome, _, bx = cifra.partition('/'); raiz = nome.rstrip('m7'); suf = nome[len(raiz):]
    pc = lambda s: NOTAS[s[0].lower()] + s.count('#') - s[1:].count('b')
    iv = [0, 3 if suf.startswith('m') else 4, 7] + [10]*suf.endswith('7')
    return pc(bx or raiz), sorted(base + (pc(raiz) + i - base) % 12 for i in iv)


def andamento(batidas, dur, oscila=0.0, ciclos=1, oscila2=0.0, ciclos2=1):
    """Função batida -> segundo. A média é exata (fecha em dur); `oscila` (em batidas) balança o andamento:
    positivo começa e termina lento e corre no meio de cada ciclo."""
    return lambda b: (b + oscila*np.sin(PI2*ciclos*b/batidas) + oscila2*np.sin(PI2*ciclos2*b/batidas))*dur/batidas


def tocar(buf, txt, instr, rel, em=0.0, vel=1.0, oitava=0, ligado=1.0, pan=.5, pedal=0, comp=None, arco=0, solto=.008, ganho=1.0):
    """Toca uma frase com o instrumento. arco: tamanho (em batidas) do arco de dinâmica; pedal: segura a nota
    até o fim do período de pedal; solto: imprecisão humana do ataque (s). Devolve a batida seguinte."""
    notas, total = frase(txt, comp)
    for b, d, ms, v in notas:
        if arco: v *= .8 + .3*np.sin(np.pi*(b % arco)/arco)
        fim = max(b + d*ligado, (b//pedal + 1)*pedal) if pedal else b + d*ligado
        for m in ms:
            x = instr(m + oitava, rel(em + fim) - rel(em + b), vel*v*R.uniform(.92, 1.08))
            somar(buf, x, rel(em + b) + R.normal(0, solto), ganho, pan(m) if callable(pan) else pan)
    return em + total


def umpa(buf, cifras, rel, grave, harm, em=0.0, comp=3, tb=(0,), th=(1, 2), gb=38, gh=57, db_=.9, dh=.45, vb=1.0, vh=.6):
    """Acompanhamento "um-pa": baixo nos tempos tb (fundamental e quinta alternadas enquanto o acorde se repete),
    acorde nos tempos th."""
    rep, anterior = 0, None
    for c, cifra in enumerate(cifras.split()):
        bx, notas = acorde(cifra, gh); rep = rep + 1 if cifra == anterior else 0; anterior = cifra
        for k, t in enumerate(tb):
            m = gb + (bx - gb) % 12
            if (rep*len(tb) + k) % 2: m += 7 if m + 7 < gb + 12 else -5
            b = em + c*comp + t
            somar(buf, grave(m, rel(b + db_) - rel(b), vb*R.uniform(.9, 1.05)), rel(b) + R.normal(0, .006))
        for t in th:
            b = em + c*comp + t
            for m in notas: somar(buf, harm(m, rel(b + dh) - rel(b), vh*R.uniform(.85, 1.05)), rel(b) + R.normal(0, .006))
    return em + comp*len(cifras.split())


# ───────────────────────── osciladores e instrumentos ─────────────────────────
def serra(p, df):
    """Dente de serra com polyBLEP. p: fase em ciclos; df: frequência/SR (escalar ou vetor)."""
    p = p % 1.0; df = np.broadcast_to(df, p.shape); y = 2*p - 1
    m = p < df; t = p[m]/df[m]; y[m] -= t + t - t*t - 1
    m = p > 1 - df; t = (p[m] - 1)/df[m]; y[m] -= t*t + t + t + 1
    return y


def quadrada(p, df, larg=.5): return serra(p, df) - serra(p + larg, df)


def cordas(m, dur, vel=.7, ataque=.8, soltura=1.2, vozes=4, corte=900, vib=.004, caixa=((180, 3, .6), (280, 4, .8), (480, 4, .5))):
    """Naipe de cordas com arco: serras desafinadas, vibrato lento e atrasado, passa-baixa e ressonâncias da caixa."""
    n = int((dur + soltura)*SR); t = tempo(n); f0 = hz(m); y = np.zeros(n)
    for _ in range(vozes):
        vibr = vib*np.sin(PI2*(R.uniform(4.4, 5.6)*t + R.random()))*np.clip((t - .25)/.9, 0, 1)
        f = f0*2**(R.normal(0, 7)/1200)*(1 + vibr + .0015*lento(n, .7))
        y += serra(np.cumsum(f)/SR + R.random(), f/SR)
    e = rampa(n, ataque, soltura)
    y = filtrar(y*e/vozes, pb(corte*(.6 + .7*vel)), pb(corte*2.2), corpo(*caixa))
    return vel*(y + .04*e*filtrar(ruido(n), pf(3*f0, 1.2)))          # um pouco de ruído de arco


def violinos(m, dur, vel=1.0):
    return cordas(m, dur, vel, .07, .14, 3, 2600, .006, ((290, 4, .6), (460, 5, .7), (1100, 3, .4)))


def arco_curto(m, dur, vel=1.0): return cordas(m, dur, vel, .03, .22, 2, 800, 0)


def piano(m, dur, vel=.6):
    """Piano por síntese aditiva: parciais inarmônicos, 2–3 cordas levemente desafinadas (batimento),
    decaimento em dois estágios mais rápido no agudo, ruído de martelo, abafador ao soltar."""
    f0 = hz(m); n = int((dur + .35)*SR); t = tempo(n); y = np.zeros(n)
    B = 2e-4*2**((m - 48)/14); tau0 = 3.0*2**(-(m - 48)/22)
    desaf = 2**(R.normal(0, 1.6, 2 + (m > 52))/1200)                 # piano de armário, não de concerto
    for k in range(1, int(min(16, 5500/f0)) + 1):
        tau = tau0/(1 + .12*k**1.4); nk = min(n, int(6*tau*SR)); tk = t[:nk]
        a = k**-(.8 + 1.5*(1 - vel))*(.25 + abs(np.sin(np.pi*k/7.3)))        # martelo a ~1/7 da corda; forte = brilhante
        dec = a/len(desaf)*(.7*np.exp(-tk/(.3*tau)) + .3*np.exp(-tk/tau))
        for d in desaf: y[:nk] += dec*np.sin(PI2*k*f0*np.sqrt(1 + B*k*k)*d*tk + R.uniform(0, PI2))
    mart = filtrar(impacto(.04, .006), pf(min(4*f0, 2500), .7))
    y[:len(mart)] += .5*vel*mart
    return vel**1.3*y*np.minimum(1, t/.003)*np.exp(-np.clip(t - dur, 0, None)/.08)


def sopro(m, dur, vel, parciais, vib=0.0, ar=.05, ataque=.05, soltura=.08, desaf=0.0, chiff=0.0):
    """Instrumento de sopro/tubo aditivo: tabela de harmônicos, vibrato atrasado, ruído de ar e "chiff" de ataque."""
    n = int((dur + soltura)*SR); t = tempo(n); f0 = hz(m)*2**(desaf/1200)
    f = f0*(1 + vib*np.sin(PI2*5.2*t)*np.clip((t - .15)/.3, 0, 1) - .012*chiff*np.exp(-t/.03))
    w = PI2*np.cumsum(f)/SR
    y = sum(a*np.sin(k*w) for k, a in enumerate(parciais, 1) if a and k*f0 < 9000)
    y += filtrar(ruido(n), pf(2.2*f0, 1.5))*(ar + chiff*np.exp(-t/.035))
    return vel*y*rampa(n, ataque, soltura)


def flauta(m, dur, vel=1.0): return sopro(m, dur, vel, (1, .35, .12, .05), vib=.006, ar=.07, ataque=.06)
def clarinete(m, dur, vel=1.0): return sopro(m, dur, vel, (1, .04, .42, .03, .2, .02, .1, 0, .05), vib=.002, ar=.02, ataque=.04)


def tubo(m, dur, vel=1.0):
    """Tubo de realejo: quase quadrada suave (ímpares fortes), chiado de ar e afinação própria de cada tubo."""
    return sopro(m, dur, vel, (1, .1, .34, .05, .15, .03, .07, 0, .035), ar=.03, ataque=.03, soltura=.07,
                 desaf=((m*37) % 11 - 5)*1.7, chiff=.5)


def palheta(m, dur, vel=1.0):
    """Palheta de garmon: serra + quadrada estreita, duas vozes desafinadas (tremolo), filtro nasal."""
    n = int((dur + .07)*SR); y = np.zeros(n)
    for cents in (-3, 13):
        f = hz(m)*2**((cents + R.normal(0, 1.5))/1200); p = f*tempo(n) + R.random()
        y += .6*serra(p, f/SR) + .4*quadrada(p, f/SR, .32)
    return .5*vel*filtrar(y, pb(3600), pa(.6*hz(m)), corpo((950, 2, .7), (2100, 3, .5)))*rampa(n, .018, .06)


def palheta_grave(m, dur, vel=1.0): return palheta(m, dur, vel) + .6*palheta(m + 12, dur, vel)


# ───────────────────────── voz ─────────────────────────
VOGAIS = dict(a=(750, 1150, 2500), o=(500, 850, 2450), u=(320, 700, 2300), e=(480, 1800, 2550),
              i=(290, 2250, 3000), y=(330, 1500, 2350))               # y = "ы"
LARGURAS = np.array((80, 100, 140, 220, 300, 400.0))        # largura de banda de F1..F6 (Hz)


def formas(n, pontos, escala=1.0):
    """Trajetória de formantes: pontos (posição 0–1, vogal ou trio em Hz) interpolados -> matriz (n, 3)."""
    alvo = np.array([VOGAIS.get(v, v) for _, v in pontos], float)*escala
    return np.stack([np.interp(np.linspace(0, 1, n), [p for p, _ in pontos], alvo[:, i]) for i in range(3)], 1)


def voz(f0, F, amp, inclina=1.0, ar=.03, aspero=0.0, teto=6000.0):
    """Voz por soma de harmônicos: fonte glotal (1/k^inclina) × formantes em cascata, tudo variando no tempo.
    f0 e amp por amostra; F: (3,) ou (n,3) com F1..F3 em Hz (F4..F6 seguem F3 e sustentam o agudo).
    aspero: sub-harmônico (rouquidão)."""
    n = len(f0); w = PI2*np.cumsum(f0)/SR; i = np.arange(n); ic = i[::64]
    F = np.broadcast_to(np.asarray(F, float), (n, 3))[ic]
    Fc = np.c_[F, F[:, 2:]*(1.4, 1.8, 2.2)]; Q = Fc/LARGURAS; y = np.zeros(n)
    for k in range(1, int(teto/f0.min()) + 1):
        fk = k*f0[ic]; r = fk[:, None]/Fc
        g = k**-inclina*np.clip((teto - fk)/500, 0, 1)/np.sqrt((1 - r*r)**2 + (r/Q)**2).prod(1)
        y += np.interp(i, ic, g)*np.sin(k*w)
    y *= 1 + aspero*np.sin(w/2)
    return amp*(y + ar*np.abs(y).max()*filtrar(ruido(n), pf(1800, .6))*(.6 + .4*np.sin(w)))


def fala(dur, sil, f0, escala=1.0, final=-.2, tremor=0.0, rouco=0.0, arrasto=0.0):
    """Frase balbuciada: `sil` sílabas consoante+vogal sorteadas, com declinação, tônicas e final que cai
    (final<0) ou sobe (pergunta). escala: tamanho do trato vocal (mulher ≈ 1,17)."""
    n = int(dur*SR); t = tempo(n)
    d = R.uniform(.7, 1.3, sil)*(1 + arrasto*R.uniform(0, 1.5, sil)); d[-1] *= 1.5
    lim = (np.r_[0, np.cumsum(d)]/d.sum()*(n - int(.05*SR))).astype(int)
    F = np.zeros((n, 3)); amp = np.zeros(n); fric = np.zeros(n); tom = np.ones(n)
    tonicas = R.choice(sil, 1 + sil//4, replace=False)
    for k in range(sil):
        a, b = lim[k], lim[k + 1]; c = a + min(int(.4*(b - a)), int(R.uniform(.05, .085)*SR))
        cons = R.choice(list('pmsl-'), p=(.3, .2, .2, .2, .1))
        F[a:c] = np.array((280, R.choice((900, 1700, 2200)), 2500))*escala       # fechamento: F1 baixo, F2 no lugar da consoante
        F[c:b] = np.array(VOGAIS[R.choice(list('aaooeiuy'))])*escala
        amp[a:c] = {'p': 0, 'm': .35, 's': 0, 'l': .55, '-': .85}[cons]
        amp[c:b] = R.uniform(.65, .9) + .3*(k in tonicas)
        if cons == 's': fric[a:c] = 1                                            # chiado
        if cons == 'p': fric[c - int(.01*SR):c] = 1.5                            # estouro da oclusiva
        if k in tonicas: tom[a:b] = 1.13
    F[lim[-1]:] = F[lim[-1] - 1]
    liso = .035*(1 + 2*arrasto)
    F, amp, fric, tom = suave(F, liso), suave(amp, .7*liso), suave(fric, .012), suave(tom, .1)
    queda = np.clip((t*SR - lim[-2])/(lim[-1] - lim[-2]), 0, 1)                  # última sílaba
    f = f0*(1.1 - .2*t/dur)*tom*(1 + final*queda**1.5)
    f *= 1 + (.008 + .02*rouco)*lento(n, 7) + tremor*np.sin(PI2*5.6*t) + .12*arrasto*lento(n, 1.3)
    amp *= 1 + 6*tremor*np.sin(PI2*5.6*t + 1)
    y = norm(voz(f, F, amp, .85, .03 + .15*rouco, .5*rouco))
    return norm(y + .13*fric*filtrar(ruido(n), pf(4200*escala, .8), pb(7000)))


def exclama(dur, f0s, vogais, escala=1.0, inclina=.9, aspero=0.0):
    """Exclamação curta: contorno de F0 e de vogais dados por pontos."""
    n = int(dur*SR)
    f = curva(n, *f0s)*(1 + .01*lento(n, 8))
    return voz(f, formas(n, vogais, escala), curva(n, (0, 0), (.08, 1), (.6, .8), (1, 0)), inclina, .05, aspero)


def cantor(m, dur, vogal='a', vel=1.0, cantores=3):
    """Naipe de vozes masculinas: serra (fonte glotal) filtrada por formantes fixos; cada cantor com sua
    afinação, vibrato e trato vocal."""
    n = int((dur + .6)*SR); t = tempo(n); y = np.zeros(n)
    for _ in range(cantores):
        vibr = .006*np.sin(PI2*(R.uniform(4.7, 5.5)*t + R.random()))*np.clip((t - .5)/1.0, 0, 1)
        f = hz(m)*2**(R.normal(0, 8)/1200)*(1 + vibr + .003*lento(n, 2))
        F = np.r_[np.array(VOGAIS[vogal][:2])*.93, 2450, 2850, 3350, 4600]*R.uniform(.97, 1.03, 6)   # F3–F5 juntos: formante do cantor
        y += filtrar(serra(np.cumsum(f)/SR + R.random(), f/SR), *[pb(a, a/b) for a, b in zip(F, LARGURAS)])
    return vel*norm(y)*rampa(n, .35, .6)


def risada(f0=150.0):
    """Risada: rajadas de "ha" que descem e se espaçam."""
    n = int(1.6*SR); t = tempo(n); amp = np.zeros(n)
    for k in range(8): amp += (1 - k/10)*np.exp(-((t - .08 - .17*k*(1 + .03*k))/.035)**2)
    f = f0*(1.5 - .35*t)*(1 + .06*np.sin(PI2*6*t))
    return norm(voz(f, VOGAIS['a'], amp, 1.0, .3))


def pregao(f0):
    """Pregão de vendedor: chamada cantada, vogal longa que cai no fim."""
    n = int(R.uniform(1.2, 1.7)*SR)
    f = curva(n, (0, .8*f0), (.15, 1.2*f0), (.6, 1.15*f0), (1, .75*f0))*(1 + .012*np.sin(PI2*5.5*tempo(n)))
    F = formas(n, [(0, 'a'), (.3, R.choice(list('aoe'))), (.55, 'o'), (1, 'u')])
    return norm(voz(f, F, curva(n, (0, 0), (.06, 1), (.25, .6), (.3, 1), (.8, .8), (1, 0)), .75, .05))


def burburinho(dur, vozes, corte=(1200, 4000), mulheres=.3):
    """Muitas falas sobrepostas e ininteligíveis, em laço: poucas frases-base tocadas em velocidades e distâncias variadas."""
    y = np.zeros(int(dur*SR)); base = []
    for _ in range(12):
        f0, esc = (R.uniform(190, 250), 1.17) if R.random() < mulheres else (R.uniform(95, 140), 1.0)
        base.append(fala(R.uniform(1.2, 2.4), int(R.integers(5, 11)), f0, esc, R.choice((-.25, -.1, .25))))
    for _ in range(vozes):
        x = base[R.integers(len(base))]
        x = np.interp(np.arange(0, len(x) - 1, R.uniform(.88, 1.14)), np.arange(len(x)), x)      # muda velocidade e altura
        somar(y, filtrar(x, pb(R.uniform(*corte))), R.uniform(0, dur), R.lognormal(-.5, .5))
    return y


# ───────────────────────── música ─────────────────────────
def tema():
    """Trilha incidental: pedal em ré nos contrabaixos, violoncelos em segundas menores e trítonos que entram
    e saem, motivo esparso de piano (lá–si♭–lá e a queda para ré) e silêncio. 80 tempos a 48 bpm."""
    B, dur = 80, 100.0; rel = andamento(B, dur); buf = np.zeros((int(dur*SR), 2))
    #  batida, duração, nota, intensidade, ataque (s), soltura (s), pan
    arcos = [(0, 14, 'd2', .9, 4, 5, .55), (0, 14, 'd1', .3, 5, 5, .5), (4, 9, 'a2', .6, 3.5, 4, .65),
             (16, 13, 'd2', .9, 3, 5, .55), (16, 11, 'd3', .55, 3, 4, .4), (18, 6, 'eb3', .5, 4, 3.5, .7),      # ré–mi♭: 2ª menor
             (31, 9, 'a3', .2, 4, 4, .45),                                                                     # fio de som no "silêncio"
             (40, 15, 'd2', 1, 4, 5, .55), (40, 15, 'd1', .35, 4, 5, .5), (42, 9, 'g#2', .65, 5, 4, .35),       # ré–sol♯: trítono
             (48, 10, 'a2', .6, 3, 5, .7),                                                                     # sol♯ contra lá
             (56, 7, 'd2', 1, 2, 4, .55), (56, 6, 'f3', .6, 2.5, 3.5, .4), (57, 4.5, 'e3', .55, 3, 3, .68),     # fá–mi
             (57.5, 4, 'c#4', .28, 3, 3, .3), (58, 3.5, 'd4', .28, 3, 3, .75),                                 # violas: dó♯–ré
             (64, 10, 'd2', .6, 3, 6, .55), (64, 3.5, 'a2', .6, 1.5, 2, .6), (67, 3, 'bb2', .65, 1.2, 2, .6),   # suspiro lá–si♭–lá
             (70, 5, 'a2', .55, 1.2, 4, .6)]
    for b, d, nota, v, at, so, pan in arcos:
        m = midi(nota); x = cordas(m, d*dur/B, v, at, so, 4, 1000 if m < 45 else 1400)
        somar(buf, x, rel(b), pan=pan)
    for em, txt, v in ((8, 'a4:2 bb4:1 a4:5, d4:4,', .5), (26, 'f4:2 e4:6,', .42), (35, 'c#4:5', .36),
                       (45, 'a4:1.5 bb4:1.5 a4:2 f4:2, d4:4,', .55), (53, 'd5:2 c#5:6,', .45),
                       (60.5, 'a3:4', .4), (73, 'd4:3 a3:5,', .38)):
        tocar(buf, txt, piano, rel, em, v, pedal=8, pan=.42, solto=.02, ganho=4)
    return reverb(filtrar(buf, pa(85, .6), laco=True), 3.8, .4, laco=True)     # alivia o subgrave do pedal


def calma():
    """Piano solo em lá menor, 24 compassos 4/4 a 64 bpm: canto lento sobre arpejos, cadências plagais (Dm–Am),
    sensível só na passagem central. Rubato: cada frase de 8 compassos começa e termina mais lenta."""
    B, dur = 96, 90.0; rel = andamento(B, dur, .4, 3); buf = np.zeros((int(dur*SR), 2))
    pan = lambda m: .3 + .4*(m - 40)/48
    A = 'a4:1 e5:2 d5:.5 c5 | d5:2 a4:1 d5 | c5:1.5 b4:.5 a4:2 | b4:3 -:1 | a4:1 c5:2 b4:.5 a4 | g4:2 c5:1 e5 | f5:1.5 e5:.5 d5:2 | c5:1 b4 a4:2'
    Bm = 'e5:1 g5:2 e5:1 | d5:1.5 e5:.5 d5:1 b4 | c5:1 e5:2 c5:1 | b4:3 -:1 | a5:2! g5:1 f5 | f5:1 e5 d5:2 | b4:1 e5:2 d5:1 | b4:3 -:1'
    A2 = 'a4:1 e5:2 d5:.5 c5 | d5:2 f5:1 a5 | a5:1.5 g5:.5 e5:2 | f5:1 e5 c5 a4 | d5:2 f5:1 d5 | c5:2 b4:1 a4 | f4:1, a4, d5:2 | e5:1, c5, a4:2,'
    cifras = 'Am Dm Am Em F C Dm Am   C G Am Em F Dm E E7   Am Dm Am F Dm Am/E Dm Am'
    b = 0
    for txt, v in ((A, .62), (Bm, .72), (A2, .58)): b = tocar(buf, txt, piano, rel, b, v, pedal=4, pan=pan, comp=4, arco=8, solto=.012)
    for c, cifra in enumerate(cifras.split()):                       # mão esquerda: arpejo sobe e desce
        bx, notas = acorde(cifra, 44); g = 40 + (bx - 40) % 12
        notas = [g] + [m for m in notas + [x + 12 for x in notas] + [x + 24 for x in notas] if m > g + 4][:4]
        for k, i in enumerate((0, 1, 2, 3, 4, 3, 2, 1)):
            t0, t1 = rel(4*c + k/2) + R.normal(0, .01), rel(4*c + 4)
            somar(buf, piano(notas[i], t1 - t0, (.5 if k == 0 else .3)*R.uniform(.85, 1.1)), t0, pan=pan(notas[i]))
    return reverb(filtrar(buf, pb(5000), laco=True), 2.4, .22, laco=True)


def realejo():
    """Realejo de rua: valsa sentimental em ré menor, 40 compassos. A parte central parafraseia "Vo pole
    beryoza stoyala" (tradicional russa). O andamento balança como manivela; cada tubo tem seu desvio de afinação."""
    B, dur = 120, 60.0; rel = andamento(B, dur, .07, 13, .05, 5); buf = np.zeros(int(dur*SR))
    A = 'a4:1 d5 f5 | a5:2 g5:1 | f5:1 e5 d5 | e5:3 | a4:1 c#5 e5 | g5:2 f5:1 | e5:1 d5 c#5 | d5:2 -:1'
    A2 = 'a4:1 d5 f5 | a5:2 a5:1 | bb5:2 a5:1 | g5:2 d5:1 | f5:2 e5:1 | d5:1 c#5 e5 | d5:3 | d5:1 -:2'
    Bq = 'a5:1 a5 a5 | a5:1 g5 f5 | f5:1 e5:2 | d5:2 -:1 | a5:1 a5 c6 | bb5:1 a5 g5 | f5:1 e5:2 | d5:2 -:1'
    Bq2 = 'e5:2 e5:1 | g5:2 f5:1 | e5:1 f5 e5 | d5:3 | e5:2 e5:1 | g5:2 f5:1 | e5:1 d5 c#5 | d5:2 -:1'
    partes = ((A, 'Dm Dm Dm A7 A7 A7 A7 Dm'), (A2, 'Dm Dm Gm Gm Dm A7 Dm Dm'), (Bq, 'Dm Dm A7 Dm F Gm A7 Dm'),
              (Bq2, 'A7 Gm A7 Dm A7 Gm A7 Dm'), (A2, 'Dm Dm Gm Gm Dm A7 Dm Dm'))
    b = 0
    for k, (mel, cifras) in enumerate(partes):
        tocar(buf, mel, tubo, rel, b, .8, ligado=.92, comp=3, solto=.004)
        tocar(buf, mel, tubo, rel, b, .22 + .12*(k in (2, 4)), oitava=12, ligado=.92, solto=.004)      # registro de 4 pés
        b = umpa(buf, cifras, rel, tubo, tubo, b, gb=45, gh=57, db_=.8, dh=.5, vb=.9, vh=.3)
    tocar(buf, 'd4:.5 f4 a4 d5 f5 a5 d6:1', tubo, rel, 114, .3, oitava=12, ligado=.8, solto=.004)       # floreio final
    y = ondular(buf, .002, 23)*(1 + .05*lento(len(buf), 2))                                             # pressão do fole
    y += .012*filtrar(ruido(len(y)), pf(3500, .5), laco=True)                                           # ar vazando
    y = filtrar(y, pa(95), pb(4800), corpo((620, 3, .5)), laco=True)                                   # caixa de madeira
    return reverb(y, .6, .12, laco=True)


def sanfona():
    """Garmon de taberna: dança em lá menor 2/4 com baixo-acorde "um-pa"; acelera até o meio e volta.
    Introdução, A A B A B A, coda (56 compassos)."""
    B, dur = 112, 60.0; rel = andamento(B, dur, 1.6, 1); buf = np.zeros(int(dur*SR))
    A = 'e5:.5! e5 d5 c5 | b4:.5 c5 d5:1 | c5:.5! c5 b4 a4 | g#4:.5 a4 b4:1 | e5:.5! e5 d5 c5 | b4:.5 c5 d5 e5 | e5:.5! d5 b4 g#4 | a4:1 a4:1,'
    Bm = 'g5:.5! g5 e5 g5 | f5:.5 e5 d5:1 | f5:.5! f5 d5 f5 | e5:.5 d5 c5:1 | a5:.5! a5 g5 f5 | e5:.5 f5 e5 d5 | e5:.5! d5 b4 g#4 | a4:1 -:1'
    Bt = 'e5:.5 e5 c5 e5 | d5:.5 c5 b4:1 | d5:.5 d5 b4 d5 | c5:.5 b4 a4:1 | f5:.5 f5 e5 d5 | c5:.5 d5 c5 b4 | b4:.5 b4 g#4 e4 | e4:1 -:1'
    cA, cB = 'Am G Am E Am G E Am', 'C G Dm C F Dm E Am'
    ac = dict(comp=2, tb=(0, 1), th=(.5, 1.5), gb=45, gh=57, db_=.42, dh=.22, vb=.8, vh=.42)
    b = umpa(buf, 'Am Am E Am', rel, palheta_grave, palheta, 0, **ac)
    for k, parte in enumerate('AABABA'):
        mel, cifras = (A, cA) if parte == 'A' else (Bm, cB)
        tocar(buf, mel, palheta, rel, b, .85, ligado=.85, comp=2, arco=8, solto=.006)
        if parte == 'B': tocar(buf, Bt, palheta, rel, b, .5, ligado=.85, comp=2, arco=8, solto=.006)    # terças abaixo
        elif k in (1, 5): tocar(buf, mel, palheta, rel, b, .3, oitava=12, ligado=.7, solto=.006)        # dobra aguda
        b = umpa(buf, cifras, rel, palheta_grave, palheta, b, **ac)
    umpa(buf, 'Am E Am Am', rel, palheta_grave, palheta, b, **ac)
    tocar(buf, 'a4:.5 c5 e5 a5 | g#5:.5 e5 d5 b4 | a4:1 e5:.5 c5 | a4:1 -:1', palheta, rel, b, .7, ligado=.8, comp=2)
    bat = np.interp(tempo(len(buf)), rel(np.arange(B + 1.0)), np.arange(B + 1.0))                       # batida em cada amostra
    fole = (1 - .16*(.5 - .5*np.cos(PI2*bat)))*(1 - .45*np.exp(-(((bat + 2.1) % 4 - 2)/.05)**2))      # acento e virada do fole
    y = filtrar(ondular(buf*fole, .0015, 17), pa(110), pb(5200), laco=True)
    return reverb(y, .7, .15, laco=True)


def coro():
    """Canto ortodoxo a 4 vozes masculinas com oktavist dobrando o baixo: quatro frases lentas em lá menor,
    tenores em terças paralelas, cadência plagal no fim, muita reverberação. 68 tempos."""
    B, dur = 68, 70.0; rel = andamento(B, dur); buf = np.zeros(int(dur*SR))
    frases = ('a2+e3+a3+c4:3 g2+d3+b3+d4:2 a2+e3+a3+c4:2 e2+e3+g#3+b3:3 a2+e3+a3+c4:5',            # i VII i V i
              'c3+g3+c4+e4:3 b2+g3+b3+d4:2 c3+g3+c4+e4:2 f2+a3+c4+f4:3 c3+g3+c4+e4:5',             # III V6 III IV III
              'd3+a3+d4+f4:3 c3+a3+c4+e4:2 d3+a3+d4+f4:2 e3+g#3+b3+e4:3 e2+g#3+b3+e4:5',           # iv i6 iv V V
              'a2+e3+a3+c4:3 d3+f3+a3+d4:2 a2+e3+a3+c4:2 a2+f3+a3+d4:3 a2+e3+a3+c4:5')             # i iv i iv i (plagal)
    for k, (txt, v) in enumerate(zip(frases, (.85, .95, 1.1, .8))):
        for b, d, ms, _ in frase(txt)[0]:
            vogal = R.choice(list('aou'), p=(.4, .35, .25)); t0, t1 = rel(17*k + b), rel(17*k + b + d)
            partes = [(ms[0] - 12, .8)]*(ms[0] - 12 >= 33) + list(zip(ms, (1, .8, .75, .7)))             # oktavist até lá1
            for m, g in partes: somar(buf, cantor(m, t1 - t0, vogal, v*g), t0 + R.normal(0, .025))
    return reverb(filtrar(buf, pb(5000), pa(60), laco=True), 4.5, .7, laco=True)


def valsa():
    """Orquestrinha de jardim ao longe: valsa em sol maior (violinos e flauta), trecho em sol menor (clarinete)
    e volta; 48 compassos a 144 bpm. Passa-banda e reverberação deixam o som pequeno e distante."""
    B, dur = 144, 60.0; rel = andamento(B, dur, .15, 6); buf = np.zeros(int(dur*SR))
    A = ('d5:1 g5 b5 | d6:2 b5:1 | c6:1 a5 f#5 | a5:2 -:1 | d5:1 f#5 a5 | c6:2 a5:1 | b5:1 g5 d5 | b5:2 -:1 | '
         'd5:1 g5 b5 | d6:2 d6:1 | e6:1.5! d6:.5 c6:1 | a5:1 g5 e5 | d5:1 g5 b5 | a5:2 f#5:1 | g5:3 | g5:1 -:2')
    Bm = ('d5:2 g5:1 | bb5:2 a5:1 | g5:1.5 f5:.5 eb5:1 | c5:2 -:1 | d5:1 f#5 a5 | c6:2 a5:1 | bb5:1.5 a5:.5 g5:1 | d5:2 -:1 | '
          'd5:2 g5:1 | bb5:2 d6:1 | eb6:2! d6:1 | c6:1 g5 eb5 | d5:1 g5 bb5 | a5:2 f#5:1 | g5:3 | -:1 a4:1 c5')
    cA, cB = 'G G D7 D7 D7 D7 G G G G7 C C G/D D7 G G', 'Gm Gm Cm Cm D7 D7 Gm Gm Gm Gm Cm Cm Gm/D D7 Gm D7'
    ac = dict(gb=43, gh=55, db_=.7, dh=.4, vb=.9, vh=.35)
    tocar(buf, A, violinos, rel, 0, .8, ligado=.95, comp=3, arco=12)
    tocar(buf, A, flauta, rel, 0, .25, ligado=.9)
    umpa(buf, cA, rel, arco_curto, violinos, 0, **ac)
    tocar(buf, Bm, clarinete, rel, 48, .6, oitava=-12, ligado=.97, comp=3, arco=12)
    tocar(buf, Bm, violinos, rel, 48, .35, ligado=.9, arco=12)
    umpa(buf, cB, rel, arco_curto, violinos, 48, **ac)
    tocar(buf, A, violinos, rel, 96, .85, ligado=.95, arco=12)
    tocar(buf, A, flauta, rel, 96, .4, ligado=.9)
    umpa(buf, cA, rel, arco_curto, violinos, 96, **ac)
    y = filtrar(buf, pa(380), pa(250), pb(2600), laco=True)
    return filtrar(reverb(y, 2.2, .9, seco=.6, brilho=2500, laco=True), pb(3200), laco=True)


# ───────────────────────── ambientes ─────────────────────────
def vento(n, bandas=((180, .7, 1.0), (520, .9, .5), (1400, 1.2, .15))):
    """Vento em faixas de ruído com rajadas lentas; estéreo (n, 2), ruído independente por canal, rajadas em comum."""
    y = np.zeros((n, 2)); comum = lento(n, .15)
    for c in range(2):
        for fc, q, g in bandas:
            raj = np.clip(.65 + .35*(.7*comum + .3*lento(n, .3)), .08, None)
            y[:, c] += g*raj*filtrar(ruido(n), pf(fc, q), pb(2*fc), laco=True)
    return y


def trote(dur, bps=2.5, rodas=1.0):
    """Cavalo a trote no calçamento (pares de cascos com um pequeno atraso, timbres alternados) e rodas de
    ferro (rolagem grave irregular + chiado metálico). Periódico em dur se dur*bps for inteiro."""
    n = int(dur*SR); y = np.zeros(n)
    for b in range(int(round(dur*bps))):
        t0 = b/bps + R.normal(0, .006)
        for k in range(2):
            fc = (1500, 1100)[b % 2]*R.uniform(.9, 1.1)
            casco = filtrar(impacto(.09, .011), banco((fc, 2.5, 1), (2.3*fc, 2, .35)), pb(4500)) + .25*filtrar(impacto(.09, .02), pb(260))
            somar(y, casco, t0 + k*R.uniform(.02, .04), (1, .65)[k]*R.uniform(.8, 1))
    rol = filtrar(ruido(n), pf(380, .5), pb(900), laco=True)*np.clip(1 + .5*lento(n, 14), .2, None)
    ferro = filtrar(ruido(n), pf(2700, 1.5), laco=True)*np.clip(lento(n, 22), 0, None)**2
    return y + rodas*(.35*rol + .12*ferro)


def cidade():
    """Leito diurno: vento quente, ronco grave da cidade, vozes muito ao longe e duas carroças passando distantes."""
    dur = 30.0; n = int(dur*SR); buf = vento(n, ((240, .7, 1.0), (700, .9, .5), (1800, 1.2, .2)))
    buf += .5*np.stack([filtrar(ruido(n), pb(120), pa(35), laco=True) for _ in range(2)], 1)
    somar(buf, filtrar(burburinho(dur, 30), pb(650), pa(200), laco=True), 0, .012, .4)
    for t0, d, p0, p1, g in ((5, 8, .15, .8, .16), (20.5, 6, .75, .45, .09)):
        x = trote(d)*np.sin(np.pi*tempo(int(d*SR))/d)**2
        p = np.linspace(p0, p1, len(x))*np.pi/2
        somar(buf, filtrar(x, pb(1400), pa(250))[:, None]*np.stack([np.cos(p), np.sin(p)], 1), t0, g)
    return reverb(buf, 1.3, .25, laco=True)


def noite():
    """Noite de verão: vento baixo, quase silêncio; um cão late longe (e outro responde), um sino distante."""
    dur = 30.0; n = int(dur*SR); longe = np.zeros((n, 2))
    for t0, k, g, pan in ((6.5, 2, 1, .75), (8.3, 3, .55, .2), (23.5, 2, .5, .7)):
        somar(longe, filtrar(latido(k), pb(1500), pa(350)), t0, .045*g, pan)
    somar(longe, filtrar(sino(150.0), pb(1000)), 13.5, .02, .3)
    return .8*vento(n, ((150, .7, 1.0), (420, .9, .35), (1100, 1.2, .06))) + reverb(longe, 2.8, .9, seco=.5, brilho=2000, laco=True)


def multidao():
    """Burburinho de feira: dezenas de vozes sobrepostas, pregões ocasionais, arrastar de pés."""
    dur = 20.0; n = int(dur*SR); y = norm(burburinho(dur, 70))
    y += .15*filtrar(ruido(n), pf(300, .5), laco=True)*(1 + .3*lento(n, 3))
    for t0, f0, g in ((3.0, 230, .5), (9.5, 290, .6), (15.5, 210, .4)):
        somar(y, pregao(f0), t0, g)
    return reverb(y, .9, .25, laco=True)


def cascos():
    """Cavalo a trote e rodas de ferro em primeiro plano: 10 batidas em 4 s."""
    return reverb(trote(4.0), .35, .1, laco=True)


def taberna():
    """Interior ouvido da porta: vozes de homens abafadas, copos, uma risada, caneca na mesa."""
    dur = 20.0; n = int(dur*SR); y = .9*norm(burburinho(dur, 40, (900, 2200), .1))
    for _ in range(9):                                                # copos
        f = R.uniform(2600, 4800)
        copo = modos(.4, [(f, R.uniform(.05, .12), 1), (2.3*f, .03, .5), (3.9*f, .015, .3)])
        somar(y, copo, R.uniform(0, dur), R.uniform(.05, .16))
    somar(y, risada(R.uniform(130, 160)), 11.0, .7)
    for t0 in (4.2, 16.9):                                            # caneca na mesa
        somar(y, modos(.3, [(95, .05, 1), (210, .03, .5)]) + .3*filtrar(impacto(.3, .01), pb(700)), t0, .5)
    y = reverb(y, .8, .4, laco=True)
    return filtrar(y, lambda f: .15 + .85*pb(850)(f)*pb(1600)(f), pa(90), laco=True)      # a porta abafa


# ───────────────────────── efeitos ─────────────────────────
def modos(dur, parciais):
    """Soma de senoides amortecidas (Hz, tau em s, amplitude): sinos, vidro, moedas."""
    t = tempo(int(dur*SR))
    return sum(a*np.exp(-t/tau)*np.sin(PI2*f*t + R.uniform(0, PI2)) for f, tau, a in parciais)


def passo(i):
    """Bota no calçamento: batida do salto (clique + corpo grave) e, um instante depois, a sola raspando na pedra."""
    dur = (.11, .13, .09, .14)[i - 1]; n = int(dur*SR); t = tempo(n)
    salto = filtrar(impacto(dur, .007), pf(R.uniform(800, 1300), 1.2), pb(3200)) + .2*np.sin(PI2*R.uniform(95, 140)*t)*np.exp(-t/.018)
    k = int(R.uniform(.025, .045)*SR); sola = np.zeros(n)
    sola[k:] = filtrar(impacto(dur, .014), pf(R.uniform(1800, 2800), .8), pb(5000))[:n - k]
    return salto + R.uniform(.35, .6)*sola


def relincho():
    """Relincho: agudo que sobe rápido e desce tremendo."""
    n = int(1.2*SR); t = tempo(n); trem = np.clip((t/1.2 - .15)/.3, 0, 1)
    f = curva(n, (0, 480), (.12, 1000), (.3, 900), (.75, 600), (1, 380))*(1 + .07*trem*np.sin(PI2*13*t))
    amp = curva(n, (0, 0), (.05, 1), (.5, .9), (.85, .5), (1, 0))*(1 - .45*trem*(.5 + .5*np.sin(PI2*13*t + 1)))
    return voz(f, (1000, 2300, 3400), amp, .7, .18, .4, 8000)


def latido(vezes=2):
    """Latidos de cão médio: "au" curto e áspero."""
    y = np.zeros(int((.25 + .34*vezes)*SR))
    for k in range(vezes):
        n = int(R.uniform(.15, .19)*SR)
        f = curva(n, (0, 260), (.2, 470), (.6, 400), (1, 230))*R.uniform(.92, 1.05)
        F = formas(n, [(0, (500, 1300, 2600)), (.3, (850, 1700, 2900)), (1, (450, 1100, 2500))])
        somar(y, voz(f, F, curva(n, (0, 0), (.06, 1), (.5, .8), (1, 0)), .7, .25, .6, 7000), .02 + k*R.uniform(.3, .34), (1, .8)[k % 2])
    return y


def rosnado():
    """Rosnado: grave, com pulsos irregulares e muito ar."""
    n = int(1.0*SR); t = tempo(n)
    f = 82*(1 + .08*lento(n, 3))
    amp = curva(n, (0, 0), (.25, .7), (.7, 1), (1, 0))*(.35 + .65*np.sin(PI2*np.cumsum(27*(1 + .15*lento(n, 4)))/SR)**2)
    return voz(f, (420, 1050, 2400), amp, .9, .35, .5)


def miado():
    """Miado: "mi-a-u" com a altura subindo e caindo."""
    n = int(.75*SR)
    f = curva(n, (0, 470), (.3, 720), (.6, 650), (1, 400))*(1 + .01*lento(n, 6))
    F = formas(n, [(0, (350, 2400, 3200)), (.25, (600, 2200, 3100)), (.55, (900, 1700, 2900)), (1, (450, 1100, 2600))])
    return voz(f, F, curva(n, (0, 0), (.12, .7), (.45, 1), (.8, .6), (1, 0)), .8, .04, 0, 7000)


def pombos():
    """Revoada: alguns pombos batendo asas em ritmos diferentes, afastando-se."""
    n = int(1.5*SR); y = np.zeros(n)
    for _ in range(4):
        taxa, t0, g = R.uniform(9, 13), R.uniform(0, .2), R.uniform(.5, 1)
        while t0 < 1.35:
            m = int(R.uniform(.035, .055)*SR)
            somar(y, filtrar(ruido(m)*np.hanning(m), pf(R.uniform(500, 1100), .8), pb(3500)), t0, g*R.uniform(.7, 1))
            t0 += R.uniform(.85, 1.15)/taxa
    return y*curva(n, (0, .5), (.1, 1), (1, .15))


def sino(f=132.0, dur=6.5):
    """Sino grande de igreja: parciais inarmônicas (zumbido, fundamental, terça menor, quinta, nominal...), cada
    uma em par quase igual (batimento lento), decaimentos mais curtos no agudo e o golpe do badalo."""
    n = int(dur*SR); t = tempo(n); y = np.zeros(n)
    #        razão  amp  tau (s)
    for r, a, tau in ((.5, .9, 1.7), (1, 1, 1.5), (1.19, .8, 1.2), (1.5, .45, 1.0), (2, 1.2, .9), (2.52, .6, .65), (2.67, .5, .55),
                      (3.01, .7, .45), (4.1, .5, .32), (5.4, .4, .22), (6.8, .3, .16), (8.3, .2, .11)):
        fr = f*r*(1 + R.normal(0, .004))
        for lado in (-1, 1): y += a*np.exp(-t/tau)*np.sin(PI2*(fr + lado*R.uniform(.15, .6))*t + R.uniform(0, PI2))
    y += 4*filtrar(impacto(dur, .012), pf(1500, .6))
    return y*np.minimum(1, t/.004)*rampa(n, 0, 1.5)


def sineta():
    """Campainha de porta fraca, "como se fosse de lata": badalo repicando, modos agudos e curtos, banda estreita."""
    y = np.zeros(int(1.0*SR))
    for k, t0 in enumerate(np.cumsum(R.uniform(.075, .11, 6)) - .07):
        toque = modos(.3, [(1730, .05, 1), (2950, .04, .8), (4210, .03, .7), (5600, .02, .5), (7300, .012, .4)])
        somar(toque, .6*filtrar(impacto(.02, .002), pa(3000)))
        somar(y, toque, t0, .9**k*R.uniform(.6, 1))
    return np.tanh(1.5*norm(filtrar(y, pa(1200), pf(3200, .5))))


def moedas():
    """Copeques na mão: tinidos curtos e agudos em intervalos irregulares."""
    y = np.zeros(int(1.0*SR)); t0 = .01
    for _ in range(7):
        f = R.uniform(3800, 5200)
        tinido = modos(.12, [(f, R.uniform(.012, .03), 1), (f*R.uniform(1.5, 1.7), .012, .7), (f*R.uniform(2.3, 2.6), .008, .5)])
        somar(tinido, .5*filtrar(impacto(.01, .001), pa(4000)))
        somar(y, tinido, t0, R.uniform(.4, 1))
        t0 += R.uniform(.015, .035) if R.random() < .4 else R.uniform(.06, .13)
    return y[:int((t0 + .08)*SR)]


def gole():
    """Dois goles: bolha grave que sobe ("glup") e o ruído da garganta."""
    y = np.zeros(int(.8*SR))
    for t0, f in ((.04, 300), (.4, 340)):
        d = .11; t = tempo(int(d*SR)); g = np.hanning(int(.16*SR))
        w = PI2*np.cumsum(f*(1 + 1.1*(t/d)**2))/SR
        somar(y, (np.sin(w) + .4*np.sin(2*w) + .2*np.sin(3*w))*np.sin(np.pi*t/d)**2 + .5*filtrar(impacto(d, .03), pb(1200)), t0)
        somar(y, .7*filtrar(ruido(len(g))*g, pf(700, .8), pb(2500)), t0 + .12)
        somar(y, .5*filtrar(impacto(.012, .002), pa(1500)), t0 - .02)                # estalo da boca
    return y


def porta():
    """Porta pesada de madeira: trinco, rangido das dobradiças (atrito em pulsos) e a batida grave."""
    y = np.zeros(int(1.25*SR))
    somar(y, filtrar(impacto(.05, .004), pf(2400, 2)), .01, .5)
    m = int(.55*SR); t = tempo(m); taxa = 38 + 30*np.sin(np.pi*t/.55) + 6*lento(m, 5)
    rang = filtrar(serra(np.cumsum(taxa)/SR, taxa/SR)*(1 + .3*ruido(m)), banco((420, 6, 1), (1150, 8, .7), (2300, 6, .3)))
    somar(y, rang*np.sin(np.pi*t/.55)**.7, .08, 1.2)
    t = tempo(int(.45*SR))
    batida = .5*np.sin(PI2*72*t)*np.exp(-t/.09) + .6*np.sin(PI2*138*t)*np.exp(-t/.05) + 2.5*filtrar(impacto(.45, .03), pb(700), pb(1500))
    somar(y, batida, .68)
    return y


def papel():
    """Desdobrar papel: ruído agudo modulado por estalidos esparsos, em dois gestos."""
    n = int(.9*SR); estalos = np.zeros(n)
    k = R.integers(0, n, 130); estalos[k] = R.exponential(1, len(k))**2
    env = filtrar(estalos, pb(250)) + .02
    return filtrar(ruido(n), pa(1800), pb(9000))*np.abs(env)*curva(n, (0, 0), (.1, 1), (.4, .5), (.55, .3), (.7, 1), (1, 0))


def relogio():
    """Relógio de bolso: 5 batidas por segundo, tique e taque alternados, cada um com o duplo contato do escape."""
    y = np.zeros(2*SR)
    for k in range(10):
        f = (4300, 3500)[k % 2]
        tique = modos(.03, [(f, .004, 1), (1.9*f, .003, .5), (.47*f, .006, .3)])
        somar(tique, .5*filtrar(impacto(.01, .0008), pa(2500)))
        somar(y, tique, .02 + .2*k, (1, .75)[k % 2]); somar(y, tique, .032 + .2*k, .35)
    return y


def coracao():
    """Um batimento cardíaco: duas pancadas graves ("tum-tum"), com harmônicos para soar em caixas pequenas."""
    y = np.zeros(int(.75*SR))
    for t0, f, d, g in ((.03, 52, .16, 1), (.33, 66, .12, .75)):
        t = tempo(int(2.2*d*SR))
        b = np.sin(PI2*f*t)*np.exp(-t/(d/3)) + .8*np.sin(PI2*2.1*f*t)*np.exp(-t/(d/4)) + .4*np.sin(PI2*3.3*f*t)*np.exp(-t/(d/5))
        somar(y, b*(1 - np.exp(-t/.006)), t0, g)
    return filtrar(y, pb(400))


def agua():
    """Pedra/corpo caindo na água: pancada grave, bolha da cavidade, coroa de respingos e gotas voltando."""
    n = int(1.5*SR); t = tempo(n)
    y = 1.2*np.sin(PI2*np.cumsum(70 + 160*np.exp(-t/.05))/SR)*np.exp(-t/.07)
    y += .8*filtrar(ruido(n), pa(700), pb(6000))*(np.exp(-t/.22) - np.exp(-t/.012))*np.clip(1 + .6*lento(n, 30), 0, None)
    tb = tempo(int(.14*SR))
    somar(y, np.sin(PI2*np.cumsum(240*(1 + 1.2*tb/.14))/SR)*np.sin(np.pi*tb/.14)**2, .1, .7)
    for _ in range(14):
        d = R.uniform(.02, .05); tg = tempo(int(d*SR))
        somar(y, np.sin(PI2*R.uniform(700, 2600)*tg*(1 + .3*tg/d))*np.sin(np.pi*tg/d)**2, R.uniform(.15, 1.3), R.uniform(.08, .3))
    return y


def laco():
    """Estalo de corda/armadilha: chicotada seca, corda grossa vibrando curto e fibras rangendo."""
    n = int(.45*SR); t = tempo(n)
    corda = modos(.45, [(135, .06, 1), (272, .045, .6), (410, .03, .4), (690, .02, .3)])
    fibras = filtrar(ruido(n), pf(2500, 1))*np.exp(-t/.05)*np.clip(lento(n, 60), 0, None)
    return filtrar(impacto(.45, .004), pa(1500)) + .5*corda + .4*fibras


# ───────────────────────── finalização, conferência e tabela ─────────────────────────
def finalizar(x, laco_, rms_alvo=-20.0):
    """Tira DC e acerta o nível. Laços: RMS no alvo e limitador em −4 dBFS. Efeitos: 5 ms de fade e pico em −4,5 dBFS."""
    if not laco_:
        k = int(.005*SR); e = np.ones(len(x)); e[:k] = np.linspace(0, 1, k); e[-k:] = np.linspace(1, 0, k)
        x = e*(x - (e*x).sum()/(e*e).sum())                          # média zero mesmo depois do fade
        return x*10**(-4.5/20)/np.abs(x).max()
    x = x - x.mean(0)
    x = filtrar(x, pa(22), laco=True)
    for _ in range(2):
        rms = db(np.sqrt((x*x).mean()))
        if x.ndim == 2: rms = (rms + db(np.sqrt(((x.sum(1)/np.sqrt(2))**2).mean())))/2    # meio-termo entre canal e soma mono
        x = limitar(x*10**((rms_alvo - rms)/20), 10**(-4/20))
    return x


def decodificar(arq, canais):
    bruto = subprocess.run(['ffmpeg', '-v', 'error', '-i', arq, '-f', 'f32le', '-ac', str(canais), '-ar', str(SR), '-'],
                           check=True, capture_output=True).stdout
    return np.frombuffer(bruto, '<f4').reshape(-1, canais).astype(float)


def conferir(nome, arq):
    """Decodifica o OGG e mede. Devolve (linha da tabela, lista de problemas)."""
    _, _, _, laco_, canais, (dmin, dmax) = FAIXAS[nome][:6]
    real = int(subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'stream=channels', '-of', 'csv=p=0', arq],
                              check=True, capture_output=True, text=True).stdout.strip())
    x = decodificar(arq, real); mono = decodificar(arq, 1)[:, 0]             # mono: a soma que o ffmpeg faz (L+R)/√2
    dur, pico = len(x)/SR, db(max(np.abs(x).max(), np.abs(mono).max()))
    rms, rms_c = db(np.sqrt((mono*mono).mean())), db(np.sqrt((x*x).mean()))
    erros = [] if real == canais else [f'canais={real}']
    if not dmin <= dur <= dmax: erros.append('duração')
    if pico > -3 or (not laco_ and pico < -6): erros.append('pico')
    if min(rms, rms_c) < -45 or (laco_ and not -22.5 <= min(rms, rms_c) <= max(rms, rms_c) <= -17.5): erros.append('rms')
    if abs(mono.mean()) > 1e-3: erros.append('dc')
    emenda = ''
    if laco_:       # emenda fim→início: salto menor que o p99,9 dos saltos entre amostras e 2ª diferença menor que a maior do arquivo
        d1, d2 = np.abs(np.diff(x, axis=0)), np.abs(np.diff(x, 2, axis=0))
        s1 = np.abs(x[0] - x[-1]).max(); s2 = max(np.abs(x[0] - 2*x[-1] + x[-2]).max(), np.abs(x[1] - 2*x[0] + x[-1]).max())
        emenda = f'{db(s1):6.1f} {db(s2):6.1f}  ({db(np.percentile(d1, 99.9)):6.1f} {db(d2.max()):6.1f})'
        if s1 > max(np.percentile(d1, 99.9), 1e-3) or s2 > max(d2.max(), 1e-3): erros.append('emenda')
    linha = f'{arq.parent.name + "/" + arq.name:24s} {dur:7.2f} {real:3d} {pico:7.2f} {rms:7.2f} {rms_c:7.2f}  {emenda}'
    return linha + ('   ← ' + ', '.join(erros) if erros else ''), erros


def gerar(nome):
    """Sintetiza, finaliza, grava WAV temporário, codifica em OGG e confere uma faixa."""
    global R
    pasta, func, args, laco_, canais = FAIXAS[nome][:5]
    R = np.random.default_rng([SEMENTE, zlib.crc32(nome.encode())])
    x = finalizar(func(*args), laco_, *FAIXAS[nome][6:])
    assert x.ndim == canais, nome
    arq = RAIZ/'assets'/pasta/f'{nome}.ogg'
    with tempfile.TemporaryDirectory() as tmp:
        for _ in range(3):                    # o Vorbis mexe um pouco no pico: mede o decodificado e corrige o ganho
            with wave.open(f'{tmp}/x.wav', 'wb') as w:
                w.setnchannels(canais); w.setsampwidth(2); w.setframerate(SR)
                w.writeframes((np.clip(x, -1, 1)*32767).round().astype('<i2').tobytes())
            subprocess.run(['ffmpeg', '-y', '-v', 'error', '-i', f'{tmp}/x.wav', '-c:a', 'libvorbis', '-q:a', '4',
                            '-fflags', '+bitexact', arq], check=True)      # bitexact: sem serial aleatório, arquivo idêntico a cada vez
            pico = db(np.abs(decodificar(arq, canais)).max())
            if (pico <= -3.3 if laco_ else abs(pico + 4.5) <= .7): break
            x = x*10**((-4.5 - pico)/20)
    return conferir(nome, arq)


H, M, V = 1.0, 1.17, 1.03     # escala do trato vocal: homem, mulher, velho
FAIXAS = {
    # nome:        (pasta,    função,  argumentos,  laço, canais, (duração mínima, máxima em s)[, RMS alvo])
    'tema':        ('musica', tema, (), True, 2, (99, 101)),
    'calma':       ('musica', calma, (), True, 2, (89, 91)),
    'realejo':     ('musica', realejo, (), True, 1, (59, 61)),
    'sanfona':     ('musica', sanfona, (), True, 1, (59, 61)),
    'coro':        ('musica', coro, (), True, 1, (69, 71)),
    'valsa':       ('musica', valsa, (), True, 1, (59, 61)),
    'cidade':      ('som', cidade, (), True, 2, (29, 31)),
    'noite':       ('som', noite, (), True, 2, (29, 31), -22.0),
    'multidao':    ('som', multidao, (), True, 1, (19, 21)),
    'cascos':      ('som', cascos, (), True, 1, (3.9, 4.1)),
    'taberna':     ('som', taberna, (), True, 1, (19, 21)),
    'passo1':      ('som', passo, (1,), False, 1, (.08, .14)),
    'passo2':      ('som', passo, (2,), False, 1, (.08, .14)),
    'passo3':      ('som', passo, (3,), False, 1, (.08, .14)),
    'passo4':      ('som', passo, (4,), False, 1, (.08, .14)),
    #                             duração, sílabas, F0, trato, final, tremor, rouquidão, arrasto
    'fala_h1':     ('som', fala, (1.5, 7, 118, H), False, 1, (1.2, 2.4)),
    'fala_h2':     ('som', fala, (2.0, 9, 102, H, .25), False, 1, (1.2, 2.4)),
    'fala_h3':     ('som', fala, (1.25, 5, 132, H, -.3), False, 1, (1.2, 2.4)),
    'fala_h4':     ('som', fala, (2.35, 11, 98, H), False, 1, (1.2, 2.4)),
    'fala_m1':     ('som', fala, (1.6, 7, 215, M), False, 1, (1.2, 2.4)),
    'fala_m2':     ('som', fala, (2.1, 10, 240, M, .3), False, 1, (1.2, 2.4)),
    'fala_m3':     ('som', fala, (1.3, 5, 195, M, -.25), False, 1, (1.2, 2.4)),
    'fala_velho':  ('som', fala, (2.2, 7, 105, V, -.15, .035, .7), False, 1, (1.2, 2.4)),
    'fala_bebado': ('som', fala, (2.4, 5, 110, H, -.3, 0, .2, 1.0), False, 1, (1.2, 2.4)),
    'ai_h':        ('som', exclama, (.42, [(0, 150), (.2, 215), (1, 120)], [(0, 'a'), (.45, 'a'), (1, 'i')]), False, 1, (.3, .6)),
    'ai_m':        ('som', exclama, (.38, [(0, 300), (.2, 430), (1, 250)], [(0, 'a'), (.4, 'a'), (1, 'i')], M), False, 1, (.3, .6)),
    'grito_h':     ('som', exclama, (.8, [(0, 170), (.15, 260), (.6, 240), (1, 150)], [(0, 'e'), (.5, 'e'), (1, 'i')], H, .6, .35),
                    False, 1, (.75, .85)),
    'relincho':    ('som', relincho, (), False, 1, (1.1, 1.3)),
    'latido':      ('som', latido, (), False, 1, (.5, 1.0)),
    'rosnado':     ('som', rosnado, (), False, 1, (.9, 1.1)),
    'pombos':      ('som', pombos, (), False, 1, (1.4, 1.6)),
    'miado':       ('som', miado, (), False, 1, (.5, 1.0)),
    'sino':        ('som', sino, (), False, 1, (6, 7)),
    'sineta':      ('som', sineta, (), False, 1, (.6, 1.1)),
    'moedas':      ('som', moedas, (), False, 1, (.3, 1.0)),
    'gole':        ('som', gole, (), False, 1, (.6, 1.0)),
    'porta':       ('som', porta, (), False, 1, (1.0, 1.5)),
    'papel':       ('som', papel, (), False, 1, (.7, 1.1)),
    'relogio':     ('som', relogio, (), False, 1, (1.95, 2.05)),
    'coracao':     ('som', coracao, (), False, 1, (.6, .9)),
    'agua':        ('som', agua, (), False, 1, (1.3, 1.7)),
    'laco':        ('som', laco, (), False, 1, (.3, .6)),
}

if __name__ == '__main__':
    nomes = sys.argv[1:] or list(FAIXAS)
    if desconhecidas := [n for n in nomes if n not in FAIXAS]:
        sys.exit(f'faixa desconhecida: {", ".join(desconhecidas)}\ndisponíveis: {" ".join(FAIXAS)}')
    for pasta in ('musica', 'som'): (RAIZ/'assets'/pasta).mkdir(parents=True, exist_ok=True)
    inicio = time.time(); falhas = 0
    print(f'{"arquivo":24s} {"dur(s)":>7s} {"can":>3s} {"pico":>7s} {"rms":>7s} {"rms/can":>7s}  laço: salto e 2ª dif. na emenda (limites), dBFS')
    with multiprocessing.Pool(min(len(nomes), os.cpu_count() or 1)) as fila:
        for linha, erros in fila.imap(gerar, nomes):
            print(linha, flush=True); falhas += bool(erros)
    print(f'{len(nomes)} faixas em {time.time() - inicio:.1f} s' + (f'; {falhas} fora da especificação' if falhas else ''))
    sys.exit(bool(falhas))
