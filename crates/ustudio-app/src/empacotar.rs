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
    crate::rodar::parar_pid_em(pid_arquivo, "nada empacotando no momento")
}

/// Para pelo `PRONTO` (`"ok|…"` ou `"erro: …"`).
pub fn parar() -> String {
    match parar_em(pid_arquivo()) {
        Ok(msg) => format!("ok|{msg}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Comando do empacotar para o `sh -c`: build na raiz do projeto, na
/// arquitetura das Configurações (`all` ou `amd64`).
#[must_use]
pub fn comando_empacotar(bin: &str, arch: &str) -> String {
    let aspas = |t: &str| format!("'{}'", t.replace('\'', "'\\''"));
    format!("exec {} build --arch {}", aspas(bin), aspas(arch))
}

/// Espera curta para falha imediata (2 s em fatias de 100 ms).
const ESPERA_FALHA: u32 = 20;

/// PID em execução (`None` quando ausente, ilegível ou morto).
fn pid_vivo() -> Option<u32> {
    crate::rodar::pid_vivo_em(pid_arquivo())
}

/// Aviso do build que terminou sozinho (código e cauda), lido uma vez.
static PRONTO: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Estado do empacotar para a tela: `"empacotando"`,
/// `"pronto|código|cauda"` (uma vez, depois que o build termina) ou `""`.
pub fn estado() -> String {
    crate::rodar::estado_em(pid_arquivo(), &PRONTO, "empacotando")
}

/// Espera o build terminar (colhe o processo, sem zumbi).
fn vigiar(filho: std::process::Child) {
    crate::rodar::vigiar_em(filho, pid_arquivo(), log_arquivo(), &PRONTO, "pronto");
}

/// Empacota com `bin build` na raiz destacado (M15.1). Devolve o log.
///
/// Falha cedo (morto em 2 s) vira erro com a última linha da saída.
pub fn empacotar_em(estado: &EstadoCanvas, bin: &str, arch: &str) -> Result<String, String> {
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
        .arg(comando_empacotar(bin, arch))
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
        "{{\n    \"policy_groups\": [\n        {grupos}\n    ],\n    \"policy_version\": {versao}\n}}\n",
        versao = crate::projeto::versao_politica(&meta.framework),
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
        crate::teste_util::executavel(&arq, corpo);
        arq
    }

    /// M15.1: stub que empacota com sucesso — log gravado, aviso `pronto`.
    #[test]
    fn empacota_com_stub_e_avisa_pronto() {
        let _bloqueio = BLOQUEIO.lock().unwrap();
        // Escreve no registro sem desviar: segura o BLOQUEIO_CONFIG para o
        // despacho não cair no desvio de um teste vizinho do Rodar.
        let _config = crate::processos::BLOQUEIO_CONFIG
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Dorme além da janela de falha imediata (2 s) e sai zerado.
        let ok = stub("ok", "#!/bin/sh\nsleep 3\necho build-ok \"$@\"\n");
        let origem = copia_amostra("ok");
        let log = super::empacotar_em(&estado_em(origem), ok.to_str().expect("texto"), "amd64")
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
        // A arquitetura das Configurações chega ao clickable.
        assert!(cauda.contains("build-ok build --arch amd64"), "{cauda}");
    }

    /// M15.1: binário ausente recusa explicando, sem despachar nada.
    #[test]
    fn empacotar_recusa_sem_bin() {
        let _bloqueio = BLOQUEIO.lock().unwrap();
        let origem = copia_amostra("sem-bin");
        let erro =
            super::empacotar_em(&estado_em(origem), "/bin/inexistente-xyz", "all").expect_err("sem bin");
        assert!(erro.starts_with("erro: sem "), "{erro}");
    }

    /// M15.1: build que morre cedo vira erro com código e cauda.
    #[test]
    fn empacotar_falha_cedo() {
        let _bloqueio = BLOQUEIO.lock().unwrap();
        // Despacha (escreve no registro) sem desviar: mesma trava acima.
        let _config = crate::processos::BLOQUEIO_CONFIG
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let cai = stub("cai", "#!/bin/sh\necho quebrou-tudo\nexit 3\n");
        let origem = copia_amostra("falha");
        let erro = super::empacotar_em(&estado_em(origem), cai.to_str().expect("texto"), "all")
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
}
