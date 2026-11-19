//! Gerente de dispositivos: o código vive em `ustudio_core::dispositivos` (a
//! CLI `ustudio device` usa o mesmo). Aqui ficam só as peças que dependem da
//! `Configuracao` do app e da pasta do staging.

use std::path::Path;

pub use ustudio_core::dispositivos::*;

/// A pasta das imagens que as Configurações do app escolheram (`""` = a padrão do registro).
pub fn imagens_da_config(base: &Path) -> std::path::PathBuf {
    dir_imagens(base, &crate::configuracao::carregar().unwrap_or_default().pasta_imagens)
}

/// Liga a sonda de telemetria medindo também a pasta do staging do app.
pub fn sonda_iniciar(intervalo_ms: u64) -> std::io::Result<()> {
    ustudio_core::dispositivos::sonda_iniciar(intervalo_ms, crate::stage::destino())
}

/// Monta as opções da config + texto da forma (`Err` em português).
pub fn opcoes_vm(
    base: &Path,
    cfg: &crate::configuracao::Configuracao,
    ram_txt: &str,
    cpus_txt: &str,
) -> Result<OpcoesVm, String> {
    let (ram_mb, cpus) = crate::configuracao::ram_cpus(cfg, ram_txt, cpus_txt)?;
    Ok(OpcoesVm {
        ram_mb,
        cpus,
        gpu: cfg.gpu.clone(),
        dir: dir_imagens(base, &cfg.pasta_imagens),
    })
}

/// Monta as opções do ligar (infalível: GPU e pasta vêm validadas da config).
pub fn opcoes_ligar(base: &Path, cfg: &crate::configuracao::Configuracao) -> OpcoesVm {
    OpcoesVm {
        ram_mb: cfg.ram_padrao,
        cpus: cfg.cpus_padrao,
        gpu: cfg.gpu.clone(),
        dir: dir_imagens(base, &cfg.pasta_imagens),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// M6.3: montagem única das opções (a config do app vira as opções da VM).
    #[test]
    fn opcoes_vm_monta_tudo() {
        let base = std::env::temp_dir().join(format!("ustudio-m63-opcoes-{}", std::process::id()));
        let cfg = crate::configuracao::Configuracao::default();
        let op = opcoes_vm(&base, &cfg, "", "").expect("padrões");
        assert_eq!((op.ram_mb, op.cpus), (3072, 4));
        assert_eq!(op.gpu, "virgl");
        assert_eq!(op.dir, base.join("images"));
        let op = opcoes_vm(&base, &cfg, "2048", "2").expect("forma");
        assert_eq!((op.ram_mb, op.cpus), (2048, 2));
        opcoes_vm(&base, &cfg, "512", "2").expect_err("ram curta");
        let mut cfg2 = crate::configuracao::Configuracao::default();
        crate::configuracao::definir(&mut cfg2, "gpu", "software").expect("gpu");
        let liga = opcoes_ligar(&base, &cfg2);
        assert_eq!(liga.gpu, "software");
        assert_eq!(liga.dir, base.join("images"));
    }
}
