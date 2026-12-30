"""Busca gravações de chuva/trovão/vento no Wikimedia Commons e no Internet Archive.

Uso:
  clima_busca.py commons "consulta" ...      busca textual (só áudio)
  clima_busca.py cat "Categoria" ...         arquivos de áudio e subcategorias de uma categoria
  clima_busca.py ia "consulta" ...           busca avançada do Internet Archive (mediatype:audio)
  clima_busca.py iaitem identificador ...    metadados e lista de arquivos de um item do Internet Archive

Só imprime; não grava nada. As respostas das APIs são tratadas como dados (JSON), nunca executadas.
"""
import sys, json, subprocess, urllib.parse, time, re

UA = 'asset-pipeline-script/1.0'


def get(url, tentativas=5):
    for i in range(tentativas):
        r = subprocess.run(['curl', '-sS', '-A', UA, '--max-time', '60', '-w', '\n%{http_code}', url],
                           capture_output=True, text=True)
        body, _, code = r.stdout.rpartition('\n')
        if code == '200':
            try:
                d = json.loads(body)
                if not (isinstance(d, dict) and 'error' in d): return d
                print('   erro api:', str(d['error'])[:120])
            except Exception:
                pass
        else:
            print('   http', code)
        time.sleep(6*(i+1))
    return {}


def limpa(s, n=60):
    return re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', str(s))).strip()[:n]


def commons(p):
    d = get('https://commons.wikimedia.org/w/api.php?' + urllib.parse.urlencode(p))
    pages = sorted(d.get('query', {}).get('pages', {}).values(), key=lambda x: x.get('index', 0))
    for pg in pages:
        ii = (pg.get('imageinfo') or [{}])[0]; em = ii.get('extmetadata', {})
        if ii.get('mediatype') != 'AUDIO': continue
        g = lambda k, n=40: limpa(em.get(k, {}).get('value', ''), n)
        print(f"  {pg['title']} | {ii.get('duration', '?')}s | {ii.get('size', 0)//1024}KB | {g('LicenseShortName')} | "
              f"{g('Artist')} | {g('ImageDescription', 110)}")


modo = sys.argv[1]
for q in sys.argv[2:]:
    print('##', q)
    if modo == 'commons':
        commons(dict(action='query', generator='search', gsrnamespace='6', gsrsearch='filetype:audio ' + q, gsrlimit='40',
                     prop='imageinfo', iiprop='url|size|extmetadata|mediatype',
                     iiextmetadatafilter='LicenseShortName|Artist|ImageDescription', format='json'))
    elif modo == 'cat':
        d = get('https://commons.wikimedia.org/w/api.php?' + urllib.parse.urlencode(
            dict(action='query', list='categorymembers', cmtitle='Category:' + q, cmtype='subcat', cmlimit='80', format='json')))
        subs = [x['title'].replace('Category:', '') for x in d.get('query', {}).get('categorymembers', [])]
        if subs: print('  subcats:', '; '.join(subs))
        time.sleep(3)
        commons(dict(action='query', generator='categorymembers', gcmtitle='Category:' + q, gcmtype='file', gcmlimit='200',
                     prop='imageinfo', iiprop='url|size|extmetadata|mediatype',
                     iiextmetadatafilter='LicenseShortName|Artist|ImageDescription', format='json'))
    elif modo == 'ia':
        p = [('q', f'({q}) AND mediatype:audio'), ('rows', '40'), ('output', 'json')]
        for f in ('identifier', 'title', 'creator', 'licenseurl', 'downloads', 'collection'): p.append(('fl[]', f))
        d = get('https://archive.org/advancedsearch.php?' + urllib.parse.urlencode(p))
        for doc in d.get('response', {}).get('docs', []):
            col = doc.get('collection'); col = ','.join(col) if isinstance(col, list) else str(col)
            print(f"  {doc.get('identifier')} | {limpa(doc.get('title'), 70)} | {limpa(doc.get('creator'), 30)} | "
                  f"{doc.get('licenseurl', '(sem licenseurl)')} | {col[:50]}")
    elif modo == 'iaitem':
        d = get('https://archive.org/metadata/' + urllib.parse.quote(q))
        m = d.get('metadata', {})
        print('  título:', limpa(m.get('title'), 120)); print('  autor:', limpa(m.get('creator'), 120))
        print('  licenseurl:', m.get('licenseurl', '(sem licenseurl)')); print('  coleção:', m.get('collection'))
        print('  descrição:', limpa(m.get('description'), 500))
        for f in d.get('files', []):
            if f.get('format', '') in ('Metadata', 'Item Tile', 'JPEG Thumb', 'Archive BitTorrent', 'PNG', 'Spectrogram', 'Columbia Peaks'): continue
            print(f"    {f.get('name')} | {f.get('format')} | {f.get('length', '?')}s | {int(f.get('size', 0))//1024}KB | {f.get('source')}")
    time.sleep(3)
