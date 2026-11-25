# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.4.2_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Décima quarta versão
para testadores (tag `v0.4.2`): o diálogo do Canvas fica como o do Lomiri e o
conteúdo se monta arrastando peças. Notas completas (português e inglês) em
`packaging/notas-v0.4.2.md`.

- **Diálogo:** tamanho do Lomiri (38 gu, 4 gu de margem, 2 gu entre as peças,
  peças esticadas); título e subtítulo como `Label` arrastáveis; "solte aqui"
  no diálogo vazio.
- **Linha flexível:** Alinhar os filhos (Esquerda, Centro, Direita, Espaçados)
  com molas `Item { Layout.fillWidth: true }`.
- **Texto de ajuda:** nome do tema explícito no `ThemeSettings`.
- **README/env-check:** `qmlscene` na lista de pacotes (issue #14).
- **Snap:** `ustudio_0.4.2_amd64.snap` (SHA256
  `c556702ccdf9d7dce6b1ecd3691df06dd67f659647192a569ac9226faef6388b`),
  `classic`, base `core24`, `grade: stable`; passa no `testar.sh` (tela virtual,
  Wayland, X11, ícones, filhos sem `LD_LIBRARY_PATH`). Fora da Snap Store:
  `sudo snap install --dangerous --classic`. Ver `packaging/snap/README.md`.

- Versão: 0.4.2 (app == cli, travado pelo `montar.sh`)
- SHA256: 10ce85080167b6cfed1c47e4491b16e64fb4d8b8f46c6f11c74f27d26c13e293
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (50 `.toml`).

## Testes (697 verdes, 0 falhas)

- ustudio-app (bin): 427
- ustudio-core (lib): 239
- ustudio-consulta (lib): 5
- ustudio-cli (unidade): 5
- ustudio-cli (integração): 3 + 1 + 6 + 2 + 1 (check, doctor, emulador, idioma, new)
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace -- --test-threads=1`: 697 passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`: limpo.
- 21 suítes de interface (`crates/ustudio-app/tests/qml/testar*.sh`): verdes.
- `bash packaging/deb/testar.sh`: PASS controle, conteudo (com o
  catálogo), versao-cli, fumaça-offscreen, container-instala (Ubuntu 24.04
  limpo, `apt install` do `.deb` com as dependências) e container-designer
  (o Designer abre um projeto com a Paleta e o painel, em tela virtual;
  sem `LANG`, a interface abre em inglês).

## Filhas do M11

- #57 — .deb Release de produção (montar.sh de ponta a ponta).
- #58 — Conformidade OpenStore final (check verde + manifesto da loja).
- #59 — Manifesto de lançamento e relatório de conformidade (este arquivo).
