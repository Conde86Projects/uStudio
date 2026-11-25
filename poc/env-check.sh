#!/bin/bash
# T0 — verificação do ambiente do uStudio (semente do `ustudio doctor`).
# Só lê o sistema, nada instala. Saída: uma linha ✔/✖ por item.
# Uso: bash poc/env-check.sh
FAIL=0
ok()   { echo "✔ $1 ($2)"; }
fail() { echo "✖ $1 ($2)"; FAIL=1; }

# Rust estável
if command -v rustc >/dev/null 2>&1; then ok "Rust estável" "$(rustc --version)"; else fail "Rust estável" "rustc não encontrado"; fi

# cargo (rustc sozinho não basta: em algumas distros vêm em pacotes separados)
if command -v cargo >/dev/null 2>&1; then ok "cargo" "$(cargo --version)"; else fail "cargo" "não encontrado (Ubuntu/Debian: sudo apt install cargo, ou use rustup)"; fi

# git
if command -v git >/dev/null 2>&1; then ok "git" "$(git --version)"; else fail "git" "não encontrado"; fi

# /dev/kvm acessível
if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then ok "/dev/kvm acessível" "$(ls -l /dev/kvm | awk '{print $1, $3, $4}')"; else fail "/dev/kvm acessível" "sem leitura/escrita em /dev/kvm"; fi

# QEMU >= 9.0
if command -v qemu-system-x86_64 >/dev/null 2>&1; then
  QV=$(qemu-system-x86_64 --version | head -n1 | grep -oE '[0-9]+\.[0-9]+(\.[0-9]+)?' | head -n1)
  MAJOR=$(echo "$QV" | cut -d. -f1)
  if [ "${MAJOR:-0}" -ge 9 ]; then ok "QEMU ≥ 9.0" "$QV"; else fail "QEMU ≥ 9.0" "versão $QV"; fi
else fail "QEMU ≥ 9.0" "qemu-system-x86_64 não encontrado"; fi

# Docker (grupo docker, daemon respondendo)
if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then ok "Docker" "$(docker --version)"; else fail "Docker" "daemon inacessível ou fora do grupo docker"; fi

# clickable
if command -v clickable >/dev/null 2>&1; then ok "clickable" "$(clickable --version 2>&1 | sed 's/\x1b\[[0-9;]*m//g' | head -n1)"; else fail "clickable" "não encontrado"; fi

# Qt 5.15 + módulo QML do Lomiri (host)
QML_OK=0
if dpkg -s qtbase5-dev >/dev/null 2>&1 && dpkg -s qml-module-lomiri-components >/dev/null 2>&1; then QML_OK=1; fi
if [ "$QML_OK" = 1 ]; then ok "Qt 5.15 + Lomiri no host" "$(dpkg-query -W -f='${Version}' qtbase5-dev 2>/dev/null) / Lomiri $(dpkg-query -W -f='${Version}' qml-module-lomiri-components 2>/dev/null)"; else fail "Qt 5.15 + Lomiri no host" "pacotes ausentes (ver plano B: container)"; fi
# O que importa de verdade: o Qt 5 do host abre um QML que importa o Lomiri?
# (qmlscene pelo qtchooser sem Qt padrão diz "could not find a Qt installation of ''";
#  o `-qt5` e o QT_SELECT=5 resolvem.)
QMLSCENE=$(command -v qmlscene-qt5 || command -v qmlscene || true)
if [ -z "$QMLSCENE" ]; then
  fail "qmlscene" "não encontrado (sudo apt install qmlscene qtdeclarative5-dev-tools)"
else
  SONDA=$(mktemp --suffix=.qml)
  printf 'import QtQuick 2.12\nimport Lomiri.Components 1.3\nItem { Timer { running: true; interval: 200; onTriggered: Qt.quit() } }\n' > "$SONDA"
  SAIDA_Q=$(QT_SELECT=5 QT_QPA_PLATFORM=offscreen timeout 20 "$QMLSCENE" "$SONDA" 2>&1); RC=$?
  rm -f "$SONDA"
  if [ $RC -eq 0 ] && ! echo "$SAIDA_Q" | grep -qiE "not installed|could not find|module .* is not"; then ok "QML importa Lomiri.Components" "$QMLSCENE"; else fail "QML importa Lomiri.Components" "$(echo "$SAIDA_Q" | head -n1) — instale qml-module-lomiri-components e qmlscene (o aviso 'could not exec qmlscene' é só o pacote que falta) e use o Qt 5 (QT_SELECT=5)"; fi
fi
# qmake do Qt 5 (o cxx-qt compila contra ele; o Lomiri só existe para Qt 5)
QV5=$(QT_SELECT=5 qmake -query QT_VERSION 2>/dev/null || true)
case "$QV5" in 5.*) ok "qmake do Qt 5" "$QV5";; *) fail "qmake do Qt 5" "qmake devolveu '${QV5:-nada}' (sudo apt install qtbase5-dev; se houver Qt 6, rode: QMAKE=\$(command -v qmake-qt5) cargo build)";; esac

# GPU (virgl ou llvmpipe): direct rendering ou /dev/dri
if [ -e /dev/dri/card0 ] || [ -e /dev/dri/renderD128 ]; then ok "GPU (virgl ou llvmpipe)" "$(ls /dev/dri/ | tr '\n' ' ')"; else fail "GPU (virgl ou llvmpipe)" "sem /dev/dri"; fi

# Espaço em disco (precisa 8 GB)
FREE_GB=$(df -BG --output=avail "$(cd "$(dirname "$0")/.." && pwd)" 2>/dev/null | tail -n1 | tr -dc '0-9')
if [ "${FREE_GB:-0}" -ge 8 ]; then ok "Espaço em disco" "${FREE_GB} GB livres"; else fail "Espaço em disco" "${FREE_GB:-?} GB livres (precisa 8 GB)"; fi

exit $FAIL
