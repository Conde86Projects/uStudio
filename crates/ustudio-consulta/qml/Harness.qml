import QtQuick 2.15

// Harness só para carga offscreen da página (não vai no módulo QML):
// ponte falsa com o protocolo real, consulta automática do nº 1.
Item {
    width: 480
    height: 640

    QtObject {
        id: falsa
        function consultar(n) {
            if (n === 1) return "ok|O Criativo|Qián (乾)|Grande e originário, penetrante, vantajoso, correto e firme.|yang,yang,yang,yang,yang,yang";
            return "erro: sem hexagrama " + n + " (1–64)";
        }
    }

    Consulta {
        anchors.fill: parent
        ponte: falsa
        Component.onCompleted: mostrar(1)
    }
}
