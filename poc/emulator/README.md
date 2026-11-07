# emulator

## Overview

Harness T11 do emulador: boota a imagem PDK amd64 no QEMU/KVM (modo gráfico ou recuperação via serial) e pilota a VM por QMP, serial e VNC. Escopo deste contrato: só os `*.py`/`*.sh` da raiz; `images/`, `keys/`, `capturas/` e `qemu.log` são testdata/logs excluídos.

## Interface

- [qmp.py:uma_chamada](qmp.py) — handshake QMP + um comando (`query-status`, `screendump`); ignora eventos, devolve a resposta `return`/`error`.
- [qmp.py:main](qmp.py) — `USTUDIO_QMP=<socket> qmp.py <comando> [args-json]` (código 2 sem socket/comando).
- [ttyexec.py:main](ttyexec.py) — roda comandos no bash de recuperação via serial (`USTUDIO_TTY`); falha se o prompt (`bash-`, `# `) não aparecer em 90 s; imprime os últimos 6000 caracteres.
- [ttyexec.py:ler_ate](ttyexec.py) — lê do socket até uma das marcas ou o prazo.
- [vnccap.py:main](vnccap.py) — captura um quadro VNC (RFB 3.8, raw, 16/32 bpp); `vnccap.py <host> <porta> <saida-sem-extensao>` gera `.ppm` + `.png`.
- [vnccap.py:ler](vnccap.py) — lê exatamente N bytes ou falha (`VNC fechou a conexão`).
- [boot.sh:start|stop|status](boot.sh) — `start` cria o overlay qcow2 (base intacta), sobe o QEMU destacado (`ustudio-t11`, VGA `1224x2700`, VNC `:1`, QMP) e espera o socket; `stop` desliga via `system_powerdown`; `status` consulta `query-status`.
- [boot-recovery.sh](boot-recovery.sh) (fluxo de topo, sem função `main`) — boot de recuperação (kernel+initrd da imagem, `init=/bin/bash`, console serial em `$RUNTIME/ustudio-t11-tty`).
- [qmp.sh](qmp.sh) (fluxo de topo, sem função `main`) — atalho: exporta `USTUDIO_QMP` e delega a `qmp.py`.
- [fetch-image.sh:main](fetch-image.sh) — baixa a imagem PDK (`--canal noble|focal`; `focal` recusado) para `images/` e valida o `xz`.

## Invariants

- Base somente leitura: restaurar = apagar o overlay (`t11-overlay.qcow2`).
- Imagem ausente aborta: `boot.sh start` exige a base (`rode fetch-image.sh`); `boot-recovery.sh` exige o kernel (`veja RESULTADOS`).
- Segunda instância é no-op: `já rodando` se o processo `qemu-system-x86_64.*ustudio-t11` existir.
- QMP exige `qmp_capabilities` antes de cada comando; respostas assíncronas (`event`) são puladas.
- VNC exige RFB 3.8 + autenticação nula + codificação raw; outra codificação aborta.

## Side Effects

- Processo: QEMU destacado via `setsid` (log em `qemu.log`, excluído); `stop` mata via `pkill`.
- Rede: VNC em `127.0.0.1:1`; redirecionamentos `2222→22`, `5555→5555`.
- Disco: overlay qcow2 + imagem (~4 GB) em `images/` (excluídos do git).
- Ambiente: `T11_DISPLAY`/`T11_VGA` (fallback sem GL), `T11_CANAL`, `USTUDIO_QMP`, `USTUDIO_TTY`.

## Verification

- Run: `cargo test` (harness operacional; sem suite própria — verificado pelos fluxos T11: `boot.sh status`, `qmp.py query-status`, captura VNC).
