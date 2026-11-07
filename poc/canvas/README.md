# canvas

## Overview

Harnesses e fixtures QML do canvas PoC: stub do `AudioBridge`, caixa genérica, amostra editável e scripts `run-*.sh` (qmlscene no host, sempre sobre cópia em `/tmp`).

## Subdirectories & Boundaries

- Stub AudioBridge: [AudioBridge](./bridge/AudioBridge/README.md) - Superfície QML parada do plugin nativo para abrir a MeterPage sem áudio.
- Placeholder genérico: [placeholder](./placeholder/README.md) - Caixa cinza para tipos que o loader não carregou.
- Amostra editável: [sample/qml](./sample/qml/README.md) - MainView + LoginPage, alvo editável do staging.
