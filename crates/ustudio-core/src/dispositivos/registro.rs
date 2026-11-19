//! O registro de dispositivos em disco: o aparelho (`Dispositivo`), onde cada arquivo dele mora, as validações
//! de nome, RAM, CPUs e GPU, e criar, ler, listar e girar.

use crate::perfis::perfil;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Dispositivo registrado (`devices/<nome>/dispositivo.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dispositivo {
    /// Nome no registro (`fp5`, único).
    pub nome: String,
    /// Perfil de fábrica.
    pub perfil: String,
    /// Canal da imagem (`noble` ou `focal`).
    pub canal: String,
    /// RAM da VM (MB).
    pub ram_mb: u32,
    /// CPUs da VM.
    pub cpus: u32,
    /// Tela VNC (`:n`).
    pub vnc: u32,
    /// Porta SSH no host.
    pub ssh: u32,
    /// Vista da T5 (`false` = retrato, `true` = paisagem; o ⟳ alterna). Registro antigo sem o campo é retrato.
    #[serde(default)]
    pub paisagem: bool,
}

/// Grava o registro do dispositivo (troca atômica: um corte no meio não deixa o aparelho sumir da lista).
pub(super) fn gravar_registro(base: &Path, disp: &Dispositivo) -> Result<(), String> {
    let texto = serde_json::to_string_pretty(disp).map_err(|e| format!("registro: {e}"))?;
    crate::arquivo::gravar_atomico(&json_de(base, &disp.nome), &format!("{texto}\n"))
        .map_err(|e| format!("gravar {}: {e}", disp.nome))
}

/// Base do registro (`~/.local/share/ustudio`, `doc/emulador.md` §2).
pub fn pasta_base() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "sem HOME para o registro de dispositivos".to_string())?;
    Ok(home.join(".local/share/ustudio"))
}

/// Pasta do dispositivo.
pub(super) fn pasta_disp(base: &Path, nome: &str) -> PathBuf {
    base.join("devices").join(nome)
}

/// Disco de diferenças da VM (nasce no primeiro `ligar`; apagá-lo é "restaurar de fábrica").
pub(super) fn overlay_de(base: &Path, nome: &str) -> PathBuf {
    pasta_disp(base, nome).join("disk.qcow2")
}

/// Onde se guarda o pid do QEMU em andamento.
pub(super) fn pid_arq_de(base: &Path, nome: &str) -> PathBuf {
    pasta_disp(base, nome).join("qemu.pid")
}

/// O registro do dispositivo (`dispositivo.json`).
pub(super) fn json_de(base: &Path, nome: &str) -> PathBuf {
    pasta_disp(base, nome).join("dispositivo.json")
}

/// O nome com que o QEMU se marca no `-name`: é como se acha o processo dele de novo.
pub(super) fn marca_de(nome: &str) -> String {
    format!("ustudio-{nome}")
}

/// O dispositivo do registro, ou o erro padrão de "não existe".
pub(super) fn exigir_em(base: &Path, nome: &str) -> Result<Dispositivo, String> {
    ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))
}

/// Nome válido no registro (minúsculas, dígitos e `-`).
pub(super) fn validar_nome(nome: &str) -> Result<(), String> {
    let ok = !nome.is_empty()
        && nome
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(format!("nome inválido (minúsculas, dígitos e `-`): {nome}"))
    }
}

/// Faixas canônicas de RAM (MB) e CPUs — fonte única. Valores vigentes
/// desde o M5; cada mensagem foi preservada byte a byte para não quebrar goldens.
pub const FAIXA_RAM_MB: std::ops::RangeInclusive<u32> = 1024..=16384;

/// Faixa canônica de CPUs — fonte única; vale o mesmo que diz a
/// `FAIXA_RAM_MB` sobre valores vigentes e mensagens preservadas.
pub const FAIXA_CPUS: std::ops::RangeInclusive<u32> = 1..=16;

/// RAM em MB dentro da faixa (`Err` em português, mesma mensagem do `criar_em`).
pub fn validar_ram_mb(ram: u32) -> Result<u32, String> {
    if FAIXA_RAM_MB.contains(&ram) {
        Ok(ram)
    } else {
        Err(format!(
            "RAM inválida ({}–{} MB): {ram}",
            FAIXA_RAM_MB.start(),
            FAIXA_RAM_MB.end()
        ))
    }
}

/// CPUs dentro da faixa (`Err` em português, mesma mensagem do `criar_em`).
pub fn validar_cpus(cpus: u32) -> Result<u32, String> {
    if FAIXA_CPUS.contains(&cpus) {
        Ok(cpus)
    } else {
        Err(format!(
            "CPUs inválidas ({}–{}): {cpus}",
            FAIXA_CPUS.start(),
            FAIXA_CPUS.end()
        ))
    }
}

/// GPUs conhecidas — fonte única. As mensagens de cada chamador foram
/// preservadas byte a byte; a lista aparece uma vez e cada mensagem a cita
/// via `join` em vez de repetir literais.
pub const GPUS: &[&str] = &["virgl", "software"];

/// GPU conhecida (`Err` em português, mesma mensagem do `definir`).
pub fn validar_gpu(valor: &str) -> Result<(), String> {
    if GPUS.contains(&valor) {
        Ok(())
    } else {
        Err(format!("GPU desconhecida ({}): {valor}", GPUS.join("|")))
    }
}

/// Opções da VM montadas num lugar só: o que `criar`/`ligar` precisam
/// sem que a ponte conheça campos internos da `Configuracao`.
#[derive(Debug)]
pub struct OpcoesVm {
    /// RAM em MB já validada.
    pub ram_mb: u32,
    /// CPUs já validadas.
    pub cpus: u32,
    /// GPU (`virgl`/`software`; a recusa mora no `ligar_em`).
    pub gpu: String,
    /// Pasta das imagens já resolvida (`dir_imagens`).
    pub dir: PathBuf,
}

/// Cria o dispositivo no registro (a imagem chega pelo download, e `ligar`
/// recusa sem ela explicando o `fetch`).
///
/// # Erros
///
/// Nome, perfil, canal, RAM/CPUs ou pasta inválidos; nome já registrado.
pub fn criar_em(
    base: &Path,
    nome: &str,
    perfil_id: &str,
    canal: &str,
    ram_mb: u32,
    cpus: u32,
) -> Result<Dispositivo, String> {
    validar_nome(nome)?;
    let _perfil = perfil(perfil_id).ok_or_else(|| format!("aparelho desconhecido: {perfil_id}"))?;
    crate::versoes_ut::validar_canal(canal)?;
    let ram_mb = validar_ram_mb(ram_mb)?;
    let cpus = validar_cpus(cpus)?;
    let pasta = pasta_disp(base, nome);
    if pasta.exists() {
        return Err(format!("dispositivo já existe: {nome}"));
    }
    let existentes = listar_em(base);
    let vnc = existentes.iter().map(|d| d.vnc).max().unwrap_or(0) + 1;
    let ssh = existentes.iter().map(|d| d.ssh).max().unwrap_or(22200) + 1;
    std::fs::create_dir_all(&pasta).map_err(|e| format!("criar {nome}: {e}"))?;
    let disp = Dispositivo {
        nome: nome.to_string(),
        perfil: perfil_id.to_string(),
        canal: canal.to_string(),
        ram_mb,
        cpus,
        vnc,
        ssh,
        paisagem: false,
    };
    gravar_registro(base, &disp)?;
    Ok(disp)
}

/// Lê um dispositivo do registro (`None` = fora do registro).
pub(super) fn ler_em(base: &Path, nome: &str) -> Option<Dispositivo> {
    serde_json::from_str(&std::fs::read_to_string(json_de(base, nome)).ok()?).ok()
}

/// Orientação da vista da T5 (`true` = paisagem).
///
/// # Erros
///
/// Fora do registro.
pub fn orientacao_em(base: &Path, nome: &str) -> Result<bool, String> {
    ler_em(base, nome)
        .map(|d| d.paisagem)
        .ok_or_else(|| format!("fora do registro: {nome}"))
}

/// Alterna a vista retrato↔paisagem e persiste (`Ok(true)` = paisagem agora).
/// É estado da vista: o QMP não gira o convidado, então o retrato sai com o
/// PPM girado e o toque remapeia as coordenadas (ver `toque_json`).
///
/// # Erros
///
/// Fora do registro ou falha de disco.
pub fn girar_em(base: &Path, nome: &str) -> Result<bool, String> {
    let mut disp = exigir_em(base, nome)?;
    disp.paisagem = !disp.paisagem;
    gravar_registro(base, &disp)?;
    Ok(disp.paisagem)
}

/// Perfil registrado do dispositivo (`None` = fora do registro).
pub fn perfil_de(base: &Path, nome: &str) -> Option<String> {
    ler_em(base, nome).map(|d| d.perfil)
}

/// Todos os registrados, por nome (pasta sem `dispositivo.json` é ignorada).
pub fn listar_em(base: &Path) -> Vec<Dispositivo> {
    let Ok(entradas) = std::fs::read_dir(base.join("devices")) else {
        return Vec::new();
    };
    let mut nomes: Vec<String> = entradas
        .filter_map(|e| e.ok().map(|e| e.file_name()))
        .filter_map(|n| n.into_string().ok())
        .collect();
    nomes.sort();
    nomes.into_iter().filter_map(|n| ler_em(base, &n)).collect()
}

/// Porta SSH do dispositivo (`Err` fora do registro).
pub fn ssh_de(base: &Path, nome: &str) -> Result<u16, String> {
    let disp = exigir_em(base, nome)?;
    Ok(disp.ssh as u16)
}
