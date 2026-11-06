# uStudio

Estúdio de apps para Ubuntu Touch: Designer visual que edita o QML de
verdade, emulador com o Lomiri numa VM e console de comandos e logs.
Spec em [doc/README.md](doc/README.md), plano do M0 em [tasks/plan.md](tasks/plan.md).

Repositórios **privados**: `github.com/Conde86Projects/uStudio` (origem) e
`gitlab.com/Conde86Projects/ustudio` (espelho).

## Telas

O Designer com a `LoginPage` de exemplo (Fairphone 5, Canvas + Árvore +
Paleta + Propriedades), nos temas escuro e claro:

![Canvas escuro](doc/imagens/login-canvas-escuro.png)
![Canvas claro](doc/imagens/login-canvas-claro.png)

## Como clonar e rodar (T0)

```bash
git clone git@github.com:Conde86Projects/uStudio.git
cd uStudio
bash poc/env-check.sh
```

O script só lê o sistema e imprime ✔/✖ por item (Rust, git, `/dev/kvm`,
QEMU, Docker, clickable, Qt 5.15 + Lomiri, GPU, disco). Nada é instalado.

Teste visual do Qt (manual — confirma que a janela aparece na tela):

```bash
qmlscene poc/canvas-t0-test.qml
```

Compilar e abrir o uStudio (abre no Início; com a pasta de um projeto no fim,
abre direto no Designer):

```bash
cargo build --release -p ustudio-app
./target/release/ustudio-app
./target/release/ustudio-app poc/canvas/sample
```

Provas do M0 e comandos usados: [poc/RESULTADOS.md](poc/RESULTADOS.md).

### Moldura da janela

O uStudio usa a moldura do seu ambiente:

| Ambiente | Moldura |
|---|---|
| GNOME no Wayland (Ubuntu) | a do GNOME, igual à dos apps GTK (via XWayland; no GNOME 47+ com a escala da tela lida do `Xft.dpi`, antes disso o GNOME amplia a janela); com o plugin `qadwaitadecorations` instalado, a Adwaita no Wayland |
| KDE Plasma no Wayland | Breeze, desenhada pelo KWin |
| Qualquer sessão X11 | a do gerenciador de janelas |
| Outros compositores Wayland | o padrão do Qt |

Quem define `QT_QPA_PLATFORM` ou `QT_WAYLAND_DECORATION` manda: o uStudio
não mexe nessas variáveis. Roteiro para conferir em cada ambiente:
[docs/teste-ambientes.md](docs/teste-ambientes.md).
