# Arquitetura do uStudio

> Status: **rascunho para revisão** · vale para a suíte inteira ([README.md](README.md))

## 1. A escolha do "Compose" para Ubuntu Touch

A pergunta é qual toolkit de interface usar, tanto para **os apps que o uStudio edita** quanto para **o próprio uStudio**.

| Opção | Nos apps do usuário | No app uStudio | Veredito |
|---|---|---|---|
| **QML + Lomiri UI Toolkit** (Qt 5.15) | É o toolkit oficial do UT: o que o clickable gera nos templates, o que a OpenStore espera e o que segue o tema Suru, o confinamento e a convergência | Roda no Linux com os pacotes do Lomiri e permite que o canvas mostre **os componentes reais** | ✅ **Escolhido para os dois** |
| Flutter | Não há embedding oficial para o UT; depende de port da comunidade e fica fora do tema e da convergência | Seria reaproveitar o Dart do FlutterLow, mas o canvas só imitaria o Lomiri | ❌ |
| GTK / web (Morph webapp) | Funciona, mas não parece nativo e não tem os componentes do UT | — | ❌ como padrão |
| QML com Qt 6 | O UT 24.04 é Qt 5.15 (5.15.18 no PDK; Qt 6.10 presente mas os componentes Lomiri são Qt 5) | Não carregaria os componentes Lomiri no canvas | ❌ por enquanto |

Qt confirmado no M0 (guest noble). Se o UT migrar para Qt 6, o uStudio migra junto, e o cxx-qt suporta os dois.

**Backend: Rust.** Ele cuida de tudo que não é desenho: leitura e edição do QML, verificador de padrões, processos (QEMU, clickable), sockets (QMP, SSH, VNC), downloads e verificação. É ligado ao QML pelo **cxx-qt** (KDAB), que expõe structs Rust como objetos QML com propriedades, sinais e métodos. Bônus: o mesmo cxx-qt permite que, no M5, os apps tenham lógica em Rust (o clickable já tem builder para Rust).

## 2. Camadas

```
┌───────────────────────── processo ustudio-app ──────────────────────────┐
│  QML (Qt 5.15 + Lomiri.Components)                                       │
│  ├─ Shell: Início, Designer, Dispositivos, Console, Configurações        │
│  └─ Canvas: Loader com a cópia instrumentada da página + seleção         │
│            ▲ propriedades / sinais / métodos (cxx-qt)                    │
│  Rust: ustudio-app (objetos QObject finos)                               │
│            │ chama                                                       │
│  Rust: ustudio-core ─────────────────────────────────────────────────    │
│   qml_source · catalog · style_rules · ut_targets · profiles · templates│
│   image_store · vm (qemu args + qmp) · bridge (ssh) · build (clickable) │
│   console (registro de todo comando executado)                          │
└──────┬──────────────────────┬─────────────────────┬──────────────────────┘
       │ processo + QMP        │ SSH 127.0.0.1:porta  │ processo
       ▼                       ▼                      ▼
   qemu-system-x86_64 ◄── VNC 127.0.0.1 ──► item de tela no QML
   (KVM, virtio-gpu-gl)                              clickable (Docker)

   ustudio (CLI) = mesmo ustudio-core, sem interface
```

Regras:
1. **Toda capacidade nasce no `ustudio-core` e ganha um comando na CLI antes de ganhar botão.** A interface é só uma camada fina.
2. **Todo processo externo passa pelo módulo `console`**, que registra o comando exato, o diretório, a saída e o código de saída. É ele que alimenta o painel Console ([telas.md](telas.md#t6-console)), e cada linha pode ser copiada e rodada à mão.
3. **O QML nunca abre processo, arquivo ou socket.** Só o Rust faz isso.

## 3. O projeto é o código: Documento QML e edições

Não existe formato próprio de projeto. O uStudio abre uma **pasta de projeto clickable** e trabalha nos arquivos dela. Por dentro, o `qml-source` mantém um **Documento QML** por arquivo:

```rust
pub struct QmlDocument {
    pub path: PathBuf,
    pub text: String,              // conteúdo exato do disco
    pub imports: Vec<Import>,
    pub root: ObjectId,
    pub objects: Vec<QmlObject>,   // em pré-ordem
}

pub struct QmlObject {
    pub type_name: String,         // "Button"
    pub id: Option<String>,        // "enterButton" (pode não ter)
    pub span: Range<usize>,        // bytes do bloco "Button { … }" no texto
    pub props: Vec<Property>,      // nome, valor (Literal | Gu | PaletteRole | Expression…), span do valor
    pub handlers: Vec<Handler>,    // onClicked etc., com o código e o span
    pub children: Vec<ObjectId>,
    pub indent: String,            // indentação detectada, usada em inserções
}
```

Toda mudança feita pelo Designer é uma **operação** que vira um **patch de texto mínimo**:

```rust
pub enum EditOp {
    SetProperty { obj: ObjectRef, name: String, value: String },
    RemoveProperty { obj: ObjectRef, name: String },
    InsertObject { parent: ObjectRef, index: usize, snippet: String },
    MoveObject { obj: ObjectRef, new_parent: ObjectRef, index: usize },
    DeleteObject { obj: ObjectRef },
    RenameId { obj: ObjectRef, new_id: String },
    SetHandler { obj: ObjectRef, signal: String, code: String },
}

/// Aplica a operação e devolve o patch (para gravar no disco e para desfazer).
pub fn apply(doc: &QmlDocument, op: &EditOp) -> Result<TextPatch, EditError>;
```

- `ObjectRef` aponta para o objeto pelo `id` quando existe, senão pelo caminho na árvore (`root/2/0`).
- Depois de cada patch o arquivo é relido. O tree-sitter faz a releitura incremental, que é barata.
- **Invariante testado:** o patch só altera bytes dentro do trecho do objeto ou da propriedade alvo. Fora disso, o arquivo fica idêntico.

### Preferências do Designer (`.ustudio/designer.json`)

Única coisa que o uStudio grava fora do código, e nada dela é necessário para compilar:

```json
{
  "format": 1,
  "storyboard": { "qml/pages/LoginPage.qml": { "x": 0, "y": 0 } },
  "previewProfile": "fp5",
  "runDevice": "fp5"
}
```

## 4. Stack e dependências

| Parte | Tecnologia |
|---|---|
| Linguagem do backend | Rust estável (edição 2021) |
| Leitura de QML | `tree-sitter` + `tree-sitter-qmljs` (parse incremental, com posições), `notify` (observar a pasta) |
| Ponte com a interface | `cxx-qt` / `cxx-qt-lib` (modo Qt 5) |
| Interface | QML (Qt 5.15) + `Lomiri.Components 1.3` + `Lomiri.Components.Popups` |
| CLI | `clap` |
| Assíncrono, rede, download | `tokio`, `reqwest`, `sha2` |
| QMP | `serde_json` sobre `tokio::net::UnixStream` (cliente próprio, pequeno) |
| SSH | `russh` |
| Tela da VM | cliente VNC em Rust (`vnc-rs`) → imagem num `QQuickPaintedItem` |
| Erros e logs | `thiserror` (core), `anyhow` (CLI e app), `tracing` |

Pacotes do host (nomes confirmados no M0 no Ubuntu 26.10):

```bash
sudo apt install qemu-system-x86 qtdeclarative5-dev qml-module-lomiri-components docker.io
```

Mais o clickable (`pipx install clickable-ut`, confirmado: venv `clickable-ut` 8.10.0 em `~/.local/bin`) e o usuário no grupo `kvm`. A tela Ambiente (o "doctor") confere tudo isso e diz o que falta. **Ele não instala nada sozinho.**

## 5. Comandos de desenvolvimento

```bash
cargo build --workspace
cargo run -p ustudio-app                      # abre o uStudio
cargo run -p ustudio-cli -- doctor
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cargo test --workspace --features vm -- --ignored   # integração com VM real
```

## 6. CLI `ustudio` (contrato)

> A CLI tem tudo o que está abaixo (0.4.0) e fala português ou inglês conforme o idioma do ambiente (`LANG`), com o mesmo dicionário do app. A lógica mora no `ustudio-core` (`ambiente`, `projeto`, `perfis`, `dispositivos`, `convidado`, `processos`) e é a mesma que o app usa; a CLI só lê a configuração do app (`~/.config/ustudio/config.toml`: `gpu`, `pasta_imagens`, `ram_padrao`, `cpus_padrao`), chama e imprime. Diferenças do contrato original: `install` também abre o app; `device start` não tem `--headless` porque a VM sobe sempre sem janela (`device open` mostra a tela); `device snapshot` leva o nome da foto, e há `device snapshots` e `device restore`.

```bash
ustudio doctor [--clickable PROG] [--pasta PASTA]   # confere o computador; código 1 se algo crítico faltar
ustudio new <pasta> [--ut 24.04|20.04] [--nome N] [--app-id nome.autor] [--tema T] [--aparelho A] [--modelo M]
ustudio inspect <arquivo.qml>                 # imprime a árvore: id · Tipo · linha
ustudio edit <arquivo.qml> set-prop <id|caminho> color 'theme.palette.normal.positive'
ustudio edit <arquivo.qml> insert <id-do-pai> --index 2 --component Button
ustudio edit <arquivo.qml> move|delete|rename …
ustudio check <pasta>                         # Verificador de padrões (sai com código 1 se houver aviso)
ustudio build <pasta> [--clickable PROG]      # clickable build --arch all; imprime o .click
ustudio image list | pull <noble|focal> | delete <noble|focal> | authorize <noble|focal>   # authorize: chave do uStudio + sudo sem senha na imagem
ustudio device setup [nome] [--profile fp5] [--canal noble] [--gpu software] [--log]   # o assistente completo, passo a passo
ustudio device list | create <nome> [--profile fp5] [--canal noble] [--ram MB] [--cpus N]
ustudio device start|stop|status|reset <nome>
ustudio device delete <nome> [--imagem]       # apaga; se a imagem ficou sem uso, diz o peso e como liberar (--imagem apaga junto)
ustudio device snapshot <nome> <foto> | snapshots <nome> | restore <nome> <foto> | open <nome>
ustudio install <nome> <app.click>            # instala e abre
ustudio launch <nome> <app-id>
ustudio logs <nome> [<app-id>] [-n 200] [--follow]
ustudio run <nome> <pasta|app.click> [--espera 180]   # build (se for pasta) + install + launch + log
```

## 7. Estrutura de pastas

```
uStudio/
├─ doc/                       → esta documentação
├─ Cargo.toml                 → workspace
├─ crates/
│  ├─ ustudio-core/src/
│  │  ├─ qml_source/          → parse, QmlDocument, EditOp → TextPatch, desfazer, observar pasta
│  │  ├─ navigation.rs        → setas do storyboard lidas do código (ideia do FlutterLow)
│  │  ├─ catalog/             → leitura de catalog/*.toml
│  │  ├─ style_rules/         → Verificador de padrões (rules/*.toml)
│  │  ├─ ut_targets.rs        → tabela de versões do UT
│  │  ├─ profiles.rs
│  │  ├─ templates.rs         → projeto novo e página nova
│  │  ├─ image_store/
│  │  ├─ vm/                  → qemu_args.rs, qmp.rs, lifecycle.rs
│  │  ├─ bridge/              → ssh, install, launch, logs
│  │  ├─ build/               → clickable
│  │  └─ console.rs           → registro de comandos
│  ├─ ustudio-cli/
│  └─ ustudio-app/
│     ├─ src/                 → objetos cxx-qt (Workspace, Selection, DeviceManager, Console…)
│     └─ qml/                 → Main.qml, screens/, designer/, devices/, console/
├─ catalog/                   → um .toml por componente Lomiri
├─ rules/                     → um .toml por regra do Verificador
├─ profiles/                  → fp5.json, fp4.json, … + skins/
├─ templates/                 → projeto novo e página nova
└─ tests/fixtures/            → arquivos QML reais + edição + resultado esperado (golden files)
```

## 8. Estilo de código

- As edições de QML (`apply`) e a montagem dos args do QEMU são **funções puras**, testáveis sem Qt, sem QEMU e sem disco.
- Sem `unwrap()` fora de testes. Erros do core são enums `thiserror` com mensagem em português pronta para mostrar ao usuário.
- Nomes de módulo seguem os ids do mapa de módulos.

```rust
/// Troca (ou cria) uma propriedade sem tocar em mais nada do arquivo.
fn set_property(doc: &QmlDocument, obj: &QmlObject, name: &str, value: &str) -> TextPatch {
    match obj.prop(name) {
        // Já existe: substitui só os bytes do valor; comentário no fim da linha fica.
        Some(p) => TextPatch::replace(p.value_span.clone(), value),
        // Não existe: nova linha depois da última propriedade, com a indentação dos irmãos.
        None => {
            let at = obj.insertion_point_for_property();
            TextPatch::insert(at, format!("
{}{name}: {value}", obj.child_indent()))
        }
    }
}
```

## 9. Testes

| Nível | O que cobre | Onde |
|---|---|---|
| Unidade | cada `EditOp`, renomear id, setas do storyboard, leitura de valores (`units.gu`, papéis do tema), regras do Verificador, args do QEMU | `crates/*/src/**` (`#[cfg(test)]`) |
| Golden files | `antes.qml` + operação → `depois.qml` esperado, byte a byte | `tests/fixtures/edit/<caso>/` |
| Preservação | todas as operações sobre apps QML reais (código aberto da OpenStore): nada muda fora do trecho alvo; desfazer devolve o original | `cargo test --features corpus -- --ignored` |
| Ainda compila | depois das edições, o projeto passa em `qmllint` e `clickable build` | `cargo test --features build -- --ignored` |
| Contrato QMP | respostas gravadas do QEMU real | `crates/ustudio-core/tests/qmp/` |
| Integração VM | boota headless, instala o `.click` de exemplo, confere o processo | `--features vm -- --ignored` |
| Interface | `qmltestrunner` para componentes do shell | `crates/ustudio-app/qml/tests/` |

Os testes do FlutterLow (`navigation_graph_test.dart`, `project_ops_test.dart`, `search_engine_test.dart`) servem de **lista de casos** para os testes Rust equivalentes.

## 10. Limites

- **Sempre:** expor QMP, VNC e SSH só em `127.0.0.1`; verificar o checksum de imagens baixadas; registrar todo processo externo no Console; rodar testes, clippy e fmt antes de commit.
- **Perguntar antes:** adicionar dependência; mudar o formato de `.ustudio/designer.json` (exige subir `format`); mudar a fonte das imagens.
- **Nunca:** reformatar ou reescrever um arquivo `.qml` inteiro do usuário (só patches mínimos); gravar a instrumentação do canvas no arquivo real; reescrever uma expressão sem o usuário pedir; instalar pacotes ou mudar configurações do host sozinho; redistribuir imagens do UT.
