# deb

## Overview

Pacote de empacotamento `.deb` do uStudio (M7.3): `montar.sh` monta o
`.deb` mínimo em `dist/` e `testar.sh` valida controle, conteúdo e
fumaça offscreen. Fontes de verdade: `DEBIAN/control.in`
(`Package: ustudio`, `@VERSION@`/`@DEPS@`) e os payloads em
`usr/share` (`.desktop` + ícone SVG). O diretório `estagio/` é
artefato gerado e ignorado pelo git — não faz parte do contrato.

## Interface

- `[montar.sh:versao_de]` — lê `version` de `crates/<nome>/Cargo.toml`; trava `VER_APP == VER_CLI`.
- `[montar.sh:cargo build --release -p ustudio-app -p ustudio-cli]` — compila os dois binários estagiados em `usr/bin/`.
- `[montar.sh:dpkg-shlibdeps]` + `[montar.sh:qml-module-lomiri-components]` — calcula `Depends` e anexa os módulos QML de runtime (`qml-module-lomiri-components`, `qml-module-qtquick2`, `qml-module-qtquick-controls2`).
- `[montar.sh:catalog]` — copia `catalog/*.toml` para `usr/share/ustudio/catalog` (o programa instalado lê dali; a pasta do código não existe em outra máquina).
- `[montar.sh:DEBIAN/control.in]` — template com `@VERSION@`/`@DEPS@`; saída `dist/ustudio_<versão>_amd64.deb`.
- `[testar.sh:falhar]` / `[testar.sh:passar]` — repórter de asserções (`FAIL`/`PASS`).
- `[testar.sh:dpkg-deb --field]` — checa `Package`, `Version`, `Architecture`, `Depends` (inclui `qml-module-lomiri-components`).
- `[testar.sh:dpkg-deb --contents]` / `[testar.sh:dpkg-deb -x]` — checa os 4 payloads e desembrulha para o teste de fumaça.
- `[testar.sh:ustudio --version]` / `[testar.sh:QT_QPA_PLATFORM=offscreen]` — fumaça CLI + boot do Designer com `--captura`.
- `[testar.sh:container-instala]` / `[testar.sh:container-designer]` — `apt install` do `.deb` num `ubuntu:24.04` limpo e o Designer abrindo a amostra numa tela virtual (`xvfb-run` + Mesa: o Lomiri exige OpenGL); a captura fica em `dist/boot-container.png`.
- `[DEBIAN/control.in:Package]` / `[DEBIAN/control.in:Depends]` / `[DEBIAN/control.in:Recommends]` — identidade e dependências do pacote.
- `[usr/share/applications/ustudio-app.desktop:Exec]` / `[usr/share/applications/ustudio-app.desktop:Icon]` — entrada desktop (`ustudio-app`, `ustudio-app`).

## Invariants

- Versões de `ustudio-app` e `ustudio-cli` devem ser idênticas; divergência aborta o build.
- `dpkg-shlibdeps` deve devolver `Depends` não-vazio; vazio aborta antes do `dpkg-deb --build`.
- O `.deb` de entrada do `testar.sh` deve existir em `dist/ustudio_<VER>_amd64.deb`; ausente aborta com instrução de rodar `montar.sh`.
- `usr/share` é somente leitura de origem (copiado para o estágio, nunca editado no lugar).

## Side Effects

- `[montar.sh:rm -rf estagio]` / `[montar.sh:mkdir -p DIST]` — recria `estagio/` e `dist/` no disco.
- `[montar.sh:strip --strip-unneeded]` — reescreve os binários estagiados.
- `[montar.sh:dpkg-deb --build]` — escreve `dist/ustudio_<VER>_amd64.deb`.
- `[testar.sh:mktemp -d]` / `[testar.sh:docker run/rm]` — cria diretórios temporários e (melhor esforço) um container `ubuntu:24.04` efêmero; `SKIP` honesto sem Docker/rede.

## Verification

- Run: `cargo test`
- Empacotamento: `bash packaging/deb/montar.sh` e `bash packaging/deb/testar.sh`
