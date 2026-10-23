import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Emulador (T5): tela do virtual via `screendump`, toque e botões.
// O ciclo de vida (ligar/parar) mora no Dispositivos (#19); aqui é ver,
// tocar, girar, energia, volume e captura (evidência do fluxo 11).
Item {
    id: emu
    visible: false
    z: 600

    property var ponte
    property var camada

    property string nome: ""
    property string estado: ""
    property string erro: ""
    property int vez: 0
    property bool paisagem: false
    property int telaLarg: 0
    property int telaAlt: 0

    function escolher() {
        var r = ponte.listar();
        if (r.indexOf("erro: ") === 0 || r === "") return "";
        var linhas = r.split("\n");
        for (var i = 0; i < linhas.length; i++) {
            var p = linhas[i].split("|");
            if (p[2] !== "Desligado" && p[2] !== "SemImagem" && p[2] !== "Criado") return p[0];
        }
        return linhas[0].split("|")[0];
    }

    function abrir(qual) {
        erro = "";
        nome = (qual === undefined || qual === "") ? escolher() : qual;
        if (nome === "") {
            erro = "Ligue um dispositivo no Dispositivos.";
        }
        paisagem = false;
        telaLarg = 0;
        telaAlt = 0;
        visible = true;
        sincronizar();
        atualizar();
    }

    function aplicarVista(r) {
        var p = r.split("|");
        paisagem = p[1] === "paisagem";
        telaLarg = parseInt(p[2], 10);
        telaAlt = parseInt(p[3], 10);
    }

    function sincronizar() {
        if (!visible || nome === "") return;
        var o = ponte.orientacao(nome);
        if (o.indexOf("ok|") !== 0) return;
        aplicarVista(o);
    }

    function girar() {
        var r = ponte.girar(nome);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        aplicarVista(r);
        atualizar();
    }

    function fechar() {
        visible = false;
        relogio.stop();
    }

    function atualizar() {
        if (!visible || nome === "") return;
        var e = ponte.estado_de(nome);
        if (e.indexOf("erro: ") === 0) {
            erro = e;
            return;
        }
        estado = e.split("|")[0];
        if (estado !== "Pronto" && estado !== "Ligando") {
            return;
        }
        var r = ponte.retrato_tela(nome);
        if (r.indexOf("ok|") !== 0) {
            return;
        }
        vez = vez + 1;
        tela.source = r.slice(3) + "?v=" + vez;
    }

    function tecla(codigo) {
        var d = ponte.tecla(nome, codigo, "1");
        if (d !== "ok") {
            erro = d;
            return;
        }
        var u = ponte.tecla(nome, codigo, "0");
        if (u !== "ok") {
            erro = u;
        }
    }

    function capturar() {
        tela.grabToImage(function(res) {
            var r = ponte.pasta_capturas();
            if (r.indexOf("ok|") !== 0) {
                erro = r;
                return;
            }
            var arq = r.slice(3) + "/" + nome + "-"
                + Qt.formatDateTime(new Date(), "yyyyMMdd-hhmmss") + ".png";
            print("EMULADOR: " + arq);
            if (res.saveToFile(arq)) {
                camada.mensagem = "Captura salva: " + arq + ".";
            } else {
                erro = "não salvou a captura";
            }
        });
    }

    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: 0.5
        MouseArea {
            anchors.fill: parent
            onClicked: emu.fechar()
        }
    }

    Row {
        anchors.centerIn: parent
        spacing: 8

        Rectangle {
            width: emu.paisagem ? 504 : 322
            height: coluna.height + 24
            color: "#2c2c2c"
            border.color: "#E95420"
            border.width: 1

            Column {
                id: coluna
                x: 12
                y: 12
                width: parent.width - 24
                spacing: 6

                Text {
                    text: nome + " · " + estado
                    font.bold: true
                    color: "white"
                }

                Image {
                    id: tela
                    width: parent.width
                    height: emu.paisagem && emu.telaLarg > 0 ? Math.round(width * emu.telaAlt / emu.telaLarg) : 480
                    fillMode: Image.PreserveAspectFit
                    cache: false
                    MouseArea {
                        anchors.fill: parent
                        onPressed: ponte.toque(nome, mouse.x / width, mouse.y / height, "1")
                        onReleased: ponte.toque(nome, mouse.x / width, mouse.y / height, "0")
                        onPositionChanged: {
                            if (pressed) ponte.toque(nome, mouse.x / width, mouse.y / height, "1");
                        }
                    }
                }

                Text {
                    visible: erro !== ""
                    text: erro
                    color: "red"
                    wrapMode: Text.Wrap
                    width: parent.width
                }

                Button {
                    text: "Fechar"
                    onClicked: emu.fechar()
                }
            }
        }

        Column {
            spacing: 6
            Button {
                width: 56
                text: "⏻"
                onClicked: emu.tecla("power")
                onPressAndHold: camada.mensagem = "Menu de desligar: pare no Dispositivos (■)."
            }
            Button {
                width: 56
                text: "🔊"
                onClicked: emu.tecla("volume_up")
            }
            Button {
                width: 56
                text: "🔉"
                onClicked: emu.tecla("volume_down")
            }
            Button {
                width: 56
                text: "⟳"
                onClicked: emu.girar()
            }
            Button {
                width: 56
                text: "📷"
                onClicked: emu.capturar()
            }
        }
    }

    Timer {
        id: relogio
        interval: 1500
        repeat: true
        running: emu.visible
        onTriggered: emu.atualizar()
    }
}
