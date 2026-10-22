# uStudio M0 — Relatório das provas de conceito (`poc/RESULTADOS.md`)

Todo comando usado nas provas é anotado aqui (vira a base do `ustudio doctor`,
do `vm-runtime` e do `guest-bridge`). Vereditos finais na T15.

## T0 — Ambiente Ubuntu 26.10 (2026-10-21)

Comando: `bash poc/env-check.sh` (só lê o sistema, nada instala). Saída:

```text
✔ Rust estável (rustc 1.99.1 (58cf8f9c3 2026-10-13))
✔ git (git version 2.55.0)
✔ /dev/kvm acessível (crw-rw----+ root kvm)
✔ QEMU ≥ 9.0 (11.0.3)
✔ Docker (Docker version 29.7.2, build 29.7.2-0ubuntu1)
✔ clickable (clickable 8.10.0)
✔ Qt 5.15 + Lomiri no host (5.15.19+dfsg-2ubuntu2 / Lomiri 1.3.6000~really1.3.5908+dfsg-1build1)
✔ GPU (virgl ou llvmpipe) (by-path card0 renderD128)
✔ Espaço em disco (347 GB livres)
```

Detalhes medidos:

- Usuário nos grupos `kvm`, `docker`, `libvirt` (`id conde`); `/dev/dri` com
  `card0` + `renderD128`; renderização direta ativa (Mesa 26.2.4, Intel Arc B580).
- Qt 5.15.19 + `qml-module-lomiri-components` 1.3.5908 instalados no host —
  caminho principal do canvas confirmado, container fica de reserva.
  Atenção: o pacote é o backport `1.3.6000~really1.3.5908`; a T6 compara com
  o toolkit do aparelho.
- `clickable --version` escreve no stderr (por isso o `2>&1` no script).
- `qmlscene` abre teste em `poc/canvas-t0-test.qml`:
  `qmlscene poc/canvas-t0-test.qml` (verificação visual manual pendente).
- Locales instalados: só `pt_BR.utf8` e `pt_PT.utf8` (outros idiomas não
  aparecem na tela neste computador — ver lição 4 do uDecibel).
- Nenhum `sudo` foi usado na T0; nada foi instalado ou mudado no sistema.
- Conta no GitLab confirmada em 2026-10-21 (usuário `Conde86Projects`).

## T1 — Workspace Rust mínimo (2026-10-21)

Comandos (todos com saída limpa):

```text
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
./target/debug/ustudio --version   →  ustudio 0.1.0
```

- `tree-sitter` 0.25.10 + `tree-sitter-qmljs` 0.3.1 (gramática de
  `github.com/yuja/tree-sitter-qmljs`, convenção nova `LANGUAGE: LanguageFn`
  via `tree-sitter-language` 0.1; runtime único, sem duplicação).
- Teste `gramatica_qmljs_carrega` passa: a gramática compila e carrega no parser.
- Nenhum `unwrap()` fora de testes (`expect` só no teste).
- `.gitignore` já cobria `/target/` — sem mudança.

## T2 — Documento QML com trechos (2026-10-21)

Comandos (todos com saída limpa):

```text
cargo test -p ustudio-core qml_source::parse   # 9 testes passam
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cargo run -p ustudio-cli -- inspect tests/fixtures/parse/simples.qml
cargo run -p ustudio-cli -- inspect tests/fixtures/parse/invalido.qml
# → Error: erro de sintaxe na linha 8, coluna 38 (saída 1)
```

- `QmlDocument`: imports, objetos em pré-ordem (`id`, tipo, trecho, filhos,
  recuo), propriedades com valor classificado
  (Literal/Gu/PaletteRole/Expression) e trecho exato, handlers das duas
  formas (`onClicked: …` e `function onFoo() …`, Qt 5.15+).
- Sonda da gramática em `/tmp/qmlprobe` (descartável): valor simples vem em
  `expression_statement` (às vezes com o comentário junto — vale o primeiro
  filho); bloco `onClicked: { … }` é `statement_block` direto; `header:` e
  `delegate:` com objeto são `ui_binding` com valor-objeto (viram filhos).
- Erro de sintaxe: primeiro nó `ERROR`/`MISSING` em pré-ordem, linha e coluna
  1-based do deslocamento (conferem com o tree-sitter: 8:38 no fixture).
- Limites documentados no código: `signal`/`required`/funções comuns e
  `property` sem valor ignorados; `Theme.cor` conta como expressão;
  `ui_object_definition_binding` será revisitado no corpus (T5).
- Desvio da lista de arquivos: `qml_source/parse.rs` (3º arquivo do módulo,
  ainda tamanho M) para o filtro de verificação `qml_source::parse` casar.

## T3 — Set/remove-property com patch mínimo (2026-10-21)

Comandos (todos com saída limpa):

```text
cargo test -p ustudio-core qml_source::edit::set_property   # 3 passam
cargo test -p ustudio-core qml_source::edit                # 6 passam
cargo test --workspace                                      # 15 passam
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

- `EditOp::SetProperty/RemoveProperty` → `TextPatch` (troca, trecho antigo,
  novo); `aplicar` recusa texto divergente; `inverso` desfaz byte a byte.
- Set em existente troca só o valor (comentário fica); ausente insere linha
  depois da última propriedade com o recuo dos irmãos (tabs respeitadas);
  objeto sem props insere depois do `{`.
- Remove apaga a linha com o comentário junto, sem deixar linha em branco;
  linha com outro código junto cai no recorte mínimo (sem pânico).
- 7 goldens em `tests/fixtures/edit/set-prop-*/remove-prop-*/{antes.qml,
  op.json,depois.qml}`: troca, comentário, inserção, sem id (`root/0/1`),
  tab, remove simples e com comentário. Invariante (nada muda fora do trecho)
  e desfazer conferidos em todos.
- CLI em cópias `/tmp`: `edit set-prop` gera o golden byte a byte;
  `edit remove-prop` limpa a linha. Fixtures nunca alteradas.
- Correção no caminho: `Property` ganhou `name_span` (o recorte de linha
  precisa do início do nome, não do valor).
- Desvio da lista: goldens cobrem os dois ops num único harness em
  `edit::tests` (filtros `qml_source::edit::set_property` e `::remove_property`).

## Trilha C — (pendente: T4–T5, checkpoint C)

## Trilha B — (pendente: T6–T10, checkpoint B)

## Trilha A — (pendente: T11–T14, checkpoint A)

## Vereditos (T15, pendente)
