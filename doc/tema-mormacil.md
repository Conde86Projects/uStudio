# Tema "Mormacil": dark fosco minimalista para Ubuntu Touch

> Status: **rascunho para revisão** · nome élfico escolhido pelo usuário
> 🔒 **Tema proprietário do usuário.** Não é publicado no GitLab nem em nenhum repositório público, e não vem embutido no uStudio. Veja a §12.
> Base: as 5 imagens de referência do usuário (painel de widgets de música, launcher "Black Vision", app de relógio), filtradas pela regra **dark fosco minimalista, com cores chapadas**.
> Convive com os padrões oficiais ([padroes-ut.md](padroes-ut.md)): **muda a aparência, não o comportamento.**

## 1. Em uma frase

**Telas quase monocromáticas em carvão fosco, com o laranja Ubuntu como único ponto de luz.**

## 2. Princípios

| # | Princípio | Na prática |
|---|---|---|
| P1 | **Mormacil** | Sem brilho, reflexo, textura, vidro ou 3D. Superfícies lisas |
| P2 | **Chapado** | **Nenhum gradiente.** Toda cor é sólida |
| P3 | **Camadas, não bordas** | A profundidade vem de um tom de carvão mais claro, mais no máximo uma sombra única, curta e difusa. Não há linhas de contorno |
| P4 | **Um ponto de luz por tela** | O laranja marca só o que está ativo, tocando ou é a ação principal. Vermelho e roxo só em detalhes pequenos |
| P5 | **Espaço vazio** | Poucos elementos por tela e margens generosas. Na dúvida, tire |
| P6 | **Dado como herói** | O número mais importante da tela é grande, em peso fino, com a unidade pequena e cinza ao lado |
| P7 | **Formas macias** | Cartões com raio grande, controles em pílula, ações em círculo |
| P8 | **Traço fino** | Ícones de contorno, cinza quando inativos e laranja quando ativos |
| P9 | **Nativo por dentro** | Header, bottom edge, ações de deslizar, grid units, `textSize` por nome e papéis do tema continuam como no Ubuntu Touch |

### O que ficou de fora das referências (e por quê)

| Elemento da referência | Decisão | Motivo |
|---|---|---|
| Fundo de madeira (launcher) | ❌ | Textura quebra o fosco (P1) |
| Pílulas coloridas no topo (launcher) | ❌ | Cor demais na mesma tela (P4) |
| Ícones 3D de apps (launcher) | ❌ | Volume e brilho quebram o fosco (P1) |
| Neumorfismo duplo, com luz e sombra | ❌ | Vira, no máximo, uma sombra única (P3) |
| Gradientes (chip da hora, botão +, ponteiro) | ❌ | Cores chapadas (P2) |
| Barra pontilhada no gráfico (widgets) | ✅ | Textura feita só de forma e cor chapada; dá variação sem cor extra |
| "PM" girado na vertical (relógio) | ✅ | Detalhe tipográfico, sem custo visual |
| Linhas de texto desbotando em degraus (letra da música) | ✅ | Hierarquia só com opacidade |
| Ilustração em traço quase invisível no cartão (relógio) | ✅ (opcional) | Decoração que não compete com o conteúdo |

---

## 3. Cores

### 3.1 Tokens (valores iniciais)

As cores **são escolhidas na hora, por app**. É para isso que existe o uStudio: no Designer, você troca um token no `Tokens.qml` e vê o app inteiro mudar no canvas e no emulador. A tabela abaixo é o **ponto de partida** de um app novo, não uma regra fixa. O que é fixo são os princípios (§2) e a regra de quantidade (§3.3). O Verificador recalcula o contraste (§3.2) com as cores que você escolher.


| Token | Hex | Uso |
|---|---|---|
| `fundo` | `#141416` | Fundo do app |
| `cartao` | `#1E1E21` | Cartões e painéis (camada 1) |
| `cartaoInterno` | `#26262A` | Item dentro de cartão, campo de texto (camada 2) |
| `elevado` | `#2F2F34` | Pressionado, popover, item selecionado (camada 3) |
| `divisoria` | `#2F2F34` | Só quando inevitável (lista longa). Preferir espaço |
| `textoPrimario` | `#F5F5F5` | Títulos, números-herói, texto principal |
| `textoSecundario` | `#A8A8AD` | Corpo, valores secundários |
| `textoTerciario` | `#6E6E73` | Legendas, unidades, rótulos em caixa alta |
| `textoApagado` | `#4A4A4F` | Desabilitado, "passado" (linhas que desbotam) |
| `laranja` | `#E95420` | **Acento principal** (laranja Ubuntu oficial) |
| `vermelho` | `#ED3146` | Alerta, gravação, "ao vivo", ação destrutiva (versão para escuro do vermelho oficial) |
| `roxo` | `#77216F` | Aubergine Ubuntu: **só em áreas, nunca em texto** (ex.: fundo de um chip, marca de categoria) |
| `roxoClaro` | a definir | Lilás claro para ícone/detalhe roxo legível no escuro (meta ≥ 3:1 sobre `cartao`) |
| `branco` | `#FFFFFF` | Botão em pílula (fundo branco, texto escuro) e círculo de ação |

### 3.2 Contraste medido (sobre `cartao` `#1E1E21`)

| Cor | Contraste | Pode ser usada em |
|---|---|---|
| `textoPrimario` `#F5F5F5` | ~15:1 | tudo |
| `textoSecundario` `#A8A8AD` | ~7:1 | tudo |
| `textoTerciario` `#6E6E73` | ~3,3:1 | só legenda e unidade em tamanho `Small` ou maior; nunca texto de leitura longa |
| `laranja` `#E95420` | ~4,6:1 | texto, ícone, número-herói |
| `vermelho` `#ED3146` | ~4,1:1 | ícone, número grande, badge; **evitar em texto pequeno** |
| `roxo` `#77216F` | ~1,8:1 | **nenhum texto ou ícone**; só como fundo com texto branco por cima |

O Verificador do uStudio ([padroes-ut.md §10](padroes-ut.md#10-verificador-de-padrões-no-designer)) usa esta tabela para avisar quando uma combinação foge dela.

### 3.3 Regra de quantidade

- **Por tela:** 1 elemento laranja "grande" no máximo (botão principal, número em destaque ou item ativo). Ícones laranja pequenos de estado ativo não contam.
- **Vermelho** só aparece quando algo pede atenção. Uma tela normal não tem vermelho.
- **Roxo** é assinatura: no máximo 1 detalhe por tela, e só quando tem significado (categoria, marca).

### 3.4 Mapeamento para os papéis do tema do Lomiri

Os componentes do app continuam usando **papéis** (`theme.palette.normal.<papel>`), e o tema Mormacil preenche esses papéis. Assim, qualquer componente Lomiri "veste" o tema sem mudança no código.

| Papel (`normal`) | Token Mormacil | Texto do papel |
|---|---|---|
| `background` | `fundo` | `textoPrimario` (secundário: `textoSecundario`; terciário: `textoTerciario`) |
| `base` | `cartao` | `textoPrimario` |
| `foreground` | `cartaoInterno` | `textoPrimario` |
| `raised` | `elevado` | `textoPrimario` |
| `overlay` | `cartao` | `textoPrimario` |
| `field` | `cartaoInterno` | `textoPrimario` |
| `selection` | `laranja` | `branco` |
| `focus` | `laranja` | `branco` |
| `positive` | `laranja` | `branco` |
| `negative` | `vermelho` | `branco` |
| `activity` | `laranja` | `branco` |
| `position` | `elevado` | `laranja` |

O estado `disabled` usa `textoApagado` no texto e mantém as superfícies. `selected` e `highlighted` sobem uma camada (ex.: `cartao` → `elevado`).

> Decisão consciente: `positive` = **laranja**, não verde. O tema tem um só acento. Se em algum app o verde de "sucesso" for indispensável, entra como exceção documentada.

---

## 4. Forma e camadas

| Elemento | Forma | Valor proposto |
|---|---|---|
| Cartão | Squircle (`LomiriShape`) | `radius: "large"` (medir com tela no M1; meta ≈ 3 gu num celular) |
| Item dentro de cartão | Squircle | um degrau menor (`"medium"`) |
| Botão principal | **Pílula** (raio = metade da altura) | fundo `branco` com texto `fundo`, **ou** fundo `laranja` com texto `branco` (escolher um por app) |
| Ação circular (play, +) | **Círculo** | fundo `branco` + ícone `laranja` (como na referência) |
| Toggle | Pílula | trilho `elevado` desligado / `laranja` ligado; bolinha `branco` |
| Slider | Trilho fino | parte preenchida `laranja`, resto `elevado`, bolinha `laranja` |
| Chip / etiqueta | Pílula | fundo `cartaoInterno`, texto `textoSecundario` |
| Sombra | Uma só, curta e difusa | `rgba(0,0,0,0.35)`, deslocamento ~0,5 gu para baixo, desfoque ~2 gu (confirmar com tela no M1). Só em cartões que flutuam (popover, bottom edge). **Cartões do fluxo normal não têm sombra**, só a diferença de tom |
| Bordas | — | **Nenhuma** |

Os raios oficiais `small/medium/large` não têm medida publicada ([padroes-ut.md §11](padroes-ut.md#11-lacunas-da-documentação-oficial)) — confirmado no M0: resolvem no C++ do toolkit, sem valor em gu nos arquivos. Vale o `relativeRadius` até medição com tela no M1.

**Desempenho:** sombras com efeito em tempo real (`DropShadow`) custam GPU no celular. A sombra do Mormacil é desenhada como **imagem pré-renderizada (9-patch, `BorderImage`)**, a mesma para todos os cartões flutuantes.

---

## 5. Tipografia

| Uso | Tamanho (`textSize`) | Peso | Cor |
|---|---|---|---|
| **Número-herói** (80, 20, 6:20) | maior que `XLarge`: `units.gu(8)` a `units.gu(12)` (faixa a validar com tela no M1) | **Light** | `textoPrimario` |
| Unidade ao lado do número (hrs, times, PM) | `Medium` | Light | `textoTerciario` |
| Título de cartão | `Medium` | Medium | `textoPrimario` |
| Título de página | `Large` | Light | `textoPrimario` |
| Corpo | `Small` | Regular | `textoSecundario` |
| Legenda | `XSmall` | Regular | `textoTerciario` |
| **Rótulo em caixa alta** (MUSIC, WORLD) | `XSmall` | Medium, espaçamento de letras +10% | `textoTerciario` (ou `laranja` se ativo) |

O número-herói passa do maior tamanho oficial (`XLarge`). É a única exceção de tamanho do tema, e o Verificador tem uma regra que aceita "número-herói" como caso permitido (faixa de gu a validar com tela no M1).

**Fonte: mescladas (decidido).**
- **Arredondada** nos **números-herói, títulos de página e rótulos em caixa alta**, onde a marca aparece. Proposta: **Quicksand** (geométrica de terminais arredondados, como a da referência 1; mantida e atualizada, com versão variável de pesos 300–700; licença livre OFL, que permite embutir no app). Alternativa: **Comfortaa**, mais "redonda" e decorativa, que cansa mais em títulos longos.
- **Ubuntu** (a do sistema) no **corpo, legendas, listas e campos**, onde o que importa é ler. Fica nativo e não custa nada.
- **Por que mesclar fica bem:** as duas são sans geométricas e humanistas de proporções parecidas, e a separação é por **função**: a arredondada só onde tem pouco texto e muito tamanho, onde ela brilha; a Ubuntu em todo texto de leitura. É o mesmo padrão das referências (número grande com personalidade, texto pequeno neutro).
- **Regra:** nunca as duas no mesmo bloco de texto. A arredondada nunca abaixo do tamanho `Medium`.

**Hierarquia por opacidade** (letra da música): a linha atual em `laranja`, a próxima em `textoPrimario`, depois `textoSecundario`, depois `textoApagado`.

---

## 6. Ícones

- **Contorno, traço fino**, cantos arredondados. Tamanho padrão 2,5 gu.
- Inativo: `textoTerciario`. Ativo: `laranja`. Dentro do círculo branco: `laranja`.
- Usar o tema de ícones do sistema (`Icon { name: "…" }`) sempre que existir o ícone. Ícones próprios seguem as regras de [padroes-ut.md §8](padroes-ut.md#8-ícones) (desenhados em `#808080` para o QML recolorir).
- **Ícone do app (OpenStore):** dentro das regras oficiais (forma geométrica sobre fundo de cor), mas na linguagem Mormacil: **fundo `fundo` ou `cartao`, pictograma de traço em `laranja`**, sem sombra brilhante. As sombras oficiais do ícone ficam, mas com a menor intensidade permitida.

---

## 7. Movimento

Tudo pelas constantes oficiais ([padroes-ut.md §6](padroes-ut.md#6-movimento-lomirianimation)), com o espírito minimalista: **movimento curto e sem quique**.

| Situação | Duração | Curva |
|---|---|---|
| Toggle, pressionar, trocar cor de ícone | `SnapDuration` (100 ms) | `StandardEasing` |
| Abrir cartão, trocar aba, aparecer chip | `FastDuration` (165 ms) | `StandardEasing` |
| Navegar entre páginas, bottom edge | `BriskDuration` (333 ms) | `StandardEasing` |
| Número-herói mudando de valor | `BriskDuration`, só a opacidade | `StandardEasing` |

Proibido no Mormacil: escala com elástico, rotação decorativa, brilho piscando, parallax.

---

## 8. Componentes do tema

Componentes QML que o tema traz prontos. No uStudio, eles aparecem na paleta do Designer num grupo próprio, "Mormacil".

| Componente | Baseado em | O que é |
|---|---|---|
| `MormacilCard` | `LomiriShape` | Cartão camada 1, com título opcional e ações (ícones) no canto superior direito |
| `MormacilInnerItem` | `ListItem` + `ListItemLayout` | Linha "cartão dentro do cartão": miniatura redonda, título, subtítulo, ação circular à direita |
| `MormacilHeroNumber` | `Label` | Número grande Light + unidade pequena; opção de unidade girada na vertical (o "PM" do relógio) |
| `MormacilPillButton` | `Button` | Botão em pílula, variantes branco e laranja |
| `MormacilCircleAction` | `AbstractButton` | Círculo branco com ícone laranja (play, +) |
| `MormacilToggle` | `Switch` (estilo) | Pílula laranja/cinza |
| `MormacilSlider` | `Slider` (estilo) | Trilho fino laranja |
| `MormacilCapsLabel` | `Label` | Rótulo em caixa alta espaçada |
| `MormacilBottomBar` | `Item` + `Row` | Barra inferior: ícones de contorno; o item ativo vira pílula `elevado` com ícone `laranja` e rótulo em caixa alta |
| `MormacilBars` | `Row` | Mini gráfico de barras chapadas: `elevado`, `branco` pontilhado e `laranja` |
| `MormacilFadingList` | `Column` | Lista que desbota em degraus (letra da música, histórico) |

> **Nativo por dentro (P9):** a barra inferior é um elemento visual da marca. A navegação principal continua seguindo o Ubuntu Touch (header com `Sections` ou `PageStack`). O `MormacilBottomBar` é para apps em que trocar de seção pela parte de baixo faz sentido (como no relógio), e o Verificador avisa quando ele e um `BottomEdge` disputam a mesma borda.

---

## 9. Como o tema é entregue no Ubuntu Touch

1. **Tema do Lomiri** herdando do SuruDark: a paleta da §3.4 mais os estilos de `Switch`, `Slider` e `Button`. Os componentes nativos vestem o Mormacil automaticamente quando o app define o tema. Formato confirmado no M0 (toolkit 1.3.5909): pasta do tema com `Palette`/`PaletteValues` + estilos versionados (`1.2/`, `1.3/`), e o arquivo `parent_theme` indicando o pai (SuruDark aponta `Lomiri.Components.Themes.Ambiance`). Raios nomeados (`small/medium/large`) resolvem no C++ (não há medida em gu publicada nos arquivos) — vale o `relativeRadius` da §4 até medição com tela.
2. **Componentes `Mormacil*`** (§8) num módulo QML que vai dentro do app (`qml/Mormacil/`).
3. **Tokens** num `qml/Mormacil/Tokens.qml` (singleton) com as cores da §3.1 e as medidas da §4. É o único lugar com hex.

Como o tema é **código QML comum dentro do projeto**, o Designer do uStudio edita tudo isso como qualquer outro arquivo: trocar o laranja nos Tokens muda o app inteiro.

---

## 10. Checklist de uma tela Mormacil

- [ ] Fundo `fundo`, conteúdo em `cartao`, sem bordas
- [ ] No máximo 1 elemento laranja grande
- [ ] Nenhum gradiente, textura ou brilho
- [ ] O dado principal da tela é um `MormacilHeroNumber` (se a tela tem um dado principal)
- [ ] Ícones de contorno, cinza ou laranja
- [ ] Texto pequeno nunca em `vermelho`, `roxo` ou `textoTerciario` longo
- [ ] Medidas em gu, fontes por `textSize` (exceto o número-herói)
- [ ] Header, bottom edge e ações de lista se comportam como no Ubuntu Touch

---

## 11. Questões em aberto

1. **Nome definitivo** do tema (hoje "Mormacil").
2. ~~Fonte~~ → **decidido:** mescladas (Quicksand nos destaques, Ubuntu no texto) como opção do tema. **No uDecibel, só Ubuntu** (decisão de 2026-10-20), então a Quicksand **não é validada no M0**; fica para o primeiro app que a usar.
3. **Botão principal:** pílula **branca** (como "Subscribe") ou **laranja**? O ideal é um padrão único no app.
4. **`roxoClaro`:** escolhido na hora, por app (o Verificador cobra ≥ 3:1 sobre `cartao`).
5. **Raio do cartão** e **sombra flutuante**: medir no M0 com o app do usuário no canvas e no emulador.
6. **Validação no app real:** aplicar o Mormacil ao app do usuário e comparar antes e depois no perfil Fairphone 5.
7. **App público com tema privado:** veja a §12.

---

## 12. Propriedade e distribuição

- O Mormacil é **do usuário**. O código do tema (`qml/Mormacil/`, tokens, estilos, sombras, fontes configuradas) **não vai para o GitLab** nem para qualquer repositório público, e **não é distribuído junto com o uStudio**. No uStudio, ele é só um tema de projeto que o Designer reconhece (o recurso de "temas personalizados" é genérico).
- **Atenção ao publicar apps com o tema (decidir antes do primeiro publish, fora do M0):** um `.click` é um pacote que qualquer pessoa pode baixar e abrir, e o QML vai dentro dele como texto. Ou seja, **todo app publicado na OpenStore com o Mormacil expõe o código do tema**, mesmo que o repositório seja privado. Caminhos possíveis (decidir antes de publicar o primeiro app com o tema):
  1. Aceitar que o visual e o QML ficam visíveis, e proteger pela **licença**: arquivos do tema com aviso de copyright e "todos os direitos reservados", separados da licença livre do resto do app.
  2. Deixar o **repositório do app privado** e publicar só o `.click`. É preciso conferir se as regras da OpenStore aceitam app sem código-fonte público.
  3. Publicar o app aberto **sem** o Mormacil (com SuruDark) e manter o tema só em apps privados.
- **Decidido para o uDecibel (2026-10-20): caminho 3, como overlay privado.** O repositório público (GPLv3) e o `.click` da OpenStore usam o `SuruTheme` próprio do app. Os tokens Mormacil ficam fora do repositório (pasta ou repositório privado) e um build privado os copia por cima de `qml/theme/` antes de compilar. Nada do Mormacil é comitado no repositório do uDecibel.
- **Ajustes do Mormacil no uDecibel** (exceções documentadas):
  - **Medidor:** número em `textoPrimario` (dado herói), arco na cor da zona, gráfico de 60 s em tom neutro. O laranja aparece só como cor da zona de 65–84 dB.
  - **Verde de zona segura** (< 65 dB) **fica**: é informação de segurança auditiva, não decoração (exceção a "positive = laranja", §3.4).
  - **Texto secundário** mantém `#D0D4DC` (≥ 10:1), mais claro que o `#A8A8AD` do tema.
  - **Bordas** dos cartões e chips saem (P3); o âmbar dos chips vira `laranja`.
- A fonte Quicksand é OFL: pode ir dentro de app proprietário, desde que o arquivo de licença dela vá junto.

