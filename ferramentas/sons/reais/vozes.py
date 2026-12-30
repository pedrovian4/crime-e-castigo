"""Escolhe frases e gera fala_*.ogg, multidao.ogg e taberna.ogg."""
import os, sys, json, numpy as np
from comum import *
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))
HOMENS = ['h_tovarisch', 'h_anyanov', 'h_yakovlev', 'h_chulsky']
MULHERES = ['m_solokha', 'm_ponomarenko', 'x_xenium', 'm_grinberrg']
banco = {L: json.load(open(f'{B}/_tmp/frases/{L}.json'))['frases'] for L in HOMENS + MULHERES}

def carrega(fz): return np.load(fz['arq']).astype(np.float64)

def qualidade(fz):
    """Bordas silenciosas (dentro da pausa) e bastante voz: devolve (ok, snr_borda)."""
    x = carrega(fz)
    r = np.sqrt(np.mean(x**2))
    b0 = np.sqrt(np.mean(x[:int(0.03*SR)]**2)); b1 = np.sqrt(np.mean(x[-int(0.05*SR):]**2))
    snr = db(r) - db(max(b0, b1))
    return (snr > 22 and fz['nvoz'] >= 25), snr

for L, fr in banco.items():
    for fz in fr: fz['ok'], fz['snr'] = qualidade(fz); fz['leitor'] = L; fz['tot'] = fz['b'] - fz['a']

usadas = set()
FAIXA = {L: np.percentile([f['f0'] for f in fr if f['ok']], [15, 50, 85]) for L, fr in banco.items()}
def escolhe(L, n, dmax=2.75, dmin=1.25, f0max=None, f0min=None, ordem=None, central=True):
    if central and f0max is None and f0min is None: f0min, f0max = FAIXA[L][0], FAIXA[L][2]
    c = [f for f in banco[L] if f['ok'] and dmin <= f['tot'] <= dmax and f['arq'] not in usadas
         and (f0max is None or f['f0'] <= f0max) and (f0min is None or f['f0'] >= f0min)]
    # prefere frases cercadas por pausas longas (fim de oração) e bordas limpas
    key = ordem or (lambda f: -(min(f['pausa_antes'], 1.0) + min(f['pausa_depois'], 1.0) + f['snr']/40))
    c.sort(key=key)
    top = c[:max(n*3, n)]
    top.sort(key=lambda f: f['ini'])
    # espalha ao longo da gravação
    idx = np.linspace(0, len(top)-1, n).round().astype(int) if len(top) >= n else range(len(top))
    sel = [top[i] for i in dict.fromkeys(idx)]
    for f in sel: usadas.add(f['arq'])
    return sel

def finaliza(x, nome, af=None):
    if af: x = filtra(x, af)
    x = fade(norm_pico(x - np.mean(x), -3.0), 8, 10)
    grava(x, f'{B}/{nome}.ogg')

log = []
# --- homens
plano = [('h_tovarisch', 3, None), ('h_anyanov', 3, None), ('h_yakovlev', 2, None), ('h_chulsky', 2, 165)]
sel = {L: escolhe(L, n, f0max=fm) for L, n, fm in plano}
ordem = ['h_tovarisch', 'h_anyanov', 'h_yakovlev', 'h_chulsky', 'h_tovarisch', 'h_anyanov', 'h_yakovlev', 'h_chulsky', 'h_tovarisch', 'h_anyanov']
cont = {L: 0 for L in sel}
for i, L in enumerate(ordem, 1):
    fz = sel[L][cont[L]]; cont[L] += 1
    finaliza(carrega(fz), f'fala_h{i}'); log.append((f'fala_h{i}', L, fz))
# --- mulheres
plano = [('m_solokha', 2), ('m_ponomarenko', 2), ('x_xenium', 1), ('m_grinberrg', 1)]
sel = {L: escolhe(L, n) for L, n in plano}
ordem = ['m_solokha', 'm_ponomarenko', 'x_xenium', 'm_grinberrg', 'm_solokha', 'm_ponomarenko']
cont = {L: 0 for L in sel}
for i, L in enumerate(ordem, 1):
    fz = sel[L][cont[L]]; cont[L] += 1
    finaliza(carrega(fz), f'fala_m{i}'); log.append((f'fala_m{i}', L, fz))
# --- velhos: voz grave, tom -8 % e andamento 0,92 (asetrate faz os dois de uma vez)
AF_VELHO = 'asetrate=44100*0.92,aresample=44100'
for i, L in enumerate(['h_tovarisch', 'h_anyanov'], 1):
    fz = escolhe(L, 1, dmax=2.5, dmin=1.3, central=False, ordem=lambda f: f['f0'] - 20*min(f['pausa_antes'], f['pausa_depois'], 0.6))[0]
    finaliza(carrega(fz), f'fala_velho{i}', AF_VELHO); log.append((f'fala_velho{i}', L, fz))
# --- crianças: voz feminina aguda, tom +18 %
AF_CRI = f'asetrate=44100*1.18,aresample=44100,atempo={1/1.18*1.05:.5f}'
for i, L in enumerate(['m_solokha', 'm_ponomarenko'], 1):
    fz = escolhe(L, 1, dmax=2.75, dmin=1.4, f0min=FAIXA[L][1], f0max=FAIXA[L][2])[0]
    finaliza(carrega(fz), f'fala_crianca{i}', AF_CRI); log.append((f'fala_crianca{i}', L, fz))
for nome, L, fz in log:
    print(f"{nome:15s} {L:14s} t={fz['ini']:7.2f}-{fz['fim']:7.2f} dur={fz['tot']:.2f} f0={fz['f0']:.0f} pausas={fz['pausa_antes']:.2f}/{fz['pausa_depois']:.2f} snr_borda={fz['snr']:.0f}")
json.dump([(n, L, fz) for n, L, fz in log], open(f'{B}/_tmp/falas_log.json', 'w'), indent=1)

# ---------------- burburinho (laço circular) ----------------
def circ_filtra(x, af):
    """Filtra um laço de forma circular: processa duas voltas e fica com a segunda."""
    y = filtra(np.concatenate([x, x]), af)
    return y[len(x):2*len(x)]

def burburinho(nome, leitores, dur, nfr, lp, eco, semente, af_fundo, desloc, g_fundo_db=-7.0):
    N = int(dur*SR)
    rng = np.random.default_rng(semente)
    # sorteia frases equilibrando os leitores; prefere as mais longas (mais sobreposição)
    por = {L: sorted([f for f in banco[L] if f['ok'] and (L != 'h_chulsky' or f['f0'] <= 175)], key=lambda f: -f['tot']) for L in leitores}
    por = {L: v[:max(12, len(v)*2//3)] for L, v in por.items()}
    escolhidas = []
    k = 0
    while len(escolhidas) < nfr:
        L = leitores[k % len(leitores)]; k += 1
        if not por[L]: continue
        escolhidas.append(por[L].pop(int(rng.integers(len(por[L])))))
    af = f'highpass=f=110,{lp},{eco}'
    vozes = []
    for f in escolhidas:
        x = fade(carrega(f), 25, 40)
        x = np.concatenate([x, np.zeros(int(0.6*SR))])        # espaço para a cauda do eco
        y = filtra(x, af)
        y = y / (np.sqrt(np.mean(y[:len(x)-int(0.6*SR)]**2)) + 1e-9)
        vozes.append(fade(y, 5, 60))
    passo = int(0.01*SR)
    envs = [np.add.reduceat(v**2, np.arange(0, len(v), passo)) for v in vozes]
    W = N // passo
    gf2 = 10**(g_fundo_db/10)
    dw = [int(d*SR)//passo for d in desloc]
    ker = np.ones(30)/30                                       # janelas de 300 ms
    def suav(row): return np.convolve(np.concatenate([row[-30:], row, row[:30]]), ker, 'same')[30:-30]
    melhor = None
    for tent in range(300):
        r = np.random.default_rng(semente*1000 + tent)
        base = (np.arange(nfr) + r.random(nfr)) / nfr * N     # estratificado: sem buracos
        r.shuffle(base)
        g = 10**(r.uniform(-6, 0, nfr)/20)
        E = np.zeros((nfr, W))
        for i, (e, t, gi) in enumerate(zip(envs, base, g)):
            idx = (int(t)//passo + np.arange(len(e))) % W
            np.add.at(E[i], idx, e*gi*gi)
        Es = np.array([suav(row) for row in E])
        frente = Es.sum(0)
        tot = frente + gf2*sum(np.roll(frente, d) for d in dw) + 1e-12
        dom = Es.max(0)/tot
        custo = np.mean(dom > 0.5) + np.mean(dom) + 0.5*np.std(10*np.log10(tot))/6
        if melhor is None or custo < melhor[0]:
            melhor = (custo, base.copy(), g.copy(), float(np.mean(dom > 0.5)), float(np.mean(dom)), float(np.max(dom)), float(np.std(10*np.log10(tot))))
    custo, base, g, pdom, mdom, maxdom, sd = melhor
    mix = np.zeros(N)
    for v, t, gi in zip(vozes, base, g):
        idx = (int(t) + np.arange(len(v))) % N
        np.add.at(mix, idx, v*gi)
    # fundo distante: o próprio burburinho deslocado no laço, mais abafado e reverberado
    fundo = circ_filtra(mix, af_fundo)
    fundo *= np.sqrt(np.mean(mix**2)/np.mean(fundo**2))
    total = mix + 10**(g_fundo_db/20)*sum(np.roll(fundo, int(d*SR)) for d in desloc)
    total = norm_rms(total - total.mean(), -20.0, teto=-3.0)
    est, salto, rot = grava_laco_circular(total, f'{B}/{nome}.ogg')
    print(f'  {nome}: emenda na rotação {rot/SR:.2f}s, estalo/máx interno {est:.2f}, salto {salto:.4f}')
    nl = {}
    for f in escolhidas: nl[f['leitor']] = nl.get(f['leitor'], 0) + 1
    print(f'{nome}: {nfr} frases {nl} | janelas (300 ms) com 1 voz >50% da energia: {100*pdom:.1f}% | dominância média {mdom:.2f} máx {maxdom:.2f} | desvio do nível {sd:.1f} dB')

ECO = 'aecho=0.85:0.75:47|83|131:0.28|0.2|0.13'
burburinho('multidao', HOMENS + MULHERES, 24.0, 60, 'lowpass=f=3500', ECO, 7,
           'lowpass=f=1800,aecho=0.8:0.85:113|197|293:0.4|0.3|0.2', [5.37, 11.91, 17.23])
burburinho('taberna', HOMENS, 20.0, 52, 'lowpass=f=1200,lowpass=f=1200', 'aecho=0.85:0.8:31|59|97:0.3|0.22|0.15', 11,
           'lowpass=f=700,aecho=0.8:0.85:89|151|233:0.4|0.3|0.2', [4.43, 9.87, 14.71])
