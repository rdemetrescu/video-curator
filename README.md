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
| ↑ ↓ | Estilo da letra: normal → sombra → borda (mantém a fonte) |
| Espaço / X | Selecionar / marcar para excluir |
| E / D / C | Tags `escurecer` / `devagar` / `contador` |
| Shift+T | Editar o texto da letra. Blocos separados por linha em branco viram slides; o intervalo (padrão 5 s) é configurado na mesma janela |
| t | Próximo slide |
| Ctrl+T | Liga/desliga a troca automática dos slides (começa ligada) |
| F | Fonte da letra (↑ ↓ percorrem as fontes, ← → mudam o tamanho; cada fonte guarda o seu) e estilo |
| B | Letra branca/preta |
| H | Modo de exibição: tudo → só indicadores → só vídeo |
| M | Escolher monitores de projeção (padrão: os secundários) |
| F11 | Projetar / parar projeção em todos os monitores |
| Esc | Fecha a janela aberta (fonte, texto, monitores); sem janela, para a projeção; sem projeção, encerra o app |

O texto, a fonte, o tamanho e o estilo da letra ficam gravados em
`~/.config/video-curator/estilo.json` (no Windows, `%APPDATA%\video-curator\estilo.json`).

A lista de fontes mostra as instaladas no sistema (no Windows, as de `C:\Windows\Fonts`
e as instaladas só para o usuário). Ficam de fora as que não têm as letras do português
(á, ã, ç…) e as de símbolos; variantes que desenham as letras igual (ex.: as Nerd Fonts
Mono/Propo) aparecem uma vez só.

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
