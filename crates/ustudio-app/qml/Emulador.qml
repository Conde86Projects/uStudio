import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Emulador (T5): tela do virtual via `screendump`, toque e botões.
// O ciclo de vida (ligar/parar) mora no Dispositivos (#19); aqui é ver,
// tocar, girar, energia, volume e captura (evidência do fluxo 11), soltar
// um `.click` para instalar e abrir, e a tela em outra janela (⧉).
Dialogo {
    id: emu
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    titulo: nome === "" ? Idioma.tr("Emulador") : nome + " · " + (estado === "" ? "…" : estado)
    // Medidas da tela iguais às de antes (o teste de giro confere a
    // proporção e o toque por elas): 322 retrato, 504 paisagem.
    largura: (paisagem ? 504 : 322) + 80
    onPedeFechar: fechar()

    property var ponte
    property var camada
    // Abre o Device Manager (o estado vazio oferece o caminho).
    property var aoDispositivos: null

    property string nome: ""
    property string estado: ""
    property string erro: ""
    property int vez: 0
    property bool paisagem: false
    property int telaLarg: 0
    property int telaAlt: 0
    property real inicioX: 0
    property real inicioY: 0
    property bool comCtrl: false
    property bool gesto: false
    property bool pressEnviado: false
    // Constantes de gesto (M6.6, F4+F6): borda que vira deslize e distância
    // mínima que vira gesto — nomes separados, valores independentes.
    property real bordaLimiar: 0.08
    property real limiarGesto: 0.02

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
        // Sem dispositivo, o estado vazio do diálogo explica o que fazer.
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

    function eBorda(x, y) {
        return x < bordaLimiar || y < bordaLimiar;
    }

    function distancia(fimX, fimY) {
        var dx = fimX - inicioX;
        var dy = fimY - inicioY;
        return Math.sqrt(dx * dx + dy * dy);
    }

    // ── Soltar `.click` e janela separada (T5) ─────────────────────────
    property string instalando: ""
    function soltar(urls) {
        var url = "";
        for (var i = 0; i < urls.length; i++)
            if (String(urls[i]).toLowerCase().slice(-6) === ".click") url = String(urls[i]);
        if (url === "") {
            erro = Idioma.tr("Solte um arquivo .click.");
            return;
        }
        var caminho = decodeURIComponent(url.replace(/^file:\/\//, ""));
        var r = ponte.instalar_click(nome, caminho);
        if (r !== "ok") {
            erro = r;
            return;
        }
        erro = "";
        instalando = caminho.split("/").pop();
        esperaInstalar.start();
    }
    Timer {
        id: esperaInstalar
        interval: 500
        repeat: true
        onTriggered: {
            var r = ponte.instalar_estado();
            if (r === "") return;
            stop();
            emu.instalando = "";
            if (r.indexOf("ok|") === 0) camada.mensagem = Idioma.tr("Instalado e aberto: %1.").arg(r.slice(3));
            else emu.erro = r;
        }
    }
    function janela() {
        var r = ponte.janela(nome);
        if (r.indexOf("ok|") === 0) camada.mensagem = Idioma.tr("Tela de %1 aberta no %2.").arg(nome).arg(r.slice(3));
        else erro = r;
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
                camada.mensagem = Idioma.tr("Captura salva: %1.").arg(arq);
            } else {
                erro = Idioma.tr("não salvou a captura");
            }
        });
    }

    // Sem dispositivo ligado: diz o que fazer, em vez de uma tela vazia.
    Column {
        visible: nome === ""
        width: parent.width
        spacing: 10
        Text {
            width: parent.width
            text: Idioma.tr("Nenhum dispositivo ligado. Ligue um no Device Manager para ver a tela aqui.")
            color: estilo.textoSecundario
            wrapMode: Text.Wrap
        }
        BotaoPlano {
            text: Idioma.tr("Abrir Dispositivos")
            primario: true
            onClicked: {
                emu.fechar();
                if (emu.aoDispositivos) emu.aoDispositivos();
            }
        }
    }

    Row {
        visible: nome !== ""
        spacing: 10

        // Tela do Ubuntu Touch na moldura escura (como no canvas).
        Rectangle {
            width: emu.paisagem ? 504 : 322
            height: tela.height + 24
            radius: 22
            color: estilo.moldura
            border.color: estilo.molduraBorda

            // Contêiner da tela (o teste de giro mede a moldura dois níveis
            // acima da imagem).
            // Soltar um `.click` (do gerenciador de arquivos) instala e abre.
            DropArea {
                id: soltarClick
                objectName: "soltarClick"
                anchors.fill: parent
                z: 10
                keys: ["text/uri-list"]
                onDropped: emu.soltar(drop.urls)
                Rectangle {
                    anchors.fill: parent
                    radius: 22
                    visible: soltarClick.containsDrag
                    color: "transparent"
                    border.color: estilo.acento
                    border.width: 3
                }
            }

            Item {
                anchors.fill: parent

            Image {
                id: tela
                x: 12
                y: 12
                width: parent.width - 24
                height: emu.paisagem && emu.telaLarg > 0 ? Math.round(width * emu.telaAlt / emu.telaLarg) : 480
                fillMode: Image.PreserveAspectFit
                cache: false
                MouseArea {
                    anchors.fill: parent
                    // O diálogo rola; sem isto, arrastar na tela viraria rolagem.
                    preventStealing: true
                    onPressed: {
                        emu.inicioX = mouse.x / width;
                        emu.inicioY = mouse.y / height;
                        emu.comCtrl = (mouse.modifiers & Qt.ControlModifier) !== 0;
                        emu.gesto = false;
                        emu.pressEnviado = false;
                        if (!emu.eBorda(emu.inicioX, emu.inicioY) && !emu.comCtrl) {
                            ponte.toque(nome, mouse.x / width, mouse.y / height, "1");
                            emu.pressEnviado = true;
                        }
                    }
                    onPositionChanged: {
                        if (!pressed) return;
                        var fimX = mouse.x / width;
                        var fimY = mouse.y / height;
                        if (!emu.pressEnviado && !emu.gesto && emu.distancia(fimX, fimY) > emu.limiarGesto) {
                            emu.gesto = true;
                        }
                        if (emu.pressEnviado) ponte.toque(nome, fimX, fimY, "1");
                    }
                    onReleased: {
                        var fimX = mouse.x / width;
                        var fimY = mouse.y / height;
                        if (!emu.pressEnviado) {
                            if (emu.gesto) {
                                // Ctrl vence a borda: pinça centrada no pressionar,
                                // vetor euclidiano até soltar (sem raio inicial).
                                if (emu.comCtrl) {
                                    ponte.pinca(nome, emu.inicioX, emu.inicioY, fimX - emu.inicioX, fimY - emu.inicioY);
                                } else {
                                    ponte.deslize(nome, emu.inicioX, emu.inicioY, fimX, fimY);
                                }
                            } else {
                                ponte.toque(nome, emu.inicioX, emu.inicioY, "1");
                                ponte.toque(nome, fimX, fimY, "0");
                            }
                        } else {
                            ponte.toque(nome, fimX, fimY, "0");
                        }
                    }
                }
            }
            }
        }

        // Botões do aparelho: ícones planos com dica.
        Column {
            spacing: 4
            BotaoPlano {
                width: 36
                height: 36
                text: "⏻"
                dica: Idioma.tr("Energia (segure: menu de desligar)")
                onClicked: emu.tecla("power")
                onPressAndHold: camada.mensagem = Idioma.tr("Menu de desligar: pare no Dispositivos (■).")
            }
            BotaoPlano {
                width: 36
                height: 36
                text: "🔊"
                dica: Idioma.tr("Volume +")
                onClicked: emu.tecla("volume_up")
            }
            BotaoPlano {
                width: 36
                height: 36
                text: "🔉"
                dica: Idioma.tr("Volume −")
                onClicked: emu.tecla("volume_down")
            }
            BotaoPlano {
                width: 36
                height: 36
                text: "⟳"
                dica: Idioma.tr("Girar")
                onClicked: emu.girar()
            }
            BotaoPlano {
                width: 36
                height: 36
                text: "📷"
                dica: Idioma.tr("Captura")
                onClicked: emu.capturar()
            }
            BotaoPlano {
                objectName: "janelaSeparada"
                width: 36
                height: 36
                text: "⧉"
                dica: Idioma.tr("Abrir a tela em outra janela")
                onClicked: emu.janela()
            }
        }
    }

    Text {
        visible: nome !== ""
        width: parent.width
        text: emu.instalando !== "" ? Idioma.tr("Instalando %1…").arg(emu.instalando) : Idioma.tr("⤓ Solte um .click na tela para instalar e abrir.")
        color: estilo.textoSecundario
        wrapMode: Text.Wrap
    }

    Text {
        visible: erro !== ""
        text: Idioma.msg(erro)
        color: estilo.estadoCritico
        wrapMode: Text.Wrap
        width: parent.width
    }

    Timer {
        id: relogio
        interval: 1500
        repeat: true
        running: emu.visible
        onTriggered: emu.atualizar()
    }
}
