# Snap do uStudio (beta)

**Estado: construído e testado em 2026-11-14** (`packaging/snap/testar.sh`), ainda **sem a aprovação do
`classic` na Snap Store** (por isso se instala do arquivo). O plano e as
decisões (confinamento `classic`, base `core24`) estão em
[tasks/plano-0.3.0.md](../../tasks/plano-0.3.0.md#5-snap).

Testado: o app abre em Wayland, X11 e tela virtual com uma placa Intel Arc
B580; o Ambiente enxerga o QEMU, o Docker, o clickable e o Lomiri do
computador; o Canvas desenha as peças do Lomiri e o Mapa mostra alças e chips.
Pendência: outras GPUs não foram testadas.

## Construir e instalar

```bash
sudo snap install snapcraft --classic && sudo snap install lxd && sudo lxd init --auto
cp packaging/snap/snapcraft.yaml snap/snapcraft.yaml   # o snapcraft procura em snap/
snapcraft pack
sudo snap install --dangerous --classic ustudio_*.snap
ustudio.ustudio-app        # o app; a CLI é `ustudio`
```

Ou rode o roteiro [roteiro-snap.sh](roteiro-snap.sh), que guia a conta da
Store, o registro do nome e o pedido do `classic`.

## O que o rascunho precisou (para não repetir)

- `platforms:` em vez de `architectures:` (base `core24`).
- `organize: bin: usr/bin` (o plugin de Rust instala em `bin/`; o programa
  acha o catálogo em `<prefixo>/share/ustudio/catalog`).
- `usr/bin/qt.conf`: sem ele o Qt procura os módulos QML no `/usr/lib` do
  computador do usuário (outra versão do `QtQuick.Controls`) e o app não abre.
- `libxkbcommon0` nos `stage-packages` (cópia real dentro do snap): sem ele o app
  carrega o `libxkbcommon` do sistema com o `libxkbcommon-x11` do snap e trava.
  **Não** use link para `/snap/core24/...`: a Store recusa (lint
  `external_symlinks`).
- Pedido de `classic`: tópico novo em
  https://forum.snapcraft.io/c/store-requests/classic-confinement/26 . Até os
  revisores aprovarem, a Store avisa "confinement 'classic' not allowed" e nem o
  `snapcraft release … edge` funciona (`resource-not-ready`).
- **Não usar `enable-patchelf`**: ele corrompe o que o Mesa lê ao percorrer as
  bibliotecas carregadas (`dl_iterate_phdr`) e o app trava ao criar o OpenGL.
- **Patchelf só nos nossos executáveis** (`ustudio-app` e `ustudio`, na parte `dados`):
  interpretador `/snap/core24/current/lib64/ld-linux-x86-64.so.2` e `--force-rpath`
  para o snap e o core24. É o que o revisor da Store pede para classic (o programa
  roda no sistema do usuário, que pode ter outra libc). O RPATH sozinho **não basta**:
  os plugins do Qt e do Mesa têm RUNPATH próprio, caem no cache de bibliotecas do
  sistema e a `libsystemd` do usuário (mais nova) quebra na libc do core24; com o
  `LD_LIBRARY_PATH` abaixo as três plataformas abrem (testado em 2026-11-18).
- **`grade: stable`**: com `devel` a Store só aceita edge e beta. **`LD_LIBRARY_PATH`** termina em `${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}` (com `:$VAR` solto, variável vazia vira item vazio = pasta atual na busca de bibliotecas).
- `qtwayland5` nos pacotes, para abrir em Wayland.
- **Ícones**: o Qt do snap não tem o tema de plataforma do GNOME (`libqgtk3`) e usa
  só o `hicolor`, onde faltam ícones do Suru como `edit-clear` (o Lomiri mostra
  "Failed to get image from provider: image://theme/…"). O snap leva os ícones do
  Suru como um `hicolor` próprio em `usr/share/ustudio-icons`, e só essa pasta entra
  no `XDG_DATA_DIRS`.
- **`LD_LIBRARY_PATH` não pode vazar para os filhos**: o loader só o lê na
  partida, então o app o tira do ambiente ao abrir (`soltar_bibliotecas_do_snap`
  em `main.rs`, só quando há `$SNAP`). Sem isso, os programas do computador que
  o app chama (`gnome-shell`, `xrdb`, `qemu`, `docker`, `clickable`) carregam as
  bibliotecas do snap no lugar das deles e falham; o `gnome-shell --version`
  falhava, o app não achava a escala da tela e a janela abria pequena no GNOME
  com escala de 200%. As variáveis `QML2_IMPORT_PATH` e `QT_PLUGIN_PATH` saíram
  do yaml pelo mesmo motivo (o `qt.conf` já cobre).

## Testar antes de publicar

Tela virtual sozinha **não basta**: o travamento do `libxkbcommon`, o do Mesa e a
janela pequena só apareciam na sessão gráfica de verdade. Com o snap instalado,
numa sessão gráfica:

```bash
bash packaging/snap/testar.sh [pasta-de-um-projeto]
```

Ele abre o app em tela virtual, em Wayland e em X11, sem forçar a plataforma, e
confere que os programas do computador não herdam o ambiente do snap.
