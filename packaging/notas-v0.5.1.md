## O que mudou / What changed

**0.5.1** — o Mapa entende condições ("se logado, vai para Home; senão, para Erro"),
sabe voltar e trocar de página, e a paleta ganhou mais peças.

### Português

- **Condição na seta do Mapa:** clique na seta de um botão para escolher **Quando**
  (uma variável Sim/Não da página, ou "sempre"), **For** (verdadeiro ou falso),
  **Ir para** e **Senão ir para** (uma página, "voltar" ou nada). A seta mostra
  "se logado" ou "se não logado"; a do "senão" sai pontilhada. Cada mudança é um
  passo do Desfazer.
- **Voltar e trocar de página:** um botão pode só voltar (↩) ou trocar a página
  atual por outra (seta tracejada). Vale também para as ações do cabeçalho.
- **Alça nas ações do cabeçalho e na Área de toque:** dá para ligar uma ação do
  cabeçalho, ou uma área de toque, a uma página arrastando a alça. O × da seta de
  uma ação passa a mudar o destino para "voltar".
- **Variáveis do app:** uma faixa no alto do Mapa guarda variáveis que todas as
  páginas leem e gravam (`AppVars.logado`). Solte a alça de um botão ou Interruptor
  num chip, ou escolha a variável do app em **Quando** na seta ("se logado (app)").
- **Mais peças na paleta:** Retângulo, Área de toque, Repetidor, Carregador e
  Temporizador (grupo Sistema: intervalo, rodando, repetir, disparar ao iniciar).
  O Temporizador novo nasce parado. Mapa (grupo Mídia): centro, zoom e gestos;
  precisa de `qml-module-qtlocation` e, sem ele, a página some do Canvas com o aviso.
- **Peças que já existiam ganharam linhas:** Campo de texto (**Foco ao tocar**,
  **Renderização**), Área de texto (**Renderização** e o sinal de toque em link),
  Diálogo (**Distância até quem abriu**) e Caixa de seleção (sinal de mudança da
  marcação).
- **Repetidor no Canvas:** ele não tem tamanho, então a moldura de seleção cerca os
  itens que ele gerou.
- **Modelo de dados:** quando o modelo de um Repetidor (ou de uma Lista) é um objeto
  como `ListModel { … }`, o painel mostra o tipo em texto fixo; para trocá-lo por um
  número ou nome há **Trocar por valor**, com confirmação, e o Desfazer devolve o
  objeto.

**O que ainda não faz (leia antes de perguntar):**

- **A condição usa variável Sim/Não da própria página ou do app.** Variável de
  outra página não é lida: para "logado" gravado numa página e lido em outra, use
  uma variável do app. Se não há nenhuma Sim/Não, o painel diz para criar uma no **+**.
- **A variável do app não guarda o valor ao fechar o app** (para um login de verdade
  use `Settings` ou o banco local), não dá para renomeá-la pelo uStudio, e o
  uStudio recusa, sem mexer em nada, uma pasta que já tem `AppVars` ou um `qmldir`
  de módulo QML.
- **Condição só no formato do uStudio:** `v` ou `!v`, um `if` e um `else`, cada um
  numa linha. Um `if` escrito à mão (`&&`, `||`, `else if`, ou mais de uma navegação
  no mesmo botão) continua aparecendo como seta, mas **sem a condição**; se você
  tentar mudá-lo pelo Mapa, ele recusa, mostra a linha e não mexe no arquivo.
- **Ação do cabeçalho só com ícone** (`Action { iconName: "add" }`, sem texto nem
  `onTriggered`) está fora do formato do painel de Ações: **nenhuma ação daquele
  cabeçalho** ganha alça no Mapa (o array inteiro fica só no código). Dê texto e
  `onTriggered` às ações para ligá-las.
- **Mais de 3 linhas de variáveis numa página:** o que passar disso fica escondido
  embaixo da página no Mapa (as variáveis continuam no código).
- **"Trocar" é voltar e depois abrir:** o `PageStack` do Lomiri não tem "substituir";
  o uStudio escreve `pageStack.pop(); pageStack.push(...)`.

### English

- **Condition on a Map arrow:** click a button's arrow to pick **When** (a Yes/No
  variable of the page, or "always"), **Is** (true or false), **Go to** and
  **Otherwise go to** (a page, "go back" or nothing). The arrow reads "if logado" or
  "if not logado"; the "otherwise" arrow is dotted. Each change is one Undo step.
- **Go back and replace a page:** a button can just go back (↩) or replace the
  current page with another (dashed arrow). Header actions work too.
- **Handle on header actions and on the Touch area:** link a header action, or a
  touch area, to a page by dragging the handle. The × on an action's arrow now
  changes its destination to "go back".
- **App variables:** a strip at the top of the Map holds variables that every page
  reads and writes (`AppVars.logado`). Drop a button's or Switch's handle on a chip,
  or pick the app variable under **When** on an arrow ("if logado (app)").
- **More pieces in the palette:** Rectangle, Touch area, Repeater, Loader and Timer
  (System group: interval, running, repeat, trigger on start). The new Timer starts
  stopped. Map (Media group): center, zoom and gestures; it needs
  `qml-module-qtlocation` and, without it, the page disappears from the Canvas with a notice.
- **Existing pieces got rows:** Text field (**Focus on press**, **Rendering**),
  Text area (**Rendering** and the link-tap signal), Dialog (**Distance to
  caller**) and Check box (checked-change signal).
- **Repeater on the Canvas:** it has no size, so the selection frame now surrounds
  the items it generated.
- **Data model:** when the model of a Repeater (or a List) is an object like
  `ListModel { … }`, the panel shows the type as fixed text; to swap it for a number
  or a name there is **Replace with a value**, with a confirmation, and Undo brings
  the object back.

**What it does not do yet (read before asking):**

- **The condition uses a Yes/No variable of the page itself or of the app.** A
  variable of another page is not read: for "logado" written on one page and read on
  another, use an app variable. If there is no Yes/No variable, the panel tells you
  to create one with the **+**.
- **An app variable does not keep its value when the app closes** (for a real login
  use `Settings` or the local database), cannot be renamed from uStudio, and uStudio
  refuses, touching nothing, a folder that already has `AppVars` or a QML-module
  `qmldir`.
- **Conditions only in uStudio's format:** `v` or `!v`, one `if` and one `else`,
  each on its own line. A hand-written `if` (`&&`, `||`, `else if`, or more than one
  navigation in the same button) still shows as an arrow, but **without the
  condition**; if you try to change it from the Map, it refuses, shows the line
  and leaves the file alone.
- **A header action with only an icon** (`Action { iconName: "add" }`, no text or
  `onTriggered`) is outside the Actions panel format: **no action of that header**
  gets a handle on the Map (the whole array stays code-only). Give the actions a
  text and an `onTriggered` to link them.
- **More than 3 rows of variables on a page:** whatever goes past that is hidden
  under the page on the Map (the variables stay in the code).
- **"Replace" is go back, then open:** Lomiri's `PageStack` has no "replace";
  uStudio writes `pageStack.pop(); pageStack.push(...)`.
