# uStudio Designer

Linguagem de quem constrói apps no Designer do uStudio. Sem detalhes
de implementação. Hexagramas e dados do app de consulta vivem em
outro contexto — ver [GLOSSARY-MAP.md](doc/GLOSSARY-MAP.md).

*Estado: `Final` — v1 aceita explicitamente; v1.1 acrescenta Sessão de edição; v1.2 acrescenta Cópia do canvas.*

## Language

**Função**:
Um handler JavaScript escrito no editor de código, como `onClicked`, que reage ao sinal de um botão, ou um bloco `function` do app.
_Avoid_: Ação (apelido do painel para criar um handler vazio), função pura (Rust interno).

**Botão**:
O componente `Button` numa página, com texto e função de clique; cria-se pela paleta e liga-se a outra página com Navegar para.
_Avoid_: Rótulo (só mostra texto, não recebe clique).

**Página**:
Um arquivo `qml/pages/Nome.qml` com raiz `Page`, que o `pageStack` empilha e desempilha; a inicial abre primeiro e aparece com ⌂.
_Avoid_: Tela (reservado às telas do próprio uStudio, T0–T7).

**Sessão de edição**:
As Páginas e os outros `.qml` do app que o Designer está editando agora, com um desfazer único que volta as mudanças na ordem em que foram feitas, mesmo entre arquivos. Fica travada enquanto algum `.qml` do app está com erro de sintaxe.
_Avoid_: Documento aberto, staging (termo antigo; a cópia que o canvas carrega chama-se Cópia do canvas).

**Cópia do canvas**:
A cópia dos `.qml` do app que o canvas carrega para mostrar e receber cliques; refeita a cada gravação. O usuário nunca a edita — o que se edita é a Sessão de edição.
_Avoid_: staging (termo antigo), build (a cópia não é compilada, só copiada).
