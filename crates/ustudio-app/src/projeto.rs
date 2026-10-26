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
/// Lista subpastas para o seletor do Abrir… (M8.4).
/// Vazio ou `~` começa no HOME; erro em português quando não lê.
pub fn pastas_em(caminho: &str) -> Result<(String, Vec<String>), String> {
    let limpo = caminho.trim().trim_end_matches('/');
    let texto = if limpo.is_empty() || limpo == "~" {
        std::env::var("HOME").map_err(|_| "sem pasta HOME".to_string())?
    } else if let Some(resto) = limpo.strip_prefix("~/") {
        let casa = std::env::var("HOME").map_err(|_| "sem pasta HOME".to_string())?;
        format!("{casa}/{resto}")
    } else {
        limpo.to_string()
    };
    if texto.contains(['|', '\n']) {
        return Err(format!("caminho inválido: {texto}"));
    }
    let pasta = std::path::PathBuf::from(&texto);
    if !pasta.is_dir() {
        return Err(format!("pasta não encontrada: {texto}"));
    }
    let mut filhas = Vec::new();
    let entradas = std::fs::read_dir(&pasta).map_err(|e| format!("listar pastas ({e})"))?;
    for entrada in entradas {
        let caminho = entrada.map_err(|e| format!("listar pastas ({e})"))?.path();
        if caminho.is_dir() {
            if let Some(nome) = caminho.file_name().and_then(|n| n.to_str()) {
                // Fora do protocolo (`|`/quebra): some da lista em vez de
                // quebrar o seletor (nomes assim são patológicos).
                if !nome.contains(['|', '\n']) {
                    filhas.push(nome.to_string());
                }
            }
        }
    }
    filhas.sort();
    Ok((pasta.to_string_lossy().into_owned(), filhas))
}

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

/// Parâmetros do assistente de Novo projeto (T2): o diálogo coleta e o
/// `criar` valida e escreve um projeto clickable comum.
#[derive(Debug, Clone, PartialEq)]
pub struct NovoProjeto {
    /// Nome de exibição (`title` do `manifest.json`, título da inicial).
    pub nome: String,
    /// `nome.autor` em minúsculas, sem espaços (exige o clickable).
    pub app_id: String,
    /// `ubuntu-sdk-20.04.1` (20.04 focal) ou `ubuntu-touch-24.04-1.x` (24.04).
    pub framework: String,
    /// `Ambiance` ou `SuruDark`.
    pub tema: String,
    /// Perfil do canvas (`fp5`, `fp4`, `mimameid`, `algiz`, `mimir`).
    pub aparelho: String,
}

/// Página inicial de todo projeto novo (o assistente só oferece em branco).
pub const PAGINA_INICIAL: &str = "Inicial.qml";

/// Cria o projeto na pasta e devolve ele aberto.
///
/// # Erros
///
/// Recusa explicando: pasta existente e não vazia, `app_id` fora do formato
/// `nome.autor`, `framework`/`tema`/`aparelho` desconhecidos, ou falha de disco.
pub fn criar(raiz: &std::path::Path, params: &NovoProjeto) -> Result<Projeto, String> {
    if !raiz.is_absolute() {
        return Err("pasta precisa ser caminho absoluto".to_string());
    }
    let nome = params.nome.trim();
    if nome.is_empty() || nome.contains(['/', '\\', '"']) {
        return Err("nome do app inválido".to_string());
    }
    validar_app_id(&params.app_id)?;
    if params.framework != "ubuntu-sdk-20.04.1" && params.framework != "ubuntu-touch-24.04-1.x" {
        return Err(format!("versão do UT desconhecida: {}", params.framework));
    }
    if params.tema != "Ambiance" && params.tema != "SuruDark" {
        return Err(format!("tema desconhecido: {}", params.tema));
    }
    nome_aparelho(&params.aparelho)
        .ok_or_else(|| format!("aparelho desconhecido: {}", params.aparelho))?;
    if raiz.exists() {
        let vazio = std::fs::read_dir(raiz)
            .map(|mut e| e.next().is_none())
            .unwrap_or(false);
        if !vazio {
            return Err("pasta já existe e não está vazia".to_string());
        }
    }
    let paginas = raiz.join("qml/pages");
    std::fs::create_dir_all(&paginas).map_err(|e| format!("criar qml/pages: {e}"))?;
    std::fs::create_dir_all(raiz.join("qml/components"))
        .map_err(|e| format!("criar qml/components: {e}"))?;
    std::fs::write(
        raiz.join("clickable.yaml"),
        "clickable_minimum_required: 8.0.0\nbuilder: pure\n",
    )
    .map_err(|e| format!("gravar clickable.yaml: {e}"))?;
    let autor = params.app_id.rsplit('.').next().unwrap_or("voce");
    // A loja exige "Nome <email>" (M12.1): o nome de exibição mais um
    // e-mail provisório derivado do autor, como no golden de exemplo.
    let mantenedor = format!("{nome} <{autor}@example.com>");
    // Hooks do Rodar (T42) e da loja (M11.2): o clickable 8 executa o
    // `Exec` do desktop com a raiz instalada como cwd; o qmlscene abre o
    // Main.qml do projeto. QtQuick 2.12 roda no Qt 5.12 (20.04) e no 5.15
    // (24.04); o 2.15 quebrava no 20.04 ("module is not installed").
    let manifesto = format!(
        "{{\n    \"name\": \"{id}\",\n    \"description\": \"{nome}\",\n    \"architecture\": \"all\",\n    \"title\": \"{nome}\",\n    \"hooks\": {{\n        \"{id}\": {{\n            \"apparmor\": \"{id}.apparmor\",\n            \"desktop\": \"{id}.desktop\"\n        }}\n    }},\n    \"version\": \"0.1.0\",\n    \"maintainer\": \"{mantenedor}\",\n    \"framework\" : \"{fw}\"\n}}\n",
        id = params.app_id,
        nome = nome,
        mantenedor = mantenedor,
        fw = params.framework,
    );
    std::fs::write(raiz.join("manifest.json"), manifesto)
        .map_err(|e| format!("gravar manifest.json: {e}"))?;
    std::fs::write(
        raiz.join(format!("{}.apparmor", params.app_id)),
        "{\n    \"policy_groups\": [\n        \"networking\"\n    ],\n    \"policy_version\": 20.04\n}\n",
    )
    .map_err(|e| format!("gravar apparmor: {e}"))?;
    std::fs::write(
        raiz.join(format!("{}.desktop", params.app_id)),
        format!(
            "[Desktop Entry]\nName={nome}\nExec=qmlscene qml/Main.qml\nIcon=assets/logo.svg\nTerminal=false\nType=Application\nX-Lomiri-Touch=true\n"
        ),
    )
    .map_err(|e| format!("gravar desktop: {e}"))?;
    std::fs::create_dir_all(raiz.join("assets")).map_err(|e| format!("criar assets: {e}"))?;
    std::fs::write(
        raiz.join("assets/logo.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"96\" height=\"96\"><rect width=\"96\" height=\"96\" fill=\"#0e8420\"/></svg>\n",
    )
    .map_err(|e| format!("gravar ícone: {e}"))?;
    let principal = format!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nMainView {{\n    applicationName: \"{id}\"\n    width: units.gu(47)\n    height: units.gu(104)\n    theme.name: \"Lomiri.Components.Themes.{tema}\"\n\n    PageStack {{\n        id: pageStack\n        anchors.fill: parent\n        Component.onCompleted: pageStack.push(Qt.resolvedUrl(\"pages/{pag}\"))\n    }}\n}}\n",
        id = params.app_id,
        tema = params.tema,
        pag = PAGINA_INICIAL,
    );
    std::fs::write(raiz.join("qml/Main.qml"), principal)
        .map_err(|e| format!("gravar qml/Main.qml: {e}"))?;
    let inicial = format!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    id: inicialPage\n\n    header: PageHeader {{\n        title: i18n.tr(\"{nome}\")\n    }}\n\n    Column {{\n        anchors {{\n            left: parent.left\n            right: parent.right\n            top: inicialPage.header.bottom\n            margins: units.gu(2)\n        }}\n        spacing: units.gu(2)\n    }}\n}}\n",
        nome = nome,
    );
    std::fs::write(paginas.join(PAGINA_INICIAL), inicial)
        .map_err(|e| format!("gravar {PAGINA_INICIAL}: {e}"))?;
    gravar_designer(raiz, Some(PAGINA_INICIAL), &[])?;
    abrir(raiz)
}

/// `nome.autor` em minúsculas, sem espaços (como exige o clickable).
fn validar_app_id(app_id: &str) -> Result<(), String> {
    let partes: Vec<&str> = app_id.split('.').collect();
    let ok = partes.len() >= 2
        && partes.iter().all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        });
    if ok {
        Ok(())
    } else {
        Err(format!(
            "app id inválido (use nome.autor em minúsculas, sem espaços): {app_id}"
        ))
    }
}

/// Nome de exibição do perfil do canvas (`None` = desconhecido).
#[must_use]
pub fn nome_aparelho(aparelho: &str) -> Option<&'static str> {
    crate::dispositivos::nome_aparelho(aparelho)
}

/// Avisa quando o aparelho não roda a versão do projeto (`None` = combina).
/// Tabela canônica em `dispositivos` (o `mimir` está "a confirmar" e combina).
#[must_use]
pub fn aviso_aparelho(aparelho: &str, framework: &str) -> Option<String> {
    let nome = crate::dispositivos::nome_aparelho(aparelho)?;
    let versao = match framework {
        "ubuntu-sdk-20.04.1" => "20.04",
        "ubuntu-touch-24.04-1.x" => "24.04",
        _ => framework,
    };
    if crate::dispositivos::combina(aparelho, versao) {
        None
    } else {
        Some(format!("{nome} não roda essa versão do UT"))
    }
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
pub(crate) fn ler_chave_texto(caminho: &std::path::Path) -> Option<String> {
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

    /// M8.4: o seletor lista só subpastas, ordenadas; `~` e vazio partem do HOME.
    #[test]
    fn pastas_lista_e_recusa() {
        let base = std::env::temp_dir().join("ustudio-t46-pastas");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("b")).expect("b");
        std::fs::create_dir_all(base.join("a")).expect("a");
        std::fs::write(base.join("arq.txt"), b"x").expect("arquivo some");
        let (abs, filhas) = super::pastas_em(base.to_str().expect("texto")).expect("lista");
        assert_eq!(abs, base.to_string_lossy());
        assert_eq!(filhas, vec!["a".to_string(), "b".to_string()]);
        let (abs_home, _) = super::pastas_em("").expect("vazio=HOME");
        assert!(std::path::Path::new(&abs_home).is_dir(), "{abs_home}");
        let (abs_til, _) = super::pastas_em("~/").expect("til=HOME");
        assert_eq!(abs_til, abs_home);
        let e =
            super::pastas_em(base.join("sumida").to_str().expect("texto")).expect_err("ausente");
        assert!(e.contains("não encontrada"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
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
        std::fs::write(base.join("clickable.yaml"), "builder: pure\n").expect("yaml");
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
        std::fs::write(base.join("clickable.yaml"), "builder: pure\n").expect("yaml");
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

    /// T2: criar escreve o projeto clicável e devolve ele aberto.
    #[test]
    fn criar_ok_volta_abrindo() {
        let base = std::env::temp_dir().join("ustudio-t2-criar");
        let _ = std::fs::remove_dir_all(&base);
        let params = NovoProjeto {
            nome: "MeuApp".to_string(),
            app_id: "meuapp.seunome".to_string(),
            framework: "ubuntu-touch-24.04-1.x".to_string(),
            tema: "SuruDark".to_string(),
            aparelho: "fp5".to_string(),
        };
        let projeto = criar(&base, &params).expect("cria");
        assert_eq!(projeto.paginas, vec!["Inicial.qml".to_string()]);
        assert_eq!(projeto.home.as_deref(), Some("Inicial.qml"));
        assert_eq!(
            projeto.framework.as_deref(),
            Some("ubuntu-touch-24.04-1.x")
        );
        let manifesto =
            std::fs::read_to_string(base.join("manifest.json")).expect("manifesto existe");
        assert!(manifesto.contains("\"name\": \"meuapp.seunome\""), "{manifesto}");
        assert!(
            manifesto.contains("\"framework\" : \"ubuntu-touch-24.04-1.x\""),
            "{manifesto}"
        );
        let principal =
            std::fs::read_to_string(base.join("qml/Main.qml")).expect("Main.qml existe");
        assert!(principal.contains("theme.name: \"Lomiri.Components.Themes.SuruDark\""));
        assert!(principal.contains("pages/Inicial.qml"));
        // O abrir relê o que o criar escreveu.
        let relido = abrir(&base).expect("reabre");
        assert_eq!(relido, projeto);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Rodar (T42): o app criado sai publicável e rodável — `builder`
    /// aceito pelo clickable 8, hooks com desktop/apparmor presentes,
    /// `Exec` via qmlscene, imports que o framework atende e zero avisos.
    #[test]
    fn criar_gera_app_rodavel_e_publicavel() {
        let base = std::env::temp_dir().join("ustudio-rodar-criar");
        let _ = std::fs::remove_dir_all(&base);
        let params = NovoProjeto {
            nome: "Roda".to_string(),
            app_id: "roda.teste".to_string(),
            framework: "ubuntu-sdk-20.04.1".to_string(),
            tema: "Ambiance".to_string(),
            aparelho: "mimameid".to_string(),
        };
        criar(&base, &params).expect("cria");
        let clicavel = std::fs::read_to_string(base.join("clickable.yaml")).expect("yaml existe");
        assert!(clicavel.contains("builder: pure\n"), "{clicavel}");
        let principal =
            std::fs::read_to_string(base.join("qml/Main.qml")).expect("Main.qml existe");
        assert!(principal.contains("import QtQuick 2.12"), "{principal}");
        let atalho =
            std::fs::read_to_string(base.join("roda.teste.desktop")).expect("desktop existe");
        assert!(atalho.contains("Exec=qmlscene qml/Main.qml"), "{atalho}");
        assert!(
            base.join("roda.teste.apparmor").is_file(),
            "apparmor existe"
        );
        // M12.1: o contrato do manifesto fica travado — `policy_version`
        // numeral (a loja recusa texto) e `maintainer` em "Nome <email>".
        let apparmor =
            std::fs::read_to_string(base.join("roda.teste.apparmor")).expect("apparmor legível");
        assert!(
            apparmor.contains("\"policy_version\": 20.04"),
            "{apparmor}"
        );
        let manifesto =
            std::fs::read_to_string(base.join("manifest.json")).expect("manifest legível");
        assert!(
            manifesto.contains("\"maintainer\": \"Roda <teste@example.com>\""),
            "{manifesto}"
        );
        assert!(
            ustudio_core::loja::verificar(&base).is_empty(),
            "criado já publica"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T2: `app_id` fora do `nome.autor` recusa explicando.
    #[test]
    fn criar_app_id_invalido() {
        let base = std::env::temp_dir().join("ustudio-t2-appid");
        for app_id in ["Meu App", "MEUAPP", "semautor", "tem espaço.x"] {
            let params = NovoProjeto {
                nome: "App".to_string(),
                app_id: app_id.to_string(),
                framework: "ubuntu-sdk-20.04.1".to_string(),
                tema: "Ambiance".to_string(),
                aparelho: "mimameid".to_string(),
            };
            let erro = criar(&base, &params).expect_err(app_id);
            assert!(erro.contains("nome.autor"), "{app_id}: {erro}");
        }
        assert!(!base.exists(), "nada escrito quando recusa");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T2: pasta existente e cheia recusa; versão, tema e aparelho errados também.
    #[test]
    fn criar_recusas() {
        let base = std::env::temp_dir().join("ustudio-t2-recusas");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        std::fs::write(base.join("coisa.txt"), "x").expect("arquivo");
        let boa = NovoProjeto {
            nome: "App".to_string(),
            app_id: "app.eu".to_string(),
            framework: "ubuntu-sdk-20.04.1".to_string(),
            tema: "Ambiance".to_string(),
            aparelho: "mimameid".to_string(),
        };
        let erro = criar(&base, &boa).expect_err("pasta cheia recusa");
        assert!(erro.contains("não está vazia"), "{erro}");
        let _ = std::fs::remove_dir_all(&base);

        let mut params = boa.clone();
        params.framework = "ubuntu-16.04".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("versão do UT")));
        let mut params = boa.clone();
        params.tema = "Mormacil".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("tema desconhecido")));
        let mut params = boa.clone();
        params.aparelho = "nokia".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("aparelho desconhecido")));
        let mut params = boa;
        params.nome = "  ".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("nome do app")));
        assert!(!base.exists(), "nada escrito quando recusa");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T2: aviso só quando o aparelho não roda a versão (mimir nunca avisa).
    /// Alvos canônicos em `dispositivos` (`doc/dispositivos.md`: fp5 mira
    /// 24.04 e 20.04; Volla 22/Quintus só 20.04).
    #[test]
    fn aviso_aparelho_compativel() {
        assert_eq!(aviso_aparelho("fp5", "ubuntu-touch-24.04-1.x"), None);
        assert_eq!(aviso_aparelho("fp5", "ubuntu-sdk-20.04.1"), None);
        assert_eq!(aviso_aparelho("mimameid", "ubuntu-sdk-20.04.1"), None);
        assert_eq!(aviso_aparelho("mimir", "ubuntu-sdk-20.04.1"), None);
        assert_eq!(aviso_aparelho("mimir", "ubuntu-touch-24.04-1.x"), None);
        let aviso =
            aviso_aparelho("mimameid", "ubuntu-touch-24.04-1.x").expect("volla é 20.04");
        assert!(aviso.contains("Volla Phone 22"), "{aviso}");
        let aviso = aviso_aparelho("algiz", "ubuntu-touch-24.04-1.x").expect("quintus é 20.04");
        assert!(aviso.contains("Volla Phone Quintus"), "{aviso}");
    }

    /// Marcar a inicial depois de ignorar avisos não apaga os ignorados.
    #[test]
    fn marcar_inicial_preserva_ignorar() {
        let base = std::env::temp_dir().join("ustudio-inicial-ignorar");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        std::fs::write(base.join("clickable.yaml"), "builder: pure\n").expect("yaml");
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
