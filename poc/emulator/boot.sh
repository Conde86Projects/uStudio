#!/bin/bash
# T11 — boota a imagem PDK amd64 no QEMU/KVM (linha de doc/emulador.md §2).
# Uso: bash poc/emulator/boot.sh {start|stop|status}
#   start: cria o overlay (base intacta), sobe o QEMU destacado e espera o QMP.
#   stop: desliga via QMP (system_powerdown) e limpa pid/socket.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
EMUL="$REPO/poc/emulator"
IMG="$EMUL/images"
RUNTIME="${XDG_RUNTIME_DIR:-/tmp}"
SOCK="$RUNTIME/ustudio-t11.qmp"
LOG="$EMUL/qemu.log"
OVERLAY="$IMG/t11-overlay.qcow2"
CANAL="${T11_CANAL:-noble}"
BASE="$IMG/ubuntu-touch-pdk-img-amd64-${CANAL}.raw"

case "${1:-}" in
    start)
        [ -f "$BASE" ] || { echo "falta a imagem: rode fetch-image.sh"; exit 1; }
        if pgrep -f 'qemu-system-x86_64.*ustudio-t11' >/dev/null; then
            echo "já rodando"
            exit 0
        fi
        rm -f "$SOCK"
        if [ ! -f "$OVERLAY" ]; then
            # Base somente leitura + overlay (restaurar = apagar o overlay).
            qemu-img create -f qcow2 -F raw -b "$BASE" "$OVERLAY" >/dev/null
        fi
        # T11_DISPLAY/T11_VGA permitem o fallback sem GL (llvmpipe no
        # convidado) quando o pacote qemu-system-modules-opengl não está
        # instalado. Padrão = linha da spec (virgl).
        DISPLAY_BE="${T11_DISPLAY:-egl-headless}"
        VGA_DEV="${T11_VGA:-virtio-vga-gl}"
        # Linha da spec: virtio-vga-gl + egl-headless (virgl). Exige o
        # pacote qemu-system-modules-opengl instalado no host; sem ele,
        # rode com T11_DISPLAY=none T11_VGA=virtio-vga (llvmpipe).
        case "$VGA_DEV" in
            virtio-vga-gl|virtio-vga) VGA_RES=",xres=1224,yres=2700";;
            *) VGA_RES="";;
        esac
        setsid -f qemu-system-x86_64 \
            -name ustudio-t11 \
            -machine q35 -accel kvm -cpu host -smp 4 -m 3072 \
            -device "${VGA_DEV}${VGA_RES}" -display "$DISPLAY_BE" \
            -vnc 127.0.0.1:1 \
            -device virtio-multitouch-pci \
            -drive "file=$OVERLAY,if=virtio,format=qcow2" \
            -netdev user,id=n0,hostfwd=tcp:127.0.0.1:2222-:22,hostfwd=tcp:127.0.0.1:5555-:5555 -device virtio-net-pci,netdev=n0 \
            -audiodev none,id=snd0 -device AC97,audiodev=snd0 \
            -qmp "unix:$SOCK,server=on,wait=off" \
            </dev/null >>"$LOG" 2>&1
        echo "qemu destacado, log $LOG"
        for _ in $(seq 1 30); do
            [ -S "$SOCK" ] && break
            sleep 1
        done
        export USTUDIO_QMP="$SOCK"
        python3 "$EMUL/qmp.py" query-status
        ;;
    stop)
        if [ -S "$SOCK" ]; then
            export USTUDIO_QMP="$SOCK"
            python3 "$EMUL/qmp.py" system_powerdown || true
            sleep 5
        fi
        pkill -f 'qemu-system-x86_64.*ustudio-t11' || true
        rm -f "$SOCK"
        echo "parado"
        ;;
    status)
        if pgrep -f 'qemu-system-x86_64.*ustudio-t11' >/dev/null; then
            export USTUDIO_QMP="$SOCK"
            python3 "$EMUL/qmp.py" query-status
        else
            echo "parado"
        fi
        ;;
    *)
        echo "uso: $0 {start|stop|status}"
        exit 1
        ;;
esac
