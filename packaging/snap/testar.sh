#!/usr/bin/env bash
# Teste do snap instalado (feito para pegar o que o teste em tela virtual não pega):
# abre o app em tela virtual, em Wayland e em X11 de verdade, e confere que os
# programas do computador que o app chama não herdam o ambiente do snap.
#
# Uso: com o snap instalado (sudo snap install --dangerous --classic ustudio_*.snap),
#      numa sessão gráfica:  bash packaging/snap/testar.sh [pasta-de-um-projeto]
set -u
RAIZ=$(cd "$(dirname "$0")/../.." && pwd)
PROJETO=${1:-$RAIZ/tests/fixtures/amostra}
APP=ustudio.ustudio-app
SAIDA=$(mktemp -d)
FALHAS=0

passou() { printf 'PASS %s\n' "$1"; }
falhou() { printf 'FAIL %s\n' "$1"; FALHAS=$((FALHAS + 1)); }

command -v "$APP" >/dev/null 2>&1 || { echo "FAIL snap: $APP não está instalado"; exit 1; }

# 1. Versão.
VERSAO=$("$APP" --version 2>&1 | head -n1)
[[ "$VERSAO" == ustudio-app* ]] && passou "versao ($VERSAO)" || falhou "versao: $VERSAO"

# 2. Abre e tira a captura em cada plataforma. Offscreen sozinho NÃO basta: o
#    travamento do libxkbcommon e o do Mesa só apareciam na janela de verdade.
for plat in offscreen wayland xcb; do
  if [[ "$plat" == wayland && -z "${WAYLAND_DISPLAY:-}" ]]; then echo "SKIP wayland (sem sessão Wayland)"; continue; fi
  if [[ "$plat" == xcb && -z "${DISPLAY:-}" ]]; then echo "SKIP xcb (sem DISPLAY)"; continue; fi
  png="$SAIDA/$plat.png"
  QT_QPA_PLATFORM=$plat timeout 120 "$APP" --tamanho=1280x800 --captura="$png" "$PROJETO" >"$SAIDA/$plat.log" 2>&1
  codigo=$?
  if [[ $codigo -eq 0 && -s "$png" ]]; then passou "abre-$plat"; else falhou "abre-$plat (código $codigo; veja $SAIDA/$plat.log)"; fi
done

# 3. Sem forçar a plataforma: o app escolhe sozinho (no GNOME/Wayland, xcb + escala).
timeout 120 "$APP" --tamanho=1280x800 --captura="$SAIDA/auto.png" "$PROJETO" >"$SAIDA/auto.log" 2>&1
[[ $? -eq 0 && -s "$SAIDA/auto.png" ]] && passou "abre-automatico" || falhou "abre-automatico (veja $SAIDA/auto.log)"

# 3b. Os ícones do Lomiri (limpar texto, setas) são achados dentro do snap.
if grep -q 'image://theme' "$SAIDA/auto.log"; then
  falhou "icones ($(grep -c 'image://theme' "$SAIDA/auto.log") aviso(s) de image://theme em $SAIDA/auto.log)"
else
  passou "icones"
fi

# 4. Os programas do computador não herdam o ambiente do snap. Um `gnome-shell`
#    falso no PATH grava o que enxerga; com LD_LIBRARY_PATH do snap, o de verdade
#    falha, o app não acha a escala da tela e a janela abre pequena.
FALSO=$(mktemp -d)
cat >"$FALSO/gnome-shell" <<'EOF'
#!/bin/sh
printf 'LD_LIBRARY_PATH=[%s]\n' "$LD_LIBRARY_PATH" > "$SONDA"
echo "GNOME Shell 51.0"
EOF
chmod +x "$FALSO/gnome-shell"
SONDA="$SAIDA/filho-env.txt" PATH="$FALSO:$PATH" XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME \
  timeout 120 "$APP" --tamanho=1280x800 --captura="$SAIDA/sonda.png" "$PROJETO" >/dev/null 2>&1
if grep -qx 'LD_LIBRARY_PATH=\[\]' "$SAIDA/filho-env.txt" 2>/dev/null; then
  passou "filhos-sem-LD_LIBRARY_PATH"
else
  falhou "filhos-sem-LD_LIBRARY_PATH ($(cat "$SAIDA/filho-env.txt" 2>/dev/null || echo 'a sonda não rodou'))"
fi
rm -rf "$FALSO"

echo "Saídas em $SAIDA"
[[ $FALHAS -eq 0 ]] && echo "TUDO CERTO" || echo "$FALHAS falha(s)"
exit "$FALHAS"
