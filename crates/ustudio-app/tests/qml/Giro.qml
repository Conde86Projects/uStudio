import QtQuick 2.15
import "../../qml" as Designer

// Cena da M5.1: o Emulador.qml real, com ponte e camada falsas que falam o
// protocolo de verdade (`ok|…`). A tela alterna entre dois PPMs gerados pelo
// `testar-giro.sh` (retrato 122×270 e a paisagem 270×122 girada).
Item {
    id: raiz
    width: 640; height: 560

    QtObject {
        id: ponteFalsa
        objectName: "ponteFalsa"
        property var toques: []
        property var chamadas: []
        property bool paisagem: false
        property string ultimoGirar: ""
        property string ultimoPinca: ""
        property string ultimoDeslize: ""
        property string arquivoRetrato: ""
        property string arquivoPaisagem: ""
        function registrar(l, v) { var c = l.slice(); c.push(v); if (l === toques) toques = c; else chamadas = c; }
        function listar() { return "giro|Fairphone 5|Pronto|ok"; }
        function estado_de(nome) { return "Pronto|ok"; }
        function retrato_tela(nome) { return "ok|" + (paisagem ? arquivoPaisagem : arquivoRetrato); }
        function toque(nome, x, y, baixo) { registrar(toques, x + "|" + y + "|" + baixo); return "ok"; }
        function tecla(nome, codigo, baixo) { return "ok"; }
        function pasta_capturas() { return "ok|/tmp"; }
        function pinca(nome, cx, cy, r0, r1) {
            ultimoPinca = cx + "|" + cy + "|" + r0 + "|" + r1;
            return "ok";
        }
        function deslize(nome, x0, y0, x1, y1) {
            ultimoDeslize = x0 + "|" + y0 + "|" + x1 + "|" + y1;
            return "ok";
        }
        function orientacao(nome) {
            registrar(chamadas, "orientacao");
            return paisagem ? "ok|paisagem|2700|1224" : "ok|retrato|1224|2700";
        }
        function girar(nome) {
            registrar(chamadas, "girar");
            paisagem = !paisagem;
            ultimoGirar = paisagem ? "paisagem" : "retrato";
            return orientacao(nome);
        }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
    }
    Designer.Emulador {
        id: emu
        objectName: "emuReal"
        anchors.fill: parent
        ponte: ponteFalsa
        camada: camadaFalsa
    }
    function abrir() { emu.abrir("giro"); }
    function girar() { emu.girar(); }
}
