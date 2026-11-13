# placeholder

## Overview

Caixa cinza genérica do canvas (T8): representa tipos de plugin que o loader não conseguiu carregar (ex. `AudioBridge` nativo com `--loader off`).

## Interface

- [Placeholder.qml:typeName](Placeholder.qml) — nome do tipo não carregado (`"?"` por padrão).
- [Placeholder.qml:note](Placeholder.qml) — nota opcional (oculta quando vazia).

## Invariants

- Dimensão fixa: `units.gu(30)` × `units.gu(12)`, cinza `#808080`, opacidade `0.92`.
- `note` vazio esconde o segundo `Label`.

## Side Effects

- Nenhum: componente puramente visual, sem rede, disco ou estado global.

## Verification

- Run: `cargo test` (exercitado via `run-instrumented.sh --loader off` + binário `poc/app`, removido na 0.2.3; tag `v0.2.2`).
