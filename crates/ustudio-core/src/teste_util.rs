//! Ajudas só dos testes do núcleo (a mesma do app: programa falso executável).

use std::io::Write;

/// Grava um programa falso executável pelo `sh`, num processo à parte.
///
/// Gravar com `std::fs::write` deixa o arquivo aberto para escrita neste
/// processo; se outra thread de teste abre um programa nesse instante, o
/// filho herda o arquivo aberto e o Linux recusa executá-lo ("Text file
/// busy"). Gravando por outro processo, este nunca segura o arquivo.
/// Teste que precisa de uma ferramenta do sistema: sem ela, avisa e pula. Com `USTUDIO_EXIGIR_FERRAMENTAS=1`
/// (no CI) a falta vira falha, para um teste verde nunca esconder que não rodou.
pub fn pular_sem(ferramenta: &str) -> bool {
    eprintln!("sem {ferramenta}: teste pulado");
    assert!(
        std::env::var_os("USTUDIO_EXIGIR_FERRAMENTAS").is_none(),
        "sem {ferramenta}, e o ambiente exige as ferramentas"
    );
    true
}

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

/// Desvia a pasta de configuração para o teste e a devolve ao fim, até em pânico.
pub struct PastaDesviada(Option<std::ffi::OsString>);

impl PastaDesviada {
    /// Aponta `USTUDIO_CONFIG_DIR` para `pasta` até este valor sair de escopo. Quem usa segura
    /// antes a `sistema::TRAVA_DE_AMBIENTE`: o ambiente é um só para o processo de teste.
    pub fn para(pasta: &std::path::Path) -> Self {
        let antes = std::env::var_os("USTUDIO_CONFIG_DIR");
        std::env::set_var("USTUDIO_CONFIG_DIR", pasta);
        Self(antes)
    }
}

impl Drop for PastaDesviada {
    fn drop(&mut self) {
        match &self.0 {
            Some(v) => std::env::set_var("USTUDIO_CONFIG_DIR", v),
            None => std::env::remove_var("USTUDIO_CONFIG_DIR"),
        }
    }
}
