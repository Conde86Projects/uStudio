//! Staging da T8: copia o app para `/tmp/ustudio-canvas`, instrumenta os
//! `.qml` com [`instrumentar`](ustudio_core::qml_source::instrumentar) e gera
//! o `Host.qml` (a página) + o mapa chave → rótulo para a camada de seleção.
//!
//! O original nunca é alterado: o hash dos fontes é conferido antes e depois.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ustudio_core::qml_source::{instrumentar, parse, rotulo, ItemInstrumentado};

/// Destino fixo da cópia instrumentada (a `pagina` da ponte aponta para cá).
pub const DESTINO: &str = "/tmp/ustudio-canvas";
/// `poc/canvas` (amostra e stub do AudioBridge), ao lado de `poc/app`.
const CANVAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../canvas");

/// Resultado do staging, partilhado com a ponte via [`PRONTO`].
pub struct Pronto {
    /// Pasta extra de import do QML (`Some` só com udecibel + loader on).
    pub import_extra: Option<String>,
    /// Mapa chave (`us:Arq.qml#n`) → rótulo (`id · Tipo · Arq.qml:linha`).
    pub mapa: HashMap<String, String>,
    /// Chave do auto-clique de teste (`""` = sem teste).
    pub chave: String,
    /// Rótulo esperado do auto-clique.
    pub esperado: String,
}

/// Partilha staging → ponte (a ponte nasce no QML, depois do staging).
pub static PRONTO: OnceLock<Pronto> = OnceLock::new();

/// Prepara a cópia instrumentada e devolve o mapa e o teste.
/// `modo`: `sample` | `udecibel`; `loader`: `on` | `off`.
pub fn preparar(modo: &str, loader: &str, teste: &str, tema: &str) -> Result<Pronto, String> {
    let udecibel =
        std::env::var("UDECIBEL_DIR").unwrap_or_else(|_| "/home/conde/Projetos/uDecibel".to_string());
    let sample_qml = format!("{CANVAS}/sample/qml");
    let udecibel_qml = format!("{udecibel}/qml");
    let (origem, pagina, app): (&str, &str, bool) = match modo {
        "sample" => (&sample_qml, "qml/pages/LoginPage.qml", false),
        "udecibel" => (&udecibel_qml, "qml/pages/MeterPage.qml", true),
        _ => return Err(format!("modo desconhecido: {modo} (sample|udecibel)")),
    };

    let destino = Path::new(DESTINO);
    if destino.exists() {
        std::fs::remove_dir_all(destino).map_err(|e| format!("limpar {DESTINO}: {e}"))?;
    }
    let destino_qml = destino.join("qml");
    copiar_dir(Path::new(&origem), &destino_qml)?;

    let antes = hash_fontes(Path::new(&origem))?;
    let mut itens: Vec<(String, ItemInstrumentado)> = Vec::new();
    let mut mapa = HashMap::new();
    let mut arquivos = coletar_qml(&destino_qml)?;
    arquivos.sort();
    for caminho in &arquivos {
        let texto = std::fs::read_to_string(caminho).map_err(|e| format!("ler: {e}"))?;
        let nome = nome_arquivo(caminho)?;
        let doc = parse(caminho, &texto).map_err(|e| format!("parse {nome}: {e}"))?;
        let inst = instrumentar(&doc, &nome).map_err(|e| format!("instrumentar {nome}: {e}"))?;
        std::fs::write(caminho, &inst.texto).map_err(|e| format!("gravar {nome}: {e}"))?;
        for item in inst.itens {
            if mapa.contains_key(&item.chave) {
                return Err(format!("chave duplicada: {}", item.chave));
            }
            mapa.insert(item.chave.clone(), rotulo(&item));
            itens.push((nome.clone(), item));
        }
    }
    let depois = hash_fontes(Path::new(&origem))?;
    if antes != depois {
        return Err("o original mudou durante o staging (recusado)".to_string());
    }
    println!("staging: {} .qml instrumentados, originais intactos", arquivos.len());

    let mut import_extra = None;
    if app {
        if loader == "on" {
            let stub = PathBuf::from(format!("{CANVAS}/bridge/AudioBridge"));
            let alvo = destino.join("bridge/AudioBridge");
            copiar_dir(&stub, &alvo)?;
            import_extra = Some(destino.join("bridge").to_string_lossy().into_owned());
        } else if loader != "off" {
            return Err(format!("loader desconhecido: {loader} (on|off)"));
        }
    }
    gerar_host(destino, pagina, tema, app, loader == "on", &itens)?;

    let (chave, esperado) = resolver_teste(teste, pagina, &itens)?;
    Ok(Pronto {
        import_extra,
        mapa,
        chave,
        esperado,
    })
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
        std::fs::read(caminho).map_err(|e| format!("hash: {e}"))?.hash(&mut h);
    }
    Ok(h.finish())
}

/// Resolve `USTUDIO_TEST_CLICK`: `id` (na página, senão em qualquer arquivo)
/// ou `*` (primeiro sem id da página). Devolve (chave, esperado).
fn resolver_teste(
    teste: &str,
    pagina: &str,
    itens: &[(String, ItemInstrumentado)],
) -> Result<(String, String), String> {
    if teste.is_empty() {
        return Ok((String::new(), String::new()));
    }
    let pagina_nome = pagina.rsplit('/').next().unwrap_or(pagina);
    let alvo = if teste == "*" {
        itens
            .iter()
            .filter(|(arq, _)| arq == pagina_nome)
            .map(|(_, item)| item)
            .find(|item| item.id.is_none())
            .or_else(|| itens.iter().map(|(_, item)| item).find(|item| item.id.is_none()))
    } else {
        itens
            .iter()
            .filter(|(arq, _)| arq == pagina_nome)
            .map(|(_, item)| item)
            .find(|item| item.id.as_deref() == Some(teste))
            .or_else(|| {
                itens
                    .iter()
                    .map(|(_, item)| item)
                    .find(|item| item.id.as_deref() == Some(teste))
            })
    };
    match alvo {
        Some(item) => {
            println!("teste: {} → {}", teste, rotulo(item));
            Ok((item.chave.clone(), rotulo(item)))
        }
        None => Err(format!("teste sem alvo: {teste}")),
    }
}

/// Gera o `Host.qml` (e a `CaixaCinza.qml` com loader off no udecibel).
///
/// O Host é um `Item` com `anchors.fill`, NUNCA um `MainView`: MainView
/// aninhado via Loader colapsa (0x-64, sondado). Sem `theme.name` por isso
/// (o render temático já foi provado na T6/T8-qmlscene).
fn gerar_host(
    destino: &Path,
    pagina: &str,
    tema: &str,
    app: bool,
    ligado: bool,
    itens: &[(String, ItemInstrumentado)],
) -> Result<(), String> {
    let _ = tema; // T8: Host é Item puro (sem theme.name); T9 reavalia.
    let host = if !app {
        format!(
            "import QtQuick 2.12
import Lomiri.Components 1.3

Item {{
    id: raiz
    anchors.fill: parent

    PageStack {{
        id: pilha
        anchors.fill: parent
        Component.onCompleted: pilha.push(Qt.resolvedUrl(\"{pagina}\"))
    }}
}}
"
        )
    } else if ligado {
        format!(
            "import QtQuick 2.12
import Lomiri.Components 1.3
import AudioBridge 1.0

Item {{
    id: raiz
    anchors.fill: parent

    AudioBridge {{
        id: audioBridge
    }}

    Timer {{
        interval: 50
        running: audioBridge.is_running
        repeat: true
        onTriggered: audioBridge.tick()
    }}

    PageStack {{
        id: pilha
        anchors.fill: parent
        Component.onCompleted: pilha.push(Qt.resolvedUrl(\"{pagina}\"),
                                          {{ bridge: audioBridge, stack: pilha }})
    }}
}}
"
        )
    } else {
        let chave = itens
            .iter()
            .map(|(_, item)| item)
            .find(|item| item.id.as_deref() == Some("audioBridge"))
            .map(|item| item.chave.clone())
            .ok_or("Main.qml sem audioBridge (cinza sem alvo)")?;
        let cinza = format!(
            "import QtQuick 2.12
import Lomiri.Components 1.3

// Harness da T8: stand-in clicável do tipo que o loader não carregou.
// O objectName é a chave do objeto real no Main.qml instrumentado.
Rectangle {{
    objectName: \"{chave}\"
    width: units.gu(30)
    height: units.gu(12)
    color: \"#808080\"
    border.color: \"#c0c0c0\"
    border.width: units.dp(1)
    opacity: 0.92

    Column {{
        anchors.centerIn: parent
        spacing: units.gu(1)
        Label {{
            anchors.horizontalCenter: parent.horizontalCenter
            text: \"AudioBridge\"
            font.bold: true
            color: \"white\"
        }}
        Label {{
            anchors.horizontalCenter: parent.horizontalCenter
            text: \"plugin nativo ausente (loader off)\"
            fontSize: \"small\"
            color: \"white\"
        }}
    }}
}}
"
        );
        std::fs::write(destino.join("CaixaCinza.qml"), cinza)
            .map_err(|e| format!("gravar CaixaCinza: {e}"))?;
        format!(
            "import QtQuick 2.12
import Lomiri.Components 1.3

Item {{
    id: raiz
    anchors.fill: parent

    PageStack {{
        id: pilha
        anchors.fill: parent
        Component.onCompleted: pilha.push(Qt.resolvedUrl(\"{pagina}\"),
                                          {{ bridge: null, stack: pilha }})
    }}

    CaixaCinza {{
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.topMargin: units.gu(1)
        anchors.leftMargin: units.gu(1)
        z: 100
    }}
}}
"
        )
    };
    std::fs::write(destino.join("Host.qml"), host).map_err(|e| format!("gravar Host: {e}"))?;
    Ok(())
}
