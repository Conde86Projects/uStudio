#!/bin/bash
# T11 — boot de recuperação: kernel+initrd da própria imagem com
# init=/bin/bash no console serial (acesso root sem credencial).
# Uso: bash poc/emulator/boot-recovery.sh   (sobe e espera a serial)
# Depois: python3 poc/emulator/ttyexec.py '<comando>' ... (roda comandos)
# Por fim: bash poc/emulator/boot.sh stop  (QMP quit desliga)
set -euo pipefail

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
EMUL="$REPO/poc/emulator"
IMG="$EMUL/images"
RUNTIME="${XDG_RUNTIME_DIR:-/tmp}"
SOCK="$RUNTIME/ustudio-t11.qmp"
TTY="$RUNTIME/ustudio-t11-tty"
OVERLAY="$IMG/t11-overlay.qcow2"

[ -f "$IMG/vmlinuz-7.0.0-38-generic" ] || { echo "falta kernel: veja RESULTADOS"; exit 1; }
if pgrep -f 'qemu-system-x86_64.*ustudio-t11' >/dev/null; then
    echo "já rodando"
    exit 0
fi
rm -f "$SOCK" "$TTY"
setsid -f qemu-system-x86_64 \
    -name ustudio-t11 \
    -machine q35 -accel kvm -cpu host -smp 4 -m 3072 \
    -display none \
    -kernel "$IMG/vmlinuz-7.0.0-38-generic" \
    -initrd "$IMG/initrd.img-7.0.0-38-generic" \
    -append "root=/dev/vda3 rw init=/bin/bash console=ttyS0,115200n8" \
    -serial "unix:$TTY,server=on,wait=off" \
    -drive "file=$OVERLAY,if=virtio,format=qcow2" \
    -vnc 127.0.0.1:1 \
    -netdev user,id=n0,hostfwd=tcp:127.0.0.1:2222-:22 -device virtio-net-pci,netdev=n0 \
    -qmp "unix:$SOCK,server=on,wait=off" \
    </dev/null >>"$EMUL/qemu.log" 2>&1
echo "recovery no ar; serial em $TTY"
for _ in $(seq 1 30); do
    [ -S "$TTY" ] && break
    sleep 1
done
export USTUDIO_QMP="$SOCK"
python3 "$EMUL/qmp.py" query-status
