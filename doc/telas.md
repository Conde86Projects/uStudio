# O app uStudio, tela por tela

> Cada tela tem: para que serve, o desenho, a tabela **Elemento → o que faz → leva para**, e de onde se chega nela.
> O mapa de navegação em forma de fluxograma está em [fluxos.md](fluxos.md#1-mapa-de-navegação-entre-telas).
> Os ids entre crases (`T3`, `T3.4`…) são usados nos fluxogramas e nos testes.

## Índice

| Id | Tela | Tipo |
|---|---|---|
| T0 | [Verificação do ambiente](#t0-verificação-do-ambiente) | tela cheia (primeira execução) |
| T1 | [Início](#t1-início) | tela principal |
| T2 | [Novo projeto](#t2-novo-projeto) | diálogo |
| T3 | [Designer](#t3-designer) | tela principal, com painéis T3.1–T3.11 |
| T4 | [Dispositivos](#t4-dispositivos) | tela principal |
| T4.1 | [Criar dispositivo](#t41-criar-dispositivo) | assistente em 3 passos |
| T5 | [Emulador](#t5-emulador) | painel no Designer ou janela separada |
| T6 | [Console](#t6-console) | painel inferior, presente em T3, T4 e T5 |
| T7 | [Configurações](#t7-configurações) | tela principal |

A barra lateral fixa (ícones à esquerda) leva para **T1 Início · T3 Designer · T3.7 Tema · T4 Dispositivos · T7 Configurações** de qualquer tela. Sem projeto aberto, o ✏ Designer e o ◐ Tema ficam apagados (a dica diz "abra ou crie um projeto primeiro") e sair de Dispositivos volta ao Início. O Console (T6) abre e fecha com `Ctrl+J`.

---

## T0. Verificação do ambiente

**Para que serve:** na primeira execução (e quando algo quebra), mostra o que falta no Linux para o uStudio funcionar. **Não instala nada.** Mostra o comando e o usuário roda.

```
┌───────────────────────────────────────────────────────────┐
│  Preparando o uStudio                                     │
│  ✔ Lomiri UI Toolkit (QML)          5.15 / 1.3            │
│  ✔ QEMU 9.2                                               │
│  ✖ Acesso ao KVM   → seu usuário não está no grupo kvm    │
│      $ sudo usermod -aG kvm $USER        [Copiar]         │
│  ✔ Docker                                                 │
│  ⚠ clickable não encontrado (só para ▶ Rodar)  [Copiar]   │
│  ✔ Espaço em disco: 48 GB livres (precisa 8 GB)           │
│                                                           │
│  [Verificar de novo]          [Continuar mesmo assim]     │
└───────────────────────────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| Linha ✔/✖/⚠ | Resultado de cada item do doctor (a verificação do ambiente) | — |
| `[Copiar]` | Copia o comando que resolve o item | — |
| Verificar de novo | Roda o doctor outra vez, em segundo plano (a janela não trava, mesmo com o Docker lento; cada sonda externa tem teto de 10 s) | T0 (atualizada) |
| Continuar mesmo assim | Aceita itens ⚠; itens ✖ só bloqueiam o que depende deles (sem KVM, o emulador fica desabilitado, mas o Designer funciona) | T1 |

**Chega-se aqui por:** primeira execução · T7 → "Verificar ambiente" · erro de dependência em qualquer tela (link "Ver o que falta").

---

## T1. Início

**Para que serve:** ponto de partida, no estilo da tela inicial dos editores de imagem: criar, abrir e continuar um projeto. O app sempre começa aqui; só abre direto no projeto quando a pasta vem na linha de comando (`ustudio-app ~/uStudio/MeuApp`).

```
┌──┬──────────────────┬──────────────────────────────────────────────┐
│🏠│ uStudio          │ Bem-vindo de volta                           │
│✏ │ [+ Novo projeto] │ Comece um app ou continue de onde parou.     │
│📱│ [▤ Abrir…      ] │                                              │
│  │                  │ Começar com um modelo                        │
│  │ ✔ Verificar      │ [App vazio] [Login] [Lista] [Abas]           │
│  │   ambiente       │                                              │
│  │                  │ Recentes                 [buscar nos recentes]│
│  │                  │ ┌────────┐ ┌────────┐ ┌────────┐             │
│  │                  │ │ ▯ tela │ │ ▯ tela │ │ pasta  │             │
│  │                  │ │MeuApp  │ │Agenda  │ │ não    │             │
│⚙ │                  │ │Inicial·│ │Main ·  │ │encontr.│             │
│  │                  │ │hoje    │ │ontem   │ │remover │             │
└──┴──────────────────┴──────────────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| + Novo projeto | Abre o diálogo de criação por cima do Início (cancelar volta para cá) | T2 |
| Abrir… | Seletor de **pasta** do próprio sistema: o do GTK (Nautilus) no GNOME, MATE e Xfce, via `zenity`; o do KDE (Dolphin), via `kdialog`. Sem nenhum dos dois, um seletor interno do uStudio. Aceita qualquer projeto clickable (com `clickable.yaml`, `clickable.yml` ou o `clickable.json` dos apps mais antigos), inclusive os escritos à mão. O uStudio **respeita a estrutura do app**, sem mover nenhum arquivo: acha a pasta dos QML pela entrada do app (o `.qml` que o `.desktop` abre, como `Exec=qmlscene qml/Main.qml`, ou o arquivo mais raso que abre um `MainView`, como o `app/` e o `src/app/qml/` dos core apps; sem nada disso, `qml/`) e trata como **página** todo `.qml` dessa pasta, em qualquer nível, com `Page` na raiz (ou terminando em `Page`, como `BasePage`), além de tudo o que estiver em `pages/`. Duas páginas com o mesmo nome de arquivo: a mais rasa fica com o nome e a outra aparece com a pasta (`worldclock/AlarmPage.qml`). Página que usa módulo que não está no computador (plugins em C++ do app, `QtQuick.Controls.Suru`) abre com o aviso "Esta página não aparece no canvas". Dois arquivos com o mesmo nome em pastas diferentes (uma cópia em `qml/build/`) não atrapalham: pastas `build*`, `tests`, `po`, `node_modules` e as ocultas (`.git`) ficam de fora, na lista de páginas, na cópia de trabalho do canvas e na conferência de edição externa; pasta ligada por link simbólico entra, sem repetir. Ainda falta: telas sem `Page` na raiz (abas feitas de `Flickable`, por exemplo) e a interface toda dentro do `Main.qml` não aparecem como página | T3 com o projeto |
| Verificar ambiente | Abre a verificação por cima do Início | T0 |
| Modelo (App vazio, Login, Lista, Abas) | Abre o Novo projeto já com o modelo escolhido | T2 |
| Cartão de projeto | Miniatura da página (tirada do canvas ao voltar para o Início, guardada em `~/.cache/ustudio/miniaturas`), nome, página inicial, quando foi mexido e a pasta. Clique abre | T3 |
| ⋯ do cartão | **Abrir**, **Mostrar na pasta** (gerenciador de arquivos do sistema), **Remover da lista** (a pasta fica; a miniatura sai) e **Mover para a lixeira…**, que pede confirmação e manda a pasta inteira para a lixeira do sistema (`gio trash`; dá para restaurar). A lixeira recusa o projeto aberto no Designer e pasta sem `clickable.yaml`; nunca apaga de vez | — |
| Pasta não encontrada | O cartão fica apagado, com **remover da lista** | — |
| Buscar nos recentes | Filtra por nome ou pasta | — |

Os recentes guardam o caminho limpo da pasta (`App/`, `./App` e links viram o mesmo cartão), no máximo 10. Dispositivos e Configurações ficam só na barra lateral, que aparece em todas as telas.

Abrir um recente ou criar um projeto funciona também com o app aberto puro (sem projeto na linha de comando): o primeiro projeto cria a sessão de edição.

**Chega-se aqui por:** abrir o app · barra lateral 🏠.

---

## T2. Novo projeto

**Para que serve:** criar um projeto já com a versão do UT e o aparelho de visualização definidos.

```
┌──────────── Novo projeto ─────────────┐
│ Nome do app      [MeuApp            ] │
│ App ID           [meuapp.seunome    ] │  ← gerado do nome; editável
│ Versão do UT     (•) 24.04 noble      │
│                  ( ) 20.04 focal      │
│ Tema             (•) Ambiance ( ) SuruDark │
│  ┌──────────┐  Ambiance: fundo claro…     │  ← prévia com os componentes
│  │ MeuApp   │  Dá para trocar depois no   │    Lomiri reais no tema
│  │[E-mail  ]│  menu ☀/☾ da barra do canvas│
│  │[ Entrar ]│                             │
│  └──────────┘                             │
│ Começar com      [App vazio|Login|Lista|Abas] │
│ Visualizar em    [Fairphone 5      ▾] │  ← perfis de dispositivos.md
│ Pasta            [~/uStudio/meuapp ] 📁│
│               [Cancelar]  [Criar]     │
└───────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| Começar com | Página inicial do projeto: **App vazio** (em branco), **Login** (e-mail, senha e Entrar), **Lista** (ListView com 3 itens) ou **Abas** (Sections no cabeçalho). Só componentes do Lomiri 1.3; cada modelo é testado montando no Qt de verdade | — |
| App ID | Valida o formato `nome.autor` (minúsculas, sem espaços), como exige o clickable | — |
| Versão do UT | Define os imports e o `framework` escritos no projeto novo; componentes indisponíveis somem da paleta | — |
| Tema | Ambiance (claro) ou SuruDark (escuro), com uma prévia ao lado feita com os componentes Lomiri de verdade (rótulo, campo e botão) no tema escolhido, e a dica de que dá para trocar depois no menu de tema da barra do canvas (T3.6) | — |
| Visualizar em | Aparelho da moldura: o canvas abre o projeto novo já nele; avisa se o aparelho não roda a versão escolhida (ex.: Volla 22 só tem 20.04) | — |
| Pasta | Acompanha o nome do app (`Meu Novo App` vira `~/uStudio/meunovoapp`) até você editar o campo; pasta que já tem arquivos é recusada, nada é sobrescrito | — |
| Criar | `ustudio new`: escreve um projeto clickable comum na pasta + abre | T3 (página inicial selecionada) |
| Cancelar | Fecha | tela anterior |

---

## T3. Designer

**Para que serve:** montar o app. É a tela mais usada.

```
┌────────────────────────────────────────────────────────────────────────────────┐
│ LoginPage.qml ▾  🔍 Buscar (Ctrl+K)  ↶ Desfazer              </> Código  ▶ Rodar │ ← barra superior
├────────────────┬───────────────────────────────────────┬───────────────────────┤
│ ▾ Páginas  T3.1│ Canvas Mapa Teste      ☾ SuruDark ▾   │ ▾ Propriedades   T3.4 │
│ [nova página]+ │ ‾‾‾‾‾‾                                 │ enterButton · Button  │
│ LoginPage ⌂ ×  │        ╭───────────────╮               │ Texto · text          │
│ ▾ Árvore   T3.2│        │ Entrar        │               │ Cor · color           │
│ loginPage · Page        │ [E-mail     ] │               │ ▾ Funções        T3.5 │
│   form · Column│        │ [  Entrar   ]◄┼─ selecionado  │ onClicked → Navegar   │
│     emailField │        │               │               │                       │
│     enterButton│        ╰───────────────╯               │ ▸ Padrões    2  T3.10 │
│ ▾ Paleta   T3.3│  ▯ Fairphone 5 ▾ ↻   T3.6             │                       │
│ [buscar peça…] │                                        │                       │
│ ▾ Básicos      │                                        │                       │
├────────────────┴────────────────────────────────────────┴───────────────────────┤
│ Console T6 (Ctrl+J)                                                              │
│ mensagem da seleção / da última ação                                             │ ← barra inferior
└──────────────────────────────────────────────────────────────────────────────────┘
```

A janela abre com 85% da tela (mínimo 960 × 600) e se adapta ao tamanho:

- **Três colunas com divisórias que se arrastam.** À esquerda, o que se usa para montar, **um painel por vez**: os três ícones abaixo do trilho (❏ Páginas, ☰ Árvore, ✚ Componentes) trocam o painel, e o último escolhido volta na próxima abertura (`painel_esquerdo` nas Configurações); no centro, o canvas; à direita, o que se ajusta no objeto selecionado (Propriedades, Funções, Código e Padrões). Cada coluna rola sozinha quando o conteúdo não cabe. As laterais têm largura fixa (260 e 340 px de padrão), que não estica com o monitor: só o canvas cresce. A largura que você deixar ao arrastar a divisória fica guardada nas Configurações (`largura_esquerda`, `largura_direita`).
- **Seções que dobram** (▾ aberta, ▸ dobrada). Tema e Padrões começam dobradas; Padrões mostra no título quantos avisos tem.
- **Código opcional** (T3.8): abre ao lado do canvas pelo `</> Código`, com divisória própria.
- **Acabamento plano**: botões de texto com realce ao passar o mouse, linhas finas entre as seções, fundo escuro. A interface do uStudio é sempre escura; o tema do app aparece só dentro do canvas (T3.6).

### Barra superior

| Elemento | O que faz | Leva para |
|---|---|---|
| LoginPage.qml ▾ | Mostra a página aberta. O menu leva a + Novo projeto, Dispositivos, Emulador, Console (Ctrl+J) e Configurações. **Não existe "Salvar" nem "Exportar"**: cada edição já está gravada no seu arquivo | T2, T4, T5, T6, T7 |
| 🔍 Buscar (Ctrl+K) | Busca global (T3.9) | elemento, página ou cor encontrada |
| ↶ Desfazer | Desfaz a última edição, em qualquer arquivo; o que estiver digitado em Propriedades é gravado antes | — |
| </> Código | Abre e fecha o painel do código real ao lado do canvas (T3.8) | T3.8 |
| ▶ Rodar | Compila os arquivos do disco, instala e abre no dispositivo selecionado | T5 + T6 (veja o [fluxo ▶ Rodar](fluxos.md#2--rodar-do-designer-ao-emulador)) |
| ▣ Empacotar | Gera o `.click` (`clickable build`) no fundo, com o progresso no Console. Enquanto roda, o botão vira **● Empacotando**; clicar nele de novo para o empacotamento | T6 |
| UT 20.04 ▾ | Versão do Ubuntu Touch do projeto: troca o `framework` no `manifest.json` (`24.04 noble` ou `20.04 focal`) | — |

O tema do app fica no menu ☀/☾ da barra do canvas (T3.7).

### T3.1 Páginas

| Elemento | O que faz | Leva para |
|---|---|---|
| Páginas · Componentes | Abas: a lista de páginas (as do app, em qualquer pasta) ou a de componentes (`qml/components`) | — |
| Nome da página | Abre a página no canvas; a aberta aparece em laranja | T3.6 |
| ⌂ | A página inicial tem o ⌂ em laranja (dica "Página inicial"); nas outras, o ⌂ a marca como inicial. A inicial é a primeira página do app e a que o Designer abre primeiro: marcar grava no `.ustudio/designer.json` e troca o `pageStack.push(Qt.resolvedUrl("pages/…"))` do `Main.qml` (só o nome do arquivo). Sem marca, vale a primeira da lista. `Main.qml` sem essa linha fica como está | — |
| [nova página] + | Cria página com nome válido de arquivo QML (`NovaPage`) | T3.6 com a página nova |
| ⧉ | Duplica a página como `NomeCopia.qml` (depois `NomeCopia2.qml`…), com o mesmo texto, e abre a cópia | T3.6 com a cópia |
| × | Manda a página para a lixeira do sistema (`gio trash`; dá para restaurar; num disco sem lixeira apaga de vez). Não apaga a última. Se outra página abre esta (`pageStack.push(… "Nome.qml")`), o primeiro × só avisa quem abre e o × fica laranja; o segundo apaga. Apagar a página que o app abre primeiro faz o `Main.qml` abrir a inicial | — |
| ✎ | Renomeia a página: o nome vira campo, Enter confirma, ✎ de novo cancela; cada `pageStack.push` para ela é atualizado, inclusive o do `Main.qml` | — |

**Aba Componentes.** Um componente é uma peça sua, montada uma vez e usada em várias páginas (um cartão com foto e nome, um rodapé igual em todas as telas); mudar o componente muda todas as páginas que o usam. No alto da aba, uma linha de ajuda lembra isso. A aba lista os `qml/components/*.qml`. O nome abre o componente no canvas, para editar como uma página (o aberto aparece em laranja). [novo componente] + cria `qml/components/Nome.qml` com um `Item` (`id` a partir do nome, 30 × 8 gu) e o abre. ✎ renomeia: o nome vira campo, Enter confirma, e cada uso (`Cartao {` nas páginas e nos outros componentes) passa ao nome novo; ✎ de novo cancela. ⧉ duplica como `NomeCopia.qml` (depois `NomeCopia2.qml`…) e abre a cópia. × manda o componente para a lixeira do sistema (como a página); se alguma página ou outro componente o usa (`Nome { … }`), o primeiro × só avisa onde e o segundo apaga. Apagar o componente aberto leva o canvas à página inicial. Página e componente não podem ter o mesmo nome (o canvas identifica as peças pelo nome do arquivo).

Para usar o componente numa página, arraste-o da Paleta › **Meus componentes** (T3.3).

Na página, a instância do componente é uma peça só: as etiquetas mostram só o nome dela (não as peças de dentro) e clicar em qualquer parte de dentro seleciona a instância, inclusive o que ela desenha para fora do próprio retângulo (a moldura cerca esse conteúdo também, e o clique não cai mais no componente que está por baixo; peças com `z` maior ficam por cima; itens de uma lista rolados para fora dela não roubam o clique da peça de baixo; o Repetidor, que não tem tamanho, ganha a moldura em volta dos itens que gerou) (as peças internas só se editam abrindo o componente, pelo nome na aba, por ↑ Pai até a raiz ou por duplo clique na instância).

### T3.2 Árvore

| Elemento | O que faz | Leva para |
|---|---|---|
| Linha `id · Tipo` | Seleciona o elemento; mostra **o id que está no código** e o tipo Lomiri, recuada pelo nível. Objetos sem id aparecem como `Tipo (sem id)`; o selecionado fica destacado | T3.4 |
| ▾ / ▸ | À direita de quem tem filhos: recolhe (▸) ou mostra (▾) o que está dentro. Só muda a Árvore, não o arquivo; guardado pelo `id` no `.ustudio/designer.json`, por página (fechar e reabrir o app mantém; componente sem `id` volta aberto quando a estrutura da página muda). Selecionar no canvas um componente escondido abre os pais dele | — |
| Arrastar linha | Muda o componente de lugar no arquivo. Soltar na metade de cima de uma linha põe **antes** dela; na metade de baixo, **depois** (linha laranja); no meio de um contêiner (Column, Row, ColumnLayout, RowLayout, a mesma regra do canvas), **dentro**, no fim (moldura laranja). Antes/depois só vale entre irmãos de um contêiner (não ao lado do cabeçalho, na Page); na borda de um contêiner, vira dentro. Não solta dentro dele mesmo. Um passo do Desfazer | — |
| Botão direito | Seleciona e abre o **menu do componente**, o mesmo do canvas (T3.6): Excluir (Delete), Ver no código, Duplicar, Envolver em Coluna/Linha/Item, Copiar id, Copiar QML, Desfazer, Refazer e ↑ Pai | T3.8 em "Ver no código" |

### T3.3 Paleta

| Elemento | O que faz | Leva para |
|---|---|---|
| buscar peça… | Filtra por nome em português, tipo QML ou outro nome comum do catálogo ("botão", "Button"; "dropdown", "combo" e "select" acham a **Lista suspensa**, o `OptionSelector`); com texto, mostra as peças de todos os grupos | — |
| Grupos | Os `group` do catálogo, cada um dobra (▾/▸); Básicos começa aberto. Hoje: Básicos, Entrada, Estrutura, Layout, Listas, Feedback, Mídia, Sensores, Conectividade e Sistema ([designer.md §5](designer.md#5-catálogo-de-componentes-mvp)), e por último **Meus componentes**, com os componentes do projeto (aba Componentes, T3.1); criar ou apagar um componente atualiza o grupo na hora | — |
| Meus componentes | Arrastar um deles para a página insere `Cartao { id: cartao }` e, se a página ainda não tem, a linha `import "../components"`, num passo só do Desfazer. Dentro de outro componente não precisa do import (mesma pasta); dentro dele mesmo recusa ("Cartao não entra dentro de si mesmo"). O painel Propriedades mostra a seção Propriedades do Cartao (cada `property` da raiz do componente) além das comuns (visível, margens, posição) | T3.4 com a instância |
| Item | Arrastar para o canvas: o bloco do catálogo (`Button { id: button1 … }`) é **inserido no seu `.qml`** dentro do contêiner e na posição em que você soltou, com a indentação dos irmãos. Peças com lugar certo recusam em português: Cabeçalho só em Página, Seções só em Cabeçalho, Borda inferior só em Página, Diálogo e Balão fora de Column/Row/Grid/Flow (vale também ao arrastar na Árvore) | T3.4 com o novo elemento |
| Passar o mouse | Depois de meio segundo, a **ficha** ao lado da paleta: rótulo e tipo, o que o componente faz, as quatro primeiras propriedades e "Documentação oficial ↗" (Lomiri ou Qt, aberto no navegador). Fica aberta enquanto o mouse está na peça ou nela; começar a arrastar fecha. Texto e link vêm do catálogo (`descricao` e `doc` de cada `catalog/<Tipo>.toml`) | navegador |

### T3.4 Propriedades

O painel de ajuste do objeto selecionado. Ele se monta pelo **tipo** do objeto (vindo do catálogo): um rótulo mostra as seções de texto, um botão as de botão, uma coluna as de layout. Cada controle grava **uma linha do seu `.qml`**, e o que não tem controle continua acessível em "+ propriedade".

```
┌ T Rótulo ─────────────────────────────────────────┐
│ [ tituloLabel                     ]  </>   ⋯      │ ← id (renomear, fluxo 8)
│ ┌──────────────┬───────────┬──────────┐           │
│ │ Propriedades │ Funções   │ Código   │           │ ← abas
│ └──────────────┴───────────┴──────────┘           │
│ 🔍 buscar propriedade…                             │
├───────────────────────────────────────────────────┤
│ ▾ Estilo do tema                                   │
│   [ Grande (Large)                 ▾ ]  ≈ 2,5 gu  │
│ ▾ Texto                                            │
│   Texto {}  [ AudioCalc.                       ]  │
│   Cor {}    [■ Texto do tema    ▾]   ●  ↺         │ ← ● alterado, ↺ padrão
│   Peso      [ Normal ▾ ]    Estilo  [I] [U] [S]   │
│   Alinhamento [⫷][≡][⫸][☰]  Máx. linhas [   ]    │
│   Corte     [ … no fim ▾ ]  Quebra [ Palavra ▾ ]  │
│ ▾ Visibilidade                                     │
│   Visível {}  (●──)    Só em  [▯ celular][▭ tablet]│
│   Opacidade  ──────────────●  [ 1,0 ]             │
│ ▾ Margens                                          │
│   ┌──── 2 gu ────┐                                │
│   2 gu   objeto  2 gu                             │
│   └──── 0 gu ────┘   [▣ iguais] [▢ separadas]     │
│ ▾ Posição no pai                                   │
│   [↖][↑][↗]                                       │
│   [←][•][→]      Preencher largura  (──●)         │
│   [↙][↓][↘]                                       │
│ ▸ Avançado   + propriedade (qualquer QML)         │
└───────────────────────────────────────────────────┘
```

**Cabeçalho e navegação**

| Elemento | O que faz | Leva para |
|---|---|---|
| Ícone e tipo (`T Rótulo`) | O tipo do objeto, com o rótulo em português do catálogo | — |
| Campo do id | O `id` do objeto. Trocar aqui renomeia o `id` e as referências a ele no mesmo arquivo | [fluxo 8](fluxos.md#8-renomear-um-id-com-segurança) |
| `</>` | Abre o código já rolado na linha do objeto | T3.8 |
| Abas | **Propriedades** (este painel), **Funções** (T3.5, os sinais e o que fazem), **Código** (o bloco QML só deste objeto, editável) | T3.5 / T3.8 |
| buscar propriedade… | Filtra as seções pelo rótulo em português ou pelo nome QML (`cor`, `color`, `margem`, `anchors`); com texto, mostra só as linhas que batem, de todas as seções | — |

Excluir, Duplicar, Envolver e Copiar ficam no menu do botão direito (T3.6).

**Seções.** Cada seção dobra (▾/▸) e lembra o estado por tipo. A lista completa, componente por componente, está em [propriedades.md](propriedades.md); a tabela abaixo é o resumo. A ordem é sempre a mesma: o estilo do tema primeiro, as propriedades próprias do tipo, depois as que todo objeto tem.

| Seção | Aparece em | Propriedades (rótulo → QML) |
|---|---|---|
| Estilo do tema | Label, Button, TextField, TextArea, Switch, CheckBox, Slider, ProgressBar e as outras peças do Lomiri com estilo | Tamanho por nome → `textSize: Label.Large` (o jeito recomendado, [padroes-ut.md §5](padroes-ut.md); número em px só em Avançado, com aviso). Cores: do texto → `color`, da seleção, do texto selecionado; as do estilo do Lomiri pelo `StyleHints { … }` (fundo do campo, borda, erro, fundos do interruptor e da caixa, trilho e barra). No Campo e na Área de texto, Cor do texto de ajuda → `theme: ThemeSettings { palette: … }`. Tema deste componente → `theme: ThemeSettings { name: … }` (claro ou escuro só na peça) |
| Texto | Label, Button, TextField, TextArea | Texto → `text` (mantém o `i18n.tr`), Cor → `color`, Peso → `font.weight`, Estilo → `font.italic` / `font.underline` / `font.strikeout`, Alinhamento → `horizontalAlignment`, Máx. linhas → `maximumLineCount`, Corte → `elide`, Quebra → `wrapMode`, Altura da linha → `lineHeight`, Espaço entre letras → `font.letterSpacing` |
| Botão | Button | Cor do botão → `color`, Ícone → `iconName`, Ativo → `enabled` |
| Entrada | TextField, TextArea | Texto de ajuda → `placeholderText` (fica na seção Texto), Senha → `echoMode`, Só leitura → `readOnly`, Teclado → `inputMethodHints` |
| Layout | Column, Row, Grid | Espaço entre filhos → `spacing`, Margens internas → `padding` / `topPadding`… |
| Propriedades do Cartao | instância de componente do projeto | Uma linha por `property` da raiz do componente (`string` → texto, `color` → cor, `bool` → interruptor, `int`/`real` → número; com ou sem valor padrão; `alias` para texto, cor ou liga/desliga de uma peça de dentro segue o destino), com rótulo legível (`corFundo` → "Cor fundo"); grava na instância, o ↺ volta ao padrão do componente. `var` e alias para uma peça inteira não aparecem |
| Visibilidade | todos | Visível → `visible`, Só em → expressão de largura (abaixo), Opacidade → `opacity` |
| Margens | todos | Com âncoras: `anchors.margins` (iguais) ou `anchors.leftMargin`… (separadas); dentro de Column/Row, mostra e edita o `padding` do pai e avisa que a margem é do contêiner |
| Posição no pai | todos | Grade 3×3 → âncoras (`anchors.left`, `anchors.horizontalCenter`…); "Preencher largura" → `anchors.left` + `anchors.right` (ou `width: parent.width` dentro de Column); "Preencher altura" → `anchors.top` + `anchors.bottom` (os dois juntos viram `anchors.fill: parent`, o que faz uma Coluna vazia encher a página). Dentro de Coluna ou Linha flexível a grade some ("O contêiner posiciona este objeto.") e entram **Expandir na largura/altura** e **Alinhar** na seção Layout. Com `anchors { … }` em bloco, Margens e Posição leem e gravam dentro do bloco. Na página raiz, Margens, Posição e tamanho só aparecem se já gravados (o PageStack posiciona a página) |
| Avançado | todos | + propriedade (qualquer nome e valor QML), `objectName`, `z`, `clip`, tamanho em px |
| Fonte do projeto | Rótulo, Botão, Campo, Área de texto, Text | Escolhe uma fonte `.ttf` ou `.otf` da pasta `assets/`: o uStudio carrega a fonte na página (`FontLoader`, uma vez só) e grava `font.family: <id>.name` na peça. Sem fonte na pasta, explica onde pôr |
| Estados | todos (com `id`; começa dobrada) | **Criar estado**: nome (ex.: `aberto`), a propriedade que muda (Opacidade, Visível, Ativo, Escala, Rotação, Posição X/Y, Largura, Altura) e o valor; grava `states: [ State { … PropertyChanges … } ]` na peça. **Animar a troca**: duração Rápida, Média ou Lenta do Lomiri (`LomiriAnimation.*Duration`, curva padrão) em `transitions`; Visível e Ativo trocam sem animação. Quem troca o estado é uma Função (Ações: Estado). Sem `id`, pede um |
| Dados | Lista (`ListView`); Rótulo, Text, Campo, Área de texto, Caixa de opção, Interruptor, Controle deslizante; Botão; Barra de progresso; gestos e sensores | **Escutar (leituras no Console)** (Área multitoque, Área de pinça e os sensores de proximidade, luz, orientação, magnetômetro, bússola e giroscópio): grava o manipulador que escreve cada leitura no Console do app. **Leituras de um sensor** (Rótulo, Text, Campo, Barra de progresso, Controle deslizante ou Botão com `id`, numa página com `PositionSource` ou `Accelerometer` de `id`): escreva uma propriedade da peça para cada campo do sensor (GPS: latitude, longitude; acelerômetro: x, y, z), separadas por vírgula, e clique **Ligar `<id>`**; a cada leitura o app copia os valores para essas propriedades. **Ao clicar, enviar o texto de um campo quando houver conexão** (Botão com `id`): escolha o campo de texto da página e o endereço que recebe o POST, e clique Ligar. O clique guarda o texto numa caixa de saída no celular e tenta enviar; o que não foi confirmado (HTTP 200) fica guardado e vai quando a página abrir de novo. O canvas precisa do módulo `QtQuick.LocalStorage` no computador (sem ele, explica como instalar; no aparelho funciona). **Buscar da internet ao abrir a página** (Rótulo, Text, Campo, Área de texto e Lista): digite o endereço `https://…` e clique Buscar; ao abrir a página, o app faz um GET e põe a resposta no `text` (como texto) ou no `model` da Lista (como JSON). Endereço sem `http(s)://` recusa; a Lista precisa ter `model`. Na Lista, **Itens da lista vêm de** escolhe um `.json` ou `.xml` da pasta `assets/` do projeto: o uStudio monta o `model` e um rótulo por campo no `delegate` (sem arquivo, explica onde pôr). Nos outros, **Lembrar … ao reabrir o app** guarda o valor (o texto, se está marcado, o valor) no banco local do celular com o nome da chave sugerido (`emailField_text`) e restaura ao abrir; se a propriedade ainda não está no arquivo, grava o padrão antes. Fica no fim do painel |

**Cores do Campo e da Área de texto.** No canvas, o campo não tem texto digitado: o que aparece é o **Texto de ajuda** ("E-mail"). Por isso a Cor do texto pinta também o texto de ajuda, enquanto ele não tem cor própria: fundo Branco + Cor do texto Preto mostra o "E-mail" preto, no claro e no escuro. Com Texto e Texto de ajuda vazios, o campo não tem letra nenhuma para mostrar, e nenhuma cor de texto aparece.

**Controles por tipo de valor**

| Valor | Controle | Exemplo gravado |
|---|---|---|
| Texto | Campo; mantém `i18n.tr("…")` se já existir | `text: i18n.tr("AudioCalc.")` |
| Número com medida | Campo com unidade gu/dp | `spacing: units.gu(2)` |
| Cor | **Cores do app** (painel de Tema, T3.7) primeiro, com a amostra do tema atual e o mesmo nome nos dois temas (`Theme.textoPrincipal`). Depois, em três grupos: **Cores fixas**, iguais no claro e no escuro: Branco e Preto (hex, o Lomiri não tem os dois fixos) e as cores do Lomiri com nome que diz a cor (Azul, Azul claro, Quase preto, Cinza escuro…). Depois as **cores do projeto** (`Theme.qml`), também fixas. Por último, **Do tema (muda no claro e no escuro)**: papéis como Fundo e Texto do tema, que o tema decide; a amostra sai do tema do projeto. No fim, "Outra cor (hex)…" | `color: "#ffffff"`, `color: LomiriColors.blue`, `color: theme.palette.normal.background` |
| Sim/não | Interruptor (aplica na hora) | `visible: false` |
| Nome oficial | Lista com os nomes da API | `elide: Text.ElideRight` |
| Alinhamento | Botões com ícone | `horizontalAlignment: Text.AlignHCenter` |
| Margens | Caixa com os quatro lados, iguais ou separadas | `anchors.margins: units.gu(2)` |
| Posição | Grade 3×3 | `anchors.centerIn: parent` |
| Intervalo | Barra + campo, na faixa do próprio objeto (Opacidade de 0 a 1; Controle deslizante do mínimo ao máximo dele) | `opacity: 0.6` |
| Arquivo | Campo + "Importar e vincular": arquivo de fora vai para `assets/`, o QML grava o caminho relativo e um arquivo que não existe é recusado. Na Imagem, no Vídeo, no Áudio e nos ícones do Botão, do Botão combinado, do Ícone e da Borda inferior | `iconSource: "../../assets/seta.svg"` |
| Ações do cabeçalho | Uma linha por ação: ícone, texto, destino (← Voltar ou uma página) e ×; "+ Ação" | `trailingActionBar.actions: [Action { iconName: "info"; text: i18n.tr("Sobre"); onTriggered: { pageStack.push(…) } }]` |
| Opções da lista suspensa | Uma linha por opção (Enter grava; com salvar automático, a pausa também), × para tirar (a última não sai) e "+ Opção" | `model: ["São Paulo", "Rio"]` no `OptionSelector` |
| Dados da lista | Os campos de cada item (nome e tipo: texto, número, sim/não), "+ Campo" e "Gerar 3 itens de exemplo" | `model: ListModel { ListElement { nome: "Exemplo 1"; idade: 1 } … }` |
| Objeto | Nota "Objeto: monte no código" e "Editar no código" (delegado, cabeçalho da lista…) | — |

**Estado de cada linha**

| Sinal | Significa | Ação |
|---|---|---|
| `●` ao lado do rótulo | A propriedade **está escrita no arquivo** (os sem ponto mostram o padrão do componente, em cinza) | — |
| `↺` | Volta ao padrão: **apaga a linha** do arquivo | — |
| Campo apagado | Apagar o valor de um campo (texto, número, medida, arquivo, um lado das margens ou do recuo) e confirmar com Enter ou parar de digitar faz o mesmo que o `↺`: a linha sai do arquivo e vale o padrão | — |
| `{}` | Vincular: troca o valor fixo por uma expressão (outra propriedade, `emailField.text`, condição) | Expressão: mostrada somente leitura, com "Editar no código" ou "Substituir por valor fixo" ([designer.md §2.3](designer.md#23-valores-que-o-painel-entende-e-valores-que-ele-só-mostra)) |
| Modelo-objeto | `model: ListModel { … }` (Repetidor, ou ListView sem esquema simples) mostra o tipo como texto fixo, sem campo e sem `↺`; **Trocar por valor** pede confirmação e só então libera o campo. O Desfazer devolve o objeto | — |
| ⚠ | O Verificador tem aviso para essa linha (px em fonte, cor fixa onde há papel do tema) | T3.10 |

**Gravar.** Campo de texto ou número grava sozinho: 1 s depois de parar de digitar, no Enter, ao trocar a seleção e antes do Desfazer. Interruptor, lista e botões gravam na hora. Com "Salvar automático" desligado (T7), a pausa não grava: vale o Enter, sair do campo, trocar a seleção e o Desfazer. Gravações seguidas da mesma propriedade são **um passo só** do desfazer. Sem nada selecionado, o painel diz "Selecione um objeto no canvas ou na árvore".

**Só em celular / tablet.** O Ubuntu Touch não tem "tipo de aparelho"; tem largura (convergência, [padroes-ut.md §4](padroes-ut.md)). "Só em celular" grava `visible: <raiz>.width < units.gu(80)`, e "Só em tablet", o contrário; marcar os dois apaga a linha.

**O que o painel não oferece (e por quê).** Sombra, gradiente e fonte própria não existem no visual Suru (plano, fonte Ubuntu); quem precisar usa "+ propriedade" ou o código, e o Verificador avisa. "Selecionável" não existe no `Label`: o painel sugere trocar por `TextArea` somente leitura.

### T3.5 Funções

| Elemento | O que faz | Leva para |
|---|---|---|
| Sinal (`onClicked`, `onTextChanged`…) | Lista os sinais do tipo, vindos do catálogo | — |
| Ao `<sinal>`… | Cria o handler do sinal, para completar no código; se o sinal traz dados (sensores, toque multiponto), já nasce lendo cada um (`console.log(point.x, point.y)`) | — |
| Navegar: → `<Página>` / ↩ Voltar | `pageStack.push(Qt.resolvedUrl("…"))` ou `pageStack.pop()`; cria a seta no Storyboard | T3.6 Storyboard mostra a seta |
| Ações: ▢ Abrir `<diálogo>` | Um botão por `Dialog`/`Popover` da página com `id`; grava `<id>.open()` | — |
| Ações: mídia | Com `Audio`/`Video` de `id` na página, a peça clicável ganha **▶ Tocar**, **❚❚ Pausar** e **■ Parar** `<id>`; grava `<id>.play()` (ou `pause()`/`stop()`) no `onClicked` | — |
| Ações: foto | Com `Camera` de `id` na página: **◉ Foto com `<id>`** grava `<id>.imageCapture.capture()` no `onClicked`; a foto vai para `assets/<id>.jpg` | — |
| Ações: vibrar | Com `HapticsEffect`/`ThemeEffect` de `id`: **≋ Vibrar com `<id>`** grava `<id>.play()` no `onClicked` (e o `import QtFeedback`) | — |
| Ações: Bluetooth | Com `BluetoothDiscoveryModel` de `id`: **ᛒ Buscar aparelhos com `<id>`** liga a busca no clique e anota nome e endereço de cada aparelho achado | — |
| Ações: URL | `Qt.openUrlExternally("…")`; aceita `http://`, `https://`, `mailto:` e `tel:` | — |
| Ações: Estado | `<raiz>.state = "…"` na raiz da página (que precisa de `id`) | — |
| Ações: JavaScript | O código como veio, conferido antes de gravar (erro de sintaxe recusa) | — |
| Ordem | As ações vão para o handler do primeiro sinal do tipo (o mesmo do Navegar), uma linha por ação, na ordem em que foram criadas; repetir a mesma não duplica. Cada ação é um passo do Desfazer | — |

### T3.6 Área central: Canvas, Storyboard e Modo Teste

| Aba | O que mostra | Interações | Leva para |
|---|---|---|---|
| **Canvas** | A página atual **renderizada com os componentes Lomiri reais e com o tema do projeto** (o `theme.name` do `Main.qml`: SuruDark escuro, Ambiance claro, com cabeçalho, campos, letras e fundo pelos papéis do tema), dentro da moldura do aparelho | Clique seleciona (camada de seleção por cima); arrastar move ou reordena; soltar da paleta adiciona; contêiner vazio (Column, Row, Grid, Flow e as versões flexíveis) mostra uma caixa **"solte aqui"** só no canvas (a caixa não vai para o arquivo; clicar nela seleciona o contêiner); etiqueta `id · Tipo` ao passar o mouse (com "Mostrar etiquetas" em T7, todas ficam à vista; pai e primeiro filho no mesmo canto viram uma etiqueta só, `form · Column › emailField · TextField`); **botão direito** seleciona e abre o menu do componente; **Delete** exclui o selecionado | T3.4 |
| **Storyboard** | Todas as páginas em miniatura, cada uma numa moldura de aparelho (cantos arredondados, como no Figma) com o nome solto em cima e o rodapé (itens, variáveis) fora dela; a inicial tem a moldura laranja; com setas. **Zoom:** Ctrl + roda do mouse aproxima ou afasta em volta do cursor (25% a 200%), a pinça faz o mesmo no toque e os botões − e + do canto mudam o zoom; clicar no número volta a 100%. A roda sem Ctrl rola o mapa. Com zoom, tudo escala junto (setas, caixas e menus); com calculadas das funções; alertas de página inalcançável, sem saída ou destino quebrado (páginas com o mesmo nome em pastas diferentes são separadas pelo caminho do `push`, a partir da pasta de quem o escreve; página existente pode ter `_` e `-` no nome, e só o nome de uma página nova precisa ser de tipo QML; `push` e `pop` em linha de comentário ou `lista.pop()` de JavaScript não contam; os avisos leem o arquivo inteiro: um `push` dentro de `actions: [ Action { … } ]` ou de uma função conta, mesmo sem virar seta; o que o arquivo de entrada do app (como o `Main.qml`) e os componentes que não são página empilham ou montam pelo tipo (`MainPage { }`) conta como caminho; página que entra por `push` tem a seta de voltar do cabeçalho e não é "sem saída"; sem inicial marcada, a inicial é a página que a entrada monta e empilha pelo id (`push(mainPage)`), senão a primeira que ela empilha, e nenhuma quando a primeira tela mora dentro do `Main.qml` (`Page {` ou `QC.Page {`)). Cada botão (Button, ListItem, ComboButton) da miniatura tem uma **alça** ● na borda direita (cheia quando o botão já navega) | Arrastar pelo título move; clicar na miniatura abre a página; clicar no botão da seta seleciona o botão que navega; **puxar a alça até outra página** liga os dois (escreve `onClicked: pageStack.push(Qt.resolvedUrl("Destino.qml"))` (com o caminho relativo quando o destino mora em outra pasta: `"../ui/Destino.qml"`; o Mapa lê as setas pelo nome do arquivo, com ou sem pasta) e troca o destino se já havia um); **soltar a alça no vazio** abre um menu: "Nova página aqui" (cria `NovaPagina.qml`, ou `NovaPagina2.qml`… e liga, sem trocar a página aberta), "Diálogo aqui" (põe um `Dialog` oculto na raiz da página, com o import dele, e o `onClicked` do botão ganha `dialog1.open()`), "Alerta aqui" (o mesmo `Dialog`, já com `text: i18n.tr("Mensagem")` e um botão OK que o fecha com `dialog1.close()`; o botão de origem o abre; são 3 passos do Desfazer) e "Folha inferior aqui" (põe um `BottomEdge` e o botão ganha `bottomedge1.commit()`; cada Diálogo e Folha da página aparece no nó como um chip tracejado (`▭ dialog1 ← enterButton`), calculado do código (`dialog1.open()`); **clicar no chip** abre o Canvas com o diálogo **aberto e desenhado** (caixa sobre fundo escurecido, com título, mensagem e as peças de dentro, que se selecionam e se editam no painel de Propriedades); a moldura de seleção cerca a caixa do diálogo e dá para **soltar uma peça da paleta dentro dele** (a linha laranja mostra onde ela entra, entre o texto e os botões ou depois deles); o diálogo aberto tem o tamanho do Lomiri (caixa de 38 gu, 4 gu de margem, 2 gu entre as peças, peças esticadas na largura) e **o título e o subtítulo são peças `Label`** que se arrastam, se editam e se reordenam como as outras (o `Dialog` novo já traz um título; um diálogo vazio mostra "solte aqui"); para botões lado a lado, solte uma **Linha flexível** no diálogo e use **Alinhar os filhos** (Esquerda, Centro, Direita ou Espaçados, um em cada ponta); a prévia existe só na cópia de staging (o `.qml` do projeto não muda) e some ao sair do Canvas. Como o diálogo é um popup escondido (fora da miniatura), os botões de dentro dele aparecem como mini-chips ao lado do chip, cada um com a **própria alça ●**: puxe até uma página (navega) ou solte num chip de variável (alterna, soma…), igual aos botões da página; só em página com `Page` na raiz); o **×** ao lado do rótulo da seta tira a navegação do código. **Variáveis da página:** a faixa de baixo de cada página lista as `property bool/int/real/string` da raiz como chips (`logado · bool`); o **+** cria uma (nome e tipo, escolhido numa lista que abre ao clicar: bool, int, real ou string; o uStudio recusa nome com maiúscula, palavra do QML ou propriedade que a página já tem). **Clicar no chip** lista os botões da página ("Ao tocar em enterButton…"); escolher um mostra as ações do tipo, sem precisar arrastar. Os tipos aparecem como Sim/Não, Número inteiro, Número com vírgula e Texto (no código continuam bool, int, real e string). **Botão direito** no chip ou na seta oferece Remover. O **×** do chip tira a variável da página (recusa e diz a linha se o código ainda a usa; Desfazer volta), e o Mapa tem os botões **↶ Desfazer** e **↷ Refazer** no canto de cima. **Soltar a alça de um botão num chip** oferece as ações do tipo — bool: Alternar, Definir como verdadeiro, Definir como falso; int e real: Somar 1, Subtrair 1, Zerar; string: Limpar — e escreve a linha no `onClicked` (`logado = !logado`); **soltar um Interruptor ou Caixa de opção** num chip bool amarra o valor nos dois sentidos (`checked: logado` e `onCheckedChanged: logado = checked`). A peça e a variável têm que ser da mesma página (a variável do app vale para peça de qualquer página). Cada gesto é um passo do Desfazer e avisa a linha que escreveu. O uStudio só reescreve a navegação no formato que ele mesmo escreve (uma linha `pageStack.push(…)` no handler); um `push` dentro de `if` ou função continua no mapa, mas recusa a edição ("escrita à mão: edite no código") As páginas novas quebram em linhas pela largura da janela; o mapa tem barras de rolagem e, quando só dá para rolar de lado, a roda anda na horizontal (Shift também). Os botões (zoom, desfazer, refazer) ficam numa faixa própria, sem cobrir o nome das páginas. Clicar no vazio fecha a caixa "Nova variável". **Alças de navegação:** além dos botões (Botão, Item de lista, Botão combinado, Interruptor, Caixa de opção), a **Área de toque** (`MouseArea`) ganha a alça e escreve o `onClicked`. As **ações do cabeçalho** (`trailingActionBar.actions` e `leadingActionBar.actions`) ganham uma alça embaixo do botão de cada uma, e puxá-la até uma página troca o destino da ação para `pageStack.push(Qt.resolvedUrl("Destino.qml"))` (a seta aparece com o rótulo "Texto · onTriggered"). Isso só vale quando o array está exatamente no formato que o painel (Ações) escreve; ação escrita à mão (outras propriedades, outro código) não ganha alça e só se edita no código. A ação de voltar não tem seta; o × da seta de uma ação é recusado ("a ação do cabeçalho sempre navega"), e Diálogo, Folha e variável não valem para ação. O botão que cai no menu "…" do cabeçalho não aparece e fica sem alça. **Voltar e trocar:** além de empilhar (`pageStack.push`, seta contínua), o gesto escreve `pageStack.pop()` (voltar) e `pageStack.pop(); pageStack.push(Qt.resolvedUrl("X.qml"))` (trocar a página atual: o Lomiri não tem `replace`, e a seta sai **tracejada** e com ⇄ no rótulo). Soltar a alça no vazio oferece "Voltar aqui (pop)"; o botão direito na seta troca o modo (empilhar, trocar, só voltar) ou tira a navegação. Quem só volta não tem página de destino, então não é seta: vira um **chip ↩** cinza no rodapé da página, com o × que tira o `pop`. O × da seta de uma **Action** do cabeçalho a faz voltar (a ação sempre navega). Só se reescreve o formato exato que o uStudio escreve (uma linha por instrução, direto no handler); `pop` ou `push` dentro de `if`, de função ou na mesma linha de outro código é recusado ("escrita à mão") e o arquivo não é tocado. Rótulos de setas repetidas entre as mesmas páginas descem um degrau para não ficarem um sobre o outro. **Condição (leitura):** o Mapa lê `if (variavel) <navegação>` e `else <navegação>` (uma linha cada, direto no handler) em botão e em Action do cabeçalho, com push, pop ou troca (a troca leva chaves na mesma linha: `if (logado) { pageStack.pop(); pageStack.push(...) }`, senão o `else` não compila). A condição é só o nome de uma variável `bool` da **própria página** (`logado` ou `!logado`) ou do **app** (`AppVars.logado`, ver **Variáveis do app** abaixo). `&&`/`||`, comparações, `else if` e `if` com chaves ficam escritos à mão: a seta continua desenhada, sem condição, e só se edita no código. **Condição (escrita):** o uStudio escreve um formato só, direto no handler: `if (v) <ação>` numa linha e `else <ação>` na seguinte (a troca fica `{ pageStack.pop(); pageStack.push(...) }` na mesma linha). Os gestos (no código por trás do painel da seta): pôr a condição na navegação que já existe, inverter (`logado` ⇄ `!logado`), trocar a variável, pôr ou tirar o `else` e voltar a "sempre"; cada um é um passo do Desfazer e o resto do handler não muda de lugar. A variável tem de ser `bool` e estar declarada na página ou no `AppVars.qml`. Com condição, ligar a outra página, trocar ou voltar são recusados ("remova a condição antes"); o × do `else` tira o `else`, e o × do `if` só tira a navegação quando não há `else`. `if` escrito à mão (`&&`, `if (c) { … }`, `else if`, mais de uma navegação no handler) é recusado dizendo a linha e o texto dela, sem tocar o arquivo. A Action do cabeçalho guarda a condição no registro de 5 campos (`icone|texto|destino|condicao|destino do senão`). A variável que ainda aparece numa condição não sai da página (o × do chip diz a linha). Não existe renomear variável no uStudio. **Painel da seta:** clicar na seta (ou no chip ↩ de voltar) abre um painel pequeno com **Quando** (a variável `bool` da página do botão, ou "sempre"), **For** (verdadeiro ou falso), **Ir para** (a página do ramo "se": páginas ou ↩ voltar) e **Senão ir para** (nada, páginas ou ↩ voltar). Mudar o destino pelo painel não exige arrastar a alça nem remover a condição. Sem variável `bool` na página nem no app, o painel mostra "Crie uma variável Sim/Não no + da página para usar uma condição." em vez da lista. "Ver no canvas" seleciona o botão (o que o clique na seta fazia antes) e clicar no vazio fecha o painel. O rótulo da seta diz a condição ("se logado", "se não logado", "senão · entrar"); a seta do "senão" sai **pontilhada e âmbar**, distinta da de trocar (tracejada) e do chip cinza de voltar. Arrastar a alça de um botão que já tem condição continua recusado, com a mensagem "clique na seta para mudar o destino". O botão direito na seta, com condição, muda o destino do ramo (empilhar, trocar, só voltar). A faixa de chips embaixo de cada página passou a ter 3 linhas. **Variáveis do app:** uma faixa fixa no alto do Mapa, fora das páginas, lista as `property bool/int/real/string` do `AppVars.qml` (um *singleton* QML na pasta dos QML, ao lado do `Theme.qml`, registrado no `qmldir` com `singleton AppVars 1.0 AppVars.qml`) como chips, com o mesmo **+** (nome e tipo) e o mesmo **×** (recusa e diz `arquivo:linha` do primeiro uso em **qualquer** `.qml`; Desfazer volta). A página usa a variável sempre com o prefixo (`AppVars.logado`) e o uStudio põe o `import ".."` (`"."` na pasta dos QML, `"../.."` em `pages/sub/`…) no mesmo passo do Desfazer do gesto que a usa. **Soltar a alça** de um botão, Interruptor ou Caixa de opção de **qualquer página** num chip do app liga como no chip da página (`AppVars.logado = !AppVars.logado`, `checked: AppVars.logado`). No painel da seta, o **Quando** lista também as Sim/Não do app (`app · logado`) e o rótulo diz "se logado (app)". Nome de variável do app que já é variável de uma página (ou o contrário) é recusado. O uStudio nunca sobrescreve: `qmldir` de módulo (`plugin`, `typeinfo`, `module`), `AppVars` registrado de outro jeito ou `AppVars.qml` que não é dele (função, binding, sem registro no `qmldir`) são recusados com o arquivo e a linha, sem tocar nos arquivos (o Mapa ainda lê as variáveis, sem o +/×). Criar o arquivo e a linha do `qmldir` não entram no Desfazer; o valor **não persiste** entre execuções do app. | Canvas da página / T3.4 do botão |
| **Modo Teste** | O app rodando no próprio uStudio (QML real, sem VM), começando na página inicial | Usar como no celular; navegação real (`pageStack`); `Esc` volta ao Canvas | — |

**Menu do componente (botão direito).** **Excluir (Delete)** tira o componente da página com tudo o que está dentro dele, num passo só do Desfazer; a raiz da página não sai. **Ver no código** abre o código na linha do componente. **Duplicar** põe uma cópia logo depois da peça, no mesmo pai, com ids novos (`emailField` → `emailField1`; dentro da cópia, as referências acompanham), e seleciona a cópia. Peça presa por âncoras ganha a cópia no mesmo lugar, por cima. **Envolver em Coluna, Linha ou Item** põe a peça dentro de um `Column`, `Row` ou `Item` novo que toma o lugar dela: o contêiner leva o tamanho que dependia do pai (`width: parent.width`) e as âncoras (Posição e Margens); a peça que era esticada pelas âncoras passa a ocupar o contêiner, e o `Item`, num eixo sem âncora que o defina, mede pelo conteúdo (`childrenRect`). **Copiar id** e **Copiar QML** põem o `id` ou o bloco da peça (sem o recuo de fora) na área de transferência. Duplicar e Envolver são um passo só do Desfazer; a raiz da página e as peças ligadas a uma propriedade (`header: PageHeader { … }`) recusam com aviso. **Desfazer** e **Refazer**. **↑ Pai: …** seleciona um dos contêineres em volta (pelo `id`; sem `id`, pelo tipo), do mais próximo à raiz. A tecla Delete só exclui com o designer à vista (não atrás do Início, de Dispositivos ou de um diálogo); num campo de texto (painel ou código) ela fica com o campo. Se outra linha da página cita o `id` do componente (fora do bloco dele), o primeiro Excluir só avisa onde (`LoginPage.qml:42`) e o segundo exclui; o Desfazer volta.

**Tema do app.** O menu `☾ SuruDark ▾`, ao lado do aparelho, troca a base do tema do projeto inteiro (Ambiance claro ou SuruDark escuro): grava `theme.name` no `MainView` e o canvas recarrega no tema novo. No mesmo menu, "Cores do app (painel de Tema)…" abre o painel de Tema (T3.7).

**Aparelho do canvas.** Duas barras flutuantes ficam sobre a tela do Canvas e do Teste (o Mapa não usa). **Em cima:** o nome do aparelho (`▯ Fairphone 5 ▾`) abre a lista (Fairphone 5, Fairphone 4, OnePlus Nord N100, Volla Phone 22, Volla Tablet e Livre, sem moldura) e o botão **↻** gira o aparelho para deitado e de volta, com uma animação curta; o código não muda. **Embaixo:** **▯** tira ou põe a moldura (a tela mantém o tamanho do aparelho, só some a borda), **⌨** mostra um teclado de tela por cima do pé da página (só para ver como ela fica com o teclado aberto; ocupa cerca de 38% da altura em pé e 52% deitado, escuro ou claro conforme o tema), **☀/☾** troca o tema do app entre claro (Ambiance) e escuro (SuruDark), o mesmo do seletor ao lado das abas (grava no `MainView` do arquivo de entrada do app, mesmo que ele tenha outro nome ou esteja dentro de um `Window`), e **◉** salva uma imagem da tela em PNG na pasta de capturas (a mesma do emulador), sem a moldura. O nome da página aparece numa etiqueta laranja na quina da tela, como no Figma. A tela tem a proporção real do perfil e encolhe para caber; o tamanho lógico é estimado pelo tamanho físico da tela até o `gridUnitPx` de cada aparelho ser medido, e a dica do nome diz "tamanho estimado" ([dispositivos.md](dispositivos.md#como-o-perfil-é-usado)). O Mapa ocupa a área toda, sem moldura.

### T3.7 Tema

O ◐ da barra lateral (ou "Cores do app (painel de Tema)…" no menu `☀/☾ ▾` do canvas) mostra o painel de Tema na coluna da esquerda, no lugar de Páginas, Árvore e Paleta; o canvas continua ao lado mostrando o resultado. O ✏ Designer volta às três seções.

| Elemento | O que faz |
|---|---|
| Tema do app: ☀ Claro / ☾ Escuro | A base do tema do app (`theme.name` no `MainView`), a mesma do menu do canvas |
| Começar de… | Paletas prontas (Ubuntu, Oceano, Floresta): grava as 11 cores sugeridas de uma vez, num passo só do Desfazer. A marca muda; texto, fundos e status são legíveis no claro e no escuro |
| Marca · Texto · Fundos · Status | As cores sugeridas (Primária, Secundária, Destaque · Texto principal e secundário · Fundo principal e secundário, Campo · Sucesso, Erro, Aviso), cada uma com o nome que as peças usam (`Theme.textoPrincipal`) |
| Linha de cor | Amostra e hex do **claro**; ◐ separa e mostra também o hex do **escuro**; = volta a um valor só nos dois (a dica desses botões abre à esquerda, dentro do painel). Enter grava. Sem valor ainda, o primeiro hex vale para os dois. "Onde usa" abre a busca |
| Personalizadas | As cores do `Theme.qml` fora dos grupos: o nome é editável (renomeia com os usos); "+ Cor" cria uma (nome e `#rrggbb`) |
| Nova paleta | Avançado: um conjunto `nome=valor` gravado de uma vez (cores e raios) |

As cores vão para o `qml/Theme.qml` do seu app, que o uStudio deixa pronto para as páginas: singleton (`pragma Singleton` e `qml/qmldir`), com `property bool escuro` ligado ao tema do app por um `Binding` no `Main.qml`. Uma cor com dois valores grava `property color textoPrincipal: escuro ? "#FFFFFF" : "#111111"`; com um só, `"#hex"`. Ao usar a cor numa página de `qml/pages/`, a página ganha `import ".."`. No canvas, o `Host` faz a ligação do `escuro` pelo tema do projeto. No painel de Propriedades, essas cores vêm primeiro na lista de cores ("Cores do app", T3.4), com a amostra do tema atual.

### T3.8 Código

O **seu arquivo de verdade**, editável. É o mesmo arquivo que o Designer altera; não é uma prévia. Fica num painel opcional ao lado do canvas: abre e fecha pelo `</> Código` da barra superior, abre sozinho ao pedir "ver no código" ou quando ▶ Rodar acha erro de sintaxe, e rola para os dois lados (linha longa não é cortada).

```
┌ Código ───────────────────────────────────────────────────────────┐
│ LoginPage.qml  salvo   Salvar   Copiar   ◉ Selecionar             │
│ ▾ Arquivos                                                        │
│   clickable.yaml                                                  │
│   manifest.json                                                   │
│   meuapp.apparmor                                                 │
│   qml/Main.qml                                                    │
│   qml/pages/LoginPage.qml                                         │
│ 12        Button {                                                │
│ 13            id: enterButton                                     │
│ 14            text: i18n.tr("Entrar")                             │
│ 15        }                                                       │
│ Abrir pasta   Abrir no editor externo   Ver mudanças              │
└───────────────────────────────────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| Nome e estado | O arquivo à vista e "salvo" ou "● editado" | — |
| Copiar | Põe o arquivo inteiro na área de transferência | — |
| ◉ Selecionar | Seleciona no canvas o objeto da linha do cursor (só nas páginas) | T3.6 + T3.4 |
| ▸ Arquivos | Os arquivos do projeto: `clickable.yaml` (ou `.yml`/`.json`), manifesto, apparmor e `.desktop` da raiz, e todo `.qml`. Uma página abre no canvas e o código acompanha; os outros abrem aqui mesmo. Gravar um `.qml` passa pelo Desfazer e pela checagem de sintaxe; o manifesto e o apparmor precisam ser JSON válido; o resto grava como está | T3.6 (páginas) |
| Clicar num objeto | Seleciona ele no canvas | T3.6 + T3.4 |
| Linha destacada | A linha do objeto selecionado no canvas fica marcada no código (só na página; sem mexer no que está sendo editado). A linha da última edição salva pisca 3 vezes | T3.6 + T3.4 |
| Digitar | Edita o arquivo; grava 1,5 s depois de parar de digitar (se "Salvar automático" estiver ligado em T7), no botão Salvar ou com `Ctrl+S`; o canvas recarrega. Com erro de sintaxe, o canvas mostra a última versão boa e uma faixa com o erro | T3.6 |
| Abrir pasta | A pasta do projeto no gerenciador de arquivos do sistema | — |
| Abrir no editor externo | O arquivo à vista no programa padrão do sistema para ele. As mudanças feitas lá chegam ao Designer sozinhas | — |
| Ver mudanças | `git diff` do arquivo no lugar do texto (só leitura; "Voltar ao código" volta). Projeto sem git explica | — |

### T3.9 Busca (Ctrl+K)

Encontra por id, tipo, texto visível, nome de página, cor da paleta e função ("quem navega para HomePage?"). Ao escolher um resultado, a página certa abre e o elemento fica selecionado (T3.6 + T3.4).

### T3.10 Padrões

Seção da coluna direita (dobrada ao abrir) com duas verificações. O selo ao lado do título soma os avisos das duas; sem avisos, cada uma mostra um ✓ verde.

```
▾ Padrões                                  3
  Esta página
  Medidas, fontes e cores fora do padrão do Ubuntu Touch.
  ┃ Cor fixa #0E8420: o papel …positive resolve
  ┃ [Ver] [Corrigir] Por quê?  Ignorar aqui
  Loja (OpenStore)
  O que a OpenStore exige para publicar: manifesto, …
  ┃ sample.ustudio.desktop:4
  ┃ ícone "assets/logo.svg" não encontrado
  ┃ Por quê?
```

**Esta página** — os avisos do Verificador de padrões ([padroes-ut.md §10](padroes-ut.md#10-verificador-de-padrões-no-designer)) na página aberta: medida em px, fonte em px, cor fixa onde existe papel do tema, diálogo com duas ações coloridas etc.

| Elemento | O que faz | Leva para |
|---|---|---|
| Ver | Seleciona o objeto do aviso | T3.6 + T3.4 |
| Corrigir | Quando a correção é óbvia (ex.: `color: "#0E8420"` → `theme.palette.normal.positive`), aplica como edição normal (desfazível) | — |
| Por quê? | Mostra a seção do padrão oficial na barra de baixo | — |
| Ignorar aqui | Grava a exceção em `.ustudio/designer.json` (o código não é tocado) | — |

**Loja (OpenStore)** — o que a OpenStore, a loja de apps do Ubuntu Touch, exige antes de aceitar o app. Vale para o projeto inteiro, não só para a página aberta. São 7 regras, decididas na Q3 do [README.md](README.md#questões-da-suíte-todas-decididas) e verificadas também por `ustudio check <pasta>`:

| Regra | Confere |
|---|---|
| `loja-manifest` | `manifest.json` presente e em JSON válido |
| `loja-nome` | app-id no formato `nome.autor` (minúsculas) |
| `loja-metadados` | `title`, `description`, `version` N.N.N, `maintainer` (`Nome <email>`), `framework`, `architecture` |
| `loja-hooks` | ao menos um hook com `apparmor` e `desktop` |
| `loja-apparmor` | apparmor em JSON válido, com `policy_groups` e `policy_version` numérico (`20.04` no UT 20.04, `2404.1` no UT 24.04; o uStudio acerta sozinho ao criar, gerar manifestos ou trocar a versão do UT) |
| `loja-desktop` | `.desktop` com `[Desktop Entry]`, `Name`, `Exec`, `Icon` e `Type` |
| `loja-icone` | o ícone apontado pelo `Icon` existe no disco |

Permissões **reservadas** da lista oficial (Bluetooth, contatos, calendário, arquivos de música/foto/vídeo…) aparecem como lembrete `loja-reservada`: não barram o pacote nem o `ustudio check`, mas avisam que a OpenStore faz revisão manual desses apps.

Cada aviso da loja mostra o `arquivo:linha` exato e "Por quê?". Não há "Corrigir" por aviso: o conserto é no manifesto, no apparmor, no `.desktop` ou no ícone. Projeto criado pelo Novo projeto (T2) já nasce passando nas 7.

**Gerar manifestos…** (embaixo da Loja) abre um formulário curto: app-id (`nome.autor`), nome do app, descrição em uma frase, versão (`1.0.0`), mantenedor (`Nome <email>`) e a versão do UT (20.04 ou 24.04). **Gerar** confere tudo antes e grava `manifest.json`, `<app-id>.apparmor` e `<app-id>.desktop` na raiz do projeto, por cima dos que existirem; se algo estiver fora do padrão, a mensagem diz o quê e nada é gravado. Serve para projeto aberto que não veio do Novo projeto.

### T3.11 Avisos (Central de Alertas)

O botão `⚠ Avisos` da barra superior abre a gaveta à direita; o número ao lado conta os avisos guardados.

| Elemento | O que faz |
|---|---|
| Aviso temporário | Cartão no canto direito, abaixo da barra, com a faixa da cor do nível (verde, amarelo, vermelho), a origem e o texto. Some sozinho em 4 s (informação) ou 6 s (aviso); crítico fica até fechar no × |
| Gaveta | O histórico, com rolagem: cada aviso tem origem, texto e ×; "Limpar tudo" dispensa todos. Sem avisos, mostra "✓ Nenhum aviso" |
| Chegada | Pelo sinal da ponte, sem polling; o que o programa publica sem sinal aparece na próxima gravação, ao fechar Verificar ambiente (T0) ou ao abrir a gaveta |

**Barra superior em pouco espaço.** Abaixo de 940 px de largura, os botões mostram só o ícone, com o nome na dica ao passar o mouse; o menu de tema vira só `☾ ▾` quando o centro fica estreito. Janela até 824 px mostra uma coluna só (as laterais somem e o canvas toma a área).

**Chega-se ao Designer por:** T1 (cartão, Abrir, modelo) · T2 Criar · barra lateral ✏ (só com projeto aberto).

---

## T4. Dispositivos

**Para que serve:** o Device Manager. Criar, ligar, desligar e restaurar dispositivos virtuais.

```
┌──┬──────────────────────────────────────────────────────────────────────┐
│  │ Dispositivos                    [Preparar tudo] [+ Criar dispositivo] │
│  │ ┌──────────────────────────────────────────────────────────────────┐ │
│  │ │ ● fp5      Fairphone 5      pronto        [■ Parar] [⤢ Ver]  ⋮│ │
│  │ │ ○ volla22  Volla Phone 22   desligado     [▶ Ligar]          ⋮│ │
│  │ └──────────────────────────────────────────────────────────────────┘ │
│  │ Imagens baixadas: 24.04 noble 3.2 GB  [Gerir]                        │
└──┴──────────────────────────────────────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| Preparar tudo | O caminho fácil: confere o computador, baixa a imagem, autoriza o acesso, cria e liga a VM, passo a passo (o mesmo de `ustudio device setup`) | T4.2 |
| + Criar dispositivo | Assistente | T4.1 |
| ▶ Ligar | `ustudio device start`, em segundo plano | T5 (abre quando ficar Pronto) + T6 |
| ■ Parar | Desligamento limpo via QMP (`system_powerdown`), com força após um timeout; roda em segundo plano (a janela segue viva enquanto o convidado desliga) | — |
| ⋮ Salvar foto / Voltar a uma foto | Também em segundo plano: salvar grava a RAM inteira (até 2 min) e a janela segue viva; o aviso com o resultado chega no fim | — |
| ⤢ Ver | Mostra a tela do dispositivo | T5 |
| ⋮ | **Editar recursos…** (RAM e CPUs, já preenchidos; com ele parado, valem no próximo ligar). **Salvar foto…** (só ligado; nome com letras, números, `-` e `_`). **Voltar a uma foto…** (só parado; escolhe na lista e confirma; o disco volta a como estava, pelo `qemu-img snapshot -a`). **Restaurar de fábrica…** e **Apagar dispositivo…** (só parado; os dois pedem confirmação). Se esse era o último dispositivo que usava a imagem do Ubuntu Touch, abre **"Liberar espaço no disco?"**: diz quanto a imagem ocupa de verdade (de 6 a 30 GB) e oferece **Apagar a imagem também** ou **Manter a imagem**; se outro dispositivo ainda a usa, não pergunta (em inglês: "Free up disk space?") | — |
| Imagens baixadas · Gerir | A linha mostra as imagens e o espaço que ocupam de verdade no disco (a imagem é um arquivo esparso: 25 GB aparentes, ~6 GB gravados). O arquivo `.xz` baixado é apagado depois de descomprimir. Gerir lista cada uma com **Atualizar** (baixa de novo a versão atual) e **Apagar** (pede um segundo clique). Uma imagem que algum dispositivo usa não sai nem atualiza: o disco dele depende dela | — |

**Chega-se aqui por:** barra lateral 📱 · ▶ Rodar sem nenhum dispositivo (oferece criar um).

## T4.1 Criar dispositivo

| Passo | Conteúdo | Próximo |
|---|---|---|
| 1. Aparelho | Lista dos perfis promovidos (★ Fairphone 5, Fairphone 4, OnePlus Nord N100, Volla 22, Volla Quintus, Volla Tablet) + "Perfil personalizado…" | 2 |
| 2. Sistema | Versão (24.04 noble ou 20.04 focal); baixa a imagem se faltar, com barra de progresso e verificação. O download não tem tempo máximo: só aborta se ficar parado (menos de 100 KB/s por 60 s) e retoma de onde parou; um arquivo que não passa na verificação é apagado e a mensagem diz que não está íntegro. O 24.04 vem do CI da UBports (`ubuntu-touch-rootfs`, ramo `ubports/24.04-1.x`); a UBports não publica mais a imagem do 20.04, então o download dela recusa e explica (use o 24.04) | 3 |
| 3. Recursos | Nome, RAM, CPUs, "ligar ao terminar" | T4 (ou T5 se "ligar ao terminar") |

---

## T4.2 Preparar tudo

**Para que serve:** levar quem está começando do zero a uma VM ligada e pronta para instalar apps, sem saber de KVM, SSH ou imagem. É o botão **Preparar tudo** de T4 (e `ustudio device setup`, que faz o mesmo no terminal).

Uma lista de etapas, cada uma com ✔/✖/… , o detalhe do que está acontecendo e, onde mede, uma **barra de progresso**:

| # | Etapa | O que confere ou faz |
|---|---|---|
| 1 | Conferir o computador | KVM e QEMU, os programas que o assistente usa (`curl`, `unxz`, `qemu-img`, `ssh`, `ssh-keygen`, `debugfs`) e o espaço livre (12 GB para baixar a imagem, 3 GB se ela já estiver pronta; mede o disco da pasta das imagens, mesmo que ela ainda não exista) |
| 2 | Baixar a imagem do Ubuntu Touch | 3,4 GB, com MB baixados e barra. Se o servidor ficar lento, espera 15 s e retoma de onde parou, até 5 vezes; um download por imagem de cada vez (um segundo pedido só acompanha o que já roda); se o disco encher e o download morrer sem aviso, o assistente percebe e diz isso em vez de esperar para sempre |
| 3 | Descomprimir a imagem | barra; a imagem ocupa uns 6 GB no disco (25 GB aparentes: o arquivo é esparso) |
| 4 | Autorizar o acesso | cria uma chave SSH **só do uStudio** (`~/.config/ustudio/ssh/`, não mexe no seu `~/.ssh`) e a grava na imagem junto com o `sudo` sem senha do usuário `phablet` (ver [emulador.md](emulador.md)) |
| 5 | Criar o dispositivo | nome, aparelho, RAM e CPUs; se já existe, segue |
| 6 | Ligar e esperar a VM | liga com a GPU Software (aceita fotos) e espera o SSH responder |
| 7 | Conferir a instalação de apps | `sudo` sem senha e `click` na VM; avisa se o Lomiri não abre nessa imagem |

Quando uma etapa falha, o assistente **para**, mostra o motivo em vermelho e **"Para consertar:"** com o comando (botão **Copiar**). As etapas seguintes ficam pendentes; **Tentar de novo** retoma de onde parou (o que já está pronto é pulado).

**Terminal minimizado:** embaixo, uma linha com a última mensagem do log; clicar abre o log inteiro (cada passo, o que foi conferido, o erro cru) e **Copiar log** põe tudo na área de transferência, para pedir ajuda.

**Regras de segurança:** a imagem só é alterada (etapa 4) se nenhum dispositivo tiver disco de diferenças ou estiver ligado com ela: o erro cita quais e o comando `ustudio device reset <nome>` (que apaga os dados da VM dele).

## T5. Emulador

**Para que serve:** ver e usar o Ubuntu Touch virtual. Fica como painel à direita do Designer (para editar e ver lado a lado) ou em janela separada.

```
┌──── fp5 · Fairphone 5 · 24.04 ────┐
│ ┌───────────────────────────────┐ │  ⏻ energia
│ │                               │ │  🔊 volume +
│ │    tela do Ubuntu Touch       │ │  🔉 volume −
│ │    (Lomiri, toque pelo mouse) │ │  ⟳ girar
│ │                               │ │  📷 captura
│ │                               │ │  ⧉ janela separada
│ └───────────────────────────────┘ │
  ⤓ Solte um .click na tela para instalar e abrir.
└───────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| Tela | Clique = toque; arrastar = deslizar (as bordas abrem o launcher e as notificações do Lomiri); Ctrl + arrastar = pinça | — |
| ⏻ | Toque curto apaga/acende a tela; longo abre o menu de desligar do Lomiri | — |
| 🔊 🔉 | Teclas de volume via QMP | — |
| ⟳ | Gira a vista retrato↔paisagem (toque remapeado) | — |
| 📷 | Salva PNG da tela em `~/Imagens/uStudio/` | — |
| Soltar `.click` | Arrastar um `.click` do gerenciador de arquivos para a tela (moldura laranja ao passar) instala no dispositivo pelo SSH (`pkcon install-local`) e abre o app (`lomiri-app-launch` com o app-id do `click info`). A linha de baixo diz "Instalando…" e, no fim, a barra de mensagens diz o app aberto ou o erro | T6 mostra o comando |
| ⧉ | Abre a tela do dispositivo ligado em outra janela, num visualizador VNC do sistema (Remmina, KRDC, TigerVNC `vncviewer`, `gvncviewer` ou Vinagre, o primeiro que existir). O QEMU sobe sem janela própria; a tela sai só pelo VNC. Sem visualizador, diz qual instalar | — |

**Chega-se aqui por:** T4 ⤢ Ver ou ▶ Ligar · ▶ Rodar no Designer.

---

## T6. Console

Painel inferior (`Ctrl+J`), com três abas.

| Aba | Mostra | Interações |
|---|---|---|
| **Comandos** | Cada processo que o uStudio rodou: `$ comando`, pasta, duração, ✓/✗ e a saída recolhível | Copiar comando · Rodar de novo · Abrir pasta |
| **Logs do app** | Saída do app em execução no dispositivo (`console.log`, erros de QML com arquivo:linha) | Filtro por texto e nível; clicar em `LoginPage.qml:14` abre T3.8 na linha e seleciona o elemento |
| **Shell** | Terminal SSH no dispositivo como `phablet`; roda em segundo plano e cada comando tem teto de 30 s (um `tail -f` vira erro, não trava a janela) | Digitar comandos |

Exemplo da aba Comandos depois de um ▶ Rodar:

```
$ clickable build --arch all                 (~/uStudio/MeuApp) ✓ 14,8 s
$ scp meuapp.seunome_1.0.0_all.click phablet@127.0.0.1:/tmp  ✓ 0,4 s
$ ssh phablet@127.0.0.1 -p 22201 pkcon install-local …       ✓ 3,1 s
$ ssh phablet@127.0.0.1 -p 22201 lomiri-app-launch meuapp…   ✓ 0,6 s
```

---

## T7. Configurações

| Seção | Opções |
|---|---|
| Geral | Pasta padrão de projetos, **idioma** (Automático, Português ou English; o padrão Automático segue o idioma do sistema: computador em português abre em português, qualquer outro em inglês; a troca vale ao reabrir o uStudio: ao trocar, aparece **Reabrir agora** ao lado do Fechar, que abre o uStudio de novo no mesmo projeto, já no idioma escolhido; a escolha manual vale mesmo que o sistema esteja em outro idioma), tema do uStudio (claro/escuro) |
| Designer | **Unidade** (gu/px): a de um número puro digitado numa medida sem valor (com px, `16` grava `16`; com gu, `units.gu(16)`); o campo mostra a unidade do valor que já está no arquivo. **Mostrar etiquetas `id · Tipo`** de todos os componentes no canvas (desligado, só a do mouse). **Salvar automático**: Propriedades e Código gravam ao parar de digitar; desligado, só Enter, Salvar ou `Ctrl+S` |
| Emulador | Pasta das imagens, RAM/CPU padrão, GPU (virgl/software), **desligar VMs ao sair** (ao fechar o uStudio, os dispositivos ligados recebem o desligamento limpo, todos de uma vez) |
| Build | Caminho do clickable (usado pelo ▶ Rodar, pelo Empacotar e pela verificação T0), `--arch` do Empacotar (`clickable build --arch all` ou `amd64`) |
| Ambiente | Verificar ambiente → T0 |

Abre por cima da tela atual (no Início, fechar volta para ele). Cada campo grava ao parar de digitar ou no Enter, e vale ao fechar a janela, sem reiniciar o uStudio. **Campo apagado volta ao padrão** (pasta `~/uStudio`, 3072 MB, 4 CPUs, `clickable`). Valor fora da regra (ex.: RAM abaixo de 1024) mostra o erro no pé da janela e deixa o texto no campo para corrigir; enquanto isso vale o último valor gravado.
