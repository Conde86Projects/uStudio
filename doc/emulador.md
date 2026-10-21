# Spec: uStudio Emulador, Ubuntu Touch virtual no Linux

> Status: **rascunho para revisão** · parte da suíte descrita em [README.md](README.md) · stack em [arquitetura.md](arquitetura.md)

## Premissas

1. Roda no **Linux x86_64 com KVM** (`/dev/kvm` acessível ao usuário).
2. O dispositivo virtual é uma **VM QEMU amd64** com imagem da [ubports-pdk](https://github.com/ubports/ubports-pdk). Não emulamos ARM: seria lento demais.
3. Apps **só QML** rodam igual no emulador e no aparelho. Apps com binário nativo precisam de `clickable build --arch amd64`.
4. A imagem é baixada da UBports e **não é redistribuída**.

---

## 1. Objetivo

Hoje quem não tem um aparelho UT não consegue ver o app no sistema de verdade. O `clickable desktop` roda só o app num container, sem o Lomiri, sem confinamento e sem o formato do celular. A ubports-pdk sobe uma VM, mas é uma ferramenta de linha de comando para quem desenvolve o próprio sistema.

O emulador do uStudio é o *Device Manager + Emulator + Logcat* do Android Studio para Ubuntu Touch.

| # | Como… | quero… | para… |
|---|---|---|---|
| U1 | dev sem aparelho UT | criar um "Fairphone 5 virtual" em poucos cliques | ver meu app na tela e na escala certas |
| U2 | dev | arrastar um `.click` para a janela do emulador | instalar e abrir sem terminal |
| U3 | dev no Designer | apertar ▶ Rodar | compilar o meu código, instalar e abrir num passo só |
| U4 | dev | ver o log do meu app filtrado | depurar erro de QML sem SSH manual |
| U5 | dev | usar energia, volume e girar | testar ciclo de vida e orientação |
| U6 | dev / CI | `ustudio run fp5 app.click --headless` | automatizar sem interface |

**Fora do MVP:** ARM, Windows/macOS, rede celular/SMS/chamadas, câmera e GPS reais, OpenStore dentro da VM.

---

## 2. Como funciona

```
ustudio-core (Rust)
 ├─ image_store ── baixa imagem PDK amd64 → ~/.local/share/ustudio/images/<canal>/base.qcow2 (somente leitura)
 │                 cria overlay por dispositivo → ~/.local/share/ustudio/devices/<nome>/disk.qcow2
 ├─ vm ─────────── monta args → inicia qemu-system-x86_64 → conecta no QMP (socket unix)
 │                 aguarda o evento de boot + porta SSH responder
 ├─ bridge ─────── SSH (chave própria do uStudio) → install / launch / logs / shell
 └─ tela ───────── VNC em 127.0.0.1 → cliente VNC Rust → item QML com a moldura do perfil
```

### Decisões

| Decisão | Escolha | Por quê | Descartado |
|---|---|---|---|
| Virtualização | QEMU + KVM | Nativo no Linux, rápido, e a UBports publica imagens para ele | VirtualBox (sem virtio-gpu nem toque) |
| GPU | `virtio-vga-gl` + `-display egl-headless` (virgl) | O Lomiri usa Mir e precisa de GL; no Linux o virgl funciona | llvmpipe (fica só como fallback quando não há GPU) |
| Controle | QMP | API oficial do QEMU: energia, snapshots, entrada, eventos | monitor de texto |
| Tela no app | VNC local → `QQuickPaintedItem` | Fica dentro da janela do uStudio, com moldura e botões | janela GTK do QEMU (fica como "abrir em janela separada" para máximo desempenho) |
| Toque | `virtio-multitouch-pci` + eventos via QMP `input-send-event` | O mouse do canvas vira toque de verdade; com Ctrl, faz pinça com dois dedos | ponteiro de mouse (o Lomiri trataria como desktop) |
| Canal com o convidado | SSH pela porta encaminhada | A imagem já tem sshd ⚠; não precisamos de agente | agente via virtio-serial (plano B) |
| Discos | Base somente leitura + overlay qcow2 | "Restaurar de fábrica" = apagar o overlay; vários dispositivos dividem a base | cópia completa por dispositivo |

Linha de comando base (gerada por função pura, testada sem QEMU):

```bash
qemu-system-x86_64 \
  -machine q35 -accel kvm -cpu host -smp 4 -m 3072 \
  -device virtio-vga-gl,xres=1224,yres=2700 -display egl-headless \
  -vnc 127.0.0.1:1 \
  -device virtio-multitouch-pci \
  -drive file=~/.local/share/ustudio/devices/fp5/disk.qcow2,if=virtio,format=qcow2 \
  -netdev user,id=n0,hostfwd=tcp:127.0.0.1:22201-:22 -device virtio-net-pci,netdev=n0 \
  -qmp unix:/run/user/1000/ustudio/fp5.qmp,server=on,wait=off
```

### Instalar, abrir e ver logs

| Operação | No convidado (via SSH, usuário `phablet`) |
|---|---|
| Instalar | `pkcon install-local --allow-untrusted /tmp/app.click` |
| Abrir | `lomiri-app-launch <appid>` ⚠ |
| Fechar | `lomiri-app-stop <appid>` ⚠ |
| Logs | arquivo de log do app ou `journalctl --user -f` ⚠ |
| Escala | `GRID_UNIT_PX` do perfil aplicado na sessão do Lomiri ⚠ |

⚠ = a confirmar no M0 numa imagem real. Os nomes mudaram entre o Ubuntu Touch 16.04 e o Lomiri, e não vamos chutar.

---

## 3. Estados do dispositivo

```
Criado ──start──► Ligando ──(SSH ok)──► Pronto ──stop──► Desligando ──► Desligado
   ▲                 │                    │ ▲                                │
   │                 └──timeout/erro──► Erro│ └──── restaurar snapshot ◄─────┤
   └────────────── reset (apaga overlay) ◄──┴────────────────────────────────┘
```

O diagrama detalhado, com eventos QMP, está em [fluxos.md](fluxos.md#10-ciclo-de-vida-do-dispositivo).

---

## 4. Critérios de sucesso

Medidos numa máquina com KVM e GPU, com a imagem já baixada.

**M0 — Prova de conceito (script em `poc/`)**
- [ ] A imagem PDK amd64 boota com KVM + virgl e o Lomiri aparece no VNC.
- [ ] Um clique vira toque (abre um app nativo).
- [ ] Um `.click` QML de exemplo instala por SSH e abre.
- [ ] Os itens ⚠ desta spec foram confirmados ou corrigidos aqui.

**M3 — No app**
- [ ] Tela de bloqueio em **≤ 60 s** com boot frio e **≤ 8 s** restaurando snapshot.
- [ ] `ustudio install` + `launch` em **≤ 10 s**.
- [ ] Um `console.log` do QML aparece no Console em **≤ 2 s**.
- [ ] Fechar o uStudio desliga as VMs sem corromper o disco (20 ciclos seguidos).

---

## 5. Questões em aberto

1. **A imagem PDK amd64 já existe para 24.04 noble, ou só para focal?** Isso define com qual versão o emulador testa.
2. **O SSH vem habilitado na imagem PDK, e com quais credenciais?** Se não vier: cloud-init ou agente via virtio-serial.
3. **Onde o Lomiri lê a escala (`GRID_UNIT_PX`) e como forçar a resolução** do perfil?
4. **Rotação:** simular o acelerômetro no convidado ou só trocar a resolução? (M5)
5. **Imagens focal e noble ao mesmo tempo:** precisamos das duas para testar apps dos dois alvos do Designer?
