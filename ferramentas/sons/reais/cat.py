"""Lista arquivos (e subcategorias) de categorias do Commons com licença/duração."""
import sys, json, subprocess, urllib.parse, time, re
UA = 'sound-research-script/1.0'
def get(p):
    url = 'https://commons.wikimedia.org/w/api.php?' + urllib.parse.urlencode(p)
    for i in range(5):
        r = subprocess.run(['curl', '-sS', '-A', UA, '-w', '\n%{http_code}', url], capture_output=True, text=True)
        body, _, code = r.stdout.rpartition('\n')
        if code == '200':
            try:
                d = json.loads(body)
                if 'error' not in d: return d
                print('   erro api:', d['error'].get('code'))
            except Exception: pass
        else: print('   http', code)
        time.sleep(8*(i+1))
    return {}
modo = sys.argv[1]
for q in sys.argv[2:]:
    print('##', q)
    if modo == 'cat':
        d = get(dict(action='query', list='categorymembers', cmtitle='Category:'+q, cmtype='subcat', cmlimit='60', format='json')); time.sleep(6)
        subs = [x['title'] for x in d.get('query', {}).get('categorymembers', [])]
        if subs: print('  subcats:', '; '.join(s.replace('Category:', '') for s in subs))
        p = dict(action='query', generator='categorymembers', gcmtitle='Category:'+q, gcmtype='file', gcmlimit='80',
                 prop='imageinfo', iiprop='url|size|extmetadata|mediatype', iiextmetadatafilter='LicenseShortName|Artist|ImageDescription', format='json')
    else:
        p = dict(action='query', generator='search', gsrnamespace='6', gsrsearch=q, gsrlimit='30',
                 prop='imageinfo', iiprop='url|size|extmetadata|mediatype', iiextmetadatafilter='LicenseShortName|Artist|ImageDescription', format='json')
    d = get(p)
    pages = sorted(d.get('query', {}).get('pages', {}).values(), key=lambda x: x.get('index', 0))
    for pg in pages:
        ii = (pg.get('imageinfo') or [{}])[0]; em = ii.get('extmetadata', {})
        if ii.get('mediatype') not in ('AUDIO',): continue
        g = lambda k, n=40: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', str(em.get(k, {}).get('value', ''))))[:n]
        print(f"  {pg['title']} | {ii.get('duration','?')}s | {ii.get('size',0)//1024}KB | {g('LicenseShortName')} | {g('Artist')} | {g('ImageDescription',90)}")
    time.sleep(7)
