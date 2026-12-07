# Variável do app (compartilhada entre páginas)

> Estado: **implementado** em `d26cdee` (núcleo), `ee8a87a` (escrita), `af30cfe` (QML) e o commit de doc. Desvio do plano: o painel da seta lista as do app na mesma linha "Quando" (`app · x`), não em duas.

## Objetivo

Hoje a variável do Mapa é `property bool logado: false` na raiz de **uma** página, e a condição
na seta só lê variável da própria página (`tasks/condicao-na-seta.md`, limite escrito nas notas
da 0.5.1). Login precisa do contrário: a página de entrada **grava** `logado` e outra página
(ou a seta de outra página) **lê**.

Solução: um singleton QML do app, `AppVars.qml`, com uma `property` por variável. Regra que não
muda: o projeto é o código. A variável é uma linha de QML legível; o Mapa calcula tudo do código.

## O que foi medido antes de planejar

Teste em `qmlscene` (Qt 5.15 do computador), singleton `AppVars` com `qmldir` na raiz:

| Arquivo que usa | Resultado |
|---|---|
| na mesma pasta do `qmldir`, sem import | `AppVars` é objeto (funciona) |
| na mesma pasta, com `import "."` | funciona, grava e lê o mesmo objeto |
| em `pages/`, com `import ".."` | funciona, é a mesma instância |

Ressalva honesta: o Qt do **UT 20.04** é mais velho que 5.15; a regra antiga do Qt 5 pedia
`import "."` até na pasta do `qmldir`. Plano: **sempre escrever o import** (`"."`, `".."`,
`"../.."`), que funciona nos dois. Conferir no emulador do UT 20.04 na fase de QML.

## Onde grava e como cada parte enxerga

**Já existe o molde: o `Theme.qml`** (`stage/tema.rs`, `garantir_tema_singleton`). Cria o
singleton, registra em `qmldir` (`singleton Theme 1.0 Theme.qml`) e, ao usar `Theme.x` numa
página de subpasta, põe `import ".."` no mesmo passo do Desfazer (`stage.rs:2203`). A variável do
app copia isso, com os mesmos arquivos:

- `<pasta dos QML>/AppVars.qml` (a mesma pasta de `Theme.qml`: `estado.origem`, que já serve a
  apps cuja pasta não é `qml/`):

  ```qml
  pragma Singleton
  import QtQuick 2.12

  QtObject {
      property bool logado: false
      property int tentativas: 0
  }
  ```

  `QtQuick 2.12` (as páginas e o `Main.qml` do projeto usam 2.12). Atenção: o esqueleto do
  `Theme.qml` hoje diz `import QtQuick 2.15`; num UT 20.04 isso pode não carregar. Corrigir para
  2.12 no mesmo commit do núcleo (uma linha, com teste).
- `<pasta dos QML>/qmldir`: uma linha `singleton AppVars 1.0 AppVars.qml`, acrescentada ao que já
  existe (nunca reescreve).
- **Canvas / staging:** `espelhar_dir` já copia `qmldir` e `.qml`; `AppVars.qml` entra no hash
  dos fontes (`hash_fontes`) e é instrumentado como qualquer `.qml` (o `Theme.qml` prova que um
  `QtObject` singleton passa). Cada versão do staging (`v<N>/`) é uma URL nova, então o canvas
  recria o singleton a cada edição: o valor volta ao inicial. Isso é o certo (o canvas mostra o
  estado inicial). O `Host.qml` **não muda**: cada página importa o singleton sozinha.
- **Empacotamento clickable (`builder: pure`):** copia a pasta inteira, `qmldir` incluso. O app
  `udecibel` do corpus já entrega singletons por `qmldir` (`qml/theme/qmldir`, `import "../theme"`).
  A conferir de fato: abrir o `.click` gerado e ver `AppVars.qml` e `qmldir` lá dentro, e rodar no
  emulador (fase de QML).
- **Rodar no emulador** (`rodar.rs:411`) copia a árvore com `qmldir`: sem mudança.

Limite a escrever na doc: o valor **não persiste** entre execuções do app (um login real guarda o
estado em `Settings`/LocalStorage). Aqui a variável serve para a navegação e a lógica de
sessão. Persistir é outro recurso.

## Como a página importa e usa

- A página usa `AppVars.logado` (com o prefixo, sempre; nada de nome solto: o código mostra de
  onde vem e a colisão com variável da página some).
- Import: o mesmo cálculo de `stage.rs:2203` (nº de pastas entre a página e a pasta dos QML),
  extraído para uma função e **também para o caso 0** (página na raiz dos QML: `import "."`;
  hoje o `Theme` pula esse caso, lacuna que fica registrada, sem mexer agora).
- Pasta de cada página, conferida nos apps do corpus: `udecibel` (`qml/pages/` →
  `import "../theme"`, e `Main.qml` → `import "theme"`), apps sem subpasta (`Main.qml` na raiz),
  apps com a entrada fora de `qml/` (`lomiri-clock-app.qml`). O número de `..` sai da posição
  real do arquivo, não de `pages/` fixo; teste com página em `qml/`, `qml/pages/` e
  `qml/pages/sub/`.
- A linha entra **no mesmo passo do Desfazer** da edição que usa a variável (como o `Theme`).

## Como aparece no Mapa

- Linha nova no protocolo do `mapa_em` (`stage.rs:3250` emite `var|pagina|nome|tipo|padrao`):
  `varapp|nome|tipo|padrao`, lida de `AppVars.qml` com o mesmo `doc.declaracoes` filtrado em
  bool/int/real/string.
- No `Storyboard.qml`: uma faixa **"Variáveis do app"** no topo do Mapa (fora de qualquer
  página), com o mesmo **+** (`nova variável`, mesma caixa de nome e tipo que `menuNovo`/`formAberto`
  usam hoje) e os mesmos chips `nome · Sim/Não` com ×. A caixa usa um destino especial no lugar
  do nome da página (`"@app"`), então `criar_variavel` e `remover_variavel` da ponte atendem os
  dois casos sem invokable novo.
- **Alça sobre chip:** soltar a alça de um Interruptor/botão num chip do app liga como já faz
  com o chip da página (`ligar_variavel_em`), mas a variável do app vale para peça de **qualquer**
  página (hoje a regra é "a página desta peça não tem a variável"). O código gerado leva o
  prefixo: `AppVars.logado = !AppVars.logado`, `checked: AppVars.logado` e
  `onCheckedChanged: AppVars.logado = checked`.
- **Condição na seta:** `variaveisBool(pagina)` do QML passa a listar também as bool do app, e o
  painel mostra duas linhas: as da página e, separadas, `app · logado`. O gesto manda o nome
  completo (`AppVars.logado`). Rótulo da seta: `se logado (app)` / `se não logado (app)`.
  Mudanças no núcleo: `se_da_linha`/`Condicao::de_texto` aceitam `AppVars.nome` além de
  identificador simples; `exigir_variavel` (`rotas.rs:362`) procura primeiro na página e, com o
  prefixo, em `AppVars.qml`.

## Projeto que já tem singleton ou `qmldir`

Regra: **nunca sobrescrever, nunca quebrar**; na dúvida, recusar com mensagem e não tocar nada.

| Situação | O que o uStudio faz |
|---|---|
| Sem `qmldir`, sem `AppVars.qml` | cria os dois (o `qmldir` só com a linha do singleton) |
| `qmldir` existe, sem `AppVars` | acrescenta uma linha no fim (garante a quebra de linha); o resto do arquivo fica byte a byte |
| `qmldir` com `plugin`, `typeinfo` ou `module` de outro nome (é módulo de verdade, não pasta de importar) | **recusa**: "esta pasta é um módulo QML: o uStudio não mexe no qmldir dela" |
| `qmldir` já tem `AppVars` (singleton, mesmo arquivo) e o arquivo só tem `property` bool/int/real/string com valor literal | **adota** (como o `Theme.qml` adota o que existe) |
| `qmldir` tem `AppVars` apontando para outro arquivo, ou não singleton | **recusa** com o nome do arquivo e a linha |
| `AppVars.qml` existe sem entrada no `qmldir` | **recusa**: "AppVars.qml já existe e não é do uStudio" |
| `AppVars.qml` tem função, binding, `Component.onCompleted` ou propriedade de outro tipo | **recusa** de escrever; a faixa mostra só o que lê, sem o +/× (só leitura) |
| Projeto tem singleton próprio com outro nome (`Settings`, `Globals`…) | não toca e não lista. Adotar singleton alheio na faixa fica para depois |

## Recusas (cada uma com mensagem que diz o arquivo e a linha)

- **Renomear:** **não existe** renomear variável hoje, nem da página (já anotado na 0.5.1), então
  não há o que recusar agora. Se vier, é como o `tema_renomear` (`tema.rs:128`: troca em duas
  fases com fronteira de palavra) e **recusa enquanto algum `.qml` usar** `AppVars.nome`. Proposta:
  **fora desta versão**.
- **Remover em uso:** `remover_variavel_em` (`variaveis.rs:159`) já recusa quando a página ainda
  usa o nome e quando a declaração ocupa mais de uma linha. Para a do app, a mesma busca roda em
  **todos** os `.qml` do projeto atrás de `AppVars.nome` (palavra inteira) e diz
  `arquivo:linha` do primeiro uso. Inclui as condições das setas (o commit 2 da condição já
  recusa o × de chip usado por `if`; a regra é a mesma).
- **Nome que colide:** `criar_variavel_em` (`variaveis.rs:57`) já recusa nome que a raiz tem, que
  outra `property` tem ou que é `id`. Novo: (a) nome de variável do app igual ao de **qualquer**
  variável de página do projeto é recusado ("`logado` já é variável de LoginPage.qml");
  (b) criar variável de página com nome igual a uma do app também. Mesmo teste de identificador
  (`nome_de_variavel_valido`, `RESERVADAS`); como o uso leva `AppVars.`, o QML não confunde, mas o
  Mapa e o painel ficariam ambíguos. Página escrita à mão com o mesmo nome continua válida (só
  não recebe o aviso).
- **Tipo errado na condição:** só `bool` (mesma mensagem de hoje: "`x` é int: a condição só
  aceita bool").

## Reaproveitado (nada disso se reescreve)

- `variaveis.rs`: `TIPOS`, `RESERVADAS`, `DA_RAIZ`, `inicial`, `nome_de_variavel_valido`,
  `criar_variavel_em` (vira `criar_variavel_no_arquivo(caminho, ...)`, a página chama com o arquivo
  dela e o app com `AppVars.qml`), `remover_variavel_em` (a busca de uso vira função com a lista de
  arquivos), `codigo_da_variavel`, `ligar_variavel_em`.
- `tema.rs`: `garantir_tema_singleton` (esqueleto, `pragma Singleton`, linha no `qmldir`) vira
  genérica por nome; `Theme` passa a chamá-la com `Theme` (comportamento igual, testes atuais
  provam).
- `stage.rs`: o cálculo do `import ".."` (`:2203`), `mapa_em` (`:3250`), `espelhar_dir`,
  `hash_fontes`.
- `storyboard.rs` / `navegacao.rs`: `Condicao`, `se_da_linha`, `ramos_do_handler`.
- `rotas.rs`: `exigir_variavel`, `editar_condicao`, `editar_condicao_acao` e os gestos do painel.
- `Storyboard.qml`: `menuNovo`/caixa de nova variável, chips com ×, `variaveisBool`, painel da
  seta; `sessao.rs`: `cortar_mescla` (um passo do Desfazer por gesto).

## Desfazer byte a byte

Tudo no `AppVars.qml` passa por `registrar`/`aplicar_e_gravar`, como a variável de página:

- criar variável: 1 passo; remover: 1 passo; usar numa página (código + `import`): 1 passo.
- **A criação do arquivo e a linha do `qmldir` não entram no Desfazer** (como o `Theme.qml` hoje):
  são idempotentes e inofensivas; `AppVars.qml` volta ao esqueleto vazio, nunca some. Escrever isso
  na doc. Alternativa mais pesada (Desfazer apaga o arquivo que criou) fica de fora, a menos que
  você peça.
- O `qmldir` nunca é reescrito: só ganha uma linha no fim, uma vez.

## O que o teste automático cobre

Rust (`stage/tests.rs`, uma suíte por vez):

1. Projeto sem `qmldir`: cria `AppVars.qml` e `qmldir`; cria bool/int/real/string.
2. Projeto com `qmldir` de outro app: preserva byte a byte, acrescenta uma linha; fim sem quebra de linha.
3. Recusas sem tocar nada (bytes iguais antes e depois): módulo com `plugin`, `AppVars` apontando
   para outro arquivo, `AppVars.qml` sem registro, `AppVars.qml` com função.
4. Adoção de `AppVars.qml` já no formato do uStudio.
5. Nome: colide com variável de página (nos dois sentidos), reservada, com `id`.
6. Remover: recusa em uso na página A, em B, no `Main.qml`, numa condição de seta (mensagem com
   `arquivo:linha`); remove e **Desfazer devolve os bytes**; Refazer.
7. Usar: `ligar_variavel_em` de página B com variável do app grava o prefixo e o `import` certo para
   página em `qml/`, `qml/pages/`, `qml/pages/sub/`; um passo só; segundo uso não repete o import.
8. Condição: `if (AppVars.logado)` lido pelo `mapa_em` (linha `varapp` e seta com condição); gesto
   `se` escreve o formato único; `exigir_variavel` recusa `int`; `else if` e `&&` continuam
   "escrito à mão".
9. Staging: o canvas monta uma página que lê `AppVars.x` (espelho com `qmldir`, hash estável).
10. `Theme.qml` continua igual byte a byte depois da generalização (testes atuais) e com
    `QtQuick 2.12`.

QML (`testar-story.sh`): faixa "Variáveis do app" com chips; o + cria (chama `criar_variavel` com
`@app`); × remove; condição do painel lista as do app separadas; rótulo "se logado (app)";
mensagem de recusa vem do Rust; alça solta no chip do app chama `ligar_variavel`.

Manual (janela real e emulador UT 20.04): o `.click` contém os dois arquivos; páginas em
subpastas importam e leem o mesmo valor; faixa com muitas variáveis; zoom/rolagem do Mapa.

## Commits (depois da aprovação)

1. **Núcleo:** `AppVars.qml` + `qmldir` (garantir genérico a partir do `Theme`, tabela de
   situações acima, esqueleto 2.12), colisão de nomes, busca de uso em todos os `.qml`, leitura
   (`varapp`, condição com `AppVars.`). Sem QML.
2. **Escrita:** criar/remover/ligar com prefixo e `import` no mesmo passo; gestos da condição com
   variável do app; Desfazer byte a byte testado.
3. **QML:** faixa "Variáveis do app", alça no chip, painel da seta, rótulo, en.toml, testes QML.
4. **Doc:** `doc/telas.md`, `doc/propriedades.md`, `doc/limitacoes.md` (não persiste), notas da
   versão. Cada commit com `cargo check`, clippy, testes do workspace e QML.

## Decisões que preciso de você

1. **Nome do singleton:** `AppVars` (proposta; não colide com o `App` do `Host`, e o prefixo
   diz "do app"). Alternativas: `AppState`, `Globais`.
2. **Mesma pasta do `Theme.qml`** (proposta, coerente com o que existe) ou subpasta própria
   (`qml/app/`, como o `theme/` do `udecibel`). Subpasta isola, mas muda o cálculo do import.
3. **Renomear fica fora** desta versão (não existe hoje para variável nenhuma).
4. **Não persiste entre execuções:** aceito como limite escrito na doc?
