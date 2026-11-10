# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.2.0_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Terceira versão
para testadores (tag `v0.2.0`): interface e mensagens inteiras em inglês
(travadas por teste), ações de mídia, foto, vibração e Bluetooth nas
Funções, leituras de sensor e gestos em Dados, e Gerar manifestos nos
Padrões.

- Versão: 0.2.0 (app == cli, travado pelo `montar.sh`)
- SHA256: a9f6faa1aaf6784f2b387fc5013e958a37bf446d1a0df2ba75bccf36593367ba
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (49 `.toml`).

## Testes (605 verdes, 0 falhas)

- ustudio-app (bin): 497
- ustudio-core (lib): 95
- ustudio-consulta (lib): 5
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace`: 605 passed, 0 failed.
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
