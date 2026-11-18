//! A chave SSH do próprio uStudio (`~/.config/ustudio/ssh/id_ed25519`): criada uma vez, usada
//! por `ssh -i` para falar com o emulador e gravada na imagem pelo assistente. Fica à parte do
//! gerente de dispositivos: o cliente SSH só precisa saber onde a chave está.

use std::path::PathBuf;

/// Pasta da chave (`<config do uStudio>/ssh`).
pub fn pasta_ssh() -> Result<PathBuf, String> {
    Ok(crate::sistema::pasta_config()?.join("ssh"))
}

/// A chave privada do uStudio, se já existe (o `ssh` a usa com `-i`).
pub fn chave_privada() -> Option<PathBuf> {
    let chave = pasta_ssh().ok()?.join("id_ed25519");
    chave.is_file().then_some(chave)
}

/// Cria a chave do uStudio se faltar e devolve a parte pública (uma linha).
///
/// # Erros
///
/// Sem `ssh-keygen` ou pasta impossível.
pub fn garantir_chave() -> Result<String, String> {
    use std::os::unix::fs::DirBuilderExt;
    let pasta = pasta_ssh()?;
    let privada = pasta.join("id_ed25519");
    let publica = pasta.join("id_ed25519.pub");
    // Só a parte pública sumiu: ela se refaz da privada. Gerar outra par tornaria inúteis
    // todas as imagens já autorizadas com a chave de antes.
    if privada.is_file() && !publica.is_file() {
        let saida = std::process::Command::new("ssh-keygen")
            .arg("-y")
            .arg("-f")
            .arg(&privada)
            .output()
            .map_err(|e| format!("sem ssh-keygen ({e}): instale o openssh-client"))?;
        if !saida.status.success() {
            return Err(format!("ssh-keygen falhou: {}", String::from_utf8_lossy(&saida.stderr).trim()));
        }
        std::fs::write(&publica, &saida.stdout).map_err(|e| format!("gravar a chave pública: {e}"))?;
    }
    if !privada.is_file() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&pasta)
            .map_err(|e| format!("criar {}: {e}", pasta.display()))?;
        let _ = std::fs::remove_file(&publica);
        let saida = std::process::Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "ustudio", "-f"])
            .arg(&privada)
            .output()
            .map_err(|e| format!("sem ssh-keygen ({e}): instale o openssh-client"))?;
        if !saida.status.success() {
            return Err(format!("ssh-keygen falhou: {}", String::from_utf8_lossy(&saida.stderr).trim()));
        }
    }
    let texto = std::fs::read_to_string(&publica).map_err(|e| format!("ler a chave pública: {e}"))?;
    Ok(texto.trim().to_string())
}


#[cfg(test)]
mod testes {
    use super::*;

    /// A chave do uStudio nasce uma vez; sumir só a parte pública não a troca (senão as imagens
    /// já autorizadas passariam a recusar a chave); sumir a privada gera outra.
    #[test]
    fn garantir_chave_nao_troca_a_chave_por_perder_a_publica() {
        if !crate::sistema::tem_bin("ssh-keygen") {
            eprintln!("sem ssh-keygen: teste pulado");
            return;
        }
        let _trava = crate::sistema::TRAVA_DE_AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("ustudio-chave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _volta = crate::teste_util::PastaDesviada::para(&dir);

        let primeira = garantir_chave().expect("cria");
        assert!(primeira.starts_with("ssh-ed25519 "), "{primeira}");
        assert_eq!(garantir_chave().expect("de novo"), primeira, "não troca a chave que já existe");
        assert!(chave_privada().is_some());

        std::fs::remove_file(dir.join("ssh/id_ed25519.pub")).expect("some a pública");
        assert_eq!(garantir_chave().expect("recupera"), primeira, "a pública se refaz da privada");

        std::fs::remove_file(dir.join("ssh/id_ed25519")).expect("some a privada");
        let outra = garantir_chave().expect("gera outra");
        assert_ne!(outra, primeira, "sem a privada não há o que recuperar");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
