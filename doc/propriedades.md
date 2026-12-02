# Propriedades de cada componente

O que o painel de Propriedades ([telas.md T3.4](telas.md#t34-propriedades)) mostra para cada componente: em que seção, com que rótulo, que propriedade QML grava, com que controle e qual o valor quando a linha não existe no arquivo. É a referência para preencher o catálogo (`catalog/<Tipo>.toml`, [designer.md §5](designer.md#5-catálogo-de-componentes-mvp)).

> **Fonte.** Nomes, tipos e enums conferidos no Lomiri UI Toolkit instalado (`Lomiri/Components/plugins.qmltypes` para os componentes em C++, `Lomiri/Components/1.3/*.qml` e `Popups/1.3/` para os feitos em QML) e no `QtQuick.2/plugins.qmltypes`, seguindo a herança. Os padrões foram lidos instanciando cada componente no `qmlscene` com o tema Ambiance e 1 gu = 8 px; "do tema" quer dizer que o valor muda com Ambiance/SuruDark. Propriedades marcadas `\deprecated` no fonte ficaram de fora.

## Como ler as tabelas

| Coluna | Significa |
|---|---|
| Seção | Onde a linha aparece no painel: Estilo do tema, Texto, Botão, Entrada, Valor, Imagem, Forma, Layout, Página, Lista, Avançado |
| Rótulo | O texto em português do painel (a busca acha por ele e pelo nome QML) |
| Propriedade QML | O nome exato gravado no arquivo |
| Tipo | Como o valor é gravado (tabela abaixo) |
| Controle | `campo`, `medida`, `cor`, `interruptor`, `lista`, `alinhamento`, `estilo` (I/U/S), `intervalo`, `icone` |
| Opções | Os valores da lista ou dos botões, como se escrevem em QML |
| Padrão | O valor do componente quando a linha não existe (mostrado em cinza; `↺` volta a ele apagando a linha, e apagar o valor do campo faz o mesmo) |

| Tipo | Gravado como | Exemplo |
|---|---|---|
| `texto` | Entre aspas (mantém `i18n.tr` se já existir) | `text: i18n.tr("Entrar")` |
| `numero` | Número puro | `maximumLineCount: 2` |
| `medida` | Número vira grid unit (com a unidade px nas Configurações, ou `16px`, fica o número puro); `units.dp(…)` passa como está | `spacing: units.gu(2)` |
| `cor` | Papel do tema, `LomiriColors`, cor do projeto ou hex | `color: theme.palette.normal.positive` |
| `bool` | `true` / `false` | `checked: true` |
| `nome` | Valor da API, sem aspas | `elide: Text.ElideRight` |

Os marcados com ✓ no índice já estão no catálogo; os demais entram nele conforme o MVP ([designer.md §5](designer.md#5-catálogo-de-componentes-mvp)).

## Tema deste componente

As peças do Lomiri com estilo (Indicador de atividade, Borda inferior, Botão, Caixa de opção, Botão combinado, Item de lista, Página, Cabeçalho, Barra de progresso, Visão rolável, Seções, Controle deslizante, Interruptor, Área de texto e Campo de texto) têm, no Estilo do tema, a linha **Tema deste componente** (`theme`, tipo `tema`, lista Claro/Escuro, padrão: o tema do app). Ela grava `theme: ThemeSettings { name: "Lomiri.Components.Themes.Ambiance" }` (ou `SuruDark`) só naquela peça: tudo que o tema pinta nela segue o tema escolhido — por exemplo, um campo claro numa página escura, com o texto de ajuda legível (a cor dele vem do tema e não tem propriedade própria). O ↺ tira o binding e a peça volta ao tema do app. No Campo e na Área de texto, a **Cor do texto de ajuda** mora no mesmo `ThemeSettings`: o Lomiri pinta o texto de ajuda pela paleta do tema (`normal.baseText`), então o uStudio grava `theme: ThemeSettings { name: "Lomiri.Components.Themes.SuruDark"; palette: Palette { normal.baseText: "#000000" } }` (com o tema escolhido para a peça, ou o do app) e acrescenta `import Lomiri.Components.Themes 1.3`, onde mora o `Palette`. O nome do tema vai **explícito**: com `name: parentTheme.name`, duas peças da mesma página com cor de ajuda faziam a primeira perder a cor no Lomiri do snap (o "E-mail" ficava branco em campo branco). O que o uStudio escreveu antes com `parentTheme.name` passa ao nome explícito na próxima gravação de tema da página. O tema do app escrito assim não conta como escolha da peça (a linha Tema fica no padrão). A **Cor do texto** pinta também o texto de ajuda enquanto ele não tem cor própria (ou já seguia o texto): escolher Preto num campo branco deixa o "E-mail" preto na hora, porque no canvas o campo não tem texto digitado e o que aparece é o texto de ajuda.

## Campos de id

Linhas do tipo `id` (Área de dispensa do Diálogo e do Balão, Alvo da seta do Balão) guardam o id de outro objeto. O painel lista os ids da página, menos o do próprio objeto, e recusa gravar um id que não existe ("não há objeto com id … nesta página"): o nome cru de um objeto inexistente impedia a página de abrir.

## Seções de todo objeto

Valem para qualquer componente com tela e não se repetem nas tabelas abaixo. Peças sem tela (sensores, GPS, Áudio, Câmera, Bluetooth, Par de Conteúdo, Efeito háptico, Efeito do tema e Ponto de toque) não são `Item` e não têm estas seções: o catálogo marca cada uma com `visual = false`. Na página raiz (`Page` no topo do arquivo), Margens, Posição no pai, Largura e Altura só aparecem se já estiverem gravadas, para o ↺ poder tirar: quem põe a página na tela é o PageStack, e esses valores brigam com ele (margem 20 encolhe a página e a joga para a direita).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Visibilidade | Visível | `visible` | bool | interruptor | | true |
| Visibilidade | Só em celular / tablet | `visible` (expressão de largura) | nome | botões | celular, tablet | — |
| Visibilidade | Opacidade | `opacity` | numero | intervalo | 0 a 1 | 1 |
| Margens | Margens iguais | `anchors.margins` | medida | margens | | 0 |
| Margens | Margem de cada lado | `anchors.topMargin`, `anchors.bottomMargin`, `anchors.leftMargin`, `anchors.rightMargin` | medida | margens | | 0 |
| Posição no pai | Grade 3×3 | `anchors.left` / `horizontalCenter` / `right` + `top` / `verticalCenter` / `bottom`, ou `anchors.centerIn` | nome | posição | | sem âncora |
| Posição no pai | Preencher largura | `anchors.left` + `anchors.right` (ou `width: parent.width` em Column) | nome | interruptor | | não |
| Posição no pai | Preencher altura | `anchors.top` + `anchors.bottom`; com a largura também, vira `anchors.fill: parent` | nome | interruptor | | não |
| Avançado | Largura / altura | `width`, `height` | medida | medida | | tamanho natural |
| Avançado | Camada | `z` | numero | campo | | 0 |
| Avançado | Cortar o que sai | `clip` | bool | interruptor | | false |

### Filho de Coluna ou Linha flexível

Dentro de uma `ColumnLayout`, `RowLayout` ou `GridLayout` (QtQuick.Layouts) quem posiciona e dimensiona os filhos é o layout, não a âncora: a Posição no pai diz "O contêiner posiciona este objeto." e entram estas linhas (seção Layout):

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Expandir na largura | `Layout.fillWidth` | bool | interruptor | | false |
| Layout | Expandir na altura | `Layout.fillHeight` | bool | interruptor | | false |
| Layout | Alinhar (só em Coluna e Linha flexíveis) | `Layout.alignment` | nome | lista | Coluna: `Qt.AlignLeft`, `Qt.AlignHCenter`, `Qt.AlignRight`; Linha: `Qt.AlignTop`, `Qt.AlignVCenter`, `Qt.AlignBottom` | — |

Expandir é o `Expanded` do Flutter: o filho toma o espaço que sobra. O Qt 5.15 não tem fator de proporção (`flex: 2`); só vale expandir ou fixo ([limitações](limitacoes.md)).

Margens e Posição no pai valem igual para as duas escritas das âncoras: linha por linha (`anchors.left: parent.left`) ou em bloco (`anchors { left: parent.left; margins: units.gu(2) }`). Com o bloco, o painel lê os valores de dentro dele e grava dentro dele, sem repetir a âncora fora. A fonte segue a mesma regra: com `font { italic: true }`, Negrito, Peso e Estilo leem e gravam dentro do bloco.

## Propriedades do componente

Selecionar a instância de um componente seu (`Cartao { }`, definido em `qml/components/Cartao.qml`) mostra a seção **Propriedades do Cartao**, com uma linha por `property` da raiz do componente que tenha controle no painel, com ou sem valor padrão (`property string subtitulo` também aparece). O rótulo é o nome da propriedade escrito para leitura (`corFundo` → "Cor fundo") e o padrão vem da declaração. Gravar põe a linha na instância, na página; o ↺ apaga a linha e volta ao padrão do componente.

| Tipo declarado | Linha no painel | Grava como | Exemplo |
|---|---|---|---|
| `string` | campo de texto | entre aspas | `titulo: "Boa noite"` |
| `color` | cor | hex ou papel do tema | `fundo: "#336699"` |
| `bool` | interruptor | `true` / `false` | `ativo: true` |
| `int`, `real` | campo de texto | número puro | `vezes: 2` |
| `alias` para texto, cor ou liga/desliga de uma peça de dentro (`legenda.text`, `legenda.color`, `caixa.checked`) | o controle da propriedade de destino | como o destino | `rotulo: "Entrar"` |

`var`, alias para uma peça inteira (`property alias filho: legenda`) e tipos sem controle (objetos, listas) não aparecem: ajuste-os no código do componente.

## Índice

- **Básicos:** [Label](#label--rótulo) ✓, [Button](#button--botão) ✓, [AbstractButton](#abstractbutton--botão-básico), [Icon](#icon--ícone), [Image](#image--imagem)
- **Entrada:** [MouseArea](#mousearea--área-de-toque), [TextField](#textfield--campo-de-texto) ✓, [TextArea](#textarea--área-de-texto) ✓, [CheckBox](#checkbox--caixa-de-seleção) ✓, [Switch](#switch--interruptor), [Slider](#slider--controle-deslizante), [OptionSelector](#optionselector--seletor-de-opções), [ComboButton](#combobutton--botão-combinado)
- **Layout:** [Item](#item--item) ✓, [Rectangle](#rectangle--retângulo), [Column](#column--coluna) ✓, [Row](#row--linha) ✓, [Grid](#grid--grade), [Flickable](#flickable--área-rolável), [ScrollView](#scrollview--visão-rolável-lomiri), [LomiriShape](#lomirishape--forma-lomiri)
- **Estrutura:** [Loader](#loader--carregador), [Page](#page--página) ✓, [PageHeader](#pageheader--cabeçalho-da-página) ✓, [Sections](#sections--seções), [BottomEdge](#bottomedge--borda-inferior)
- **Listas:** [Repeater](#repeater--repetidor), [ListView](#listview--lista), [LomiriListView](#lomirilistview--lista-lomiri), [ListItem](#listitem--item-de-lista), [ListItemLayout](#listitemlayout--layout-de-item-de-lista)
- **Feedback:** [ActivityIndicator](#activityindicator--indicador-de-atividade), [ProgressBar](#progressbar--barra-de-progresso), [Dialog](#dialog--diálogo), [Popover](#popover--balão)
- **Mídia:** [Map](#map--mapa)
- **Sistema:** [Timer](#timer--temporizador)

---

## Básicos

### Label · Rótulo
Herda de: Label (UCLabel) → Text (QQuickText) → ImplicitSizeItem → Item. Aceita filhos: não. Sinais úteis: linkActivated(link), linkHovered(link). Fonte: Lomiri/Components/plugins.qmltypes (UCLabel); QtQuick.2/plugins.qmltypes (QQuickText).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Estilo do tema | Tamanho | `textSize` | nome | lista | Label.XxSmall, Label.XSmall, Label.Small, Label.Medium, Label.Large, Label.XLarge | Label.Medium |
| Texto | Texto | `text` | texto | campo |  | "" |
| Texto | Peso | `font.weight` | nome | lista | Font.Thin, Font.ExtraLight, Font.Light, Font.Normal, Font.Medium, Font.DemiBold, Font.Bold, Font.ExtraBold, Font.Black | Font.Light |
| Texto | Itálico | `font.italic` | bool | estilo |  | false |
| Texto | Sublinhado | `font.underline` | bool | estilo |  | false |
| Texto | Tachado | `font.strikeout` | bool | estilo |  | false |
| Texto | Maiúsculas | `font.capitalization` | nome | lista | Font.MixedCase, Font.AllUppercase, Font.AllLowercase, Font.SmallCaps, Font.Capitalize | Font.MixedCase |
| Texto | Formato | `textFormat` | nome | lista | Text.AutoText, Text.PlainText, Text.StyledText, Text.RichText, Text.MarkdownText (só 24.04) | Text.AutoText |
| Texto | Cor | `color` | cor | cor |  | do tema (theme.palette.normal.backgroundText; #111111 no Ambiance) |
| Texto | Cor dos links | `linkColor` | cor | cor |  | #0000ff |
| Texto | Alinhamento horizontal | `horizontalAlignment` | nome | alinhamento | Text.AlignLeft, Text.AlignHCenter, Text.AlignRight, Text.AlignJustify | Text.AlignLeft |
| Texto | Alinhamento vertical | `verticalAlignment` | nome | alinhamento | Text.AlignTop, Text.AlignVCenter, Text.AlignBottom | Text.AlignTop |
| Texto | Quebra de linha | `wrapMode` | nome | lista | Text.NoWrap, Text.WordWrap, Text.WrapAnywhere, Text.WrapAtWordBoundaryOrAnywhere, Text.Wrap | Text.NoWrap |
| Texto | Reticências | `elide` | nome | lista | Text.ElideNone, Text.ElideLeft, Text.ElideMiddle, Text.ElideRight | Text.ElideNone |
| Texto | Máximo de linhas | `maximumLineCount` | numero | campo |  | 2147483647 (sem limite) |
| Texto | Altura da linha | `lineHeight` | numero | campo |  | 1 |
| Texto | Modo da altura da linha | `lineHeightMode` | nome | lista | Text.ProportionalHeight, Text.FixedHeight | Text.ProportionalHeight |
| Avançado | Família da fonte | `font.family` | texto | campo |  | "Noto Sans" |
| Avançado | Efeito do texto | `style` | nome | lista | Text.Normal, Text.Outline, Text.Raised, Text.Sunken | Text.Normal |
| Avançado | Cor do efeito | `styleColor` | cor | cor |  | #000000 |
| Avançado | Ajuste ao espaço | `fontSizeMode` | nome | lista | Text.FixedSize, Text.HorizontalFit, Text.VerticalFit, Text.Fit | Text.FixedSize |
| Avançado | Tamanho mínimo (px) | `minimumPixelSize` | numero | campo |  | 12 |
| Avançado | Tamanho exato (px) | `font.pixelSize` | numero | campo |  | derivado de textSize (14 px com 1 gu = 8 px) |
| Avançado | Renderização | `renderType` | nome | lista | Text.QtRendering, Text.NativeRendering | Text.NativeRendering |

### Button · Botão
Herda de: Button (1.3/Button.qml) → AbstractButton → ActionItem → StyledItem → Item. Aceita filhos: não. Sinais úteis: clicked, pressAndHold, triggered(value). Fonte: Lomiri/Components/1.3/Button.qml; Lomiri/Components/plugins.qmltypes; Themes/Ambiance/1.3/ButtonStyle.qml (padrões do tema).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Estilo do tema | Cor de fundo | `color` | cor | cor |  | do tema (ButtonStyle.defaultColor = LomiriColors.graphite, #666666) |
| Estilo do tema | Cor do contorno | `strokeColor` | cor | cor |  | Qt.rgba(0, 0, 0, 0) (transparente, botão preenchido) |
| Estilo do tema | Degradê | `gradient` | nome | lista | LomiriColors.orangeGradient, LomiriColors.greyGradient | do tema (nenhum) |
| Texto | Peso | `font.weight` | nome | lista | Font.Thin, Font.ExtraLight, Font.Light, Font.Normal, Font.Medium, Font.DemiBold, Font.Bold, Font.ExtraBold, Font.Black | do tema (Font.Light) |
| Texto | Itálico | `font.italic` | bool | estilo |  | do tema (false) |
| Texto | Sublinhado | `font.underline` | bool | estilo |  | do tema (false) |
| Texto | Tachado | `font.strikeout` | bool | estilo |  | do tema (false) |
| Botão | Texto | `text` | texto | campo |  | "" |
| Botão | Ícone | `iconName` | texto | icone |  | "" |
| Botão | Arquivo do ícone | `iconSource` | texto | arquivo |  | "" |
| Botão | Posição do ícone | `iconPosition` | texto | lista | "left", "right" | "left" |
| Botão | Ativo | `enabled` | bool | interruptor |  | true |
| Avançado | Tamanho (px) | `font.pixelSize` | numero | campo |  | do tema (FontUtils.sizeToPixels("medium")) |
| Avançado | Foco ao tocar | `activeFocusOnPress` | bool | interruptor |  | true |
| Avançado | Foco pelo Tab | `activeFocusOnTab` | bool | interruptor |  | true |

### AbstractButton · Botão básico
Herda de: AbstractButton (UCAbstractButton) → ActionItem (UCActionItem) → StyledItem (UCStyledItemBase) → Item. Aceita filhos: sim. Sinais úteis: clicked, pressAndHold, triggered(value). Fonte: Lomiri/Components/plugins.qmltypes (UCAbstractButton, UCActionItem, UCStyledItemBase).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Botão | Texto | `text` | texto | campo |  | "" |
| Botão | Ícone | `iconName` | texto | icone |  | "" |
| Botão | Arquivo do ícone | `iconSource` | texto | campo |  | "" |
| Botão | Ativo | `enabled` | bool | interruptor |  | true |
| Avançado | Foco ao tocar | `activeFocusOnPress` | bool | interruptor |  | true |
| Avançado | Foco pelo Tab | `activeFocusOnTab` | bool | interruptor |  | false |

### Icon · Ícone
Herda de: Icon (1.3/Icon.qml) → Item. Aceita filhos: não. Sinais úteis: nenhum próprio. Fonte: Lomiri/Components/1.3/Icon.qml.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Imagem | Ícone | `name` | texto | icone |  | "" |
| Imagem | Arquivo | `source` | texto | arquivo |  | "" (tem precedência sobre name) |
| Imagem | Cor | `color` | cor | cor |  | Qt.rgba(0, 0, 0, 0) (sem colorir) |
| Imagem | Cor a substituir | `keyColor` | cor | cor |  | "#808080" |
| Avançado | Carregar em segundo plano | `asynchronous` | bool | interruptor |  | false |

### Image · Imagem
Herda de: Image (QQuickImage) → ImageBase (QQuickImageBase) → ImplicitSizeItem → Item. Aceita filhos: não. Sinais úteis: statusChanged, progressChanged. Fonte: QtQuick.2/plugins.qmltypes (QQuickImage, QQuickImageBase, QQuickItem).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Imagem | Arquivo | `source` | texto | arquivo |  | "" |
| Imagem | Preenchimento | `fillMode` | nome | lista | Image.Stretch, Image.PreserveAspectFit, Image.PreserveAspectCrop, Image.Tile, Image.TileVertically, Image.TileHorizontally, Image.Pad | Image.Stretch |
| Imagem | Alinhamento horizontal | `horizontalAlignment` | nome | alinhamento | Image.AlignLeft, Image.AlignHCenter, Image.AlignRight | Image.AlignHCenter |
| Imagem | Alinhamento vertical | `verticalAlignment` | nome | alinhamento | Image.AlignTop, Image.AlignVCenter, Image.AlignBottom | Image.AlignVCenter |
| Imagem | Espelhar | `mirror` | bool | interruptor |  | false |
| Imagem | Suavizar | `smooth` | bool | interruptor |  | true |
| Imagem | Mipmap | `mipmap` | bool | interruptor |  | false |
| Avançado | Largura de carga | `sourceSize.width` | medida | medida |  | 0 (tamanho original) |
| Avançado | Altura de carga | `sourceSize.height` | medida | medida |  | 0 (tamanho original) |
| Avançado | Carregar em segundo plano | `asynchronous` | bool | interruptor |  | false |
| Avançado | Guardar em cache | `cache` | bool | interruptor |  | true |
| Avançado | Girar pela EXIF | `autoTransform` | bool | interruptor |  | false |


---

## Entrada

### TextField · Campo de texto
Herda de: ActionItem (UCActionItem) → StyledItem (UCStyledItemBase) → Item (QQuickItem). Aceita filhos: não (tem as vagas `primaryItem`/`secondaryItem` para ícones à esquerda/direita). Sinais úteis: accepted(), textChanged(), triggered(value). Fonte: 1.3/TextField.qml; Lomiri/Components/plugins.qmltypes (UCActionItem, UCStyledItemBase); QtQuick.2/plugins.qmltypes (QQuickTextInput).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Estilo do tema | Cor do texto | `color` | cor | cor |  | do tema |
| Estilo do tema | Cor da seleção | `selectionColor` | cor | cor |  | do tema |
| Estilo do tema | Cor do texto selecionado | `selectedTextColor` | cor | cor |  | do tema |
| Estilo do tema | Cor de fundo | `StyleHints.backgroundColor` | cor | cor |  | do tema |
| Estilo do tema | Destacado | `highlighted` | bool | interruptor |  | false |
| Estilo do tema | Destacar erro | `errorHighlight` | bool | interruptor |  | !acceptableInput |
| Texto | Texto | `text` | texto | campo |  | "" |
| Texto | Texto de ajuda | `placeholderText` | texto | campo |  | "" |
| Texto | Alinhamento horizontal | `horizontalAlignment` | nome | alinhamento | TextInput.AlignLeft, TextInput.AlignHCenter, TextInput.AlignRight | TextInput.AlignLeft |
| Texto | Alinhamento vertical | `verticalAlignment` | nome | alinhamento | TextInput.AlignTop, TextInput.AlignVCenter, TextInput.AlignBottom | TextInput.AlignTop |
| Texto | Negrito | `font.bold` | bool | interruptor |  | false |
| Texto | Estilo | `font.italic / font.underline / font.strikeout` | bool | estilo |  | false |
| Entrada | Ativo | `enabled` | bool | interruptor |  | true |
| Entrada | Somente leitura | `readOnly` | bool | interruptor |  | false |
| Entrada | Modo de exibição | `echoMode` | nome | lista | TextInput.Normal, TextInput.Password, TextInput.PasswordEchoOnEdit, TextInput.NoEcho | TextInput.Normal |
| Entrada | Tipo de teclado | `inputMethodHints` | nome | lista | Qt.ImhNone, Qt.ImhEmailCharactersOnly, Qt.ImhDigitsOnly, Qt.ImhFormattedNumbersOnly, Qt.ImhUrlCharactersOnly, Qt.ImhDialableCharactersOnly, Qt.ImhNoPredictiveText, Qt.ImhNoAutoUppercase, Qt.ImhSensitiveData | Qt.ImhNone |
| Entrada | Botão de limpar | `hasClearButton` | bool | interruptor |  | true |
| Entrada | Tamanho máximo | `maximumLength` | numero | campo |  | 32767 |
| Entrada | Máscara de entrada | `inputMask` | texto | campo |  | "" |
| Avançado | Tamanho da fonte | `font.pixelSize` | numero | campo |  | FontUtils.sizeToPixels("medium") |
| Avançado | Caractere de senha | `passwordCharacter` | texto | campo |  | "•" (•) |
| Avançado | Selecionar com o mouse | `selectByMouse` | bool | interruptor |  | true |
| Avançado | Modo de seleção | `mouseSelectionMode` | nome | lista | TextInput.SelectCharacters, TextInput.SelectWords | TextInput.SelectCharacters |
| Avançado | Manter seleção | `persistentSelection` | bool | interruptor |  | false |
| Avançado | Rolagem automática | `autoScroll` | bool | interruptor |  | true |
| Estilo do tema | Cor da borda | `StyleHints.borderColor` | cor | cor |  | do tema |
| Estilo do tema | Cor do erro | `StyleHints.errorColor` | cor | cor |  | do tema |
| Estilo do tema | Cor do texto de ajuda | `theme.palette.normal.baseText` | cor | cor |  | do tema |
| Estilo do tema | Tema deste componente | `theme` | tema | lista | Ambiance, SuruDark | do app |
| Avançado | Foco ao tocar | `activeFocusOnPress` | bool | interruptor |  | true |
| Avançado | Renderização | `renderType` | nome | lista | Text.QtRendering, Text.NativeRendering | do tema |

Cores com `StyleHints.` (aqui e no Interruptor, Caixa de opção, Controle deslizante, Barra de progresso e Área de texto) vêm do estilo do tema do Lomiri. Cor de fundo: o TextField não tem propriedade de fundo; quem pinta é o estilo do tema (`TextAreaStyle.backgroundColor`). O uStudio grava no filho `StyleHints { backgroundColor: … }`: cria o filho na primeira gravação, troca dentro dele nas seguintes e o apaga quando o ↺ tira a última dica. O `StyleHints` não aparece na Árvore (é dica para o estilo, não peça). No Campo e na Área de texto, escolher a **Cor de fundo** (um `#RRGGBB`) também cuida do texto para ele não sumir: sem **Cor do texto** (no tema escuro o texto padrão é branco e some num fundo branco) ou com uma que contrasta menos de 3:1 com o fundo, o uStudio grava preto ou branco, o que contrastar mais (e a ajuda acompanha, como na Cor do texto). Uma cor que já contrasta não é mexida; fundo ou texto que não são `#RRGGBB` (papel do tema, expressão) ficam como estão.

### TextArea · Área de texto
Herda de: StyledItem (UCStyledItemBase) → Item (QQuickItem). Aceita filhos: não. Sinais úteis: textChanged(), linkActivated(link), lineCountChanged(). Fonte: 1.3/TextArea.qml; Lomiri/Components/plugins.qmltypes (UCStyledItemBase); QtQuick.2/plugins.qmltypes (QQuickTextEdit).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Estilo do tema | Cor do texto | `color` | cor | cor |  | do tema |
| Estilo do tema | Cor da seleção | `selectionColor` | cor | cor |  | do tema |
| Estilo do tema | Cor do texto selecionado | `selectedTextColor` | cor | cor |  | do tema |
| Estilo do tema | Destacado | `highlighted` | bool | interruptor |  | false |
| Texto | Texto | `text` | texto | campo |  | "" |
| Texto | Texto de ajuda | `placeholderText` | texto | campo |  | "" |
| Texto | Formato do texto | `textFormat` | nome | lista | TextEdit.PlainText, TextEdit.RichText, TextEdit.AutoText, TextEdit.MarkdownText | TextEdit.PlainText |
| Texto | Quebra de linha | `wrapMode` | nome | lista | TextEdit.NoWrap, TextEdit.WordWrap, TextEdit.WrapAnywhere, TextEdit.Wrap | TextEdit.WrapAtWordBoundaryOrAnywhere (= TextEdit.Wrap) |
| Texto | Alinhamento horizontal | `horizontalAlignment` | nome | alinhamento | TextEdit.AlignLeft, TextEdit.AlignHCenter, TextEdit.AlignRight, TextEdit.AlignJustify | TextEdit.AlignLeft |
| Texto | Alinhamento vertical | `verticalAlignment` | nome | alinhamento | TextEdit.AlignTop, TextEdit.AlignVCenter, TextEdit.AlignBottom | TextEdit.AlignTop |
| Texto | Negrito | `font.bold` | bool | interruptor |  | false |
| Texto | Estilo | `font.italic / font.underline / font.strikeout` | bool | estilo |  | false |
| Entrada | Ativo | `enabled` | bool | interruptor |  | true |
| Entrada | Somente leitura | `readOnly` | bool | interruptor |  | false |
| Entrada | Tipo de teclado | `inputMethodHints` | nome | lista | Qt.ImhNone, Qt.ImhEmailCharactersOnly, Qt.ImhDigitsOnly, Qt.ImhFormattedNumbersOnly, Qt.ImhUrlCharactersOnly, Qt.ImhDialableCharactersOnly, Qt.ImhNoPredictiveText, Qt.ImhNoAutoUppercase, Qt.ImhSensitiveData | Qt.ImhNone |
| Layout | Crescer com o texto | `autoSize` | bool | interruptor |  | false |
| Layout | Máximo de linhas | `maximumLineCount` | numero | campo |  | 5 (0 = sem limite) |
| Avançado | Tamanho da fonte | `font.pixelSize` | numero | campo |  | FontUtils.sizeToPixels("medium") |
| Avançado | Selecionar com o mouse | `selectByMouse` | bool | interruptor |  | true |
| Avançado | Modo de seleção | `mouseSelectionMode` | nome | lista | TextEdit.SelectCharacters, TextEdit.SelectWords | TextEdit.SelectWords |
| Avançado | Manter seleção | `persistentSelection` | bool | interruptor |  | true |
| Estilo do tema | Cor de fundo | `StyleHints.backgroundColor` | cor | cor |  | do tema |
| Estilo do tema | Cor da borda | `StyleHints.borderColor` | cor | cor |  | do tema |
| Estilo do tema | Cor do erro | `StyleHints.errorColor` | cor | cor |  | do tema |
| Estilo do tema | Cor do texto de ajuda | `theme.palette.normal.baseText` | cor | cor |  | do tema |
| Estilo do tema | Tema deste componente | `theme` | tema | lista | Ambiance, SuruDark | do app |
| Avançado | Renderização | `renderType` | nome | lista | Text.QtRendering, Text.NativeRendering | do tema |

### CheckBox · Caixa de seleção
Herda de: CheckBox (1.3/CheckBox.qml) → AbstractButton → ActionItem → StyledItem → Item. Aceita filhos: não. Sinais úteis: checkedChanged, clicked, triggered(value). Fonte: Lomiri/Components/1.3/CheckBox.qml; Lomiri/Components/plugins.qmltypes; Themes/Ambiance/1.3/CheckBoxStyle.qml (desenha o text ao lado da caixa).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Entrada | Texto | `text` | texto | campo |  | "" |
| Entrada | Ativo | `enabled` | bool | interruptor |  | true |
| Valor | Marcado | `checked` | bool | interruptor |  | false |
| Avançado | Foco ao tocar | `activeFocusOnPress` | bool | interruptor |  | true |
| Avançado | Foco pelo Tab | `activeFocusOnTab` | bool | interruptor |  | true |
| Estilo do tema | Fundo desmarcado | `StyleHints.uncheckedBackgroundColor` | cor | cor |  | do tema |
| Estilo do tema | Fundo marcado | `StyleHints.checkedBackgroundColor` | cor | cor |  | do tema |
| Estilo do tema | Cor do ✓ | `StyleHints.iconColor` | cor | cor |  | do tema |

### Switch · Interruptor
Herda de: Switch (1.3/Switch.qml) → CheckBox → AbstractButton → ActionItem → StyledItem → Item. Aceita filhos: não. Sinais úteis: checkedChanged, clicked, triggered(value). Fonte: Lomiri/Components/1.3/Switch.qml; Lomiri/Components/1.3/CheckBox.qml; Lomiri/Components/plugins.qmltypes.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Entrada | Ativo | `enabled` | bool | interruptor |  | true |
| Valor | Ligado | `checked` | bool | interruptor |  | false |
| Avançado | Foco ao tocar | `activeFocusOnPress` | bool | interruptor |  | true |
| Avançado | Foco pelo Tab | `activeFocusOnTab` | bool | interruptor |  | true |
| Estilo do tema | Fundo desligado | `StyleHints.backgroundColor` | cor | cor |  | do tema |
| Estilo do tema | Fundo ligado | `StyleHints.checkedBackgroundColor` | cor | cor |  | do tema |
| Estilo do tema | Cor da bolinha | `StyleHints.thumbColor` | cor | cor |  | do tema |

### Slider · Controle deslizante
Herda de: StyledItem (UCStyledItemBase) → Item (QQuickItem). Aceita filhos: não. Sinais úteis: valueChanged(), touched(onThumb), pressedChanged(). Fonte: 1.3/Slider.qml; Lomiri/Components/plugins.qmltypes (UCStyledItemBase).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Entrada | Ativo | `enabled` | bool | interruptor |  | true |
| Valor | Valor mínimo | `minimumValue` | numero | campo |  | 0.0 |
| Valor | Valor máximo | `maximumValue` | numero | campo |  | 100.0 |
| Valor | Valor | `value` | numero | intervalo |  | 0.0 |
| Valor | Passo | `stepSize` | numero | campo |  | (Math.abs(minimumValue) + Math.abs(maximumValue)) / 100.0 |
| Valor | Atualizar ao arrastar | `live` | bool | interruptor |  | false |
| Estilo do tema | Cor do trilho | `StyleHints.backgroundColor` | cor | cor |  | do tema |
| Estilo do tema | Cor da barra | `StyleHints.foregroundColor` | cor | cor |  | do tema |

### OptionSelector · Lista suspensa
Herda de: ListItem.Empty (ListItems/1.3/Empty.qml) → AbstractButton (UCAbstractButton) → ActionItem (UCActionItem) → StyledItem (UCStyledItemBase) → Item (QQuickItem). Aceita filhos: não (os itens vêm de `model`). Sinais úteis: delegateClicked(index), selectedIndexChanged(), expansionCompleted(), triggered(value). Fonte: 1.3/OptionSelector.qml; ListItems/1.3/Empty.qml; Lomiri/Components/plugins.qmltypes (UCAbstractButton, UCActionItem).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Texto | Rótulo | `text` | texto | campo |  | "" |
| Entrada | Ativo | `enabled` | bool | interruptor |  | true |
| Imagem | Colorir ícones pelo tema | `colourImage` | bool | interruptor |  | false |
| Lista | Opções | `model` | texto | campo |  | (indefinido) |
| Lista | Opção selecionada | `selectedIndex` | numero | campo |  | 0 |
| Lista | Sempre expandido | `expanded` | bool | interruptor |  | false |
| Lista | Seleção múltipla | `multiSelection` | bool | interruptor |  | false |
| Lista | Altura da lista | `containerHeight` | medida | medida |  | altura do conteúdo da lista (limitada à altura do pai) |

No painel, **Opções** é um editor próprio: uma linha por opção, × para tirar (a última fica) e "+ Opção". Grava `model: ["São Paulo", "Rio"]`; `i18n.tr("…")` em volta de cada texto também é lido. Um `model` que não é lista de textos (`lista.nomes`, `[]`) aparece como expressão, com "Editar no código" ou "Substituir".

### ComboButton · Botão combinado
Herda de: AbstractButton (UCAbstractButton) → ActionItem (UCActionItem) → StyledItem (UCStyledItemBase) → Item (QQuickItem). Aceita filhos: sim (propriedade padrão `comboList` — o conteúdo da lista suspensa). Sinais úteis: clicked(), pressAndHold(), expandedChanged(), triggered(value). Fonte: 1.3/ComboButton.qml; Lomiri/Components/plugins.qmltypes (UCAbstractButton, UCActionItem).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Texto | Negrito | `font.bold` | bool | interruptor |  | do tema |
| Texto | Estilo | `font.italic / font.underline / font.strikeout` | bool | estilo |  | do tema |
| Botão | Texto | `text` | texto | campo |  | "" |
| Botão | Ícone | `iconName` | texto | icone |  | "" |
| Botão | Arquivo do ícone | `iconSource` | texto | arquivo |  | "" |
| Botão | Posição do ícone | `iconPosition` | texto | lista | "left", "right" | "left" |
| Entrada | Ativo | `enabled` | bool | interruptor |  | true |
| Layout | Altura recolhido | `collapsedHeight` | medida | medida |  | implicitHeight |
| Layout | Altura expandido | `expandedHeight` | medida | medida |  | collapsedHeight + units.gu(19.5) (-1 = altura do conteúdo) |
| Lista | Expandido | `expanded` | bool | interruptor |  | false |
| Avançado | Tamanho da fonte | `font.pixelSize` | numero | campo |  | do tema |

### MouseArea · Área de toque
Herda de: MouseArea (QQuickMouseArea) → Item. Aceita filhos: sim. Sinais úteis: clicked(mouse), pressed(mouse), released(mouse), pressAndHold(mouse), doubleClicked(mouse), entered, exited, canceled. Fonte: https://doc.qt.io/qt-5/qml-qtquick-mousearea.html

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Entrada | Habilitado | `enabled` | bool | interruptor |  | true |
| Entrada | Reagir ao passar o mouse | `hoverEnabled` | bool | interruptor |  | false |
| Entrada | Formato do cursor | `cursorShape` | nome | lista | Qt.ArrowCursor, Qt.PointingHandCursor, Qt.IBeamCursor, Qt.CrossCursor, Qt.OpenHandCursor, Qt.ClosedHandCursor, Qt.ForbiddenCursor, Qt.WaitCursor, Qt.BusyCursor | Qt.ArrowCursor |
| Avançado | Não ceder o toque ao arrastar | `preventStealing` | bool | interruptor |  | false |
| Avançado | Passar o clique para baixo | `propagateComposedEvents` | bool | interruptor |  | false |

Notas: `acceptedButtons` (conjunto de botões) e `drag.*` (pedem uma peça de destino) ficam de fora. O Mapa ainda não oferece a alça de navegação para ela (só Button, ListItem, ComboButton, Switch e CheckBox têm); o `onClicked` escrito à mão no código já vira seta.

---

## Layout

### Item · Item
Herda de: Item (QQuickItem) → QtObject. Aceita filhos: sim. Sinais úteis: nenhum próprio relevante ao desenho (stateChanged, focusChanged). Fonte: QtQuick.2/plugins.qmltypes (QQuickItem).

Tirando as propriedades comuns, sobra quase nada de útil para desenho: só as quatro abaixo. Elas valem para todos os componentes deste grupo.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Avançado | Habilitado | `enabled` | bool | interruptor |  | true |
| Avançado | Rotação (graus) | `rotation` | numero | campo |  | 0 |
| Avançado | Escala | `scale` | numero | campo |  | 1 |
| Avançado | Origem da transformação | `transformOrigin` | nome | lista | Item.TopLeft, Item.Top, Item.TopRight, Item.Left, Item.Center, Item.Right, Item.BottomLeft, Item.Bottom, Item.BottomRight | Item.Center |

Notas: `focus`, `smooth`, `antialiasing`, `state`, `implicitWidth`, `implicitHeight` e `baselineOffset` existem, mas são de comportamento ou de cálculo, não de desenho.

### Column · Coluna
Herda de: Column (QQuickColumn) → Positioner (QQuickBasePositioner) → QQuickImplicitSizeItem → Item. Aceita filhos: sim. Sinais úteis: positioningComplete. Fonte: QtQuick.2/plugins.qmltypes.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Espaçamento | `spacing` | medida | medida |  | 0 |
| Layout | Margem interna | `padding` | medida | medida |  | 0 |
| Layout | Margem interna superior | `topPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna inferior | `bottomPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna esquerda | `leftPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna direita | `rightPadding` | medida | medida |  | 0 (usa padding) |

### Row · Linha
Herda de: Row (QQuickRow) → Positioner (QQuickBasePositioner) → QQuickImplicitSizeItem → Item. Aceita filhos: sim. Sinais úteis: positioningComplete. Fonte: QtQuick.2/plugins.qmltypes.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Espaçamento | `spacing` | medida | medida |  | 0 |
| Layout | Margem interna | `padding` | medida | medida |  | 0 |
| Layout | Margem interna superior | `topPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna inferior | `bottomPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna esquerda | `leftPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna direita | `rightPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Direção | `layoutDirection` | nome | lista | Qt.LeftToRight, Qt.RightToLeft | Qt.LeftToRight |

### ColumnLayout · Coluna flexível
Herda de: ColumnLayout (QtQuick.Layouts 1.15) → Item. Aceita filhos: sim. Ao inserir, o uStudio acrescenta `import QtQuick.Layouts 1.15` na página. Diferente da Coluna, os filhos podem **Expandir** (veja acima).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Espaçamento | `spacing` | medida | medida |  | 5 |

### RowLayout · Linha flexível
Herda de: RowLayout (QtQuick.Layouts 1.15) → Item. Aceita filhos: sim. Mesma ideia da Coluna flexível, na horizontal.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Espaçamento | `spacing` | medida | medida |  | 5 |
| Layout | Alinhar os filhos | `alinharFilhos` (virtual) | nome | lista | Esquerda, Centro, Direita, Espaçados | Esquerda |

**Alinhar os filhos** não é uma propriedade do QML: o uStudio escreve peças `Item { Layout.fillWidth: true }` (molas) na linha — **Direita**: uma antes dos filhos; **Centro**: uma antes e uma depois; **Espaçados**: uma entre cada par (dois botões vão um para cada ponta). **Esquerda** (e o ↺) tira as molas. Um passo do Desfazer cada; a linha precisa de `id`. Arranjo de molas escrito à mão (várias seguidas, por exemplo) deixa a lista vazia, e escolher uma opção o refaz.

### Grid · Grade
Herda de: Grid (QQuickGrid) → Positioner (QQuickBasePositioner) → QQuickImplicitSizeItem → Item. Aceita filhos: sim. Sinais úteis: positioningComplete. Fonte: QtQuick.2/plugins.qmltypes.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Colunas | `columns` | numero | campo |  | −1 (automático) |
| Layout | Linhas | `rows` | numero | campo |  | −1 (automático) |
| Layout | Fluxo | `flow` | nome | lista | Grid.LeftToRight, Grid.TopToBottom | Grid.LeftToRight |
| Layout | Espaçamento | `spacing` | medida | medida |  | 0 |
| Layout | Espaço entre linhas | `rowSpacing` | medida | medida |  | −1 (usa spacing) |
| Layout | Espaço entre colunas | `columnSpacing` | medida | medida |  | −1 (usa spacing) |
| Layout | Margem interna | `padding` | medida | medida |  | 0 |
| Layout | Margem interna superior | `topPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna inferior | `bottomPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna esquerda | `leftPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Margem interna direita | `rightPadding` | medida | medida |  | 0 (usa padding) |
| Layout | Alinhamento horizontal dos itens | `horizontalItemAlignment` | nome | alinhamento | Grid.AlignLeft, Grid.AlignRight, Grid.AlignHCenter | Grid.AlignLeft |
| Layout | Alinhamento vertical dos itens | `verticalItemAlignment` | nome | alinhamento | Grid.AlignTop, Grid.AlignBottom, Grid.AlignVCenter | Grid.AlignTop |
| Layout | Direção | `layoutDirection` | nome | lista | Qt.LeftToRight, Qt.RightToLeft | Qt.LeftToRight |

### Flickable · Área rolável
Herda de: Flickable (QQuickFlickable) → Item. Aceita filhos: sim (vão para `contentItem`). Sinais úteis: movementStarted, movementEnded, flickStarted, flickEnded, dragStarted, dragEnded. Fonte: QtQuick.2/plugins.qmltypes (QQuickFlickable).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Largura do conteúdo | `contentWidth` | medida | medida |  | −1 (usa a largura) |
| Layout | Altura do conteúdo | `contentHeight` | medida | medida |  | −1 (usa a altura) |
| Layout | Margem superior | `topMargin` | medida | medida |  | 0 |
| Layout | Margem inferior | `bottomMargin` | medida | medida |  | 0 |
| Layout | Margem esquerda | `leftMargin` | medida | medida |  | 0 |
| Layout | Margem direita | `rightMargin` | medida | medida |  | 0 |
| Lista | Direção da rolagem | `flickableDirection` | nome | lista | Flickable.AutoFlickDirection, Flickable.HorizontalFlick, Flickable.VerticalFlick, Flickable.HorizontalAndVerticalFlick, Flickable.AutoFlickIfNeeded | Flickable.AutoFlickDirection |
| Lista | Interativo | `interactive` | bool | interruptor |  | true |
| Lista | Comportamento nas bordas | `boundsBehavior` | nome | lista | Flickable.StopAtBounds, Flickable.DragOverBounds, Flickable.OvershootBounds, Flickable.DragAndOvershootBounds | Flickable.DragAndOvershootBounds |
| Avançado | Movimento nas bordas | `boundsMovement` | nome | lista | Flickable.FollowBoundsBehavior, Flickable.StopAtBounds | Flickable.FollowBoundsBehavior |
| Avançado | Posição inicial X | `contentX` | medida | medida |  | 0 |
| Avançado | Posição inicial Y | `contentY` | medida | medida |  | 0 |
| Avançado | Atraso do toque (ms) | `pressDelay` | numero | campo |  | 0 |
| Avançado | Velocidade máxima | `maximumFlickVelocity` | numero | campo |  | 2500 |
| Avançado | Desaceleração | `flickDeceleration` | numero | campo |  | 1500 |
| Avançado | Alinhar ao pixel | `pixelAligned` | bool | interruptor |  | false |
| Avançado | Arraste síncrono | `synchronousDrag` | bool | interruptor |  | false |

Notas: no `.qmltypes`, o enum BoundsMovement só lista `FollowBoundsBehavior`. A opção `Flickable.StopAtBounds` aparece aqui porque o mesmo nome existe em BoundsBehavior e o Qt o aceita em `boundsMovement`.

### ScrollView · Visão rolável (Lomiri)
Herda de: ScrollView (QML) → StyledItem (UCStyledItemBase) → Item. Aceita filhos: sim, um só (`default property Item contentItem`). Se o filho for um Flickable, ele é usado como está; se não for, o ScrollView cria um Flickable em volta. Sinais úteis: nenhum próprio. Fonte: Lomiri/Components/1.3/ScrollView.qml, 1.3/Scrollbar.qml.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Avançado | Barra vertical visível | `verticalScrollbar.visible` | bool | interruptor |  | true |
| Avançado | Barra horizontal visível | `horizontalScrollbar.visible` | bool | interruptor |  | true |

Notas: quase nada é ajustável. `viewport` e `flickableItem` são readonly. `verticalScrollbar` e `horizontalScrollbar` são objetos Scrollbar que podem ser trocados inteiros. O fonte avisa para não mexer em margens, `parent` nem `flickableItem` das barras. O alinhamento das barras (`align`) já vem fixo: Qt.AlignTrailing na vertical e Qt.AlignBottom na horizontal. Tamanho implícito: 240×150 px. As barras só aparecem quando há o que rolar.

### LomiriShape · Forma Lomiri
Herda de: LomiriShape (UCLomiriShape) → Item. Aceita filhos: sim. Sinais úteis: nenhum próprio. Fonte: Lomiri/Components/plugins.qmltypes (UCLomiriShape).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Imagem | Imagem de origem | `source` | nome | campo | id de um Image | null |
| Imagem | Opacidade da imagem | `sourceOpacity` | numero | intervalo | 0 a 1 | 1 |
| Imagem | Preenchimento da imagem | `sourceFillMode` | nome | lista | LomiriShape.Stretch, LomiriShape.PreserveAspectFit, LomiriShape.PreserveAspectCrop, LomiriShape.Pad | LomiriShape.Stretch |
| Imagem | Alinhamento horizontal da imagem | `sourceHorizontalAlignment` | nome | alinhamento | LomiriShape.AlignLeft, LomiriShape.AlignHCenter, LomiriShape.AlignRight | LomiriShape.AlignHCenter |
| Imagem | Alinhamento vertical da imagem | `sourceVerticalAlignment` | nome | alinhamento | LomiriShape.AlignTop, LomiriShape.AlignVCenter, LomiriShape.AlignBottom | LomiriShape.AlignVCenter |
| Imagem | Repetir na horizontal | `sourceHorizontalWrapMode` | nome | lista | LomiriShape.Transparent, LomiriShape.Repeat | LomiriShape.Transparent |
| Imagem | Repetir na vertical | `sourceVerticalWrapMode` | nome | lista | LomiriShape.Transparent, LomiriShape.Repeat | LomiriShape.Transparent |
| Forma | Raio | `radius` | texto | lista | "small", "medium", "large" | "small" |
| Forma | Raio relativo | `relativeRadius` | numero | intervalo | 0 a 1 (0 usa radius) | 0 |
| Forma | Aspecto | `aspect` | nome | lista | LomiriShape.Flat, LomiriShape.Inset, LomiriShape.DropShadow | LomiriShape.Flat |
| Forma | Cor de fundo | `backgroundColor` | cor | cor |  | Qt.rgba(0, 0, 0, 0) (transparente) |
| Forma | Cor de fundo secundária | `secondaryBackgroundColor` | cor | cor |  | Qt.rgba(0, 0, 0, 0) (transparente) |
| Forma | Modo do fundo | `backgroundMode` | nome | lista | LomiriShape.SolidColor, LomiriShape.VerticalGradient | LomiriShape.SolidColor |

### Rectangle · Retângulo
Herda de: Rectangle (QQuickRectangle) → Item. Aceita filhos: sim. Sinais úteis: nenhum próprio. Fonte: https://doc.qt.io/qt-5/qml-qtquick-rectangle.html

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Forma | Cor de fundo | `color` | cor | cor |  | white |
| Forma | Raio dos cantos | `radius` | medida | medida |  | 0 |
| Forma | Cor da borda | `border.color` | cor | cor |  | black |
| Forma | Espessura da borda | `border.width` | numero | campo |  | 0 |
| Avançado | Suavizar as bordas | `antialiasing` | bool | interruptor |  | false (true com raio) |

Notas: `gradient` (degradê) fica de fora: pede um objeto `Gradient { GradientStop … }`, ajuste no código. A opacidade, o tamanho e a camada são as linhas de todo objeto.

---

## Estrutura

### Page · Página
Herda de: Page (QML) → PageTreeNode (UCPageTreeNode) → StyledItem (UCStyledItemBase) → Item. Aceita filhos: sim. Sinais úteis: activeChanged. Fonte: Lomiri/Components/1.3/Page.qml, plugins.qmltypes (UCPageTreeNode).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Página | Cabeçalho | `header` | nome | lista | PageHeader { … }, nenhum | null |

Notas: `title`, `flickable` e `head` estão marcados como `\deprecated` no Page.qml; o título vai no `PageHeader.title`. `active`, `pageStack` e `parentNode` (PageTreeNode) são preenchidos pela navegação, não pelo desenho.

### PageHeader · Cabeçalho da página
Herda de: PageHeader (QML) → Header (UCHeader) → StyledItem (UCStyledItemBase) → Item. Aceita filhos: não (o conteúdo vai em `contents`/`extension`). Sinais úteis: exposedChanged. Fonte: Lomiri/Components/1.3/PageHeader.qml, 1.3/ActionBar.qml, plugins.qmltypes (UCHeader).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Texto | Título | `title` | texto | campo |  | "" |
| Texto | Subtítulo | `subtitle` | texto | campo |  | "" |
| Página | Ações à esquerda | `leadingActionBar.actions` | nome | lista |  | [] (vem de navigationActions) |
| Página | Espaços à esquerda | `leadingActionBar.numberOfSlots` | numero | campo |  | 1 |
| Página | Ações à direita | `trailingActionBar.actions` | nome | lista |  | [] |
| Página | Espaços à direita | `trailingActionBar.numberOfSlots` | numero | campo |  | 3 a 6, conforme a largura |
| Página | Exposto | `exposed` | bool | interruptor |  | true |
| Página | Altura automática | `automaticHeight` | bool | interruptor |  | true |
| Avançado | Flickable ligado | `flickable` | nome | lista |  | null |
| Avançado | Conteúdo (substitui título) | `contents` | nome | lista |  | null |
| Avançado | Extensão (ex.: Sections) | `extension` | nome | lista |  | null |

Notas: `leadingActionBar` e `trailingActionBar` são ActionBar readonly; o editor grava `actions` como lista de `Action { iconName; text; onTriggered }`. A barra da esquerda tem 1 espaço fixo no fonte; a da direita usa `MathUtils.clamp(0.3*header.width/units.gu(4), 3, 6)`. Se faltar espaço, as ações que sobram vão para um menu de excesso. `navigationActions` fica de fora porque o fonte pede que o app não a defina (AdaptivePageLayout e PageStack a sobrescrevem). `sections` está `\deprecated`; o fonte manda usar `extension`. Ao ligar `flickable`, o cabeçalho some ao rolar e dá margem superior ao Flickable.

No Mapa, cada ação desse array (no formato que o painel Ações escreve) ganha uma alça embaixo do botão dela: puxar até uma página troca o destino da ação. Ação escrita à mão fica só no código. O destino de cada ação é `Pagina.qml` (empilha: `pageStack.push`), `trocar:Pagina.qml` (troca a atual: `pageStack.pop(); pageStack.push(...)`) ou `voltar` (`pageStack.pop()`); no painel aparecem como a página, "⇄ página" e "← Voltar". Uma ação pode ter `if (variavel)` / `else` (a escrita pelo Mapa); o painel de Ações não edita esse caso e mostra o array como texto, para não perder a condição. No Mapa, a condição se escreve como `if (logado) <ação>` e `else <ação>`, uma linha cada, só com variável `bool` da própria página. O painel da seta (Mapa) escolhe a variável, o valor e os destinos do `se` e do `else`; ver `doc/telas.md`.

### Sections · Seções
Herda de: Sections (QML) → StyledItem (UCStyledItemBase) → Item. Aceita filhos: não. Sinais úteis: selectedIndexChanged (as Actions do modelo também disparam triggered). Fonte: Lomiri/Components/1.3/Sections.qml.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Valor | Seção selecionada | `selectedIndex` | numero | campo |  | 0 (−1 sem seções) |
| Lista | Seções (textos) | `model` | texto | campo |  | igual a actions (vazio) |
| Lista | Seções (ações) | `actions` | nome | lista |  | [] |

Notas: `model` pode ser uma lista de textos, como `["um", "dois"]`. Quando `model` e `actions` estão definidos, `model` vence. Altura implícita observada: 32 px = 4 gu, que vem do tema (SectionsStyle).

### BottomEdge · Borda inferior
Herda de: BottomEdge (UCBottomEdge) → StyledItem (UCStyledItemBase) → Item. Aceita filhos: não. O conteúdo vem de `contentComponent`/`contentUrl`; os filhos aceitos são BottomEdgeRegion. Sinais úteis: commitStarted, commitCompleted, collapseStarted, collapseCompleted, statusChanged, dragProgressChanged, hint.clicked. Fonte: plugins.qmltypes (UCBottomEdge, UCBottomEdgeHint, UCActionItem, UCBottomEdgeRegion). Na Paleta, só entra direto numa Page (ela se prende à base do pai; dentro de Column dá erro).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Texto | Texto da dica | `hint.text` | texto | campo |  | "" |
| Botão | Ação da dica | `hint.action` | nome | lista |  | null |
| Valor | Estado da dica | `hint.status` | nome | lista | BottomEdgeHint.Hidden, BottomEdgeHint.Inactive, BottomEdgeHint.Active, BottomEdgeHint.Locked | BottomEdgeHint.Inactive |
| Imagem | Ícone da dica | `hint.iconName` | texto | icone |  | "" |
| Imagem | Ícone da dica (arquivo) | `hint.iconSource` | texto | arquivo |  | "" |
| Página | Página de conteúdo (arquivo) | `contentUrl` | texto | campo |  | "" |
| Página | Conteúdo (componente) | `contentComponent` | nome | lista |  | null |
| Página | Pré-carregar conteúdo | `preloadContent` | bool | interruptor |  | false |
| Avançado | Tempo para desativar a dica (ms) | `hint.deactivateTimeout` | numero | campo |  | 800 |
| Avançado | Flickable que esconde a dica | `hint.flickable` | nome | lista |  | null |

Notas: `regions` é uma lista readonly preenchida pelos filhos `BottomEdgeRegion { from; to; enabled; contentUrl; contentComponent }`. Os campos `from` e `to` são frações de 0 a 1. `status`, `dragProgress`, `dragDirection`, `contentItem` e `activeRegion` são readonly. Métodos: `commit()` e `collapse()`.

### Loader · Carregador
Herda de: Loader (QQuickLoader) → Item. Aceita filhos: não. Sinais úteis: loaded. Fonte: https://doc.qt.io/qt-5/qml-qtquick-loader.html

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Lista | Arquivo QML | `source` | texto | campo |  |  |
| Lista | Ativo | `active` | bool | interruptor |  | true |
| Avançado | Carregar em segundo plano | `asynchronous` | bool | interruptor |  | false |

Notas: `sourceComponent` e `setSource()` pedem um `Component` ou argumentos, ficam no código. `source` é o caminho relativo do `.qml`.

---

## Listas

### ListView · Lista
Herda de: ListView (QQuickListView) → ItemView (QQuickItemView) → Flickable (QQuickFlickable) → Item. Aceita filhos: não (os itens vêm de `model` + `delegate`). Sinais úteis: currentIndexChanged, movementStarted, movementEnded, flickEnded. Fonte: QtQuick.2/plugins.qmltypes (QQuickListView, QQuickItemView, QQuickViewSection, QQuickFlickable).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Direção horizontal | `layoutDirection` | nome | lista | Qt.LeftToRight, Qt.RightToLeft | Qt.LeftToRight |
| Layout | Direção vertical | `verticalLayoutDirection` | nome | lista | ListView.TopToBottom, ListView.BottomToTop | ListView.TopToBottom |
| Layout | Margem superior | `topMargin` | medida | medida |  | 0 |
| Layout | Margem inferior | `bottomMargin` | medida | medida |  | 0 |
| Lista | Modelo | `model` | texto | campo |  | undefined |
| Lista | Delegado | `delegate` | nome | lista |  | null |
| Lista | Orientação | `orientation` | nome | lista | ListView.Horizontal, ListView.Vertical | ListView.Vertical |
| Lista | Espaçamento | `spacing` | medida | medida |  | 0 |
| Lista | Item atual | `currentIndex` | numero | campo |  | −1 |
| Lista | Encaixe | `snapMode` | nome | lista | ListView.NoSnap, ListView.SnapToItem, ListView.SnapOneItem | ListView.NoSnap |
| Lista | Cabeçalho da lista | `header` | nome | lista |  | null |
| Lista | Posição do cabeçalho | `headerPositioning` | nome | lista | ListView.InlineHeader, ListView.OverlayHeader, ListView.PullBackHeader | ListView.InlineHeader |
| Lista | Rodapé da lista | `footer` | nome | lista |  | null |
| Lista | Posição do rodapé | `footerPositioning` | nome | lista | ListView.InlineFooter, ListView.OverlayFooter, ListView.PullBackFooter | ListView.InlineFooter |
| Lista | Agrupar por (papel) | `section.property` | texto | campo |  | "" |
| Lista | Critério do agrupamento | `section.criteria` | nome | lista | ViewSection.FullString, ViewSection.FirstCharacter | ViewSection.FullString |
| Lista | Posição do rótulo do grupo | `section.labelPositioning` | nome | lista | ViewSection.InlineLabels, ViewSection.CurrentLabelAtStart, ViewSection.NextLabelAtEnd | ViewSection.InlineLabels |
| Lista | Delegado do grupo | `section.delegate` | nome | lista |  | null |
| Lista | Interativo | `interactive` | bool | interruptor |  | true |
| Lista | Comportamento nas bordas | `boundsBehavior` | nome | lista | Flickable.StopAtBounds, Flickable.DragOverBounds, Flickable.OvershootBounds, Flickable.DragAndOvershootBounds | Flickable.DragAndOvershootBounds |
| Avançado | Destaque | `highlight` | nome | lista |  | null |
| Avançado | Destaque segue o item atual | `highlightFollowsCurrentItem` | bool | interruptor |  | true |
| Avançado | Faixa do destaque | `highlightRangeMode` | nome | lista | ListView.NoHighlightRange, ListView.ApplyRange, ListView.StrictlyEnforceRange | ListView.NoHighlightRange |
| Avançado | Início preferido do destaque | `preferredHighlightBegin` | medida | medida |  | 0 |
| Avançado | Fim preferido do destaque | `preferredHighlightEnd` | medida | medida |  | 0 |
| Avançado | Duração do movimento do destaque (ms) | `highlightMoveDuration` | numero | campo |  | −1 |
| Avançado | Velocidade do movimento do destaque | `highlightMoveVelocity` | numero | campo |  | 400 |
| Avançado | Duração do redimensionamento do destaque (ms) | `highlightResizeDuration` | numero | campo |  | −1 |
| Avançado | Velocidade do redimensionamento do destaque | `highlightResizeVelocity` | numero | campo |  | 400 |
| Avançado | Navegação por teclado | `keyNavigationEnabled` | bool | interruptor |  | true |
| Avançado | Teclado volta ao início | `keyNavigationWraps` | bool | interruptor |  | false |
| Avançado | Buffer de cache (px) | `cacheBuffer` | numero | campo |  | 320 |
| Avançado | Margem de exibição no início | `displayMarginBeginning` | medida | medida |  | 0 |
| Avançado | Margem de exibição no fim | `displayMarginEnd` | medida | medida |  | 0 |
| Avançado | Desaceleração | `flickDeceleration` | numero | campo |  | 1500 |
| Avançado | Velocidade máxima | `maximumFlickVelocity` | numero | campo |  | 2500 |

Notas: num ListView vertical, `flickableDirection` já vale Flickable.VerticalFlick (valor observado) e segue `orientation`; por isso não está na tabela. As outras propriedades de Flickable (`leftMargin`, `rightMargin`, `pressDelay`…) continuam disponíveis, como na seção Flickable.

### LomiriListView · Lista Lomiri
Herda de: LomiriListView (QML) → ListView (QQuickListView) → ItemView → Flickable → Item. Aceita filhos: não. Sinais úteis: os de ListView e pullToRefresh.refresh. Fonte: Lomiri/Components/1.3/LomiriListView.qml, 1.3/PullToRefresh.qml.

O componente existe. Aceita todas as linhas de ListView acima; esta tabela traz só o que ele acrescenta.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Lista | Puxar para atualizar | `pullToRefresh.enabled` | bool | interruptor |  | false |
| Lista | Atualizando | `pullToRefresh.refreshing` | bool | interruptor |  | false |
| Avançado | Conteúdo do puxar para atualizar | `pullToRefresh.content` | nome | lista |  | do tema |

Notas: `expandedIndex` está `\deprecated` (o fonte manda usar a expansão do ListItem). `pullToRefresh` é readonly, mas os campos dele aceitam escrita; o sinal é `pullToRefresh.onRefresh`.

### ListItem · Item de lista
Herda de: ListItem (UCListItem) → StyledItem (UCStyledItemBase) → Item. Aceita filhos: sim (vão para `contentItem`; normalmente um ListItemLayout). Sinais úteis: clicked, pressAndHold, swipedChanged, contentMovementStarted, contentMovementEnded. Fonte: plugins.qmltypes (UCListItem, UCListItemActions, UCListItemDivider, UCListItemExpansion).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Estilo do tema | Cor de fundo | `color` | cor | cor |  | transparent (#00000000) |
| Estilo do tema | Cor de destaque | `highlightColor` | cor | cor |  | do tema (#cdcdcd no Ambiance) |
| Botão | Ação ao tocar | `action` | nome | lista |  | null |
| Valor | Selecionado | `selected` | bool | interruptor |  | false |
| Forma | Divisória visível | `divider.visible` | bool | interruptor |  | true |
| Forma | Cor inicial da divisória | `divider.colorFrom` | cor | cor |  | do tema (#cdcdcd no Ambiance) |
| Forma | Cor final da divisória | `divider.colorTo` | cor | cor |  | do tema (#cdcdcd no Ambiance) |
| Lista | Ações à esquerda | `leadingActions` | nome | lista |  | null |
| Lista | Ações à direita | `trailingActions` | nome | lista |  | null |
| Lista | Deslizar habilitado | `swipeEnabled` | bool | interruptor |  | true |
| Avançado | Modo de seleção | `selectMode` | bool | interruptor |  | false |
| Avançado | Modo de arrastar (reordenar) | `dragMode` | bool | interruptor |  | false |
| Avançado | Expandido | `expansion.expanded` | bool | interruptor |  | false |
| Avançado | Altura expandida | `expansion.height` | medida | medida |  | 0 |

Notas: `leadingActions` e `trailingActions` recebem `ListItemActions { actions: [ Action {…}, … ] }`. ListItemActions (exportado como `Lomiri.Components/ListItemActions 1.2`) também tem `delegate`. `divider` é readonly, mas `divider.visible`, `divider.colorFrom` e `divider.colorTo` aceitam escrita; a altura observada é 1 px. Altura padrão observada: 56 px = 7 gu (implícita, do C++). `highlighted`, `dragging`, `swiped` e `contentMoving` são readonly.

### ListItemLayout · Layout de item de lista
Herda de: ListItemLayout (UCListItemLayout) → SlotsLayout (UCSlotsLayout) → Item. Aceita filhos: sim; são "slots" posicionados pela propriedade anexada `SlotsLayout.position` (SlotsLayout.First, SlotsLayout.Leading, SlotsLayout.Trailing, SlotsLayout.Last). Sinais úteis: nenhum próprio. Fonte: plugins.qmltypes (UCListItemLayout, UCSlotsLayout, UCSlotsLayoutPadding, UCLabel).

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Texto | Título | `title.text` | texto | campo |  | "" |
| Texto | Tamanho do título | `title.textSize` | nome | lista | Label.XxSmall, Label.XSmall, Label.Small, Label.Medium, Label.Large, Label.XLarge | Label.Medium |
| Texto | Cor do título | `title.color` | cor | cor |  | do tema (#111111 no Ambiance) |
| Texto | Linhas máximas do título | `title.maximumLineCount` | numero | campo |  | 1 |
| Texto | Subtítulo | `subtitle.text` | texto | campo |  | "" |
| Texto | Tamanho do subtítulo | `subtitle.textSize` | nome | lista | Label.XxSmall, Label.XSmall, Label.Small, Label.Medium, Label.Large, Label.XLarge | Label.Small |
| Texto | Cor do subtítulo | `subtitle.color` | cor | cor |  | do tema (#3b3b3b no Ambiance) |
| Texto | Linhas máximas do subtítulo | `subtitle.maximumLineCount` | numero | campo |  | 1 |
| Texto | Resumo | `summary.text` | texto | campo |  | "" |
| Texto | Tamanho do resumo | `summary.textSize` | nome | lista | Label.XxSmall, Label.XSmall, Label.Small, Label.Medium, Label.Large, Label.XLarge | Label.Small |
| Texto | Cor do resumo | `summary.color` | cor | cor |  | do tema (#666666 no Ambiance) |
| Texto | Linhas máximas do resumo | `summary.maximumLineCount` | numero | campo |  | 2 |
| Layout | Margem interna inicial | `padding.leading` | medida | medida |  | 1 gu |
| Layout | Margem interna final | `padding.trailing` | medida | medida |  | 1 gu |
| Layout | Margem interna superior | `padding.top` | medida | medida |  | 2 gu |
| Layout | Margem interna inferior | `padding.bottom` | medida | medida |  | 2 gu |

Notas: `title`, `subtitle` e `summary` são Labels readonly; os campos deles (`text`, `textSize`, `color`, `maximumLineCount`, `wrapMode`, `elide`…) aceitam escrita. O `wrapMode` observado é Text.WrapAnywhere (valor 3) nos três rótulos, e `elide` é Text.ElideRight. Os valores de `padding` foram observados com o layout vazio; o C++ os recalcula conforme o conteúdo. O `mainSlot` não aparece no painel: o Lomiri recusa trocá-lo ("use SlotsLayout instead").

### Repeater · Repetidor
Herda de: Repeater (QQuickRepeater) → Item. Aceita filhos: não. Sinais úteis: itemAdded(index, item), itemRemoved(index, item). Fonte: https://doc.qt.io/qt-5/qml-qtquick-repeater.html

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Lista | Modelo | `model` | nome | campo |  | undefined |

Notas: o `delegate` é um `Component` e não tem controle: edite as peças dentro dele no canvas ou no código. `model` aceita número, lista ou nome de modelo. Quando o `model` é um objeto (`model: ListModel { … }`, `XmlListModel { … }`), o painel mostra o tipo ("ListModel") como texto fixo, sem campo para editar e sem o ↺; **Trocar por valor** pede confirmação ("Isto apaga o ListModel deste modelo…") e só depois libera o campo para um número ou nome de modelo. O novo valor entra no lugar do objeto e o Desfazer devolve o ListModel. O mesmo vale para o `ListView` quando o objeto não é um `ListModel` de esquema simples (esse segue com o editor de esquema).

---

## Feedback

### ActivityIndicator · Indicador de atividade
Herda de: AnimatedItem (1.3/AnimatedItem.qml, interno) → StyledItem (UCStyledItemBase) → Item (QQuickItem). Aceita filhos: não. Sinais úteis: runningChanged(). Fonte: 1.3/ActivityIndicator.qml; 1.3/AnimatedItem.qml.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Valor | Girando | `running` | bool | interruptor |  | false |

### ProgressBar · Barra de progresso
Herda de: AnimatedItem (1.3/AnimatedItem.qml, interno) → StyledItem (UCStyledItemBase) → Item (QQuickItem). Aceita filhos: não. Sinais úteis: valueChanged(). Fonte: 1.3/ProgressBar.qml; 1.3/AnimatedItem.qml.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Valor | Indeterminado | `indeterminate` | bool | interruptor |  | false |
| Valor | Valor mínimo | `minimumValue` | numero | campo |  | 0.0 |
| Valor | Valor máximo | `maximumValue` | numero | campo |  | 1.0 |
| Valor | Valor | `value` | numero | intervalo |  | 0.5 |
| Estilo do tema | Cor da barra | `StyleHints.foregroundColor` | cor | cor |  | do tema |

### Dialog · Diálogo
Herda de: Dialog (QML) → PopupBase (QML) → OrientationHelper (QML) → Item. Aceita filhos: sim (vão para uma coluna no primeiro plano, `default property alias contents`). Sinais úteis: visibleChanged; abrir e fechar com PopupUtils.open() e PopupUtils.close(). Fonte: Lomiri/Components/Popups/1.3/Dialog.qml, Popups/1.3/PopupBase.qml, 1.3/OrientationHelper.qml. Na Paleta e ao arrastar, não entra em Column, Row, Grid nem Flow (visível ali, trava o layout): solte na página.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Texto | Título | `title` | texto | campo |  | "" |
| Texto | Texto (pergunta) | `text` | texto | campo |  | "" |
| Layout | Largura do conteúdo | `contentWidth` | medida | medida |  | 38 gu (limitada à largura da tela) |
| Layout | Altura do conteúdo | `contentHeight` | medida | medida |  | automática (pelo conteúdo) |
| Layout | Margem até as bordas | `edgeMargins` | medida | medida |  | 2 gu |
| Página | Modal | `modal` | bool | interruptor |  | true |
| Avançado | Subir com o teclado | `anchorToKeyboard` | bool | interruptor |  | true |
| Avançado | Capturar toques fora | `grabDismissAreaEvents` | bool | interruptor |  | true |
| Avançado | Área de dispensa | `dismissArea` | id | lista |  | o próprio Dialog |
| Avançado | Orientação automática | `automaticOrientation` | bool | interruptor |  | herda da MainView (false se ela não definir) |

Notas: `caller` está `\deprecated` e emite aviso no console ("It has no effect"). `callerMargin` (distância até quem abriu, padrão do tema) fica na seção Layout. `theme`, `styleName` e `style` repassam para o primeiro plano: são de estilo e ficaram de fora. `fadingAnimation` está marcado como `\internal`.

### Popover · Balão
Herda de: Popover (QML) → PopupBase (QML) → OrientationHelper (QML) → Item. Aceita filhos: sim (`default property alias container`, no primeiro plano). Sinais úteis: visibleChanged; métodos show() e hide(); abrir com PopupUtils.open(componente, caller). Fonte: Lomiri/Components/Popups/1.3/Popover.qml, Popups/1.3/PopupBase.qml, 1.3/OrientationHelper.qml. Na Paleta e ao arrastar, não entra em Column, Row, Grid nem Flow (visível ali, trava o layout): solte na página.

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Layout | Largura do conteúdo | `contentWidth` | medida | medida |  | 40 gu (limitada pela tela) |
| Layout | Altura do conteúdo | `contentHeight` | medida | medida |  | automática (pelo conteúdo) |
| Layout | Margem até as bordas | `edgeMargins` | medida | medida |  | 2 gu (0 se quadrado) |
| Layout | Distância até quem abriu | `callerMargin` | medida | medida |  | 0 |
| Página | Fechar ao tocar fora | `autoClose` | bool | interruptor |  | true |
| Avançado | Quem abriu (caller) | `caller` | nome | lista |  | null |
| Avançado | Alvo da seta | `pointerTarget` | id | lista |  | igual a caller |
| Avançado | Subir com o teclado | `anchorToKeyboard` | bool | interruptor |  | true |
| Avançado | Capturar toques fora | `grabDismissAreaEvents` | bool | interruptor |  | true |
| Avançado | Área de dispensa | `dismissArea` | id | lista |  | o próprio Popover |
| Avançado | Orientação automática | `automaticOrientation` | bool | interruptor |  | herda da MainView (false se ela não definir) |

Notas: `foregroundStyle`, `style`, `styleName` e `theme` são de estilo e ficaram de fora. Com `autoClose: false`, quem chamou passa a ser responsável por fechar o balão, e os toques fora dele deixam de ser bloqueados.


---

## Mídia

### Map · Mapa
Herda de: Map (QDeclarativeGeoMap, QtLocation) → Item. Aceita filhos: não. Sinais úteis: zoomLevelChanged, centerChanged(coordinate), copyrightLinkActivated(link). Fonte: https://doc.qt.io/qt-5/qml-qtlocation-map.html

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Mapa | Latitude do centro | `center.latitude` | numero | campo |  | 51.5073 (Londres) |
| Mapa | Longitude do centro | `center.longitude` | numero | campo |  | -0.1277 |
| Mapa | Zoom | `zoomLevel` | numero | campo |  | 8 |
| Mapa | Zoom mínimo | `minimumZoomLevel` | numero | campo |  | do plugin |
| Mapa | Zoom máximo | `maximumZoomLevel` | numero | campo |  | do plugin |
| Mapa | Arrastar e dar zoom com os dedos | `gesture.enabled` | bool | interruptor |  | true |

Notas: a peça nova entra com `import QtLocation 5.12`, `plugin: Plugin { name: "osm" }` (sem ele o mapa nasce em branco), centro em São Paulo, zoom 12, largura da página e altura de 30 gu. O centro vai em `center.latitude`/`center.longitude`, não em `QtPositioning.coordinate(…)`, para a página precisar só do módulo QtLocation. O `plugin` (um objeto `Plugin { name }`) não tem linha no painel: troque o nome (`"osm"`, `"mapbox"`, `"esri"`…) no código. `bearing`, `tilt`, `color`, `copyrightsVisible`, `activeMapType` e os itens de mapa (`MapCircle`, `MapQuickItem`…) ficam de fora.

**No canvas.** O mapa precisa do módulo `qml-module-qtlocation` **no computador** e de **internet** para os tiles do OpenStreetMap: sem o módulo o canvas mostra, no lugar da **página inteira** (não só do mapa), "Esta página não aparece no canvas" com o comando `sudo apt install qml-module-qtlocation`; com o módulo e sem rede, o mapa aparece como um retângulo cinza com o aviso de direitos do OpenStreetMap, e com rede desenha os tiles de verdade. No celular o app funciona. O uso dos tiles do OSM tem regras de atribuição: não esconda o aviso de direitos que o próprio Map mostra.

---

## Sistema

### Timer · Temporizador
Herda de: Timer (QQmlTimer) → QtObject (sem tela). Aceita filhos: não. Sinais úteis: triggered. Fonte: https://doc.qt.io/qt-5/qml-qtqml-timer.html

| Seção | Rótulo | Propriedade QML | Tipo | Controle | Opções | Padrão |
|---|---|---|---|---|---|---|
| Tempo | Intervalo (ms) | `interval` | numero | campo |  | 1000 |
| Tempo | Rodando | `running` | bool | interruptor |  | false |
| Tempo | Repetir | `repeat` | bool | interruptor |  | false |
| Tempo | Disparar ao iniciar | `triggeredOnStart` | bool | interruptor |  | false |

Notas: a peça nova nasce com `running: false` (parado). **No canvas o temporizador roda de verdade**: com `running: true`, o `onTriggered` executa e o que ele escreve nas propriedades da página aparece na hora (medido: um `repeat` de 1 ms somando um contador chegou a 2 143 em 2,5 s, sem travar a janela, a 23 % de um núcleo no desenho por software). Cada edição recarrega a página e o contador volta ao início. O uStudio não pausa o temporizador no canvas: se o seu pesar, deixe `running: false` enquanto desenha. Sem tela: o painel não oferece `visible`, `x` nem `opacity` para ele.

---

## Deixadas de fora de propósito

- **Slider.stepSize**: existe e é gravável, mas o fonte traz `// FIXME(loicm) Add Support for the stepSize property.` — o estilo pode não arredondar para o passo.
- **TextArea.wrapMode**: a documentação diz que o padrão é `TextEdit.Wrap`, mas o código define `TextEdit.WrapAtWordBoundaryOrAnywhere`. No enum do Qt os dois têm o mesmo valor.
- **ActivityIndicator** fixa `width`/`height` em `units.gu(3.5)`.
- **Deixadas de fora de propósito**:
  - ComboButton: `color`, `strokeColor`, `gradient` e `dropdownColor`. Estão `\deprecated` e emitem aviso no console.
  - ProgressBar: `showProgressPercentage`. Está `\deprecated` e o visual 1.3 não a suporta.
  - TextArea: `autoExpand`. Está `\deprecated`; usar `autoSize`.
  - AnimatedItem: `onScreen`. Está `\deprecated`.
  - TextField: `validator` e `cursorDelegate`. São objetos ou componentes, não dá para editar com um controle simples.
  - TextField: `customSoftwareInputPanel`. Está `\deprecated`.
  - TextField: `popover`.
  - OptionSelector: `delegate`. É um Component.
  - Todas: `style`, `styleName`, `theme`, `activeFocusOnTab`, `activeFocusOnPress` e `action`.
- **iconName/iconSource**: TextField herda de ActionItem, mas não desenha esses ícones, por isso ficaram de fora. Para ícones nele, use `primaryItem` ou `secondaryItem`.
- **ListItem.Empty**: `selected`, `removable`, `highlightWhenPressed` e `showDivider` são herdados, mas não fazem sentido no OptionSelector. Ele mesmo força `showDivider: false`.

