import QtQuick 2.15
import com.ustudio.app 1.0
import Lomiri.Components 1.3

// Busca global (T38): Ctrl+K abre, filtra por id, tipo, texto visível,
// cor, página ou função; escolher abre a página e seleciona o objeto.
Dialogo {
    id: busca
    anchors.fill: parent
    titulo: Idioma.tr("Buscar")
    largura: 520
    onPedeFechar: fechar()

    property var ponte: null
    property var camada: null
    property var lista: null
    // Escolher avisa: quem chamou sai da frente (o Início volta ao Designer).
    signal escolhido()

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    function abrir() {
        campo.text = "";
        visible = true;
        campo.forceActiveFocus();
    }

    // "Onde é usada": abre já filtrando (o Tema chama, T39).
    function buscarPor(q) {
        campo.text = q;
        visible = true;
        campo.forceActiveFocus();
    }

    function fechar() {
        visible = false;
    }

    function resultados(q) {
        if (!ponte || q === "") return [];
        var linhas = ponte.busca(q).split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            if (p.length < 4) continue;
            saida.push({ pagina: p[0], chave: p[1],
                         texto: p.slice(2, p.length - 1).join("|"),
                         motivo: p[p.length - 1] });
        }
        return saida;
    }

    // Escolher abre a página (quando muda) e seleciona na volta do `Loader`.
    function escolher(pagina, chave) {
        var r = ponte.abrir_pagina(pagina);
        print("BUSCA: " + pagina + " " + chave + " -> " + r);
        if (r !== "ok") {
            camada.mensagem = r;
            return;
        }
        lista.atual = pagina;
        fechar();
        if (chave !== "") {
            camada.pendente = chave;
        }
        escolhido();
    }

    CampoTexto {
        id: campo
        width: parent.width
        exemplo: Idioma.tr("id, tipo, texto, cor, página ou função")
        onAccepted: {
            var r = busca.resultados(text);
            if (r.length > 0) busca.escolher(r[0].pagina, r[0].chave);
        }
    }

    Text {
        visible: campo.text !== "" && busca.resultados(campo.text).length === 0
        text: Idioma.tr("Nada achado.")
        color: estilo.textoSecundario
    }

    Column {
        width: parent.width
        spacing: 2

        Repeater {
            model: busca.resultados(campo.text).slice(0, 12)
            // Linha: o motivo (onde achou) em cinza e o texto achado.
            delegate: Rectangle {
                width: parent.width
                height: 30
                radius: estilo.raioPequeno
                color: toque.containsMouse ? estilo.superficie : "transparent"

                Row {
                    anchors {
                        left: parent.left
                        leftMargin: 8
                        right: parent.right
                        rightMargin: 8
                        verticalCenter: parent.verticalCenter
                    }
                    spacing: 10
                    Text {
                        text: modelData.motivo
                        color: estilo.textoSecundario
                    }
                    Text {
                        width: parent.width - x
                        text: Idioma.msg(modelData.texto)
                        color: estilo.texto
                        elide: Text.ElideRight
                    }
                }
                MouseArea {
                    id: toque
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: busca.escolher(modelData.pagina, modelData.chave)
                }
            }
        }
    }
}
