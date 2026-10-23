import QtQuick 2.15

// Modo Teste (T41): roda o app de verdade (QML real, sem VM), começando
// na inicial. Sem SelectionLayer: o clique usa o app, não edita.
// Entrar recarrega da versão atual (foto do disco, sem salvar nada).
Item {
    id: teste

    property var ponte: null

    Loader {
        id: carrega
        anchors.fill: parent
    }

    function entrar() {
        if (!ponte) return "";
        var url = ponte.teste_fonte();
        if (url.indexOf("erro: ") === 0) return url;
        carrega.source = "";
        carrega.source = url;
        print("TESTE: entrou " + url);
        return "ok";
    }
}
