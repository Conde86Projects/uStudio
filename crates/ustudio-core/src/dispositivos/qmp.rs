//! O QMP do QEMU: o socket de cada dispositivo e um comando por vez (saudação, `qmp_capabilities`,
//! comando, resposta).

use std::path::{Path, PathBuf};

/// Socket QMP do dispositivo (`$XDG_RUNTIME_DIR` ou `/tmp`).
pub(super) fn sock_qmp(nome: &str) -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    runtime.join(format!("ustudio-{nome}.qmp"))
}

/// Prazo de leitura do QMP nos comandos rápidos.
pub(super) const PRAZO_QMP: std::time::Duration = std::time::Duration::from_secs(5);

/// Envia um comando QMP e devolve o `return` cru (`Err` quando há `error`).
///
/// Fala o mínimo do protocolo: saudação, `qmp_capabilities`, comando. Os
/// eventos que o QEMU solta no meio (`STOP`, `POWERDOWN`…) são pulados: a
/// resposta é a primeira linha com `return` ou `error`.
pub fn qmp_comando(sock: &Path, comando: &str) -> Result<String, String> {
    qmp_falar(sock, comando, PRAZO_QMP, TENTATIVAS_DE_CONEXAO)
}

/// [`qmp_comando`] com o prazo de leitura dado (o `savevm` grava a RAM inteira).
pub fn qmp_comando_com_prazo(
    sock: &Path,
    comando: &str,
    prazo: std::time::Duration,
) -> Result<String, String> {
    qmp_falar(sock, comando, prazo, TENTATIVAS_DE_CONEXAO)
}

/// Quantas vezes (100 ms entre elas) se tenta conectar: o socket do QEMU aparece um pouco depois do spawn.
pub(super) const TENTATIVAS_DE_CONEXAO: u32 = 10;

/// Pergunta ao QMP sem esperar o socket aparecer: quem só quer saber o estado (e vai perguntar de
/// novo daqui a pouco) não deve travar um segundo inteiro por dispositivo sem socket.
pub(super) fn qmp_agora(sock: &Path, comando: &str) -> Result<String, String> {
    qmp_falar(sock, comando, PRAZO_QMP, 1)
}

pub(super) fn qmp_falar(sock: &Path, comando: &str, prazo: std::time::Duration, tentativas: u32) -> Result<String, String> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    let mut tentativa: Option<UnixStream> = None;
    for _ in 0..tentativas {
        match UnixStream::connect(sock) {
            Ok(tubo) => {
                tentativa = Some(tubo);
                break;
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
    let tubo = tentativa.ok_or_else(|| format!("sem QMP: {}", sock.display()))?;
    tubo.set_read_timeout(Some(prazo)).map_err(|e| format!("QMP: {e}"))?;
    tubo.set_write_timeout(Some(PRAZO_QMP)).map_err(|e| format!("QMP: {e}"))?;
    let mut escritor = tubo.try_clone().map_err(|e| format!("QMP: {e}"))?;
    // Um leitor só: o buffer não se perde entre um comando e o seguinte.
    let mut leitor = BufReader::new(tubo);
    let mut linha = String::new();
    leitor
        .read_line(&mut linha)
        .map_err(|e| format!("QMP saudação: {e}"))?;
    let mut fala = |texto: &str| -> Result<String, String> {
        escritor
            .write_all(texto.as_bytes())
            .and_then(|()| escritor.write_all(b"\n"))
            .map_err(|e| format!("QMP enviar: {e}"))?;
        loop {
            let mut resposta = String::new();
            let lidos = leitor
                .read_line(&mut resposta)
                .map_err(|e| format!("QMP ler: {e}"))?;
            if lidos == 0 {
                return Err("QMP: o QEMU fechou a conexão".to_string());
            }
            let evento = serde_json::from_str::<serde_json::Value>(&resposta)
                .is_ok_and(|v| v.get("event").is_some());
            if !evento {
                return Ok(resposta);
            }
        }
    };
    fala(r#"{"execute": "qmp_capabilities"}"#)?;
    let resposta = fala(comando)?;
    if resposta.contains("\"error\"") {
        return Err(format!("QMP recusou: {}", resposta.trim()));
    }
    Ok(resposta.trim().to_string())
}
