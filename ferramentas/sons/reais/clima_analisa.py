"""'Ouvir' uma gravação pelos números: envelope, bandas, transientes graves (trovão), tons (pássaro/voz/apito).

Uso (o caminho é sempre argumento; rode com python -I):
  clima_analisa.py env <arquivo> [janela_s] [ss] [t] [filtro_ffmpeg]
      por janela: RMS, pico, energia em 6 bandas, centróide, quadros tonais e quadros vozeados
  clima_analisa.py graves <arquivo> [limiar_db] [ss] [t]
      eventos na banda de 25 a 250 Hz acima do piso (candidatos a trovão): início, pico, duração, ataque, centróide
  clima_analisa.py plot <arquivo> ss t [passo_s] [filtro_ffmpeg]
      envelope em ASCII
  clima_analisa.py espectro <arquivo> [ss] [t]
      espectro médio em terços de oitava e picos estreitos (zumbidos, tons)
"""
import sys, os, numpy as np
sys.dont_write_bytecode = True      # não deixa __pycache__ no projeto
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from clima_comum import *
from comum import f0_mediana


def arg(i, conv=float, padrao=None):
    return conv(sys.argv[i]) if len(sys.argv) > i and sys.argv[i] not in ('', '-') else padrao


def cmd_env():
    f = sys.argv[2]; win = arg(3, float, 5.0); ss = arg(4); t = arg(5); af = arg(6, str)
    x = le_baixado(f, af=af, ss=ss, t=t)
    print(f'{f}: {len(x)/SR:.2f}s pico {pico_db(x):.1f} rms {rms_db(x):.1f} dBFS, amostras>=0,985: {100*np.mean(np.abs(x) > 0.985):.4f}%')
    print('      t    rms   pico |  20-80 80-250 250-1k  1k-4k 4k-10k 10k-20k | centr  tonal% voz%  plan')
    n = int(win*SR)
    for i in range(0, len(x) - n + 1, n):
        seg = x[i:i+n]
        b = bandas_db(seg)
        ton = tonalidade(seg)
        # vozeamento: quadros de 40 ms com autocorrelação forte entre 80 e 400 Hz, na banda da voz
        _, nv = f0_mediana(seg, 80, 400)
        nq = max(1, (len(seg) - int(0.04*SR))//int(0.02*SR))
        print(f'{i/SR + (ss or 0):7.1f} {rms_db(seg):6.1f} {pico_db(seg):6.1f} | ' + ' '.join(f'{v:6.0f}' for v in b) +
              f'  | {centroide(seg):5.0f}  {100*np.mean(ton > 0.30):5.1f} {100*nv/nq:4.0f}  {planicidade(seg):.2f}')


def eventos_graves(x, limiar=10.0, passo=0.02, junta=0.6):
    """Eventos na banda grave (25 a 250 Hz). Devolve (lista, piso). Cada evento: ini, fim, t_pico, pico_db, ataque_s."""
    g = filtra(x, 'highpass=f=25,lowpass=f=250,lowpass=f=250')
    e = env_db(g, passo)
    piso = np.percentile(e, 25)
    on = e > piso + limiar
    evs = []; i = 0; nj = int(junta/passo)
    while i < len(on):
        if on[i]:
            j = i
            while j < len(on) and (on[j] or on[j:j+nj+1].any()): j += 1
            k = i + int(np.argmax(e[i:j]))
            # ataque: tempo do último quadro abaixo de (pico - 20 dB) antes do pico até o pico
            a = k
            while a > max(0, i - 50) and e[a] > e[k] - 20: a -= 1
            evs.append(dict(ini=i*passo, fim=j*passo, t_pico=k*passo, pico=float(e[k]), ataque=(k - a)*passo))
            i = j
        else:
            i += 1
    return evs, float(piso)


def cmd_graves():
    f = sys.argv[2]; lim = arg(3, float, 10.0); ss = arg(4); t = arg(5)
    x = le_baixado(f, ss=ss, t=t)
    evs, piso = eventos_graves(x, lim)
    print(f'{f}: {len(x)/SR:.1f}s, piso grave {piso:.1f} dB, {len(evs)} eventos (limiar +{lim} dB)')
    for ev in evs:
        a, b = ev['ini'], ev['fim']
        seg = x[int(a*SR):int(b*SR)]
        pk = x[int(max(0, ev['t_pico'] - 0.15)*SR):int((ev['t_pico'] + 0.25)*SR)]
        bb = bandas_db(pk) if len(pk) > 2048 else [0]*6
        print(f"  {a + (ss or 0):7.2f} a {b + (ss or 0):7.2f} (dur {b - a:5.2f}) pico em {ev['t_pico'] + (ss or 0):7.2f} = {ev['pico']:6.1f} dB "
              f"(+{ev['pico'] - piso:4.1f}) ataque {ev['ataque']:.2f}s centr {centroide(seg):5.0f} Hz | no pico: " +
              ' '.join(f'{v:4.0f}' for v in bb) + f' | pico amostra {pico_db(seg):.1f}')


def cmd_plot():
    f = sys.argv[2]; ss = arg(3); t = arg(4); passo = arg(5, float, 0.05); af = arg(6, str)
    x = le_baixado(f, af=af, ss=ss, t=t)
    e = env_db(x, passo)
    lo, hi = np.percentile(e, 3), e.max()
    chars = ' .:-=+*#%@'
    s = ''.join(chars[int(np.clip((v - lo)/(hi - lo + 1e-9)*9, 0, 9))] for v in e)
    print(f'{f} {ss}+{t}s af={af} faixa {lo:.0f}..{hi:.0f} dB, {passo*1000:.0f} ms/char, dur={len(x)/SR:.2f}s')
    for i in range(0, len(s), 100): print(f'{(ss or 0) + i*passo:7.2f} |{s[i:i+100]}|')


def cmd_espectro():
    f = sys.argv[2]; ss = arg(3); t = arg(4)
    x = le_baixado(f, ss=ss, t=t)
    P, fr = stft_pot(x, 8192, 4096)
    S = P.mean(axis=0)
    print(f'{f}: {len(x)/SR:.1f}s  espectro médio em terços de oitava (dB relativos ao máximo)')
    fc = 25.0; linhas = []
    while fc < 20000:
        k = (fr >= fc/2**(1/6)) & (fr < fc*2**(1/6))
        if k.any(): linhas.append((fc, 10*np.log10(S[k].sum() + 1e-20)))
        fc *= 2**(1/3)
    mx = max(v for _, v in linhas)
    for fc, v in linhas: print(f'  {fc:7.0f} Hz {v - mx:6.1f} ' + '#'*int(max(0, 60 + v - mx)/1.5))
    # picos estreitos: bin que passa 12 dB da mediana local (±40 bins)
    Sd = 10*np.log10(S + 1e-20); picos = []
    for i in range(45, len(S) - 45):
        if fr[i] < 30: continue
        viz = np.median(Sd[i-40:i+41])
        if Sd[i] - viz > 12 and Sd[i] == Sd[i-3:i+4].max(): picos.append((fr[i], Sd[i] - viz))
    print('  picos estreitos (>12 dB sobre a vizinhança):', ', '.join(f'{a:.0f} Hz (+{b:.0f})' for a, b in picos[:25]) or 'nenhum')


if __name__ == '__main__':
    dict(env=cmd_env, graves=cmd_graves, plot=cmd_plot, espectro=cmd_espectro)[sys.argv[1]]()
