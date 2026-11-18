//! Registro dos processos do Console (M8.1, aba Comandos).
//!
//! Cada processo que o uStudio roda (`▶ Rodar`, downloads, reexecuções)
//! entra aqui com comando, pasta, duração e saída resumida. Arquivo próprio
//! (`~/.config/ustudio/console-processos.jsonl`, um JSON por linha) para
//! durar entre sessões.

/// Um processo registrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registro {
    /// Identificador (`millis-seq`).
    pub id: String,
    /// Linha de comando como rodada.
    pub comando: String,
    /// Pasta onde rodou.
    pub pasta: String,
    /// Início em millis desde a época.
    pub inicio_ms: u64,
    /// Fim em millis (`0` = ainda rodando).
    pub fim_ms: u64,
    /// Código de saída (`None` = rodando).
    pub codigo: Option<i32>,
    /// Saída resumida (últimas linhas, sem quebras).
    pub resumo: String,
}

/// Duração legível (`"3 s"`, `"2 min"`, `"…" rodando`).
pub fn duracao(r: &Registro) -> String {
    if r.fim_ms == 0 {
        return "… rodando".to_string();
    }
    let s = r.fim_ms.saturating_sub(r.inicio_ms) / 1000;
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else {
        format!("{} h", s / 3600)
    }
}

/// Estado (`"rodando"`, `"ok"`, `"falhou (N)"`).
pub fn estado(r: &Registro) -> String {
    match r.codigo {
        None => "rodando".to_string(),
        Some(0) => "ok".to_string(),
        Some(c) => format!("falhou ({c})"),
    }
}

/// Caminho do arquivo (`~/.config/ustudio/console-processos.jsonl`).
pub fn caminho() -> Result<std::path::PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "sem HOME para o registro".to_string())?;
    Ok(home.join(".config/ustudio/console-processos.jsonl"))
}

/// Millis desde a época (`0` sem relógio).
fn agora_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Uma linha JSON do registro.
fn para_json(r: &Registro) -> String {
    serde_json::json!({
        "id": r.id,
        "comando": r.comando,
        "pasta": r.pasta,
        "inicio_ms": r.inicio_ms,
        "fim_ms": r.fim_ms,
        "codigo": r.codigo,
        "resumo": r.resumo,
    })
    .to_string()
}

/// Interpreta uma linha (`None` fora do formato que gravamos). Controle cru
/// vira espaço: versões antigas gravavam a saída do build sem escapá-lo.
fn ler_linha(linha: &str) -> Option<Registro> {
    let limpa = linha.replace(char::is_control, " ");
    let v: serde_json::Value = serde_json::from_str(&limpa).ok()?;
    let texto = |c: &str| v.get(c)?.as_str().map(str::to_string);
    Some(Registro {
        id: texto("id")?,
        comando: texto("comando")?,
        pasta: texto("pasta")?,
        inicio_ms: v.get("inicio_ms")?.as_u64()?,
        fim_ms: v.get("fim_ms")?.as_u64()?,
        codigo: match v.get("codigo")? {
            serde_json::Value::Null => None,
            n => Some(i32::try_from(n.as_i64()?).ok()?),
        },
        resumo: texto("resumo")?,
    })
}

/// Trava entre processos e janelas (`<registro>.lock`): quem lê, muda e
/// reescreve o arquivo (concluir, podar) ou acrescenta uma linha não pisa em
/// quem faz o mesmo ao mesmo tempo. Solta ao sair do escopo.
struct Trava(std::fs::File);

fn travar(arquivo: &std::path::Path) -> Result<Trava, String> {
    if let Some(pai) = arquivo.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("criar pasta: {e}"))?;
    }
    let trava = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(arquivo.with_extension("jsonl.lock"))
        .map_err(|e| format!("trava do registro: {e}"))?;
    trava.lock().map_err(|e| format!("trava do registro: {e}"))?;
    Ok(Trava(trava))
}

impl Drop for Trava {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

fn gravar_linha(arquivo: &std::path::Path, r: &Registro) -> Result<(), String> {
    let _trava = travar(arquivo)?;
    let linha = format!("{}\n", para_json(r));
    use std::io::Write as _;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(arquivo)
        .and_then(|mut a| a.write_all(linha.as_bytes()))
        .map_err(|e| format!("gravar registro: {e}"))
}

fn ler_todos(arquivo: &std::path::Path) -> Vec<Registro> {
    match std::fs::read_to_string(arquivo) {
        Ok(texto) => texto.lines().filter_map(ler_linha).collect(),
        Err(_) => Vec::new(),
    }
}

/// Contador do id (processo + millis bastam na prática).
static SEQUENCIA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Registra o início; devolve o id. Falha de disco vira erro em português.
pub fn iniciar_em(arquivo: &std::path::Path, comando: &str, pasta: &str) -> Result<String, String> {
    let seq = SEQUENCIA.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let id = format!("{}-{}-{}", agora_ms(), std::process::id(), seq);
    gravar_linha(
        arquivo,
        &Registro {
            id: id.clone(),
            comando: comando.to_string(),
            pasta: pasta.to_string(),
            inicio_ms: agora_ms(),
            fim_ms: 0,
            codigo: None,
            resumo: String::new(),
        },
    )?;
    Ok(id)
}

/// Registra o fim (`false` quando o id não existe).
pub fn concluir_em(
    arquivo: &std::path::Path,
    id: &str,
    codigo: i32,
    resumo: &str,
) -> Result<bool, String> {
    let _trava = travar(arquivo)?;
    let mut itens = ler_todos(arquivo);
    let algum = itens.iter_mut().find(|r| r.id == id);
    let Some(r) = algum else {
        return Ok(false);
    };
    r.fim_ms = agora_ms();
    r.codigo = Some(codigo);
    r.resumo = resumir(resumo);
    reescrever(arquivo, &itens)
}

/// Últimos `n` (mais novos primeiro; `[]` sem arquivo ou ilegível).
pub fn listar_em(arquivo: &std::path::Path, n: usize) -> Vec<Registro> {
    let mut itens = ler_todos(arquivo);
    itens.reverse();
    itens.truncate(n);
    itens
}

/// Mantém só os últimos 200 (devolve quantos saíram).
pub fn podar_em(arquivo: &std::path::Path) -> usize {
    let Ok(_trava) = travar(arquivo) else {
        return 0;
    };
    let itens = ler_todos(arquivo);
    if itens.len() <= 200 {
        return 0;
    }
    let saidos = itens.len() - 200;
    if reescrever(arquivo, &itens[saidos..]).is_err() {
        return 0;
    }
    saidos
}

/// Reescreve o arquivo inteiro (concluir/podar); `true` quando gravou.
fn reescrever(arquivo: &std::path::Path, itens: &[Registro]) -> Result<bool, String> {
    if let Some(pai) = arquivo.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("criar pasta: {e}"))?;
    }
    let texto: String = itens.iter().map(|r| format!("{}\n", para_json(r))).collect();
    let tmp = arquivo.with_extension("jsonl.tmp");
    std::fs::write(&tmp, &texto)
        .and_then(|_| std::fs::rename(&tmp, arquivo))
        .map_err(|e| format!("gravar registro: {e}"))?;
    Ok(true)
}

/// Últimas linhas sem quebras (resumo de uma linha, até 500 caracteres).
fn resumir(saida: &str) -> String {
    let uma_linha: Vec<&str> = saida.lines().collect();
    let cauda: Vec<&&str> = uma_linha.iter().rev().take(5).collect();
    let mut texto: String = cauda
        .into_iter()
        .rev()
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join(" / ");
    if texto.chars().count() > 500 {
        texto = texto.chars().take(500).collect();
    }
    texto
}

/// Linha da ponte (`"id|comando|pasta|duracao|estado|resumo"`).
pub fn para_linha(r: &Registro) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}",
        r.id,
        sem_barra(&r.comando),
        sem_barra(&r.pasta),
        duracao(r),
        estado(r),
        sem_barra(&r.resumo),
    )
}

/// O protocolo separa por `|`: achata o separador que vier no texto.
fn sem_barra(texto: &str) -> String {
    texto.replace('|', "/")
}

/// Roda de novo (`sh -c` na pasta, teto 120 s): devolve `(código, saída)`.
/// Falha de spawn, saída ou teto viram erro em português.
pub fn reexecutar_em(comando: &str, pasta: &str) -> Result<(i32, String), String> {
    reexecutar_com_teto(comando, pasta, 120)
}

/// Variante testável do `reexecutar_em` com teto em segundos.
pub fn reexecutar_com_teto(
    comando: &str,
    pasta: &str,
    teto_s: u64,
) -> Result<(i32, String), String> {
    let teto = teto_s.clamp(1, 600).to_string();
    let saida = std::process::Command::new("timeout")
        .arg(teto)
        .arg("sh")
        .arg("-c")
        .arg(comando)
        .current_dir(pasta)
        .output()
        .map_err(|e| format!("rodar de novo: sem shell ({e})"))?;
    let mut texto = String::from_utf8_lossy(&saida.stdout).to_string();
    texto.push_str(&String::from_utf8_lossy(&saida.stderr));
    if texto.chars().count() > 8000 {
        let cauda: String = texto.chars().rev().take(8000).collect();
        texto = cauda.chars().rev().collect();
    }
    match saida.status.code() {
        Some(124) => Err(format!("rodar de novo: demorou demais (teto {teto_s} s)")),
        Some(c) => Ok((c, texto)),
        None => {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt as _;
                if let Some(s) = saida.status.signal() {
                    return Ok((128 + s, texto));
                }
            }
            Ok((1, texto))
        }
    }
}

/// Trava dos testes que desviam `USTUDIO_CONFIG_DIR` (env é global) e de
/// todo teste que escreve no registro sem desviar (despachos do Empacotar):
/// sem ela, o despacho cai no desvio alheio e o dono lê item estranho.
/// Fica fora de `#[cfg(test)]` porque os testes do app (outro crate) a usam.
#[doc(hidden)]
pub static BLOQUEIO_CONFIG: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Arquivo do registro (`~/.config/ustudio/console-processos.jsonl`).
/// `USTUDIO_CONFIG_DIR` desvia a pasta (testes do gancho do Rodar).
pub fn caminho_registro() -> Result<std::path::PathBuf, String> {
    Ok(pasta_config()?.join("console-processos.jsonl"))
}

/// Pasta de configuração do uStudio (`~/.config/ustudio`; `USTUDIO_CONFIG_DIR` a desvia).
pub fn pasta_config() -> Result<std::path::PathBuf, String> {
    std::env::var_os("USTUDIO_CONFIG_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|casa| std::path::PathBuf::from(casa).join(".config").join("ustudio")))
        .ok_or("sem pasta HOME".to_string())
}

/// Atalho com o caminho padrão (gancho do Rodar e ponte).
pub fn iniciar(comando: &str, pasta: &str) -> Result<String, String> {
    let arq = caminho_registro()?;
    let id = iniciar_em(&arq, comando, pasta)?;
    podar_em(&arq);
    Ok(id)
}

/// Conclui o `rodando` mais novo do subcomando (`desktop`, `build`): o fim
/// do Rodar não pode fechar o registro do Empacotar. `false` sem rodando.
pub fn concluir_rodando(subcomando: &str, codigo: i32, resumo: &str) -> bool {
    let Ok(arq) = caminho_registro() else {
        return false;
    };
    let sufixo = format!(" {subcomando}");
    let Some(alvo) = listar_em(&arq, 200)
        .into_iter()
        .find(|r| r.fim_ms == 0 && r.comando.ends_with(&sufixo))
    else {
        return false;
    };
    concluir_em(&arq, &alvo.id, codigo, resumo).unwrap_or(false)
}

/// Abre a pasta no gerenciador (`xdg-open` em produção, injetável em teste).
pub fn abrir_pasta_em(abridor: &str, pasta: &str) -> Result<String, String> {
    if pasta.is_empty() || !std::path::Path::new(pasta).is_dir() {
        return Err(format!("pasta não encontrada: {pasta}"));
    }
    let ok = std::process::Command::new(abridor)
        .arg(pasta)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        Ok(format!("aberta: {pasta}"))
    } else {
        Err(format!("abrir pasta: {abridor} recusou {pasta}"))
    }
}

/// O programa existe (caminho direto ou no `PATH`)?
pub fn tem_bin(bin: &str) -> bool {
    if bin.contains('/') {
        return std::path::Path::new(bin).is_file();
    }
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    /// Arquivo isolado por teste.
    fn arquivo(nome: &str) -> std::path::PathBuf {
        let base =
            std::env::temp_dir().join(format!("ustudio-m81-proc-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta do teste");
        base.join("processos.jsonl")
    }

    /// Ciclo completo: inicia, conclui, lista o mais novo primeiro.
    #[test]
    fn inicia_conclui_e_lista() {
        let arq = arquivo("ciclo");
        let id = super::iniciar_em(&arq, "clickable desktop", "/proj/app").expect("inicia");
        assert!(!id.is_empty());
        let id2 = super::iniciar_em(&arq, "curl -O x", "/tmp").expect("inicia2");
        assert!(super::concluir_em(&arq, &id, 0, "tudo ok").expect("conclui"));
        assert!(!super::concluir_em(&arq, "sem-tal", 1, "x").expect("ausente"));
        let itens = super::listar_em(&arq, 10);
        assert_eq!(itens.len(), 2);
        assert_eq!(itens[0].id, id2, "mais novo primeiro");
        assert_eq!(itens[1].codigo, Some(0));
        assert_eq!(super::estado(&itens[1]), "ok");
        assert_eq!(super::estado(&itens[0]), "rodando");
        assert!(super::duracao(&itens[0]).contains("rodando"));
    }

    /// Falha guarda o código; mortos e zeros não quebram o protocolo.
    #[test]
    fn falha_tem_codigo_e_linha_segura() {
        let arq = arquivo("falha");
        let id = super::iniciar_em(&arq, "false", "/tmp").expect("inicia");
        super::concluir_em(&arq, &id, 1, "quebrou|com|barras").expect("conclui");
        let itens = super::listar_em(&arq, 10);
        assert_eq!(super::estado(&itens[0]), "falhou (1)");
        let linha = super::para_linha(&itens[0]);
        assert_eq!(linha.split('|').count(), 6, "{linha}");
        assert_eq!(super::listar_em(&arq.join("sumiu"), 10), vec![]);
    }

    /// Caracteres hostis sobrevivem à volta (aspas, barra, quebra, `|`).
    #[test]
    fn roundtrip_com_hostis() {
        let arq = arquivo("hostis");
        let cmd = "echo \"oi|tchau\"\nsegunda linha \\ fim";
        let id = super::iniciar_em(&arq, cmd, "/casa/com espaço").expect("inicia");
        super::concluir_em(&arq, &id, 0, "saída \"com\" tudo").expect("conclui");
        let itens = super::listar_em(&arq, 10);
        assert_eq!(itens.len(), 1);
        assert_eq!(itens[0].comando, cmd);
        assert_eq!(itens[0].pasta, "/casa/com espaço");
        assert_eq!(itens[0].resumo, "saída \"com\" tudo");
    }

    /// Poda mantém os 200 mais novos.
    #[test]
    fn podar_mantem_200() {
        let arq = arquivo("podar");
        for i in 0..205 {
            super::iniciar_em(&arq, &format!("cmd {i}"), "/tmp").expect("inicia");
        }
        assert_eq!(super::podar_em(&arq), 5);
        assert_eq!(super::listar_em(&arq, 300).len(), 200);
    }

    /// Reexecutar roda de verdade: `true` ok, `false` com código, teto estoura.
    #[test]
    fn reexecutar_roda_e_falha() {
        let (c, s) = super::reexecutar_em("echo oi", "/tmp").expect("echo");
        assert_eq!(c, 0);
        assert!(s.contains("oi"), "{s}");
        let (c, _) = super::reexecutar_em("false", "/tmp").expect("false roda");
        assert_eq!(c, 1);
        let e = super::reexecutar_em("echo", "/pasta-que-nao-existe").expect_err("pasta");
        assert!(e.contains("rodar de novo"), "{e}");
        let e = super::reexecutar_com_teto("sleep 30", "/tmp", 1).expect_err("teto");
        assert!(e.contains("demorou"), "{e}");
    }

    /// Atalhos usam o caminho padrão desviado por `USTUDIO_CONFIG_DIR`.
    #[test]
    fn atalhos_usam_config_dir() {
        let _guarda = super::BLOQUEIO_CONFIG
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("ustudio-m81-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let antes = std::env::var_os("USTUDIO_CONFIG_DIR");
        std::env::set_var("USTUDIO_CONFIG_DIR", &base);
        let arq = super::caminho_registro().expect("caminho");
        assert_eq!(arq, base.join("console-processos.jsonl"));
        let id = super::iniciar("clickable desktop", "/proj").expect("inicia");
        assert!(super::concluir_rodando("desktop", 143, "parado pelo usuário"));
        let itens = super::listar_em(&arq, 10);
        assert_eq!(itens.len(), 1);
        assert_eq!(itens[0].id, id);
        assert_eq!(super::estado(&itens[0]), "falhou (143)");
        assert!(!super::concluir_rodando("desktop", 0, "nada"), "sem rodando");
        match antes {
            Some(v) => std::env::set_var("USTUDIO_CONFIG_DIR", v),
            None => std::env::remove_var("USTUDIO_CONFIG_DIR"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Duas janelas (aqui, threads com a própria trava) registrando e
    /// concluindo ao mesmo tempo: nenhum registro se perde nem fica aberto.
    #[test]
    fn registro_aguenta_escritores_ao_mesmo_tempo() {
        let arq = arquivo("trava");
        let _ = std::fs::remove_file(&arq);
        let juntas: Vec<_> = (0..8)
            .map(|i| {
                let arq = arq.clone();
                std::thread::spawn(move || {
                    for j in 0..15 {
                        let id = super::iniciar_em(&arq, &format!("cmd {i}-{j}"), "/p").expect("inicia");
                        assert!(super::concluir_em(&arq, &id, 0, "ok").expect("conclui"), "{id} sumiu");
                    }
                })
            })
            .collect();
        for j in juntas {
            j.join().expect("thread");
        }
        let itens = super::listar_em(&arq, 1000);
        assert_eq!(itens.len(), 120, "nenhum registro se perdeu");
        assert!(itens.iter().all(|r| r.codigo == Some(0)), "nenhum ficou aberto");
    }

    /// Linha de versão antiga, com controle cru no resumo, ainda é lida.
    #[test]
    fn le_linha_antiga_com_controle_cru() {
        let linha = "{\"id\":\"1-2-3\",\"comando\":\"c\",\"pasta\":\"/p\",\"inicio_ms\":1,\"fim_ms\":2,\"codigo\":0,\"resumo\":\"\u{1b}[31mx\"}";
        let r = super::ler_linha(linha).expect("lê");
        assert_eq!((r.id.as_str(), r.codigo), ("1-2-3", Some(0)));
    }

    /// Rodar e Empacotar ao mesmo tempo: o fim de um fecha só o seu registro.
    #[test]
    fn concluir_rodando_fecha_so_o_subcomando() {
        let _guarda = super::BLOQUEIO_CONFIG
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("ustudio-cfg-sub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let antes = std::env::var_os("USTUDIO_CONFIG_DIR");
        std::env::set_var("USTUDIO_CONFIG_DIR", &base);
        let arq = super::caminho_registro().expect("caminho");
        let rodar = super::iniciar("clickable desktop", "/p").expect("rodar");
        let empacotar = super::iniciar("clickable build", "/p").expect("empacotar");
        assert!(super::concluir_rodando("desktop", 0, "fechou"));
        let itens = super::listar_em(&arq, 10);
        let estado = |id: &str| super::estado(itens.iter().find(|r| r.id == id).expect("item"));
        assert_eq!(estado(&rodar), "ok");
        assert_eq!(estado(&empacotar), "rodando");
        match antes {
            Some(v) => std::env::set_var("USTUDIO_CONFIG_DIR", v),
            None => std::env::remove_var("USTUDIO_CONFIG_DIR"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Abrir pasta: abridor falso ok; pasta ausente recusa em português.
    #[test]
    fn abrir_pasta_ok_e_recusa() {
        let msg = super::abrir_pasta_em("/bin/true", "/tmp").expect("abre");
        assert!(msg.contains("/tmp"), "{msg}");
        let e = super::abrir_pasta_em("/bin/true", "/nada-aqui-xyz").expect_err("ausente");
        assert!(e.contains("pasta"), "{e}");
    }
}
