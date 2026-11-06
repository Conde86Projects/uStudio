import QtQuick 2.15
import QtQuick.Controls 2.15 as QQC

// Item de menu do uStudio: letra clara no cartão escuro e ✓ no escolhido.
// Use nos itens criados um a um (Instantiator, item fixo), que não passam
// pelo `delegate` do Menu.
QQC.MenuItem {
    id: item
    property bool marcado: false
    // Ação que destrói (ex.: lixeira): texto na cor de alerta.
    property bool perigo: false

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    contentItem: Text {
        text: (item.marcado ? "✓  " : "    ") + item.text
        color: item.perigo ? estilo.estadoCritico : (item.marcado ? estilo.textoForte : estilo.texto)
        font.bold: item.marcado
        leftPadding: 4
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }
    background: Rectangle {
        implicitWidth: 220
        implicitHeight: 30
        color: item.highlighted ? estilo.superficie : "transparent"
    }
}
