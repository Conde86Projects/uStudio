#!/bin/bash
# T0 — verificação do ambiente do uStudio (semente do `ustudio doctor`).
# Só lê o sistema, nada instala. Saída: uma linha ✔/✖ por item.
# Uso: bash poc/env-check.sh
FAIL=0
ok()   { echo "✔ $1 ($2)"; }
fail() { echo "✖ $1 ($2)"; FAIL=1; }

# Rust estável
if command -v rustc >/dev/null 2>&1; then ok "Rust estável" "$(rustc --version)"; else fail "Rust estável" "rustc não encontrado"; fi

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
command -v qmlscene >/dev/null 2>&1 || fail "qmlscene" "não encontrado"

# GPU (virgl ou llvmpipe): direct rendering ou /dev/dri
if [ -e /dev/dri/card0 ] || [ -e /dev/dri/renderD128 ]; then ok "GPU (virgl ou llvmpipe)" "$(ls /dev/dri/ | tr '\n' ' ')"; else fail "GPU (virgl ou llvmpipe)" "sem /dev/dri"; fi

# Espaço em disco (precisa 8 GB)
FREE_GB=$(df -BG --output=avail /home/conde/Projetos/uStudio 2>/dev/null | tail -n1 | tr -dc '0-9')
if [ "${FREE_GB:-0}" -ge 8 ]; then ok "Espaço em disco" "${FREE_GB} GB livres"; else fail "Espaço em disco" "${FREE_GB:-?} GB livres (precisa 8 GB)"; fi

exit $FAIL
