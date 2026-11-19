# Condição na seta do mapa

> Estado: **plano, nada implementado** (2026-11-18). Candidato a 0.4.2 ou 0.5.0, depois da
> aprovação do classic na Store e do 0.4.1 (correções).

## Objetivo

Hoje o botão navega sempre: `onClicked: pageStack.push(Qt.resolvedUrl("Home.qml"))`.
Quem faz uma tela de login precisa de "**se** `logado`, vai para a Home; **senão**, para o
Erro". O iniciante deve fazer isso **no mapa**, sem escrever `if`, e ver o QML que nasce.

Regra que não muda: o projeto é o código. A condição é uma linha de verdade no `.qml`,
desfeita pelo Desfazer; a seta continua **calculada do código**, nada guardado à parte.

## Como fica para quem usa

1. O botão já está ligado a uma página pela alça (como hoje).
2. **Clicar na seta** abre um painel pequeno com três linhas:
   - **Quando**: lista das variáveis `bool` da página do botão (as mesmas chips do nó) e
     "sempre" (padrão, sem condição).
   - **For**: verdadeiro ou falso.
   - **Senão ir para**: opcional, lista das páginas (ou "nada").
3. A seta passa a mostrar o rótulo `se logado` (e uma segunda seta tracejada `senão` quando
   houver). O ↺ do painel volta a "sempre".

Só `bool` na primeira versão: cobre login, termos aceitos, "primeira vez". Comparar `int`,
`string` e combinar com `e`/`ou` ficam para depois (ver "Fora do escopo").

## O que o uStudio escreve

Um único formato, no handler do botão:

```qml
onClicked: {
    if (logado) pageStack.push(Qt.resolvedUrl("Home.qml"))
    else pageStack.push(Qt.resolvedUrl("Erro.qml"))
}
```

`!logado` para "falso". Sem "senão", só a primeira linha. O resto do handler (outras
linhas do `onClicked`) fica como está, como já acontece com o `push` simples.

## Passos

1. **Leitura (core)**: `qml_source/storyboard.rs` reconhece `if (nome) push(...)` e
   `else push(...)` no handler e devolve a aresta com `condicao` (variável, valor) e `ramo`
   (se/senão). Sem isso o mapa perderia a seta assim que a condição entrasse. Teste: página
   com `if/else` desenha as duas setas; `if` escrito à mão com expressão livre continua
   desenhando só quando for `push` simples (como hoje).
2. **Escrita (app)**: `stage/rotas.rs::reescrever` aceita o formato acima e continua
   recusando navegação escrita à mão fora dele ("escrita à mão: edite no código"). Novas
   funções `condicionar_em` / `remover_condicao_em`, mesmo molde de `ligar_pagina_em` (um
   passo do Desfazer, avisa a linha que escreveu). Testes: cria, troca variável, inverte,
   põe/tira o senão, desfaz, recusa `if` à mão.
3. **Painel na seta (QML)**: `Storyboard.qml`, ao clicar na seta; reaproveita o estilo do
   dropdown de tipo (commit d0ba28e). A lista de variáveis vem de onde o chip já lê.
   Rótulo `se logado` na seta e seta `senão` tracejada.
4. **Ponte e doc**: `PonteStage`/`PRONTO` como as outras ações do mapa; `doc/telas.md`
   (Storyboard) e `doc/propriedades.md` se mexer no painel; testes QML (`testar-story.sh`).
5. **Rodar e conferir na janela real** (Wayland e X11), não só o teste offscreen.

## Fora do escopo (de propósito)

- `and` / `or` / `else if` e blocos livres de lógica (viram um editor de código e confundem).
- Condição sobre `int`/`string` (`contador > 3`): próxima rodada, mesmo painel com um
  operador a mais.
- Condição em outras ações do botão (Alternar, Somar 1…): só a navegação.
- Variável do app inteiro (a "tela de variáveis" do FlutterFlow): é outro recurso; as
  variáveis daqui são da página e continuam criadas pelo **+** do nó.

## Perguntas em aberto

- A variável de uma página pode ser lida por outra página? Hoje não (peça e variável da
  mesma página). Login normalmente quer isso; decidir antes do passo 3.
- Mostrar a condição também no rótulo do botão no canvas? Provavelmente não.
