# crates

## Overview
Workspace Rust do uStudio (`Cargo.toml` na raiz, `resolver = "2"`): `ustudio-core` (motor), `ustudio-cli` (CLI), `ustudio-app` (Designer) e `ustudio-consulta` (app de consulta). Cada pacote documenta seu contrato no próprio `README.md` abaixo.

## Subdirectories & Boundaries
- ustudio-core/src: [README](./ustudio-core/src/README.md) — motor: QML mínimo, catálogo, loja, VM/build
- ustudio-cli/src: [README](./ustudio-cli/src/README.md) — CLI `inspect`/`check`/`edit` sobre o núcleo
- ustudio-consulta/src: [README](./ustudio-consulta/src/README.md) — dataset de hexagramas + ponte `PonteConsulta`
- ustudio-consulta/qml: [README](./ustudio-consulta/qml/README.md) — páginas `Consulta`/`Harness`
- ustudio-app/src: [README](./ustudio-app/src/README.md) — Designer: staging, sessão, pontes, QEMU, empacotar
- ustudio-app/qml: [README](./ustudio-app/qml/README.md) — painéis QML do Designer via pontes Rust
