#!/usr/bin/env python3
# T11 — executa comandos no bash de recuperação via serial.
# Uso: ttyexec.py '<comando 1>' ['<comando 2>' ...]
# Devolve a saída agregada; falha se o prompt não aparecer em 90 s.
"""Piloto da serial do boot de recuperação."""
import os
import socket
import sys
import time

PROMPTS = (b"bash-", b"# ")


def ler_ate(f, marcas, prazo):
    fim = time.time() + prazo
    buf = b""
    while time.time() < fim:
        try:
            parte = f.recv(65536)
        except socket.timeout:
            parte = b""
        if parte:
            buf += parte
            if any(m in buf for m in marcas):
                return buf
    raise RuntimeError(f"sem prompt após {prazo}s; saiu: {buf[-500:]!r}")


def main():
    tty = os.environ.get(
        "USTUDIO_TTY", f"{os.environ.get('XDG_RUNTIME_DIR', '/tmp')}/ustudio-t11-tty"
    )
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.settimeout(2)
    s.connect(tty)
    # A saída anterior à conexão se perde: cutuca o bash primeiro.
    time.sleep(1.0)
    s.sendall(b"\n")
    out = [ler_ate(s, PROMPTS, 60)]
    for cmd in sys.argv[1:]:
        s.sendall(cmd.encode() + b"\n")
        time.sleep(1.0)
        out.append(ler_ate(s, PROMPTS, 30))
    # Marca o fim de cada comando de forma legível.
    texto = b"\n".join(out).decode("utf-8", "replace")
    print(texto[-6000:])
    s.close()


if __name__ == "__main__":
    main()
