import QtQuick 2.15
import "../../qml" as Designer

// Cena da M8.3: Dispositivos de verdade, pontes falsas. Prova as duas
// fases do progresso (download e descompressão) e o erro em português.
Item {
    id: raiz
    width: 640
    height: 480

    QtObject {
        id: ponteFalsa
        property string proximoEstado: ""
        function listar() { return ""; }
        function baixar_imagem(c) { return "ok|" + c; }
        function baixar_estado(c) { return proximoEstado; }
        function criar(n, p, c, r, u) { return "ok"; }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
    }
    Designer.Dispositivos {
        id: disp
        anchors.fill: parent
        ponte: ponteFalsa
        camada: camadaFalsa
    }
    function mostrar(s) {
        disp.visible = true;
        ponteFalsa.proximoEstado = s;
        disp.progresso();
    }
    function verErro() {
        return disp.erro;
    }
}
