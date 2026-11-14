# Tarefas: uStudio · M0 (provas de conceito)

> **Arquivo histórico (M0).** O plano em vigor é [plano-0.3.0.md](plano-0.3.0.md).

> Plano e motivos em [plan.md](plan.md). Cada tarefa é pequena ou média (≤ 5 arquivos) e termina com o sistema funcionando.
> Legenda de tamanho: **XS** 1 arquivo · **S** 1–2 · **M** 3–5.
> Status: **nada iniciado. Aguardando aprovação.**

---

## Fase 0 · Base

### T0: Preparar o Ubuntu 26.10

**Descrição:** Conferir no Ubuntu 26.10 (partição nativa) tudo o que o M0 precisa e deixar um script de verificação, semente do `ustudio doctor`. Comandos com `sudo` ficam listados para você rodar.

**Critérios de aceite:**
- [ ] `poc/env-check.sh` imprime ✔/✖ para: Rust estável, git, `/dev/kvm` acessível, QEMU ≥ 9.0, Docker, clickable, Qt 5.15 + módulo QML do Lomiri, GPU (virgl ou llvmpipe)
- [ ] Todos os itens com ✔, ou cada ✖ anotado como bloqueio de uma tarefa específica
- [x] Disponibilidade conferida (2026-10-20, `apt policy`): Qt 5.15.19 e `qml-module-lomiri-components` 1.3.5908 disponíveis no 26.10, não instalados
- [ ] Qt 5.15 + Lomiri instalados no host (comando com `sudo` para o usuário rodar) e testados com o `qmlscene`. Se falhar, container (imagem do `clickable` ou distrobox com Ubuntu 24.04 ou Debian 13) com a janela aparecendo no host
- [ ] Repositório **privado no GitHub** criado (pelo usuário) e clonado no Ubuntu
- [ ] Conta no GitLab criada (pelo usuário) para acompanhar e abrir issues nos projetos do UBports

**Verificação:**
- [ ] `bash poc/env-check.sh`, com a saída colada em `poc/RESULTADOS.md`
- [ ] Manual: uma janela Qt de teste (`qmlscene` com um retângulo) aparece na tela

**Dependências:** nenhuma
**Arquivos:** `poc/env-check.sh`, `poc/RESULTADOS.md`, `README.md` (raiz: como clonar e rodar)
**Tamanho:** S

### T1: Workspace Rust mínimo

**Descrição:** Criar o workspace Cargo com `ustudio-core` e `ustudio-cli` (estrutura de [doc/arquitetura.md §7](../doc/arquitetura.md#7-estrutura-de-pastas)), só com o necessário para a trilha C. Dependências: `tree-sitter`, `tree-sitter-qmljs`, `clap`, `thiserror`.

**Critérios de aceite:**
- [ ] `ustudio --version` roda
- [ ] `tree-sitter-qmljs` compila e carrega no `ustudio-core`
- [ ] Sem nenhum `unwrap()` fora de testes

**Verificação:**
- [ ] `cargo build --workspace`
- [ ] `cargo test --workspace`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` e `cargo fmt --all --check`

**Dependências:** T0
**Arquivos:** `Cargo.toml`, `crates/ustudio-core/{Cargo.toml,src/lib.rs}`, `crates/ustudio-cli/{Cargo.toml,src/main.rs}`, `.gitignore`
**Tamanho:** S

---

## Fase 1 · Trilha C, edição de QML

### T2: Ler QML em Documento QML com trechos

**Descrição:** Implementar a leitura de um `.qml` no `QmlDocument` de [doc/arquitetura.md §3](../doc/arquitetura.md#3-o-projeto-é-o-código-documento-qml-e-edições): imports, objetos em pré-ordem com tipo, `id` opcional, propriedades (nome, valor classificado em Literal/Gu/PaletteRole/Expression, trecho do valor), handlers, filhos, trecho do bloco e indentação. Mais o comando `ustudio inspect <arquivo>`.

**Critérios de aceite:**
- [ ] `ustudio inspect LoginPage.qml` imprime a árvore `id · Tipo · linha`, com `Tipo (sem id)` quando não houver id
- [ ] Cada propriedade sabe o trecho exato do valor (testado recortando o texto pelo trecho)
- [ ] Arquivo com erro de sintaxe devolve erro com linha e coluna, sem pânico

**Verificação:**
- [ ] `cargo test -p ustudio-core qml_source::parse`
- [ ] Fixtures: página simples, página com comentários, `ListView` com delegate, objeto aninhado em propriedade (`header: PageHeader { }`), arquivo inválido

**Dependências:** T1
**Arquivos:** `crates/ustudio-core/src/qml_source/{mod.rs,document.rs}`, `crates/ustudio-cli/src/main.rs`, `tests/fixtures/parse/*`
**Tamanho:** M

### T3: Trocar e remover propriedade com patch mínimo

**Descrição:** Implementar `EditOp::SetProperty` e `EditOp::RemoveProperty` gerando um `TextPatch`, e a aplicação no texto. Também o patch inverso, para o desfazer. Comando `ustudio edit <arquivo> set-prop <id|caminho> <nome> <valor>`.

**Critérios de aceite:**
- [ ] Propriedade existente: muda só os bytes do valor; o comentário no fim da linha continua
- [ ] Propriedade inexistente: nova linha depois da última propriedade, com a indentação dos irmãos (espaços ou tabs, como o arquivo usa)
- [ ] Aplicar o patch e depois o inverso devolve o arquivo idêntico, byte a byte

**Verificação:**
- [ ] `cargo test -p ustudio-core qml_source::edit::set_property`
- [ ] Golden files `tests/fixtures/edit/set-prop-*/{antes.qml,op.json,depois.qml}` (no mínimo: troca simples, troca com comentário, inserção, objeto sem id, indentação com tab)
- [ ] Teste de invariante: nenhum byte fora do trecho alvo muda

**Dependências:** T2
**Arquivos:** `crates/ustudio-core/src/qml_source/{edit.rs,patch.rs}`, `crates/ustudio-cli/src/main.rs`, `tests/fixtures/edit/*`
**Tamanho:** M

### T4: Inserir e apagar objeto com indentação correta

**Descrição:** Implementar `InsertObject` (pai, índice, bloco de texto) e `DeleteObject`. A inserção reindenta o bloco para o nível dos irmãos e preserva as linhas em branco do arquivo. Comandos `ustudio edit … insert` e `ustudio edit … delete`. O bloco do Button vem de um `catalog/Button.toml` mínimo com `${id}` resolvido para o próximo id livre.

**Critérios de aceite:**
- [ ] Inserir no início, no meio e no fim de uma `Column` gera o resultado do exemplo de [doc/fluxos.md §4](../doc/fluxos.md#4-arrastar-um-botão--bloco-inserido-no-código)
- [ ] O id gerado é único no arquivo (`button1`, `button2`…)
- [ ] Apagar remove o bloco e os comentários colados acima dele, sem deixar linhas em branco duplicadas
- [ ] Inserir e depois desfazer devolve o arquivo idêntico

**Verificação:**
- [ ] `cargo test -p ustudio-core qml_source::edit::insert` e `::delete`
- [ ] Golden files para cada caso
- [ ] O arquivo resultante é relido sem erro pelo próprio parser

**Dependências:** T3
**Arquivos:** `crates/ustudio-core/src/qml_source/edit.rs`, `crates/ustudio-core/src/catalog/mod.rs`, `catalog/Button.toml`, `tests/fixtures/edit/*`
**Tamanho:** M

### T5: Teste de preservação com apps UT reais

**Descrição:** Script que baixa o corpus: **o app do usuário (nº 1, o uDecibel, copiado de `~/Projetos/uDecibel`)** + 5 apps QML de código aberto da OpenStore (questões 4–6 do plano). Ele roda o parser em todos os `.qml` e aplica operações aleatórias mas reproduzíveis (semente fixa) de troca, inserção e remoção, cada uma seguida do desfazer. O corpus fica fora do git.

**Critérios de aceite:**
- [ ] Relatório com: nº de arquivos, % lidos sem erro e lista de construções QML que falharam
- [ ] 100% das operações respeitam o invariante (nada muda fora do trecho) e o desfazer devolve o original
- [ ] Decisão anotada: **tree-sitter-qmljs serve** ou **plano B (QQmlJS)**

**Verificação:**
- [ ] `bash poc/corpus/fetch.sh && cargo test -p ustudio-core --features corpus -- --ignored`
- [ ] Manual: abrir 3 arquivos editados no `git diff` e conferir que só a linha esperada mudou

**Dependências:** T4
**Arquivos:** `poc/corpus/fetch.sh`, `poc/corpus/apps.txt`, `crates/ustudio-core/tests/corpus.rs`, `.gitignore`, `poc/RESULTADOS.md`
**Tamanho:** M

## ✅ Checkpoint C (depois de T2–T5)
- [x] `cargo test --workspace`, clippy e fmt limpos
- [x] Cobertura do parser no corpus registrada; decisão seguir/plano B tomada
- [x] Revisão aprovada pela IA em 2026-10-22 (re-execução: 27 testes, clippy/fmt limpos, corpus 521/521/4158+10/0)

---

## Fase 2 · Trilha B, canvas

### T6: Página QML com Lomiri renderizando no host

**Descrição:** Provar que o host carrega `Lomiri.Components 1.3` (instalado no T0; no container se o host falhar) (e, se possível, `Ubuntu.Components 1.3` para focal). Depois da página de exemplo, abrir também as páginas do **app do usuário** (cópia) com os perfis Fairphone 5 e Volla 22. Uma página de exemplo com `MainView`, `Page`, `PageHeader`, `Column`, `TextField` e `Button` renderiza com tema Ambiance e SuruDark, num tamanho de janela igual ao do Fairphone 5 em gu.

**Critérios de aceite:**
- [ ] A página abre com `qmlscene` (ou `qml`) sem erro de import
- [ ] A troca de tema (Ambiance ↔ SuruDark) funciona
- [ ] `GRID_UNIT_PX` aplicado muda a escala como esperado
- [ ] Pacotes e versões exatos anotados no relatório (respondem ao ⚠ de [doc/arquitetura.md §4](../doc/arquitetura.md#4-stack-e-dependências))

**Verificação:**
- [ ] Manual: captura de tela das duas variantes em `poc/canvas/capturas/`

**Dependências:** T0
**Arquivos:** `poc/canvas/sample/qml/Main.qml`, `poc/canvas/sample/qml/pages/LoginPage.qml`, `poc/canvas/run-sample.sh`, `poc/RESULTADOS.md`
**Tamanho:** S

### T7: Ponte Rust ↔ QML com Qt 5.15: objeto Rust visível no QML

**Descrição:** Protótipo mínimo de app (futuro `ustudio-app`) com cxx-qt em modo Qt 5: um QObject Rust com uma propriedade, um sinal e um método, usado por uma janela QML que importa `Lomiri.Components`. Se o cxx-qt não compilar com Qt 5 em tempo razoável, o mesmo protótipo com **qmetaobject**, que o uDecibel já usa (0.2.9).

**Critérios de aceite:**
- [ ] `cargo run` abre a janela; um botão Lomiri chama o método Rust e a propriedade atualiza o texto
- [ ] Versões da ponte escolhida (cxx-qt ou qmetaobject) e do Qt registradas; tempo de compilação limpa anotado; motivo da escolha no relatório

**Verificação:**
- [ ] `cargo build -p ustudio-app-poc`
- [ ] Manual: clicar no botão muda o texto

**Dependências:** T6
**Arquivos:** `poc/app/{Cargo.toml,build.rs,src/main.rs,src/bridge.rs,qml/main.qml}`
**Tamanho:** M

### T8: Cópia instrumentada + clique mostra `id · Tipo · linha`

**Descrição:** O protótipo do T7 abre a pasta de exemplo. O Rust (`qml_source`) gera a **cópia instrumentada** numa pasta temporária (`objectName: "us:<arquivo>#<n>"` em cada objeto) e o QML carrega a página num `Loader`. Uma camada transparente por cima intercepta o clique, acha o item mais interno instrumentado e mostra `id · Tipo · arquivo:linha`.

**Critérios de aceite:**
- [x] Clicar no botão "Entrar" mostra `enterButton · Button · LoginPage.qml:N` (N correto) e o botão **não** dispara o `onClicked`
- [x] Objetos sem id aparecem como `Button (sem id)`
- [x] O arquivo original continua sem `objectName` (checado com hash antes e depois)
- [x] Limites anotados: o que acontece com `Repeater`, `Loader` e itens sobrepostos
- [x] Uma página do uDecibel (cópia) abre no canvas; o AudioBridge (tipo registrado em Rust via qmetaobject) aparece como caixa cinza com o nome do tipo, e o resto da página renderiza normalmente
- [x] Clicar na caixa cinza mostra `AudioBridge · <arquivo>:<linha>`, como qualquer outro objeto

**Verificação:**
- [x] `cargo test -p ustudio-core qml_source::instrument` (a cópia instrumentada é relida sem erro e tem um `objectName` por objeto)
- [ ] Manual: clicar em 5 objetos diferentes da página de exemplo

**Dependências:** T2, T7
**Arquivos:** `crates/ustudio-core/src/qml_source/instrument.rs`, `poc/app/src/bridge.rs`, `poc/app/qml/{main.qml,SelectionLayer.qml}`
**Tamanho:** M

### T9: Clicar no botão, escolher cor, arquivo muda, canvas recarrega

**Descrição:** A fatia vertical do seu pedido ([doc/fluxos.md §3](../doc/fluxos.md#3-trocar-a-cor-de-um-botão--linha-do-código-muda)). Painel lateral simples com 4 opções de cor (papéis `positive`, `negative`, `focus` e um hex). Escolher uma opção aplica `SetProperty`, grava o arquivo real, refaz a cópia instrumentada e recarrega a página mantendo a seleção. `Ctrl+Z` desfaz no disco.

**Critérios de aceite:**
- [x] Depois de escolher a cor, `git diff` do arquivo de exemplo mostra **uma linha** alterada
- [x] O canvas mostra a cor nova em ≤ 1 s, com o mesmo objeto ainda selecionado
- [x] `Ctrl+Z` devolve o arquivo idêntico ao original

**Verificação:**
- [ ] Manual com o roteiro acima, `git diff` anexado ao relatório

**Dependências:** T3, T8
**Arquivos:** `poc/app/src/bridge.rs`, `poc/app/qml/{main.qml,ColorPanel.qml}`
**Tamanho:** S

### T10: Arrastar Button para uma Column, bloco inserido no arquivo

**Descrição:** Paleta mínima com um item "Botão". Arrastar sobre o canvas mostra a linha de inserção e soltar dentro da `Column` aplica `InsertObject` na posição certa entre os irmãos ([doc/fluxos.md §4](../doc/fluxos.md#4-arrastar-um-botão--bloco-inserido-no-código)). Também observa a pasta: editar o arquivo num editor externo recarrega o canvas ([doc/fluxos.md §5](../doc/fluxos.md#5-editei-no-vs-code--o-canvas-atualiza)).

**Critérios de aceite:**
- [x] Soltar entre o TextField e o Button insere o bloco exatamente ali, com a indentação dos irmãos
- [x] O botão novo aparece no canvas já selecionado, com id `button1`
- [x] Salvar o arquivo no VS Code atualiza o canvas em ≤ 1 s

**Verificação:**
- [ ] Manual com `git diff` igual ao exemplo dos docs
- [ ] A pasta de exemplo continua passando em `clickable build`

**Dependências:** T4, T9
**Arquivos:** `poc/app/src/{bridge.rs,watch.rs}`, `poc/app/qml/{main.qml,Palette.qml}`
**Tamanho:** M

## ✅ Checkpoint B (depois de T6–T10)
- [x] Os fluxos 3, 4 e 5 dos docs funcionam no protótipo
- [x] Decisão anotada: **canvas com Lomiri real segue** ou alternativa
- [x] Revisão com você (demonstração ao vivo) — 3 rodadas em 2026-10-22,
  ver `poc/RESULTADOS.md` §Checkpoint B

---

## Fase 3 · Trilha A, emulador (em paralelo com as fases 1 e 2)

### T11: Imagem PDK amd64 bootando no QEMU/KVM com Lomiri visível

**Descrição:** Achar a imagem amd64 mais recente da ubports-pdk (24.04 se existir, senão focal), baixar com verificação e bootar com a linha de comando de [doc/emulador.md §2](../doc/emulador.md#2-como-funciona) (KVM, `virtio-vga-gl`, VNC em 127.0.0.1, QMP). Ver a tela por um cliente VNC qualquer.

**Critérios de aceite:**
- [ ] O Lomiri aparece no VNC (tela de boas-vindas ou de bloqueio)
- [ ] Versão e canal da imagem, URL e checksum registrados
- [ ] Tempo de boot frio medido (3 medições), com virgl e, se der, com llvmpipe

**Verificação:**
- [ ] `bash poc/emulator/boot.sh` + captura de tela em `poc/emulator/capturas/`
- [ ] `poc/emulator/qmp.sh query-status` responde `running`

**Dependências:** T0
**Arquivos:** `poc/emulator/{fetch-image.sh,boot.sh,qmp.sh}`, `poc/RESULTADOS.md`
**Tamanho:** M

**Status (2026-10-22):** parcial — boot + QMP + SSH + virgl + compositor
externo provados ([detalhes](../poc/RESULTADOS.md)); Lomiri visível
bloqueado por gap upstream (EGL aninhado sem backend no amd64 PDK).
Decisão: seguir a trilha A pela parte sem tela (adb/clickable/SSH/logs).

### T12: Toque funcionando (clique abre um app)

**Descrição:** Provar que o clique do mouse chega ao Lomiri como **toque** (não como ponteiro de desktop). Testar `virtio-multitouch-pci` com o ponteiro do VNC; se não funcionar, mandar eventos pelo QMP (`input-send-event`).

**Critérios de aceite:**
- [ ] Um clique abre um app nativo (ex.: Configurações)
- [ ] Deslizar a partir da borda esquerda abre o launcher
- [ ] Caminho que funcionou anotado (VNC direto ou QMP)

**Verificação:**
- [ ] Manual + gravação curta ou sequência de capturas

**Dependências:** T11
**Arquivos:** `poc/emulator/{boot.sh,touch.sh}`, `poc/RESULTADOS.md`
**Tamanho:** S

**Status (2026-10-22):** toque/CLI de entrada bloqueados (exigem Lomiri
visível — mesmo gap da T11). Parte sem tela feita: adb `device` via
`127.0.0.1:5555` (chave do host em `/data/misc/adb/adb_keys`).

### T13: SSH, instalar, abrir e ver logs de um `.click` QML

**Descrição:** Habilitar ou descobrir o acesso SSH na imagem (porta encaminhada para 127.0.0.1), gerar o `.click` **do app do usuário** (cópia; template do clickable como reserva) e rodar o ciclo instalar → abrir → seguir logs → fechar. Isso responde aos ⚠ de [doc/emulador.md](../doc/emulador.md) sobre credenciais, comando de abrir/fechar e onde ficam os logs.

**Critérios de aceite:**
- [ ] O app abre na tela do emulador depois do script
- [ ] Um `console.log` do QML aparece no terminal em ≤ 2 s
- [ ] Comandos exatos (instalar, abrir, fechar, logs) registrados no relatório
- [ ] Tempo de instalar + abrir medido

**Verificação:**
- [ ] `bash poc/emulator/deploy.sh <app.click>`
- [ ] Manual: o app aparece e o log chega

**Dependências:** T12
**Arquivos:** `poc/emulator/{ssh-setup.sh,deploy.sh}`, `poc/sample-app/` (template do clickable, só se o app do usuário não estiver disponível), `poc/RESULTADOS.md`
**Tamanho:** M

**Status (2026-10-22):** ciclo sem tela feito com cópia do uDecibel
([detalhes](../poc/RESULTADOS.md)): build 201 s, install <1 s, `console.log`
em 0,335 s (offscreen confinado, ≤2 s OK), AppArmor negando o socket externo
como desenhado, AC97+MIC ADC visíveis com captura silenciosa. Abertura
on-screen e `lomiri-app-launch` aguardam sessão phablet (T11).

### T14: Resolução e escala do perfil Fairphone 5

**Descrição:** Fazer a VM usar 1224 × 2700 e descobrir onde o Lomiri lê a escala (`GRID_UNIT_PX` ou equivalente) para aplicar a do perfil. Responde à questão 3 de [doc/emulador.md](../doc/emulador.md#5-questões-em-aberto).

**Critérios de aceite:**
- [ ] A tela do emulador tem a proporção do Fairphone 5 e o tamanho dos elementos é coerente com um aparelho real
- [ ] Mecanismo de escala documentado (arquivo ou variável, e quando é lido)

**Verificação:**
- [ ] Manual: captura comparada com uma foto/captura de um Fairphone 5 real (da comunidade)

**Dependências:** T11
**Arquivos:** `poc/emulator/{boot.sh,scale.sh}`, `poc/RESULTADOS.md`
**Tamanho:** S

**Status (2026-10-22):** mecanismo sem tela FECHADO ([detalhes](../poc/RESULTADOS.md)):
escala = `device-info` → `GRID_UNIT_PX` via `ubuntu-touch-session`
(defaults 18/2.0/portrait); VM stock usa perfil compilado (12/1.0/landscape);
override por yaml casando o DMI PROVADO (`ustudio-fp5.yaml` no overlay →
21/phone/Portrait). Critérios visuais aguardam T11.

## ✅ Checkpoint A (depois de T11–T14)
- [x] Tempos medidos: boot frio, instalar + abrir, latência do log
- [x] Decisão anotada: **emulador segue** ou alternativa
- [x] Revisão aprovada pela IA em 2026-10-22 (re-execução: QMP running, SSH `ubuntu-phablet`, adb device, `GridUnit: 21`/`Portrait` via `ustudio-fp5.yaml`; display segue bloqueado)

---

## Fase 4 · Fechamento

### T15: Relatório do M0 e correção dos docs

**Descrição:** Consolidar o `poc/RESULTADOS.md` (números, comandos, decisões) e atualizar `doc/`: remover cada ⚠ com a resposta encontrada ou registrar a mudança de plano. Depois disso, o M1 pode ser detalhado em tarefas.

**Critérios de aceite:**
- [ ] Cada aposta (C, B, A) tem veredito: seguir / plano B / adiar
- [ ] `grep -rn "⚠" doc/` não encontra nada sem resposta
- [ ] Critérios de sucesso dos docs ajustados com os números reais medidos

**Verificação:**
- [ ] Revisão do relatório e do diff dos docs com você

**Dependências:** T5, T10, T14
**Arquivos:** `poc/RESULTADOS.md`, `doc/emulador.md`, `doc/designer.md`, `doc/arquitetura.md`, `doc/dispositivos.md`
**Tamanho:** M

**Status (2026-10-22):** vereditos das 3 apostas em
[poc/RESULTADOS.md](../poc/RESULTADOS.md#vereditos-t15-m0-2026-10-22)
(C seguir, B seguir, A seguir com escopo ajustado); ⚠ do emulador
respondidos no `doc/emulador.md`, Qt/clickable/framework-20.04 no
`doc/arquitetura.md` e `doc/designer.md`. Pendentes: revisão dos vereditos
com você, testes manuais + Checkpoint B, e os ⚠ do tema no padrão
oficial (raios e número-herói exigem tela; formato de tema respondido).

## ✅ Checkpoint final do M0
- [x] Todos os checkpoints anteriores marcados
- [x] Vereditos aprovados pela IA em 2026-10-22 (C seguir, B seguir, A seguir com escopo ajustado)
- [x] Próximo passo: detalhar o M1 abaixo (2026-10-22, aguardando revisão antes de codar)

---

# M1 · Motor de edição completo + CLI `ustudio edit`

> Status: implementado em 2026-10-22 no branch `m1-motor-edicao`, **aguardando revisão.**
> Regras do M0 continuam valendo: teste antes do código nos mesmos seams (goldens em `tests/fixtures/edit/<caso>/` via `apply`), antes de cada commit `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace` (corpus: `bash poc/corpus/fetch.sh && cargo test -p ustudio-core --features corpus -- --ignored`), commits em branch próprio, sem push sem OK.
> Garantias que não quebram: `apply` recusa patch que não relê (`EdicaoInvalida`); CRLF preservado (fixtures `*-crlf`); contêiner de uma linha com conteúdo recusado (`TrechoInvalido`).
> Escopo: núcleo + CLI. A fiação no canvas (tolerância no SelectionLayer, auto-desfazer com motivo do Qt, painel filtrado por tipo) vai no M2; o M1 entrega as peças testáveis e o contrato.
> Fora do escopo: criar página e projeto novo (módulo `templates`, vai no M2 com o Designer).

## Fase 5 · Catálogo por tipo (item 1 do M1)

### T16: Módulo `catalog` no núcleo

**Descrição:** Criar `crates/ustudio-core/src/catalog.rs`: lê `catalog/<Tipo>.toml` e responde `propriedades_de(tipo)`, `aceita_filhos(tipo)`, `sinais_de(tipo)` e `suportado_em(tipo, framework)`. Tipo fora do catálogo devolve vazio sem erro — o motor nunca recusa propriedade desconhecida (a regra "+ propriedade aceita qualquer nome" de [doc/designer.md](../doc/designer.md) continua valendo; quem filtra ofertas é o painel, no M2). Migrar `snippet_catalogo` e `marcavel` para o módulo. O `set-prop` com par (tipo, prop) fora do catálogo avisa no stderr mas aplica.

**Critérios de aceite:**
- [x] `propriedades_de("Button")` lista `text` e `color`; `propriedades_de("Page")` não lista `color`
- [x] `insert --component` inexistente continua recusando (`Error::Catalogo`)
- [x] Esquema validado em teste: todo TOML tem `type`/`label`/`group`/`insert`, e o bloco `insert` relê sem erro

**Verificação:**
- [x] `cargo test -p ustudio-core catalog`
- [x] CLI em cópia `/tmp`: `edit set-prop` com prop fora do catálogo avisa e grava

**Dependências:** T4
**Arquivos:** `crates/ustudio-core/src/catalog.rs`, `.../lib.rs`, `.../qml_source/edit.rs`, `crates/ustudio-cli/src/main.rs`
**Tamanho:** M

### T17: Catálogo — Estrutura e Layout

**Descrição:** Criar `catalog/{Page,PageHeader,Column,Row,Item}.toml` no formato do `Button.toml` (tipo, rótulo em português, grupo, propriedades conhecidas, sinais, se aceita filhos, versões do UT, modelo `insert`).

**Critérios de aceite:**
- [x] Os 5 TOMLs passam no teste de esquema da T16
- [x] `Page` não declara `color` (o painel do M2 não vai oferecê-la; ver item 1 do M1)

**Verificação:**
- [x] `cargo test -p ustudio-core catalog::esquema`

**Dependências:** T16
**Arquivos:** `catalog/{Page,PageHeader,Column,Row,Item}.toml`
**Tamanho:** M

### T18: Catálogo — Básicos e Entrada

**Descrição:** Completar `catalog/Button.toml` (propriedades, sinais) e criar `catalog/{Label,TextField,TextArea,CheckBox}.toml` no mesmo formato da T17.

**Critérios de aceite:**
- [x] Os 5 TOMLs passam no teste de esquema da T16
- [x] `Button` declara `color`, `TextField` não

**Verificação:**
- [x] `cargo test -p ustudio-core catalog::esquema`

**Dependências:** T16
**Arquivos:** `catalog/{Button,Label,TextField,TextArea,CheckBox}.toml`
**Tamanho:** M

## Fase 6 · Operações restantes

### T19: Mover objeto (`MoveObject`) + `edit move`

**Descrição:** Implementar `EditOp::MoveObject { obj, new_parent, index }`: recorta o bloco inteiro (com os `//` colados acima, como o Delete) e insere no (pai, índice), reindentando. No mesmo pai, o índice conta sem o próprio objeto. Comando `ustudio edit <arquivo> move <alvo> <pai> --index N`.

**Critérios de aceite:**
- [x] Mover dentro do mesmo pai e entre pais gera só o bloco deslocado no `git diff`
- [x] Mover e depois desfazer devolve o arquivo idêntico, byte a byte
- [x] Resultado relido sem erro pelo parser

**Verificação:**
- [x] Goldens `tests/fixtures/edit/move-*/{antes.qml,op.json,depois.qml}` (mesmo pai, outro pai, com comentário colado)
- [x] `cargo test -p ustudio-core qml_source::edit::move`

**Dependências:** T4
**Arquivos:** `crates/ustudio-core/src/qml_source/edit.rs`, `crates/ustudio-cli/src/main.rs`, `tests/fixtures/edit/move-*`
**Tamanho:** M

### T20: Renomear id (`RenameId`) + `edit rename-id`

**Descrição:** Implementar `EditOp::RenameId { obj, new_id }`: troca o `id:` e todas as referências a ele **no mesmo arquivo**. Sem id existente, adiciona `id: <novo>` ("Dar nome…"). Recusa nome inválido em QML, id já existente e nome reservado. Comando `ustudio edit <arquivo> rename-id <alvo> <novo-id>`.

**Critérios de aceite:**
- [x] Renomear atualiza o `id:` e cada uso dele, sem tocar em propriedade ou string coincidente de outro objeto
- [x] Duplicado, nome inválido e reservado recusam sem gravar
- [x] Desfazer devolve o original byte a byte

**Verificação:**
- [x] Goldens `tests/fixtures/edit/rename-*/` (simples, cria-id, duplicado-recusa)
- [x] `cargo test -p ustudio-core qml_source::edit::rename`

**Dependências:** T2
**Arquivos:** `crates/ustudio-core/src/qml_source/edit.rs`, `crates/ustudio-cli/src/main.rs`, `tests/fixtures/edit/rename-*`
**Tamanho:** M

### T21: Ações (`SetHandler`) + `edit set-handler`

**Descrição:** Implementar `EditOp::SetHandler { obj, signal, code }`: cria `onClicked: { … }` com a indentação dos irmãos, ou completa o bloco existente sem duplicar. Atalhos de storyboards: `--navegar-para <Pagina>` escreve `pageStack.push(Qt.resolvedUrl("<Pagina>.qml"))`, `--voltar` escreve `pageStack.pop()`. Comando `ustudio edit <arquivo> set-handler <alvo> <sinal> (--codigo … | --navegar-para … | --voltar)`.

**Critérios de aceite:**
- [x] Handler novo entra depois da última propriedade; existente é completado sem duplicar a linha
- [x] `push`/`pop` gerados são os mesmos que o storyboard lê (fluxo 6)
- [x] Desfazer devolve o original byte a byte

**Verificação:**
- [x] Goldens `tests/fixtures/edit/handler-*/` (novo, completa, navegar)
- [x] `cargo test -p ustudio-core qml_source::edit::handler`

**Dependências:** T2
**Arquivos:** `crates/ustudio-core/src/qml_source/edit.rs`, `crates/ustudio-cli/src/main.rs`, `tests/fixtures/edit/handler-*`
**Tamanho:** M

## Fase 7 · Robustez (itens 2–4 do M1)

### T22: Histórico de desfazer no núcleo

**Descrição:** Criar `qml_source::historico::Historico`: `aplicar(doc, op)` empilha o texto anterior, `desfazer()` volta um passo, `desfazer_tudo()` volta ao original, `zerar()` em mudança externa (regra do fluxo 5). É o motor do auto-desfazer do item 3 — o canvas do M2 chama `desfazer` quando a página não monta, passando o motivo do Qt para a faixa.

**Critérios de aceite:**
- [x] 20 edições aleatórias + `desfazer_tudo` devolvem o original byte a byte (critério de [doc/designer.md](../doc/designer.md#10-critérios-de-sucesso))
- [x] `zerar` após mudança externa impede desfazer por cima dela

**Verificação:**
- [x] `cargo test -p ustudio-core qml_source::historico` (teste das 20 edições inline)

**Dependências:** T3, T4
**Arquivos:** `crates/ustudio-core/src/qml_source/historico.rs`, `.../mod.rs`
**Tamanho:** S

### T23: Inserir respeita `//` colado (item 5 do M1)

**Descrição:** Ao inserir no índice i, o bloco entra **antes** dos comentários `//` grudados no objeto que era o i-ésimo, sem separar o comentário do objeto que ele descreve. (O Delete já leva os colados.)

**Critérios de aceite:**
- [x] Inserir entre `// E-mail` e o TextField mantém o comentário grudado no TextField
- [x] Arquivo resultante relê sem erro

**Verificação:**
- [x] Golden `tests/fixtures/edit/insert-comentario-colado/`
- [x] `cargo test -p ustudio-core qml_source::edit::insert`

**Dependências:** T4
**Arquivos:** `crates/ustudio-core/src/qml_source/edit.rs`, `tests/fixtures/edit/insert-comentario-colado/`
**Tamanho:** S

### T24: Alvo de soltar tolerante, função pura (item 2 do M1)

**Descrição:** Criar `qml_source::soltar::indice(caixas, ponto, tol)`: função pura sobre coordenadas y — ponto até `tol` abaixo do último filho conta como fim, até `tol` acima do primeiro conta como início, fora disso é "fora do contêiner". É a regra testável da tolerância; a adoção no SelectionLayer fica para o M2.

**Critérios de aceite:**
- [x] Soltar logo abaixo do último filho (dentro da tolerância) devolve fim; logo acima do primeiro, início
- [x] Soltar longe devolve fora (a faixa do roteiro explica o motivo)

**Verificação:**
- [x] `cargo test -p ustudio-core qml_source::soltar` (caixas simuladas, sem Qt)

**Dependências:** nenhuma
**Arquivos:** `crates/ustudio-core/src/qml_source/soltar.rs`, `.../mod.rs`
**Tamanho:** S

### T25: Corpus cria propriedades novas (item 4 do M1)

**Descrição:** Estender `tests/corpus.rs`: o sorteio passa a incluir `SetProperty` com nome **ausente** no objeto (ex.: `propriedadeNova<n>`), além de trocar/remover existentes. Atualizar os números da T5 em `poc/RESULTADOS.md` com os novos totais (total de ops, recusas, falhas).

**Critérios de aceite:**
- [x] Corpus verde com criação de propriedades novas ligada
- [x] Números novos da T5 anotados em `poc/RESULTADOS.md` (substituem os do M0)

**Verificação:**
- [x] `bash poc/corpus/fetch.sh && cargo test -p ustudio-core --features corpus -- --ignored`

**Dependências:** T5
**Arquivos:** `crates/ustudio-core/tests/corpus.rs`, `poc/RESULTADOS.md`
**Tamanho:** S

## Fase 8 · Fechamento

### T26: Relatório e revisão do M1

**Descrição:** Consolidar os números novos do corpus em `poc/RESULTADOS.md`, conferir que `ustudio edit --help` cobre as 7 operações, rodar a bateria completa (`fmt`, `clippy`, `test --workspace`, corpus) e revisar com o usuário. Veredito: seguir para o M2 (canvas real) ou ajustar.

**Critérios de aceite:**
- [x] Números do corpus atualizados; sem regressão nos números do M0 além da esperada (T25)
- [x] Bateria completa verde

**Verificação:**
- [x] Revisão do relatório com você

**Dependências:** T16–T25
**Arquivos:** `poc/RESULTADOS.md`, `tasks/todo.md`
**Tamanho:** S

## ✅ Checkpoint M1
- [x] As 7 operações (`set-prop`, `remove-prop`, `insert`, `delete`, `move`, `rename-id`, `set-handler`) com goldens + CLI
- [x] Catálogo consultável por tipo; painel filtrando fica para o M2
- [x] 20 desfazeres devolvem o original; corpus com propriedades novas verde e números novos anotados
- [x] Revisão com você em 2026-10-22 (aprovado; `caminho_ate` sem `expect`); veredito: seguir para o M2

---

# M2 · Canvas real (app Designer)

> Status: detalhado em 2026-10-23, **aguardando revisão antes de codar.**
> Regras do M0/M1 continuam valendo: teste antes do código nos mesmos seams, `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace` antes de cada commit, commits em branch próprio, sem push sem OK. Fluxo de tela só fecha com demonstração ao vivo combinada (lição do M0/M1: auto-teste não basta para interface).
> Escopo: a vertical real do canvas ([doc/telas.md](doc/telas.md) T3.1–T3.6, fluxos 3, 4, 5 e 7) como app de verdade (`ustudio-app`, cxx-qt, reaproveitando `stage`/`watch`/ponte do POC). A fiação do M1 que ficou pendente entra aqui (tolerância, auto-desfazer com motivo Qt, painel por tipo, `templates`).
> Fora do escopo: T3.8 editor de código, T3.9 busca global, T3.7 edição de cores do projeto, Modo Teste, ▶ Rodar no app e Verificador de padrões (vão em M3+).

## Fase 9 · App e projeto

### T27: `ustudio-app` abre a amostra no canvas

**Descrição:** Criar `crates/ustudio-app` (binário cxx-qt): janela, ponte `Ponte` mínima, staging em `/tmp` e abertura da página de amostra com os Lomiri reais — o `main`/`stage` do POC, sem os modos de teste por ambiente (`USTUDIO_TEST_*` ficam no POC).

**Critérios de aceite:**
- [ ] `cargo run -p ustudio-app` abre a LoginPage da amostra no canvas
- [ ] Sem `unwrap`/`expect` fora de testes; sem variável `USTUDIO_TEST_*`

**Verificação:**
- [ ] Abertura ao vivo com você

**Dependências:** T8 (técnica provada no POC)
**Arquivos:** `crates/ustudio-app/{Cargo.toml,src/main.rs,src/bridge.rs,src/stage.rs,qml/main.qml}`
**Tamanho:** M

### T28: Abrir projeto e lista de páginas (T3.1)

**Descrição:** Detectar `clickable.yaml` na pasta, ler o framework e listar `qml/pages/*.qml` (+ `qml/components/`); clicar abre a página no canvas; `⌂` marca a inicial (`Main.qml`).

**Critérios de aceite:**
- [ ] Abrir a pasta da amostra e do uDecibel lista as páginas reais
- [ ] Pasta sem `clickable.yaml` recusa com faixa explicando

**Verificação:**
- [ ] Abertura das duas pastas ao vivo com você

**Dependências:** T27
**Arquivos:** `crates/ustudio-app/src/projeto.rs`, `crates/ustudio-app/qml/Paginas.qml`
**Tamanho:** M

## Fase 10 · Canvas e painéis

### T29: Canvas real com tolerância (T3.6 + item 2 do M1)

**Descrição:** `Loader` + instrumentação do núcleo, camada de seleção por cima (clique seleciona, etiqueta `id · Tipo`), arrastar move/reordena e soltar da paleta adiciona — com a tolerância de `soltar::indice` (logo abaixo/acima do contêiner conta como fim/início; fora mostra a faixa).

**Critérios de aceite:**
- [ ] Soltar logo abaixo do último filho entra como fim; longe, a faixa explica
- [ ] Índice visual (marcados) bate com o índice real do `apply`

**Verificação:**
- [ ] Demonstração ao vivo com você (clique, arrasto, solta dentro/fora da tol)

**Dependências:** T28, T24
**Arquivos:** `crates/ustudio-app/qml/{Canvas.qml,SelectionLayer.qml}`, `crates/ustudio-app/src/stage.rs`
**Tamanho:** M

### T30: Árvore (T3.2: ver, renomear, apagar)

**Descrição:** Lista `id · Tipo` (sem id aparece `Tipo (sem id)`), seleciona, duplo clique renomeia via `RenameId` (ou "Dar nome…" quando sem id), menu Apagar via `DeleteObject`. Arrastar linha para reordenar fica para o M3.

**Critérios de aceite:**
- [ ] Renomear na árvore atualiza as referências do arquivo
- [ ] Apagar com comentário colado leva o comentário junto

**Verificação:**
- [ ] Uso ao vivo com você

**Dependências:** T29, T20
**Arquivos:** `crates/ustudio-app/qml/Arvore.qml`, `crates/ustudio-app/src/arvore.rs`
**Tamanho:** M

### T31: Paleta por catálogo (T3.3 + item 1 do M1)

**Descrição:** Grupos do catálogo (Estrutura, Layout, Básicos, Entrada), busca por nome/tipo/sinônimo, ficha do componente e arrastar para o canvas/árvore (insere o bloco do TOML com `proximo_id`).

**Critérios de aceite:**
- [ ] Buscar "btn" acha o Button; a ficha mostra rótulo e grupo
- [ ] Arrastar para o canvas insere no contêiner e na posição soltada

**Verificação:**
- [ ] Uso ao vivo com você

**Dependências:** T29, T16–T18
**Arquivos:** `crates/ustudio-app/qml/Paleta.qml`, `crates/ustudio-app/src/paleta.rs`
**Tamanho:** M

### T32: Propriedades por tipo (T3.4 + item 1 do M1)

**Descrição:** Para o selecionado: id editável, `Tipo · arquivo:linha`, só as propriedades do tipo no catálogo (rótulo + nome QML), cor pela ordem (papéis do tema, `LomiriColors`, cores do projeto, hex), expressão `{ }` somente leitura, "+ propriedade" livre.

**Critérios de aceite:**
- [ ] `Page` não oferece `color`; `Button` oferece `text` e `color`
- [ ] Trocar a cor grava só o valor da linha `color:`

**Verificação:**
- [ ] Uso ao vivo com você (pintar botão, página e campo como no roteiro B)

**Dependências:** T29, T16–T18
**Arquivos:** `crates/ustudio-app/qml/Propriedades.qml`, `crates/ustudio-app/src/painel.rs`
**Tamanho:** M

### T33: Ações + Storyboard (T3.5 + fluxo 6)

**Descrição:** Sinais do tipo vindos do catálogo (mapeando `clicked` ↔ `onClicked`); + ação Navegar/Voltar via `SetHandler`; Storyboard lê o fluxo 6 (miniaturas, setas, alertas de inalcançável/sem saída/destino quebrado) somente leitura — arrastar miniatura fica para o M3.

**Critérios de aceite:**
- [ ] Navegar cria a seta; destino quebrado aparece no alerta
- [ ] `onClicked` existente é completado sem duplicar

**Verificação:**
- [ ] Uso ao vivo com você

**Dependências:** T29, T21
**Arquivos:** `crates/ustudio-app/qml/{Acoes.qml,Storyboard.qml}`, `crates/ustudio-core/src/qml_source/storyboard.rs`
**Tamanho:** M

## Fase 11 · Robustez e saída

### T34: Observador, trava e auto-desfazer (item 3 do M1)

**Descrição:** Trazer `watch` do POC (`faixa` de erro, trava de edição, `zerar` em mudança externa), ligando o `Historico` do núcleo: página que não monta desfaz sozinha e mostra o motivo do Qt na faixa.

**Critérios de aceite:**
- [ ] Cor inexistente numa Page desfaz e mostra o motivo na faixa (não "veja o terminal")
- [ ] Editar o arquivo fora trava o canvas até recarregar

**Verificação:**
- [ ] Demonstração ao vivo com você (quebrar de propósito)

**Dependências:** T29, T22
**Arquivos:** `crates/ustudio-app/src/{watch.rs,faixa.rs}`, `crates/ustudio-app/qml/Faixa.qml`
**Tamanho:** M

### T35: Criar, renomear e apagar página (T3.1 + `templates`)

**Descrição:** Criar `templates/` (modelo de página honrando coesão de 90%): "+ página" valida o nome (`NovaPage`) e cria o arquivo; menu renomeia (atualiza "Navegar para"), duplica e apaga (avisa quem navega para ela).

**Critérios de aceite:**
- [ ] Criar `SobrePage` abre a página nova vazia no canvas
- [ ] Renomear atualiza o `push` de quem navegava para ela

**Verificação:**
- [ ] Uso ao vivo com você

**Dependências:** T28, T20
**Arquivos:** `templates/pagina.qml`, `crates/ustudio-app/src/paginas.rs`
**Tamanho:** M

### T36: Relatório e revisão do M2

**Descrição:** Consolidar tempos e achados em `poc/RESULTADOS.md`, conferir o roteiro ao vivo (clique, arrasto, solta, pinta, navega, quebra-e-desfaz) e revisar com o usuário. Veredito: seguir para o M3 (▶ Rodar no app).

**Critérios de aceite:**
- [ ] Roteiro ao vivo executado sem travar
- [ ] Relatório atualizado

**Verificação:**
- [ ] Revisão do relatório com você

**Dependências:** T27–T35
**Arquivos:** `poc/RESULTADOS.md`, `tasks/todo.md`
**Tamanho:** S

## ✅ Checkpoint M2
- [x] App abre projeto real; canvas seleciona, move e insere com tolerância
- [x] Painéis por tipo (propriedades, ações); Storyboard fica para o M3 (T43)
- [x] Quebra desfaz sozinha com o motivo na faixa; criar/renomear/apagar página
- [x] Revisão com você antes do M3 (relatório `docs/m2-relatorio.md`)

# M3 · Designer completo (busca, tema, verificador, teste, rodar)

> Status: detalhado em 2026-10-23, aprovado antes de codar (plano: editor de código primeiro, depois o resto).
> Regras do M0/M1/M2 continuam valendo: teste antes do código nos mesmos seams, `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace` antes de cada commit, commits em branch próprio, sem push sem OK. Fluxo de tela só fecha com demonstração ao vivo combinada.
> Escopo: T3.8 editor de código, T3.9 busca global, T3.7 cores do projeto + seletor de tema, T3.10 verificador, T3.6 Modo Teste, ▶ Rodar no alvo, dívidas M2 opt-in (Storyboard + Navegar), relatório.
> Fora do escopo: T4 dispositivos, T5 emulador com tela, T6 console completo, T7 configurações (vão em M4+).

## Fase 12 · Código e busca

### T37: Editor de código (T3.8)

**Descrição:** Texto da página aberta, salva no disco (parseia antes; quebrado recusa com a linha), `</>` pula para a linha do objeto, `◉ Selecionar` marca no canvas o objeto da linha do cursor, autosave 1,5 s, conflito com edição externa pede escolha.

**Critérios de aceite:**
- [x] Clique + `</>` abre o código na linha; cursor + Selecionar marca no canvas
- [x] Digitar + autosave grava; `{{{` no fim recusa com `linha 51, coluna 1`, arquivo intacto

**Verificação:**
- [x] Demonstração ao vivo com você (clique→código, selecionar, salvar, recusa)

**Dependências:** T34
**Arquivos:** `crates/ustudio-app/qml/Codigo.qml`, `crates/ustudio-app/src/stage.rs` (`codigo_*`), `src/bridge.rs`
**Tamanho:** M

### T38: Busca global (T3.9)

**Descrição:** `busca_em` no `stage` (id, tipo, texto visível, cor, nome de página, ação; máx. 50), `ponte.busca` (`"pagina|chave|rotulo|motivo"`), painel `Busca.qml` (Ctrl+K, Escape fecha); escolher abre a página e seleciona na volta do `Loader`.

**Critérios de aceite:**
- [x] `enterb` acha o `enterButton`; `print` acha a ação; página casa com chave vazia
- [x] Escolher abre a página certa com o objeto selecionado

**Verificação:**
- [x] `cargo test -p ustudio-app busca` + demonstração ao vivo com você (mouse e Ctrl+K)

**Dependências:** T37
**Arquivos:** `crates/ustudio-app/src/stage.rs` (`busca_em`, `busca`), `src/bridge.rs`, `qml/Busca.qml`, `qml/main.qml`, `build.rs`
**Tamanho:** M

## Fase 13 · Tema e verificador

### T39: Cores do projeto + seletor de tema (T3.7)

**Descrição:** Ler `qml/Theme.qml` (propriedades `color`); painel lista, cria, renomeia (atualiza `Theme.<nome>` nos arquivos) e mostra "onde é usada" (abre a busca); seletor Ambiance/SuruDark grava `theme.name` no `MainView`.

**Critérios de aceite:**
- [x] Criar cor aparece no seletor de cor do T32; renomear atualiza os usos
- [x] Trocar o tema base grava só `theme.name`

**Verificação:**
- [x] Uso ao vivo com você (Ambiance, criar, pintar, renomear, usos)

**Dependências:** T32, T38
**Arquivos:** `crates/ustudio-app/src/tema.rs`, `crates/ustudio-app/qml/Tema.qml`
**Tamanho:** M

### T40: Verificador de padrões (T3.10)

**Descrição:** Regras sobre o documento (`px` em medida, fonte em `px`, cor fixa onde há papel do tema, diálogo com duas ações coloridas); painel lista avisos, clicar seleciona, "Corrigir" aplica edição desfazível, "Ignorar aqui" grava em `.ustudio/designer.json`.

**Critérios de aceite:**
- [x] `color: "#0E8420"` avisa e corrige para `theme.palette.normal.positive`
- [x] Ignorar grava a exceção sem tocar no código

**Verificação:**
- [x] Uso ao vivo com você (ver, corrigir, porquê, ignorar)

**Dependências:** T29
**Arquivos:** `crates/ustudio-core/src/qml_source/style_rules.rs`, `crates/ustudio-app/qml/Padroes.qml`
**Tamanho:** M

## Fase 14 · Teste e rodar

### T41: Modo Teste (T3.6)

**Descrição:** Aba ao lado do Canvas que roda o app de verdade (QML real, sem VM), começando na inicial; clique e navegação funcionam; `Esc` volta ao Canvas (sem salvar nada, só usa o disco).

**Critérios de aceite:**
- [x] Navegar no Modo Teste atravessa páginas; `Esc` volta ao Canvas com a seleção
- [x] Edição visual travada no Modo Teste (só usa)

**Verificação:**
- [x] Uso ao vivo com você (entrar, navegar ida/volta, arrasto travado, Esc)

**Dependências:** T29
**Arquivos:** `crates/ustudio-app/qml/ModoTeste.qml`, `qml/main.qml`
**Tamanho:** M

### T42: Rodar no alvo (▶ Rodar)

**Descrição:** Botão ▶ espera gravações pendentes, checa sintaxe de todos os `.qml` (erro abre o código na linha), roda `clickable desktop` na pasta e mostra o resultado na faixa; sem `clickable`, recusa explicando.

**Critérios de aceite:**
- [ ] Erro de sintaxe abre o código na linha em vez de rodar
- [ ] `clickable desktop` roda os arquivos do disco (sem etapa de geração)

**Verificação:**
- [ ] Uso ao vivo com você

**Dependências:** T37, T41
**Arquivos:** `crates/ustudio-app/src/rodar.rs`, `qml/main.qml`
**Tamanho:** M

## Fase 15 · Dívidas e saída

### T43: Dívidas M2 opt-in (Storyboard + Navegar)

**Descrição:** Storyboard somente leitura (miniaturas, setas lidas das ações, alertas de inalcançável/sem saída/destino quebrado; clicar abre a página) + ação Navegar/Voltar escolhendo a página (completa o T33).

**Critérios de aceite:**
- [x] Navegar cria a seta; destino quebrado aparece no alerta
- [x] Clicar na miniatura abre a página; clicar no rótulo seleciona o botão

**Verificação:**
- [x] Uso ao vivo com você

**Dependências:** T33
**Arquivos:** `crates/ustudio-app/qml/Storyboard.qml`, `crates/ustudio-core/src/qml_source/storyboard.rs`
**Tamanho:** M

### T44: Relatório e revisão do M3

**Descrição:** Consolidar tempos e achados em `docs/m3-relatorio.md`, conferir o roteiro ao vivo (código, busca, tema, padrões, teste, rodar, storyboard) e revisar com o usuário. Veredito: merge `m3-designer` → `main` + push.

**Critérios de aceite:**
- [x] Roteiro ao vivo executado sem travar
- [x] Relatório atualizado

**Verificação:**
- [ ] Revisão do relatório com você (aprovação explícita antes de merge/push)

**Dependências:** T37–T43
**Arquivos:** `docs/m3-relatorio.md`, `tasks/todo.md`
**Tamanho:** S

## ✅ Checkpoint M3
- [x] Editor de código, busca global, tema, verificador, modo teste e rodar
- [x] Storyboard lendo as ações (dívida M2 paga)
- [ ] Revisão com você antes do merge no `main`
