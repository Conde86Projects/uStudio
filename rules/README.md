# rules

## Overview

Data-contract package: five small TOML files declaring QML style
validation rules. Each file carries a rule `id` plus its match
configuration. The rule engine lives in
`crates/ustudio-core/src/qml_source/style_rules.rs` and consumes
these contracts; this directory holds only the declarative side.

## Interface

| Contract | Rule `id` | Keys |
| -------- | ---------- | ---- |
| [cor-fixa.toml](./cor-fixa.toml) | `cor-fixa` | [cor-fixa.toml: propriedades](./cor-fixa.toml) (`color`, `backgroundColor`), [cor-fixa.toml: papeis](./cor-fixa.toml) (known lowercase hex without `#` → theme palette role, e.g. `"0e8420"` → `theme.palette.normal.positive`) |
| [dialogo-cores.toml](./dialogo-cores.toml) | `dialogo-cores` | [dialogo-cores.toml: tipo](./dialogo-cores.toml) (`Dialog`), [dialogo-cores.toml: botao](./dialogo-cores.toml) (`Button`), [dialogo-cores.toml: minimo](./dialogo-cores.toml) (`2`) |
| [fonte-px.toml](./fonte-px.toml) | `fonte-px` | [fonte-px.toml: contem](./fonte-px.toml) (`pixelSize`, `pointSize`) |
| [medida-px.toml](./medida-px.toml) | `medida-px` | [medida-px.toml: propriedades](./medida-px.toml) (`width`, `height`, `spacing`, `radius`), [medida-px.toml: contem](./medida-px.toml) (`margin`, `padding`) |
| [texto-sem-i18n.toml](./texto-sem-i18n.toml) | `texto-sem-i18n` | [texto-sem-i18n.toml: propriedades](./texto-sem-i18n.toml) (`text`, `label`, `title`, `placeholderText`) |

Rule meanings: `cor-fixa` flags hardcoded hex matching a theme role
(swap for the role); `dialogo-cores` warns on dialogs with two or
more colored buttons; `fonte-px` flags `font.pixelSize`/`font.pointSize`
(prefer `textSize`); `medida-px` flags bare numbers in measures
(prefer `units.gu`); `texto-sem-i18n` flags visible text without
`i18n.tr()`.

## Invariants

- Every file defines `id`, and `id` equals the file basename.
- `propriedades` lists are exact property names; `contem` lists are
  match substrings — the two keys are not interchangeable.
- `cor-fixa` hex keys are lowercase without `#`; `papeis` values are
  `theme.palette.*` roles.
- `dialogo-cores` `minimo` is a positive integer threshold on counted
  colored buttons.

## Side Effects

- ["None"] — static rule declarations; reading them performs no
  mutation, network, or disk writes.

## Verification

- Run: `cargo test`
