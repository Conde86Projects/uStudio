//! Empacotar In-App (M15.1): roda `clickable build` destacado.
//!
//! Espelho do Rodar para empacotamento: checa a sintaxe, despacha o build
//! sem travar o Designer e o Console faz a cauda do log. O PID fica em
//! `/tmp/ustudio-empacotar.pid` e a saída em `/tmp/ustudio-empacotar.log`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::stage::EstadoCanvas;


/// PID do processo em execução, na pasta privada da janela.
fn pid_arquivo() -> &'static str {
    static CAMINHO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CAMINHO.get_or_init(|| {
        crate::stage::pasta_privada().join("empacotar.pid").to_string_lossy().to_string()
    })
}

/// Saída do processo (o Console lê daqui), na pasta privada da janela.
fn log_arquivo() -> &'static str {
    static CAMINHO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CAMINHO.get_or_init(|| {
        crate::stage::pasta_privada().join("empacotar.log").to_string_lossy().to_string()
    })
}

/// Caminho do log ativo (o Console faz a cauda).
#[must_use]
pub fn caminho_log() -> &'static str {
    log_arquivo()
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
    match parar_em(pid_arquivo()) {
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
    let texto = std::fs::read_to_string(pid_arquivo()).ok()?;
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
        let ainda_nosso = std::fs::read_to_string(pid_arquivo())
            .map(|t| t.trim() == pid.to_string())
            .unwrap_or(false);
        if !ainda_nosso {
            return; // parado de propósito (ou trocado): nada a avisar
        }
        let _ = std::fs::remove_file(pid_arquivo());
        let cauda = crate::rodar::ultimas_linhas(log_arquivo(), 1);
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
    let log = std::fs::File::create(log_arquivo()).map_err(|e| format!("erro: log: {e}"))?;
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
                let cauda = crate::rodar::ultimas_linhas(log_arquivo(), 3);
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
    std::fs::write(pid_arquivo(), filho.id().to_string()).map_err(|e| format!("erro: pid: {e}"))?;
    if let Ok(mut f) = PRONTO.lock() {
        *f = None;
    }
    let _ = crate::processos::iniciar(&format!("{bin} build"), &raiz.to_string_lossy());
    vigiar(filho);
    Ok(log_arquivo().to_string())
}

/// Frameworks clickable aceitos pela fábrica de manifestos (M33.1):
/// os mesmos que o assistente de Novo projeto oferece.
const FRAMEWORKS_MANIFESTO: [&str; 2] = ["ubuntu-sdk-20.04.1", "ubuntu-touch-24.04-1.x"];

/// Metadados do projeto para a fábrica de manifestos (M33.1): o
/// essencial que o Ubuntu Touch exige no `manifest.json` + ganchos.
/// Motor genérico do uStudio, sem vínculo com conteúdo (D1/D4).
#[derive(Debug, Clone, PartialEq)]
pub struct MetadadosPacote {
    /// `nome.autor` em minúsculas (ex.: `amostra.ustudio`).
    pub app_id: String,
    /// Nome de exibição (`title` do manifesto, `Name` do desktop).
    pub nome: String,
    /// Descrição curta (`description` do manifesto).
    pub descricao: String,
    /// Versão `N.N.N` (ex.: `1.0.0`).
    pub versao: String,
    /// `Nome <email>` (a loja exige esse formato).
    pub mantenedor: String,
    /// Framework do projeto (`ubuntu-sdk-20.04.1` ou `ubuntu-touch-24.04-1.x`).
    pub framework: String,
}

/// Versão `N.N.N` com números (a mesma regra do verificador da loja).
fn versao_manifesto_valida(versao: &str) -> bool {
    let partes: Vec<&str> = versao.split('.').collect();
    partes.len() == 3
        && partes
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// Mantenedor no formato `Nome <email>` (o que o Novo projeto gera).
fn mantenedor_valido(mantenedor: &str) -> bool {
    let (nome, resto) = match mantenedor.split_once('<') {
        Some(par) => par,
        None => return false,
    };
    if nome.trim().is_empty() {
        return false;
    }
    let (meio, fim) = match resto.split_once('>') {
        Some(par) => par,
        None => return false,
    };
    meio.contains('@') && fim.trim().is_empty() && !meio.trim().is_empty()
}

/// Valida os metadados antes de tocar no disco; erro em português.
fn validar_manifestos(meta: &MetadadosPacote) -> Result<(), String> {
    if !ustudio_core::loja::nome_valido(&meta.app_id) {
        return Err(format!(
            "erro: app id inválido (use nome.autor em minúsculas, sem espaços): {}",
            meta.app_id
        ));
    }
    if meta.nome.trim().is_empty() || meta.nome.contains(['/', '\\', '"']) {
        return Err("erro: nome do app inválido".to_string());
    }
    if meta.descricao.trim().is_empty() {
        return Err("erro: descrição do app inválida".to_string());
    }
    if meta.descricao.chars().any(|c| c.is_control()) {
        return Err(format!(
            "erro: descrição com caractere de controle: {}",
            meta.descricao
        ));
    }
    if !versao_manifesto_valida(&meta.versao) {
        return Err(format!(
            "erro: versão \"{}\" fora do padrão N.N.N (ex.: \"1.0.0\")",
            meta.versao
        ));
    }
    if !mantenedor_valido(&meta.mantenedor) {
        return Err(format!(
            "erro: mantenedor inválido (use \"Nome <email>\"): {}",
            meta.mantenedor
        ));
    }
    if !FRAMEWORKS_MANIFESTO.contains(&meta.framework.as_str()) {
        return Err(format!("erro: versão do UT desconhecida: {}", meta.framework));
    }
    Ok(())
}

/// Escapa o texto para dentro de string JSON (aspas, barra e controle).
fn json_esc(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '"' => saida.push_str("\\\""),
            '\\' => saida.push_str("\\\\"),
            '\n' => saida.push_str("\\n"),
            '\r' => saida.push_str("\\r"),
            '\t' => saida.push_str("\\t"),
            c if (c as u32) < 0x20 => saida.push_str(&format!("\\u{:04x}", c as u32)),
            c => saida.push(c),
        }
    }
    saida
}

/// Hardware da página → grupo de política AppArmor (M60.1). Só grupos da
/// lista oficial (docs.ubports.com, AppArmor Policy Groups): um grupo que
/// não existe faz a revisão da loja recusar o pacote. Bluetooth é
/// "reserved" (revisão manual); os demais são "common".
const POLITICAS_HARDWARE: [(&[&str], &str); 6] = [
    (&["Camera"], "camera"),
    (&["BluetoothDiscoveryModel", "BluetoothSocket"], "bluetooth"),
    (&["PositionSource"], "location"),
    (
        &[
            "Accelerometer",
            "AmbientLightSensor",
            "Compass",
            "Gyroscope",
            "Magnetometer",
            "OrientationSensor",
            "ProximitySensor",
        ],
        "sensors",
    ),
    (&["Audio"], "audio"),
    (&["Video"], "video"),
];

/// Grupos de política para os tipos presentes na página
/// (`networking` sempre; resto na ordem canônica, sem repetir).
#[must_use]
pub fn politicas_para_tipos(tipos: &[&str]) -> Vec<String> {
    let mut saida = vec!["networking".to_string()];
    for (moldes, politica) in POLITICAS_HARDWARE {
        if moldes.iter().any(|m| tipos.contains(m))
            && !saida.iter().any(|p| p == politica)
        {
            saida.push(politica.to_string());
        }
    }
    saida
}

/// Grupo de política válido (M60.1, D1/D4: só formato genérico):
/// minúsculas, dígitos, `-` e `_`; vazio recusa.
fn politica_valida(politica: &str) -> bool {
    !politica.is_empty()
        && politica
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Monta os três textos (manifesto, apparmor, desktop) sem tocar no disco.
fn conteudos_manifesto(
    meta: &MetadadosPacote,
    politicas: &[String],
) -> (String, String, String) {
    let nome = meta.nome.trim();
    let descricao = meta.descricao.trim();
    let manifesto = format!(
        "{{\n    \"name\": \"{id}\",\n    \"description\": \"{descricao}\",\n    \"architecture\": \"all\",\n    \"title\": \"{nome}\",\n    \"hooks\": {{\n        \"{id}\": {{\n            \"apparmor\": \"{id}.apparmor\",\n            \"desktop\": \"{id}.desktop\"\n        }}\n    }},\n    \"version\": \"{versao}\",\n    \"maintainer\": \"{mantenedor}\",\n    \"framework\": \"{fw}\"\n}}\n",
        id = json_esc(&meta.app_id),
        descricao = json_esc(descricao),
        nome = json_esc(nome),
        versao = json_esc(&meta.versao),
        mantenedor = json_esc(meta.mantenedor.trim()),
        fw = json_esc(&meta.framework),
    );
    let grupos = politicas
        .iter()
        .map(|p| format!("\"{}\"", json_esc(p)))
        .collect::<Vec<_>>()
        .join(",\n        ");
    let apparmor = format!(
        "{{\n    \"policy_groups\": [\n        {grupos}\n    ],\n    \"policy_version\": 20.04\n}}\n"
    );
    let desktop = format!(
        "[Desktop Entry]\nName={nome}\nExec=qmlscene qml/Main.qml\nIcon=assets/logo.svg\nTerminal=false\nType=Application\nX-Lomiri-Touch=true\n",
        nome = nome,
    );
    (manifesto, apparmor, desktop)
}

/// Gera o trio de metadados do Ubuntu Touch na raiz do projeto
/// (`manifest.json`, `<app_id>.apparmor`, `<app_id>.desktop`), de forma
/// síncrona e atômica: valida tudo antes de tocar no disco e cada
/// arquivo sai via temporário + `rename`.
///
/// Metadado ausente ou malformado barra com `erro: …` em português sem
/// gravar nada; regerar com os mesmos metadados não reescreve (A→B→A).
/// Não toca nos `.qml` nem na sessão de edição. Devolve os nomes
/// confirmados, nesta ordem: manifesto, apparmor, desktop.
pub fn gerar_manifestos_em(
    raiz: &Path,
    meta: &MetadadosPacote,
) -> Result<Vec<String>, String> {
    gerar_manifestos_com_politicas_em(raiz, meta, &politicas_para_tipos(&[]))
}

/// Gera o trio com as políticas de confinamento dadas (M60.1):
/// o `apparmor.json` leva exatamente esses grupos, na ordem dada.
/// Mesma atomicidade e idempotência da fábrica canônica; política
/// malformada ou lista vazia barra em português sem gravar nada.
pub fn gerar_manifestos_com_politicas_em(
    raiz: &Path,
    meta: &MetadadosPacote,
    politicas: &[String],
) -> Result<Vec<String>, String> {
    if !raiz.is_dir() {
        return Err(format!(
            "erro: pasta do projeto não encontrada: {}",
            raiz.display()
        ));
    }
    validar_manifestos(meta)?;
    if politicas.is_empty() {
        return Err("erro: sem políticas de confinamento".to_string());
    }
    for politica in politicas {
        if !politica_valida(politica) {
            return Err(format!("erro: política inválida: {politica}"));
        }
    }
    let (manifesto, apparmor, desktop) = conteudos_manifesto(meta, politicas);
    let nomes = [
        "manifest.json".to_string(),
        format!("{}.apparmor", meta.app_id),
        format!("{}.desktop", meta.app_id),
    ];
    let textos = [manifesto, apparmor, desktop];
    // Duas fases (todos os temporários, depois todos os renames): falha
    // de disco no meio não deixa mistura de novo com velho.
    let mut tmps: Vec<(PathBuf, PathBuf, &str)> = Vec::new();
    for ((nome, texto), etiqueta) in nomes.iter().zip(textos.iter()).zip(["manifest.json", "apparmor", "desktop"]) {
        let caminho = raiz.join(nome);
        if std::fs::read_to_string(&caminho)
            .map(|atual| atual == *texto)
            .unwrap_or(false)
        {
            continue;
        }
        let tmp =
            caminho.with_file_name(format!(".{nome}.tmp-{}-ustudio", std::process::id()));
        if let Err(e) = std::fs::write(&tmp, texto) {
            for (_, feito, _) in &tmps {
                let _ = std::fs::remove_file(feito);
            }
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("erro: gravar {etiqueta}: {e}"));
        }
        tmps.push((caminho, tmp, etiqueta));
    }
    for (caminho, tmp, etiqueta) in &tmps {
        if let Err(e) = std::fs::rename(tmp, caminho) {
            for (_, resto, _) in &tmps {
                let _ = std::fs::remove_file(resto);
            }
            return Err(format!("erro: gravar {etiqueta}: {e}"));
        }
    }
    Ok(nomes.to_vec())
}

/// Contêiner `.click` do uStudio (M33.2): empacotamento síncrono e
/// atômico para distribuição — motor genérico, sem vínculo com conteúdo.
///
/// Formato determinístico em std puro (sem relógio: recomprimir dá byte
/// a byte): `USTUDIO-CLICK\0` + versão u16 LE + nº de entradas u32 LE;
/// por entrada, caminho u32 + bytes (`/`), tamanho original u64, método
/// u8 (0 = bruto, 1 = LZSS com janela de 4 KiB), tamanho guardado u64 +
/// bytes; fecho FNV-1a64 sobre tudo que veio antes.
const MAGIA_CLICK: &[u8; 14] = b"USTUDIO-CLICK\0";
/// Versão do contêiner (o leitor recusa outra).
const VERSAO_CLICK: u16 = 1;
/// Janela do LZSS (12 bits de distância: 1..=4096).
const JANELA_LZSS: usize = 4096;
/// Menor repetição que vira referência (cabe em `len - 3` de um byte).
const MIN_CORR: usize = 3;
/// Maior repetição por referência (3 + 255).
const MAX_CORR: usize = 258;
/// Teto por arquivo lido (protege a busca ingênua do compressor).
const TETO_LEITURA: u64 = 16 << 20;
/// Teto por entrada ao abrir (protege a memória do leitor).
const TETO_ARQUIVO: u64 = 64 << 20;
/// Teto do total descomprimido ao abrir.
const TETO_PACOTE: u64 = 512 << 20;
/// Estado de ferramenta que nunca embarca (o resto de `.ustudio/` é
/// configuração local do projeto e embarca).
const FORA_DO_PACOTE: &str = ".ustudio/canvas.json";

/// Uma entrada do pacote: caminho relativo (`/`) + bytes íntegros.
#[derive(Debug, Clone, PartialEq)]
pub struct EntradaClick {
    /// Caminho relativo à raiz (`qml/Main.qml`, com `/`).
    pub caminho: String,
    /// Bytes originais (após descomprimir, quando for o caso).
    pub bytes: Vec<u8>,
}

/// Resumo da compressão (o que a ponte devolve em `ok|…`).
#[derive(Debug, Clone, PartialEq)]
pub struct ResumoPacote {
    /// Destino escrito.
    pub caminho: PathBuf,
    /// Tamanho do `.click` em bytes.
    pub bytes: u64,
    /// Nº de arquivos embarcados.
    pub arquivos: usize,
}

/// Soma FNV-1a64 (fecho de integridade do contêiner, sem dependências).
fn fnv1a64(dados: &[u8]) -> u64 {
    let mut soma: u64 = 0xcbf29ce484222325;
    for b in dados {
        soma ^= *b as u64;
        soma = soma.wrapping_mul(0x100000001b3);
    }
    soma
}

/// Lê u16 LE com limite (leitor do contêiner: erro em português).
fn ler_u16(dados: &[u8], pos: &mut usize) -> Result<u16, String> {
    let fim = pos
        .checked_add(2)
        .ok_or_else(|| "erro: pacote .click inválido".to_string())?;
    if fim > dados.len() {
        return Err("erro: pacote .click truncado".to_string());
    }
    let valor = u16::from_le_bytes([dados[*pos], dados[*pos + 1]]);
    *pos = fim;
    Ok(valor)
}

/// Lê u32 LE com limite (leitor do contêiner: erro em português).
fn ler_u32(dados: &[u8], pos: &mut usize) -> Result<u32, String> {
    let fim = pos
        .checked_add(4)
        .ok_or_else(|| "erro: pacote .click inválido".to_string())?;
    if fim > dados.len() {
        return Err("erro: pacote .click truncado".to_string());
    }
    let valor = u32::from_le_bytes([dados[*pos], dados[*pos + 1], dados[*pos + 2], dados[*pos + 3]]);
    *pos = fim;
    Ok(valor)
}

/// Lê u64 LE com limite (leitor do contêiner: erro em português).
fn ler_u64(dados: &[u8], pos: &mut usize) -> Result<u64, String> {
    let fim = pos
        .checked_add(8)
        .ok_or_else(|| "erro: pacote .click inválido".to_string())?;
    if fim > dados.len() {
        return Err("erro: pacote .click truncado".to_string());
    }
    let mut casa = [0u8; 8];
    casa.copy_from_slice(&dados[*pos..fim]);
    *pos = fim;
    Ok(u64::from_le_bytes(casa))
}

/// Maior repetição à frente (`(distância, tamanho)`; `(0, 0)` = nenhuma).
fn melhor_corr(dados: &[u8], pos: usize) -> (usize, usize) {
    let inicio = pos.saturating_sub(JANELA_LZSS);
    let teto = (dados.len() - pos).min(MAX_CORR);
    let mut melhor = (0, 0);
    let mut j = inicio;
    while j < pos {
        let mut n = 0;
        while n < teto && dados[j + n] == dados[pos + n] {
            n += 1;
        }
        if n > melhor.1 {
            melhor = (pos - j, n);
            if n == MAX_CORR {
                break;
            }
        }
        j += 1;
    }
    melhor
}

/// Comprime em LZSS (série de bytes de controle + literais e referências
/// de 3 bytes: distância u16 LE + tamanho menos 3).
fn lzss_comprimir(dados: &[u8]) -> Vec<u8> {
    let mut saida = Vec::new();
    let mut i = 0;
    while i < dados.len() {
        let marco = saida.len();
        saida.push(0u8);
        let mut bits = 0u8;
        for bit in 0..8 {
            if i >= dados.len() {
                break;
            }
            let (dist, comp) = melhor_corr(dados, i);
            if comp >= MIN_CORR {
                bits |= 1 << bit;
                let longe = (dist as u16).to_le_bytes();
                saida.push(longe[0]);
                saida.push(longe[1]);
                saida.push((comp - MIN_CORR) as u8);
                i += comp;
            } else {
                saida.push(dados[i]);
                i += 1;
            }
        }
        saida[marco] = bits;
    }
    saida
}

/// Abre o LZSS até `original` bytes (cópia byte a byte: acerta a
/// sobreposição; qualquer conta fora do trilho recusa em português).
fn lzss_abrir(dados: &[u8], original: u64) -> Result<Vec<u8>, String> {
    if original > TETO_ARQUIVO {
        return Err("erro: entrada do .click grande demais".to_string());
    }
    let mut saida: Vec<u8> = Vec::new();
    let mut pos = 0;
    while (saida.len() as u64) < original {
        if pos >= dados.len() {
            return Err("erro: pacote .click truncado".to_string());
        }
        let controle = dados[pos];
        pos += 1;
        for bit in 0..8 {
            if (saida.len() as u64) >= original {
                break;
            }
            if controle & (1 << bit) == 0 {
                if pos >= dados.len() {
                    return Err("erro: pacote .click truncado".to_string());
                }
                saida.push(dados[pos]);
                pos += 1;
            } else {
                if pos + 3 > dados.len() {
                    return Err("erro: pacote .click truncado".to_string());
                }
                let dist = u16::from_le_bytes([dados[pos], dados[pos + 1]]) as usize;
                let comp = dados[pos + 2] as usize + MIN_CORR;
                pos += 3;
                if dist == 0 || dist > JANELA_LZSS || dist > saida.len() {
                    return Err("erro: pacote .click inválido".to_string());
                }
                for _ in 0..comp {
                    let b = saida[saida.len() - dist];
                    saida.push(b);
                    if (saida.len() as u64) > original {
                        return Err("erro: pacote .click inválido".to_string());
                    }
                }
            }
        }
    }
    if pos != dados.len() {
        return Err("erro: pacote .click inválido".to_string());
    }
    Ok(saida)
}

/// Monta o pacote a partir das entradas (ordena pelo caminho: saída
/// determinística; caminho duplicado recusa em português).
pub fn montar_click(entradas: &[EntradaClick]) -> Result<Vec<u8>, String> {
    let mut ordem: Vec<&EntradaClick> = entradas.iter().collect();
    ordem.sort_by(|a, b| a.caminho.cmp(&b.caminho));
    let mut saida = Vec::new();
    saida.extend_from_slice(MAGIA_CLICK);
    saida.extend_from_slice(&VERSAO_CLICK.to_le_bytes());
    saida.extend_from_slice(&(ordem.len() as u32).to_le_bytes());
    let mut anterior = "";
    for entrada in ordem {
        if entrada.caminho == anterior {
            return Err(format!("erro: caminho duplicado no pacote: {}", entrada.caminho));
        }
        anterior = &entrada.caminho;
        let comprimido = lzss_comprimir(&entrada.bytes);
        let (metodo, guardados) = if comprimido.len() < entrada.bytes.len() {
            (1u8, comprimido.as_slice())
        } else {
            (0u8, entrada.bytes.as_slice())
        };
        saida.extend_from_slice(&(entrada.caminho.len() as u32).to_le_bytes());
        saida.extend_from_slice(entrada.caminho.as_bytes());
        saida.extend_from_slice(&(entrada.bytes.len() as u64).to_le_bytes());
        saida.push(metodo);
        saida.extend_from_slice(&(guardados.len() as u64).to_le_bytes());
        saida.extend_from_slice(guardados);
    }
    let soma = fnv1a64(&saida);
    saida.extend_from_slice(&soma.to_le_bytes());
    Ok(saida)
}

/// Abre e verifica o pacote (mágica, versão, limites, soma e consumo
/// exato): devolve as entradas com os bytes originais.
pub fn listar_click(pacote: &[u8]) -> Result<Vec<EntradaClick>, String> {
    let mut pos = 0;
    if pacote.len() < MAGIA_CLICK.len() + 2 || &pacote[..MAGIA_CLICK.len()] != MAGIA_CLICK {
        return Err("erro: não é um pacote .click do uStudio".to_string());
    }
    pos += MAGIA_CLICK.len();
    if ler_u16(pacote, &mut pos)? != VERSAO_CLICK {
        return Err("erro: versão do .click não suportada".to_string());
    }
    let total = ler_u32(pacote, &mut pos)?;
    if total > 100_000 {
        return Err("erro: pacote .click grande demais".to_string());
    }
    let mut entradas = Vec::new();
    let mut soma_bytes: u64 = 0;
    for _ in 0..total {
        let caminho_len = ler_u32(pacote, &mut pos)? as usize;
        if caminho_len == 0 || caminho_len > (1 << 20) || pos + caminho_len > pacote.len() {
            return Err("erro: pacote .click inválido".to_string());
        }
        let caminho = std::str::from_utf8(&pacote[pos..pos + caminho_len])
            .map_err(|_| "erro: pacote .click inválido".to_string())?
            .to_string();
        pos += caminho_len;
        let original = ler_u64(pacote, &mut pos)?;
        if pos >= pacote.len() {
            return Err("erro: pacote .click truncado".to_string());
        }
        let metodo = pacote[pos];
        pos += 1;
        if metodo > 1 {
            return Err("erro: pacote .click inválido".to_string());
        }
        let guardado_len = ler_u64(pacote, &mut pos)? as usize;
        if guardado_len > pacote.len() || pos + guardado_len > pacote.len() {
            return Err("erro: pacote .click truncado".to_string());
        }
        let guardados = &pacote[pos..pos + guardado_len];
        pos += guardado_len;
        let bytes = if metodo == 1 {
            lzss_abrir(guardados, original)?
        } else {
            if guardado_len as u64 != original || original > TETO_ARQUIVO {
                return Err("erro: pacote .click inválido".to_string());
            }
            guardados.to_vec()
        };
        soma_bytes = soma_bytes
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| "erro: pacote .click grande demais".to_string())?;
        if soma_bytes > TETO_PACOTE {
            return Err("erro: pacote .click grande demais".to_string());
        }
        entradas.push(EntradaClick { caminho, bytes });
    }
    if pos + 8 != pacote.len() {
        return Err("erro: pacote .click inválido".to_string());
    }
    let mut soma_casa = [0u8; 8];
    soma_casa.copy_from_slice(&pacote[pos..pos + 8]);
    if fnv1a64(&pacote[..pos]) != u64::from_le_bytes(soma_casa) {
        return Err("erro: soma do .click não confere (arquivo adulterado)".to_string());
    }
    Ok(entradas)
}

/// Coleta os arquivos regulares da raiz em ordem (`(relativo, absoluto)`):
/// pula pontilhados (estado de ferramenta em geral), o canvas da
/// ferramenta, links, temporários e os `ignorar` (destino + temporário
/// dele); caminho fora da raiz recusa em português.
fn coletar_arquivos(
    raiz: &Path,
    ignorar: &[String],
) -> Result<Vec<(String, PathBuf)>, String> {
    fn visitar(
        dir: &Path,
        raiz: &Path,
        ignorar: &[String],
        saida: &mut Vec<(String, PathBuf)>,
    ) -> Result<(), String> {
        let mut filhos: Vec<PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("erro: listar {}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        filhos.sort();
        for caminho in filhos {
            let nome = caminho
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("erro: nome inválido: {}", caminho.display()))?;
            // Pontilhados não embarcam (estado de ferramenta em geral),
            // menos o `.ustudio` da raiz: as configs locais moram nele.
            if nome.contains(".tmp-") {
                continue;
            }
            let entra_oculto = nome == ".ustudio" && dir == raiz;
            if nome.starts_with('.') && !entra_oculto {
                continue;
            }
            let tipo = std::fs::symlink_metadata(&caminho)
                .map_err(|e| format!("erro: ler {}: {e}", caminho.display()))?;
            if tipo.file_type().is_symlink() || !tipo.is_file() && !tipo.is_dir() {
                continue;
            }
            if tipo.is_dir() {
                visitar(&caminho, raiz, ignorar, saida)?;
                continue;
            }
            let relativo = caminho
                .strip_prefix(raiz)
                .map_err(|_| format!("erro: caminho fora do projeto: {}", caminho.display()))?
                .to_string_lossy()
                .replace('\\', "/");
            if relativo.is_empty()
                || relativo.starts_with("../")
                || relativo.contains("/../")
                || ignorar.iter().any(|n| n == &relativo)
                || relativo == FORA_DO_PACOTE
            {
                continue;
            }
            saida.push((relativo, caminho));
        }
        Ok(())
    }
    let mut saida = Vec::new();
    visitar(raiz, raiz, ignorar, &mut saida)?;
    saida.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(saida)
}

/// Comprime a raiz do projeto em `.click`, de forma síncrona e atômica:
/// audita os metadados pelo verificador da loja (pendência barra com
/// `erro: …` antes de ler qualquer fonte), coleta fonte, assets e
/// configs locais com caminhos relativos, e grava via temporário +
/// `rename`. Recomprimir dá byte a byte, e re-exportar conteúdo
/// idêntico aborta sem reescrever (M60.2). Não toca nos `.qml` nem na
/// sessão de edição. O destino precisa terminar em `.click`; existente
/// que não seja pacote nosso não é sobrescrito.
pub fn comprimir_click_em(raiz: &Path, destino: &Path) -> Result<ResumoPacote, String> {
    if !raiz.is_dir() {
        return Err(format!(
            "erro: pasta do projeto não encontrada: {}",
            raiz.display()
        ));
    }
    if let Some(pendencia) = ustudio_core::loja::verificar(raiz).first() {
        return Err(format!(
            "erro: projeto com pendência da loja ({}:{}|{}|{}): ajuste os manifestos antes de empacotar",
            pendencia.arquivo, pendencia.linha, pendencia.regra, pendencia.mensagem
        ));
    }
    if destino.extension().and_then(|e| e.to_str()) != Some("click") {
        return Err(format!(
            "erro: destino precisa terminar em .click: {}",
            destino.display()
        ));
    }
    if destino.exists() {
        let atual = std::fs::read(destino)
            .map_err(|e| format!("erro: ler destino {}: {e}", destino.display()))?;
        if listar_click(&atual).is_err() {
            return Err(format!(
                "erro: recuso sobrescrever {} (não é um pacote .click)",
                destino.display()
            ));
        }
    } else if let Some(pai) = destino.parent() {
        if !pai.as_os_str().is_empty() {
            std::fs::create_dir_all(pai)
                .map_err(|e| format!("erro: criar pasta do destino {}: {e}", pai.display()))?;
        }
    }
    let nome_destino = destino
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("erro: nome inválido: {}", destino.display()))?;
    let tmp = destino.with_file_name(format!(".{nome_destino}.tmp-{}-ustudio", std::process::id()));
    let ignorar = match (destino.strip_prefix(raiz), tmp.strip_prefix(raiz)) {
        (Ok(d), Ok(t)) => vec![
            d.to_string_lossy().replace('\\', "/"),
            t.to_string_lossy().replace('\\', "/"),
        ],
        _ => vec![],
    };
    let mut entradas = Vec::new();
    for (relativo, absoluto) in coletar_arquivos(raiz, &ignorar)? {
        let bytes = std::fs::read(&absoluto)
            .map_err(|e| format!("erro: ler {relativo}: {e}"))?;
        if bytes.len() as u64 > TETO_LEITURA {
            return Err(format!("erro: arquivo grande demais para empacotar: {relativo}"));
        }
        entradas.push(EntradaClick { caminho: relativo, bytes });
    }
    let pacote = montar_click(&entradas)?;
    if destino.exists() {
        if let Ok(atual) = std::fs::read(destino) {
            if atual == pacote {
                return Ok(ResumoPacote {
                    caminho: destino.to_path_buf(),
                    bytes: pacote.len() as u64,
                    arquivos: entradas.len(),
                });
            }
        }
    }
    if let Err(e) = std::fs::write(&tmp, &pacote) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("erro: gravar {}: {e}", destino.display()));
    }
    if let Err(e) = std::fs::rename(&tmp, destino) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("erro: gravar {}: {e}", destino.display()));
    }
    Ok(ResumoPacote {
        caminho: destino.to_path_buf(),
        bytes: pacote.len() as u64,
        arquivos: entradas.len(),
    })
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
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra/qml");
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
        assert_eq!(log, super::log_arquivo());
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
        let cauda = std::fs::read_to_string(super::log_arquivo()).expect("log");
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

    /// Base mínima com ícone (o `Icon` do desktop precisa do arquivo no disco).
    fn base_manifestos(nome: &str) -> PathBuf {
        let base =
            std::env::temp_dir().join(format!("ustudio-m331-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("assets")).expect("assets");
        std::fs::write(
            base.join("assets/logo.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"96\" height=\"96\"></svg>\n",
        )
        .expect("ícone");
        base
    }

    /// Metadados válidos (espelham `packaging/openstore/manifest.json`).
    fn meta_boa() -> super::MetadadosPacote {
        super::MetadadosPacote {
            app_id: "amostra.ustudio".to_string(),
            nome: "Amostra".to_string(),
            descricao: "Amostra do uStudio".to_string(),
            versao: "1.0.0".to_string(),
            mantenedor: "uStudio <ustudio@example.com>".to_string(),
            framework: "ubuntu-sdk-20.04.1".to_string(),
        }
    }

    /// Arquivos que a fábrica pode ter escrito (inclui temporários).
    fn escritos(base: &Path) -> Vec<String> {
        let mut nomes: Vec<String> = std::fs::read_dir(base)
            .map(|e| {
                e.filter_map(|e| {
                    e.ok()
                        .and_then(|e| e.file_name().to_str().map(str::to_string))
                })
                .collect()
            })
            .unwrap_or_default();
        nomes.sort();
        nomes
    }

    /// M33.1: a fábrica escreve o trio no formato canônico e o projeto
    /// passa limpo no verificador da loja.
    #[test]
    fn manifestos_geram_trio_publicavel() {
        let base = base_manifestos("trio");
        let saidas = super::gerar_manifestos_em(&base, &meta_boa()).expect("gera");
        assert_eq!(
            saidas,
            vec![
                "manifest.json".to_string(),
                "amostra.ustudio.apparmor".to_string(),
                "amostra.ustudio.desktop".to_string(),
            ],
            "confirma os três: {saidas:?}"
        );
        let manifesto =
            std::fs::read_to_string(base.join("manifest.json")).expect("manifesto existe");
        assert!(manifesto.contains("\"name\": \"amostra.ustudio\""), "{manifesto}");
        assert!(manifesto.contains("\"title\": \"Amostra\""), "{manifesto}");
        assert!(manifesto.contains("\"description\": \"Amostra do uStudio\""), "{manifesto}");
        assert!(manifesto.contains("\"version\": \"1.0.0\""), "{manifesto}");
        assert!(
            manifesto.contains("\"apparmor\": \"amostra.ustudio.apparmor\""),
            "{manifesto}"
        );
        assert!(
            manifesto.contains("\"desktop\": \"amostra.ustudio.desktop\""),
            "{manifesto}"
        );
        let apparmor =
            std::fs::read_to_string(base.join("amostra.ustudio.apparmor")).expect("apparmor existe");
        let valor: serde_json::Value = serde_json::from_str(&apparmor).expect("apparmor é JSON");
        assert_eq!(
            valor.get("policy_groups"),
            Some(&serde_json::json!(["networking"])),
            "{apparmor}"
        );
        assert!(
            valor.get("policy_version").is_some_and(|v| v.is_number()),
            "policy_version numeral: {apparmor}"
        );
        let atalho =
            std::fs::read_to_string(base.join("amostra.ustudio.desktop")).expect("desktop existe");
        for linha in [
            "[Desktop Entry]",
            "Name=Amostra",
            "Exec=qmlscene qml/Main.qml",
            "Icon=assets/logo.svg",
            "Terminal=false",
            "Type=Application",
            "X-Lomiri-Touch=true",
        ] {
            assert!(atalho.lines().any(|l| l == linha), "falta {linha}: {atalho}");
        }
        assert!(
            ustudio_core::loja::verificar(&base).is_empty(),
            "gerado já publica"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M33.1: regerar é idempotente (não reescreve, A→B→A byte a byte).
    #[test]
    fn manifestos_regeneracao_idempotente() {
        let base = base_manifestos("idem");
        super::gerar_manifestos_em(&base, &meta_boa()).expect("gera");
        let antes: Vec<(String, String)> = ["manifest.json", "amostra.ustudio.apparmor", "amostra.ustudio.desktop"]
            .iter()
            .map(|n| {
                (
                    (*n).to_string(),
                    std::fs::read_to_string(base.join(n)).expect("lê"),
                )
            })
            .collect();
        let tempos: Vec<std::time::SystemTime> = antes
            .iter()
            .map(|(n, _)| {
                std::fs::metadata(base.join(n))
                    .expect("meta")
                    .modified()
                    .expect("tempo")
            })
            .collect();
        super::gerar_manifestos_em(&base, &meta_boa()).expect("regera");
        for ((nome, texto), tempo) in antes.iter().zip(tempos.iter()) {
            assert_eq!(&std::fs::read_to_string(base.join(nome)).expect("relê"), texto, "{nome}");
            assert_eq!(
                std::fs::metadata(base.join(nome)).expect("meta2").modified().expect("tempo2"),
                *tempo,
                "{nome} intacto"
            );
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M33.1: metadado ausente ou malformado barra em português sem gravar nada.
    #[test]
    fn manifestos_recusam_campo_invalido_sem_gravar() {
        let casos: Vec<(&str, super::MetadadosPacote)> = vec![
            ("app-id", super::MetadadosPacote { app_id: "AMOSTRA".to_string(), ..meta_boa() }),
            ("nome", super::MetadadosPacote { nome: "  ".to_string(), ..meta_boa() }),
            ("descricao", super::MetadadosPacote { descricao: String::new(), ..meta_boa() }),
            ("versao", super::MetadadosPacote { versao: "1.0".to_string(), ..meta_boa() }),
            ("mantenedor", super::MetadadosPacote { mantenedor: "SemEmail".to_string(), ..meta_boa() }),
            ("framework", super::MetadadosPacote { framework: "ubuntu-16.04".to_string(), ..meta_boa() }),
        ];
        for (campo, meta) in casos {
            let base = base_manifestos(&format!("ruim-{campo}"));
            let erro = super::gerar_manifestos_em(&base, &meta).expect_err(campo);
            assert!(erro.starts_with("erro: "), "{campo}: {erro}");
            assert!(
                !base.join("manifest.json").exists()
                    && !base.join("amostra.ustudio.apparmor").exists()
                    && !base.join("AMOSTRA.apparmor").exists()
                    && escritos(&base).iter().all(|n| !n.contains(".tmp-")),
                "{campo} nada parcial: {:?}",
                escritos(&base)
            );
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    /// M33.1: a recusa preserva o trio válido que já estava no disco.
    #[test]
    fn manifestos_recusa_preserva_existentes() {
        let base = base_manifestos("preserva");
        super::gerar_manifestos_em(&base, &meta_boa()).expect("gera");
        let antes = std::fs::read_to_string(base.join("manifest.json")).expect("lê");
        let ruim = super::MetadadosPacote { versao: "quebrada".to_string(), ..meta_boa() };
        let erro = super::gerar_manifestos_em(&base, &ruim).expect_err("versão ruim");
        assert!(erro.starts_with("erro: "), "{erro}");
        assert_eq!(
            std::fs::read_to_string(base.join("manifest.json")).expect("relê"),
            antes,
            "trio intacto"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M33.1: a fábrica não toca nos `.qml` nem no desfazer (trava A→B→A).
    #[test]
    fn manifestos_nao_tocam_na_sessao_qml() {
        let base = base_manifestos("sessao");
        std::fs::create_dir_all(base.join("qml")).expect("qml");
        let fonte = "import QtQuick 2.15\n\nItem {\n}\n";
        std::fs::write(base.join("qml/Main.qml"), fonte).expect("fonte");
        let sessao = crate::sessao::SessaoEdicao::abrir(&base).expect("sessão");
        let (desfazer, refazer) = sessao.passos();
        super::gerar_manifestos_em(&base, &meta_boa()).expect("gera");
        assert_eq!(sessao.passos(), (desfazer, refazer), "desfazer intacto");
        assert_eq!(
            std::fs::read_to_string(base.join("qml/Main.qml")).expect("relê"),
            fonte,
            "fonte intacta"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M60.1: hardware da página vira política de confinamento —
    /// mapeamento puro tipo → grupo, ordem canônica do ticket,
    /// sem repetir e sem inventar para tipo comum.
    #[test]
    fn m60_1_politicas_mapeiam_hardware() {
        use super::politicas_para_tipos;
        let rede = vec!["networking".to_string()];
        assert_eq!(politicas_para_tipos(&[]), rede);
        assert_eq!(politicas_para_tipos(&["Button", "Page"]), rede);
        let com = |extras: &[&str]| {
            let mut base = rede.clone();
            base.extend(extras.iter().map(|e| e.to_string()));
            base
        };
        assert_eq!(politicas_para_tipos(&["Camera"]), com(&["camera"]));
        assert_eq!(
            politicas_para_tipos(&["BluetoothDiscoveryModel"]),
            com(&["bluetooth"])
        );
        assert_eq!(
            politicas_para_tipos(&["BluetoothSocket"]),
            com(&["bluetooth"])
        );
        assert_eq!(
            politicas_para_tipos(&["PositionSource"]),
            com(&["location"])
        );
        // Não há grupo de telefonia na lista oficial (docs.ubports.com,
        // AppArmor Policy Groups): inventar um faz a loja recusar o pacote.
        assert_eq!(politicas_para_tipos(&["SmsModel"]), rede);
        assert_eq!(politicas_para_tipos(&["VoiceCallManager"]), rede);
        assert_eq!(politicas_para_tipos(&["Audio"]), com(&["audio"]));
        assert_eq!(politicas_para_tipos(&["Gyroscope"]), com(&["sensors"]));
        assert_eq!(
            politicas_para_tipos(&["Accelerometer", "Compass", "ProximitySensor"]),
            com(&["sensors"])
        );
        assert_eq!(politicas_para_tipos(&["Video"]), com(&["video"]));
        assert_eq!(
            politicas_para_tipos(&["Audio", "VoiceCallManager", "Camera", "Camera", "Button"]),
            com(&["camera", "audio"])
        );
    }

    /// Tipos distintos da árvore, ordenados (andaime do teste: a
    /// fábrica recebe a lista pronta — ver `politicas_para_tipos`).
    fn tipos_ordenados(doc: &ustudio_core::qml_source::QmlDocument) -> Vec<String> {
        let mut tipos: Vec<String> = doc
            .objects
            .iter()
            .map(|o| o.type_name.clone())
            .collect();
        tipos.sort();
        tipos.dedup();
        tipos
    }

    /// M60.1: a varredura coleta os tipos distintos da árvore QML,
    /// ordenados (a fábrica deriva as políticas daqui).
    #[test]
    fn m60_1_tipos_da_pagina_varrem_arvore() {
        let doc = ustudio_core::qml_source::parse(
            Path::new("a.qml"),
            "import Lomiri.Components 1.3\n\nPage {\n    SmsModel {\n        id: sms\n    }\n    Column {\n        Camera {\n            id: cam\n        }\n        Camera {\n            id: cam2\n        }\n    }\n}\n",
        )
        .expect("parseia");
        let tipos = tipos_ordenados(&doc);
        assert!(tipos.contains(&"SmsModel".to_string()), "{tipos:?}");
        assert!(tipos.contains(&"Camera".to_string()), "{tipos:?}");
        assert!(tipos.contains(&"Page".to_string()), "{tipos:?}");
        assert!(tipos.contains(&"Column".to_string()), "{tipos:?}");
        let mut ordenados = tipos.clone();
        ordenados.sort();
        ordenados.dedup();
        assert_eq!(tipos, ordenados, "únicos e ordenados: {tipos:?}");
    }

    /// M60.1: o apparmor injeta só as políticas do hardware
    /// presente na página; o manifesto segue canônico.
    #[test]
    fn m60_1_apparmor_injeta_politicas_do_hardware() {
        let base = base_manifestos("politicas");
        let politicas = super::politicas_para_tipos(&["Camera", "SmsModel", "Button"]);
        assert_eq!(
            politicas,
            vec!["networking".to_string(), "camera".to_string()],
            "{politicas:?}"
        );
        let saidas =
            super::gerar_manifestos_com_politicas_em(&base, &meta_boa(), &politicas)
                .expect("gera");
        assert_eq!(saidas.len(), 3, "{saidas:?}");
        let apparmor =
            std::fs::read_to_string(base.join("amostra.ustudio.apparmor")).expect("apparmor existe");
        let valor: serde_json::Value = serde_json::from_str(&apparmor).expect("apparmor é JSON");
        assert_eq!(
            valor.get("policy_groups"),
            Some(&serde_json::json!(["networking", "camera"])),
            "{apparmor}"
        );
        let manifesto =
            std::fs::read_to_string(base.join("manifest.json")).expect("manifesto existe");
        assert!(manifesto.contains("\"name\": \"amostra.ustudio\""), "{manifesto}");
        assert!(
            ustudio_core::loja::verificar(&base).is_empty(),
            "gerado já publica"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M60.1: política malformada ou ausente recusa em português
    /// sem gravar nada.
    #[test]
    fn m60_1_politica_malformada_recusa_sem_gravar() {
        let casos: Vec<Vec<String>> = vec![
            vec![],
            vec!["".to_string()],
            vec!["networking".to_string(), "CAMERA".to_string()],
            vec!["networking".to_string(), "cam era".to_string()],
        ];
        for (i, politicas) in casos.iter().enumerate() {
            let base = base_manifestos(&format!("politica-ruim-{i}"));
            let erro =
                super::gerar_manifestos_com_politicas_em(&base, &meta_boa(), politicas)
                    .expect_err("política ruim");
            assert!(erro.starts_with("erro: "), "{erro}");
            assert!(
                !base.join("manifest.json").exists()
                    && escritos(&base).iter().all(|n| !n.contains(".tmp-")),
                "nada parcial: {:?}",
                escritos(&base)
            );
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    /// M60.1: descrição com escape/controle e app id que fuga do
    /// repo recusam em português sem gravar nada.
    #[test]
    fn m60_1_metadados_sujos_recusam_sem_gravar() {
        let casos: Vec<(&str, super::MetadadosPacote)> = vec![
            (
                "descricao-quebra",
                super::MetadadosPacote {
                    descricao: "Linha1\nLinha2".to_string(),
                    ..meta_boa()
                },
            ),
            (
                "descricao-tab",
                super::MetadadosPacote {
                    descricao: "com\ttab".to_string(),
                    ..meta_boa()
                },
            ),
            (
                "app-id-barra",
                super::MetadadosPacote {
                    app_id: "a/b".to_string(),
                    ..meta_boa()
                },
            ),
            (
                "app-id-ponto-ponto",
                super::MetadadosPacote {
                    app_id: "a/../b".to_string(),
                    ..meta_boa()
                },
            ),
            (
                "app-id-maiuscula",
                super::MetadadosPacote {
                    app_id: "A.B".to_string(),
                    ..meta_boa()
                },
            ),
        ];
        for (campo, meta) in casos {
            let base = base_manifestos(&format!("sujo-{campo}"));
            let erro = super::gerar_manifestos_em(&base, &meta).expect_err(campo);
            assert!(erro.starts_with("erro: "), "{campo}: {erro}");
            assert!(
                !base.join("manifest.json").exists()
                    && escritos(&base).iter().all(|n| !n.contains(".tmp-")),
                "{campo} nada parcial: {:?}",
                escritos(&base)
            );
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    /// M60.1: id reverso de três segmentos (`com.ubuntu.developer`)
    /// publica limpo no verificador da loja.
    #[test]
    fn m60_1_id_reverso_trissegmentado_publica() {
        let base = base_manifestos("reverso");
        let meta = super::MetadadosPacote {
            app_id: "com.ubuntu.developer".to_string(),
            ..meta_boa()
        };
        let saidas = super::gerar_manifestos_em(&base, &meta).expect("gera");
        assert!(
            saidas.contains(&"com.ubuntu.developer.apparmor".to_string()),
            "{saidas:?}"
        );
        assert!(
            ustudio_core::loja::verificar(&base).is_empty(),
            "reverso publica"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M60.1: o trio sai da árvore — lê a página, deriva as
    /// políticas do hardware e grava publicável.
    #[test]
    fn m60_1_pagina_com_hardware_gera_politicas() {
        let base = base_manifestos("pagina-hw");
        std::fs::create_dir_all(base.join("qml/pages")).expect("páginas");
        let pagina = base.join("qml/pages/LoginPage.qml");
        std::fs::write(
            &pagina,
            "import Lomiri.Components 1.3\n\nPage {\n    Camera {\n        id: cam\n    }\n    Audio {\n        id: som\n    }\n}\n",
        )
        .expect("página");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parseia");
        let tipos = tipos_ordenados(&doc);
        let refs: Vec<&str> = tipos.iter().map(String::as_str).collect();
        let politicas = super::politicas_para_tipos(&refs);
        let saidas =
            super::gerar_manifestos_com_politicas_em(&base, &meta_boa(), &politicas)
                .expect("gera");
        assert_eq!(saidas.len(), 3, "{saidas:?}");
        let apparmor =
            std::fs::read_to_string(base.join("amostra.ustudio.apparmor")).expect("apparmor existe");
        let valor: serde_json::Value = serde_json::from_str(&apparmor).expect("apparmor é JSON");
        assert_eq!(
            valor.get("policy_groups"),
            Some(&serde_json::json!(["networking", "camera", "audio"])),
            "{apparmor}"
        );
        assert!(
            ustudio_core::loja::verificar(&base).is_empty(),
            "gerado já publica"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M60.1: regerar com as mesmas políticas não reescreve o
    /// apparmor (mtime intacto, A→B→A byte a byte).
    #[test]
    fn m60_1_politicas_regeneracao_idempotente() {
        let base = base_manifestos("politicas-idem");
        let politicas = super::politicas_para_tipos(&["PositionSource", "Audio"]);
        super::gerar_manifestos_com_politicas_em(&base, &meta_boa(), &politicas)
            .expect("gera");
        let caminho = base.join("amostra.ustudio.apparmor");
        let antes = std::fs::read_to_string(&caminho).expect("lê");
        let tempo = std::fs::metadata(&caminho).expect("meta").modified().expect("tempo");
        super::gerar_manifestos_com_politicas_em(&base, &meta_boa(), &politicas)
            .expect("regera");
        assert_eq!(&std::fs::read_to_string(&caminho).expect("relê"), &antes, "conteúdo");
        assert_eq!(
            std::fs::metadata(&caminho).expect("meta2").modified().expect("tempo2"),
            tempo,
            "intacto"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Base com fonte, assets, configs e o trio M33.1 (pronta para comprimir).
    fn base_click(nome: &str) -> PathBuf {
        let base = base_manifestos(nome);
        std::fs::create_dir_all(base.join("qml/pages")).expect("páginas");
        std::fs::write(base.join("qml/Main.qml"), "import QtQuick 2.12\nItem {\n}\n")
            .expect("main");
        std::fs::write(
            base.join("qml/pages/Inicial.qml"),
            "import QtQuick 2.12\nItem {\n}\n",
        )
        .expect("página");
        std::fs::write(base.join("assets/repetitivo.txt"), "ABCD".repeat(2000))
            .expect("repetitivo");
        std::fs::create_dir_all(base.join(".ustudio")).expect("oculto");
        std::fs::write(
            base.join(".ustudio/designer.json"),
            "{\n\"home\": \"Inicial.qml\",\n\"ignorar\": []\n}\n",
        )
        .expect("configs");
        std::fs::write(base.join(".ustudio/canvas.json"), "{\"posicoes\": {}}\n")
            .expect("canvas");
        super::gerar_manifestos_em(&base, &meta_boa()).expect("trio");
        base
    }

    /// Destino fora da raiz (a pasta nem existe: o motor a cria).
    fn destino_fora(nome: &str) -> PathBuf {
        let pasta =
            std::env::temp_dir().join(format!("ustudio-m332-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        pasta.join("app.click")
    }

    /// M33.2: o `.click` abre como pacote válido com fonte, assets,
    /// configs e os manifestos do M33.1, byte a byte.
    #[test]
    fn click_comprime_e_reabre_valido() {
        let base = base_click("valido");
        let destino = destino_fora("valido");
        let resumo = super::comprimir_click_em(&base, &destino).expect("comprime");
        assert_eq!(resumo.caminho, destino, "caminho");
        assert!(resumo.bytes > 0 && resumo.arquivos >= 7, "{resumo:?}");
        let pacote = std::fs::read(&destino).expect("pacote existe");
        assert_eq!(resumo.bytes, pacote.len() as u64, "tamanho confere");
        assert!(
            pacote.starts_with(b"USTUDIO-CLICK\x00\x01\x00"),
            "mágica + versão"
        );
        let entradas = super::listar_click(&pacote).expect("abre");
        let nomes: Vec<&str> = entradas.iter().map(|e| e.caminho.as_str()).collect();
        let mut ordem = nomes.clone();
        ordem.sort();
        assert_eq!(nomes, ordem, "ordem determinística: {nomes:?}");
        for esperado in [
            "manifest.json",
            "amostra.ustudio.apparmor",
            "amostra.ustudio.desktop",
            "assets/logo.svg",
            "assets/repetitivo.txt",
            "qml/Main.qml",
            "qml/pages/Inicial.qml",
            ".ustudio/designer.json",
        ] {
            let achada = entradas.iter().find(|e| e.caminho == esperado);
            let fonte = std::fs::read(base.join(esperado)).expect("fonte existe");
            assert_eq!(
                achada.map(|e| &e.bytes),
                Some(&fonte),
                "{esperado} byte a byte"
            );
        }
        assert!(
            entradas.iter().all(|e| e.caminho != ".ustudio/canvas.json"),
            "estado de ferramenta não embarca"
        );
        assert!(
            entradas.iter().all(|e| !e.caminho.contains('\\') && !e.caminho.starts_with('/')),
            "caminhos relativos: {nomes:?}"
        );
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(destino.parent().expect("pasta"));
    }

    /// M33.2: conteúdo repetitivo sai menor (compressão física de verdade).
    #[test]
    fn click_comprime_conteudo_repetitivo() {
        let base = base_click("comprime");
        let destino = destino_fora("comprime");
        super::comprimir_click_em(&base, &destino).expect("comprime");
        let tamanho = std::fs::metadata(&destino).expect("meta").len();
        assert!(
            tamanho < 4000,
            "8 KiB repetitivos colapsam: {tamanho} bytes"
        );
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(destino.parent().expect("pasta"));
    }

    /// M33.2: sem manifestos, barra em português sem escrever nada.
    #[test]
    fn click_recusa_sem_metadados() {
        let base = base_manifestos("sem-meta");
        let destino = destino_fora("sem-meta");
        let erro = super::comprimir_click_em(&base, &destino).expect_err("sem trio");
        assert!(erro.starts_with("erro: "), "{erro}");
        assert!(erro.contains("manifest"), "{erro}");
        assert!(!destino.exists(), "nada parcial");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M33.2: destino precisa terminar em `.click`.
    #[test]
    fn click_recusa_destino_sem_sufixo() {
        let base = base_click("sufixo");
        let destino = destino_fora("sufixo").with_extension("zip");
        let erro = super::comprimir_click_em(&base, &destino).expect_err("sufixo");
        assert!(erro.starts_with("erro: "), "{erro}");
        assert!(erro.contains(".click"), "{erro}");
        assert!(!destino.exists(), "nada parcial");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M33.2: recusa sobrescrever arquivo que não é `.click` (conteúdo intacto).
    #[test]
    fn click_recusa_sobrescrever_nao_click() {
        let base = base_click("sobrescreve");
        let destino = destino_fora("sobrescreve");
        std::fs::create_dir_all(destino.parent().expect("pasta")).expect("pasta");
        std::fs::write(&destino, "conteúdo alheio".as_bytes()).expect("alheio");
        let erro = super::comprimir_click_em(&base, &destino).expect_err("alheio");
        assert!(erro.starts_with("erro: "), "{erro}");
        assert_eq!(
            std::fs::read(&destino).expect("relê"),
            "conteúdo alheio".as_bytes(),
            "alheio intacto"
        );
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(destino.parent().expect("pasta"));
    }

    /// M33.2: falha de IO barra em português sem meio-pacote nem temporários.
    #[test]
    fn click_falha_io_sem_parcial() {
        let base = base_click("io");
        let pasta =
            std::env::temp_dir().join(format!("ustudio-m332-io-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).expect("pasta");
        std::fs::write(pasta.join("arquivo"), b"x").expect("arquivo");
        let destino = pasta.join("arquivo/app.click");
        let erro = super::comprimir_click_em(&base, &destino).expect_err("IO");
        assert!(erro.starts_with("erro: "), "{erro}");
        assert!(
            escritos(&pasta).iter().all(|n| !n.ends_with(".click") && !n.contains(".tmp-")),
            "sem resíduos: {:?}",
            escritos(&pasta)
        );
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// M33.2: recomprimir é determinístico (byte a byte), inclusive com o
    /// destino dentro da raiz (auto-exclusão) e por cima do próprio `.click`.
    #[test]
    fn click_deterministico_idempotente() {
        let base = base_click("deterministico");
        let destino = base.join("app.click");
        super::comprimir_click_em(&base, &destino).expect("comprime");
        let antes = std::fs::read(&destino).expect("lê");
        super::comprimir_click_em(&base, &destino).expect("recomprime");
        assert_eq!(std::fs::read(&destino).expect("relê"), antes, "byte a byte");
        let entradas = super::listar_click(&antes).expect("abre");
        assert!(
            entradas.iter().all(|e| e.caminho != "app.click"),
            "destino fora do próprio pacote"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M33.2: bytes corrompidos recusam com erro em português.
    #[test]
    fn click_rejeita_bytes_corrompidos() {
        let base = base_click("corrompido");
        let destino = destino_fora("corrompido");
        super::comprimir_click_em(&base, &destino).expect("comprime");
        let integro = std::fs::read(&destino).expect("lê");
        let mut truncado = integro.clone();
        truncado.truncate(integro.len() / 2);
        for (caso, bytes) in [
            ("magia", b"NAO-EH-CLICK!!!".to_vec()),
            ("truncado", truncado),
        ] {
            let erro = super::listar_click(&bytes).expect_err(caso);
            assert!(erro.starts_with("erro: "), "{caso}: {erro}");
        }
        let mut adulterado = integro.clone();
        let ultimo = adulterado.len() - 1;
        adulterado[ultimo] ^= 0xFF;
        let erro = super::listar_click(&adulterado).expect_err("soma");
        assert!(erro.starts_with("erro: "), "{erro}");
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(destino.parent().expect("pasta"));
    }

    /// M60.2: o `.click` sai dos artefatos com as políticas do
    /// hardware da página (Camera vira `camera` no pacote).
    #[test]
    fn m60_2_click_da_pagina_embute_politicas_do_hardware() {
        let base = base_click("click-hw");
        std::fs::write(
            base.join("qml/pages/CameraPage.qml"),
            "import Lomiri.Components 1.3\n\nPage {\n    Camera {\n        id: cam\n    }\n}\n",
        )
        .expect("página");
        let pagina = base.join("qml/pages/CameraPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parseia");
        let mut tipos: Vec<String> = doc
            .objects
            .iter()
            .map(|o| o.type_name.clone())
            .collect();
        tipos.sort();
        tipos.dedup();
        let refs: Vec<&str> = tipos.iter().map(String::as_str).collect();
        let politicas = super::politicas_para_tipos(&refs);
        assert_eq!(
            politicas,
            vec!["networking".to_string(), "camera".to_string()],
            "{politicas:?}"
        );
        super::gerar_manifestos_com_politicas_em(&base, &meta_boa(), &politicas)
            .expect("trio");
        let destino = destino_fora("click-hw");
        let resumo = super::comprimir_click_em(&base, &destino).expect("comprime");
        assert!(resumo.bytes > 0, "{resumo:?}");
        let pacote = std::fs::read(&destino).expect("pacote existe");
        let entradas = super::listar_click(&pacote).expect("abre");
        let achada = entradas
            .iter()
            .find(|e| e.caminho == "amostra.ustudio.apparmor")
            .expect("apparmor no pacote");
        let fonte = std::fs::read(base.join("amostra.ustudio.apparmor")).expect("fonte existe");
        assert_eq!(&achada.bytes, &fonte, "apparmor byte a byte");
        let valor: serde_json::Value =
            serde_json::from_str(std::str::from_utf8(&achada.bytes).expect("utf8"))
                .expect("apparmor é JSON");
        assert_eq!(
            valor.get("policy_groups"),
            Some(&serde_json::json!(["networking", "camera"])),
            "{valor:?}"
        );
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(destino.parent().expect("pasta"));
    }

    /// M60.2: re-exportar o mesmo projeto não reescreve o `.click`
    /// (mtime intacto, conteúdo idêntico).
    #[test]
    fn m60_2_click_reexport_identico_nao_reescreve() {
        let base = base_click("click-idem");
        let destino = destino_fora("click-idem");
        super::comprimir_click_em(&base, &destino).expect("comprime");
        let antes = std::fs::read(&destino).expect("lê");
        let tempo = std::fs::metadata(&destino).expect("meta").modified().expect("tempo");
        super::comprimir_click_em(&base, &destino).expect("recomprime");
        assert_eq!(&std::fs::read(&destino).expect("relê"), &antes, "conteúdo");
        assert_eq!(
            std::fs::metadata(&destino).expect("meta2").modified().expect("tempo2"),
            tempo,
            "intacto"
        );
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(destino.parent().expect("pasta"));
    }

    /// M60.2: metadado inválido barra o fluxo antes de qualquer
    /// `.click` (valida primeiro, não empacota nada).
    #[test]
    fn m60_2_click_com_meta_invalida_recusa_sem_gravar() {
        let base = base_manifestos("click-meta-ruim");
        let meta = super::MetadadosPacote {
            descricao: "ruim\nquebra".to_string(),
            ..meta_boa()
        };
        let politicas = super::politicas_para_tipos(&["Camera"]);
        let erro =
            super::gerar_manifestos_com_politicas_em(&base, &meta, &politicas)
                .expect_err("meta ruim");
        assert!(erro.starts_with("erro: "), "{erro}");
        assert!(
            !base.join("manifest.json").exists(),
            "nada parcial: {:?}",
            escritos(&base)
        );
        let destino = destino_fora("click-meta-ruim");
        assert!(!destino.exists(), "sem pacote");
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(destino.parent().expect("pasta"));
    }

    /// M33.2: a compressão não toca nos `.qml` nem no desfazer.
    #[test]
    fn click_nao_toca_na_sessao_qml() {
        let base = base_click("sessao-click");
        let fonte = std::fs::read(base.join("qml/Main.qml")).expect("fonte");
        let sessao = crate::sessao::SessaoEdicao::abrir(&base).expect("sessão");
        let (desfazer, refazer) = sessao.passos();
        super::comprimir_click_em(&base, &destino_fora("sessao-click")).expect("comprime");
        assert_eq!(sessao.passos(), (desfazer, refazer), "desfazer intacto");
        assert_eq!(
            std::fs::read(base.join("qml/Main.qml")).expect("relê"),
            fonte,
            "fonte intacta"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
