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

Provas do M0 e comandos usados: [poc/RESULTADOS.md](poc/RESULTADOS.md).
