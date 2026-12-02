import QtQuick 2.15
import QtQuick.Window 2.15
import QtQuick.Controls 2.15 as QQC
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Casca do Designer (T27): janela com o `Host.qml` instrumentado num
// `Loader`. Layout do doc/telas.md T3: barra de cima com as ações globais,
// três colunas com divisórias que se arrastam (montar · canvas · ajustar),
// seções que dobram, Código opcional ao lado do canvas e barra de baixo.
Window {
    id: janela
    visible: true
    title: "uStudio"
    // Abre ocupando a maior parte da tela; as colunas acompanham.
    width: Math.max(minimumWidth, Math.round(Screen.desktopAvailableWidth * 0.85))
    height: Math.max(minimumHeight, Math.round(Screen.desktopAvailableHeight * 0.85))
    minimumWidth: 640
    minimumHeight: 600
    // Fundo explícito: o padrão do Window é branco no Wayland e preto no
    // Xvfb, e os painéis escrevem em branco.
    color: estilo.fundo

    // Tema Global (M9.3): dobra de convergência (§4: abaixo de 80gu, uma
    // coluna — as laterais do SplitView somem e o canvas toma tudo).
    Estilo {
        id: estilo
    }
    // Também dobra antes de as colunas passarem da janela (trilho + mínimos
    // das três colunas + divisórias).
    property bool dobrado: width <= Math.max(estilo.larguraDobra, 52 + 200 + 320 + 240 + 12)

    Ponte {
        id: ponte
    }

    // Fantasma do arrasto da paleta (T31): segue o mouse, some ao soltar.
    property string arrastoTipo: ""
    Rectangle {
        id: fantasma
        visible: false
        width: 120
        height: 30
        color: estilo.acento
        opacity: 0.7
        z: 500
        Text {
            anchors.centerIn: parent
            text: janela.arrastoTipo
            color: estilo.textoForte
        }
    }

    // Central de Alertas (M25.2): banners e gaveta sobre o canvas.
    Avisos {
        id: avisos
        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            bottom: parent.bottom
        }
        z: 400
        margemTopo: 40
        ponte: ponte
    }

    function iniciarArrasto(tipo, x, y) {
        if (modo !== "canvas") {
            camada.mensagem = Idioma.tr("Modo Teste: só usa.");
            print("TESTE: arrasto travado");
            return;
        }
        arrastoTipo = tipo;
        fantasma.x = x - 60;
        fantasma.y = y - 15;
        fantasma.visible = true;
    }

    function moverArrasto(x, y) {
        fantasma.x = x - 60;
        fantasma.y = y - 15;
    }

    function terminarArrasto(tipo, x, y, andou) {
        fantasma.visible = false;
        if (modo !== "canvas") {
            return;
        }
        if (andou < 12) {
            camada.mensagem = Idioma.tr("Segure a peça e arraste até a página (só clicar não insere).");
            print("PALETA: clique curto, sem inserir");
            return;
        }
        var p = camada.mapFromItem(janela.contentItem, x, y);
        camada.inserirEm(tipo, p.x, p.y);
    }

    // A URL muda a cada versão (v1, v2, …): recarrega do disco sem
    // depender de limpar o cache do motor (ausente no cxx-qt 0.10).
    property string fonte: ""

    // Modo do centro: `canvas` edita, `teste` só usa (T41).
    property string modo: "canvas"
    // Sair do Canvas fecha a prévia do diálogo (Mapa, Teste…): ela só vale para editar.
    onModoChanged: if (modo !== "canvas") ponte.fechar_dialogo()

    // Aparelho da moldura do canvas (`livre` = sem moldura, área toda).
    property string aparelhoCanvas: "fp5"
    // Barra do aparelho (Canvas): girar, tirar a moldura e mostrar o teclado.
    property bool paisagem: false
    property bool mostrarMoldura: true
    property bool tecladoVisivel: false

    // Perfis com tela conhecida: `{id, nome, l, a, gu}` (px da tela real e
    // largura lógica estimada em gu). Sem `gridUnitPx` medido, a escala sai
    // do tamanho físico: largura em polegadas × 18 gu (celulares dão ~48 gu,
    // o tablet ~190); sem polegadas, 50 gu.
    function perfisCanvas() {
        var saida = [];
        var linhas = disp.perfis().split("\n");
        for (var i = 0; i < linhas.length; i++) {
            var p = linhas[i].split("|");
            if (p.length < 7 || p[6] === "") continue;
            var t = p[6].split("x");
            var l = parseInt(t[0], 10), a = parseInt(t[1], 10);
            var pol = p.length > 7 && p[7] !== "" ? parseFloat(p[7]) : 0;
            var gu = pol > 0 ? Math.round(l * 18 * pol / Math.sqrt(l * l + a * a)) : 50;
            saida.push({ id: p[0], nome: p[1], l: l, a: a, gu: gu });
        }
        return saida;
    }

    function perfilCanvas(id) {
        var lista = perfisCanvas();
        for (var i = 0; i < lista.length; i++) {
            if (lista[i].id === id) return lista[i];
        }
        return null;
    }

    // Câmera da barra do aparelho: salva a tela do canvas (sem moldura) em PNG.
    function capturarTela(item) {
        item.grabToImage(function (res) {
            var r = disp.pasta_capturas();
            if (r.indexOf("ok|") !== 0) {
                camada.mensagem = r;
                return;
            }
            // Página de nome repetido chega como `pasta/Main.qml`: a barra não entra no arquivo.
            var pag = lista.atual.replace(/\.qml$/, "").replace(/\//g, "_");
            var arq = r.slice(3) + "/" + (pag !== "" ? pag : "canvas") + "-" + aparelhoCanvas + "-"
                + Qt.formatDateTime(new Date(), "yyyyMMdd-hhmmss") + ".png";
            camada.mensagem = res.saveToFile(arq) ? Idioma.tr("Captura salva: %1.").arg(arq)
                                                  : Idioma.tr("não salvou a captura");
        });
    }

    function entrarTeste() {
        var r = teste.entrar();
        if (r === "ok") {
            modo = "teste";
        } else {
            camada.mensagem = r;
        }
    }

    // Rodar em andamento; `fechou` quando o app fechou sozinho (a barra
    // de baixo oferece abrir de novo).
    property bool rodando: false
    property bool fechou: false
    Timer {
        interval: 1000
        repeat: true
        running: janela.rodando
        onTriggered: {
            var e = ponte.rodar_estado();
            if (e === "rodando") return;
            janela.rodando = false;
            if (e.indexOf("fechou|") !== 0) return;
            var codigoSaida = e.split("|")[1];
            janela.fechou = true;
            camada.mensagem = codigoSaida === "0"
                ? Idioma.tr("O app fechou.")
                : Idioma.tr("O app fechou com erro (código %1); veja o Console.").arg(codigoSaida);
        }
    }

    // Tema base do projeto (Ambiance/SuruDark), relido a cada gravação.
    property string temaBase: ponte.versao >= 0 ? ponte.tema_base() : ""
    function escolherTema(nome) {
        var r = ponte.definir_base(nome);
        print("TEMA: base " + r);
        camada.mensagem = r === "ok" ? Idioma.tr("Tema do app: %1.").arg(nome) : r;
    }

    // Versão do UT do projeto (24.04/20.04), relida a cada gravação.
    property string versaoUT: ponte.versao >= 0 ? ponte.versao_ut() : ""
    function escolherVersaoUT(v) {
        var r = ponte.definir_versao_ut(v);
        print("VERSAO: " + r);
        versaoUT = ponte.versao_ut();
        camada.mensagem = r === "ok" ? Idioma.tr("Versão do UT: %1.").arg(v) : r;
    }

    // Preferências do Designer (T7). Lidas ao abrir e de novo quando as
    // Configurações fecham, para valer sem reiniciar.
    property bool salvarAuto: true
    property string unidade: "gu"
    property bool etiquetasSempre: false
    function lerPreferencias() {
        salvarAuto = conf.valor("salvar_auto") !== "false";
        unidade = conf.valor("unidade") === "px" ? "px" : "gu";
        etiquetasSempre = conf.valor("etiquetas") === "true";
    }

    // Colunas do Designer com largura fixa (não esticam com o monitor): a
    // que você arrastar fica guardada nas Configurações.
    function larguraSalva(chave, padrao) {
        var v = parseInt(conf.valor(chave), 10);
        return isNaN(v) || v <= 0 ? padrao : v;
    }
    function guardarLargura(chave, coluna) {
        if (!coluna.visible || coluna.width < 200) return;
        var nova = Math.round(coluna.width);
        if (Math.abs(nova - larguraSalva(chave, 0)) <= 2) return;
        var r = conf.definir(chave, String(nova));
        if (r !== "ok") print("COLUNAS: " + r);
    }

    // ▶ Rodar (T42): grava o pendente, checa tudo, roda `clickable desktop`.
    function rodarAgora() {
        if (!codigo.salvar()) return;
        // Janela no tamanho do aparelho do canvas, ampliada para a tela.
        var r = ponte.rodar(aparelhoCanvas,
                            Math.round(Screen.width * Screen.devicePixelRatio),
                            Math.round(Screen.height * Screen.devicePixelRatio));
        print("RODAR: " + r);
        // Dependência ausente: abre a T0 (link "Ver o que falta").
        if (r.indexOf("erro: sem ") === 0) {
            camada.mensagem = r + " " + Idioma.tr("Ver o que falta em Verificar ambiente.");
            ambiente.abrir();
            return;
        }
        if (r.indexOf("ok|") === 0) {
            rodando = true;
            fechou = false;
            camada.mensagem = Idioma.tr("Rodando no desktop (log em %1).").arg(r.slice(3));
            return;
        }
        if (r.indexOf("erro-sintaxe|") === 0) {
            var resto = r.slice("erro-sintaxe|".length);
            var i1 = resto.indexOf("|");
            var i2 = resto.indexOf("|", i1 + 1);
            var pag = resto.slice(0, i1);
            var lin = resto.slice(i1 + 1, i2);
            var msg = resto.slice(i2 + 1);
            codigo.aberto = true;
            if (!codigo.lerPagina(pag)) return;
            lista.atual = pag;
            codigo.gotoLinha(parseInt(lin, 10));
            camada.mensagem = msg;
            return;
        }
        camada.mensagem = r;
    }

    // ■ Parar (M7.4): mata o `clickable desktop` e libera nova execução.
    function pararRodar() {
        rodando = false;
        var r = ponte.parar();
        print("PARAR: " + r);
        camada.mensagem = r.indexOf("ok|") === 0 ? Idioma.tr("Rodar parado.") : r;
    }

    // Empacotar em andamento; `pronto` quando o `clickable build` termina
    // (o Console, na fonte Empacotar, mostra a cauda).
    property bool empacotando: false
    Timer {
        interval: 1000
        repeat: true
        running: janela.empacotando
        onTriggered: {
            var e = ponte.empacotar_estado();
            if (e === "empacotando") return;
            janela.empacotando = false;
            if (e.indexOf("pronto|") !== 0) return;
            var codigoSaida = e.split("|")[1];
            camada.mensagem = codigoSaida === "0"
                ? Idioma.tr("Pacote pronto.")
                : Idioma.tr("O pacote falhou (código %1); veja o Console.").arg(codigoSaida);
        }
    }

    // ● Empacotando: clicar de novo para o build (o processo e o grupo dele).
    function pararEmpacotar() {
        var r = ponte.parar_empacotar();
        print("EMPACOTAR parar: " + r);
        if (r.indexOf("ok|") === 0) {
            empacotando = false;
            camada.mensagem = Idioma.tr("Empacotamento parado.");
        } else {
            camada.mensagem = r;
        }
    }

    // ▣ Empacotar (M16.1): `clickable build` destacado, progresso no Console.
    function empacotarAgora() {
        if (!codigo.salvar()) return;
        var r = ponte.empacotar();
        print("EMPACOTAR: " + r);
        // Dependência ausente: abre a T0 (link "Ver o que falta").
        if (r.indexOf("erro: sem ") === 0) {
            camada.mensagem = r + " " + Idioma.tr("Ver o que falta em Verificar ambiente.");
            ambiente.abrir();
            return;
        }
        if (r.indexOf("ok|") === 0) {
            empacotando = true;
            camada.mensagem = Idioma.tr("Empacotando (log em %1).").arg(r.slice(3));
            return;
        }
        if (r.indexOf("erro-sintaxe|") === 0) {
            var resto = r.slice("erro-sintaxe|".length);
            var i1 = resto.indexOf("|");
            var i2 = resto.indexOf("|", i1 + 1);
            var pag = resto.slice(0, i1);
            var lin = resto.slice(i1 + 1, i2);
            var msg = resto.slice(i2 + 1);
            codigo.aberto = true;
            if (!codigo.lerPagina(pag)) return;
            lista.atual = pag;
            codigo.gotoLinha(parseInt(lin, 10));
            camada.mensagem = msg;
            return;
        }
        camada.mensagem = r;
    }

    // Desenvolvimento: `--tamanho=LxA` fixa a janela, `--codigo` abre o
    // painel Código, `--aparelho=id` escolhe a moldura, `--tela=nome` abre
    // uma tela (inicio, ambiente, novo, busca, dispositivos, emulador, padroes, cores,
    // ajustes, console, mapa) e `--captura=arq.png` salva uma imagem da
    // janela depois que a página carrega, e fecha.
    function argumento(nome) {
        var args = Qt.application.arguments;
        for (var i = 0; i < args.length; i++) {
            if (args[i].indexOf(nome + "=") === 0) return args[i].slice(nome.length + 1);
        }
        return "";
    }
    property string captura: argumento("--captura")

    function abrirTela(nome) {
        if (nome === "inicio") abrirInicio();
        else if (nome === "ambiente") ambiente.abrir();
        else if (nome === "novo") novo.abrir();
        else if (nome === "busca") busca.abrir();
        else if (nome === "dispositivos") dispositivos.abrir();
        else if (nome === "emulador") emulador.abrir("");
        else if (nome === "ajustes") ajustes.abrir();
        else if (nome === "console") consola.visivel = true;
        else if (nome === "mapa") { modo = "mapa"; roteiro.recarregar(); }
        else if (nome === "padroes") secaoPadroes.aberto = true;
        else if (nome === "cores") janela.irPara("tema");
    }

    Timer {
        id: capturar
        interval: 2500
        onTriggered: janela.contentItem.grabToImage(function(r) {
            print("CAPTURA: " + (r.saveToFile(janela.captura) ? "ok " : "falhou ") + janela.captura);
            Qt.quit();
        })
    }

    Component.onCompleted: {
        lerPreferencias();
        var tamanho = argumento("--tamanho").split("x");
        if (tamanho.length === 2) {
            width = parseInt(tamanho[0], 10);
            height = parseInt(tamanho[1], 10);
        }
        fonte = ponte.pagina;
        // Sem projeto (abriu o app puro): cai na T1 em vez do canvas vazio.
        if (fonte === "") telaInicio.abrir();
        if (Qt.application.arguments.indexOf("--codigo") >= 0) codigo.aberto = true;
        if (argumento("--aparelho") !== "") aparelhoCanvas = argumento("--aparelho");
        abrirTela(argumento("--tela"));
        if (captura !== "") capturar.start();
        if (argumento("--selecionar") !== "") selecionarDepois.start();
        if (argumento("--painel-seta") !== "") painelSetaDepois.start();
    }

    // Desenvolvimento: `--painel-seta=id` abre, no Mapa, o painel da condição da seta do botão `id`.
    Timer {
        id: painelSetaDepois
        interval: 1800
        onTriggered: roteiro.abrirPainelPorBotao(argumento("--painel-seta"))
    }

    // Desenvolvimento: `--selecionar=id` seleciona o objeto ao abrir
    // (com `--aba=funcoes`, na aba Funções).
    Timer {
        id: selecionarDepois
        interval: 700
        onTriggered: {
            var alvo = argumento("--selecionar");
            var linhas = ponte.arvore().split("\n");
            for (var i = 0; i < linhas.length; i++) {
                var p = linhas[i].split("|");
                if (p.length > 2 && p.slice(2).join("|").indexOf(alvo + " ") === 0) {
                    camada.selecionar(p[1]);
                    // `--aba=funcoes` (ou `codigo`) abre essa aba do painel.
                    if (argumento("--aba") !== "") propriedades.aba = argumento("--aba");
                    return;
                }
            }
        }
    }

    Connections {
        target: ponte
        // Passa por "" para o Loader largar a versão velha (sem quebrar o
        // `source: fonte`: nunca atribuir ao `source` direto, senão o
        // vínculo morre e o canvas fica preto).
        function onPaginaChanged() {
            fonte = "";
            Qt.callLater(function() { fonte = ponte.pagina; });
        }
        // Push da Central de Alertas (M25.2): sem polling. O cxx-qt mantém o
        // nome do signal como na ponte (`aviso_chegou`).
        function onAviso_chegou(linha) {
            avisos.mostrar(linha);
        }
        // O que o Rust publica sem signal chega a cada gravação.
        function onVersaoChanged() {
            avisos.atualizar();
        }
    }

    // Observador (T34): cada 1 s confere edição fora do Designer.
    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: {
            if (!ponte) return;
            if (fonte === "") return;
            var r = ponte.conferir();
            if (r === "igual" || r === "") return;
            if (r.indexOf("mudou ") === 0) {
                camada.pendente = camada.chaveSel;
                camada.mensagem = Idioma.tr("Arquivo atualizado de fora: %1.").arg(r.slice(6));
            } else {
                camada.mensagem = r;
            }
            print("OLHAR: " + r);
        }
    }

    Text {
        anchors.centerIn: parent
        visible: ponte.erro_inicial !== ""
        text: ponte.erro_inicial
        color: "red"
        wrapMode: Text.Wrap
        width: parent.width - 40
    }

    // Fundo de verdade (o `color` do Window não entra na captura).
    Rectangle {
        anchors.fill: parent
        color: estilo.fundo
        z: -1
    }

    // Barra lateral (doc/telas.md T1/T4): Início, Designer, Tema,
    // Dispositivos e Configurações; a tela atual fica marcada. O Tema é o
    // designer com o painel de Tema no lugar de Páginas/Árvore/Paleta.
    property bool painelTema: false
    // Painel da coluna esquerda do Designer, um por vez (como no FlutterFlow);
    // o último escolhido volta na próxima abertura.
    readonly property var paineisEsq: [
        { qual: "paginas", icone: "▤", nome: "Páginas" },
        { qual: "arvore", icone: "☰", nome: "Árvore" },
        { qual: "componentes", icone: "✚", nome: "Componentes" }
    ]
    property string painelEsq: {
        var salvo = conf.valor("painel_esquerdo");
        return (salvo === "arvore" || salvo === "componentes") ? salvo : "paginas";
    }
    function escolherPainelEsq(qual) {
        painelEsq = qual;
        painelTema = false;
        var r = conf.definir("painel_esquerdo", qual);
        if (r !== "ok") print("COLUNAS: " + r);
    }
    property string vista: telaInicio.visible ? "inicio"
                         : (dispositivos.visible ? "dispositivos" : (painelTema ? "tema" : "designer"))

    // Volta ao Início guardando antes a miniatura da página aberta (o
    // cartão do projeto nos recentes mostra a tela de verdade).
    function abrirInicio() {
        var atual = ponte.raiz_aberta();
        var arquivo = (fonte !== "" && modo === "canvas" && atual !== "") ? ini.miniatura(atual) : "";
        if (arquivo === "" || !palco.grabToImage(function (r) {
                r.saveToFile(arquivo);
                telaInicio.abrir();
            })) {
            telaInicio.abrir();
        }
    }

    function irPara(qual) {
        // Sem projeto aberto não há o que desenhar: Designer e Tema param.
        if ((qual === "designer" || qual === "tema") && fonte === "") return;
        painelTema = qual === "tema";
        if (qual !== "inicio") telaInicio.fechar();
        if (qual !== "dispositivos") dispositivos.fechar();
        if (qual === "inicio" && !telaInicio.visible) abrirInicio();
        if (qual === "dispositivos" && !dispositivos.visible) dispositivos.abrir();
    }

    Rectangle {
        id: trilho
        anchors {
            left: parent.left
            top: parent.top
            bottom: parent.bottom
        }
        width: 52
        z: 700
        color: estilo.fundoTrilho

        Rectangle {
            anchors {
                right: parent.right
                top: parent.top
                bottom: parent.bottom
            }
            width: 1
            color: estilo.linha
        }

        Column {
            id: trilhoPrincipal
            y: 8
            width: parent.width
            spacing: 4
            Repeater {
                model: [
                    { qual: "inicio", icone: "⌂", nome: "Início" },
                    { qual: "designer", icone: "✎", nome: "Designer" },
                    { qual: "tema", icone: "◐", nome: "Tema" },
                    { qual: "dispositivos", icone: "▣", nome: "Dispositivos" }
                ]
                delegate: Item {
                    width: trilho.width
                    height: 44
                    Rectangle {
                        visible: janela.vista === modelData.qual
                        width: 3
                        height: parent.height - 12
                        anchors.verticalCenter: parent.verticalCenter
                        color: estilo.acento
                    }
                    BotaoPlano {
                        // Designer e Tema sem projeto: apagados, e a dica diz o porquê.
                        readonly property bool semProjeto: (modelData.qual === "designer" || modelData.qual === "tema") && fonte === ""
                        anchors.centerIn: parent
                        width: 40
                        height: 40
                        text: modelData.icone
                        font.pixelSize: estilo.tamanhoGrande
                        corTexto: semProjeto ? estilo.textoApagado
                                 : (janela.vista === modelData.qual ? estilo.acento : estilo.textoSecundario)
                        opacity: semProjeto ? 0.5 : 1
                        dica: semProjeto ? Idioma.tr(modelData.nome) + Idioma.tr(": abra ou crie um projeto primeiro") : Idioma.tr(modelData.nome)
                        onClicked: janela.irPara(modelData.qual)
                    }
                }
            }
        }

        // Painéis da coluna esquerda do Designer: só com projeto aberto.
        Column {
            visible: fonte !== "" && (janela.vista === "designer" || janela.vista === "tema")
            anchors.top: trilhoPrincipal.bottom
            anchors.topMargin: 10
            width: parent.width
            spacing: 4
            Rectangle {
                x: 10
                width: parent.width - 20
                height: 1
                color: estilo.linha
            }
            Repeater {
                model: janela.paineisEsq
                delegate: Item {
                    width: trilho.width
                    height: 40
                    BotaoPlano {
                        objectName: "painel_" + modelData.qual
                        anchors.centerIn: parent
                        width: 36
                        height: 36
                        text: modelData.icone
                        font.pixelSize: estilo.tamanhoGrande
                        corTexto: (!janela.painelTema && janela.painelEsq === modelData.qual) ? estilo.acento : estilo.textoSecundario
                        dica: Idioma.tr(modelData.nome)
                        onClicked: janela.escolherPainelEsq(modelData.qual)
                    }
                }
            }
        }

        BotaoPlano {
            anchors {
                horizontalCenter: parent.horizontalCenter
                bottom: parent.bottom
                bottomMargin: 10
            }
            width: 40
            height: 40
            text: "⚙"
            font.pixelSize: estilo.tamanhoGrande
            corTexto: estilo.textoSecundario
            dica: Idioma.tr("Configurações")
            onClicked: ajustes.abrir()
        }
    }

    Item {
        id: designer
        anchors {
            left: trilho.right
            right: parent.right
            top: parent.top
            bottom: parent.bottom
        }
        visible: ponte.erro_inicial === ""

        // Barra de cima: página aberta (com o menu do app) e ações globais.
        Rectangle {
            id: topo
            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
            }
            height: 40
            // Acima das colunas: a dica dos botões desce sobre elas.
            z: 10
            color: estilo.fundoBarra
            // Sem largura para os nomes: só o ícone, com o nome na dica.
            readonly property bool compacta: width < 940

            Rectangle {
                anchors {
                    left: parent.left
                    right: parent.right
                    bottom: parent.bottom
                }
                height: 1
                color: estilo.linha
            }

            Row {
                anchors {
                    left: parent.left
                    leftMargin: 8
                    verticalCenter: parent.verticalCenter
                }
                spacing: 4

                BotaoPlano {
                    id: botaoApp
                    text: (lista.atual !== "" ? lista.atual : Idioma.tr("uStudio")) + "  ▾"
                    font.bold: true
                    onClicked: menuApp.open()

                    QQC.Menu {
                        id: menuApp
                        y: botaoApp.height + 4
                        background: Rectangle {
                            implicitWidth: 220
                            color: estilo.cartao
                            border.color: estilo.linha
                            radius: 4
                        }
                        delegate: QQC.MenuItem {
                            id: itemMenu
                            contentItem: Text {
                                text: itemMenu.text
                                color: estilo.texto
                                leftPadding: 4
                            }
                            background: Rectangle {
                                color: itemMenu.highlighted ? estilo.superficie : "transparent"
                            }
                        }
                        QQC.Action { text: Idioma.tr("+ Novo projeto"); onTriggered: novo.abrir() }
                        QQC.Action { text: Idioma.tr("Dispositivos"); onTriggered: dispositivos.abrir() }
                        QQC.Action { text: Idioma.tr("Emulador"); onTriggered: emulador.abrir("") }
                        QQC.Action { text: Idioma.tr("Console (Ctrl+J)"); onTriggered: consola.visivel = !consola.visivel }
                        QQC.Action { text: Idioma.tr("Configurações"); onTriggered: ajustes.abrir() }
                        QQC.Action { text: Idioma.tr("Verificar ambiente"); onTriggered: ambiente.abrir() }
                        QQC.Action { text: Idioma.tr("Início"); onTriggered: abrirInicio() }
                    }
                }
                BotaoPlano {
                    text: topo.compacta ? "🔍" : Idioma.tr("🔍 Buscar (Ctrl+K)")
                    dica: topo.compacta ? Idioma.tr("Buscar (Ctrl+K)") : ""
                    dicaAbaixo: true
                    onClicked: busca.abrir()
                }
                BotaoPlano {
                    text: topo.compacta ? "↶" : Idioma.tr("↶ Desfazer")
                    dica: topo.compacta ? Idioma.tr("Desfazer") : ""
                    dicaAbaixo: true
                    onClicked: funcoes.desfazer()
                }
                // Botão Refazer: refaz a última edição desfeita.
                BotaoPlano {
                    text: topo.compacta ? "↷" : Idioma.tr("↷ Refazer")
                    dica: topo.compacta ? Idioma.tr("Refazer") : ""
                    dicaAbaixo: true
                    onClicked: funcoes.refazer()
                }
            }

            Row {
                anchors {
                    right: parent.right
                    rightMargin: 8
                    verticalCenter: parent.verticalCenter
                }
                spacing: 4

                BotaoPlano {
                    text: topo.compacta ? "</>" : Idioma.tr("</> Código")
                    corTexto: codigo.aberto ? estilo.acento : estilo.texto
                    dica: topo.compacta ? Idioma.tr("Código") : ""
                    dicaAbaixo: true
                    onClicked: codigo.aberto = !codigo.aberto
                }
                BotaoPlano {
                    text: (topo.compacta ? "⚠" : Idioma.tr("⚠ Avisos"))
                          + (avisos.historico.length > 0 ? " " + avisos.historico.length : "")
                    corTexto: avisos.historico.length > 0 ? estilo.acento : estilo.texto
                    dica: Idioma.tr("Central de alertas")
                    dicaAbaixo: true
                    onClicked: avisos.gaveta = !avisos.gaveta
                }
                BotaoPlano {
                    id: botaoVersao
                    text: (topo.compacta ? janela.versaoUT
                                         : (janela.versaoUT === "" ? Idioma.tr("UT") : Idioma.tr("UT ") + janela.versaoUT)) + "  ▾"
                    corTexto: estilo.textoSecundario
                    dica: Idioma.tr("Versão do Ubuntu Touch do projeto (framework do manifest.json)")
                    dicaAbaixo: true
                    onClicked: menuVersao.open()
                    QQC.Menu {
                        id: menuVersao
                        y: botaoVersao.height + 4
                        background: Rectangle {
                            implicitWidth: 230
                            color: estilo.cartao
                            border.color: estilo.linha
                            radius: 4
                        }
                        ItemMenu {
                            text: Idioma.tr("24.04 (noble)")
                            marcado: janela.versaoUT === "24.04"
                            onTriggered: janela.escolherVersaoUT("24.04")
                        }
                        ItemMenu {
                            text: Idioma.tr("20.04 (focal)")
                            marcado: janela.versaoUT === "20.04"
                            onTriggered: janela.escolherVersaoUT("20.04")
                        }
                    }
                }
                BotaoPlano {
                    text: topo.compacta ? (janela.rodando ? "●" : "▶")
                                        : (janela.rodando ? Idioma.tr("● Rodando") : Idioma.tr("▶ Rodar"))
                    corTexto: janela.rodando ? estilo.estadoOk : estilo.texto
                    font.bold: true
                    dica: janela.rodando ? Idioma.tr("O app está aberto no desktop") : (topo.compacta ? Idioma.tr("Rodar") : "")
                    dicaAbaixo: true
                    onClicked: { if (!janela.rodando) rodarAgora(); }
                }
                BotaoPlano {
                    text: topo.compacta ? "■" : Idioma.tr("■ Parar")
                    font.bold: true
                    dica: topo.compacta ? Idioma.tr("Parar") : ""
                    dicaAbaixo: true
                    onClicked: pararRodar()
                }
                // Botão Empacotar: build destacado com progresso no Console.
                BotaoPlano {
                    text: topo.compacta ? (janela.empacotando ? "●" : "▣")
                                        : (janela.empacotando ? Idioma.tr("● Empacotando") : Idioma.tr("▣ Empacotar"))
                    corTexto: janela.empacotando ? estilo.estadoOk : estilo.texto
                    font.bold: true
                    dica: janela.empacotando ? Idioma.tr("Empacotando no fundo: clique para parar") : (topo.compacta ? Idioma.tr("Empacotar") : "")
                    dicaAbaixo: true
                    onClicked: { if (janela.empacotando) pararEmpacotar(); else empacotarAgora(); }
                }
            }
        }

        // Barra de baixo: seleção e mensagens.
        Rectangle {
            id: rodape
            anchors {
                left: parent.left
                right: parent.right
                bottom: parent.bottom
            }
            height: 26
            color: estilo.fundoBarra
            Rectangle {
                anchors {
                    left: parent.left
                    right: parent.right
                    top: parent.top
                }
                height: 1
                color: estilo.linha
            }
            Text {
                id: faixa
                anchors {
                    fill: parent
                    leftMargin: 10
                    rightMargin: abrirDeNovo.visible ? abrirDeNovo.width + 16 : 10
                }
                verticalAlignment: Text.AlignVCenter
                text: Idioma.msg(camada.mensagem)
                elide: Text.ElideRight
                color: estilo.textoForte
            }
            BotaoPlano {
                id: abrirDeNovo
                objectName: "abrirDeNovo"
                visible: janela.fechou && !janela.rodando
                anchors {
                    right: parent.right
                    rightMargin: 6
                    verticalCenter: parent.verticalCenter
                }
                height: 22
                text: Idioma.tr("▶ Abrir de novo")
                corTexto: estilo.acento
                onClicked: rodarAgora()
            }
        }

        Console {
            id: consola
            anchors {
                left: parent.left
                right: parent.right
                bottom: rodape.top
            }
            ponte: ponte
            cons: consolas
            lista: lista
            codigo: codigo
            camada: camada
            convidado: emulador.nome
        }

        QQC.SplitView {
            id: colunas
            anchors {
                left: parent.left
                right: parent.right
                top: topo.bottom
                bottom: consola.top
            }
            orientation: Qt.Horizontal
            handle: Rectangle {
                implicitWidth: 6
                color: QQC.SplitHandle.pressed ? estilo.acento
                     : (QQC.SplitHandle.hovered ? estilo.textoApagado : estilo.linha)
            }

            // Esquerda: montar (Páginas, Árvore, Paleta); some dobrado.
            QQC.ScrollView {
                id: esquerda
                visible: !janela.dobrado
                QQC.SplitView.preferredWidth: janela.larguraSalva("largura_esquerda", 260)
                QQC.SplitView.minimumWidth: 200
                onWidthChanged: guardarEsquerda.restart()
                Timer {
                    id: guardarEsquerda
                    interval: 1000
                    onTriggered: janela.guardarLargura("largura_esquerda", esquerda)
                }
                clip: true
                contentWidth: availableWidth

                Column {
                    width: esquerda.availableWidth

                    // Painel de Tema (barra lateral ◐): cores do app no
                    // claro e no escuro, no lugar de Páginas/Árvore/Paleta.
                    Secao {
                        visible: janela.painelTema
                        width: parent.width
                        titulo: Idioma.tr("Tema")
                        Tema {
                            id: tema
                            x: 8
                            width: parent.width - 16
                            comTitulo: false
                            ponte: ponte
                            busca: busca
                            temaBase: janela.temaBase
                            onEscolherTema: janela.escolherTema(nome)
                        }
                    }
                    Secao {
                        visible: !janela.painelTema && janela.painelEsq === "paginas"
                        width: parent.width
                        titulo: Idioma.tr("Páginas")
                        Paginas {
                            id: lista
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                        }
                    }
                    Secao {
                        visible: !janela.painelTema && janela.painelEsq === "arvore"
                        width: parent.width
                        titulo: Idioma.tr("Árvore")
                        Arvore {
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                            camada: camada
                            onMenuPedido: janela.menuDoComponente(item, x, y)
                        }
                    }
                    Secao {
                        visible: !janela.painelTema && janela.painelEsq === "componentes"
                        width: parent.width
                        titulo: Idioma.tr("Paleta")
                        Paleta {
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                            janela: janela
                        }
                    }
                }
            }

            // Centro: Canvas, Teste ou Mapa, com o Código ao lado.
            Item {
                QQC.SplitView.fillWidth: true
                QQC.SplitView.minimumWidth: 320

                // Abas de texto (a ativa sublinhada) e o tema do app.
                Rectangle {
                    id: abas
                    anchors {
                        left: parent.left
                        right: parent.right
                        top: parent.top
                    }
                    height: 34
                    color: "transparent"

                    Rectangle {
                        anchors {
                            left: parent.left
                            right: parent.right
                            bottom: parent.bottom
                        }
                        height: 1
                        color: estilo.linha
                    }

                    // Tema do app (T3.7): a base vale para o projeto inteiro,
                    // como o aparelho; as cores próprias abrem num diálogo.
                    BotaoPlano {
                        id: botaoTema
                        anchors {
                            right: parent.right
                            rightMargin: 8
                            verticalCenter: parent.verticalCenter
                        }
                        // Em pouco espaço, só o ícone (o nome fica na dica).
                        readonly property bool curto: parent.width < 480
                        text: (janela.temaBase === "Ambiance" ? (curto ? "☀" : Idioma.tr("☀ Ambiance"))
                                                              : (curto ? "☾" : Idioma.tr("☾ SuruDark"))) + "  ▾"
                        corTexto: estilo.textoSecundario
                        dica: Idioma.tr("Tema do app")
                        dicaAbaixo: true
                        onClicked: menuTema.open()
                        QQC.Menu {
                            id: menuTema
                            y: botaoTema.height + 4
                            background: Rectangle {
                                implicitWidth: 230
                                color: estilo.cartao
                                border.color: estilo.linha
                                radius: 4
                            }
                            ItemMenu {
                                text: Idioma.tr("Ambiance (claro)")
                                marcado: janela.temaBase === "Ambiance"
                                onTriggered: janela.escolherTema("Ambiance")
                            }
                            ItemMenu {
                                text: Idioma.tr("SuruDark (escuro)")
                                marcado: janela.temaBase === "SuruDark"
                                onTriggered: janela.escolherTema("SuruDark")
                            }
                            QQC.MenuSeparator {
                                contentItem: Rectangle {
                                    implicitHeight: 1
                                    color: estilo.linha
                                }
                            }
                            ItemMenu {
                                text: Idioma.tr("Cores do app (painel de Tema)…")
                                onTriggered: janela.irPara("tema")
                            }
                        }
                    }

                    Row {
                        anchors {
                            left: parent.left
                            leftMargin: 10
                            bottom: parent.bottom
                        }
                        spacing: 16

                        Repeater {
                            model: [
                                { modo: "canvas", nome: "Canvas" },
                                { modo: "mapa", nome: "Mapa" },
                                { modo: "teste", nome: "Teste" }
                            ]
                            delegate: Item {
                                width: nomeAba.implicitWidth
                                height: 33
                                Text {
                                    id: nomeAba
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Idioma.tr(modelData.nome)
                                    color: modo === modelData.modo ? estilo.textoForte : estilo.textoSecundario
                                }
                                Rectangle {
                                    anchors.bottom: parent.bottom
                                    width: parent.width
                                    height: 2
                                    color: estilo.acento
                                    visible: modo === modelData.modo
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (modelData.modo === "teste") entrarTeste();
                                        else if (modelData.modo === "mapa") { modo = "mapa"; roteiro.recarregar(); }
                                        else modo = "canvas";
                                    }
                                }
                            }
                        }
                    }
                }

                QQC.SplitView {
                    id: centro
                    anchors {
                        left: parent.left
                        right: parent.right
                        top: abas.bottom
                        bottom: parent.bottom
                    }
                    orientation: Qt.Horizontal
                    handle: Rectangle {
                        implicitWidth: 6
                        color: QQC.SplitHandle.pressed ? estilo.acento
                             : (QQC.SplitHandle.hovered ? estilo.textoApagado : estilo.linha)
                    }

                    Item {
                        id: area
                        QQC.SplitView.fillWidth: true
                        QQC.SplitView.minimumWidth: 240
                        clip: true

                        // Moldura do aparelho (doc/telas.md T3.6): a tela tem a
                        // proporção real do perfil e largura lógica estimada
                        // pelo tamanho físico (o gridUnitPx dos perfis ainda
                        // não foi medido); encolhe para caber. Página, seleção
                        // e Teste moram dentro, nas mesmas coordenadas.
                        property var perfil: janela.perfilCanvas(janela.aparelhoCanvas)
                        // Tem aparelho (tamanho da tela); a borda é opcional.
                        property bool comMoldura: perfil !== null && modo !== "mapa"
                        property bool bordaVisivel: comMoldura && janela.mostrarMoldura
                        // 0 = em pé, 1 = deitado; a troca desliza.
                        property real giro: janela.paisagem ? 1 : 0
                        Behavior on giro {
                            NumberAnimation {
                                duration: estilo.duracaoMedia
                                easing: LomiriAnimation.StandardEasing
                            }
                        }
                        readonly property real larguraBase: perfil ? units.gu(perfil.gu) : 0
                        readonly property real alturaBase: perfil ? larguraBase * perfil.a / perfil.l : 0
                        // Faixas das barras flutuantes (em cima e embaixo).
                        readonly property int faixa: 48

                        Rectangle {
                            id: borda
                            visible: area.bordaVisivel
                            x: palco.x + (palco.width - width) / 2
                            y: palco.y + (palco.height - height) / 2
                            width: (palco.width + 24) * palco.scale
                            height: (palco.height + 24) * palco.scale
                            radius: 28 * palco.scale
                            color: estilo.moldura
                            border.color: estilo.molduraBorda
                        }

                        // Nome da página, na quina da tela (como o Figma).
                        Rectangle {
                            objectName: "etiquetaPagina"
                            visible: area.comMoldura && modo === "canvas" && lista.atual !== ""
                            x: palco.x + (palco.width - palco.width * palco.scale) / 2
                            y: palco.y + (palco.height - palco.height * palco.scale) / 2 - height - (area.bordaVisivel ? 14 * palco.scale : 2)
                            width: nomeDaPagina.implicitWidth + 12
                            height: 18
                            radius: 3
                            color: estilo.elo
                            Text {
                                id: nomeDaPagina
                                anchors.centerIn: parent
                                text: lista.atual.replace(/\.qml$/, "")
                                color: estilo.moldura
                                font.pixelSize: estilo.tamanhoMiudo
                                font.bold: true
                            }
                        }

                        Item {
                            id: palco
                            width: area.comMoldura ? area.larguraBase + (area.alturaBase - area.larguraBase) * area.giro : area.width
                            height: area.comMoldura ? area.alturaBase + (area.larguraBase - area.alturaBase) * area.giro : area.height
                            x: (area.width - width) / 2
                            y: area.comMoldura ? area.faixa + (area.height - 2 * area.faixa - height) / 2 : 0
                            scale: area.comMoldura
                                   ? Math.min(1, (area.width - 48) / (width + 24),
                                                 (area.height - 2 * area.faixa - 24) / (height + 24))
                                   : 1
                            clip: true

                        Loader {
                            id: carregador
                            anchors.fill: parent
                            visible: modo === "canvas"
                            source: fonte
                            onLoaded: {
                                camada.alvo = carregador.item;
                                propriedades.previaConfirmada();
                                if (camada.pendente !== "") {
                                    camada.selecionar(camada.pendente);
                                    camada.pendente = "";
                                }
                            }
                        }

                        SelectionLayer {
                            id: camada
                            anchors.fill: parent
                            visible: modo === "canvas"
                            ponte: ponte
                            etiquetasSempre: janela.etiquetasSempre
                            onMenuPedido: janela.menuDoComponente(camada, x, y)
                        }

                        ModoTeste {
                            id: teste
                            anchors.fill: parent
                            visible: modo === "teste"
                            ponte: ponte
                        }

                        // Prévia do teclado: sobe do pé da tela (em pé ocupa ~38%, deitado ~52%).
                        TecladoPrevia {
                            anchors {
                                left: parent.left
                                right: parent.right
                                bottom: parent.bottom
                            }
                            height: Math.round(parent.height * (janela.paisagem ? 0.52 : 0.38))
                            visible: area.comMoldura && janela.tecladoVisivel && modo !== "mapa"
                            escuro: janela.temaBase === "SuruDark"
                        }
                        }

                        BarraAparelho {
                            anchors.fill: parent
                            visible: modo !== "mapa"
                            janela: janela
                            perfil: area.perfil
                            temaBase: janela.temaBase
                            onTemaPedido: janela.escolherTema(base)
                            onCapturaPedida: janela.capturarTela(palco)
                        }

                        Storyboard {
                            id: roteiro
                            anchors.fill: parent
                            visible: modo === "mapa"
                            ponte: ponte
                            camada: camada
                            lista: lista
                            janela: janela
                            onPedirDesfazer: funcoes.desfazer()
                            onPedirRefazer: funcoes.refazer()
                        }
                    }

                    // O SplitView dimensiona este Item; o Código (uma Column)
                    // só o preenche, sem disputar o tamanho com o divisor.
                    Item {
                        visible: codigo.aberto
                        QQC.SplitView.preferredWidth: Math.round(centro.width * 0.4)
                        QQC.SplitView.minimumWidth: 240

                        Codigo {
                            id: codigo
                            anchors.fill: parent
                            aberto: false
                            ponte: ponte
                            camada: camada
                            salvarAuto: janela.salvarAuto
                        }
                    }
                }
            }

            // Direita: ajustar o selecionado (Propriedades, Funções, Tema, Padrões); some dobrada.
            QQC.ScrollView {
                id: direita
                visible: !janela.dobrado
                QQC.SplitView.preferredWidth: janela.larguraSalva("largura_direita", 340)
                QQC.SplitView.minimumWidth: 240
                onWidthChanged: guardarDireita.restart()
                Timer {
                    id: guardarDireita
                    interval: 1000
                    onTriggered: janela.guardarLargura("largura_direita", direita)
                }
                clip: true
                contentWidth: availableWidth

                Column {
                    width: direita.availableWidth

                    // Objeto selecionado (T3.4): cabeçalho, abas e seções.
                    Item {
                        width: parent.width
                        height: propriedades.height + 20
                        Propriedades {
                            id: propriedades
                            x: 10
                            y: 10
                            width: parent.width - 20
                            ponte: ponte
                            camada: camada
                            codigo: codigo
                            salvarAuto: janela.salvarAuto
                            temaBase: janela.temaBase
                            unidade: janela.unidade
                        }
                    }
                    // Aba Funções do painel (T3.5).
                    Item {
                        width: parent.width
                        height: funcoes.visible ? funcoes.height + 16 : 0
                        Funcoes {
                            id: funcoes
                            x: 10
                            width: parent.width - 20
                            visible: propriedades.temSelecao && propriedades.aba === "funcoes"
                            comTitulo: false
                            comDesfazer: false
                            ponte: ponte
                            camada: camada
                            propriedades: propriedades
                        }
                    }
                    Secao {
                        width: parent.width
                        id: secaoPadroes
                        titulo: Idioma.tr("Padrões")
                        aberto: false
                        // Avisos da página e da loja somados.
                        selo: padroes.total > 0 ? String(padroes.total) : ""
                        Item {
                            width: parent.width
                            height: padroes.height + 16
                            Padroes {
                                id: padroes
                                x: 10
                                y: 6
                                width: parent.width - 20
                                comTitulo: false
                                ponte: ponte
                                camada: camada
                            }
                        }
                    }
                }
            }
        }
    }

    // Delete exclui o componente selecionado no canvas; num campo de texto
    // (painel, código) a tecla fica com o campo.
    Shortcut {
        sequences: [StandardKey.Delete]
        // Só com o designer à vista: atrás do Início ou de um diálogo a
        // pessoa não veria o que sumiu.
        enabled: modo === "canvas" && vista === "designer" && camada.chaveSel !== ""
                 && !busca.visible && !ajustes.visible && !novo.visible && !ambiente.visible
                 && !emulador.visible
                 && !(janela.activeFocusItem && janela.activeFocusItem.hasOwnProperty("cursorPosition"))
        onActivated: camada.excluirSelecionado()
    }

    // Abre o menu do componente selecionado no ponto (x, y) de `item`
    // (canvas ou Árvore).
    function menuDoComponente(item, x, y) {
        var p = item.mapToItem(janela.contentItem, x, y);
        menuComponente.paisAgora = camada.pais();
        // `id · Tipo · arquivo:linha`; sem id, o primeiro pedaço diz "(sem id)".
        var quem = ponte.descrever(camada.chaveSel).split(" · ")[0];
        menuComponente.idAgora = quem.indexOf("(sem id)") >= 0 ? "" : quem;
        menuComponente.popup(janela.contentItem, p.x, p.y);
    }

    // Menu do componente (botão direito no canvas ou na Árvore).
    // Duplicar e Envolver selecionam a peça nova depois da recarga.
    function duplicarSelecionado() {
        var r = ponte.duplicar(camada.chaveSel);
        print("DUPLICAR: " + r);
        if (r.indexOf("ok|") !== 0) { camada.mensagem = r; return; }
        camada.pendente = r.split("|")[1];
        camada.mensagem = Idioma.tr("Duplicado (Desfazer volta).");
    }
    function envolverSelecionado(tipo, nome) {
        var r = ponte.envolver(camada.chaveSel, tipo);
        print("ENVOLVER: " + r);
        if (r.indexOf("ok|") !== 0) { camada.mensagem = r; return; }
        camada.pendente = r.split("|")[1];
        camada.mensagem = Idioma.tr("Envolvido em %1 (Desfazer volta).").arg(nome);
    }
    function copiarTexto(texto, aviso) {
        if (texto.indexOf("erro: ") === 0) { camada.mensagem = texto; return; }
        areaCopia.text = texto;
        areaCopia.selectAll();
        areaCopia.copy();
        areaCopia.text = "";
        camada.mensagem = aviso;
    }
    // Só para pôr texto na área de transferência (o QML não tem outra via).
    TextEdit {
        id: areaCopia
        visible: false
    }

    QQC.Menu {
        id: menuComponente
        property var paisAgora: []
        property string idAgora: ""
        background: Rectangle {
            implicitWidth: 240
            color: estilo.cartao
            border.color: estilo.linha
            radius: 4
        }
        ItemMenu {
            objectName: "menuExcluir"
            text: Idioma.tr("Excluir (Delete)")
            perigo: true
            onTriggered: camada.excluirSelecionado()
        }
        ItemMenu {
            text: Idioma.tr("Ver no código")
            onTriggered: codigo.ir_para(camada.chaveSel)
        }
        ItemMenu {
            objectName: "menuDuplicar"
            text: Idioma.tr("Duplicar")
            onTriggered: janela.duplicarSelecionado()
        }
        ItemMenu {
            objectName: "menuEnvolverColumn"
            text: Idioma.tr("Envolver em Coluna")
            onTriggered: janela.envolverSelecionado("Column", Idioma.tr("Coluna"))
        }
        ItemMenu {
            objectName: "menuEnvolverRow"
            text: Idioma.tr("Envolver em Linha")
            onTriggered: janela.envolverSelecionado("Row", Idioma.tr("Linha"))
        }
        ItemMenu {
            objectName: "menuEnvolverItem"
            text: Idioma.tr("Envolver em Item")
            onTriggered: janela.envolverSelecionado("Item", "Item")
        }
        ItemMenu {
            objectName: "menuCopiarId"
            visible: menuComponente.idAgora !== ""
            height: visible ? implicitHeight : 0
            text: Idioma.tr("Copiar id (") + menuComponente.idAgora + ")"
            onTriggered: janela.copiarTexto(menuComponente.idAgora, Idioma.tr("id copiado: %1.").arg(menuComponente.idAgora))
        }
        ItemMenu {
            objectName: "menuCopiarQml"
            text: Idioma.tr("Copiar QML")
            onTriggered: janela.copiarTexto(ponte.trecho(camada.chaveSel), Idioma.tr("QML do componente copiado."))
        }
        QQC.MenuSeparator {
            contentItem: Rectangle { implicitHeight: 1; color: estilo.linha }
        }
        ItemMenu {
            text: Idioma.tr("Desfazer")
            onTriggered: funcoes.desfazer()
        }
        ItemMenu {
            text: Idioma.tr("Refazer")
            onTriggered: funcoes.refazer()
        }
        QQC.MenuSeparator {
            visible: menuComponente.paisAgora.length > 0
            contentItem: Rectangle { implicitHeight: 1; color: estilo.linha }
        }
        Instantiator {
            model: menuComponente.paisAgora
            delegate: ItemMenu {
                text: Idioma.tr("↑ Pai: ") + modelData.nome
                onTriggered: camada.selecionar(modelData.chave)
            }
            onObjectAdded: menuComponente.insertItem(menuComponente.count, object)
            onObjectRemoved: menuComponente.removeItem(object)
        }
    }

    Shortcut {
        sequence: "Ctrl+K"
        onActivated: busca.abrir()
    }

    Shortcut {
        sequence: "Ctrl+J"
        onActivated: consola.visivel = !consola.visivel
    }

    Shortcut {
        sequence: "Escape"
        enabled: busca.visible
        onActivated: busca.fechar()
    }

    Shortcut {
        sequence: "Escape"
        enabled: modo === "teste" && !busca.visible
        onActivated: modo = "canvas"
    }

    Shortcut {
        sequence: "Escape"
        enabled: modo === "mapa" && !busca.visible
        onActivated: modo = "canvas"
    }

    Busca {
        id: busca
        ponte: ponte
        camada: camada
        lista: lista
        onEscolhido: telaInicio.fechar()
    }

    NovoProjeto {
        id: novo
        anchors.fill: parent
        ponte: ponte
        lista: lista
        camada: camada
        onCriado: {
            // O canvas abre no aparelho escolhido em "Visualizar em".
            janela.aparelhoCanvas = novo.aparelho;
            telaInicio.fechar();
        }
    }

    PonteDispositivos {
        id: disp
    }

    PonteConsole {
        id: consolas
    }

    PonteConfig {
        id: conf
    }

    PonteAmbiente {
        id: amb
    }

    Ambiente {
        id: ambiente
        anchors.fill: parent
        ponte: amb
        camada: camada
        // A T0 mede os projetos e pode publicar avisos sem signal.
        onVisibleChanged: if (!visible) avisos.atualizar()
    }

    PonteInicio {
        id: ini
    }

    Inicio {
        id: telaInicio
        anchors {
            left: trilho.right
            right: parent.right
            top: parent.top
            bottom: parent.bottom
        }
        ponte: ponte
        inicio: ini
        camada: camada
        // Diálogos abrem por cima do Início: cancelar volta para ele, e não
        // para um designer vazio. Só o projeto criado tira o Início da frente.
        aoNovo: function() { novo.abrir(); }
        aoModelo: function(qual) { novo.abrir(qual); }
        aoAmbiente: function() { ambiente.abrir(); }
    }

    Configuracoes {
        id: ajustes
        anchors.fill: parent
        ponte: conf
        camada: camada
        ambiente: ambiente
        onVisibleChanged: if (!visible) janela.lerPreferencias()
        // Troca de idioma: o uStudio novo já abriu no mesmo projeto.
        onReabrirPedido: Qt.quit()
    }

    Dispositivos {
        id: dispositivos
        anchors {
            left: trilho.right
            right: parent.right
            top: parent.top
            bottom: parent.bottom
        }
        aoVer: function(nome) { emulador.abrir(nome); }
        // Saiu dos Dispositivos sem projeto aberto: volta ao Início.
        onVisibleChanged: if (!visible && fonte === "" && !telaInicio.visible) telaInicio.abrir()
        ponte: disp
        camada: camada
        conf: conf
    }

    Emulador {
        id: emulador
        anchors.fill: parent
        ponte: disp
        camada: camada
        aoDispositivos: function() { dispositivos.abrir(); }
    }
}
