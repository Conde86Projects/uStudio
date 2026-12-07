# Limitações conhecidas

O que o uStudio ainda não faz, ou depende de outra peça que ainda não faz.
Cada item diz o efeito para quem usa e o que fazer.

## O Lomiri exige OpenGL (sem desenho por software)

**O que acontece.** O Lomiri UI Toolkit desenha as peças com forma
arredondada (`UCLomiriShape`: botão, campo, cabeçalho…) só por OpenGL.
Com o desenho por software do Qt (`QT_QUICK_BACKEND=software`), o Qt não
cria contexto OpenGL e o Lomiri cai ao montar a forma (falha de
segmentação em `QOpenGLContext::functions()`, chamado por
`UCLomiriShape::createSceneGraphNode()`). Medido com Qt 5.15 e o
`qml-module-lomiri-components` do Ubuntu 24.04 e 26.10.

**Efeito no uStudio.** O canvas mostra as peças reais do Lomiri, então o
uStudio precisa de OpenGL. Todo Ubuntu de desktop tem (Mesa), inclusive em
máquina virtual (`llvmpipe`). Ficam de fora: computador sem driver de
vídeo e servidor sem tela (sem X nem Wayland). No teste automático do
pacote, o container ganha uma tela virtual (Xvfb) com o Mesa.

**O que fazer.** Rodar o uStudio numa sessão gráfica normal. Para quem
mantém o Lomiri: um caminho por software (por exemplo, desenhar a forma
com `QSGSimpleRectNode`/`QSGImageNode` quando não houver contexto OpenGL)
deixaria o toolkit rodar onde não há GPU e em testes sem tela.

## O que fica em português mesmo com a interface em inglês

**O que acontece.** Toda a interface do uStudio e as mensagens do núcleo
(erros, avisos, estados) seguem o idioma escolhido. Ficam como estão os
textos **do seu app**: o que você digita nas peças (como "Entrar") e o
código QML que o uStudio escreve no projeto.

**Para quem traduz.** As traduções ficam em
`crates/ustudio-core/traducoes/en.toml` (texto em português = texto em
inglês). Frases com partes que mudam usam `%1` na interface e `{}` nas
mensagens do núcleo (ex.: `"pasta não encontrada: {}"`). Testes reprovam
qualquer texto da interface ou mensagem do núcleo sem tradução.

## Módulos QML que o computador não tem

**O que acontece.** O canvas carrega a página de verdade, então cada
`import` precisa do módulo instalado **no computador** (no celular eles já
vêm). Exemplos: "Lembrar ao reabrir o app" e "Enviar quando houver
conexão" usam `QtQuick.LocalStorage`; câmera e áudio usam `QtMultimedia`.

**Efeito no uStudio.** Sem o módulo, o canvas mostra "Esta página não
aparece no canvas" com o comando para instalar, no lugar da página. O app
no celular funciona.

**O que fazer.** Instalar o que o canvas indicar, por exemplo:

```bash
sudo apt install qml-module-qtquick-localstorage
```

Caso do **Mapa** (QtLocation): `import QtLocation 5.12` pede só `qml-module-qtlocation` (o centro do mapa vai em `center.latitude`/`center.longitude`, sem `QtPositioning`). Sem ele, a **página inteira** some do canvas, não só o mapa; com o módulo mas sem internet, o mapa vira um retângulo cinza (os tiles do OpenStreetMap vêm da rede).

## Variável do app: não persiste

**O que acontece.** A variável do app (`AppVars.qml`) vale enquanto o app está aberto; ao fechar, volta ao valor inicial. No canvas ela também volta ao valor inicial a cada edição (cada versão do staging carrega o singleton de novo).

**O que fazer.** Para guardar um login de verdade, use `Settings` ou o banco local (`QtQuick.LocalStorage`). A variável do app serve à navegação e à lógica de sessão. Não há como renomear uma variável do app pelo uStudio, e o `import` do singleton ainda não foi conferido no UT 20.04 (a regra antiga do Qt 5 pedia `import "."` até na pasta do `qmldir`, por isso o uStudio sempre o escreve).

## Notch não desenhado na moldura

A moldura do canvas mostra a proporção e o tamanho da tela do aparelho,
mas não o recorte da câmera (notch). Os perfis só levam medidas
conferidas, e as do recorte ainda não foram medidas
([dispositivos.md](dispositivos.md)).

## Sem proporção entre filhos (`flex`) na Coluna e Linha flexíveis

**O que acontece.** O Qt 5.15 do Lomiri não tem fator de proporção nos
`ColumnLayout`/`RowLayout` (o `Layout.horizontalStretchFactor` só chegou no
Qt 6.5). Um filho pode **Expandir** (`Layout.fillWidth`/`fillHeight`) ou ter
tamanho fixo, mas não "ocupar 2 partes" enquanto o vizinho ocupa 1.

**O que fazer.** Dois filhos expandidos dividem o espaço por igual. Para
outras proporções, dê a um deles `Layout.preferredWidth` no código.
