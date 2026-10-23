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
    /// Avisos ignorados do Verificador (`chave:regra`, T40).
    pub ignorar: Vec<String>,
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
        ignorar: Vec::new(),
    };
    let designer = raiz.join(".ustudio/designer.json");
    if let Some(home) = ler_chave_texto(&designer) {
        if projeto.paginas.iter().any(|p| p == &home) {
            projeto.home = Some(home);
        }
    }
    projeto.ignorar = ler_ignorar(&designer);
    Ok(projeto)
}

/// Itens ignorados (`"ignorar": ["chave:regra", …]`, T40).
fn ler_ignorar(caminho: &std::path::Path) -> Vec<String> {
    let Ok(texto) = std::fs::read_to_string(caminho) else {
        return Vec::new();
    };
    let Some(inicio) = texto.find("\"ignorar\"") else {
        return Vec::new();
    };
    let Some(abre) = texto[inicio..].find('[') else {
        return Vec::new();
    };
    let resto = &texto[inicio + abre + 1..];
    let fim = resto.find(']').unwrap_or(resto.len());
    resto[..fim]
        .split('"')
        .map(str::trim)
        .filter(|p| !p.is_empty() && *p != ",")
        .map(str::to_string)
        .collect()
}

/// Ignora o aviso aqui: grava em `.ustudio/designer.json` sem tocar no
/// código (T40). Devolve `false` quando já estava ignorado.
pub fn ignorar(raiz: &std::path::Path, item: &str) -> Result<bool, String> {
    if item.contains(['"', '\\']) || item.trim().is_empty() {
        return Err(format!("ignorado inválido: {item}"));
    }
    let caminho = raiz.join(".ustudio/designer.json");
    let (home, mut itens) = match abrir(raiz) {
        Ok(projeto) => (projeto.home, projeto.ignorar),
        Err(_) => (None, ler_ignorar(&caminho)),
    };
    if itens.iter().any(|i| i == item) {
        return Ok(false);
    }
    itens.push(item.to_string());
    itens.sort();
    gravar_designer(raiz, home.as_deref(), &itens)?;
    Ok(true)
}

/// Único escritor do `.ustudio/designer.json`: grava `home` e `ignorar`
/// juntos, para uma chave nunca apagar a outra.
fn gravar_designer(
    raiz: &std::path::Path,
    home: Option<&str>,
    ignorar: &[String],
) -> Result<(), String> {
    let lista = ignorar
        .iter()
        .map(|i| format!("\"{i}\""))
        .collect::<Vec<_>>()
        .join(", ");
    // Uma chave por linha (`ler_chave_texto` lê assim).
    let home = home
        .map(|h| format!("\"home\": \"{h}\",\n"))
        .unwrap_or_default();
    let texto = format!("{{\n{home}\"ignorar\": [{lista}]\n}}\n");
    let dir = raiz.join(".ustudio");
    std::fs::create_dir_all(&dir).map_err(|e| format!("criar .ustudio: {e}"))?;
    std::fs::write(dir.join("designer.json"), &texto)
        .map_err(|e| format!("gravar designer.json: {e}"))
}

/// Marca a página inicial (`home` do `.ustudio/designer.json`).
///
/// # Erros
///
/// Página fora de `qml/pages` ou gravação impossível.
pub fn marcar_inicial(raiz: &std::path::Path, pagina: &str) -> Result<(), String> {
    let projeto = abrir(raiz)?;
    if !pagina.ends_with(".qml")
        || pagina.contains(['/', '\\', '"', ':'])
        || !projeto.paginas.iter().any(|p| p == pagina)
    {
        return Err(format!("página inválida para inicial: {pagina}"));
    }
    gravar_designer(raiz, Some(pagina), &projeto.ignorar)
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

    /// T40: ignorar grava sem tocar no código e preserva a inicial.
    #[test]
    fn ignorar_preserva_home() {
        let base = std::env::temp_dir().join("ustudio-t40-ignorar");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        std::fs::write(base.join("clickable.yaml"), "builder: pure-qml\n").expect("yaml");
        std::fs::write(base.join("qml/pages/A.qml"), "import QtQuick 2.15\n").expect("página");
        marcar_inicial(&base, "A.qml").expect("marca");
        assert!(ignorar(&base, "us:A.qml#1:cor-fixa").expect("ignora"));
        assert!(!ignorar(&base, "us:A.qml#1:cor-fixa").expect("de novo"));
        ignorar(&base, "").expect_err("vazio");
        ignorar(&base, "tem \"aspas\"").expect_err("aspas");
        let projeto = abrir(&base).expect("reabre");
        assert_eq!(projeto.home.as_deref(), Some("A.qml"));
        assert_eq!(projeto.ignorar, vec!["us:A.qml#1:cor-fixa".to_string()]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Marcar a inicial depois de ignorar avisos não apaga os ignorados.
    #[test]
    fn marcar_inicial_preserva_ignorar() {
        let base = std::env::temp_dir().join("ustudio-inicial-ignorar");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        std::fs::write(base.join("clickable.yaml"), "builder: pure-qml\n").expect("yaml");
        std::fs::write(base.join("qml/pages/A.qml"), "import QtQuick 2.15\n").expect("página");
        std::fs::write(base.join("qml/pages/B.qml"), "import QtQuick 2.15\n").expect("página");
        assert!(ignorar(&base, "us:A.qml#1:cor-fixa").expect("ignora"));
        marcar_inicial(&base, "B.qml").expect("marca");
        let projeto = abrir(&base).expect("reabre");
        assert_eq!(projeto.home.as_deref(), Some("B.qml"));
        assert_eq!(projeto.ignorar, vec!["us:A.qml#1:cor-fixa".to_string()]);
        let _ = std::fs::remove_dir_all(&base);
    }
}
