import QtQuick 2.15
import "../../qml" as Designer

// Cena do bloco Dados do painel: Dados real, ponte falsa que anota.
Item {
    id: raiz
    width: 300
    height: 400
    property string avisos: ""
    property string selecionada: ""
    QtObject {
        id: ponteFalsa
        property var chamadas: []
        property int tentativas: 0
        function anotar(c) { chamadas = chamadas.concat([c]); }
        function dados() { return "itens.json|assets/itens.json|json|nome:texto\nficha.xml|assets/ficha.xml|xml|\n"; }
        function vincular_modelo(c, a) { anotar("modelo " + c + " " + a); return "ok|us:A.qml#9|lista"; }
        function vincular_chave(c, n) { anotar("chave " + c + " " + n); return "ok|" + c + "|x"; }
        function vincular_persistencia(c, n, p, t) {
            anotar("lembrar " + n + " " + p + " " + t);
            tentativas++;
            return tentativas === 1 ? "erro: propriedade \"" + p + "\" ausente em \"x\"" : "ok|" + n + "|x";
        }
        function definir(c, p, v) { anotar("definir " + p + " [" + v + "]"); return "ok|" + c + "|x"; }
    }
    Designer.Dados {
        id: bloco
        width: 280
        ponte: ponteFalsa
        onAviso: raiz.avisos = texto
        onSelecionar: raiz.selecionada = chave
    }
    function escolher(tipo, chave, id) {
        // Ordem do painel real: a chave chega antes do tipo e do id.
        bloco.chave = chave;
        bloco.tipo = tipo;
        bloco.idObj = id;
        ponteFalsa.chamadas = [];
        return bloco.visible + "|" + bloco.arquivos.join(",");
    }
    function estado() {
        var c = ponteFalsa.chamadas.join(",");
        ponteFalsa.chamadas = [];
        return c + "|" + raiz.selecionada + "|" + raiz.avisos;
    }
}
