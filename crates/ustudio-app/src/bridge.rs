//! Ponte Rust↔QML do Designer (M2): `Ponte` com a página e a versão.
//!
//! T28: páginas. T29: seleção e mover com tolerância (o inserir da paleta
//! chega na T31, mas o protocolo `"ok|chave|rotulo"` já vale aqui).

#[cxx_qt::bridge]
pub mod ponte {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das propriedades.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `Ponte`.
        #[qobject]
        #[qml_element]
        /// URL `file://` do `Host.qml` instrumentado (o `Loader` carrega).
        #[qproperty(QString, pagina)]
        /// Versão do staging (`v<N>`); a casca recarrega quando muda.
        #[qproperty(i32, versao)]
        /// Erro de abertura (`""` = projeto abriu).
        #[qproperty(QString, erro_inicial)]
        /// Páginas (`qml/pages`), separadas por `\n`.
        #[qproperty(QString, paginas)]
        /// Página aberta (só o arquivo).
        #[qproperty(QString, pagina_atual)]
        /// Página inicial do projeto (`initialPage`, só o arquivo; `""` sem).
        #[qproperty(QString, pagina_inicial)]
        type Ponte = super::PonteRust;

        /// Chegou aviso (`"id|nivel|origem|texto"`): a UI mostra o banner.
        #[qsignal]
        fn aviso_chegou(self: Pin<&mut Self>, linha: QString);

        /// Histórico (`"id|nivel|origem|texto"`, um por linha).
        #[qinvokable]
        fn avisos(self: Pin<&mut Self>) -> QString;

        /// Dispensa aviso (`"ok"` ou `"erro: sem aviso"`).
        #[qinvokable]
        fn dispensar_aviso(self: Pin<&mut Self>, id: QString) -> QString;

        /// Abre a página no canvas (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn abrir_pagina(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Abre o projeto no canvas (`"ok|Pagina.qml"` ou `"erro: …"`).
        #[qinvokable]
        fn abrir_projeto(self: Pin<&mut Self>, caminho: QString) -> QString;

        /// Importa as páginas soltas em `qml/` para `qml/pages` e abre o
        /// projeto (`"ok|Pagina.qml"` ou `"erro: …"`).
        #[qinvokable]
        fn importar_projeto(self: Pin<&mut Self>, caminho: QString) -> QString;

        /// Pasta do projeto aberto no canvas (`""` sem projeto).
        #[qinvokable]
        fn raiz_aberta(self: Pin<&mut Self>) -> QString;

        /// Subpastas para o seletor do Abrir… (`"ok|abs|sub…"` ou `"erro: …"`).
        #[qinvokable]
        fn pastas(self: Pin<&mut Self>, caminho: QString) -> QString;

        /// Marca a página inicial (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn marcar_inicial(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Rótulo da chave (`""` se a chave é ruína).
        #[qinvokable]
        fn descrever(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Insere o componente no (pai, índice visual): `"ok|chave|rotulo"`.
        #[qinvokable]
        fn inserir(self: Pin<&mut Self>, pai: QString, indice: i32, componente: QString)
            -> QString;

        /// Move o objeto para o (pai, índice visual): mesmo protocolo.
        #[qinvokable]
        fn mover(self: Pin<&mut Self>, objeto: QString, pai: QString, indice: i32) -> QString;

        /// Índice visual de soltar (`-1` = fora da tolerância).
        #[qinvokable]
        fn indice_soltar(self: Pin<&mut Self>, caixas: QString, ponto: f64, margem: f64) -> i32;

        /// Árvore da página (`"prof|chave|rotulo"`, uma por linha).
        #[qinvokable]
        fn arvore(self: Pin<&mut Self>) -> QString;

        /// Nós recolhidos da Árvore na página atual (`"ok|m1\nm2"`).
        #[qinvokable]
        fn arvore_fechados(self: Pin<&mut Self>) -> QString;

        /// Guarda os recolhidos da Árvore (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn arvore_gravar(self: Pin<&mut Self>, marcas: QString) -> QString;

        /// Busca global (`"pagina|chave|rotulo|motivo"`, uma por linha).
        #[qinvokable]
        fn busca(self: Pin<&mut Self>, consulta: QString) -> QString;

        /// Para o Rodar (`"ok|…"` ou `"erro: …"`).
        #[qinvokable]
        fn parar(self: Pin<&mut Self>) -> QString;

        /// Empacota com `clickable build` destacado (`"ok|log"` ou `"erro: …"`).
        #[qinvokable]
        fn empacotar(self: Pin<&mut Self>) -> QString;

        /// Estado do empacotar (`"empacotando"`, `"pronto|código|cauda"` ou `""`).
        #[qinvokable]
        fn empacotar_estado(self: Pin<&mut Self>) -> QString;

        /// Para o empacotar (`"ok|…"` ou `"erro: …"`).
        #[qinvokable]
        fn parar_empacotar(self: Pin<&mut Self>) -> QString;

        /// Gera o trio de manifestos do Ubuntu Touch na raiz do projeto
        /// aberto (M33.1: `"ok|manifest.json,…"` ou `"erro: …"`).
        #[qinvokable]
        fn gerar_manifestos(
            self: Pin<&mut Self>,
            app_id: QString,
            nome: QString,
            descricao: QString,
            versao: QString,
            mantenedor: QString,
            framework: QString,
        ) -> QString;

        /// Cores do app no claro e no escuro (`"nome|claro|escuro"`, uma
        /// por linha).
        #[qinvokable]
        fn tema_cores_app(self: Pin<&mut Self>) -> QString;

        /// Grava cores do app (registros `nome|claro|escuro` por U+001E)
        /// num passo só (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn tema_definir(self: Pin<&mut Self>, registros: QString) -> QString;

        /// Paletas prontas do painel de Tema (`"nome|#primaria"`).
        #[qinvokable]
        fn tema_prontas(self: Pin<&mut Self>) -> QString;

        /// Grava a paleta pronta (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn tema_aplicar_pronta(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Duplica o componente logo depois dele (`"ok|chave"` ou `"erro: …"`).
        #[qinvokable]
        fn duplicar(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Envolve o componente num Column, Row ou Item (`"ok|chave"` ou
        /// `"erro: …"`).
        #[qinvokable]
        fn envolver(self: Pin<&mut Self>, chave: QString, tipo: QString) -> QString;

        /// O bloco QML do componente, para copiar (ou `"erro: …"`).
        #[qinvokable]
        fn trecho(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Renomeia a cor e os usos (`"ok|novo"` ou `"erro: …"`).
        #[qinvokable]
        fn tema_renomear(self: Pin<&mut Self>, antigo: QString, novo: QString) -> QString;

        /// Tema base (`"Ambiance"`, `"SuruDark"` ou "").
        #[qinvokable]
        fn tema_base(self: Pin<&mut Self>) -> QString;

        /// Grava o tema base (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn definir_base(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Versão do UT do projeto (`"24.04"`, `"20.04"` ou "").
        #[qinvokable]
        fn versao_ut(self: Pin<&mut Self>) -> QString;

        /// Troca a versão do UT (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn definir_versao_ut(self: Pin<&mut Self>, versao: QString) -> QString;

        /// Aplica a paleta customizada (M28.1, `"ok|token,token"` ou `"erro: …"`).
        #[qinvokable]
        fn tema_paleta_aplicar(
            self: Pin<&mut Self>,
            nome: QString,
            esquema: QString,
        ) -> QString;

        /// Abrir URL, Definir estado ou JavaScript livre no sinal (T3.5,
        /// `tipo` = `url`|`estado`|`js`; `"ok|chave|rotulo"` ou `"erro: …"`).
        #[qinvokable]
        fn acao(
            self: Pin<&mut Self>,
            chave: QString,
            sinal: QString,
            tipo: QString,
            valor: QString,
        ) -> QString;

        /// Fia o sinal à abertura/fechamento do diálogo (M30.2, `"ok|chave|rotulo"` ou `"erro: …"`).
        #[qinvokable]
        fn dialogo_acao(
            self: Pin<&mut Self>,
            chave: QString,
            sinal: QString,
            dialogo: QString,
            metodo: QString,
        ) -> QString;

        /// Avisos da página (`"chave|regra|mensagem|fix|mais"`, um por linha).
        #[qinvokable]
        fn padroes(self: Pin<&mut Self>) -> QString;

        /// Avisos da loja (`"arquivo:linha|regra|mensagem|mais"`, um por linha).
        #[qinvokable]
        fn loja(self: Pin<&mut Self>) -> QString;

        /// Corrige o aviso (`"ok|chave|rotulo"` ou `"erro: …"`).
        #[qinvokable]
        fn corrigir_padrao(self: Pin<&mut Self>, chave: QString, regra: QString) -> QString;

        /// Ignora o aviso aqui (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn ignorar_padrao(self: Pin<&mut Self>, chave: QString, regra: QString) -> QString;

        /// URL do `Main.qml` do staging (`"file://…"` ou `"erro: …"`).
        #[qinvokable]
        fn teste_fonte(self: Pin<&mut Self>) -> QString;

        /// Roda no alvo na janela do `aparelho`, ampliada para a tela do
        /// host (`largura`×`altura` em px) — `"ok|log"`,
        /// `"erro-sintaxe|…"` ou `"erro: …"`.
        #[qinvokable]
        fn rodar(self: Pin<&mut Self>, aparelho: QString, largura: i32, altura: i32) -> QString;

        /// Estado do Rodar (`"rodando"`, `"fechou|código|cauda"` uma vez, ou `""`).
        #[qinvokable]
        fn rodar_estado(self: Pin<&mut Self>) -> QString;

        /// Componentes do catálogo (`"tipo|rotulo|grupo|busca"`, um por
        /// linha; `busca` = outros nomes separados por vírgula).
        #[qinvokable]
        fn componentes(self: Pin<&mut Self>) -> QString;

        /// Ficha da paleta (`"descricao|doc|rótulos"`, `""` se não existe).
        #[qinvokable]
        fn ficha(self: Pin<&mut Self>, tipo: QString) -> QString;

        /// Propriedades editáveis da chave, uma por linha:
        /// `"nome|rotulo|tipo|secao|controle|opcoes|padrao|forma|atual"`.
        #[qinvokable]
        fn propriedades(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Define a propriedade (valor cru do painel): `"ok|chave|rotulo"`.
        #[qinvokable]
        fn definir(self: Pin<&mut Self>, chave: QString, nome: QString, texto: QString) -> QString;

        /// Registro de detach do slot (`"ok|ligacao|literal"`, `"ok||"` sem
        /// registro, ou `"erro: …"`).
        #[qinvokable]
        fn destacar_ler(
            self: Pin<&mut Self>,
            arquivo: QString,
            chave: QString,
            nome: QString,
        ) -> QString;

        /// Grava o detach do slot (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn destacar_gravar(
            self: Pin<&mut Self>,
            arquivo: QString,
            chave: QString,
            nome: QString,
            ligacao: QString,
            literal: QString,
        ) -> QString;

        /// Remove o detach do slot (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn destacar_reverter(
            self: Pin<&mut Self>,
            arquivo: QString,
            chave: QString,
            nome: QString,
        ) -> QString;

        /// Posição no pai (`h`: esquerda/centro/direita/preencher/nenhum,
        /// `v`: topo/meio/base/preencher/nenhum, `""` mantém): `"ok|chave|rotulo"`.
        #[qinvokable]
        fn posicionar(self: Pin<&mut Self>, chave: QString, h: QString, v: QString) -> QString;

        /// Só em `celular`, `tablet` ou `todos`: `"ok|chave|rotulo"`.
        #[qinvokable]
        fn so_em(self: Pin<&mut Self>, chave: QString, qual: QString) -> QString;

        /// Renomeia o `id:` do objeto (`"ok|chave|rotulo"` ou `"erro: …"`).
        #[qinvokable]
        fn renomear_id(self: Pin<&mut Self>, chave: QString, novo: QString) -> QString;

        /// Apaga a linha da propriedade (`"ok|chave|rotulo"` ou `"erro: …"`).
        #[qinvokable]
        fn remover(self: Pin<&mut Self>, chave: QString, nome: QString) -> QString;

        /// Exclui o componente da página (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn excluir(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Sinais do tipo do objeto (um por linha).
        #[qinvokable]
        fn sinais(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Cria o handler vazio do sinal: `"ok|chave|rotulo"`.
        #[qinvokable]
        fn adicionar_funcao(self: Pin<&mut Self>, chave: QString, sinal: QString) -> QString;

        /// Fia o gesto capturando os parâmetros do catálogo (M32.2,
        /// `"ok|chave|rotulo"` ou `"erro: …"`).
        #[qinvokable]
        fn adicionar_gesto(self: Pin<&mut Self>, chave: QString, sinal: QString) -> QString;

        /// Mapa editável: liga o botão à página (troca o `push`): `"ok|chave|rotulo"`.
        #[qinvokable]
        fn ligar_pagina(
            self: Pin<&mut Self>,
            chave: QString,
            sinal: QString,
            pagina: QString,
        ) -> QString;

        /// Mapa editável: tira do botão a navegação para a página: `"ok|chave|rotulo"`.
        #[qinvokable]
        fn desligar_pagina(
            self: Pin<&mut Self>,
            chave: QString,
            sinal: QString,
            pagina: QString,
        ) -> QString;

        /// Mapa editável: declara `property <tipo> <nome>` na raiz da página: `"ok|nome"`.
        #[qinvokable]
        fn criar_variavel(self: Pin<&mut Self>, pagina: QString, nome: QString, tipo: QString) -> QString;

        /// Canvas: mostra o `Dialog` aberto (prévia só no staging): `"ok|id"`.
        #[qinvokable]
        fn abrir_dialogo(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Canvas: fecha a prévia do diálogo.
        #[qinvokable]
        fn fechar_dialogo(self: Pin<&mut Self>) -> QString;

        /// Mapa editável: tira a declaração da variável (`"ok|nome"`); recusa se ainda é usada.
        #[qinvokable]
        fn remover_variavel(self: Pin<&mut Self>, pagina: QString, nome: QString) -> QString;

        /// Mapa editável: liga a peça à variável da página dela (`acao`:
        /// alternar, verdadeiro, falso, somar, subtrair, zerar, limpar, valor):
        /// `"ok|chave|rotulo"`.
        #[qinvokable]
        fn ligar_variavel(
            self: Pin<&mut Self>,
            chave: QString,
            sinal: QString,
            variavel: QString,
            acao: QString,
        ) -> QString;

        /// Mapa editável: cria um Diálogo ou Folha inferior (`Dialog`|`BottomEdge`)
        /// na página e liga o botão a ele: `"ok|id"`.
        #[qinvokable]
        fn novo_overlay_ligado(self: Pin<&mut Self>, chave: QString, sinal: QString, tipo: QString) -> QString;

        /// Mapa editável: cria `NovaPagina.qml` e liga o botão a ela: `"ok|Arq.qml"`.
        #[qinvokable]
        fn nova_pagina_ligada(self: Pin<&mut Self>, chave: QString, sinal: QString) -> QString;

        /// Navegar/Voltar no handler: `"ok|chave|rotulo"` (`destino` é
        /// `Nome.qml` ou `voltar`).
        #[qinvokable]
        fn adicionar_navegar(
            self: Pin<&mut Self>,
            chave: QString,
            sinal: QString,
            destino: QString,
        ) -> QString;

        /// Mapa do storyboard (`pag|…`, `seta|…`, `alerta|…` por linha).
        #[qinvokable]
        fn storyboard(self: Pin<&mut Self>) -> QString;

        /// Miniatura da página (`file://…` do estagiado ou `"erro: …"`).
        #[qinvokable]
        fn miniatura(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Posições salvas do Storyboard (JSON ou `"erro: …"`).
        #[qinvokable]
        fn posicoes(self: Pin<&mut Self>) -> QString;

        /// Guarda a posição da caixa (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn guardar_posicao(self: Pin<&mut Self>, nome: QString, x: i32, y: i32) -> QString;

        /// Desfaz a última edição: `"ok|Arq.qml"`.
        #[qinvokable]
        fn desfazer(self: Pin<&mut Self>) -> QString;

        /// Refaz a última edição desfeita: `"ok|Arq.qml"`.
        #[qinvokable]
        fn refazer(self: Pin<&mut Self>) -> QString;

        /// Uma passada do observador (`igual`, `mudou Nome`, `quebrou …`).
        #[qinvokable]
        fn conferir(self: Pin<&mut Self>) -> QString;

        /// Cria a página e abre ela: `"ok|Arq.qml"`.
        #[qinvokable]
        fn criar_pagina(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Apaga a página e abre a que restou: `"ok|Arq.qml"`.
        #[qinvokable]
        fn apagar_pagina(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Os componentes (`qml/components/*.qml`), um por linha.
        #[qinvokable]
        fn componentes_projeto(self: Pin<&mut Self>) -> QString;

        /// Botão envia o texto de um campo quando houver conexão: `"ok|chave"`.
        #[qinvokable]
        fn enviar_quando_online(self: Pin<&mut Self>, chave: QString, url: QString, campo: QString) -> QString;

        /// Usa uma fonte de `assets/` na peça de texto: `"ok|chave nova"`.
        #[qinvokable]
        fn usar_fonte(self: Pin<&mut Self>, chave: QString, arquivo: QString) -> QString;

        /// Renomeia o componente e cada uso dele: `"ok|Novo.qml"`.
        #[qinvokable]
        fn renomear_componente(self: Pin<&mut Self>, nome: QString, novo: QString) -> QString;

        /// Componente: `acao` = criar, abrir, duplicar ou apagar (`"ok|Arq.qml"`, o
        /// aberto depois) ou quem_usa (lista separada por vírgula).
        #[qinvokable]
        fn componente(self: Pin<&mut Self>, acao: QString, nome: QString) -> QString;

        /// Duplica a página e abre a cópia: `"ok|NomeCopia.qml"`.
        #[qinvokable]
        fn duplicar_pagina(self: Pin<&mut Self>, nome: QString) -> QString;

        /// As páginas que abrem esta, separadas por vírgula ("" = nenhuma).
        #[qinvokable]
        fn quem_abre(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Onde o id do componente é usado (`"Arq.qml:12, …"`, "" = nenhum).
        #[qinvokable]
        fn usos_do_id(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Renomeia a página e cada `push` para ela: `"ok|Nova.qml"`.
        #[qinvokable]
        fn renomear_pagina(self: Pin<&mut Self>, nome: QString, novo: QString) -> QString;

        /// Cria o projeto (T2) e abre ele no canvas:
        /// `"ok|Inicial.qml|aviso"` (aviso vazio = aparelho combina).
        #[qinvokable]
        fn criar_projeto(
            self: Pin<&mut Self>,
            nome: QString,
            app_id: QString,
            versao_ut: QString,
            tema: QString,
            aparelho: QString,
            pasta: QString,
            modelo: QString,
        ) -> QString;

        /// Texto da página (`"erro: …"` se falhar).
        #[qinvokable]
        fn codigo_ler(self: Pin<&mut Self>) -> QString;

        /// Texto de outra página sem trocar a aberta (`"erro: …"` se falhar).
        #[qinvokable]
        fn codigo_ler_pagina(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Linha do objeto (-1 se ruína).
        #[qinvokable]
        fn codigo_linha(self: Pin<&mut Self>, chave: QString) -> i32;

        /// Chave na linha ("" se nenhum).
        #[qinvokable]
        fn codigo_objeto(self: Pin<&mut Self>, linha: i32) -> QString;

        /// Salva o texto (`"ok"` ou `"erro: …"` com a linha).
        #[qinvokable]
        fn codigo_salvar(self: Pin<&mut Self>, texto: QString) -> QString;

        /// Arquivos do projeto no Código (T3.8): `acao` = `listar`, `ler`,
        /// `salvar` ou `diff` (`"ok|…"` ou `"erro: …"`).
        #[qinvokable]
        fn codigo_arquivo(self: Pin<&mut Self>, acao: QString, arquivo: QString, texto: QString) -> QString;

        /// Lista as fontes indexadas (M34.1, sem recarregar: nenhum
        /// `.qml` muda na indexação): `"nome|assets/nome"`, uma por
        /// linha, ou `"erro: …"`.
        #[qinvokable]
        fn fontes(self: Pin<&mut Self>) -> QString;

        /// Lista os dados indexados (M35.1, sem recarregar: nenhum
        /// `.qml` muda na indexação): `"nome|assets/nome|formato|…"` ,
        /// uma por linha, ou `"erro: …"`.
        #[qinvokable]
        fn dados(self: Pin<&mut Self>) -> QString;

        /// Vincula o dado ao `model` da ListView com leitura na
        /// inicialização e delegate pelo esquema (M35.2):
        /// `"ok|chave|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_modelo(
            self: Pin<&mut Self>,
            chave: QString,
            fonte: QString,
        ) -> QString;

        /// Vincula o estado ao componente com `PropertyChanges` no alvo
        /// (M36.1): `"ok|chave|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_estado(
            self: Pin<&mut Self>,
            chave: QString,
            nome: QString,
            alvo: QString,
            mudancas: QString,
        ) -> QString;

        /// Vincula a transição ao componente com animação de tokens
        /// (M36.2): `"ok|chave|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_transicao(
            self: Pin<&mut Self>,
            chave: QString,
            de: QString,
            para: QString,
            animacao: QString,
        ) -> QString;

        /// Lista as chaves de persistência indexadas (M37.1, sem
        /// recarregar): um nome por linha, ou `"erro: …"`.
        #[qinvokable]
        fn chaves(self: Pin<&mut Self>) -> QString;

        /// Vincula a chave de persistência ao componente (M37.1):
        /// `"ok|chave|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_chave(self: Pin<&mut Self>, chave: QString, nome: QString) -> QString;

        /// Vincula a persistência da propriedade ao banco local (M37.2):
        /// `"ok|chave|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_persistencia(
            self: Pin<&mut Self>,
            chave: QString,
            nome: QString,
            propriedade: QString,
            tipo: QString,
        ) -> QString;

        /// Lista os endpoints de rede indexados (M38.1, sem recarregar):
        /// um nome por linha, ou `"erro: …"`.
        #[qinvokable]
        fn requisicoes(self: Pin<&mut Self>) -> QString;

        /// Vincula o endpoint ao componente (M38.1):
        /// `"ok|nome|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_requisicao(
            self: Pin<&mut Self>,
            chave: QString,
            nome: QString,
            url: QString,
            metodo: QString,
        ) -> QString;

        /// Lista as caixas de saída indexadas (M40.1, sem recarregar):
        /// um nome por linha, ou `"erro: …"`.
        #[qinvokable]
        fn outboxes(self: Pin<&mut Self>) -> QString;

        /// Vincula a caixa de saída ao componente (M40.1):
        /// `"ok|nome|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_outbox(
            self: Pin<&mut Self>,
            chave: QString,
            nome: QString,
            endpoint: QString,
        ) -> QString;

        /// Vincula a sincronia à caixa (M40.2):
        /// `"ok|nome|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_sincronia(self: Pin<&mut Self>, chave: QString, nome: QString) -> QString;

        /// Vincula a conexão ao componente (M38.2):
        /// `"ok|nome|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_conexao(
            self: Pin<&mut Self>,
            chave: QString,
            nome: QString,
            propriedade: QString,
            formato: QString,
        ) -> QString;

        /// Vincula o playback ao gatilho (M39.2):
        /// `"ok|id|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_playback(
            self: Pin<&mut Self>,
            chave: QString,
            midia: QString,
            metodo: QString,
        ) -> QString;

        /// Vincula a telemetria ao sensor (M41.2):
        /// `"ok|id|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_telemetria(
            self: Pin<&mut Self>,
            chave: QString,
            sensor: QString,
            canais: QString,
        ) -> QString;

        /// Vincula a câmera ao gatilho (M45.2):
        /// `"ok|id|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_camera(
            self: Pin<&mut Self>,
            chave: QString,
            camera: QString,
            destino: QString,
        ) -> QString;

        /// Vincula o rádio ao gatilho (M46.2):
        /// `"ok|id|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_bluetooth(
            self: Pin<&mut Self>,
            chave: QString,
            descoberta: QString,
        ) -> QString;

        /// Faz o componente vibrar ao ser clicado (M52.2): o `efeito` é o
        /// id de um `HapticsEffect` ou `ThemeEffect` da página;
        /// `"ok|id|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_haptico(
            self: Pin<&mut Self>,
            chave: QString,
            efeito: QString,
        ) -> QString;

        /// Vincula a escuta gestual ao componente (M49.2):
        /// `"ok|id|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_gesto(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Vincula o asset à propriedade com caminho relativo (M17.2):
        /// `"ok|chave|rotulo"` ou `"erro: …"`.
        #[qinvokable]
        fn vincular_asset(
            self: Pin<&mut Self>,
            chave: QString,
            nome: QString,
            fonte: QString,
        ) -> QString;

        /// Injeta as fontes indexadas no topo da Página (M34.2):
        /// `"ok|id,…"` ou `"erro: …"`.
        #[qinvokable]
        fn injetar_fontes(self: Pin<&mut Self>, chave: QString) -> QString;
    }
}

use cxx_qt_lib::QString;
use std::sync::OnceLock;

/// Erro de abertura vindo do `main` (antes do motor subir).
static ERRO_INICIAL: OnceLock<String> = OnceLock::new();

/// Guarda o erro de abertura para a casca mostrar.
pub fn definir_erro_inicial(erro: &str) {
    let _ = ERRO_INICIAL.set(erro.to_string());
}

/// Implementação Rust do `Ponte`.
pub struct PonteRust {
    pagina: QString,
    versao: i32,
    erro_inicial: QString,
    paginas: QString,
    pagina_atual: QString,
    pagina_inicial: QString,
}

impl Default for PonteRust {
    fn default() -> Self {
        // Sem pagina_url() aqui: o guarda já está preso (Mutex não
        // é reentrante; travar de novo no mesmo fio = deadlock).
        let (pagina, versao, paginas, pagina_atual, pagina_inicial) =
            match crate::stage::PRONTO.get().and_then(|m| m.lock().ok()) {
                Some(estado) => {
                    let pagina = format!(
                        "file://{}/v{}/Host.qml",
                        crate::stage::destino(),
                        estado.versao
                    );
                    let atual = estado
                        .pagina
                        .rsplit('/')
                        .next()
                        .unwrap_or(&estado.pagina)
                        .to_string();
                    match raiz_projeto(&estado.origem)
                        .and_then(|raiz| crate::projeto::abrir(&raiz).ok())
                    {
                        Some(projeto) => (
                            QString::from(&pagina),
                            estado.versao as i32,
                            QString::from(&projeto.paginas.join("\n")),
                            QString::from(&atual),
                            QString::from(&inicial_de(&projeto)),
                        ),
                        None => (
                            QString::from(&pagina),
                            estado.versao as i32,
                            QString::from(""),
                            QString::from(&atual),
                            QString::from(""),
                        ),
                    }
                }
                None => (QString::from(""), 0, QString::from(""), QString::from(""), QString::from("")),
            };
        let erro_inicial = ERRO_INICIAL.get().map(String::as_str).unwrap_or_default();
        PonteRust {
            pagina,
            versao,
            erro_inicial: QString::from(erro_inicial),
            paginas,
            pagina_atual,
            pagina_inicial,
        }
    }
}

/// A página que o Designer abre primeiro: a marcada com ⌂ ou a primeira.
fn inicial_de(projeto: &crate::projeto::Projeto) -> String {
    projeto
        .home
        .clone()
        .or_else(|| projeto.paginas.first().cloned())
        .unwrap_or_default()
}

/// Raiz do projeto: a origem é a pasta `qml`.
fn raiz_projeto(origem: &std::path::Path) -> Option<std::path::PathBuf> {
    origem.parent().map(|p| p.to_path_buf())
}

use core::pin::Pin;

impl ponte::Ponte {
    /// Histórico do centro (`"id|nivel|origem|texto"`, um por linha).
    pub fn avisos(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::notificacoes::ultimos())
    }

    /// Dispensa aviso (`"ok"` ou `"erro: sem aviso"`).
    pub fn dispensar_aviso(self: Pin<&mut Self>, id: QString) -> QString {
        match String::from(&id).trim().parse::<u64>() {
            Ok(id) if crate::notificacoes::dispensar_aviso(id) => QString::from("ok"),
            _ => QString::from("erro: sem aviso"),
        }
    }

    /// Pasta do projeto aberto no canvas (`""` sem projeto).
    pub fn raiz_aberta(self: Pin<&mut Self>) -> QString {
        let raiz = crate::stage::PRONTO
            .get()
            .and_then(|m| m.lock().ok())
            .and_then(|estado| raiz_projeto(&estado.origem))
            .map(|r| std::fs::canonicalize(&r).unwrap_or(r)); // como nos recentes
        QString::from(&raiz.map(|r| r.to_string_lossy().into_owned()).unwrap_or_default())
    }

    pub fn abrir_pagina(mut self: Pin<&mut Self>, nome: QString) -> QString {
        let nome = String::from(&nome);
        let raiz = match crate::stage::PRONTO
            .get()
            .and_then(|m| m.lock().ok())
            .and_then(|estado| raiz_projeto(&estado.origem))
        {
            Some(raiz) => raiz,
            None => return QString::from("erro: sessão de edição ausente"),
        };
        let projeto = match crate::projeto::abrir(&raiz) {
            Ok(projeto) => projeto,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        if !projeto.paginas.iter().any(|p| p == &nome) {
            return QString::from(&format!("erro: página fora de qml/pages: {nome}"));
        }
        match crate::stage::abrir_pagina(&format!("qml/pages/{nome}")) {
            Ok(()) => {
                self.as_mut()
                    .set_pagina(QString::from(&crate::stage::pagina_url()));
                self.as_mut().set_versao(crate::stage::versao_atual());
                self.as_mut().set_pagina_atual(QString::from(&nome));
                recarregar_lista(self.as_mut());
                QString::from("ok")
            }
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Abre o projeto no canvas (`"ok|Pagina.qml"` ou `"erro: …"`).
    ///
    /// Troca a origem do staging para a pasta do projeto; registra nos
    /// recentes (T1). Pasta apagada ou sem `clickable.yaml` recusa
    /// explicando, sem travar.
    pub fn abrir_projeto(mut self: Pin<&mut Self>, caminho: QString) -> QString {
        let caminho = String::from(&caminho);
        let raiz = std::path::PathBuf::from(&caminho);
        let projeto = match crate::projeto::abrir(&raiz) {
            Ok(projeto) => projeto,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let pagina = projeto
            .home
            .or_else(|| projeto.paginas.first().cloned())
            .unwrap_or_default();
        if pagina.is_empty() {
            // Páginas soltas em `qml/`: a tela oferece o Importar.
            let soltas = crate::projeto::importaveis(&raiz).len();
            if soltas > 0 {
                return QString::from(&format!("importar|{soltas}"));
            }
            return QString::from(
                "erro: sem páginas para abrir: o uStudio edita as páginas de qml/pages e este projeto não tem nenhuma (a interface está toda no Main.qml)",
            );
        }
        if let Err(e) = crate::stage::trocar_origem(&raiz.join("qml"), &format!("qml/pages/{pagina}")) {
            return QString::from(&format!("erro: {e}"));
        }
        recarregar(self.as_mut());
        recarregar_lista(self.as_mut());
        self.as_mut().set_pagina_atual(QString::from(&pagina));
        crate::recentes::tocar(&caminho);
        QString::from(&format!("ok|{pagina}"))
    }

    /// Importa as páginas soltas para `qml/pages` e abre o projeto.
    pub fn importar_projeto(self: Pin<&mut Self>, caminho: QString) -> QString {
        let raiz = std::path::PathBuf::from(String::from(&caminho));
        if let Err(e) = crate::projeto::importar(&raiz) {
            return QString::from(&format!("erro: {e}"));
        }
        self.abrir_projeto(caminho)
    }

    /// Subpastas para o seletor do Abrir… (`"ok|abs|sub…"` ou `"erro: …"`).
    pub fn pastas(self: Pin<&mut Self>, caminho: QString) -> QString {
        match crate::projeto::pastas_em(&String::from(&caminho)) {
            Ok((abs, filhas)) => {
                let mut r = format!("ok|{abs}");
                for f in filhas {
                    r.push('|');
                    r.push_str(&f);
                }
                QString::from(&r)
            }
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Marca a página inicial no Designer e no `Main.qml` (`"ok"` ou `"erro: …"`).
    pub fn marcar_inicial(mut self: Pin<&mut Self>, nome: QString) -> QString {
        let r = crate::stage::marcar_inicial(&String::from(&nome));
        if r == "ok" {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
        }
        QString::from(&r)
    }

    /// Rótulo da chave (`""` se a chave é ruína).
    pub fn descrever(self: Pin<&mut Self>, chave: QString) -> QString {
        let chave = String::from(&chave);
        match crate::stage::descrever_chave(&chave) {
            Some(rotulo) => QString::from(&rotulo),
            None => QString::from(""),
        }
    }

    /// Insere o componente no (pai, índice visual): `"ok|chave|rotulo"`.
    pub fn inserir(
        mut self: Pin<&mut Self>,
        pai: QString,
        indice: i32,
        componente: QString,
    ) -> QString {
        let r = crate::stage::inserir(
            &String::from(&pai),
            indice.max(0) as usize,
            &String::from(&componente),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Move o objeto para o (pai, índice visual): mesmo protocolo.
    pub fn mover(mut self: Pin<&mut Self>, objeto: QString, pai: QString, indice: i32) -> QString {
        let r = crate::stage::mover(
            &String::from(&objeto),
            &String::from(&pai),
            indice.max(0) as usize,
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Índice visual de soltar (`-1` = fora da tolerância).
    pub fn indice_soltar(self: Pin<&mut Self>, caixas: QString, ponto: f64, margem: f64) -> i32 {
        crate::stage::indice_soltar(&String::from(&caixas), ponto, margem)
    }

    /// Propriedades editáveis da chave
    /// (`"nome|rotulo|tipo|secao|controle|opcoes|padrao|forma|atual"`, uma por linha;
    /// opções com `,`).
    pub fn propriedades(self: Pin<&mut Self>, chave: QString) -> QString {
        let chave = String::from(&chave);
        match crate::stage::propriedades_de(&chave) {
            Ok(props) => QString::from(
                &props
                    .iter()
                    .map(|p| {
                        format!(
                            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
                            p.nome,
                            p.rotulo,
                            p.tipo,
                            p.secao,
                            p.controle,
                            p.opcoes.join(","),
                            p.padrao.replace('|', "/"),
                            p.forma,
                            // Quebra de linha vira o separador de registro
                            // (U+001E): as ações do cabeçalho são uma por linha.
                            p.atual.replace('\n', "\u{1e}")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Desfaz a última edição: `"ok|Arq.qml"`.
    pub fn desfazer(mut self: Pin<&mut Self>) -> QString {
        let r = crate::stage::desfazer();
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Refaz a última edição desfeita: `"ok|Arq.qml"`.
    pub fn refazer(mut self: Pin<&mut Self>) -> QString {
        let r = crate::stage::refazer();
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Uma passada do observador (`igual`, `mudou Nome`, `quebrou …`).
    pub fn conferir(mut self: Pin<&mut Self>) -> QString {
        let r = crate::stage::conferir();
        if r.starts_with("mudou ") {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
        }
        QString::from(&r)
    }

    /// Cria a página e abre ela: `"ok|Arq.qml"`.
    pub fn criar_pagina(mut self: Pin<&mut Self>, nome: QString) -> QString {
        let r = crate::stage::criar(&String::from(&nome));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
            if let Some(atual) = r.strip_prefix("ok|") {
                self.as_mut().set_pagina_atual(QString::from(atual));
            }
        }
        QString::from(&r)
    }

    /// Cria o projeto (T2) e abre ele no canvas (`"ok|Inicial.qml|aviso"`).
    pub fn criar_projeto(
        mut self: Pin<&mut Self>,
        nome: QString,
        app_id: QString,
        versao_ut: QString,
        tema: QString,
        aparelho: QString,
        pasta: QString,
        modelo: QString,
    ) -> QString {
        let versao_ut = String::from(&versao_ut);
        let Some(versao) = ustudio_core::versoes_ut::da_curta(&versao_ut) else {
            return QString::from(&format!("erro: versão do UT desconhecida: {versao_ut}"));
        };
        let framework = versao.framework;
        let pasta = match ustudio_core::sistema::expandir_til(&String::from(&pasta)) {
            Ok(p) => p.to_string_lossy().into_owned(),
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let params = crate::projeto::NovoProjeto {
            nome: String::from(&nome),
            app_id: String::from(&app_id),
            framework: framework.to_string(),
            tema: String::from(&tema),
            aparelho: String::from(&aparelho),
            modelo: String::from(&modelo),
        };
        let raiz = std::path::PathBuf::from(&pasta);
        if let Err(e) = crate::projeto::criar(&raiz, &params) {
            return QString::from(&format!("erro: {e}"));
        }
        let pagina = format!("qml/pages/{}", crate::projeto::PAGINA_INICIAL);
        if let Err(e) = crate::stage::trocar_origem(&raiz.join("qml"), &pagina) {
            return QString::from(&format!("erro: {e}"));
        }
        recarregar(self.as_mut());
        recarregar_lista(self.as_mut());
        self.as_mut()
            .set_pagina_atual(QString::from(crate::projeto::PAGINA_INICIAL));
        let aviso = crate::projeto::aviso_aparelho(&params.aparelho, &params.framework)
            .unwrap_or_default();
        crate::recentes::tocar(&pasta);
        QString::from(&format!("ok|{}|{aviso}", crate::projeto::PAGINA_INICIAL))
    }

    /// Renomeia a página e cada `push` para ela (`"ok|Nova.qml"` ou `"erro: …"`).
    pub fn renomear_pagina(mut self: Pin<&mut Self>, nome: QString, novo: QString) -> QString {
        let r = crate::stage::renomear(&String::from(&nome), &String::from(&novo));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
            if let Some(atual) = r.strip_prefix("ok|") {
                self.as_mut().set_pagina_atual(QString::from(atual));
            }
        }
        QString::from(&r)
    }

    /// Apaga a página e abre a que restou: `"ok|Arq.qml"`.
    pub fn apagar_pagina(mut self: Pin<&mut Self>, nome: QString) -> QString {
        let r = crate::stage::apagar(&String::from(&nome));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
            if let Some(atual) = r.strip_prefix("ok|") {
                self.as_mut().set_pagina_atual(QString::from(atual));
            }
        }
        QString::from(&r)
    }

    /// Os componentes do projeto, um por linha.
    pub fn componentes_projeto(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::componentes())
    }

    /// Botão envia o texto de um campo quando houver conexão: `"ok|chave"`.
    pub fn enviar_quando_online(mut self: Pin<&mut Self>, chave: QString, url: QString, campo: QString) -> QString {
        let r = crate::stage::enviar_quando_online(&String::from(&chave), &String::from(&url), &String::from(&campo));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Usa uma fonte de `assets/` na peça de texto: `"ok|chave nova"`.
    pub fn usar_fonte(mut self: Pin<&mut Self>, chave: QString, arquivo: QString) -> QString {
        let r = crate::stage::usar_fonte(&String::from(&chave), &String::from(&arquivo));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Renomeia o componente e cada uso dele: `"ok|Novo.qml"`.
    pub fn renomear_componente(mut self: Pin<&mut Self>, nome: QString, novo: QString) -> QString {
        let era_aberto = *self.pagina_atual() == nome;
        let r = crate::stage::renomear_componente(&String::from(&nome), &String::from(&novo));
        if let Some(para) = r.strip_prefix("ok|") {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
            if era_aberto {
                self.as_mut().set_pagina_atual(QString::from(para));
            }
        }
        QString::from(&r)
    }

    /// Cria, abre ou apaga o componente; ou diz quem o usa.
    pub fn componente(mut self: Pin<&mut Self>, acao: QString, nome: QString) -> QString {
        let r = crate::stage::componente(&String::from(&acao), &String::from(&nome));
        if let Some(aberto) = r.strip_prefix("ok|") {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
            self.as_mut().set_pagina_atual(QString::from(aberto));
        }
        QString::from(&r)
    }

    /// Duplica a página e abre a cópia: `"ok|NomeCopia.qml"`.
    pub fn duplicar_pagina(mut self: Pin<&mut Self>, nome: QString) -> QString {
        let r = crate::stage::duplicar_pagina(&String::from(&nome));
        if let Some(copia) = r.strip_prefix("ok|") {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
            self.as_mut().set_pagina_atual(QString::from(copia));
        }
        QString::from(&r)
    }

    /// As páginas que abrem esta (aviso antes de apagar).
    pub fn quem_abre(self: Pin<&mut Self>, nome: QString) -> QString {
        QString::from(&crate::stage::quem_abre(&String::from(&nome)))
    }

    /// Onde o id do componente é usado (aviso antes de excluir).
    pub fn usos_do_id(self: Pin<&mut Self>, chave: QString) -> QString {
        QString::from(&crate::stage::usos_do_id(&String::from(&chave)))
    }

    /// Texto da página (`"erro: …"` se falhar).
    pub fn codigo_ler(self: Pin<&mut Self>) -> QString {
        match crate::stage::codigo_ler() {
            Ok(texto) => QString::from(&texto),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Texto de outra página sem trocar a aberta (`"erro: …"` se falhar).
    pub fn codigo_ler_pagina(self: Pin<&mut Self>, nome: QString) -> QString {
        match crate::stage::codigo_ler_pagina(&String::from(&nome)) {
            Ok(texto) => QString::from(&texto),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Linha do objeto (-1 se ruína).
    pub fn codigo_linha(self: Pin<&mut Self>, chave: QString) -> i32 {
        let chave = String::from(&chave);
        match crate::stage::codigo_linha(&chave) {
            Ok(linha) => linha as i32,
            Err(_) => -1,
        }
    }

    /// Chave na linha ("" se nenhum).
    pub fn codigo_objeto(self: Pin<&mut Self>, linha: i32) -> QString {
        match crate::stage::codigo_objeto(linha.max(1) as usize) {
            Ok(chave) => QString::from(&chave),
            Err(_) => QString::from(""),
        }
    }

    /// Salva o texto (`"ok"` ou `"erro: …"` com a linha).
    pub fn codigo_salvar(mut self: Pin<&mut Self>, texto: QString) -> QString {
        let r = crate::stage::codigo_salvar(&String::from(&texto));
        if r == "ok" {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Arquivos do projeto no Código (T3.8); gravar um `.qml` recarrega.
    pub fn codigo_arquivo(
        mut self: Pin<&mut Self>,
        acao: QString,
        arquivo: QString,
        texto: QString,
    ) -> QString {
        let (acao, arquivo) = (String::from(&acao), String::from(&arquivo));
        let r = crate::stage::codigo_arquivo(&acao, &arquivo, &String::from(&texto));
        if acao == "salvar" && arquivo.ends_with(".qml") && r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Lista as fontes indexadas (M34.1, sem recarregar: nenhum `.qml`
    /// muda na indexação).
    pub fn fontes(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::fontes())
    }

    /// Lista os dados indexados (M35.1, sem recarregar: nenhum `.qml`
    /// muda na indexação).
    pub fn dados(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::dados())
    }

    /// Vincula o estado ao componente (M36.1): o QML mudou, o canvas
    /// recarrega para espelhar os estados.
    pub fn vincular_estado(
        mut self: Pin<&mut Self>,
        chave: QString,
        nome: QString,
        alvo: QString,
        mudancas: QString,
    ) -> QString {
        let r = crate::stage::vincular_estado(
            &String::from(&chave),
            &String::from(&nome),
            &String::from(&alvo),
            &String::from(&mudancas),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Lista as chaves de persistência (M37.1, sem recarregar: nenhum
    /// `.qml` muda na indexação).
    pub fn chaves(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::chaves())
    }

    /// Vincula a chave de persistência ao componente (M37.1): o QML
    /// mudou, o canvas recarrega para espelhar as chaves.
    pub fn vincular_chave(mut self: Pin<&mut Self>, chave: QString, nome: QString) -> QString {
        let r = crate::stage::vincular_chave(&String::from(&chave), &String::from(&nome));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula a persistência da propriedade ao banco local (M37.2): o
    /// QML mudou, o canvas recarrega para espelhar a restauração.
    pub fn vincular_persistencia(
        mut self: Pin<&mut Self>,
        chave: QString,
        nome: QString,
        propriedade: QString,
        tipo: QString,
    ) -> QString {
        let r = crate::stage::vincular_persistencia(
            &String::from(&chave),
            &String::from(&nome),
            &String::from(&propriedade),
            &String::from(&tipo),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Lista os endpoints de rede (M38.1, sem recarregar: nenhum
    /// `.qml` muda na indexação).
    pub fn requisicoes(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::requisicoes())
    }

    /// Vincula o endpoint ao componente (M38.1): o QML mudou, o canvas
    /// recarrega para espelhar as requisições.
    pub fn vincular_requisicao(
        mut self: Pin<&mut Self>,
        chave: QString,
        nome: QString,
        url: QString,
        metodo: QString,
    ) -> QString {
        let r = crate::stage::vincular_requisicao(
            &String::from(&chave),
            &String::from(&nome),
            &String::from(&url),
            &String::from(&metodo),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Lista as caixas de saída (M40.1, sem recarregar: nenhum `.qml`
    /// muda na indexação).
    pub fn outboxes(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::outboxes())
    }

    /// Vincula a sincronia à caixa (M40.2): o QML mudou, o canvas
    /// recarrega para espelhar as funções.
    pub fn vincular_sincronia(mut self: Pin<&mut Self>, chave: QString, nome: QString) -> QString {
        let r = crate::stage::vincular_sincronia(&String::from(&chave), &String::from(&nome));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula a caixa de saída ao componente (M40.1): o QML mudou, o
    /// canvas recarrega para espelhar as caixas.
    pub fn vincular_outbox(
        mut self: Pin<&mut Self>,
        chave: QString,
        nome: QString,
        endpoint: QString,
    ) -> QString {
        let r = crate::stage::vincular_outbox(
            &String::from(&chave),
            &String::from(&nome),
            &String::from(&endpoint),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula a conexão ao componente (M38.2): o QML mudou, o canvas
    /// recarrega para espelhar a busca.
    pub fn vincular_conexao(
        mut self: Pin<&mut Self>,
        chave: QString,
        nome: QString,
        propriedade: QString,
        formato: QString,
    ) -> QString {
        let r = crate::stage::vincular_conexao(
            &String::from(&chave),
            &String::from(&nome),
            &String::from(&propriedade),
            &String::from(&formato),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula o playback ao gatilho (M39.2): o QML mudou, o canvas
    /// recarrega para espelhar a fiação.
    pub fn vincular_playback(
        mut self: Pin<&mut Self>,
        chave: QString,
        midia: QString,
        metodo: QString,
    ) -> QString {
        let r = crate::stage::vincular_playback(
            &String::from(&chave),
            &String::from(&midia),
            &String::from(&metodo),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula a telemetria ao sensor (M41.2): o QML mudou, o canvas
    /// recarrega para espelhar o hook.
    pub fn vincular_telemetria(
        mut self: Pin<&mut Self>,
        chave: QString,
        sensor: QString,
        canais: QString,
    ) -> QString {
        let r = crate::stage::vincular_telemetria(
            &String::from(&chave),
            &String::from(&sensor),
            &String::from(&canais),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula a câmera ao gatilho (M45.2): o QML mudou, o
    /// canvas recarrega para espelhar a fiação.
    pub fn vincular_camera(
        mut self: Pin<&mut Self>,
        chave: QString,
        camera: QString,
        destino: QString,
    ) -> QString {
        let r = crate::stage::vincular_camera(
            &String::from(&chave),
            &String::from(&camera),
            &String::from(&destino),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula o rádio ao gatilho (M46.2): o QML mudou, o
    /// canvas recarrega para espelhar a fiação.
    pub fn vincular_bluetooth(
        mut self: Pin<&mut Self>,
        chave: QString,
        descoberta: QString,
    ) -> QString {
        let r = crate::stage::vincular_bluetooth(
            &String::from(&chave),
            &String::from(&descoberta),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula o atalho ao gatilho (M50.2): o QML mudou, o
    /// canvas recarrega para espelhar a fiação.
    pub fn vincular_haptico(
        mut self: Pin<&mut Self>,
        chave: QString,
        efeito: QString,
    ) -> QString {
        let r = crate::stage::vincular_haptico(&String::from(&chave), &String::from(&efeito));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula a escuta gestual ao componente (M49.2): o QML mudou,
    /// o canvas recarrega para espelhar a fiação.
    pub fn vincular_gesto(mut self: Pin<&mut Self>, chave: QString) -> QString {
        let r = crate::stage::vincular_gesto(&String::from(&chave));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula a transição ao componente (M36.2): o QML mudou, o canvas
    /// recarrega para espelhar as transições.
    pub fn vincular_transicao(
        mut self: Pin<&mut Self>,
        chave: QString,
        de: QString,
        para: QString,
        animacao: QString,
    ) -> QString {
        let r = crate::stage::vincular_transicao(
            &String::from(&chave),
            &String::from(&de),
            &String::from(&para),
            &String::from(&animacao),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula o dado ao `model` da ListView (M35.2): o QML mudou, o
    /// canvas recarrega para espelhar modelo e delegate.
    pub fn vincular_modelo(mut self: Pin<&mut Self>, chave: QString, fonte: QString) -> QString {
        let r = crate::stage::vincular_modelo(&String::from(&chave), &String::from(&fonte));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Vincula o asset à propriedade (M17.2): o QML mudou, o canvas
    /// recarrega para espelhar a imagem.
    pub fn vincular_asset(
        mut self: Pin<&mut Self>,
        chave: QString,
        nome: QString,
        fonte: QString,
    ) -> QString {
        let r = crate::stage::vincular_asset(
            &String::from(&chave),
            &String::from(&nome),
            &String::from(&fonte),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Injeta as fontes indexadas no topo da Página (M34.2): o QML mudou,
    /// o canvas recarrega para espelhar os `FontLoader`.
    pub fn injetar_fontes(mut self: Pin<&mut Self>, chave: QString) -> QString {
        let r = crate::stage::injetar_fontes(&String::from(&chave));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Sinais do tipo do objeto (um por linha).
    pub fn sinais(self: Pin<&mut Self>, chave: QString) -> QString {
        let chave = String::from(&chave);
        match crate::stage::sinais_de(&chave) {
            Ok(sinais) => QString::from(&sinais.join("\n")),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Cria o handler vazio do sinal: `"ok|chave|rotulo"`.
    pub fn adicionar_funcao(mut self: Pin<&mut Self>, chave: QString, sinal: QString) -> QString {
        let r = crate::stage::funcao(&String::from(&chave), &String::from(&sinal));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Fia o gesto capturando os parâmetros do catálogo (M32.2).
    pub fn adicionar_gesto(mut self: Pin<&mut Self>, chave: QString, sinal: QString) -> QString {
        let r = crate::stage::gesto(&String::from(&chave), &String::from(&sinal));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Mapa editável: liga o botão à página (`"ok|chave|rotulo"`).
    pub fn ligar_pagina(mut self: Pin<&mut Self>, chave: QString, sinal: QString, pagina: QString) -> QString {
        let r = crate::stage::ligar_pagina(&String::from(&chave), &String::from(&sinal), &String::from(&pagina));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Mapa editável: tira a navegação para a página (`"ok|chave|rotulo"`).
    pub fn desligar_pagina(mut self: Pin<&mut Self>, chave: QString, sinal: QString, pagina: QString) -> QString {
        let r = crate::stage::desligar_pagina(&String::from(&chave), &String::from(&sinal), &String::from(&pagina));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Mapa editável: cria a variável na raiz da página (`"ok|nome"`).
    pub fn criar_variavel(mut self: Pin<&mut Self>, pagina: QString, nome: QString, tipo: QString) -> QString {
        let r = crate::stage::criar_variavel(&String::from(&pagina), &String::from(&nome), &String::from(&tipo));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Canvas: abre a prévia do diálogo (`"ok|id"`).
    pub fn abrir_dialogo(mut self: Pin<&mut Self>, chave: QString) -> QString {
        let r = crate::stage::abrir_dialogo(&String::from(&chave));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Canvas: fecha a prévia do diálogo.
    pub fn fechar_dialogo(mut self: Pin<&mut Self>) -> QString {
        let r = crate::stage::fechar_dialogo();
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Mapa editável: tira a variável da página (`"ok|nome"`).
    pub fn remover_variavel(mut self: Pin<&mut Self>, pagina: QString, nome: QString) -> QString {
        let r = crate::stage::remover_variavel(&String::from(&pagina), &String::from(&nome));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Mapa editável: liga a peça à variável (`"ok|chave|rotulo"`).
    pub fn ligar_variavel(
        mut self: Pin<&mut Self>,
        chave: QString,
        sinal: QString,
        variavel: QString,
        acao: QString,
    ) -> QString {
        let r = crate::stage::ligar_variavel(
            &String::from(&chave),
            &String::from(&sinal),
            &String::from(&variavel),
            &String::from(&acao),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Mapa editável: cria o Diálogo ou a Folha inferior e liga o botão (`"ok|id"`).
    pub fn novo_overlay_ligado(mut self: Pin<&mut Self>, chave: QString, sinal: QString, tipo: QString) -> QString {
        let r = crate::stage::novo_overlay_ligado(&String::from(&chave), &String::from(&sinal), &String::from(&tipo));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Mapa editável: cria a página nova e liga o botão (`"ok|Arq.qml"`).
    pub fn nova_pagina_ligada(mut self: Pin<&mut Self>, chave: QString, sinal: QString) -> QString {
        let r = crate::stage::nova_pagina_ligada(&String::from(&chave), &String::from(&sinal));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
            recarregar_lista(self.as_mut());
        }
        QString::from(&r)
    }

    /// Navegar/Voltar no handler: `"ok|chave|rotulo"`.
    pub fn adicionar_navegar(
        mut self: Pin<&mut Self>,
        chave: QString,
        sinal: QString,
        destino: QString,
    ) -> QString {
        let r = crate::stage::navegar(
            &String::from(&chave),
            &String::from(&sinal),
            &String::from(&destino),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Mapa do storyboard (linhas ou `"erro: …"`).
    pub fn storyboard(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::mapa())
    }

    /// Miniatura da página para o storyboard.
    pub fn miniatura(self: Pin<&mut Self>, nome: QString) -> QString {
        QString::from(&crate::stage::miniatura(&String::from(&nome)))
    }

    /// Posições salvas do Storyboard (JSON ou `"erro: …"`).
    pub fn posicoes(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::posicoes())
    }

    /// Guarda a posição da caixa (`"ok"` ou `"erro: …"`).
    pub fn guardar_posicao(self: Pin<&mut Self>, nome: QString, x: i32, y: i32) -> QString {
        QString::from(&crate::stage::guardar_posicao(
            &String::from(&nome),
            x as i64,
            y as i64,
        ))
    }

    /// Define a propriedade (valor cru do painel): `"ok|chave|rotulo"`.
    pub fn posicionar(mut self: Pin<&mut Self>, chave: QString, h: QString, v: QString) -> QString {
        let r = match crate::stage::posicionar(
            &String::from(&chave),
            &String::from(&h),
            &String::from(&v),
        ) {
            Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
            Err(e) => format!("erro: {e}"),
        };
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    pub fn so_em(mut self: Pin<&mut Self>, chave: QString, qual: QString) -> QString {
        let r = match crate::stage::so_em(&String::from(&chave), &String::from(&qual)) {
            Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
            Err(e) => format!("erro: {e}"),
        };
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    pub fn definir(
        mut self: Pin<&mut Self>,
        chave: QString,
        nome: QString,
        texto: QString,
    ) -> QString {
        let r = crate::stage::definir(
            &String::from(&chave),
            &String::from(&nome),
            &String::from(&texto),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Raiz do projeto aberto (mesma derivação de `padroes_em`).
    fn raiz_destaques() -> Result<std::path::PathBuf, String> {
        let guarda = crate::stage::PRONTO
            .get()
            .and_then(|m| m.lock().ok())
            .ok_or_else(|| "erro: sessão de edição ausente".to_string())?;
        let origem = &guarda.origem;
        Ok(origem
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| origem.clone()))
    }

    /// Registro de detach do slot (`"ok|ligacao|literal"`, `"ok||"` sem
    /// registro, ou `"erro: …"`).
    pub fn destacar_ler(
        self: Pin<&mut Self>,
        arquivo: QString,
        chave: QString,
        nome: QString,
    ) -> QString {
        let _ = self;
        let saida = (|| -> Result<String, String> {
            let raiz = Self::raiz_destaques()?;
            let registros = ustudio_core::destacar::ler(&raiz);
            let arquivo = String::from(&arquivo);
            let chave = String::from(&chave);
            let nome = String::from(&nome);
            match ustudio_core::destacar::por_slot(&registros, &arquivo, &chave, &nome) {
                Some(r) => Ok(format!("ok|{}|{}", r.ligacao, r.literal)),
                None => Ok("ok||".to_string()),
            }
        })();
        QString::from(&saida.unwrap_or_else(|e| e))
    }

    /// Grava o detach do slot (`"ok"` ou `"erro: …"`).
    pub fn destacar_gravar(
        mut self: Pin<&mut Self>,
        arquivo: QString,
        chave: QString,
        nome: QString,
        ligacao: QString,
        literal: QString,
    ) -> QString {
        let _ = self.as_mut();
        let saida = (|| -> Result<String, String> {
            let raiz = Self::raiz_destaques()?;
            let registro = ustudio_core::destacar::Registro {
                arquivo: String::from(&arquivo),
                chave: String::from(&chave),
                propriedade: String::from(&nome),
                ligacao: String::from(&ligacao),
                literal: String::from(&literal),
            };
            ustudio_core::destacar::definir(&raiz, registro)?;
            Ok("ok".to_string())
        })();
        QString::from(&saida.unwrap_or_else(|e| e))
    }

    /// Remove o detach do slot (`"ok"` ou `"erro: …"`).
    pub fn destacar_reverter(
        self: Pin<&mut Self>,
        arquivo: QString,
        chave: QString,
        nome: QString,
    ) -> QString {
        let _ = self;
        let saida = (|| -> Result<String, String> {
            let raiz = Self::raiz_destaques()?;
            ustudio_core::destacar::reverter(
                &raiz,
                &String::from(&arquivo),
                &String::from(&chave),
                &String::from(&nome),
            )?;
            Ok("ok".to_string())
        })();
        QString::from(&saida.unwrap_or_else(|e| e))
    }

    /// Renomeia o `id:` do objeto (`"ok|chave|rotulo"` ou `"erro: …"`).
    pub fn renomear_id(
        mut self: Pin<&mut Self>,
        chave: QString,
        novo: QString,
    ) -> QString {
        let r = crate::stage::renomear_id(&String::from(&chave), &String::from(&novo));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Apaga a linha da propriedade (`"ok|chave|rotulo"` ou `"erro: …"`).
    pub fn remover(mut self: Pin<&mut Self>, chave: QString, nome: QString) -> QString {
        let r = crate::stage::remover(&String::from(&chave), &String::from(&nome));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Exclui o componente da página (`"ok"` ou `"erro: …"`).
    pub fn excluir(mut self: Pin<&mut Self>, chave: QString) -> QString {
        let r = crate::stage::excluir(&String::from(&chave));
        if r == "ok" {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Componentes do catálogo (`"tipo|rotulo|grupo|busca"`, um por linha).
    pub fn componentes(self: Pin<&mut Self>) -> QString {
        use ustudio_core::catalog::Catalogo;
        match Catalogo::carregar(&crate::stage::catalogo()) {
            Ok(cat) => QString::from(
                &cat.componentes()
                    .iter()
                    .map(|(t, r, g)| {
                        let busca = cat
                            .por_nome(t)
                            .map(|x| x.busca.join(","))
                            .unwrap_or_default();
                        format!("{t}|{r}|{g}|{busca}")
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Ficha da paleta (T3.3).
    pub fn ficha(self: Pin<&mut Self>, tipo: QString) -> QString {
        QString::from(&crate::stage::ficha(&String::from(&tipo)))
    }

    /// Busca global (T38).
    pub fn busca(self: Pin<&mut Self>, consulta: QString) -> QString {
        QString::from(&crate::stage::busca(&String::from(&consulta)))
    }

    /// Cores do app no claro e no escuro (painel de Tema).
    pub fn tema_cores_app(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::tema_cores_app())
    }

    /// Grava cores do app num passo só (painel de Tema).
    pub fn tema_definir(mut self: Pin<&mut Self>, registros: QString) -> QString {
        let r = crate::stage::tema_definir(&String::from(&registros));
        if r == "ok" {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Paletas prontas (painel de Tema).
    pub fn tema_prontas(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::tema_prontas())
    }

    /// Grava a paleta pronta (painel de Tema).
    pub fn tema_aplicar_pronta(mut self: Pin<&mut Self>, nome: QString) -> QString {
        let r = crate::stage::tema_aplicar_pronta(&String::from(&nome));
        if r == "ok" {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Duplica o componente (menu do componente).
    pub fn duplicar(mut self: Pin<&mut Self>, chave: QString) -> QString {
        let r = crate::stage::duplicar(&String::from(&chave));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Envolve o componente num contêiner (menu do componente).
    pub fn envolver(mut self: Pin<&mut Self>, chave: QString, tipo: QString) -> QString {
        let r = crate::stage::envolver(&String::from(&chave), &String::from(&tipo));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// O bloco QML do componente (Copiar QML).
    pub fn trecho(self: Pin<&mut Self>, chave: QString) -> QString {
        QString::from(&crate::stage::trecho(&String::from(&chave)))
    }

    /// Renomeia a cor e os usos (T39).
    pub fn tema_renomear(mut self: Pin<&mut Self>, antigo: QString, novo: QString) -> QString {
        let r = crate::stage::tema_renomear(&String::from(&antigo), &String::from(&novo));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Tema base (T39).
    pub fn tema_base(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::tema_base())
    }

    /// Grava o tema base (T39).
    pub fn definir_base(mut self: Pin<&mut Self>, nome: QString) -> QString {
        let r = crate::stage::definir_base(&String::from(&nome));
        if r.starts_with("ok") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Versão do UT do projeto (`"24.04"`, `"20.04"` ou `""`).
    pub fn versao_ut(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::versao_ut())
    }

    /// Troca a versão do UT (grava o `framework` no `manifest.json`).
    pub fn definir_versao_ut(mut self: Pin<&mut Self>, versao: QString) -> QString {
        let r = crate::stage::definir_versao_ut(&String::from(&versao));
        if r.starts_with("ok") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Aplica a paleta customizada (M28.1).
    pub fn tema_paleta_aplicar(
        mut self: Pin<&mut Self>,
        nome: QString,
        esquema: QString,
    ) -> QString {
        let r = crate::stage::tema_paleta_aplicar(&String::from(&nome), &String::from(&esquema));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Abrir URL, Definir estado ou JavaScript livre (T3.5).
    pub fn acao(
        mut self: Pin<&mut Self>,
        chave: QString,
        sinal: QString,
        tipo: QString,
        valor: QString,
    ) -> QString {
        let r = crate::stage::acao(
            &String::from(&chave),
            &String::from(&sinal),
            &String::from(&tipo),
            &String::from(&valor),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Fia o sinal à abertura/fechamento do diálogo (M30.2).
    pub fn dialogo_acao(
        mut self: Pin<&mut Self>,
        chave: QString,
        sinal: QString,
        dialogo: QString,
        metodo: QString,
    ) -> QString {
        let r = crate::stage::dialogo_acao(
            &String::from(&chave),
            &String::from(&sinal),
            &String::from(&dialogo),
            &String::from(&metodo),
        );
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// Avisos da página (T40).
    pub fn padroes(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::padroes())
    }

    /// Avisos da loja do projeto (M8.5).
    pub fn loja(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::loja())
    }

    /// Corrige o aviso (T40).
    pub fn corrigir_padrao(mut self: Pin<&mut Self>, chave: QString, regra: QString) -> QString {
        let r = crate::stage::corrigir_padrao(&String::from(&chave), &String::from(&regra));
        if r.starts_with("ok|") {
            recarregar(self.as_mut());
        }
        QString::from(&r)
    }

    /// URL do `Main.qml` para o Modo Teste (T41).
    pub fn teste_fonte(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::teste_fonte())
    }

    /// Roda no alvo (T42).
    pub fn rodar(self: Pin<&mut Self>, aparelho: QString, largura: i32, altura: i32) -> QString {
        let area = (largura.max(0) as u32, altura.max(0) as u32);
        let janela = crate::dispositivos::perfil(&aparelho.to_string())
            .and_then(|p| Some((p.tela?, p.polegadas?)))
            .filter(|_| area.0 > 0 && area.1 > 0)
            .map(|(tela, pol)| crate::rodar::janela_do_aparelho(tela, pol, area));
        // O clickable das Configurações (T7); vazio já volta a `clickable`.
        let cfg = crate::configuracao::carregar().unwrap_or_default();
        let r = match crate::stage::PRONTO.get().and_then(|m| m.lock().ok()) {
            Some(guarda) => match crate::rodar::rodar_em(&guarda, &cfg.clickable, janela.as_ref()) {
                Ok(log) => format!("ok|{log}"),
                Err(e) => e,
            },
            None => "erro: sessão de edição ausente".to_string(),
        };
        QString::from(&r)
    }

    /// Estado do Rodar, para a tela saber quando o app fechou.
    pub fn rodar_estado(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::rodar::estado())
    }

    /// Para o Rodar (`"ok|…"` ou `"erro: …"`).
    pub fn parar(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::rodar::parar())
    }

    /// Empacota com `clickable build` (M15.1).
    pub fn empacotar(self: Pin<&mut Self>) -> QString {
        let cfg = crate::configuracao::carregar().unwrap_or_default();
        let r = match crate::stage::PRONTO.get().and_then(|m| m.lock().ok()) {
            Some(guarda) => match crate::empacotar::empacotar_em(&guarda, &cfg.clickable, &cfg.arch) {
                Ok(log) => format!("ok|{log}"),
                Err(e) => e,
            },
            None => "erro: sessão de edição ausente".to_string(),
        };
        QString::from(&r)
    }

    /// Estado do empacotar, para a tela saber quando o build termina.
    pub fn empacotar_estado(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::empacotar::estado())
    }

    /// Para o empacotar (`"ok|…"` ou `"erro: …"`).
    pub fn parar_empacotar(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::empacotar::parar())
    }

    /// Gera o trio de manifestos do Ubuntu Touch na raiz do projeto
    /// aberto (M33.1): valida antes de gravar, erro em português.
    pub fn gerar_manifestos(
        self: Pin<&mut Self>,
        app_id: QString,
        nome: QString,
        descricao: QString,
        versao: QString,
        mantenedor: QString,
        framework: QString,
    ) -> QString {
        let r = match crate::stage::PRONTO.get().and_then(|m| m.lock().ok()) {
            Some(guarda) => match guarda.origem.parent().map(std::path::Path::to_path_buf) {
                Some(raiz) => {
                    let meta = crate::empacotar::MetadadosPacote {
                        app_id: String::from(&app_id),
                        nome: String::from(&nome),
                        descricao: String::from(&descricao),
                        versao: String::from(&versao),
                        mantenedor: String::from(&mantenedor),
                        framework: String::from(&framework),
                    };
                    match crate::empacotar::gerar_manifestos_em(&raiz, &meta) {
                        Ok(nomes) => format!("ok|{}", nomes.join(",")),
                        Err(e) => e,
                    }
                }
                None => "erro: sem raiz do projeto".to_string(),
            },
            None => "erro: sessão de edição ausente".to_string(),
        };
        QString::from(&r)
    }

    /// Ignora o aviso aqui (T40).
    pub fn ignorar_padrao(self: Pin<&mut Self>, chave: QString, regra: QString) -> QString {
        QString::from(&crate::stage::ignorar_padrao(
            &String::from(&chave),
            &String::from(&regra),
        ))
    }

    /// Árvore da página (`"prof|chave|rotulo"`, uma por linha).
    pub fn arvore(self: Pin<&mut Self>) -> QString {
        match crate::stage::arvore() {
            Ok(nos) => QString::from(
                &nos.iter()
                    .map(|n| format!("{}|{}|{}", n.prof, n.chave, n.rotulo))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Nós recolhidos da Árvore na página atual (`"ok|m1\nm2"`).
    pub fn arvore_fechados(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::arvore_fechados())
    }

    /// Guarda os recolhidos da Árvore (`"ok"` ou `"erro: …"`).
    pub fn arvore_gravar(self: Pin<&mut Self>, marcas: QString) -> QString {
        QString::from(&crate::stage::arvore_gravar(&String::from(&marcas)))
    }
}

/// Relê a lista de páginas do disco (criar/apagar/olhar mudam ela).
fn recarregar_lista(mut ponte: Pin<&mut ponte::Ponte>) {
    let (paginas, atual, inicial) = match crate::stage::PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .and_then(|estado| {
            let atual = estado
                .pagina
                .rsplit('/')
                .next()
                .unwrap_or(&estado.pagina)
                .to_string();
            estado
                .origem
                .parent()
                .map(|raiz| (raiz.to_path_buf(), atual))
        })
        .and_then(|(raiz, atual)| crate::projeto::abrir(&raiz).ok().map(|p| (p, atual)))
    {
        Some((projeto, atual)) => (projeto.paginas.join("\n"), atual, inicial_de(&projeto)),
        None => return,
    };
    ponte.as_mut().set_paginas(QString::from(&paginas));
    ponte.as_mut().set_pagina_atual(QString::from(&atual));
    ponte.as_mut().set_pagina_inicial(QString::from(&inicial));
}

/// Resultado da instalação do `.click` (T5), lido uma vez pela tela.
static INSTALANDO: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Liga o dispositivo (GPU vem da config, `virgl` se ausente): `"ok|Ligando"`.
fn ligar_dispositivo(nome: &str, _valor: &str) -> String {
    let base = match crate::dispositivos::pasta_base() {
        Ok(base) => base,
        Err(e) => return format!("erro: {e}"),
    };
    let cfg = crate::configuracao::carregar().unwrap_or_default();
    let op = crate::dispositivos::opcoes_ligar(&base, &cfg);
    match crate::dispositivos::ligar_em(&base, nome, &op.gpu, &op.dir) {
        Ok(estado) => format!("ok|{}", crate::dispositivos::estado_nome(estado)),
        Err(e) => format!("erro: {e}"),
    }
}

/// Desliga limpo (`"ok|Desligado"`).
fn parar_dispositivo(nome: &str, _valor: &str) -> String {
    let base = match crate::dispositivos::pasta_base() {
        Ok(base) => base,
        Err(e) => return format!("erro: {e}"),
    };
    match crate::dispositivos::parar_em(&base, nome) {
        Ok(estado) => format!("ok|{}", crate::dispositivos::estado_nome(estado)),
        Err(e) => format!("erro: {e}"),
    }
}

/// Salva a foto da VM ligada (`"ok|rótulo"`).
fn foto_dispositivo(nome: &str, rotulo: &str) -> String {
    let base = match crate::dispositivos::pasta_base() {
        Ok(base) => base,
        Err(e) => return format!("erro: {e}"),
    };
    match crate::dispositivos::foto_em(&base, nome, rotulo) {
        Ok(()) => format!("ok|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Volta o disco a uma foto, com a VM parada (`"ok|rótulo"`).
fn voltar_dispositivo(nome: &str, rotulo: &str) -> String {
    let base = match crate::dispositivos::pasta_base() {
        Ok(base) => base,
        Err(e) => return format!("erro: {e}"),
    };
    match crate::dispositivos::voltar_em(&base, nome, rotulo) {
        Ok(()) => format!("ok|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

impl crate::ponte_disp::ponte_disp::PonteDispositivos {
    /// Base do registro (`Err` vira `"erro: …"` no QML).
    fn base() -> Result<std::path::PathBuf, String> {
        crate::dispositivos::pasta_base()
    }

    /// Responde `orientacao`/`girar`: consulta ou alterna a vista e devolve
    /// `"ok|retrato|larg|alt"` (ou `paisagem`), com as dims exibidas.
    fn vista(nome: &str, alternar: bool) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let paisagem = if alternar {
            match crate::dispositivos::girar_em(&base, nome) {
                Ok(paisagem) => paisagem,
                Err(e) => return QString::from(&format!("erro: {e}")),
            }
        } else {
            match crate::dispositivos::orientacao_em(&base, nome) {
                Ok(paisagem) => paisagem,
                Err(e) => return QString::from(&format!("erro: {e}")),
            }
        };
        let Some((larg, alt)) = crate::dispositivos::perfil_de(&base, nome)
            .and_then(|perfil| crate::dispositivos::perfil(&perfil))
            .and_then(|p| p.tela)
        else {
            return QString::from(&format!("erro: sem resolução confirmada para {nome}"));
        };
        let (estado, dl, da) = if paisagem {
            ("paisagem", alt, larg)
        } else {
            ("retrato", larg, alt)
        };
        QString::from(&format!("ok|{estado}|{dl}|{da}"))
    }

    /// Dispositivos (`"nome|Aparelho|Estado|detalhe"`, um por linha).
    pub fn listar(self: Pin<&mut Self>) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let imgs = crate::dispositivos::imagens_da_config(&base);
        let linhas: Vec<String> = crate::dispositivos::listar_em(&base)
            .iter()
            .map(|d| {
                let nome = crate::dispositivos::nome_aparelho(&d.perfil).unwrap_or(d.perfil.as_str());
                match crate::dispositivos::estado_em(&base, &imgs, &d.nome) {
                    Ok((estado, detalhe)) => format!(
                        "{}|{nome}|{}|{}|{detalhe}",
                        d.nome,
                        crate::dispositivos::estado_nome(estado),
                        d.canal
                    ),
                    Err(e) => format!("{}|{nome}|Erro|{}|{e}", d.nome, d.canal),
                }
            })
            .collect();
        QString::from(&linhas.join("\n"))
    }

    /// Perfis de fábrica (`"id|nome|grupo|alvos|ram|cpus|tela|polegadas"`,
    /// um por linha; `tela` = `LxA` em px e `polegadas` a diagonal, vazias
    /// enquanto não confirmadas).
    pub fn perfis(self: Pin<&mut Self>) -> QString {
        let linhas: Vec<String> = crate::dispositivos::PERFIS
            .iter()
            .map(|p| {
                format!(
                    "{}|{}|{}|{}|{}|{}|{}|{}",
                    p.id,
                    p.nome,
                    p.grupo,
                    p.alvos.join("+"),
                    p.ram_mb,
                    p.cpus,
                    p.tela.map(|(l, a)| format!("{l}x{a}")).unwrap_or_default(),
                    p.polegadas.map(|d| d.to_string()).unwrap_or_default()
                )
            })
            .collect();
        QString::from(&linhas.join("\n"))
    }

    /// Cria no registro (`"ok|nome"` ou `"erro: …"`).
    pub fn criar(self: Pin<&mut Self>,
        nome: QString,
        perfil: QString,
        canal: QString,
        ram: QString,
        cpus: QString,
    ) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let cfg = crate::configuracao::carregar().unwrap_or_default();
        let op = match crate::dispositivos::opcoes_vm(
            &base,
            &cfg,
            &String::from(&ram),
            &String::from(&cpus),
        ) {
            Ok(op) => op,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::dispositivos::criar_em(
            &base,
            &String::from(&nome),
            &String::from(&perfil),
            &String::from(&canal),
            op.ram_mb,
            op.cpus,
        ) {
            Ok(d) => QString::from(&format!("ok|{}", d.nome)),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Começa o download da imagem do canal (`"ok|canal"`; nova chamada é
    /// a nova tentativa).
    pub fn baixar_imagem(self: Pin<&mut Self>, canal: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let imgs = crate::dispositivos::imagens_da_config(&base);
        let canal = String::from(&canal);
        let url = match crate::dispositivos::url_imagem(&canal) {
            Ok(url) => url,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::dispositivos::baixar_iniciar_em(&imgs, &canal, &url) {
            Ok(id) => QString::from(&format!("ok|{id}")),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Janela separada (T5 ⧉): a tela num visualizador VNC do sistema.
    pub fn janela(self: Pin<&mut Self>, nome: QString) -> QString {
        let r = Self::base().and_then(|base| crate::dispositivos::abrir_janela_em(&base, &String::from(&nome)));
        QString::from(&match r {
            Ok(p) => format!("ok|{p}"),
            Err(e) => format!("erro: {e}"),
        })
    }

    /// Soltar `.click` (T5): instala e abre numa thread (o `pkcon` demora);
    /// o comando entra na aba Comandos do Console.
    pub fn instalar_click(self: Pin<&mut Self>, nome: QString, caminho: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let porta = match crate::dispositivos::ssh_de(&base, &String::from(&nome)) {
            Ok(p) => p,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let caminho = std::path::PathBuf::from(String::from(&caminho));
        if let Ok(mut r) = INSTALANDO.lock() {
            *r = None;
        }
        std::thread::spawn(move || {
            let comando = format!("ssh -p {porta} phablet@127.0.0.1 pkcon install-local {}", caminho.display());
            let pasta = caminho.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let id = crate::processos::iniciar(&comando, &pasta).ok();
            let r = crate::console::instalar_click_em("ssh", porta, &caminho);
            if let (Some(id), Ok(arq)) = (id, crate::processos::caminho_registro()) {
                let (codigo, resumo) = match &r {
                    Ok(app) => (0, format!("instalado e aberto: {app}")),
                    Err(e) => (1, e.clone()),
                };
                let _ = crate::processos::concluir_em(&arq, &id, codigo, &resumo);
            }
            if let Ok(mut fim) = INSTALANDO.lock() {
                *fim = Some(match r {
                    Ok(app) => format!("ok|{app}"),
                    Err(e) => format!("erro: {e}"),
                });
            }
        });
        QString::from("ok")
    }

    /// Resultado da última instalação (uma vez; `""` enquanto roda).
    pub fn instalar_estado(self: Pin<&mut Self>) -> QString {
        QString::from(&INSTALANDO.lock().ok().and_then(|mut r| r.take()).unwrap_or_default())
    }

    /// Menu ⋮ do dispositivo (T4): fotos, salvar foto, voltar, recursos.
    pub fn menu(self: Pin<&mut Self>, acao: QString, nome: QString, valor: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let (nome, valor) = (String::from(&nome), String::from(&valor));
        let r = match String::from(&acao).as_str() {
            "ver" => crate::dispositivos::listar_em(&base)
                .into_iter()
                .find(|d| d.nome == nome)
                .map(|d| format!("{}|{}", d.ram_mb, d.cpus))
                .ok_or_else(|| format!("fora do registro: {nome}")),
            "fotos" => crate::dispositivos::fotos_em(&base, &nome).map(|f| f.join("\n")),
            "recursos" => {
                let mut p = valor.split('|').map(|n| n.trim().parse::<u32>());
                match (p.next(), p.next()) {
                    (Some(Ok(ram)), Some(Ok(cpus))) => {
                        crate::dispositivos::recursos_em(&base, &nome, ram, cpus).map(|()| nome)
                    }
                    _ => Err(format!("RAM e CPUs precisam ser números: {valor}")),
                }
            }
            outra => Err(format!("ação desconhecida: {outra}")),
        };
        QString::from(&match r {
            Ok(t) => format!("ok|{t}"),
            Err(e) => format!("erro: {e}"),
        })
    }

    /// Gerir imagens (T4): listar, apagar ou atualizar o canal.
    pub fn imagens(self: Pin<&mut Self>, acao: QString, canal: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let imgs = crate::dispositivos::imagens_da_config(&base);
        let canal = String::from(&canal);
        let r = match String::from(&acao).as_str() {
            "listar" => Ok(crate::dispositivos::imagens_em(&imgs)
                .iter()
                .map(|(c, b)| {
                    // Terceiro campo: 1 se algum dispositivo usa a imagem (então não se oferece apagar).
                    let usada = u8::from(!crate::dispositivos::dispositivos_da_imagem(&base, c).is_empty());
                    format!("{c}|{b}|{usada}")
                })
                .collect::<Vec<_>>()
                .join("\n")),
            "apagar" => crate::dispositivos::apagar_imagem_em(&base, &imgs, &canal).map(|()| canal),
            "atualizar" => crate::dispositivos::url_imagem(&canal)
                .and_then(|url| crate::dispositivos::atualizar_imagem_em(&base, &imgs, &canal, &url)),
            outra => Err(format!("ação desconhecida: {outra}")),
        };
        QString::from(&match r {
            Ok(t) => format!("ok|{t}"),
            Err(e) => format!("erro: {e}"),
        })
    }

    /// Começa o assistente "Preparar dispositivo" (`"ok"` ou `"erro: …"`).
    pub fn preparar_iniciar(
        self: Pin<&mut Self>,
        nome: QString,
        perfil: QString,
        canal: QString,
        ram_mb: QString,
        cpus: QString,
        gpu: QString,
    ) -> QString {
        let cfg = crate::configuracao::carregar().unwrap_or_default();
        let pedido = crate::preparar::Pedido {
            nome: String::from(&nome),
            perfil: String::from(&perfil),
            canal: String::from(&canal),
            ram_mb: String::from(&ram_mb).trim().parse().unwrap_or(cfg.ram_padrao),
            cpus: String::from(&cpus).trim().parse().unwrap_or(cfg.cpus_padrao),
            gpu: String::from(&gpu),
            pasta_imagens: cfg.pasta_imagens,
        };
        if crate::preparar::iniciar_em_fundo(pedido) {
            QString::from("ok")
        } else {
            QString::from("erro: o assistente já está rodando")
        }
    }

    /// Estado do assistente (`etapa|…`, `log|…`, `fim|…`).
    pub fn preparar_estado(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::preparar::estado_em_fundo())
    }

    /// Estado do download (`"pct|detalhe"`, `"ok|…"`, `"erro: …"` ou `""`).
    pub fn baixar_estado(self: Pin<&mut Self>, canal: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let imgs = crate::dispositivos::imagens_da_config(&base);
        QString::from(&crate::dispositivos::estado_descarga(
            &imgs,
            &String::from(&canal),
        ))
    }

    /// Liga, desliga, salva foto ou volta a uma foto numa thread: esperar o
    /// QEMU, o desligamento do convidado (até 20 s) ou o `savevm` (a RAM
    /// inteira, até 120 s) não trava a janela.
    pub fn operar(self: Pin<&mut Self>, tipo: QString, nome: QString, valor: QString) -> QString {
        let (tipo, nome, valor) = (String::from(&tipo), String::from(&nome), String::from(&valor));
        let trabalho: fn(&str, &str) -> String = match tipo.as_str() {
            "ligar" => ligar_dispositivo,
            "parar" => parar_dispositivo,
            "foto" => foto_dispositivo,
            "voltar" => voltar_dispositivo,
            _ => return QString::from(&format!("erro: operação desconhecida: {tipo}")),
        };
        QString::from(crate::fundo::pedir(&format!("disp-{tipo}"), move || trabalho(&nome, &valor)))
    }

    /// Resposta do `operar` (uma vez); `""` enquanto roda.
    pub fn operar_resultado(self: Pin<&mut Self>, tipo: QString) -> QString {
        QString::from(&crate::fundo::resultado(&format!("disp-{}", String::from(&tipo))))
    }

    /// Estado atual (`"Estado|detalhe"` ou `"erro: …"`).
    pub fn estado_de(self: Pin<&mut Self>, nome: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::dispositivos::estado_em(&base, &crate::dispositivos::imagens_da_config(&base), &String::from(&nome)) {
            Ok((estado, detalhe)) => QString::from(&format!(
                "{}|{detalhe}",
                crate::dispositivos::estado_nome(estado)
            )),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Telemetria do GuardaCadeia (`"fonte|estado|detalhe"`, uma por linha).
    pub fn telemetria(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::dispositivos::ultima_amostra())
    }

    /// Liga a sonda periódica (`"ok"` ou `"erro: …"`).
    pub fn telemetria_iniciar(self: Pin<&mut Self>, ms: QString) -> QString {
        let ms = String::from(&ms);
        match ms.trim().parse::<u64>() {
            Ok(n) => match crate::dispositivos::sonda_iniciar(n) {
                Ok(()) => QString::from("ok"),
                Err(e) => QString::from(&format!("erro: {e}")),
            },
            Err(_) => QString::from(&format!("erro: intervalo inválido: {ms}")),
        }
    }

    /// Para a sonda (`"ok"` ou `"erro: sem sonda"`).
    pub fn telemetria_parar(self: Pin<&mut Self>) -> QString {
        if crate::dispositivos::sonda_parar() {
            QString::from("ok")
        } else {
            QString::from("erro: sem sonda")
        }
    }

    /// Restaura de fábrica (`"ok|Criado"` ou `"erro: …"`).
    pub fn restaurar(self: Pin<&mut Self>, nome: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::dispositivos::fabrica_em(&base, &String::from(&nome)) {
            Ok(()) => QString::from("ok|Criado"),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Apaga do registro (`"ok"` ou `"erro: …"`).
    pub fn apagar(self: Pin<&mut Self>, nome: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::dispositivos::apagar_em(&base, &String::from(&nome)) {
            Ok(()) => QString::from("ok"),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Foto da tela (`"ok|file://…/tela.ppm"` ou `"erro: …"`).
    pub fn retrato_tela(self: Pin<&mut Self>, nome: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::dispositivos::retrato_em(&base, &String::from(&nome)) {
            Ok(destino) => QString::from(&format!("ok|file://{}", destino.display())),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Toque na tela (0..1 sobre a vista atual): `"ok"` ou `"erro: …"`.
    pub fn toque(
        self: Pin<&mut Self>,
        nome: QString,
        x: QString,
        y: QString,
        baixo: QString,
    ) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let nome = String::from(&nome);
        let Some(perfil) = crate::dispositivos::perfil_de(&base, &nome) else {
            return QString::from(&format!("erro: fora do registro: {nome}"));
        };
        let lido = |texto: &QString| String::from(texto).parse::<f64>().map_err(|_| "coordenada inválida".to_string());
        let (x, y) = match (lido(&x), lido(&y)) {
            (Ok(x), Ok(y)) => (x, y),
            _ => return QString::from("erro: coordenada inválida"),
        };
        let paisagem = crate::dispositivos::orientacao_em(&base, &nome).unwrap_or(false);
        let evento = match crate::dispositivos::toque_json(&perfil, x, y, String::from(&baixo) == "1", paisagem) {
            Ok(evento) => evento,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::dispositivos::entrada_em(&base, &nome, &evento) {
            Ok(()) => QString::from("ok"),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Orientação da vista (`"ok|retrato|larg|alt"` ou `"ok|paisagem|larg|alt"`,
    /// dims exibidos) ou `"erro: …"`.
    pub fn orientacao(self: Pin<&mut Self>, nome: QString) -> QString {
        Self::vista(&String::from(&nome), false)
    }

    /// Gira a vista retrato↔paisagem (mesmo protocolo do `orientacao`, com o
    /// estado novo) ou `"erro: …"`.
    pub fn girar(self: Pin<&mut Self>, nome: QString) -> QString {
        Self::vista(&String::from(&nome), true)
    }

    /// Monta e envia um gesto de 4 coordenadas (`pinca`: centro+vetor;
    /// `deslize`: dois cantos): perfil e vista do registro, `"ok"` ou
    /// `"erro: …"`. O quarteto é a forma dos dois gestos, não um acidente.
    fn gesto(
        nome: &str,
        textos: [&QString; 4],
        monta: impl FnOnce(&str, f64, f64, f64, f64, bool) -> Result<String, String>,
    ) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let nome = nome.to_string();
        let Some(perfil) = crate::dispositivos::perfil_de(&base, &nome) else {
            return QString::from(&format!("erro: fora do registro: {nome}"));
        };
        let mut nums = [0.0; 4];
        for (i, texto) in textos.iter().enumerate() {
            nums[i] = match String::from(*texto).parse::<f64>() {
                Ok(valor) => valor,
                Err(_) => return QString::from("erro: coordenada inválida"),
            };
        }
        let paisagem = crate::dispositivos::orientacao_em(&base, &nome).unwrap_or(false);
        match monta(&perfil, nums[0], nums[1], nums[2], nums[3], paisagem) {
            Ok(evento) => match crate::dispositivos::entrada_em(&base, &nome, &evento) {
                Ok(()) => QString::from("ok"),
                Err(e) => QString::from(&format!("erro: {e}")),
            },
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Deslize do dedo (0..1 sobre a vista atual): `"ok"` ou `"erro: …"`.
    pub fn deslize(
        self: Pin<&mut Self>,
        nome: QString,
        x0: QString,
        y0: QString,
        x1: QString,
        y1: QString,
    ) -> QString {
        Self::gesto(
            &String::from(&nome),
            [&x0, &y0, &x1, &y1],
            crate::dispositivos::deslize_json,
        )
    }

    /// Pinça (centro e raios 0..1 sobre a vista atual): `"ok"` ou `"erro: …"`.
    pub fn pinca(
        self: Pin<&mut Self>,
        nome: QString,
        cx: QString,
        cy: QString,
        dx: QString,
        dy: QString,
    ) -> QString {
        Self::gesto(
            &String::from(&nome),
            [&cx, &cy, &dx, &dy],
            crate::dispositivos::pinca_json,
        )
    }

    /// Tecla (`volume_up`, `power`): `"ok"` ou `"erro: …"`.
    pub fn tecla(self: Pin<&mut Self>, nome: QString, codigo: QString, baixo: QString) -> QString {
        let base = match Self::base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let nome = String::from(&nome);
        let evento = match crate::dispositivos::tecla_json(&String::from(&codigo), String::from(&baixo) == "1") {
            Ok(evento) => evento,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::dispositivos::entrada_em(&base, &nome, &evento) {
            Ok(()) => QString::from("ok"),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Pasta das capturas (`"ok|/caminho"` ou `"erro: …"`).
    pub fn pasta_capturas(self: Pin<&mut Self>) -> QString {
        match crate::dispositivos::pasta_capturas() {
            Ok(pasta) => QString::from(&format!("ok|{}", pasta.display())),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }
}

/// Aponta a casca para a versão nova (o `Loader` recarrega pelo `onPaginaChanged`).
fn recarregar(mut ponte: Pin<&mut ponte::Ponte>) {
    ponte
        .as_mut()
        .set_pagina(QString::from(&crate::stage::pagina_url()));
    ponte.as_mut().set_versao(crate::stage::versao_atual());
}
