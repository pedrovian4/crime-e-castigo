"""Funções comuns: decodificar com ffmpeg, medir, normalizar, gravar OGG."""
import subprocess, re, numpy as np
SR = 44100
FF = '/usr/bin/ffmpeg'

def decodifica(caminho, af=None, ss=None, t=None):
    cmd = [FF, '-v', 'error', '-nostdin']
    if ss is not None: cmd += ['-ss', str(ss)]
    if t is not None: cmd += ['-t', str(t)]
    cmd += ['-i', caminho]
    if af: cmd += ['-af', af]
    cmd += ['-f', 'f32le', '-ac', '1', '-ar', str(SR), '-']
    r = subprocess.run(cmd, capture_output=True, check=True)
    return np.frombuffer(r.stdout, dtype=np.float32).astype(np.float64)

def filtra(x, af):
    """Passa um vetor numpy por uma cadeia de filtros do ffmpeg."""
    cmd = [FF, '-v', 'error', '-nostdin', '-f', 'f32le', '-ac', '1', '-ar', str(SR), '-i', '-',
           '-af', af, '-f', 'f32le', '-ac', '1', '-ar', str(SR), '-']
    r = subprocess.run(cmd, input=x.astype(np.float32).tobytes(), capture_output=True, check=True)
    return np.frombuffer(r.stdout, dtype=np.float32).astype(np.float64)

def grava(x, caminho):
    x = np.clip(x, -1, 1).astype(np.float32)
    cmd = [FF, '-v', 'error', '-nostdin', '-y', '-f', 'f32le', '-ac', '1', '-ar', str(SR), '-i', '-',
           '-ac', '1', '-ar', str(SR), '-c:a', 'libvorbis', '-q:a', '4',
           '-map_metadata', '-1', '-fflags', '+bitexact', caminho]
    subprocess.run(cmd, input=x.tobytes(), check=True)

def db(v): return 20*np.log10(max(float(v), 1e-12))
def pico_db(x): return db(np.max(np.abs(x))) if len(x) else -999
def rms_db(x): return db(np.sqrt(np.mean(x**2))) if len(x) else -999

def norm_pico(x, alvo=-3.0):
    p = np.max(np.abs(x))
    return x * (10**(alvo/20) / p) if p > 0 else x

def norm_rms(x, alvo=-20.0, teto=-1.5):
    r = np.sqrt(np.mean(x**2))
    y = x * (10**(alvo/20) / r) if r > 0 else x
    p = np.max(np.abs(y))
    lim = 10**(teto/20)
    if p > lim:
        # limitador suave (tanh) só acima do joelho, em vez de baixar tudo
        k = 0.6*lim
        a = np.abs(y); s = np.sign(y)
        over = a > k
        y2 = y.copy()
        y2[over] = s[over]*(k + (lim-k)*np.tanh((a[over]-k)/(lim-k)))
        y = y2
    return y

def fade(x, ms_in=8, ms_out=8):
    x = x.copy()
    ni = min(int(SR*ms_in/1000), len(x)//2); no = min(int(SR*ms_out/1000), len(x)//2)
    if ni > 0: x[:ni] *= np.sin(np.linspace(0, np.pi/2, ni))**2
    if no > 0: x[-no:] *= np.cos(np.linspace(0, np.pi/2, no))**2
    return x

def silencios(caminho, noise='-35dB', d=0.25, pre=None):
    """Roda silencedetect do ffmpeg e devolve lista de (inicio, fim)."""
    af = (pre + ',' if pre else '') + f'silencedetect=noise={noise}:d={d}'
    r = subprocess.run([FF, '-nostdin', '-hide_banner', '-i', caminho, '-af', af, '-f', 'null', '-'],
                       capture_output=True, text=True)
    st = [float(v) for v in re.findall(r'silence_start: (-?[\d.]+)', r.stderr)]
    en = [float(v) for v in re.findall(r'silence_end: (-?[\d.]+)', r.stderr)]
    return list(zip(st, en))

def pico_arquivo(caminho):
    r = subprocess.run([FF, '-nostdin', '-hide_banner', '-i', caminho, '-af', 'volumedetect', '-f', 'null', '-'],
                       capture_output=True, text=True)
    m = re.search(r'max_volume: (-?[\d.]+) dB', r.stderr); n = re.search(r'mean_volume: (-?[\d.]+) dB', r.stderr)
    return float(m.group(1)), float(n.group(1))

def f0_mediana(x, fmin=60, fmax=400):
    """F0 mediana por autocorrelação em quadros de 40 ms (só quadros vozeados)."""
    n = int(0.04*SR); h = int(0.02*SR)
    lmin = int(SR/fmax); lmax = int(SR/fmin)
    f0s = []
    thr = 0.1*np.sqrt(np.mean(x**2)) if len(x) else 0
    for i in range(0, len(x)-n, h):
        fr = x[i:i+n]
        if np.sqrt(np.mean(fr**2)) < max(thr, 1e-4): continue
        fr = fr - fr.mean()
        F = np.fft.rfft(fr*np.hanning(n), 2*n)
        ac = np.fft.irfft(np.abs(F)**2)[:lmax+1]
        if ac[0] <= 0: continue
        ac = ac/ac[0]
        k = lmin + int(np.argmax(ac[lmin:lmax+1]))
        if ac[k] > 0.45: f0s.append(SR/k)
    return (float(np.median(f0s)), len(f0s)) if f0s else (0.0, 0)

def metrica_emenda(x):
    """(estalo na emenda / maior estalo interno, salto fim->início) do áudio já decodificado."""
    y = np.concatenate([x[-64:], x[:64]]); d2 = np.abs(np.diff(y, 2))
    return float(d2[54:72].max() / (np.abs(np.diff(x, 2)).max() + 1e-12)), float(abs(x[0] - x[-1]))

def grava_laco_circular(x, caminho, ncand=8):
    """x é periódico (qualquer rotação serve de laço). Como o Vorbis erra um pouco mais nas bordas do
    arquivo, testa rotações que põem a emenda em pontos calmos e fica com a de menor estalo depois de decodificar."""
    n = int(0.05*SR); m = len(x)//n
    e = np.mean(x[:m*n].reshape(m, n)**2, axis=1)
    e = e + np.roll(e, 1)                       # energia em torno de cada fronteira de quadro
    cands = []
    for i in np.argsort(e):
        if all(min(abs(i-j), m-abs(i-j)) > 10 for j in cands): cands.append(int(i))
        if len(cands) >= ncand: break
    melhor = None
    for i in cands:
        k = i*n
        # ajusta para o cruzamento por zero mais próximo
        viz = np.roll(x, -k)[:n]
        zc = np.where(np.signbit(viz[:-1]) != np.signbit(viz[1:]))[0]
        k2 = k + (int(zc[0]) + 1 if len(zc) else 0)
        y = np.roll(x, -k2)
        grava(y, caminho)
        est, salto = metrica_emenda(decodifica(caminho))
        if melhor is None or est < melhor[0]: melhor = (est, salto, k2)
    grava(np.roll(x, -melhor[2]), caminho)
    return melhor
