"""Lista eventos (trechos acima do piso de ruído) de uma gravação: início, duração, pico, centróide espectral."""
import os, sys, glob, numpy as np
from comum import *
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))
def eventos(x, limiar_db=12, passo=0.01, junta=0.05, hp=None):
    """Devolve [(ini, fim, pico_db, rms_db)] de trechos cujo envelope (10 ms) passa 'limiar_db' acima do piso (mediana)."""
    n = int(passo*SR)
    e = np.sqrt(np.add.reduceat(x**2, np.arange(0, len(x), n))/n) + 1e-9
    edb = 20*np.log10(e)
    piso = np.percentile(edb, 30)
    on = edb > piso + limiar_db
    evs = []; i = 0
    while i < len(on):
        if on[i]:
            j = i
            while j < len(on) and (on[j] or (on[j:j+int(junta/passo)+1].any())): j += 1
            evs.append((i*passo, j*passo, float(edb[i:j].max()), float(10*np.log10(np.mean(e[i:j]**2)))))
            i = j
        else: i += 1
    return evs, piso
if __name__ == '__main__':
    ap = sys.argv[1]; lim = float(sys.argv[2]) if len(sys.argv) > 2 else 12
    ss = float(sys.argv[3]) if len(sys.argv) > 3 else None; t = float(sys.argv[4]) if len(sys.argv) > 4 else None
    af = sys.argv[5] if len(sys.argv) > 5 else None
    f = glob.glob(f'{B}/bruto/{ap}/a.*')[0]
    x = decodifica(f, ss=ss, t=t, af=af)
    evs, piso = eventos(x, lim)
    print(f'{ap}: {len(x)/SR:.1f}s piso {piso:.1f} dB, {len(evs)} eventos')
    ant = None
    for a, b, p, r in evs:
        seg = x[int(a*SR):int(b*SR)]
        F = np.abs(np.fft.rfft(seg))**2; fr = np.fft.rfftfreq(len(seg), 1/SR)
        cen = (F*fr).sum()/(F.sum()+1e-20)
        print(f'  {a+(ss or 0):8.2f} dur {b-a:5.2f} pico_env {p:6.1f} rms {r:6.1f} centroide {cen:6.0f} Hz' + (f'  (+{a-ant:.2f}s)' if ant is not None else ''))
        ant = a
