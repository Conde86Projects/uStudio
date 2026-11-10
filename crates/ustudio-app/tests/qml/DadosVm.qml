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
        function fontes() { return "Titulo.ttf|assets/Titulo.ttf\n"; }
        function usar_fonte(c, a) { anotar("fonte " + c + " " + a); return "ok|us:A.qml#5"; }
        function vincular_estado(c, n, alvo, m) { anotar("estado " + c + " " + n + " " + alvo + " " + m); return "ok|" + c + "|x"; }
        function vincular_transicao(c, de, para, t) { anotar("transicao " + de + " " + para + " " + t.split("\u001e").join(";")); return "ok|" + c + "|x"; }
        property int conexoes: 0
        function vincular_requisicao(c, n, u, m) { anotar("requisicao " + n + " " + u + " " + m); return u.indexOf("http") === 0 ? "ok|" + n + "|x" : "erro: url inválida: " + u; }
        function vincular_conexao(c, n, p, f) {
            anotar("conexao " + n + " " + p + " " + f);
            conexoes++;
            return conexoes === 1 ? "erro: propriedade \"" + p + "\" ausente em \"x\"" : "ok|" + n + "|x";
        }
        function arvore() { return "0|us:A.qml#0|pagina · Page\n1|us:A.qml#3|emailField · TextField\n1|us:A.qml#7|TextField (sem id)\n1|us:A.qml#4|enterButton · Button\n1|us:A.qml#8|gps · PositionSource · A.qml:30\n1|us:A.qml#9|PositionSource (sem id) · PositionSource · A.qml:31"; }
        function vincular_gesto(c) { anotar("gesto " + c); return "ok|" + c + "|x"; }
        function vincular_telemetria(c, s, canais) { anotar("telemetria " + c + " " + s + " " + canais); return "ok|" + s + "|x"; }
        function enviar_quando_online(c, u, campo) { anotar("enviar " + c + " " + u + " " + campo); return "ok|" + c; }
        function definir(c, p, v) { anotar("definir " + p + " [" + v + "]"); return "ok|" + c + "|x"; }
    }
    Designer.Dados {
        id: bloco
        width: 280
        ponte: ponteFalsa
        onAviso: raiz.avisos = texto
        onSelecionar: raiz.selecionada = chave
    }
    Designer.FonteProjeto {
        id: blocoFonte
        y: 200
        width: 280
        ponte: ponteFalsa
        onAviso: raiz.avisos = texto
        onSelecionar: raiz.selecionada = chave
    }
    Designer.Estados {
        id: blocoEstados
        y: 260
        width: 280
        ponte: ponteFalsa
        onAviso: raiz.avisos = texto
        onSelecionar: raiz.selecionada = chave
    }
    function fonteEm(tipo, chave) {
        blocoFonte.chave = chave;
        blocoFonte.tipo = tipo;
        return blocoFonte.visible + "|" + blocoFonte.arquivos.join(",");
    }
    function estadosEm(chave, id) {
        blocoEstados.chave = chave;
        blocoEstados.idObj = id;
        ponteFalsa.chamadas = [];
        return "ok";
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
