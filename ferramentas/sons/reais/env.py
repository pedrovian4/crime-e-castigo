"""Mostra o envelope (dB por janela) e energia por banda de um arquivo, para 'enxergar' a gravação."""
import os, sys, glob, numpy as np
from comum import *
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))
ap = sys.argv[1]; win = float(sys.argv[2]) if len(sys.argv) > 2 else 1.0
ss = float(sys.argv[3]) if len(sys.argv) > 3 else None; t = float(sys.argv[4]) if len(sys.argv) > 4 else None
f = glob.glob(f'{B}/bruto/{ap}/a.*')[0]
x = decodifica(f, ss=ss, t=t)
n = int(win*SR)
print(f'{ap}: {len(x)/SR:.2f}s pico {pico_db(x):.1f} rms {rms_db(x):.1f}')
def banda(seg, lo, hi):
    F = np.abs(np.fft.rfft(seg))**2; fr = np.fft.rfftfreq(len(seg), 1/SR)
    return 10*np.log10(F[(fr >= lo) & (fr < hi)].sum()/len(seg)**2*2 + 1e-20)
linhas = []
for i in range(0, len(x)-n+1, n):
    seg = x[i:i+n]
    linhas.append((i/SR + (ss or 0), rms_db(seg), pico_db(seg), banda(seg, 20, 150), banda(seg, 150, 1000), banda(seg, 1000, 4000), banda(seg, 4000, 16000)))
print('   t     rms   pico | <150  150-1k  1k-4k  4k-16k')
for l in linhas: print(f'{l[0]:7.2f} {l[1]:6.1f} {l[2]:6.1f} | {l[3]:5.0f} {l[4]:6.0f} {l[5]:6.0f} {l[6]:6.0f}')
