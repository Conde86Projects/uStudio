import QtQuick 2.15
import com.ustudio.app 1.0
import QtQuick.Controls 2.15 as QQC
import Lomiri.Components 1.3

// Painel do objeto selecionado (T3.4, doc/telas.md): cabeçalho com o tipo
// e o `id:` editável, abas Propriedades · Funções · Código, busca e seções
// que dobram. As linhas vêm de `ponte.propriedades`
// ("nome|rotulo|tipo|secao|controle|opcoes|padrao|forma|atual"): o
// catálogo diz a seção e o controle, o arquivo diz o valor atual.
//
// Cada linha mostra ● quando está escrita no arquivo e ↺ para voltar ao
// padrão (apaga a linha). Expressão (`{}`) fica só leitura até pedir
// "Substituir". Lista, cor, interruptor e botões gravam na hora; campo grava
// 0,8 s depois de parar de digitar, no Enter, ao trocar a seleção e antes do
// Desfazer. Cada linha guarda a chave do objeto em que nasceu, então o
// pendente nunca vai parar no objeto selecionado depois.
Column {
    id: painel
    spacing: 8

    property var ponte: null
    property var camada: null
    property var codigo: null
    // Mantido por compatibilidade (o título agora é o cabeçalho do objeto).
    property bool comTitulo: true
    // Aba ativa: propriedades, funcoes ou codigo (o main.qml mostra Funções).
    property string aba: "propriedades"
    // Buscar filtra as linhas (o filtro grava os pendentes antes).
    property string busca: ""
    onBuscaChanged: gravarPendentes()

    readonly property bool temSelecao: camada !== null && camada !== undefined
                                       && camada.chaveSel !== ""
    // Duas colunas quando cabe.
    readonly property bool largo: width >= 250

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    // ── Recarga ─────────────────────────────────────────────────────────
    // As linhas se remontam depois de cada gravação para mostrar o valor
    // novo, mas nunca no meio da digitação (perderia o foco): espera o
    // campo soltar o foco.
    property int revisao: 0
    property bool campoEmFoco: false
    // Preferências do Designer (T7), vindas do main.qml: gravar ao parar
    // de digitar e a unidade de um número puro numa medida.
    property bool salvarAuto: true
    // Tema do projeto ("Ambiance", "SuruDark" ou "" = padrão Ambiance): as
    // amostras dos papéis do tema saem dele, não do tema do uStudio.
    property string temaBase: ""

    // Item escondido só para ler a paleta do tema do projeto (fora do
    // Column visível: invisível não ocupa lugar).
    StyledItem {
        id: temaDoProjeto
        visible: false
        theme: ThemeSettings {
            name: "Lomiri.Components.Themes." + (painel.temaBase !== "" ? painel.temaBase : "Ambiance")
        }
    }
    property string unidade: "gu"
    // A unidade do valor escrito (gu ou px); sem valor, a das Configurações.
    function unidadeDe(forma, atual) {
        return forma === "gu" ? "gu" : (forma === "literal" && atual !== "" ? "px" : unidade);
    }
    // Número puro numa medida em px vai como `16px` (o motor grava 16).
    function comUnidade(u, texto) {
        return u === "px" && /^\s*-?\d+([.,]\d+)?\s*$/.test(texto) ? texto.trim() + "px" : texto;
    }
    property bool recargaPendente: false
    function pedirRecarga() {
        if (campoEmFoco) recargaPendente = true;
        else revisao++;
    }
    onCampoEmFocoChanged: {
        if (!campoEmFoco && recargaPendente) {
            recargaPendente = false;
            revisao++;
        }
    }
    Connections {
        target: painel.ponte
        ignoreUnknownSignals: true
        function onVersaoChanged() { painel.pedirRecarga(); }
    }

    // ── Cabeçalho do objeto ─────────────────────────────────────────────
    Item {
        width: painel.width
        height: 30
        visible: painel.temSelecao
        Rectangle {
            id: selo
            width: 24
            height: 24
            radius: estilo.raioPequeno
            anchors.verticalCenter: parent.verticalCenter
            color: estilo.superficie
            Text {
                anchors.centerIn: parent
                text: painel.letraDoTipo(painel.selecao, painel.revisao)
                color: estilo.textoForte
                font.bold: true
            }
        }
        // Objeto em edição (id · Tipo): trocar a seleção nunca passa despercebido.
        Text {
            objectName: "objetoEditado"
            anchors {
                left: selo.right
                leftMargin: 8
                right: botaoCodigo.left
                rightMargin: 6
                verticalCenter: parent.verticalCenter
            }
            text: painel.objetoEditado(painel.selecao, ponte ? ponte.versao : 0)
            color: estilo.textoForte
            font.bold: true
            elide: Text.ElideRight
        }
        BotaoPlano {
            id: botaoCodigo
            anchors {
                right: parent.right
                verticalCenter: parent.verticalCenter
            }
            text: "</>"
            dica: Idioma.tr("Ver no código")
            onClicked: { if (codigo && painel.temSelecao) codigo.ir_para(camada.chaveSel); }
        }
    }

    // `id:` editável (o motor troca a declaração e as referências).
    CampoTexto {
        id: campoId
        width: painel.width
        visible: painel.temSelecao
        exemplo: Idioma.tr("sem id")
        text: painel.idDe(painel.selecao, ponte ? ponte.versao : 0)
        property string gravado: ""
        Component.onCompleted: gravado = text
        onTextChanged: if (!focado) gravado = text
        function gravarPendente() {
            if (text !== "" && text !== gravado && painel.renomear(text)) gravado = text;
        }
        onAccepted: gravarPendente()
        onParou: if (painel.salvarAuto) gravarPendente()
    }

    // Abas.
    Rectangle {
        width: painel.width
        height: 32
        visible: painel.temSelecao
        radius: estilo.raioMedio
        color: estilo.campo
        Row {
            anchors.fill: parent
            anchors.margins: 3
            Repeater {
                model: [
                    { qual: "propriedades", nome: "Propriedades" },
                    { qual: "funcoes", nome: "Funções" },
                    { qual: "codigo", nome: "Código" }
                ]
                delegate: Rectangle {
                    width: (painel.width - 6) / 3
                    height: parent.height
                    radius: estilo.raioPequeno
                    color: painel.aba === modelData.qual ? estilo.superficie : "transparent"
                    Text {
                        anchors.centerIn: parent
                        text: Idioma.tr(modelData.nome)
                        color: painel.aba === modelData.qual ? estilo.textoForte : estilo.textoSecundario
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            painel.gravarPendentes();
                            painel.aba = modelData.qual;
                        }
                    }
                }
            }
        }
    }

    Text {
        width: painel.width
        visible: !painel.temSelecao
        text: Idioma.tr("Selecione um objeto no canvas ou na árvore.")
        wrapMode: Text.WordWrap
        color: estilo.textoSecundario
    }

    // Busca por rótulo ou nome QML (filtra sem sair da seleção).
    CampoTexto {
        width: painel.width
        visible: painel.temSelecao && painel.aba === "propriedades"
        exemplo: Idioma.tr("🔍 buscar propriedade…")
        onTextChanged: painel.busca = text
    }

    // ── Aba Código: o bloco QML só deste objeto ─────────────────────────
    Column {
        width: painel.width
        spacing: 6
        visible: painel.temSelecao && painel.aba === "codigo"
        Rectangle {
            width: parent.width
            height: blocoTexto.implicitHeight + 16
            radius: estilo.raioPequeno
            color: estilo.campo
            border.color: estilo.linha
            Text {
                id: blocoTexto
                x: 8
                y: 8
                width: parent.width - 16
                text: painel.aba === "codigo"
                      ? painel.blocoDoObjeto(painel.selecao, ponte ? ponte.versao : 0) : ""
                color: estilo.texto
                font.family: "monospace"
                wrapMode: Text.WrapAnywhere
            }
        }
        BotaoPlano {
            text: Idioma.tr("Editar no código")
            onClicked: { if (codigo && painel.temSelecao) codigo.ir_para(camada.chaveSel); }
        }
    }

    // ── Dados ───────────────────────────────────────────────────────────
    // Linhas do selecionado (os campos que faltam ganham padrão).
    function linhas(rev) {
        if (!ponte || !camada || camada.chaveSel === "") return [];
        var bruto = ponte.propriedades(camada.chaveSel).split("\n");
        var saida = [];
        for (var i = 0; i < bruto.length; i++) {
            if (bruto[i] === "" || bruto[i].indexOf("erro: ") === 0) continue;
            var p = bruto[i].split("|");
            saida.push({
                nome: p[0], texto: Idioma.tr(p[1]), tipo: p[2],
                secao: (p.length > 3 && p[3] !== "") ? p[3] : "Geral",
                controle: (p.length > 4 && p[4] !== "") ? p[4] : "campo",
                opcoes: (p.length > 5 && p[5] !== "") ? p[5].split(",") : [],
                padrao: (p.length > 6) ? p[6] : "",
                forma: (p.length > 7) ? p[7] : "",
                atual: (p.length > 8) ? p.slice(8).join("|") : ""
            });
        }
        return saida;
    }

    property var todas: linhas(revisao)

    // Seções na ordem em que chegam (o Rust já ordena).
    function secoes(lista) {
        var saida = [];
        for (var i = 0; i < lista.length; i++) {
            if (saida.indexOf(lista[i].secao) < 0) saida.push(lista[i].secao);
        }
        return saida;
    }

    // Linhas da seção, já filtradas pela busca (rótulo ou nome QML).
    function linhasDaSecao(lista, s, q) {
        var saida = [];
        q = q.toLowerCase();
        for (var i = 0; i < lista.length; i++) {
            var item = lista[i];
            if (item.secao !== s) continue;
            if (q !== "" && item.texto.toLowerCase().indexOf(q) < 0
                    && item.nome.toLowerCase().indexOf(q) < 0) continue;
            saida.push(item);
        }
        return saida;
    }

    // Grupo desenhado num controle só: estilo [I][U][S], margens e margens
    // internas (padding) na caixa dos quatro lados.
    readonly property var nomesRecuo: ["padding", "topPadding", "leftPadding",
                                       "rightPadding", "bottomPadding"]
    function grupoDe(item) {
        if (!item) return "";
        if (item.controle === "estilo") return "estilo";
        if (item.controle === "margens") return "margens";
        if (nomesRecuo.indexOf(item.nome) >= 0) return "recuo";
        return "";
    }

    // Linhas de um mesmo grupo na seção.
    function doGrupo(lista, grupo) {
        var saida = [];
        if (!lista) return saida;
        for (var i = 0; i < lista.length; i++) {
            if (grupoDe(lista[i]) === grupo) saida.push(lista[i]);
        }
        return saida;
    }

    // Opção que dá para gravar (valor da API ou texto entre aspas); o
    // catálogo às vezes traz uma dica ("0 a 1"), que vira só exemplo.
    function opcoesValidas(opcoes) {
        var saida = [];
        for (var i = 0; i < opcoes.length; i++) {
            if (/^("[^"]*"|[A-Za-z_][A-Za-z0-9_.]*)$/.test(opcoes[i])) saida.push(opcoes[i]);
        }
        return saida;
    }

    // ── Textos ──────────────────────────────────────────────────────────
    // Padrão limpo para o cinza (sem explicação técnica nem aspas vazias).
    function padraoLimpo(p) {
        if (p === "" || p === "\"\"") return "";
        if (p.indexOf("do tema") === 0) return "do tema";
        if (p.indexOf("Qt.rgba(0, 0, 0, 0)") === 0 || p === "transparent") return "transparente";
        if (p.indexOf("[]") === 0) return "nenhuma";
        if (p === "null") return "nenhum";
        var i = p.indexOf(" (");
        if (i > 0) p = p.slice(0, i);
        if (p.length >= 2 && p[0] === "\"" && p[p.length - 1] === "\"") p = p.slice(1, -1);
        // Número fica número ("100.0" → "100"); o maior inteiro é "sem limite".
        if (/^-?[0-9]+(\.[0-9]+)?$/.test(p)) {
            var n = parseFloat(p);
            if (n >= 1000000) return "sem limite";
            return String(n).replace(".", ",");
        }
        return nomeDe(p);
    }

    // Propriedade que recebe um objeto (cabeçalho, lista de ações): não
    // cabe num campo; o painel aponta para o código.
    function ehObjeto(item) {
        if (!item) return false;
        for (var i = 0; i < item.opcoes.length; i++)
            if (item.opcoes[i].indexOf("{") >= 0) return true;
        return item.padrao.indexOf("[]") === 0 || item.padrao === "null";
    }

    // Faixa da barra de valor: Opacidade de 0 a 1; nos outros, o mínimo e o
    // máximo do próprio objeto (escritos ou padrão), senão 0 a 100.
    function faixaDe(item, lista) {
        if (!item || item.nome === "opacity") return [0, 1];
        var lido = function(nome, padrao) {
            for (var i = 0; lista && i < lista.length; i++) {
                if (lista[i].nome !== nome) continue;
                var v = parseFloat(lista[i].forma !== "" ? lista[i].atual : lista[i].padrao);
                return isNaN(v) ? padrao : v;
            }
            return padrao;
        };
        var min = lido("minimumValue", 0);
        var max = lido("maximumValue", 100);
        return max > min ? [min, max] : [0, 100];
    }

    // Nome em português de um valor da API (lista); sem tradução, o nome
    // depois do último ponto, separado nas maiúsculas.
    readonly property var nomes: ({
        "Label.XxSmall": "Minúsculo", "Label.XSmall": "Muito pequeno",
        "Label.Small": "Pequeno", "Label.Medium": "Médio",
        "Label.Large": "Grande", "Label.XLarge": "Muito grande",
        "Font.Thin": "Fino", "Font.ExtraLight": "Extraleve", "Font.Light": "Leve",
        "Font.Normal": "Normal", "Font.Medium": "Médio", "Font.DemiBold": "Seminegrito",
        "Font.Bold": "Negrito", "Font.ExtraBold": "Extranegrito", "Font.Black": "Preto",
        "Font.MixedCase": "Como escrito", "Font.AllUppercase": "TUDO MAIÚSCULO",
        "Font.AllLowercase": "tudo minúsculo", "Font.SmallCaps": "Versalete",
        "Font.Capitalize": "Iniciais Maiúsculas",
        "Text.ElideNone": "Sem corte", "Text.ElideLeft": "… no início",
        "Text.ElideMiddle": "… no meio", "Text.ElideRight": "… no fim",
        "Text.NoWrap": "Sem quebra", "Text.WordWrap": "Palavra",
        "Text.WrapAnywhere": "Qualquer ponto",
        "Text.WrapAtWordBoundaryOrAnywhere": "Palavra ou qualquer ponto",
        "Text.Wrap": "Automática",
        "TextEdit.NoWrap": "Sem quebra", "TextEdit.WordWrap": "Palavra",
        "TextEdit.WrapAnywhere": "Qualquer ponto",
        "TextEdit.WrapAtWordBoundaryOrAnywhere": "Palavra ou qualquer ponto",
        "TextEdit.Wrap": "Automática",
        "Text.AutoText": "Automático", "Text.PlainText": "Texto simples",
        "Text.StyledText": "Com estilo", "Text.RichText": "Rico (HTML)",
        "Text.MarkdownText": "Markdown",
        "TextEdit.AutoText": "Automático", "TextEdit.PlainText": "Texto simples",
        "TextEdit.RichText": "Rico (HTML)", "TextEdit.MarkdownText": "Markdown",
        "Text.Normal": "Nenhum", "Text.Outline": "Contorno",
        "Text.Raised": "Relevo", "Text.Sunken": "Afundado",
        "Text.FixedSize": "Fixo", "Text.HorizontalFit": "Cabe na largura",
        "Text.VerticalFit": "Cabe na altura", "Text.Fit": "Cabe no espaço",
        "Text.QtRendering": "Qt", "Text.NativeRendering": "Nativa",
        "Text.ProportionalHeight": "Proporcional", "Text.FixedHeight": "Fixa",
        "TextInput.Normal": "Normal", "TextInput.Password": "Senha",
        "TextInput.NoEcho": "Oculto", "TextInput.PasswordEchoOnEdit": "Senha ao editar",
        "Qt.ImhNone": "Padrão", "Qt.ImhEmailCharactersOnly": "E-mail",
        "Qt.ImhDigitsOnly": "Só números", "Qt.ImhFormattedNumbersOnly": "Números com vírgula",
        "Qt.ImhUrlCharactersOnly": "Endereço (URL)", "Qt.ImhDialableCharactersOnly": "Telefone",
        "Qt.ImhNoPredictiveText": "Sem sugestão", "Qt.ImhNoAutoUppercase": "Sem maiúscula automática",
        "Qt.ImhSensitiveData": "Dado sensível",
        "Qt.LeftToRight": "Esquerda → direita", "Qt.RightToLeft": "Direita → esquerda",
        "Qt.AlignLeft": "Esquerda", "Qt.AlignHCenter": "Centro", "Qt.AlignRight": "Direita",
        "Qt.AlignTop": "Em cima", "Qt.AlignVCenter": "Meio", "Qt.AlignBottom": "Embaixo",
        "Image.Stretch": "Esticar", "Image.PreserveAspectFit": "Caber inteira",
        "Image.PreserveAspectCrop": "Preencher (corta)", "Image.Tile": "Repetir",
        "Image.TileVertically": "Repetir na vertical", "Image.TileHorizontally": "Repetir na horizontal",
        "Image.Pad": "Tamanho original",
        "LomiriShape.Flat": "Plana", "LomiriShape.Inset": "Afundada",
        "LomiriShape.DropShadow": "Com sombra",
        "LomiriShape.Stretch": "Esticar", "LomiriShape.PreserveAspectFit": "Caber inteira",
        "LomiriShape.PreserveAspectCrop": "Preencher (corta)", "LomiriShape.Pad": "Tamanho original",
        "LomiriShape.Repeat": "Repetir",
        "LomiriShape.SolidColor": "Cor sólida", "LomiriShape.VerticalGradient": "Degradê vertical",
        "LomiriShape.Transparent": "Transparente",
        "ListView.Vertical": "Vertical", "ListView.Horizontal": "Horizontal",
        "ListView.TopToBottom": "De cima para baixo", "ListView.BottomToTop": "De baixo para cima",
        "ListView.NoSnap": "Livre", "ListView.SnapToItem": "Para no item",
        "ListView.SnapOneItem": "Um item por vez",
        "Flickable.VerticalFlick": "Vertical", "Flickable.HorizontalFlick": "Horizontal",
        "Flickable.HorizontalAndVerticalFlick": "Os dois sentidos",
        "Flickable.AutoFlickDirection": "Automático", "Flickable.AutoFlickIfNeeded": "Só se precisar",
        "Flickable.StopAtBounds": "Para na borda", "Flickable.DragOverBounds": "Arrasta além da borda",
        "Flickable.OvershootBounds": "Passa da borda", "Flickable.DragAndOvershootBounds": "Arrasta e passa da borda",
        "Grid.LeftToRight": "Por linhas", "Grid.TopToBottom": "Por colunas",
        "BottomEdgeHint.Inactive": "Inativa", "BottomEdgeHint.Hidden": "Escondida",
        "BottomEdgeHint.Active": "Ativa", "BottomEdgeHint.Locked": "Travada",
        "TextInput.SelectCharacters": "Por letra", "TextInput.SelectWords": "Por palavra",
        "TextEdit.SelectCharacters": "Por letra", "TextEdit.SelectWords": "Por palavra",
        "ListView.InlineHeader": "Rola junto", "ListView.OverlayHeader": "Fixo por cima",
        "ListView.PullBackHeader": "Some ao rolar",
        "ListView.InlineFooter": "Rola junto", "ListView.OverlayFooter": "Fixo por cima",
        "ListView.PullBackFooter": "Some ao rolar",
        "ListView.ApplyRange": "Aplicar faixa", "ListView.StrictlyEnforceRange": "Faixa estrita",
        "ListView.NoHighlightRange": "Sem faixa",
        "ViewSection.FullString": "Texto inteiro", "ViewSection.FirstCharacter": "Primeira letra",
        "ViewSection.InlineLabels": "No meio da lista", "ViewSection.CurrentLabelAtStart": "Atual no topo",
        // Tema deste componente.
        "Ambiance": "Claro (Ambiance)", "SuruDark": "Escuro (SuruDark)",
        "ViewSection.NextLabelAtEnd": "Próximo no fim",
        "critical": "Crítica", "low": "Baixa", "normal": "Normal",
        "PositionSource.AllPositioningMethods": "Todos (GPS e rede)",
        "PositionSource.SatellitePositioningMethods": "Só satélite (GPS)",
        "PositionSource.NonSatellitePositioningMethods": "Só rede",
        "PositionSource.NoPositioningMethods": "Nenhum",
        "left": "À esquerda", "right": "À direita",
        "small": "Pequeno", "medium": "Médio", "large": "Grande"
    })
    function nomeDe(valor) {
        var limpo = valor;
        if (limpo.length >= 2 && limpo[0] === "\"" && limpo[limpo.length - 1] === "\"")
            limpo = limpo.slice(1, -1);
        if (nomes[limpo] !== undefined) return nomes[limpo];
        // Página (`LoginPage.qml`) aparece pelo nome, sem a extensão.
        if (/\.qml$/.test(limpo)) return limpo.slice(0, -4);
        var ponto = limpo.lastIndexOf(".");
        var fim = ponto >= 0 ? limpo.slice(ponto + 1) : limpo;
        return fim.replace(/([a-z])([A-Z])/g, "$1 $2");
    }

    // Letra do selo do tipo (T de Texto, B de Botão…).
    function letraDoTipo(chave, rev) {
        if (!ponte || chave === "") return "";
        var partes = ponte.descrever(chave).split(" · ");
        var tipo = partes.length > 1 ? partes[1] : partes[0];
        if (tipo.indexOf("Label") >= 0) return "T";
        return tipo.length > 0 ? tipo[0] : "";
    }

    // `id · Tipo` do rótulo da chave; sem id, só `Tipo (sem id)`. A versão
    // entra só para recalcular depois de gravar (renomear o id).
    function objetoEditado(chave, versao) {
        if (!ponte || chave === "") return "";
        var partes = ponte.descrever(chave).split(" · ");
        if (partes[0] === "") return "";
        if (partes.length < 2 || partes[0].indexOf("(sem id)") >= 0) return partes[0];
        return partes[0] + " · " + partes[1];
    }

    // Só o `id` (`""` sem id). A versão recalcula depois de renomear.
    function idDe(chave, versao) {
        if (!ponte || chave === "") return "";
        var partes = ponte.descrever(chave).split(" · ");
        if (partes.length < 2 || partes[0].indexOf("(sem id)") >= 0) return "";
        return partes[0];
    }

    // Bloco do objeto na página atual: da linha dele até a chave que fecha.
    function blocoDoObjeto(chave, versao) {
        if (!ponte || chave === "" || typeof ponte.codigo_ler !== "function") return "";
        var texto = ponte.codigo_ler();
        var n = ponte.codigo_linha(chave);
        if (texto.indexOf("erro: ") === 0 || n < 1) return Idioma.tr("Fora da página atual.");
        var linhasTexto = texto.split("\n");
        var saida = [];
        var nivel = 0;
        var abriu = false;
        for (var i = n - 1; i < linhasTexto.length; i++) {
            var l = linhasTexto[i];
            saida.push(l);
            for (var c = 0; c < l.length; c++) {
                if (l[c] === "{") { nivel++; abriu = true; }
                else if (l[c] === "}") nivel--;
            }
            if (abriu && nivel <= 0) break;
        }
        // Tira o recuo comum.
        var recuo = saida.length > 0 ? saida[0].match(/^\s*/)[0].length : 0;
        for (var k = 0; k < saida.length; k++) saida[k] = saida[k].slice(Math.min(recuo, saida[k].match(/^\s*/)[0].length));
        return saida.join("\n");
    }

    // ── Gravar ──────────────────────────────────────────────────────────
    // Grava no objeto `chave`; só re-seleciona se ele ainda é o selecionado.
    function gravar(chave, nome, texto) {
        if (!ponte || !camada || chave === "") return false;
        var r = ponte.definir(chave, nome, texto);
        print("PROPS: " + r);
        return resposta(chave, r);
    }

    // Importa a mídia externa quando preciso e grava o caminho relativo
    // (M17.2): o campo de arquivo nunca persiste caminho absoluto cru.
    function vincular(chave, nome, fonte) {
        if (!ponte || !camada || chave === "" || fonte === "") return false;
        var r = ponte.vincular_asset(chave, nome, fonte);
        print("PROPS: " + r);
        return resposta(chave, r);
    }

    function resposta(chave, r) {
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return false;
        }
        if (chave === camada.chaveSel) camada.pendente = r.split("|")[1];
        camada.mensagem = r.split("|")[2];
        previaConfirmada();
        return true;
    }

    // ── Prévia ao vivo (piloto) ─────────────────────────────────────────
    // Só em memória: nunca grava, nunca versiona, nunca entra no desfazer.
    // Commit, recarga ou troca de seleção a descarta.
    property var previa: null
    property bool previaAtiva: false

    function prever(chave, nome, texto, tipo) {
        if (!camada || !camada.alvo || chave === "") return;
        var alvo = null;
        try {
            alvo = camada.porChave(camada.alvo, chave);
        } catch (e) {
            previaConfirmada();
            return;
        }
        if (!alvo) { descartarPrevia(true); return; }
        var valor = texto;
        if (tipo === "medida") {
            if (texto.trim() === "") { descartarPrevia(true); return; }
            var n = Number(texto.replace(",", "."));
            if (isNaN(n)) return;
            valor = n;
        } else if (tipo === "cor") {
            var t = texto.trim();
            var hex = /^#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(t);
            if (!hex && t.indexOf("theme.") !== 0 && t.indexOf("Theme.") !== 0) return;
        }
        if (!previa || previa.alvo !== alvo || previa.prop !== nome) {
            descartarPrevia(true);
            try {
                previa = {alvo: alvo, prop: nome, anterior: alvo[nome], chave: chave, nome: nome};
            } catch (e) {
                previaConfirmada();
                return;
            }
        }
        try {
            alvo[nome] = valor;
        } catch (e) {
            descartarPrevia(false);
            return;
        }
        previaAtiva = true;
    }

    function descartarPrevia(restaurar) {
        if (previa && previa.alvo && restaurar) {
            try {
                previa.alvo[previa.prop] = previa.anterior;
            } catch (e) {
                // Item morto pela recarga: nada a restaurar.
            }
        }
        previaConfirmada();
    }

    function previaConfirmada() {
        previa = null;
        previaAtiva = false;
    }

    function previaPara(chave, nome) {
        return previa !== null && previa.chave === chave && previa.nome === nome;
    }

    function arquivoDaChave(chave) {
        if (chave.indexOf("us:") !== 0) return "";
        return chave.slice(3).split("#")[0];
    }

    // Grava cor com pin: literal vira detach com o vínculo deslocado.
    function gravarCor(chave, nome, valor, ligacao) {
        if (valor.charAt(0) === '"' && valor.charAt(1) === "#" && ponte) {
            var r = ponte.destacar_gravar(arquivoDaChave(chave), chave, nome, ligacao, valor);
            if (r.indexOf("ok") !== 0) {
                camada.mensagem = r;
                return false;
            }
        }
        return gravar(chave, nome, valor);
    }

    // Volta ao tema: apaga a linha e remove o registro de detach.
    function reverterCor(chave, nome) {
        if (!voltarAoPadrao(chave, nome)) return false;
        if (ponte) ponte.destacar_reverter(arquivoDaChave(chave), chave, nome);
        return true;
    }

    // Renomeia o `id:` do selecionado (cabeçalho); inválido explica na barra.
    function renomear(novo) {
        if (!ponte || !camada || camada.chaveSel === "") return false;
        var r = ponte.renomear_id(camada.chaveSel, novo);
        print("PROPS: " + r);
        return resposta(camada.chaveSel, r);
    }

    // Grava o texto do campo; campo apagado volta ao padrão.
    function aplicar(chave, nome, texto) {
        return texto === "" ? voltarAoPadrao(chave, nome) : gravar(chave, nome, texto);
    }

    // O ↺ apaga a linha, voltando ao padrão do catálogo.
    function voltarAoPadrao(chave, nome) {
        if (!ponte || !camada || chave === "") return false;
        var r;
        if (nome === "posicao") r = ponte.posicionar(chave, "nenhum", "nenhum");
        else if (nome === "so_em") r = ponte.so_em(chave, "todos");
        else r = ponte.remover(chave, nome);
        print("PROPS: " + r);
        return resposta(chave, r);
    }

    function posicionar(chave, h, v) {
        if (!ponte || !camada || chave === "") return false;
        var r = ponte.posicionar(chave, h, v);
        print("PROPS: " + r);
        return resposta(chave, r);
    }

    function soEm(chave, qual) {
        if (!ponte || !camada || chave === "") return false;
        var r = ponte.so_em(chave, qual);
        print("PROPS: " + r);
        return resposta(chave, r);
    }

    // Linhas com texto ainda não gravado (cada uma sabe o seu objeto).
    property var pendentes: []

    function registrar(linha) {
        if (pendentes.indexOf(linha) < 0) pendentes.push(linha);
    }

    // Sai da lista quando já gravou (ou não tem o que gravar) e ao ser
    // destruída: a lista nunca guarda linha morta.
    function esquecer(linha) {
        var i = pendentes.indexOf(linha);
        if (i >= 0) pendentes.splice(i, 1);
    }

    // Grava o que estiver digitado e ainda não gravado (o Desfazer chama).
    function gravarPendentes() {
        var lista = pendentes;
        pendentes = [];
        for (var i = 0; i < lista.length; i++) {
            // Linha cujo contexto já morreu (recriada numa recarga): pula.
            if (typeof lista[i].gravarPendente !== "function") continue;
            lista[i].gravarPendente();
        }
    }

    // Trocar a seleção grava antes o que ficou digitado no objeto anterior.
    property string selecao: camada ? camada.chaveSel : ""
    onSelecaoChanged: {
        gravarPendentes();
        if (previa) descartarPrevia(true);
        recargaPendente = false;
        revisao++;
    }

    // ── Seções ──────────────────────────────────────────────────────────
    Repeater {
        model: (painel.temSelecao && painel.aba === "propriedades")
               ? painel.secoes(painel.todas) : []
        delegate: Secao {
            id: secaoAtual
            width: painel.width
            // Seções do catálogo no idioma da interface; "Propriedades do X"
            // (componente da pessoa) vai pelo molde "Propriedades do {}".
            titulo: Idioma.msg(modelData)
            aberto: modelData !== "Avançado"
            property var daSecao: painel.linhasDaSecao(painel.todas, modelData, painel.busca)
            visible: daSecao.length > 0

            Flow {
                id: fluxo
                width: secaoAtual.width - 16
                x: 8
                spacing: 8
                bottomPadding: 6
                Repeater {
                    model: secaoAtual.daSecao
                    delegate: Linha {
                        item: modelData
                        lista: secaoAtual.daSecao
                        largura: fluxo.width
                    }
                }
            }
        }
    }

    // Fonte de assets/ numa peça de texto e estados da peça.
    FonteProjeto {
        width: painel.width
        visible: painel.temSelecao && painel.aba === "propriedades" && painel.busca === "" && deTexto
        ponte: painel.ponte
        chave: painel.selecao
        tipo: painel.tipoSel
        onAviso: if (painel.camada) painel.camada.mensagem = texto
        onSelecionar: if (painel.camada) painel.camada.pendente = chave
    }
    Estados {
        width: painel.width
        aberto: false
        visible: painel.temSelecao && painel.aba === "propriedades" && painel.busca === ""
        ponte: painel.ponte
        chave: painel.selecao
        idObj: painel.idDe(painel.selecao, painel.ponte ? painel.ponte.versao : 0)
        onAviso: if (painel.camada) painel.camada.mensagem = texto
        onSelecionar: if (painel.camada) painel.camada.pendente = chave
    }

    // Tipo da peça selecionada (`ListView`, `Button`…), para os blocos abaixo.
    readonly property string tipoSel: {
        var v = ponte ? ponte.versao : 0;
        if (!ponte || selecao === "") return "";
        var partes = ponte.descrever(selecao).split(" · ");
        return partes.length > 1 ? partes[1] : partes[0].replace(" (sem id)", "");
    }

    // Dados (lista ligada a um arquivo de assets; valor lembrado no celular).
    Dados {
        width: painel.width
        visible: painel.temSelecao && painel.aba === "propriedades" && painel.busca === ""
                 && (ehLista || lembravel !== null || buscavel !== null || enviavel || escutavel || sensores.length > 0)
        ponte: painel.ponte
        chave: painel.selecao
        tipo: painel.tipoSel
        idObj: painel.idDe(painel.selecao, painel.ponte ? painel.ponte.versao : 0)
        onAviso: if (painel.camada) painel.camada.mensagem = texto
        onSelecionar: if (painel.camada) painel.camada.pendente = chave
    }

    // ── Uma linha do painel ─────────────────────────────────────────────
    component Linha: Column {
        id: linha
        property var item
        property var lista: []
        property real largura: 200
        // Objeto e propriedade em que a linha nasceu: na destruição
        // (trocar a seleção) o modelo já mudou.
        property string chave: ""
        property string nome: ""
        property bool substituindo: false
        // "Trocar por valor" de um `model: ListModel { … }`: pede confirmação antes.
        property bool confirmando: false
        readonly property bool escrita: item.forma !== ""
        readonly property bool objetoComoValor: item.forma === "objeto"
        readonly property bool expressao: (item.forma === "expressao" || objetoComoValor) && !substituindo
        // Grupos desenhados uma vez, na primeira linha do grupo.
        readonly property string grupo: painel.grupoDe(item)
        readonly property bool doGrupo: grupo !== ""
        readonly property bool primeiroDoGrupo: {
            if (!doGrupo) return true;
            var g = painel.doGrupo(lista, grupo);
            return g.length > 0 && g[0].nome === item.nome;
        }
        readonly property var opcoes: painel.opcoesValidas(item.opcoes)
        readonly property bool interruptor: item.controle === "interruptor" && !expressao
        readonly property bool meia: painel.largo && grupo !== "margens" && grupo !== "recuo"
            && !painel.ehObjeto(item)
            && (item.controle === "lista" || item.controle === "cor"
                || item.controle === "medida" || item.controle === "estilo"
                || item.controle === "alinhamento"
                || (item.controle === "campo" && item.tipo !== "texto"))

        visible: primeiroDoGrupo
        width: meia ? (largura - 8) / 2 : largura
        spacing: 4

        Component.onCompleted: {
            chave = camada ? camada.chaveSel : "";
            nome = item.nome;
        }
        Component.onDestruction: painel.esquecer(linha)

        // Rótulo, ● escrito, {} expressão e ↺ padrão.
        Item {
            width: parent.width
            height: linha.interruptor ? 22 : 18
            Row {
                spacing: 5
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    text: linha.grupo === "estilo" ? Idioma.tr("Estilo")
                          : (linha.grupo === "margens" ? Idioma.tr("Cada lado")
                          : (linha.grupo === "recuo" ? Idioma.tr("Margens internas") : linha.item.texto))
                    color: estilo.textoSecundario
                    font.pixelSize: estilo.tamanhoMiudo
                    elide: Text.ElideRight
                    width: Math.min(implicitWidth, linha.width - 40)
                }
                Text {
                    visible: linha.item.forma === "expressao"
                    text: "{}"
                    color: estilo.elo
                    font.pixelSize: estilo.tamanhoMiudo
                }
                Text {
                    visible: linha.escrita && !linha.doGrupo
                    text: "●"
                    color: estilo.acento
                    font.pixelSize: estilo.tamanhoMiudo
                }
                Text {
                    visible: painel.previaPara(linha.chave, linha.nome)
                    text: "◌"
                    color: estilo.acento
                    font.pixelSize: estilo.tamanhoMiudo
                }
            }
            Chave {
                id: chaveLinha
                visible: linha.interruptor
                anchors {
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                }
                ligado: (linha.escrita ? linha.item.atual : linha.item.padrao) === "true"
                onAlternado: painel.gravar(linha.chave, linha.nome, ligado ? "false" : "true")
            }
            Text {
                // Modelo-objeto: o ↺ apagaria o ListModel sem perguntar; só o "Trocar por valor" troca.
                visible: linha.escrita && !linha.doGrupo && !(linha.objetoComoValor && !linha.substituindo)
                anchors {
                    right: linha.interruptor ? chaveLinha.left : parent.right
                    rightMargin: linha.interruptor ? 8 : 0
                    verticalCenter: parent.verticalCenter
                }
                text: "↺"
                color: toqueVolta.containsMouse ? estilo.textoForte : estilo.textoSecundario
                MouseArea {
                    id: toqueVolta
                    anchors.fill: parent
                    anchors.margins: -4
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: painel.voltarAoPadrao(linha.chave, linha.nome)
                }
            }
        }

        // Expressão: só leitura até pedir.
        Column {
            visible: linha.expressao
            width: parent.width
            spacing: 4
            Rectangle {
                width: parent.width
                height: textoExpr.implicitHeight + 12
                radius: estilo.raioPequeno
                color: estilo.campo
                border.color: estilo.linha
                Text {
                    id: textoExpr
                    x: 8
                    y: 6
                    width: parent.width - 16
                    text: linha.objetoComoValor ? linha.item.opcoes[0] : linha.item.atual
                    color: estilo.textoSecundario
                    font.family: "monospace"
                    wrapMode: Text.WrapAnywhere
                }
            }
            Flow {
                width: parent.width
                spacing: 4
                BotaoPlano {
                    text: Idioma.tr("Editar no código")
                    corTexto: estilo.elo
                    onClicked: { if (codigo) codigo.ir_para(linha.chave); }
                }
                BotaoPlano {
                    visible: !linha.confirmando
                    objectName: "trocarPorValor"
                    text: linha.objetoComoValor ? Idioma.tr("Trocar por valor") : Idioma.tr("Substituir")
                    corTexto: estilo.elo
                    onClicked: {
                        if (linha.objetoComoValor) linha.confirmando = true;
                        else linha.substituindo = true;
                    }
                }
            }
            // Confirmação: o objeto some do código (o Desfazer devolve).
            Column {
                visible: linha.confirmando
                objectName: "confirmaTroca"
                width: parent.width
                spacing: 4
                Text {
                    width: parent.width
                    text: Idioma.tr("Isto apaga o %1 deste modelo e põe um valor no lugar. O Desfazer devolve.").arg(linha.objetoComoValor ? linha.item.opcoes[0] : "")
                    color: estilo.estadoAviso
                    font.pixelSize: estilo.tamanhoMiudo
                    wrapMode: Text.WordWrap
                }
                Row {
                    spacing: 4
                    BotaoPlano {
                        objectName: "confirmarTroca"
                        text: Idioma.tr("Trocar")
                        primario: true
                        onClicked: {
                            linha.confirmando = false;
                            linha.substituindo = true;
                        }
                    }
                    BotaoPlano {
                        text: Idioma.tr("Cancelar")
                        onClicked: linha.confirmando = false
                    }
                }
            }
        }

        Loader {
            id: controle
            visible: !linha.expressao && !linha.interruptor
            width: parent.width
            sourceComponent: {
                if (linha.expressao || linha.interruptor) return null;
                if (linha.grupo === "margens" || linha.grupo === "recuo") return cMargens;
                if (linha.item.controle === "acoes") return cAcoes;
                if (linha.item.controle === "esquema") return cEsquema;
                if (linha.item.controle === "opcoes") return cOpcoes;
                if (painel.ehObjeto(linha.item)) return cObjeto;
                switch (linha.item.controle) {
                case "arquivo": return cArquivo;
                case "lista": return linha.opcoes.length > 0 ? cLista : cCampo;
                case "alinhamento": return linha.opcoes.length > 0 ? cAlinhamento : cCampo;
                case "cor": return cCor;
                case "estilo": return cEstilo;
                case "intervalo": return cIntervalo;
                case "margens": return cMargens;
                case "posicao": return cPosicao;
                case "so_em": return cSoEm;
                default: return cCampo;
                }
            }
        }

        // Campo de texto, número, medida, ícone e nome solto.
        function gravarPendente() {
            if (controle.item && typeof controle.item.gravarPendente === "function") {
                controle.item.gravarPendente();
            } else {
                painel.esquecer(linha);
            }
        }

        Component {
            id: cCampo
            CampoTexto {
                id: campo
                objectName: "campo:" + linha.nome
                width: linha.width
                text: linha.item.forma === "expressao" ? "" : linha.item.atual
                exemplo: linha.opcoes.length === 0 && linha.item.opcoes.length > 0
                         ? linha.item.opcoes.join(", ") : painel.padraoLimpo(linha.item.padrao)
                sufixo: linha.item.tipo === "medida" ? painel.unidadeDe(linha.item.forma, linha.item.atual) : ""
                property string gravado: ""
                Component.onCompleted: gravado = text
                onFocadoChanged: painel.campoEmFoco = focado
                onTextChanged: {
                    if (text === gravado) return;
                    painel.registrar(linha);
                }
                function gravarPendente() {
                    var valor = linha.item.tipo === "medida" ? painel.comUnidade(sufixo, text) : text;
                    if (text !== gravado && painel.aplicar(linha.chave, linha.nome, valor)) gravado = text;
                    painel.esquecer(linha);
                }
                onAccepted: gravarPendente()
                onParou: if (painel.salvarAuto) gravarPendente()
                onPrevia: if (linha.item.forma !== "expressao") painel.prever(linha.chave, linha.nome, text, linha.item.tipo)
            }
        }

        // Arquivo de mídia (M17.2): caminho digitado ou externo; Enter,
        // saída do campo ou o botão importam quando preciso e gravam o
        // relativo no QML — nunca o absoluto cru.
        Component {
            id: cArquivo
            Column {
                id: arquivo
                width: linha.width
                spacing: 4
                property string gravado: ""
                Component.onCompleted: gravado = campoArq.text
                function gravarPendente() {
                    var t = campoArq.text;
                    if (t !== gravado && (t === "" ? painel.voltarAoPadrao(linha.chave, linha.nome)
                                                   : painel.vincular(linha.chave, linha.nome, t))) {
                        gravado = t;
                    }
                    painel.esquecer(linha);
                }
                CampoTexto {
                    id: campoArq
                    width: parent.width
                    text: linha.item.forma === "expressao" ? "" : linha.item.atual
                    exemplo: Idioma.tr("assets/foto.png ou /caminho/externo.png")
                    onFocadoChanged: painel.campoEmFoco = focado
                    onTextChanged: {
                        if (text === gravado) return;
                        painel.registrar(linha);
                    }
                    onAccepted: arquivo.gravarPendente()
                    onParou: if (painel.salvarAuto) arquivo.gravarPendente()
                }
                Row {
                    spacing: 4
                    anchors.right: parent.right
                    BotaoPlano {
                        text: Idioma.tr("Importar e vincular")
                        corTexto: estilo.elo
                        onClicked: arquivo.gravarPendente()
                    }
                }
            }
        }

        Component {
            id: cLista
            Seletor {
                nomear: painel.nomeDe
                width: linha.width
                valor: linha.item.atual
                vazio: painel.padraoLimpo(linha.item.padrao)
                opcoes: {
                    var saida = [];
                    for (var i = 0; i < linha.opcoes.length; i++) {
                        var o = linha.opcoes[i];
                        saida.push({ valor: o, nome: painel.nomeDe(o), amostra: "" });
                    }
                    return saida;
                }
                onEscolhido: painel.gravar(linha.chave, linha.nome, valor)
            }
        }

        Component {
            id: cCor
            Column {
                width: linha.width
                spacing: 4
                property bool hex: false
                // Vínculo deslocado pelo fixo ("" = segue o tema).
                property string deslocada: ""
                Component.onCompleted: {
                    if (!ponte) return;
                    var r = ponte.destacar_ler(painel.arquivoDaChave(linha.chave), linha.chave, linha.nome);
                    if (typeof r === "string" && r.indexOf("ok|") === 0) {
                        var partes = r.split("|");
                        if (partes.length > 1 && partes[1] !== "") deslocada = partes[1];
                    }
                }
                Seletor {
                    nomear: painel.nomeDe
                    width: parent.width
                    // Hex gravado volta sem aspas; a opção fixa tem aspas.
                    valor: linha.item.forma === "literal" && linha.item.atual.indexOf("#") === 0
                           ? "\"" + linha.item.atual + "\"" : linha.item.atual
                    vazio: painel.padraoLimpo(linha.item.padrao)
                    opcoes: painel.coresDisponiveis(ponte ? ponte.versao : 0)
                    rodape: Idioma.tr("Outra cor (hex)…")
                    onEscolhido: {
                        var lig = (linha.item.atual === "" ? "theme-default" : linha.item.atual);
                        if (painel.gravarCor(linha.chave, linha.nome, valor, lig)
                            && valor.charAt(0) === '"' && valor.charAt(1) === "#") deslocada = lig;
                    }
                    onRodapeEscolhido: parent.hex = true
                }
                Row {
                    visible: deslocada !== ""
                    spacing: 8
                    Text {
                        text: Idioma.tr("fixa (era ") + deslocada + ")"
                        color: estilo.textoSecundario
                        font.pixelSize: estilo.tamanhoMiudo
                    }
                    Text {
                        text: Idioma.tr("↺ tema")
                        color: toqueTema.containsMouse ? estilo.textoForte : estilo.textoSecundario
                        font.pixelSize: estilo.tamanhoMiudo
                        MouseArea {
                            id: toqueTema
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: if (painel.reverterCor(linha.chave, linha.nome)) deslocada = ""
                        }
                    }
                }
                CampoTexto {
                    visible: parent.hex
                    width: parent.width
                    exemplo: "#rrggbb"
                    onAccepted: {
                        if (text === "") return;
                        var lig = (linha.item.atual === "" ? "theme-default" : linha.item.atual);
                        if (painel.gravarCor(linha.chave, linha.nome, "\"" + text + "\"", lig)) deslocada = lig;
                    }
                    onParou: if (painel.salvarAuto) {
                        if (text === "") return;
                        var lig2 = (linha.item.atual === "" ? "theme-default" : linha.item.atual);
                        if (painel.gravarCor(linha.chave, linha.nome, "\"" + text + "\"", lig2)) deslocada = lig2;
                    }
                    onPrevia: painel.prever(linha.chave, linha.nome, text, "cor")
                }
            }
        }

        Component {
            id: cAlinhamento
            Rectangle {
                width: Math.min(linha.width, linha.opcoes.length * 36)
                height: 28
                radius: estilo.raioPequeno
                color: "transparent"
                border.color: estilo.bordaCampo
                clip: true
                Row {
                    anchors.fill: parent
                    Repeater {
                        model: linha.opcoes
                        delegate: Rectangle {
                            readonly property bool ativo: (linha.escrita ? linha.item.atual
                                                                         : linha.item.padrao) === modelData
                            width: parent.width / linha.opcoes.length
                            height: parent.height
                            color: ativo ? estilo.selecao : (toqueAl.containsMouse ? estilo.superficie : "transparent")
                            IconeAlinhamento {
                                anchors.centerIn: parent
                                qual: modelData
                                cor: parent.ativo ? estilo.textoForte : estilo.textoSecundario
                            }
                            MouseArea {
                                id: toqueAl
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: painel.gravar(linha.chave, linha.nome, modelData)
                            }
                        }
                    }
                }
            }
        }

        // Itálico, sublinhado e tachado num grupo [I][U][S].
        Component {
            id: cEstilo
            Rectangle {
                property var membros: painel.doGrupo(linha.lista, "estilo")
                width: Math.min(linha.width, membros.length * 36)
                height: 28
                radius: estilo.raioPequeno
                color: "transparent"
                border.color: estilo.bordaCampo
                clip: true
                Row {
                    anchors.fill: parent
                    Repeater {
                        model: parent.parent.membros
                        delegate: Rectangle {
                            readonly property bool ativo: modelData.atual === "true"
                            width: parent.width / parent.parent.membros.length
                            height: parent.height
                            color: ativo ? estilo.selecao : (toqueEs.containsMouse ? estilo.superficie : "transparent")
                            Text {
                                anchors.centerIn: parent
                                text: modelData.nome === "font.italic" ? "I"
                                      : (modelData.nome === "font.underline" ? "U"
                                      : (modelData.nome === "font.strikeout" ? "S" : modelData.texto[0]))
                                font.italic: modelData.nome === "font.italic"
                                font.underline: modelData.nome === "font.underline"
                                font.strikeout: modelData.nome === "font.strikeout"
                                font.bold: true
                                color: parent.ativo ? estilo.textoForte : estilo.textoSecundario
                            }
                            MouseArea {
                                id: toqueEs
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: painel.gravar(linha.chave, modelData.nome,
                                                         parent.ativo ? "false" : "true")
                            }
                        }
                    }
                }
            }
        }

        // Barra + campo (opacidade).
        Component {
            id: cIntervalo
            Item {
                width: linha.width
                height: 28
                readonly property var faixa: painel.faixaDe(linha.item, linha.lista)
                readonly property real real: {
                    var v = parseFloat(linha.escrita ? linha.item.atual : linha.item.padrao);
                    return isNaN(v) ? faixa[0] : Math.max(faixa[0], Math.min(faixa[1], v));
                }
                // Fração 0–1 para a barra.
                readonly property real valor: (real - faixa[0]) / (faixa[1] - faixa[0])
                function arredondar(v) {
                    var largura = faixa[1] - faixa[0];
                    var casas = largura <= 1 ? 100 : (largura <= 10 ? 10 : 1);
                    return Math.round(v * casas) / casas;
                }
                Rectangle {
                    id: trilho
                    anchors {
                        left: parent.left
                        right: numero.left
                        rightMargin: 10
                        verticalCenter: parent.verticalCenter
                    }
                    height: 4
                    radius: 2
                    color: estilo.superficie
                    Rectangle {
                        width: parent.width * (arrasto.pressed ? arrasto.solto : parent.parent.valor)
                        height: parent.height
                        radius: 2
                        color: estilo.acento
                    }
                    Rectangle {
                        x: parent.width * (arrasto.pressed ? arrasto.solto : parent.parent.valor) - width / 2
                        anchors.verticalCenter: parent.verticalCenter
                        width: 14
                        height: 14
                        radius: 7
                        color: estilo.textoForte
                    }
                    MouseArea {
                        id: arrasto
                        anchors.fill: parent
                        anchors.margins: -8
                        preventStealing: true
                        property real solto: 0
                        function medir(x) { solto = Math.max(0, Math.min(1, (x - 8) / trilho.width)); }
                        onPressed: medir(mouse.x)
                        onPositionChanged: medir(mouse.x)
                        onReleased: {
                            var item = trilho.parent;
                            var v = item.faixa[0] + solto * (item.faixa[1] - item.faixa[0]);
                            painel.gravar(linha.chave, linha.nome, String(item.arredondar(v)));
                        }
                    }
                }
                CampoTexto {
                    id: numero
                    anchors.right: parent.right
                    width: 52
                    height: 28
                    text: String(parent.arredondar(parent.real)).replace(".", ",")
                    onAccepted: painel.gravar(linha.chave, linha.nome, text.replace(",", "."))
                }
            }
        }

        // Ações do cabeçalho (M20.2): cada ação é ícone, texto e destino
        // (uma página ou Voltar). Grava a lista inteira a cada mudança.
        Component {
            id: cAcoes
            Column {
                id: acoes
                width: linha.width
                spacing: 6
                property var itens: {
                    var saida = [];
                    var linhasAtuais = linha.item.forma === "acoes" && linha.item.atual !== ""
                                       ? linha.item.atual.split("\u001e") : [];
                    for (var i = 0; i < linhasAtuais.length; i++) {
                        var p = linhasAtuais[i].split("|");
                        if (p.length === 3) saida.push({ icone: p[0], texto: p[1], destino: p[2] });
                    }
                    return saida;
                }
                function gravar(lista) {
                    var linhasNovas = [];
                    for (var i = 0; i < lista.length; i++) {
                        var a = lista[i];
                        if (a.icone === "" || a.texto === "" || a.destino === "") continue;
                        linhasNovas.push(a.icone + "|" + a.texto + "|" + a.destino);
                    }
                    // Protocolo M22.1: um registro por U+001E, sem quebra bruta.
                    painel.gravar(linha.chave, linha.nome, linhasNovas.join("\u001e"));
                }
                function trocar(i, campo, valor) {
                    var lista = itens.slice();
                    var a = { icone: lista[i].icone, texto: lista[i].texto, destino: lista[i].destino };
                    a[campo] = valor;
                    lista[i] = a;
                    gravar(lista);
                }
                Text {
                    visible: acoes.itens.length === 0
                    text: Idioma.tr("Nenhuma ação.")
                    color: estilo.textoApagado
                    font.pixelSize: estilo.tamanhoMiudo
                }
                Repeater {
                    model: acoes.itens
                    delegate: Row {
                        width: acoes.width
                        spacing: 4
                        CampoTexto {
                            width: 64
                            text: modelData.icone
                            exemplo: Idioma.tr("ícone")
                            onFocadoChanged: painel.campoEmFoco = focado
                            onAccepted: if (text !== modelData.icone) acoes.trocar(index, "icone", text)
                            onParou: if (painel.salvarAuto && text !== "" && text !== modelData.icone) acoes.trocar(index, "icone", text)
                        }
                        CampoTexto {
                            width: acoes.width - 64 - 96 - 28 - 12
                            text: modelData.texto
                            exemplo: Idioma.tr("texto")
                            onFocadoChanged: painel.campoEmFoco = focado
                            onAccepted: if (text !== modelData.texto) acoes.trocar(index, "texto", text)
                            onParou: if (painel.salvarAuto && text !== "" && text !== modelData.texto) acoes.trocar(index, "texto", text)
                        }
                        Seletor {
                            nomear: painel.nomeDe
                            width: 96
                            valor: modelData.destino
                            vazio: Idioma.tr("destino")
                            opcoes: painel.destinos(ponte ? ponte.paginas : "")
                            onEscolhido: acoes.trocar(index, "destino", valor)
                        }
                        BotaoPlano {
                            width: 28
                            text: "×"
                            corTexto: estilo.textoSecundario
                            dica: Idioma.tr("Tirar a ação")
                            onClicked: {
                                var lista = acoes.itens.slice();
                                lista.splice(index, 1);
                                acoes.gravar(lista);
                            }
                        }
                    }
                }
                BotaoPlano {
                    text: Idioma.tr("+ Ação")
                    corTexto: estilo.elo
                    onClicked: {
                        var lista = acoes.itens.slice();
                        lista.push({ icone: "info", texto: "Ação", destino: "voltar" });
                        acoes.gravar(lista);
                    }
                }
            }
        }

        // Opções do dropdown (OptionSelector): uma linha por opção; grava a
        // lista inteira a cada mudança e nunca fica sem nenhuma.
        Component {
            id: cOpcoes
            Column {
                id: opcoesDd
                width: linha.width
                spacing: 6
                property var itens: linha.item.forma === "opcoes" && linha.item.atual !== ""
                                    ? linha.item.atual.split("\u001e") : []
                function gravar(lista) {
                    painel.gravar(linha.chave, linha.nome, lista.join("\u001e"));
                }
                function trocar(i, texto) {
                    var lista = itens.slice();
                    lista[i] = texto;
                    gravar(lista);
                }
                Repeater {
                    model: opcoesDd.itens
                    delegate: Row {
                        width: opcoesDd.width
                        spacing: 4
                        CampoTexto {
                            objectName: "opcao:" + index
                            width: opcoesDd.width - 28 - 4
                            text: modelData
                            exemplo: Idioma.tr("opção")
                            onFocadoChanged: painel.campoEmFoco = focado
                            onAccepted: if (text !== "" && text !== modelData) opcoesDd.trocar(index, text)
                            onParou: if (painel.salvarAuto && text !== "" && text !== modelData) opcoesDd.trocar(index, text)
                        }
                        BotaoPlano {
                            objectName: "tirarOpcao:" + index
                            width: 28
                            text: "×"
                            enabled: opcoesDd.itens.length > 1
                            corTexto: estilo.textoSecundario
                            dica: Idioma.tr("Tirar a opção")
                            onClicked: {
                                var lista = opcoesDd.itens.slice();
                                lista.splice(index, 1);
                                opcoesDd.gravar(lista);
                            }
                        }
                    }
                }
                BotaoPlano {
                    objectName: "maisOpcao"
                    text: Idioma.tr("+ Opção")
                    corTexto: estilo.elo
                    onClicked: {
                        var lista = opcoesDd.itens.slice();
                        lista.push(Idioma.tr("Opção %1").arg(lista.length + 1));
                        opcoesDd.gravar(lista);
                    }
                }
            }
        }

        // Dados de exemplo da Lista (M21.2): os campos de cada item e o
        // tipo; "Gerar" escreve um ListModel com 3 itens de exemplo.
        Component {
            id: cEsquema
            Column {
                id: esquema
                width: linha.width
                spacing: 6
                property var campos: {
                    var saida = [];
                    // Protocolo M22.1 na leitura, com "," legado de tolerância.
                    var partes = linha.item.forma === "esquema" ? linha.item.atual.split(/[\u001e,]/) : [];
                    for (var i = 0; i < partes.length; i++) {
                        var p = partes[i].trim().split(":");
                        if (p.length === 2) saida.push({ nome: p[0], tipo: p[1] });
                    }
                    return saida.length > 0 ? saida : [{ nome: "titulo", tipo: "texto" }];
                }
                // Cópia editável (só grava ao gerar).
                property var rascunho: JSON.parse(JSON.stringify(campos))
                function texto() {
                    var partes = [];
                    for (var i = 0; i < rascunho.length; i++)
                        if (rascunho[i].nome !== "") partes.push(rascunho[i].nome + ":" + rascunho[i].tipo);
                    // Protocolo M22.1: um campo por U+001E, sem quebra bruta.
                    return partes.join("\u001e");
                }
                function trocar(i, campo, valor) {
                    var lista = rascunho.slice();
                    var c = { nome: lista[i].nome, tipo: lista[i].tipo };
                    c[campo] = valor;
                    lista[i] = c;
                    rascunho = lista;
                }
                Text {
                    width: parent.width
                    text: linha.item.forma === "esquema"
                          ? Idioma.tr("Cada item da lista tem estes campos:")
                          : Idioma.tr("Monte os campos de cada item e gere dados de exemplo:")
                    color: estilo.textoSecundario
                    font.pixelSize: estilo.tamanhoMiudo
                    wrapMode: Text.WordWrap
                }
                Repeater {
                    model: esquema.rascunho
                    delegate: Row {
                        width: esquema.width
                        spacing: 4
                        CampoTexto {
                            width: esquema.width - 110 - 28 - 8
                            text: Idioma.tr(modelData.nome)
                            exemplo: Idioma.tr("nome do campo")
                            // Guarda sem remontar a lista (manteria o foco).
                            onTextChanged: esquema.rascunho[index].nome = text
                        }
                        Seletor {
                            nomear: painel.nomeDe
                            width: 110
                            valor: modelData.tipo
                            opcoes: [
                                { valor: "texto", nome: "Texto", amostra: "" },
                                { valor: "numero", nome: "Número", amostra: "" },
                                { valor: "bool", nome: "Sim/não", amostra: "" }
                            ]
                            onEscolhido: esquema.trocar(index, "tipo", valor)
                        }
                        BotaoPlano {
                            width: 28
                            text: "×"
                            corTexto: estilo.textoSecundario
                            dica: Idioma.tr("Tirar o campo")
                            onClicked: {
                                var lista = esquema.rascunho.slice();
                                lista.splice(index, 1);
                                esquema.rascunho = lista;
                            }
                        }
                    }
                }
                Row {
                    spacing: 6
                    BotaoPlano {
                        text: Idioma.tr("+ Campo")
                        corTexto: estilo.elo
                        onClicked: {
                            var lista = esquema.rascunho.slice();
                            lista.push({ nome: "", tipo: "texto" });
                            esquema.rascunho = lista;
                        }
                    }
                    BotaoPlano {
                        text: linha.item.forma === "esquema" ? Idioma.tr("Gerar de novo") : Idioma.tr("Gerar 3 itens de exemplo")
                        primario: true
                        onClicked: {
                            var t = esquema.texto();
                            if (t !== "") painel.gravar(linha.chave, linha.nome, t);
                        }
                    }
                }
                Text {
                    visible: linha.item.forma === "esquema"
                    width: parent.width
                    text: Idioma.tr("Gerar de novo troca os itens por exemplos; valores reais você troca no código.")
                    color: estilo.textoApagado
                    font.pixelSize: estilo.tamanhoMiudo
                    wrapMode: Text.WordWrap
                }
            }
        }

        // Propriedade que recebe objeto: nota e atalho para o código.
        Component {
            id: cObjeto
            Row {
                width: linha.width
                spacing: 8
                Text {
                    width: parent.width - irCodigo.width - 8
                    anchors.verticalCenter: parent.verticalCenter
                    text: linha.escrita ? Idioma.tr("Definido no código.") : Idioma.tr("Objeto: monte no código.")
                    color: estilo.textoApagado
                    font.pixelSize: estilo.tamanhoMiudo
                    elide: Text.ElideRight
                }
                BotaoPlano {
                    id: irCodigo
                    text: Idioma.tr("Editar no código")
                    corTexto: estilo.elo
                    onClicked: { if (codigo) codigo.ir_para(linha.chave); }
                }
            }
        }

        // Margens: a caixa dos quatro lados e "iguais".
        Component {
            id: cMargens
            Column {
                width: linha.width
                spacing: 6
                property var membros: painel.doGrupo(linha.lista, linha.grupo)
                // Nomes de cada lado no grupo (margens: âncoras; recuo: padding).
                readonly property var nomes: linha.grupo === "recuo"
                    ? { cima: "topPadding", baixo: "bottomPadding", esq: "leftPadding",
                        dir: "rightPadding", iguais: "padding" }
                    : { cima: "anchors.topMargin", baixo: "anchors.bottomMargin",
                        esq: "anchors.leftMargin", dir: "anchors.rightMargin",
                        iguais: "anchors.margins" }
                function de(lado) {
                    var nome = nomes[lado];
                    for (var i = 0; i < membros.length; i++)
                        if (membros[i].nome === nome) return membros[i];
                    return { nome: nome, atual: "", forma: "", padrao: "0" };
                }
                Rectangle {
                    width: parent.width
                    height: 92
                    radius: estilo.raioPequeno
                    color: "transparent"
                    border.color: estilo.bordaCampo
                    Lado { chave: linha.chave; lado: parent.parent.de("cima"); anchors.horizontalCenter: parent.horizontalCenter; y: 4 }
                    Lado { chave: linha.chave; lado: parent.parent.de("baixo"); anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; anchors.bottomMargin: 4 }
                    Lado { chave: linha.chave; lado: parent.parent.de("esq"); x: 4; anchors.verticalCenter: parent.verticalCenter }
                    Lado { chave: linha.chave; lado: parent.parent.de("dir"); anchors.right: parent.right; anchors.rightMargin: 4; anchors.verticalCenter: parent.verticalCenter }
                    Rectangle {
                        anchors.centerIn: parent
                        width: 70
                        height: 24
                        color: "transparent"
                        border.color: estilo.linha
                        Text {
                            anchors.centerIn: parent
                            text: Idioma.tr("objeto")
                            color: estilo.textoApagado
                            font.pixelSize: estilo.tamanhoMiudo
                        }
                    }
                }
                Row {
                    spacing: 8
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: Idioma.tr("Iguais")
                        color: estilo.textoSecundario
                        font.pixelSize: estilo.tamanhoMiudo
                    }
                    Lado { chave: linha.chave; lado: parent.parent.de("iguais") }
                }
            }
        }

        Component {
            id: cPosicao
            Row {
                spacing: 14
                width: linha.width
                property var hv: (linha.item.atual || ",").split(",")
                // Eixos que o pai deixa mudar (Column só o horizontal…).
                readonly property bool eixoH: linha.item.opcoes.length === 0 || linha.item.opcoes.indexOf("h") >= 0
                readonly property bool eixoV: linha.item.opcoes.length === 0 || linha.item.opcoes.indexOf("v") >= 0
                readonly property var celulas: {
                    var hs = eixoH ? ["esquerda", "centro", "direita"] : [""];
                    var vs = eixoV ? ["topo", "meio", "base"] : [""];
                    var saida = [];
                    for (var a = 0; a < vs.length; a++)
                        for (var b = 0; b < hs.length; b++) saida.push({ h: hs[b], v: vs[a] });
                    return (eixoH || eixoV) ? saida : [];
                }
                Text {
                    visible: !parent.eixoH && !parent.eixoV
                    text: Idioma.tr("O contêiner posiciona este objeto.")
                    color: estilo.textoApagado
                    font.pixelSize: estilo.tamanhoMiudo
                }
                Grid {
                    columns: parent.eixoH ? 3 : 1
                    spacing: 3
                    Repeater {
                        model: parent.parent.celulas
                        delegate: Rectangle {
                            readonly property var hv: parent.parent.hv
                            readonly property bool ativo: (modelData.h === ""
                                                           || hv[0] === modelData.h
                                                           || (hv[0] === "preencher" && modelData.h !== "centro"))
                                                          && (modelData.v === "" || hv[1] === modelData.v)
                                                          && (hv[0] !== "" || hv[1] !== "")
                            width: 22
                            height: 18
                            radius: 3
                            color: ativo ? estilo.selecao : (toquePos.containsMouse ? estilo.superficie : estilo.campo)
                            border.color: ativo ? estilo.acento : estilo.linha
                            MouseArea {
                                id: toquePos
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: painel.posicionar(linha.chave, modelData.h, modelData.v)
                            }
                        }
                    }
                }
                Column {
                    visible: parent.eixoH || parent.eixoV
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    Row {
                        visible: parent.parent.eixoH
                        spacing: 8
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: Idioma.tr("Preencher largura")
                            color: estilo.textoSecundario
                            font.pixelSize: estilo.tamanhoMiudo
                        }
                        Chave {
                            objectName: "preencherLargura"
                            ligado: parent.parent.parent.hv[0] === "preencher"
                            onAlternado: painel.posicionar(linha.chave, ligado ? "nenhum" : "preencher", "")
                        }
                    }
                    Row {
                        visible: parent.parent.eixoV
                        spacing: 8
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: Idioma.tr("Preencher altura")
                            color: estilo.textoSecundario
                            font.pixelSize: estilo.tamanhoMiudo
                        }
                        Chave {
                            objectName: "preencherAltura"
                            ligado: parent.parent.parent.hv[1] === "preencher"
                            onAlternado: painel.posicionar(linha.chave, "", ligado ? "nenhum" : "preencher")
                        }
                    }
                }
            }
        }

        // Só em: celular e tablet (os dois = sempre).
        Component {
            id: cSoEm
            Row {
                spacing: 6
                property string qual: linha.item.atual
                Repeater {
                    model: [{ q: "celular", nome: "▯ celular" }, { q: "tablet", nome: "▭ tablet" }]
                    delegate: Rectangle {
                        readonly property bool ativo: parent.qual === "" || parent.qual === modelData.q
                        width: rotuloSo.implicitWidth + 16
                        height: 26
                        radius: estilo.raioPequeno
                        color: ativo ? estilo.selecao : "transparent"
                        border.color: ativo ? estilo.acento : estilo.bordaCampo
                        Text {
                            id: rotuloSo
                            anchors.centerIn: parent
                            text: Idioma.tr(modelData.nome)
                            color: parent.ativo ? estilo.textoForte : estilo.textoSecundario
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                var q = parent.parent.qual;
                                var outro = modelData.q === "celular" ? "tablet" : "celular";
                                if (q === "") painel.soEm(linha.chave, outro);
                                else if (q !== modelData.q) painel.soEm(linha.chave, "todos");
                            }
                        }
                    }
                }
            }
        }
    }

    // Um lado das margens: campo pequeno com a unidade do valor (gu ou px).
    component Lado: CampoTexto {
        id: ladoRaiz
        property var lado: ({ nome: "", atual: "", padrao: "0" })
        // Chave capturada no nascimento (a seleção pode mudar antes de gravar).
        property string chave: ""
        objectName: "lado:" + (lado ? lado.nome : "")
        width: 60
        height: 24
        sufixo: lado ? painel.unidadeDe(lado.forma, lado.atual) : painel.unidade
        text: lado ? lado.atual : ""
        exemplo: "0"
        // Sem gravar ao parar de digitar, sair do campo grava (não se perde).
        // `gravado` local: o modelo (`lado.atual`) fica obsoleto entre
        // reconstruções, então a comparação usa o último valor gravado.
        property string gravado: ""
        Component.onCompleted: gravado = text
        onFocadoChanged: { painel.campoEmFoco = focado; if (!focado && !painel.salvarAuto) gravarLado(); }
        onTextChanged: { if (lado && text !== gravado) painel.registrar(ladoRaiz); }
        Component.onDestruction: painel.esquecer(ladoRaiz)
        function gravarPendente() { gravarLado(); }
        function gravarLado() {
            if (lado && text !== gravado && painel.aplicar(chave || painel.selecao, lado.nome, painel.comUnidade(sufixo, text))) gravado = text;
        }
        onAccepted: gravarLado()
        onParou: if (painel.salvarAuto) gravarLado()
    }

    // Destinos de uma ação: Voltar, as páginas do projeto (empilha) e as mesmas com ⇄ (trocam a atual).
    function destinos(paginas) {
        var saida = [{ valor: "voltar", nome: "← Voltar", amostra: "" }];
        var lista = (paginas || "").split("\n");
        for (var i = 0; i < lista.length; i++) {
            if (lista[i] === "") continue;
            saida.push({ valor: lista[i], nome: lista[i].replace(".qml", ""), amostra: "" });
        }
        // Trocar a página atual (pop e push): o mesmo destino, em outro modo.
        for (var j = 0; j < lista.length; j++) {
            if (lista[j] === "") continue;
            saida.push({ valor: "trocar:" + lista[j], nome: "⇄ " + lista[j].replace(".qml", ""), amostra: "" });
        }
        return saida;
    }

    // Cores da lista: papéis do tema, LomiriColors e as do projeto.
    readonly property var papeis: [
        { papel: "backgroundText", nome: "Texto do tema" },
        { papel: "baseText", nome: "Texto secundário" },
        { papel: "positive", nome: "Positiva" },
        { papel: "negative", nome: "Negativa" },
        { papel: "focus", nome: "Foco" },
        { papel: "activity", nome: "Atividade" },
        { papel: "background", nome: "Fundo" },
        { papel: "foreground", nome: "Primeiro plano" },
        { papel: "base", nome: "Base" },
        { papel: "field", nome: "Campo" }
    ]
    // Cores fixas do Lomiri 1.3 (iguais no claro e no escuro), com o nome
    // que diz a cor.
    readonly property var lomiri: [
        { cor: "orange", nome: "Laranja" }, { cor: "red", nome: "Vermelho" },
        { cor: "lightRed", nome: "Vermelho claro" }, { cor: "green", nome: "Verde" },
        { cor: "lightGreen", nome: "Verde claro" }, { cor: "blue", nome: "Azul" },
        { cor: "lightBlue", nome: "Azul claro" }, { cor: "purple", nome: "Roxo" },
        { cor: "porcelain", nome: "Quase branco" }, { cor: "silk", nome: "Cinza claro" },
        { cor: "ash", nome: "Cinza" }, { cor: "graphite", nome: "Cinza médio" },
        { cor: "slate", nome: "Cinza escuro" }, { cor: "inkstone", nome: "Cinza muito escuro" },
        { cor: "jet", nome: "Quase preto" }
    ]
    function coresDisponiveis(versao) {
        var saida = [];
        // Cores do app (painel de Tema, `Theme.qml`): primeiro, com a
        // amostra do tema atual do projeto; obedecem nos dois temas.
        var app = ponte && typeof ponte.tema_cores_app === "function" ? ponte.tema_cores_app().split("\n") : [];
        var doApp = [];
        for (var k = 0; k < app.length; k++) {
            var p = app[k].split("|");
            if (app[k] === "" || app[k].indexOf("erro: ") === 0 || p.length < 3) continue;
            var amostra = painel.temaBase === "SuruDark" ? p[2] : p[1];
            doApp.push({ valor: "Theme." + p[0], nome: p[0], amostra: amostra.indexOf("#") === 0 ? amostra : "" });
        }
        if (doApp.length > 0) saida = [{ grupo: "Cores do app" }].concat(doApp);
        // Fixas: obedecem nos dois temas. O Lomiri não tem branco nem preto
        // fixos, então vão em hex.
        saida = saida.concat([{ grupo: "Cores fixas" },
                              { valor: "\"#ffffff\"", nome: "Branco", amostra: "#ffffff" },
                              { valor: "\"#000000\"", nome: "Preto", amostra: "#000000" }]);
        for (var j = 0; j < lomiri.length; j++) {
            saida.push({ valor: "LomiriColors." + lomiri[j].cor, nome: lomiri[j].nome,
                         amostra: String(LomiriColors[lomiri[j].cor]) });
        }
        // Papéis: o tema decide a cor real (Fundo é branco no claro e
        // escuro no escuro).
        saida.push({ grupo: "Do tema (muda no claro e no escuro)" });
        var paleta = temaDoProjeto.theme ? temaDoProjeto.theme.palette : null;
        for (var i = 0; i < papeis.length; i++) {
            saida.push({ valor: "theme.palette.normal." + papeis[i].papel, nome: papeis[i].nome,
                         amostra: paleta ? String(paleta.normal[papeis[i].papel]) : "" });
        }
        return saida;
    }
}
