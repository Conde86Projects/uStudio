import QtQuick 2.15
import "../../qml" as Designer

// Cena dos Padrões: painel real, ponte falsa que anota a geração dos
// manifestos (Loja › Gerar manifestos…).
Item {
    id: raiz
    width: 360
    height: 900
    Designer.Estilo { id: estilo }
    Rectangle { anchors.fill: parent; color: estilo.fundo }

    QtObject {
        id: ponteFalsa
        property int versao: 0
        property var chamadas: []
        function padroes() { return ""; }
        function loja() { return "manifest.json:1|manifesto|manifest.json não encontrado (o projeto clickable precisa dele)|https://docs.ubports.com"; }
        function gerar_manifestos(id, nome, desc, versao, mant, fw) {
            chamadas = chamadas.concat([[id, nome, desc, versao, mant, fw].join("|")]);
            return id === "" ? "erro: app id inválido (use nome.autor em minúsculas, sem espaços): "
                             : "ok|manifest.json," + id + ".apparmor," + id + ".desktop";
        }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
    }
    Designer.Padroes {
        id: padroes
        width: 340
        ponte: ponteFalsa
        camada: camadaFalsa
    }
    function chamadas() { return ponteFalsa.chamadas.join(","); }
    function mensagem() { return camadaFalsa.mensagem; }
    function achar(item, nome) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (f.visible && (f.objectName === nome || f.text === nome)) return f;
            var r = achar(f, nome);
            if (r) return r;
        }
        return null;
    }
    function visivel(nome) { return achar(padroes, nome) !== null ? "sim" : "nao"; }
    function escrever(par) {
        var p = par.split("=");
        var f = achar(padroes, p[0]);
        if (!f) return "sem " + p[0];
        f.text = p.slice(1).join("=");
        return "ok";
    }
    function centro(nome) {
        var f = achar(padroes, nome);
        if (!f) return "-1,-1";
        var p = f.mapToItem(raiz, f.width / 2, f.height / 2);
        return Math.round(p.x) + "," + Math.round(p.y);
    }
}
