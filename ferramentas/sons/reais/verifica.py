"""Verifica todos os .ogg finais: formato, duração, pico, RMS e (para laços) a emenda."""
import sys, os, glob, json, subprocess, numpy as np
from comum import *
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))
LACOS = {'multidao', 'taberna', 'cascos', 'cascos_carroca', 'canal', 'vento'}
ok_tudo = True
for f in sorted(glob.glob(f'{B}/*.ogg')):
    nome = os.path.basename(f)[:-4]
    pr = json.loads(subprocess.run(['/usr/bin/ffprobe', '-v', 'error', '-show_entries', 'stream=codec_name,channels,sample_rate', '-of', 'json', f], capture_output=True, text=True).stdout)['streams'][0]
    x = decodifica(f)
    d = len(x)/SR; p = pico_db(x); r = rms_db(x)
    prob = []
    if (pr['codec_name'], pr['channels'], pr['sample_rate']) != ('vorbis', 1, '44100'): prob.append(f'formato {pr}')
    if p > -1.0: prob.append('pico > -1 dBFS')
    if r < -40: prob.append('RMS < -40 dBFS')
    extra = ''
    if nome in LACOS:
        # emenda: compara o salto fim->início com os saltos típicos entre amostras vizinhas,
        # e o nível/espectro dos 50 ms finais com os 50 ms iniciais
        # emenda: (1) salto fim->início comparado aos saltos típicos entre amostras vizinhas;
        # (2) estalo (2ª diferença) na emenda comparado ao máximo dentro do laço;
        # (3) degrau de energia (quadros de 20 ms, circular) na emenda comparado aos degraus internos
        salto = abs(x[0] - x[-1]); tip = np.percentile(np.abs(np.diff(x)), 99.5)
        est, _ = metrica_emenda(x)
        n = int(0.02*SR); m = len(x)//n
        e = 10*np.log10(np.mean(x[:m*n].reshape(m, n)**2, axis=1) + 1e-12)
        degr = abs(e[0] - e[-1]); p99 = np.percentile(np.abs(np.diff(e)), 99)
        extra = f' | emenda: salto={salto:.4f} (p99,5 vizinhos={tip:.4f}), estalo/máx interno={est:.2f}, degrau={degr:.1f} dB (p99 interno={p99:.1f} dB)'
        if salto > max(2*tip, 0.02) or est > 0.5 or degr > max(6.0, 1.5*p99): prob.append('emenda suspeita')
    else:
        b0 = np.max(np.abs(x[:int(0.002*SR)])); b1 = np.max(np.abs(x[-int(0.002*SR):]))
        extra = f' | bordas {db(b0):.0f}/{db(b1):.0f} dB'
        if max(b0, b1) > 0.05: prob.append('borda sem fade')
    if prob: ok_tudo = False
    print(f"{nome:16s} {d:6.2f}s pico {p:6.1f} dBFS rms {r:6.1f} dBFS{extra} {'OK' if not prob else 'PROBLEMA: ' + '; '.join(prob)}")
print('TUDO OK' if ok_tudo else 'HÁ PROBLEMAS')
