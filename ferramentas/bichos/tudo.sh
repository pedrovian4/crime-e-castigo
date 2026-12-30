#!/bin/sh
# Refaz tudo: os dois .glb, a conferência, o LEIA.md e as prévias. Rode da raiz do projeto ou de qualquer lugar.
set -e
cd "$(dirname "$0")/../.."
PY=dados-gente/venv/bin/python
B=ferramentas/bichos
$PY -I $B/montar.py perto --h 0.006
$PY -I $B/montar.py longe --h 0.006
$PY -I $B/conferir.py --leia
$PY -I $B/previas.py 24
$PY -I $B/pose_teste.py assets/bichos/cavalo.glb fotos/bichos/pose.jpg 20
for c in andar trote parado; do
    $PY -I $B/folha_ciclo.py assets/bichos/cavalo.glb $c fotos/bichos/ciclo_$c.jpg 8 10
done
$PY -I $B/folha_ciclo.py assets/bichos/cavalo_longe.glb trote fotos/bichos/ciclo_trote_longe.jpg 8 10
