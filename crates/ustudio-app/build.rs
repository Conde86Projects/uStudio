use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("com.ustudio.app")
            .qml_file("qml/main.qml")
            .qml_file("qml/Paginas.qml")
            .qml_file("qml/SelectionLayer.qml")
            .qml_file("qml/Arvore.qml")
            .qml_file("qml/Paleta.qml")
            .qml_file("qml/Propriedades.qml")
            .qml_file("qml/Funcoes.qml")
            .qml_file("qml/Codigo.qml")
            .qml_file("qml/Busca.qml")
            .qml_file("qml/Tema.qml")
            .qml_file("qml/Padroes.qml")
            .qml_file("qml/ModoTeste.qml")
            .qml_file("qml/Storyboard.qml")
            .qml_file("qml/NovoProjeto.qml")
            .qml_file("qml/Dispositivos.qml")
            .qml_file("qml/Emulador.qml")
            .qml_file("qml/Console.qml")
            .qml_file("qml/Configuracoes.qml")
            .qml_file("qml/Ambiente.qml")
            .qml_file("qml/Inicio.qml")
            .qml_file("qml/Secao.qml")
            .qml_file("qml/BotaoPlano.qml"),
    )
    .files([
        "src/bridge.rs",
        "src/ponte_disp.rs",
        "src/ponte_cons.rs",
        "src/ponte_conf.rs",
        "src/ponte_amb.rs",
        "src/ponte_inicio.rs",
    ])
    .build();
}
