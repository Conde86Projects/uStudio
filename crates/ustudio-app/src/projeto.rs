//! Projeto aberto no Designer (T28): pasta com `clickable.yaml`.
//!
//! Lista `qml/pages/*.qml` (+ `qml/components/`), lê o `framework` do
//! `manifest.json` e o `home` de `.ustudio/designer.json`.

/// Projeto aberto: pastas relativas à raiz do projeto.
#[derive(Debug, Clone, PartialEq)]
pub struct Projeto {
    /// Raiz do projeto.
    pub raiz: std::path::PathBuf,
    /// `framework` do `manifest.json` (`None` quando ausente ou variável).
    pub framework: Option<String>,
    /// Páginas (`qml/pages/*.qml`, só o arquivo).
    pub paginas: Vec<String>,
    /// Componentes (`qml/components/*.qml`, só o arquivo).
    pub componentes: Vec<String>,
    /// Página inicial (`home` do `.ustudio/designer.json`).
    pub home: Option<String>,
}

/// Abre a pasta como projeto clickable.
///
/// # Erros
///
/// Sem `clickable.yaml` na raiz, recusa com faixa explicando.
pub fn abrir(raiz: &std::path::Path) -> Result<Projeto, String> {
    if !raiz.join("clickable.yaml").is_file() {
        return Err(
            "pasta sem clickable.yaml: abra a raiz do app (onde está o clickable.yaml)".to_string(),
        );
    }
    let paginas = listar_qml(&raiz.join("qml/pages"));
    let componentes = listar_qml(&raiz.join("qml/components"));
    let framework = ler_chave_texto(&raiz.join("manifest.json"))
        .or_else(|| ler_chave_texto(&raiz.join("manifest.json.in")))
        .filter(|valor| !valor.starts_with('$'));
    let mut projeto = Projeto {
        raiz: raiz.to_path_buf(),
        framework,
        paginas,
        componentes,
        home: None,
    };
    if let Some(home) = ler_chave_texto(&raiz.join(".ustudio/designer.json")) {
        if projeto.paginas.iter().any(|p| p == &home) {
            projeto.home = Some(home);
        }
    }
    Ok(projeto)
}

/// Marca a página inicial (`home` do `.ustudio/designer.json`).
///
/// # Erros
///
/// Página fora de `qml/pages` ou gravação impossível.
pub fn marcar_inicial(raiz: &std::path::Path, pagina: &str) -> Result<(), String> {
    if !pagina.ends_with(".qml")
        || pagina.contains(['/', '\\', '"', ':'])
        || !abrir(raiz)?.paginas.iter().any(|p| p == pagina)
    {
        return Err(format!("página inválida para inicial: {pagina}"));
    }
    let dir = raiz.join(".ustudio");
    std::fs::create_dir_all(&dir).map_err(|e| format!("criar .ustudio: {e}"))?;
    std::fs::write(
        dir.join("designer.json"),
        format!("{{\"home\": \"{pagina}\"}}\n"),
    )
    .map_err(|e| format!("gravar designer.json: {e}"))?;
    Ok(())
}

/// `.qml` da pasta (só o arquivo, ordenado); pasta ausente = vazio.
fn listar_qml(dir: &std::path::Path) -> Vec<String> {
    let Ok(entradas) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut nomes: Vec<String> = entradas
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("qml"))
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string))
        .collect();
    nomes.sort();
    nomes
}

/// Valor de `"chave": "valor"` num JSON raso (uma chave por linha basta).
fn ler_chave_texto(caminho: &std::path::Path) -> Option<String> {
    let texto = std::fs::read_to_string(caminho).ok()?;
    let chave = if caminho.ends_with("designer.json") {
        "home"
    } else {
        "framework"
    };
    for linha in texto.lines() {
        let (_, depois) = linha.split_once(chave).unwrap_or(("", ""));
        let (_, valor) = depois.split_once(':').unwrap_or(("", ""));
        if valor.trim().is_empty() {
            continue;
        }
        let valor = valor.trim().trim_end_matches([',', '}']).trim();
        let valor = valor
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(valor);
        return Some(valor.to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T28: a amostra abre com páginas, framework e sem home.
    #[test]
    fn abrir_amostra() {
        let raiz =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample");
        let projeto = abrir(&raiz).expect("amostra abre");
        assert!(
            projeto.paginas.iter().any(|p| p == "LoginPage.qml"),
            "lista páginas: {:?}",
            projeto.paginas
        );
        assert_eq!(projeto.framework.as_deref(), Some("ubuntu-sdk-20.04.1"));
        assert_eq!(projeto.home, None);
    }

    /// T28: pasta sem `clickable.yaml` recusa explicando.
    #[test]
    fn sem_clickable_recusa() {
        let raiz = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas");
        let erro = abrir(&raiz).expect_err("sem clickable.yaml recusa");
        assert!(erro.contains("clickable.yaml"), "explica o motivo: {erro}");
    }

    /// T28: marcar e reler a inicial.
    #[test]
    fn marcar_inicial_volta() {
        let base = std::env::temp_dir().join("ustudio-t28-home");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        std::fs::write(base.join("clickable.yaml"), "builder: pure-qml\n").expect("yaml");
        std::fs::write(base.join("qml/pages/A.qml"), "import QtQuick 2.15\n").expect("página");
        marcar_inicial(&base, "A.qml").expect("marca");
        let projeto = abrir(&base).expect("reabre");
        assert_eq!(projeto.home.as_deref(), Some("A.qml"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
