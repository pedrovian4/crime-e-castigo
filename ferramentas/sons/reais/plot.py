"""Envelope em ASCII: plot.py apelido ss t [af] [passo]"""
import os, sys, glob, numpy as np
from comum import *
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))
ap=sys.argv[1]; ss=float(sys.argv[2]); t=float(sys.argv[3]); af=sys.argv[4] if len(sys.argv)>4 and sys.argv[4] else None
passo=float(sys.argv[5]) if len(sys.argv)>5 else 0.02; larg=100
x = decodifica(glob.glob(f'{B}/bruto/{ap}/a.*')[0], ss=ss, t=t, af=af)
n=int(passo*SR); e=20*np.log10(np.sqrt(np.add.reduceat(x**2, np.arange(0,len(x),n))/n)+1e-9)
lo,hi=np.percentile(e,5), e.max()
chars=' .:-=+*#%@'
s=''.join(chars[int(np.clip((v-lo)/(hi-lo+1e-9)*9,0,9))] for v in e)
clip=np.mean(np.abs(x)>0.985)
print(f'{ap} {ss}-{ss+t}s af={af} faixa {lo:.0f}..{hi:.0f} dB, {passo*1000:.0f} ms/char, dur={len(x)/SR:.2f}s, amostras >=0.985: {100*clip:.3f}%')
for i in range(0,len(s),larg): print(f'{ss+i*passo:7.2f} |{s[i:i+larg]}|')
