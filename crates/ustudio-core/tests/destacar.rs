//! Piloto live-preview: ciclo de vida dos registros de detach e o skip do
//! `cor-fixa` para slots destacados (ver `docs/designs/live-canvas-preview.md`).

use std::path::PathBuf;
use ustudio_core::destacar;
use ustudio_core::qml_source;

/// Pasta temporária exclusiva deste teste (apagada no fim).
fn pasta_teste(nome: &str) -> PathBuf {
    let pasta =
        std::env::temp_dir().join(format!("ustudio-destacar-{}-{nome}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    std::fs::create_dir_all(&pasta).expect("pasta temporária");
    pasta
}

fn registro() -> destacar::Registro {
    destacar::Registro {
        arquivo: "Amostra.qml".to_string(),
        chave: "us:Amostra.qml#0".to_string(),
        propriedade: "color".to_string(),
        ligacao: "theme-default".to_string(),
        literal: "\"#FFFFFF\"".to_string(),
    }
}

/// Escrita, releitura e remoção voltam o que foi gravado.
#[test]
fn ida_e_volta_do_sidecar() {
    let raiz = pasta_teste("ida-e-volta");
    let antes = destacar::ler(&raiz);
    assert!(antes.is_empty(), "sidecar ausente lê vazio");

    destacar::definir(&raiz, registro()).expect("grava");
    let lidos = destacar::ler(&raiz);
    assert_eq!(lidos, vec![registro()]);

    assert!(destacar::reverter(&raiz, "Amostra.qml", "us:Amostra.qml#0", "color").expect("remove"));
    assert!(destacar::ler(&raiz).is_empty(), "removeu");
    assert!(
        !destacar::reverter(&raiz, "Amostra.qml", "us:Amostra.qml#0", "color").expect("repete"),
        "segunda remoção é no-op"
    );
    let _ = std::fs::remove_dir_all(&raiz);
}

/// Sidecar corrompido ou de outra versão lê vazio em vez de quebrar.
#[test]
fn sidecar_invalido_le_vazio() {
    let raiz = pasta_teste("invalido");
    std::fs::write(destacar::caminho(&raiz), "nem json").expect("escreve lixo");
    assert!(destacar::ler(&raiz).is_empty(), "lixo lê vazio");
    std::fs::write(
        destacar::caminho(&raiz),
        r#"{"version": 999, "records": []}"#,
    )
    .expect("escreve versão futura");
    assert!(destacar::ler(&raiz).is_empty(), "versão futura lê vazio");
    let _ = std::fs::remove_dir_all(&raiz);
}

/// `cor-fixa` some só no slot destacado; o resto dos avisos continua igual.
#[test]
fn verificador_pula_slot_destacado() {
    let texto = "import QtQuick 2.15\nItem {\n color: \"#0e8420\"\n width: 120\n}\n";
    let doc = qml_source::parse(std::path::Path::new("Amostra.qml"), texto).expect("parseia");
    let sem = qml_source::verificar(&doc);
    assert!(
        sem.iter().any(|a| a.regra == "cor-fixa"),
        "sem registro o hex conhecido é flagrado"
    );
    let com = qml_source::verificar_com_destaques(&doc, &[registro()]);
    assert!(
        !com.iter().any(|a| a.regra == "cor-fixa"),
        "com registro o hex é pulado"
    );
    assert_eq!(
        com.len() + 1,
        sem.len(),
        "só o cor-fixa some; o resto continua"
    );
}
