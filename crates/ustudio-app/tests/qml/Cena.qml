import QtQuick 2.15
import "../../qml" as Designer

// Cena do teste de interface: Propriedades e Funções reais, ponte e camada
// falsas (registram as chamadas), um botão qualquer (MouseArea, não tira o
// foco do campo) para o "clicar fora".
Item {
    id: raiz
    width: 640; height: 480
    property var chamadas: ponteFalsa.chamadas
    property alias chaveSel: camadaFalsa.chaveSel
    property alias pendente: camadaFalsa.pendente
    // Mudar a geração recria os campos do painel (como uma recarga).
    property alias geracao: ponteFalsa.geracao
    // Preferências das Configurações (T7) que o main.qml repassa ao painel.
    property alias salvarAuto: painel.salvarAuto
    property alias unidade: painel.unidade
    // Tema do projeto (Ambiance/SuruDark), que o main.qml repassa ao painel.
    property alias temaBase: painel.temaBase
    property alias coresApp: ponteFalsa.coresApp

    QtObject {
        id: ponteFalsa
        property int versao: 0
        property int geracao: 0
        property string paginas: ""
        property var chamadas: []
        function registrar(c) { var l = chamadas.slice(); l.push(c); chamadas = l; }
        function fontes() { return ""; }
        function arvore() { return ""; }
        function propriedades(chave) {
            // O dropdown (#3) só tem a lista de opções.
            if (chave === "us:A.qml#3") return "model|Opções|texto|Lista|opcoes|||opcoes|Rio\u001eSP\n";
            // Objeto com cor fixa já gravada (`color: "#ffffff"`).
            if (chave === "us:A.qml#4") return "color|Cor|cor|Estilo|cor|||literal|#ffffff\n";
            // Tema deste componente já gravado como claro.
            if (chave === "us:A.qml#5") return "theme|Tema deste componente|tema|Estilo do tema|lista|Ambiance,SuruDark|do app|opcao|Ambiance\n";
            return geracao >= 0 ? "text|Texto|texto|Texto|campo|||\n"
                + "anchors.leftMargin|Esquerda|medida|Margens|margens||0||20\n" : "";
        }
        function remover(chave, nome) {
            registrar(chave + ":-" + nome);
            versao = versao + 1;
            return "ok|" + chave + "|rótulo";
        }
        function renomear_id(chave, novo) { registrar(chave + ":id=" + novo); return "ok|" + chave + "|rótulo"; }
        // Cores do app (painel de Tema): vazio até o cenário pôr alguma.
        property string coresApp: ""
        function tema_cores_app() { return coresApp; }
        function sinais(chave) { return ""; }
        function descrever(chave) {
            if (chave === "us:A.qml#1") return "enterButton · Button · A.qml:27";
            if (chave === "us:A.qml#2") return "Button (sem id) · Button · A.qml:33";
            return "";
        }
        function definir(chave, nome, texto) {
            registrar(chave + ":" + nome + "=" + texto);
            versao = versao + 1;   // como a ponte real: cada gravação reestagia
            return "ok|" + chave + "|rótulo";
        }
    function desfazer() { registrar("desfazer"); return "ok|A.qml"; }
    }
    QtObject {
        id: camadaFalsa
        property string chaveSel: "us:A.qml#1"
        property string mensagem: ""
        property string pendente: ""
    }
    Column {
        width: 280
        Designer.Propriedades { id: painel; width: parent.width; ponte: ponteFalsa; camada: camadaFalsa }
        Designer.Funcoes { width: parent.width; ponte: ponteFalsa; camada: camadaFalsa; propriedades: painel }
    }
    Rectangle {
        objectName: "botaoFora"
        x: 320; y: 20; width: 200; height: 40; color: "gray"
        MouseArea { anchors.fill: parent }
    }
    // O campo da propriedade `text` (o do id fica no cabeçalho).
    function campo() {
        var c = achar(painel, function(f) { return f.objectName === "campo:text"; });
        return c ? achar(c, function(f) { return f.hasOwnProperty("acceptableInput"); }) : null;
    }
    // O lado esquerdo da caixa de margens.
    function margem() { return achar(painel, function(f) { return f.objectName === "lado:anchors.leftMargin"; }); }
    // Peça do editor de opções pelo objectName; num campo, o texto de dentro.
    function opcao(nome) {
        var c = achar(painel, function(f) { return f.objectName === nome; });
        if (c && nome.indexOf("opcao:") === 0)
            return achar(c, function(f) { return f.hasOwnProperty("acceptableInput"); });
        return c;
    }
    // Os grupos da lista de cores, na ordem, e o que cada um oferece.
    function listaDeCores() {
        var cores = painel.coresDisponiveis(0), s = [];
        for (var i = 0; i < cores.length; i++)
            s.push(cores[i].grupo ? "[" + cores[i].grupo + "]" : cores[i].nome + "=" + cores[i].valor);
        return s.join("|");
    }
    // A primeira opção depois de um grupo: nome=valor@amostra.
    function primeiraDoGrupo(grupo) {
        var cores = painel.coresDisponiveis(0);
        for (var i = 0; i < cores.length - 1; i++)
            if (cores[i].grupo === grupo)
                return cores[i + 1].nome + "=" + cores[i + 1].valor + "@" + String(cores[i + 1].amostra);
        return "";
    }
    // O nome que o seletor de cor mostra para o valor gravado.
    function corMostrada() {
        var l = achar(painel, function(f) { return f.hasOwnProperty("substituindo") && f.item && f.item.nome === "color"; });
        var sel = l ? achar(l, function(f) { return f.hasOwnProperty("rodape"); }) : null;
        return sel && sel.escolhida ? sel.escolhida.nome : "";
    }
    // O seletor do tema do componente e o nome que ele mostra.
    function seletorDoTema() {
        var l = achar(painel, function(f) { return f.hasOwnProperty("substituindo") && f.item && f.item.nome === "theme"; });
        return l ? achar(l, function(f) { return f.hasOwnProperty("rodape"); }) : null;
    }
    function temaMostrado() {
        var sel = seletorDoTema();
        return sel && sel.escolhida ? sel.escolhida.nome : "";
    }
    // As linhas do menu aberto do seletor (MouseAreas do popup).
    function opcoesAbertas(sel) {
        for (var i = 0; i < sel.data.length; i++) {
            var p = sel.data[i];
            if (p && p.hasOwnProperty("closePolicy") && p.opened)
                return achar(p.contentItem, function(f) { return f.hasOwnProperty("pressedButtons") && f.width > 2; }, true);
        }
        return [];
    }
    // Amostra que a lista de cores mostra para um papel do tema.
    function amostra(papel) {
        var cores = painel.coresDisponiveis(0);
        for (var i = 0; i < cores.length; i++)
            if (cores[i].valor === "theme.palette.normal." + papel) return String(cores[i].amostra);
        return "";
    }
    function desfazer() { return achar(raiz, function(f) { return f.text === "Desfazer"; }); }
    // O que o topo do painel mostra como objeto em edição ("" = nada visível).
    function objetoEditado() {
        var t = achar(painel, function(f) { return f.objectName === "objetoEditado"; });
        return t ? t.text : "";
    }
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
}
