//! Acesso ao convidado: a gravação da chave SSH do uStudio, junto com o `sudo` sem senha do
//! usuário `phablet`, dentro da imagem do emulador (a chave em si é de [`crate::chave_ssh`]).
//!
//! A imagem do PDK não tem senha para o `phablet` (o `root` é bloqueado e a
//! conta nasce no boot), não tem `pkcon` e só aceita instalar app com
//! `root`. Sem root no host, o jeito é gravar direto no ext4 da imagem com o
//! `debugfs` (do pacote `e2fsprogs`), com a VM e o disco de diferenças fora de
//! cena. É a imagem de desenvolvimento de quem usa o uStudio, escutando só em
//! `127.0.0.1`.

use super::{imagem::*, registro::*, vm::*};
use std::path::{Path, PathBuf};

/// Dono do `/home/phablet` na imagem (uid e gid do usuário `phablet`).
const PHABLET: u32 = 32011;

/// O que a gravação fez.
#[derive(Debug, PartialEq, Eq)]
pub struct Gravacao {
    /// `false` quando a imagem já estava pronta (nada foi escrito).
    pub alterou: bool,
    /// Frase para a lista de etapas.
    pub detalhe: String,
}

/// Onde a partição do sistema começa, em bytes: a maior partição Linux (`0x83`)
/// da tabela MBR do disco raw.
///
/// # Erros
///
/// Disco ilegível, sem tabela MBR ou sem partição Linux.
pub fn particao_raiz(raw: &Path) -> Result<u64, String> {
    use std::io::Read;
    let mut mbr = [0u8; 512];
    std::fs::File::open(raw)
        .and_then(|mut f| f.read_exact(&mut mbr))
        .map_err(|e| format!("ler {}: {e}", raw.display()))?;
    if mbr[510] != 0x55 || mbr[511] != 0xAA {
        return Err("a imagem não tem tabela de partições MBR".to_string());
    }
    (0..4)
        .map(|i| &mbr[446 + 16 * i..462 + 16 * i])
        .filter(|e| e[4] == 0x83)
        .map(|e| {
            let inicio = u64::from(u32::from_le_bytes([e[8], e[9], e[10], e[11]]));
            let setores = u64::from(u32::from_le_bytes([e[12], e[13], e[14], e[15]]));
            (setores, inicio * 512)
        })
        .max()
        .map(|(_, offset)| offset)
        .ok_or_else(|| "a imagem não tem partição Linux".to_string())
}

/// O `debugfs`, com a mensagem de como instalar quando falta.
fn debugfs() -> Result<PathBuf, String> {
    crate::sistema::achar_debugfs().ok_or_else(|| "sem debugfs: instale o e2fsprogs (sudo apt install e2fsprogs)".to_string())
}

/// Lê um arquivo de dentro da imagem (vazio se ele não existe lá).
///
/// # Erros
///
/// O `debugfs` não rodou ou não conseguiu abrir a imagem. Isso importa: tomar o erro por "arquivo
/// vazio" faria a gravação seguinte apagar as chaves que já estavam na imagem.
fn ler_na_imagem(debugfs: &Path, imagem: &str, caminho: &str) -> Result<String, String> {
    let saida = std::process::Command::new(debugfs)
        .args(["-R", &format!("cat {caminho}"), imagem])
        .output()
        .map_err(|e| format!("debugfs: {e}"))?;
    // Em stderr vem sempre a faixa do programa ("debugfs 1.47.4 (…)"); "não achei o arquivo" é normal.
    let erro = String::from_utf8_lossy(&saida.stderr);
    let problema: Vec<&str> = erro.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("debugfs ") && !l.contains("File not found")).collect();
    if saida.stdout.is_empty() && !problema.is_empty() {
        return Err(format!("não consegui ler {caminho} na imagem: {}", problema.join("; ")));
    }
    Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
}
/// Dispositivos do canal que já têm disco de diferenças ou estão ligados:
/// mexer na imagem por baixo deles estragaria o disco.
fn dispositivos_em_uso(base: &Path, canal: &str) -> Vec<String> {
    listar_em(base)
        .into_iter()
        .filter(|d| d.canal == canal)
        .filter(|d| overlay_de(base, &d.nome).exists() || pid_vivo(base, &d.nome).is_some())
        .map(|d| d.nome)
        .collect()
}

/// Pasta temporária só do dono (modo 0700, dentro da configuração do uStudio): o `/tmp` é de
/// todos, e outro usuário poderia trocar a chave ou o `sudoers` entre a gravação e a leitura.
fn pasta_temporaria() -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let pasta = crate::sistema::pasta_config()?.join("tmp").join(format!("gravar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&pasta).map_err(|e| format!("pasta temporária: {e}"))?;
    Ok(pasta)
}

/// O erro de "imagem em uso" (os nomes dos dispositivos vão na frase; [`nomes_em_uso`] os lê de volta).
fn mensagem_em_uso(canal: &str, nomes: &[String]) -> String {
    format!(
        "a imagem {canal} é usada por {}: restaure de fábrica (ustudio device reset <nome>, apaga os dados da VM) ou apague o dispositivo, e tente de novo",
        nomes.join(", ")
    )
}

/// Os dispositivos citados num erro de [`autorizar_imagem_em`] de imagem em uso (vazio se for outro erro).
#[must_use]
pub fn nomes_em_uso(erro: &str) -> Vec<String> {
    erro.split("é usada por ")
        .nth(1)
        .and_then(|resto| resto.split(':').next())
        .map(|nomes| nomes.split(", ").map(str::to_string).collect())
        .unwrap_or_default()
}

const SUDOERS: &str = "phablet ALL=(ALL) NOPASSWD:ALL\n";

/// Grava a chave pública em `/home/phablet/.ssh/authorized_keys` e o `sudo`
/// sem senha em `/etc/sudoers.d/ustudio`, dentro da imagem do canal. Não
/// repete: se já está tudo lá, não escreve nada.
///
/// # Erros
///
/// Imagem ausente ou que não é raw, sem `debugfs`, dispositivo usando a
/// imagem (o erro diz quais), ou a conferência depois de gravar não bate.
pub fn autorizar_imagem_em(base: &Path, imgs: &Path, canal: &str, publica: &str) -> Result<Gravacao, String> {
    let publica = publica.trim();
    if publica.is_empty() || publica.contains('\n') {
        return Err("chave pública inválida (precisa ser uma linha)".to_string());
    }
    let raw = pasta_canal(imgs, canal).join("base.raw");
    if !raw.is_file() {
        return Err(format!("a imagem {canal} não está baixada como base.raw: baixe com ustudio image pull {canal}"));
    }
    let debugfs = debugfs()?;
    let imagem = format!("{}?offset={}", raw.display(), particao_raiz(&raw)?);
    let chaves = ler_na_imagem(&debugfs, &imagem, "/home/phablet/.ssh/authorized_keys")?;
    let sudo_ok = ler_na_imagem(&debugfs, &imagem, "/etc/sudoers.d/ustudio")? == SUDOERS;
    if sudo_ok && chaves.lines().any(|l| l.trim() == publica) {
        return Ok(Gravacao { alterou: false, detalhe: "a imagem já estava autorizada".to_string() });
    }
    let em_uso = dispositivos_em_uso(base, canal);
    if !em_uso.is_empty() {
        return Err(mensagem_em_uso(canal, &em_uso));
    }
    // Chaves que já estavam lá ficam; a do uStudio entra no fim.
    let mut novas: Vec<&str> = chaves.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if !novas.contains(&publica) {
        novas.push(publica);
    }
    let tmp = pasta_temporaria()?;
    let resultado = gravar(&debugfs, &imagem, &tmp, &novas.join("\n"));
    let _ = std::fs::remove_dir_all(&tmp);
    resultado?;
    let depois = ler_na_imagem(&debugfs, &imagem, "/home/phablet/.ssh/authorized_keys")?;
    if !depois.lines().any(|l| l.trim() == publica) || ler_na_imagem(&debugfs, &imagem, "/etc/sudoers.d/ustudio")? != SUDOERS {
        return Err("gravei na imagem, mas a conferência não achou a chave: a imagem pode estar danificada, baixe de novo".to_string());
    }
    Ok(Gravacao { alterou: true, detalhe: "chave do uStudio e sudo sem senha gravados na imagem".to_string() })
}

/// Roda o roteiro do `debugfs` que escreve os dois arquivos.
fn gravar(debugfs: &Path, imagem: &str, tmp: &Path, chaves: &str) -> Result<(), String> {
    let arq_chaves = tmp.join("authorized_keys");
    let arq_sudo = tmp.join("sudoers");
    let roteiro = tmp.join("roteiro");
    std::fs::write(&arq_chaves, format!("{chaves}\n")).map_err(|e| format!("gravar a chave: {e}"))?;
    std::fs::write(&arq_sudo, SUDOERS).map_err(|e| format!("gravar o sudoers: {e}"))?;
    // `rm` antes do `write` (ele recusa arquivo que existe); erro de `mkdir`/`rm` em pasta ou arquivo que não existe é esperado.
    let texto = format!(
        "mkdir /home/phablet/.ssh\nrm /home/phablet/.ssh/authorized_keys\nwrite {chaves} /home/phablet/.ssh/authorized_keys\n\
         sif /home/phablet/.ssh mode 040700\nsif /home/phablet/.ssh uid {PHABLET}\nsif /home/phablet/.ssh gid {PHABLET}\n\
         sif /home/phablet/.ssh/authorized_keys mode 0100600\nsif /home/phablet/.ssh/authorized_keys uid {PHABLET}\nsif /home/phablet/.ssh/authorized_keys gid {PHABLET}\n\
         rm /etc/sudoers.d/ustudio\nwrite {sudo} /etc/sudoers.d/ustudio\n\
         sif /etc/sudoers.d/ustudio mode 0100440\nsif /etc/sudoers.d/ustudio uid 0\nsif /etc/sudoers.d/ustudio gid 0\n",
        chaves = arq_chaves.display(),
        sudo = arq_sudo.display()
    );
    std::fs::write(&roteiro, texto).map_err(|e| format!("gravar o roteiro: {e}"))?;
    let saida = std::process::Command::new(debugfs)
        .args(["-w", "-f"])
        .arg(&roteiro)
        .arg(imagem)
        .output()
        .map_err(|e| format!("debugfs: {e}"))?;
    if saida.status.success() {
        Ok(())
    } else {
        Err(format!("debugfs falhou: {}", String::from_utf8_lossy(&saida.stderr).trim()))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Disco MBR de 8 MiB com uma partição ext4 (a partir de 1 MiB) que tem
    /// `/home/phablet` e `/etc/sudoers.d`, como a imagem do PDK. Sem
    /// `mke2fs`/`debugfs` no computador, o teste não tem como rodar.
    fn disco_falso(base: &Path) -> Option<PathBuf> {
        for bin in ["mke2fs", "/sbin/mke2fs", "/usr/sbin/mke2fs"] {
            if crate::sistema::tem_bin(bin) && debugfs().is_ok() {
                let arvore = base.join("arvore");
                std::fs::create_dir_all(arvore.join("home/phablet")).ok()?;
                std::fs::create_dir_all(arvore.join("etc/sudoers.d")).ok()?;
                let raw = base.join("images/noble/base.raw");
                std::fs::create_dir_all(raw.parent()?).ok()?;
                let f = std::fs::File::create(&raw).ok()?;
                f.set_len(8 * 1024 * 1024).ok()?;
                let ok = std::process::Command::new(bin)
                    .args(["-q", "-t", "ext4", "-d"])
                    .arg(&arvore)
                    .args(["-E", "offset=1048576"])
                    .arg(&raw)
                    .arg("7168k")
                    .status()
                    .ok()?
                    .success();
                if !ok {
                    return None;
                }
                let mut mbr = vec![0u8; 512];
                mbr[446 + 4] = 0x83;
                mbr[446 + 8..446 + 12].copy_from_slice(&2048u32.to_le_bytes());
                mbr[446 + 12..446 + 16].copy_from_slice(&14336u32.to_le_bytes());
                mbr[510] = 0x55;
                mbr[511] = 0xAA;
                use std::io::{Seek, Write};
                let mut f = std::fs::OpenOptions::new().write(true).open(&raw).ok()?;
                f.seek(std::io::SeekFrom::Start(0)).ok()?;
                f.write_all(&mbr).ok()?;
                return Some(raw);
            }
        }
        None
    }

    fn lido(raw: &Path, caminho: &str) -> String {
        let imagem = format!("{}?offset={}", raw.display(), particao_raiz(raw).expect("partição"));
        ler_na_imagem(&debugfs().expect("debugfs"), &imagem, caminho).expect("lê")
    }

    /// Grava a chave e o sudo, não repete, preserva chave que já havia e
    /// recusa mexer numa imagem que um dispositivo está usando.
    #[test]
    fn autoriza_a_imagem_sem_repetir_e_sem_estragar_disco_em_uso() {
        // Os temporários vão para a configuração do uStudio: desvia para não sujar a do usuário.
        let _trava = crate::sistema::TRAVA_DE_AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let config = std::env::temp_dir().join(format!("ustudio-acesso-cfg-{}", std::process::id()));
        let _volta = crate::teste_util::PastaDesviada::para(&config);
        let base = std::env::temp_dir().join(format!("ustudio-acesso-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let Some(raw) = disco_falso(&base) else {
            crate::teste_util::pular_sem("mke2fs/debugfs");
            let _ = std::fs::remove_dir_all(&base);
            return;
        };
        let imgs = base.join("images");
        let chave = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAItestekey ustudio";
        let g = autorizar_imagem_em(&base, &imgs, "noble", chave).expect("grava");
        assert!(g.alterou, "{g:?}");
        assert!(lido(&raw, "/home/phablet/.ssh/authorized_keys").lines().any(|l| l == chave));
        assert_eq!(lido(&raw, "/etc/sudoers.d/ustudio"), SUDOERS);

        // Repetir não escreve de novo.
        let g = autorizar_imagem_em(&base, &imgs, "noble", chave).expect("de novo");
        assert!(!g.alterou, "{g:?}");

        // Uma segunda chave entra sem apagar a primeira.
        let outra = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIoutra eu@pc";
        assert!(autorizar_imagem_em(&base, &imgs, "noble", outra).expect("outra").alterou);
        let chaves = lido(&raw, "/home/phablet/.ssh/authorized_keys");
        assert!(chaves.lines().any(|l| l == chave) && chaves.lines().any(|l| l == outra), "{chaves}");

        // Dispositivo com disco de diferenças: recusa e diz quais.
        criar_em(&base, "vm1", "fp5", "noble", 2048, 2).expect("cria");
        std::fs::write(overlay_de(&base, "vm1"), b"x").expect("overlay");
        let e = autorizar_imagem_em(&base, &imgs, "noble", "ssh-ed25519 AAAAnova nova@pc").expect_err("em uso");
        assert!(e.contains("vm1") && e.contains("device reset"), "{e}");

        // Chave inválida e imagem ausente.
        assert!(autorizar_imagem_em(&base, &imgs, "noble", "duas\nlinhas").is_err());
        assert!(autorizar_imagem_em(&base, &imgs, "focal", chave).expect_err("sem imagem").contains("não está baixada"));
        // Os arquivos temporários não ficam para trás.
        let sobras = std::fs::read_dir(config.join("tmp")).map(|d| d.count()).unwrap_or(0);
        assert_eq!(sobras, 0, "a pasta temporária é apagada ao fim");
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&config);
    }

    /// Os temporários da gravação ficam numa pasta só do dono dentro da configuração do uStudio,
    /// nunca no `/tmp` de todos (outro usuário poderia trocar a chave ou o `sudoers`).
    #[test]
    fn temporarios_ficam_numa_pasta_so_do_dono() {
        use std::os::unix::fs::PermissionsExt;
        let _trava = crate::sistema::TRAVA_DE_AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let config = std::env::temp_dir().join(format!("ustudio-tmp-cfg-{}", std::process::id()));
        let _volta = crate::teste_util::PastaDesviada::para(&config);
        let pasta = pasta_temporaria().expect("cria");
        assert!(pasta.starts_with(&config), "{}", pasta.display());
        assert_eq!(std::fs::metadata(&pasta).expect("existe").permissions().mode() & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(&config);
    }

    /// O erro de imagem em uso e a leitura dos nomes saem do mesmo código: mudar a frase não
    /// pode fazer a correção "ustudio device reset <nome>" sumir.
    #[test]
    fn nomes_em_uso_voltam_da_mensagem() {
        let msg = mensagem_em_uso("noble", &["vm1".to_string(), "vm2".to_string()]);
        assert_eq!(nomes_em_uso(&msg), ["vm1", "vm2"]);
        assert!(nomes_em_uso("sem debugfs: instale o e2fsprogs").is_empty());
    }

    /// Falha do `debugfs` (imagem ilegível) é erro; "arquivo não existe" é só vazio. Tomar uma
    /// pela outra faria a gravação seguinte regravar `authorized_keys` só com a chave do uStudio.
    #[test]
    fn imagem_ilegivel_nao_vira_arquivo_vazio() {
        let Ok(debugfs) = debugfs() else {
            crate::teste_util::pular_sem("debugfs");
            return;
        };
        let lixo = std::env::temp_dir().join(format!("ustudio-lixo-{}.raw", std::process::id()));
        std::fs::write(&lixo, vec![0u8; 8192]).expect("lixo");
        let imagem = format!("{}?offset=0", lixo.display());
        let e = ler_na_imagem(&debugfs, &imagem, "/home/phablet/.ssh/authorized_keys").expect_err("não é um ext4");
        assert!(e.contains("não consegui ler"), "{e}");
        let _ = std::fs::remove_file(&lixo);
    }

    /// A tabela de partições escolhe a maior partição Linux e recusa o que não é MBR.
    #[test]
    fn particao_raiz_escolhe_a_maior_linux() {
        let base = std::env::temp_dir().join(format!("ustudio-mbr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let mut mbr = vec![0u8; 512];
        for (i, (tipo, inicio, setores)) in [(0xef_u8, 1953_u32, 388_673_u32), (0x83, 390_626, 585_937), (0x83, 976_563, 47_851_562)].iter().enumerate() {
            let e = 446 + 16 * i;
            mbr[e + 4] = *tipo;
            mbr[e + 8..e + 12].copy_from_slice(&inicio.to_le_bytes());
            mbr[e + 12..e + 16].copy_from_slice(&setores.to_le_bytes());
        }
        mbr[510] = 0x55;
        mbr[511] = 0xAA;
        let disco = base.join("disco.raw");
        std::fs::write(&disco, &mbr).expect("disco");
        // A mesma tabela da imagem real do PDK: a rootfs começa no setor 976563.
        assert_eq!(particao_raiz(&disco), Ok(500_000_256));
        mbr[510] = 0;
        std::fs::write(&disco, &mbr).expect("sem assinatura");
        assert!(particao_raiz(&disco).expect_err("sem MBR").contains("MBR"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
