#!/usr/bin/env bash
# Roda o Python do pipeline (bpy do venv, sempre com -I) com prioridade baixa e preso a poucos núcleos:
# a máquina é um notebook em uso, e o Blender ocuparia todos os núcleos se deixassem.
# Uso: ferramentas/gente/py.sh <script.py> [argumentos]
#   NUCLEOS=8-11  quais CPUs usar (padrão: os 4 últimos, que neste Intel híbrido são núcleos de eficiência)
#   GENTIL=15     valor do nice
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
PY="$RAIZ/dados-gente/venv/bin/python"
N=$(nproc --all 2>/dev/null || echo 4)
PADRAO="0-$((N-1))"; [ "$N" -gt 4 ] && PADRAO="$((N-4))-$((N-1))"
export FIOS=4 OMP_NUM_THREADS=4
if command -v taskset >/dev/null 2>&1; then
  exec nice -n "${GENTIL:-15}" taskset -c "${NUCLEOS:-$PADRAO}" "$PY" -I "$@"
fi
exec nice -n "${GENTIL:-15}" "$PY" -I "$@"
