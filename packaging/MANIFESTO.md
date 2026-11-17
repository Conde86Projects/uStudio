# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.3.1_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Décima primeira versão
para testadores (tag `v0.3.1`): Diálogo e Folha inferior no Mapa, barra lateral
com um painel por vez e o snap com os ícones do tema.

- **Mapa:** soltar a alça de um botão no vazio também oferece "Diálogo aqui" e
  "Folha inferior aqui" (o objeto nasce oculto na raiz da página e o botão passa
  a abri-lo); cada Diálogo e Folha aparece no nó como um chip tracejado.
- **Barra lateral:** Páginas, Árvore e Componentes, um painel por vez, com a
  escolha guardada (`painel_esquerdo`).
- **Snap:** ícones do Lomiri dentro do pacote (`hicolor` próprio), `testar.sh`
  confere que não há aviso de ícone. `ustudio_0.3.1_amd64.snap` (SHA256
  `382da3ccc2d6e8f3350863cce072e3e3d6a3bd26209061352fdf00b854526db0`), `classic`,
  base `core24`; o pedido do classic na Snap Store segue pendente. Ver
  `packaging/snap/README.md`.
- **Issues #13 e #14:** `poc/env-check.sh` confere `cargo` e o import real do
  Lomiri; README com a lista de pacotes.
- **Auditoria:** atalho circular em `qml/`, resposta vazia em segundo plano,
  Rodar sem `HOME` e o chip do Mapa pelo nome inteiro.

- Versão: 0.3.1 (app == cli, travado pelo `montar.sh`)
- SHA256: 529501720a9efd5cdfe2d68e824ba1bec9678bcf763852c9dca2bf3bbfbde437
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (50 `.toml`).

## Testes (657 verdes, 0 falhas)

- ustudio-app (bin): 539
- ustudio-core (lib): 102
- ustudio-consulta (lib): 5
- ustudio-cli (integração): 3
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace -- --test-threads=1`: 657 passed, 0 failed.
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
