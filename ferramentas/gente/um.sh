#!/usr/bin/env bash
# Monta um personagem (todos os níveis de detalhe saem da mesma montagem) e fotografa o .glb de perto;
# com "medio", "longe" ou "tudo" fotografa também esses modelos.
# Uso: ferramentas/gente/um.sh <nome> [amostras] [longe|medio|tudo]
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
PY="$RAIZ/ferramentas/gente/py.sh"      # nice + 4 núcleos + python -I
N="$1"; AM="${2:-32}"; EXTRA="${3:-}"
mkdir -p "$RAIZ/dados-gente/log" "$RAIZ/fotos/gente"
"$PY" "$RAIZ/ferramentas/gente/montar.py" "$N" > "$RAIZ/dados-gente/log/montar_$N.log" 2>&1 || { echo "FALHOU montar $N"; grep -E "Traceback|Error|error" -A8 "$RAIZ/dados-gente/log/montar_$N.log" | tail -30; exit 1; }
grep -E "^\[montar\] (perto|medio|longe|alvos|express|  material|aviso|oclus)" "$RAIZ/dados-gente/log/montar_$N.log"
"$PY" "$RAIZ/ferramentas/gente/foto.py" "$RAIZ/assets/gente/$N.glb" "$RAIZ/fotos/gente/$N.png" "$AM" > "$RAIZ/dados-gente/log/foto_$N.log" 2>&1 || { echo "FALHOU foto $N"; tail -5 "$RAIZ/dados-gente/log/foto_$N.log"; exit 1; }
for S in medio longe; do
  if [ "$EXTRA" = "$S" ] || [ "$EXTRA" = "tudo" ]; then
    "$PY" "$RAIZ/ferramentas/gente/foto.py" "$RAIZ/assets/gente/${N}_$S.glb" "$RAIZ/fotos/gente/${N}_$S.png" "$AM" > "$RAIZ/dados-gente/log/foto_${N}_$S.log" 2>&1 || { echo "FALHOU foto $S $N"; exit 1; }
  fi
done
echo "ok $N"
