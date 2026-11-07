# packaging

## Overview

Agrupa os dois formatos de distribuição do uStudio: o `.deb` de
produção (`deb`) e o pacote de referência da OpenStore (`openstore`).
Detalhes de lançamento (versão, SHA256, portões) vivem em
`MANIFESTO.md`, fora deste contrato.

## Subdirectories & Boundaries

- deb: [./deb/README.md](./deb/README.md) - Monta (`montar.sh`) e valida (`testar.sh`) o `.deb` `ustudio_<versão>_amd64.deb`.
- openstore: [./openstore/README.md](./openstore/README.md) - Pacote de referência publicável (`manifest.json`, apparmor, desktop) com `ustudio check` verde.
