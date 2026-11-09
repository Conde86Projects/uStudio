#!/bin/bash
# M7.3: monta o .deb mínimo do uStudio (sem publicar nada).
# Uso: bash packaging/deb/montar.sh
# Saída: dist/ustudio_<versão>_amd64.deb
set -euo pipefail
RAIZ=$(cd "$(dirname "$0")/../.." && pwd)
DEB="$RAIZ/packaging/deb"
ESTAGIO="$DEB/estagio"
DIST="$RAIZ/dist"

versao_de() {
    grep -m1 '^version' "$RAIZ/crates/$1/Cargo.toml" | sed 's/.*"\(.*\)"/\1/'
}
VER_APP=$(versao_de ustudio-app)
VER_CLI=$(versao_de ustudio-cli)
[ "$VER_APP" = "$VER_CLI" ] || { echo "versões divergem: app=$VER_APP cli=$VER_CLI"; exit 1; }
echo "versão: $VER_APP"

cargo build --release -p ustudio-app -p ustudio-cli

rm -rf "$ESTAGIO"
mkdir -p "$ESTAGIO/DEBIAN" "$ESTAGIO/usr/bin" \
    "$ESTAGIO/usr/share/applications" \
    "$ESTAGIO/usr/share/icons/hicolor/scalable/apps"
cp "$RAIZ/target/release/ustudio-app" "$ESTAGIO/usr/bin/"
cp "$RAIZ/target/release/ustudio" "$ESTAGIO/usr/bin/"
strip --strip-unneeded "$ESTAGIO/usr/bin/ustudio-app" "$ESTAGIO/usr/bin/ustudio"
cp "$DEB/usr/share/applications/ustudio-app.desktop" "$ESTAGIO/usr/share/applications/"
cp "$DEB/usr/share/icons/hicolor/scalable/apps/ustudio-app.svg" \
    "$ESTAGIO/usr/share/icons/hicolor/scalable/apps/"
# Catálogo das peças (Paleta e painel): o programa instalado o lê em
# /usr/share/ustudio/catalog (a pasta do código não existe em outra máquina).
mkdir -p "$ESTAGIO/usr/share/ustudio/catalog"
cp "$RAIZ"/catalog/*.toml "$ESTAGIO/usr/share/ustudio/catalog/"

# Dependências das bibliotecas ligadas (calculadas no binário estagiado;
# o shlibdeps exige um debian/control no cwd, daí o temp dir) + módulos
# QML carregados em tempo de execução.
TMP_CTL=$(mktemp -d)
mkdir -p "$TMP_CTL/debian"
touch "$TMP_CTL/debian/control"
DEPS=$(cd "$TMP_CTL" && dpkg-shlibdeps -O \
    "$ESTAGIO/usr/bin/ustudio-app" "$ESTAGIO/usr/bin/ustudio" 2>/dev/null \
    | sed -n 's/^shlibs:Depends=//p' | head -n1)
rm -rf "$TMP_CTL"
[ -n "${DEPS:-}" ] || { echo "shlibdeps não devolveu Depends"; exit 1; }
DEPS="$DEPS, qml-module-lomiri-components, qml-module-qtquick2, qml-module-qtquick-controls2"
sed -e "s/@VERSION@/$VER_APP/" -e "s/@DEPS@/$DEPS/" "$DEB/DEBIAN/control.in" > "$ESTAGIO/DEBIAN/control"

mkdir -p "$DIST"
SAIDA="$DIST/ustudio_${VER_APP}_amd64.deb"
dpkg-deb --build --root-owner-group "$ESTAGIO" "$SAIDA" >/dev/null
ls -la "$SAIDA"
dpkg-deb --field "$SAIDA" Package Version Architecture Depends
