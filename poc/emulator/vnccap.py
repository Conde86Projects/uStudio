#!/usr/bin/env python3
# T11 — cliente VNC mínimo (RFB 3.8, codificação raw): captura um quadro.
# Uso: vnccap.py 127.0.0.1 5901 /saida/sem/extensao
# Gera .ppm (fiel) + .png (relatório, via PIL).
"""Captura um quadro do VNC (prova de que o Lomiri aparece no VNC)."""
import socket
import struct
import sys


def ler(exato, f):
    buf = b""
    while len(buf) < exato:
        parte = f.recv(exato - len(buf))
        if not parte:
            raise RuntimeError("VNC fechou a conexão")
        buf += parte
    return buf


def main():
    host, porta, saida = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    s = socket.create_connection((host, porta), timeout=20)
    try:
        if ler(12, s) != b"RFB 003.008\n":
            raise RuntimeError("servidor não fala RFB 3.8")
        s.sendall(b"RFB 003.008\n")
        n = ler(1, s)[0]
        tipos = list(ler(n, s))
        if 1 not in tipos:
            raise RuntimeError(f"sem autenticação nula (tipos: {tipos})")
        s.sendall(b"\x01")
        resultado = struct.unpack(">I", ler(4, s))[0]
        if resultado != 0:
            raise RuntimeError(f"SecurityResult={resultado}")
        s.sendall(b"\x01")  # ClientInit compartilhado
        largura, altura = struct.unpack(">HH", ler(4, s))
        formato = ler(16, s)
        bpp, profundidade, big, truecolor = struct.unpack(">BBBB", formato[:4])
        nome_len = struct.unpack(">I", ler(4, s))[0]
        nome = ler(nome_len, s).decode("utf-8", "replace")
        print(f"servidor: {nome!r} {largura}x{altura} {bpp}bpp")
        if not truecolor or bpp not in (16, 32):
            raise RuntimeError(f"formato sem suporte: {formato!r}")
        # Só raw: simples e sempre suportado.
        s.sendall(struct.pack(">BxH", 2, 1) + struct.pack(">i", 0))
        # Um quadro completo, sem incremental.
        s.sendall(struct.pack(">BBHHHH", 3, 0, 0, 0, largura, altura))
        px = bytearray(largura * altura * 3)
        while True:
            tipo = ler(1, s)[0]
            if tipo == 0:  # FramebufferUpdate
                ler(1, s)
                nrect = struct.unpack(">H", ler(2, s))[0]
                for _ in range(nrect):
                    x, y, w, h = struct.unpack(">HHHH", ler(8, s))
                    enc = struct.unpack(">i", ler(4, s))[0]
                    if enc != 0:
                        raise RuntimeError(f"codificação {enc} (pedi raw)")
                    if bpp == 32:
                        bruto = ler(w * h * 4, s)
                        for i in range(w * h):
                            o = (y * largura + x) + (i // w) * largura + (i % w)
                            px[o * 3 : o * 3 + 3] = bruto[i * 4 + 1 : i * 4 + 4] if not big else bruto[i * 4 : i * 4 + 3]
                    else:  # 16bpp RGB565
                        bruto = ler(w * h * 2, s)
                        for i in range(w * h):
                            v = struct.unpack(">H", bruto[i * 2 : i * 2 + 2])[0]
                            o = (y * largura + x) + (i // w) * largura + (i % w)
                            px[o * 3] = ((v >> 11) & 31) * 255 // 31
                            px[o * 3 + 1] = ((v >> 5) & 63) * 255 // 63
                            px[o * 3 + 2] = (v & 31) * 255 // 31
                break
            elif tipo == 1:  # SetColourMapEntries
                ler(1, s)
                n = struct.unpack(">H", ler(2, s))[0]
                ler(n * 6, s)
            elif tipo == 2:  # Bell
                pass
            elif tipo == 3:  # ServerCutText
                ler(3, s)
                n = struct.unpack(">I", ler(4, s))[0]
                ler(n, s)
            else:
                raise RuntimeError(f"mensagem {tipo}")
        with open(saida + ".ppm", "wb") as f:
            f.write(f"P6\n{largura} {altura}\n255\n".encode() + bytes(px))
        from PIL import Image

        Image.open(saida + ".ppm").save(saida + ".png")
        print(f"quadro: {saida}.png ({largura}x{altura})")
    finally:
        s.close()


if __name__ == "__main__":
    main()
