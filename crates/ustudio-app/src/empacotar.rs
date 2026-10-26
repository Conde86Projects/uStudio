//! Empacotar In-App (M15.1): roda `clickable build` destacado.
//!
//! Espelho do Rodar para empacotamento: checa a sintaxe, despacha o build
//! sem travar o Designer e o Console faz a cauda do log. O PID fica em
//! `/tmp/ustudio-empacotar.pid` e a saída em `/tmp/ustudio-empacotar.log`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::stage::EstadoCanvas;

/// Arquivo do PID do `clickable build` em execução.
const PID_ARQUIVO: &str = "/tmp/ustudio-empacotar.pid";
/// Saída do `clickable build` (o Console lê daqui).
const LOG_ARQUIVO: &str = "/tmp/ustudio-empacotar.log";

/// Caminho do log ativo (o Console faz a cauda).
#[must_use]
pub fn caminho_log() -> &'static str {
    LOG_ARQUIVO
}

/// Para o `clickable build` em execução (`"ok|parado (pid N)"`).
///
/// Processo já morto ou arquivo ausente viram erro em português; o
/// arquivo do PID sai de cena nos dois casos em que não há o que parar.
pub fn parar_em(pid_arquivo: &str) -> Result<String, String> {
    let texto = std::fs::read_to_string(pid_arquivo)
        .map_err(|_| "nada empacotando no momento".to_string())?;
    let pid: u32 = texto
        .trim()
        .parse()
        .map_err(|_| format!("pid ilegível: {}", texto.trim()))?;
    if crate::rodar::processo_morto(pid) {
        let _ = std::fs::remove_file(pid_arquivo);
        return Err(format!("já parou (processo {pid} morto)"));
    }
    // Solta o PID antes do sinal: o vigia vê que não é mais dele e não
    // avisa "pronto" de um build parado de propósito.
    let _ = std::fs::remove_file(pid_arquivo);
    let devolver = || {
        let _ = std::fs::write(pid_arquivo, pid.to_string());
    };
    if let Err(e) = Command::new("kill").arg(pid.to_string()).output() {
        devolver();
        return Err(format!("sinal: {e}"));
    }
    for _ in 0..20 {
        if crate::rodar::processo_morto(pid) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if !crate::rodar::processo_morto(pid) {
        devolver();
        return Err(format!("processo {pid} não saiu"));
    }
    crate::processos::concluir_rodando(143, "parado pelo usuário");
    Ok(format!("parado (pid {pid})"))
}

/// Para pelo `PRONTO` (`"ok|…"` ou `"erro: …"`).
pub fn parar() -> String {
    match parar_em(PID_ARQUIVO) {
        Ok(msg) => format!("ok|{msg}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Comando do empacotar para o `sh -c`: build na raiz do projeto.
#[must_use]
pub fn comando_empacotar(bin: &str) -> String {
    let bin = format!("'{}'", bin.replace('\'', "'\\''"));
    format!("exec {bin} build")
}

/// Espera curta para falha imediata (2 s em fatias de 100 ms).
const ESPERA_FALHA: u32 = 20;

/// PID em execução (`None` quando ausente, ilegível ou morto).
fn pid_vivo() -> Option<u32> {
    let texto = std::fs::read_to_string(PID_ARQUIVO).ok()?;
    let pid: u32 = texto.trim().parse().ok()?;
    (!crate::rodar::processo_morto(pid)).then_some(pid)
}

/// Aviso do build que terminou sozinho (código e cauda), lido uma vez.
static PRONTO: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Estado do empacotar para a tela: `"empacotando"`,
/// `"pronto|código|cauda"` (uma vez, depois que o build termina) ou `""`.
pub fn estado() -> String {
    if pid_vivo().is_some() {
        return "empacotando".to_string();
    }
    PRONTO
        .lock()
        .ok()
        .and_then(|mut f| f.take())
        .unwrap_or_default()
}

/// Espera o build terminar (colhe o processo, sem zumbi): limpa o PID,
/// registra o fim e deixa o aviso para a tela.
fn vigiar(mut filho: std::process::Child) {
    let pid = filho.id();
    std::thread::spawn(move || {
        let codigo = filho.wait().ok().and_then(|s| s.code()).unwrap_or(143);
        let ainda_nosso = std::fs::read_to_string(PID_ARQUIVO)
            .map(|t| t.trim() == pid.to_string())
            .unwrap_or(false);
        if !ainda_nosso {
            return; // parado de propósito (ou trocado): nada a avisar
        }
        let _ = std::fs::remove_file(PID_ARQUIVO);
        let cauda = crate::rodar::ultimas_linhas(LOG_ARQUIVO, 1);
        crate::processos::concluir_rodando(codigo, &cauda);
        if let Ok(mut f) = PRONTO.lock() {
            *f = Some(format!("pronto|{codigo}|{cauda}"));
        }
    });
}

/// Empacota com `bin build` na raiz destacado (M15.1). Devolve o log.
///
/// Falha cedo (morto em 2 s) vira erro com a última linha da saída.
pub fn empacotar_em(estado: &EstadoCanvas, bin: &str) -> Result<String, String> {
    crate::rodar::checar_tudo(estado).map_err(|e| {
        if e.starts_with("erro: ") {
            e
        } else {
            format!("erro-sintaxe|{e}")
        }
    })?;
    if let Some(pid) = pid_vivo() {
        return Err(format!("erro: já empacotando (pid {pid})"));
    }
    let raiz: PathBuf = estado
        .origem
        .parent()
        .map(Path::to_path_buf)
        .ok_or("erro: sem raiz do projeto".to_string())?;
    let log = std::fs::File::create(LOG_ARQUIVO).map_err(|e| format!("erro: log: {e}"))?;
    if !crate::rodar::tem_bin(bin) {
        return Err(format!("erro: sem {bin}: instale o clickable"));
    }
    let mut filho = Command::new("sh")
        .arg("-c")
        .arg(comando_empacotar(bin))
        .current_dir(&raiz)
        .stdin(Stdio::null())
        .stdout(Stdio::from(
            log.try_clone().map_err(|e| format!("erro: log: {e}"))?,
        ))
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|_| format!("erro: sem {bin}: instale o clickable"))?;
    for _ in 0..ESPERA_FALHA {
        std::thread::sleep(std::time::Duration::from_millis(100));
        match filho
            .try_wait()
            .map_err(|e| format!("erro: esperar: {e}"))?
        {
            None => {} // vivo por enquanto: continua observando
            Some(saida) => {
                let cauda = crate::rodar::ultimas_linhas(LOG_ARQUIVO, 3);
                let codigo = saida.code().map_or("sinal".to_string(), |c| c.to_string());
                let pasta = raiz.to_string_lossy().to_string();
                if let Ok(id) = crate::processos::iniciar(&format!("{bin} build"), &pasta) {
                    let fim = saida.code().unwrap_or(128);
                    let arq = crate::processos::caminho_registro().expect("caminho");
                    let _ = crate::processos::concluir_em(&arq, &id, fim, &cauda);
                }
                return Err(format!("erro: saiu cedo (código {codigo}): {cauda}"));
            }
        }
    }
    std::fs::write(PID_ARQUIVO, filho.id().to_string()).map_err(|e| format!("erro: pid: {e}"))?;
    if let Ok(mut f) = PRONTO.lock() {
        *f = None;
    }
    let _ = crate::processos::iniciar(&format!("{bin} build"), &raiz.to_string_lossy());
    vigiar(filho);
    Ok(LOG_ARQUIVO.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    use crate::stage::EstadoCanvas;

    /// Os despachos partilham pid/log/aviso: um de cada vez (como o
    /// `BLOQUEIO_CONFIG` do registro e o `SERIE` do stage).
    static BLOQUEIO: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Copia a amostra para pasta temporária (igual ao `stage`, sem PRONTO).
    fn copia_amostra(nome: &str) -> PathBuf {
        let base =
            std::env::temp_dir().join(format!("ustudio-t15-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let fonte =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample/qml");
        copiar(&fonte, &base).expect("copia a amostra");
        base
    }

    /// Copia a árvore.
    fn copiar(origem: &Path, destino: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(destino)?;
        for entrada in std::fs::read_dir(origem)? {
            let caminho = entrada?.path();
            let alvo = destino.join(caminho.file_name().expect("nome"));
            if caminho.is_dir() {
                copiar(&caminho, &alvo)?;
            } else {
                std::fs::copy(&caminho, &alvo)?;
            }
        }
        Ok(())
    }

    /// Estado mínimo para checar (sem staging).
    fn estado_em(origem: PathBuf) -> EstadoCanvas {
        let sessao = crate::sessao::SessaoEdicao::abrir(&origem).expect("sessão");
        EstadoCanvas {
            versao: 0,
            origem,
            pagina: "qml/pages/LoginPage.qml".to_string(),
            mapa: HashMap::new(),
            todos: Vec::new(),
            alvos: HashMap::new(),
            sessao,
        }
    }

    /// Script executável com o conteúdo dado.
    fn stub(nome: &str, corpo: &str) -> PathBuf {
        let base =
            std::env::temp_dir().join(format!("ustudio-t15-bins-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let arq = base.join(nome);
        std::fs::write(&arq, corpo).expect("script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = std::fs::metadata(&arq).expect("meta").permissions();
            perm.set_mode(0o755);
            std::fs::set_permissions(&arq, perm).expect("x");
        }
        arq
    }

    /// M15.1: stub que empacota com sucesso — log gravado, aviso `pronto`.
    #[test]
    fn empacota_com_stub_e_avisa_pronto() {
        let _bloqueio = BLOQUEIO.lock().unwrap();
        // Dorme além da janela de falha imediata (2 s) e sai zerado.
        let ok = stub("ok", "#!/bin/sh\nsleep 3\necho build-ok\n");
        let origem = copia_amostra("ok");
        let log = super::empacotar_em(&estado_em(origem), ok.to_str().expect("texto"))
            .expect("despacha");
        assert_eq!(log, super::LOG_ARQUIVO);
        let mut estado = String::new();
        for _ in 0..50 {
            estado = super::estado();
            if estado.starts_with("pronto|") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(estado.starts_with("pronto|0|"), "{estado}");
        assert!(estado.contains("build-ok"), "{estado}");
        let cauda = std::fs::read_to_string(super::LOG_ARQUIVO).expect("log");
        assert!(cauda.contains("build-ok"), "{cauda}");
    }

    /// M15.1: binário ausente recusa explicando, sem despachar nada.
    #[test]
    fn empacotar_recusa_sem_bin() {
        let _bloqueio = BLOQUEIO.lock().unwrap();
        let origem = copia_amostra("sem-bin");
        let erro =
            super::empacotar_em(&estado_em(origem), "/bin/inexistente-xyz").expect_err("sem bin");
        assert!(erro.starts_with("erro: sem "), "{erro}");
    }

    /// M15.1: build que morre cedo vira erro com código e cauda.
    #[test]
    fn empacotar_falha_cedo() {
        let _bloqueio = BLOQUEIO.lock().unwrap();
        let cai = stub("cai", "#!/bin/sh\necho quebrou-tudo\nexit 3\n");
        let origem = copia_amostra("falha");
        let erro = super::empacotar_em(&estado_em(origem), cai.to_str().expect("texto"))
            .expect_err("morre cedo");
        assert!(erro.contains("saiu cedo (código 3)"), "{erro}");
        assert!(erro.contains("quebrou-tudo"), "{erro}");
    }
}
