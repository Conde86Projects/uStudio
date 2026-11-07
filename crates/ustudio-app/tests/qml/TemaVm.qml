import QtQuick 2.15
import "../../qml" as Designer

// Cena do painel de Tema: o Tema.qml real, ponte falsa que registra as
// chamadas e devolve as cores do app.
Item {
    id: raiz
    width: 320; height: 1400
    property var chamadas: ponteFalsa.chamadas
    property string temaPedido: ""
    QtObject {
        id: ponteFalsa
        property int versao: 0
        property var chamadas: []
        function registrar(c) { var l = chamadas.slice(); l.push(c); chamadas = l; }
        function tema_cores_app() { return "primaria|#E95420|#9B4194\nborda|#CCCCCC|#CCCCCC"; }
        function tema_definir(r) { registrar("definir:" + r.split("\u001e").join(";")); return "ok"; }
        function tema_renomear(a, n) { registrar("renomear:" + a + ">" + n); return "ok|" + n; }
        function tema_paleta_aplicar(n, e) { return "ok|" + n; }
        function tema_prontas() { return "Ubuntu (laranja)|#E95420\nOceano (azul)|#335280"; }
        function tema_aplicar_pronta(n) { registrar("pronta:" + n); return "ok"; }
    }
    Designer.Tema { id: painel; width: 300; ponte: ponteFalsa; temaBase: "Ambiance"
        onEscolherTema: raiz.temaPedido = nome }
    function achar(item, quer, todos) {
        var lista = [];
        function anda(it) {
            for (var i = 0; i < it.children.length; i++) {
                var f = it.children[i];
                if (f.visible && quer(f)) { if (!todos) return f; lista.push(f); }
                var r = anda(f);
                if (r && !todos) return r;
            }
            return null;
        }
        var r = anda(item);
        return todos ? lista : r;
    }
    function porNome(n) { return achar(painel, function(f) { return f.objectName === n; }); }
    // O texto de dentro de um CampoTexto.
    function campo(n) {
        var c = porNome(n);
        return c ? achar(c, function(f) { return f.hasOwnProperty("acceptableInput"); }) : null;
    }
    function visivel(n) { return porNome(n) !== null; }
    function opcoesAbertas(sel) {
        for (var i = 0; i < sel.data.length; i++) {
            var p = sel.data[i];
            if (p && p.hasOwnProperty("closePolicy") && p.opened)
                return achar(p.contentItem, function(f) { return f.hasOwnProperty("pressedButtons") && f.width > 2; }, true);
        }
        return [];
    }
}
