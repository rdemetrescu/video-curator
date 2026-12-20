# Mudanças

O que entrou em cada versão do Curador de Vídeos. Os pacotes ficam na página
de [Releases](https://github.com/rdemetrescu/video-curator/releases).

## Próxima versão

### Novidades

- **Taxa de bits na barra:** entre o tamanho e o fps (`6,7 Mbps`). Fica num
  selo vermelho quando passa da taxa que o YouTube recomenda para a resolução
  e o fps do vídeo (tabela no README, em Vídeos pesados). Na galeria, os
  vídeos pesados mostram o selo vermelho no quadrinho.
- **Shift+C:** grava uma cópia mais leve do vídeo atual
  (`fogo_compressed.mp4`), com a mesma resolução e fps, sem som. A cópia herda
  as marcações e vira o vídeo atual, para comparar com o original.
- **Configurações (Ctrl+,):** janela com abas na lateral. A primeira, *Alerta
  de bitrate*, explica o alerta, mostra a tabela do YouTube e escolhe o nível:
  normal, folgado (o dobro da tabela) ou desligado. Fica gravado em
  `configuracoes.json`.
- **Barra de progresso (P):** uma faixa fina embaixo do vídeo mostra onde ele
  está, também na projeção. Liga e desliga com P, e a escolha fica gravada.
- **Emenda do loop (J):** toca os 2 últimos segundos e os 2 primeiros do
  vídeo e para, para conferir se a volta do loop dá um pulo. J repete, ← →
  passam para a emenda do próximo vídeo, Esc volta ao loop normal. Enquanto
  isso, o temporizador dos slides fica parado.
- **Análise automática:** ao abrir a pasta e quando aparecem vídeos novos, o
  app pergunta se analisa os vídeos (as cores), que rodam em segundo plano e
  com metade dos núcleos. Nas configurações (Ctrl+,), a aba *Análise de
  vídeos* escolhe entre perguntar antes (o padrão), sempre sem perguntar ou só
  pelo botão **Analisar agora**. O botão saiu da janela de filtros.
- **Pasta vigiada:** vídeos copiados para a pasta com o app aberto entram na
  lista (depois que a cópia termina), e os apagados por fora saem.
- **Corte no loop:** a análise dos vídeos também mede a emenda (o último
  quadro comparado com o primeiro e com o movimento normal do vídeo). Os que
  dão um pulo na volta ganham o selo roxo "corte no loop", na barra e na
  galeria, e a janela de filtros ganhou o filtro de emenda (**l**: todos, com
  corte, sem corte). Os contadores ficam de fora. Num `analise.json` antigo,
  só a emenda é medida.
- **Fontes variáveis:** fontes que trazem todos os pesos num arquivo só
  (como a Montserrat do Google Fonts) mostram todos os pesos na janela de
  fonte, e a letra sai no peso escolhido. Antes aparecia só o peso padrão do
  arquivo (na Montserrat, o mais fino).
- **Frase de teste na janela de fonte:** um botão troca a letra por
  "THE QUICK BROWN FOX…" em maiúsculas e minúsculas, mais as letras
  acentuadas e o Ç (ÁÀÂÃÉÊÍÓÔÕÚÇ e áàâãéêíóôõúç), para comparar as fontes.
  Ao fechar a janela, volta a letra.
- **Fontes preferidas:** a ☆ ao lado de cada fonte marca as preferidas
  (ficam gravadas). O botão **★ Só as preferidas** mostra só elas na lista
  (↑ ↓ passam de uma para outra) e deixa todas no mesmo tamanho, para
  comparar quanto espaço cada uma ocupa na tela.
- **Barra da galeria:** mostra também a resolução, a duração, a taxa e o fps
  do vídeo escolhido (antes, só o tamanho).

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
