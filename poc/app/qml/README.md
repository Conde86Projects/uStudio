# app/qml

## Overview

Casca QML do canvas PoC: janela, faixa de rótulo/aviso, paleta de inserção, painel de cor, camada de seleção/clique e timers de teste e observação.

## Interface

- [main.qml:janela](main.qml) — `Window` raiz ("uStudio Canvas"); carrega `ponte.pagina` no `Loader`, reage a `onPaginaChanged` sem limpar cache do motor.
- [main.qml:Ponte](main.qml) — instância `ponte` (id `ponte`) ligada ao QObject Rust.
- [main.qml:carregador](main.qml) — `Loader` da página instrumentada (`Host.qml` da versão atual).
- [main.qml:vigia](main.qml) — `Timer` de 250 ms que chama `ponte.conferir()` (observador da pasta).
- [main.qml:esperaLayout](main.qml) — `Timer` de 500 ms que avança as fases dos auto-testes.
- [main.qml:acharPorNome](main.qml) — busca item por `objectName` na árvore carregada.
- [main.qml:clicarNaChave](main.qml) — auto-clique no centro via caminho do clique real.
- [main.qml:rodarTeste](main.qml) — confere `ponte.rotulo === ponte.esperado` (`TEST-CLICK`).
- [main.qml:passoCor](main.qml) — auto-teste de cor em fases (seleciona, aplica, confere, desfaz).
- [main.qml:passoSoltar](main.qml) — auto-teste de soltar da paleta em fases.
- [main.qml:iniciarArrasto](main.qml) — inicia arrasto com fantasma visível.
- [main.qml:moverArrasto](main.qml) — move fantasma + linha de inserção.
- [main.qml:terminarArrasto](main.qml) — solta sobre a página ou cancela fora dela.
- [main.qml:cancelarArrasto](main.qml) — esconde fantasma/linha e publica o motivo no rótulo.
- [main.qml:aoCarregar](main.qml) — trata `paginaOk === false` (desfaz automático quando `editouAgora`).
- [SelectionLayer.qml:selecao](SelectionLayer.qml) — `MouseArea` de seleção (`alvo`, `ponte`, sinal `editou`).
- [SelectionLayer.qml:escolher](SelectionLayer.qml) — item instrumentado (`us:`) mais interno sob o ponto.
- [SelectionLayer.qml:cliqueEm](SelectionLayer.qml) — resolve e publica `chave` + `rotulo`.
- [SelectionLayer.qml:posicaoSoltar](SelectionLayer.qml) — contêiner (`Column`/`Row`) sob o ponto.
- [SelectionLayer.qml:indicePara](SelectionLayer.qml) — posição entre irmãos marcados (centro como fronteira).
- [SelectionLayer.qml:pontoPara](SelectionLayer.qml) — ponto da fronteira do índice.
- [SelectionLayer.qml:soltarEm](SelectionLayer.qml) — chama `ponte.inserir_botao`, seleciona o botão novo.
- [ColorPanel.qml:painel](ColorPanel.qml) — painel de cor (`ponte`, sinal `editou`, `ativo`).
- [Palette.qml:paleta](Palette.qml) — paleta com a peça `Botão` arrastável (`casca`, alias `peca`).

## Invariants

- O botão embaixo nunca recebe o clique: a `SelectionLayer` aceita o clique na camada.
- `ativo` do painel exige seleção com `color`: `ponte.chave !== ""` e `ponte.aceita_cor(ponte.chave)`.
- Soltar só insere dentro de `Column`/`Row`: fora da página ou sem contêiner cancela com motivo no rótulo.
- Clique simples na peça não insere: arrasto menor que `units.gu(1)` cancela.
- Recarga sempre via URL nova (`v<N>`): nenhuma dependência de `clearComponentCache`.

## Side Effects

- QML `print` de diagnóstico: `QML CARREGOU`, `PAGINA:`, `CLIQUE:`, `COR:`, `SOLTAR:`, `ARRASTO:`, `TEST-CLICK:`, `TEST-COR:`, `TEST-SOLTAR:`, `OBSERVAR:`, `RECUSADA:`.
- `Qt.quit()` ao fim de cada auto-teste.
- `Ctrl+Z` chama `ponte.desfazer()` (grava no disco via Rust).

## Verification

- Run: `cargo test` (a partir de `poc/app`; `poc/app` é excluído do workspace Cargo raiz — rode dentro de `poc/app`).
