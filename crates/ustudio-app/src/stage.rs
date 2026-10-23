//! Staging do Designer (M2): copia o app para `/tmp/ustudio-canvas/v<N>`,
//! instrumenta os `.qml` e gera o `Host.qml` + o mapa chave → rótulo.
//!
//! T27: só abrir a amostra (sem modos de teste, sem uDecibel, sem edição —
//! isso chega nas próximas tarefas).

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use ustudio_core::qml_source::{instrumentar, parse, rotulo, ItemInstrumentado};

/// Base do staging versionado (`v1`, `v2`, …).
pub const DESTINO: &str = "/tmp/ustudio-canvas";

/// Alvo editável: onde está o objeto no arquivo real.
/// Lido a partir da T29 (árvore e edições).
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Alvo {
    /// Arquivo real (amostra).
    pub caminho: PathBuf,
    /// Índice em pré-ordem (`doc.objects[n]`).
    pub indice: usize,
    /// Tipo e id conferidos a cada aplicação (o arquivo pode ter mudado).
    pub tipo: String,
    /// Valor do `id:` (ausente quando o objeto não tem id).
    pub id: Option<String>,
}

/// Estado do canvas, partilhado staging → ponte (a ponte nasce no QML).
pub struct EstadoCanvas {
    /// Versão atual do staging (`v<N>`).
    pub versao: u32,
    /// Raiz dos fontes reais copiados.
    pub origem: PathBuf,
    /// Página carregada (`qml/pages/LoginPage.qml`, relativo à versão).
    pub pagina: String,
    /// Mapa chave (`us:Arq.qml#n`) → rótulo (`id · Tipo · Arq.qml:linha`).
    pub mapa: HashMap<String, String>,
    /// Todos os itens instrumentados.
    pub todos: Vec<ItemInstrumentado>,
    /// Mapa chave → alvo no arquivo real.
    pub alvos: HashMap<String, Alvo>,
}

/// Partilha staging → ponte.
pub static PRONTO: OnceLock<Mutex<EstadoCanvas>> = OnceLock::new();

/// Prepara a versão inicial (`v1`) e publica o estado.
pub fn preparar(origem: &Path, pagina: &str) -> Result<(), String> {
    let destino = Path::new(DESTINO);
    if destino.exists() {
        std::fs::remove_dir_all(destino).map_err(|e| format!("limpar {DESTINO}: {e}"))?;
    }
    let mut estado = EstadoCanvas {
        versao: 0,
        origem: origem.to_path_buf(),
        pagina: pagina.to_string(),
        mapa: HashMap::new(),
        todos: Vec::new(),
        alvos: HashMap::new(),
    };
    let antes = hash_fontes(&estado.origem)?;
    reestagiar(&mut estado)?;
    let depois = hash_fontes(&estado.origem)?;
    if antes != depois {
        return Err("o original mudou durante o staging (recusado)".to_string());
    }
    PRONTO
        .set(Mutex::new(estado))
        .map_err(|_| "staging duplicado".to_string())?;
    Ok(())
}

/// URL `file://` da versão atual (o `Loader` carrega).
pub fn pagina_url() -> String {
    match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(estado) => format!("file://{}/v{}/Host.qml", DESTINO, estado.versao),
        None => String::new(),
    }
}

/// Troca a página carregada e reestagia (a versão nova recarrega o `Loader`).
pub fn abrir_pagina(pagina: &str) -> Result<(), String> {
    let guarda = PRONTO.get().ok_or("staging ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    estado.pagina = pagina.to_string();
    reestagiar(&mut estado)
}

/// Versão atual (a casca reage e recarrega).
pub fn versao_atual() -> i32 {
    PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .map(|estado| estado.versao as i32)
        .unwrap_or(0)
}

/// Rótulo da chave no mapa (`None` se a chave é ruína).
/// Usado pelo painel de seleção na T29 (e pelo teste da T27).
#[allow(dead_code)]
pub fn descrever_chave(chave: &str) -> Option<String> {
    PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .and_then(|estado| estado.mapa.get(chave).cloned())
}

/// Copia os reais para `v<N+1>`, instrumenta, gera o Host e refaz os mapas.
/// Atômico: se falhar no meio, versão e mapas continuam os da última boa.
fn reestagiar(estado: &mut EstadoCanvas) -> Result<(), String> {
    let versao = estado.versao + 1;
    let versao_dir = Path::new(DESTINO).join(format!("v{versao}"));
    if versao_dir.exists() {
        std::fs::remove_dir_all(&versao_dir).map_err(|e| format!("limpar: {e}"))?;
    }
    let versao_qml = versao_dir.join("qml");
    copiar_dir(&estado.origem, &versao_qml)?;
    let pagina = estado.pagina.clone();

    let mut arquivos = coletar_qml(&versao_qml)?;
    arquivos.sort();
    let mut mapa: HashMap<String, String> = HashMap::new();
    let mut alvos: HashMap<String, Alvo> = HashMap::new();
    let mut todos: Vec<ItemInstrumentado> = Vec::new();
    for caminho in &arquivos {
        let texto = std::fs::read_to_string(caminho).map_err(|e| format!("ler: {e}"))?;
        let nome = nome_arquivo(caminho)?;
        let doc = parse(caminho, &texto).map_err(|e| format!("parse {nome}: {e}"))?;
        let inst = instrumentar(&doc, &nome).map_err(|e| format!("instrumentar {nome}: {e}"))?;
        std::fs::write(caminho, &inst.texto).map_err(|e| format!("gravar {nome}: {e}"))?;
        // O alvo real sai da raiz qml (a origem JÁ é a pasta qml).
        let relativo = caminho
            .strip_prefix(&versao_qml)
            .map_err(|_| "fora da versão")?
            .to_string_lossy()
            .into_owned();
        for item in inst.itens {
            if mapa.contains_key(&item.chave) {
                return Err(format!("chave duplicada: {}", item.chave));
            }
            mapa.insert(item.chave.clone(), rotulo(&item));
            alvos.insert(
                item.chave.clone(),
                Alvo {
                    caminho: estado.origem.join(&relativo),
                    indice: item_n(&item.chave),
                    tipo: item.tipo.clone(),
                    id: item.id.clone(),
                },
            );
            todos.push(item);
        }
    }
    println!(
        "staging: v{versao} com {} .qml instrumentados",
        arquivos.len()
    );

    gerar_host(&versao_dir, &pagina)?;
    estado.versao = versao;
    estado.mapa = mapa;
    estado.alvos = alvos;
    estado.todos = todos;
    Ok(())
}

/// Índice `#n` da chave `us:Arq.qml#n`.
fn item_n(chave: &str) -> usize {
    chave
        .rsplit('#')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(usize::MAX)
}

/// Nome do arquivo para a chave (`LoginPage.qml`, como no critério da T8).
fn nome_arquivo(caminho: &Path) -> Result<String, String> {
    caminho
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("nome inválido: {}", caminho.display()))
}

/// Todos os `.qml` sob a pasta (o resto — `qmldir`, imagens — copia sem tocar).
fn coletar_qml(raiz: &Path) -> Result<Vec<PathBuf>, String> {
    let mut saida = Vec::new();
    let mut pilha = vec![raiz.to_path_buf()];
    while let Some(dir) = pilha.pop() {
        let entradas = std::fs::read_dir(&dir).map_err(|e| format!("listar: {e}"))?;
        for entrada in entradas {
            let caminho = entrada.map_err(|e| format!("listar: {e}"))?.path();
            if caminho.is_dir() {
                pilha.push(caminho);
            } else if caminho.extension().and_then(|e| e.to_str()) == Some("qml") {
                saida.push(caminho);
            }
        }
    }
    Ok(saida)
}

/// Copia a árvore (`qmldir` e o resto vão juntos, sem instrumentar).
fn copiar_dir(origem: &Path, destino: &Path) -> Result<(), String> {
    std::fs::create_dir_all(destino).map_err(|e| format!("criar: {e}"))?;
    let entradas = std::fs::read_dir(origem).map_err(|e| format!("listar {origem:?}: {e}"))?;
    for entrada in entradas {
        let caminho = entrada.map_err(|e| format!("listar: {e}"))?.path();
        let alvo = destino.join(caminho.file_name().ok_or("nome inválido")?);
        if caminho.is_dir() {
            copiar_dir(&caminho, &alvo)?;
        } else {
            std::fs::copy(&caminho, &alvo).map_err(|e| format!("copiar: {e}"))?;
        }
    }
    Ok(())
}

/// Hash dos fontes originais (confere antes × depois no mesmo processo).
fn hash_fontes(raiz: &Path) -> Result<u64, String> {
    let mut arquivos = coletar_qml(raiz)?;
    arquivos.sort();
    let mut h = DefaultHasher::new();
    for caminho in &arquivos {
        caminho.to_string_lossy().hash(&mut h);
        std::fs::read(caminho)
            .map_err(|e| format!("hash: {e}"))?
            .hash(&mut h);
    }
    Ok(h.finish())
}

/// Gera o `Host.qml`.
///
/// O Host é um `Item` com `anchors.fill`, NUNCA um `MainView`: MainView
/// aninhado via Loader colapsa (0x-64, sondado na T8).
fn gerar_host(destino: &Path, pagina: &str) -> Result<(), String> {
    let host = format!(
        "import QtQuick 2.12
import Lomiri.Components 1.3

Item {{
    id: raiz
    anchors.fill: parent
    // A página montou? (`currentPage` fica null quando o QML dela não monta.)
    property bool paginaOk: false

    PageStack {{
        id: pilha
        anchors.fill: parent
        Component.onCompleted: {{
            pilha.push(Qt.resolvedUrl(\"{pagina}\"));
            raiz.paginaOk = pilha.currentPage !== null;
        }}
    }}
}}
"
    );
    std::fs::write(destino.join("Host.qml"), host).map_err(|e| format!("gravar Host: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T27: preparar a amostra gera `v1/Host.qml` e publica página + mapa.
    #[test]
    fn preparar_amostra_gera_host() {
        let origem = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample/qml");
        preparar(&origem, "qml/pages/LoginPage.qml").expect("prepara a amostra");
        let host = Path::new(DESTINO).join("v1/Host.qml");
        assert!(host.is_file(), "Host.qml existe: {}", host.display());
        assert!(
            pagina_url().ends_with("/v1/Host.qml"),
            "página pública: {}",
            pagina_url()
        );
        assert!(
            !descrever_chave("us:LoginPage.qml#0")
                .unwrap_or_default()
                .is_empty(),
            "mapa tem a raiz"
        );
    }
}
