//! Projeto aberto no Designer: pasta com `clickable.yaml`.
//!
//! Lista `qml/pages/*.qml` (+ `qml/components/`), lê o `framework` do
//! `manifest.json` e o `home` de `.ustudio/designer.json`.

mod canvas;
mod designer;
mod framework;
mod importar;
mod novo;

pub use canvas::*;
pub use designer::{gravar_fechados, ignorar, ler_fechados, marcar_inicial};
pub use framework::*;
pub use importar::*;
pub use novo::*;

use designer::Designer;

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
/// Lista subpastas para o seletor do Abrir….
/// Vazio ou `~` começa no HOME; erro em português quando não lê.
pub fn pastas_em(caminho: &str) -> Result<(String, Vec<String>), String> {
    let limpo = caminho.trim().trim_end_matches('/');
    let texto = crate::sistema::expandir_til(limpo)?.to_string_lossy().into_owned();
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

/// A pasta tem a configuração do clickable? Os três nomes que o clickable
/// aceita (`constants.py` do 8.10); o `.json` é o dos apps mais antigos.
#[must_use]
pub fn tem_clickable(raiz: &std::path::Path) -> bool {
    ["clickable.yaml", "clickable.yml", "clickable.json"]
        .iter()
        .any(|nome| raiz.join(nome).is_file())
}

pub fn abrir(raiz: &std::path::Path) -> Result<Projeto, String> {
    if !tem_clickable(raiz) {
        return Err(
            "pasta sem clickable.yaml: abra a raiz do app (onde está o clickable.yaml)".to_string(),
        );
    }
    let paginas = listar_qml(&raiz.join("qml/pages"));
    let componentes = listar_qml(&raiz.join("qml/components"));
    let framework = ler_framework(raiz);
    let mut projeto = Projeto {
        raiz: raiz.to_path_buf(),
        framework,
        paginas,
        componentes,
        home: None,
        ignorar: Vec::new(),
    };
    let designer = Designer::ler(raiz).unwrap_or_default();
    projeto.home = designer.home.filter(|home| projeto.paginas.contains(home));
    projeto.ignorar = designer.ignorar;
    Ok(projeto)
}

/// `.qml` da pasta (só o arquivo, ordenado); pasta ausente = vazio.
pub fn listar_qml(dir: &std::path::Path) -> Vec<String> {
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

#[cfg(test)]
mod testes;
