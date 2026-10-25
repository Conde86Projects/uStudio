//! ▶ Rodar no alvo (T42): checa sintaxe e roda `clickable desktop`.
//!
//! Sem etapa de geração: roda exatamente os arquivos do disco. O processo
//! é destacado (não trava o Designer); o PID fica em `/tmp/ustudio-rodar.pid`
//! e a saída em `/tmp/ustudio-rodar.log`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::stage::{coletar_qml, nome_arquivo, EstadoCanvas};

/// Arquivo do PID do `clickable desktop` em execução.
const PID_ARQUIVO: &str = "/tmp/ustudio-rodar.pid";
/// Saída do `clickable desktop` (o Console lê daqui).
const LOG_ARQUIVO: &str = "/tmp/ustudio-rodar.log";

/// Caminho do log ativo (o Console faz a cauda).
#[must_use]
pub fn caminho_log() -> &'static str {
    LOG_ARQUIVO
}

/// Para o `clickable desktop` em execução (`"ok|parado (pid N)"`).
///
/// Processo já morto ou arquivo ausente viram erro em português; o
/// arquivo do PID sai de cena nos dois casos em que não há o que parar.
/// Zumbi conta como parado (está morto; só falta colher).
pub fn parar_em(pid_arquivo: &str) -> Result<String, String> {
    let texto = std::fs::read_to_string(pid_arquivo)
        .map_err(|_| "nada rodando no momento".to_string())?;
    let pid: u32 = texto
        .trim()
        .parse()
        .map_err(|_| format!("pid ilegível: {}", texto.trim()))?;
    if processo_morto(pid) {
        let _ = std::fs::remove_file(pid_arquivo);
        return Err(format!("já parou (processo {pid} morto)"));
    }
    Command::new("kill")
        .arg(pid.to_string())
        .output()
        .map_err(|e| format!("sinal: {e}"))?;
    for _ in 0..20 {
        if processo_morto(pid) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if !processo_morto(pid) {
        return Err(format!("processo {pid} não saiu"));
    }
    let _ = std::fs::remove_file(pid_arquivo);
    crate::processos::concluir_rodando(143, "parado pelo usuário");
    Ok(format!("parado (pid {pid})"))
}

/// Morto: sumiu do `/proc` ou virou zumbi (morto, só falta colher).
fn processo_morto(pid: u32) -> bool {
    let estado = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    if estado.is_empty() {
        return true;
    }
    estado
        .lines()
        .any(|l| l.starts_with("State:") && l.contains('Z'))
}

/// Para pelo `PRONTO` (`"ok|…"` ou `"erro: …"`).
pub fn parar() -> String {
    match parar_em(PID_ARQUIVO) {
        Ok(msg) => format!("ok|{msg}"),
        Err(e) => format!("erro: {e}"),
    }
}
/// Espera curta para falha imediata (2 s em fatias de 100 ms).
const ESPERA_FALHA: u32 = 20;

/// PID em execução (`None` quando ausente, ilegível ou morto).
fn pid_vivo() -> Option<u32> {
    let texto = std::fs::read_to_string(PID_ARQUIVO).ok()?;
    let pid: u32 = texto.trim().parse().ok()?;
    Path::new(&format!("/proc/{pid}")).exists().then_some(pid)
}

/// Linha do `erro de sintaxe na linha L, coluna C` (1 quando some).
fn extrair_linha(mensagem: &str) -> usize {
    mensagem
        .find("linha ")
        .and_then(|i| mensagem[i + 6..].split(',').next())
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(1)
}

/// Checa a sintaxe de todos os `.qml` (primeiro erro para).
///
/// `Err` é `"pagina|linha|mensagem"` (sintaxe) ou `"erro: causa"`.
pub fn checar_tudo(estado: &EstadoCanvas) -> Result<(), String> {
    use ustudio_core::qml_source::parse;
    let mut arquivos = coletar_qml(&estado.origem).map_err(|e| format!("erro: {e}"))?;
    arquivos.sort();
    for caminho in arquivos {
        let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("erro: ler: {e}"))?;
        if let Err(e) = parse(&caminho, &texto) {
            let mensagem = e.to_string();
            let linha = extrair_linha(&mensagem);
            let pagina = nome_arquivo(&caminho).unwrap_or_else(|_| "?".to_string());
            return Err(format!("{pagina}|{linha}|{mensagem}"));
        }
    }
    Ok(())
}

/// Roda `bin desktop` na raiz destacado (T42). Devolve o log.
///
/// Falha cedo (morto em 2 s) vira erro com a última linha da saída.
pub fn rodar_em(estado: &EstadoCanvas, bin: &str) -> Result<String, String> {
    checar_tudo(estado).map_err(|e| {
        if e.starts_with("erro: ") {
            e
        } else {
            format!("erro-sintaxe|{e}")
        }
    })?;
    if let Some(pid) = pid_vivo() {
        return Err(format!("erro: já rodando (pid {pid})"));
    }
    let raiz: PathBuf = estado
        .origem
        .parent()
        .map(Path::to_path_buf)
        .ok_or("erro: sem raiz do projeto".to_string())?;
    let log = std::fs::File::create(LOG_ARQUIVO).map_err(|e| format!("erro: log: {e}"))?;
    let mut filho = Command::new(bin)
        .arg("desktop")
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
                let cauda = ultimas_linhas(LOG_ARQUIVO, 3);
                let codigo = saida.code().map_or("sinal".to_string(), |c| c.to_string());
                let pasta = raiz.to_string_lossy().to_string();
                if let Ok(id) = crate::processos::iniciar(&format!("{bin} desktop"), &pasta) {
                    let fim = saida.code().unwrap_or(128);
                    let arq = crate::processos::caminho_registro().expect("caminho");
                    let _ = crate::processos::concluir_em(&arq, &id, fim, &cauda);
                }
                return Err(format!("erro: saiu cedo (código {codigo}): {cauda}"));
            }
        }
    }
    std::fs::write(PID_ARQUIVO, filho.id().to_string()).map_err(|e| format!("erro: pid: {e}"))?;
    let _ = crate::processos::iniciar(&format!("{bin} desktop"), &raiz.to_string_lossy());
    Ok(LOG_ARQUIVO.to_string())
}

/// Últimas linhas do arquivo (uma linha quando vazio/ilegível).
fn ultimas_linhas(caminho: &str, n: usize) -> String {
    let texto = std::fs::read_to_string(caminho).unwrap_or_default();
    let linhas: Vec<&str> = texto.lines().rev().take(n).collect();
    if linhas.is_empty() {
        return "sem saída".to_string();
    }
    linhas
        .into_iter()
        .rev()
        .map(sem_cor)
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Tira as sequências de cor do terminal (`ESC[..m`) de uma linha.
fn sem_cor(linha: &str) -> String {
    let mut limpo = String::with_capacity(linha.len());
    let mut letras = linha.chars().peekable();
    while let Some(c) = letras.next() {
        if c == '\x1b' && letras.peek() == Some(&'[') {
            for fim in letras.by_ref() {
                if fim.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        limpo.push(c);
    }
    limpo
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Desvia o registro de processos para pasta temporária (volta depois).
    /// A guardaMutex serializa com os outros desvios (env é global).
    fn desviar_registro(
        nome: &str,
    ) -> (
        PathBuf,
        Option<std::ffi::OsString>,
        std::sync::MutexGuard<'static, ()>,
    ) {
        let guarda = crate::processos::BLOQUEIO_CONFIG.lock().unwrap();
        let base =
            std::env::temp_dir().join(format!("ustudio-t42-reg-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta do registro");
        let antes = std::env::var_os("USTUDIO_CONFIG_DIR");
        std::env::set_var("USTUDIO_CONFIG_DIR", &base);
        (base, antes, guarda)
    }

    /// Devolve `USTUDIO_CONFIG_DIR` ao que era.
    fn voltar_registro(antes: Option<std::ffi::OsString>) {
        match antes {
            Some(v) => std::env::set_var("USTUDIO_CONFIG_DIR", v),
            None => std::env::remove_var("USTUDIO_CONFIG_DIR"),
        }
    }

    /// Copia a amostra para pasta temporária (igual ao `stage`, sem PRONTO).
    fn copia_amostra(nome: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("ustudio-t42-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let fonte = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample/qml");
        copiar(&fonte, &base).expect("copia a amostra");
        base
    }

    /// Copia a árvore (`qmldir` e o resto vão juntos).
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

    /// T42: amostra íntegra passa; `{{{` recusa com página e linha.
    #[test]
    fn checar_tudo_ok_e_quebra() {
        let origem = copia_amostra("checar");
        assert!(checar_tudo(&estado_em(origem.clone())).is_ok());
        std::fs::write(origem.join("pages/Ruim.qml"), "Page {\n{{{\n}\n").expect("página quebrada");
        let erro = checar_tudo(&estado_em(origem)).expect_err("quebra");
        assert!(erro.starts_with("Ruim.qml|2|"), "{erro}");
    }

    /// M7.4: parar mata o dorminhoco, limpa o pid e libera nova execução.
    #[test]
    fn parar_mata_e_limpa() {
        let (reg, antes, _guarda) = desviar_registro("parar");
        let base = std::env::temp_dir().join(format!("ustudio-t42-parar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let pidf = base.join("rodar.pid");
        let mut filho = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .expect("dorme");
        let pid = filho.id();
        std::fs::write(&pidf, pid.to_string()).expect("pid");
        let msg = super::parar_em(pidf.to_str().expect("texto")).expect("para");
        assert!(msg.contains(&format!("pid {pid}")), "{msg}");
        assert!(!pidf.exists(), "pid sai de cena");
        let _ = filho.try_wait();
        let _ = std::fs::remove_dir_all(&base);
        voltar_registro(antes);
        let _ = std::fs::remove_dir_all(&reg);
    }

    /// M8.1: rodar e parar registram início e fim no Console.
    #[test]
    fn gancho_registra_rodar_e_parar() {
        let (reg, antes, _guarda) = desviar_registro("gancho");
        let base =
            std::env::temp_dir().join(format!("ustudio-t42-gancho-bins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let dorme = base.join("dorme");
        std::fs::write(&dorme, "#!/bin/sh\nsleep 30\n").expect("script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = std::fs::metadata(&dorme).expect("meta").permissions();
            perm.set_mode(0o755);
            std::fs::set_permissions(&dorme, perm).expect("x");
        }
        let origem = copia_amostra("gancho");
        let arq = reg.join("console-processos.jsonl");
        super::rodar_em(&estado_em(origem), dorme.to_str().expect("texto")).expect("despacha");
        let itens = crate::processos::listar_em(&arq, 10);
        assert_eq!(itens.len(), 1, "{itens:?}");
        assert_eq!(crate::processos::estado(&itens[0]), "rodando");
        super::parar_em(PID_ARQUIVO).expect("para");
        let itens = crate::processos::listar_em(&arq, 10);
        assert_eq!(crate::processos::estado(&itens[0]), "falhou (143)");
        voltar_registro(antes);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&reg);
    }

    /// M7.4: sem arquivo ou processo morto viram erro limpo em português.
    #[test]
    fn parar_sem_nada_e_morto() {
        let base = std::env::temp_dir().join(format!("ustudio-t42-parar2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let pidf = base.join("rodar.pid");
        let e = super::parar_em(pidf.to_str().expect("texto")).expect_err("sem arquivo");
        assert!(e.contains("nada rodando"), "{e}");
        // PID impossível (acima do pid_max): morto, arquivo removido.
        std::fs::write(&pidf, u32::MAX.to_string()).expect("pid morto");
        let e = super::parar_em(pidf.to_str().expect("texto")).expect_err("morto");
        assert!(e.contains("já parou"), "{e}");
        assert!(!pidf.exists(), "pid morto sai de cena");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T42: binário ausente recusa explicando.
    #[test]
    fn rodar_recusa_sem_bin() {
        let origem = copia_amostra("sem-bin");
        let erro = rodar_em(&estado_em(origem), "/bin/inexistente-xyz").expect_err("sem bin");
        assert!(erro.starts_with("erro: sem "), "{erro}");
    }

    /// T42: a cauda do log chega à barra sem os códigos de cor do
    /// terminal (o clickable pinta as mensagens com ESC[..m).
    #[test]
    fn cauda_sem_codigos_de_cor() {
        let arq = std::env::temp_dir().join(format!("ustudio-cauda-{}", std::process::id()));
        std::fs::write(
            &arq,
            "\x1b[91mThe project config file contains invalid fields!\x1b[0m\n\x1b[91m'pure-qml' is not one of ['pure']\x1b[0m\n",
        )
        .expect("log");
        let cauda = ultimas_linhas(arq.to_str().expect("texto"), 3);
        assert_eq!(
            cauda,
            "The project config file contains invalid fields! / 'pure-qml' is not one of ['pure']"
        );
        let _ = std::fs::remove_file(&arq);
    }

    /// T42: despacha destacado; saída cedo vira erro com a cauda.
    #[test]
    fn rodar_despacha_e_falha_cedo() {
        let (reg, antes, _guarda) = desviar_registro("despacha");
        let base = std::env::temp_dir().join(format!("ustudio-t42-bins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let dorme = base.join("dorme");
        std::fs::write(&dorme, "#!/bin/sh\nsleep 30\n").expect("script");
        let cai = base.join("cai");
        std::fs::write(&cai, "#!/bin/sh\necho quebrou-tudo\nexit 3\n").expect("script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for bin in [&dorme, &cai] {
                let mut perm = std::fs::metadata(bin).expect("meta").permissions();
                perm.set_mode(0o755);
                std::fs::set_permissions(bin, perm).expect("x");
            }
        }
        let origem = copia_amostra("despacha");
        let log =
            rodar_em(&estado_em(origem.clone()), dorme.to_str().expect("texto")).expect("despacha");
        assert_eq!(log, LOG_ARQUIVO);
        let pid: u32 = std::fs::read_to_string(PID_ARQUIVO)
            .expect("pid")
            .trim()
            .parse()
            .expect("número");
        assert!(Path::new(&format!("/proc/{pid}")).exists(), "vivo");
        let _ = std::process::Command::new("kill")
            .arg(pid.to_string())
            .output();
        let _ = std::fs::remove_file(PID_ARQUIVO);
        let erro =
            rodar_em(&estado_em(origem), cai.to_str().expect("texto")).expect_err("cai cedo");
        assert!(
            erro.contains("código 3") && erro.contains("quebrou-tudo"),
            "{erro}"
        );
        let _ = std::fs::remove_dir_all(&base);
        voltar_registro(antes);
        let _ = std::fs::remove_dir_all(&reg);
    }
}
