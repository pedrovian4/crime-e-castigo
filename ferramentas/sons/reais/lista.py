"""Lista só os títulos dos arquivos de uma categoria do Commons (com paginação)."""
import sys, json, subprocess, urllib.parse, time
UA = 'sound-research-script/1.0'
def get(p):
    url = 'https://commons.wikimedia.org/w/api.php?' + urllib.parse.urlencode(p)
    for i in range(6):
        r = subprocess.run(['curl', '-sS', '-A', UA, '-w', '\n%{http_code}', url], capture_output=True, text=True)
        body, _, code = r.stdout.rpartition('\n')
        if code == '200':
            try:
                d = json.loads(body)
                if 'error' not in d: return d
            except Exception: pass
        time.sleep(10*(i+1))
    return {}
for c in sys.argv[1:]:
    cont = {}
    n = 0
    while True:
        p = dict(action='query', list='categorymembers', cmtitle='Category:'+c, cmtype='file|subcat', cmlimit='500', format='json', **cont)
        d = get(p)
        for m in d.get('query', {}).get('categorymembers', []):
            print(f'{c}\t{m["title"]}', flush=True); n += 1
        cont = d.get('continue', {})
        time.sleep(6)
        if not cont or n > 6000: break
