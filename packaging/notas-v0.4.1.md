## O que mudou / What changed

**0.4.1** — Mapa mais fácil de usar, diálogos desenhados no Canvas e correções.

### Português

- **Diálogo no Canvas:** clicar no chip do diálogo (`▭ dialog1`) no Mapa abre a
  página dele com o diálogo **aberto e desenhado** (caixa sobre fundo
  escurecido, com título, mensagem e botões). A moldura de seleção cerca só a
  caixa e dá para **soltar peças da paleta dentro dele** (campo de texto,
  imagem…). A prévia existe só na cópia de trabalho: o seu `.qml` não muda.
- **Alerta aqui:** novo item no menu da alça do Mapa. Cria um `Dialog` já com
  mensagem e um botão OK que o fecha; o botão de origem o abre. Os botões de
  dentro de um diálogo ganham mini-chip com alça própria.
- **Variáveis no Mapa:** o tipo é escolhido numa lista (Sim/Não, Número inteiro,
  Número com vírgula, Texto). **Clicar no chip** mostra os botões da página e,
  ao escolher um, as ações do tipo (Alternar, Somar 1…), sem precisar arrastar.
  O **×** do chip e o **botão direito** (chip e seta) removem; o uStudio recusa
  tirar uma variável que o código ainda usa.
- **Desfazer e Refazer dentro do Mapa.** Seta de botão que aponta para a própria
  página agora mostra o rótulo e o ×.
- **Correções:** o × da seta nunca achava o handler do botão (pedia `onClicked`
  em vez de `clicked`); campo de texto com fundo claro escondia o texto (agora a
  cor da letra acompanha o contraste); caixas e menus do Mapa ficavam atrás dos
  alertas; o texto de ajuda de um campo ficava branco (invisível em fundo branco)
  quando outro campo da mesma página recebia cor de ajuda (o nome do tema agora
  vai explícito).
- **Downloads:** a imagem do emulador baixada com tamanho diferente do anunciado
  é recusada na hora.
- **Snap:** o executável usa o loader e as bibliotecas do core24 (patchelf só
  nos nossos executáveis), `grade: stable` e o `LD_LIBRARY_PATH` sem item
  vazio. **Fora da Snap Store:** o pedido de `classic` foi recusado por falta de
  notoriedade; o `.snap` fica aqui nas releases e se instala com
  `sudo snap install --dangerous --classic ustudio_0.4.1_amd64.snap`.

### English

- **Dialog in the Canvas:** clicking a dialog chip (`▭ dialog1`) in the Map opens
  its page with the dialog **open and drawn** (box over a dimmed background with
  title, message and buttons). The selection frame surrounds the box only, and you
  can **drop palette pieces inside it** (text field, image…). The preview exists
  only in the working copy: your `.qml` is untouched.
- **Alert here:** new item in the Map handle menu. It creates a `Dialog` with a
  message and an OK button that closes it; the source button opens it. Buttons
  inside a dialog get their own mini-chip with a handle.
- **Variables in the Map:** the type comes from a list (Yes/No, Whole number,
  Decimal number, Text). **Clicking the chip** lists the page buttons and, after
  you pick one, the actions for the type (Toggle, Add 1…), no dragging needed.
  The chip **×** and the **right click** (chip and arrow) remove; uStudio refuses
  to remove a variable the code still uses.
- **Undo and Redo inside the Map.** An arrow from a button to its own page now
  shows its label and ×.
- **Fixes:** the arrow × never found the button handler (it sent `onClicked`
  instead of `clicked`); a text field with a light background hid its text (the
  letter colour now follows the contrast); Map boxes and menus sat behind alerts; a field's help
  text turned white (invisible on a white background) when another field of the
  same page got a help colour (the theme name is now explicit).
- **Downloads:** an emulator image whose size differs from the announced one is
  rejected right away.
- **Snap:** the executables use the core24 loader and libraries (patchelf only on
  our executables), `grade: stable` and `LD_LIBRARY_PATH` without an empty entry.
  **Not on the Snap Store:** the `classic` request was declined for lack of
  notability; the `.snap` stays in these releases and installs with
  `sudo snap install --dangerous --classic ustudio_0.4.1_amd64.snap`.
