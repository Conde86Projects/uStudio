# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.4.1_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Décima terceira versão
para testadores (tag `v0.4.1`): Mapa mais fácil de usar e diálogos desenhados no
Canvas. As notas completas (português e inglês) estão em `packaging/notas-v0.4.1.md`.

- **Diálogo no Canvas:** o chip do diálogo no Mapa abre a página com o diálogo
  aberto e desenhado; a moldura cerca a caixa e dá para soltar peças dentro.
- **Mapa:** tipos de variável com nomes amigáveis, clique no chip para escolher
  botão e ação, × e botão direito para remover, Desfazer/Refazer dentro do Mapa,
  "Alerta aqui" e mini-chips com alça para os botões do diálogo.
- **Correções:** × da seta, contraste do texto do campo, caixas do Mapa atrás
  dos alertas, laço de página para ela mesma, texto de ajuda de um campo
  que ficava branco quando outro campo da página recebia cor.
- **Snap:** `ustudio_0.4.1_amd64.snap` (SHA256
  `cc25ebc8ed7b87414bd7d2830f7fc4ed33fdfe1225f1a41c83f3e3681bcc1d91`),
  `classic`, base `core24`, `grade: stable`; passa no `testar.sh` (tela virtual,
  Wayland, X11, ícones, filhos sem `LD_LIBRARY_PATH`). **Fora da Snap Store**
  (o `classic` foi recusado por falta de notoriedade em 2026-11-20): instala do
  arquivo, `sudo snap install --dangerous --classic`. Ver `packaging/snap/README.md`.

- Versão: 0.4.1 (app == cli, travado pelo `montar.sh`)
- SHA256: e9b4c3677c9150e1cd86ab0036421aaf7607c9f6728e56560908933ed69b19a4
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
