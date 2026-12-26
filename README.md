# Curador de Vídeos em Loop

Ferramenta para **escolher os vídeos de fundo** que vão para o Holyrics (ou outro
software de projeção do culto).

![Tela principal: vídeo de fundo com a letra por cima e a barra com os dados do vídeo (a proporção 16:9 em laranja, porque a tela é 16:10), as teclas e as marcações](docs/screenshots/tela-principal.jpg)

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
- Mostra vários vídeos ao mesmo tempo numa grade, a galeria (g).
- Marca cada vídeo como **selecionado** ou **excluir**, e com as tags
  **escurecer**, **devagar**, **contador** e **letra-preta**.
- Simula a letra: fonte, tamanho, sombra ou borda, letra preta nos vídeos de
  fundo claro, e texto em slides que passam sozinhos ou à mão (inclusive pelo
  passador de slides sem fio). Para escolher a fonte, dá para marcar as
  preferidas e comparar com uma frase de teste.
- Mostra a resolução, a proporção, a duração, o fps, o tamanho e a taxa de
  bits de cada vídeo. Avisa em laranja quando ele é menor que a tela ou tem
  outra proporção, e em vermelho quando o arquivo é mais pesado do que
  precisa.
- Grava uma cópia mais leve de um vídeo pesado (Shift+C), para comparar com o
  original na projeção, e uma cópia sem som de um vídeo com música (Shift+S).
- Aponta os vídeos que dão um pulo na volta do loop (selo roxo), mostra onde
  o vídeo está numa barra fina (p) e toca só a volta do loop (j), para
  conferir se o fim emenda bem com o começo.
- Projeta em tela cheia no monitor ou projetor escolhido (F11), preenchendo a
  tela ou no tamanho original do vídeo (s). Também simula a tela do culto
  (v), para ver o vídeo como ele vai ficar lá sem estar com ela.
- Filtra os vídeos pela avaliação (favoritos, excluídos, não avaliados), pelo
  tipo (fundos ou contadores), pela emenda do loop (com ou sem corte) e pela
  cor dominante (Azul, Roxo, Vermelho...), e busca pelo nome (/).
- Apaga de uma vez os vídeos marcados para excluir.

As marcações ficam num arquivo `curadoria.json` **dentro da pasta dos vídeos**.
Os vídeos em si nunca são alterados (as cópias do Shift+C e do Shift+S são
arquivos novos, ao lado do original). Eles só são apagados quando você pede (Shift+X),
e ainda assim vão para a lixeira do sistema.

## Como abrir

Os pacotes prontos ficam na página de
[Releases](https://github.com/rdemetrescu/video-loop-curator/releases).
O que mudou em cada versão está no [CHANGELOG](CHANGELOG.md).

### Windows

1. Baixe o `video-loop-curator-<versão>-windows-x86_64.zip` (o pacote completo).
2. Extraia o zip inteiro numa pasta (por exemplo, em Documentos).
3. Dê dois cliques no `video-loop-curator.exe`.

O zip já traz tudo o que o app precisa: o mpv (`libmpv-2.dll`, que toca os
vídeos) e o ffmpeg (pasta `ffmpeg`, para a análise dos vídeos, a galeria e a
cópia leve). Mantenha os arquivos juntos.

**Para atualizar**, não precisa baixar o zip de novo: baixe só o
`video-loop-curator.exe` da versão nova e substitua o antigo na pasta. O mpv e o
ffmpeg continuam os mesmos. Vindo da 0.3.1 ou de antes, quando o programa se
chamava `video-curator.exe`, apague o antigo; as configurações vêm junto
sozinhas.

Como o app não é assinado digitalmente, o Windows pode avisar que "protegeu o
computador". Clique em **Mais informações** e depois em **Executar assim
mesmo**.

### Linux

1. Baixe o `video-loop-curator-<versão>-linux-x86_64.tar.gz` e extraia.
2. Instale o mpv e o ffmpeg, uma vez só. No Ubuntu 24.04 ou mais novo:
   `sudo apt install libmpv2 ffmpeg`.
3. Rode o `video-loop-curator` da pasta extraída (dois cliques ou
   `./video-loop-curator`).
4. (Opcional) Para ter o app no menu de aplicativos, com o ícone, rode
   `./instalar-atalho.sh` na mesma pasta. No GNOME (o padrão do Ubuntu), é
   esse atalho que faz o ícone aparecer no dock e no Alt+Tab; sem ele, aparece
   uma engrenagem. O arquivo do programa, no gerenciador de arquivos,
   continua com a engrenagem: no Linux, o ícone fica só no atalho. Se mudar a
   pasta de lugar, rode de novo; `./instalar-atalho.sh --remover` apaga o
   atalho.

Funciona no Ubuntu (GNOME), no KDE e em outros ambientes.

### Escolhendo a pasta dos vídeos

Na primeira vez, o app abre sem pasta, com um botão para escolher a pasta onde
estão os vídeos (ou **Ctrl+O**), que abre a janela do sistema. Nas vezes
seguintes, ele abre direto na última pasta usada.

Para trocar de pasta com o app aberto, aperte **Ctrl+O**.

O app lista os vídeos `.mp4`, `.mov`, `.mkv`, `.webm` e `.avi` da pasta (sem
entrar nas subpastas). Com o app aberto, ele olha a pasta a cada 5 segundos:
vídeos copiados para ela entram na lista (só depois que a cópia termina), e
os apagados por fora saem.

Quem prefere o terminal também pode passar a pasta direto:

```
video-loop-curator "C:\Users\Fulano\Videos\Fundos"
video-loop-curator ~/Vídeos/fundos
```

## Fluxo sugerido

1. Abra a pasta com os vídeos baixados.
2. Na janela de monitores (m), ligue **Simular outra tela** com a resolução
   do projetor ou da TV da igreja: assim os selos laranja apontam os vídeos
   pequenos ou de outra proporção para a tela do culto (veja Simular a tela
   do culto).
3. Passe pelos vídeos com ← →. Aperte Espaço nos que você quer e x nos que
   não servem. Use e, d e c para lembrar de ajustes que vai fazer no
   Holyrics, e b nos de fundo claro, que pedem letra preta.
4. Use os filtros (f): "não avaliados" mostra só o que falta, e a cor agrupa
   os parecidos; / busca pelo nome. A galeria (g) ajuda a comparar vários de
   uma vez.
5. Os vídeos com o selo roxo "corte no loop" dão um pulo na volta. Na dúvida
   se um vídeo emenda bem, aperte j para ver a volta do loop.
6. Nos vídeos com a taxa em vermelho, aperte Shift+C para gravar uma cópia
   mais leve, e compare os dois na projeção. Nos com o selo "com som", aperte
   Shift+S para gravar uma cópia sem som.
7. Aperte Shift+X para mandar para a lixeira os vídeos marcados com x.
8. Importe no Holyrics os vídeos que você selecionou: filtre os favoritos e
   use Shift+Clique para vê-los no gerenciador de arquivos, prontos para
   arrastar.

## Teclas

A barra embaixo do vídeo mostra só os atalhos principais. **?** (no teclado
brasileiro, Shift+/) ou **F1** abre a lista completa, com os cliques do mouse.

As teclas aparecem como se apertam: letra minúscula é a tecla sozinha.
Segurar o Shift junto não muda nada, menos em cinco: **Shift+X**, **Shift+F**,
**Shift+C** e **Shift+S** são outros atalhos, e o **t** só funciona sem Shift.

**Vídeos e marcações**

| Tecla | Ação |
|---|---|
| ← → | Trocar vídeo |
| Espaço / x | Selecionar (favorito) / marcar para excluir |
| e / d / c / b | Tags `escurecer` / `devagar` / `contador` / `letra-preta` (veja Marcações) |
| g | Galeria: vários vídeos ao mesmo tempo numa grade (veja abaixo) |
| f | Filtros: avaliação, tipo, emenda do loop e cor (veja abaixo). Com a janela aberta, **a** troca a avaliação, **t** o tipo, **l** a emenda e ↑ ↓ a cor |
| / | Busca pelo nome (veja Filtros) |
| Shift+F | Desliga todos os filtros e a busca |
| Ctrl+O | Trocar a pasta dos vídeos |
| Ctrl+Clique | Abre a pasta no gerenciador de arquivos (Explorer, no Windows) com o vídeo selecionado. Na galeria, vale a miniatura clicada |
| Shift+Clique | O mesmo, com todos os vídeos que passam pelos filtros selecionados: por exemplo, filtre os favoritos e arraste-os de lá para o Holyrics (ou outro programa) |
| Ctrl+, | Configurações: alerta de taxa de bits, análise dos vídeos e decodificação do vídeo |

**Arquivos** (na janela de atalhos, as teclas que gravam arquivos novos
aparecem em verde, e a que apaga, em vermelho)

| Tecla | Ação |
|---|---|
| Shift+C | Grava uma cópia mais leve do vídeo atual, ao lado dele (veja Vídeos pesados) |
| Shift+S | Grava uma cópia sem som do vídeo atual, ao lado dele (veja Vídeos com som) |
| Shift+X | Apagar os vídeos marcados com x: mostra a lista e, se você confirmar, manda para a lixeira |

**Letra e slides**

| Tecla | Ação |
|---|---|
| ↑ ↓ | Estilo da letra: normal → sombra → borda |
| l | Esconde / mostra a letra (na tela normal e na galeria) |
| t | Menu de texto (veja A letra): **e** editar o texto, **f** fonte, **n** / **p** próximo / anterior slide, **t** liga/desliga o temporizador, **i** intervalo dos slides |
| PageDown / PageUp | Próximo / anterior slide (é o que o passador de slides sem fio manda) |

**Tela e projeção**

| Tecla | Ação |
|---|---|
| h | Modo de exibição: tudo → só indicadores → só vídeo (vale também na projeção) |
| Shift (segurado) | Nos modos "só indicadores" e "só vídeo", mostra os indicadores e a linha de informações enquanto estiver apertado |
| s | Vídeo preenchendo a tela ↔ no tamanho original (veja Dados do vídeo e da tela) |
| p | Barra de progresso fina embaixo do vídeo, liga/desliga (vale também na projeção) |
| j | Toca a emenda do loop: os 2 últimos segundos e os 2 primeiros, e para. Apertar j de novo repete; ← → passam para a emenda do próximo; Esc volta ao loop normal (veja Emenda do loop) |
| m | Escolher os monitores da projeção (padrão: os secundários). Com a janela aberta, as teclas 1, 2, 3… ligam e desligam cada monitor |
| F11 | Projetar / parar a projeção |
| v | Liga e desliga a tela simulada: ver como na tela do culto ou na tela real (veja Simular a tela do culto) |
| r | Tela simulada na projeção: o maior possível / tamanho real |
| Ctrl+M | Diagnóstico das telas (veja Dados do vídeo e da tela). Ctrl+M de novo ou Esc sai |
| Esc | Volta um passo: sai do diagnóstico das telas ou do menu de texto; fecha a janela aberta; sai do modo emenda (j); sai da galeria (ou volta para ela, se o vídeo foi aberto por lá); para a projeção. Não fecha o app: para sair, feche a janela |
| ? ou F1 | Lista de todos os atalhos (teclas e cliques). Esc ou ? de novo fecha |
| Tab / Shift+Tab | Nas janelas: passa de um controle a outro (veja Janelas pelo teclado, logo abaixo) |

Só uma janela (fonte, texto, filtros, monitores, apagar, configurações) fica
aberta por vez: abrir uma fecha a outra. A lista de atalhos (?) é a exceção:
ela abre por cima da janela aberta, e o Esc a fecha primeiro, voltando para a
de baixo.

### Janelas pelo teclado

Toda janela dá para usar só com o teclado, como os diálogos de um programa
comum:

- **Tab** e **Shift+Tab** passam de um controle a outro, marcado com um
  contorno amarelo. Clicar num controle também o marca.
- **Espaço** ou **Enter** acionam o botão ou a caixa marcada; **Esc** fecha
  a janela (com uma lista de escolha aberta, como o Peso, fecha só a lista).
- Numa lista ou num grupo de opções (Normal / Sombra / Borda, as abas das
  configurações, as resoluções), as **setas** trocam a escolha; **Home** e
  **End** vão para a primeira e a última, e **PageUp** e **PageDown** pulam
  uma página. Na lista de fontes, digitar a primeira letra pula para a fonte.
- Sem nada marcado, a primeira seta entra na janela. Nas janelas de fonte e
  de filtros, as setas já andam direto pela lista de fontes e pela de cores.
- Com uma janela aberta, as teclas são dela: as setas, o Espaço e as letras
  não mexem no vídeo atrás. Valem só as teclas que a janela mostra (como
  **a**, **t** e **l** nos filtros, ou **1**, **2**, **3**… nos monitores), a
  tecla que a abriu (que a fecha), **?** e os atalhos com Ctrl.

As janelas também aparecem na projeção em tela cheia, em todos os
projetores: assim dá para usá-las mesmo quando a janela principal fica
minimizada (veja Projeção).

## Marcações

Cada vídeo pode receber uma avaliação e algumas tags. Algumas tags são
lembretes do que ajustar depois no Holyrics, e o app já mostra o vídeo com o
ajuste aplicado, para você ver se fica bom:

| Tecla | Marcação | Para que serve | No app |
|---|---|---|---|
| Espaço | <img src="docs/screenshots/icone-favorito.png" height="22" alt="estrela"> **Favorito** | Vídeo que vale importar | Estrela nos indicadores |
| x | **Excluir** | Vídeo que não serve; Shift+X apaga | Borda vermelha |
| e | <img src="docs/screenshots/icone-escurecer.png" height="22" alt="lua"> **escurecer** | Fundo claro ou forte demais para a letra | O vídeo aparece escurecido |
| d | <img src="docs/screenshots/icone-devagar.png" height="22" alt="tartaruga"> **devagar** | Movimento rápido demais | O vídeo toca na metade da velocidade |
| c | **contador** | Contagem regressiva antes do culto | Sem letra por cima (veja Contadores) |
| b | **letra-preta** | Fundo claro, que pede letra preta | A letra fica preta (veja A letra) |

Nos modos mais discretos do h, as marcações aparecem como ícones no canto
inferior direito, e também em cada miniatura da galeria:

<img src="docs/screenshots/indicadores.png" width="216" alt="Indicadores: estrela (favorito), lua (escurecer) e tartaruga (devagar)">

## A letra

A letra de exemplo serve para ver se o texto fica legível em cada vídeo, do
jeito que vai aparecer no culto. ↑ ↓ trocam o efeito (normal, sombra ou
borda), e o resto fica no **menu de texto**: aperte **t** e aparece um quadro
com as opções; a próxima tecla escolhe (Esc ou qualquer outra tecla cancela).

<img src="docs/screenshots/menu-texto.png" width="374" alt="Menu de texto (t) sobre o vídeo: e editar o texto, f fonte, n próximo slide, p slide anterior, t desligar o temporizador, i intervalo dos slides (agora 5 s); Esc cancela">

| Depois do t | Ação |
|---|---|
| e | Editar o texto da letra. Cada bloco separado por uma linha em branco vira um slide. A letra na tela só muda quando você salva (**Ctrl+S**); Esc ou fechar a janela descarta as alterações |
| f | Escolher a fonte (entre as instaladas no computador), o peso e o tamanho. ↑ ↓ percorrem as fontes (ou digite a primeira letra) e ← → mudam o tamanho; cada fonte guarda o seu tamanho. Fontes variáveis (um arquivo só com todos os pesos, comum no Google Fonts) mostram todos os pesos. O botão **Frase de teste** troca a letra por todas as letras, maiúsculas e minúsculas, e os acentos, até fechar a janela. A ☆ ao lado de cada fonte (ou o Espaço, para a fonte atual) marca as preferidas, e **★ Só as preferidas** mostra só elas, todas no mesmo tamanho, para comparar quanto espaço cada uma ocupa |
| n / p | Próximo / anterior slide. Passar à mão desliga o temporizador |
| t | Liga / desliga a troca automática dos slides (começa ligada) |
| i | Intervalo entre os slides: o valor atual já vem selecionado; digite os segundos (aceita fração, como 2,5) e Enter, que já liga o temporizador |

Para passar os slides com um passador sem fio, use **PageDown** e **PageUp**
(o que o passador manda): fazem o mesmo que **t n** e **t p**. Tudo isso
(fonte, tamanho, efeito, texto e intervalo) fica gravado e vale para todos os
vídeos.

![Janela de fonte (t f) aberta sobre o vídeo: lista das fontes instaladas, peso, efeito e tamanho, com a letra ao fundo](docs/screenshots/fonte.jpg)

<img src="docs/screenshots/texto.png" width="450" alt="Janela de texto (t e): três blocos separados por linhas em branco viram três slides, com o botão Salvar (Ctrl+S); Esc descarta as alterações">

A cor da letra é a exceção: ela é branca em todos os vídeos, e só fica preta
(com borda e sombra brancas) naqueles em que você aperta **b**, os de fundo
claro. A escolha fica gravada em cada vídeo (tag `letra-preta`) e vale também
na galeria e na projeção.

![Vídeo de fundo claro com a letra preta ligada (b): o botão "letra-preta" aparece aceso na barra](docs/screenshots/letra-preta.jpg)

## Contadores

Alguns vídeos são **contadores**: a contagem regressiva que roda antes do culto
começar. Marque esses com **c** (tag `contador`). Eles aparecem **sem a letra
por cima**, na tela normal, na galeria e na projeção, porque no culto eles não
levam texto. O filtro de tipo (**t** na janela de filtros) separa os fundos dos contadores.

![Contador (tag "contador" acesa na barra): o vídeo aparece sem a letra por cima](docs/screenshots/contador.jpg)

## Projeção

Para ver como o vídeo fica no telão ou na TV de verdade, escolha os monitores
com **m** (um ou mais; o padrão são os secundários) e aperte **F11**. A
projeção em tela cheia mostra o mesmo que a janela principal: vídeo, letra e,
conforme o modo do **h**, a barra e as marcações. As janelas (fonte, filtros
etc.) também aparecem nos projetores. Se a janela principal estiver num
monitor que recebe a projeção, ela é minimizada. **F11** ou **Esc** param a
projeção.

Na janela de monitores, cada um aparece com a resolução e a proporção (16:9,
21:9...), e as teclas **1**, **2**, **3**… ligam e desligam cada um. Monitores
em pé (girados) aparecem com a proporção em pé (9:16, 10:16...). A mesma
janela tem **Simular outra tela**, para ver o vídeo como na tela do culto
(veja Simular a tela do culto).

<img src="docs/screenshots/monitores.png" width="450" alt="Janela de monitores (m): lista dos monitores com resolução, proporção e posição, as teclas 1, 2, 3… para ligar e desligar cada um, e o botão Projetar (F11)">

## Dados do vídeo e da tela

Ao lado do nome do vídeo, a barra mostra a resolução, a proporção, a duração,
o fps, o tamanho do arquivo e a taxa de bits, por exemplo `1920×1080 · 16:9 ·
15 s · 30 fps · 12 MB · 6,7 Mbps`. Passando o mouse, aparece o que é cada
número. A taxa de bits fica vermelha quando o arquivo é pesado demais (veja
Vídeos pesados).

Duas dessas informações viram um **selo laranja** quando não casam com a
tela onde o vídeo aparece (o projetor, quando está projetando; senão, o
monitor da janela) ou com a tela simulada (veja Simular a tela do culto):

- **Resolução:** o vídeo é menor que a tela em alguma medida (um 1280×720 num
  projetor 1920×1080, ou um 1920×1080 num monitor 1920×1200). Para preencher a
  tela, ele vai ser ampliado e pode ficar borrado.
- **Proporção:** a do vídeo é outra (um 4:3 numa tela 16:9). Preenchendo a
  tela, ele vai ser cortado em cima e embaixo, ou dos lados.

As proporções aparecem com os nomes usados no mercado, mesmo quando a conta
não é exata: 1366×768 é 16:9, e 2560×1080 e 3440×1440 são 21:9. Vídeos e telas
com o mesmo nome não ganham o selo de proporção.

**s** troca como o vídeo ocupa a tela:

- **Preenchendo** (o padrão): cobre a tela toda, sem faixas pretas, cortando o
  que sobra.
- **Tamanho original:** o vídeo fica na proporção dele, centralizado, com o
  resto em preto. Nunca é ampliado: um vídeo menor que a tela fica menor, com
  bordas pretas em volta, e um maior é reduzido até caber. Na janela
  principal, mostra em miniatura o que o projetor mostra.

**Ctrl+M** liga o diagnóstico das telas: no lugar do vídeo e da letra, cada
janela (a principal e cada projetor) mostra qual monitor ela é, a resolução e
a proporção dele e, embaixo, as do vídeo atual, com os mesmos selos laranja.
← → continuam trocando de vídeo, para comparar. Ctrl+M de novo ou Esc sai.

<img src="docs/screenshots/diagnostico.png" width="600" alt="Diagnóstico das telas (Ctrl+M) no monitor 1 (eDP-1): a tela é 1920×1200, proporção 16:10; embaixo, o vídeo 1920×1080 e 16:9, os dois em selo laranja porque não casam com a tela">

### Simular a tela do culto

Os selos comparam o vídeo com a tela onde ele aparece, mas o que importa é a
tela do culto. Para fazer a curadoria pensando nela sem estar lá, marque
**Simular outra tela** na janela de monitores (**m**) e escolha a resolução
dela (por exemplo, a 1280×800 do projetor da igreja), num dos botões ou
digitando a largura e a altura.

- **Os selos** de resolução e proporção passam a comparar o vídeo com a tela
  simulada, em qualquer monitor, e a barra mostra o selo amarelo **Tela
  simulada: 1280×800**. Na janela principal, o vídeo continua aparecendo como
  sempre.
- **Na projeção (F11)**, a tela simulada aparece como um retângulo no meio de
  cada monitor projetado, com preto em volta: o vídeo, a letra e a barra
  ficam dentro dele, cortados e posicionados como na tela do culto.
- **r** troca entre a mesma proporção, o maior possível (o padrão), e o
  tamanho real, em pixels. A janela de monitores e o selo da barra mostram
  qual está valendo ("ampliada" ou "tamanho real").
- **v** liga e desliga a simulação a qualquer momento, para comparar com a
  tela de verdade sem mexer na escolha dos monitores. Desligar não esquece a
  resolução escolhida.
- **Ctrl+M** mostra o tamanho do retângulo da tela simulada em amarelo, com o
  monitor de verdade no título.

## Vídeos pesados

A **taxa de bits** é quanto o arquivo gasta por segundo de vídeo. O app mostra
a média: o tamanho do arquivo dividido pela duração. Ao longo do vídeo ela
varia (cenas com muito movimento gastam mais), mas a média já diz se o
arquivo é pesado. Alguns sites entregam vídeos com taxa muito maior do que a
imagem precisa: um Full HD com 15 Mbps fica igual na tela a um com 5 Mbps, só
que três vezes maior no disco e mais difícil de tocar num computador fraco.

A taxa vira um **selo vermelho** quando passa da que o YouTube recomenda para
receber um vídeo daquela resolução e fps, na página
[Configurações recomendadas de codificação de envio do YouTube](https://support.google.com/youtube/answer/1722171?hl=pt-BR#zippy=%2Ctaxa-de-bits)
(SDR). É uma referência generosa: o YouTube ainda vai recomprimir o vídeo,
então pede qualidade de sobra.

Os vídeos continuam sendo para projetar no culto (Holyrics ou outro
programa): nada vai para o YouTube. A tabela dele só serve de régua, porque
não existe uma referência oficial para vídeos de projeção, e ela é pública,
conhecida e diz quanto basta para uma imagem de qualidade alta naquela
resolução.

| Resolução (lado menor) | Até 30 fps | 48 a 60 fps |
|---|---|---|
| 360p | 1 Mbps | 1,5 Mbps |
| 480p | 2,5 Mbps | 4 Mbps |
| 720p | 5 Mbps | 7,5 Mbps |
| 1080p (Full HD) | 8 Mbps | 12 Mbps |
| 1440p (2K) | 16 Mbps | 24 Mbps |
| 2160p (4K) | 45 Mbps | 68 Mbps |
| 4320p (8K) | 160 Mbps | 240 Mbps |

Para 4K e 8K, o YouTube dá uma faixa (35 a 45 Mbps no 4K a 30 fps); o app
usa o maior valor. Entre duas linhas da tabela, ou entre 30 e 48 fps, o
limite é um valor intermediário. Vídeo em pé conta pelo lado menor: um
1080×1920 usa a linha do 1080p.

Quem projeta em telões grandes com um computador forte pode preferir manter
os arquivos pesados. Nas **configurações (Ctrl+,)**, a aba *Alerta de bitrate*
traz esta mesma tabela e o nível do alerta:

- **Normal:** vermelho acima da tabela (o padrão);
- **Folgado:** vermelho só acima do dobro da tabela (16 Mbps num 1080p a
  30 fps), para pegar só o exagero;
- **Desligado:** a taxa continua na barra, mas nunca em vermelho.

Na galeria, os vídeos pesados ganham o selo vermelho com a taxa no canto de
baixo à esquerda da miniatura. Para isso, ao abrir a galeria o app mede os
vídeos da pasta em segundo plano (com o ffprobe); numa pasta grande, os selos
podem levar alguns segundos para aparecer.

### Cópia mais leve (Shift+C)

**Shift+C** grava uma cópia recomprimida do vídeo atual, ao lado dele:
`fogo.mp4` vira `fogo_compressed.mp4`. A cópia tem a mesma resolução e o
mesmo fps, sem som, em H.264 com qualidade alta (CRF 20); costuma ficar com um
terço do tamanho, sem diferença visível. O original não é alterado.

Enquanto a cópia é gravada, o canto de cima à direita da janela mostra o
andamento, e o vídeo continua tocando (o ffmpeg usa só metade do processador).
Quando termina, a cópia ganha as mesmas marcações do original e vira o vídeo
atual, para você comparar os dois na projeção. Se gostar, marque o original
com X e apague com Shift+X.

A cópia sempre sai em `.mp4`, mesmo de um `.mov` ou `.avi`. Precisa do ffmpeg
(o mesmo das prévias). Uma cópia por vez; fechar o app no meio cancela e apaga
o arquivo incompleto.

## Vídeos com som

Alguns vídeos de fundo vêm com música. No culto, ela tocaria junto com a banda
(ou atrapalharia quem esquecer de tirar o som no Holyrics). O app não toca o
som dos vídeos, mas avisa: os que têm som ganham um **selo vermelho "com som"**
na barra e na miniatura da galeria (embaixo à esquerda, ao lado da taxa de
bits).

Quem descobre é a **análise dos vídeos** (veja Cores dos vídeos): ela mede o
volume do som de cada um. Muitos vídeos vêm com uma trilha de som muda, em
silêncio total; essa não conta. Vídeos ainda não analisados ficam sem o selo.

**Shift+S** grava uma cópia sem som, ao lado do original: `Raio2.mp4` vira
`Raio2_muted.mp4`, no mesmo formato. A imagem é copiada como está, sem
recomprimir: leva um instante, e a qualidade, a resolução e o fps ficam
iguais. Como na cópia leve, a cópia ganha as marcações do original e vira o
vídeo atual; o original não é alterado. Se o vídeo também for pesado, o
Shift+C resolve os dois de uma vez (a cópia leve também sai sem som).

## Emenda do loop

O Holyrics (ou outro programa) toca o vídeo de fundo em loop: quando ele
acaba, volta ao começo. Num vídeo bem feito, essa volta não aparece. Em
outros, o último quadro é bem diferente do primeiro, e a imagem dá um pulo a
cada volta, o que incomoda no telão.

- **p** liga uma barra fina embaixo do vídeo, que mostra onde ele está. Ajuda
  a prestar atenção na hora da volta. Fica ligada até você desligar.
- **j** toca só a emenda: pula para 2 segundos antes do fim, passa pela volta
  e para 2 segundos depois do começo. Aparece uma barra embaixo e outra no
  alto da tela (para quem está olhando a metade de cima), e as duas mostram só
  esses 4 segundos: o fim do vídeo em ciano e o começo em amarelo, com um
  traço no meio. A troca de cor marca a emenda, e dá para perceber de canto de
  olho, sem tirar os olhos do vídeo. Não repete sozinho (a repetição em si
  viraria outra emenda): aperte **j** de novo para ver outra vez, e **Esc**
  para voltar ao loop normal. Trocando de vídeo (← →), o modo continua e toca
  a emenda do próximo. Enquanto o modo emenda dura, o temporizador dos slides
  fica parado, para a letra não trocar no meio; ao sair com Esc, ele volta a
  contar (se estava ligado).

A **análise dos vídeos** (veja Cores dos vídeos) também mede a emenda: compara
o último quadro com o primeiro e com o movimento normal do vídeo (quadros
seguidos do meio dele). Quando a diferença na volta passa de 10 vezes o
movimento normal, o vídeo ganha o selo roxo **corte no loop**, na barra e na
galeria, e entra no filtro "Loop com corte" (**l** na janela de filtros). Os
vídeos com a tag `contador` ficam de fora: neles, o corte na volta é
esperado. A medida aponta os casos claros; nos que ficam perto do limite, o
**j** tira a dúvida.

## Galeria

Aperte **g** para ver vários vídeos tocando ao mesmo tempo numa grade, já com a
letra (do jeito que vai ficar no telão, só que menor), as
marcações e o efeito de escurecer e devagar em cada miniatura. Ela segue os
filtros (f) e aparece também em todos os projetores. As marcações das
miniaturas seguem o modo do h (e o Shift), e o l esconde a letra, como na tela
normal. Enquanto a galeria está aberta, o vídeo grande fica pausado. Os
vídeos pesados aparecem com a taxa de bits num selo vermelho, embaixo à
esquerda (veja Vídeos pesados), ao lado do selo "com som" (veja Vídeos com
som), e os que dão um pulo na volta do loop com o selo roxo "corte no loop",
embaixo à direita, ao lado das marcações (veja Emenda do loop). Nas grades
com miniaturas pequenas, os selos e as marcações diminuem junto.

![Galeria em grade 4×3: a miniatura escolhida tem borda branca, as marcadas para excluir têm borda vermelha, e cada uma mostra as suas marcações (estrela de favorito, lua de escurecer)](docs/screenshots/galeria.jpg)

| Tecla | Na galeria |
|---|---|
| Setas (ou um clique) | Escolhem o vídeo (passando da borda, vira a página) |
| PageUp / PageDown, Home / End | Página anterior / seguinte, primeiro / último vídeo |
| + / − (ou Ctrl++ / Ctrl+−) | Miniaturas maiores ou menores: 2x2, 3x2, 4x3 (padrão), 5x4, 6x4, 8x6, 10x8. O app lembra a grade escolhida para a próxima vez |
| Enter (ou dois cliques) | Abre o vídeo em tamanho real; Esc volta para a grade |
| Espaço, x, e, d, c, b | Marcam o vídeo selecionado, como na tela normal |
| Ctrl+Clique / Shift+Clique | A miniatura clicada / os vídeos filtrados, selecionados no gerenciador de arquivos |
| g ou Esc | Volta para a tela normal |

Tocar os vídeos originais em grade seria pesado demais (cada um é decodificado
inteiro, mesmo aparecendo pequeno). Por isso, na primeira vez, o app gera uma
**prévia** de cada vídeo: uma cópia de 10 segundos em 480x270, de uns 150 KB,
na pasta escondida `.previas`, dentro da pasta dos vídeos (a de `fogo.mp4` se
chama `fogo (mp4) - previa.mp4`). Leva cerca de meio
segundo por vídeo e precisa do ffmpeg (o mesmo da análise de cores). Vídeos
novos ou alterados ganham prévia quando a galeria é aberta de novo, e apagar os
excluídos (Shift+X) apaga as prévias deles também.

## Filtros

A janela **f** junta quatro filtros, que se combinam (por exemplo, "favoritos
azuis"). Eles valem na tela normal e na galeria:

- **Avaliação** (**a** com a janela aberta): todos, favoritos, excluídos ou não avaliados
  (nem favoritado nem marcado para excluir).
- **Tipo** (**t** com a janela aberta): todos, só fundos (a maioria) ou só contadores
  (tag `contador`).
- **Emenda do loop** (**l** com a janela aberta): todos, loop com corte ou loop
  sem corte (veja Emenda do loop). Vídeos ainda não analisados só aparecem em
  "todos".
- **Cor** (↑ ↓ com a janela aberta): os grupos da análise de cores (veja Cores
  dos vídeos).

A **busca pelo nome** (**/**) abre um campo embaixo: a lista vai filtrando
enquanto você digita qualquer parte do nome, sem ligar para maiúsculas e
acentos ("ceu" acha "Céu estrelado.mp4"). Enter mantém a busca (ela aparece no
rodapé como "Nome: ceu" e se combina com os outros filtros); Esc volta à busca
de antes. Com uma busca ligada, **/** abre o campo com ela selecionada, como
no intervalo dos slides: digitar começa uma busca nova, **Backspace** apaga
tudo, desligando a busca, e as setas, Home e End tiram a seleção para
acrescentar ou corrigir uma parte (**Shift+F** também desliga, junto com os filtros).

![Janela de filtros (f) sobre a galeria, com o filtro de cor "Azul": a contagem de cada opção aparece ao lado, e o rodapé mostra "1 / 29" e o chip "Cor: Azul"](docs/screenshots/filtros.jpg)

Os filtros ligados aparecem no rodapé e **Shift+F** desliga todos. Trocar
qualquer filtro volta para o primeiro vídeo da lista (1/N). Ao marcar um
vídeo que sai do filtro (por exemplo, favoritar com "não avaliados"), ele
continua na tela até você passar para o próximo; na galeria, a seleção vai
direto para o vizinho.

## Cores dos vídeos

A **análise** tira 8 quadros de cada vídeo e calcula o brilho, a paleta e a
família de cor (e, na mesma passada, mede a emenda do loop e se o vídeo tem
som; veja Emenda do loop e Vídeos com som): Azul, Roxo, Vermelho, Laranja, Bege, Amarelo, Verde, Ciano, Rosa ou
Sem cor. Leva de uma fração de segundo a alguns segundos por vídeo, roda em
segundo plano (o canto de cima à direita mostra o andamento) e usa só metade
dos núcleos do computador, para não atrapalhar o vídeo que está tocando. O
resultado fica em `analise.json`, na pasta dos vídeos; cada vídeo só é
analisado de novo se o arquivo mudar. Num `analise.json` de antes da medida
da emenda ou do som, só o que falta é medido, sem refazer as cores.

Ao abrir a pasta, e quando aparecem vídeos novos nela com o app aberto, uma
janela pergunta se analisa os vídeos que ainda não foram analisados. Nas
**configurações (Ctrl+,)**, a aba *Análise de vídeos* escolhe como ela
começa:

- **Perguntar antes** (o padrão);
- **Sempre, sem perguntar:** analisa sozinho, em segundo plano;
- **Nunca:** só pelo botão **Analisar agora**, na mesma aba.

O botão também mostra quantos vídeos estão sem análise, e a aba lista os que
não puderam ser analisados e o motivo. **Analisar tudo de novo**, na mesma aba,
refaz a análise de todos os vídeos da pasta, inclusive os já analisados (útil
depois de uma versão nova do app que mede melhor); até terminar, vale a
análise de antes. Numa pasta onde não dá para gravar (um pendrive protegido,
por exemplo), a análise vale enquanto o app estiver aberto.

A família de cor vem só das partes coloridas do vídeo. Uma galáxia escura com
estrelas azuladas fica em "Azul". Em "Sem cor" ficam os vídeos sem cor
(pretos, cinzas ou brancos), também os cinzas com só um leve tom, como um céu
nublado meio amarelado. Um laranja apagado e claro (pão, madeira) fica em
"Bege", e cores vizinhas quase empatadas viram a mistura delas: um entardecer
em azul e rosa fica em "Roxo".

No app, o rodapé mostra a paleta do vídeo atual: uma faixa com as cores
principais, cada uma com a largura proporcional à presença dela no vídeo
(passando o mouse, aparece a família).

![Modo "só indicadores" do h com o Shift segurado: no canto esquerdo, o contador, a paleta (azul-escuro, lilás e rosa, as cores do céu do vídeo), o nome e os dados do vídeo; no direito, os indicadores de favorito e escurecer](docs/screenshots/paleta.jpg)

A análise dos vídeos, as prévias da galeria e a cópia leve (Shift+C)
precisam do **ffmpeg**:

- **Windows:** o zip da página de Releases já traz o ffmpeg. Se você montou o
  app por conta própria, copie o `ffmpeg.exe` e o `ffprobe.exe` para a mesma
  pasta do `video-loop-curator.exe` (ou para uma subpasta `ffmpeg` dela). Um ffmpeg
  instalado no sistema (`winget install ffmpeg`) também funciona.
- **Ubuntu:** `sudo apt install ffmpeg`.

## Apagar os excluídos

**Shift+X** abre uma janela com a lista dos vídeos marcados com x e o espaço que
eles ocupam. Se você confirmar, eles vão para a **lixeira** do sistema, de onde
ainda dá para recuperar. A mesma limpeza apaga as prévias da galeria que
ficaram sem vídeo e tira do `curadoria.json` as marcações de vídeos que não
existem mais.

Um vídeo marcado com x aparece com uma borda vermelha. Com o filtro
"Excluídos" (**f**, depois **a**), dá para revisar todos eles antes de
apagar.

![Janela de apagar (Shift+X) sobre um vídeo marcado para excluir: a lista com o tamanho de cada vídeo, a borda vermelha e o botão "✕ Excluir" aceso na barra](docs/screenshots/apagar.jpg)

## Onde achar bons vídeos em loop

Sites com vídeos de fundo que combinam com louvor e funcionam bem em loop no
Holyrics:

- [tommyvideo no Pixabay](https://pixabay.com/pt/users/tommyvideo-3092371/?tab=videos&order=ec):
  vários fundos em loop, gratuitos pela licença do Pixabay.
- [Vídeos gratuitos do StoryLoop](https://storyloop.com/type/freebie):
  fundos em loop gratuitos; para baixar, é preciso criar uma conta e entrar
  nela. Vêm em Full HD com taxa de bits alta (cerca de 15 Mbps), então vale
  gravar uma cópia mais leve com Shift+C (veja Vídeos pesados).

Antes de usar, confira a licença de cada site. O Pixabay, por exemplo, não
permite baixar em massa de forma automática, então baixe um por um.

## Linha de comando (opcional)

Tudo também funciona pelo terminal, o que é útil para automatizar:

```
video-loop-curator [PASTA] --analisar     analisa as cores, a emenda do loop e o som
video-loop-curator [PASTA] --purge [-y]   apaga os vídeos marcados com x
video-loop-curator --esquecer-pasta       abre como na primeira vez, sem usar nem gravar a última pasta
video-loop-curator --help                 mostra a ajuda
```

Sem PASTA, as opções usam a última pasta aberta. Atenção: o `--purge` apaga **de
vez**, sem passar pela lixeira. Ele mostra a lista e pede confirmação antes; com
`-y`, não pergunta.

## Onde ficam as coisas

| Arquivo | Onde | O que guarda |
|---|---|---|
| `curadoria.json` | na pasta dos vídeos | marcações (selecionado, excluir, tags) |
| `analise.json` | na pasta dos vídeos | cores, emenda do loop e som de cada vídeo; pode apagar, a análise refaz |
| `.previas/` | na pasta dos vídeos (escondida) | prévias da galeria; pode apagar, elas são geradas de novo |
| `estilo.json` | `~/.config/video-loop-curator/` (Windows: `%APPDATA%\video-loop-curator\`) | texto, fonte, tamanho e estilo da letra, fontes preferidas e o intervalo dos slides |
| `pasta.txt` | mesma pasta do `estilo.json` | última pasta de vídeos aberta |
| `configuracoes.json` | mesma pasta do `estilo.json` | o que se escolhe nas configurações (Ctrl+,), a grade da galeria, a tela simulada (m) e se a barra de progresso (p) está ligada |
| `mpv.log` | mesma pasta do `estilo.json` | registro do tocador de vídeo (placa de vídeo, erros), refeito a cada abertura; serve para diagnosticar quando o vídeo não aparece |

### Computador modesto: o vídeo não aparece

Se o vídeo grande fica preto, rosa/roxo ou travando, mas as prévias da galeria
aparecem, teste as opções das configurações (Ctrl+,), aba *Vídeo*, com um desses
vídeos aberto. Elas valem na hora e ficam gravadas naquele computador:

1. **Decodificação → Placa de vídeo, com cópia** (o automático no Windows). Em
   placas antigas, passar o quadro direto da placa para o desenho falha e o
   vídeo fica rosa ou roxo; com cópia, esse passo é pulado.
2. Se não aparecer, **Decodificação → Processador (ffmpeg)**: funciona em
   qualquer máquina, mas um vídeo 4K ou muito pesado pode não dar conta
   (Shift+C grava uma cópia mais leve).
3. Se aparecer mas travar, desligue a **Suavização do movimento**.

Se nada disso resolver, o `mpv.log` (o caminho está na mesma aba) mostra a
placa de vídeo, a versão do OpenGL, as trocas feitas e o erro.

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
trocar de vídeo. No Windows, o padrão é `auto-copy-safe` (direto, placas Intel
antigas mostravam o vídeo rosa). A aba *Vídeo* das configurações troca o modo.
Nos modos com cópia, um filtro do mpv converte cada quadro de nv12 para
yuv420p antes de desenhar: na Lunar Lake, o nv12 copiado de um vídeo de largura
ímpar deixava blocos pretos no primeiro quadro do vídeo seguinte.

Para tirar capturas de tela, `VIDEO_CURATOR_PEEK=1` faz os modos "só
indicadores" e "só vídeo" do h mostrarem sempre o que o Shift segurado mostra
(contador, paleta, nome e dados do vídeo), sem precisar segurar a tecla.

A janela de escolher pasta usa o xdg-desktop-portal, que já vem no GNOME e no KDE.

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

Para rodar, o `video-loop-curator.exe` precisa do `libmpv-2.dll` na mesma pasta (e,
para as cores e a galeria, do ffmpeg). O `build.rs` põe o ícone dentro do
`.exe` com o `x86_64-w64-mingw32-windres`, que vem no `mingw-w64`.

### Ícone

O desenho fica em `assets/icone.svg`. Depois de mudá-lo, rode
`scripts/gerar-icones.sh` (precisa do ffmpeg e do Pillow do Python), que gera
o `assets/icone-256.png` (o da janela, embutido no executável, e o do atalho
do Linux) e o `assets/icone.ico` (o do `.exe`, com um desenho para cada
tamanho, de 16 a 256).

### Gerar os pacotes

Os pacotes da página de Releases são montados por dois scripts:

- `packaging/windows.sh`: compila o `.exe` (no Linux, com o mingw), baixa o
  `libmpv-2.dll` mais novo (shinchiro/mpv-winbuild-cmake) e o ffmpeg estável
  mais novo (BtbN/FFmpeg-Builds), e monta o zip com um `LEIA-ME.txt` que traz
  as licenças. Precisa de `mingw-w64`, `p7zip-full`, `zip` e `unzip`.
- `packaging/linux.sh`: compila e monta o `tar.gz`, com o ícone e o
  `instalar-atalho.sh`, que cria o atalho no menu de aplicativos.

Os dois deixam o pacote em `target/`. O GitHub Actions
(`.github/workflows/release.yml`) roda esses scripts sozinho: ao enviar uma tag
de versão, ele cria a release com os dois pacotes.

A tag vem depois do commit da versão (o número no `Cargo.toml` e o título
`## X.Y.Z (data)` no `CHANGELOG.md`). Se a tag não bater com os dois, o
Actions para com um erro e não publica nada.

```bash
git add Cargo.toml Cargo.lock CHANGELOG.md
git commit -m "Versão 0.4.0"
git push
git tag v0.4.0
git push origin v0.4.0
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
