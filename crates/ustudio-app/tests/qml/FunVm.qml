import QtQuick 2.15
import "../../qml" as Designer

// Cena das ações das Funções (T3.5): painel real, ponte falsa que registra.
Item {
    id: raiz
    width: 320
    height: 900
    Designer.Estilo { id: estilo }
    Rectangle { anchors.fill: parent; color: estilo.fundo }

    QtObject {
        id: ponteFalsa
        property int versao: 0
        property string paginas: "LoginPage.qml\nSobre.qml"
        property var chamadas: []
        function registrar(c) { chamadas = chamadas.concat([c]); return "ok|us:A.qml#1|entrar · Button · A.qml:9"; }
        function sinais(chave) { return "clicked"; }
        function arvore() {
            return "0|us:A.qml#0|pagina · Page · A.qml:9\n1|us:A.qml#1|entrar · Button · A.qml:9\n1|us:A.qml#2|aviso · Dialog · A.qml:9\n1|us:A.qml#3|Dialog (sem id) · Dialog · A.qml:9"
                + "\n1|us:A.qml#4|som · Audio · A.qml:9\n1|us:A.qml#5|camera · Camera · A.qml:9\n1|us:A.qml#6|toque · HapticsEffect · A.qml:9"
                + "\n1|us:A.qml#7|radio · BluetoothDiscoveryModel · A.qml:9\n1|us:A.qml#8|Audio (sem id) · Audio · A.qml:9";
        }
        function acao(c, s, t, v) { return registrar("acao " + s + " " + t + " " + v); }
        function dialogo_acao(c, s, d, m) { return registrar("dialogo " + s + " " + d + " " + m); }
        function vincular_playback(c, m, metodo) { return registrar("playback " + m + " " + metodo); }
        function vincular_camera(c, cam, destino) { return registrar("camera " + cam + " " + destino); }
        function vincular_haptico(c, e) { return registrar("haptico " + e); }
        function vincular_bluetooth(c, d) { return registrar("bluetooth " + d); }
    }
    QtObject {
        id: camadaFalsa
        property string chaveSel: "us:A.qml#1"
        property string mensagem: ""
        property string pendente: ""
    }
    Designer.Funcoes {
        id: funcoes
        width: 300
        comDesfazer: false
        ponte: ponteFalsa
        camada: camadaFalsa
    }
    function chamadas() { return ponteFalsa.chamadas.join(","); }
    function achar(item, nome) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (f.visible && (f.objectName === nome || f.text === nome)) return f;
            var r = achar(f, nome);
            if (r) return r;
        }
        return null;
    }
    // Centro (x,y) de um item pelo objectName ou texto, na cena.
    function centro(nome) {
        var f = achar(funcoes, nome);
        if (!f) return "-1,-1";
        var p = f.mapToItem(raiz, f.width / 2, f.height / 2);
        return Math.round(p.x) + "," + Math.round(p.y);
    }
}
