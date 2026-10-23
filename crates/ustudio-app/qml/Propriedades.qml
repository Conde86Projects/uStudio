import QtQuick 2.15

// Painel de propriedades (T32): edita texto, número, bool e cor do
// selecionado via `SetProperty`; grava, recarrega e mantém a seleção.
// Sem valor atual (o painel oferece, não espelha — como o POC).
//
// Campos de texto gravam sozinhos: 1 s depois de parar de digitar, no
// Enter, ao trocar a seleção e antes do Desfazer. Cada campo guarda a
// chave do objeto em que nasceu, então o pendente nunca vai parar no
// objeto selecionado depois. Vazio ou sem mudança não grava.
Column {
    id: painel
    spacing: 4

    property var ponte: null
    property var camada: null
    property var codigo: null

    Row {
        width: parent.width
        spacing: 8
        Text {
            text: "Propriedades"
            font.bold: true
            color: "white"
        }
        Text {
            text: "</>"
            color: "white"
            opacity: (camada && camada.chaveSel !== "" && codigo) ? 1.0 : 0.4
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    if (camada && camada.chaveSel !== "" && codigo) {
                        codigo.ir_para(camada.chaveSel);
                    }
                }
            }
        }
    }

    // Objeto em edição (id · Tipo): trocar a seleção nunca passa despercebido.
    Text {
        objectName: "objetoEditado"
        width: painel.width
        visible: text !== ""
        text: painel.objetoEditado(painel.selecao, ponte ? ponte.versao : 0)
        color: "#E95420"
        font.bold: true
        elide: Text.ElideRight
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

    Text {
        width: painel.width
        visible: !camada || camada.chaveSel === ""
        text: "Selecione um objeto no canvas ou na árvore."
        wrapMode: Text.WordWrap
        color: "white"
        opacity: 0.7
    }

    function linhas() {
        if (!ponte || !camada || camada.chaveSel === "") return [];
        var bruto = ponte.propriedades(camada.chaveSel).split("\n");
        var saida = [];
        for (var i = 0; i < bruto.length; i++) {
            if (bruto[i] === "" || bruto[i].indexOf("erro: ") === 0) continue;
            var p = bruto[i].split("|");
            saida.push({ nome: p[0], rotulo: p[1], tipo: p[2] });
        }
        return saida;
    }

    function aplicar(nome, texto) {
        if (!camada) return false;
        return gravar(camada.chaveSel, nome, texto);
    }

    // Grava no objeto `chave`; só re-seleciona se ele ainda é o selecionado.
    function gravar(chave, nome, texto) {
        if (!ponte || !camada || chave === "") return false;
        var r = ponte.definir(chave, nome, texto);
        print("PROPS: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return false;
        }
        if (chave === camada.chaveSel) camada.pendente = r.split("|")[1];
        camada.mensagem = r.split("|")[2];
        return true;
    }

    // Campos com texto ainda não gravado (cada um sabe o seu objeto).
    property var pendentes: []

    function registrar(campo) {
        if (pendentes.indexOf(campo) < 0) pendentes.push(campo);
    }

    // Sai da lista quando já gravou (ou não tem o que gravar) e ao ser
    // destruído: a lista nunca guarda campo morto.
    function esquecer(campo) {
        var i = pendentes.indexOf(campo);
        if (i >= 0) pendentes.splice(i, 1);
    }

    // Grava o que estiver digitado e ainda não gravado (o Desfazer chama).
    function gravarPendentes() {
        var lista = pendentes;
        pendentes = [];
        for (var i = 0; i < lista.length; i++) {
            // Campo cujo contexto já morreu (recriado numa recarga): pula.
            if (typeof lista[i].gravarPendente !== "function") continue;
            lista[i].gravarPendente();
        }
    }

    // Trocar a seleção grava antes o que ficou digitado no objeto anterior.
    property string selecao: camada ? camada.chaveSel : ""
    onSelecaoChanged: gravarPendentes()

    Repeater {
        model: painel.linhas()
        delegate: Column {
            id: linha
            width: painel.width
            spacing: 2
            property var item: modelData
            // Objeto, propriedade e tipo em que o campo nasceu: na destruição
            // (trocar a seleção) o modelo já mudou e o item saiu da tela.
            property string chave: ""
            property string nome: ""
            property string tipo: ""
            Component.onCompleted: {
                chave = camada ? camada.chaveSel : "";
                nome = item.nome;
                tipo = item.tipo;
            }

            Text {
                text: item.rotulo
                color: "white"
                font.bold: true
            }

            // Texto e número: grava sozinho (o Rust cita/valida).
            TextInput {
                id: campoTexto
                visible: item.tipo === "texto" || item.tipo === "numero"
                width: parent.width
                color: "white"
                selectByMouse: true
                property string gravado: ""
                function gravarPendente() {
                    esperaTexto.stop();
                    var usado = linha.tipo === "texto" || linha.tipo === "numero";
                    if (usado && text !== "" && text !== gravado
                            && painel.gravar(linha.chave, linha.nome, text)) {
                        gravado = text;
                    }
                    if (text === gravado || text === "") painel.esquecer(campoTexto);
                }
                onTextChanged: {
                    if (text === gravado) return;
                    esperaTexto.restart();
                    painel.registrar(campoTexto);
                }
                onAccepted: gravarPendente()
                Component.onDestruction: painel.esquecer(campoTexto)
                Timer {
                    id: esperaTexto
                    interval: 1000
                    onTriggered: campoTexto.gravarPendente()
                }
            }
            Rectangle {
                visible: item.tipo === "texto" || item.tipo === "numero"
                width: parent.width
                height: 1
                color: "#555555"
            }

            // Bool: liga/desliga aplica na hora.
            Rectangle {
                visible: item.tipo === "bool"
                width: parent.width
                height: 30
                color: "#3a3a3a"
                border.color: "#555555"
                property string valor: "true"
                Text {
                    anchors.centerIn: parent
                    text: parent.valor === "true" ? "verdadeiro" : "falso"
                    color: "white"
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        var v = parent.valor === "true" ? "false" : "true";
                        parent.valor = v;
                        painel.aplicar(item.nome, v);
                    }
                }
            }

            // Cor: 4 papéis do tema + hex livre (o painel cita o hex).
            Grid {
                visible: item.tipo === "cor"
                width: parent.width
                columns: 2
                spacing: 4
                property var fixas: [
                    { nome: "Positiva", valor: "theme.palette.normal.positive",
                      amostra: "#0d7c0d" },
                    { nome: "Negativa", valor: "theme.palette.normal.negative",
                      amostra: "#c7162b" },
                    { nome: "Foco", valor: "theme.palette.normal.focus",
                      amostra: "#e95420" },
                    { nome: "Laranja", valor: "\"#E95420\"", amostra: "#e95420" }
                ]
                // Cores do projeto (T39) depois das fixas; recarrega a cada versão.
                function montar(v) {
                    var lista = fixas.slice();
                    if (!ponte) return lista;
                    var linhas = ponte.tema_cores().split("\n");
                    for (var i = 0; i < linhas.length; i++) {
                        if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
                        var p = linhas[i].split("|");
                        if (p.length < 2) continue;
                        var nome = p[0], valor = p.slice(1).join("|");
                        var amostra = "#888888";
                        if (valor.length >= 2 && valor[0] === '"' && valor[valor.length - 1] === '"') {
                            var dentro = valor.slice(1, -1);
                            if (dentro[0] === "#") amostra = dentro;
                        }
                        lista.push({ nome: "Projeto · " + nome,
                                     valor: "Theme." + nome, amostra: amostra });
                    }
                    return lista;
                }
                Repeater {
                    model: parent.montar(ponte.versao)
                    delegate: Rectangle {
                        width: (painel.width - 4) / 2
                        height: 30
                        color: modelData.amostra
                        Text {
                            anchors.centerIn: parent
                            text: modelData.nome
                            color: "white"
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: painel.aplicar(item.nome, modelData.valor)
                        }
                    }
                }
            }
            // Hex livre: grava sozinho, citado.
            TextInput {
                id: campoHex
                visible: item.tipo === "cor"
                width: parent.width
                color: "white"
                selectByMouse: true
                property string gravado: ""
                function gravarPendente() {
                    esperaHex.stop();
                    if (linha.tipo === "cor" && text !== "" && text !== gravado
                            && painel.gravar(linha.chave, linha.nome, "\"" + text + "\"")) {
                        gravado = text;
                    }
                    if (text === gravado || text === "") painel.esquecer(campoHex);
                }
                onTextChanged: {
                    if (text === gravado) return;
                    esperaHex.restart();
                    painel.registrar(campoHex);
                }
                onAccepted: gravarPendente()
                Component.onDestruction: painel.esquecer(campoHex)
                Timer {
                    id: esperaHex
                    interval: 1000
                    onTriggered: campoHex.gravarPendente()
                }
            }
            Rectangle {
                visible: item.tipo === "cor"
                width: parent.width
                height: 1
                color: "#555555"
            }
        }
    }
}
