# uStudio

Estúdio de apps para **Ubuntu Touch**, no Linux. Três ferramentas juntas:

1. **Designer** — edita o seu código QML visualmente. Você clica num botão
   e troca a cor no painel ao lado, ou arrasta um componente novo para a
   tela, e o seu arquivo `.qml` muda na hora, do jeito que você escreveria
   à mão. Sem formato próprio, sem "exportar": o projeto é um projeto
   [clickable](https://clickable-ut.dev) comum.
2. **Emulador** — dispositivos virtuais com o Ubuntu Touch (Lomiri) de
   verdade numa VM (QEMU/KVM). O ▶ Rodar roda exatamente o código do disco.
3. **Console** — mostra os comandos executados (build, instalação, abertura)
   e os logs do app, com links para a linha do código.

**Princípios:**

- O código é a fonte da verdade. O Designer, o seu editor de texto e o git
  trabalham nos mesmos arquivos.
- Padrões oficiais do Suru por padrão (cores, medidas em grid units, fontes).
- Local, para um desenvolvedor, sem conta e sem nuvem.

**Stack:** Rust no backend, QML + Lomiri UI Toolkit na interface, clickable
para compilar e empacotar.

## Status

Em desenvolvimento — provas de conceito (M0) do motor de edição de QML, do
canvas com componentes Lomiri reais e do emulador QEMU/KVM.

## Contato

Projeto no GitLab: `Conde86Projects/ustudio`. Issues e sugestões são
bem-vindas por lá.
