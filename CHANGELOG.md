# Mudanças

O que entrou em cada versão do Curador de Vídeos em Loop. Os pacotes ficam na
página de [Releases](https://github.com/rdemetrescu/video-loop-curator/releases).

## 0.5.0 (26/12/2026)

### Novidades

- O app tem ícone próprio, um quadro de filme com a estrela do favorito: no
  Windows, no `video-loop-curator.exe` e na barra de tarefas. No Linux, o
  pacote traz o `instalar-atalho.sh`, que põe o app no menu de aplicativos
  com o ícone (no GNOME, é o que faz o ícone aparecer no dock).
- Todas as janelas dão para usar só com o teclado, como os diálogos de um
  programa comum: Tab e Shift+Tab passam de um controle a outro (com um
  contorno amarelo), Espaço ou Enter acionam, e nas listas e opções as
  setas, Home, End, PageUp e PageDown trocam a escolha. Na lista de fontes,
  digitar a primeira letra pula para a fonte. Com uma janela aberta, as
  teclas são dela: as setas, o Espaço e as letras não mexem mais no vídeo
  atrás (antes, o Espaço numa janela podia desmarcar o favorito).

### Correções

- Blocos pretos por cima do vídeo ao trocar para ele depois de um vídeo de
  tamanho incomum (como 1922×1080), com a decodificação pela placa de vídeo
  com cópia (o automático no Linux, em placas Intel e AMD): piscavam na
  troca e, projetando em dois monitores, ficavam na tela.
- Na galeria, o selo "corte no loop" cobria as marcações (favorito,
  escurecer...) no canto da miniatura; agora ele fica ao lado delas. Nas
  grades com miniaturas pequenas, os selos e as marcações diminuem junto,
  em vez de ficarem um por cima do outro.

## 0.4.0 (24/12/2026)

### Novidades

- **Simular a tela do culto:** a janela de monitores (**m**) tem **Simular
  outra tela**, com a resolução da tela da igreja (1280×800, por exemplo),
  escolhida num botão ou digitada. Os selos de resolução e proporção comparam
  o vídeo com ela, em qualquer monitor, e a barra mostra o selo amarelo "Tela
  simulada". Na projeção, a tela simulada aparece como um retângulo no meio
  do monitor, com o vídeo, a letra e a barra dentro dele: **r** troca entre o
  maior possível e o tamanho real, e **v** liga e desliga a simulação.
- **Vídeos com som:** os que têm som (música, por exemplo) ganham um selo
  vermelho "com som", na barra e na galeria, e **Shift+S** grava uma cópia
  sem som (`Raio2_muted.mp4`), com a imagem igual à do original. A análise
  dos vídeos mede o volume: uma trilha de som muda não conta. Numa pasta já
  analisada, o app pede para analisar de novo, só para medir o som.
- **/** busca pelo nome: a lista filtra enquanto você digita qualquer parte
  do nome, sem ligar para maiúsculas e acentos. A busca se combina com os
  outros filtros, e o Shift+F a desliga.
- **Ctrl+Clique** abre a pasta no gerenciador de arquivos (Explorer, no
  Windows) com o vídeo selecionado; na galeria, a miniatura clicada.
  **Shift+Clique** seleciona todos os vídeos que passam pelos filtros: dá
  para filtrar os favoritos e arrastá-los de lá para o Holyrics (ou outro
  programa).
- **Galeria maior:** a grade 10x8 (80 vídeos por página), **Ctrl++** e
  **Ctrl+−** também mudam a grade (além de + e −), e o app lembra a grade
  escolhida para a próxima vez.
- **Cores mais certeiras:** os cinzas com só um leve tom (um céu nublado
  meio amarelado) ficam em "Sem cor"; quando nenhuma cor domina e as cores
  são vizinhas, vale a mistura delas (um entardecer em azul e rosa fica em
  "Roxo"); e a nova família **Bege** junta os laranjas apagados e claros,
  como pão ou madeira. Nas configurações (Ctrl+,), aba *Análise de vídeos*,
  o botão **Analisar tudo de novo** refaz a análise da pasta inteira, sem
  precisar apagar o `analise.json`: use-o para as regras novas valerem nos
  vídeos já analisados.
- **Atalhos:** a barra embaixo do vídeo mostra só os principais, numa linha
  (antes eram até cinco linhas em telas de notebook); **?** ou **F1** abre a
  lista completa, com os cliques do mouse.
- Na primeira vez, o app abre com uma tela de boas-vindas e um botão para
  escolher a pasta dos vídeos, em vez de abrir direto a janela do sistema.

### Outras mudanças

- O app passa a se chamar **Curador de Vídeos em Loop**, e o programa,
  `video-loop-curator` (no Windows, `video-loop-curator.exe`). Para
  atualizar no Windows, ponha o `video-loop-curator.exe` novo na pasta e
  apague o `video-curator.exe` antigo. As configurações (fonte, letra, última
  pasta) vêm junto sozinhas, e as marcações ficam onde sempre estiveram, na
  pasta dos vídeos.
- Dados do vídeo na barra mais fáceis de ler: números em destaque,
  agrupados por assunto (tempo, peso do arquivo), com dica ao passar o
  mouse; e a barra mais opaca, legível sobre vídeos claros.
- Em janelas estreitas, a linha de dados do vídeo e os selos passam para a
  linha de baixo em vez de serem cortados.
- O campo do intervalo dos slides (t i) já vem com o valor atual
  selecionado e mostra um cursor piscando.
- Um filtro sem nenhum vídeo deixa a tela vazia, em vez de continuar
  tocando o vídeo de antes.
- Na troca de vídeo, a barra muda de uma vez quando o vídeo novo abre: a
  taxa de bits não pisca mais em vermelho, e os dados não tremem.
- O diagnóstico das telas (Ctrl+M) mostra qual vídeo está aberto, no canto
  de baixo.

## 0.3.1 (23/12/2026)

### Novidades

- Aba **Vídeo** nas configurações (Ctrl+,), para computadores modestos onde
  o vídeo grande não aparece ou trava: escolhe quem decodifica (placa de
  vídeo direto, com cópia, ou o processador) e liga ou desliga a suavização
  do movimento. Vale na hora, sem reabrir o app.
- **Registro do vídeo** (`mpv.log`, na pasta de configuração): placa de
  vídeo, versão do OpenGL e erros do tocador, para diagnosticar quando o
  vídeo não aparece. O caminho aparece na aba *Vídeo*, e o registro anota
  cada troca feita nela.

### Correções

- Popups ilegíveis no Windows com tema claro (texto claro sobre fundo
  branco): o app agora usa sempre o tema escuro.
- Vídeo rosa ou roxo no Windows em placas de vídeo antigas: o padrão agora
  copia cada quadro decodificado pela placa antes de desenhar.
- Quando o vídeo não chega a ser desenhado, a área dele fica preta em vez
  de mostrar lixo da placa de vídeo (um fundo roxo em algumas máquinas).

## 0.3.0 (20/12/2026)

### Novidades

**Loop**

- **Corte no loop:** a análise dos vídeos também mede a emenda (o último
  quadro comparado com o primeiro e com o movimento normal do vídeo). Os que
  dão um pulo na volta ganham o selo roxo "corte no loop", na barra e na
  galeria. Os contadores ficam de fora.
- **Filtro de emenda (l):** na janela de filtros, todos, loop com corte ou
  loop sem corte.
- **Emenda do loop (J):** toca os 2 últimos segundos e os 2 primeiros do
  vídeo e para, para conferir se a volta dá um pulo. Barras embaixo e no alto
  da tela, em ciano (o fim) e amarelo (o começo), marcam a emenda. J repete,
  ← → passam para a emenda do próximo vídeo, Esc volta ao loop normal.
  Enquanto isso, o temporizador dos slides fica parado.
- **Barra de progresso (P):** uma faixa fina embaixo do vídeo mostra onde ele
  está, também na projeção. Liga e desliga com P, e a escolha fica gravada.

**Vídeos pesados**

- **Taxa de bits na barra:** entre o tamanho e o fps (`6,7 Mbps`). Fica num
  selo vermelho quando passa da taxa que o YouTube recomenda para a resolução
  e o fps do vídeo (tabela no README, em Vídeos pesados). Na galeria, os
  vídeos pesados mostram o selo vermelho na miniatura.
- **Cópia mais leve (Shift+C):** grava uma cópia recomprimida do vídeo atual
  (`fogo_compressed.mp4`), com a mesma resolução e fps, sem som. A cópia herda
  as marcações e vira o vídeo atual, para comparar com o original.

**Análise dos vídeos**

- **Análise automática:** ao abrir a pasta e quando aparecem vídeos novos, o
  app pergunta se analisa os vídeos (cores e emenda do loop). A análise roda
  em segundo plano, com metade dos núcleos. O botão de analisar saiu da
  janela de filtros e foi para as configurações.
- **Pasta vigiada:** vídeos copiados para a pasta com o app aberto entram na
  lista (depois que a cópia termina), e os apagados por fora saem.

**Configurações (Ctrl+,)**

- Janela nova, com abas na lateral:
  - *Alerta de bitrate:* explica o alerta, mostra a tabela do YouTube e
    escolhe o nível: normal, folgado (o dobro da tabela) ou desligado.
  - *Análise de vídeos:* perguntar antes de analisar (o padrão), analisar
    sempre sem perguntar ou só pelo botão **Analisar agora**.
- As escolhas ficam gravadas em `configuracoes.json`.

**Fontes**

- **Fontes variáveis:** fontes que trazem todos os pesos num arquivo só
  (como a Montserrat do Google Fonts) mostram todos os pesos na janela de
  fonte, e a letra sai no peso escolhido. Antes aparecia só o peso padrão do
  arquivo (na Montserrat, o mais fino).
- **Frase de teste:** um botão na janela de fonte troca a letra por
  "THE QUICK BROWN FOX…" em maiúsculas e minúsculas, mais as letras
  acentuadas e o Ç (ÁÀÂÃÉÊÍÓÔÕÚÇ e áàâãéêíóôõúç), para comparar as fontes.
  Ao fechar a janela, volta a letra.
- **Fontes preferidas:** a ☆ ao lado de cada fonte marca as preferidas
  (ficam gravadas). O botão **★ Só as preferidas** mostra só elas na lista
  (↑ ↓ passam de uma para outra) e deixa todas no mesmo tamanho, para
  comparar quanto espaço cada uma ocupa na tela.

**Galeria**

- A barra da galeria mostra também a resolução, a duração, a taxa e o fps do
  vídeo escolhido (antes, só o tamanho).

### Teclas novas

| Tecla | O que faz |
|---|---|
| **Shift+C** | Cópia mais leve do vídeo atual |
| **P** | Barra de progresso |
| **J** | Toca a emenda do loop |
| **l** (com a janela de filtros aberta) | Filtro de emenda do loop |
| **Ctrl+,** | Configurações |

### Correções

- Se não der para gravar o `analise.json` (um pendrive protegido, por
  exemplo), a análise vale enquanto o app estiver aberto e o erro aparece na
  aba *Análise de vídeos*. Antes, o resultado se perdia.

### Outras mudanças

- Texto das janelas com mais contraste: as notas em cinza ficaram mais
  claras e legíveis.
- O `analise.json` ganhou o campo `emenda`. Num arquivo de uma versão
  anterior, só a emenda é medida, sem refazer as cores.

## 0.2.0 (18/12/2026)

### Novidades

- **Dados do vídeo na barra:** ao lado do nome aparecem a resolução, a
  proporção, a duração, o tamanho do arquivo e o fps (antes, só o fps).
- **Selos laranja:** a resolução fica laranja quando o vídeo é menor que a
  tela, e a proporção quando ela é diferente da tela (um 16:9 num monitor
  16:10, por exemplo). A tela de referência é o projetor, quando está
  projetando.
- **Proporções com os nomes do mercado:** 1366×768 aparece como 16:9, e
  2560×1080 e 3440×1440 como 21:9. Monitores e vídeos em pé têm nomes próprios
  (9:16, 10:16, 9:21...).
- **S:** troca entre o vídeo preenchendo a tela (como antes) e no tamanho
  original, sem ampliar, centralizado e com bordas pretas.
- **Ctrl+M:** diagnóstico das telas. Cada janela (a principal e cada
  projetor) mostra qual monitor ela é, a resolução e a proporção, e as do
  vídeo atual para comparar.
- **Menu de texto (t):** um quadro na tela com as opções da letra: **e**
  editar o texto, **f** fonte, **n** / **p** próximo / anterior slide,
  **t** liga/desliga o temporizador e **i** intervalo dos slides, digitado
  direto (aceita 2,5).
- **PageDown / PageUp** passam os slides, para usar um passador de slides sem
  fio.
- **Texto da letra só muda ao salvar:** na janela de texto, Ctrl+S salva, e
  Esc ou fechar a janela descarta as alterações.
- **Janela de monitores:** mostra a proporção de cada monitor, e as teclas
  1, 2, 3… ligam e desligam cada um.
- **Janelas nos projetores:** as janelas (fonte, texto, filtros, monitores,
  apagar) aparecem nos projetores durante toda a projeção. Antes, só quando a
  janela principal ficava minimizada sob a projeção.
- **Vídeos .avi** entram na lista.
- **Análise de cores:** se algum vídeo não puder ser analisado, a janela de
  filtros mostra qual foi e o motivo.

### Teclas que mudaram

| Antes | Agora |
|---|---|
| F (fonte) | **t f** |
| Shift+T (editar o texto) | **t e** |
| T (próximo slide) | **t n** ou PageDown |
| Ctrl+T (temporizador) | **t t** |
| V (filtros) | **f** |
| Shift+V (limpar os filtros) | **Shift+F** |
| A (filtro de avaliação) | **a** com a janela de filtros aberta |
| Shift+C (filtro de tipo) | **t** com a janela de filtros aberta |
| P (trocar a pasta) | **Ctrl+O** |

Alt+F4 agora fecha o app de qualquer janela, também de um projetor (antes,
num projetor, só parava a projeção).

### Correções

- A duração usada na análise de cores é a da imagem do vídeo. Em vídeos com o
  áudio mais longo que a imagem, a análise falhava.
- Só uma janela fica aberta por vez: abrir uma fecha a outra.
- Monitores em pé: o diagnóstico das telas (Ctrl+M) cabe na largura da tela.
- Windows, com um monitor em pé e outro deitado: a projeção no monitor em pé
  saía deitada. Agora, se o tamanho da janela de projeção não bate com o
  monitor, o app pede a tela cheia de novo naquele monitor.
- O botão "Parar projeção" mostrava um quadradinho vazio no lugar do símbolo.
- Os tamanhos na janela de apagar e no `--purge` usam vírgula ("4,6 MB"),
  como no resto do app.

### Outras mudanças

- As prévias da galeria ganharam nomes que mostram a extensão do vídeo
  (`fogo (mp4) - previa.mp4`). Com as extensões escondidas no Explorer do
  Windows, o nome antigo (`fogo.mp4.mp4`) parecia o próprio vídeo. As prévias
  no formato antigo são apagadas e geradas de novo quando a galeria é aberta.

## 0.1.0 (16/12/2026)

Primeira versão publicada.

- Toca os vídeos de uma pasta, um por vez (← →), com um trecho de letra por
  cima para ver se fica legível.
- Marcações gravadas no `curadoria.json`, dentro da pasta dos vídeos:
  selecionado (Espaço), excluir (X) e as tags escurecer (E), devagar (D),
  contador (C) e letra-preta (B). O app já mostra o vídeo escurecido, em
  metade da velocidade, sem letra (contador) ou com a letra preta.
- Letra: fonte instalada no computador, peso e tamanho (cada fonte guarda o
  seu), efeito normal, sombra ou borda (↑ ↓), e texto em slides que passam
  sozinhos.
- Modos de exibição (H): tudo, só indicadores ou só vídeo; Shift segurado
  espia os indicadores.
- Galeria (G): vários vídeos tocando ao mesmo tempo numa grade, com prévias
  leves geradas pelo ffmpeg.
- Análise de cores: paleta e família de cor de cada vídeo, em `analise.json`.
- Filtros por avaliação, tipo (fundos ou contadores) e cor.
- Apagar os excluídos (Shift+X), mandando para a lixeira.
- Projeção em tela cheia em um ou mais monitores (M para escolher, F11 para
  projetar).
- Linha de comando: `--analisar` e `--purge`.
- Pacotes para Windows (com o mpv e o ffmpeg) e para Linux.
