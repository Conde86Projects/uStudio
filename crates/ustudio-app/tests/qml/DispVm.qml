import QtQuick 2.15
import "../../qml" as Designer

// Cena da M8.3: Dispositivos de verdade, pontes falsas. Prova as duas
// fases do progresso (download e descompressão) e o erro em português.
Item {
    id: raiz
    width: 640
    height: 480

    QtObject {
        id: ponteFalsa
        property string proximoEstado: ""
        property string lista: ""
        // 1 = algum dispositivo usa a imagem; 0 = ficou sem dono (oferece apagar).
        property string imagemUsada: "1"
        function apagar(n) { chamadas = chamadas.concat(["apagar " + n]); lista = ""; return "ok|" + n; }
        property var chamadas: []
        function listar() { return lista; }
        function imagens(acao, canal) {
            if (acao === "listar") return "ok|noble|2147483648|" + imagemUsada + "\nfocal|1073741824|0";
            chamadas = chamadas.concat(["imagens " + acao + " " + canal]);
            return "ok|" + canal;
        }
        function menu(acao, nome, valor) {
            if (acao === "ver") return "ok|3072|4";
            if (acao === "fotos") return "ok|antes\ndepois";
            chamadas = chamadas.concat(["menu " + acao + " " + nome + " " + valor]);
            return "ok|" + valor;
        }
        // Assistente "Preparar dispositivo": estados em sequência, um por consulta.
        property var roteiroPreparo: []
        property int passoPreparo: 0
        function preparar_iniciar(n, p, c, r, u, g) {
            chamadas = chamadas.concat(["preparar " + n + " " + p + " " + c + " " + g]);
            passoPreparo = 0;
            return "ok";
        }
        function preparar_estado() {
            var i = Math.min(passoPreparo, roteiroPreparo.length - 1);
            passoPreparo++;
            return i < 0 ? "" : roteiroPreparo[i];
        }
        function baixar_imagem(c) { return "ok|" + c; }
        function baixar_estado(c) { return proximoEstado; }
        function criar(n, p, c, r, u) { return "ok"; }
        // Operação lenta: a resposta só chega na segunda consulta.
        property int consultas: 0
        function operar(tipo, nome, valor) {
            consultas = 0;
            chamadas = chamadas.concat(["operar " + tipo + " " + nome + " " + valor]);
            return "ok";
        }
        function operar_resultado(tipo) {
            consultas++;
            return consultas < 2 ? "" : (tipo === "parar" ? "ok|Desligado" : "ok|" + tipo);
        }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
    }
    Designer.Dispositivos {
        id: disp
        anchors.fill: parent
        ponte: ponteFalsa
        camada: camadaFalsa
    }
    function mostrar(s) {
        disp.visible = true;
        ponteFalsa.proximoEstado = s;
        disp.progresso();
    }
    // Um dispositivo parado na lista (menu ⋮ e Gerir imagens).
    function preparar() {
        ponteFalsa.lista = "fp5|Fairphone 5|Desligado|noble|";
        disp.visible = true;
        disp.atualizar();
    }
    function pararDevagar() {
        camadaFalsa.mensagem = "";
        disp.operar("parar", "fp5");
        return camadaFalsa.mensagem;
    }
    // Assistente: abre, começa e mostra o que a ponte devolve em cada passo.
    function roteiro(passos) { ponteFalsa.roteiroPreparo = passos; }
    function abrirPreparo() { disp.visible = true; preparoDe().abrir(); }
    function preparoDe() { return disp.preparoItem; }
    function comecarPreparo() { disp.preparoItem.comecar(); }
    function sobraCanal() { return disp.sobra.canal; }
    function imagemSemDono(sim) { ponteFalsa.imagemUsada = sim ? "0" : "1"; }
    function mensagem() { return camadaFalsa.mensagem; }
    function chamadas() { return ponteFalsa.chamadas.join(","); }
    function verErro() {
        return disp.erro;
    }
}
