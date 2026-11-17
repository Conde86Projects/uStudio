//! ▶ Rodar no alvo (T42): checa sintaxe e roda `clickable desktop`.
//!
//! Sem etapa de geração: roda exatamente os arquivos do disco. O processo
//! é destacado (não trava o Designer); o PID (`rodar.pid`) e a saída
//! (`rodar.log`) ficam na pasta privada da janela.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::stage::{coletar_qml, nome_arquivo, EstadoCanvas};


/// PID do processo em execução, na pasta privada da janela.
fn pid_arquivo() -> &'static str {
    static CAMINHO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CAMINHO.get_or_init(|| {
        crate::stage::pasta_privada().join("rodar.pid").to_string_lossy().to_string()
    })
}

/// Saída do processo (o Console lê daqui), na pasta privada da janela.
fn log_arquivo() -> &'static str {
    static CAMINHO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CAMINHO.get_or_init(|| {
        crate::stage::pasta_privada().join("rodar.log").to_string_lossy().to_string()
    })
}

/// Caminho do log ativo (o Console faz a cauda).
#[must_use]
pub fn caminho_log() -> &'static str {
    log_arquivo()
}

/// Para o `clickable desktop` em execução (`"ok|parado (pid N)"`).
///
/// Processo já morto ou arquivo ausente viram erro em português; o
/// arquivo do PID sai de cena nos dois casos em que não há o que parar.
/// Zumbi conta como parado (está morto; só falta colher).
pub fn parar_em(pid_arquivo: &str) -> Result<String, String> {
    parar_pid_em(pid_arquivo, "nada rodando no momento", "desktop")
}

/// Para o processo do arquivo de PID (Rodar e Empacotar); `nada` é o erro
/// quando não há arquivo e `subcomando` diz de quem é o registro do Console.
pub(crate) fn parar_pid_em(pid_arquivo: &str, nada: &str, subcomando: &str) -> Result<String, String> {
    let texto = std::fs::read_to_string(pid_arquivo).map_err(|_| nada.to_string())?;
    let pid: u32 = texto
        .trim()
        .parse()
        .map_err(|_| format!("pid ilegível: {}", texto.trim()))?;
    if processo_morto(pid) {
        let _ = std::fs::remove_file(pid_arquivo);
        return Err(format!("já parou (processo {pid} morto)"));
    }
    // Solta o PID antes do sinal: o vigia vê que não é mais dele e não
    // avisa o fim de um processo parado de propósito.
    let _ = std::fs::remove_file(pid_arquivo);
    let devolver = || {
        let _ = std::fs::write(pid_arquivo, pid.to_string());
    };
    if let Err(e) = Command::new("kill").arg(pid.to_string()).output() {
        devolver();
        return Err(format!("sinal: {e}"));
    }
    for _ in 0..20 {
        if processo_morto(pid) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if !processo_morto(pid) {
        devolver();
        return Err(format!("processo {pid} não saiu"));
    }
    crate::processos::concluir_rodando(subcomando, 143, "parado pelo usuário");
    Ok(format!("parado (pid {pid})"))
}

/// Morto: sumiu do `/proc` ou virou zumbi (morto, só falta colher).
pub(crate) fn processo_morto(pid: u32) -> bool {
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
    match parar_em(pid_arquivo()) {
        Ok(msg) => format!("ok|{msg}"),
        Err(e) => format!("erro: {e}"),
    }
}
/// Janela do app no desktop: tamanho lógico do aparelho (px a 8 px por
/// gu, como o canvas) e a escala do Qt que o amplia na tela do host.
#[derive(Debug, Clone, PartialEq)]
pub struct Janela {
    pub largura: u32,
    pub altura: u32,
    pub escala: f64,
}

/// Janela do aparelho (`tela` em px, `polegadas` na diagonal) que cabe em
/// ~85% da `area` do host; a escala anda em degraus de 0,25, nunca < 1.
#[must_use]
pub fn janela_do_aparelho(tela: (u32, u32), polegadas: f32, area: (u32, u32)) -> Janela {
    let (l, a) = (f64::from(tela.0), f64::from(tela.1));
    let gu_por_px = 18.0 * f64::from(polegadas) / l.hypot(a);
    let largura = (l * gu_por_px).round() as u32 * 8;
    let altura = (a * gu_por_px).round() as u32 * 8;
    let cabe = (0.85 * f64::from(area.0) / f64::from(largura))
        .min(0.85 * f64::from(area.1) / f64::from(altura));
    let escala = ((cabe * 4.0).floor() / 4.0).max(1.0);
    Janela { largura, altura, escala }
}

/// Comando do Rodar para o `sh -c`: com janela, compila, ajusta o `Exec`
/// da cópia instalada (o projeto fica intacto) e abre sem recompilar. O
/// flag da janela entra depois do programa, mesmo atrás de `env VAR=valor`.
#[must_use]
pub fn comando_rodar(bin: &str, janela: Option<&Janela>) -> String {
    let bin = aspas_sh(bin);
    match janela {
        None => format!("exec {bin} desktop"),
        Some(j) => format!(
            "{bin} build --skip-review && {{ sed -i -E 's|^Exec=((env +)?([A-Za-z_][A-Za-z0-9_]*=[^ ]* +)*[^ =][^ ]*)|Exec=env QT_SCALE_FACTOR={e} \\1 -qwindowgeometry {l}x{a}|' build/*/app/install/*.desktop 2>/dev/null; exec {bin} desktop --skip-build; }}",
            e = j.escala,
            l = j.largura,
            a = j.altura,
        ),
    }
}

/// Texto entre aspas simples para o `sh -c` (a aspa simples vira `'\''`).
/// Único lugar com essa regra: Rodar e Empacotar usam a mesma.
pub(crate) fn aspas_sh(texto: &str) -> String {
    format!("'{}'", texto.replace('\'', "'\\''"))
}

/// O programa existe (caminho direto ou no `PATH`)?
pub(crate) fn tem_bin(bin: &str) -> bool {
    if bin.contains('/') {
        return Path::new(bin).is_file();
    }
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
        .unwrap_or(false)
}

/// Espera curta para falha imediata (2 s em fatias de 100 ms).
const ESPERA_FALHA: u32 = 20;

/// PID do arquivo, se o processo ainda vive (zumbi conta como morto).
pub(crate) fn pid_vivo_em(pid_arquivo: &str) -> Option<u32> {
    let texto = std::fs::read_to_string(pid_arquivo).ok()?;
    let pid: u32 = texto.trim().parse().ok()?;
    (!processo_morto(pid)).then_some(pid)
}

/// Aviso do app que fechou sozinho (código e cauda), lido uma vez pela tela.
static FECHOU: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Estado do Rodar para a tela: `"rodando"`, `"fechou|código|cauda"` (uma
/// vez, depois que o app fecha) ou `""` (nada rodando).
pub fn estado() -> String {
    estado_em(pid_arquivo(), &FECHOU, "rodando")
}

/// Estado de um despacho (Rodar, Empacotar): `vivo` enquanto o PID vive,
/// depois o aviso do fim uma vez, depois `""`.
pub(crate) fn estado_em(
    pid_arquivo: &str,
    aviso: &std::sync::Mutex<Option<String>>,
    vivo: &str,
) -> String {
    if pid_vivo_em(pid_arquivo).is_some() {
        return vivo.to_string();
    }
    aviso.lock().ok().and_then(|mut f| f.take()).unwrap_or_default()
}

/// Espera o processo terminar (colhe, sem zumbi): limpa o PID, registra o
/// fim e deixa o aviso `rotulo|código|cauda` para a tela. Parado pelo
/// ■ Parar (o PID já não é dele): nada a avisar.
pub(crate) fn vigiar_em(
    mut filho: std::process::Child,
    pid_arquivo: &'static str,
    log: &'static str,
    aviso: &'static std::sync::Mutex<Option<String>>,
    rotulo: &'static str,
    subcomando: &'static str,
) {
    let pid = filho.id();
    std::thread::spawn(move || {
        let codigo = filho.wait().ok().and_then(|s| s.code()).unwrap_or(143);
        let ainda_nosso = std::fs::read_to_string(pid_arquivo)
            .map(|t| t.trim() == pid.to_string())
            .unwrap_or(false);
        if !ainda_nosso {
            return;
        }
        let _ = std::fs::remove_file(pid_arquivo);
        let cauda = ultimas_linhas(log, 1);
        crate::processos::concluir_rodando(subcomando, codigo, &cauda);
        if let Ok(mut f) = aviso.lock() {
            *f = Some(format!("{rotulo}|{codigo}|{cauda}"));
        }
    });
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
pub fn rodar_em(
    estado: &EstadoCanvas,
    bin: &str,
    janela: Option<&Janela>,
) -> Result<String, String> {
    let d = Despacho {
        pid_arquivo: pid_arquivo(),
        log_arquivo: log_arquivo(),
        aviso: &FECHOU,
        rotulo: "fechou",
        ja: |pid| format!("erro: já rodando (pid {pid})"),
        subcomando: "desktop",
    };
    despachar(estado, bin, &comando_rodar(bin, janela), &d)
}

/// Onde o despacho (Rodar, Empacotar) guarda PID, log e aviso do fim.
pub(crate) struct Despacho {
    pub pid_arquivo: &'static str,
    pub log_arquivo: &'static str,
    pub aviso: &'static std::sync::Mutex<Option<String>>,
    /// Início do aviso do fim (`fechou`, `pronto`).
    pub rotulo: &'static str,
    /// Erro quando já há um vivo (texto fixo no chamador, que é traduzido).
    pub ja: fn(u32) -> String,
    /// Subcomando do `bin`, para o registro do Console (`desktop`, `build`).
    pub subcomando: &'static str,
}

/// Checa a sintaxe, roda `comando` no `sh -c` na raiz, destacado, e vigia.
/// Falha cedo (morto em 2 s) vira erro com a última linha da saída.
pub(crate) fn despachar(
    estado: &EstadoCanvas,
    bin: &str,
    comando: &str,
    d: &Despacho,
) -> Result<String, String> {
    checar_tudo(estado).map_err(|e| {
        if e.starts_with("erro: ") {
            e
        } else {
            format!("erro-sintaxe|{e}")
        }
    })?;
    if let Some(pid) = pid_vivo_em(d.pid_arquivo) {
        return Err((d.ja)(pid));
    }
    let raiz: PathBuf = estado
        .origem
        .parent()
        .map(Path::to_path_buf)
        .ok_or("erro: sem raiz do projeto".to_string())?;
    let log = std::fs::File::create(d.log_arquivo).map_err(|e| format!("erro: log: {e}"))?;
    if !tem_bin(bin) {
        return Err(format!("erro: sem {bin}: instale o clickable"));
    }
    let mut filho = Command::new("sh")
        .arg("-c")
        .arg(comando)
        .current_dir(&raiz)
        .stdin(Stdio::null())
        .stdout(Stdio::from(
            log.try_clone().map_err(|e| format!("erro: log: {e}"))?,
        ))
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|_| format!("erro: sem {bin}: instale o clickable"))?;
    let registro = format!("{bin} {}", d.subcomando);
    for _ in 0..ESPERA_FALHA {
        std::thread::sleep(std::time::Duration::from_millis(100));
        match filho
            .try_wait()
            .map_err(|e| format!("erro: esperar: {e}"))?
        {
            None => {} // vivo por enquanto: continua observando
            Some(saida) => {
                let cauda = ultimas_linhas(d.log_arquivo, 3);
                let codigo = saida.code().map_or("sinal".to_string(), |c| c.to_string());
                let pasta = raiz.to_string_lossy().to_string();
                // Sem HOME não há registro para gravar; o erro abaixo segue igual.
                if let (Ok(id), Ok(arq)) = (crate::processos::iniciar(&registro, &pasta), crate::processos::caminho_registro()) {
                    let fim = saida.code().unwrap_or(128);
                    let _ = crate::processos::concluir_em(&arq, &id, fim, &cauda);
                }
                return Err(format!("erro: saiu cedo (código {codigo}): {cauda}"));
            }
        }
    }
    std::fs::write(d.pid_arquivo, filho.id().to_string()).map_err(|e| format!("erro: pid: {e}"))?;
    if let Ok(mut f) = d.aviso.lock() {
        *f = None;
    }
    let _ = crate::processos::iniciar(&registro, &raiz.to_string_lossy());
    vigiar_em(filho, d.pid_arquivo, d.log_arquivo, d.aviso, d.rotulo, d.subcomando);
    Ok(d.log_arquivo.to_string())
}

/// Últimas linhas do arquivo (uma linha quando vazio/ilegível).
pub(crate) fn ultimas_linhas(caminho: &str, n: usize) -> String {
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
    /// `into_inner` em vez de `unwrap`: um desvio que quebra não envenena
    /// os testes vizinhos (cada um falha — ou passa — pelo seu motivo).
    fn desviar_registro(
        nome: &str,
    ) -> (
        PathBuf,
        Option<std::ffi::OsString>,
        std::sync::MutexGuard<'static, ()>,
    ) {
        let guarda = crate::processos::BLOQUEIO_CONFIG
            .lock()
            .unwrap_or_else(|e| e.into_inner());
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
        let fonte = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra/qml");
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
        crate::teste_util::executavel(&dorme, "#!/bin/sh\nsleep 30\n");
        let origem = copia_amostra("gancho");
        let arq = reg.join("console-processos.jsonl");
        super::rodar_em(&estado_em(origem), dorme.to_str().expect("texto"), None).expect("despacha");
        let itens = crate::processos::listar_em(&arq, 10);
        assert_eq!(itens.len(), 1, "{itens:?}");
        assert_eq!(crate::processos::estado(&itens[0]), "rodando");
        super::parar_em(pid_arquivo()).expect("para");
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
        // Sem o cadeado, um gerador vizinho ocupa o pid global e a recusa
        // vira "já rodando": determinismo exige a vez, como nos geradores.
        // `into_inner`: vizinho quebrado não envenena este.
        let _cadeado = crate::processos::BLOQUEIO_CONFIG
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sem-bin");
        let erro = rodar_em(&estado_em(origem), "/bin/inexistente-xyz", None).expect_err("sem bin");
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

    /// Rodar: o app fechado pelo usuário vira "fechou" para a tela (uma
    /// vez) e libera o próximo Rodar — sem o falso "já rodando".
    #[test]
    fn app_fechado_avisa_e_libera() {
        let (reg, antes, _guarda) = desviar_registro("fecha");
        let base = std::env::temp_dir().join(format!("ustudio-fecha-bins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let fecha = base.join("fecha");
        crate::teste_util::executavel(&fecha, "#!/bin/sh\nsleep 3\necho tchau\n");
        let _ = std::fs::remove_file(pid_arquivo());
        // Aviso de um teste anterior (vigia que acabou tarde) não pode vazar para cá.
        if let Ok(mut f) = FECHOU.lock() {
            *f = None;
        }
        let origem = copia_amostra("fecha");
        let bin = fecha.to_str().expect("texto");
        rodar_em(&estado_em(origem.clone()), bin, None).expect("despacha");
        assert_eq!(estado(), "rodando", "log: {}", ultimas_linhas(log_arquivo(), 3));
        let mut visto = String::new();
        // O script dorme 3 s; com a suíte inteira rodando em paralelo a
        // máquina engasga, então o teto é folgado (sai assim que avisa).
        for _ in 0..300 {
            visto = estado();
            if visto != "rodando" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert_eq!(visto, "fechou|0|tchau", "log: {}", ultimas_linhas(log_arquivo(), 5));
        assert_eq!(estado(), "", "o aviso sai uma vez só");
        assert!(!Path::new(pid_arquivo()).exists(), "pid limpo");
        rodar_em(&estado_em(origem), bin, None).expect("roda de novo");
        let parado = parar();
        assert!(parado.starts_with("ok|"), "para: {parado}");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(estado(), "", "parado de propósito não avisa fechou");
        let _ = std::fs::remove_dir_all(&base);
        voltar_registro(antes);
        let _ = std::fs::remove_dir_all(&reg);
    }

    /// Zumbi (morto, não colhido) não conta como rodando.
    #[test]
    fn zumbi_nao_esta_rodando() {
        let mut filho = std::process::Command::new("true").spawn().expect("true");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let pid = filho.id();
        let arq = std::env::temp_dir().join(format!("ustudio-zumbi-{}", std::process::id()));
        std::fs::write(&arq, pid.to_string()).expect("pid");
        assert_eq!(pid_vivo_em(arq.to_str().expect("texto")), None);
        let _ = filho.wait();
        let _ = std::fs::remove_file(&arq);
    }

    /// Janela no tamanho do aparelho: celular em pé, tablet deitado, e a
    /// escala do Qt amplia até caber em ~85% da tela (degraus de 0,25).
    #[test]
    fn janela_segue_o_aparelho_e_cabe_na_tela() {
        let tela_grande = (5504, 2304);
        assert_eq!(
            janela_do_aparelho((1224, 2700), 6.46, tela_grande),
            Janela { largura: 384, altura: 848, escala: 2.25 }
        );
        assert_eq!(
            janela_do_aparelho((2560, 1600), 12.6, tela_grande),
            Janela { largura: 1536, altura: 960, escala: 2.0 }
        );
        // Tela pequena: nunca abaixo do tamanho natural.
        assert_eq!(
            janela_do_aparelho((1224, 2700), 6.46, (1920, 1080)).escala,
            1.0
        );
    }

    /// O comando compila, ajusta o `Exec` instalado (escala + geometria,
    /// sem tocar nos arquivos do projeto) e abre sem compilar de novo.
    #[test]
    fn comando_ajusta_o_exec_instalado() {
        let base = std::env::temp_dir().join(format!("ustudio-exec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let instalado = base.join("build/all/app/install");
        std::fs::create_dir_all(&instalado).expect("pasta");
        std::fs::write(base.join("app.desktop"), "Exec=qmlscene qml/Main.qml\n").expect("fonte");
        std::fs::write(
            instalado.join("app.desktop"),
            "[Desktop Entry]\nExec=qmlscene qml/Main.qml\n",
        )
        .expect("instalado");
        std::fs::write(
            instalado.join("com-env.desktop"),
            "[Desktop Entry]\nExec=env FOO=1 qmlscene $@ qml/Main.qml\n",
        )
        .expect("com env");
        let janela = Janela { largura: 384, altura: 848, escala: 2.25 };
        let saida = Command::new("sh")
            .arg("-c")
            .arg(comando_rodar("true", Some(&janela)))
            .current_dir(&base)
            .status()
            .expect("sh");
        assert!(saida.success());
        let ajustado = std::fs::read_to_string(instalado.join("app.desktop")).expect("lê");
        assert!(
            ajustado.contains(
                "Exec=env QT_SCALE_FACTOR=2.25 qmlscene -qwindowgeometry 384x848 qml/Main.qml"
            ),
            "{ajustado}"
        );
        let com_env = std::fs::read_to_string(instalado.join("com-env.desktop")).expect("lê");
        assert!(
            com_env.contains(
                "Exec=env QT_SCALE_FACTOR=2.25 env FOO=1 qmlscene -qwindowgeometry 384x848 $@ qml/Main.qml"
            ),
            "o flag fica depois do programa, não depois do `env`: {com_env}"
        );
        let fonte = std::fs::read_to_string(base.join("app.desktop")).expect("lê");
        assert_eq!(fonte, "Exec=qmlscene qml/Main.qml\n", "projeto intacto");
        assert_eq!(comando_rodar("clickable", None), "exec 'clickable' desktop");
        // Aspa simples no nome não escapa das aspas (o mesmo vale no Empacotar).
        assert_eq!(aspas_sh("a'b c"), "'a'\\''b c'");
        let saida = Command::new("sh").arg("-c").arg(format!("printf %s {}", aspas_sh("a'b; echo x"))).output().expect("sh");
        assert_eq!(String::from_utf8_lossy(&saida.stdout), "a'b; echo x");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T42: despacha destacado; saída cedo vira erro com a cauda.
    #[test]
    fn rodar_despacha_e_falha_cedo() {
        let (reg, antes, _guarda) = desviar_registro("despacha");
        let base = std::env::temp_dir().join(format!("ustudio-t42-bins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let dorme = base.join("dorme");
        crate::teste_util::executavel(&dorme, "#!/bin/sh\nsleep 30\n");
        let cai = base.join("cai");
        crate::teste_util::executavel(&cai, "#!/bin/sh\necho quebrou-tudo\nexit 3\n");
        let origem = copia_amostra("despacha");
        let log =
            rodar_em(&estado_em(origem.clone()), dorme.to_str().expect("texto"), None).expect("despacha");
        assert_eq!(log, log_arquivo());
        let pid: u32 = std::fs::read_to_string(pid_arquivo())
            .expect("pid")
            .trim()
            .parse()
            .expect("número");
        assert!(Path::new(&format!("/proc/{pid}")).exists(), "vivo");
        let _ = std::process::Command::new("kill")
            .arg(pid.to_string())
            .output();
        let _ = std::fs::remove_file(pid_arquivo());
        let erro =
            rodar_em(&estado_em(origem), cai.to_str().expect("texto"), None).expect_err("cai cedo");
        assert!(
            erro.contains("código 3") && erro.contains("quebrou-tudo"),
            "{erro}"
        );
        let _ = std::fs::remove_dir_all(&base);
        voltar_registro(antes);
        let _ = std::fs::remove_dir_all(&reg);
    }
}
