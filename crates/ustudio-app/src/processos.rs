//! Registro dos processos do Console (M8.1, aba Comandos).
//!
//! Cada processo que o uStudio roda (`▶ Rodar`, downloads, reexecuções)
//! entra aqui com comando, pasta, duração e saída resumida. Arquivo próprio
//! (`~/.config/ustudio/console-processos.jsonl`, um JSON por linha) para
//! durar entre sessões; o formato é só o que o codificador abaixo produz.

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

/// Aspas JSON mínimas (só o que o decodificador abaixo lê).
fn aspas(texto: &str) -> String {
    let mut fora = String::with_capacity(texto.len() + 2);
    fora.push('"');
    for c in texto.chars() {
        match c {
            '"' => fora.push_str("\\\""),
            '\\' => fora.push_str("\\\\"),
            '\n' => fora.push_str("\\n"),
            '\r' => fora.push_str("\\r"),
            '\t' => fora.push_str("\\t"),
            _ => fora.push(c),
        }
    }
    fora.push('"');
    fora
}

/// Lê `"valor"` com as fugas acima (`None` fora do formato).
fn desaspas(linha: &str, de: usize) -> Option<(String, usize)> {
    let bytes = linha.as_bytes();
    if bytes.get(de) != Some(&b'"') {
        return None;
    }
    let mut fora = String::new();
    let mut i = de + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((fora, i + 1)),
            b'\\' => {
                i += 1;
                match *bytes.get(i)? {
                    b'n' => fora.push('\n'),
                    b'r' => fora.push('\r'),
                    b't' => fora.push('\t'),
                    b'"' => fora.push('"'),
                    b'\\' => fora.push('\\'),
                    _ => return None,
                }
                i += 1;
            }
            _ => {
                let resto = &linha[i..];
                let c = resto.chars().next()?;
                fora.push(c);
                i += c.len_utf8();
            }
        }
    }
    None
}

/// Lê um campo `"chave":valor` (texto ou número/`null`).
fn campo<'a>(linha: &'a str, chave: &str) -> Option<(&'a str, usize)> {
    let alvo = format!("\"{chave}\":");
    let i = linha.find(&alvo)? + alvo.len();
    Some((&linha[i..], i))
}

/// Interpreta uma linha (`None` fora do formato que gravamos).
fn ler_linha(linha: &str) -> Option<Registro> {
    let (_resto, mut i) = campo(linha, "id")?;
    let (id, j) = desaspas(linha, i)?;
    i = j;
    let (_, k) = campo(&linha[i..], "comando").map(|(r, d)| (r, i + d))?;
    i = k;
    let (comando, j) = desaspas(linha, i)?;
    i = j;
    let (_, k) = campo(&linha[i..], "pasta").map(|(r, d)| (r, i + d))?;
    i = k;
    let (pasta, j) = desaspas(linha, i)?;
    i = j;
    let (resto, k) = campo(&linha[i..], "inicio_ms").map(|(r, d)| (r, i + d))?;
    let fim_num = resto
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(resto.len());
    let inicio_ms = resto[..fim_num].parse().ok()?;
    i = k + fim_num;
    let (resto, k) = campo(&linha[i..], "fim_ms").map(|(r, d)| (r, i + d))?;
    let fim_num = resto
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(resto.len());
    let fim_ms = resto[..fim_num].parse().ok()?;
    i = k + fim_num;
    let (resto, k) = campo(&linha[i..], "codigo").map(|(r, d)| (r, i + d))?;
    let codigo = if resto.starts_with("null") {
        i = k + 4;
        None
    } else {
        let fim_num = resto
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(resto.len());
        let c: i32 = resto[..fim_num].parse().ok()?;
        i = k + fim_num;
        Some(c)
    };
    let (_, k) = campo(&linha[i..], "resumo").map(|(r, d)| (r, i + d))?;
    i = k;
    let (resumo, _) = desaspas(linha, i)?;
    let _ = resto;
    Some(Registro {
        id,
        comando,
        pasta,
        inicio_ms,
        fim_ms,
        codigo,
        resumo,
    })
}

fn gravar_linha(arquivo: &std::path::Path, r: &Registro) -> Result<(), String> {
    if let Some(pai) = arquivo.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("criar pasta: {e}"))?;
    }
    let linha = format!(
        "{{\"id\":{},\"comando\":{},\"pasta\":{},\"inicio_ms\":{},\"fim_ms\":{},\"codigo\":{},\"resumo\":{}}}\n",
        aspas(&r.id),
        aspas(&r.comando),
        aspas(&r.pasta),
        r.inicio_ms,
        r.fim_ms,
        match r.codigo {
            Some(c) => c.to_string(),
            None => "null".to_string(),
        },
        aspas(&r.resumo),
    );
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
    let mut texto = String::new();
    for r in itens {
        texto.push_str(&format!(
            "{{\"id\":{},\"comando\":{},\"pasta\":{},\"inicio_ms\":{},\"fim_ms\":{},\"codigo\":{},\"resumo\":{}}}\n",
            aspas(&r.id),
            aspas(&r.comando),
            aspas(&r.pasta),
            r.inicio_ms,
            r.fim_ms,
            match r.codigo {
                Some(c) => c.to_string(),
                None => "null".to_string(),
            },
            aspas(&r.resumo),
        ));
    }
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
#[cfg(test)]
pub(crate) static BLOQUEIO_CONFIG: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Arquivo do registro (`~/.config/ustudio/console-processos.jsonl`).
/// `USTUDIO_CONFIG_DIR` desvia a pasta (testes do gancho do Rodar).
pub fn caminho_registro() -> Result<std::path::PathBuf, String> {
    let base = std::env::var_os("USTUDIO_CONFIG_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|casa| {
                std::path::PathBuf::from(casa)
                    .join(".config")
                    .join("ustudio")
            })
        })
        .ok_or("sem pasta HOME".to_string())?;
    Ok(base.join("console-processos.jsonl"))
}

/// Atalho com o caminho padrão (gancho do Rodar e ponte).
pub fn iniciar(comando: &str, pasta: &str) -> Result<String, String> {
    let arq = caminho_registro()?;
    let id = iniciar_em(&arq, comando, pasta)?;
    podar_em(&arq);
    Ok(id)
}

/// Conclui o `rodando` mais novo (gancho do Parar; `false` sem rodando).
pub fn concluir_rodando(codigo: i32, resumo: &str) -> bool {
    let Ok(arq) = caminho_registro() else {
        return false;
    };
    let Some(alvo) = listar_em(&arq, 200).into_iter().find(|r| r.fim_ms == 0) else {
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
        assert!(super::concluir_rodando(143, "parado pelo usuário"));
        let itens = super::listar_em(&arq, 10);
        assert_eq!(itens.len(), 1);
        assert_eq!(itens[0].id, id);
        assert_eq!(super::estado(&itens[0]), "falhou (143)");
        assert!(!super::concluir_rodando(0, "nada"), "sem rodando");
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
