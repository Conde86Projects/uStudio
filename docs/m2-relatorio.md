# M2 — canvas real (`ustudio-app`): relatório de fechamento

Branch `m2-canvas` (sobre o `main` com M1). App Qt/Lomiri real (`cxx-qt`) que
abre um projeto clickable, mostra a página no canvas e edita de verdade
(clique, arrasto, paleta, propriedades, ações, páginas, desfazer,
observador). Sem `USTUDIO_TEST_*`, sem dependência nova.

## Tarefas

- **T27** — `ustudio-app` abre a amostra no canvas (staging versionado +
  `Host.qml`, sem cache do motor).
- **T28** — abrir projeto e lista de páginas (`clickable.yaml`, framework,
  inicial, faixa de recusa).
- **T29** — canvas real com tolerância (selecionar, mover com linha de
  soltura, `indice_soltar`, recusa fora). Demo achou 2 bugs: recarga
  quebrava o vínculo `source` (canvas preto) e texto preto no fundo preto.
- **T30** — árvore da página (pré-ordem, clica e seleciona).
- **T31** — paleta (10 componentes, arrastar insere; acento ordena por byte:
  a peça 3 é a Caixa de opção).
- **T32** — propriedades (texto cita+escapa, número valida, bool estrito,
  cor; sem espelhar valor atual).
- **T33** — ações (lista `sinais_de`, cria handler vazio idempotente via
  `SetHandler`; fecha o risco `clicked`→`onClicked` da revisão M1).
- **T34** — observador (hash por arquivo, sem deps, porta do POC) + desfazer
  (`Historico` do M1, pilha por arquivo, ordem global) + trava (arquivo
  quebrado recusa edição visual).
- **T35** — páginas (criar do molde `Page` com imports da aberta e `id` do
  arquivo; apagar protege a última, remarca a inicial e cai para a primeira).

## Como verificar

Gates (todos verdes no fechamento): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets`, `cargo test --workspace`
(núcleo 48 + app 16, incluindo corpus com fetch), boot offscreen da amostra
e do uDecibel sem erro QML.

Demos ao vivo com mouse de verdade (Xvfb + xdotool, cópia fresca por fase,
logs + pixels + arquivo): T29 (clique, mover, snap 6 px, recusa 30 px);
bloco T30–T33 (árvore→canvas, paleta→insert, props→arquivo, ação→scaffold);
T34–T35 (edição externa→`mudou`, quebra→`quebrou`+trava nas duas camadas,
conserto→destrava, Desfazer→arquivo volta, criar→`ok|Ajuda.qml`,
apagar→`ok|LoginPage.qml`).

## Decisões e limites

- Motor nunca recusa prop desconhecida (avisa stderr); UI valida texto,
  número e bool antes.
- Sem undo de criar página; desfazer atravessa arquivos pela ordem global;
  edição externa zera só a pilha do arquivo.
- Painel mostra edição, não espelha valor; código do handler o usuário
  escreve depois (editor de código = M3).
- Criar exige `Nome` ASCII (`Page` não entra — é raiz); apagar recusa a
  última e a fora de `qml/pages`.
- Validação cruzada T33: QML `clicked` vira `onClicked` no `catalog`.
- Riscos p/ M3: `SelectionLayer` só conta eixo y no `soltar::indice`
  (limite anotado); corpus subrepresenta criação pura (`rng.abaixo(100)`).

## Para juntar

Commits `d7c3b7d..73bbc24` + `2f2a690` (T34) + `73bbc24` (T35) revisados
neste branch, sem push. Falta a sua aprovação + `git merge --ff-only` +
push — diga `go` que eu junto, ou aponte o que ajustar.
