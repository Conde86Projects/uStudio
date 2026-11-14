# uStudio

[English](README.md) · **Português**

Estúdio de apps para Ubuntu Touch: Designer visual que edita o QML de
verdade, emulador com o Lomiri numa VM e console de comandos e logs.
Spec em [doc/README.md](doc/README.md), plano da 0.3.0 em [tasks/plano-0.3.0.md](tasks/plano-0.3.0.md).

Repositórios: `github.com/Conde86Projects/uStudio` (origem, **privado**) e
`gitlab.com/Conde86Projects/ustudio` (espelho, **público**).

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

---

## Mapa do projeto

### System Overview
uStudio: Designer visual de apps Ubuntu Touch (edita o QML de verdade), CLI de inspeção/edição/verificação, app de consulta de exemplo, emulador Lomiri em VM, empacotamento `.deb`/OpenStore e PoCs do canvas. Motor em `crates/ustudio-core`, superfícies em `crates/ustudio-app` (Designer) e `crates/ustudio-cli` (CLI), contratos de dados em `catalog` (paleta), `consulta` (hexagramas) e `rules` (validação de estilo).

### Subdirectories & System Boundaries
- Workspace Rust: [crates](./crates/README.md) — `ustudio-core` (motor), `ustudio-cli` (CLI), `ustudio-app` (Designer), `ustudio-consulta` (app de consulta).
- Paleta de componentes: [catalog](./catalog/README.md) — 48 contratos `*.toml`, um por componente QML.
- Dataset de consulta: [consulta](./consulta/README.md) — `hexagramas.toml`, 64 hexagramas.
- Regras de estilo: [rules](./rules/README.md) — 5 `*.toml` consumidos por `style_rules.rs`.
- Distribuição: [packaging](./packaging/README.md) — `.deb` (`deb`) e OpenStore (`openstore`).
- Provas de conceito do M0: [poc](./poc/README.md) — `canvas` (fixtures), `env-check.sh` e o relatório `RESULTADOS.md`. O protótipo do canvas (`poc/app`) e os scripts do emulador (`poc/emulator`) foram removidos na 0.2.3; estão na tag `v0.2.2`.
- Spec do produto: [doc](./doc/README.md) — documentação humana (fora do contrato de código).

### Global Invariants
- O motor nunca recusa propriedade desconhecida; quem filtra é o painel.
- Staging do canvas é por processo e versionado; originais fora da amostra nunca são alterados sem hash antes/depois.
- Arquivo QML quebrado trava a sessão de edição até correção externa.
- `VER_APP == VER_CLI` ou o empacotamento aborta.
- `ustudio check` verde (zero avisos) é o que "pronto para a OpenStore" significa.

### Global Side Effects
- Escrita de `.qml`, staging em `/tmp`/`$XDG_RUNTIME_DIR`, overlays QEMU, pacotes em `dist/`.
- Processos gerados: QEMU/KVM, SSH no convidado, `clickable`, janelas Qt.

### System Verification
- Run: `cargo test`
