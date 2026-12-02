//! O ciclo de vida da VM: a linha do QEMU, o disco de diferenças, achar e matar o processo, o estado e
//! ligar, parar, restaurar de fábrica e apagar; também recursos e a janela do VNC.

use crate::perfis::perfil;
use std::path::{Path, PathBuf};
use super::imagem::*;
use super::qmp::*;
use super::registro::*;

/// Estado do ciclo de vida (fluxo 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    /// Criado no registro, sem imagem.
    SemImagem,
    /// Imagem + overlay prontos, nunca ligado ou restaurado de fábrica.
    Criado,
    /// Processo subiu, QMP/SSH ainda não responde.
    Ligando,
    /// QMP responde, pronto para instalar/abrir.
    Pronto,
    /// Instalando ou abrindo app.
    Ocupado,
    /// `system_powerdown` enviado, esperando o QEMU sair.
    Desligando,
    /// Processo morto, overlay intacto.
    Desligado,
    /// Falha (timeout ou QEMU saiu): limpar volta a `Desligado`.
    Erro,
}

/// Nome estável do estado (ponte e QML).
#[must_use]
pub const fn estado_nome(estado: Estado) -> &'static str {
    match estado {
        Estado::SemImagem => "SemImagem",
        Estado::Criado => "Criado",
        Estado::Ligando => "Ligando",
        Estado::Pronto => "Pronto",
        Estado::Ocupado => "Ocupado",
        Estado::Desligando => "Desligando",
        Estado::Desligado => "Desligado",
        Estado::Erro => "Erro",
    }
}

/// Apaga o dispositivo (só parado: recusa com o processo vivo).
///
/// # Erros
///
/// Fora do registro, ligado, ou falha de disco.
pub fn apagar_em(base: &Path, nome: &str) -> Result<(), String> {
    exigir_em(base, nome)?;
    if pid_vivo(base, nome).is_some() {
        return Err(format!("pare o {nome} antes de apagar"));
    }
    // Higiene M10.2: a pasta some, então o socket não tem mais dono —
    // sem isso, a queda da VM deixava `ustudio-*.qmp` órfão no runtime.
    let _ = std::fs::remove_file(sock_qmp(nome));
    std::fs::remove_dir_all(pasta_disp(base, nome)).map_err(|e| format!("apagar {nome}: {e}"))
}

/// Restaura de fábrica (só parado: apaga o overlay, volta a `Criado`).
///
/// # Erros
///
/// Fora do registro, ligado, ou falha de disco.
pub fn fabrica_em(base: &Path, nome: &str) -> Result<(), String> {
    exigir_em(base, nome)?;
    if pid_vivo(base, nome).is_some() {
        return Err(format!("pare o {nome} antes de restaurar"));
    }
    let overlay = overlay_de(base, nome);
    if overlay.exists() {
        std::fs::remove_file(&overlay).map_err(|e| format!("apagar overlay: {e}"))?;
    }
    Ok(())
}

/// VGA pela GPU da config (`virgl` = GL do host, `software` = llvmpipe).
/// Total por construção: o `ligar_em` recusa GPU desconhecida antes de
/// chegar aqui, então o `else` nunca recebe valor inválido por esse caminho.
pub(super) fn vga_para(gpu: &str, tela: Option<(u32, u32)>) -> String {
    let base = if gpu == "software" {
        "virtio-vga"
    } else {
        "virtio-vga-gl"
    };
    match tela {
        Some((larg, alt)) => format!("{base},xres={larg},yres={alt}"),
        None => base.to_string(),
    }
}

/// Linha do QEMU (`doc/emulador.md` §2), função pura: resolução só quando o
/// perfil a confirma; sem ela, o QEMU escolhe.
#[must_use]
pub fn args_qemu(disp: &Dispositivo, overlay: &Path, sock: &Path, gpu: &str) -> Vec<String> {
    let mut args = vec![
        "-name".to_string(),
        marca_de(&disp.nome),
        "-machine".to_string(),
        "q35".to_string(),
        "-accel".to_string(),
        "kvm".to_string(),
        "-cpu".to_string(),
        "host".to_string(),
        "-smp".to_string(),
        disp.cpus.to_string(),
        "-m".to_string(),
        disp.ram_mb.to_string(),
    ];
    let vga = vga_para(gpu, perfil(&disp.perfil).and_then(|p| p.tela));
    args.extend([
        "-device".to_string(),
        vga,
        "-display".to_string(),
        "egl-headless".to_string(),
    ]);
    args.extend([
        "-vnc".to_string(),
        format!("127.0.0.1:{}", disp.vnc),
        "-device".to_string(),
        "virtio-multitouch-pci".to_string(),
        "-drive".to_string(),
        format!("file={},if=virtio,format=qcow2", overlay.display()),
        "-netdev".to_string(),
        format!("user,id=n0,hostfwd=tcp:127.0.0.1:{}-:22", disp.ssh),
        "-device".to_string(),
        "virtio-net-pci,netdev=n0".to_string(),
        "-qmp".to_string(),
        format!("unix:{},server=on,wait=off", sock.display()),
    ]);
    args
}

/// Cria o overlay sobre a base (restaura de fábrica = apagar ele).
/// `imgs` é a raiz das imagens já resolvida (`dir_imagens`).
///
/// # Erros
///
/// Sem imagem no canal, sem `qemu-img`, ou falha de disco.
pub fn garantir_overlay(base: &Path, disp: &Dispositivo, imgs: &Path) -> Result<PathBuf, String> {
    let overlay = overlay_de(base, &disp.nome);
    if overlay.is_file() {
        return Ok(overlay);
    }
    let origem = base_imagem(&disp.canal, imgs).ok_or_else(|| {
        format!(
            "sem imagem {}: use \"Baixar imagem\" em Dispositivos",
            disp.canal
        )
    })?;
    let formato = if origem.extension().and_then(|e| e.to_str()) == Some("qcow2") {
        "qcow2"
    } else {
        "raw"
    };
    let saida = std::process::Command::new("qemu-img")
        .args(["create", "-f", "qcow2", "-F", formato, "-b"])
        .arg(&origem)
        .arg(&overlay)
        .output()
        .map_err(|_| "sem qemu-img: instale o qemu-utils".to_string())?;
    if !saida.status.success() {
        return Err(format!(
            "qemu-img falhou: {}",
            String::from_utf8_lossy(&saida.stderr).trim()
        ));
    }
    Ok(overlay)
}

/// `cmdline` do processo contém a marca (`false` = morreu ou é outro).
pub(super) fn cmdline_tem(pid: u32, marca: &str) -> bool {
    // Argumento inteiro, não trecho: `ustudio-app` não pode casar com o
    // próprio uStudio, nem `ustudio-a` com `ustudio-a-2`.
    std::fs::read_to_string(format!("/proc/{pid}/cmdline"))
        .is_ok_and(|linha| linha.split('\0').any(|arg| arg == marca))
}

/// Procura o QEMU pela `-name ustudio-<nome>` (acha mesmo o do `boot.sh`).
pub(super) fn procurar_pid(marca: &str) -> Option<u32> {
    let entradas = std::fs::read_dir("/proc").ok()?;
    let mut pids: Vec<u32> = entradas
        .filter_map(|e| e.ok().map(|e| e.file_name()))
        .filter_map(|n| n.into_string().ok())
        .filter_map(|n| n.parse().ok())
        .collect();
    pids.sort_unstable();
    pids.into_iter().find(|pid| cmdline_tem(*pid, marca))
}

/// PID do QEMU (`None` = sem processo vivo): valida o `qemu.pid` e, sem
/// ele, varre o `/proc` (e grava o achado).
pub(super) fn pid_vivo(base: &Path, nome: &str) -> Option<u32> {
    let marca = marca_de(nome);
    let pid_arq = pid_arq_de(base, nome);
    if let Ok(texto) = std::fs::read_to_string(&pid_arq) {
        if let Ok(pid) = texto.trim().parse() {
            if cmdline_tem(pid, &marca) {
                return Some(pid);
            }
        }
    }
    let pid = procurar_pid(&marca)?;
    let _ = std::fs::write(&pid_arq, pid.to_string());
    Some(pid)
}

/// Grupo do processo (`/proc/<pid>/stat`, campo `pgrp`); cai para o
/// próprio pid quando ilegível (pid morto ou reuso).
pub(super) fn grupo_de(pid: u32) -> u32 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    stat.rsplit(')')
        .next()
        .and_then(|depois| depois.split_whitespace().nth(2)?.parse().ok())
        .unwrap_or(pid)
}

/// Mata a árvore inteira (`kill -9` no grupo, não só no líder): o QEMU
/// sobe destacado via `setsid`, então o grupo é só dele. Sem processo
/// vivo, não faz nada.
pub fn matar_grupo(pid: u32) {
    let alvo = alvo_do_kill(pid, grupo_de(pid), grupo_de(std::process::id()));
    let _ = std::process::Command::new("kill").args(["-9", &alvo]).output();
}

/// Quem o `kill -9` mira: o grupo do QEMU (`-grupo`); se o QEMU estiver no grupo do próprio
/// uStudio (subiu sem `setsid`), só o processo dele, para não derrubar o uStudio e o terminal.
pub(super) fn alvo_do_kill(pid: u32, grupo: u32, grupo_proprio: u32) -> String {
    if grupo == grupo_proprio { pid.to_string() } else { format!("-{grupo}") }
}

/// Estado real por sondagem (overlay, processo, QMP).
pub fn estado_em(base: &Path, imgs: &Path, nome: &str) -> Result<(Estado, String), String> {
    let disp = exigir_em(base, nome)?;
    // O disco de diferenças só nasce no primeiro `ligar` (e some no "restaurar de fábrica"):
    // sem ele, o que importa é a imagem do canal estar baixada.
    if !overlay_de(base, nome).is_file() {
        return Ok(if imagem_pronta(imgs, &disp.canal) {
            (Estado::Criado, "pronto para ligar".to_string())
        } else {
            (Estado::SemImagem, "sem imagem: instale a do canal".to_string())
        });
    }
    if pid_vivo(base, nome).is_none() {
        if pid_arq_de(base, nome).is_file() {
            return Ok((Estado::Desligado, "parado".to_string()));
        }
        return Ok((Estado::Criado, "pronto para ligar".to_string()));
    }
    // Sem resposta do QMP (ainda subindo ou travado) também é "subindo": o estado não espera o socket.
    match qmp_agora(&sock_qmp(nome), r#"{"execute": "query-status"}"#) {
        Ok(resposta) if resposta.contains("\"running\"") => Ok((Estado::Pronto, "ligado".to_string())),
        _ => Ok((Estado::Ligando, "subindo".to_string())),
    }
}

/// Liga o dispositivo (sobe o QEMU destacado, como o `boot.sh start`).
/// Devolve `Ligando`: o `Pronto` chega quando QMP/SSH responderem.
///
/// # Erros
///
/// Fora do registro, já ligado, sem imagem, sem QEMU, ou falha de spawn.
pub fn ligar_em(base: &Path, nome: &str, gpu: &str, dir: &Path) -> Result<Estado, String> {
    let disp = exigir_em(base, nome)?;
    // Regra única em `validar_gpu`; a mensagem canônica (maiúscula) vale aqui
    // também — nenhum teste ou tela travava a minúscula antiga.
    validar_gpu(gpu)?;
    // `SemImagem` com a imagem no canal também liga: o disco de diferenças nasce no `garantir`.
    match estado_em(base, dir, nome)?.0 {
        Estado::Criado | Estado::Desligado | Estado::SemImagem => {}
        outro => return Err(format!("{} não liga de {}", nome, estado_nome(outro))),
    }
    let overlay = garantir_overlay(base, &disp, dir)?;
    let qemu_bin = std::env::var_os("USTUDIO_QEMU")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("qemu-system-x86_64"));
    let tem_qemu = std::process::Command::new(&qemu_bin)
        .arg("--version")
        .output()
        .is_ok_and(|saida| saida.status.success());
    if !tem_qemu {
        return Err("sem qemu-system-x86_64: instale o qemu-system-x86".to_string());
    }
    let pasta = pasta_disp(base, nome);
    let sock = sock_qmp(nome);
    let _ = std::fs::remove_file(&sock);
    let log = std::fs::File::create(pasta.join("qemu.log")).map_err(|e| format!("log: {e}"))?;
    let filho = std::process::Command::new("setsid")
        .arg("-f")
        .arg(&qemu_bin)
        .args(args_qemu(&disp, &overlay, &sock, gpu))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(
            log.try_clone().map_err(|e| format!("log: {e}"))?,
        ))
        .stderr(std::process::Stdio::from(log))
        .current_dir(&pasta)
        .spawn()
        .map_err(|e| format!("sem setsid/qemu: {e}"))?;
    drop(filho);
    for _ in 0..30 {
        if sock.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    match procurar_pid(&marca_de(nome)) {
        Some(pid) => {
            let _ = std::fs::write(pid_arq_de(base, nome), pid.to_string());
            Ok(Estado::Ligando)
        }
        None => {
            // Higiene de falha: o filho pode ter subido sem
            // responder — uma varredura após 1 s fecha a janela de corrida
            // do `setsid -f`, e o grupo + socket caem antes do erro.
            std::thread::sleep(std::time::Duration::from_secs(1));
            if let Some(pid) = procurar_pid(&marca_de(nome)) {
                matar_grupo(pid);
            }
            let _ = std::fs::remove_file(&sock);
            Err(format!(
                "o QEMU de {nome} saiu cedo: veja {}",
                pasta.join("qemu.log").display()
            ))
        }
    }
}

/// Desliga limpo via QMP (`system_powerdown`), com força após 20 s.
///
/// # Erros
///
/// Fora do registro ou já parado.
pub fn parar_em(base: &Path, nome: &str) -> Result<Estado, String> {
    exigir_em(base, nome)?;
    let pid = pid_vivo(base, nome).ok_or_else(|| format!("{nome} já está parado"))?;
    let sock = sock_qmp(nome);
    if sock.exists() {
        let _ = qmp_comando(&sock, r#"{"execute": "system_powerdown"}"#);
        for _ in 0..20 {
            if pid_vivo(base, nome).is_none() {
                let _ = std::fs::remove_file(&sock);
                return Ok(Estado::Desligado);
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    // Força no GRUPO: o QEMU sobe destacado, então só os dele
    // caem — filhos que o `kill` no líder deixava órfãos morrem juntos.
    matar_grupo(pid);
    for _ in 0..20 {
        if pid_vivo(base, nome).is_none() {
            let _ = std::fs::remove_file(&sock);
            return Ok(Estado::Desligado);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(format!("o {nome} não parou (processo {pid}): tente `kill -9 {pid}`"))
}

/// Desliga todos os ligados, em paralelo (T7 "Desligar VMs ao sair").
/// Devolve os nomes que pararam; o que falha fica ligado, sem travar a saída.
pub fn desligar_todos_em(base: &Path) -> Vec<String> {
    let ligados: Vec<String> = listar_em(base)
        .into_iter()
        .map(|d| d.nome)
        .filter(|nome| pid_vivo(base, nome).is_some())
        .collect();
    std::thread::scope(|s| {
        let tarefas: Vec<_> = ligados
            .iter()
            .map(|nome| s.spawn(move || parar_em(base, nome).ok().map(|_| nome.clone())))
            .collect();
        tarefas.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
    })
}

/// Troca RAM e CPUs (só parado: valem no próximo ligar).
pub fn recursos_em(base: &Path, nome: &str, ram_mb: u32, cpus: u32) -> Result<(), String> {
    let mut disp = exigir_em(base, nome)?;
    if pid_vivo(base, nome).is_some() {
        return Err(format!("pare o {nome} antes de mudar os recursos"));
    }
    disp.ram_mb = validar_ram_mb(ram_mb)?;
    disp.cpus = validar_cpus(cpus)?;
    gravar_registro(base, &disp)
}

/// Visualizadores VNC conhecidos, na ordem de preferência, com os
/// argumentos para a tela `:n` (porta 5900 + n).
pub(super) const VISUALIZADORES: [(&str, &str); 5] = [
    ("remmina", "-c vnc://127.0.0.1:{porta}"),
    ("krdc", "vnc://127.0.0.1:{porta}"),
    ("vncviewer", "127.0.0.1:{n}"),
    ("gvncviewer", "127.0.0.1:{n}"),
    ("vinagre", "127.0.0.1:{porta}"),
];

/// Comando da janela separada (T5 ⧉) com o primeiro visualizador que
/// `existe`; `None` sem nenhum.
pub fn comando_janela(vnc: u32, existe: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    VISUALIZADORES.iter().find(|(bin, _)| existe(bin)).map(|(bin, args)| {
        let args = args.replace("{porta}", &(5900 + vnc).to_string()).replace("{n}", &vnc.to_string());
        std::iter::once((*bin).to_string()).chain(args.split(' ').map(str::to_string)).collect()
    })
}

/// Abre a tela do dispositivo ligado num visualizador VNC do sistema, em
/// janela própria (o QEMU sobe sem janela; a tela sai só pelo VNC).
pub fn abrir_janela_em(base: &Path, nome: &str) -> Result<String, String> {
    let disp = exigir_em(base, nome)?;
    if pid_vivo(base, nome).is_none() {
        return Err(format!("ligue o {nome} para abrir a tela em outra janela"));
    }
    let cmd = comando_janela(disp.vnc, crate::sistema::tem_bin).ok_or(
        "sem visualizador VNC: instale o Remmina, o KRDC ou o TigerVNC (vncviewer)",
    )?;
    let mut filho = std::process::Command::new(&cmd[0])
        .args(&cmd[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("abrir {}: {e}", cmd[0]))?;
    // Colhe o processo quando ele fechar (sem zumbi), sem travar a tela.
    std::thread::spawn(move || filho.wait());
    Ok(cmd[0].clone())
}
