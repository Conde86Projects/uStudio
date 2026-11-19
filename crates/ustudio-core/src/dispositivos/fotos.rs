//! Fotos (snapshots) do disco da VM: salvar com o `savevm`, listar e voltar a uma.

use std::path::Path;
use super::qmp::*;
use super::registro::*;
use super::vm::*;

/// Salva a foto via QMP (só ligado).
pub fn foto_em(base: &Path, nome: &str, rotulo: &str) -> Result<(), String> {
    valido_foto(rotulo)?;
    exigir_em(base, nome)?;
    if pid_vivo(base, nome).is_none() {
        return Err(format!("{nome} está parado: ligue para fotografar"));
    }
    // `savevm` só existe no monitor humano (o QMP não o conhece); o erro dele
    // volta como texto `Error: …` dentro de um `return`.
    let resposta = qmp_comando_com_prazo(
        &sock_qmp(nome),
        &format!(
            r#"{{"execute": "human-monitor-command", "arguments": {{"command-line": "savevm {rotulo}"}}}}"#
        ),
        std::time::Duration::from_secs(120),
    )?;
    let texto = serde_json::from_str::<serde_json::Value>(&resposta)
        .ok()
        .and_then(|v| v.get("return")?.as_str().map(|s| s.trim().to_string()))
        .ok_or_else(|| format!("foto: resposta ilegível do QEMU: {resposta}"))?;
    if texto.starts_with("Error") {
        return Err(erro_da_foto(&texto));
    }
    Ok(())
}

/// A mensagem do `savevm`: o QEMU não guarda o estado da GPU VirGL, e o erro
/// dele não diz o que fazer.
pub(super) fn erro_da_foto(texto: &str) -> String {
    if texto.contains("not yet migratable") {
        "foto: a GPU VirGL não permite fotos. Escolha a GPU Software (Configurações, ou: ustudio device start <nome> --gpu software), desligue e ligue de novo".to_string()
    } else {
        format!("foto: {texto}")
    }
}

/// Fotos guardadas no disco do dispositivo (nomes, na ordem em que foram
/// tiradas); sem disco ainda, nenhuma. `-U` lê mesmo com a VM ligada.
pub fn fotos_em(base: &Path, nome: &str) -> Result<Vec<String>, String> {
    exigir_em(base, nome)?;
    let disco = overlay_de(base, nome);
    if !disco.is_file() {
        return Ok(Vec::new());
    }
    let saida = std::process::Command::new("qemu-img")
        .args(["snapshot", "-U", "-l"])
        .arg(&disco)
        .output()
        .map_err(|_| "sem qemu-img: instale o qemu-utils".to_string())?;
    if !saida.status.success() {
        return Err(format!("ler as fotos: {}", String::from_utf8_lossy(&saida.stderr).trim()));
    }
    // Tabela do qemu-img: "ID  TAG  VM SIZE …"; a TAG é a 2ª coluna.
    Ok(String::from_utf8_lossy(&saida.stdout)
        .lines()
        .filter(|l| l.split_whitespace().next().is_some_and(|id| id.chars().all(|c| c.is_ascii_digit())))
        .filter_map(|l| l.split_whitespace().nth(1).map(str::to_string))
        .collect())
}

/// Volta o disco a uma foto (só parado; o próximo ligar sobe nela). O QMP
/// não serve aqui: com a VM parada não há socket, então vai pelo `qemu-img`.
pub fn voltar_em(base: &Path, nome: &str, rotulo: &str) -> Result<(), String> {
    valido_foto(rotulo)?;
    exigir_em(base, nome)?;
    if pid_vivo(base, nome).is_some() {
        return Err(format!("pare o {nome} antes de restaurar a foto"));
    }
    if !fotos_em(base, nome)?.iter().any(|f| f == rotulo) {
        return Err(format!("{nome} não tem a foto {rotulo}"));
    }
    let saida = std::process::Command::new("qemu-img")
        .args(["snapshot", "-a", rotulo])
        .arg(overlay_de(base, nome))
        .output()
        .map_err(|_| "sem qemu-img: instale o qemu-utils".to_string())?;
    if saida.status.success() {
        Ok(())
    } else {
        Err(format!("voltar à foto: {}", String::from_utf8_lossy(&saida.stderr).trim()))
    }
}

/// Rótulo da foto (o QMP aceita pouco: letras, dígitos, `-` e `_`).
pub(super) fn valido_foto(rotulo: &str) -> Result<(), String> {
    let ok = !rotulo.is_empty()
        && rotulo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(format!("foto inválida: {rotulo}"))
    }
}
