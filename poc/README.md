# poc

## Overview

Provas de conceito do uStudio: canvas QML/Rust (`app`), fixtures e harnesses do canvas (`canvas`) e harness do emulador (`emulator`). Excluídos do escopo (gitignore/binário/testdata): `app/target`, `canvas/sample/build`, `corpus/apps`, `emulator/images`, `emulator/keys`, `emulator/capturas`, `emulator/qemu.log`, `m74-capturas` (só PNGs).

## Subdirectories & Boundaries

- Binário do canvas: [app](./app/README.md) - Ponte Rust↔QML, staging versionado e casca (fora do workspace Cargo).
- Fixtures do canvas: [canvas](./canvas/README.md) - Stub AudioBridge, placeholder, amostra e scripts run-*.sh.
- Harness do emulador: [emulator](./emulator/README.md) - Boot QEMU/KVM + QMP/serial/VNC (só *.py/*.sh da raiz).
