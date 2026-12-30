"""Verifica os sons de clima finais: formato (ffprobe), duração, pico, RMS, emenda dos laços e conteúdo.

Uso: python -I clima_verifica.py <dir_dos_ogg> [--detalhe]

Para os laços (chuva, chuva_forte, ventania) confere a emenda fim->começo no áudio já decodificado do OGG:
  1. salto entre a última e a primeira amostra, comparado aos saltos típicos entre amostras vizinhas;
  2. estalo (2ª diferença) na emenda comparado ao maior estalo dentro do laço;
  3. energia dos 50 ms finais contra os 50 ms iniciais, comparada aos degraus entre quadros vizinhos de 50 ms;
  4. distância espectral (8 bandas) entre esses dois quadros, comparada às distâncias internas;
  5. nível em janelas de 0,5 s nos 3 s de cada lado da emenda (um crossfade errado deixa um buraco ou um calombo).
Para todos descreve o conteúdo por bandas, centróide, quadros tonais (pássaro, apito, voz aguda), quadros
vozeados e transientes graves (trovão dentro do laço de chuva, por exemplo).
"""
import sys, os, json, subprocess, numpy as np
sys.dont_write_bytecode = True      # não deixa __pycache__ no projeto
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from clima_comum import *
from comum import decodifica, metrica_emenda, f0_mediana

ESPERADO = {  # nome: (é laço, duração mínima, duração máxima)
    'chuva': (True, 20, 30), 'chuva_forte': (True, 20, 30), 'ventania': (True, 15, 25),
    'trovao1': (False, 4, 12), 'trovao2': (False, 4, 12), 'trovao3': (False, 4, 12),
}
B8 = [(100, 250), (250, 500), (500, 1000), (1000, 2000), (2000, 4000), (4000, 8000), (8000, 12000), (12000, 18000)]


def quadro_bandas(seg):
    return np.array(bandas_db(seg, B8))


def verifica(dirs, detalhe=False):
    tudo_ok = True
    for nome, (laco, dmin, dmax) in ESPERADO.items():
        f = os.path.join(dirs, nome + '.ogg')
        if not os.path.isfile(f):
            print(f'{nome}: FALTA'); tudo_ok = False; continue
        pr = json.loads(subprocess.run(['/usr/bin/ffprobe', '-v', 'error', '-show_entries',
                                        'stream=codec_name,channels,sample_rate:format=duration', '-of', 'json', f],
                                       capture_output=True, text=True).stdout)
        st = pr['streams'][0]; durp = float(pr['format']['duration'])
        x = decodifica(f)
        d = len(x)/SR; p = pico_db(x); r = rms_db(x)
        prob = []
        if (st['codec_name'], st['channels'], st['sample_rate']) != ('vorbis', 1, '44100'): prob.append(f'formato {st}')
        if not (dmin <= d <= dmax) or abs(d - durp) > 0.05: prob.append(f'duração {d:.2f}s (ffprobe {durp:.2f}s) fora de {dmin}-{dmax}s')
        if p > -1.0: prob.append('pico > -1 dBFS')
        if abs(np.mean(x)) > 1e-3: prob.append('componente contínua (DC)')
        print(f'== {nome}.ogg: {st["codec_name"]} {st["channels"]} canal {st["sample_rate"]} Hz | {d:.2f} s | pico {p:.1f} dBFS | RMS {r:.1f} dBFS | '
              f'{os.path.getsize(f)//1024} KB')
        if laco:
            salto = abs(x[0] - x[-1]); dif = np.abs(np.diff(x))
            est, _ = metrica_emenda(x)
            n = int(0.05*SR); m = len(x)//n
            # quadros de 50 ms alinhados ao FIM do arquivo, para o último quadro acabar exatamente na emenda
            y = x[len(x) - m*n:]
            e = 10*np.log10(np.mean(y.reshape(m, n)**2, axis=1) + 1e-12)
            e_ini = 10*np.log10(np.mean(x[:n]**2) + 1e-12)
            degr = abs(e[-1] - e_ini); dint = np.abs(np.diff(e))
            Q = np.array([quadro_bandas(y[i*n:(i+1)*n]) for i in range(m)])
            dist_int = np.sqrt(np.mean((Q[1:] - Q[:-1])**2, axis=1))
            dist_em = float(np.sqrt(np.mean((Q[-1] - quadro_bandas(x[:n]))**2)))
            print(f'   emenda: última amostra {x[-1]:+.4f}, primeira {x[0]:+.4f}, salto {salto:.4f} (mediana dos saltos vizinhos {np.median(dif):.4f}, '
                  f'p99 {np.percentile(dif, 99):.4f})')
            print(f'   estalo na emenda / maior estalo interno = {est:.2f}')
            print(f'   energia 50 ms antes {e[-1]:.1f} dB, 50 ms depois {e_ini:.1f} dB, degrau {degr:.1f} dB (degraus internos: mediana {np.median(dint):.1f}, '
                  f'p95 {np.percentile(dint, 95):.1f}, p99 {np.percentile(dint, 99):.1f} dB)')
            print(f'   distância espectral na emenda {dist_em:.1f} dB (internas: mediana {np.median(dist_int):.1f}, p95 {np.percentile(dist_int, 95):.1f} dB)')
            h = int(0.5*SR); xx = np.concatenate([x[-6*h:], x[:6*h]])
            jan = [rms_db(xx[i*h:(i+1)*h]) for i in range(12)]
            todas = [rms_db(x[i:i+h]) for i in range(0, len(x) - h + 1, h)]
            print('   nível em janelas de 0,5 s: fim [' + ' '.join(f'{v:.1f}' for v in jan[:6]) + '] | começo [' + ' '.join(f'{v:.1f}' for v in jan[6:]) +
                  f'] (laço inteiro: mín {min(todas):.1f}, mediana {np.median(todas):.1f}, máx {max(todas):.1f})')
            if salto > max(np.percentile(dif, 99.5)*2, 0.02): prob.append('salto de amostra na emenda')
            if est > 0.5: prob.append('estalo na emenda')
            if degr > max(3.0, np.percentile(dint, 99)): prob.append('degrau de energia na emenda')
            if dist_em > max(6.0, np.percentile(dist_int, 99)): prob.append('mudança de timbre na emenda')
        else:
            k = int(0.002*SR)
            b0 = np.max(np.abs(x[:k])); b1 = np.max(np.abs(x[-k:]))
            e = env_db(x, 0.01); ipk = int(np.argmax(e))
            ini = next((i for i in range(len(e)) if e[i] > e[ipk] - 25), 0)
            fim60 = max(i for i in range(len(e)) if e[i] > e[ipk] - 30)
            print(f'   bordas: primeiros 2 ms {db(b0):.0f} dBFS, últimos 2 ms {db(b1):.0f} dBFS | ataque começa em {ini*0.01:.2f} s, pico de envelope em '
                  f'{ipk*0.01:.2f} s, última vez a menos de 30 dB do pico em {fim60*0.01:.2f} s | últimos 0,3 s: {rms_db(x[-int(0.3*SR):]):.1f} dBFS')
            if max(b0, b1) > 0.02: prob.append('borda sem fade')
        # conteúdo
        bd = bandas_db(x)
        ton = tonalidade(x)
        # com a banda de 1,5 a 9 kHz quase vazia (trovão distante filtrado) a medida de tons não quer dizer nada
        Pb, frb = stft_pot(x)
        vazia = Pb[:, (frb >= 1500) & (frb < 9000)].sum() < 1e-3*Pb.sum()
        txt_ton = 'n/d (banda quase vazia)' if vazia else f'{100*np.mean(ton > 0.30):.1f}%'
        _, nv = f0_mediana(x, 80, 400)
        nq = max(1, (len(x) - int(0.04*SR))//int(0.02*SR))
        e50 = env_db(x, 0.05)
        print('   bandas (dB): ' + ' | '.join(f'{lo}-{hi} Hz {v:.0f}' for (lo, hi), v in zip(BANDAS, bd)))
        print(f'   centróide {centroide(x):.0f} Hz | planicidade 300 Hz-10 kHz {planicidade(x):.2f} | quadros tonais (1,5-9 kHz) {txt_ton} | '
              f'quadros vozeados (80-400 Hz) {100*nv/nq:.0f}% | envelope 50 ms: p5 {np.percentile(e50, 5):.1f}, mediana {np.median(e50):.1f}, '
              f'p99 {np.percentile(e50, 99):.1f}, máx {e50.max():.1f} dB')
        if laco:
            # transientes graves dentro do laço: banda de 30 a 200 Hz em quadros de 100 ms, contra a mediana
            g = filtra(x, 'highpass=f=30,lowpass=f=200,lowpass=f=200'); eg = env_db(g, 0.1)
            acima = np.where(eg > np.median(eg) + 8)[0]
            print(f'   graves (30-200 Hz, quadros de 100 ms): mediana {np.median(eg):.1f} dB, máx {eg.max():.1f} dB, quadros 8 dB acima da mediana: {len(acima)}'
                  + (f' (em {", ".join(f"{i*0.1:.1f}s" for i in acima[:12])})' if len(acima) else ''))
        if detalhe:
            passo = 1.0 if laco else 0.5
            print('      t    rms   pico |  20-80 80-250 250-1k  1k-4k 4k-10k 10k-20k | centr')
            n = int(passo*SR)
            for i in range(0, len(x) - n + 1, n):
                seg = x[i:i+n]
                print(f'   {i/SR:5.1f} {rms_db(seg):6.1f} {pico_db(seg):6.1f} | ' + ' '.join(f'{v:6.0f}' for v in bandas_db(seg)) + f'  | {centroide(seg):5.0f}')
        print('   ' + ('OK' if not prob else 'PROBLEMA: ' + '; '.join(prob)))
        if prob: tudo_ok = False
    print('TUDO OK' if tudo_ok else 'HÁ PROBLEMAS')
    return tudo_ok


if __name__ == '__main__':
    sys.exit(0 if verifica(sys.argv[1], '--detalhe' in sys.argv) else 1)
