import QtQuick 2.15
import "../../qml" as Designer

// Cena da Árvore (T30): linhas com recuo, seta que recolhe/expande e
// nós recolhidos que voltam do disco por página, com ponte falsa.
Item {
    id: raiz
    width: 300
    height: 300
    Designer.Estilo { id: estilo }
    Rectangle { anchors.fill: parent; color: estilo.fundo }

    QtObject {
        id: ponteFalsa
        property int versao: 1
        property string pagina_atual: "LoginPage.qml"
        property var chamadas: []
        property string texto: "0|us:A.qml#1|loginPage · Page\n"
                + "1|us:A.qml#2|form · Column\n"
                + "2|us:A.qml#3|emailField · TextField\n"
                + "1|us:A.qml#4|enterButton · Button\n"
        function arvore() { return texto; }
        function arvore_fechados() { return "ok|form"; }
        function arvore_gravar(m) { chamadas = chamadas.concat(["gravar " + m]); return "ok"; }
        function mover(a, b, i) { return "ok|x|movido"; }
    }
    QtObject {
        id: camadaFalsa
        property string chaveSel: ""
        property string mensagem: ""
        property string pendente: ""
        function selecionar(c) { chaveSel = c; return true; }
        function ehContem(t) { return true; }
    }
    Designer.Arvore {
        id: arvore
        anchors.fill: parent
        ponte: ponteFalsa
        camada: camadaFalsa
    }
    function procurar(item, nome) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (f.objectName === nome) return f;
            var r = procurar(f, nome);
            if (r) return r;
        }
        return null;
    }
    function centro(nome) {
        var f = procurar(arvore, nome);
        if (!f) return "-1,-1";
        var p = f.mapToItem(raiz, f.width / 2, f.height / 2);
        return Math.round(p.x) + "," + Math.round(p.y);
    }
    function seta(chave) {
        var f = procurar(arvore, "seta:" + chave);
        return f ? f.text : "ausente";
    }
    function ocultas() { return arvore.ocultas.join(","); }
    function gravados() { return ponteFalsa.chamadas.join("|"); }
    // Recolhido sem id (marca = chave) e mudança de estrutura: a marca
    // velha aponta para outro nó, sai da memória e do disco.
    function mudarEstrutura() {
        var f = Object.assign({}, arvore.fechados);
        f["us:A.qml#4"] = true;
        arvore.fechados = f;
        ponteFalsa.chamadas = [];
        ponteFalsa.texto = "0|us:A.qml#1|loginPage · Page\n"
            + "1|us:A.qml#2|form · Column\n"
            + "2|us:A.qml#3|emailField · TextField\n"
            + "1|us:A.qml#4|Row (sem id)\n"
            + "2|us:A.qml#5|enterButton · Button\n";
        ponteFalsa.versao++;
        return Object.keys(arvore.fechados).join(",");
    }
}
