# video-curator

Curador de vídeos de fundo para o louvor: janela nativa (eframe/egui + OpenGL)
com o vídeo tocando via libmpv, a letra de exemplo por cima e projeção em
tela cheia nos monitores escolhidos. As marcações ficam em `curadoria.json`,
dentro da pasta dos vídeos.

```
video-curator [PASTA] [--purge [-y]]
```

| Tecla | Ação |
|---|---|
| ← → | Trocar vídeo |
| ↑ ↓ | Letra: alterna sem efeito → borda → sombra → borda + sombra (mantém a fonte) |
| L | Escolher a fonte da letra (fontes instaladas no sistema) |
| F / X | Selecionar / marcar para excluir |
| 1–9 | Tags (`escurecer`, `devagar`, `contador`, …) |
| C | Letra branca/preta |
| H | Modo de exibição: tudo → só indicadores → só vídeo |
| M | Escolher monitores de projeção (padrão: os secundários) |
| F11 | Projetar / parar projeção em todos os monitores |
| Esc | Projetando: para a projeção. Sem projeção: encerra o app |

A fonte, a borda e a sombra da letra ficam gravadas em
`~/.config/video-curator/estilo.json` (no Windows, `%APPDATA%\video-curator\estilo.json`).

## Build no Linux (Ubuntu)

```bash
sudo apt install libmpv-dev
cargo build --release
```

No Linux o app usa X11. Em sessões Wayland ele roda via XWayland.

## Cross-compiling para Windows

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64
```

Baixe um pacote **mpv-dev x86_64** (por exemplo, os builds de
shinchiro/mpv-winbuild-cmake) e extraia numa pasta. Ela precisa conter
`libmpv.dll.a` e `libmpv-2.dll`. Depois:

```bash
MPV_LIB_DIR=/caminho/mpv-dev cargo build --release --target x86_64-pc-windows-gnu
```

Para distribuir, copie juntos:
- `target/x86_64-pc-windows-gnu/release/video-curator.exe`
- `libmpv-2.dll`
