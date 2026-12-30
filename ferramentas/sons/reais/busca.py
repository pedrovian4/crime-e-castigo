"""Busca arquivos de áudio no Wikimedia Commons e mostra licença/duração/tamanho."""
import sys, json, subprocess, urllib.parse, time, re
UA = 'sound-research-script/1.0'
def get(url):
    for i in range(4):
        r = subprocess.run(['curl', '-sS', '-A', UA, '-w', '\n%{http_code}', url], capture_output=True, text=True)
        body, _, code = r.stdout.rpartition('\n')
        if code == '200':
            try: return json.loads(body)
            except Exception: pass
        time.sleep(3*(i+1))
    return {}
for q in sys.argv[1:]:
    p = dict(action='query', generator='search', gsrnamespace='6', gsrsearch='filetype:audio '+q, gsrlimit='25',
             prop='imageinfo', iiprop='url|size|extmetadata|mediatype', format='json')
    d = get('https://commons.wikimedia.org/w/api.php?' + urllib.parse.urlencode(p))
    print('##', q)
    pages = sorted(d.get('query', {}).get('pages', {}).values(), key=lambda x: x.get('index', 0))
    for pg in pages:
        ii = (pg.get('imageinfo') or [{}])[0]; em = ii.get('extmetadata', {})
        g = lambda k: re.sub(r'<[^>]+>', '', str(em.get(k, {}).get('value', '')))[:50].replace('\n', ' ')
        print(f"  {pg['title']} | {ii.get('duration','?')}s | {ii.get('size',0)//1024}KB | {g('LicenseShortName')} | {g('Artist')}")
    time.sleep(1)
