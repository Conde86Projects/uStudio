# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.2.2_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Quinta versão
para testadores (tag `v0.2.2`): conserta o Importar da 0.2.1, que movia
o arquivo de entrada do app quando ele não se chama `Main.qml`; abre
projeto com arquivos de mesmo nome em pastas diferentes e com
`clickable.json` ou `clickable.yml`.

- Versão: 0.2.2 (app == cli, travado pelo `montar.sh`)
- SHA256: 3acdd48d2dedfb741dada1a1604e9325609caa45c02d19ebe12d26216baa9dc5
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (49 `.toml`).

## Testes (611 verdes, 0 falhas)

- ustudio-app (bin): 503
- ustudio-core (lib): 95
- ustudio-consulta (lib): 5
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace`: 611 passed, 0 failed.
- `cargo clippy --workspace --all-targets`: limpo.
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
