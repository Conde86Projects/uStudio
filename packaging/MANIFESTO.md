# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.2.4_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Sétima versão
para testadores (tag `v0.2.4`): segunda rodada da auditoria. Um
dispositivo chamado `app` casava com o próprio uStudio e o Parar o
matava (agora a marca casa o argumento inteiro); a edição só grava QML que
parseia, o texto escapa quebra de linha e barra final, a gravação mantém
permissões e links simbólicos; o Novo projeto recusa caractere de controle
no nome e desfaz a criação se falhar no meio; o download da imagem só
segue redirecionamento `https`. Rodar e Empacotar dividem o mesmo código
de despacho.

- Versão: 0.2.4 (app == cli, travado pelo `montar.sh`)
- SHA256: 885c45da92656e7628830817bc7b18d11338ee3ef1ef6f0d803a39fa010bf764
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (49 `.toml`).

## Testes (620 verdes, 0 falhas)

- ustudio-app (bin): 512
- ustudio-core (lib): 95
- ustudio-consulta (lib): 5
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace`: 620 passed, 0 failed.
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
