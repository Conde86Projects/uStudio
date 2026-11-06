# Conferir a janela em cada ambiente

Roteiro manual para um live USB ou máquina virtual. Leva uns 5 minutos por
ambiente. Em cada um, abra o uStudio com:

```bash
cargo build --release -p ustudio-app
./target/release/ustudio-app poc/canvas/sample
```

e confira os quatro pontos:

1. **Barra:** igual à dos outros programas do sistema (mesmos botões, cor e
   lado dos botões).
2. **Tamanho:** letras do uStudio do mesmo tamanho das do gerenciador de
   arquivos. Nem miúdas, nem o dobro.
3. **Nitidez:** texto sem borrão (aproxime a tela se precisar).
4. **Janela:** arrastar pela barra, maximizar, restaurar e fechar funcionam.

Se algo falhar, anote o resultado destes comandos:

```bash
echo "$XDG_CURRENT_DESKTOP $XDG_SESSION_TYPE"
gnome-shell --version
xrdb -query | grep dpi
```

## Ambientes

| Ambiente | Onde conseguir | O que esperar |
|---|---|---|
| Ubuntu 24.04 (GNOME 46, Wayland) | ISO do Ubuntu 24.04 | Barra do GNOME. Com escala 200%, tamanho certo e talvez um pouco borrado (o GNOME amplia). |
| Ubuntu 24.04 em sessão X11 | tela de login, engrenagem, "Ubuntu on Xorg" | Barra do GNOME, tamanho certo. |
| Kubuntu 24.04 (KDE, Wayland) | ISO do Kubuntu | Barra Breeze do KDE, tamanho certo e nítido. |
| Xubuntu ou Ubuntu MATE (X11) | ISO do sabor | Barra do Xfce/MATE. |
| Fedora Workstation (GNOME recente) | ISO do Fedora | Igual ao Ubuntu atual: barra do GNOME e escala certa. |

Teste com a escala da tela em 100% e em 200% (e 125% onde houver), porque o
tamanho é o ponto mais frágil.
