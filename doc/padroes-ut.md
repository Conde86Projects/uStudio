# Padrões oficiais do Ubuntu Touch (Suru) no uStudio

> Fontes: [Human Interface Guidelines da UBports](https://docs.ubports.com/en/latest/humanguide/index.html) e a [API do Lomiri UI Toolkit 1.3](https://ubports.gitlab.io/docs/api-docs/), lidas em 2026-10-20.
> O Designer usa estes valores como **padrão** de cada componente e o **Verificador de padrões** (§10) avisa quando o app foge deles.
> Quando a documentação oficial não dá um número, está escrito "sem valor oficial". **Não inventamos valores.**

## 1. Filosofia: Suru

O Suru é a linguagem visual do Ubuntu Touch, inspirada em **origami e papel**: bordas nítidas, camadas com transparência e layouts que "dobram" (compactos no celular, que se abrem em telas maiores). Isso pede:

- poucos elementos, hierarquia clara e cor só onde ela significa algo;
- **o mesmo layout** funcionando do celular ao desktop (convergência), por isso tudo é medido em grid units.

---

## 2. Cores

### Paleta nomeada (`LomiriColors`)

| Nome | Hex | Uso recomendado |
|---|---|---|
| White | `#FFFFFF` | Fundo no Ambiance; texto no SuruDark |
| Jet | `#111111` | Texto no Ambiance; fundo no SuruDark |
| Inkstone | `#3B3B3B` | Frentes (foreground) em temas escuros |
| Slate | `#5D5D5D` | Texto e ícones de ação |
| Graphite | `#666666` | Fundos de temas escuros |
| Ash | `#888888` | Subtítulos e conteúdo terciário |
| Silk | `#CDCDCD` | Botões de ação neutra e texto secundário |
| Porcelain | `#F7F7F7` | Frentes (foreground) |
| Blue | `#335280` | Progresso, seleção, cursor de texto e ação neutra (Ambiance) |
| Light Blue | `#19B6EE` | O mesmo que Blue, no SuruDark |
| Green | `#0E8420` | Ação positiva (Ambiance) |
| Light Green | `#3EB34F` | Ação positiva (SuruDark) |
| Red | `#C7162B` | Ação negativa ou irreversível, erros e alertas (Ambiance) |
| Light Red | `#ED3146` | O mesmo que Red, no SuruDark |
| Orange | `#E95420` | Marca, foco e intensidade; links em fundo claro |
| Purple | sem hex oficial | Nomes próprios em itens de lista |

### Papéis do tema (`theme.palette`)

O jeito certo de colorir é **pelo papel**, não pela cor fixa. Assim o app troca de tema (Ambiance ↔ SuruDark) sozinho. Cada papel tem um par de texto com legibilidade garantida pelo toolkit:

| Papel | Para quê | Texto |
|---|---|---|
| `background` | Fundo do app | `backgroundText`, `backgroundSecondaryText`, `backgroundTertiaryText` |
| `base` | Fundo de widgets | `baseText` |
| `foreground` | Widgets sobre o `base` | `foregroundText` |
| `raised` | Widgets sobre qualquer camada | `raisedText`, `raisedSecondaryText` |
| `overlay` | Popovers, menus e diálogos | `overlayText`, `overlaySecondaryText` |
| `field` | Fundo de campos de texto | `fieldText` |
| `selection` | Texto selecionado | `selectionText` |
| `focus` | Moldura de foco do teclado; ação neutra principal | `focusText` |
| `positive` | Ação positiva | `positiveText` |
| `negative` | Ação destrutiva | `negativeText` |
| `activity` | Progresso e atividade | `activityText` |
| `position` | Indicador de posição na navegação | `positionText` |

Cada papel existe em seis estados: `normal`, `disabled`, `selected`, `highlighted`, `focused` e `selectedDisabled` (ex.: `theme.palette.normal.positive`).

**No Designer:** o seletor de cor mostra primeiro os **papéis do tema** e depois a paleta nomeada e a paleta do projeto, com hex livre por último. Escolher um papel gera `theme.palette.normal.<papel>`, e escolher uma cor fixa gera `LomiriColors.<nome>` ou o hex. O Verificador avisa quando há cor fixa num lugar onde um papel resolveria, porque cor fixa quebra o tema escuro.

Contraste: **sem valor oficial** de razão de contraste. O uStudio usa WCAG AA (4,5:1 para texto) como aviso, deixando claro que é critério nosso.

---

## 3. Formas, bordas e camadas

| Elemento | Regra oficial | Padrão no Designer |
|---|---|---|
| Cantos (`LomiriShape`) | Retângulo "squircle". `radius`: `"small"` (padrão), `"medium"` ou `"large"`, sem medida oficial em px/gu. `relativeRadius` de 0.0 a 0.75 substitui o `radius` | O seletor de cantos oferece só small/medium/large. Raio em px só via "QML extra" |
| Aspecto (`aspect`) | `DropShadow` (padrão: sombra externa sem desfoque, levemente para baixo), `Flat` (sem efeito) ou `Inset` (sombra interna) | Os três, com DropShadow como padrão |
| Estado pressionado | Usar `LomiriShapeOverlay` (o `borderSource` está obsoleto) | Gerado automaticamente |
| Fundo | `SolidColor` (padrão) ou `VerticalGradient` | Gradiente só entre duas cores próximas (regra de ícones aplicada à interface) |
| Divisória de lista | `ListItem` tem divisória inferior de **2 dp**; o último item nunca mostra | Ligada por padrão |
| Divisória do header | Cor via `StyleHints { dividerColor }` | Campo "Cor da divisória" no PageHeader |
| Elevação | Não há escala numérica: a profundidade vem das camadas `background → base → foreground/raised → overlay` | O painel "Camada" escolhe o papel, não uma sombra |

---

## 4. Medidas e espaçamento

- **Tudo em grid units (`units.gu(n)`)**, sempre em múltiplos inteiros para tamanhos, espaçamentos e margens. `units.dp(n)` só para o que é menor que 1 gu (bordas e divisórias).
- 1 gu é sempre um número inteiro de pixels. Valores oficiais: 8 px em notebooks, 16 px em notebooks de alta densidade, 18 px num celular HD de 4" e 10 px num tablet HD de 10".

| Medida | Oficial | Padrão no Designer |
|---|---|---|
| Margem lateral de conteúdo | Sem valor oficial; os exemplos da API usam **2 gu** | 2 gu |
| Margem vertical de item de lista | Exemplos usam 0,5 gu | 0,5 gu |
| Altura do header | Sem valor oficial; exemplo usa 6 gu | Automática (a do PageHeader) |
| Altura do item de lista | Sem valor fixo: `layout.height + divider.height` | Automática |
| Espaço título–subtítulo | 2 dp (ListItemLayout) | Automático |

**Tamanhos de tela de referência (gu):** E5 em retrato 42 × 72 · N5 em retrato 47 × 80 · M10 HD em paisagem 160 × 97 · M10 FHD em paisagem 148 × 89.

**Quebra para duas colunas (`AdaptivePageLayout`):** acima de **80 gu** de largura, com a primeira coluna de **40 gu**. Não há outras quebras oficiais. O canvas mostra uma linha guia em 80 gu quando o perfil é tablet ou desktop.

**Imagens:** bitmaps com sufixo `@N` (px por gu), desenhados em @30. Em SVG, `sourceSize` com limiares fixos (ex.: `width > units.gu(70) ? units.gu(60) : units.gu(40)`), **nunca** relativo.

---

## 5. Tipografia

- Fonte: **Ubuntu**.
- **Sempre por nome de tamanho, nunca px ou pt** (regra marcada como imperativa).

| `Label.textSize` | Nome | gu | Desktop | Celular 4" HD |
|---|---|---|---|---|
| `XxSmall` | xx-small | sem valor oficial | — | — |
| `XSmall` | x-small | 1,25 | 10 px | 22 px |
| `Small` | small | 1,5 | 12 px | 27 px |
| `Medium` (padrão) | medium | 1,75 | 14 px | 31 px |
| `Large` | large | 2,5 | 20 px | 45 px |
| `XLarge` | x-large | 3,5 | 28 px (HIG) ou 34 px (API) | 76 px |

- Itens de lista: título `Medium`; subtítulo e resumo `Small`. Título com 1 linha, subtítulo com 1 e resumo com 2.
- Pesos (bold etc.): sem regra oficial.
- `fontSize` está obsoleto: o Designer gera sempre `textSize`.

**No Designer:** o campo de tamanho de texto é uma lista com esses seis nomes. Não existe campo de px.

---

## 6. Movimento (`LomiriAnimation`)

| Constante | Duração | Quando usar |
|---|---|---|
| `SnapDuration` | 100 ms | Transições muito frequentes e discretas em objetos pequenos |
| `FastDuration` | 165 ms | Transições frequentes e discretas |
| `BriskDuration` | 333 ms | Frequentes e discretas, mas com objeto maior ou que se desloca mais |
| `SlowDuration` | 500 ms | Atraso após tecla; transições menos frequentes |
| `SleepyDuration` | 1000 ms | Transições que interrompem o usuário |

- Regra geral: **quanto mais frequente, mais rápida; quanto mais disruptiva, mais lenta**.
- Curvas: `LomiriAnimation.StandardEasing` para animações disparadas pelo usuário. `StandardEasingReverse` só em par com a primeira (ex.: algo que volta) e **nunca** para introduzir objeto ou tela nova. Os parâmetros das curvas não têm valor oficial publicado.

**No Designer:** a ação "Animar" oferece só essas cinco durações e as duas curvas, por nome. O código gerado usa as constantes (`LomiriAnimation.FastDuration`), nunca números soltos.

---

## 7. Navegação e estrutura da tela

| Padrão | Regra oficial | Como o Designer aplica |
|---|---|---|
| **Header** | Mostra nome do app, seção/página, busca ou funções globais. Cuida do botão Voltar com PageStack. Só ações relevantes à página: "quanto mais simples, melhor" | Toda página nasce com PageHeader. O Voltar é automático quando a página é aberta por "Navegar para" |
| **Ações do header** | Lado esquerdo: 1 espaço. Lado direito: de 3 a 6, conforme a largura; o excesso vai para a gaveta. Não usar `navigationActions` (usar `leadingActionBar.actions`) | O painel limita a 1 + 6 e mostra quais vão para a gaveta no perfil atual |
| **Abas** | `Sections` dentro de `PageHeader.extension` | Componente "Abas" já encaixado no header |
| **Header que some** | Com `flickable` definido, rola junto e encaixa aberto ou fechado | Opção "Esconder ao rolar" |
| **Bottom edge** | Para a ação mais comum (ex.: "adicionar" em Contatos). A dica aparece e depois vira um ícone. Confirma ao arrastar 30% da altura | Só 1 por página; o Verificador avisa se houver mais |
| **PageStack × AdaptivePageLayout** | Uma página por vez × várias colunas (`addPageToNextColumn`) | O projeto escolhe; o Storyboard mostra colunas no modo adaptativo |
| **Listas** | Deslizar da esquerda revela ações **negativas** (`leadingActions`); da direita, **positivas** (`trailingActions`). Toque longo abre menu de edição. Também por clique direito e teclado. Grade em vez de lista para imagens sem texto | Os campos se chamam "Ações negativas (esquerda)" e "Ações positivas (direita)" |
| **Diálogo × Popover** | Diálogo trava a tela até escolher; popover acrescenta conteúdo e fecha ao clicar fora | Duas ações distintas: "Abrir diálogo" e "Abrir popover" |
| **Toast** | Sem padrão oficial | Fora do catálogo do MVP |

### Diálogos (regras explícitas)

- Texto curto. Título informativo (ex.: o nome do contato).
- **Só a ação principal é colorida**: `negative` (destrutiva), `positive` (positiva) ou `focus` (neutra). As outras ficam cinza, sem cor definida.
- Ação principal **em cima** (layout vertical) ou **à direita** (horizontal).
- Não fazer perguntas de sim/não; os botões dizem a ação ("Apagar", "Cancelar").

O Designer tem um modelo de diálogo que já nasce assim, e o Verificador acusa dois botões coloridos ou rótulos "Sim/Não".

---

## 8. Ícones

**Ícone do app:** formas geométricas simples (fundo colorido + pictograma plano "flutuando"), com dobra opcional (polígono branco ou preto com 1–10% de opacidade). Grade com linhas a cada 4 px. Sombras: `rgba(0,0,0,0.1)` a 2 px com 1% de desfoque e `rgba(0,0,0,0.4)` a 4 px com 10%. Destaque branco de 1 px no topo, exceto em cores primárias claras. Gradiente só entre cores próximas. Kit: [ubuntu-icon-resource-kit](https://gitlab.com/cibersheep/ubuntu-icon-resource-kit).

**Ícones internos:** desenhados em **#808080** (o QML recolore), tela de **96 × 96 px com no mínimo 4 px de margem**, pontas de traço retas com +10° no topo dos traços verticais, diagonais a 45°, setas de navegação em chevron e 50% de opacidade para status.

**No Designer:** o seletor de ícone lista os nomes do tema Suru (`delete`, `edit`, `back`, `settings`, `info`, `message`…) e gera `Icon { name: "…" }`. Assim o ícone acompanha o tema, em vez de virar um arquivo de imagem.

---

## 9. Acessibilidade, entrada e textos

- O app deve funcionar com **qualquer combinação de toque, mouse e teclado**. Menus de contexto respondem a deslizar ou toque longo, a clique direito e à tecla MENU.
- Todo texto visível passa por `i18n.tr()` (o gerador já faz isso).
- Paleta para daltônicos, alto contraste e fonte ajustável estão **planejados** pela UBports, mas ainda não existem.

---

## 10. Verificador de padrões (no Designer)

Painel "Padrões" com avisos clicáveis, que selecionam o elemento. **Nada bloqueia o export**: são recomendações, cada uma com link para a seção deste documento.

| Regra | Nível |
|---|---|
| Medida em px onde caberia gu | aviso |
| Tamanho de fonte em px/pt em vez de `textSize` | aviso |
| Cor fixa onde existe papel do tema equivalente | aviso |
| Duração de animação numérica em vez de `LomiriAnimation.*` | aviso |
| `StandardEasingReverse` em animação de entrada | aviso |
| Diálogo com mais de uma ação colorida ou botões "Sim/Não" | aviso |
| Mais de 6 ações no header, ou `navigationActions` definido | aviso |
| Mais de um BottomEdge na página | erro |
| Texto visível sem `i18n.tr()` (via QML extra) | aviso |
| Contraste de texto abaixo de 4,5:1 (critério do uStudio) | informação |
| SVG com `sourceSize` relativo | aviso |

As regras ficam em `rules/*.toml`, como o catálogo: adicionar uma regra nova não exige mexer no código.

As regras da **loja** (OpenStore: app-id, metadados, hooks, apparmor, desktop, ícone) moram no Verificador da loja (`ustudio_core::loja`, seção "Loja" do mesmo painel) e estão decididas na Q3 do [README.md](README.md#questões-da-suíte-todas-decididas): cada violação aponta `arquivo:linha`.

### Tema próprio do uStudio (M9.1)

Estes padrões valem para **os apps que o uStudio edita**. A ferramenta em si usa o Tema Global (`crates/ustudio-app/qml/Estilo.qml`, trava `estilo` no Rust), com duas divergências decididas: (a) aubergine `#2C001E` (`estilo.marca`) como identidade do uStudio, só no trilho lateral e na faixa do Início; as superfícies de trabalho seguem o cinza SuruDark em camadas (`fundo`, `fundoBarra`, `fundoCanvas`, `campo`, `cartao`, `linha`) e o laranja `#E95420` é o acento único (botão primário, seleção, foco, aba ativa); (b) tipografia e raios centralizados em `px` nos tokens (`tamanhoMiudo/Medio/Grande/Titulo`, `raioPequeno/Medio/Grande`), porque o `textSize` e o `radius` nomeado só existem nos componentes Lomiri — mapa com o §5: 11→Small, 13→Medium, 16→Large, 22→XLarge. Todos os QML da ferramenta só usam `estilo.*`.

---

## 11. Lacunas da documentação oficial

Estes pontos ficam para conferir no código-fonte do Lomiri UI Toolkit ou para perguntar à comunidade:

1. Hex de `purple` e os valores de cada papel do tema no Ambiance e no SuruDark.
2. Medidas reais de `radius` small/medium/large.
3. Parâmetros das curvas `StandardEasing` e `StandardEasingReverse`.
4. O x-large no desktop: 28 px (HIG) ou 34 px (API)?
5. Valor do xx-small.
6. A lista completa de ícones do tema Suru (docs.ubports.com/projects/icons/).
