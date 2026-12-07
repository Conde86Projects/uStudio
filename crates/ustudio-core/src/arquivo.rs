//! Gravação de arquivo sem risco de cortar o original.

use std::path::Path;

/// Grava trocando o arquivo de uma vez: escreve um temporário na mesma
/// pasta e renomeia por cima. Queda de energia ou disco cheio no meio
/// deixam o original intacto, nunca cortado.
pub fn gravar_atomico(arquivo: &Path, texto: &str) -> std::io::Result<()> {
    // Link simbólico: grava no alvo, senão o rename troca o link por arquivo.
    let arquivo = std::fs::canonicalize(arquivo).unwrap_or_else(|_| arquivo.to_path_buf());
    let nome = arquivo.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let temporario = arquivo.with_file_name(format!(".{nome}.ustudio-tmp"));
    let resultado = std::fs::write(&temporario, texto)
        .and_then(|()| match std::fs::metadata(&arquivo) {
            // Mantém as permissões do original (ex.: arquivo executável).
            Ok(m) => std::fs::set_permissions(&temporario, m.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|()| std::fs::File::open(&temporario)?.sync_all())
        .and_then(|()| std::fs::rename(&temporario, &arquivo));
    if resultado.is_err() {
        let _ = std::fs::remove_file(&temporario);
    }
    resultado
}

#[cfg(test)]
mod tests {
    use super::gravar_atomico;

    #[test]
    fn gravar_atomico_nao_corta_o_original() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        // root ignora permissão de pasta: é o caso do runner do GitLab,
        // que roda como root no container, então a pasta travada não
        // recusa nada para ele (mesmo idiom de /proc/self de stage.rs).
        let sou_root = std::fs::metadata("/proc/self").map(|m| m.uid() == 0).unwrap_or(false);
        let dir = std::env::temp_dir().join(format!("ustudio-atomico-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("pasta");
        let arq = dir.join("A.qml");
        std::fs::write(&arq, "original\n").expect("original");
        gravar_atomico(&arq, "novo\n").expect("grava");
        assert_eq!(std::fs::read_to_string(&arq).expect("lê"), "novo\n");
        assert_eq!(std::fs::read_dir(&dir).expect("lista").count(), 1, "sem temporário");
        // Pasta sem escrita: o temporário não nasce, o original não muda.
        // Só vale para usuário comum; root escreve nela do mesmo jeito.
        if !sou_root {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).expect("trava");
            assert!(gravar_atomico(&arq, "perdido\n").is_err(), "recusa");
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("solta");
            assert_eq!(std::fs::read_to_string(&arq).expect("relê"), "novo\n", "intacto");
        }
        // Recusa que vale até como root: a "pasta" do arquivo é um arquivo
        // comum, então o temporário não nasce e o original não muda.
        let bloqueio = dir.join("bloqueio");
        std::fs::write(&bloqueio, "x\n").expect("bloqueio");
        let dentro = bloqueio.join("A.qml");
        assert!(gravar_atomico(&dentro, "perdido\n").is_err(), "recusa");
        assert_eq!(std::fs::read_to_string(&bloqueio).expect("relê"), "x\n", "intacto");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Gravar mantém as permissões e escreve no alvo de um link simbólico.
    #[test]
    fn gravar_atomico_mantem_modo_e_link() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ustudio-atomico-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("pasta");
        let real = dir.join("real.qml");
        std::fs::write(&real, "a\n").expect("real");
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o750)).expect("modo");
        let link = dir.join("link.qml");
        std::os::unix::fs::symlink(&real, &link).expect("link");
        gravar_atomico(&link, "b\n").expect("grava");
        assert!(std::fs::symlink_metadata(&link).expect("meta").file_type().is_symlink(), "link intacto");
        assert_eq!(std::fs::read_to_string(&real).expect("lê"), "b\n");
        let modo = std::fs::metadata(&real).expect("meta").permissions().mode() & 0o777;
        assert_eq!(modo, 0o750);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
