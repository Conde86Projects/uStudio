# Snap do uStudio (rascunho)

**Estado: rascunho, ainda não construído nem testado.** O `snapcraft` não está
instalado na máquina de desenvolvimento. O plano, as decisões (confinamento
`classic`, base `core24`) e os riscos estão em
[tasks/plano-0.3.0.md](../../tasks/plano-0.3.0.md#5-snap).

O que falta para virar release:

1. `sudo snap install snapcraft --classic` e `sudo snap install lxd && sudo lxd init --auto`.
2. `snapcraft` na raiz: corrigir o que o primeiro build apontar (variáveis de
   ambiente do Qt, lista de pacotes, ícone).
3. Teste de fumaça: instalar o `.snap` e abrir o Designer em tela virtual.
4. `snapcraft login && snapcraft register ustudio` e o pedido de `classic` no
   fórum do Snapcraft.

O `.deb` ([../deb](../deb)) continua sendo a forma de instalar enquanto isso.
