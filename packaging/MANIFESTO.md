# Manifesto de lançamento — uStudio

Artefato: `dist/ustudio_0.4.0_amd64.deb` (gerado por
`bash packaging/deb/montar.sh`, modo Release otimizado). Décima segunda versão
para testadores (tag `v0.4.0`): CLI completa, assistente "Preparar tudo" e
liberar espaço no disco.

- **CLI completa:** `new`, `doctor`, `build`, `image` (`list`, `pull`, `delete`,
  `authorize`), `device` (`setup`, `list`, `create`, `start`, `stop`, `status`,
  `reset`, `delete`, `snapshot`, `snapshots`, `restore`, `open`), `install`,
  `launch`, `logs` e `run`; em português ou inglês conforme o `LANG`.
- **Preparar tudo:** botão em Dispositivos e `ustudio device setup`: 7 etapas
  com barra de progresso, a correção de cada falha e um terminal minimizado.
- **Acesso à VM:** chave SSH só do uStudio e `sudo` sem senha gravados na imagem
  com o `debugfs`; `install` e `run` provados numa VM real.
- **Espaço:** pergunta ao apagar o último dispositivo de uma imagem, `.xz`
  apagado depois de descomprimir, tamanho real em disco (~6 GB, não 25 GB).
- **Robustez:** download com novas tentativas, um por imagem (também entre o app
  e o terminal), disco cheio detectado, erros do SSH separados.
- **Snap:** `ustudio_0.4.0_amd64.snap` (SHA256
  `81ac7e588f7524de0ab4e17e6bb37a9aa1143b875de4f461ed1bdcbe5aa36642`),
  `classic`, base `core24`; passa no `testar.sh` (Wayland, X11, ícones) e a CLI
  roda pelo snap (`ustudio`). O pedido do classic aguarda a Snap Store. Ver
  `packaging/snap/README.md`.

- Versão: 0.4.0 (app == cli, travado pelo `montar.sh`)
- SHA256: bf03db5fda4af8ff95a249cd067a40aa996a519d7f8ed9bdfa9a3fa14deb0f31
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
