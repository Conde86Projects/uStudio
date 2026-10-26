# uStudio: estúdio de apps para Ubuntu Touch

> Status: **rascunho para revisão** · 2026-10-20 · roda em **Linux**

O uStudio junta três coisas que hoje não existem juntas para quem faz apps de Ubuntu Touch:

1. **Designer**: abre **o seu código QML** e permite editá-lo visualmente. Você clica num botão e troca a cor no painel ao lado, ou arrasta um componente novo para a tela, e o seu arquivo `.qml` é alterado na hora, do jeito que você escreveria à mão. Também liga as páginas num storyboard no estilo Figma.
2. **Emulador**: dispositivos virtuais com o perfil dos aparelhos recomendados. Liga o Ubuntu Touch de verdade (Lomiri) numa VM, e o ▶ Rodar roda exatamente o código que está no disco.
3. **Console**: mostra os **comandos** que o uStudio roda (clickable, instalação, inicialização) e os **logs** do app, com links para a linha do código.

**Princípios:**
- **O código é a fonte da verdade.** Não existe um formato próprio que depois é "exportado": o projeto é um projeto clickable comum, e o Designer, o seu editor de texto e o git trabalham nos mesmos arquivos.
- **Tudo tem nome.** Todo componente na tela mostra o `id` e o tipo (`enterButton · Button`), e um clique leva à linha do código.
- **Padrões oficiais por padrão.** Cores, medidas, fontes e animações seguem o Suru ([padroes-ut.md](padroes-ut.md)), e um verificador avisa quando o app foge deles.

A referência de produto é o FlutterLow (`C:\Users\merli\Projetos\FlutterLow`): canvas de celular, paleta, storyboard calculado pelas funções, Modo Teste e busca. O uStudio reaproveita essas ideias para **QML + Lomiri UI Toolkit**, editando o código diretamente.

## Documentos

| Documento | Conteúdo |
|---|---|
| [designer.md](designer.md) | Spec do Designer: como cada edição visual vira edição no seu `.qml`, catálogo, cores, storyboard, versões do UT |
| [padroes-ut.md](padroes-ut.md) | Padrões oficiais do Ubuntu Touch (cores, formas, medidas, fontes, movimento, navegação, ícones) e o Verificador de padrões |
| [emulador.md](emulador.md) | Spec do emulador: VM QEMU/KVM, imagens, toque, instalação e logs |
| [dispositivos.md](dispositivos.md) | Perfis dos 6 aparelhos com estrela do devices.ubuntu-touch.io e as versões do UT |
| [arquitetura.md](arquitetura.md) | Stack (Rust + QML/Lomiri), módulos, comandos, estrutura de pastas e testes |
| [telas.md](telas.md) | O app tela por tela: cada botão, painel e para onde ele leva |
| [propriedades.md](propriedades.md) | Cada componente no painel de Propriedades: seções, propriedades QML, controles, opções e padrões |
| [fluxos.md](fluxos.md) | Fluxogramas: navegação, ▶ Rodar, clique → cor → código, arrastar → inserção, ciclo de vida da VM, painel de Propriedades |

## Premissas (corrija antes de aprovarmos)

1. **Linux é a plataforma do uStudio** (Ubuntu 24.04+ / Debian 13+, x86_64). Windows e macOS ficam fora. No Linux temos KVM e virgl, o que resolve o maior risco do emulador (GPU).
2. **Backend em Rust e interface em QML com o Lomiri UI Toolkit**, ligados pelo [cxx-qt](https://github.com/KDAB/cxx-qt). O QML + Lomiri é o "Compose" nativo do Ubuntu Touch, e com ele o canvas mostra **os componentes reais**. Detalhes em [arquitetura.md](arquitetura.md).
3. O Designer edita **apps QML/JS feitos com o clickable**. Componentes de plugin C++ do próprio app aparecem como caixa cinza (o código continua editável).
4. O emulador usa **QEMU + KVM** com imagens amd64 da UBports (ubports-pdk). A imagem não é redistribuída.
5. O uStudio é **local, para um desenvolvedor, sem conta e sem nuvem**.

## Mapa de módulos

| Módulo | Responsabilidade | Depende de |
|---|---|---|
| `qml-source` | Lê `.qml` (tree-sitter-qmljs) no Documento QML com o trecho de cada objeto; aplica edições mínimas de texto; desfazer; observa a pasta | — |
| `ut-targets` | Tabela de versões do UT: imports, framework do clickable, componentes disponíveis | — |
| `catalog` | Componentes Lomiri (`catalog/*.toml`): propriedades, sinais, modelo de inserção, documentação | `ut-targets` |
| `style-rules` | Verificador de padrões (`rules/*.toml`) | `qml-source`, `catalog` |
| `device-profiles` | Perfis dos aparelhos | — |
| `templates` | Projeto novo e página nova (único ponto que "gera" arquivos) | `ut-targets` |
| `designer-ui` | Canvas (cópia instrumentada), Árvore, Propriedades, Storyboard, Busca, editor de código | `qml-source`, `catalog`, `style-rules`, `device-profiles` |
| `image-store` | Download, verificação e cache das imagens; overlays por dispositivo | — |
| `vm-runtime` | QEMU/KVM, QMP, energia, snapshots, entrada | `image-store`, `device-profiles` |
| `guest-bridge` | SSH para o convidado: instalar, abrir, logs, shell | `vm-runtime` |
| `build-runner` | Roda `clickable build` na pasta do projeto e registra cada comando no Console | — |
| `cli` | Binário `ustudio`, com tudo o que a interface faz | `vm-runtime`, `guest-bridge`, `build-runner`, `qml-source` |
| `app` | O app em QML (Lomiri): Designer + Dispositivos + Console | todos |

Ordem de construção (duas trilhas que só se juntam no final):

```
Trilha A (Designer):  qml-source, ut-targets → catalog, templates → style-rules → designer-ui
Trilha B (Emulador):  device-profiles, image-store → vm-runtime → guest-bridge → cli
Junção:               build-runner → "▶ Rodar" no app
```

As duas trilhas são independentes até a junção. Cada uma é útil sozinha: o Designer edita projetos que você roda num aparelho real, e o emulador roda qualquer `.click`.

## Roadmap

| Marco | Entrega | Pronto quando |
|---|---|---|
| **M0 — Provas de conceito** | Script do emulador + canvas mínimo | Lomiri boota no KVM; um `.click` QML instala e abre; o toque funciona; uma página QML real carrega no canvas com seleção por clique |
| **M1 — Motor de edição** | `qml-source` + CLI `ustudio edit` (set-prop, insert, move, delete, rename) | Todas as operações rodam em apps reais da OpenStore sem mudar nenhum byte fora do trecho editado |
| **M2 — Designer** | Canvas, Árvore, Propriedades, paleta, cores, storyboard, editor de código, Verificador | Abrir um projeto existente, trocar cores e arrastar componentes sem tocar no editor de texto |
| **M3 — Emulador no app** | Dispositivos, ligar/desligar, Console e logs | Criar o "Fairphone 5 virtual" e ver a tela de bloqueio sem terminal |
| **M4 — Rodar** | ▶ no Designer: compila, instala, abre e segue os logs | Do clique até o app aberto em ≤ 20 s |
| **M5 — Extras** | Rotação, sensores simulados, vários dispositivos, AdaptivePageLayout | — |

## Questões da suíte (todas decididas)

1. **Nome**: ~~"uStudio" já é o nome definitivo? Ele aparece no pacote, no binário e no app-id.~~ → **decidido no M8.5 ([#47](https://github.com/Conde86Projects/uStudio/issues/47)): `uStudio` mantido**. O nome aparece no pacote `.deb` (`ustudio`), nos binários (`ustudio` + `ustudio-app`) e no atalho (`ustudio-app.desktop`), todos já instalados pelo M7.3. O `app-id` reverso `nome.autor` vale só para **os apps que o uStudio cria** (`ustudio check` + `projeto::criar` exigem `nome.autor` em minúsculas): o uStudio em si é programa de host, não app da loja, então não carrega app-id. Trocar o nome agora quebraria pacote, binários e atalho sem ganho.
2. **Distribuição no Linux**: ~~`.deb`, Flatpak ou AppImage?~~ → **decidido no M7.3 ([#39](https://github.com/Conde86Projects/uStudio/issues/39)): `.deb`** (`packaging/deb/`: binários `ustudio` + `ustudio-app`, atalho e ícone; instala e desinstala limpo no 24.04). Flatpak segue descartado (complica `/dev/kvm` e o Docker do clickable); AppImage é o fallback se o `.deb` não servir.
3. **Publicação na OpenStore**: ~~o Verificador deve incluir as regras da loja (ícone, apparmor, nome)?~~ → **decidido no M8.5 ([#47](https://github.com/Conde86Projects/uStudio/issues/47)): sim, e incluídas**. O Verificador da loja (`ustudio_core::loja`, `ustudio check <pasta>`, seção "Loja" no painel Padrões) trava 7 regras antes da publicação, cada violação apontando `arquivo:linha`: manifesto presente e em JSON válido (`loja-manifest`); app-id no reverso `nome.autor` (`loja-nome`); metadados obrigatórios `title`, `description`, `version` N.N.N, `maintainer`, `framework`, `architecture` (`loja-metadados`); ao menos um hook com `apparmor` + `desktop` (`loja-hooks`); apparmor em JSON válido com `policy_groups` e `policy_version` (`loja-apparmor`); desktop `.desktop` com `[Desktop Entry]`, `Name`, `Exec`, `Icon`, `Type` (`loja-desktop`); e o ícone apontado pelo `Icon` existindo no disco (`loja-icone`). Projeto novo (`projeto::criar`) já nasce com app-id válido; os hooks entram no fluxo de criação seguinte, e o Verificador guia o que falta. Nada do motor toca no app de consulta (D1/D4).
