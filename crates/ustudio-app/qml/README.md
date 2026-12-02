# ustudio-app/qml

## Overview
UI do Designer em QML (Lomiri/QtQuick): `main.qml` monta a janela com os painéis, cada `*.qml` é um painel burro que lê/escreve via o QObject ponte exposto pelo Rust (`ponte`, `ponte_amb`, `ponte_conf`, `ponte_cons`, `ponte_disp`, `ponte_inicio`). Lógica pesada mora em `../src/README.md`; aqui só exibição, interação e navegação.

## Interface

- [Idioma (singleton da ponte)](../src/ponte_idioma.rs) — todo texto visível passa por `Idioma.tr("…")` (frase com partes: `Idioma.tr("… %1 …").arg(x)`); mensagem do núcleo é mostrada com `Idioma.msg(texto)`, que traduz por molde sem mudar o texto que o QML compara (tradução no `traducoes/en.toml`; as suítes usam a imitação em `tests/qml/stubs`)
- [main.qml:iniciarArrasto / moverArrasto / terminarArrasto](main.qml) — drag do canvas (`arrastoTipo`, `fonte`, `modo`, `aparelhoCanvas`)
- [main.qml:perfisCanvas](main.qml) — perfis do aparelho do canvas
- [main.qml:escolherVersaoUT](main.qml) — seletor da versão do UT (`versaoUT` via `ponte.versao_ut()`; troca grava o `framework` no `manifest.json`)
- [Inicio.qml:ponte / inicio / linhas / erro](Inicio.qml) — recentes e novo projeto (`aoNovo`, `aoModelo`, `aoAmbiente`)
- [Paginas.qml:criar / renomear / renomearComp](Paginas.qml) — páginas e componentes (`ponte`, `atual`, `editando`; ⌂ laranja = `ponte.pagina_inicial`)
- [Storyboard.qml:nos / setas / alertas / pos](Storyboard.qml) — mapa de páginas (`ponte`, `camada`, `lista`, `janela`)
- [Propriedades.qml:ponte / camada / codigo / aba](Propriedades.qml) — painel de propriedades (`revisao`, `temaBase`, `unidade`)
- [Paleta.qml:pairar](Paleta.qml) — paleta de componentes (`ponte`, `janela`, `fichaPeca`)
- [Arvore.qml:ponte](Arvore.qml) — árvore `id · Tipo · linha` (`carregarFechados`/`salvarFechados` via `ponte.arvore_fechados()`/`arvore_gravar()`, por página no `designer.json`)
- [Busca.qml:ponte](Busca.qml) — busca no canvas
- [Chave.qml:ligado](Chave.qml) — interruptor visual (`ligado`, sinal `alternado`, sem ponte)
- [Codigo.qml:ponte](Codigo.qml) — editor de código (`codigo_ler`, `codigo_arquivo`)
- [Configuracoes.qml:ponte](Configuracoes.qml) — configurações via `ponte` genérica (tipo QML `PonteConfig`; `valor`, `definir`)
- [Console.qml:ponte](Console.qml) — console, processos e shell via `ponte` genérica (tipo QML `PonteConsole`; `ler`, `ir_para`, `processos_*`)
- [Dispositivos.qml:ponte](Dispositivos.qml) — emulador e imagens via `ponte` genérica (tipo QML `PonteDispositivos`; `listar`)
- [Emulador.qml:ponte](Emulador.qml) — controles do emulador (ligar, toque, tecla, giro)
- [Ambiente.qml:ponte](Ambiente.qml) — checagens do host via `ponte` genérica (tipo QML `PonteAmbiente`; `verificar`, `telemetria_projetos`)
- [Avisos.qml:ponte](Avisos.qml) — centro de avisos (`avisos`, `dispensar_aviso`)
- [Tema.qml:buscou / escolherTema](Tema.qml) — editor de tema (`tema_cores_app`, `tema_definir`, `tema_prontas`, `tema_aplicar_pronta`, `tema_renomear`, `tema_paleta_aplicar`)
- [Estilo.qml:larguraDobra](Estilo.qml) — tokens de estilo do Designer
- [Funcoes.qml:ponte](Funcoes.qml) — funções/gestos/navegação (`adicionar_funcao`, `adicionar_gesto`)
- [Padroes.qml:ponte](Padroes.qml) — padrões da loja (`padroes`, `corrigir_padrao`, `ignorar_padrao`)
- [Dialogo.qml:titulo](Dialogo.qml) — casca de diálogo (`titulo`, `conteudo`, `acoes`, sinal `pedeFechar`, sem ponte)
- [FonteProjeto.qml:usar](FonteProjeto.qml) — fonte de `assets/` na peça de texto (`ponte.usar_fonte`, reseleciona pela chave nova)
- [Estados.qml:criar / animar](Estados.qml) — estado da peça (`vincular_estado`) e transição `*`→`*` com duração do Lomiri (`vincular_transicao`)
- [Dados.qml:ligarLista / buscar / lembrar](Dados.qml) — seção Dados do painel: ListView ← arquivo de `assets/` (`vincular_modelo`); resposta de um GET no `text`/`model` ao abrir (`vincular_requisicao` + `vincular_conexao`); botão envia o texto de um campo quando houver conexão (`enviar_quando_online`); valor lembrado no banco local (`vincular_chave` + `vincular_persistencia`, grava o padrão se falta)
- [Propriedades.qml:prever](Propriedades.qml) — prévia ao vivo em memória por tecla (`descartarPrevia`, `previaConfirmada`, `previaPara`, ponto `◌`; nunca grava)
- [Propriedades.qml:gravarCor / reverterCor](Propriedades.qml) — pin com vínculo deslocado via `ponte.destacar_*`; revert restaura e apaga a linha
- [Propriedades.qml:Lado](Propriedades.qml) — campos de margem/recuo com chave capturada no nascimento e `gravado` local; entram em `pendentes` para gravar na troca de seleção
- [CampoTexto.qml:previa](CampoTexto.qml) — sinal por tecla (`accepted`/`parou` continuam os únicos que gravam)
- [main.qml:carregador](main.qml) — `onLoaded` descarta a prévia (recarga rebuilda do arquivo)
- [Seletor.qml / Escolha.qml / CampoTexto.qml / BotaoPlano.qml / ItemMenu.qml / Secao.qml / Marcador.qml / IconeAlinhamento.qml](Seletor.qml) — controles compartilhados
- [ModoTeste.qml / NovoProjeto.qml / Paginas.qml / SelectionLayer.qml](ModoTeste.qml) — modos e camadas do canvas
- [BarraAparelho.qml / TecladoPrevia.qml](BarraAparelho.qml) — barras flutuantes do Canvas (aparelho, girar, moldura, teclado, tema, câmera) e o teclado de prévia
- [SelectionLayer.qml:duploCliqueEm](SelectionLayer.qml) — duplo clique na instância abre o componente (`ponte.componente("abrir")`); peça da paleta é ignorada
- [SelectionLayer.qml:escolher](SelectionLayer.qml) — clique numa peça de dentro da instância trava na instância (`ehComponente` via `ponte.componentes_projeto()`); a raiz da página nunca trava
- [Codigo.qml:destacarSelecao](Codigo.qml) — linha do selecionado marcada (`estilo.selecao`, sem reler o arquivo); última edição salva pisca 3 vezes (`piscarEdicao`)

## Invariants
- Painéis nunca parseiam QML nem tocam o disco; toda mutação passa pelos invokables da ponte e volta como `QString` (`"ok|…"` ou `"erro: …"`).
- Cada painel recebe a ponte por `property var ponte: null` e deve tolerar ponte nula (ex.: `ponte ? ponte.versao : 0` em [Tema.qml:valores](Tema.qml)).
- `main.qml` é o único que conhece o layout (dobra via `estilo.larguraDobra`); painéis não reposicionam vizinhos.

## Side Effects
- Nenhum direto (UI declarativa); efeitos (QEMU, SSH, clickable, escrita de `.qml`) acontecem no Rust quando o QML invoca a ponte.

## Verification
- Run: `cargo test`
