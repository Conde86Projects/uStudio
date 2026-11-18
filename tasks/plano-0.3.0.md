# Plano da 0.3.0 e adiante

> Estado: **decisões tomadas em 2026-11-14. §1 (layout), §3 passos 1 a 4 (mapa editável e variáveis) e §6 (correções, exceto 7 a 9) implementados em 2026-11-14; falta o snap (§5).**
> Substitui o plano do M0 ([plan.md](plan.md) e [todo.md](todo.md), só históricos).
> Versão atual: 0.2.6.

## Objetivo

O uStudio existe para **formar desenvolvedores de Ubuntu Touch com facilidade**.
Quem nunca fez um app deve conseguir montar páginas, ligar uma à outra e rodar,
sem escrever QML, **e ver o QML que nasce**, para aprender enquanto usa.

Regra que não muda ([arquitetura.md §3](../doc/arquitetura.md)): **o projeto é
o código.** Cada gesto na tela é um patch mínimo num `.qml` de verdade, desfeito
pelo Desfazer; nada de arquivo paralelo. As setas do mapa continuam
**calculadas do código**, não guardadas à parte.

## Ordem das versões

| Versão | Tema | Itens |
|---|---|---|
| **0.3.0** | Layout fácil, mapa que se edita, snap | §1 Layout · §3 Mapa editável (navegar e nova página) · §5 Snap beta · §6 Correções · §7 Limpeza |
| 0.3.1 (feita) | Barra lateral e linhas de diálogo | §2 trilho lateral reorganizado · §3 passo 5 (diálogo e folha inferior) |
| 0.4.0 (feita) | CLI completa | mover VM, imagem e processos do `ustudio-app` para o `ustudio-core` e expor `doctor`, `device`, `image`, `run`, `new` ([arquitetura.md §6](../doc/arquitetura.md)) |

A CLI completa saiu da 0.3.0 de propósito: ela ajuda quem usa terminal e CI, e
o que mais ajuda quem está começando é o Designer ficar fácil.

---

## 1. Layout como no FlutterFlow

### O que se viu

No FlutterFlow, uma **Coluna** solta numa página enche a página inteira, e uma
**Linha** enche a largura e tem a altura do conteúdo. Um contêiner vazio mostra
a dica "Example → Row", que diz onde soltar.

### O que o Lomiri faz (medido com o Qt 5.15 real, em 2026-11-14)

O Lomiri não faz isso sozinho. `Column` e `Row` são posicionadores: o tamanho
vem dos filhos.

| QML (página de 400 × 800) | Tamanho |
|---|---|
| `Column {}` vazia, sem âncora | 0 × 0 |
| `Column { anchors.fill: parent }` | 400 × 800 |
| `Row` com um filho 50 × 50 | 50 × 50 |
| `ColumnLayout` com um filho `Layout.fillHeight` e outro de 60 | 400 × 735 e 400 × 60 |

Para ficar como o FlutterFlow há duas ferramentas do QtQuick: **âncoras** e o
**`QtQuick.Layouts`** (`ColumnLayout`, `RowLayout`, `Layout.fillWidth`,
`Layout.fillHeight`, `Layout.alignment`). O módulo já vem junto: o
`qml-module-qtquick-layouts` é dependência do `qml-module-lomiri-components`.

### Decisões

- **D1. Coluna e Linha atuais não mudam** (`Column`, `Row`): projetos que já
  existem seguem iguais. No painel, ganham o controle **Tamanho**: *ajustar ao
  conteúdo* ou *preencher o espaço*. O uStudio grava a âncora ou o `width`/`height`
  certo para o eixo, e a linha sai ao voltar para "ajustar".
- **D2. Duas peças novas, "Coluna flexível" e "Linha flexível"**
  (`ColumnLayout` e `RowLayout`). Dentro delas, cada filho ganha **Expandir**
  (`Layout.fillWidth` / `Layout.fillHeight`), o equivalente ao `Expanded` do
  Flutter, e **Alinhar** (`Layout.alignment`). O painel só mostra esses campos
  quando o pai é um Layout (o `Layout.*` só vale ali).
- **D3. Espaço de soltar visível.** Contêiner vazio (e sem tamanho próprio)
  ganha, no canvas, uma caixa com borda e a dica "solte aqui". Só existe na
  cópia do canvas: **não grava nada no QML**.
- **Limite do Qt 5.15:** não existe fator de proporção (`flex: 2`); ele só
  chegou no Qt 6.5. Na 0.3.0 vale só *expandir* ou *fixo*. Documentar em
  [limitacoes.md](../doc/limitacoes.md).

### Feito (2026-11-14)

- **D1:** "Preencher altura" ao lado do "Preencher largura" na Posição no pai
  (`top` + `bottom`; os dois juntos viram `anchors.fill: parent`). Teste
  `posicionar_preenche_a_altura_e_o_espaco_todo`.
- **D2:** peças "Coluna flexível" e "Linha flexível" no catálogo (importam
  `QtQuick.Layouts` sozinhas); filho de Layout ganha **Expandir na largura/altura**
  e **Alinhar** (só Coluna e Linha). Testes `filho_de_layout_flexivel_ganha_expandir_e_alinhar`
  e `definir_layout_grava_expandir_e_alinhar`.
- **D3:** caixa "solte aqui" nos contêineres vazios (`instrumentar_com_dica`).
  Conferida no app real: uma `Column` e uma `ColumnLayout` vazias aparecem com
  a caixa. A caixa também aparece nas miniaturas do Mapa.
- Não feito: medir os tamanhos da tabela dentro do canvas com um teste de
  interface (foram medidos fora dele, com o `qmlscene`).

---

## 2. Barra lateral organizada como o FlutterFlow

Hoje: **Páginas, Árvore e Paleta** à esquerda, **Propriedades** à direita, e um
trilho de ícones com Início, Designer, Tema e Dispositivos.

**Decisão (0.3.1):** reorganizar o que existe em painéis do trilho, sem tela
nova grande: Páginas e Componentes · Árvore (arrastar para reordenar, ícone do
tipo de layout em cada nó) · Paleta (com busca) · Ativos (mídia e fontes) ·
Estado (variáveis) · Tema. Detalhar quando for implementar.

---

## 3. Mapa de páginas que se edita (estilo Figma / FlutterFlow)

### Hoje

O **Storyboard** ([telas.md T3.6](../doc/telas.md)) mostra as páginas em
miniatura e desenha setas calculadas do código; arrasta-se pelo título, clicar
na seta seleciona o botão que navega, e há alertas (página inalcançável, sem
saída, destino quebrado).

### Decisão: as setas passam a ser editáveis

Cada gesto é um patch de QML, num passo só do Desfazer:

1. **Puxar de um botão para uma página.** Toda peça clicável ganha uma alça
   (●). Puxar a linha até a miniatura de uma página grava
   `onClicked: pageStack.push(Qt.resolvedUrl("Destino.qml"))` (o gerador
   "Navegar para" já existe).
2. **Soltar a linha no vazio.** Abre o menu **Nova página**, **Diálogo** ou
   **Folha inferior** (`Dialog` e `BottomEdge` já estão no catálogo).
3. **Soltar numa variável (0.3.1).** A página mostra suas variáveis como
   etiquetas tipadas (booleano, inteiro, texto, decimal). Soltar o botão numa
   delas oferece *alternar*, *definir* ou *somar*; soltar um Interruptor ou
   caixa de seleção liga o `checked` à variável. Usa os geradores de estado que
   já existem.
4. **Arrastar a ponta da seta** para outra página muda o destino; **selecionar a
   seta e apertar Delete** remove o `onClicked`.
5. **Aparência da linha:** contínua para navegar, tracejada para diálogo e
   folha inferior (a mesma legenda do FlutterFlow: "Navigate" e "Bottom Sheet /
   Custom Dialog").

**Limite:** o uStudio só edita a seta quando o `onClicked` é do formato que ele
mesmo escreve (a mesma premissa de linha do `destinos_push`). Um handler escrito
à mão com várias linhas continua aparecendo no mapa, mas só se edita no código.

### Feito (2026-11-14)

- **Passo 1 (puxar a alça até uma página):** alça ● em cada Button, ListItem e
  ComboButton da miniatura; soltar sobre uma página chama `ligar_pagina`,
  que troca o `push` do handler e mantém o resto do código. Núcleo: nova
  operação `ReplaceHandler`. Testes `ligar_pagina_troca_o_destino_e_desfaz`
  e os do `replace_handler`.
- **Passo 2 (soltar no vazio):** menu "Nova página aqui" (`nova_pagina_ligada`).
  O menu também cria **Diálogo** e **Folha inferior** (`novo_overlay_ligado`):
  o objeto nasce na raiz da página e o botão passa a abri-lo; teste
  `novo_overlay_ligado_cria_dialogo_e_folha_e_o_botao_abre`.
- **Passo 4:** o destino muda puxando a alça de novo (o `push` antigo sai); em
  vez de "selecionar a seta e Delete", a seta ganhou um **×** (mais fácil de
  achar no mapa). Testes `desligar_pagina_tira_o_push_e_o_handler_vazio` e
  `navegacao_a_mao_nao_e_reescrita`.
- **Passo 3 (variáveis):** feito na 0.3.0 (antecipado da 0.3.1). Chips por
  página no Mapa; "+" cria `property bool|int|real|string` na raiz; soltar a
  alça de um botão num chip escreve alternar/definir/somar/zerar/limpar no
  handler, e Interruptor ou Caixa de opção amarram o `checked` nos dois
  sentidos. Testes `criar_variavel_declara_na_raiz_e_recusa_nome_ruim`,
  `ligar_variavel_escreve_a_acao_no_handler` e `ligar_variavel_amarra_o_checked`.
  Limites: só variáveis da própria página; ações fixas (somar 1, não "somar N").
- **Passo 5 (linha tracejada para diálogo/folha):** o objeto e a ligação já existem (acima); a seta tracejada no Mapa fica para a 0.3.1.
- O aviso depois de cada gesto já mostra a linha escrita (§4, "Escrevi isto").

> A imagem 4 citada na conversa não chegou (só três imagens). Se for o
> protótipo do Figma, o desenho acima serve; me mande de novo para ajustar.

### Aceite

Teste de interface: puxar do botão até a página altera o arquivo e a seta
aparece; Desfazer desfaz; soltar no vazio abre o menu; Delete remove.

---

## 4. Melhorias que entram junto, para ensinar

- **"Escrevi isto."** Depois de cada gesto, um aviso curto mostra a linha que
  foi gravada, com **[Ver no código]**. É assim que a pessoa aprende QML sem
  estudar.
- **Primeiro app guiado.** No Início, um modelo "App com 3 páginas" com uma
  lista de passos: criar a página, ligar o botão, rodar.
- **Erros que dizem o que fazer.** O Ambiente já mostra "falta X + [Copiar o
  comando]"; estender o mesmo padrão ao ▶ Rodar e ao Empacotar.
- **Modelos de página** (Login, Lista, Detalhe, Configurações) com os
  componentes do Lomiri.

---

## 5. Snap

### Por que

Chega a mais máquinas (o `.deb` pede Ubuntu 24.04 ou mais novo, `libc6 >= 2.39`;
o snap leva as bibliotecas), atualiza sozinho e aparece na Snap Store. O
`clickable` já é distribuído como snap.

### Decisões

- **S1. Confinamento `classic`.** O uStudio precisa do computador do usuário:
  `/dev/kvm`, `qemu`, `docker` e `clickable` (▶ Rodar e Empacotar), `ssh` e as
  chaves em `~/.ssh`, `gio trash`, `xdg-open`, e abre qualquer pasta de projeto.
  Em confinamento estrito, um snap não chama o Docker nem o `clickable` de
  outro snap, e cada acesso viraria uma interface a conectar. Ferramentas de
  desenvolvimento costumam pedir `classic`. **Depende de aprovação manual da
  Snap Store**: abrir o pedido no fórum do Snapcraft com esta justificativa
  *cedo*.
- **S2. Base `core24`.** Qt 5.15 e os módulos do Lomiri entram por
  `stage-packages` (`libqt5qml5`, `libqt5quick5`, `qml-module-lomiri-components`,
  `qml-module-qtquick2`, `qml-module-qtquick-controls2` e as bibliotecas que o
  `ldd` do binário pedir).
- **S3. Fora do snap:** `qemu-system-x86`, Docker e `clickable` ficam no
  computador; o Ambiente já avisa quando faltam.
- **S4. O catálogo não muda de lugar:** o programa acha `share/ustudio/catalog`
  ao lado do `bin/`; dentro do snap isso é `$SNAP/usr/share/ustudio/catalog`.
- **S5. O `.deb` continua.** Os dois coexistem; o snap vira o recomendado quando
  estiver estável.
- **Nome:** `ustudio` está livre na Store (`snap info ustudio` → "no snap found",
  em 2026-11-14). Falta registrar.

### Riscos a medir antes de prometer

- **OpenGL.** O Lomiri exige OpenGL ([limitacoes.md](../doc/limitacoes.md)). Um
  snap classic com base `core24` usa o Mesa de dentro do snap; GPU NVIDIA com
  driver proprietário pode falhar. Medir em Intel/AMD e em NVIDIA.
- **Plugins do Qt** (`xcb`, `wayland`), fontes e tema de ícones dentro do snap.
- **Rust estável:** o projeto usa um `rustc` recente; a Rust do `apt` pode ser
  velha. O rascunho usa `rust-channel: stable`.

### Estado

**Construído e testado em 2026-11-14** (`snapcraft` 9.2.1 + LXD): o app abre em
Wayland, X11 e tela virtual com uma Intel Arc B580; o Ambiente enxerga as
ferramentas do computador. Detalhes e armadilhas em
[packaging/snap/README.md](../packaging/snap/README.md). Falta o pedido do
`classic` na Snap Store (o texto está no roteiro), testar outras GPUs e achar
os 3 ícones do tema do Lomiri que não aparecem.

### O que só você pode fazer (precisa de `sudo` ou de conta)

```bash
sudo snap install snapcraft --classic
sudo snap install lxd && sudo lxd init --auto       # o snapcraft constrói dentro do LXD
snapcraft login && snapcraft register ustudio        # reserva o nome
# pedido de classic: fórum do Snapcraft (categoria "store-requests")
```

Depois, `snapcraft` na raiz do repositório gera `ustudio_<versão>_amd64.snap`;
`sudo snap install --dangerous --classic ustudio_*.snap` instala para teste.

### Aceite

O mesmo teste de fumaça do `.deb`: instalar o `.snap` e abrir o Designer com um
projeto em tela virtual, e o Ambiente mostrar ✔ nos itens que o computador de
teste tem.

---

## 6. Correções pendentes das auditorias (entram na 0.3.0)

Estado em 2026-11-14:

1. **Feito.** "Voltar a uma foto" e "Salvar foto" rodam em segundo plano
   (`operar` ganhou os tipos `foto` e `voltar`). Pegou também uma regressão
   minha: o `savevm` com prazo de 120 s rodava na thread da janela.
2. **Feito.** Renomear página ou componente é tudo ou nada
   (`trocar_e_depois`): o texto novo de cada arquivo é conferido antes de
   gravar, e se o `rename` final falhar o que já foi reescrito é desfeito.
3. **Feito.** O registro de processos do Console tem trava entre janelas
   (`<registro>.lock`, `File::lock`); o teste com 8 threads falhava sem ela.
4. **Coberto.** Apagar uma página já avisa quem a abre no primeiro ×, e o que
   sobrar aparece como "destino quebrado" no Mapa, onde o × da seta tira a
   navegação.
5. **Verificado, sem mudança.** Lendo o código do `clickable` 8.10: projeto
   `builder: pure` (os que o uStudio cria) usa sempre `arch: all`, no `build` e
   no `desktop`, então o diretório gerado bate com o que o `desktop
   --skip-build` espera. Só diverge se o usuário forçar `default_arch` de
   outra arquitetura na configuração do clickable.
6. **Causa achada.** Os pipelines do GitLab falham antes de rodar qualquer
   job: "Identity verification is required in order to run CI jobs" (a conta
   precisa de verificação de identidade no gitlab.com). O YAML é válido
   (`glab ci lint`). Depende de você verificar a conta.
7. **Aberto.** O teste `app_fechado_avisa_e_libera` falhou uma vez sem causa
   conhecida (já mostra o log se falhar de novo).
8. **Aberto.** A imagem do emulador não tem checksum nem assinatura (a UBports
   não publica).
9. **Aberto.** Importar projeto com a interface toda no arquivo de entrada.

## 7. Limpeza dos documentos e das issues

- [x] `tasks/plan.md` e `tasks/todo.md` marcados como históricos.
- [ ] Fechar no GitHub as issues #52, #56, #57, #58 e #59 (M10 e M11, entregues
  nas versões 0.2.x) e a #23.
- [ ] Abrir uma issue por item das seções 1, 3, 5 e 6, com o marco "0.3.0".
- [ ] Criar o `CHANGELOG.md` (hoje as notas ficam só no `MANIFESTO.md` e no GitLab).
- [ ] A cada item entregue, atualizar `doc/telas.md`, `doc/propriedades.md` e
  os dois README **no mesmo commit**.

## O que foi medido para escrever este plano

- Tamanhos de `Column`, `Row` e `ColumnLayout` (tabela da §1): `qmlscene`
  offscreen com o Qt 5.15 desta máquina.
- `qml-module-qtquick-layouts` entre as dependências de
  `qml-module-lomiri-components`: `apt-cache depends`.
- Nome `ustudio` livre na Snap Store: `snap info ustudio`.
- **Não medido:** o snap em si (não há `snapcraft` aqui), o comportamento com GPU
  NVIDIA e a aprovação do `classic`.
