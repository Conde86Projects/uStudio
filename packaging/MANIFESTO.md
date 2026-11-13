# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.2.5_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Oitava versão
para testadores (tag `v0.2.5`): conserta o aviso de "Qt 5.15 + Lomiri:
pacotes ausentes" no Ambiente de quem instala só o `.deb` (issue #12: a
tela conferia o `qtbase5-dev`, que é de desenvolvimento; agora confere o
`libqt5qml5` e o módulo Lomiri, que o `.deb` já instala). Terceira rodada
da auditoria: um caminho com `"` ou `\` não quebra mais o `config.toml`
nem a lista de recentes; importar vídeo grande copia em fluxo em vez de
ler o arquivo inteiro na memória; origem de mídia e destino da foto
recusam aspas.

- Versão: 0.2.5 (app == cli, travado pelo `montar.sh`)
- SHA256: 16ee66929e3aff515b5283952844ab2dec13086a44b5faf5488ccbf119197d90
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (49 `.toml`).

## Testes (625 verdes, 0 falhas)

- ustudio-app (bin): 517
- ustudio-core (lib): 95
- ustudio-consulta (lib): 5
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace`: 625 passed, 0 failed.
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
