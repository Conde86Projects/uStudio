# Roteiro — demonstração ao vivo do Checkpoint B

Uma sessão curta para decidir: **o canvas com Lomiri real segue?**

O canvas edita o arquivo REAL da amostra:
`poc/canvas/sample/qml/pages/LoginPage.qml`. Deixe esse arquivo aberto no
editor ao lado da janela para ver cada mudança acontecer. Antes de começar,
`git diff poc/canvas` mostra só a âncora `top: loginPage.header.bottom`
(correção da 1ª rodada); ao fim, só ela deve sobrar.

Abrir: `cd poc/app && cargo run` (a janela "uStudio Canvas" abre).
O terminal imprime `CLIQUE:`, `COR:`, `SOLTAR:`, `DESFAZER:` e `OBSERVAR:`.

## 1. Clique → rótulo (fluxo 7)

- Clique no botão **Entrar**.
- Faixa de cima: `enterButton · Button · LoginPage.qml:27`.
- O botão **não** reage ao clique (o terminal não mostra `entrar:`).

## 2. Cor → linha do código (fluxo 3)

- Com **Entrar** selecionado, clique em **Laranja** no painel Cor.
- No editor, a linha `color:` do enterButton vira `"#E95420"`; nada mais muda.
- A página recarrega em ≤ 1 s e a seleção continua no enterButton.
- Clique no campo **E-mail** e depois em **Negativa**: como o TextField não
  tem `color:`, aparece uma linha nova depois de `placeholderText`, com o
  mesmo recuo.
- Clique no fundo da página (seleciona `loginPage · Page`): o painel Cor
  fica apagado com "Selecione um objeto com cor" — `Page` não tem `color`.

## 3. Arrastar → bloco no código (fluxo 4)

- **Segure** o botão do mouse sobre a peça **Botão** e arraste até o espaço
  entre o campo E-mail e o botão Entrar. Uma linha laranja mostra onde ele vai entrar.
- Se não der certo, a faixa de cima diz por quê (só clicou, soltou fora
  da página ou sobre algo que não é Column/Row) e o terminal imprime
  `ARRASTO:`/`SOLTAR:` com o ponto e o que estava embaixo.
- Solte: aparece o bloco `Button { id: button1 … }` no lugar certo, com
  linha em branco antes e depois, e o botão novo fica selecionado.

## 4. Desfazer (Ctrl+Z)

- Clique numa área vazia da página (para a janela ter o foco) e aperte
  **Ctrl+Z** três vezes: some o button1, depois a cor do E-mail, depois a
  cor do Entrar volta ao original.
- Ao final, `git diff poc/canvas` volta a mostrar só a âncora do cabeçalho.

## 5. Editar fora → canvas atualiza (fluxo 5)

- No editor, troque `"Entrar"` por `"Acessar"` no `text:` do enterButton e
  salve: o canvas mostra "Acessar" em ≤ 1 s.

## 6. A trava (revisão de bugs)

- No editor, abra `poc/canvas/sample/qml/Main.qml` (OUTRO arquivo), apague
  o último `}` e salve.
- Aparece a faixa vermelha `Erro em Main.qml:<linha>`.
- Selecione Entrar e clique numa cor: o terminal mostra
  `COR: erro: Main.qml com erro de sintaxe; corrija fora do Designer` e o
  LoginPage.qml **não** muda.
- Recoloque o `}` e salve: a faixa some e as cores voltam a funcionar.

## Decisão

- [ ] Os fluxos 3, 4 e 5 funcionaram → **canvas com Lomiri real segue**
- [ ] Algo falhou → anotar o passo e o que apareceu

No fim: desfaça o "Acessar" do passo 5 no editor (ou peça para eu limpar a
amostra mantendo a âncora).
