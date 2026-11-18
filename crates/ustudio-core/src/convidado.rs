//! Convidado (a VM Ubuntu Touch) por SSH: log, comando pontual e instalar um
//! `.click`. O `ssh` é injetável: em produção `"ssh"`, nos testes um stub.
//! O app (Console) e a CLI (`ustudio install|launch|logs`) usam o mesmo código.

use std::path::Path;

/// Teto absoluto de linhas por leitura (a ponte recorta aqui; o Console
/// pede 200 por atualização).
pub const TETO_LEITURA: usize = 500;

/// Normaliza o pedido da ponte (`0` vira 1, acima do teto recorta).
#[must_use]
pub fn normalizar_n(n: usize) -> usize {
    n.clamp(1, TETO_LEITURA)
}

/// Log do app no convidado via SSH (`journalctl --user`, últimas `n`).
/// O binário é injetável: em produção `"ssh"`, nos testes um stub.
/// Sem sessão/VM, o `ssh` falha e vira erro em português.
pub fn log_convidado_em(ssh_bin: &str, porta: u16, n: usize) -> Result<Vec<String>, String> {
    let n = normalizar_n(n);
    let saida = ssh_com_teto(
        ssh_bin,
        &[args_ssh(porta), ["journalctl", "--user", "--no-pager", "-n", &n.to_string()].map(String::from).to_vec()].concat(),
    )?;
    if !saida.status.success() {
        return Err(erro_ssh(&saida, porta));
    }
    let texto = String::from_utf8_lossy(&saida.stdout);
    Ok(texto.lines().map(str::to_string).collect())
}

/// Executa um comando pontual no convidado via SSH (saída truncada em 8 KB).
/// O binário é injetável: em produção `"ssh"`, nos testes um stub.
pub fn executar_no_convidado(ssh_bin: &str, porta: u16, comando: &str) -> Result<String, String> {
    if comando.trim().is_empty() {
        return Err("comando vazio: digite algo".to_string());
    }
    let saida = ssh_com_teto(ssh_bin, &[args_ssh(porta), vec![comando.to_string()]].concat())?;
    if !saida.status.success() {
        return Err(erro_ssh(&saida, porta));
    }
    let mut texto = String::from_utf8_lossy(&saida.stdout).to_string();
    texto.push_str(&String::from_utf8_lossy(&saida.stderr));
    if texto.chars().count() > 8000 {
        let cauda: String = texto.chars().rev().take(8000).collect();
        texto = cauda.chars().rev().collect();
    }
    Ok(texto)
}

/// Por que o `ssh` falhou: chave recusada (a VM está no ar, falta autorizar a
/// chave) ou convidado fora do ar.
fn erro_ssh(saida: &std::process::Output, porta: u16) -> String {
    let erro = String::from_utf8_lossy(&saida.stderr);
    if erro.contains("Permission denied") {
        return format!(
            "ssh: o convidado recusou a chave. Crie uma (ssh-keygen -t ed25519) e autorize com: ssh-copy-id -p {porta} phablet@127.0.0.1"
        );
    }
    // O ssh devolve 255 também quando o comando remoto morre por sinal; o texto separa os casos.
    const SEM_CONEXAO: [&str; 6] = ["Connection refused", "Connection timed out", "Connection closed", "Connection reset", "No route", "kex_exchange"];
    if saida.status.code().is_none() || SEM_CONEXAO.iter().any(|m| erro.contains(m)) || erro.trim().is_empty() && saida.status.code() == Some(255) {
        return "ssh: convidado fora do ar (ligue o dispositivo)".to_string();
    }
    let texto = format!("{}{}", String::from_utf8_lossy(&saida.stdout), erro);
    let ultima = texto.trim().lines().last().unwrap_or("sem saída");
    let codigo = saida.status.code().map_or_else(|| "sinal".to_string(), |c| c.to_string());
    format!("o comando falhou no convidado (código {codigo}): {ultima}")
}

/// Teto de um comando pontual no convidado: `tail -f` ou `sleep` não prendem o Console.
const TETO_SSH_S: u32 = 30;

/// Roda o `ssh` sob `timeout` (mata o ssh e o que ele deixou preso).
fn ssh_com_teto(ssh_bin: &str, args: &[String]) -> Result<std::process::Output, String> {
    ssh_com_teto_s(ssh_bin, args, TETO_SSH_S)
}

/// [`ssh_com_teto`] com o teto em segundos (os testes usam 1).
fn ssh_com_teto_s(ssh_bin: &str, args: &[String], teto_s: u32) -> Result<std::process::Output, String> {
    let saida = std::process::Command::new("timeout")
        .args(["--kill-after=2", &teto_s.to_string(), ssh_bin])
        .args(args)
        .output()
        .map_err(|e| format!("ssh: sem {ssh_bin} ({e})"))?;
    match saida.status.code() {
        Some(124) => Err(format!("ssh: demorou demais (teto {teto_s} s)")),
        Some(126 | 127) => Err(format!("ssh: sem {ssh_bin} ({})", saida.status)),
        _ => Ok(saida),
    }
}

/// Opções do `ssh` para o convidado (porta do dispositivo, sem senha).
fn args_ssh(porta: u16) -> Vec<String> {
    let mut args: Vec<String> = ["-p", &porta.to_string(), "-o", "BatchMode=yes", "-o", "ConnectTimeout=5", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR"]
        .iter()
        .map(|a| (*a).to_string())
        .collect();
    // A chave do uStudio (gravada na imagem pelo assistente) vai primeiro; as do usuário seguem valendo.
    if let Some(chave) = crate::dispositivos::acesso::chave_privada() {
        args.extend(["-i".to_string(), chave.display().to_string()]);
    }
    args.push("phablet@127.0.0.1".to_string());
    args
}

/// Comando remoto da instalação: o `.click` chega pelo stdin; o `click info`
/// devolve o manifesto (JSON) para achar o app-id.
pub const INSTALAR_REMOTO: &str = "f=/tmp/ustudio-instalar.click; cat > $f && \
    if command -v pkcon >/dev/null; then pkcon install-local --allow-untrusted -y $f >/dev/null; \
    else sudo -n click install --user=phablet --allow-unauthenticated --force-missing-framework $f >/dev/null; fi && click info $f";

/// Instala o `.click` no convidado e abre o app (T5: soltar `.click`).
/// Devolve o app-id aberto (`pacote_app_versão`). O `ssh` é injetável.
pub fn instalar_click_em(ssh_bin: &str, porta: u16, click: &Path) -> Result<String, String> {
    let app_id = instalar_sem_abrir_em(ssh_bin, porta, click)?;
    abrir_app_em(ssh_bin, porta, &app_id).map_err(|e| format!("instalou {app_id}, mas não abriu: {e}"))?;
    Ok(app_id)
}

/// Instala o `.click` no convidado e devolve o app-id, sem abrir.
///
/// # Erros
///
/// Não é `.click`, `ssh` falhou, ou o manifesto não tem como abrir o app.
pub fn instalar_sem_abrir_em(ssh_bin: &str, porta: u16, click: &Path) -> Result<String, String> {
    if click.extension().is_none_or(|x| x != "click") {
        return Err(format!("não é um .click: {}", click.display()));
    }
    let arquivo = std::fs::File::open(click).map_err(|e| format!("abrir {}: {e}", click.display()))?;
    let saida = std::process::Command::new(ssh_bin)
        .args(args_ssh(porta))
        .arg(INSTALAR_REMOTO)
        .stdin(arquivo)
        .output()
        .map_err(|e| format!("ssh: sem {ssh_bin} ({e})"))?;
    if !saida.status.success() {
        let erro = String::from_utf8_lossy(&saida.stderr);
        return Err(format!("instalar: {}", erro.trim().lines().last().unwrap_or("convidado fora do ar (ligue o dispositivo)")));
    }
    let info: serde_json::Value = serde_json::from_slice(&saida.stdout)
        .map_err(|e| format!("instalou, mas o click info não veio em JSON: {e}"))?;
    let texto = |c: &str| info.get(c).and_then(|v| v.as_str()).map(str::to_string);
    let (Some(nome), Some(versao)) = (texto("name"), texto("version")) else {
        return Err("instalou, mas o manifesto não tem name/version".to_string());
    };
    let app = info
        .get("hooks")
        .and_then(|h| h.as_object())
        .and_then(|h| h.iter().find(|(_, v)| v.get("desktop").is_some()).map(|(k, _)| k.clone()))
        .ok_or("instalou, mas o manifesto não tem hook com desktop para abrir")?;
    let app_id = format!("{nome}_{app}_{versao}");
    // Vira comando no shell do emulador: só o alfabeto de nomes de click.
    if !app_id.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c)) {
        return Err(format!("instalou, mas o app tem nome inválido para abrir: {app_id}"));
    }
    Ok(app_id)
}

/// Abre o app no convidado (`lomiri-app-launch`). O app-id vira comando no
/// shell do emulador: só o alfabeto de nomes de click passa.
///
/// # Erros
///
/// App-id fora do alfabeto, ou o convidado não abriu (sem o Lomiri rodando,
/// por exemplo): o erro traz a última linha do que ele disse.
pub fn abrir_app_em(ssh_bin: &str, porta: u16, app_id: &str) -> Result<(), String> {
    if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c)) {
        return Err(format!("app-id inválido (letras, números e . _ + -): {app_id}"));
    }
    let abriu = std::process::Command::new(ssh_bin)
        .args(args_ssh(porta))
        .arg(format!("lomiri-app-launch {app_id}"))
        .output()
        .map_err(|e| format!("ssh: sem {ssh_bin} ({e})"))?;
    if abriu.status.success() {
        return Ok(());
    }
    let texto = String::from_utf8_lossy(&abriu.stderr);
    Err(texto.trim().lines().last().unwrap_or("o convidado não abriu o app").trim().to_string())
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;

    /// SSH falso: responde como o `ssh` real (ignora os argumentos e cospe
    /// o jornal), com a linha de argv primeiro para conferir a chamada.
    fn ssh_falso(base: &Path) -> PathBuf {
        let ssh = base.join("ssh");
        crate::teste_util::executavel(&ssh, "#!/bin/sh\necho \"$@\"\necho 'LoginPage.qml:15: ReferenceError: quebrou'\necho 'tudo ok'\n");
        ssh
    }

    /// M7.5: o log do convidado vem do `ssh` (stub) com porta e comando.
    #[test]
    fn log_convidado_vem_do_ssh() {
        let base = std::env::temp_dir().join(format!("ustudio-t6-ssh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let ssh = ssh_falso(&base);
        let linhas = super::log_convidado_em(ssh.to_str().expect("texto"), 22201, 50).expect("log");
        assert!(linhas[0].contains("22201"), "porta: {linhas:?}");
        assert!(linhas[0].contains("journalctl"), "comando: {linhas:?}");
        assert!(
            linhas.iter().any(|l| l.contains("LoginPage.qml:15")),
            "{linhas:?}"
        );
        let e = super::log_convidado_em("/bin/inexistente-xyz", 22201, 50).expect_err("sem ssh");
        assert!(e.contains("ssh"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Chave recusada não é "fora do ar": a mensagem diz o que fazer.
    #[test]
    fn chave_recusada_explica_como_autorizar() {
        let base = std::env::temp_dir().join(format!("ustudio-ssh-chave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let recusa = base.join("recusa");
        crate::teste_util::executavel(&recusa, "#!/bin/sh\necho 'phablet@127.0.0.1: Permission denied (publickey,password).' >&2\nexit 255\n");
        let fora = base.join("fora");
        crate::teste_util::executavel(&fora, "#!/bin/sh\necho 'ssh: connect to host 127.0.0.1 port 22201: Connection refused' >&2\nexit 255\n");
        let e = executar_no_convidado(recusa.to_str().expect("texto"), 22201, "ls").expect_err("recusa");
        assert!(e.contains("ssh-copy-id -p 22201"), "{e}");
        let e = log_convidado_em(recusa.to_str().expect("texto"), 22201, 5).expect_err("recusa");
        assert!(e.contains("recusou a chave"), "{e}");
        let e = executar_no_convidado(fora.to_str().expect("texto"), 22201, "ls").expect_err("fora");
        assert!(e.contains("fora do ar"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O app-id vira comando no shell do emulador: nada além do alfabeto de nomes de click.
    #[test]
    fn abrir_recusa_app_id_que_vira_comando() {
        for ruim in ["", "a;rm -rf ~", "a b", "$(x)"] {
            let e = abrir_app_em("/bin/inexistente-xyz", 22201, ruim).expect_err("recusa");
            assert!(e.contains("app-id inválido"), "{ruim}: {e}");
        }
    }

    /// O comando que falha DENTRO do convidado não é "convidado fora do ar":
    /// o erro dele aparece.
    #[test]
    fn comando_que_falha_no_convidado_mostra_o_erro_dele() {
        let base = std::env::temp_dir().join(format!("ustudio-ssh-cmd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let ssh = base.join("ssh");
        crate::teste_util::executavel(&ssh, "#!/bin/sh\necho 'lomiri-app-launch: no session' >&2\nexit 1\n");
        let e = executar_no_convidado(ssh.to_str().expect("texto"), 22201, "lomiri-app-launch x").expect_err("falha");
        assert!(e.contains("código 1") && e.contains("no session"), "{e}");
        assert!(!e.contains("fora do ar"), "{e}");
        // Comando morto por sinal: o ssh também devolve 255, e o erro é do comando.
        let aborta = base.join("aborta");
        crate::teste_util::executavel(&aborta, "#!/bin/sh\necho 'what(): Invalid app ID: x' >&2\necho 'bash: line 1: 1630 Aborted' >&2\nexit 255\n");
        let e = executar_no_convidado(aborta.to_str().expect("texto"), 22201, "lomiri-app-launch x").expect_err("aborta");
        assert!(e.contains("Aborted") && !e.contains("fora do ar"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M8.1: executa no convidado via stub e recusa sem SSH.
    #[test]
    fn shell_executa_e_recusa() {
        let base = std::env::temp_dir().join(format!("ustudio-t6-shell-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let ssh = ssh_falso(&base);
        let saida = super::executar_no_convidado(ssh.to_str().expect("texto"), 22201, "ls /")
            .expect("executa");
        assert!(saida.contains("22201"), "porta: {saida}");
        assert!(saida.contains("ls /"), "comando: {saida}");
        let e =
            super::executar_no_convidado("/bin/inexistente-xyz", 22201, "ls").expect_err("sem ssh");
        assert!(e.contains("ssh"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Comando que não acaba no convidado vira erro em vez de prender o Console.
    #[test]
    fn ssh_com_teto_corta_comando_longo() {
        let base = std::env::temp_dir().join(format!("ustudio-ssh-teto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let ssh = base.join("ssh");
        crate::teste_util::executavel(&ssh, "#!/bin/sh\nsleep 60\n");
        let inicio = std::time::Instant::now();
        let e = super::ssh_com_teto_s(ssh.to_str().expect("texto"), &[], 1).expect_err("teto");
        assert!(e.contains("demorou"), "{e}");
        assert!(inicio.elapsed().as_secs() < 10, "cortou cedo");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T5: soltar `.click` instala pelo ssh (arquivo no stdin, `pkcon`) e
    /// abre o app pelo app-id que o `click info` devolve.
    #[test]
    fn instala_e_abre_click() {
        let base = std::env::temp_dir().join(format!("ustudio-t5-click-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let recebido = base.join("recebido");
        let ssh = base.join("ssh");
        crate::teste_util::executavel(&ssh, &format!(
            "#!/bin/sh\necho \"$@\" >> '{log}'\ncase \"$*\" in\n  *pkcon*) cat > '{rec}'; echo '{{\"name\": \"meuapp.eu\", \"version\": \"1.0.0\", \"hooks\": {{\"meuapp\": {{\"desktop\": \"m.desktop\"}}}}}}';;\n  *) echo abriu;;\nesac\n",
            log = base.join("chamadas").display(),
            rec = recebido.display()
        ));
        let click = base.join("meuapp.eu_1.0.0_all.click");
        std::fs::write(&click, b"bytes do click").expect("click");
        let id = super::instalar_click_em(ssh.to_str().expect("texto"), 22201, &click).expect("instala");
        assert_eq!(id, "meuapp.eu_meuapp_1.0.0");
        assert_eq!(std::fs::read(&recebido).expect("stdin"), b"bytes do click");
        let chamadas = std::fs::read_to_string(base.join("chamadas")).expect("chamadas");
        assert!(chamadas.contains("-p 22201"), "{chamadas}");
        assert!(chamadas.contains("lomiri-app-launch meuapp.eu_meuapp_1.0.0"), "{chamadas}");
        super::instalar_click_em(ssh.to_str().expect("texto"), 22201, &base.join("x.txt")).expect_err(".click");
        super::instalar_click_em(ssh.to_str().expect("texto"), 22201, &base.join("falta.click")).expect_err("ausente");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O app-id vem do manifesto do `.click` e vira comando no shell do
    /// emulador: nome com `;` ou espaço recusa sem rodar nada lá.
    #[test]
    fn click_com_nome_perigoso_nao_abre() {
        let base = std::env::temp_dir().join(format!("ustudio-click-mau-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let ssh = base.join("ssh");
        crate::teste_util::executavel(&ssh, &format!(
            "#!/bin/sh\necho \"$@\" >> '{log}'\ncase \"$*\" in\n  *pkcon*) cat > /dev/null; echo '{{\"name\": \"x; rm -rf ~\", \"version\": \"1\", \"hooks\": {{\"a\": {{\"desktop\": \"d\"}}}}}}';;\n  *) echo abriu;;\nesac\n",
            log = base.join("chamadas").display()
        ));
        let click = base.join("mau.click");
        std::fs::write(&click, b"x").expect("click");
        let e = super::instalar_click_em(ssh.to_str().expect("texto"), 22201, &click).expect_err("recusa");
        assert!(e.contains("nome inválido"), "{e}");
        let chamadas = std::fs::read_to_string(base.join("chamadas")).expect("chamadas");
        assert!(!chamadas.contains("lomiri-app-launch"), "{chamadas}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M10.1: o teto normaliza o pedido da ponte (0 vira 1, acima recorta).
    #[test]
    fn teto_leitura_normaliza() {
        assert_eq!(super::normalizar_n(0), 1);
        assert_eq!(super::normalizar_n(200), 200);
        assert_eq!(super::normalizar_n(99999), super::TETO_LEITURA);
    }
}
