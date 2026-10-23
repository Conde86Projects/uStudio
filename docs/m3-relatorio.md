# M3 — Designer completo: relatório de fechamento

Branch `m3-designer` (sobre o `main` com M1+M2). O Designer ganha as
ferramentas de autoria sobre o canvas real: editor de código, busca
global, cores do projeto + temas, verificador de padrões, modo teste,
rodar no alvo (`clickable desktop`) e a dívida M2 do storyboard +
navegar. Sem dependência nova (`clickable` já era alvo).

## Tarefas

- **T37** — editor de código (`Historico::substituir`, `codigo_*`,
  `Codigo.qml`, autosave 1,5 s, conflito com edição externa,
  clique↔código pela mira no conteúdo). Demo achou span invertido na
  mira (trocado `<=` por `>`).
- **T38** — busca global (`busca_em` + `ponte.busca` + `Busca.qml`,
  Ctrl+K, Escape; primeiro motivo por ordem id/tipo/texto/cor/página/ação,
  máx 50; `pendente` na volta do `Loader`).
- **T39** — cores do projeto + seletor de tema (`RenameProperty`,
  `tema_*`/`base_*`, `Tema.qml`, Ambiance/SuruDark; cor nova é
  `property color`; rename em duas fases valida tudo antes de gravar).
  Demo achou swatch com `parent.nomeItem` (`item.nome`) e `Theme.*`
  que não resolve na prévia do canvas (só aviso, arquivo certo).
- **T40** — verificador de padrões (`style_rules.rs`, 5 regras,
  `padroes_*`, corrigir via `SetProperty` desfazível, ignorar em
  `.ustudio/designer.json` sem tocar o código).
- **T41** — modo teste (`teste_fonte` com a `Main.qml` real do staging,
  abas Canvas/Teste, Esc volta, arrasto travado; sem `SelectionLayer`
  no teste). Demo provou round-trip LoginPage→Sobre→LoginPage.
- **T42** — rodar no alvo (`rodar.rs`: `checar_tudo` lê o disco,
  `clickable desktop` destacado com PID/log, falha cedo vira erro com a
  cauda, erro-sintaxe abre a página na linha via `codigo_ler_pagina`
  sem reestagiar e com o salvar travado). Demo achou: `abrir_pagina`
  não serve para página quebrada (reestagia e recusa) e 2,15 não roda
  no container 20.04 (Qt 5.12 — amostra demo usa 2,12).
- **T43** — storyboard + navegar/voltar (`storyboard.rs`: nós, todas as
  setas `push` do handler, `↩` de `pop`, alertas destino-quebrado,
  inalcançável e sem saída; `navegar_em` idempotente; aba Mapa
  somente leitura, caixa abre a página, rótulo seleciona o botão, Esc
  volta). Demo achou: só o primeiro `push` era lido (agora todos) e a
  barra/faixa/editor eram branco sobre branco (fundo escuro mínimo;
  resto dos painéis segue invisível — dívida anotada).

## Como verificar

Gates (todos verdes no fechamento): `cargo fmt --all`,
`cargo clippy --workspace --all-targets`, `cargo test --workspace`
(núcleo 56 + app 30), `qmllint`, boot offscreen limpo.

Demos ao vivo com mouse de verdade (Xvfb + xdotool, logs + pixels +
arquivo, projetos em `/tmp/demo/t37`–`t44`): T37 (clique→código,
autosave, recusa com linha); T38 (Ctrl+K, Escape); T39 (Ambiance,
criar, pintar, renomear, usos); T40 (painel após correção, ignorar);
T41 (Teste ida/volta, arrasto travado, Esc); T42 (quebra→código na
linha, desktop roda com PID/janela, já-rodando, saiu-cedo ×2, sem
binário); T43 (navegar cria seta, voltar dá `↩`, Temp apagado vira
destino quebrado em vermelho, clique abre/seleciona); T44 (passeio
código→busca→Teste→Mapa→Rodar sem travar).

## Decisões e limites

- Sem geração de código no Rodar: roda exatamente os arquivos do disco
  (`clickable desktop`); pré-checagem lê o disco, não o estado.
- Quebra externa trava a edição até corrigir fora (`conferir`); app não
  abre com página quebrada no boot (recusa, regra M1).
- Sem botão Parar: segunda chamada recusa (`já rodando`); parar é matar
  o PID (anotado para T43+/M4).
- Storyboard não desenha miniatura fiel (caixa com nome/itens) nem
  reposiciona nós (fila fixa, faixas de seta) — suficiente para ler o
  fluxo 6; arrastar miniatura segue fora (era M3, não coube).
- Renomear página atualizando `push` (T35) segue aberto.
- Riscos p/ M4: painéis esquerda/direita ainda branco sobre branco
  (só barra, faixa e editor têm fundo); `Theme.*` só avisa na prévia;
  corpus subrepresenta criação pura (herdado do M2).

## Para juntar

Commits `e365b9d..dbe1cbc` (T37–T43 + este relatório vai em commit
próprio) revisados neste branch, sem push. Falta a sua aprovação +
`git merge --ff-only` + push — diga `go` que eu junto, ou aponte o que
ajustar.
