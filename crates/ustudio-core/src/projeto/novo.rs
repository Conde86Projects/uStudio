//! Projeto novo: validação do assistente e os arquivos de um app clickable comum.

use super::designer::Designer;
use super::framework::versao_politica;
use super::{abrir, Projeto};

/// Parâmetros do assistente de Novo projeto: o diálogo coleta e o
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
    /// Página de partida: um de [`MODELOS`] (`vazio` = em branco).
    pub modelo: String,
}

/// Modelos de página inicial que a tela de Início oferece.
pub const MODELOS: [&str; 4] = ["vazio", "login", "lista", "abas"];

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
    if nome.is_empty() || nome.contains(['/', '\\', '"']) || nome.chars().any(char::is_control) {
        return Err("nome do app inválido".to_string());
    }
    validar_app_id(&params.app_id)?;
    if crate::versoes_ut::do_framework(&params.framework).is_none() {
        return Err(format!("versão do UT desconhecida: {}", params.framework));
    }
    if params.tema != "Ambiance" && params.tema != "SuruDark" {
        return Err(format!("tema desconhecido: {}", params.tema));
    }
    crate::perfis::nome_aparelho(&params.aparelho)
        .ok_or_else(|| format!("aparelho desconhecido: {}", params.aparelho))?;
    if !MODELOS.contains(&params.modelo.as_str()) {
        return Err(format!("modelo desconhecido: {}", params.modelo));
    }
    if raiz.exists() {
        let vazio = std::fs::read_dir(raiz)
            .map(|mut e| e.next().is_none())
            .unwrap_or(false);
        if !vazio {
            return Err("pasta já existe e não está vazia".to_string());
        }
    }
    // Falha no meio não deixa projeto pela metade (o retry recusaria a pasta
    // "não vazia"): desfaz só o que esta chamada criou.
    let existia = raiz.exists();
    if let Err(e) = gravar_arquivos_novos(raiz, params, nome) {
        if existia {
            for entrada in std::fs::read_dir(raiz).into_iter().flatten().flatten() {
                let caminho = entrada.path();
                let _ = if caminho.is_dir() { std::fs::remove_dir_all(&caminho) } else { std::fs::remove_file(&caminho) };
            }
        } else {
            let _ = std::fs::remove_dir_all(raiz);
        }
        return Err(e);
    }
    abrir(raiz)
}

/// Grava os arquivos do projeto novo (`criar` valida antes e limpa se falhar).
pub(super) fn gravar_arquivos_novos(
    raiz: &std::path::Path,
    params: &NovoProjeto,
    nome: &str,
) -> Result<(), String> {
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
    // A loja exige "Nome <email>": o nome de exibição mais um
    // e-mail provisório derivado do autor, como no golden de exemplo.
    let mantenedor = format!("{nome} <{autor}@example.com>");
    // Hooks do Rodar e da loja: o clickable 8 executa o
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
        format!(
            "{{\n    \"policy_groups\": [\n        \"networking\"\n    ],\n    \"policy_version\": {}\n}}\n",
            versao_politica(&params.framework)
        ),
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
    let inicial = pagina_do_modelo(&params.modelo, nome);
    std::fs::write(paginas.join(PAGINA_INICIAL), inicial)
        .map_err(|e| format!("gravar {PAGINA_INICIAL}: {e}"))?;
    Designer { home: Some(PAGINA_INICIAL.to_string()), ..Designer::default() }.gravar(raiz)?;
    Ok(())
}

/// Texto da página inicial conforme o modelo (só componentes do Lomiri 1.3).
pub(super) fn pagina_do_modelo(modelo: &str, nome: &str) -> String {
    let cabeca = "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: inicialPage\n\n";
    let titulo = format!("        title: i18n.tr(\"{nome}\")\n");
    let coluna = |filhos: &str| {
        format!(
            "    Column {{\n        anchors {{\n            left: parent.left\n            right: parent.right\n            top: inicialPage.header.bottom\n            margins: units.gu(2)\n        }}\n        spacing: units.gu(2)\n{filhos}    }}\n"
        )
    };
    let corpo = match modelo {
        "login" => format!(
            "    header: PageHeader {{\n{titulo}    }}\n\n{}",
            coluna(concat!(
                "\n        TextField {\n            id: emailField\n            width: parent.width\n            placeholderText: i18n.tr(\"E-mail\")\n        }\n",
                "\n        TextField {\n            id: senhaField\n            width: parent.width\n            placeholderText: i18n.tr(\"Senha\")\n            echoMode: TextInput.Password\n        }\n",
                "\n        Button {\n            id: entrarButton\n            width: parent.width\n            text: i18n.tr(\"Entrar\")\n            color: theme.palette.normal.positive\n        }\n",
            ))
        ),
        "lista" => format!(
            "    header: PageHeader {{\n{titulo}    }}\n\n    ListView {{\n        id: lista\n        anchors {{\n            left: parent.left\n            right: parent.right\n            top: inicialPage.header.bottom\n            bottom: parent.bottom\n        }}\n        model: ListModel {{\n            ListElement {{ titulo: \"Primeiro item\" }}\n            ListElement {{ titulo: \"Segundo item\" }}\n            ListElement {{ titulo: \"Terceiro item\" }}\n        }}\n        delegate: ListItem {{\n            ListItemLayout {{\n                title.text: titulo\n            }}\n        }}\n    }}\n"
        ),
        "abas" => format!(
            "    header: PageHeader {{\n{titulo}        extension: Sections {{\n            id: abas\n            model: [i18n.tr(\"Início\"), i18n.tr(\"Busca\"), i18n.tr(\"Perfil\")]\n        }}\n    }}\n\n    Label {{\n        id: conteudo\n        anchors.centerIn: parent\n        text: abas.model[abas.selectedIndex]\n    }}\n"
        ),
        _ => format!("    header: PageHeader {{\n{titulo}    }}\n\n{}", coluna("")),
    };
    format!("{cabeca}{corpo}}}\n")
}

/// `nome.autor` em minúsculas, sem espaços (como exige o clickable).
pub(super) fn validar_app_id(app_id: &str) -> Result<(), String> {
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
