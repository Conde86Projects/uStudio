# Testar o uStudio (versão de teste)

O uStudio é um estúdio para criar apps do Ubuntu Touch: você monta as
páginas arrastando peças, ajusta no painel, e o uStudio escreve o QML de
verdade no seu projeto. Esta é uma **versão de teste**: ela pode ter
defeitos, e é para isso que precisamos de você.

*English version below.*

## 1. Instalar

Precisa de um computador com **Ubuntu 24.04 ou mais novo** (64 bits, amd64),
numa sessão gráfica normal: o Lomiri desenha as peças com OpenGL (veja
[limitações conhecidas](limitacoes.md)).

**Pelo pacote `.deb`** (o jeito mais fácil):

```bash
sudo apt install ./ustudio_0.3.0_amd64.deb
```

O `apt` instala junto o que falta (Qt 5 e o Lomiri). Depois, abra
**uStudio** no menu de apps, ou rode `ustudio-app` no terminal.

O uStudio abre no idioma do sistema: português num computador em
português, inglês nos outros. Para trocar (vale mesmo com o sistema em
outro idioma): ⚙ Configurações › Idioma e clique em **Reabrir agora**.

**Pelo código** (para quem quer a versão mais nova): veja "Como clonar e
rodar" no [README](../README.pt-BR.md).

Para **▶ Rodar** o app que você criou, é preciso também o
[clickable](https://clickable-ut.dev) (`sudo snap install clickable` ou
`pipx install clickable-ut`; o uStudio acha os dois). Sem
ele, todo o resto funciona.

## 2. O que testar

Faça na ordem; cada item leva poucos minutos. Anote o que estranhar.

1. **Novo projeto.** No Início, crie um projeto (nome, modelo "login").
   Ele abre no Designer?
2. **Montar a página.** Arraste da Paleta um Botão, um Rótulo e um Campo
   de texto para a página. Eles aparecem no lugar onde você soltou?
3. **Propriedades.** Selecione o Botão e mude o texto, a cor e o tamanho.
   O canvas muda na hora? Abra **</> Código**: a linha certa mudou?
4. **Desfazer.** Ctrl+Z desfaz cada mudança, uma por vez?
5. **Páginas.** Crie uma segunda página, renomeie, duplique, marque como
   inicial (⌂) e apague. A lista e o canvas acompanham?
6. **Componentes.** Na aba Componentes, crie um componente, monte algo
   dentro dele e arraste-o da Paleta › Meus componentes para uma página.
7. **Dados.** Num Campo de texto, use "Lembrar o texto ao reabrir o app".
   Numa Lista, ligue um arquivo `.json` da pasta `assets`.
8. **Estados.** Dê um estado a uma peça (ex.: opacidade 0,5) e anime a troca.
9. **Tema.** No painel ◐ Tema, troque claro/escuro e as cores do app.
10. **Rodar e Empacotar** (com o clickable): ▶ Rodar abre o app? ▣
    Empacotar gera o `.click`?

## 3. Avisar um problema

Abra uma issue em
**<https://gitlab.com/Conde86Projects/ustudio/-/issues>** com:

- o que você fez, passo a passo, e o que esperava;
- o que aconteceu (uma captura de tela ajuda muito);
- sua versão do Ubuntu (`lsb_release -d`) e do uStudio (`ustudio-app --version`);
- se o app fechou ou travou: o que apareceu no terminal ao rodar `ustudio-app`
  ali, e o painel **Console** do uStudio (Ctrl+J).

Ideias e o que achou confuso também valem: tudo ajuda.

---

# Testing uStudio (test build)

uStudio is a studio for building Ubuntu Touch apps: you lay out pages by
dragging pieces, tweak them in the panel, and uStudio writes real QML
into your project. This is a **test build**, so expect rough edges.

## 1. Install

You need **Ubuntu 24.04 or newer** (64-bit, amd64), in a normal graphical
session: Lomiri draws its components with OpenGL only (see
[known limitations](limitacoes.md), in Portuguese).

```bash
sudo apt install ./ustudio_0.3.0_amd64.deb
```

`apt` pulls in Qt 5 and Lomiri. Then open **uStudio** from the app menu,
or run `ustudio-app` in a terminal (`ustudio-app --help` lists the options). To **▶ Run** the app you build, also
install [clickable](https://clickable-ut.dev) (`sudo snap install clickable` or
`pipx install clickable-ut`; uStudio finds either).
To build from source, see "Clone and run" in the
[README](../README.md).

## 2. What to test

New project → drag a Button, Label and Text field onto the page → change
text, color and size in the Properties panel (check **</> Code**) → undo
with Ctrl+Z → create, rename, duplicate, mark as start (⌂) and delete
pages → create a component and drag it from Palette › My components →
"Remember the text when the app reopens" on a text field → give a piece a
state and animate it → switch light/dark in ◐ Theme → ▶ Run and ▣ Package
(needs clickable).

The interface follows your system language: English, or Portuguese on a
Portuguese system. To pick one yourself (even if your system is in another
language): ⚙ Settings › Language, then click **Reopen now**. The whole
interface and its messages are translated; only your app's own texts stay
as you typed them. Translations live in
`crates/ustudio-core/traducoes/en.toml` (Portuguese text = English text):
fixes are welcome as issues or merge requests.

## 3. Report a problem

Open an issue at **<https://gitlab.com/Conde86Projects/ustudio/-/issues>**
with the steps, what you expected, what happened (a screenshot helps),
your Ubuntu version (`lsb_release -d`), `ustudio-app --version`, and, if it
crashed, the terminal output of `ustudio-app` and the **Console** panel
(Ctrl+J). Ideas and confusing spots are welcome too.
