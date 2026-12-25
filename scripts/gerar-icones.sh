#!/usr/bin/env bash
# Gera, a partir de assets/icone.svg, os ícones usados pelo app:
# - assets/icone-256.png: o da janela (embutido no executável) e o do atalho
#   do Linux;
# - assets/icone.ico: o do .exe no Windows, com um desenho por tamanho (16 a
#   256), para ficar nítido na barra de tarefas e no Explorer.
#
# Rode de novo depois de mudar o SVG. Precisa do ffmpeg (com librsvg, como o
# do Ubuntu) e do python3 com o Pillow.
set -euo pipefail
cd "$(dirname "$0")/.."

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
SIZES=(16 24 32 48 64 128 256)
for s in "${SIZES[@]}"; do
    ffmpeg -v error -y -width "$s" -height "$s" -i assets/icone.svg "$TMP/$s.png"
done
cp "$TMP/256.png" assets/icone-256.png
python3 - "$TMP" "${SIZES[@]}" <<'PY'
import sys
from PIL import Image
tmp, sizes = sys.argv[1], [int(s) for s in sys.argv[2:]]
images = [Image.open(f"{tmp}/{s}.png").convert("RGBA") for s in sizes]
images[-1].save("assets/icone.ico", sizes=[(s, s) for s in sizes], append_images=images[:-1])
PY
echo "== assets/icone-256.png e assets/icone.ico gerados"
