# Tarefas: uStudio · M0 (provas de conceito)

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
- [ ] `cargo test --workspace`, clippy e fmt limpos
- [ ] Cobertura do parser no corpus registrada; decisão seguir/plano B tomada
- [ ] Revisão rápida com você antes de ligar a trilha C ao canvas (T8)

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
- [ ] Revisão com você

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
com você, testes manuais + Checkpoint B, e os ⚠ do Mormacil (raios e
número-herói exigem tela; formato de tema respondido).

## ✅ Checkpoint final do M0
- [ ] Todos os checkpoints anteriores marcados
- [ ] Você aprovou os vereditos
- [ ] Próximo passo: detalhar o M1 (motor de edição completo + CLI `ustudio edit`) em `tasks/todo.md`
