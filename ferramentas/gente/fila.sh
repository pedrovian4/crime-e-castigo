#!/usr/bin/env bash
# Monta e fotografa vários personagens, UM POR VEZ (a máquina é um notebook em uso; varios.sh roda 4 juntos).
# Uso: ferramentas/gente/fila.sh [amostras] [longe|medio|tudo] <nome> [nome ...]     (sem nomes: todos de personagens.ORDEM)
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
AM=16; EXTRA=""
case "$1" in ''|*[!0-9]*) ;; *) AM="$1"; shift;; esac
case "$1" in longe|medio|tudo) EXTRA="$1"; shift;; esac
NOMES="$*"
[ -z "$NOMES" ] && NOMES=$("$RAIZ/ferramentas/gente/py.sh" -c "import sys; sys.path.insert(0, '$RAIZ/ferramentas/gente'); import personagens; print(' '.join(personagens.ORDEM))")
mkdir -p "$RAIZ/dados-gente/log"
falhas=0
for n in $NOMES; do
  t0=$(date +%s)
  "$RAIZ/ferramentas/gente/um.sh" "$n" "$AM" $EXTRA > "$RAIZ/dados-gente/log/um_$n.log" 2>&1 || falhas=$((falhas+1))
  grep -E "^\[montar\] (perto|medio|alvos|longe:)|^ok|FALHOU|Error|error" "$RAIZ/dados-gente/log/um_$n.log" || true
  echo "   $n: $(( $(date +%s) - t0 )) s"
done
echo "fila terminada, falhas: $falhas"
exit $falhas
