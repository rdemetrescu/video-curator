#!/usr/bin/env bash
# Monta o pacote do Windows (zip) a partir do Linux: compila o .exe com o mingw
# e junta o libmpv-2.dll, o ffmpeg (na subpasta ffmpeg\) e o LEIA-ME. Deixa
# também o .exe sozinho, para quem só quer atualizar o app.
#
# Uso: packaging/windows.sh [VERSÃO]     (padrão: a versão do Cargo.toml)
# Precisa: rustup target add x86_64-pc-windows-gnu, mingw-w64, 7z, curl,
# python3 e zip. O GitHub Actions (.github/workflows/release.yml) roda este
# mesmo script.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
WORK=target/pacote-windows
APP="$WORK/video-loop-curator"
OUT="target/video-loop-curator-${VERSION}-windows-x86_64.zip"
# O .exe avulso leva o nome final: para atualizar, é só substituir o antigo
EXE="target/pacote-windows-exe/video-loop-curator.exe"
rm -rf "$WORK" "$OUT" "$(dirname "$EXE")"
mkdir -p "$(dirname "$EXE")"
mkdir -p "$WORK/dl" "$WORK/mpv" "$APP/ffmpeg"

# Endereço do arquivo mais novo de uma release do GitHub cujo nome casa com a
# expressão (desempate pela versão nos números do nome).
asset() {
    local api="$1" pattern="$2"
    curl -fsSL ${GITHUB_TOKEN:+-H "Authorization: Bearer $GITHUB_TOKEN"} "$api" |
        python3 -c '
import json, re, sys
pattern = re.compile(sys.argv[1])
assets = [a for a in json.load(sys.stdin)["assets"] if pattern.match(a["name"])]
if not assets:
    sys.exit("nenhum arquivo casa com " + sys.argv[1])
key = lambda a: [int(n) for n in re.findall(r"\d+", a["name"])]
best = max(assets, key=key)
print(best["browser_download_url"], best["name"])
' "$pattern"
}

echo "== libmpv (shinchiro/mpv-winbuild-cmake)"
read -r MPV_URL MPV_NAME < <(asset \
    https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest \
    '^mpv-dev-x86_64-[0-9]{8}-git-.*\.7z$')
echo "   $MPV_NAME"
curl -fsSL -o "$WORK/dl/mpv.7z" "$MPV_URL"
7z x -y -o"$WORK/mpv" "$WORK/dl/mpv.7z" >/dev/null

echo "== ffmpeg (BtbN/FFmpeg-Builds, versão estável mais nova)"
read -r FF_URL FF_NAME < <(asset \
    https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/tags/latest \
    '^ffmpeg-n[0-9.]+-latest-win64-gpl-shared-[0-9.]+\.zip$')
echo "   $FF_NAME"
curl -fsSL -o "$WORK/dl/ffmpeg.zip" "$FF_URL"
unzip -q -o "$WORK/dl/ffmpeg.zip" -d "$WORK/dl"
FF_DIR="$WORK/dl/${FF_NAME%.zip}"
cp "$FF_DIR"/bin/ffmpeg.exe "$FF_DIR"/bin/ffprobe.exe "$FF_DIR"/bin/*.dll "$APP/ffmpeg/"
cp "$FF_DIR/LICENSE.txt" "$APP/ffmpeg/LICENSE.txt"

echo "== compilando o video-loop-curator.exe"
MPV_LIB_DIR="$PWD/$WORK/mpv" cargo build --release --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/video-loop-curator.exe "$APP/"
cp target/x86_64-pc-windows-gnu/release/video-loop-curator.exe "$EXE"
cp "$WORK/mpv/libmpv-2.dll" "$APP/"
sed 's/$/\r/' LICENSE > "$APP/LICENSE.txt"

# LEIA-ME com as versões incluídas, com quebras de linha do Windows
{
    sed "s/{VERSAO}/$VERSION/; s/{MPV}/${MPV_NAME%.7z}/; s/{FFMPEG}/${FF_NAME%.zip}/" \
        packaging/LEIA-ME-windows.txt
} | sed 's/$/\r/' > "$APP/LEIA-ME.txt"

(cd "$WORK" && zip -qr -9 "$OLDPWD/$OUT" video-loop-curator)
echo "== pronto: $OUT ($(du -h "$OUT" | cut -f1))"
echo "== pronto: $EXE ($(du -h "$EXE" | cut -f1))"
