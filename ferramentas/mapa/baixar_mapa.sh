#!/usr/bin/env bash
# Baixa do OpenStreetMap (ODbL) os dados brutos usados por converter_mapa.py.
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p dados-osm

pega() { # nome consulta
    for espera in 5 10 20 40 0; do
        codigo=$(curl -sS -m 120 -A map-research-script -o "dados-osm/$1.json" -w '%{http_code}' \
            --data-urlencode "data=[out:json][timeout:90];($2);out geom qt;" \
            https://overpass-api.de/api/interpreter) || codigo=falhou
        [ "$codigo" = 200 ] && { echo "$1 ok"; return; }
        echo "$1: $codigo, nova tentativa em ${espera}s"; sleep "$espera"
    done
    return 1
}

B=59.898,30.262,59.960,30.386
AREAS="way[natural=water]($B);relation[natural=water]($B);way[leisure~\"park|garden\"]($B);relation[leisure~\"park|garden\"]($B);way[place=square]($B);relation[place=square]($B);way[man_made=bridge]($B);"
pega ruas "way[highway~\"^(primary|secondary|tertiary|residential|unclassified|living_street|pedestrian|trunk|primary_link)\$\"]($B);$AREAS"
i=0
for faixa in 59.898,30.262,59.922,30.325 59.898,30.325,59.922,30.386 59.922,30.262,59.936,30.325 \
             59.922,30.325,59.936,30.386 59.936,30.262,59.960,30.325 59.936,30.325,59.960,30.386; do
    i=$((i + 1))
    pega "predios-$i" "way[building]($faixa);relation[building]($faixa);"
done
