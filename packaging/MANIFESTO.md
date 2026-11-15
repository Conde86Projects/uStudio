# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.3.0_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Décima versão para
testadores (tag `v0.3.0`): layout fácil, mapa que se edita e o começo do snap.

- **Layout:** "Preencher altura" na Posição no pai (os dois juntos viram
  `anchors.fill: parent`); peças **Coluna flexível** e **Linha flexível**
  (`ColumnLayout`/`RowLayout`, com **Expandir** e **Alinhar** nos filhos);
  caixa "solte aqui" nos contêineres vazios do canvas.
- **Mapa editável:** alça em cada botão da miniatura; puxar até uma página
  escreve o `push` no código, soltar no vazio cria uma página nova, o × da
  seta tira a navegação. **Variáveis da página** (`property bool/int/real/
  string`): chips no mapa, "+" para criar, soltar a alça num chip escreve
  alternar/somar/zerar/limpar; Interruptor e Caixa de opção amarram o
  `checked`.
- **Correções:** Salvar foto e Voltar a uma foto em segundo plano; renomear
  página ou componente é tudo ou nada; o registro de processos do Console
  tem trava entre janelas.
- **Snap (beta):** `ustudio_0.3.0_amd64.snap` (SHA256 `204522f06023fe165855890e99847392b75dd2089d0da3f02b8ff7503a2a4e16`), `classic`,
  base `core24`; abre em Wayland e X11 (testado com uma Intel Arc B580). Instala
  do arquivo (`sudo snap install --dangerous --classic …`), porque o pedido do
  classic na Snap Store ainda não foi feito. Ver `packaging/snap/README.md`.

- Versão: 0.3.0 (app == cli, travado pelo `montar.sh`)
- SHA256: 3d45764f07a2d4d94cd1a33dd9c71141c4102b342217e2dbb963c8b2207d5bdf
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (50 `.toml`).

## Testes (653 verdes, 0 falhas)

- ustudio-app (bin): 535
- ustudio-core (lib): 102
- ustudio-consulta (lib): 5
- ustudio-cli (integração): 3
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace -- --test-threads=1`: 653 passed, 0 failed.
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
