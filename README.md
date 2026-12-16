# Curador de Vídeos - Louvor

Ferramenta para **escolher os vídeos de fundo** que vão para o Holyrics (ou outro
software de projeção do culto).

Quem baixa pacotes de fundos acaba com dezenas de vídeos parecidos e precisa
decidir quais valem a pena. O curador mostra um vídeo de cada vez, já com um
trecho de letra por cima (na fonte, no tamanho e no estilo que você usa). Assim
dá para ver se o texto fica legível, e você marca cada vídeo com algumas teclas:
favorito, excluir, "precisa escurecer", "deixar mais devagar"...

> **Não é um substituto do Holyrics.** Ele não monta cultos, não tem
> repertório nem controla a projeção no domingo. Serve só para fazer a triagem
> dos vídeos antes de importá-los no Holyrics. A projeção em tela cheia existe
> para ver como o vídeo fica no telão ou na TV de verdade.

## O que ele faz

- Toca os vídeos da pasta, um por vez (← →), com a letra de exemplo por cima.
- Mostra vários vídeos ao mesmo tempo numa grade, a galeria (G).
- Marca cada vídeo como **selecionado** ou **excluir**, e com as tags
  **escurecer**, **devagar**, **contador** e **letra-preta**.
- Simula a letra: fonte, tamanho, sombra ou borda, letra preta nos vídeos de
  fundo claro, e texto em slides que passam sozinhos.
- Projeta em tela cheia no monitor ou projetor escolhido (F11).
- Filtra os vídeos pela avaliação (favoritos, excluídos, não avaliados), pelo
  tipo (fundos ou contadores) e pela cor dominante (Azul, Roxo, Vermelho...).
- Apaga de uma vez os vídeos marcados para excluir.

As marcações ficam num arquivo `curadoria.json` **dentro da pasta dos vídeos**.
Os vídeos em si nunca são alterados. Eles só são apagados quando você pede (Shift+X),
e ainda assim vão para a lixeira do sistema.

## Como abrir

Os pacotes prontos ficam na página de
[Releases](https://github.com/rdemetrescu/video-curator/releases).

### Windows

1. Baixe o `video-curator-<versão>-windows-x86_64.zip`.
2. Extraia o zip inteiro numa pasta (por exemplo, em Documentos).
3. Dê dois cliques no `video-curator.exe`.

O zip já traz tudo o que o app precisa: o mpv (`libmpv-2.dll`, que toca os
vídeos) e o ffmpeg (pasta `ffmpeg`, para as cores e a galeria). Mantenha os
arquivos juntos.

Como o app não é assinado digitalmente, o Windows pode avisar que "protegeu o
computador". Clique em **Mais informações** e depois em **Executar assim
mesmo**.

### Linux

1. Baixe o `video-curator-<versão>-linux-x86_64.tar.gz` e extraia.
2. Instale o mpv e o ffmpeg, uma vez só. No Ubuntu 24.04 ou mais novo:
   `sudo apt install libmpv2 ffmpeg`.
3. Rode o `video-curator` da pasta extraída (dois cliques ou
   `./video-curator`).

Funciona no Ubuntu (GNOME), no KDE e em outros ambientes.

### Escolhendo a pasta dos vídeos

Na primeira vez, o app abre a janela do sistema para você escolher a pasta onde
estão os vídeos. Nas vezes seguintes, ele abre direto na última pasta usada.

Para trocar de pasta com o app aberto, aperte **P**.

Quem prefere o terminal também pode passar a pasta direto:

```
video-curator "C:\Users\Fulano\Videos\Fundos"
video-curator ~/Vídeos/fundos
```

## Teclas

| Tecla | Ação |
|---|---|
| ← → | Trocar vídeo |
| Espaço / X | Selecionar / marcar para excluir |
| Shift+X | Apagar os vídeos marcados com X: mostra a lista e, se você confirmar, manda para a lixeira |
| E / D / C / B | Tags `escurecer` / `devagar` / `contador` / `letra-preta` |
| ↑ ↓ | Estilo da letra: normal → sombra → borda |
| F | Fonte da letra (↑ ↓ percorrem as fontes, ← → mudam o tamanho; cada fonte guarda o seu tamanho) |
| B | Letra preta (com borda e sombra brancas) só neste vídeo, para fundos claros. É a tag `letra-preta`: fica gravada e vale também na galeria e na projeção |
| Shift+T | Editar o texto da letra. Blocos separados por uma linha em branco viram slides; o intervalo (padrão 5 s) é configurado na mesma janela |
| T | Próximo slide |
| Ctrl+T | Liga/desliga a troca automática dos slides (começa ligada) |
| H | Modo de exibição: tudo → só indicadores → só vídeo (vale também na projeção) |
| Shift (segurado) | Nos modos "só indicadores" e "só vídeo", mostra os indicadores e a linha com contador, paleta, nome e fps enquanto estiver apertado |
| V | Filtros de visualização: avaliação, tipo e cor (veja abaixo); ↑ ↓ escolhem a cor (← → só andam dentro dos filtros; os outros atalhos continuam valendo) |
| Shift+V | Desliga todos os filtros |
| A | Filtro de avaliação: todos → favoritos → excluídos → não avaliados |
| Shift+C | Filtro de tipo: todos → fundos → contadores |
| G | Galeria: vários vídeos ao mesmo tempo numa grade (veja abaixo) |
| L | Esconde / mostra a letra (na tela normal e na galeria) |
| P | Trocar a pasta dos vídeos |
| M | Escolher os monitores da projeção (padrão: os secundários) |
| F11 | Projetar / parar a projeção |
| Esc | Fecha a janela aberta (fonte, texto, filtros, monitores, apagar). Sem janela aberta, sai da galeria (ou volta para ela, se o vídeo foi aberto por lá). Depois, para a projeção. Não fecha o app |
| Alt+F4 | Fecha o app (numa janela de projeção, para a projeção) |

As janelas de fonte, texto, filtros, monitores e apagar também aparecem na
projeção em tela cheia, em todos os projetores.

## Fluxo sugerido

1. Abra a pasta com os vídeos baixados.
2. Passe por eles com ← →. Aperte Espaço nos que você quer e X nos que não
   servem. Use E, D e C para lembrar de ajustes que vai fazer no Holyrics, e B nos
   de fundo claro, que pedem letra preta.
3. Use os filtros (V): "não avaliados" mostra só o que falta, e a cor agrupa
   os parecidos. A galeria (G) ajuda a comparar vários de uma vez.
4. Aperte Shift+X para mandar para a lixeira os vídeos marcados com X.
5. Importe no Holyrics os vídeos que você selecionou.

## Galeria

Aperte **G** para ver vários vídeos tocando ao mesmo tempo numa grade, já com a
letra em miniatura (do jeito que vai ficar no telão, só que menor), as
marcações e o efeito de escurecer e devagar em cada quadrinho. Ela segue os
filtros (V) e aparece também em todos os projetores. As marcações dos
quadrinhos seguem o modo do H (e o Shift), e o L esconde a letra, como na tela
normal. Enquanto a galeria está aberta, o vídeo grande fica pausado.

| Tecla | Na galeria |
|---|---|
| Setas | Escolhem o vídeo (passando da borda, vira a página) |
| PageUp / PageDown, Home / End | Página anterior / seguinte, primeiro / último vídeo |
| + / − | Quadrinhos maiores ou menores: 2x2, 3x2, 4x3 (padrão), 5x4, 6x4, 8x6 |
| Enter (ou dois cliques) | Abre o vídeo em tamanho real; Esc volta para a grade |
| Espaço, X, E, D, C | Marcam o vídeo selecionado, como na tela normal |
| G ou Esc | Volta para a tela normal |

Tocar os vídeos originais em grade seria pesado demais (cada um é decodificado
inteiro, mesmo aparecendo pequeno). Por isso, na primeira vez, o app gera uma
**prévia** de cada vídeo: uma cópia de 10 segundos em 480x270, de uns 150 KB,
na pasta escondida `.previas`, dentro da pasta dos vídeos. Leva cerca de meio
segundo por vídeo e precisa do ffmpeg (o mesmo da análise de cores). Vídeos
novos ou alterados ganham prévia quando a galeria é aberta de novo, e apagar os
excluídos (Shift+X) apaga as prévias deles também.

## Filtros

A janela **V** junta três filtros, que se combinam (por exemplo, "favoritos
azuis"). Eles valem na tela normal e na galeria:

- **Avaliação** (atalho **A**): todos, favoritos, excluídos ou não avaliados
  (nem favoritado nem marcado para excluir).
- **Tipo** (atalho **Shift+C**): todos, só fundos (a maioria) ou só contadores
  (tag `contador`).
- **Cor** (↑ ↓ com a janela aberta): os grupos da análise de cores, abaixo.

Os filtros ligados aparecem no rodapé e **Shift+V** desliga todos. Trocar
qualquer filtro volta para o primeiro vídeo da lista (1/N). Ao marcar um
vídeo que sai do filtro (por exemplo, favoritar com "não avaliados"), ele
continua na tela até você passar para o próximo; na galeria, a seleção vai
direto para o vizinho.

## Cores dos vídeos

Aperte **V** e clique em **Analisar as cores**. O app tira 8 quadros de cada
vídeo e calcula o brilho, a paleta e a família de cor: Azul, Roxo, Vermelho,
Laranja, Amarelo, Verde, Ciano, Rosa ou Sem cor. Leva alguns segundos por
vídeo, e dá para continuar usando o app enquanto isso. O resultado fica em
`analise.json`, na pasta dos vídeos. Quando aparecerem vídeos novos na pasta,
a mesma janela oferece analisar só eles.

A família de cor vem só das partes coloridas do vídeo. Uma galáxia escura com
estrelas azuladas fica em "Azul". Em "Sem cor" ficam só os vídeos realmente sem
cor (pretos, cinzas ou brancos). No app, o rodapé mostra a paleta do vídeo
atual.

A análise de cores e as prévias da galeria precisam do **ffmpeg**:

- **Windows:** o zip da página de Releases já traz o ffmpeg. Se você montou o
  app por conta própria, copie o `ffmpeg.exe` e o `ffprobe.exe` para a mesma
  pasta do `video-curator.exe` (ou para uma subpasta `ffmpeg` dela). Um ffmpeg
  instalado no sistema (`winget install ffmpeg`) também funciona.
- **Ubuntu:** `sudo apt install ffmpeg`.

## Apagar os excluídos

**Shift+X** abre uma janela com a lista dos vídeos marcados com X e o espaço que
eles ocupam. Se você confirmar, eles vão para a **lixeira** do sistema, de onde
ainda dá para recuperar (as prévias da galeria deles são apagadas). A mesma limpeza tira do `curadoria.json` as marcações
de vídeos que não existem mais.

## Onde achar bons vídeos em loop

Sites com vídeos de fundo que combinam com louvor e funcionam bem em loop no
Holyrics:

- [tommyvideo no Pixabay](https://pixabay.com/pt/users/tommyvideo-3092371/):
  vários fundos em loop, gratuitos pela licença do Pixabay.

Antes de usar, confira a licença de cada site. O Pixabay, por exemplo, não
permite baixar em massa de forma automática, então baixe um por um.

## Linha de comando (opcional)

Tudo também funciona pelo terminal, o que é útil para automatizar:

```
video-curator [PASTA] --analisar     analisa as cores dos vídeos
video-curator [PASTA] --purge [-y]   apaga os vídeos marcados com X
video-curator --help                 mostra a ajuda
```

Sem PASTA, as opções usam a última pasta aberta. Atenção: o `--purge` apaga **de
vez**, sem passar pela lixeira. Ele mostra a lista e pede confirmação antes; com
`-y`, não pergunta.

## Onde ficam as coisas

| Arquivo | Onde | O que guarda |
|---|---|---|
| `curadoria.json` | na pasta dos vídeos | marcações (selecionado, excluir, tags) |
| `analise.json` | na pasta dos vídeos | cores de cada vídeo |
| `.previas/` | na pasta dos vídeos (escondida) | prévias da galeria; pode apagar, elas são geradas de novo |
| `estilo.json` | `~/.config/video-curator/` (Windows: `%APPDATA%\video-curator\`) | texto, fonte, tamanho e estilo da letra |
| `pasta.txt` | mesma pasta do `estilo.json` | última pasta de vídeos aberta |

A lista de fontes mostra as fontes instaladas no sistema. No Windows, isso
inclui as de `C:\Windows\Fonts` e as instaladas só para o seu usuário. Ficam de
fora as fontes sem as letras do português (á, ã, ç...) e as de símbolos.
Variantes que desenham as letras do mesmo jeito (por exemplo, as Nerd Fonts
Mono/Propo) aparecem uma vez só.

---

## Para desenvolvedores

O app é nativo, feito em Rust com eframe/egui sobre OpenGL. Os vídeos tocam pelo
libmpv.

### Build no Linux

```bash
sudo apt install libmpv-dev
cargo build --release
```

No Linux, o app usa X11. Em sessões Wayland, ele roda via XWayland.

Sem NVIDIA, os vídeos são decodificados pela VA-API no modo `vaapi-copy`. No modo
direto (`vaapi`), placas Intel Lunar Lake às vezes mostravam blocos pretos depois de
trocar de vídeo. A variável `VIDEO_CURATOR_HWDEC` troca o modo, por exemplo `no`
(só processador) ou `auto-safe`. A janela de
escolher pasta usa o xdg-desktop-portal, que já vem no GNOME e no KDE.

### Gerar o .exe para Windows (a partir do Linux)

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64
```

Baixe um pacote **mpv-dev x86_64** (por exemplo, os builds de
shinchiro/mpv-winbuild-cmake) e extraia numa pasta. Ela precisa conter os
arquivos `libmpv.dll.a` e `libmpv-2.dll`. Depois:

```bash
MPV_LIB_DIR=/caminho/mpv-dev cargo build --release --target x86_64-pc-windows-gnu
```

Para rodar, o `video-curator.exe` precisa do `libmpv-2.dll` na mesma pasta (e,
para as cores e a galeria, do ffmpeg).

### Gerar os pacotes

Os pacotes da página de Releases são montados por dois scripts:

- `packaging/windows.sh`: compila o `.exe` (no Linux, com o mingw), baixa o
  `libmpv-2.dll` mais novo (shinchiro/mpv-winbuild-cmake) e o ffmpeg estável
  mais novo (BtbN/FFmpeg-Builds), e monta o zip com um `LEIA-ME.txt` que traz
  as licenças. Precisa de `mingw-w64`, `p7zip-full`, `zip` e `unzip`.
- `packaging/linux.sh`: compila e monta o `tar.gz`.

Os dois deixam o pacote em `target/`. O GitHub Actions
(`.github/workflows/release.yml`) roda esses scripts sozinho: ao enviar uma tag
de versão, ele cria a release com os dois pacotes.

```bash
git tag v0.2.0
git push origin v0.2.0
```

Pela aba Actions do GitHub ("Run workflow"), ele só gera os pacotes, sem
publicar, para testar.

No Windows, o `.exe` abre sem a janela preta do console. Quando é chamado pelo
terminal com opções, ele escreve a saída nesse terminal.

## Licença

Copyright (C) 2026 Roger Constantin Demetrescu

Este programa é software livre: você pode redistribuí-lo e modificá-lo sob os
termos da GNU General Public License, versão 3 ou (a seu critério) qualquer
versão posterior. Ele é distribuído na esperança de ser útil, mas SEM NENHUMA
GARANTIA. Veja o arquivo [LICENSE](LICENSE).

Os pacotes para Windows incluem o mpv (GPL 2 ou posterior) e o FFmpeg (GPL 3);
as licenças e os links para o código-fonte deles estão no `LEIA-ME.txt` do zip.
