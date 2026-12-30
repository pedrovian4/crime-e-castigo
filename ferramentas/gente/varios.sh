#!/usr/bin/env bash
# Monta e fotografa vários personagens (montagens em paralelo; fotos em fila, o Cycles já usa todos os núcleos).
# Uso: ferramentas/gente/varios.sh [amostras] [nome1 nome2 ...]      (sem nomes = todos)
#      LONGE=1 ferramentas/gente/varios.sh ...                        (fotografa também os _longe)
# Sai com código 1 se alguma montagem ou foto falhar.
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
PY="$RAIZ/dados-gente/venv/bin/python"
AM="${1:-32}"; shift || true
NOMES="$*"
[ -z "$NOMES" ] && NOMES=$("$PY" -I -c "import sys; sys.path.insert(0, '$RAIZ/ferramentas/gente'); import personagens; print(' '.join(personagens.ORDEM))")
mkdir -p "$RAIZ/dados-gente/log" "$RAIZ/fotos/gente" "$RAIZ/assets/gente"
FALHAS=0
# apaga a entrega antiga de quem vai ser refeito: se a montagem falhar não sobra arquivo velho passando por novo
for N in $NOMES; do rm -f "$RAIZ/assets/gente/$N.glb" "$RAIZ/assets/gente/${N}_longe.glb"; done
echo $NOMES | tr ' ' '\n' | xargs -P 4 -I{} sh -c "'$PY' -I '$RAIZ/ferramentas/gente/montar.py' {} > '$RAIZ/dados-gente/log/montar_{}.log' 2>&1 && echo 'montado {}' || echo 'FALHOU montar {}'"
for N in $NOMES; do
  if [ ! -f "$RAIZ/assets/gente/$N.glb" ]; then FALHAS=$((FALHAS+1)); continue; fi
  for SUF in "" ${LONGE:+_longe}; do
    if "$PY" -I "$RAIZ/ferramentas/gente/foto.py" "$RAIZ/assets/gente/$N$SUF.glb" "$RAIZ/fotos/gente/$N$SUF.png" "$AM" > "$RAIZ/dados-gente/log/foto_$N$SUF.log" 2>&1
    then echo "foto $N$SUF"; else echo "FALHOU foto $N$SUF"; FALHAS=$((FALHAS+1)); fi
  done
done
echo "fim: $FALHAS falha(s)"
[ "$FALHAS" -eq 0 ]
