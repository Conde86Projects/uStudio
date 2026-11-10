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

## Tradução para o inglês ainda parcial

**O que acontece.** A interface segue o idioma do sistema (ou o escolhido
em Configurações). Já estão em inglês o Início, a barra superior, Páginas,
Árvore, Paleta, o painel Propriedades (seções, rótulos e opções) e
Configurações. Ainda aparecem em português: Dispositivos, Emulador,
Console, Tema, Código, Funções, Avisos, algumas mensagens da barra
inferior e os textos que o núcleo monta (como "(sem id)" e os erros).

**O que fazer.** As traduções ficam em `crates/ustudio-app/traducoes/en.toml`
(texto em português = texto em inglês). Um teste confere que todo texto
marcado na interface (`Idioma.tr("…")`) e todo rótulo do catálogo tem
tradução.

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

## Notch não desenhado na moldura

A moldura do canvas mostra a proporção e o tamanho da tela do aparelho,
mas não o recorte da câmera (notch). Os perfis só levam medidas
conferidas, e as do recorte ainda não foram medidas
([dispositivos.md](dispositivos.md)).
