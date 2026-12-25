#!/usr/bin/env bash
# Monta o pacote do Linux (tar.gz) com o binário, o ícone, o script do atalho
# no menu e o LEIA-ME. O mpv e o ffmpeg vêm do sistema (sudo apt install
# libmpv2 ffmpeg).
#
# Uso: packaging/linux.sh [VERSÃO]     (padrão: a versão do Cargo.toml)
# Precisa: libmpv-dev. O GitHub Actions (.github/workflows/release.yml) roda
# este mesmo script.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
WORK=target/pacote-linux
APP="$WORK/video-loop-curator"
OUT="target/video-loop-curator-${VERSION}-linux-x86_64.tar.gz"
rm -rf "$WORK" "$OUT"
mkdir -p "$APP"

cargo build --release
cp target/release/video-loop-curator "$APP/"
cp assets/icone-256.png "$APP/video-loop-curator.png"
cp packaging/instalar-atalho.sh "$APP/"
sed "s/{VERSAO}/$VERSION/" packaging/LEIA-ME-linux.txt > "$APP/LEIA-ME.txt"
cp LICENSE "$APP/LICENSE.txt"

tar -C "$WORK" -czf "$OUT" video-loop-curator
echo "== pronto: $OUT ($(du -h "$OUT" | cut -f1))"
