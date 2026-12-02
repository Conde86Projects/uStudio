//! Projeto aberto no Designer: pasta com `clickable.yaml`.
//!
//! Lista `qml/pages/*.qml` (+ `qml/components/`), lê o `framework` do
//! `manifest.json` e o `home` de `.ustudio/designer.json`.

mod canvas;
mod designer;
mod framework;
mod novo;

pub use canvas::*;
pub use designer::{gravar_fechados, ignorar, ler_fechados, marcar_inicial};
pub use framework::*;
pub use novo::*;

use designer::Designer;

/// Projeto aberto: pastas relativas à raiz do projeto.
#[derive(Debug, Clone, PartialEq)]
pub struct Projeto {
    /// Raiz do projeto.
    pub raiz: std::path::PathBuf,
    /// Pasta dos QML do app ([`raiz_qml`]): `qml/`, `app/`, `src/app/qml/`…
    pub qml: std::path::PathBuf,
    /// `framework` do `manifest.json` (`None` quando ausente ou variável).
    pub framework: Option<String>,
    /// Páginas ([`paginas_em`]): o nome do arquivo, em qualquer pasta dos QML.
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
        // Abriu a pasta de cima (ex.: uma pasta com vários apps): diz quais há dentro.
        let mut dentro: Vec<String> = std::fs::read_dir(raiz)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && tem_clickable(p))
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        dentro.sort();
        if !dentro.is_empty() {
            return Err(format!("esta pasta não é um app (sem clickable.yaml), mas tem apps dentro: abra uma delas ({})", dentro.join(", ")));
        }
        return Err(
            "pasta sem clickable.yaml: abra a raiz do app (onde está o clickable.yaml)".to_string(),
        );
    }
    let qml = raiz_qml(raiz);
    let paginas = paginas_em(&qml).into_iter().map(|(nome, _)| nome).collect();
    let componentes = listar_qml(&qml.join("components"));
    let framework = ler_framework(raiz);
    let mut projeto = Projeto {
        raiz: raiz.to_path_buf(),
        qml,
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


/// Tipo do objeto raiz do arquivo (`Page`, `MainView`…), pulando imports e comentários.
fn tipo_da_raiz(texto: &str) -> Option<&str> {
    let mut em_comentario = false;
    for linha in texto.lines().map(str::trim) {
        if em_comentario {
            em_comentario = !linha.contains("*/");
            continue;
        }
        if linha.starts_with("/*") {
            em_comentario = !linha.contains("*/");
            continue;
        }
        if linha.is_empty()
            || linha.starts_with("//")
            || linha.starts_with("import ")
            || linha.starts_with("pragma ")
            || linha.starts_with(".pragma")
        {
            continue;
        }
        return linha.split(|c: char| c == '{' || c.is_whitespace()).next();
    }
    None
}

/// Pastas que não são do app (cópias de build, testes, dependências, `.git`).
#[must_use]
pub fn pasta_de_fora(nome: &str) -> bool {
    nome.starts_with('.') || nome.starts_with("build") || matches!(nome, "tests" | "node_modules" | "po")
}

/// Todos os `.qml` sob `dir` (recursivo, sem as pastas de fora), do mais raso ao mais fundo.
/// É o percurso único do uStudio (páginas, espelho, observador, Rodar). Segue link para
/// pasta (apps ligam `qml/pages` a uma pasta compartilhada), mas cada pasta real entra
/// uma vez só: um link para uma pasta de cima não faz a busca girar.
pub fn qml_sob(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut achados = Vec::new();
    let mut vistos: std::collections::HashSet<std::path::PathBuf> = std::collections::HashSet::new();
    vistos.extend(std::fs::canonicalize(dir));
    let mut nivel = vec![dir.to_path_buf()];
    while !nivel.is_empty() {
        let mut proximo = Vec::new();
        for pasta in nivel {
            let Ok(itens) = std::fs::read_dir(&pasta) else { continue };
            let mut itens: Vec<_> = itens.flatten().map(|e| e.path()).collect();
            itens.sort();
            for p in itens {
                let nome = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if p.is_dir() {
                    if !pasta_de_fora(nome) && std::fs::canonicalize(&p).is_ok_and(|real| vistos.insert(real)) {
                        proximo.push(p);
                    }
                } else if p.extension().and_then(|e| e.to_str()) == Some("qml") {
                    achados.push(p);
                }
            }
        }
        nivel = proximo;
    }
    achados
}

/// Pasta dos QML do app, sem exigir layout: a do `.qml` que o `.desktop` abre
/// (`Exec=qmlscene qml/Main.qml`), senão a do arquivo mais raso que abre um
/// `MainView` (apps em C++ como os core apps: `app/`, `src/app/qml/`), senão `qml/`.
#[must_use]
pub fn raiz_qml(raiz: &std::path::Path) -> std::path::PathBuf {
    entrada_qml(raiz).and_then(|p| p.parent().map(std::path::Path::to_path_buf)).unwrap_or_else(|| raiz.join("qml"))
}

/// O arquivo de entrada do app (o que abre primeiro), pela mesma regra do [`raiz_qml`].
#[must_use]
pub fn entrada_qml(raiz: &std::path::Path) -> Option<std::path::PathBuf> {
    let atalhos = std::fs::read_dir(raiz).into_iter().flatten().flatten().map(|e| e.path());
    for atalho in atalhos.filter(|p| p.to_string_lossy().contains(".desktop")) {
        let texto = std::fs::read_to_string(&atalho).unwrap_or_default();
        let exec = texto.lines().filter_map(|l| l.strip_prefix("Exec=")).flat_map(str::split_whitespace);
        if let Some(arquivo) = exec.filter(|t| t.ends_with(".qml")).map(|t| raiz.join(t)).find(|p| p.is_file()) {
            return Some(arquivo);
        }
    }
    qml_sob(raiz).into_iter().find(|p| {
        // Na raiz ou dentro de um `Window` (o Clock): uma linha que abre o `MainView`.
        std::fs::read_to_string(p).is_ok_and(|t| t.lines().any(|l| {
            let l = l.trim_start();
            l.strip_prefix("MainView").is_some_and(|r| r.trim_start().starts_with('{'))
        }))
    })
}

/// Páginas sob a pasta dos QML, em qualquer nível: arquivos com raiz `…Page`
/// (e tudo o que estiver em `pages/`, o layout dos projetos do uStudio).
/// Devolve `(nome, caminho relativo)`: o nome é o do arquivo; quando dois têm o
/// mesmo nome, o mais raso fica com ele e os outros usam o caminho relativo.
#[must_use]
pub fn paginas_em(qml: &std::path::Path) -> Vec<(String, String)> {
    let mut saida: Vec<(String, String)> = Vec::new();
    for caminho in qml_sob(qml) {
        // `qml/pages` (o layout dos projetos do uStudio) conta tudo, como sempre contou.
        let em_pages = caminho.parent() == Some(qml.join("pages").as_path());
        if !em_pages && !std::fs::read_to_string(&caminho).is_ok_and(|t| tipo_da_raiz(&t).is_some_and(|r| r.ends_with("Page"))) {
            continue;
        }
        let relativo = caminho.strip_prefix(qml).unwrap_or(&caminho).to_string_lossy().into_owned();
        let arquivo = caminho.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        let nome = if saida.iter().any(|(n, _)| *n == arquivo) { relativo.clone() } else { arquivo };
        saida.push((nome, relativo));
    }
    saida.sort();
    saida
}

/// Raiz do projeto a partir da pasta dos QML (`app/`, `src/app/qml/`…): a
/// primeira pasta acima com a configuração do clickable; sem ela, a de cima.
#[must_use]
pub fn raiz_de(qml: &std::path::Path) -> Option<std::path::PathBuf> {
    qml.ancestors().skip(1).find(|a| tem_clickable(a)).or_else(|| qml.parent()).map(std::path::Path::to_path_buf)
}

/// Caminho da página `nome` (como [`paginas_em`] a chama) sob a pasta dos QML.
#[must_use]
pub fn caminho_pagina(qml: &std::path::Path, nome: &str) -> Option<std::path::PathBuf> {
    paginas_em(qml).into_iter().find(|(n, _)| n == nome).map(|(_, r)| qml.join(r))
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
