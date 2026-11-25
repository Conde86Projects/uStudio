## O que mudou / What changed

**0.4.2** — o diálogo do Canvas fica como o do Lomiri e dá para montar o conteúdo
arrastando peças.

### Português

- **Diálogo com o tamanho do Lomiri:** a prévia usa as medidas do próprio
  `Dialog` (caixa de 38 gu, 4 gu de margem, 2 gu entre as peças, peças esticadas
  na largura) em vez de uma caixa menor.
- **Título e subtítulo são peças:** o `Dialog` novo traz um `Label` de título
  (grande e centralizado) no lugar de `title:`; o **Alerta aqui** vem com título,
  mensagem e botão OK, tudo como peças. Para um subtítulo, arraste outro **Texto**
  para baixo do título; reordene como quiser. Um diálogo vazio mostra "solte
  aqui". Diálogos antigos com `title:` continuam funcionando.
- **Alinhar os filhos da Linha flexível:** solte uma **Linha flexível** no
  diálogo, ponha os botões nela e escolha **Esquerda**, **Centro**, **Direita**
  ou **Espaçados** (um botão em cada ponta). O uStudio escreve peças
  `Item { Layout.fillWidth: true }` entre os filhos; cada troca é um passo do
  Desfazer e o ↺ volta a Esquerda.
- **Texto de ajuda dos campos:** o nome do tema vai explícito no `ThemeSettings`.
  O que o uStudio escrevia antes com `parentTheme.name` passa ao nome explícito
  na próxima gravação de tema da página.
- **Instalação a partir do código:** `qmlscene` entra na lista de pacotes dos
  READMEs e a dica do `poc/env-check.sh` diz que o aviso `could not exec qmlscene`
  é só esse pacote que falta (issue #14).

### English

- **Dialog at the Lomiri size:** the preview uses the real `Dialog` measures
  (38 gu box, 4 gu margin, 2 gu between pieces, pieces stretched to the width)
  instead of a smaller box.
- **Title and subtitle are pieces:** a new `Dialog` gets a title `Label` (large,
  centred) instead of `title:`; **Alert here** comes with title, message and an OK
  button, all as pieces. For a subtitle, drag another **Text** below the title and
  reorder freely. An empty dialog shows "drop here". Old dialogs with `title:`
  keep working.
- **Align the children of a Flexible row:** drop a **Flexible row** in the dialog,
  put the buttons in it and pick **Left**, **Center**, **Right** or **Spaced out**
  (one button at each end). uStudio writes `Item { Layout.fillWidth: true }`
  pieces between the children; each change is one Undo step and ↺ goes back to
  Left.
- **Help text of fields:** the theme name is now explicit in `ThemeSettings`.
  What uStudio wrote before with `parentTheme.name` becomes the explicit name on
  the next theme write of the page.
- **Building from source:** `qmlscene` is now in the package list of the READMEs,
  and the `poc/env-check.sh` hint says the `could not exec qmlscene` warning is
  just that missing package (issue #14).

`.snap` (classic, not on the Snap Store): `sudo snap install --dangerous --classic ustudio_0.4.2_amd64.snap`.
