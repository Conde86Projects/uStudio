#!/usr/bin/env bash
#
# Roteiro do snap do uStudio: leva você, passo a passo, pelo que só você pode
# fazer (sudo, conta da Snap Store, pedido de classic). Plano: tasks/plano-0.3.0.md §5.
#
# Everything above the "STAGES" marker is the wizard library: do not hand-edit
# it. Author the per-step stages below the marker.

set -euo pipefail

# ──────────────────────────────────────────────────────────────────────────
# Wizard library: delightful, consistent UX, identical across every wizard.
# ──────────────────────────────────────────────────────────────────────────

if [[ -t 1 ]] && command -v tput >/dev/null 2>&1 && [[ "$(tput colors 2>/dev/null || echo 0)" -ge 8 ]]; then
  BOLD=$(tput bold); DIM=$(tput dim); RESET=$(tput sgr0)
  BLUE=$(tput setaf 4); GREEN=$(tput setaf 2); YELLOW=$(tput setaf 3)
else
  BOLD=""; DIM=""; RESET=""; BLUE=""; GREEN=""; YELLOW=""
fi

# Author sets this at the top of the stages section.
TOTAL_STAGES=0

_STAGE_INDEX=0
ENV_FILE="${ENV_FILE:-.env}"
WRITTEN_ENV=()    # KEYs written to ENV_FILE this run
WRITTEN_SECRET=() # secret NAMEs set this run
SKIPPED=()        # things we couldn't do (e.g. gh missing)

# _clear wipes the terminal so only the current step is on screen. No-op when
# output isn't a terminal, so piped logs stay readable.
_clear() {
  [[ -t 1 ]] || return 0
  if command -v tput >/dev/null 2>&1 && tput clear 2>/dev/null; then return 0; fi
  printf '\033[2J\033[3J\033[H'
}

# banner "Title" shows the opening frame: what this wizard does.
banner() {
  _clear
  printf '\n%s%s  %s%s\n' "$BOLD" "$BLUE" "$1" "$RESET"
  printf '%s  %s stages%s\n\n' "$DIM" "$TOTAL_STAGES" "$RESET"
  printf '%s  You drive the browser; this wizard tells you exactly what to do and\n' "$DIM"
  printf '  captures the values you copy back. Stop any time with Ctrl-C and re-run\n'
  printf '  later, since it remembers values already saved.%s\n' "$RESET"
  pause "Ready to start?"
}

# stage "Name" clears the screen, then announces a stage and shows progress.
# Clearing keeps only the current step on screen.
stage() {
  _clear
  _STAGE_INDEX=$((_STAGE_INDEX + 1))
  printf '\n%s%s▸ Stage %s/%s · %s%s\n' \
    "$BOLD" "$BLUE" "$_STAGE_INDEX" "$TOTAL_STAGES" "$1" "$RESET"
}

# say "..." prints a plain instruction line.
say()  { printf '  %s\n' "$1"; }
# step "..." is a numbered-feeling action the human takes in the browser.
step() { printf '  %s•%s %s\n' "$BLUE" "$RESET" "$1"; }
note() { printf '  %s%s%s\n' "$DIM" "$1" "$RESET"; }
warn() { printf '  %s⚠ %s%s\n' "$YELLOW" "$1" "$RESET"; }

# open_url URL opens it in the human's browser, cross-platform incl. WSL.
open_url() {
  local url="$1"
  printf '  %s↗ opening%s %s\n' "$GREEN" "$RESET" "$url"
  { if   command -v wslview     >/dev/null 2>&1; then wslview "$url"
    elif command -v explorer.exe >/dev/null 2>&1; then explorer.exe "$url"
    elif command -v xdg-open    >/dev/null 2>&1; then xdg-open "$url"
    elif command -v open        >/dev/null 2>&1; then open "$url"
    else false; fi
  } >/dev/null 2>&1 || warn "couldn't open a browser, so visit it manually: $url"
}

# pause "msg" waits for the human to confirm they've done the manual part.
pause() {
  printf '  %s%s%s ' "$DIM" "${1:-Press Enter to continue}" "$RESET"
  read -r _ || true
}

# confirm "question" is a y/N gate; returns success on yes.
confirm() {
  local reply=""
  printf '  %s? %s [y/N] ' "$YELLOW" "$1"
  read -r reply || true
  [[ "$reply" =~ ^[Yy] ]]
}

# _existing KEY: current value of KEY in ENV_FILE, if any, with write_env's single
# quotes or a plain dotenv double-quoted value undone.
_existing() {
  [[ -f "$ENV_FILE" ]] || return 1
  local line value sq="'\\''"; line=$(grep -E "^${1}=" "$ENV_FILE" | tail -n1) || return 1
  value="${line#*=}"
  if [[ "$value" == \'*\' ]]; then value="${value:1:${#value}-2}"; value="${value//"$sq"/\'}"
  elif [[ "$value" == \"*\" ]]; then
    value="${value:1:${#value}-2}"
    [[ "$value" == *[\\\$\"]* ]] && return 1   # escapes, $ or ": can't decode safely; ask again
  fi
  printf '%s' "$value"
}

# ask KEY "Prompt" reads a value into $KEY. Offers the existing .env value as
# a default on re-runs (Enter keeps it). Visible input (non-secret), edited
# with Readline. Fails at EOF with no input.
ask() {
  local key="$1" prompt="$2" current input s=$'\001' e=$'\002' p rc=0
  current=$(_existing "$key" || true)
  # Readline needs the colour codes wrapped in \001..\002 to place the cursor.
  p="  $s$BOLD$e$prompt$s$RESET$e "
  [[ -n "$current" ]] && p+="$s$DIM$e[Enter keeps current]$s$RESET$e "
  read -e -r -p "$p" input || rc=1
  if (( rc )) && [[ -z "$input" ]]; then return 1; fi
  [[ -z "$input" && -n "$current" ]] && input="$current"
  printf -v "$key" '%s' "$input"
}

# ask_secret KEY "Prompt" is like ask, but input is hidden.
ask_secret() {
  local key="$1" prompt="$2" current input rc=0
  current=$(_existing "$key" || true)
  if [[ -n "$current" ]]; then
    printf '  %s%s%s %s[Enter keeps current]%s ' "$BOLD" "$prompt" "$RESET" "$DIM" "$RESET"
  else
    printf '  %s%s%s ' "$BOLD" "$prompt" "$RESET"
  fi
  read -rs input || rc=1
  printf '\n'
  if (( rc )) && [[ -z "$input" ]]; then return 1; fi
  [[ -z "$input" && -n "$current" ]] && input="$current"
  printf -v "$key" '%s' "$input"
}

# write_env KEY VALUE upserts KEY='VALUE' into ENV_FILE (replaces any existing
# line) and sets $KEY. Idempotent. Creates ENV_FILE at mode 0600; writes through
# a symlink and keeps an existing file's mode.
write_env() {
  local key="$1" value="$2" tmp sq="'\\''"
  [[ -e "$ENV_FILE" ]] || (umask 077 && : > "$ENV_FILE")
  tmp=$(mktemp)
  grep -vE "^${key}=" "$ENV_FILE" > "$tmp" || true
  printf "%s='%s'\n" "$key" "${value//\'/$sq}" >> "$tmp"
  cat "$tmp" > "$ENV_FILE"
  rm -f "$tmp"
  printf -v "$key" '%s' "$value"
  WRITTEN_ENV+=("$key")
  printf '  %s✓ wrote%s %s → %s\n' "$GREEN" "$RESET" "$key" "$ENV_FILE"
}

# set_secret NAME VALUE sets a GitHub Actions repo secret via gh. Falls back
# to a warning (and records it) if gh is unavailable or unauthenticated.
set_secret() {
  local name="$1" value="$2"
  if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
    if printf '%s' "$value" | gh secret set "$name" >/dev/null 2>&1; then
      WRITTEN_SECRET+=("$name")
      printf '  %s✓ set%s GitHub secret %s\n' "$GREEN" "$RESET" "$name"
      return
    fi
  fi
  SKIPPED+=("GitHub secret $name (set it manually: gh secret set $name)")
  warn "skipped GitHub secret $name: gh not ready; set it later"
}

# set_var NAME VALUE sets a GitHub Actions repo variable (non-secret).
set_var() {
  local name="$1" value="$2"
  if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
    if gh variable set "$name" --body "$value" >/dev/null 2>&1; then
      printf '  %s✓ set%s GitHub variable %s\n' "$GREEN" "$RESET" "$name"
      return
    fi
  fi
  SKIPPED+=("GitHub variable $name")
  warn "skipped GitHub variable $name, gh not ready; set it later"
}

# finish clears, then shows a closing summary of everything configured.
finish() {
  _clear
  printf '\n%s%s  ✓ Setup complete%s\n' "$BOLD" "$GREEN" "$RESET"
  (( ${#WRITTEN_ENV[@]} ))    && note "wrote ${#WRITTEN_ENV[@]} value(s) to $ENV_FILE: ${WRITTEN_ENV[*]}"
  (( ${#WRITTEN_SECRET[@]} )) && note "set ${#WRITTEN_SECRET[@]} GitHub secret(s): ${WRITTEN_SECRET[*]}"
  if (( ${#SKIPPED[@]} )); then
    printf '\n'; warn "still to do by hand:"
    for s in "${SKIPPED[@]}"; do note "  - $s"; done
  fi
  printf '\n'
}

# ──────────────────────────────────────────────────────────────────────────
# STAGES: author this section. One stage() per step the human takes.
# Replace the example below. Set TOTAL_STAGES to match the stages you write.
# Keep every stage inside run_wizard and the last line as is: bash then parses
# the whole file before the first prompt, so an edit mid-run can't break it.
# ──────────────────────────────────────────────────────────────────────────

run_wizard() {

TOTAL_STAGES=7

# Raiz do repositório (este script mora em packaging/snap/).
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
LOG=/tmp/ustudio-snap-build.log

# rodar CMD...: mostra o comando e roda (o sudo pede a sua senha aqui).
rodar() { printf '  %s$ %s%s\n' "$DIM" "$*" "$RESET"; "$@"; }

# como_lxd COMANDO: roda no grupo lxd (um grupo recém-adicionado só vale em
# terminal novo; o `sg` resolve sem fechar este).
como_lxd() {
  local cmd="set -o pipefail; $1"
  if id -nG | tr ' ' '\n' | grep -qx lxd; then bash -c "$cmd"; else sg lxd -c "bash -c $(printf '%q' "$cmd")"; fi
}

banner "uStudio · snap beta (classic)"

# ── 1 ─────────────────────────────────────────────────────────────────────
stage "Instalar o snapcraft e o LXD"
say "O snapcraft constrói o snap dentro de um contêiner do LXD (Ubuntu 24.04 limpo)."
if command -v snapcraft >/dev/null 2>&1 && command -v lxc >/dev/null 2>&1; then
  say "Já instalados: $(snapcraft --version 2>/dev/null | head -n1)."
else
  say "Vão ser rodados (o sudo pede a sua senha):"
  note "sudo snap install snapcraft --classic"
  note "sudo snap install lxd"
  note "sudo lxd init --auto"
  if confirm "Rodar agora?"; then
    command -v snapcraft >/dev/null 2>&1 || rodar sudo snap install snapcraft --classic
    command -v lxc >/dev/null 2>&1 || rodar sudo snap install lxd
    rodar sudo lxd init --auto
  else
    warn "Sem snapcraft e LXD o build não roda. Rode esta etapa de novo quando puder."
    exit 1
  fi
fi
if ! id -nG | tr ' ' '\n' | grep -qx lxd; then
  say "Seu usuário ainda não está no grupo lxd (precisa para o snapcraft usar o LXD)."
  if confirm "Adicionar $USER ao grupo lxd?"; then rodar sudo usermod -aG lxd "$USER"; fi
  note "O grupo novo só vale em terminal novo; este roteiro usa 'sg lxd' e não precisa fechar nada."
fi
warn "Você tem Docker neste computador. Docker e LXD brigam pela rede (o contêiner do build"
warn "fica sem internet). Se o build falhar baixando pacotes, a etapa 4 mostra a correção."
pause "Enter para continuar"

# ── 2 ─────────────────────────────────────────────────────────────────────
stage "Entrar na Snap Store"
say "A Store usa uma conta Ubuntu One (a mesma do Launchpad/Ubuntu)."
if snapcraft whoami 2>/dev/null | grep -qi "email"; then
  say "Você já está logado:"
  snapcraft whoami 2>/dev/null | sed 's/^/    /'
else
  step "O navegador vai abrir: entre (ou crie a conta) e autorize o snapcraft."
  rodar snapcraft login
fi
pause "Enter para continuar"

# ── 3 ─────────────────────────────────────────────────────────────────────
stage "Registrar o nome 'ustudio'"
say "Em 2026-11-14 o nome 'ustudio' estava livre na Store (snap info → 'no snap found')."
if snapcraft names 2>/dev/null | awk '{print $1}' | grep -qx ustudio; then
  say "O nome 'ustudio' já está registrado na sua conta."
else
  warn "Registrar reserva o nome para a sua conta e não dá para desfazer."
  if confirm "Registrar 'ustudio' agora?"; then
    rodar snapcraft register ustudio || warn "O registro falhou (nome tomado, ou conta sem permissão?)."
  else
    warn "Sem o nome registrado não dá para enviar à Store (o build local ainda funciona)."
  fi
fi
pause "Enter para continuar"

# ── 4 ─────────────────────────────────────────────────────────────────────
stage "Construir o snap"
say "Roda 'snapcraft pack' na raiz do repositório (packaging/snap/snapcraft.yaml é um rascunho:"
say "o primeiro build costuma apontar ajustes). Leva vários minutos: compila o Rust e o Qt."
say "A saída fica em $LOG."
cd "$ROOT"
# O snapcraft procura snap/snapcraft.yaml na raiz.
mkdir -p "$ROOT/snap"
cp "$ROOT/packaging/snap/snapcraft.yaml" "$ROOT/snap/snapcraft.yaml"
note "copiei packaging/snap/snapcraft.yaml para snap/snapcraft.yaml (onde o snapcraft procura; não vai para o git)"
if confirm "Construir agora?"; then
  if como_lxd "cd '$ROOT' && snapcraft pack 2>&1 | tee '$LOG'"; then
    say "Construído:"
    ls -1 "$ROOT"/ustudio_*.snap 2>/dev/null | sed 's/^/    /'
  else
    warn "O build falhou. Duas coisas a tentar antes de me chamar:"
    note "1) Sem internet dentro do contêiner (Docker + LXD):"
    note "   sudo iptables -I DOCKER-USER -i lxdbr0 -j ACCEPT"
    note "   sudo iptables -I DOCKER-USER -o lxdbr0 -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT"
    note "2) Erro no yaml, em pacote ou em variável do Qt: me mande estas linhas:"
    note "   tail -n 60 $LOG"
    SKIPPED+=("o build do snap falhou: me mande: tail -n 60 $LOG")
    finish
    exit 1
  fi
else
  SKIPPED+=("construir o snap (rode 'snapcraft pack' na raiz do repositório)")
fi
pause "Enter para continuar"

# ── 5 ─────────────────────────────────────────────────────────────────────
stage "Instalar e testar o snap"
SNAP_FILE=$(ls -1t "$ROOT"/ustudio_*.snap 2>/dev/null | head -n1 || true)
if [[ -z "$SNAP_FILE" ]]; then
  warn "Não achei nenhum ustudio_*.snap na raiz do repositório. Pulando o teste."
  SKIPPED+=("instalar e testar o snap")
else
  say "Arquivo: $SNAP_FILE"
  note "sudo snap install --dangerous --classic <arquivo>"
  if confirm "Instalar para teste?"; then
    rodar sudo snap install --dangerous --classic "$SNAP_FILE"
    say "Versão:"
    rodar ustudio.ustudio-app --version || warn "O app não respondeu a --version."
    say "Vou abrir a tela Ambiente e salvar uma imagem em /tmp/ustudio-snap.png."
    rodar ustudio.ustudio-app --tela=ambiente --tamanho=1280x800 --captura=/tmp/ustudio-snap.png "$ROOT/tests/fixtures/amostra" || warn "O app terminou com erro."
    open_url "file:///tmp/ustudio-snap.png"
    step "Na imagem: a lista do Ambiente aparece? Rust, git, QEMU, Docker e clickable com ✔?"
    if confirm "A imagem está certa?"; then :; else SKIPPED+=("o app do snap abriu com problema: me mande a saída acima"); fi
    step "Agora abra o app de verdade: ustudio.ustudio-app (ou pelo menu de apps)."
    step "Abra um projeto, vá ao Mapa e ao Canvas. As peças do Lomiri desenham?"
    if confirm "Tudo certo na janela?"; then :; else SKIPPED+=("o Canvas do snap não desenhou: diga qual GPU você tem (lspci | grep -i vga)"); fi
  else
    SKIPPED+=("instalar e testar o snap")
  fi
fi
pause "Enter para continuar"

# ── 6 ─────────────────────────────────────────────────────────────────────
stage "Pedir a aprovação do 'classic'"
say "Um snap classic só vai para a Store depois que revisores humanos aprovam."
say "O pedido é um tópico novo na categoria classic-confinement do fórum (em inglês). O texto abaixo já vai"
say "copiado para a área de transferência, se o seu sistema tiver wl-copy ou xclip."
PEDIDO=$(cat <<'TXT'
Title: Request for classic confinement: ustudio

Snap name: ustudio
Publisher: (your Ubuntu One account)
Source: https://gitlab.com/Conde86Projects/ustudio

uStudio is a desktop development tool for Ubuntu Touch apps: a visual Designer
that edits the real QML of the project, an emulator (QEMU/KVM running an
Ubuntu Touch image) and a console.

It needs classic confinement because it must work with the user's own tools
and files, which strict confinement cannot reach:

- It runs the host's `clickable` (which drives the host's Docker) to build,
  package and run the user's app.
- It starts QEMU/KVM virtual machines with the host's `qemu-system-x86_64`
  and `/dev/kvm`, then talks to the VM over a local socket and SSH, using the
  user's own keys in ~/.ssh.
- It opens and edits project folders anywhere the user chooses, and sends
  deleted files to the system trash (`gio trash`) and opens folders with
  `xdg-open`.

Like other IDEs and development tools in the Store, it is not a sandboxed
end-user app: it exists to run the developer's toolchain. I understand classic
snaps need manual review and will answer any questions.
TXT
)
printf '\n%s\n\n' "$PEDIDO" | sed 's/^/    /'
if command -v wl-copy >/dev/null 2>&1; then printf '%s' "$PEDIDO" | wl-copy && note "copiado (wl-copy)"
elif command -v xclip >/dev/null 2>&1; then printf '%s' "$PEDIDO" | xclip -selection clipboard && note "copiado (xclip)"; fi
open_url "https://forum.snapcraft.io/c/store-requests/classic-confinement/26"
step "Entre no fórum com a mesma conta Ubuntu One, clique em 'New Topic'."
step "Cole o título (primeira linha) e o texto, e publique."
pause "Publicou o pedido? Enter para continuar"

# ── 7 ─────────────────────────────────────────────────────────────────────
stage "Enviar para a Store (canal edge)"
say "Enviar sobe o snap para a sua conta na Store; a publicação em canais abertos de um"
say "snap classic só vale depois da aprovação da etapa anterior."
warn "Pode ficar para depois: se a Store recusar agora, é só rodar esta etapa de novo depois da aprovação."
if [[ -n "${SNAP_FILE:-}" ]] && confirm "Enviar $(basename "$SNAP_FILE") para o canal edge agora?"; then
  rodar snapcraft upload --release=edge "$SNAP_FILE" || SKIPPED+=("o envio à Store falhou (provável: falta a aprovação do classic); tente de novo depois")
else
  SKIPPED+=("enviar à Store: snapcraft upload --release=edge ustudio_*.snap (depois da aprovação do classic)")
fi

finish
}

run_wizard "$@"; exit
