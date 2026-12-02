import QtQuick 2.15
import "../../qml" as Designer

// Barra do aparelho no motor real: janela falsa que guarda o estado e a barra
// de verdade por cima; o teste clica nos botões.
Item {
    id: raiz
    width: 500
    height: 300

    QtObject {
        id: janelaFalsa
        property string aparelhoCanvas: "fp5"
        property bool paisagem: false
        property bool mostrarMoldura: true
        property bool tecladoVisivel: false
        function perfisCanvas() { return [{ id: "fp5", nome: "Fairphone 5" }, { id: "t", nome: "Tablet" }]; }
    }

    property string eventos: ""
    property bool semAparelho: false

    Designer.BarraAparelho {
        id: barra
        anchors.fill: parent
        janela: janelaFalsa
        perfil: raiz.semAparelho ? null : ({ nome: "Fairphone 5" })
        temaBase: "SuruDark"
        onTemaPedido: raiz.eventos += "tema:" + base + ";"
        onCapturaPedida: raiz.eventos += "camera;"
    }

    function achar(item, nome) {
        if (item.objectName === nome) return item;
        for (var i = 0; i < item.children.length; i++) {
            var r = achar(item.children[i], nome);
            if (r) return r;
        }
        return null;
    }
    // Centro do botão em coordenadas da cena ("x,y").
    function centro(nome) {
        var b = achar(barra, nome);
        var p = b.mapToItem(raiz, b.width / 2, b.height / 2);
        return Math.round(p.x) + "," + Math.round(p.y);
    }
    function estado() {
        return janelaFalsa.paisagem + "|" + janelaFalsa.mostrarMoldura + "|" + janelaFalsa.tecladoVisivel;
    }
    function semPerfil() {
        semAparelho = true;
        return achar(barra, "botaoGirar").enabled + "|" + achar(barra, "botaoTeclado").enabled + "|" + achar(barra, "botaoTemaClaroEscuro").enabled;
    }
}
