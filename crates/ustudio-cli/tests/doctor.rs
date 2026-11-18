//! `ustudio doctor` de ponta a ponta: roda o binário de verdade. O resultado
//! depende do computador (KVM, QEMU…), então só trava o formato e o código.

use std::process::Command;

#[test]
fn doctor_lista_os_itens_e_o_codigo_acompanha_o_pior_estado() {
    let saida = Command::new(env!("CARGO_BIN_EXE_ustudio")).env_remove("LC_ALL").env_remove("LC_MESSAGES").env("LANG", "pt_BR.UTF-8").arg("doctor").output().expect("roda");
    let texto = String::from_utf8_lossy(&saida.stdout);
    let linhas: Vec<&str> = texto.lines().collect();
    assert!(linhas.iter().any(|l| l.starts_with("✔ ") || l.starts_with("⚠ ") || l.starts_with("✖ ")), "{texto}");
    assert!(linhas.iter().any(|l| l.contains("QEMU")), "o QEMU é conferido: {texto}");
    let critico = linhas.iter().any(|l| l.starts_with("✖ "));
    assert_eq!(saida.status.code(), Some(i32::from(critico)), "código 1 só com ✖: {texto}");
}
