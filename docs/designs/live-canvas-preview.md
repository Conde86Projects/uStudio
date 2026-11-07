# Live Canvas Preview + Explicit Color Precedence

*   **Author:** Conde86Projects
*   **Status:** Draft
*   **Date:** 2026-11-07

--------------------------------------------------------------------------------

## Overview

The uStudio visual Designer edits real QML for Ubuntu Touch apps, but the
property panel feels dead while typing: free-text fields only commit on Enter,
after a 0.8 s pause, or on selection change. Separately, a color the designer
sets can be restyled by the Suru theme, so white renders as dark and black
renders as light. This design makes the canvas feel live and makes explicit
color choices stick, without breaking parsing, history, focus, or theming.

## The Problem

Typing a property value shows nothing until commit, which breaks the
direct-manipulation loop the Designer promises: the user types blind, presses
Enter, and only then sees the result. Forcing per-keystroke commits is not the
fix, because every commit is a full-file parse, validation, atomic write,
versioned restage, canvas reload, and one undo step. And for color, there is no
defined precedence between a literal the user typed, a `theme.palette` Suru
role, an app `Theme.*` token, and the per-component `theme` override, so the
canvas resolves them ad hoc and the theme can silently override intent.

## Goals

*   Keystrokes in text, number, and color fields update the canvas preview with
    no Enter and no file write, for `Literal`, `Gu`, and `PaletteRole` values.
*   The file, undo history, and staging receive only complete valid values on
    the canonical commit gates (idle pause, Enter, focus-out, selection
    change, search change, tab switch, before undo).
*   An explicit color override applies to its single property slot in both
    themes, records the binding it displaced, and reverts in one click.
*   Existing theme and token bindings are never rewritten on open.
*   Pilot on two controls (one texto, one numero) of `Button` plus the hex
    sub-field of its color control, with measured focus retention, undo
    steps per edit, and restage time before wider rollout.

## Non-Goals

*   Per-keystroke file writes, version bumps, or undo entries.
*   A global explicit-beats-theme veto or any change to `cor-fixa` direction.
*   Migrating existing projects to a new color system.
*   Header, search, and code-tab behavior; live file or icon pickers.
*   Touching `Expression` (binding) values through the live path.

### Terminology

*   Value kinds: `Literal` (fixed value), `Gu` (grid-unit number),
    `PaletteRole` (theme role reference), `Expression` (binding: ternary,
    function call, or property reference — read-only for preview).
*   `tipo`: the catalog field type — `texto`, `numero`, `cor`, or `nome`.
*   Themes: SuruDark (dark mode), Ambiance (light mode).
*   `chave`: the instrumented item key (`objectName: "us:<arquivo>#<n>"`).
*   Pin: setting a literal, which detaches the slot. Revert: restoring the
    displaced binding and deleting the literal (superset of
    `voltarAoPadrao`), one click. Fixed: an explicitly pinned value.

## Open Questions

*   **Question 1 (answered)**: Invalid prefixes hold last-good in preview
    and are refused at commit — see the Technical Plan coercion table.
*   **Question 2**: What is the full property list covered by the color
    cascade (`color`, `backgroundColor`, plus which custom props), and what is
    its order against `gradient` and per-component `theme`?
*   **Question 3 (answered)**: Decided by author — Option A, Sidecar file
    (`ustudio.destacar.json`, schema v1); identity, merge, and repair rules
    are specified in the Technical Plan.

## Critical User Journeys (CUJs)

### CUJ 1: Live text preview while typing

*   **Given**: Designer open on a project, a `Button` selected, its `texto`
    field focused, canvas showing the staged page.
*   **When**: The user types `E`, `En`, `Ent`, `Entr`, `Entra`, `Entrar`.
*   **Then**: Each keystroke updates the canvas label within one frame with no
    disk write; the file still holds the old value; on pause, Enter, or
    focus-out the file receives `Entrar`, one undo step appears, and the
    canvas reload matches the preview.

### CUJ 2: Explicit white that survives theme switch

*   **Given**: A panel with a theme-bound background in a project using
    SuruDark, canvas in dark mode.
*   **When**: The user pins the slot to fixed `#FFFFFF` and switches the theme
    to Ambiance and back.
*   **Then**: The slot stays `#FFFFFF` in both modes, the panel shows the
    displaced role with a revert action, and one click restores theme binding.

## Technical Plan (Architecture)

The design splits the panel-to-canvas path into two channels with different
durability. The preview channel is ephemeral and synchronous in QML. The
commit channel is the existing durable path, unchanged.

```text
keystroke ──► panel.prever(chave, prop, texto) ──► canvas item set (memory only)
                                                        │ no disk, no version, no undo
pause / Enter / blur / selection change
        ──► panel.gravarPendente() ──► ponte.definir ──► definir_em ──► parse +
              validate + atomic write + restage ──► canvas reload (preview discarded)
```

### Preview channel (new, QML-side only)

Every instrumented canvas item already carries
`objectName: "us:<arquivo>#<n>"` (see `crates/ustudio-core/src/qml_source/instrument.rs`),
and the canvas `Loader` (`carregador` in `crates/ustudio-app/qml/main.qml`)
exposes the loaded tree root as `carregador.item`. The panel gains a
`prever(chave, propriedade, texto)` path next to `gravarPendente()` in
`crates/ustudio-app/qml/Propriedades.qml`: on each text edit it resolves the
item by `objectName` from the loader root and assigns the property in memory.
Invalid prefixes are held, never written: the preview keeps the last-good
value and the commit path still refuses them through the existing validators.
Reload, selection change, or commit discards the overlay, so preview can never
diverge from the file. Per-`tipo` coercion for preview — `texto`: raw;
`numero`: partial numeric strings held in memory, assigned as `Number(value)`
or held last-good; `cor`: complete `#rrggbb` or token only, else held;
`nome`: raw. A `chave` that resolves to nothing is a no-op plus a debug log;
items with pre-existing `objectName` (instrumentation-skipped) are skipped
with a note. Pilot previews only props without live `Expression` bindings
(others show "detach to edit"); a dirty-preview dot in the panel marks an
overlay that differs from the file. No new Rust code is required for the pilot; if lookup
needs engine access later, a single read-only invokable exposes item lookup.

### Commit channel (unchanged)

`CampoTexto` keeps `onAccepted` / 0.8 s `parou` / focus-out /
`gravarPendentes()` on selection change, search change, tab switch, and
before undo (`crates/ustudio-app/qml/Propriedades.qml`). `ponte.definir`
enters `definir_em` (`crates/ustudio-app/src/stage.rs`), which loads the
catalog, runs per-property validators, formats, and writes through
`editar_mesclando` (`crates/ustudio-app/src/sessao.rs`) into a single undo
step, then `reestagiar` rebuilds the staging version. One intent stays one
undo step; typing speed never reaches disk. Ordering on pause, blur, or
selection change: commit first through the existing path, then discard the
overlay, then reload; lookups re-resolve by `chave` after reload; panel rows
never rebuild while `campoEmFoco` (existing guard).

### Color precedence (binding-state with memory)

A slot is either bound (theme role, app token, or `do tema` default, i.e. no
line in the file) or detached (explicit literal with a stored record of the
displaced binding). Setting a literal detaches the slot and records
`{slot, displacedBinding, literal}`; clearing it (the existing
`voltarAoPadrao` path that deletes the line) rebinds the theme. The panel
shows the displaced role with a one-click revert. `cor-fixa` keeps its
direction through a new `verificar_com_destaques` entry point that takes
detach records: it flags and auto-fixes accidental hexes, and it skips
detached and legacy slots. No existing binding is rewritten on open.

Decided by author: **Option A — Sidecar file**. Records live in
`ustudio.destacar.json` at the project root, schema `{version: 1,
records[]}`, written atomically (tmp+rename, same discipline as
`sessao::gravar`). Record identity is `(arquivo, chave, propriedade)` with
resolution-based staleness: a record whose slot no longer resolves goes to a
panel-visible quarantine list instead of silent drop. Write order is file
first, sidecar second; a sidecar write failure surfaces through the
commit-path error. Setting a literal IS the pin (single action, no separate
step). Revert restores the displaced binding AND deletes the literal (a
superset of the `voltarAoPadrao` delete-line path). The default case
(`do tema`, no line in the file) records displaced as `theme-default`
symbolically; revert rebinds it. Literals predating any sidecar record get
"legacy" status: shown, never auto-fixed, with a one-click pin-or-revert
prompt instead of a `cor-fixa` correction. `cor-fixa` reports skipped
(detached/legacy) slots in check output; the panel lists the detached-slot
count with per-slot revert. Rejected: Option B (file annotation) and Option
C (session memory) — see Alternatives Considered.

### Pilot scope and metrics

Pilot on two controls (one texto, one numero) of `Button` plus the hex
sub-field of its color control. Measure before expanding: focus retention
(zero panel rebuilds while `campoEmFoco`), undo steps per completed edit
(exactly one), canvas update latency per keystroke (budget 16ms p95,
measured via a `USTUDIO_PERF=1` timestamp log in the preview path), and
restage count (zero during typing, observed via the debug-only counter).
`Expression` controls stay read-only; header, search, and code tabs stay out.

## Alternatives Considered

### Alternative A: Literal per-keystroke commit

*   **Pros**: Simplest mental model (file always equals screen); no preview
    layer to build or discard.
*   **Cons**: Every prefix becomes a validated disk write the pipeline
    refuses; undo fills with one step per character against a 200-step
    ceiling; restage per keystroke churns full-project copies; mid-word broken
    states trip the session lock; reloads steal field focus.
*   **Reason for Rejection**: Rejected during review: typing speed becomes
    disk-write speed with corruption, focus, and history costs far above any
    UX gain over preview.

### Alternative B: Global explicit-beats-theme veto

*   **Pros**: One rule everywhere; no per-slot bookkeeping.
*   **Cons**: Inverts `cor-fixa` so editor and verifier fight; voids the
    catalog `do tema` default contract; freezes dark-mode adaptation with no
    revert path; strands projects across the Suru-role and app-token systems.
*   **Reason for Rejection**: Rejected during review: turns a contrast feature
    into an unreadable-text factory and dead-ends the theme architecture.

### Alternative C: Keep debounce, no preview layer

*   **Pros**: Zero new code, zero new states, zero migration.
*   **Cons**: Concedes the core ask entirely; the Designer keeps feeling dead
    while typing.
*   **Reason for Rejection**: Rejected during review: refuses the
    FlutterFlow-like live feel instead of meeting it through the cheaper
    preview split.

### Alternative D: File annotation for detach records

*   **Pros**: Record travels with the file and dies with it; no second file
    to lose.
*   **Cons**: An external formatter can strip comments; hand-edits around
    them orphan the record the same way.
*   **Reason for Rejection**: Rejected by author: sidecar chosen instead.

### Alternative E: Session-only detach memory

*   **Pros**: Zero migration surface and zero format risk.
*   **Cons**: Overrides must be re-pinned every session; persistence needs a
    second mechanism anyway for the verifier to see records.
*   **Reason for Rejection**: Rejected by author: sidecar chosen instead.

## Detailed Implementation Plan

Pilot first: two controls of `Button` (one text, one number) plus the hex
sub-field of its color control. Everything below is pilot scope; wider rollout
repeats the same per-control pattern only after the pilot metrics pass.

### Target Files to Create/Modify

#### 1. `crates/ustudio-app/qml/Propriedades.qml` (Modify)

*   **Type / Scope**: Designer property panel (QML).
*   **Proposed Changes**: Add a `prever(chave, propriedade, texto)` path next
    to `gravarPendente()` for the `cCampo`, number, and `cCor` hex
    sub-components: on every edit, resolve the canvas item and assign in
    memory; on commit, reload, or selection change, drop the overlay. Add the
    color-slot detach UI: a pin action that stores the override, a line
    showing the displaced binding, and a one-click revert that calls the
    existing `voltarAoPadrao` path. Rationale: this is the only place where
    typing meets committing, so both channels must live here side by side.

#### 2. `crates/ustudio-app/qml/CampoTexto.qml` (Modify)

*   **Type / Scope**: Free-text input control (QML).
*   **Proposed Changes**: Forward `onTextEdited` to the panel preview path in
    addition to the existing `onAccepted` / 0.8 s `parou` commit triggers.
    Rationale: the control already distinguishes still-typing from done; the
    preview hook attaches to the former without touching the latter.

#### 3. `crates/ustudio-app/qml/main.qml` (Modify)

*   **Type / Scope**: Designer window and canvas loader (QML).
*   **Proposed Changes**: Add the canvas-side preview entry that walks from
    `carregador.item` to the `objectName == chave` item and assigns the
    property; ensure every reload and selection change discards the overlay.
    Rationale: the loader root is the only stable handle to live items, and
    discard-on-reload is what keeps preview from ever diverging from the file.

#### 4. `crates/ustudio-core/src/destacar.rs` (Create)

*   **Type / Scope**: Rust library module (sidecar state).
*   **Proposed Changes**: Load, save, and query per-project detach records
    `{slot (arquivo, chave, propriedade), displacedBinding, literal}` in
    `ustudio.destacar.json` (schema `{version: 1, records[]}`) at the project
    root, written atomically via tmp+rename; read errors surface through the
    bridge `"erro: …"` path. Unresolvable slots go to the panel-visible
    quarantine list instead of silent drop. Rationale: the sidecar decision
    needs a single owner for record lifecycle so panel, verifier, and commit
    path read the same truth.

#### 5. `crates/ustudio-core/src/lib.rs` (Modify)

*   **Type / Scope**: Library root (Rust).
*   **Proposed Changes**: Expose `pub mod destacar`. Rationale: registers the
    new module for bridge, verifier, and tests.

#### 6. `crates/ustudio-core/src/qml_source/style_rules.rs` (Modify)

*   **Type / Scope**: Store verification rules (Rust).
*   **Proposed Changes**: Add a `verificar_com_destaques` entry point that
    takes detach records; `regra_cor` skips detached and legacy slots and
    keeps flagging the rest, reporting skipped slots in check output.
    Rationale: stops the editor and the verifier from fighting over pinned
    slots while `cor-fixa` keeps its direction everywhere else.

#### 7. `crates/ustudio-app/src/bridge.rs` (Modify)

*   **Type / Scope**: Main designer bridge (Rust/`cxx-qt`).
*   **Proposed Changes**: Add `PonteRust` invokables
    `destacar_ler(arquivo, chave, prop)`,
    `destacar_gravar(arquivo, chave, prop, ligacao, literal)`,
    `destacar_listar(arquivo)`, and `destacar_reverter(arquivo, chave, prop)`,
    each returning `"ok|…"` or `"erro: …"`. Rationale: the panel reaches Rust
    only through this bridge, so override persistence needs entries here; no
    commit-path function changes.

#### 8. `crates/ustudio-core/tests/destacar.rs` (Create)

*   **Type / Scope**: Integration tests (Rust, auto-discovered).
*   **Proposed Changes**: Sidecar round-trip (write, reload, query),
    quarantine of unresolvable slots, and verifier skip for detached slots,
    using synthetic sidecar JSON plus a minimal QML page under `/tmp` (no
    repo fixtures needed). Rationale: locks the record lifecycle and the
    `cor-fixa` exemption before the panel depends on them.

#### 9. `crates/ustudio-core/src/README.md`, `crates/ustudio-app/qml/README.md` (Modify)

*   **Type / Scope**: README de contrato do código (Markdown).
*   **Proposed Changes**: Document the new module, the bridge invokables, and
    the panel preview/detach paths. Rationale: contracts must keep covering
    every public symbol listed there.

Explicitly untouched (logic): `sessao.rs`, `edit.rs`, `document.rs`,
`catalog/*.toml`. The commit pipeline, history merging, parsing, and palette
contracts do not change in the pilot. `stage.rs` pipeline logic is
unchanged; only its verifier call sites route through the new entry, plus a
debug-only restage counter (compiled out in release) so the zero-restage
pilot metric is observable.

### Verification Plan

*   **Compilation/Build**: `cargo build -p ustudio-app -p ustudio-core`
*   **Unit Tests**: `cargo test` (including the new `destacar` tests)
*   **Static Analysis & Linting**: `cargo clippy` and `cargo fmt --check` on
    touched crates
*   **Test Coverage Requirement**: new module paths covered by the new test
    file; no threshold change for the rest
*   **E2E/Integration**: manual pilot runs of CUJ 1 and CUJ 2 measuring focus
    retention (zero panel rebuilds while `campoEmFoco`), undo steps per
    completed edit (exactly one), canvas update latency per keystroke (budget
    16ms p95 via `USTUDIO_PERF=1`), and restage count (zero during typing,
    via the debug counter); a regression pass over Button and Label (every panel control
    written and the page reopened) with zero new QML errors.
    Rollback: panel "remove all detaches" restores displaced bindings and
    deletes the sidecar.

## Correções pós-piloto (2026-11-07, testado ao vivo)

### Margem não apagava: valor voltava após trocar de objeto

*   **Sintoma**: definir margem `20`, apagar o campo e trocar de objeto
    fazia o `20` reaparecer; às vezes o log mostrava
    `erro: propriedade ausente: anchors.topMargin`.
*   **Causa raiz**: os campos de margem (`Lado`) comparavam o texto com
    `lado.atual` do modelo, que fica obsoleto entre reconstruções das
    linhas (o painel só reconstrói ao trocar de seleção). A exclusão era
    engolida em silêncio (texto igual ao modelo obsoleto) e o arquivo
    ficava com o valor; uma segunda exclusão do mesmo slot falhava com
    "ausente" porque a linha já tinha saído. Antes disso, o `Lado` nem
    entrava em `pendentes`, então trocar de objeto antes do `parou`
    (0,8 s) também perdia a edição.
*   **Conserto** (`crates/ustudio-app/qml/Propriedades.qml`): `Lado` ganhou
    chave capturada no nascimento, entrada em `pendentes` (grava na troca
    de seleção/busca/aba/desfazer) e `gravado` local atualizado a cada
    commit bem-sucedido — o mesmo padrão do `cCampo`. Sem mudança no
    caminho Rust.
*   **Verificação**: teste ao vivo no Designer (definir, apagar, trocar de
    objeto, voltar) — valor permanece apagado. Sem harness de QML no repo,
    então não há regressão automatizada para este caminho; `qmllint` limpo
    nos arquivos tocados.
