# Manifesto de lançamento — uStudio (M11)

Artefato: `dist/ustudio_0.1.0_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado).

- Versão: 0.1.0 (app == cli, travado pelo `montar.sh`)
- SHA256: 55462f08257c411bccae193b81aae3a28d61f50d607b4450aeb2e174f5aeb4b0
- Arquitetura: amd64

## Testes (239 verdes, 0 falhas)

- ustudio-app (bin): 162
- ustudio-consulta (lib): 5
- ustudio-core (lib, inclui loja + pacote): 67
- consulta (integração): 2
- pacote (integração, M11.1/M11.3): 3
- corpus/cli: 0

## Portões

- `cargo test --workspace`: 239 passed, 0 failed.
- `cargo clippy --workspace --all-targets`: limpo.
- `qmllint crates/ustudio-app/qml/*.qml`: limpo.
- `bash packaging/deb/testar.sh`: PASS controle, conteudo, versao-cli,
  fumaça-offscreen, container-limpo (instala + `dpkg -r` sem restos no
  Ubuntu 24.04 limpo).
- `ustudio check packaging/openstore`: ok, pronto para a OpenStore.
- D1/D4: só a ferramenta genérica; app de consulta isolado, sem chaves.

## Filhas do M11

- #57 — .deb Release de produção (montar.sh de ponta a ponta).
- #58 — Conformidade OpenStore final (check verde + manifesto da loja).
- #59 — Manifesto de lançamento e relatório de conformidade (este arquivo).
