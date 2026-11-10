# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.1.1_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Segunda versão
para testadores (tag `v0.1.1`): a interface segue o idioma do sistema
(inglês ou português) e a escolha manual em Configurações vale na hora
(**Reabrir agora**), pedido da comunidade na 0.1.0.

- Versão: 0.1.1 (app == cli, travado pelo `montar.sh`)
- SHA256: c554529f697257fc9a2f1ea64e67469ac037b81854f7c0f79303775d35c02293
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (49 `.toml`).

## Testes (600 verdes, 0 falhas)

- ustudio-app (bin): 492
- ustudio-core (lib): 95
- ustudio-consulta (lib): 5
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace`: 600 passed, 0 failed.
- `cargo clippy --workspace --all-targets`: limpo.
- 20 suítes de interface (`crates/ustudio-app/tests/qml/testar*.sh`): verdes.
- `bash packaging/deb/testar.sh`: PASS controle, conteudo (com o
  catálogo), versao-cli, fumaça-offscreen, container-instala (Ubuntu 24.04
  limpo, `apt install` do `.deb` com as dependências) e container-designer
  (o Designer abre um projeto com a Paleta e o painel, em tela virtual;
  sem `LANG`, a interface abre em inglês).

## Filhas do M11

- #57 — .deb Release de produção (montar.sh de ponta a ponta).
- #58 — Conformidade OpenStore final (check verde + manifesto da loja).
- #59 — Manifesto de lançamento e relatório de conformidade (este arquivo).
