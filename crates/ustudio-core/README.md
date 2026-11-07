# ustudio-core

## Overview
Motor do uStudio (biblioteca): edição mínima de QML (`qml_source`: parse, `EditOp`, patch, histórico), catálogo de componentes (`catalog`), verificador da loja (`loja`) e storyboard/estilo. Consumido por `ustudio-app`, `ustudio-cli` e `ustudio-consulta`; `tests/` é só teste e está fora do contrato.

## Subdirectories & Boundaries
- Fontes: [src](./src/README.md) — `catalog`, `loja`, `qml_source` (`document`, `edit`, `parse`, `patch`, `historico`, `instrument`, `storyboard`, `style_rules`, `soltar`).
