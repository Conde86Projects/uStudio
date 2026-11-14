import QtQuick 2.15
import "../../qml" as Designer

// Cena da M7.1: Ambiente real, ponte e camada falsas. Prova que a tela lista
// os itens com ✔/⚠/✖, que "Verificar de novo" recoleta e que o erro e o
// "Continuar mesmo assim" se comportam.
Item {
    id: raiz
    width: 640
    height: 560

    QtObject {
        id: ambFalsa
        property int chamadas: 0
        property bool falhar: false
        property bool vazio: false
        // Projetos abertos (M24.2): sem sessão na cena, vazio.
        function telemetria_projetos() { return ""; }
        function verificar_pedir() {
            chamadas = chamadas + 1;
            return "ok";
        }
        function verificar_resultado() {
            if (vazio) return "";
            if (falhar) return "erro: falha";
            return "rust|Rust estável|ok|rustc 1.82.0|\n"
                + "git|git|aviso|não encontrado|sudo apt install git\n"
                + "kvm|/dev/kvm acessível|critico|sem leitura/escrita|sudo usermod -aG kvm $USER";
        }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
    }
    Designer.Ambiente {
        id: amb
        anchors.fill: parent
        ponte: ambFalsa
        camada: camadaFalsa
    }
    function abrirAmb() {
        amb.abrir();
        return amb.visible + "|" + amb.linhas.length + "|" + amb.resumo;
    }
    function resumoAposReverificar() {
        amb.atualizar();
        return ambFalsa.chamadas + "|" + amb.linhas.length + "|" + amb.resumo;
    }
    function abrirErro() {
        ambFalsa.falhar = true;
        amb.abrir();
        ambFalsa.falhar = false;
        return amb.erro + "|" + amb.linhas.length;
    }
    function abrirVazio() {
        ambFalsa.vazio = true;
        amb.abrir();
        ambFalsa.vazio = false;
        return amb.visible + "|" + amb.linhas.length + "|" + amb.resumo;
    }
    function mensagemAposContinuar() {
        amb.abrir();
        amb.continuar();
        return amb.visible + "|" + camadaFalsa.mensagem;
    }
}
