# Estrutura livre: abrir apps reais sem `qml/pages`

> Estado: **passos 1 a 4 e 6 feitos** (2026-11-30); aceitação (7) feita por captura
> em tela virtual: os seis apps abrem no Designer. Falta a janela real e o Mapa nos apps. Versão alvo: **0.5.0**. Origem: issue
> #16 do GitLab (Danfro): nenhum app real usa `qml/pages`.

## O que os apps reais fazem

Seis apps clonados (tedit e ActivityTracker do Danfro, UT Tweak Tool, e os core
apps Calculator, Clock e Notes):

| App | Raiz dos QML | Onde ficam as páginas (raiz `Page`) |
|---|---|---|
| tedit | `qml/` | `qml/ui/` |
| ActivityTracker | `qml/` | soltas em `qml/` |
| Calculator | `app/` | `app/ui/` |
| Clock | `app/` | `app/alarm/`, `app/timer/`, `app/worldclock/`… |
| Notes | `src/app/qml/` | `ui/`, `ui/settings/` |
| UT Tweak Tool | `src/app/qml/` | poucas; abas de `Flickable`/`ListItem` |

1. Ninguém usa `qml/pages`.
2. A raiz dos QML nem sempre é `qml/`.
3. Páginas em várias pastas e níveis.
4. Telas sem `Page` na raiz (abas, componentes próprios).

## Regra nova

- **Raiz dos QML** = pasta do arquivo de entrada: o `.qml` citado no `.desktop`
  (`Exec=… qml/Main.qml`), senão o `Main.qml` mais raso, senão o arquivo com
  `MainView` na raiz. Sem nada disso: `qml/` (como hoje).
- **Página** = qualquer `.qml` sob a raiz com `Page` na raiz, em qualquer pasta. Os
  arquivos ficam onde estão. A lista mostra o caminho relativo (`alarm/AlarmPage.qml`).
- **Projeto novo** do uStudio continua criando `qml/pages` (é só uma pasta como outra).
- **Página nova** pelo Mapa/Páginas nasce na pasta da página de origem (ou na pasta
  das outras páginas).
- **Navegação**: `Qt.resolvedUrl("X.qml")` é relativo à pasta do arquivo que o
  escreve; o Mapa resolve e escreve assim.

## Passos

1. **Core**: `raiz_qml(projeto)` e `paginas(raiz)` (recursivo, raiz `Page`), com
   testes em árvores como as da tabela.
2. **Abrir projeto e staging**: `main.rs`, `projeto::abrir`, `stage::preparar` e
   `trocar_origem` usam a raiz achada; chave das páginas pelo caminho relativo quando
   precisar (o staging já faz isso para nomes repetidos).
3. **Páginas, Mapa e rotas**: listar, abrir, criar, renomear, ligar/desligar,
   variáveis, código, console (`ir_para`), recentes e miniaturas sem `qml/pages`.
4. **Importar as páginas**: deixa de ser oferecido; apagar o que for só dele.
5. **Rodar/empacotar**: conferir que não supõem `qml/pages`.
6. **Doc** (`doc/telas.md`, README) e mensagem de erro nova ("nenhum `.qml` com
   `Page` na raiz em <raiz>").
7. **Aceitação**: abrir os seis apps acima de verdade (Wayland), anotar o que abre,
   o que não aparece no canvas (módulos C++) e por quê.

## Fora do escopo (por enquanto)

- Tela sem `Page` na raiz (abas `Flickable`, base própria `BasePage`): abre como
  componente, não como página.
- Interface inteira dentro do `Main.qml` (páginas inline).
- Módulos C++ do app no canvas.
