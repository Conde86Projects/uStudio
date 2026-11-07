# app

## Overview

Binário PoC do canvas (`ustudio-app-poc`, cxx-qt/Qt 5): registra a ponte Rust no QML, faz staging da amostra ou do uDecibel em `/tmp/ustudio-canvas` e abre a casca. Excluído do workspace Cargo raiz (`exclude = ["poc/app"]`); build e teste rodam dentro de `poc/app`.

## Interface

- [Subdiretório src](./src/README.md) — lógica Rust: ponte, staging, entrada, observador.
- [Subdiretório qml](./qml/README.md) — casca QML: janela, seleção, cor, paleta, testes.
- [Cargo.toml:ustudio-app-poc](Cargo.toml) — pacote binário (`cxx`, `cxx-qt`, `ustudio-core`).
- [build.rs:CxxQtBuilder](build.rs) — módulo QML `com.ustudio.ponte` com `main.qml`, `SelectionLayer.qml`, `ColorPanel.qml`, `Palette.qml` e `src/bridge.rs`.

## Invariants

- `poc/app/target` é artefato de build (gitignore/binário): nunca documentado como contrato.
- Modos por ambiente: `USTUDIO_MODO` (`sample`|`udecibel`), `USTUDIO_LOADER` (`on`|`off`).
- Staging falha rápido: modo/loader desconhecido ou original alterado aborta com `exit(1)`.

## Side Effects

- Build gera `qrc`/`cxxqt` sob `target/` (excluído).
- Execução escreve `/tmp/ustudio-canvas` e abre janela Qt.

## Verification

- Run: `cargo test` (dentro de `poc/app`; excluído do workspace Cargo raiz).
