# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.2.6_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Nona versão
para testadores (tag `v0.2.6`): quarta e quinta rodadas da auditoria. A
janela não trava mais ao ligar ou parar um dispositivo, ao verificar o
ambiente e no Console (log do convidado, Shell e "rodar de novo" rodam em
segundo plano; o SSH tem teto de 30 s). **Salvar foto** passou a funcionar
no QEMU de verdade (o `savevm` só existe no monitor humano). Apagar uma
página ou um componente manda para a lixeira do sistema. O download da
imagem não tem mais teto de 10 minutos (só aborta se parar de andar), e um
arquivo corrompido é apagado e acusado. A CLI: `ustudio check` sai com
código 1 se houver aviso, `ustudio edit` grava de forma atômica e a CLI
instalada acha o catálogo em `/usr/share/ustudio/catalog`. O Rodar com
janela aceita `Exec=` com `env VAR=valor`. O repositório ganha
`.gitlab-ci.yml` (clippy, testes e as suítes de interface).

- Versão: 0.2.6 (app == cli, travado pelo `montar.sh`)
- SHA256: b323e4022cc9926bbe43c2255c0fdaadd0e7c1060520ad2c96d6fb05901840d8
- Arquitetura: amd64
- Instala em: Ubuntu 24.04 ou mais novo (`libc6 >= 2.39`); o `apt` traz
  o Qt 5.15 e o Lomiri.
- Catálogo das peças: `/usr/share/ustudio/catalog` (48 `.toml`).

## Testes (636 verdes, 0 falhas)

- ustudio-app (bin): 523
- ustudio-core (lib): 97
- ustudio-consulta (lib): 5
- ustudio-cli (integração): 3
- consulta, destacar e pacote (integração): 2 + 3 + 3

## Portões

- `cargo test --workspace -- --test-threads=1`: 636 passed, 0 failed.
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
