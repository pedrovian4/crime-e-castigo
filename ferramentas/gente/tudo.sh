#!/usr/bin/env bash
# Refaz a entrega inteira de assets/gente/ a partir dos downloads:
#   1. cria o ambiente Python (bpy do PyPI) se não existir;
#   2. baixa o MPFB, os pacotes de assets do MakeHuman e os assets avulsos da lista (pula o que já tem);
#   3. monta os personagens de personagens.py (perto + longe), um por vez, e fotografa os .glb exportados;
#   4. monta as folhas de prévia, faz o teste de pose, confere os .glb (escreve LEIA.md) e escreve CREDITOS.md.
# Uso: ferramentas/gente/tudo.sh            (AMOSTRAS=48 ferramentas/gente/tudo.sh para fotos mais limpas)
# O Blender roda sempre por py.sh (prioridade baixa, 4 núcleos): leva perto de uma hora com os downloads já
# feitos; a primeira vez baixa cerca de 5 GB.
set -u
AQUI="$(cd "$(dirname "$0")" && pwd)"
RAIZ="$(cd "$AQUI/../.." && pwd)"
DADOS="$RAIZ/dados-gente"
PY="$DADOS/venv/bin/python"
GENTIL="$AQUI/py.sh"
mkdir -p "$DADOS/log"

if [ ! -x "$PY" ]; then
  echo "== ambiente Python"
  uv venv --python 3.13 "$DADOS/venv" || exit 1
  VIRTUAL_ENV="$DADOS/venv" uv pip install "bpy==5.3.1" pygltflib pillow numpy || exit 1
fi

echo "== downloads"
"$AQUI/baixar.sh" || { echo "falha nos downloads dos pacotes"; exit 1; }
[ -s "$DADOS/baixados/indice/assets.json" ] || "$PY" -I "$AQUI/baixar_avulsos.py" indice || exit 1
"$PY" -I "$AQUI/baixar_avulsos.py" baixar > "$DADOS/log/avulsos.log" 2>&1 || { echo "falha nos avulsos (veja dados-gente/log/avulsos.log)"; exit 1; }

echo "== montagem e fotos"
"$AQUI/fila.sh" "${AMOSTRAS:-32}" longe || { echo "houve falha na montagem ou nas fotos (veja dados-gente/log/)"; exit 1; }

echo "== folhas, conferência e créditos"
"$PY" -I "$AQUI/folha.py" || exit 1
"$PY" -I "$AQUI/folha.py" "$RAIZ/fotos/gente" "" elenco || exit 1
"$PY" -I "$AQUI/folha.py" "$RAIZ/fotos/gente" _longe || exit 1
# rostos vivos: quatro personagens com cada alvo de forma a 100%, a partir dos .glb exportados
"$GENTIL" "$AQUI/folha_rostos.py" "$RAIZ/fotos/gente/rostos.jpg" 20 porfiri menino1 velho1 svidrigailov > "$DADOS/log/rostos.log" 2>&1 || echo "FALHOU a folha de rostos"
# teste de pele: três arquivos com alguns ossos dobrados
for N in mulher1 mercador1 guarda1_longe; do
  "$GENTIL" "$AQUI/pose_teste.py" "$RAIZ/assets/gente/$N.glb" "$RAIZ/fotos/gente/pose_$N.png" 20 > "$DADOS/log/pose_$N.log" 2>&1 || echo "FALHOU pose $N"
done
ERRO=0
"$PY" -I "$AQUI/conferir.py" || ERRO=1
"$PY" -I "$AQUI/creditos.py" || ERRO=1
[ "$ERRO" -eq 0 ] && echo "tudo certo: assets/gente/ e fotos/gente/ atualizados" || echo "terminou com pendências (veja acima)"
exit $ERRO
