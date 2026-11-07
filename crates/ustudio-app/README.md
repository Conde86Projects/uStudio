# ustudio-app

## Overview
Binário do Designer (`ustudio-app`, Qt 5 + cxx-qt): staging versionado do canvas, sessão de edição com desfazer global, ~150 invokables da ponte para o QML e painéis satélite (ambiente, config, console, dispositivos, início), QEMU/dispositivos, empacotar/rodar e console. Detalhes em `src/` (Rust) e `qml/` (UI); `tests/` é só teste e está fora do contrato.

## Subdirectories & Boundaries
- Lógica Rust: [src](./src/README.md) — staging, sessão, pontes, geradores, QEMU, empacotar, console.
- UI QML: [qml](./qml/README.md) — painéis do Designer via pontes Rust.
