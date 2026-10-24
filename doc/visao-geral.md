# Visão geral do uStudio

> Documento genérico de apresentação. O plano interno de desenvolvimento e
> as especificações detalhadas não são publicados.

## O problema

Quem faz app para Ubuntu Touch hoje alterna entre editor de texto, terminal
(clickable) e — para ver o app no sistema de verdade — um aparelho físico.
Cada ajuste visual custa um ciclo inteiro de editar, compilar, instalar e
olhar a tela.

## A proposta

Um estúdio local com três peças integradas:

| Peça | O que faz |
|---|---|
| Designer | Canvas com os componentes Lomiri reais, árvore, propriedades, storyboard e editor de código — toda edição vira uma mudança mínima no `.qml` |
| Emulador | VMs com perfis de aparelhos (resolução, escala), instalação e abertura do app por SSH, tela e toque na janela do estúdio |
| Console | Cada comando executado registrado com pasta, saída e duração; logs do app com filtro e links para o código |

## Para quem

Desenvolvedores de apps QML + Lomiri UI Toolkit que usam o clickable,
com ou sem aparelho físico.

## Ecossistema

Ubuntu Touch ([UBports](https://ubuntu-touch.io)), Lomiri UI Toolkit,
[clickable](https://clickable-ut.dev) e OpenStore — todos projetos abertos
da comunidade.
