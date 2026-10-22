#!/usr/bin/env python3
# T11 — cliente QMP mínimo (handshake + um comando por chamada).
# Uso: USTUDIO_QMP=/run/.../t11.qmp qmp.py query-status
#      USTUDIO_QMP=... qmp.py screendump '{"filename": "/tmp/tela.ppm"}'
"""Fala QMP com a VM (status, screendump)."""
import json
import os
import socket
import sys


def uma_chamada(sock_path, comando, args):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(15)
        s.connect(sock_path)
        f = s.makefile("r", encoding="utf-8")
        f.readline()  # saudação
        s.sendall(b'{"execute": "qmp_capabilities"}\n')
        f.readline()  # ack
        pedido = {"execute": comando}
        if args:
            pedido["arguments"] = args
        s.sendall((json.dumps(pedido) + "\n").encode())
        # Respostas assíncronas (eventos) vêm com "event"; a final tem "return".
        while True:
            linha = f.readline()
            if not linha:
                raise RuntimeError("QMP fechou sem resposta")
            msg = json.loads(linha)
            if "return" in msg or "error" in msg:
                return msg


def main():
    sock = os.environ.get("USTUDIO_QMP", "")
    if not sock or len(sys.argv) < 2:
        print("uso: USTUDIO_QMP=<socket> qmp.py <comando> [args-json]", file=sys.stderr)
        return 2
    args = json.loads(sys.argv[2]) if len(sys.argv) > 2 else None
    print(json.dumps(uma_chamada(sock, sys.argv[1], args)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
