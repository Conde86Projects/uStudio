# Auditoria 001 — Conformidade do código com a documentação oficial

*Issue-mãe: #1 · Costuras S1+S2 · Somente leitura (nenhum comportamento alterado)*

Premissa vigente: Mormacil fora — nenhum retorno do tema; alvo de conformidade é o padrão oficial (Suru/[padroes-ut.md](padroes-ut.md), Lomiri).

## Escopo e método

Confronto do código com [GLOSSARY.md](../GLOSSARY.md) (`Função`, `Botão`, `Página`, `Sessão de edição`), [GLOSSARY-MAP.md](GLOSSARY-MAP.md) (D1/D4/D5) e [consulta.md](consulta.md) (`Hexagrama`).

- S1: `qml-source` (parse, document, handlers, storyboard) + corpus (`crates/ustudio-core/tests/corpus.rs`, `tests/fixtures/parse/`).
- S2: `style-rules` (`style_rules.rs`) + `catalog/*.toml`.
- Lidos ainda: interface do Designer (`crates/ustudio-app/qml/`), backend `ustudio-app` (bridge, stage, sessao, observar, projeto, rodar) e `poc/app/qml/`.

## Em conformidade (evidência, sem ticket)

| # | Achado | Evidência |
|---|---|---|
| C1 | Zero Mormacil no código | `grep mormacil` em `crates/` (`*.rs`, `*.qml`, `*.toml`): 0 ocorrências. O `doc/tema-mormacil.md` já foi removido do projeto (plano M0 responde que o tema entra só como overlay privado fora do repo). Restam só notas históricas em `tasks/` (ticket filho 5). |
| C2 | Zero `hexagrama` na ferramenta | Ocorrências só no glossário (ponteiro) e em `doc/consulta.md`. D1/D4 respeitados. |
| C3 | Catálogo alinhado | `catalog/*.toml` sem `acao/tela/mormacil`; `Button.toml` (`label = "Botão"`, sinal `clicked`), `Page.toml` (`label = "Página"`, molde `Page` com `title`). |
| C4 | Criar Página usa o molde do catálogo | `stage.rs::criar_em` lê `molde_com_id("Page")`, valida `qml/pages/`, importa Lomiri por omissão. Convenção `qml/pages/Nome.qml` + raiz `Page` respeitada no backend, bridge (`abrir_pagina`) e projeto. |
| C5 | Sessão de edição coerente | `Historico` (pilha por arquivo, `qml_source/historico.rs`) é usado por `sessao.rs` (ordem global entre arquivos). Sem duplicação: é a `Sessão de edição` do glossário (um desfazer único, travada com erro de sintaxe). |
| C6 | Storyboard lê navegação dos handlers | `storyboard.rs` extrai `push`/`pop` com alertas (`push_sem_destino_valido_ignora`, `mapa_com_setas_e_alertas` verdes). Modelo de `doc/designer.md` implementado para os apps do usuário. |
| C7 | `rótulo` como texto puro está correto | `poc/app/qml/main.qml`: "faixa com o rótulo" — texto que só mostra, sem clique. Uso conforme o glossário. O problema é só o `rótulo` **clicável** (D3). |
| C8 | `Tela` para as telas T0–T7 está correto | `telas.md`/`fluxos.md` usam `Tela` para as telas do próprio uStudio — exatamente a reserva do glossário. |

## Divergências (uma por ticket filho)

| # | Grupo | Onde | Esperado | Encontrado |
|---|---|---|---|---|
| D1 | `Ação`→`Função` no código | `Acoes.qml` (painel, `adicionar_acao`, "Ação … criada"), `bridge.rs:121,456` (`adicionar_acao`), `stage.rs` (`acao`, `acao_em`, "Ação Navegar/Voltar", "ação sumiu do mapa", busca por "página e ação"), `Busca.qml:4` ("página ou ação") | `Função` (handler/`function`; `stage.rs:2163` já diz "funções que os botões chamam") | `Ação` (apelido evitado) em QML, Rust e strings |
| D2 | `staging`→`Sessão de edição` no código | `stage.rs`, `bridge.rs` ("Versão do staging", "URL do Main.qml do staging", "erro: staging ausente"), `observar.rs` ("reestaging"), `sessao.rs:6` ("não sabe nada de staging") | Termo do glossário; strings visíveis ("staging ausente") não podem vazar o termo evitado | `staging` em nomes, comentários e mensagens de erro |
| D3 | `rótulo` clicável | `Storyboard.qml:42,166-178` (role `rotulo`, Text + MouseArea que seleciona o botão), `Arvore.qml:26-46`, `Busca.qml:42-123`, `Propriedades.qml:79,151` (roles `rotulo`) | `Rótulo` só mostra texto, não recebe clique | Textos clicáveis chamados de `rótulo` |
| D4 | Shell sem Lomiri/Button | `crates/ustudio-app/qml/*.qml`: só `import QtQuick` (+`Window`), raiz `Window` em `main.qml`, barra e painéis em `Text`+`MouseArea` (Canvas/Teste/Mapa/Buscar/Rodar, `Paginas.qml`, `Acoes.qml`) — zero `Button`, zero `Lomiri` | `doc/arquitetura.md` §1: QML+Lomiri "escolhido para os dois" (apps e próprio uStudio); padrão oficial Suru | Shell em QtQuick puro; PoC `poc/app/qml` usa `Lomiri.Components 1.3` |
| D5 | `ação`/`tela` nos docs + higiene Mormacil | `designer.md` ("storyboard calculado pelas ações", "Cada ação do Designer", "Adiciona ação Navegar para"), `telas.md:28`, `fluxos.md:10`, `arquitetura.md:13`, `padroes-ut.md:33`, `emulador.md:5`; `designer.md:7` ("botão novo para a tela" — página do app); `tasks/plan.md`, `todo.md`, `prompt-*.md` (notas operacionais Mormacil) | `Função` no lugar de `ação` onde for conceito do usuário; `Página` para páginas do app; Mormacil fora dos docs/de acordo com a premissa | Termos legados espalhados; notas Mormacil pendentes de remoção/arquivo |
| D6 | Regras fora de `rules/*.toml` (baixa) | `style_rules.rs` implementa as regras de `padroes-ut.md` §10 inline; pasta `rules/` não existe, contra o mapa de módulos | Regras em `rules/*.toml` (data-driven) ou corrigir `arquitetura.md` | Drift doc↔código; não afeta comportamento |

Notas de escopo: D2 tem lacuna de modelo — a cópia que o canvas carrega (`staging`) não tem termo canônico (`Sessão de edição` cobre os docs em edição, não a cópia). Não inventar termo aqui; registrar para `/domain-modeling`. Handlers não-`onClicked` (`onAccepted`, `onTextChanged`, `onTriggered`, `onPressed`, `Component.onCompleted`…) são sinais próprios dos componentes — uso correto, sem ticket. `qml/pages/` não existe neste checkout (o QML auditado é o da ferramenta); documentos A–Z dos 64 hexagramas não existem em `doc/` — premissas confirmadas, sem ticket.

## Verificação

- `cargo test --workspace`: **57 passed, 0 failed** (nada foi alterado; base verde registrada).
- Buscas de evidência: `mormacil` 0 em `crates/`; `hexagrama` 0 na ferramenta; `Button {` 0 e `Lomiri` 0 em `crates/ustudio-app/qml/`; `pageStack` 0 no shell (navegação por `modo` + `Loader`).

## Tickets filhos

Um por linha D1–D6, cada um com `Part of #1`, evidência e critério de pronto verificável.
