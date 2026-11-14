# Snap do uStudio (beta)

**Estado: construído e testado em 2026-11-14**, ainda **sem a aprovação do
`classic` na Snap Store** (por isso se instala do arquivo). O plano e as
decisões (confinamento `classic`, base `core24`) estão em
[tasks/plano-0.3.0.md](../../tasks/plano-0.3.0.md#5-snap).

Testado: o app abre em Wayland, X11 e tela virtual com uma placa Intel Arc
B580; o Ambiente enxerga o QEMU, o Docker, o clickable e o Lomiri do
computador; o Canvas desenha as peças do Lomiri e o Mapa mostra alças e chips.
Pendências: 3 ícones do tema do Lomiri não aparecem (limpar texto e setas dos
campos) e outras GPUs não foram testadas.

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
- Link `usr/lib/.../libxkbcommon.so.0` para a base `core24`: sem ele o app
  carrega o `libxkbcommon` do sistema com o `libxkbcommon-x11` do snap e trava.
- **Não usar `enable-patchelf`**: ele corrompe o que o Mesa lê ao percorrer as
  bibliotecas carregadas (`dl_iterate_phdr`) e o app trava ao criar o OpenGL.
- `qtwayland5` nos pacotes, para abrir em Wayland.
