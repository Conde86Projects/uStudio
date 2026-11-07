# ustudio-consulta

## Overview
App de exemplo da consulta de hexagramas (I Ching): dataset em `consulta/hexagramas.toml`, lógica e ponte `PonteConsulta` em `src/`, páginas QML em `qml/`. Motor genérico do uStudio, sem vínculo com o Designer além da ponte.

## Subdirectories & Boundaries
- Dados e ponte: [src](./src/README.md) — `carregar`, `consultar`, `protocolo`, `PonteConsultaRust`.
- Páginas QML: [qml](./qml/README.md) — `Consulta` e `Harness` (teste offscreen).
