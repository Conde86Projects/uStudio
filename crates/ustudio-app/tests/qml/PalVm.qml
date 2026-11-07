import QtQuick 2.15
import "../../qml" as Designer

// Cena da ficha da Paleta (T3.3): Paleta real com ponte falsa.
Item {
    id: raiz
    width: 600
    height: 300
    Designer.Estilo { id: estilo }
    Rectangle { anchors.fill: parent; color: estilo.fundo }

    QtObject {
        id: ponteFalsa
        function componentes() { return "Button|Botão|Básicos|\nLabel|Rótulo|Básicos|\nOptionSelector|Lista suspensa|Entrada|dropdown,combo,select"; }
        property int versao: 0
        property string meus: ""
        function componentes_projeto() { return meus; }
        function ficha(tipo) {
            return tipo === "Button" ? "Botão de ação com texto ou ícone; reage ao toque pelo clicked.|https://exemplo/botao|Cor de fundo, Cor do contorno, Degradê, Peso da fonte" : "";
        }
    }

    Designer.Paleta {
        id: paleta
        x: 10
        y: 10
        width: 200
        comTitulo: false
        ponte: ponteFalsa
    }

    // Centro da peça "Botão" na cena (o campo de busca e o grupo vêm antes).
    function pecaY() {
        function achar(item) {
            for (var i = 0; i < item.children.length; i++) {
                var f = item.children[i];
                if (f.tipo === "Button") return f;
                var r = achar(f);
                if (r) return r;
            }
            return null;
        }
        var p = achar(paleta);
        return p ? Math.round(p.mapToItem(raiz, 0, p.height / 2).y) : -1;
    }
    // Rótulos das peças à vista (a busca filtra de todos os grupos).
    function visiveis() {
        var saida = [];
        function andar(item) {
            for (var i = 0; i < item.children.length; i++) {
                var f = item.children[i];
                if (!f.visible) continue;
                if (f.tipo !== undefined && f.rotulo !== undefined) saida.push(f.rotulo);
                andar(f);
            }
        }
        andar(paleta);
        return saida.join(",");
    }
    function buscar(texto) {
        function achar(item) {
            for (var i = 0; i < item.children.length; i++) {
                var f = item.children[i];
                if (f.objectName === "buscaPaleta") return f;
                var r = achar(f);
                if (r) return r;
            }
            return null;
        }
        achar(paleta).text = texto;
        return visiveis();
    }
    function ficha() {
        var f = null;
        for (var i = 0; i < paleta.data.length; i++)
            if (paleta.data[i].objectName === "ficha") f = paleta.data[i];
        return f && f.opened ? f.rotulo + "|" + f.dados.join("|") : "fechada";
    }
    // Grupos e, com a busca, as peças achadas; depois de criar um
    // componente (a versão muda), ele aparece em "Meus componentes".
    function meus() {
        var antes = paleta.grupos().join(",");
        ponteFalsa.meus = "Cartao.qml\n";
        ponteFalsa.versao++;
        return antes + "|" + paleta.grupos().join(",") + "|" + buscar("cart");
    }
}
