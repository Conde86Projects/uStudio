import QtQuick 2.15

// Painel de propriedades (T32): edita texto, número, bool e cor do
// selecionado via `SetProperty`; grava, recarrega e mantém a seleção.
// Sem valor atual (o painel oferece, não espelha — como o POC).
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
        if (!ponte || !camada) return;
        var r = ponte.definir(camada.chaveSel, nome, texto);
        print("PROPS: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return;
        }
        camada.pendente = r.split("|")[1];
        camada.mensagem = r.split("|")[2];
    }

    Repeater {
        model: painel.linhas()
        delegate: Column {
            width: painel.width
            spacing: 2
            property var item: modelData

            Text {
                text: item.rotulo
                color: "white"
                font.bold: true
            }

            // Texto e número: Enter aplica (o Rust cita/valida).
            TextInput {
                visible: item.tipo === "texto" || item.tipo === "numero"
                width: parent.width
                color: "white"
                onAccepted: painel.aplicar(item.nome, text)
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
                // O delegado interno é outro componente: carrega o nome aqui.
                property string nomeItem: item.nome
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
                            onClicked: painel.aplicar(parent.nomeItem, modelData.valor)
                        }
                    }
                }
            }
            TextInput {
                visible: item.tipo === "cor"
                width: parent.width
                color: "white"
                onAccepted: painel.aplicar(item.nome, "\"" + text + "\"")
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
