# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.2.1_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Quarta versão
para testadores (tag `v0.2.1`): correções dos sete relatos da 0.2.0 —
clickable instalado por snap ou pip reconhecido, `policy_version` do
apparmor conforme a versão do UT, pasta e aparelho do Novo projeto,
textos que sobravam em português no inglês, troca de projeto que
mostrava o anterior, e o Importar para projetos com as páginas fora de
`qml/pages`.

- Versão: 0.2.1 (app == cli, travado pelo `montar.sh`)
- SHA256: cc72d3c7036e90c777e1c0e94051e490cc171d1a331c6b98076928f2d01c25cd
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (49 `.toml`).

## Testes (609 verdes, 0 falhas)

- ustudio-app (bin): 501
- ustudio-core (lib): 95
- ustudio-consulta (lib): 5
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace`: 609 passed, 0 failed.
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
