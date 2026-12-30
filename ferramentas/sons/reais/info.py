"""Consulta licença/URL/duração de títulos do Commons (em lotes) e acumula em _tmp/info.json."""
import sys, json, subprocess, urllib.parse, time, re, os
UA = 'sound-research-script/1.0'
B = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../assets/som/real'))
ARQ = f'{B}/_tmp/info.json'
info = json.load(open(ARQ)) if os.path.exists(ARQ) else {}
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
limpa = lambda s: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', str(s))).strip()
if sys.argv[1] == '--re':
    pats = [re.compile(a, re.I) for a in sys.argv[2:]]
    tits = []
    for l in open(f'{B}/_tmp/titulos.tsv', encoding='utf-8'):
        t = l.rstrip('\n').split('\t')[-1]
        if t.startswith('File:') and any(p.search(t) for p in pats) and t not in tits: tits.append(t)
else:
    tits = sys.argv[1:]
for i in range(0, len(tits), 20):
    lote = tits[i:i+20]
    d = get(dict(action='query', titles='|'.join(lote), prop='imageinfo', iiprop='url|size|extmetadata|mediatype', format='json'))
    for pg in d.get('query', {}).get('pages', {}).values():
        ii = (pg.get('imageinfo') or [{}])[0]; em = ii.get('extmetadata', {})
        g = lambda k: limpa(em.get(k, {}).get('value', ''))
        info[pg['title']] = dict(url=ii.get('url'), pagina=ii.get('descriptionurl'), dur=ii.get('duration'), kb=(ii.get('size') or 0)//1024,
                                 licenca=g('LicenseShortName'), lic_url=g('LicenseUrl'), artista=g('Artist'), credito=g('Credit'),
                                 desc=g('ImageDescription'), uso=g('UsageTerms'), atrib=g('AttributionRequired'))
        x = info[pg['title']]
        print(f"{pg['title']} | {x['dur']}s | {x['kb']}KB | {x['licenca']} | {x['artista'][:40]} | {x['desc'][:160]}")
    json.dump(info, open(ARQ, 'w'), indent=1, ensure_ascii=False)
    time.sleep(7)
