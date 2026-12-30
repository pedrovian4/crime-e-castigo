#!/usr/bin/env bash
# Baixa tudo o que o pipeline de gente precisa para dados-gente/baixados/:
#   - a extensão MPFB (ferramenta, GPL) de extensions.blender.org, conferindo o sha256;
#   - os pacotes de assets do MakeHuman (CC0 e CC-BY) de files.makehumancommunity.org;
#   - as páginas de cada pacote (de onde sai autor/licença de cada asset para o CREDITOS.md).
# Cada zip é descompactado na SUA pasta (dado não confiável: nada de dentro deles é executado).
# Uso: ferramentas/gente/baixar.sh            (idempotente: pula o que já existe)
set -u
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
DEST="$RAIZ/dados-gente/baixados"
AGENTE="asset-pipeline-script/1.0"
mkdir -p "$DEST/pacotes" "$DEST/paginas" "$DEST/mpfb"

# Baixa com retomada e novas tentativas (espera crescente em 429/5xx/queda). 404 não é repetido.
baixa() { # url destino
  local url="$1" dest="$2" t cod
  for t in 1 2 3 4 5 6; do
    cod=$(curl -L -sS -A "$AGENTE" -C - -o "$dest.parte" -w '%{http_code}' "$url")
    case "$cod" in
      200|206) mv "$dest.parte" "$dest"; return 0 ;;
      404|403|410) rm -f "$dest.parte"; echo "  $cod: $url" >&2; return 1 ;;
    esac
    echo "  falhou (http $cod, tentativa $t), esperando $((t*20))s: $url" >&2
    sleep $((t*20))
  done
  rm -f "$dest.parte"
  return 1
}

# --- MPFB (extensão oficial) ---
MPFB_SHA="c075b3e9b94b8e5556a5f03f4653602d02ea306de08126e8f55ed6dee28a2dad"
MPFB_ZIP="$DEST/mpfb/add-on-mpfb-v2.0.18.zip"
if [ ! -f "$MPFB_ZIP" ]; then
  baixa "https://extensions.blender.org/download/sha256:$MPFB_SHA/add-on-mpfb-v2.0.18.zip" "$MPFB_ZIP" || exit 1
fi
echo "$MPFB_SHA  $MPFB_ZIP" | sha256sum -c - || { echo "sha256 do MPFB não confere" >&2; exit 1; }

# --- Pacotes de assets: nome:licença ---
PACOTES="
makehuman_system_assets:cc0
system_clothes_materials01:cc0
system_hair_materials01:cc0
skins01:cc0
skins02:cc0
bodyparts05:cc0
eyebrows01:cc0
eyelashes01:cc0
hair01:cc0
hats01:cc0
pants01:cc0
shirts01:cc0
shoes01:cc0
skirts01:cc0
suits01:cc0
dress01:cc0
gloves01:cc0
bodyparts06:cc-by
hair02:cc-by
hair03:cc-by
hats03:cc-by
hats04:cc-by
pants02:cc-by
pants03:cc-by
shirts02:cc-by
shirts03:cc-by
shoes02:cc-by
shoes03:cc-by
skirts02:cc-by
suits03:cc-by
dress02:cc-by
dress03:cc-by
"
[ $# -gt 0 ] && PACOTES="$*"   # permite baixar só alguns: baixar.sh hats01:cc0

falhas=0
for item in $PACOTES; do
  nome="${item%%:*}"; lic="${item##*:}"
  zip="$DEST/pacotes/${nome}_${lic}.zip"
  pasta="$DEST/pacotes/$nome"
  pagina="$DEST/paginas/$nome.html"
  if [ ! -s "$pagina" ]; then
    baixa "https://static.makehumancommunity.org/assets/assetpacks/$nome.html" "$pagina" || echo "  (sem página de $nome)" >&2
  fi
  if [ ! -f "$zip" ]; then
    echo "baixando $nome ($lic)"
    # O nome do zip varia (cc-by, ccby...): o endereço certo vem da página do pacote.
    url=$(grep -o 'https://files\.makehumancommunity\.org/asset_packs/[^"]*\.zip' "$pagina" 2>/dev/null | head -1)
    [ -z "$url" ] && url="https://files.makehumancommunity.org/asset_packs/$nome/${nome}_${lic}.zip"
    baixa "$url" "$zip" \
      || baixa "$(echo "$url" | sed 's#//files\.#//files2.#')" "$zip" \
      || { echo "FALHOU $nome" >&2; falhas=$((falhas+1)); continue; }
    sleep 2
  fi
  if [ ! -d "$pasta" ]; then
    mkdir -p "$pasta.tmp" && unzip -q -o "$zip" -d "$pasta.tmp" && mv "$pasta.tmp" "$pasta" \
      || { echo "zip ruim: $zip" >&2; rm -rf "$pasta.tmp"; falhas=$((falhas+1)); continue; }
  fi
  echo "ok $nome ($(du -sh "$pasta" | cut -f1))"
done
echo "fim: $falhas falha(s)"
exit $falhas
