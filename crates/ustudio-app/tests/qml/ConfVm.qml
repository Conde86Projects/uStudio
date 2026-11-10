import QtQuick 2.15
import "../../qml" as Designer

// Cena da M6.3: Dispositivos e Configuracoes reais, conf/ponte/camada falsas
// falando valor()/listar(). Prova que a forma mostra os mesmos padrões sem
// interpretar protocolo interno no QML.
Item {
    id: raiz
    width: 640; height: 900

    QtObject {
        id: confFalsa
        property bool falhar: false
        property var gravados: []
        // Como a conf real: RAM abaixo de 1024 é recusada.
        function definir(chave, valor) {
            if (chave === "ram_padrao" && Number(valor) < 1024) return "erro: RAM fora da faixa";
            var l = gravados.slice(); l.push(chave + "=" + valor); gravados = l;
            return "ok";
        }
        property bool reabriu: false
        function reabrir() { reabriu = true; return "ok"; }
        function valor(chave) {
            if (falhar && chave === "cpus_padrao") return "erro: falha";
            var mapa = {
                "pasta_projetos": "~/uStudio", "idioma": "pt-BR", "tema": "escuro",
                "unidade": "gu", "etiquetas": "true", "salvar_auto": "true",
                "pasta_imagens": "", "ram_padrao": "2048", "cpus_padrao": "2",
                "gpu": "software", "desligar_vms": "true",
                "clickable": "clickable", "arch": "all"
            };
            return mapa[chave] === undefined ? "" : mapa[chave];
        }
    }
    QtObject {
        id: ponteFalsa
        property int etapa: 0
        function listar() { return ""; }
        function criar(n, p, c, r, u) { return "ok|" + n; }
        function baixar_imagem(c) { return "ok|" + c; }
        function baixar_estado(c) {
            etapa = etapa + 1;
            return etapa === 1 ? "45|1,0 MB" : "ok|verificado (4 MB)";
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
        conf: confFalsa
    }
    Designer.Configuracoes {
        id: ajust
        anchors.fill: parent
        ponte: confFalsa
        camada: camadaFalsa
        onReabrirPedido: raiz.fechouParaReabrir = true
    }
    property bool fechouParaReabrir: false
    // Escolher English grava, mostra "Reabrir agora"; o botão abre outro
    // uStudio (ponte) e pede para fechar este.
    function trocarIdioma() {
        ajust.abrir();
        var esc = achar(ajust, function(f) { return f.objectName === "escolhaIdioma"; });
        // O botão começa escondido: busca sem olhar a visibilidade.
        function todos(item, nome) {
            for (var i = 0; i < item.children.length; i++) {
                var f = item.children[i];
                if (f.objectName === nome) return f;
                var r = todos(f, nome);
                if (r) return r;
            }
            return null;
        }
        var botao = todos(ajust, "reabrirIdioma");
        var antes = botao ? botao.visible : "sem botão";
        if (esc) esc.escolhido("en");
        var depois = botao ? botao.visible : "sem botão";
        if (botao) botao.clicked();
        return antes + "|" + depois + "|" + confFalsa.gravados.slice(-1)[0] + "|" + confFalsa.reabriu + "|" + raiz.fechouParaReabrir;
    }
    function abrirDisp() { disp.abrir(); }
    // Abre, baixa (fundo falso) e lê o progresso: o texto sai do C++.
    // (o abrir já consome uma leitura; o baixar recomeça a contagem).
    function baixarImagem() {
        disp.abrir();
        ponteFalsa.etapa = 0;
        disp.baixar();
        return disp.erro;
    }
    function baixarPronto() {
        disp.progresso();
        return disp.erro;
    }
    function abrirDispErro() {
        confFalsa.falhar = true;
        disp.abrir();
        confFalsa.falhar = false;
    }
    function abrirAjustesErro() {
        confFalsa.falhar = true;
        ajust.abrir();
        confFalsa.falhar = false;
        return ajust.erro + "|" + ajust.ramPadrao;
    }
    // RAM dos Ajustes: o campo e o que ele mostra agora.
    function soAjustes() { disp.visible = false; ajust.abrir(); }
    function ramAjustes() { return achar(ajust, function(f) { return f.objectName === "ajusteRam"; }); }
    function estadoRam() {
        var c = ramAjustes();
        return (c ? c.text : "sem campo") + "|" + ajust.erro + "|" + confFalsa.gravados.join(",");
    }
    function achar(item, quer) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (f.visible && quer(f)) return f;
            var r = achar(f, quer);
            if (r) return r;
        }
        return null;
    }
    function abrirAjustes() {
        ajust.abrir();
        return [ajust.pastaProjetos, ajust.idioma, ajust.tema, ajust.unidade,
                ajust.etiquetas, ajust.salvarAuto, ajust.pastaImagens,
                ajust.ramPadrao, ajust.cpusPadrao, ajust.gpu, ajust.desligarVms,
                ajust.clickable, ajust.arch].join("|");
    }
}
