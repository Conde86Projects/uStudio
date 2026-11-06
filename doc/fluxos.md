# Fluxogramas do uStudio

> Os diagramas usam [Mermaid](https://mermaid.js.org/), que GitHub, GitLab, VS Code e Obsidian renderizam direto.
> Ids de tela (`T1`, `T3.4`…) são os de [telas.md](telas.md). Ids de módulo são os do [README.md](README.md#mapa-de-módulos).
> Ideia central: **o código QML no disco é a fonte da verdade**. Todo fluxo do Designer termina numa edição do seu arquivo.

## Índice

1. [Mapa de navegação entre telas](#1-mapa-de-navegação-entre-telas)
2. [▶ Rodar: do Designer ao emulador](#2--rodar-do-designer-ao-emulador)
3. [Trocar a cor de um botão → linha do código muda](#3-trocar-a-cor-de-um-botão--linha-do-código-muda)
4. [Arrastar um botão → bloco inserido no código](#4-arrastar-um-botão--bloco-inserido-no-código)
5. [Editei no VS Code → o canvas atualiza](#5-editei-no-vs-code--o-canvas-atualiza)
6. [Abrir um projeto: do disco ao canvas](#6-abrir-um-projeto-do-disco-ao-canvas)
7. [Clique no canvas → id → linha do código](#7-clique-no-canvas--id--linha-do-código)
8. [Renomear um id com segurança](#8-renomear-um-id-com-segurança)
9. [Erro no log → objeto no Designer](#9-erro-no-log--objeto-no-designer)
10. [Ciclo de vida do dispositivo](#10-ciclo-de-vida-do-dispositivo)
11. [Jornada: do zero ao app no emulador](#11-jornada-do-zero-ao-app-no-emulador)
12. [Módulos e quem chama quem](#12-módulos-e-quem-chama-quem)
13. [Painel de Propriedades: da seleção à linha gravada](#13-painel-de-propriedades-da-seleção-à-linha-gravada)

---

## 1. Mapa de navegação entre telas

```mermaid
flowchart LR
    START([Abrir o uStudio]) --> CHK{Primeira execução<br/>ou algo faltando?}
    CHK -- sim --> T0[T0 Verificação<br/>do ambiente]
    CHK -- não --> T1
    T0 -- Continuar --> T1[T1 Início]

    T1 -- "+ Novo projeto" --> T2[[T2 Novo projeto]]
    T1 -- "modelo (App vazio, Login, Lista, Abas)" --> T2
    T1 -- "cartão / Abrir…" --> T3
    T1 -- "Verificar ambiente" --> T0
    T2 -- Criar --> T3
    T2 -- Cancelar --> T1

    subgraph T3 [T3 Designer]
        direction TB
        P31[T3.1 Páginas] --> CV
        P32[T3.2 Árvore] -- "clique / botão direito" --> P34
        P33[T3.3 Paleta] -- arrastar --> CV
        CV[T3.6 Canvas] -- clique --> P34[T3.4 Propriedades]
        P34 --> P35[T3.5 Funções]
        P35 -- "Navegar para" --> SB[T3.6 Storyboard]
        SB -- clicar miniatura --> CV
        CV <--> MT[T3.6 Modo Teste]
        P34 -- "</>" --> P38[T3.8 Código real]
        P38 -- "clicar objeto" --> CV
        P38 -- "digitar e salvar" --> CV
        P39[T3.9 Busca Ctrl+K] --> CV
        P310[T3.10 Padrões] -- clicar aviso --> CV
        P37[T3.7 Tema] --> CV
    end

    T3 -- "▶ Rodar" --> RUN{{fluxo 2}}
    RUN --> T5

    T4[T4 Dispositivos] -- "+ Criar" --> T41[[T4.1 Criar dispositivo]]
    T41 -- Concluir --> T4
    T4 -- "▶ Ligar / ⤢ Ver" --> T5[T5 Emulador]

    T6[(T6 Console<br/>Ctrl+J)] -. presente em .- T3
    T6 -. presente em .- T4
    T6 -. presente em .- T5
    T6 -- "clicar arquivo:linha no log" --> P38

    SIDE{{Barra lateral}} --> T1 & T3 & T4 & T7[T7 Configurações]
    T7 -- "Verificar ambiente" --> T0
```

---

## 2. ▶ Rodar: do Designer ao emulador

**Não há etapa de geração.** O que roda é exatamente o que está nos seus arquivos.

```mermaid
sequenceDiagram
    autonumber
    actor Dev
    participant UI as Designer (QML)
    participant Core as ustudio-core (Rust)
    participant CB as clickable (Docker)
    participant VM as dispositivo fp5 (QEMU)

    Dev->>UI: ▶ Rodar (dispositivo: fp5)
    UI->>Core: run(pasta do projeto, "fp5")
    Core->>Core: esperar gravações pendentes do editor de código (T3.8)
    Core->>Core: checar sintaxe de todos os .qml
    alt erro de sintaxe
        Core-->>UI: arquivo:linha do erro
        UI-->>Dev: abre T3.8 na linha
    end
    Core->>CB: clickable build --arch all (na pasta do projeto)
    CB-->>Core: meuapp.seunome_1.0.0_all.click
    alt dispositivo desligado
        Core->>VM: iniciar QEMU (fluxo 10)
        VM-->>Core: Pronto (SSH responde)
    end
    Core->>VM: scp .click → /tmp
    Core->>VM: pkcon install-local --allow-untrusted
    Core->>VM: lomiri-app-launch meuapp.seunome
    Core->>VM: seguir logs do app
    VM-->>Core: linhas de log (contínuo)
    Core-->>UI: progresso + logs (sinais cxx-qt)
    UI-->>Dev: T5 mostra o app · T6 mostra comandos e logs
```

- **Um passo falhou → para tudo**, e o Console abre na linha com a saída completa.
- Rodar de novo com o app aberto fecha (`lomiri-app-stop`), reinstala e abre. A meta do M4 é ≤ 20 s com a VM ligada.

---

## 3. Trocar a cor de um botão → linha do código muda

O seu caso: o código está aberto, você clica no botão, escolhe a cor ao lado e pronto.

```mermaid
sequenceDiagram
    autonumber
    actor Dev
    participant CV as T3.6 Canvas
    participant PR as T3.4 Propriedades
    participant SRC as qml-source (Rust)
    participant FS as LoginPage.qml (disco)
    participant CODE as T3.8 Código

    Dev->>CV: clica no botão "Entrar"
    CV->>SRC: objectName "us:LoginPage.qml#7" → objeto enterButton
    SRC-->>PR: Button · id enterButton · color = "#E95420" (linha 15)
    Dev->>PR: escolhe "Positiva" no seletor de cor
    PR->>SRC: SetProperty(enterButton, color, theme.palette.normal.positive)
    SRC->>SRC: color existe → troca só os bytes do valor
    SRC->>FS: grava o patch (1 linha alterada; comentário preservado)
    SRC->>SRC: relê o arquivo (incremental) + atualiza a cópia instrumentada
    SRC-->>CV: recarrega só a LoginPage
    SRC-->>CODE: linha 15 atualizada e piscando
    Note over Dev,FS: Ctrl+Z aplica o patch inverso no disco
```

Se o `color:` não existia, a mesma operação **insere** a linha depois da última propriedade do objeto, com a indentação dos irmãos. Se o valor atual for uma expressão (`pressed ? … : …`), o painel pergunta antes de substituir.

---

## 4. Arrastar um botão → bloco inserido no código

```mermaid
flowchart TD
    A[Dev arrasta Button da paleta T3.3] --> B[Canvas mostra a linha de inserção<br/>enquanto o mouse se move]
    B --> C{Sobre o quê o mouse está?}
    C -- "Column / Row / Grid / ListView" --> D[pai = contêiner<br/>índice = posição entre os irmãos]
    C -- "Item ou Page sem layout" --> E[pai = Item<br/>índice = fim<br/>+ anchors relativos ao irmão mais próximo]
    C -- "componente que não aceita filhos" --> F[pai = contêiner dele<br/>índice = logo depois dele]
    D & E & F --> G[catalog/Button.toml → modelo de inserção<br/>id único: button1, button2…<br/>padrões do Suru já aplicados]
    G --> H{Componente existe na<br/>versão do UT do projeto?}
    H -- não --> X[Recusa: mostra a versão mínima]
    H -- sim --> I[qml-source: InsertObject pai, índice, bloco]
    I --> J[Indenta o bloco igual aos irmãos<br/>e insere no texto do arquivo]
    J --> K[Grava no disco → relê → recarrega o canvas]
    K --> L[Novo botão selecionado em T3.4<br/>pronto para renomear o id]
```

Resultado no seu arquivo, dentro da Column onde você soltou:

```diff
         TextField {
             id: emailField
             width: parent.width
             placeholderText: i18n.tr("E-mail")
         }
+
+        Button {
+            id: button1
+            text: i18n.tr("Botão")
+        }

         Button {
             id: enterButton
```

---

## 5. Editei no VS Code → o canvas atualiza

```mermaid
sequenceDiagram
    actor Dev
    participant EXT as VS Code / outro editor
    participant FS as pasta do projeto
    participant W as observador (notify)
    participant SRC as qml-source
    participant CV as Canvas

    Dev->>EXT: muda text: "Entrar" → "Acessar" e salva
    EXT->>FS: grava LoginPage.qml
    FS-->>W: evento de mudança
    W->>SRC: reler LoginPage.qml
    alt sintaxe ok
        SRC->>SRC: novo Documento QML<br/>mantém a seleção pelo id (ou pelo caminho)
        SRC-->>CV: recarrega a página (≤ 1 s)
        SRC-->>Dev: aviso "LoginPage.qml mudou fora do Designer:<br/>histórico de desfazer deste arquivo zerado"
    else erro de sintaxe
        SRC-->>CV: mantém a última versão boa<br/>+ faixa "Erro em LoginPage.qml:14"
        Note over CV: edições visuais neste arquivo<br/>ficam travadas até corrigir
    end
```

---

## 6. Abrir um projeto: do disco ao canvas

```mermaid
flowchart TD
    A[/Pasta escolhida em T1/] --> B{Tem clickable.yaml?}
    B -- não --> B2[Modo pasta de QML:<br/>Designer funciona, sem ▶ Rodar]
    B -- sim --> C[Ler manifest.json.in → framework → versão do UT<br/>imports → Lomiri.Components ou Ubuntu.Components]
    B2 --> D
    C --> D[Listar qml/**/*.qml]
    D --> E[tree-sitter: Documento QML de cada arquivo<br/>objetos, ids, propriedades, handlers, trechos]
    E --> F[Descobrir páginas: arquivos cuja raiz é Page<br/>e página inicial: o que o Main.qml empilha]
    F --> G[Setas do storyboard: pageStack.push/pop nos handlers]
    E --> H[Cópia instrumentada em pasta temporária<br/>objectName: us:arquivo#n em cada objeto]
    H --> I[Canvas: Loader com o Lomiri real]
    I --> J{Algum tipo não carregou?<br/>ex.: plugin C++ do app}
    J -- sim --> K[Caixa cinza com o nome do tipo<br/>o código continua editável]
    J -- não --> L[Página pronta para editar]
    E --> M[Verificador de padrões → T3.10]
    A --> N[.ustudio/designer.json existe?<br/>posições do storyboard, perfil, dispositivo]
```

---

## 7. Clique no canvas → id → linha do código

```mermaid
sequenceDiagram
    actor Dev
    participant Sel as Camada de seleção (QML)
    participant Pg as Página real (cópia instrumentada)
    participant SRC as qml-source
    participant Prop as T3.4 Propriedades
    participant Code as T3.8 Código

    Dev->>Sel: clique em (x, y)
    Note over Sel,Pg: a camada fica por cima e o clique<br/>não chega no Button de verdade
    Sel->>Pg: childAt / mapToItem → item mais interno com objectName "us:…"
    Pg-->>Sel: "us:LoginPage.qml#7"
    Sel->>SRC: objeto 7 de LoginPage.qml
    SRC-->>Prop: enterButton · Button · linha 12
    Dev->>Prop: clicar </>
    Prop->>Code: abrir LoginPage.qml na linha 12, destacada
```

A instrumentação (`objectName: "us:…"`) existe **só na cópia temporária** que o canvas carrega. O seu arquivo nunca a recebe. Se o objeto já tem `objectName` próprio, o uStudio guarda o mapa de outra forma, sem sobrescrever o seu valor.

---

## 8. Renomear um id com segurança

```mermaid
flowchart TD
    A[Dev renomeia emailField → campoEmail] --> B{Nome válido em QML?<br/>começa com minúscula,<br/>sem espaço, não reservado}
    B -- não --> X[Recusa e mostra o motivo]
    B -- sim --> C{Já existe outro id igual<br/>no mesmo arquivo?}
    C -- sim --> X
    C -- não --> D[tree-sitter: todos os identificadores emailField<br/>no arquivo que se referem a este id]
    D --> E{Algum fica em lugar ambíguo?<br/>ex.: propriedade de outro objeto<br/>com o mesmo nome, string}
    E -- sim --> G[Lista os casos e pede confirmação<br/>um a um]
    E -- não --> H
    G -- confirmar --> H[Um único patch com todas as trocas<br/>desfazível com Ctrl+Z]
    H --> I[Grava → relê → canvas e código atualizados]
```

Em QML, um `id` só vale dentro do próprio arquivo, então a busca de referências nunca precisa olhar outros arquivos.

---

## 9. Erro no log → objeto no Designer

```mermaid
sequenceDiagram
    participant VM as App no dispositivo
    participant Core as ustudio-core
    participant Con as T6 Console · Logs
    participant Code as T3.8 Código
    participant Des as T3.6 Canvas + T3.4

    VM-->>Core: "qml/pages/LoginPage.qml:15: ReferenceError: Theme is not defined"
    Core->>Core: arquivo:linha → objeto que contém a linha 15 (enterButton)
    Core-->>Con: linha em vermelho com link "LoginPage.qml:15 · enterButton"
    Con->>Code: clique → abre o arquivo na linha 15
    Con->>Des: e seleciona enterButton no canvas
```

Como o app roda o **seu** arquivo, a linha do erro é a linha do seu código. Não existe mapeamento entre código gerado e projeto.

---

## 10. Ciclo de vida do dispositivo

```mermaid
stateDiagram-v2
    [*] --> SemImagem: criar dispositivo
    SemImagem --> Criado: imagem baixada + checksum ok<br/>+ overlay qcow2 criado
    Criado --> Ligando: start
    Desligado --> Ligando: start
    Ligando --> Pronto: QMP conectado<br/>+ SSH responde
    Ligando --> Erro: timeout (90 s) ou QEMU saiu
    Pronto --> Ocupado: install / launch
    Ocupado --> Pronto: terminou
    Pronto --> Desligando: stop (system_powerdown)
    Desligando --> Desligado: QEMU saiu
    Desligando --> Desligado: força após 20 s (quit)
    Pronto --> Pronto: salvar snapshot
    Desligado --> Ligando: restaurar snapshot
    Erro --> Desligado: limpar processo
    Desligado --> Criado: restaurar de fábrica<br/>(apaga overlay)
    Desligado --> [*]: apagar dispositivo
```

---

## 11. Jornada: do zero ao app no emulador

```mermaid
journey
    title Primeiro app no uStudio
    section Preparar
      Abrir o uStudio e passar no T0: 3: Dev
      Criar dispositivo Fairphone 5 (baixa imagem): 3: Dev
    section Desenhar
      Novo projeto 24.04 (ou abrir o meu projeto clickable): 5: Dev
      Arrastar TextField e Button para LoginPage: 5: Dev
      Trocar a cor do botão no painel: 5: Dev
      Criar HomePage e ligar Entrar → Home: 5: Dev
      Conferir setas no Storyboard e avisos em Padrões: 5: Dev
      Testar no Modo Teste: 5: Dev
    section Rodar
      Apertar ▶ Rodar: 5: Dev
      Ver o app abrir no emulador: 5: Dev
      Ler o log e corrigir um texto no código: 4: Dev
    section Continuar
      Abrir a pasta no VS Code e seguir à mão: 5: Dev
      Commitar com git diff limpo: 5: Dev
```

---

## 12. Módulos e quem chama quem

```mermaid
flowchart BT
    subgraph Core [ustudio-core · Rust]
        QS[qml-source]
        UT[ut-targets]
        CAT[catalog]
        SR[style-rules]
        TPL[templates]
        DP[device-profiles]
        IS[image-store]
        VMR[vm-runtime]
        GB[guest-bridge]
        BR[build-runner]
        CON[console]
    end
    CAT --> UT
    TPL --> UT
    SR --> QS & CAT
    VMR --> IS & DP
    GB --> VMR
    BR & GB & VMR --> CON

    CLI[ustudio CLI] --> QS & BR & GB & VMR & SR
    APP[ustudio-app · cxx-qt + QML Lomiri] --> QS & CAT & SR & TPL & DP & BR & GB & VMR & CON
```

A trilha A (Designer: `qml-source`, `catalog`, `style-rules`, `templates`) e a trilha B (Emulador: `image-store`, `vm-runtime`, `guest-bridge`) só se encontram no `app` e no ▶ Rodar. Por isso dá para desenvolver as duas em paralelo.

---

## 13. Painel de Propriedades: da seleção à linha gravada

Como o painel se monta para o objeto escolhido e o que acontece com cada tipo de mudança. A tela está em [telas.md T3.4](telas.md#t34-propriedades).

```mermaid
flowchart TD
    S([Clique no canvas, na Árvore ou na Busca]) --> ID[objeto: id · Tipo · linha]
    ID --> CAT{Tipo no catálogo?}
    CAT -- sim --> SEC[Seções do tipo<br/>Estilo do tema · Texto · Botão · Entrada · Layout]
    CAT -- não --> AV[Só Avançado<br/>+ propriedade]
    SEC --> COM[+ seções de todo objeto<br/>Visibilidade · Margens · Posição no pai]
    AV --> COM
    COM --> LER[Lê cada propriedade no arquivo]
    LER --> V{Como está escrita?}
    V -- não existe --> PAD[Mostra o padrão em cinza]
    V -- valor fixo --> ED[Controle editável · ●]
    V -- expressão --> EX["{} somente leitura<br/>Editar no código / Substituir"]

    PAD --> M{Você mudou}
    ED --> M
    EX -- Substituir por valor fixo --> M
    M -- digitou --> ESP[espera 1 s, Enter ou troca de seleção]
    M -- interruptor, lista, botão --> JA[na hora]
    M -- ↺ padrão --> APAGA[RemoveProperty: apaga a linha]
    ESP --> GRAVA
    JA --> GRAVA{A linha existe?}
    GRAVA -- sim --> TROCA[SetProperty: troca só o valor]
    GRAVA -- não --> INS[SetProperty: insere a linha<br/>com a indentação dos irmãos]

    TROCA --> DISCO[(seu .qml no disco)]
    INS --> DISCO
    APAGA --> DISCO
    DISCO --> REC[Canvas recarrega a página<br/>Código pisca a linha]
    DISCO --> UNDO[Desfazer: mesma propriedade seguida = 1 passo]
    DISCO --> VER[Verificador revisa a linha → ⚠ no painel e em T3.10]
```

- **Nada de prévia separada:** o que o painel mostra é lido do arquivo e o que ele grava é a linha do arquivo. Editar no VS Code atualiza o painel do mesmo jeito ([fluxo 5](#5-editei-no-vs-code--o-canvas-atualiza)).
- **Expressão nunca é sobrescrita sem pedido:** "Substituir por valor fixo" é uma escolha explícita.
- **Margens dentro de Column/Row** gravam no `padding` do contêiner (o objeto não tem âncoras ali); o painel diz isso ao lado do controle.
