# uStudio

**English** · [Português](README.pt-BR.md)

App studio for Ubuntu Touch: a visual Designer that edits the real QML,
an emulator running Lomiri in a VM, and a console for commands and logs.
Spec in [doc/README.md](doc/README.md) (in Portuguese), 0.3.0 plan in
[tasks/plano-0.3.0.md](tasks/plano-0.3.0.md).

Repositories: `gitlab.com/Conde86Projects/ustudio` (**public** mirror) and
`github.com/Conde86Projects/uStudio` (origin, **private**).

## Install

Download the latest `.deb` from the
[releases](https://gitlab.com/Conde86Projects/ustudio/-/releases) and
install it with `sudo apt install ./ustudio_<version>_amd64.deb` (Ubuntu
24.04 or newer). The release also has a `.snap` (classic, not on the Snap Store): `sudo snap install --dangerous --classic ustudio_<version>_amd64.snap`. What to try and how to report problems:
[doc/testar.md](doc/testar.md#testing-ustudio-test-build).

## Screens

The Designer with the sample `LoginPage` (Fairphone 5, Canvas + Tree +
Palette + Properties), in the dark and light themes:

![Dark canvas](doc/imagens/login-canvas-escuro.png)
![Light canvas](doc/imagens/login-canvas-claro.png)

## Clone and run (T0)

```bash
git clone https://gitlab.com/Conde86Projects/ustudio.git
cd ustudio
bash poc/env-check.sh
```

The script only reads the system and prints ✔/✖ per item (Rust, cargo, git,
`/dev/kvm`, QEMU, Docker, clickable, Qt 5.15 + Lomiri, a real QML import of
`Lomiri.Components`, GPU, disk). Nothing is installed.

### Packages to build from source

On Ubuntu / Debian (Lomiri only exists for Qt 5, so everything is the Qt 5 flavour):

```bash
sudo apt install build-essential pkg-config git cargo rustc \
  qtbase5-dev qtdeclarative5-dev qtdeclarative5-dev-tools qtquickcontrols2-5-dev qmlscene \
  qml-module-lomiri-components qml-module-qtquick-controls2 qml-module-qtquick-layouts \
  qml-module-qtquick-window2 qml-module-qtquick-localstorage
```

Optional, only for the device/emulator features: `qemu-system-x86 qemu-utils`,
`docker.io` and [clickable](https://clickable-ut.dev).
If `qmlscene` says `could not find a Qt installation of ''` or the app says
`module "Lomiri.Components" is not installed`, the Qt in use is not the Qt 5 one:
run `QT_SELECT=5 qmlscene …` and build with
`QMAKE=$(command -v qmake-qt5 || echo /usr/lib/qt5/bin/qmake) cargo build --release -p ustudio-app`.

Visual Qt test (manual: confirms a window shows up on screen):

```bash
qmlscene poc/canvas-t0-test.qml
```

Build and open uStudio (it opens on the Start screen; with a project folder
as the last argument, it opens straight in the Designer):

```bash
cargo build --release -p ustudio-app
./target/release/ustudio-app
./target/release/ustudio-app poc/canvas/sample
```

M0 proofs and the commands used: [poc/RESULTADOS.md](poc/RESULTADOS.md).

### Window frame

uStudio uses your desktop's window frame:

| Desktop | Frame |
|---|---|
| GNOME on Wayland (Ubuntu) | GNOME's, same as GTK apps (through XWayland; on GNOME 47+ with the screen scale read from `Xft.dpi`, before that GNOME scales the window up); with the `qadwaitadecorations` plugin installed, Adwaita on Wayland |
| KDE Plasma on Wayland | Breeze, drawn by KWin |
| Any X11 session | the window manager's |
| Other Wayland compositors | Qt's default |

If you set `QT_QPA_PLATFORM` or `QT_WAYLAND_DECORATION`, that wins: uStudio
doesn't touch those variables. Checklist for each desktop:
[docs/teste-ambientes.md](docs/teste-ambientes.md).

---

## Project map

### System Overview
uStudio: visual Designer for Ubuntu Touch apps (edits the real QML), a CLI for inspecting/editing/checking, a sample lookup app, a Lomiri emulator in a VM, `.deb`/OpenStore packaging and canvas PoCs. Engine in `crates/ustudio-core`, surfaces in `crates/ustudio-app` (Designer) and `crates/ustudio-cli` (CLI), data contracts in `catalog` (palette), `consulta` (hexagrams) and `rules` (style validation).

### Subdirectories & System Boundaries
- Rust workspace: [crates](./crates/README.md) — `ustudio-core` (engine), `ustudio-cli` (CLI), `ustudio-app` (Designer), `ustudio-consulta` (lookup app).
- Component palette: [catalog](./catalog/README.md) — 48 `*.toml` contracts, one per QML component.
- Lookup dataset: [consulta](./consulta/README.md) — `hexagramas.toml`, 64 hexagrams.
- Style rules: [rules](./rules/README.md) — 5 `*.toml` files read by `style_rules.rs`.
- Distribution: [packaging](./packaging/README.md) — `.deb` (`deb`) and OpenStore (`openstore`).
- M0 proofs of concept: [poc](./poc/README.md) — `canvas` (fixtures), `env-check.sh` and the `RESULTADOS.md` report. The canvas prototype (`poc/app`) and the emulator scripts (`poc/emulator`) were removed in 0.2.3; they are in tag `v0.2.2`.
- Product spec: [doc](./doc/README.md) — documentation for people (outside the code contract).

### Global Invariants
- The engine never refuses an unknown property; the panel is what filters.
- Canvas staging is per process and versioned; originals outside the sample are never changed without a before/after hash.
- A broken QML file locks the editing session until it is fixed externally.
- `VER_APP == VER_CLI` or packaging aborts.
- A green `ustudio check` (zero warnings) is what "ready for the OpenStore" means.

### Global Side Effects
- Writes `.qml` files, staging in `/tmp`/`$XDG_RUNTIME_DIR`, QEMU overlays, packages in `dist/`.
- Spawned processes: QEMU/KVM, SSH into the guest, `clickable`, Qt windows.

### System Verification
- Run: `cargo test`
