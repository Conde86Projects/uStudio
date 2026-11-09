#!/bin/bash
# M7.3: teste automatizado do .deb do uStudio (sem publicar nada).
# Uso: bash packaging/deb/testar.sh
# Exige o .deb (bash packaging/deb/montar.sh); usa Docker quando dá.
set -euo pipefail
RAIZ=$(cd "$(dirname "$0")/../.." && pwd)

versao_de() {
    grep -m1 '^version' "$RAIZ/crates/$1/Cargo.toml" | sed 's/.*"\(.*\)"/\1/'
}
VER=$(versao_de ustudio-app)
DEB="$RAIZ/dist/ustudio_${VER}_amd64.deb"
[ -f "$DEB" ] || { echo "falta o .deb: rode bash packaging/deb/montar.sh"; exit 1; }

falhar() { echo "FAIL $1"; exit 1; }
passar() { echo "PASS $1"; }
TMP_LISTA=$(mktemp)
trap 'rm -f "$TMP_LISTA"' EXIT

# 1: campos do controle.
[ "$(dpkg-deb --field "$DEB" Package)" = "ustudio" ] || falhar "pacote"
[ "$(dpkg-deb --field "$DEB" Version)" = "$VER" ] || falhar "versão"
[ "$(dpkg-deb --field "$DEB" Architecture)" = "amd64" ] || falhar "arquitetura"
dpkg-deb --field "$DEB" Depends | grep -q "qml-module-lomiri-components" || falhar "depends-lomiri"
passar "controle"

# 2: conteúdo esperado (lista inteira num arquivo: evita pipe quebrado).
dpkg-deb --contents "$DEB" > "$TMP_LISTA" 2>/dev/null || true
for p in usr/bin/ustudio usr/bin/ustudio-app usr/share/applications/ustudio-app.desktop \
    usr/share/icons/hicolor/scalable/apps/ustudio-app.svg usr/share/ustudio/catalog/Button.toml; do
    grep -q "$p" "$TMP_LISTA" || falhar "conteudo-$p"
done
passar "conteudo"

# 3: desembrulha e roda (CLI + fumaça offscreen do Designer).
TMP=$(mktemp -d)
trap 'rm -rf "$TMP" "$TMP_LISTA"' EXIT
dpkg-deb -x "$DEB" "$TMP"
[ "$("$TMP/usr/bin/ustudio" --version)" = "ustudio $VER" ] || falhar "versao-cli"
passar "versao-cli"
QT_QPA_PLATFORM=offscreen "$TMP/usr/bin/ustudio-app" --tamanho=1280x800 \
    --captura="$TMP/boot.png" >/dev/null 2>&1 || falhar "fumaça-offscreen"
[ -f "$TMP/boot.png" ] || falhar "fumaça-captura"
passar "fumaça-offscreen"

# 4: instalação num container limpo (melhor esforço: sem rede, SKIP honesto).
if docker info >/dev/null 2>&1 && timeout 180 docker pull ubuntu:24.04 >/dev/null 2>&1; then
    ID=$(docker run -d ubuntu:24.04 sleep infinity)
    docker cp "$DEB" "$ID:/tmp/ustudio.deb" >/dev/null
    docker cp "$RAIZ/tests/fixtures/amostra" "$ID:/tmp/amostra" >/dev/null
    # Instala com as dependências (apt resolve o Qt e o Lomiri) e abre o
    # Designer com um projeto: o catálogo tem que vir do pacote. O Lomiri
    # exige OpenGL (sem desenho por software); o container ganha a tela
    # virtual (Xvfb) e o Mesa que todo desktop tem.
    if timeout 900 docker exec "$ID" bash -c \
            "export DEBIAN_FRONTEND=noninteractive; apt-get update >/dev/null 2>&1; apt-get install -y /tmp/ustudio.deb >/tmp/apt.log 2>&1 || { tail -5 /tmp/apt.log; exit 1; }; apt-get install -y xvfb xauth libgl1-mesa-dri >/dev/null 2>&1; ustudio --version" \
            | grep -q "ustudio $VER"; then
        passar "container-instala"
    else
        falhar "container-instala"
    fi
    SAIDA_APP=$(timeout 120 docker exec "$ID" bash -c \
        "cd /tmp && HOME=/tmp/h USTUDIO_STAGING=/tmp/st xvfb-run -a -s \"-screen 0 1280x800x24\" ustudio-app /tmp/amostra --tamanho=1280x800 --selecionar=enterButton --captura=/tmp/boot.png 2>&1; ls /tmp/boot.png" || true)
    echo "$SAIDA_APP" | grep -q "catálogo das peças não encontrado" && falhar "container-catalogo"
    echo "$SAIDA_APP" | grep -q "^/tmp/boot.png" || { echo "$SAIDA_APP" | tail -15; falhar "container-designer"; }
    docker cp "$ID:/tmp/boot.png" "$RAIZ/dist/boot-container.png" >/dev/null 2>&1 || true
    passar "container-designer"
    docker rm -f "$ID" >/dev/null
else
    echo "SKIP container-limpo (sem Docker ou sem rede para a imagem)"
fi
