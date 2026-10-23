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
| T3 | [Designer](#t3-designer) | tela principal, com painéis T3.1–T3.10 |
| T4 | [Dispositivos](#t4-dispositivos) | tela principal |
| T4.1 | [Criar dispositivo](#t41-criar-dispositivo) | assistente em 3 passos |
| T5 | [Emulador](#t5-emulador) | painel no Designer ou janela separada |
| T6 | [Console](#t6-console) | painel inferior, presente em T3, T4 e T5 |
| T7 | [Configurações](#t7-configurações) | tela principal |

A barra lateral fixa (ícones à esquerda) leva para **T1 Início · T3 Designer · T4 Dispositivos · T7 Configurações** de qualquer tela. O Console (T6) abre e fecha com `Ctrl+J`.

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
| Linha ✔/✖/⚠ | Resultado de cada item do `ustudio doctor` | — |
| `[Copiar]` | Copia o comando que resolve o item | — |
| Verificar de novo | Roda o doctor outra vez | T0 (atualizada) |
| Continuar mesmo assim | Aceita itens ⚠; itens ✖ só bloqueiam o que depende deles (sem KVM, o emulador fica desabilitado, mas o Designer funciona) | T1 |

**Chega-se aqui por:** primeira execução · T7 → "Verificar ambiente" · erro de dependência em qualquer tela (link "Ver o que falta").

---

## T1. Início

**Para que serve:** ponto de partida. Projetos recentes e atalhos.

```
┌──┬─────────────────────────────────────────────────────────────┐
│🏠│  uStudio                                     [+ Novo projeto]│
│✏ │  Recentes                                    [Abrir…]        │
│📱│  ┌────────┐ ┌────────┐ ┌────────┐                            │
│⚙ │  │MeuApp  │ │Agenda  │ │Calc    │                            │
│  │  │24.04   │ │20.04   │ │24.04   │                            │
│  │  │há 2 h  │ │ontem   │ │3 dias  │                            │
│  │  └────────┘ └────────┘ └────────┘                            │
│  │  Exemplos: [Login + Lista]  [Abas]  [Formulário]             │
│  │  Dispositivos: fp5 ● ligado · mimameid ○ desligado  [Ver]    │
└──┴─────────────────────────────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| + Novo projeto | Abre o diálogo de criação | T2 |
| Abrir… | Seletor de **pasta**: qualquer projeto clickable (com `clickable.yaml`), inclusive os escritos à mão sem o uStudio | T3 com o projeto |
| Cartão de projeto | Abre o projeto; o menu ⋮ tem Renomear, Duplicar, Mostrar na pasta e Remover da lista | T3 |
| Exemplos | Cria uma cópia de um projeto de exemplo | T3 |
| Dispositivos · Ver | Lista dos dispositivos com o estado | T4 |

**Chega-se aqui por:** abrir o app · barra lateral 🏠 · fechar projeto em T3.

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
│ Visualizar em    [Fairphone 5      ▾] │  ← perfis de dispositivos.md
│ Começar de       [Página em branco ▾] │
│ Pasta            [~/uStudio/MeuApp ] 📁│
│               [Cancelar]  [Criar]     │
└───────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| App ID | Valida o formato `nome.autor` (minúsculas, sem espaços), como exige o clickable | — |
| Versão do UT | Define os imports e o `framework` escritos no projeto novo; componentes indisponíveis somem da paleta | — |
| Visualizar em | Perfil do canvas; avisa se o aparelho não roda a versão escolhida (ex.: Volla 22 só tem 20.04) | — |
| Criar | `ustudio new`: escreve um projeto clickable comum na pasta + abre | T3 (página inicial selecionada) |
| Cancelar | Fecha | tela anterior |

---

## T3. Designer

**Para que serve:** montar o app. É a tela mais usada.

```
┌────────────────────────────────────────────────────────────────────────────────┐
│ LoginPage.qml ▾  🔍 Buscar (Ctrl+K)  ↶ Desfazer              </> Código  ▶ Rodar │ ← barra superior
├────────────────┬───────────────────────────────────────┬───────────────────────┤
│ ▾ Páginas  T3.1│ Canvas  Mapa  Teste      Fairphone 5 ▾ │ ▾ Propriedades   T3.4 │
│ [nova página]+ │ ‾‾‾‾‾‾                                 │ enterButton · Button  │
│ LoginPage ⌂ ×  │        ╭───────────────╮               │ Texto · text          │
│ ▾ Árvore   T3.2│        │ Entrar        │               │ Cor · color           │
│ loginPage · Page        │ [E-mail     ] │               │ ▾ Funções        T3.5 │
│   form · Column│        │ [  Entrar   ]◄┼─ selecionado  │ onClicked → Navegar   │
│     emailField │        │               │               │ ▸ Tema           T3.7 │
│     enterButton│        ╰───────────────╯               │ ▸ Padrões    2  T3.10 │
│ ▾ Paleta   T3.3│   Fairphone 5 · tamanho estimado  T3.6 │                       │
│ [buscar peça…] │                                        │                       │
│ ▾ Básicos      │                                        │                       │
├────────────────┴────────────────────────────────────────┴───────────────────────┤
│ Console T6 (Ctrl+J)                                                              │
│ mensagem da seleção / da última ação                                             │ ← barra inferior
└──────────────────────────────────────────────────────────────────────────────────┘
```

A janela abre com 85% da tela (mínimo 960 × 600) e se adapta ao tamanho:

- **Três colunas com divisórias que se arrastam.** À esquerda, o que se usa para montar (Páginas, Árvore, Paleta); no centro, o canvas; à direita, o que se ajusta no objeto selecionado (Propriedades, Funções, Tema, Padrões). Cada coluna rola sozinha quando o conteúdo não cabe.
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
| ▶ Rodar | Compila os arquivos do disco, instala e abre no dispositivo selecionado | T5 + T6 (veja o [fluxo ▶ Rodar](fluxos.md#2-rodar-do-designer-ao-emulador)) |

Planejados e ainda não implementados: o seletor de versão do UT (`24.04 ▾`) e o ☀/☾ que troca o tema **só na visualização**. Hoje o tema muda pelo painel Tema (T3.7), que grava no `Main.qml`.

### T3.1 Páginas

| Elemento | O que faz | Leva para |
|---|---|---|
| Nome da página | Abre a página no canvas; a aberta aparece em azul | T3.6 |
| ⌂ | Marca a página inicial (`initialPage`). Ainda não há indicação de qual é a inicial na lista | — |
| [nova página] + | Cria página com nome válido de arquivo QML (`NovaPage`) | T3.6 com a página nova |
| × | Apaga a página (não apaga a última) | — |
| Menu ⋮ | Renomear (atualiza todas as funções "Navegar para"), Duplicar, Apagar (avisa quem navega para ela) | — |
| Aba Componentes | Mesma lista, para componentes reutilizáveis (`qml/components/*.qml`) | — |

### T3.2 Árvore

| Elemento | O que faz | Leva para |
|---|---|---|
| Linha `id · Tipo` | Seleciona o elemento; mostra **o id que está no código** e o tipo Lomiri, recuada pelo nível. Objetos sem id aparecem como `Tipo (sem id)`; o selecionado fica em azul | T3.4 |
| Arrastar linha | Reordena ou muda de pai (só para tipos que aceitam filhos) | — |
| Duplo clique | Renomeia o id no arquivo, com as referências do mesmo arquivo; em objeto sem id, oferece "Dar nome…" | — |
| Menu ⋮ | Copiar id · Copiar caminho · Copiar QML · Ver no código · Envolver em Column/Row · Apagar | T3.8 em "Ver no código" |

### T3.3 Paleta

| Elemento | O que faz | Leva para |
|---|---|---|
| buscar peça… | Filtra por nome em português ou tipo QML ("botão", "Button"); com texto, mostra as peças de todos os grupos | — |
| Grupos | Os `group` do catálogo, cada um dobra (▾/▸); Básicos começa aberto. Hoje: Básicos, Entrada, Estrutura, Layout ([designer.md §4](designer.md#4-catálogo-de-componentes-mvp)) | — |
| Item | Arrastar para o canvas ou para a Árvore: o bloco do catálogo (`Button { id: button1 … }`) é **inserido no seu `.qml`** dentro do contêiner e na posição em que você soltou, com a indentação dos irmãos | T3.4 com o novo elemento |
| Passar o mouse | Ficha do componente: o que faz, propriedades principais e link para a doc | — |

### T3.4 Propriedades

| Elemento | O que faz | Leva para |
|---|---|---|
| Cabeçalho `enterButton · Button` | O objeto em edição, em destaque; troca junto com a seleção | — |
| Campo de texto ou número | Grava sozinho: 1 s depois de parar de digitar, no Enter, ao trocar a seleção e antes do Desfazer. Gravações seguidas da mesma propriedade são um passo só do desfazer | — |
| Campo "Rótulo · `nomeQml`" | Cada propriedade mostra o rótulo em português **e o nome real no QML** | — |
| Valor com `gu` | Medidas em grid units (`units.gu`), `dp` para menos de 1 gu; px só via "+ propriedade" (o Verificador avisa) | — |
| Valor `{ }` (expressão) | Expressão escrita à mão (`pressed ? … : …`): mostrada somente leitura, com "Editar no código" ou "Substituir por valor fixo" | T3.8 |
| Cor ▾ | Nesta ordem: papéis do tema (`positive`, `negative`, `focus`…), `LomiriColors`, cores do projeto (`Theme.qml`), hex. A escolha troca **só o valor** da linha `color:` no arquivo | T3.7 em "Editar cores do projeto…" |
| + propriedade | Qualquer propriedade QML, mesmo fora do catálogo: digita o nome e o valor, e a linha é inserida no objeto | — |
| `</>` no cabeçalho | Abre o código já rolado na linha do elemento | T3.8 |

### T3.5 Funções

| Elemento | O que faz | Leva para |
|---|---|---|
| Sinal (`onClicked`, `onTextChanged`…) | Lista os sinais do tipo, vindos do catálogo | — |
| + função | Navegar para · Voltar · Abrir diálogo · Abrir URL · Definir estado · JavaScript livre | — |
| Navegar para `<Página>` | Cria a seta no Storyboard | T3.6 Storyboard mostra a seta |
| Ordem | Várias funções por sinal, executadas em ordem | — |

### T3.6 Área central: Canvas, Storyboard e Modo Teste

| Aba | O que mostra | Interações | Leva para |
|---|---|---|---|
| **Canvas** | A página atual **renderizada com os componentes Lomiri reais e com o tema do projeto** (o `theme.name` do `Main.qml`: SuruDark escuro, Ambiance claro, com cabeçalho, campos, letras e fundo pelos papéis do tema), dentro da moldura do aparelho | Clique seleciona (camada de seleção por cima); arrastar move ou reordena; soltar da paleta adiciona; etiqueta `id · Tipo` ao passar o mouse | T3.4 |
| **Storyboard** | Todas as páginas em miniatura, com setas calculadas das funções; alertas de página inalcançável, sem saída ou destino quebrado | Arrastar pelo título move; clicar na miniatura abre a página; clicar no botão da seta seleciona o botão que navega | Canvas da página / T3.4 do botão |
| **Modo Teste** | O app rodando no próprio uStudio (QML real, sem VM), começando na página inicial | Usar como no celular; navegação real (`pageStack`); `Esc` volta ao Canvas | — |

**Moldura do aparelho.** O seletor `Fairphone 5 ▾`, à direita das abas, troca a moldura a qualquer momento (o código não muda): Fairphone 5, Fairphone 4, OnePlus Nord N100, Volla Phone 22, Volla Tablet (deitado) e Livre (sem moldura, a página ocupa a área). A tela tem a proporção real do perfil e encolhe para caber; o tamanho lógico é estimado pelo tamanho físico da tela até o `gridUnitPx` de cada aparelho ser medido, e a legenda diz "tamanho estimado" ([dispositivos.md](dispositivos.md#como-o-perfil-é-usado)). O Mapa ocupa a área toda, sem moldura.

### T3.7 Tema

| Elemento | O que faz |
|---|---|
| Tema base | Ambiance ou SuruDark (vai para `theme.name` no `MainView`) |
| Cores do projeto | As propriedades `color` do `qml/Theme.qml` do seu app: + cor, renomear (atualiza `Theme.<nome>` nos arquivos), "onde é usada" (abre a busca) |
| Pré-visualização | Mostra a paleta aplicada nos componentes principais |

### T3.8 Código

O **seu arquivo de verdade**, editável. É o mesmo arquivo que o Designer altera; não é uma prévia. Fica num painel opcional ao lado do canvas: abre e fecha pelo `</> Código` da barra superior, abre sozinho ao pedir "ver no código" ou quando ▶ Rodar acha erro de sintaxe, e rola para os dois lados (linha longa não é cortada).

```
┌ Arquivos ──────────┬─ qml/pages/LoginPage.qml ─────────────── ● salvo  [Copiar] ┐
│ clickable.yaml     │ 12        Button {                                         │
│ manifest.json.in   │ 13 ▌          id: enterButton          ← clicável → canvas │
│ meuapp.apparmor    │ 14            text: i18n.tr("Entrar")                      │
│ qml/Main.qml       │ 15 ▌          color: theme.palette.normal.positive  ← mudou│
│ qml/Theme.qml      │ 16            onClicked: pageStack.push(Qt.resolvedUrl(…)) │
│ ▸ qml/pages/       │ 17        }                                                │
├────────────────────┴────────────────────────────────────────────────────────────┤
│ [Abrir pasta]  [Abrir no editor externo]  [Ver mudanças (git diff)]              │
└─────────────────────────────────────────────────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| Lista de arquivos | Os arquivos do projeto (QML, manifest, apparmor, clickable.yaml) | — |
| Linha destacada | O objeto selecionado; a linha alterada pela última edição pisca rapidamente | — |
| Clicar num objeto | Seleciona ele no canvas | T3.6 + T3.4 |
| Digitar | Edita o arquivo; grava ao parar de digitar (meio segundo) ou com `Ctrl+S`; o canvas recarrega. Com erro de sintaxe, o canvas mostra a última versão boa e uma faixa com o erro | T3.6 |
| Ver mudanças | `git diff` do arquivo, se o projeto usar git | — |
| Abrir no editor externo | Abre a pasta no editor padrão. As mudanças feitas lá chegam ao Designer sozinhas | — |

### T3.9 Busca (Ctrl+K)

Encontra por id, tipo, texto visível, nome de página, cor da paleta e função ("quem navega para HomePage?"). Ao escolher um resultado, a página certa abre e o elemento fica selecionado (T3.6 + T3.4).

### T3.10 Padrões

Painel com os avisos do Verificador ([padroes-ut.md §10](padroes-ut.md#10-verificador-de-padrões-no-designer)): medida em px, fonte em px, cor fixa onde existe papel do tema, diálogo com duas ações coloridas etc.

| Elemento | O que faz | Leva para |
|---|---|---|
| Aviso | Clicar seleciona o objeto | T3.6 + T3.4 |
| "Corrigir" | Quando a correção é óbvia (ex.: `color: "#0E8420"` → `theme.palette.normal.positive`), aplica como edição normal (desfazível) | — |
| "Por quê?" | Abre a seção do padrão oficial | — |
| Ignorar aqui | Grava a exceção em `.ustudio/designer.json` (o código não é tocado) | — |

**Chega-se ao Designer por:** T1 (cartão, Abrir, Exemplos) · T2 Criar · barra lateral ✏.

---

## T4. Dispositivos

**Para que serve:** o Device Manager. Criar, ligar, desligar e restaurar dispositivos virtuais.

```
┌──┬──────────────────────────────────────────────────────────────────────┐
│  │ Dispositivos                                   [+ Criar dispositivo] │
│  │ ┌──────────────────────────────────────────────────────────────────┐ │
│  │ │ ● fp5      Fairphone 5      24.04-1.4   3 GB  [■ Parar] [⤢ Ver] ⋮│ │
│  │ │ ○ volla22  Volla Phone 22   20.04       3 GB  [▶ Ligar]         ⋮│ │
│  │ └──────────────────────────────────────────────────────────────────┘ │
│  │ Imagens baixadas: noble-stable 2.1 GB · focal-stable 1.9 GB  [Gerir]  │
└──┴──────────────────────────────────────────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| + Criar dispositivo | Assistente | T4.1 |
| ▶ Ligar | `ustudio device start` | T5 (abre quando ficar Pronto) + T6 |
| ■ Parar | Desligamento limpo via QMP (`system_powerdown`), com força após um timeout | — |
| ⤢ Ver | Mostra a tela do dispositivo | T5 |
| ⋮ | Editar recursos (RAM/CPU), Salvar snapshot, Restaurar snapshot, Restaurar de fábrica (apaga o overlay e pede confirmação), Apagar dispositivo (pede confirmação) | — |
| Gerir imagens | Lista, atualiza ou apaga imagens baixadas | — |

**Chega-se aqui por:** barra lateral 📱 · T1 "Ver" · ▶ Rodar sem nenhum dispositivo (oferece criar um).

## T4.1 Criar dispositivo

| Passo | Conteúdo | Próximo |
|---|---|---|
| 1. Aparelho | Lista dos perfis promovidos (★ Fairphone 5, Fairphone 4, OnePlus Nord N100, Volla 22, Volla Quintus, Volla Tablet) + "Perfil personalizado…" | 2 |
| 2. Sistema | Versão e canal (24.04 estável/rc/daily, 20.04); baixa a imagem se faltar, com barra de progresso e verificação | 3 |
| 3. Recursos | Nome, RAM, CPUs, "ligar ao terminar" | T4 (ou T5 se "ligar ao terminar") |

---

## T5. Emulador

**Para que serve:** ver e usar o Ubuntu Touch virtual. Fica como painel à direita do Designer (para editar e ver lado a lado) ou em janela separada.

```
┌──── fp5 · Fairphone 5 · 24.04 ────┐
│ ┌───────────────────────────────┐ │  ⏻ energia
│ │                               │ │  🔊 volume +
│ │    tela do Ubuntu Touch       │ │  🔉 volume −
│ │    (Lomiri, toque pelo mouse) │ │  ⟳ girar
│ │                               │ │  📷 captura
│ │                               │ │  ⤓ arrastar .click aqui
│ └───────────────────────────────┘ │  ⧉ janela separada
└───────────────────────────────────┘
```

| Elemento | O que faz | Leva para |
|---|---|---|
| Tela | Clique = toque; arrastar = deslizar (as bordas abrem o launcher e as notificações do Lomiri); Ctrl + arrastar = pinça | — |
| ⏻ | Toque curto apaga/acende a tela; longo abre o menu de desligar do Lomiri | — |
| 🔊 🔉 | Teclas de volume via QMP | — |
| ⟳ | Gira a vista retrato↔paisagem (toque remapeado) | — |
| 📷 | Salva PNG da tela em `~/Imagens/uStudio/` | — |
| Soltar `.click` | `ustudio install` + `launch` | T6 mostra os comandos |
| ⧉ | Abre a janela GTK do QEMU (desempenho máximo, sem moldura) | — |

**Chega-se aqui por:** T4 ⤢ Ver ou ▶ Ligar · ▶ Rodar no Designer.

---

## T6. Console

Painel inferior (`Ctrl+J`), com três abas.

| Aba | Mostra | Interações |
|---|---|---|
| **Comandos** | Cada processo que o uStudio rodou: `$ comando`, pasta, duração, ✓/✗ e a saída recolhível | Copiar comando · Rodar de novo · Abrir pasta |
| **Logs do app** | Saída do app em execução no dispositivo (`console.log`, erros de QML com arquivo:linha) | Filtro por texto e nível; clicar em `LoginPage.qml:14` abre T3.8 na linha e seleciona o elemento |
| **Shell** | Terminal SSH no dispositivo como `phablet` | Digitar comandos |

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
| Geral | Pasta padrão de projetos, idioma (pt-BR/en), tema do uStudio (claro/escuro) |
| Designer | Unidade padrão (gu/px), mostrar etiquetas `id · Tipo` sempre, salvar automático |
| Emulador | Pasta das imagens, RAM/CPU padrão, GPU (virgl/software), desligar VMs ao sair |
| Build | Caminho do clickable, `--arch` padrão (all/amd64) |
| Ambiente | Verificar ambiente → T0 |
