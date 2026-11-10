import QtQuick 2.15
import com.ustudio.app 1.0
import Lomiri.Components 1.3

// Painel de Tema (barra lateral): o tema do app (claro/escuro) e as cores
// do app no `qml/Theme.qml`, cada uma com o valor do claro e do escuro.
// As peças usam a cor pelo nome (`Theme.textoPrincipal`) e ela obedece nos
// dois temas. "Começar de…" grava uma paleta pronta num passo só.
Column {
    id: tema
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    spacing: 10

    // Mantido por compatibilidade (o título vem de quem mostra o painel).
    property bool comTitulo: true
    property var ponte: null
    property var busca: null
    // Tema do app ("Ambiance", "SuruDark" ou "" = padrão claro).
    property string temaBase: ""
    property string erro: ""
    // "Onde usa" abriu a busca.
    signal buscou()
    // Pede ao main.qml a troca do tema do app (grava no Main.qml).
    signal escolherTema(string nome)

    // Cores sugeridas, por grupo: o nome é o que as peças usam (`Theme.x`).
    readonly property var grupos: [
        { titulo: Idioma.tr("Marca"), cores: [
            { nome: "primaria", rotulo: "Primária" },
            { nome: "secundaria", rotulo: "Secundária" },
            { nome: "destaque", rotulo: "Destaque" } ] },
        { titulo: Idioma.tr("Texto"), cores: [
            { nome: "textoPrincipal", rotulo: "Texto principal" },
            { nome: "textoSecundario", rotulo: "Texto secundário" } ] },
        { titulo: Idioma.tr("Fundos"), cores: [
            { nome: "fundoPrincipal", rotulo: "Fundo principal" },
            { nome: "fundoSecundario", rotulo: "Fundo secundário" },
            { nome: "campo", rotulo: "Campo" } ] },
        { titulo: Idioma.tr("Status"), cores: [
            { nome: "sucesso", rotulo: "Sucesso" },
            { nome: "erro", rotulo: "Erro" },
            { nome: "aviso", rotulo: "Aviso" } ] }
    ]

    // nome → { claro, escuro } das cores do Theme.qml.
    property var valores: lerCores(ponte ? ponte.versao : 0)

    // ── Tema do app ─────────────────────────────────────────────────────
    Text {
        text: Idioma.tr("Tema do app")
        color: estilo.textoSecundario
        font.pixelSize: estilo.tamanhoMiudo
    }
    Row {
        spacing: 6
        Repeater {
            model: [{ q: "Ambiance", nome: "☀ Claro" }, { q: "SuruDark", nome: "☾ Escuro" }]
            delegate: BotaoPlano {
                objectName: "temaApp:" + modelData.q
                readonly property bool ativo: (tema.temaBase === "" ? "Ambiance" : tema.temaBase) === modelData.q
                text: Idioma.tr(modelData.nome)
                corTexto: ativo ? estilo.acento : estilo.textoSecundario
                onClicked: if (!ativo) tema.escolherTema(modelData.q)
            }
        }
    }

    Seletor {
        objectName: "comecarDe"
        width: parent.width
        valor: ""
        vazio: Idioma.tr("Começar de…")
        // Paletas prontas vêm do núcleo (são cores do app, não da ferramenta).
        opcoes: {
            var saida = [];
            var linhas = tema.ponte && typeof tema.ponte.tema_prontas === "function"
                         ? tema.ponte.tema_prontas().split("\n") : [];
            for (var i = 0; i < linhas.length; i++) {
                var p = linhas[i].split("|");
                if (p.length === 2) saida.push({ valor: p[0], nome: p[0], amostra: p[1] });
            }
            return saida;
        }
        onEscolhido: tema.aplicarPronta(valor)
    }

    Text {
        width: parent.width
        text: Idioma.tr("Cada cor tem o valor do claro e do escuro (= usa o mesmo nos dois). As peças escolhem a cor pelo nome, em \"Cores do app\", e ela obedece nos dois temas.")
        color: estilo.textoApagado
        font.pixelSize: estilo.tamanhoMiudo
        wrapMode: Text.WordWrap
    }

    // ── Cores sugeridas, por grupo ──────────────────────────────────────
    Repeater {
        model: tema.grupos
        delegate: Column {
            width: tema.width
            spacing: 6
            Text {
                text: modelData.titulo
                color: estilo.textoForte
                font.bold: true
            }
            Repeater {
                model: modelData.cores
                delegate: LinhaCor {
                    width: tema.width
                    nome: modelData.nome
                    rotulo: modelData.rotulo
                }
            }
        }
    }

    // ── Personalizadas ──────────────────────────────────────────────────
    Text {
        text: Idioma.tr("Personalizadas")
        color: estilo.textoForte
        font.bold: true
    }
    Repeater {
        model: tema.personalizadas(tema.valores)
        delegate: LinhaCor {
            width: tema.width
            nome: modelData
            rotulo: modelData
            personalizada: true
        }
    }
    Row {
        width: parent.width
        spacing: 6
        CampoTexto {
            id: novoNome
            objectName: "novoNome"
            width: (parent.width - 80 - 12) * 0.55
            exemplo: Idioma.tr("nome (borda)")
        }
        CampoTexto {
            id: novoHex
            objectName: "novoHex"
            width: (parent.width - 80 - 12) * 0.45
            exemplo: "#rrggbb"
            onAccepted: tema.criar()
        }
        BotaoPlano {
            width: 80
            text: Idioma.tr("+ Cor")
            corTexto: estilo.elo
            onClicked: tema.criar()
        }
    }

    // ── Paleta com nome (avançado) ──────────────────────────────────────
    Text {
        text: Idioma.tr("Nova paleta")
        color: estilo.textoSecundario
    }
    Text {
        width: parent.width
        text: Idioma.tr("Um conjunto de valores com nome, gravado de uma vez no Theme.qml. Escreva nome=valor separados por ponto e vírgula.")
        color: estilo.textoApagado
        font.pixelSize: estilo.tamanhoMiudo
        wrapMode: Text.WordWrap
    }
    CampoTexto {
        id: novaPaleta
        width: parent.width * 0.6
        exemplo: Idioma.tr("nome da paleta (outono)")
    }
    Row {
        width: parent.width
        spacing: 6
        CampoTexto {
            id: novoEsquema
            width: parent.width - 100 - 6
            exemplo: Idioma.tr("primaria=#rrggbb; raioPequeno=4")
            onAccepted: tema.criarPaleta()
        }
        BotaoPlano {
            width: 100
            text: Idioma.tr("+ Paleta")
            corTexto: estilo.elo
            onClicked: tema.criarPaleta()
        }
    }

    Text {
        objectName: "erroTema"
        width: parent.width
        visible: erro !== ""
        text: Idioma.msg(erro)
        wrapMode: Text.WordWrap
        color: estilo.estadoCritico
    }

    // Uma cor: rótulo, claro e escuro (com amostra) e "=" (igual nos dois).
    // Enter grava; sem valor ainda, o primeiro hex vale para os dois.
    component LinhaCor: Column {
        id: linha
        property string nome
        property string rotulo
        property bool personalizada: false
        readonly property var valor: tema.valores[nome]
        property bool igual: !valor || valor.claro === valor.escuro
        spacing: 3

        Row {
            width: parent.width
            spacing: 6
            // Personalizada: o nome é editável (renomeia com os usos).
            CampoTexto {
                visible: linha.personalizada
                objectName: "nomeCor:" + linha.nome
                width: parent.width - 80 - 6
                text: linha.nome
                onAccepted: tema.renomear(linha.nome, text.trim())
            }
            Text {
                visible: !linha.personalizada
                width: parent.width - (linha.valor ? 80 : 0) - 6
                text: Idioma.tr(linha.rotulo) + "  ·  Theme." + linha.nome
                color: estilo.textoSecundario
                font.pixelSize: estilo.tamanhoMiudo
                elide: Text.ElideRight
            }
            BotaoPlano {
                visible: linha.valor !== undefined
                width: 80
                height: 18
                text: Idioma.tr("Onde usa")
                corTexto: estilo.textoApagado
                onClicked: if (tema.busca) { tema.buscou(); tema.busca.buscarPor("Theme." + linha.nome); }
            }
        }
        Row {
            width: parent.width
            spacing: 4
            Rectangle {
                width: 20; height: 20
                anchors.verticalCenter: parent.verticalCenter
                radius: estilo.raioPequeno
                color: linha.valor ? linha.valor.claro : "transparent"
                border.color: estilo.linha
            }
            CampoTexto {
                id: claro
                objectName: "claro:" + linha.nome
                width: linha.igual ? parent.width - 20 - 28 - 8 : (parent.width - 40 - 28 - 16) / 2
                text: linha.valor ? linha.valor.claro : ""
                exemplo: linha.igual ? Idioma.tr("#rrggbb (claro e escuro)") : Idioma.tr("claro")
                onAccepted: linha.gravar()
            }
            Rectangle {
                visible: !linha.igual
                width: 20; height: 20
                anchors.verticalCenter: parent.verticalCenter
                radius: estilo.raioPequeno
                color: linha.valor ? linha.valor.escuro : "transparent"
                border.color: estilo.linha
            }
            CampoTexto {
                id: escuro
                objectName: "escuro:" + linha.nome
                visible: !linha.igual
                width: (parent.width - 40 - 28 - 16) / 2
                text: linha.valor ? linha.valor.escuro : ""
                exemplo: Idioma.tr("escuro")
                onAccepted: linha.gravar()
            }
            BotaoPlano {
                objectName: "igual:" + linha.nome
                width: 28
                text: linha.igual ? "◐" : "="
                corTexto: estilo.elo
                dica: linha.igual ? Idioma.tr("Um valor no claro e outro no escuro") : Idioma.tr("Mesmo valor nos dois temas")
                dicaEsquerda: true
                onClicked: {
                    linha.igual = !linha.igual;
                    // Voltando a um valor só, grava o do claro nos dois.
                    if (linha.igual && linha.valor) linha.gravar();
                }
            }
        }
        function gravar() {
            var c = claro.text.trim();
            if (c === "") return;
            var e = linha.igual ? c : (escuro.text.trim() !== "" ? escuro.text.trim() : c);
            tema.definir([[linha.nome, c, e]]);
        }
    }

    function lerCores(v) {
        var saida = {};
        if (!ponte || typeof ponte.tema_cores_app !== "function") return saida;
        var linhas = ponte.tema_cores_app().split("\n");
        for (var i = 0; i < linhas.length; i++) {
            var p = linhas[i].split("|");
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0 || p.length < 3) continue;
            saida[p[0]] = { claro: p[1], escuro: p[2] };
        }
        return saida;
    }

    // As cores do Theme.qml que não estão nos grupos sugeridos.
    function personalizadas(valores) {
        var sugeridas = [];
        for (var g = 0; g < grupos.length; g++)
            for (var c = 0; c < grupos[g].cores.length; c++) sugeridas.push(grupos[g].cores[c].nome);
        var saida = [];
        for (var n in valores) if (sugeridas.indexOf(n) < 0) saida.push(n);
        return saida;
    }

    // Grava [[nome, claro, escuro], …] num passo só do desfazer.
    function definir(itens) {
        if (!ponte) return false;
        var registros = [];
        for (var i = 0; i < itens.length; i++) registros.push(itens[i].join("|"));
        var r = ponte.tema_definir(registros.join("\u001e"));
        print("TEMA: definir " + r);
        erro = r === "ok" ? "" : r;
        return r === "ok";
    }

    function aplicarPronta(nome) {
        if (!ponte) return;
        var r = ponte.tema_aplicar_pronta(nome);
        print("TEMA: pronta " + r);
        erro = r === "ok" ? "" : r;
    }

    function criar() {
        var n = novoNome.text.trim(), h = novoHex.text.trim();
        if (n === "" || h === "") {
            erro = Idioma.tr("Dê um nome e um #RRGGBB.");
            return;
        }
        if (definir([[n, h, h]])) {
            novoNome.text = "";
            novoHex.text = "";
        }
    }

    function renomear(antigo, novo) {
        if (!ponte || novo === "" || novo === antigo) return;
        var r = ponte.tema_renomear(antigo, novo);
        print("TEMA: renomear " + r);
        erro = (r.indexOf("ok|") === 0) ? "" : r;
    }

    function criarPaleta() {
        if (!ponte || novaPaleta.text === "" || novoEsquema.text === "") {
            erro = Idioma.tr("Dê um nome e um esquema nome=valor.");
            return;
        }
        var r = ponte.tema_paleta_aplicar(novaPaleta.text, novoEsquema.text);
        print("TEMA: paleta " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        erro = "";
        novaPaleta.text = "";
        novoEsquema.text = "";
    }
}
