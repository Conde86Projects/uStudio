# consulta

## Overview

Data-contract package for the sample I Ching consultation app (D1/D4):
a single dataset file with the 64 hexagrams in King Wen order. The
consultation page renders yin/yang bar figures from this file with no
external assets. It belongs to the consultation app, not the uStudio
tool engine — the only engine coupling is the contract test in
`crates/ustudio-core/tests/consulta.rs`.

## Interface

Single contract: [hexagramas.toml](./hexagramas.toml) — 64
`[[hexagrama]]` entries with these fields:

| Field | Meaning |
| ----- | ------- |
| `numero` | Hexagram number, 1–64, unique and ascending in file order |
| `nome` | Portuguese name (e.g. [hexagramas.toml: nome](./hexagramas.toml) `"O Criativo"`, `"O Receptivo"`, `"Inconcluído"`) |
| `original` | Chinese name, pinyin + hanzi (e.g. `"Qián (乾)"`, `"Wèi Jì (未濟)"`) |
| `julgamento` | Judgment (Tuan) text in Portuguese |
| `linhas` | 6 line values from base to top, each `yin` (broken) or `yang` (solid); e.g. hexagram 1 is all `yang`, hexagram 2 all `yin` |
| `imagem` | Figure image path; reserved for future art, empty here |

## Invariants

- Exactly 64 `[[hexagrama]]` entries, `numero` 1–64, strictly
  increasing in file order.
- Each `linhas` array has exactly 6 items, each `yin` or `yang`,
  ordered base-to-top.
- `imagem` is empty (`""`) for all entries; figure rendering derives
  solely from `linhas`.
- Content follows the Legge tradition (public domain, 1882) with
  Wilhelm/Baynes Portuguese nomenclature; line patterns are
  mechanically checked against the King Wen trigram table.

## Side Effects

- ["None"] — static dataset; reading it performs no mutation,
  network, or disk writes.

## Verification

- Run: `cargo test`
