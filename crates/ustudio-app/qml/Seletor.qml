import QtQuick 2.15
import com.ustudio.app 1.0
import QtQuick.Controls 2.15 as QQC

// Lista com o valor atual e um menu das opções (com amostra de cor).
Rectangle {
    id: seletor

    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }
    property string valor: ""
    property string vazio: ""
    property var opcoes: []
    property string rodape: ""
    // Nome mostrado de um valor sem opção (o painel traduz a API).
    property var nomear: function (v) { return v; }
    signal escolhido(string valor)
    signal rodapeEscolhido()
    height: 28
    radius: estilo.raioPequeno
    color: estilo.campo
    border.color: menu.visible ? estilo.acento : estilo.bordaCampo

    function achar(v) {
        for (var i = 0; i < opcoes.length; i++) if (opcoes[i].valor === v) return opcoes[i];
        return null;
    }
    readonly property var escolhida: achar(valor)

    Rectangle {
        id: amostraAtual
        visible: seletor.escolhida !== null && seletor.escolhida.amostra !== ""
        anchors {
            left: parent.left
            leftMargin: 8
            verticalCenter: parent.verticalCenter
        }
        width: 12
        height: 12
        radius: 2
        color: visible ? seletor.escolhida.amostra : "transparent"
        border.color: estilo.linha
    }
    Text {
        anchors {
            left: amostraAtual.visible ? amostraAtual.right : parent.left
            leftMargin: 8
            right: seta.left
            rightMargin: 4
            verticalCenter: parent.verticalCenter
        }
        // Nomes de opção no idioma da interface (valor cru, como hex, passa intacto).
        text: Idioma.tr(seletor.escolhida ? seletor.escolhida.nome
              : (seletor.valor !== "" ? seletor.nomear(seletor.valor) : seletor.vazio))
        color: (seletor.escolhida || seletor.valor !== "") ? estilo.texto : estilo.textoApagado
        elide: Text.ElideRight
    }
    Text {
        id: seta
        anchors {
            right: parent.right
            rightMargin: 8
            verticalCenter: parent.verticalCenter
        }
        text: "▾"
        color: estilo.textoSecundario
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: menu.open()
    }
    QQC.Popup {
        id: menu
        y: seletor.height + 2
        width: Math.max(seletor.width, 180)
        height: Math.min(itens.implicitHeight + 8, 320)
        padding: 4
        background: Rectangle {
            color: estilo.cartao
            border.color: estilo.linha
            radius: estilo.raioPequeno
        }
        contentItem: Flickable {
            clip: true
            contentHeight: itens.implicitHeight
            Column {
                id: itens
                width: parent.width
                Repeater {
                    model: seletor.opcoes
                    delegate: Rectangle {
                        width: itens.width
                        height: modelData.grupo ? 22 : 26
                        color: modelData.grupo ? "transparent"
                               : (toqueOp.containsMouse ? estilo.superficie
                                  : (modelData.valor === seletor.valor ? estilo.selecao : "transparent"))
                        Rectangle {
                            visible: !modelData.grupo && modelData.amostra !== ""
                            x: 8
                            anchors.verticalCenter: parent.verticalCenter
                            width: 12
                            height: 12
                            radius: 2
                            color: visible ? modelData.amostra : "transparent"
                            border.color: estilo.linha
                        }
                        Text {
                            x: modelData.grupo ? 8 : (modelData.amostra !== "" ? 28 : 8)
                            anchors.verticalCenter: parent.verticalCenter
                            text: Idioma.tr(modelData.grupo ? modelData.grupo : modelData.nome)
                            color: modelData.grupo ? estilo.textoApagado : estilo.texto
                            font.pixelSize: modelData.grupo ? estilo.tamanhoMiudo : estilo.tamanhoMedio
                        }
                        MouseArea {
                            id: toqueOp
                            anchors.fill: parent
                            enabled: !modelData.grupo
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                menu.close();
                                seletor.escolhido(modelData.valor);
                            }
                        }
                    }
                }
                Rectangle {
                    visible: seletor.rodape !== ""
                    width: itens.width
                    height: 26
                    color: toqueRodape.containsMouse ? estilo.superficie : "transparent"
                    Text {
                        x: 8
                        anchors.verticalCenter: parent.verticalCenter
                        text: seletor.rodape
                        color: estilo.elo
                    }
                    MouseArea {
                        id: toqueRodape
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            menu.close();
                            seletor.rodapeEscolhido();
                        }
                    }
                }
            }
        }
    }
}
