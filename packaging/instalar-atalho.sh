#!/usr/bin/env bash
# Cria o atalho do Curador de Vídeos em Loop no menu de aplicativos (com o
# ícone), apontando para o programa desta pasta. Rode de novo se mudar a
# pasta de lugar. Com --remover, apaga o atalho.
#
# Só mexe na pasta do seu usuário (~/.local/share): não precisa de sudo.
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
DESKTOP="$DATA/applications/video-loop-curator.desktop"
ICON="$DATA/icons/hicolor/256x256/apps/video-loop-curator.png"

if [[ "${1:-}" == "--remover" ]]; then
    rm -f "$DESKTOP" "$ICON"
    echo "Atalho removido."
    exit 0
fi

mkdir -p "$(dirname "$DESKTOP")" "$(dirname "$ICON")"
cp "$DIR/video-loop-curator.png" "$ICON"
cat > "$DESKTOP" <<DESK
[Desktop Entry]
Type=Application
Name=Curador de Vídeos em Loop
Comment=Escolher os vídeos de fundo para o Holyrics (ou outro programa)
Exec="$DIR/video-loop-curator"
Icon=video-loop-curator
Terminal=false
Categories=AudioVideo;Video;
StartupWMClass=video-loop-curator
DESK
# Para o menu achar o atalho na hora (se as ferramentas existirem)
update-desktop-database "$(dirname "$DESKTOP")" 2>/dev/null || true
gtk-update-icon-cache -q "$DATA/icons/hicolor" 2>/dev/null || true
echo "Atalho criado: procure \"Curador de Vídeos em Loop\" no menu de aplicativos."
