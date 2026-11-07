# ustudio-consulta/src

## Overview
Dados da consulta de hexagramas para a página QML. `lib.rs` carrega o dataset `consulta/hexagramas.toml` e expõe `consultar` + `protocolo`; `bridge.rs` publica o QObject `PonteConsulta` com o invokable `consultar(numero)` no formato em pipe.

## Interface
- [lib.rs:Linha](lib.rs) — `Yin`, `Yang` (da base ao topo)
- [lib.rs:Hexagrama](lib.rs) — `numero`, `nome`, `original`, `julgamento`, `linhas`
- [lib.rs:carregar](lib.rs) — `carregar(caminho) -> Vec<Hexagrama>` a partir de `[[hexagrama]]`
- [lib.rs:consultar](lib.rs) — `consultar(lista, numero) -> Option<&Hexagrama>`
- [lib.rs:protocolo](lib.rs) — `"ok|nome|original|julgamento|yin,yang,…"`
- [bridge.rs:ponte_consulta](bridge.rs) — módulo da ponte `RustQt`
- [bridge.rs:PonteConsultaRust](bridge.rs) — `struct PonteConsultaRust` (sem estado)
- [bridge.rs:ARQUIVO](bridge.rs) — `concat!(CARGO_MANIFEST_DIR, "/../../consulta/hexagramas.toml")`
- [bridge.rs:consultar](bridge.rs) — `consultar(numero) -> QString` (`"ok|…"` ou `"erro: …"`)

## Invariants
- Cada `[[hexagrama]]` tem exatamente 6 `linhas`, cada uma `yin` ou `yang`; outra coisa é erro ([lib.rs:carregar](lib.rs)).
- `consultar` só devolve `Some` para `numero` 1–64 presente na lista; fora disso a ponte responde `"erro: sem hexagrama {n} (1–64)"` ([lib.rs:consultar](lib.rs), [bridge.rs:consultar](bridge.rs)).
- O formato em pipe (ordem `nome|original|julgamento|linhas`, linhas da base ao topo) é detalhe interno da ponte, não vocabulário ([bridge.rs:ponte_consulta](bridge.rs)).

## Side Effects
- Leitura de disco a cada chamada: a ponte relê o dataset via `carregar(ARQUIVO)` ([bridge.rs:consultar](bridge.rs)).
- Sem escrita, sem rede, sem processo.

## Verification
- Run: `cargo test`
