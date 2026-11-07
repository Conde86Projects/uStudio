import QtQuick 2.15
import "../../qml" as Designer

// Cena da Busca (T38): Busca real, pontes falsas. Prova que escolher um
// resultado abre a página, seleciona o objeto e avisa quem chamou (para o
// Início sair da frente), e que o erro da ponte não avisa nem fecha.
Item {
    id: raiz
    width: 640
    height: 480
    property bool avisado: false
    QtObject {
        id: ponteFalsa
        property var chamadas: []
        function abrir_pagina(p) {
            var l = chamadas.slice();
            l.push("abrir:" + p);
            chamadas = l;
            if (p === "Quebrada") return "erro: página sumiu";
            return "ok";
        }
        function busca(q) {
            if (q === "email") return "LoginPage|emailField|E-mail|id\n";
            return "";
        }
    }
    QtObject {
        id: camadaFalsa
        property string pendente: ""
        property string mensagem: ""
    }
    QtObject {
        id: listaFalsa
        property string atual: ""
    }
    Designer.Busca {
        id: busca
        anchors.fill: parent
        ponte: ponteFalsa
        camada: camadaFalsa
        lista: listaFalsa
        onEscolhido: raiz.avisado = true
    }
    // Escolher da T1: abre a página, marca a atual, pendura a seleção,
    // fecha o diálogo e avisa (o Início sai da frente).
    function escolherDaT1() {
        busca.abrir();
        var r = busca.resultados("email");
        busca.escolher(r[0].pagina, r[0].chave);
        return raiz.avisado + "|" + listaFalsa.atual + "|" + camadaFalsa.pendente
            + "|" + busca.visible;
    }
    // Erro da ponte: mostra a mensagem, sem avisar e sem fechar.
    function escolherErro() {
        raiz.avisado = false;
        busca.abrir();
        busca.escolher("Quebrada", "x");
        return raiz.avisado + "|" + busca.visible + "|" + camadaFalsa.mensagem;
    }
}
