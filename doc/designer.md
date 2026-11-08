# Spec: uStudio Designer, o editor visual de apps Ubuntu Touch

> Status: **rascunho para revisão** · parte da suíte descrita em [README.md](README.md) · padrões visuais em [padroes-ut.md](padroes-ut.md)

## 1. Objetivo

Abrir **o seu código** de um app Ubuntu Touch e editá-lo visualmente: clicar num botão e trocar a cor no painel ao lado, ou arrastar um botão novo para a página. Cada mudança é **escrita na hora no seu arquivo `.qml`**, do jeito que você escreveria à mão. Quando você aperta ▶ Rodar, roda exatamente o código que está no disco.

> **O código QML é a fonte da verdade.** O Designer não tem um "modelo" separado que depois é exportado. Ele lê os arquivos `.qml`, mostra no canvas e grava as mudanças de volta nos mesmos arquivos, preservando a sua formatação e os seus comentários. Você pode alternar entre o Designer e o seu editor (VS Code, Qt Creator, vim) a qualquer momento.

A referência de produto é o FlutterLow (canvas, paleta, storyboard calculado pelas funções, Modo Teste, busca). A diferença é que no FlutterLow o projeto é um JSON que gera código. Aqui **o projeto é o código**.

### Histórias de usuário

| # | Como… | quero… | para… |
|---|---|---|---|
| D1 | dev | abrir o meu projeto clickable existente no Designer | editar visualmente o que já escrevi |
| D2 | dev | clicar num Button no canvas e escolher outra cor no painel ao lado | que a linha `color:` no meu `.qml` mude na hora |
| D3 | dev | arrastar um Button da paleta para dentro de uma Column | que um bloco `Button { … }` seja inserido no meu código, no lugar certo |
| D4 | dev | editar o `.qml` no meu editor e salvar | que o canvas do Designer atualize sozinho |
| D5 | dev | ver o id e o tipo de cada componente (`enterButton · Button`) | saber o nome para achar e mudar no código |
| D6 | dev | ligar o botão "Entrar" à página "Home" com *Navegar para* | ter o `onClicked` escrito e a seta no storyboard |
| D7 | dev | criar um projeto novo escolhendo a versão do UT (24.04 ou 20.04) | começar com os imports e o framework certos |
| D8 | dev | ver o canvas no formato do Fairphone 5, do Volla 22 ou do Volla Tablet | conferir o layout em aparelhos diferentes |
| D9 | dev | apertar ▶ e ver o app abrir no emulador | testar o código atual no sistema de verdade |
| D10 | dev | usar o Modo Teste (clicar e navegar) dentro do Designer | validar o fluxo sem ligar a VM |

### Fora do escopo do MVP

- Edição visual de componentes que dependem de plugin C++ do próprio app (aparecem como caixa cinza com o nome do tipo; o código continua editável).
- Colaboração em tempo real, nuvem e importação do Figma.
- Projetos que não usam o clickable (ex.: QML puro solto). Abrem só no modo "pasta de QML", sem ▶ Rodar.

---

## 2. Como o Designer edita o seu código

### 2.1 Visão geral

```
 seus arquivos .qml  ◄──── edições mínimas de texto ────┐
        │                                               │
        ▼ leitura (tree-sitter-qmljs, com posição de    │
          cada objeto, propriedade e comentário)        │
  Documento QML (Rust)  ── objetos, ids, propriedades,  │
        │                  sinais, filhos + trecho de   │
        │                  texto exato de cada um       │
        ├──► Árvore, Propriedades, Storyboard, Busca    │
        │                                               │
        └──► cópia instrumentada (temporária) ──► Canvas (Lomiri real)
                                                       │
         clique / cor / arrastar ──► operação de edição ┘
```

1. **Leitura.** O módulo `qml-source` (Rust) lê cada `.qml` com o parser [tree-sitter-qmljs](https://github.com/yuja/tree-sitter-qmljs). Ele monta o **Documento QML**: cada objeto (`Button { … }`) com o tipo, o `id` (se tiver), as propriedades, os handlers (`onClicked`) e os filhos. Cada item guarda **o trecho exato do arquivo** (início e fim em bytes).
2. **Exibição.** O canvas carrega uma **cópia instrumentada** dos arquivos numa pasta temporária. É igual ao original, mas com uma linha `objectName: "us:<arquivo>#<n>"` em cada objeto, para o Designer saber em que objeto do código você clicou. **O seu arquivo nunca recebe essa linha.** Grupos de propriedades (`anchors { }`, `font { }`, o `StyleHints { }` e o `theme: ThemeSettings { }` do Lomiri) e `Component { }` não recebem a linha e não aparecem na Árvore. Cada edição gera uma cópia nova (`v1`, `v2`…) e só a atual e a anterior ficam, porque a pasta fica na memória RAM. A pasta `assets/` do projeto entra na cópia como um link, então imagens e mídia gravadas como `../../assets/…` aparecem no canvas como no aparelho.
3. **Edição.** Cada função do Designer vira uma **operação de edição** que troca só o trecho necessário do texto. Ela nunca reformata o arquivo inteiro.
4. **Gravação.** A operação é gravada no disco na hora (não há "Exportar"). O arquivo é relido, a cópia instrumentada é atualizada e o canvas recarrega só a página afetada.
5. **Desfazer.** Cada operação guarda o texto anterior do trecho; `Ctrl+Z` desfaz na ordem, também no disco.

### 2.2 Operações de edição

| Você faz no Designer | O que muda no arquivo |
|---|---|
| Troca a cor no painel | Se `color:` existe, troca **só o valor** (`color: "#E95420"` → `color: theme.palette.normal.positive`). Se não existe, insere uma linha `color: …` depois da última propriedade do objeto, com a mesma indentação |
| Limpa uma propriedade ("voltar ao padrão") | Remove a linha da propriedade |
| Arrasta um componente da paleta | Insere o bloco do componente (modelo do catálogo, já com os padrões do [padroes-ut.md](padroes-ut.md)) **dentro do contêiner e na posição** em que você soltou, com indentação igual à dos irmãos e um `id` único (`button1`) |
| Arrasta um componente que já existe | Recorta o bloco de texto inteiro (com os comentários colados a ele) e cola no novo lugar |
| Apaga | Remove o bloco do objeto |
| Renomeia o id | Troca o `id:` e todas as referências a ele **no mesmo arquivo** (em QML, o id vale só dentro do arquivo). Recusa nomes repetidos ou reservados |
| Adiciona função "Navegar para HomePage" | Cria ou completa `onClicked: { … }` com `pageStack.push(Qt.resolvedUrl("HomePage.qml"))` |
| Cria página | Cria `qml/pages/NovaPage.qml` a partir do modelo de página |
| Muda o tema do app | Troca `theme.name` no `MainView` do `Main.qml` |

Exemplo do D2 (o seu arquivo antes e depois de escolher "Positiva" no seletor de cor):

```diff
         Button {
             id: enterButton
             width: parent.width
             text: i18n.tr("Entrar")
-            color: "#E95420"   // laranja da marca
+            color: theme.palette.normal.positive   // laranja da marca
             onClicked: pageStack.push(Qt.resolvedUrl("HomePage.qml"))
         }
```

O comentário, a ordem das linhas e o resto do arquivo ficam intactos.

### 2.3 Valores que o painel entende e valores que ele só mostra

| Valor no código | No painel |
|---|---|
| Literal: `"Entrar"`, `#E95420`, `true`, `12` | Campo editável |
| `units.gu(2)`, `units.dp(1)` | Campo numérico com unidade gu/dp |
| `i18n.tr("Entrar")` | Campo de texto (o `i18n.tr` é mantido) |
| `theme.palette.normal.<papel>`, `LomiriColors.<nome>` | Seletor de cor no papel ou nome certo |
| `LomiriAnimation.FastDuration`, `Label.Large` | Lista com os nomes oficiais |
| Qualquer outra expressão (`pressed ? "red" : "blue"`, `minhaFuncao()`) | Mostrada como **expressão** (somente leitura) com `{}` → "Editar no código" ou "Substituir por um valor fixo" |

**O Designer nunca reescreve uma expressão sem você pedir.**

### 2.4 Objetos sem id

Muito código QML tem objetos sem `id`. O Designer funciona com eles normalmente, porque identifica cada objeto pela posição no arquivo. Na Árvore, eles aparecem como `Button (sem id)`. Um `id` **só é adicionado quando você pede** ("Dar nome…") ou quando é necessário (ex.: outra função precisa se referir a ele), e sempre com confirmação.

### 2.5 Editar fora do Designer ao mesmo tempo

O uStudio observa a pasta do projeto. Quando um `.qml` muda no disco (você salvou no VS Code ou fez `git checkout`):

- o arquivo é relido e o canvas recarrega a página;
- a seleção é mantida se o objeto ainda existir (pelo `id`, senão pela posição na árvore);
- o histórico de desfazer daquele arquivo é zerado, com um aviso, porque não dá para desfazer por cima de mudanças externas.

Se o arquivo tiver **erro de sintaxe**, o canvas mostra a última versão boa com a faixa "Erro em LoginPage.qml:14 (clique para ver)", e as edições visuais naquele arquivo ficam travadas até o erro ser corrigido.

### 2.6 Dentro de componentes

**Criar e usar.** Na aba Componentes do painel de Páginas, "novo componente" + cria `qml/components/MeuCartao.qml` (um `Item` vazio, 30 × 8 gu) e o abre no canvas: monte o conteúdo arrastando peças da Paleta, como numa página. Para usá-lo, arraste-o da Paleta › Meus componentes para qualquer página; o uStudio põe `MeuCartao { id: meuCartao }` e o `import "../components"` que a página precisa. Apagar um componente que alguma página usa pede um segundo clique, com o aviso de onde ele é usado.

Se a página usa um componente seu (`MeuCartao { }`, definido em `components/MeuCartao.qml`), clicar em qualquer parte de dentro dele seleciona a **instância** na página (as peças internas não se selecionam ali): cada `property` da raiz do componente vira uma linha na seção **Propriedades do MeuCartao** do painel (texto, cor, interruptor ou número, conforme o tipo declarado; grava na instância, o ↺ volta ao padrão). Um **duplo clique** abre o `MeuCartao.qml` no canvas para editar o componente em si.

---

## 3. Nomes, ids e código: achar e mudar qualquer coisa

| Recurso | Como funciona |
|---|---|
| **Nome visível** | Etiqueta `id · Tipo` (ex.: `enterButton · Button`) ao passar o mouse no canvas, na Árvore e no topo do painel de Propriedades |
| **Clique → código** | `</>` abre o arquivo certo com a linha do objeto destacada (T3.8) |
| **Código → clique** | Clicar num objeto no editor de código seleciona ele no canvas |
| **Linha do selecionado** | A linha do objeto selecionado no canvas fica marcada no código; a última edição salva pisca 3 vezes |
| **Nome QML ao lado do rótulo** | O painel mostra "Texto de ajuda · `placeholderText`": você aprende o nome real da propriedade enquanto edita |
| **Copiar referência** | Copiar `id`, caminho (`LoginPage › Column › enterButton`) ou o bloco QML |
| **Ficha do componente** | O que faz, propriedades principais e link para a doc do Lomiri UI Toolkit |
| **Busca (Ctrl+K)** | Por id, tipo, texto visível, cor, página ou função ("quem navega para HomePage?") |
| **Propriedade avançada** | "+ propriedade" aceita qualquer nome QML, mesmo fora do catálogo, e grava como você digitou |

---

## 4. Versões do Ubuntu Touch

A versão vale para **projetos novos** (modelos e imports) e para a validação da paleta. Em projeto aberto, o seletor `UT ▾` da barra superior mostra a versão pelo `framework` do `manifest.json` e troca entre 24.04 e 20.04 (grava o `framework` novo).

| Alvo | Status no devices.ubuntu-touch.io | Imports | `framework` do clickable |
|---|---|---|---|
| **24.04 noble** (padrão) | Estável atual (24.04-1.4; 1.5 em RC) | `Lomiri.Components 1.3` (confirmado na API atual) | `ubuntu-touch-24.04-1.x` (não testado no M0; clicks 20.04 funcionam na imagem noble) |
| **20.04 focal** | "Outdated", mas é a única dos Volla | `Lomiri.Components 1.3` (uDecibel usa no framework 20.04); `Ubuntu.Components 1.3` só legado | `ubuntu-sdk-20.04.1` (build, install e execução provados no M0) |
| 16.04 xenial | Obsoleta | não suportada | — |

Se você arrastar um componente que não existe na versão do projeto, ele não aparece na paleta. Num projeto aberto que já usa algum assim, o Verificador avisa.

---

## 5. Catálogo de componentes (MVP)

| Grupo | Componentes |
|---|---|
| **Estrutura** | Page, PageHeader, Sections (abas no header), BottomEdge, AdaptivePageLayout (M5) |
| **Layout** | Column, Row, Grid, Flickable/ScrollView, Item, LomiriShape |
| **Básicos** | Label, Icon, Image, Button, AbstractButton |
| **Entrada** | TextField, TextArea, Switch, CheckBox, Slider, OptionSelector, ComboButton, TouchPoint, MultiPointTouchArea, PinchArea |
| **Listas** | ListView + ListItem com ListItemLayout, ações negativas (esquerda) e positivas (direita) |
| **Feedback** | ActivityIndicator, ProgressBar, Dialog, Popover, HapticsEffect (vibração), ThemeEffect (toque tátil) |
| **Mídia** | Audio, Video, Camera (viewfinder com `imageCapture` aninhado) |
| **Sensores** | Accelerometer, PositionSource (GPS), AmbientLightSensor, OrientationSensor, ProximitySensor, Compass, Magnetometer, Gyroscope |
| **Conectividade** | BluetoothDiscoveryModel, BluetoothSocket |
| **Sistema** | ContentPeer (compartilhar e receber pelo ContentHub) |

Os de Sensores, Conectividade e Sistema não desenham nada na tela: o canvas não os mostra, a Árvore sim. Quando a página usa um módulo que não está instalado no computador (QtMultimedia, QtSensors, QtBluetooth…), o canvas explica o que falta e como instalar, no lugar da página.

Ficaram fora da Paleta, de propósito, componentes que não existem nas bibliotecas do Ubuntu Touch e que quebrariam a página: Notification, Keychain, SecretStorage, LockscreenHook, QuickAction, Printer, PrintDialog, Lifecycle, TouchArea, SmsModel, VoiceCallManager, Battery, ThermalMonitor, StorageInfo, StoragePeer, MultiWindow e ConvergenceHook (este e o MultiWindow dependiam de um módulo `Lomiri.Features`, que não existe). A Área de transferência existe, mas é um serviço único do Lomiri: use `Clipboard.push(…)` e `Clipboard.data` no código, não como objeto na página.

Cada componente é **um arquivo `catalog/<Tipo>.toml`** com: tipo QML, rótulo em português, grupo, ícone, propriedades conhecidas (nome QML, rótulo, tipo e padrão), sinais, se aceita filhos, versões do UT, ficha de documentação e o **modelo de inserção** (o bloco QML que vai para o seu código quando você arrasta). Os padrões vêm do [padroes-ut.md](padroes-ut.md) (ex.: margens de 2 gu, `textSize` por nome, cores por papel do tema).

Exemplo de modelo de inserção do Button:

```toml
type = "Button"
label = "Botão"
group = "Básicos"
descricao = "Botão de ação com texto ou ícone; reage ao toque pelo clicked."
doc = "https://ubports.gitlab.io/docs/api-docs/lomiriuserinterfacetoolkit/qml-lomiri-components-button.html"
insert = '''
Button {
    id: ${id}
    text: i18n.tr("${label}")
}
'''
```

As propriedades de cada componente (31, com rótulo, controle, opções e padrão conferidos no Lomiri) estão em [propriedades.md](propriedades.md). Cada propriedade do catálogo diz **em que seção** do painel ela aparece e **com que controle** ([telas.md T3.4](telas.md#t34-propriedades)). Sem `secao`, vai para Avançado; sem `controle`, o painel escolhe pelo `tipo`. As seções Visibilidade, Margens e Posição no pai valem para todo objeto com tela e não precisam ser repetidas em cada arquivo. Peça sem tela (sensor, efeito, áudio…) leva `visual = false` no catálogo, e o painel não mostra essas seções para ela.

```toml
[[propriedades]]
nome = "textSize"
rotulo = "Tamanho"
secao = "Estilo do tema"
controle = "lista"
opcoes = ["Label.XSmall", "Label.Small", "Label.Medium", "Label.Large", "Label.XLarge"]
padrao = "Label.Medium"

[[propriedades]]
nome = "horizontalAlignment"
rotulo = "Alinhamento"
secao = "Texto"
controle = "alinhamento"
opcoes = ["Text.AlignLeft", "Text.AlignHCenter", "Text.AlignRight", "Text.AlignJustify"]
padrao = "Text.AlignLeft"
```

| Campo | Para que serve |
|---|---|
| `nome` | Nome QML exato (`font.weight`, `anchors.margins`) |
| `rotulo` | Texto em português no painel; a busca acha pelos dois |
| `tipo` | `texto` (grava entre aspas), `numero`, `medida` (número vira `units.gu`), `cor`, `bool` ou `nome` (valor da API sem aspas, como `Text.ElideRight`) |
| `secao` | Seção do painel (Estilo do tema, Texto, Botão, Entrada, Layout, Avançado) |
| `controle` | `campo`, `medida` (gu/dp), `cor`, `interruptor`, `lista`, `alinhamento`, `estilo` (I/U/S), `margens`, `posicao`, `intervalo` |
| `opcoes` | Valores da lista ou dos botões, na ordem em que aparecem |
| `padrao` | O valor do componente quando a linha não existe (mostrado em cinza; `↺` volta a ele apagando a linha) |

`descricao` (o que o componente faz, numa frase) e `doc` (a página oficial, do Lomiri ou do Qt) formam a ficha que a Paleta mostra ao passar o mouse (T3.3); um teste exige os dois em todo componente. `busca = ["dropdown", "combo"]` (opcional) são outros nomes pelos quais a busca da Paleta acha o componente.

No topo do arquivo, `import = "import QtMultimedia 5.12"` diz o módulo que o componente pede: ao arrastar da Paleta, a linha entra na página junto com o componente (um passo só no desfazer). Os do toolkit (`Lomiri.Components`, `QtQuick`) não precisam. Use a versão que carrega no 20.04 (Qt 5.12) e no 24.04. Um teste carrega cada componente do catálogo no motor QML de verdade; tipo que não existe falha ali.

**Adicionar um componente é criar um arquivo de catálogo, sem mexer no código do uStudio.** O canvas não precisa de desenho próprio: ele usa o componente real.

---

## 6. Cores e tema

Seguem o [padroes-ut.md §2](padroes-ut.md#2-cores):

- O seletor de cor abre nesta ordem: **cores do app** (painel de Tema), **cores fixas** (Branco, Preto e as do Lomiri), **cores do projeto** em hex e, por último, os **papéis do tema** (`positive`, `background`…), que mudam no claro e no escuro; no fim, hex livre.
- As cores do app ficam num arquivo QML comum do seu app, `qml/Theme.qml`: um `QtObject` singleton (`pragma Singleton`, registrado no `qml/qmldir`) com `property bool escuro` e uma propriedade `color` por cor, que guarda o valor do claro e do escuro (`escuro ? "#FFFFFF" : "#111111"`). O `Main.qml` liga o `escuro` ao tema do app; as páginas de `qml/pages/` importam `".."`. O Designer edita esses arquivos como qualquer outro, sem formato próprio (painel de Tema, telas.md T3.7).
- Tema base Ambiance/SuruDark: `theme.name` no `MainView`, trocado pelo painel Tema ou pelo menu ☀/☾ da barra do canvas (grava no código e o canvas recarrega no tema novo).
- **O canvas mostra a página com o tema do projeto.** O uStudio lê o `theme.name` do `Main.qml` e aplica o mesmo tema na cópia que o canvas carrega (num `StyledItem` com `ThemeSettings`, porque um `MainView` aninhado não funciona ali), com o fundo pelo papel `theme.palette.normal.background`. Assim cabeçalho, campos, letras e fundo saem como no aparelho: tudo escuro no SuruDark, tudo claro no Ambiance, com o contraste garantido pelo toolkit. A interface do próprio uStudio continua escura nos dois casos.
- **Temas personalizados do projeto:** além de Ambiance e SuruDark, o Designer reconhece um tema próprio que esteja dentro do projeto (tema do Lomiri herdando de outro, mais um arquivo de tokens). O seletor de tema da barra superior lista esse tema, e os componentes dele aparecem num grupo próprio da paleta.

---

## 7. Storyboard e funções

Como no FlutterLow, **ninguém desenha as setas**: elas são lidas do código. O `qml-source` procura `pageStack.push(...)`, `pageStack.pop()` e `addPageToNextColumn(...)` nos handlers.

| Função no Designer | Código escrito |
|---|---|
| Navegar para `<Página>` | `pageStack.push(Qt.resolvedUrl("<Pagina>.qml"))` |
| Voltar | `pageStack.pop()` |
| Abrir diálogo / popover | `PopupUtils.open(<componente>)` |
| Abrir URL | `Qt.openUrlExternally("<url>")` |
| JavaScript livre | o texto como digitado |

Handlers escritos à mão aparecem no storyboard **se** contiverem um `push`/`pop` reconhecível. Os outros aparecem no painel de Funções como "código personalizado", editável só no código.

O storyboard aponta páginas que ninguém alcança, páginas sem saída e `push` para arquivo inexistente.

---

## 8. Projeto novo

"Novo projeto" (T2) escreve um projeto clickable comum, que funciona sem o uStudio:

```
meuapp/
├─ clickable.yaml               # builder: pure-qml-cmake
├─ CMakeLists.txt
├─ manifest.json.in             # framework conforme a versão escolhida
├─ meuapp.apparmor
├─ meuapp.desktop.in
├─ assets/logo.svg
├─ qml/
│  ├─ Main.qml                  # MainView + PageStack
│  ├─ Theme.qml                 # cores do app (singleton, claro e escuro)
│  ├─ qmldir                    # registra o Theme como singleton
│  └─ pages/HomePage.qml
└─ .ustudio/                    # só preferências do Designer (pode ir para o .gitignore)
   └─ designer.json             # posições no storyboard, perfil e dispositivo escolhidos
```

A pasta `.ustudio/` **não tem nada que o app precise para compilar ou rodar**. Apagá-la só faz o Designer esquecer a arrumação do storyboard.

---

## 9. Telas

O detalhamento tela por tela está em [telas.md](telas.md#t3-designer) e os fluxos (clique → cor → código; arrastar → inserção) estão em [fluxos.md](fluxos.md).

---

## 10. Critérios de sucesso

- [ ] Abrir um projeto clickable QML existente (escrito à mão) e ver todas as páginas no canvas e no storyboard.
- [ ] Mudar a cor de um botão pelo painel altera **só aquela linha** no arquivo (`git diff` com 1 linha) e preserva os comentários.
- [ ] Arrastar um Button para dentro de uma Column insere o bloco na posição solta, com a indentação dos irmãos, e o `clickable build` continua passando.
- [ ] Salvar o arquivo no VS Code atualiza o canvas em ≤ 1 s.
- [ ] ▶ Rodar roda os arquivos do disco sem nenhuma etapa de geração, e o resultado no emulador é igual ao canvas.
- [ ] Desfazer 20 edições seguidas devolve o arquivo idêntico ao original, byte a byte.
- [ ] Teste de preservação: rodar todas as operações num conjunto de arquivos QML reais (apps da OpenStore com código aberto) não altera nenhum byte fora dos trechos editados.

---

## 11. Questões em aberto

1. **Seleção no canvas real:** a camada de seleção por cima do QML real e o mapeamento por `objectName` instrumentado precisam ser provados no M0.
2. **tree-sitter-qmljs cobre todo o QML que o UT usa?** Validar no M0 com apps reais. O plano B é o parser do próprio Qt (`QQmlJS`) via C++.
3. **Posição livre:** soltar um componente dentro de um `Item` (sem layout) gera `x`/`y` fixos ou `anchors`? A proposta é `anchors` relativos ao irmão mais próximo, mas é a parte mais difícil de acertar.
4. **AdaptivePageLayout** entra no MVP ou no M5? Afeta o Volla Tablet.
5. **Conversor do FlutterLow** (`audiocalc2.json` → páginas QML): vale a pena?
