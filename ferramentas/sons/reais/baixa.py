"""Baixa arquivos do Commons (URL vinda da API) para bruto/<apelido>/ ; opcionalmente só os primeiros N bytes."""
import sys, json, subprocess, os, time
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))
info = json.load(open(f'{B}/_tmp/info.json'))
# argumentos: apelido=Título[@bytes]
for a in sys.argv[1:]:
    ap, _, tit = a.partition('=')
    lim = None
    if '@' in tit: tit, _, lim = tit.rpartition('@')
    x = info[tit]
    assert x['url'].startswith('https://upload.wikimedia.org/'), x['url']
    d = f'{B}/bruto/{ap}'; os.makedirs(d, exist_ok=True)
    ext = os.path.splitext(x['url'].split('?')[0])[1].lower()
    assert ext in ('.ogg', '.oga', '.wav', '.flac', '.opus', '.mp3'), ext
    dest = f'{d}/a{ext}'
    cmd = ['curl', '-sS', '-L', '-A', 'sound-research-script/1.0', '--max-filesize', '60000000', '--connect-timeout', '20', '--speed-limit', '3000', '--speed-time', '40', '--max-time', '400', '-o', dest, '-w', '%{http_code}']
    if lim: cmd += ['-r', f'0-{int(lim)-1}']
    for i in range(2):
        r = subprocess.run(cmd + [x['url']], capture_output=True, text=True)
        if r.stdout.strip() in ('200', '206'): break
        time.sleep(630)
    print(ap, r.stdout.strip(), os.path.getsize(dest) if os.path.exists(dest) else None, x['licenca'], '|', tit, flush=True)
    time.sleep(40)
