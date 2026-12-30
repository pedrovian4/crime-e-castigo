"""Acha frases inteiras entre pausas (silencedetect) em cada leitura e guarda em _tmp/frases."""
import sys, os, json, numpy as np
from comum import *
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))
leitores = sys.argv[1:]
for L in leitores:
    src = f'{B}/bruto/{L}/a.mp3'
    mx, mean = pico_arquivo(src)
    ganho = -1.0 - mx           # normaliza pico a -1 dBFS antes de detectar pausas
    pre = f'highpass=f=70,volume={ganho:.2f}dB'
    sil = silencios(src, pre=pre)
    x = decodifica(src, af=pre)
    dur = len(x)/SR
    f0, nv = f0_mediana(x[int(60*SR):int(min(dur-30, 180)*SR)])
    frases = []
    for (s0, e0), (s1, e1) in zip(sil[:-1], sil[1:]):
        ini, fim = e0, s1            # fala entre o fim de uma pausa e o início da próxima
        d = fim - ini
        if ini < 60 or fim > dur - 30: continue
        if not (1.2 <= d <= 2.8): continue
        pa, pd = e0 - s0, e1 - s1    # pausa antes / depois
        frases.append(dict(ini=ini, fim=fim, dur=d, pausa_antes=pa, pausa_depois=pd))
    # recorte com margem dentro das pausas vizinhas
    out = []
    for i, fz in enumerate(frases):
        a = fz['ini'] - min(0.06, fz['pausa_antes']/2)
        b = fz['fim'] + min(0.12, fz['pausa_depois']/2)
        seg = x[int(a*SR):int(b*SR)]
        fz['f0'], fz['nvoz'] = f0_mediana(seg)
        fz['rms'] = rms_db(seg); fz['a'] = a; fz['b'] = b
        fz['arq'] = f'{B}/_tmp/frases/{L}_{i:03d}.npy'
        np.save(fz['arq'], seg.astype(np.float32))
        out.append(fz)
    json.dump(dict(leitor=L, f0=f0, dur=dur, ganho=ganho, frases=out), open(f'{B}/_tmp/frases/{L}.json', 'w'), indent=1)
    boas = [f for f in out if f['pausa_antes'] >= 0.4 and f['pausa_depois'] >= 0.4]
    print(f'{L}: dur={dur:.0f}s pico={mx} media={mean} f0={f0:.0f}Hz ({nv} quadros) pausas={len(sil)} frases={len(out)} com_pausa_longa={len(boas)}')
