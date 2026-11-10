import QtQuick 2.15
import com.ustudio.app 1.0

// Seção "Dados" do painel Propriedades: liga a peça selecionada a dados.
// Numa ListView, os itens vêm de um arquivo de `assets/` (.json ou .xml);
// num campo, caixa, interruptor ou controle deslizante, o valor fica
// guardado no celular e volta quando o app reabre.
Secao {
    id: dados
    titulo: Idioma.tr("Dados")
    property var ponte: null
    // Peça selecionada: chave, tipo (`ListView`, `TextField`…) e id.
    property string chave: ""
    property string tipo: ""
    property string idObj: ""
    signal aviso(string texto)
    // Depois de ligar a lista, a chave da peça muda (o modelo entra antes).
    signal selecionar(string chave)

    Estilo {
        id: estilo
    }

    readonly property bool ehLista: tipo === "ListView"
    // Propriedade lembrada, o tipo dela no banco, o padrão e como dizer.
    function lembravelDe(t) {
        return ({
            "TextField": ["text", "texto", "", "o texto"],
            "TextArea": ["text", "texto", "", "o texto"],
            "CheckBox": ["checked", "bool", "false", "se está marcado"],
            "Switch": ["checked", "bool", "false", "se está ligado"],
            "Slider": ["value", "numero", "0", "o valor"]
        })[t] || null;
    }
    readonly property var lembravel: lembravelDe(tipo)
    // Onde a resposta da internet entra: propriedade, formato e padrão.
    function buscavelDe(t) {
        return ({
            "Label": ["text", "texto", ""],
            "Text": ["text", "texto", ""],
            "TextField": ["text", "texto", ""],
            "TextArea": ["text", "texto", ""],
            "ListView": ["model", "json", null]
        })[t] || null;
    }
    readonly property var buscavel: buscavelDe(tipo)
    // Botão: envia o texto de um campo da página quando houver conexão.
    readonly property bool enviavel: tipo === "Button"
    // Gestos e sensores que o núcleo sabe escutar (leituras no Console).
    readonly property bool escutavel: ["MultiPointTouchArea", "PinchArea", "ProximitySensor",
        "AmbientLightSensor", "OrientationSensor", "Magnetometer", "Compass", "Gyroscope"].indexOf(tipo) >= 0
    // Sensores da página (GPS e acelerômetro) cujas leituras podem ir
    // para propriedades desta peça: um campo do sensor por propriedade.
    readonly property var camposSensor: ({ "PositionSource": ["latitude", "longitude"], "Accelerometer": ["x", "y", "z"] })
    property var sensores: []
    function lerSensores() {
        // Só peças que mostram um valor recebem leituras.
        var mostram = ["Label", "Text", "TextField", "ProgressBar", "Slider", "Button"];
        if (!ponte || idObj === "" || mostram.indexOf(tipo) < 0) {
            sensores = [];
            return;
        }
        sensores = String(ponte.arvore()).split("\n").map(function (l) {
            // Rótulo real: `id · Tipo · Arquivo.qml:linha`.
            var m = /^(\w+) · (\w+)( · |$)/.exec(l.split("|").slice(2).join("|"));
            return m && camposSensor[m[2]] !== undefined ? { id: m[1], campos: camposSensor[m[2]] } : null;
        }).filter(function (x) { return x !== null; });
    }
    visible: ehLista || lembravel !== null || buscavel !== null || enviavel || escutavel || sensores.length > 0

    function escutar() {
        var r = String(ponte.vincular_gesto(chave));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        aviso(Idioma.tr("As leituras de %1 aparecem no Console do app.").arg(idObj !== "" ? idObj : tipo));
        selecionar(chave);
        return true;
    }
    function ligarSensor(sensor, canais) {
        var r = String(ponte.vincular_telemetria(chave, sensor, canais.replace(/ /g, "")));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        aviso(Idioma.tr("As leituras de %1 vão para %2 (%3).").arg(sensor).arg(idObj).arg(canais));
        selecionar(chave);
        return true;
    }

    // Campos de texto da página (ids), tirados da Árvore.
    property var campos: []
    function lerCampos() {
        if (!ponte || tipo !== "Button") {
            campos = [];
            return;
        }
        campos = String(ponte.arvore()).split("\n").map(function (l) {
            var rot = l.split("|").slice(2).join("|").split(" · ");
            return (rot.length > 1 && (rot[1] === "TextField" || rot[1] === "TextArea")
                    && rot[0].indexOf("(sem id)") < 0) ? rot[0] : "";
        }).filter(function (id) { return id !== ""; });
    }
    property string campoEnvio: ""
    function enviar(url) {
        if (campoEnvio === "") {
            aviso(Idioma.tr("Escolha o campo cujo texto será enviado."));
            return false;
        }
        var r = String(ponte.enviar_quando_online(chave, url, campoEnvio));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        aviso(Idioma.tr("Ao clicar, o app guarda %1.text e envia para %2 quando houver conexão.").arg(campoEnvio).arg(url));
        selecionar(r.split("|")[1]);
        return true;
    }

    // Arquivos de dados do projeto (`nome|caminho|formato|…`, um por linha).
    property var arquivos: []
    function lerArquivos() {
        if (!ponte || tipo !== "ListView") {
            arquivos = [];
            return;
        }
        var r = String(ponte.dados());
        arquivos = r.indexOf("erro") === 0 ? [] : r.split("\n").filter(function (l) { return l !== ""; })
            .map(function (l) { return l.split("|")[0]; });
    }
    // Lê `tipo` e `idObj` direto: num handler, a propriedade calculada a
    // partir deles ainda pode estar com o valor antigo.
    function atualizar() {
        lerSensores();
        lerArquivos();
        lerCampos();
        campoEnvio = campos.length > 0 ? campos[0] : "";
        nomeChave.text = sugestao();
        endereco.text = "";
        enderecoEnvio.text = "";
    }
    onChaveChanged: atualizar()
    onTipoChanged: atualizar()
    onIdObjChanged: atualizar()

    function ligarLista(arquivo) {
        var r = String(ponte.vincular_modelo(chave, arquivo));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        aviso(Idioma.tr("Lista ligada a %1: um item por registro.").arg(arquivo));
        selecionar(r.split("|")[1]);
        return true;
    }

    // `emailField_text`: nome sugerido para a chave guardada.
    function sugestao() {
        var l = lembravelDe(tipo);
        return l ? (idObj !== "" ? idObj : tipo.toLowerCase()) + "_" + l[0] : "";
    }

    // Busca o endereço (GET) ao abrir a página e põe a resposta na peça.
    function buscar(url) {
        var b = buscavelDe(tipo);
        if (!b) return false;
        var nome = (idObj !== "" ? idObj : tipo.toLowerCase()) + "_dados";
        var r = String(ponte.vincular_requisicao(chave, nome, url, "GET"));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        var c = String(ponte.vincular_conexao(chave, nome, b[0], b[1]));
        if (c.indexOf("ausente") >= 0) {
            // A lista precisa de um modelo; o texto ganha o padrão vazio.
            if (b[2] === null) {
                aviso(Idioma.tr("Dê um modelo (model) à lista antes de buscar da internet."));
                return false;
            }
            var d = String(ponte.definir(chave, b[0], b[2]));
            if (d.indexOf("ok|") !== 0) {
                aviso(d);
                return false;
            }
            c = String(ponte.vincular_conexao(chave, nome, b[0], b[1]));
        }
        if (c.indexOf("ok|") !== 0) {
            aviso(c);
            return false;
        }
        aviso(Idioma.tr("Ao abrir a página, o app busca %1 e põe a resposta em %2.").arg(url).arg(b[0]));
        return true;
    }

    function lembrar(nome) {
        var lembravel = lembravelDe(tipo);
        if (!lembravel) return false;
        var r = String(ponte.vincular_chave(chave, nome));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        var p = String(ponte.vincular_persistencia(chave, nome, lembravel[0], lembravel[1]));
        // A propriedade precisa estar escrita: grava o padrão e tenta de novo.
        if (p.indexOf("ausente") >= 0) {
            var d = String(ponte.definir(chave, lembravel[0], lembravel[2]));
            if (d.indexOf("ok|") !== 0) {
                aviso(d);
                return false;
            }
            p = String(ponte.vincular_persistencia(chave, nome, lembravel[0], lembravel[1]));
        }
        if (p.indexOf("ok|") !== 0) {
            aviso(p);
            return false;
        }
        aviso(Idioma.tr("O app guarda %1 em \"%2\" e restaura ao abrir.").arg(Idioma.tr(lembravel[3])).arg(nome));
        return true;
    }

    Column {
        width: dados.width - 16
        x: 8
        spacing: 6
        bottomPadding: 8

        // ── ListView: de onde vêm os itens ───────────────────────────
        Text {
            visible: dados.ehLista
            text: Idioma.tr("Itens da lista vêm de")
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
        }
        Seletor {
            objectName: "dadosArquivo"
            visible: dados.ehLista && dados.arquivos.length > 0
            width: parent.width
            valor: ""
            vazio: Idioma.tr("escolha um arquivo")
            opcoes: dados.arquivos.map(function (a) { return { valor: a, nome: a, amostra: "" }; })
            onEscolhido: dados.ligarLista(valor)
        }
        Text {
            visible: dados.ehLista && dados.arquivos.length === 0
            width: parent.width
            text: Idioma.tr("Ponha um arquivo .json ou .xml na pasta assets do projeto para listar aqui.")
            color: estilo.textoApagado
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }

        // ── Buscar da internet ao abrir a página ─────────────────────
        Text {
            visible: dados.buscavel !== null
            width: parent.width
            text: Idioma.tr("Buscar da internet ao abrir a página")
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
        }
        Row {
            visible: dados.buscavel !== null
            width: parent.width
            spacing: 6
            CampoTexto {
                id: endereco
                objectName: "dadosEndereco"
                width: parent.width - botaoBuscar.width - 6
                exemplo: "https://…"
                onAccepted: dados.buscar(text)
            }
            BotaoPlano {
                id: botaoBuscar
                objectName: "dadosBuscar"
                text: Idioma.tr("Buscar")
                height: endereco.height
                onClicked: dados.buscar(endereco.text)
            }
        }

        // ── Botão: enviar quando houver conexão ──────────────────────
        Text {
            visible: dados.enviavel
            width: parent.width
            text: Idioma.tr("Ao clicar, enviar o texto de um campo quando houver conexão")
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }
        Seletor {
            objectName: "dadosCampoEnvio"
            visible: dados.enviavel && dados.campos.length > 0
            width: parent.width
            valor: dados.campoEnvio
            opcoes: dados.campos.map(function (c) { return { valor: c, nome: c, amostra: "" }; })
            onEscolhido: dados.campoEnvio = valor
        }
        Text {
            visible: dados.enviavel && dados.campos.length === 0
            width: parent.width
            text: Idioma.tr("A página não tem campo de texto com id para enviar.")
            color: estilo.textoApagado
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }
        Row {
            visible: dados.enviavel && dados.campos.length > 0
            width: parent.width
            spacing: 6
            CampoTexto {
                id: enderecoEnvio
                objectName: "dadosEnderecoEnvio"
                width: parent.width - botaoEnviar.width - 6
                exemplo: Idioma.tr("https://… (recebe um POST)")
                onAccepted: dados.enviar(text)
            }
            BotaoPlano {
                id: botaoEnviar
                objectName: "dadosEnviar"
                text: Idioma.tr("Ligar")
                height: enderecoEnvio.height
                onClicked: dados.enviar(enderecoEnvio.text)
            }
        }

        // ── Lembrar o valor ao reabrir o app ─────────────────────────
        Text {
            visible: dados.lembravel !== null
            width: parent.width
            text: Idioma.tr("Lembrar %1 ao reabrir o app").arg(dados.lembravel ? Idioma.tr(dados.lembravel[3]) : "")
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }
        Row {
            visible: dados.lembravel !== null
            width: parent.width
            spacing: 6
            CampoTexto {
                id: nomeChave
                objectName: "dadosChave"
                width: parent.width - botaoLembrar.width - 6
                exemplo: Idioma.tr("nome da chave")
                onAccepted: dados.lembrar(text)
            }
            BotaoPlano {
                id: botaoLembrar
                objectName: "dadosLembrar"
                text: Idioma.tr("Lembrar")
                height: nomeChave.height
                onClicked: dados.lembrar(nomeChave.text)
            }
        }

        // ── Gesto ou sensor: escutar as leituras ─────────────────────
        BotaoPlano {
            objectName: "dadosEscutar"
            visible: dados.escutavel
            text: Idioma.tr("Escutar (leituras no Console)")
            onClicked: dados.escutar()
        }

        // ── Leituras de um sensor da página nesta peça ───────────────
        Repeater {
            model: dados.sensores
            delegate: Column {
                width: parent.width
                spacing: 4
                Text {
                    width: parent.width
                    text: Idioma.tr("Leituras de %1 (%2) vão para as propriedades:").arg(modelData.id).arg(modelData.campos.join(", "))
                    color: estilo.textoSecundario
                    font.pixelSize: estilo.tamanhoMiudo
                    wrapMode: Text.WordWrap
                }
                Row {
                    width: parent.width
                    spacing: 6
                    CampoTexto {
                        id: canais
                        objectName: "dadosCanais:" + modelData.id
                        width: parent.width - botaoSensor.width - 6
                        exemplo: modelData.campos.length === 2 ? "text, opacity" : "text, opacity, rotation"
                        onAccepted: dados.ligarSensor(modelData.id, text)
                    }
                    BotaoPlano {
                        id: botaoSensor
                        objectName: "dadosSensor:" + modelData.id
                        text: Idioma.tr("Ligar %1").arg(modelData.id)
                        height: canais.height
                        onClicked: dados.ligarSensor(modelData.id, canais.text)
                    }
                }
            }
        }
    }
}
