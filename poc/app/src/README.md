# app/src

## Overview

Lógica Rust do canvas PoC: staging versionado dos `.qml` (`stage.rs`), ponte Rust↔QML via cxx-qt (`bridge.rs`), entrada do binário (`main.rs`) e observador da pasta por hash (`watch.rs`).

## Interface

- [main.rs:main](main.rs) — lê `USTUDIO_MODO`, `USTUDIO_LOADER`, `USTUDIO_TEST_CLICK`, `USTUDIO_TEST_COR`, `USTUDIO_TEST_SOLTAR`, `USTUDIO_TEMA`; chama `stage::preparar`, carrega `qrc:/qt/qml/com/ustudio/ponte/qml/main.qml`.
- [bridge.rs:ponte::Ponte](bridge.rs) — `QObject` QML (`texto`, `contador`, `pagina`, `versao`, `rotulo`, `chave`, `esperado`, `teste_cor`, `teste_desfaz`, `aviso`, `teste_soltar`).
- [bridge.rs:ponte::Ponte::atualizar](bridge.rs) — conta o clique, atualiza `texto`, emite `tocada`.
- [bridge.rs:ponte::Ponte::descrever](bridge.rs) — rótulo da chave `us:Arq.qml#n` via `stage::descrever_chave`.
- [bridge.rs:ponte::Ponte::aplicar_cor](bridge.rs) — `SetProperty(color)` no arquivo real + reestaging.
- [bridge.rs:ponte::Ponte::aceita_cor](bridge.rs) — o tipo do objeto tem `color`.
- [bridge.rs:ponte::Ponte::desfazer](bridge.rs) — restaura o texto anterior no disco + reestagia.
- [bridge.rs:ponte::Ponte::inserir_botao](bridge.rs) — insere `Button` do catálogo (`ok|chave|rótulo`).
- [bridge.rs:ponte::Ponte::conferir](bridge.rs) — uma passada do observador (`igual`, `mudou …`, `erro …`).
- [bridge.rs:PonteRust::default](bridge.rs) — estado inicial a partir de `stage::PRONTO` (URL `file:///tmp/ustudio-canvas/v<N>/Host.qml`).
- [stage.rs:preparar](stage.rs) — staging inicial `v0` (`sample`|`udecibel`), publica `PRONTO`.
- [stage.rs:pagina_url](stage.rs) — URL `file://` do `Host.qml` da versão atual.
- [stage.rs:versao_atual](stage.rs) — versão atual do staging.
- [stage.rs:descrever_chave](stage.rs) — rótulo da chave no mapa.
- [stage.rs:aceita_cor](stage.rs) — chave aponta para tipo com `color` (`TIPOS_COM_COR`).
- [stage.rs:aplicar_cor](stage.rs) — grava `color` no arquivo real (só amostra), reestagia.
- [stage.rs:inserir_botao](stage.rs) — insere `Button` do catálogo no contêiner.
- [stage.rs:desfazer](stage.rs) — restaura o último texto gravado.
- [stage.rs:conferir](stage.rs) — passada do observador com reestaging.
- [stage.rs:PRONTO](stage.rs) — `OnceLock<Mutex<EstadoCanvas>>` partilhado staging → ponte.
- [stage.rs:EstadoCanvas](stage.rs) — `versao`, `origem`, `editavel`, `pagina`, `loader`, `mapa`, `todos`, `alvos`, `undo`, `chave`, `esperado`, `visto`, `aviso`, `teste_cor`, `teste_desfaz`, `teste_soltar`.
- [stage.rs:DESTINO](stage.rs) — base do staging (`/tmp/ustudio-canvas`).
- [stage.rs:coletar_qml](stage.rs) — todos os `.qml` sob a pasta.
- [stage.rs:nome_arquivo](stage.rs) — nome do arquivo para a chave.
- [watch.rs:verificar](watch.rs) — uma passada: `Igual` | `Mudou` | `Quebrou`.
- [watch.rs:instantaneo](watch.rs) — hash inicial por `.qml` real.
- [watch.rs:hash_bytes](watch.rs) — hash do conteúdo.
- [watch.rs:Veredito](watch.rs) — `Igual`, `Mudou(PathBuf)`, `Quebrou(PathBuf, String)`.

## Invariants

- O original nunca é alterado fora da amostra editada: `preparar` confere o hash dos fontes antes/depois do staging inicial e recusa se mudou.
- uDecibel é somente-leitura: `aplicar_cor` e `inserir_botao` recusam quando `editavel` é falso.
- Edição visual travada com sintaxe quebrada: `travado` recusa enquanto `aviso_arquivo` estiver definido.
- Reestaging é atômico: falha no meio preserva versão e mapas da última versão boa.
- `PonteRust::default` nunca trava o `Mutex` de `PRONTO` de novo (deadlock): lê o estado pelo guarda já preso.
- O observador nunca dispara pelas escritas do próprio canvas: `aplicar_cor`, `inserir_botao` e `desfazer` atualizam o `visto`.
- Chaves `us:Arq.qml#n` são únicas por staging: duplicada aborta o `reestagiar`.

## Side Effects

- Disco: `preparar` apaga e recria `/tmp/ustudio-canvas`; `escrever_real` grava o arquivo real editado.
- Ambiente: define `QML2_IMPORT_PATH` (stub `AudioBridge` com loader `on`; vazio com loader `off`).
- Rede/processo: nenhum; `main` só sobe `QGuiApplication` + `QQmlApplicationEngine`.

## Verification

- Run: `cargo test` (a partir de `poc/app`; `poc/app` é excluído do workspace Cargo raiz — ver `../..`-`Cargo.toml`, `exclude = ["poc/app"]` — então rode o comando dentro de `poc/app`, não via workspace).
