# uStudio

Estúdio de apps para Ubuntu Touch: Designer visual que edita o QML de
verdade, emulador com o Lomiri numa VM e console de comandos e logs.
Spec em [doc/README.md](doc/README.md), plano do M0 em [tasks/plan.md](tasks/plan.md).

Repositório **privado**: `github.com/Conde86Projects/uStudio`.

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
