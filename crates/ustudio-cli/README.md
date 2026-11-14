# ustudio-cli

## Overview
CLI `ustudio` (binário `ustudio`, fonte único em `src/`): `inspect` imprime a árvore do `.qml`, `check` roda o verificador da loja (sai com código 1 se houver aviso, para uso em CI) e `edit` aplica um `EditOp` com patch mínimo, gravando de forma atômica. Tudo que o núcleo faz ganha um comando aqui antes do botão.

## Subdirectories & Boundaries
- Fontes: [src](./src/README.md) — `Cli`/`Comando`/`Operacao`, `editar`, `inspecionar`, `verificar_loja`.
