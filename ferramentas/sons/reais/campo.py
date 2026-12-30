"""Gera os efeitos de gravações de campo. Uso: campo.py nome1 nome2 ... (ou 'tudo')."""
import sys, glob, os, numpy as np
from comum import *
from eventos import eventos
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))

def bruto(ap, af=None):
    fs = glob.glob(f'{B}/bruto/{ap}/a.*')
    if not fs: raise FileNotFoundError(ap)
    return decodifica(fs[0], af=af)
def trecho(x, a, b): return x[int(a*SR):int(b*SR)].copy()
def curto(x, nome, fin=8, fout=10, alvo=-3.0):
    x = x - np.mean(x)
    x = norm_pico(fade(x, fin, fout), alvo)
    grava(x, f'{B}/{nome}.ogg')
    # o Vorbis pode mexer um pouco no pico: mede o resultado e corrige o ganho uma vez
    p = pico_db(decodifica(f'{B}/{nome}.ogg'))
    if abs(p - alvo) > 0.4: grava(x*10**((alvo - p)/20), f'{B}/{nome}.ogg')
    print(f'{nome}: {len(x)/SR:.2f}s')
def fade_longo(x, s_in=0.0, s_out=0.0):
    x = x.copy()
    ni, no = int(s_in*SR), int(s_out*SR)
    if ni: x[:ni] *= np.sin(np.linspace(0, np.pi/2, ni))**2
    if no: x[-no:] *= np.cos(np.linspace(0, np.pi/2, no))**2
    return x
def nivela(x, jan=1.5, max_db=8):
    """Achata variações lentas de nível (ex.: aproximação/afastamento) sem mexer na dinâmica curta."""
    n = int(jan*SR)
    p = np.concatenate([x[n//2:0:-1], x, x[-2:-n//2-2:-1]])**2
    c = np.cumsum(np.concatenate([[0.0], p]))
    env = np.sqrt((c[n:] - c[:-n])[:len(x)]/n + 1e-12)
    g = np.clip(np.median(env)/env, 10**(-max_db/20), 10**(max_db/20))
    return x*g
def laco_crossfade(x, a, b, cf):
    """Laço x[a:b] cuja cauda é misturada (potência constante) com o trecho imediatamente anterior a 'a'."""
    ia, ib, n = int(a*SR), int(b*SR), int(cf*SR)
    assert ia - n >= 0
    y = x[ia:ib].copy()
    t = np.linspace(0, np.pi/2, n)
    y[-n:] = y[-n:]*np.cos(t) + x[ia-n:ia]*np.sin(t)
    return y
def laco(x, nome, alvo=-20.0, teto=-4.0):
    x = norm_rms(x - np.mean(x), alvo, teto=teto)
    grava(x, f'{B}/{nome}.ogg'); print(f'{nome}: {len(x)/SR:.2f}s (laço)')
def onsets(x, a, b, hp_env=0.01, min_gap=0.12, k=6.0):
    """Instantes (s) em que o envelope de 5 ms sobe 'k' dB em relação aos 30 ms anteriores."""
    n = int(0.005*SR)
    seg = x[int(a*SR):int(b*SR)]
    e = 20*np.log10(np.sqrt(np.add.reduceat(seg**2, np.arange(0, len(seg), n))/n) + 1e-9)
    out = []
    for i in range(6, len(e)):
        if e[i] - np.max(e[i-6:i-1]) > k and e[i] > np.percentile(e, 60):
            t = a + i*0.005
            if not out or t - out[-1] > min_gap: out.append(t)
    return out

def relincho():
    x = bruto('hinnik', 'highpass=f=140')
    curto(trecho(x, 31.02, 32.92), 'relincho', 10, 120)
def latido():
    x = bruto('latido', 'highpass=f=80')
    curto(trecho(x, 1.09, 2.20), 'latido', 8, 60)
def miado():
    x = bruto('miado', 'highpass=f=100')
    curto(trecho(x, 0.0, 1.27), 'miado', 10, 60)
def sino():
    x = bruto('bourdon', 'highpass=f=40')
    # ataque exato: maior salto do envelope perto de 95,5 s
    on = onsets(x, 95.0, 96.0, k=5.0)
    t0 = (on[0] if on else 95.5) - 0.03
    y = trecho(x, t0, 100.20)
    y = fade_longo(y, 0.0, 1.3)
    print(f'  sino: ataque em {t0+0.03:.3f}s')
    curto(y, 'sino', 8, 10)
def sinos():
    # o repique não tem energia abaixo de ~150 Hz (só o ronco ambiente da cidade): corta os graves;
    # termina logo após a última badalada, antes de sobrar só o ruído ambiente
    x = bruto('omsk', 'highpass=f=140,highpass=f=140')
    y = fade_longo(trecho(x, 388.0, 411.0), 0.5, 2.2)
    curto(y, 'sinos', 8, 10)
def passos():
    x = bruto('passos_klinkers', 'highpass=f=110,lowpass=f=9000')
    evs, piso = eventos(x, 14)
    # passos = eventos fortes; junta eventos colados (calcanhar + sola) e exige isolamento
    cand = []
    for a, b, p, r in evs:
        if cand and a - cand[-1][0] < 0.25: continue
        cand.append((a, p))
    bons = []
    for i, (a, p) in enumerate(cand):
        ant = a - cand[i-1][0] if i else 9; prox = cand[i+1][0] - a if i+1 < len(cand) else 9
        if ant > 0.45 and prox > 0.45: bons.append((p, a))
    bons.sort(reverse=True)
    esc = sorted(a for p, a in bons[:4])
    for i, a in enumerate(esc, 1):
        y = trecho(x, a - 0.015, a + 0.175)
        # cauda com fade longo: esconde o ruído de fundo após o impacto
        y = fade_longo(y, 0.0, 0.09)
        print(f'  passo{i}: evento em {a:.2f}s, relação pico/piso {20*np.log10(np.max(np.abs(y))+1e-9) - piso:.0f} dB')
        curto(y, f'passo{i}', 6, 10)
def pombos():
    x = bruto('duiven', 'highpass=f=500')
    curto(trecho(x, 88.45, 90.00), 'pombos', 30, 150)
def cascos():
    x = bruto('paard_kasseien', 'highpass=f=90')
    x = nivela(x, 2.0, 10)
    on = onsets(x, 11.0, 19.0, k=7.0, min_gap=0.15)
    print('  cascos: batidas', ' '.join(f'{t:.2f}' for t in on))
    # andadura a passo = 4 batidas por passada; laço de 5 passadas começando logo antes de uma batida
    a = on[0] - 0.035; b = on[20] - 0.035
    laco(laco_crossfade(x, a, b, 0.030), 'cascos')

def cascos_carroca():
    # charrete passando a passo (cascos + rodas): textura irregular, emenda por crossfade mais longo
    x = nivela(bruto('rijtuig_voorbij', 'highpass=f=100'), 3.0, 6)
    laco(laco_crossfade(x, 41.50, 41.50 + 7.12, 0.12), 'cascos_carroca')
def porta():
    x = bruto('kerkdeur', 'highpass=f=50')
    abre = fade_longo(trecho(x, 0.93, 2.70), 0.0, 0.5)
    fecha = fade_longo(trecho(x, 9.58, 12.10), 0.0, 0.6)
    # o trecho de silêncio (~7 s) entre abrir e fechar foi encurtado: a batida entra sobre a cauda da abertura
    n = int(0.25*SR)
    y = np.concatenate([abre[:-n], abre[-n:] + fecha[:n], fecha[n:]])
    curto(y, 'porta', 8, 10)
def moedas():
    x = bruto('moedas_palma', 'highpass=f=150')
    curto(trecho(x, 0.28, 1.78), 'moedas', 8, 50)
def papel():
    x = bruto('pagina', 'highpass=f=120')
    curto(trecho(x, 0.95, 2.68), 'papel', 20, 120)
def agua():
    x = bruto('banho', 'highpass=f=80')
    on = onsets(x, 3.2, 4.0, k=6.0)
    t0 = (on[0] if on else 3.5) - 0.04
    print(f'  agua: início em {t0+0.04:.2f}s')
    curto(trecho(x, t0, t0 + 1.45), 'agua', 8, 350)
def gole():
    x = bruto('beber', 'highpass=f=100')
    curto(trecho(x, 20.43, 21.78), 'gole', 15, 120)
def canal():
    x = nivela(bruto('klotsen', 'highpass=f=60'), 4.0, 4)
    laco(laco_crossfade(x, 18.5, 34.5, 1.5), 'canal')
def vento():
    x = bruto('ruisen', 'highpass=f=150,highpass=f=150,bandreject=f=97:width_type=h:w=14')
    x = nivela(x, 4.0, 5)
    laco(laco_crossfade(x, 40.0, 58.0, 2.0), 'vento')

FUN = dict(relincho=relincho, latido=latido, miado=miado, sino=sino, sinos=sinos, passos=passos, pombos=pombos, cascos=cascos,
           cascos_carroca=cascos_carroca, porta=porta, moedas=moedas, papel=papel, agua=agua, gole=gole, canal=canal, vento=vento)
if __name__ == '__main__':
    nomes = sys.argv[1:]
    if nomes == ['tudo']: nomes = list(FUN)
    for n in nomes: FUN[n]()
