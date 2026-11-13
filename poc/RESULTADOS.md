# uStudio M0 — Relatório das provas de conceito (`poc/RESULTADOS.md`)

Todo comando usado nas provas é anotado aqui (vira a base do `ustudio doctor`,
do `vm-runtime` e do `guest-bridge`). Vereditos finais na T15.

> Os comandos abaixo que usam `poc/app` e `poc/emulator` são o registro do que
> foi feito no M0: essas pastas foram removidas na 0.2.3 (o código virou o
> `ustudio-app`). Para rodá-los, use a tag `v0.2.2`.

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

## T4 — Insert/delete-object com catálogo (2026-10-21)

Comandos (todos com saída limpa):

```text
cargo test -p ustudio-core qml_source::edit::insert     # 3 passam
cargo test -p ustudio-core qml_source::edit::delete     # 1 passa
cargo test --workspace                                  # 19 passam
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

- `EditOp::InsertObject/DeleteObject` → `TextPatch`, com inverso que devolve
  o original byte a byte e invariante (nada fora do trecho muda).
- Insert: bloco reindentado no nível dos irmãos, em branco de cada lado (o
  que já existe vale; depois do `{` e antes do `}` não há separador); id único
  via `proximo_id` (`button1`, `button2`, … — menor livre).
- `catalog/Button.toml` mínimo (tipo + bloco `insert` com `${id}`); a CLI lê
  da pasta atual e o harness golden carrega o mesmo arquivo.
- Delete: remove o membro inteiro (`header: X` sai com o binding, via
  `member_span` novo no `QmlObject`) com os `//` colados acima; sem em branco
  duplicada; linha dividida cai no recorte mínimo.
- 7 goldens (`insert-*` início/meio/fim/vazia, `delete-*` meio/comentário/
  binding): resultado relido sem erro pelo parser em todos.
- CLI em cópias `/tmp` (`insert --index 1 --component Button`, `delete`):
  gera os goldens byte a byte. Fixtures intactas.
- Correções no caminho: recorte de linha usa o início do nome (T3); posição
  de fim vai para a linha seguinte; vazio insere antes do `}` (`id:` fica
  primeiro).

## T5 — Teste de preservação no corpus real (2026-10-22)

Comando: `bash poc/corpus/fetch.sh && cargo test -p ustudio-core --features corpus -- --ignored`

- Corpus (`poc/corpus/apps/`, fora do git): uDecibel nº 1 (exportado do HEAD
  `70da582`, sem build) + morph-browser, messaging-app, address-book-app,
  calendar-app e dialer-app (`poc/corpus/apps.txt`, clones `--depth 1`).
- Resultado: **521 arquivos, 521 parse ok (100%), 4168 ops com invariante e
  desfazer, 0 recusas, 0 falhas.** Links simbólicos (10 `.qml`) ignorados.
- Cada arquivo passa por 8 ops aleatórias (semente fixa `20261021`): troca,
  remoção, inserção com `${id}` do catálogo e deleção — cada uma com
  invariante (nada fora do trecho) e inverso byte a byte, e o resultado relido.
- Falhas achadas e corrigidas no caminho: remover `property alias` deixava
  declaração sem valor (inválida — agora remove a linha inteira);
  `GradientStop { position: 0.2; color: … }` numa linha só largava `color: `
  (agora leva o `;` vizinho); inserir em `QtObject { }` colava `}}` (agora
  expande com o `}` na sua linha); contêiner de uma linha com filhos é
  recusado com erro em vez de corromper (0 recusas no corpus).
- Construções vistas no corpus e cobertas: `Behavior on X`, `function onFoo`
  em `Connections`, `anchors { }` agrupado, `QtObject`, componentes próprios.

## T6 — Página Lomiri no host (2026-10-22)

- Sample em `poc/canvas/sample/qml/` (`Main.qml` + `pages/LoginPage.qml`:
  MainView, Page, PageHeader, Column, TextField, Button), janela 47×104 gu
  (proporção do Fairphone 5 em largura de N5; o FP5 real a 18 px/gu daria
  68×150 gu — maior que este monitor em 1:1, o canvas do Designer reduzirá).
- `bash poc/canvas/run-sample.sh [--tema ambiance|surudark] [--gu N]`:
  copia para `/tmp`, troca o tema por sed e abre no `qmlscene
  --resize-to-root`. Sem erro de import nos dois temas (só o aviso
  inofensivo `QSocketNotifier`); o `onClicked` do Entrar disparou na janela
  (log `qml: entrar:`).
- Escala provada por medição (`/tmp/gu-probe.qml`, `units.gu(1)` em px):
  padrão 8 px/gu; `GRID_UNIT_PX=10` → 10; `GRID_UNIT_PX=18` → 18
  (18 px/gu = celular HD de 4", como na doc do Suru).
- App real: `bash poc/canvas/run-udecibel.sh` abre a MeterPage (cópia) nos
  dois temas, sem erro de import (log em `poc/canvas/udecibel-meterpage.log`).
  Avisos reais e esperados: `Connections` com `on<Prop>` implícito é
  obsoleto no Qt 5.15 (use `function onFoo()` — lição 7 do uDecibel, regra
  futura do Verificador) e `target: bridge` nulo no qmlscene.
- Pacotes do host: `qtbase5-dev 5.15.19+dfsg-2ubuntu2`,
  `qml-module-lomiri-components 1.3.6000~really1.3.5908+dfsg-1build1`
  (backport Debian; divergências eventuais vs. aparelho ficam para o emulador). Temas
  `Lomiri.Components.Themes.Ambiance/SuruDark` via `theme.name` (igual ao app).
- Falta (manual, sem ferramenta de captura instalada): capturas das duas
  variantes em `poc/canvas/capturas/` + conferência visual do tamanho com
  `--gu 18`.

## T7 — Ponte Rust↔QML (cxx-qt, modo Qt 5) (2026-10-22)

- Protótipo em `poc/app/` (fora do workspace: `exclude` no `Cargo.toml` raiz):
  `Ponte` com `texto`/`contador` (`#[qproperty]`), sinal `tocada`
  (`#[qsignal]`, emite chamando o método) e `atualizar()` (`#[qinvokable]`);
  QML com MainView + Lomiri + `import com.ustudio.ponte 1.0`.
- **cxx-qt 0.10 compila com Qt 5.15.19 do host** (`qmake` → 5.15.19, `moc` e
  `qmlcachegen` presentes). Compilação limpa: **37 s** (paralela).
  Curvas de aprendizado anotadas: signal declara `Pin<&mut T>` com `Pin` nu
  (`use` fora do bridge; `core::pin::Pin` no receiver não casa); `use` dentro
  do bridge é proibido; `#[qproperty]` exige campo homônimo no struct Rust;
  signal emite chamando (`self.as_mut().tocada()`); estado Rust via
  propriedades (`rust()`/`rust_mut()` não existem na 0.10).
- Janela abre sem erro de import; **clique confirmado pelo log**: `sinal
  tocada do Rust` após `ponte.atualizar()` trocar `texto` (binding atualiza
  o Label). Diagnóstico no caminho: `QQmlApplicationEngine` não exibe raiz
  `Item` (qmlscene/QmlEngine embrulham) — protótipo envolve num `Window`
  visível; o app real (M2) fará o show no bootstrap.
- Decisão parcial: cxx-qt serve (compila rápido e roda no Qt 5 do host);
  qmetaobject (0.2.10, o do uDecibel) fica de reserva se o M1 pedir o que o
  cxx-qt não der.

## T8 — Cópia instrumentada do uDecibel com AudioBridge (2026-10-22)

- Harness em `poc/canvas/run-instrumented.sh` (`--loader on|off`, `--tema`,
  `--gu`): copia `qml/` do uDecibel para `/tmp/ustudio-instrumented`
  (original nunca alterado), gera o `Host.qml` na cópia e abre no qmlscene.
- **Loader on:** stub QML em `poc/canvas/bridge/AudioBridge/` (`qmldir` +
  `AudioBridge.qml`, mesma superfície usada pelo app: 11 propriedades,
  12 métodos, `last_errorChanged` via sinal automático da propriedade —
  declarar de novo dá `Duplicate signal name` e quebra o import).
  Fiação replicada do `Main.qml` real: objeto `AudioBridge` + `Timer` 50 ms
  (`tick()`). Página abre sem erro de import/método; medidor parado em
  -80 dB; botões chamam o stub (sem `is not a function`).
- **Loader off:** sem `-I`, página com `bridge: null` (fallbacks, como na T6)
  + `poc/canvas/placeholder/Placeholder.qml` (caixa cinza genérica,
  `typeName: "AudioBridge"`, `z: 100`). Log mostra os fallbacks esperados
  (`Cannot assign to non-existent property "onLast_errorChanged"`,
  `Unable to assign [undefined] to QObject*`) — benignos, página renderiza.
- Selecionáveis mapeados com `ustudio inspect` na cópia: `page · Page`,
  `header · PageHeader`, `content · ColumnLayout`, `gauge · ArcGauge`,
  `Button (sem id)` etc. em pré-ordem; no `Main.qml`:
  `audioBridge · AudioBridge · Main.qml:30` (é este o objeto que o Designer
  vai mostrar como caixa cinza com o loader off).
- Janela 25 s em cada modo (`timeout`, exit 124 = ficou aberta; visível no
  Wayland para conferência). Único aviso nos dois logs: `Connections`
  com `onFoo` antigo (código real do app, deprecation do Qt 5.15 — lição 7:
  no UT 20.04/Qt 5.12 o `function onFoo()` nem existiria).
- Comandos:
  `bash poc/canvas/run-instrumented.sh --loader on --tema surudark`
  `bash poc/canvas/run-instrumented.sh --loader off --tema surudark`
  `cargo run -q -p ustudio-cli -- inspect /tmp/ustudio-instrumented/qml/Main.qml`

## T8 (parte 2) — clique-inspeção com objectName no canvas (2026-10-22)

- Core: `crates/ustudio-core/src/qml_source/instrument.rs` + goldens em
  `tests/fixtures/instrument/` (simples, agrupado, uma-linha, tab,
  componente). Suite: **24 testes** (`cargo test --workspace`), `clippy -D
  warnings` e `fmt --check` limpos.
- Regras: `objectName: "us:<arquivo>#<n>"` (n = pré-ordem) como primeira
  declaração do corpo; pula tipo minúsculo (`anchors`), `objectName`
  pré-existente e `Component` (o QML proíbe: `may not contain properties
  other than id` — achado instrumentando o uDecibel real).
- Canvas: `poc/app` vira a casca de seleção — staging em `src/stage.rs`
  (copia → instrumenta → gera `Host.qml`; hash dos originais antes/depois,
  `originais intactos`), `Ponte` com `pagina`/`rotulo`/`chave`/`esperado` +
  `descrever()`, `qml/SelectionLayer.qml` (MouseArea que aceita o clique; o
  botão embaixo nunca dispara) e faixa com o rótulo.
- Auto-clique de prova (`USTUDIO_TEST_CLICK`, mesmo caminho do clique real,
  `Qt.quit()` no fim; o log é o veredito):
  `enterButton → enterButton · Button · LoginPage.qml:27` **PASS** (sem
  `entrar:` no log = `onClicked` não disparou);
  `* → PageHeader (sem id) · PageHeader · LoginPage.qml:7` **PASS**;
  udecibel on `header → header · PageHeader · MeterPage.qml:58` **PASS**
  (zero erros no log, página real renderiza);
  udecibel off `audioBridge → audioBridge · AudioBridge · Main.qml:30`
  **PASS** (caixa cinza clicável; o aviso `Cannot assign
  onLast_errorChanged` é o fallback esperado com bridge nulo).
- Achados empíricos (anotados no código): (1) `MainView` aninhado via
  `Loader` colapsa (0×-64) — o Host gerado é `Item` com `anchors.fill`;
  (2) no `Loader.onLoaded` o layout ainda não resolveu (larguras negativas)
  — o auto-teste espera 500 ms; (3) centro do gauge cai no Label do
  mostrador (mais interno vence — comportamento correto); alvos estáveis
  são componentes do toolkit (filhos internos sem marca).
- Comandos (binário em `poc/app/target/debug/ustudio-app-poc`):
  `USTUDIO_MODO=sample USTUDIO_TEST_CLICK=enterButton ./poc/app/target/debug/ustudio-app-poc`
  `USTUDIO_MODO=sample USTUDIO_TEST_CLICK='*' ./poc/app/target/debug/ustudio-app-poc`
  `USTUDIO_MODO=udecibel USTUDIO_LOADER=on USTUDIO_TEST_CLICK=header ./poc/app/target/debug/ustudio-app-poc`
  `USTUDIO_MODO=udecibel USTUDIO_LOADER=off USTUDIO_TEST_CLICK=audioBridge ./poc/app/target/debug/ustudio-app-poc`
- Pendente: `Manual: clicar em 5 objetos` (janela interativa: rode sem
  `USTUDIO_TEST_CLICK` e clique à vontade).

## T9 — Clicar no botão, escolher cor, arquivo muda, canvas recarrega (2026-10-22)

- Fatia vertical do fluxo §3: `ColorPanel.qml` (Positiva/Negativa/Foco +
  hex) → `ponte.aplicar_cor(chave, valor)` → `SetProperty(color)` no
  arquivo real → reestaging versionado (`v0`, `v1`, …; URL nova = parse
  novo, sem `clearComponentCache`, ausente no cxx-qt 0.10) → `Loader`
  recarrega pela mudança de `pagina` → seleção restaurada pela chave
  (estável: `SetProperty` não muda a ordem dos objetos). `Ctrl+Z`
  (e o auto-teste) chama `ponte.desfazer()` (texto anterior de volta).
- Só a amostra é editável: `aplicar_cor` recusa uDecibel
  (`erro: só a amostra é editável (uDecibel é somente-leitura)`).
- Provas (auto-teste `USTUDIO_TEST_COR=<valor>[,desfaz]`, mesmo caminho dos
  cliques/teclas, `Qt.quit()` no fim):
  `APLICADA ok enterButton · Button · LoginPage.qml:27`;
  `SELECAO-MANTIDA PASS … em 8ms` (critério: ≤ 1 s, mesmo objeto);
  `git diff` de **uma linha** (`positive` → `negative`);
  `DESFEITA ok` + sha `ce5548e6…` idêntico ao original, árvore limpa.
- Achados (anotados no código): (1) `Mutex` do staging não é reentrante —
  `Default` travava chamando `pagina_url()` com o guarda preso (deadlock
  silencioso, achado com `eprintln`, removido depois); (2) cxx-qt 0.10 não
  converte `snake_case` para o QML — `teste_cor`/`teste_desfaz` (e os
  invokables) se chamam pelo nome exato; (3) `?v=` na URL do `Loader`
  invalida o arquivo (não recarrega) — versão vai no caminho;
  (4) `bool` em `#[qproperty]` não passou no binding (virou `i32` 0/1).
- Comandos (binário em `poc/app/target/debug/ustudio-app-poc`):
  `USTUDIO_MODO=sample USTUDIO_TEST_CLICK=enterButton USTUDIO_TEST_COR=theme.palette.normal.negative ./…`
  (+ `git diff -- poc/canvas/sample/`)
  `… USTUDIO_TEST_COR=theme.palette.normal.negative,desfaz ./…`
  (+ `git status` limpo e sha igual)
- Regressão T8 refeita após o reestaging versionado: entrar/header/cinza
  PASS; guarda uDecibel provada (`erro: só a amostra…`). Suite: 24 testes,
  `clippy -D warnings`, `fmt --check` (workspace + `poc/app`) limpos.
- Pendente: `Manual com o roteiro acima` (interativo: clique no Entrar,
  escolha a cor no painel, `Ctrl+Z`; anexar `git diff`).

## T10 — Arrastar Button para a Column, bloco inserido no arquivo (2026-10-22)

- Paleta mínima (`Palette.qml`, peça "Botão" com arrasto real + fantasma e
  linha de inserção laranja) → `SelectionLayer.soltarEm` (contêiner = mais
  interno marcado do tipo Column/Row ou ancestral marcado, índice pela
  fronteira dos centros) → `ponte.inserir_botao` → `InsertObject` com o
  molde de `catalog/Button.toml` (`id` = `proximo_id`, `button1`) → grava,
  reestagia e seleciona o novo (`ok|chave|rótulo`).
- Prova (`USTUDIO_TEST_SOLTAR=form,1`, mesmo caminho do gesto real):
  `SOLTAR: ok|us:LoginPage.qml#5|button1 · Button · LoginPage.qml:27`,
  `TEST-SOLTAR: PASS` + `RECARREGOU PASS`; `git diff` idêntico ao exemplo
  do fluxo §4 (bloco `Button/button1/"Botão"` entre TextField e enterButton).
- Observador da pasta (`watch.rs`, fluxo §5, sem dependências: hash a cada
  passada do `Timer` de 250 ms): edição externa → `OBSERVAR: mudou
  LoginPage.qml` + recarrega em **218 ms** (critério: ≤ 1 s); sintaxe
  quebrada → `OBSERVAR: erro LoginPage.qml:37` (mantém a última versão boa,
  faixa de aviso, edições travadas, desfazer zerado); conserto → `mudou` +
  recarrega (prova com processo destacado + `sed`, sem gancho de teste).
- Achado: o índice do QML conta só irmãos marcados, mas o tree-sitter vê o
  `anchors { }` agrupado como filho — conversão marcado→real no
  `inserir_botao` (regra única em `qml_source::marcavel`, nova no core).
- Comandos (binário em `poc/app/target/debug/ustudio-app-poc`):
  `USTUDIO_MODO=sample USTUDIO_TEST_SOLTAR=form,1 ./…` (+ `git diff`)
  edição externa: app destacado + `sed -i 's/Entrar/Acessar/' …` (+ `date`
  antes/depois), `printf '???' >> …` (erro), `git checkout -- …` (recupera).
- Core: `snippet_catalogo` (+ `Error::Catalogo`, `toml` virou dependência
  direta) e `marcavel`, com teste; suite 25 testes, `clippy -D warnings`,
  `fmt --check` (workspace + `poc/app`) limpos. Regressão T8/T9 refeita
  (entrar, header, cinza, cor+desfazer PASS).
- Pendente: `Manual com git diff igual ao exemplo dos docs` (arraste de
  verdade da paleta; o diff acima já confere). `clickable build` não se
  aplica: a amostra é um fragmento QML sem `clickable.json` (o canvas
  carregar a página — compilar o QML — é o portão equivalente).

## ✅ Checkpoint C — fechado (2026-10-22)

- `cargo test --workspace` (19), `cargo test --features corpus` (1),
  `clippy --workspace --all-targets --features corpus -- -D warnings` e
  `fmt --check` limpos.
- **Decisão: tree-sitter-qmljs serve (seguir).** 100% dos 521 `.qml` reais
  parseiam; plano B (QQmlJS) arquivado salvo regressão futura.
- Revisão da trilha C feita com você (sonda no uDecibel: 18/18, diffs mínimos).

- Suite verde: 19 testes, `clippy -D warnings`, `fmt --check`; nenhum
  `unwrap`/`expect` fora de testes (auditoria por grep).
- Sonda somente-leitura (cópias em `/tmp`, originais intactos): 18/18 `.qml`
  de `qml/` do uDecibel parseiam; trocar cor, inserir botão e apagar passam
  com diff mínimo e o resultado relê sem erro. `target/com-tema/` ignorado
  (é saída de build, não fonte — vale para o corpus da T5).
- Correções aplicadas na revisão: `expect` fora de teste virado em erro;
  `floor_char_boundary` nos recortes de linha (sem pânico em UTF-8).
- Decisão parcial: **tree-sitter-qmljs serve** (nenhum `ERROR` no app real);
  plano B (QQmlJS) segue de reserva até o corpus da T5 confirmar.
- Limites conhecidos (T5/M1/M2): `anchors { }` agrupado conta como filho
  (inserir Button lá dentro seria inválido — sem validação na T4);
  `Theme.*` conta como expressão; `signal`/`required`/`inline`/propriedade
  sem valor ignorados; `ui_object_definition_binding` será revisitado;
  catálogo da CLI é relativo ao CWD; contêiner de uma linha é degenerado.
- Formalidades do checkpoint (cobertura no corpus) fecham na T5.

## Trilha B — (pendente: T6–T10, checkpoint B)

## Trilha A — T11 emulador PDK (parcial, 2026-10-22)

Imagem: `ubuntu-touch-pdk-img-amd64-noble.raw.xz` (3980075696 bytes,
build 525 do CI, ramo `main` de
`https://ci.ubports.com/job/ubuntu-touch-rootfs/`), íntegra (`unxz -t`),
extraída para `.raw` de 25 GB. Base somente leitura + overlay
`poc/emulator/images/t11-overlay.qcow2` (restaurar = apagar o overlay).

Boot (linha da spec, virgl): kernel+initrd extraídos da própria imagem via
`debugfs` (`vmlinuz-7.0.0-38-generic` 17320328 bytes,
`initrd.img-7.0.0-38-generic` 76028385 bytes — `/tmp` do host tem quota e
`/dev/loop` sem permissão, então `dump` direto no arquivo).
`boot.sh`: `-device virtio-vga-gl,xres=1224,yres=2700 -display egl-headless`
+ VNC `127.0.0.1:5901` + SSH `127.0.0.1:2222`. Exige
`qemu-system-modules-opengl` no host (instalado via
`sudo apt install qemu-system-modules-opengl` pelo usuário em 2026-10-22;
sem ele o QEMU nem abre `egl-headless`).
`T11_DISPLAY=none T11_VGA=virtio-vga` continua como fallback llvmpipe.
Root via chave ed25519 `poc/emulator/keys/t11` instalada com
`init=/bin/bash` (recovery) + `sync`; `quit` limpo no lugar de `stop` bruto.
`boot-recovery.sh` + `ttyexec.py` (serial unix socket) funcionam.

Tempos medidos (boot frio, kernel direto): QMP `running` ~1 s após `start`;
SSH root `ubuntu-phablet` ~15 s. VNC serve `1232x2160 32bpp`.

O que FUNCIONA (provado):
- virgl no convidado: `virtio_gpu` com `cap set 1` (virgl), `/dev/dri`
  com `card0`+`renderD128`, e o compositor externo registra
  `GL renderer: virgl (Mesa Intel(R) Arc(tm) B580 Graphics (BMG G21))`
  (EGL 1.5, GLES 3.2, Mesa 26.0.8) — `unity-system-compositor` rodando,
  `/run/mir_socket` existe, saída `Virtual-1 connected, used`.
- `eglinfo -B` com `__EGL_VENDOR_LIBRARY_FILENAMES=50_mesa.json`:
  `OpenGL core profile renderer: virgl (Mesa Intel Arc B580)`.

O que NÃO funciona (gap upstream, não é erro de setup):
- Lomiri invisível: VNC mostra 36 cores, ~98% `(1,1,0)` (tela apagada);
  `seat0-greeter.log` repete em loop
  `Nested Mir Display Error: Failed to fetch EGL display` e o lightdm
  reinicia o greeter (~60 s); autologin `phablet` nunca acontece.
- Causa raiz (código-fonte Mir 1.8.0 lido + strace + `nm`/`strings`):
  o mirclient (plataforma `mir1-client-platform-mesa5`, única instalada)
  emite `MirMesaEGLNativeDisplay`; o glvnd tenta o vendor hybris primeiro
  (`10_libhybris.json` antes de `50_mesa.json`) e a hybris procura blobs
  Android em `/system|/odm|/vendor|/apex/lib64` (ausentes no amd64 —
  sem `/system`, sem Halium); o Mesa (26.0.8 no noble, 21.2.6 e 20.0.4 no
  focal — três `.deb` conferidos, zero símbolos `mir`) não tem mais a
  plataforma `mir`, então `eglGetDisplay` devolve `EGL_NO_DISPLAY`.
- Tentativas que NÃO resolveram (todas revertidas no overlay):
  fixar vendor Mesa via `/etc/environment` (só ajuda `eglinfo`; o cliente
  aninhado precisa da hybris, que entende o display Mir);
  symlinks `libEGL.so`/`libGLESv2.so` sem versão.
- Referências: o launcher oficial (`github.com/ubports/ubports-pdk`,
  `scripts/images.sh`) usa o mesmo virgl no convidado
  (`virtio-gpu-gl-pci` + `gtk,gl=on` — diferença só no backend de exibição
  do host, irrelevante para o EGL do convidado); moderador no fórum:
  o PDK "is not a good way to show Ubuntu Touch in normal usage"
  (`forums.ubports.com` tópico 9452).
- Unidades com falha (sem impacto no quadro): `isc-dhcp-server{,6}`,
  `lomiri-location-service`, `ubports-pdk-mount` (drive de settings ausente
  no boot manual).

Estado do overlay (descartável): pacotes de debug `mesa-utils`, `strace`;
chave root instalada; NENHUM hack de EGL restante (tudo revertido).

Comandos usados (além dos usuais `boot.sh {start|stop|status}`, `qmp.sh`,
`vnccap.py`): `unxz -t/-k`, `debugfs -R 'dump ...'`,
`eglinfo -B [-p surfaceless|gbm]`, `ldd`, `strace -f -e trace=openat`,
`strings`/`nm -D` no `libEGL_mesa`, `loginctl`, `apt-get install`
(só no overlay). Capturas: `t11-virgl.png`, `t11-mesa.png` (tela apagada).

Disposição da T11 (2026-10-22, usuário): parcial aceita — segue a trilha A
pela parte sem tela (adb/clickable/SSH/logs).

## Trilha A — T12/T13 sem tela (início, 2026-10-22)

- `boot.sh` agora encaminha também `127.0.0.1:5555` (adb, igual ao PDK
  oficial) além de `2222` (SSH).
- adb do host (1.0.41) conecta, mas o `adbd-approver` do convidado deixava
  como `unauthorized`. Fix sem tela: `~/.android/adbkey.pub` do host
  anexado a `/data/misc/adb/adb_keys` via SSH (overlay) → `adb connect`
  resulta em `127.0.0.1:5555 device`.
- Prova: `adb -s 127.0.0.1:5555 shell hostname` → `ubuntu-phablet`
  (usuário `phablet`, `Ubuntu 26.04.1 LTS`).

## Trilha A — T13 ciclo click sem tela (2026-10-22)

Cópia de teste em `/tmp/udecibel-t13` (rsync sem `target/`, `build/`,
`.git` — o original nunca é tocado). Marcador de prova
`USTUDIO-T13-MARKER` adicionado SÓ na cópia
(`qml/Main.qml`, `Component.onCompleted`).

- Build: `clickable build --arch amd64` na cópia → 201 s (primeiro, Rust
  release), 9 s (incremental); `udecibel.conde86projects_0.1.1_amd64.click`
  802426 bytes, `review: pass` (warnings Qt `-Wdeprecated-copy` são do app).
- Instalação (<1 s): `adb push` (0,002 s) +
  `click install --user=phablet --allow-unauthenticated` (rc=0; warning de
  assinatura esperado). `click list` registra 0.1.1; perfil AppArmor
  `udecibel..._0.1.1` carregado/enforçado — as negações abaixo provam.
- Abertura via `lomiri-app-launch`: IMPOSSÍVEL sem tela — não há sessão do
  phablet (sem user bus: `Unable to connect to user bus`, rc=134). É o
  mesmo bloqueio da T11, documentado, não erro de comando.
- `console.log` ≤ 2 s: PROVADO offscreen, confinado como a sessão faria:
  `aa-exec-click -p udecibel... -- udecibel` com `APP_DIR` + 
  `QT_QPA_PLATFORM=offscreen` → `qml: USTUDIO-T13-MARKER arranque` em
  **0,335 s** (timestamp por linha). Caminho QML→stderr idêntico ao on-screen;
  só o plugin de plataforma difere.
- Tentativa no socket externo (`MIR_SOCKET=/run/mir_socket`): falha correta —
  `apparmor DENIED connect ... name="/run/mir_socket"`. Apps nunca usam o
  socket externo e sim o da sessão (inexistente sem Lomiri); o confinamento
  está funcionando como desenhado. Outras negações benignas: `/sys/.../node`
  (leitura) e `lttng-ust` no shm.
- Bônus p/ o Verificador (lição 7 ao vivo): `MeterPage.qml:44` usa
  `Connections` com `onFoo` implícito — warning no Qt 5.15 do PDK, mas
  OBRIGATÓRIO no Qt 5.12 do UT 20.04 (sem `function onFoo`).
- Áudio (mic do uDecibel): `boot.sh` agora tem
  `-audiodev none,id=snd0 -device AC97,audiodev=snd0` (igual ao PDK, que usa
  AC97). `pipewire` segfaulta o QEMU neste sandbox (sem áudio no host) e o
  build não traz `sdl`/`pa` — `-audiodev help` lista `none|alsa|dbus|oss|wav`.
  Convidado vê `card 0: Intel 82801AA-ICH` com `MIC ADC`; `arecord -D
  plughw:0,1 -f S16_LE -r 44100 -c 1 -d 2` grava 88200 amostras com pico 0
  (silêncio — backend nulo, caminho de dispositivo provado). Mic de verdade
  exige passthrough do áudio do host (fora do sandbox).
- Tempos: build 201 s / rebuild 9 s; push ~0 s; install <1 s;
  exec→`console.log` 0,335 s.

## Trilha A — T14 escala sem tela (2026-10-22)

Cadeia completa da escala (lida no fonte + provada no convidado):

- `ubuntu-touch-session` (roda no greeter E na sessão): `GRID_UNIT_PX=$(device-info
  get GridUnit)`, `QTWEBKIT_DPR=$(device-info get WebkitDpr)`,
  `NATIVE_ORIENTATION=$(device-info get PrimaryOrientation)`; defaults 18 /
  2.0 / portrait; exporta p/ o env da sessão systemd. Quem consome:
  `libqpa-ubuntumirclient.so` e `/usr/bin/lomiri` (refs a `GRID_UNIT_PX` nos
  binários) → `units.gu()` no QML. Sem escala por saída no Mir (nada sobre
  `scale` no log do compositor).
- Na VM stock: DMI `Standard PC (Q35 + ICH9, 2009)` não casa nenhum yaml →
  perfil compilado do libdeviceinfo 0.2.4: `GridUnit: 12`, `WebkitDpr: 1.0`,
  `landscape`, `FORM_FACTOR: vm`. ATENÇÃO: 12 ≠ 8 do `desktop` em
  `/etc/deviceinfo/default.yaml` (o binário instalado difere do fonte
  antigo no GitHub); `FORM_FACTOR`/12 vêm do código, não de yaml.
- Configs: `/etc/deviceinfo/default.yaml` (seções `default` 8 / `halium`,
  `phone` e `tablet` 21 / `desktop` 8) + `/etc/deviceinfo/devices/*.yaml`
  com match por `Names:` (DMI `product_name`, provado via strace).
- Override PROVADO (no overlay, descartável):
  `/etc/deviceinfo/devices/ustudio-fp5.yaml` casando o DMI da VM →
  `GridUnit: 21`, `phone`, `Portrait`; o pipeline do wrapper reproduzido
  devolve `GRID_UNIT_PX=21 QTWEBKIT_DPR=2 NATIVE_ORIENTATION=Portrait`.
  O valor exato do Fairphone 5 real precisa de leitura no aparelho (21 é o
  default phone, plausível). Resolução VNC 1232x2160 já ≈ FP5 via
  `xres/yres` da spec.
- `ubports-pdk-mount.service` falho EXPLICADO (sem impacto em tela/escala):
  tenta virtiofs e depois partição com label `PDKSETTINGS` (ausente no boot
  manual) — é mount do workspace do host, não config de aparelho.
- Critérios visuais da T14 (proporção/coerência na tela) seguem bloqueados
  pela T11; captura nova dispensada (tela inalterada, já registrada).

## Checkpoint A — decisão (2026-10-22)

Tempos medidos (3× cada, VM virgl):

| Medida | Valores | Critério |
|---|---|---|
| Boot frio → SSH root | 15 s, 16 s, 16 s | — (base p/ M3) |
| `adb push` 802 KB | ~0,002 s | — |
| `click install` | <1 s, <1 s | parte de `install+launch ≤ 10 s` (M3): install OK |
| Exec → `console.log` QML | 0,335 s; 0,227 s; 0,187 s | `≤ 2 s` (M3): OK com folga, confinado |
| Build `.click` (clickable) | 201 s (limpo), 9 s (incremental) | — (base p/ M3) |

Não medidos: boot com llvmpipe (fallback existe, não testado); `launch`
on-screen (bloqueado); tela de bloqueio ≤ 60 s (bloqueada).

**Decisão: emulador SEGUE com escopo ajustado.** Como bancada sem tela ele
já entrega SSH, adb, install, logs, escala e caminho de áudio; o display
(Lomiri visível, toque, `lomiri-app-launch`) aguarda correção upstream do
EGL aninhado no PDK amd64. Alternativas descartadas: imagem focal (mesmo
mecanismo quebrado — mesa focal também sem plataforma mir, provado nos
`.deb` 20.0.4/21.2.6), Weston Frankenstein (não é Ubuntu Touch).

## Vereditos T15 (M0, 2026-10-22)

- **Aposta C (núcleo/tree-sitter): SEGUIR.** T5: 521/521 arquivos parse ok,
  4168 ops com invariante+desfazer, 0 falhas (semente fixa). Plano B
  (QQmlJS) arquivado.
- **Aposta B (canvas Lomiri real no host): SEGUIR.** T7–T10 entregues
  (ponte cxx-qt, clique-inspeção, cor, arrastar); Checkpoint B aprovado
  ao vivo em 2026-10-22 (3 rodadas, ver §Checkpoint B).
- **Aposta A (emulador PDK): SEGUIR COM ESCOPO AJUSTADO** (ver Checkpoint A).
- Qt no UT 24.04: **5.15.18** no convidado (Qt 6.10 presente mas Lomiri
  Components é Qt 5, 1.3.5909) — sem migração Qt 6 no M1.
- Clickable do host: `~/.local/bin/clickable` 8.10.0 (instalação por
  usuário, estilo pipx). Framework 20.04 = `ubuntu-sdk-20.04.1` (build,
  install e execução provados na imagem noble). Framework 24.04
  (`ubuntu-touch-24.04-1.x`) NÃO testado — segue ⚠.
- Host (T0): `qtbase5-dev` 5.15.19, `qml-module-lomiri-components`
  1.3.5908, `qmlscene` (via qtchooser) — nomes confirmados.

## Revisão de bugs pós-M0 (2026-10-22)

Revisão do núcleo e do POC, cada bug com um caso que falha antes do fix
(golden em `tests/fixtures/edit/` via `apply`; `watch::verificar` com pasta
temporária no POC).

- **SetProperty em objeto sem propriedades** (só `id:`, ou nada): a linha
  entrava ANTES do `{` (`tipo + 1` assumia `Tipo{` sem espaço) e o arquivo
  não relia — é o fluxo da T9 pintando objeto sem `color`. O corpus da T5
  não pegou porque só troca propriedades existentes. Agora entra logo abaixo
  do `id:` (`QmlObject::id_span`, novo) ou depois do `{` real.
  Caso: `set-prop-sem-props`.
- **SetProperty em objeto de uma linha** (`Label { text: "a" }`): a
  propriedade caía no PAI, sem erro. Agora entra na linha após `;`
  (`set-prop-uma-linha`, `set-prop-uma-linha-filho`).
- **RemoveProperty com `;` no fim** (`width: 10;`): sobrava linha de
  espaços (`remove-prop-ponto-virgula`).
- **CRLF**: set-prop gerava `\r\r\n`, insert misturava `\n`, remove e delete
  deixavam linha de espaços. `fim_linha` agora para antes do `\r\n`
  (`*-crlf`; `.gitattributes` guarda os bytes).
- **Insert em contêiner vazio de uma linha** (`Column {}`): primeira linha
  com recuo dobrado (`insert-uma-linha-vazia`). Com conteúdo
  (`Column { id: c }`) agora recusa (`TrechoInvalido`) em vez de formatar
  torto.
- **Observador (POC)**: só o primeiro arquivo mudado da passada era
  validado e um arquivo que seguia quebrado perdia o aviso quando outro
  mudava; agora qualquer `.qml` quebrado vence. Arquivo apagado não era
  percebido; agora conta como mudança.
- **Trava do canvas (POC)**: com um `.qml` quebrado, editar OUTRO arquivo
  gravava no disco e o reestaging falhava no quebrado. Agora qualquer aviso
  trava cor, inserir e desfazer em todos os arquivos (o desfazer confere
  antes de tirar da pilha). Sem teste automático: `stage` vive em estado
  global; conferir na revisão ao vivo.

Corpus depois da revisão: **521 arquivos, 521 parse ok, 4158 ops com
invariante+desfazer, 10 recusas, 0 falhas** — as 10 recusas são inserções
sorteadas em pai de uma linha com conteúdo, que antes passavam deixando o
texto torto.

## Corpus no M1 — T25 (2026-10-22)

O sorteio passou a incluir `SetProperty` com nome ausente no objeto
(`propriedadeNova<n>`), cobrindo a lacuna que escondeu o pior bug do M0:
**521 arquivos, 521 parse ok, 4160 ops com invariante+desfazer, 8 recusas,
0 falhas**. Os totais mudam porque o sorteio mudou (5 braços em vez de 4);
as recusas seguem sendo inserção em pai de uma linha com conteúdo.

Limites do M0 fechados no M1: inserir respeita `//` colado (T23) e o
corpus cria propriedades novas (T25).

Limites anotados (sem correção nesta revisão):

- Inserir entre um comentário `//` e o objeto que ele descreve separa os
  dois (o arquivo relê; cosmético).
- O corpus não cria propriedades novas (só troca/remove existentes).

## Checkpoint B — demonstração ao vivo, 1ª rodada (2026-10-22)

Roteiro: `tasks/roteiro-checkpoint-b.md`. Falhou em dois pontos que os
auto-testes não cobriam (T9 só testou papéis do tema; T10 calcula o ponto
de soltar):

- **Cor Laranja quebrou o arquivo**: o painel gravava `color: #E95420`
  (hex sem aspas); o reestaging falhou no meio e apagou o mapa de chaves
  (`chave fora do mapa`, `? · ? · ?:?`). Correções: o painel grava
  `"#E95420"` (e pinta a amostra com a cor real, não com o código);
  `apply` recusa todo patch cujo resultado não relê
  (`Error::EdicaoInvalida`, teste `edicao_que_nao_rele_recusa`; corpus
  igual); o reestaging é atômico (falhou = mapas da última versão boa).
- **E-mail invisível e soltar "sem contêiner"**: o `Column` da amostra
  ancorava em `parent.top` e ficava atrás do `PageHeader`; o ponto de
  soltar caía no cabeçalho. Agora `top: loginPage.header.bottom`.

Auto-testes depois: clique no `emailField` PASS, cor `"#E95420"` PASS
(seleção mantida, 9 ms), `#E95420` sem aspas recusado sem gravar, soltar em
`form,1` PASS. Falta a 2ª rodada ao vivo.

## Checkpoint B — 2ª rodada (2026-10-22)

Cor no botão e no campo: 9 aplicações ok, seleção mantida. Duas falhas:

- **Cor na `Page` sumiu com a página**: o `Page` do Lomiri não tem
  `color`; o arquivo relê, mas o `PageStack` não monta a página
  (`currentPage` fica `null`). Correções: o painel de cor só se acende
  para tipos com `color` (lista no `stage`, o M1 tira do catálogo) e o
  `aplicar_cor` recusa os outros; o `Host.qml` expõe `paginaOk` e, se uma
  edição do canvas derruba a página, a casca desfaz sozinha e avisa na
  faixa.
- **Arrastar seguiu "sem contêiner"** com o mouse real, mas o auto-teste
  pelo mesmo caminho do mouse (`form,1,mouse`) passa. Diagnóstico ligado:
  o terminal imprime quanto o mouse andou, o ponto solto e o que estava
  embaixo; clique sem arrastar e soltar fora da página viram aviso na faixa.

Auto-testes depois: clique, cor hex, recusa na `Page`, desfazer automático
(`"naoecor"` → página não monta → desfeito, arquivo intacto), soltar direto
e pelo caminho do mouse — todos PASS. Falta a 3ª rodada ao vivo.

## Checkpoint B — 3ª rodada e decisão (2026-10-22)

Roteiro `tasks/roteiro-checkpoint-b.md` passou ao vivo com o usuário:
clique → rótulo, cor (incluindo propriedade nova), painel apagado na
`Page`, arrastar (bloco `button1` inserido e selecionado), desfazer,
edição externa e a trava.

O diagnóstico explicou o "sem contêiner" das rodadas anteriores: o ponto
solto caía **abaixo** do `Column` (`125,148`, sob o mouse
`loginPage · Page`). O `Column` só ocupa a altura dos filhos; o vazio
abaixo do formulário é da `Page`. Soltando dentro, inseriu.

**Decisão: canvas com Lomiri real SEGUE.** Itens para o M1, vindos da
demonstração:

- Propriedades por tipo a partir do catálogo (no POC, lista fixa de tipos
  com `color`).
- Área de soltar tolerante: soltar logo abaixo/acima de um `Column`/`Row`
  conta como fim/início dele (hoje só dentro da caixa dos filhos).
- Desfazer automático quando a página não monta, com o motivo do Qt na
  faixa (hoje: "veja o terminal").
- Aviso de "solte aqui" visível durante todo o arrasto, não só a linha.

