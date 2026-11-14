//! Console (T6): cauda do log em tempo real e a resolução
//! `arquivo:linha → objeto` do fluxo 9.
//!
//! O clique não adivinha: `extrair_referencia` tira `Arq.qml:linha` do texto,
//! `ir_para` valida contra `qml/pages`, abre a página se preciso e devolve a
//! chave que o canvas seleciona (`codigo_objeto` = objeto mais interno).

use std::path::Path;

/// Tira `Arq.qml:linha` da linha de log (`None` = sem referência).
///
/// Vale o exemplo do fluxo 9:
/// `qml/pages/LoginPage.qml:15: ReferenceError: Theme is not defined`
/// → `("LoginPage.qml", 15)`.
pub fn extrair_referencia(texto: &str) -> Option<(String, usize)> {
    let fim = texto.find(".qml:")? + ".qml".len();
    let antes = &texto[..fim];
    let inicio = antes
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || "_-.".contains(c)))
        .map(|i| i + 1)
        .unwrap_or(0);
    let arquivo = &antes[inicio..];
    if arquivo.strip_suffix(".qml").is_none_or(str::is_empty) {
        return None;
    }
    let depois = &texto[fim..];
    let (_, digitos) = depois.split_once(':').unwrap_or(("", ""));
    let fim_num = digitos
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digitos.len());
    if fim_num == 0 {
        return None;
    }
    let linha: usize = digitos[..fim_num].parse().ok()?;
    if linha == 0 {
        return None;
    }
    let base = arquivo.rsplit('/').next().unwrap_or(arquivo).to_string();
    Some((base, linha))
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
        return Err("ssh: convidado fora do ar (ligue o dispositivo)".to_string());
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
        return Err("ssh: convidado fora do ar (ligue o dispositivo)".to_string());
    }
    let mut texto = String::from_utf8_lossy(&saida.stdout).to_string();
    texto.push_str(&String::from_utf8_lossy(&saida.stderr));
    if texto.chars().count() > 8000 {
        let cauda: String = texto.chars().rev().take(8000).collect();
        texto = cauda.chars().rev().collect();
    }
    Ok(texto)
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
    [
        "-p", &porta.to_string(), "-o", "BatchMode=yes", "-o", "ConnectTimeout=5",
        "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null", "phablet@127.0.0.1",
    ]
    .iter()
    .map(|a| (*a).to_string())
    .collect()
}

/// Comando remoto da instalação: o `.click` chega pelo stdin; o `click info`
/// devolve o manifesto (JSON) para achar o app-id.
pub const INSTALAR_REMOTO: &str = "f=/tmp/ustudio-instalar.click; cat > $f && \
    pkcon install-local --allow-untrusted -y $f >/dev/null && click info $f";

/// Instala o `.click` no convidado e abre o app (T5: soltar `.click`).
/// Devolve o app-id aberto (`pacote_app_versão`). O `ssh` é injetável.
pub fn instalar_click_em(ssh_bin: &str, porta: u16, click: &Path) -> Result<String, String> {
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
    let abriu = std::process::Command::new(ssh_bin)
        .args(args_ssh(porta))
        .arg(format!("lomiri-app-launch {app_id}"))
        .output()
        .map_err(|e| format!("ssh: sem {ssh_bin} ({e})"))?;
    if !abriu.status.success() {
        return Err(format!("instalou {app_id}, mas não abriu: {}", String::from_utf8_lossy(&abriu.stderr).trim()));
    }
    Ok(app_id)
}

/// Arquivo do histórico do Shell (`~/.config/ustudio/shell-historico`).
pub fn caminho_historico() -> Result<std::path::PathBuf, String> {
    let casa = std::env::var("HOME").map_err(|_| "sem pasta HOME".to_string())?;
    Ok(std::path::PathBuf::from(casa)
        .join(".config")
        .join("ustudio")
        .join("shell-historico"))
}

/// Guarda no histórico (sem repetir o último; máx 50; ignora vazio).
pub fn tocar_historico_em(arquivo: &std::path::Path, comando: &str) -> Vec<String> {
    // Uma linha por comando: quebra no meio viraria duas entradas.
    let comando = comando.trim().replace(['\n', '\r'], " ");
    let comando = comando.as_str();
    let mut hist = ler_historico_em(arquivo);
    if !comando.is_empty() && hist.first().map(String::as_str) != Some(comando) {
        hist.insert(0, comando.to_string());
        hist.truncate(50);
        if let Some(pai) = arquivo.parent() {
            let _ = std::fs::create_dir_all(pai);
        }
        let _ = crate::sessao::gravar_atomico(arquivo, &hist.join("\n"));
    }
    hist
}

/// Lê o histórico (mais novos primeiro; `[]` sem arquivo).
pub fn ler_historico_em(arquivo: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(arquivo)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// Teto absoluto de linhas por leitura (a ponte recorta aqui; o Console
/// pede 200 por atualização).
pub const TETO_LEITURA: usize = 500;

/// Normaliza o pedido da ponte (`0` vira 1, acima do teto recorta).
#[must_use]
pub fn normalizar_n(n: usize) -> usize {
    n.clamp(1, TETO_LEITURA)
}

/// Últimas `n` linhas do arquivo (tudo, quando tem menos).
///
/// Lê da cauda com janela deslizante (64 KiB, quadruplica até cobrir `n`
/// linhas): tempo e memória limitados pelo pedido, não pelo arquivo —
/// o poll de 1 s do Console não degrada com logs longos.
///
/// # Erros
///
/// Arquivo ilegível.
pub fn ler_cauda(caminho: &Path, n: usize) -> Result<Vec<String>, String> {
    use std::io::{Read, Seek, SeekFrom};
    let n = n.max(1);
    let tamanho = std::fs::metadata(caminho)
        .map_err(|e| format!("ler log: {e}"))?
        .len();
    let mut janela: u64 = 65536;
    loop {
        let parcial = tamanho > janela;
        let texto = if parcial {
            let mut f = std::fs::File::open(caminho).map_err(|e| format!("ler log: {e}"))?;
            f.seek(SeekFrom::End(-(janela as i64)))
                .map_err(|e| format!("ler log: {e}"))?;
            let mut buf = vec![0u8; janela as usize];
            f.read_exact(&mut buf)
                .map_err(|e| format!("ler log: {e}"))?;
            // O corte pode partir um char multi-byte: só afeta a primeira
            // linha, que é descartada abaixo por estar incompleta.
            String::from_utf8_lossy(&buf).into_owned()
        } else {
            std::fs::read_to_string(caminho).map_err(|e| format!("ler log: {e}"))?
        };
        let mut linhas: Vec<&str> = texto.lines().collect();
        if parcial {
            linhas.remove(0);
        }
        if linhas.len() >= n || !parcial {
            let corte = linhas.len().saturating_sub(n);
            return Ok(linhas[corte..].iter().map(|l| l.to_string()).collect());
        }
        janela = janela.saturating_mul(4);
    }
}

/// Resolve `pagina:linha` no objeto e abre a página se preciso (fluxo 9).
/// Devolve a chave (`us:Arq.qml#n`) para o canvas selecionar.
///
/// # Erros
///
/// Página fora de `qml/pages`, linha inválida, sessão ausente ou sem objeto.
pub fn ir_para(pagina: &str, linha: usize) -> Result<String, String> {
    if linha == 0 {
        return Err("linha inválida: 0".to_string());
    }
    if !pagina.ends_with(".qml") || pagina.contains(['/', '\\', '"', ':']) {
        return Err(format!("página inválida: {pagina}"));
    }
    let (origem, aberta) = {
        let guarda = crate::stage::PRONTO
            .get()
            .ok_or("sessão de edição ausente")?;
        let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
        (estado.origem.clone(), estado.pagina.clone())
    };
    let raiz = origem
        .parent()
        .map(std::path::Path::to_path_buf)
        .ok_or("sem raiz do projeto")?;
    let projeto = crate::projeto::abrir(&raiz).map_err(|e| format!("abrir: {e}"))?;
    if !projeto.paginas.iter().any(|p| p == pagina) {
        return Err(format!("página fora de qml/pages: {pagina}"));
    }
    if !aberta.ends_with(pagina) {
        crate::stage::abrir_pagina(&format!("qml/pages/{pagina}"))?;
    }
    crate::stage::codigo_objeto(linha)
}

/// Copia recursiva para os testes (T6 e cadeia M6.4 compartilham; fora dos
/// testes não há chamador).
#[cfg(test)]
pub(crate) fn copiar_dir(origem: &Path, destino: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destino)?;
    for entrada in std::fs::read_dir(origem)? {
        let caminho = entrada?.path();
        let alvo = destino.join(caminho.file_name().expect("nome"));
        if caminho.is_dir() {
            copiar_dir(&caminho, &alvo)?;
        } else {
            std::fs::copy(&caminho, &alvo)?;
        }
    }
    Ok(())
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

    /// M8.1: histórico sem repeteco do último, teto de 50, ignora vazio.
    #[test]
    fn shell_historico_sem_repeteco() {
        let base = std::env::temp_dir().join(format!("ustudio-t6-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let arq = base.join("hist");
        super::tocar_historico_em(&arq, "ls /");
        super::tocar_historico_em(&arq, "ls /");
        super::tocar_historico_em(&arq, "  ");
        super::tocar_historico_em(&arq, "uname -a");
        let hist = super::ler_historico_em(&arq);
        assert_eq!(hist, vec!["uname -a".to_string(), "ls /".to_string()]);
        for i in 0..60 {
            super::tocar_historico_em(&arq, &format!("cmd {i}"));
        }
        assert_eq!(super::ler_historico_em(&arq).len(), 50);
        let hist = super::tocar_historico_em(&arq, "echo a\necho b");
        assert_eq!(hist[0], "echo a echo b", "quebra de linha vira espaço");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T6: o exemplo do fluxo 9 resolve; ruído não.
    #[test]
    fn extrair_referencia_fluxo9() {
        let exemplo = "qml/pages/LoginPage.qml:15: ReferenceError: Theme is not defined";
        assert_eq!(
            extrair_referencia(exemplo),
            Some(("LoginPage.qml".to_string(), 15))
        );
        assert_eq!(
            extrair_referencia("erro em Main.qml:3: algo"),
            Some(("Main.qml".to_string(), 3))
        );
        assert_eq!(
            extrair_referencia("file:///a/b/Codigo.qml:42: x"),
            Some(("Codigo.qml".to_string(), 42))
        );
        for ruido in [
            "sem referência aqui",
            "LoginPage.qml sem linha",
            "LoginPage.qml:0: zero",
            "LoginPage.qml:: sem número",
            ".qml:5: sem nome",
        ] {
            assert_eq!(extrair_referencia(ruido), None, "{ruido}");
        }
    }

    /// Copia a `qml` da amostra para pasta temporária (o teste nunca escreve
    /// na amostra real: outro teste pode estar copiando ela em paralelo).
    fn copia_amostra_t6(nome: &str) -> PathBuf {
        let base = std::env::temp_dir().join(nome);
        let _ = std::fs::remove_dir_all(&base);
        let fonte =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra");
        copiar_dir(&fonte, &base).expect("copia a amostra");
        base.join("qml")
    }

    /// T6: `ir_para` resolve na página aberta, troca sozinho e recusa o resto.
    #[test]
    fn ir_para_resolve_e_troca() {
        let _guarda = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra_t6("ustudio-t6-origem");
        if crate::stage::PRONTO.get().is_none() {
            crate::stage::preparar(&origem, "qml/pages/LoginPage.qml").expect("prepara");
        } else {
            crate::stage::trocar_origem(&origem, "qml/pages/LoginPage.qml").expect("volta");
        }
        // Linha 31 = `color:` dentro do `enterButton` (o exemplo do fluxo 9
        // com a linha 15 é de uma versão antiga do arquivo).
        let chave = ir_para("LoginPage.qml", 31).expect("resolve");
        assert!(chave.starts_with("us:LoginPage.qml#"), "{chave}");
        let rotulo = crate::stage::descrever_chave(&chave).unwrap_or_default();
        assert!(rotulo.contains("enterButton"), "{rotulo} <- {chave}");
        assert!(crate::stage::criar("Outra.qml").starts_with("ok|"));
        let chave2 = ir_para("Outra.qml", 5).expect("outra");
        assert!(chave2.starts_with("us:Outra.qml#"), "{chave2}");
        assert!(crate::stage::apagar("Outra.qml").starts_with("ok|"));
        let chave3 = ir_para("LoginPage.qml", 31).expect("volta");
        assert!(chave3.starts_with("us:LoginPage.qml#"), "{chave3}");
        ir_para("LoginPage.qml", 0).expect_err("linha zero");
        ir_para("../fora.qml", 1).expect_err("fora");
        ir_para("Fantasma.qml", 1).expect_err("fora do registro");
        let _ = std::fs::remove_dir_all(origem.parent().expect("base"));
    }

    /// M10.1: o teto normaliza o pedido da ponte (0 vira 1, acima recorta).
    #[test]
    fn teto_leitura_normaliza() {
        assert_eq!(super::normalizar_n(0), 1);
        assert_eq!(super::normalizar_n(200), 200);
        assert_eq!(super::normalizar_n(99999), super::TETO_LEITURA);
    }

    /// M10.1: 50k linhas com orçamento (trava throughput + memória).
    #[test]
    fn ler_cauda_50k_orcamento() {
        let base = std::env::temp_dir().join(format!("ustudio-t6-50k-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("base");
        let arq = base.join("carga.log");
        let mut texto = String::new();
        for i in 0..50_000 {
            use std::fmt::Write as _;
            writeln!(
                texto,
                "2026-10-25T12:00:00 INFO [fluxo{}] linha {i} xxxxxxxxxxxxxxxxxxxx",
                i % 7
            )
            .expect("linha");
        }
        std::fs::write(&arq, &texto).expect("log");
        let antes = std::time::Instant::now();
        let cauda = super::ler_cauda(&arq, 200).expect("corta 50k");
        let gasto = antes.elapsed();
        assert_eq!(cauda.len(), 200, "tamanho");
        assert!(
            cauda[199].contains("linha 49999"),
            "última: {:?}",
            cauda[199]
        );
        assert!(cauda[0].contains("linha 49800"), "primeira: {:?}", cauda[0]);
        assert!(
            gasto.as_millis() < 100,
            "orçamento 100ms estourado (15x sobre os 6,6ms medidos): {gasto:?}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T6: cauda corta por baixo; arquivo ausente explica.
    #[test]
    fn ler_cauda_corta() {
        let base = std::env::temp_dir().join("ustudio-t6-cauda");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("base");
        let arq = base.join("saida.log");
        std::fs::write(&arq, "um\ndois\ntrês\n").expect("log");
        assert_eq!(ler_cauda(&arq, 2).expect("corta"), vec!["dois".to_string(), "três".to_string()]);
        assert_eq!(ler_cauda(&arq, 99).expect("tudo").len(), 3);
        ler_cauda(&base.join("sem.log"), 10).expect_err("ausente");
        let _ = std::fs::remove_dir_all(&base);
    }
}
