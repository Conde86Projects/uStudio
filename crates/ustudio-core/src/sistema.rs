//! Base do computador: o que vários módulos precisam saber do ambiente (a casa do usuário, a
//! pasta de configuração do uStudio, se um programa existe, onde está o `debugfs`). Fica à parte
//! do registro de processos e do gerente de dispositivos, que só são clientes disto.

use std::path::{Path, PathBuf};

/// A pasta do usuário (`HOME`).
///
/// # Erros
///
/// Sem `HOME`.
pub fn casa() -> Result<PathBuf, String> {
    std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| "sem pasta HOME".to_string())
}

/// Expande `~` e `~/…` pela casa do usuário; vazio também é a casa. O resto fica como está.
///
/// # Erros
///
/// Precisa da casa e não há `HOME`.
pub fn expandir_til(caminho: &str) -> Result<PathBuf, String> {
    let caminho = caminho.trim();
    if caminho.is_empty() || caminho == "~" {
        return casa();
    }
    match caminho.strip_prefix("~/") {
        Some(resto) => Ok(casa()?.join(resto)),
        None => Ok(PathBuf::from(caminho)),
    }
}

/// Pasta de configuração do uStudio (`~/.config/ustudio`; `USTUDIO_CONFIG_DIR` a desvia).
///
/// # Erros
///
/// Sem `USTUDIO_CONFIG_DIR` nem `HOME`.
pub fn pasta_config() -> Result<PathBuf, String> {
    match std::env::var_os("USTUDIO_CONFIG_DIR") {
        Some(pasta) => Ok(PathBuf::from(pasta)),
        None => Ok(casa()?.join(".config").join("ustudio")),
    }
}

/// O programa existe (caminho direto ou no `PATH`)?
#[must_use]
pub fn tem_bin(bin: &str) -> bool {
    if bin.contains('/') {
        return Path::new(bin).is_file();
    }
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

/// O `debugfs`: mora em `/usr/sbin`, que o `PATH` de usuário nem sempre tem.
#[must_use]
pub fn achar_debugfs() -> Option<PathBuf> {
    ["debugfs", "/usr/sbin/debugfs", "/sbin/debugfs"].into_iter().find(|c| tem_bin(c)).map(PathBuf::from)
}

/// Trava dos testes que mudam variáveis de ambiente (`HOME`, `PATH`, `USTUDIO_CONFIG_DIR`,
/// `USTUDIO_QEMU`): o ambiente é um só para o processo de teste. Fica aqui, fora de
/// `#[cfg(test)]`, porque os testes do app (outro crate) a usam.
#[doc(hidden)]
pub static TRAVA_DE_AMBIENTE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod testes {
    use super::*;

    /// `~`, `~/x` e vazio vão para a casa; caminho comum não muda; sem `HOME` o `~` recusa.
    #[test]
    fn til_vira_a_casa_e_o_resto_fica() {
        let _trava = crate::sistema::TRAVA_DE_AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let antes = std::env::var_os("HOME");
        std::env::set_var("HOME", "/casa/de/teste");
        assert_eq!(expandir_til("~"), Ok(PathBuf::from("/casa/de/teste")));
        assert_eq!(expandir_til(""), Ok(PathBuf::from("/casa/de/teste")));
        assert_eq!(expandir_til("  ~/uStudio/ "), Ok(PathBuf::from("/casa/de/teste/uStudio")));
        assert_eq!(expandir_til("/mnt/ssd/x"), Ok(PathBuf::from("/mnt/ssd/x")));
        assert_eq!(expandir_til("relativo/x"), Ok(PathBuf::from("relativo/x")));
        std::env::remove_var("HOME");
        assert!(expandir_til("~/x").is_err(), "sem HOME o ~ não vira pasta literal");
        assert_eq!(expandir_til("/abs"), Ok(PathBuf::from("/abs")), "caminho sem ~ não precisa de HOME");
        match antes {
            Some(v) => std::env::set_var("HOME", v),
            None => std::env::remove_var("HOME"),
        }
    }

    /// `USTUDIO_CONFIG_DIR` desvia a pasta de configuração.
    #[test]
    fn config_pode_ser_desviada() {
        let _trava = crate::sistema::TRAVA_DE_AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let antes = std::env::var_os("USTUDIO_CONFIG_DIR");
        std::env::set_var("USTUDIO_CONFIG_DIR", "/tmp/cfg-teste");
        assert_eq!(pasta_config(), Ok(PathBuf::from("/tmp/cfg-teste")));
        std::env::remove_var("USTUDIO_CONFIG_DIR");
        assert!(pasta_config().is_ok_and(|p| p.ends_with(".config/ustudio")));
        if let Some(v) = antes {
            std::env::set_var("USTUDIO_CONFIG_DIR", v);
        }
    }

    #[test]
    fn programa_pelo_caminho_ou_pelo_path() {
        assert!(tem_bin("sh"));
        assert!(tem_bin("/bin/sh"));
        assert!(!tem_bin("programa-que-nao-existe-xyz"));
        assert!(!tem_bin("/nao/existe/xyz"));
    }
}
