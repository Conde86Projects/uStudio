# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.2.3_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Sexta versão
para testadores (tag `v0.2.3`): correções da auditoria. O Importar guarda
uma cópia do que vai mudar e desfaz tudo se uma gravação falhar; o Mapa só
lê o projeto quando está à vista (300 páginas deixam de custar 7,2 GB e
9,5 s para abrir); o staging liga mídia em vez de copiar; a pasta de
staging nasce 0700; o framework do manifesto é lido do JSON de verdade.
`stage.rs` foi dividido por assunto e `poc/app` e `poc/emulator` saíram do
repositório.

- Versão: 0.2.3 (app == cli, travado pelo `montar.sh`)
- SHA256: 35fd4c391ffcd6def427a6f419da8bd0295de1e28538cf40c0196f11271c4014
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (49 `.toml`).

## Testes (615 verdes, 0 falhas)

- ustudio-app (bin): 507
- ustudio-core (lib): 95
- ustudio-consulta (lib): 5
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace`: 615 passed, 0 failed.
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
