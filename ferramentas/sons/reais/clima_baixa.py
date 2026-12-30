"""Confere a licença na fonte e baixa gravações para um diretório de trabalho fora do projeto.

Uso:
  clima_baixa.py <dir_trabalho> commons apelido="File:Título.ogg[@bytes]" ...
  clima_baixa.py <dir_trabalho> ia apelido=identificador/nome_do_arquivo[@bytes] ...

O sufixo opcional @bytes baixa só o começo do arquivo (pedido HTTP Range), para gravações longas de que só
interessa um trecho; o ffmpeg decodifica um OGG/MP3 truncado sem problema.

Para cada item consulta a API (Commons: extmetadata.LicenseShortName; Internet Archive: metadata.licenseurl),
recusa qualquer licença fora da lista livre (domínio público, CC0, CC BY, CC BY-SA; nada de NC/ND) e só então baixa
para <dir_trabalho>/baixado/<apelido>/a.<ext>. O registro (autor, título, página, licença, URL) vai acumulando em
<dir_trabalho>/meta/fontes.json. Os arquivos baixados são dados não confiáveis: só o ffmpeg os lê, nada é executado.
"""
import sys, json, subprocess, urllib.parse, time, re, os

UA = 'asset-pipeline-script/1.0'
EXT_OK = ('.ogg', '.oga', '.wav', '.flac', '.opus', '.mp3')


def get(url, tentativas=5):
    for i in range(tentativas):
        r = subprocess.run(['curl', '-sS', '-A', UA, '--max-time', '60', '-w', '\n%{http_code}', url],
                           capture_output=True, text=True)
        body, _, code = r.stdout.rpartition('\n')
        if code == '200':
            try:
                d = json.loads(body)
                if not (isinstance(d, dict) and 'error' in d): return d
            except Exception:
                pass
        time.sleep(8*(i+1))
    return {}


def limpa(s):
    return re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', str(s))).strip()


def licenca_livre(curta, url):
    """True só para domínio público, CC0, CC BY e CC BY-SA (qualquer versão). NC e ND são recusadas."""
    c = (curta or '').lower().strip(); u = (url or '').lower()
    if re.search(r'\bnc\b|\bnd\b|-nc|-nd', c) or re.search(r'/by-[a-z-]*(nc|nd)', u): return False
    if c in ('public domain', 'cc0', 'pd', 'cc0 1.0') or c.startswith('cc0'): return True
    if re.fullmatch(r'cc by(-sa)? \d\.\d( [a-z]{2,3})?', c): return True
    if not c and re.search(r'creativecommons\.org/(publicdomain/(zero|mark)|licenses/by(-sa)?)/\d', u): return True
    return False


def baixa(url, dest, lim=None, tentativas=2, espera=120):
    # baixa para um nome provisório e só renomeia se o servidor respondeu 200/206: numa recusa (429, 404) o corpo
    # da resposta é uma página de erro, que não pode ficar no lugar do áudio
    tmp = dest + '.parcial'
    cmd = ['curl', '-sS', '-L', '-A', UA, '--proto', '=https', '--max-filesize', '120000000', '--connect-timeout', '20',
           '--speed-limit', '3000', '--speed-time', '40', '--max-time', '600', '-o', tmp, '-w', '%{http_code}']
    if lim: cmd += ['-r', f'0-{int(lim)-1}']
    cmd.append(url)
    for i in range(tentativas):
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.stdout.strip() in ('200', '206') and os.path.exists(tmp):
            os.replace(tmp, dest); return True
        if os.path.exists(tmp): os.remove(tmp)
        print('   http', r.stdout.strip(), r.stderr.strip()[:100], flush=True)
        if i + 1 < tentativas: time.sleep(espera)
    return False


def main():
    trab, modo, itens = sys.argv[1], sys.argv[2], sys.argv[3:]
    os.makedirs(f'{trab}/meta', exist_ok=True)
    arq = f'{trab}/meta/fontes.json'
    fontes = json.load(open(arq, encoding='utf-8')) if os.path.exists(arq) else {}
    for it in itens:
        ap, _, alvo = it.partition('=')
        assert re.fullmatch(r'[a-z0-9_]+', ap), ap
        lim = None
        m_lim = re.search(r'@(\d+)$', alvo)
        if m_lim: lim = int(m_lim.group(1)); alvo = alvo[:m_lim.start()]
        if modo == 'commons':
            d = get('https://commons.wikimedia.org/w/api.php?' + urllib.parse.urlencode(dict(
                action='query', titles=alvo, prop='imageinfo', iiprop='url|size|extmetadata|mediatype', format='json')))
            pg = next(iter(d.get('query', {}).get('pages', {}).values()), {})
            ii = (pg.get('imageinfo') or [{}])[0]; em = ii.get('extmetadata', {})
            g = lambda k: limpa(em.get(k, {}).get('value', ''))
            reg = dict(origem='Wikimedia Commons', titulo=pg.get('title', alvo), url=ii.get('url'), pagina=ii.get('descriptionurl'),
                       dur=ii.get('duration'), kb=(ii.get('size') or 0)//1024, licenca=g('LicenseShortName'), lic_url=g('LicenseUrl'),
                       autor=g('Artist'), credito=g('Credit'), desc=g('ImageDescription')[:600], uso=g('UsageTerms'),
                       atrib=g('AttributionRequired'))
            ok_host = bool(reg['url']) and reg['url'].startswith('https://upload.wikimedia.org/')
        else:
            ident, _, nome = alvo.partition('/')
            d = get('https://archive.org/metadata/' + urllib.parse.quote(ident))
            m = d.get('metadata', {})
            f = next((x for x in d.get('files', []) if x.get('name') == nome), None)
            lic = m.get('licenseurl', '')
            reg = dict(origem='Internet Archive', titulo=limpa(m.get('title')), arquivo=nome,
                       url=f'https://archive.org/download/{urllib.parse.quote(ident)}/{urllib.parse.quote(nome)}' if f else None,
                       pagina=f'https://archive.org/details/{ident}', dur=(f or {}).get('length'), kb=int((f or {}).get('size', 0))//1024,
                       licenca='', lic_url=lic, autor=limpa(m.get('creator')), desc=limpa(m.get('description'))[:600])
            ok_host = bool(reg['url'])
        livre = licenca_livre(reg['licenca'], reg['lic_url'])
        print(f"{ap}: {reg['titulo']} | {reg.get('dur')}s | {reg['kb']}KB | licença '{reg['licenca']}' {reg['lic_url']} | {reg['autor'][:50]}", flush=True)
        if not ok_host or not livre:
            print(f'   RECUSADO (host ok={ok_host}, licença livre={livre})', flush=True); continue
        ext = os.path.splitext(urllib.parse.urlparse(reg['url']).path)[1].lower()
        if ext not in EXT_OK:
            print('   RECUSADO (extensão)', ext); continue
        dd = f'{trab}/baixado/{ap}'; os.makedirs(dd, exist_ok=True)
        dest = f'{dd}/a{ext}'
        if os.path.exists(dest) and os.path.getsize(dest) > 1000:
            print('   já baixado', os.path.getsize(dest))
        elif not baixa(reg['url'], dest, lim):
            print('   FALHOU o download'); continue
        else:
            print('   ok', os.path.getsize(dest), 'bytes', flush=True)
        reg['conferido_em'] = time.strftime('%Y-%m-%d'); reg['bytes_baixados'] = os.path.getsize(dest)
        fontes[ap] = reg
        json.dump(fontes, open(arq, 'w', encoding='utf-8'), indent=1, ensure_ascii=False)
        time.sleep(5)


if __name__ == '__main__':
    main()
