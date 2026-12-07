# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.5.1_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Décima quinta versão
para testadores (tag `v0.5.1`): o Mapa entende condições, voltar e trocar de
página e variáveis do app, e a paleta ganhou mais peças. Notas completas
(português e inglês) em `packaging/notas-v0.5.1.md`.

- **Mapa:** condição na seta ("se logado → Home; senão → Erro") com painel;
  voltar (`pop`) e trocar a página atual (`pop` + `push`); alça nas ações do
  cabeçalho e na Área de toque.
- **Variável do app:** `AppVars.qml` (singleton ao lado do `Theme.qml`), faixa
  "Variáveis do app" no Mapa; não persiste entre execuções.
- **Paleta:** Retângulo, Área de toque, Repetidor, Carregador, Temporizador e
  Mapa (QtLocation, precisa de `qml-module-qtlocation` no computador).
- **Painel:** número negativo aparece como valor; modelo-objeto
  (`ListModel { … }`) em texto fixo, com "Trocar por valor".
- **Snap:** `ustudio_0.5.1_amd64.snap` (SHA256
  `d3d55ed990f41a47ce021f61600952c33e5ff81b6cbef9c8e253a03a2042309a`),
  `classic`, base `core24`, `grade: stable`; passa no `testar.sh` (tela virtual,
  Wayland, X11, ícones, filhos sem `LD_LIBRARY_PATH`). Fora da Snap Store:
  `sudo snap install --dangerous --classic`. Ver `packaging/snap/README.md`.

- Versão: 0.5.1 (app == cli, travado pelo `montar.sh`)
- SHA256: 2e7fb2bf92a01e58f3e1dede1d9269f6eb9454388dcd0eb5b052d7d10bd8810c
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (56 `.toml`).

## Testes (739 verdes, 0 falhas)

- ustudio-app (bin): 455
- ustudio-core (lib): 253
- ustudio-consulta (lib): 5
- ustudio-cli (unidade): 5
- ustudio-cli (integração): 3 + 1 + 6 + 2 + 1 (check, doctor, emulador, idioma, new)
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace -- --test-threads=1`: 739 passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`: limpo.
- 22 suítes de interface (`crates/ustudio-app/tests/qml/testar*.sh`): verdes.
- `bash packaging/deb/testar.sh`: PASS controle, conteudo (com o
  catálogo), versao-cli, fumaça-offscreen, container-instala (Ubuntu 24.04
  limpo, `apt install` do `.deb` com as dependências) e container-designer
  (o Designer abre um projeto com a Paleta e o painel, em tela virtual;
  sem `LANG`, a interface abre em inglês).

## Filhas do M11

- #57 — .deb Release de produção (montar.sh de ponta a ponta).
- #58 — Conformidade OpenStore final (check verde + manifesto da loja).
- #59 — Manifesto de lançamento e relatório de conformidade (este arquivo).
