//! `ustudio check` precisa falhar (código 1) quando há aviso, para servir em CI.

use std::process::Command;

fn check(pasta: &std::path::Path) -> (Option<i32>, String) {
    let saida = Command::new(env!("CARGO_BIN_EXE_ustudio")).env_remove("LC_ALL").env_remove("LC_MESSAGES").env("LANG", "pt_BR.UTF-8")
        .arg("check")
        .arg(pasta)
        .output()
        .expect("roda o ustudio");
    (saida.status.code(), String::from_utf8_lossy(&saida.stdout).to_string())
}

#[test]
fn check_sai_com_1_quando_ha_aviso_e_0_quando_ok() {
    let vazia = std::env::temp_dir().join(format!("ustudio-cli-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&vazia);
    std::fs::create_dir_all(&vazia).expect("pasta");
    let (codigo, saida) = check(&vazia);
    assert_eq!(codigo, Some(1), "{saida}");
    assert!(saida.contains("loja-manifest"), "{saida}");
    let _ = std::fs::remove_dir_all(&vazia);

    let amostra = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample");
    let (codigo, saida) = check(&amostra);
    assert_eq!(codigo, Some(0), "{saida}");
}

/// `edit` grava pelo arquivo temporário: sem resíduo e com o patch aplicado.
#[test]
fn edit_grava_sem_deixar_temporario() {
    let dir = std::env::temp_dir().join(format!("ustudio-cli-edit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("pasta");
    let arq = dir.join("A.qml");
    std::fs::write(&arq, "import QtQuick 2.15\n\nItem {\n    id: a\n    width: 10\n}\n").expect("qml");
    let saida = Command::new(env!("CARGO_BIN_EXE_ustudio")).env_remove("LC_ALL").env_remove("LC_MESSAGES").env("LANG", "pt_BR.UTF-8")
        .args(["edit"])
        .arg(&arq)
        .args(["set-prop", "a", "width", "20"])
        .output()
        .expect("roda");
    assert!(saida.status.success(), "{}", String::from_utf8_lossy(&saida.stderr));
    assert!(std::fs::read_to_string(&arq).expect("lê").contains("width: 20"));
    assert_eq!(std::fs::read_dir(&dir).expect("lista").count(), 1, "sem temporário");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A CLI instalada acha o catálogo fora da pasta do código (`USTUDIO_CATALOGO`
/// ou `share/ustudio/catalog`): `insert` roda de qualquer pasta.
#[test]
fn insert_acha_o_catalogo_fora_do_cwd() {
    let dir = std::env::temp_dir().join(format!("ustudio-cli-insert-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("pasta");
    let arq = dir.join("A.qml");
    std::fs::write(&arq, "import QtQuick 2.15\n\nItem {\n    id: a\n}\n").expect("qml");
    let catalogo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
    let saida = Command::new(env!("CARGO_BIN_EXE_ustudio")).env_remove("LC_ALL").env_remove("LC_MESSAGES").env("LANG", "pt_BR.UTF-8")
        .current_dir(&dir)
        .env("USTUDIO_CATALOGO", &catalogo)
        .args(["edit", "A.qml", "insert", "a", "--component", "Button", "--index", "0"])
        .output()
        .expect("roda");
    assert!(saida.status.success(), "{}", String::from_utf8_lossy(&saida.stderr));
    assert!(std::fs::read_to_string(&arq).expect("lê").contains("Button"));
    let _ = std::fs::remove_dir_all(&dir);
}
