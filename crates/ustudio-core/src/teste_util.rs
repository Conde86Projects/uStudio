//! Ajudas só dos testes do núcleo (a mesma do app: programa falso executável).

use std::io::Write;

/// Grava um programa falso executável pelo `sh`, num processo à parte.
///
/// Gravar com `std::fs::write` deixa o arquivo aberto para escrita neste
/// processo; se outra thread de teste abre um programa nesse instante, o
/// filho herda o arquivo aberto e o Linux recusa executá-lo ("Text file
/// busy"). Gravando por outro processo, este nunca segura o arquivo.
pub fn executavel(caminho: &std::path::Path, texto: &str) {
    let mut sh = std::process::Command::new("sh")
        .arg("-c")
        .arg("cat > \"$1\" && chmod 755 \"$1\"")
        .arg("sh")
        .arg(caminho)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("sh");
    sh.stdin.take().expect("stdin").write_all(texto.as_bytes()).expect("grava");
    assert!(sh.wait().expect("espera").success(), "gravar {caminho:?}");
}

/// Serializa os testes que mexem em variáveis de ambiente (`HOME`, `PATH`,
/// `USTUDIO_QEMU`…): o ambiente é global ao processo de teste.
pub static SERIE: std::sync::Mutex<()> = std::sync::Mutex::new(());
