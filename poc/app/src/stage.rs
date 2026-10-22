//! Staging da T8/T9: copia o app para `/tmp/ustudio-canvas/v<N>`, instrumenta
//! os `.qml` e gera o `Host.qml` + o mapa chave → rótulo.
//!
//! T9: cada `aplicar_cor`/`desfazer` grava o arquivo REAL (só a amostra; o
//! uDecibel é recusado), reestagia numa versão nova (URL nova = parse novo,
//! sem depender de `clearComponentCache`, ausente no cxx-qt 0.10) e devolve
//! o rótulo. O original nunca é alterado fora da amostra editada — o hash
//! dos fontes é conferido antes/depois do staging inicial.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use ustudio_core::qml_source::{
    apply, instrumentar, parse, rotulo, EditOp, ItemInstrumentado, ObjectRef,
};

/// Base do staging versionado (`v0`, `v1`, …).
pub const DESTINO: &str = "/tmp/ustudio-canvas";
/// `poc/canvas` (amostra e stub do AudioBridge), ao lado de `poc/app`.
const CANVAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../canvas");

/// Alvo editável: onde está o objeto no arquivo real.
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

/// Um desfazer: texto anterior do arquivo real.
pub struct Desfeito {
    pub caminho: PathBuf,
    pub texto: String,
}

/// Estado do canvas, partilhado staging → ponte (a ponte nasce no QML).
pub struct EstadoCanvas {
    /// Versão atual do staging (`v<N>`).
    pub versao: u32,
    /// Raiz dos fontes reais copiados (a amostra; o uDecibel não edita).
    pub origem: PathBuf,
    /// Só a amostra é editável na T9.
    pub editavel: bool,
    /// Página carregada (`qml/pages/LoginPage.qml`, relativo à versão).
    pub pagina: String,
    /// `on` | `off` (só uDecibel; a amostra ignora).
    pub loader: String,
    /// Mapa chave (`us:Arq.qml#n`) → rótulo (`id · Tipo · Arq.qml:linha`).
    pub mapa: HashMap<String, String>,
    /// Todos os itens instrumentados (o teste de clique usa; o mapa de
    /// edição usa só a amostra).
    pub todos: Vec<ItemInstrumentado>,
    /// Mapa chave → alvo no arquivo real.
    pub alvos: HashMap<String, Alvo>,
    /// Pilha de desfazer (textos anteriores dos arquivos reais).
    pub undo: Vec<Desfeito>,
    /// Chave do auto-clique (`""` = sem teste).
    pub chave: String,
    /// Rótulo esperado do auto-clique.
    pub esperado: String,
    /// Cor do auto-teste (`""` = sem teste de cor).
    pub teste_cor: String,
    /// O auto-teste termina com `desfazer()`.
    pub teste_desfaz: bool,
}

/// Partilha staging → ponte.
pub static PRONTO: OnceLock<Mutex<EstadoCanvas>> = OnceLock::new();

/// Prepara a versão inicial (`v0`) e publica o estado.
pub fn preparar(
    modo: &str,
    loader: &str,
    teste: &str,
    tema: &str,
    teste_cor: &str,
    teste_desfaz: bool,
) -> Result<(), String> {
    let _ = tema; // T8: Host é Item puro (sem theme.name); T9 reavalia.
    let udecibel = std::env::var("UDECIBEL_DIR")
        .unwrap_or_else(|_| "/home/conde/Projetos/uDecibel".to_string());
    let sample_qml = format!("{CANVAS}/sample/qml");
    let udecibel_qml = format!("{udecibel}/qml");
    let (origem, pagina, editavel): (&str, &str, bool) = match modo {
        "sample" => (&sample_qml, "qml/pages/LoginPage.qml", true),
        "udecibel" => (&udecibel_qml, "qml/pages/MeterPage.qml", false),
        _ => return Err(format!("modo desconhecido: {modo} (sample|udecibel)")),
    };
    if modo == "udecibel" && loader != "on" && loader != "off" {
        return Err(format!("loader desconhecido: {loader} (on|off)"));
    }
    let destino = Path::new(DESTINO);
    if destino.exists() {
        std::fs::remove_dir_all(destino).map_err(|e| format!("limpar {DESTINO}: {e}"))?;
    }
    let mut estado = EstadoCanvas {
        versao: 0,
        origem: PathBuf::from(origem),
        editavel,
        pagina: pagina.to_string(),
        loader: loader.to_string(),
        mapa: HashMap::new(),
        todos: Vec::new(),
        alvos: HashMap::new(),
        undo: Vec::new(),
        chave: String::new(),
        esperado: String::new(),
        teste_cor: teste_cor.to_string(),
        teste_desfaz,
    };
    let antes = hash_fontes(&estado.origem)?;
    reestagiar(&mut estado)?;
    let depois = hash_fontes(&estado.origem)?;
    if antes != depois {
        return Err("o original mudou durante o staging (recusado)".to_string());
    }
    println!("staging: originais intactos");

    let (chave, esperado) = resolver_teste(teste, &estado)?;
    estado.chave = chave;
    estado.esperado = esperado;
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

/// Versão atual (a casca reage e recarrega).
pub fn versao_atual() -> i32 {
    PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .map(|estado| estado.versao as i32)
        .unwrap_or(0)
}

/// Rótulo da chave no mapa (`None` se a chave é ruína).
pub fn descrever_chave(chave: &str) -> Option<String> {
    PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .and_then(|estado| estado.mapa.get(chave).cloned())
}

/// Aplica `SetProperty(color)` no arquivo real e reestagia. Devolve o rótulo.
pub fn aplicar_cor(chave: &str, valor: &str) -> Result<String, String> {
    if valor.trim().is_empty() {
        return Err("cor vazia".to_string());
    }
    let guarda = PRONTO.get().ok_or("staging ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    if !estado.editavel {
        return Err("só a amostra é editável (uDecibel é somente-leitura)".to_string());
    }
    let alvo = estado.alvos.get(chave).ok_or("chave fora do mapa")?.clone();
    let texto = std::fs::read_to_string(&alvo.caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&alvo.caminho, &texto).map_err(|e| format!("parse: {e}"))?;
    let objeto = doc
        .objects
        .get(alvo.indice)
        .ok_or("objeto sumiu do arquivo")?;
    if objeto.type_name != alvo.tipo || objeto.id != alvo.id {
        return Err("arquivo mudou desde o staging (chave trocou de dono)".to_string());
    }
    let referencia = match &alvo.id {
        Some(id) => ObjectRef::Id(id.clone()),
        None => ObjectRef::Path(achar_caminho(&doc, alvo.indice).ok_or("objeto fora da árvore")?),
    };
    let patch = apply(
        &doc,
        &EditOp::SetProperty {
            obj: referencia,
            name: "color".to_string(),
            value: valor.trim().to_string(),
        },
    )
    .map_err(|e| format!("SetProperty: {e}"))?;
    let novo = patch.aplicar(&texto).map_err(|e| format!("patch: {e}"))?;
    estado.undo.push(Desfeito {
        caminho: alvo.caminho.clone(),
        texto,
    });
    std::fs::write(&alvo.caminho, &novo).map_err(|e| format!("gravar: {e}"))?;
    reestagiar(&mut estado)?;
    estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("chave sumiu no reestaging".to_string())
}

/// Desfaz a última aplicação (texto anterior de volta ao disco) e reestagia.
pub fn desfazer() -> Result<String, String> {
    let guarda = PRONTO.get().ok_or("staging ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    let desfeito = estado.undo.pop().ok_or("nada a desfazer")?;
    std::fs::write(&desfeito.caminho, &desfeito.texto).map_err(|e| format!("gravar: {e}"))?;
    reestagiar(&mut estado)?;
    Ok("ok".to_string())
}

/// Copia os reais para `v<N+1>`, instrumenta, gera o Host e refaz os mapas.
fn reestagiar(estado: &mut EstadoCanvas) -> Result<(), String> {
    estado.versao += 1;
    let versao_dir = Path::new(DESTINO).join(format!("v{}", estado.versao));
    if versao_dir.exists() {
        std::fs::remove_dir_all(&versao_dir).map_err(|e| format!("limpar: {e}"))?;
    }
    let versao_qml = versao_dir.join("qml");
    copiar_dir(&estado.origem, &versao_qml)?;
    let editavel = estado.editavel;
    let pagina = estado.pagina.clone();

    let mut arquivos = coletar_qml(&versao_qml)?;
    arquivos.sort();
    estado.mapa.clear();
    estado.todos.clear();
    estado.alvos.clear();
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
            if estado.mapa.contains_key(&item.chave) {
                return Err(format!("chave duplicada: {}", item.chave));
            }
            estado.mapa.insert(item.chave.clone(), rotulo(&item));
            if editavel {
                estado.alvos.insert(
                    item.chave.clone(),
                    Alvo {
                        caminho: estado.origem.join(&relativo),
                        indice: item_n(&item.chave),
                        tipo: item.tipo.clone(),
                        id: item.id.clone(),
                    },
                );
            }
            let _ = nome;
            todos.push(item);
        }
    }
    println!(
        "staging: v{} com {} .qml instrumentados",
        estado.versao,
        arquivos.len()
    );
    estado.todos = todos;

    let eh_app = pagina.contains("MeterPage");
    if eh_app {
        if estado.loader == "on" {
            let stub = PathBuf::from(format!("{CANVAS}/bridge/AudioBridge"));
            copiar_dir(&stub, &versao_dir.join("bridge/AudioBridge"))?;
            std::env::set_var(
                "QML2_IMPORT_PATH",
                versao_dir.join("bridge").to_string_lossy().into_owned(),
            );
        } else {
            // Loader off: garante que o stub não vaza de outro modo.
            std::env::set_var("QML2_IMPORT_PATH", "");
        }
    }
    gerar_host(
        &versao_dir,
        &pagina,
        eh_app && estado.loader == "on",
        &estado.todos,
    )?;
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

/// Caminho raiz → objeto (índice de filho por nível), por busca em produndidade.
fn achar_caminho(doc: &ustudio_core::qml_source::QmlDocument, alvo: usize) -> Option<Vec<usize>> {
    fn descer(
        doc: &ustudio_core::qml_source::QmlDocument,
        atual: usize,
        alvo: usize,
        trilha: &mut Vec<usize>,
    ) -> bool {
        if atual == alvo {
            return true;
        }
        for (pos, &filho) in doc.objeto(atual).children.iter().enumerate() {
            trilha.push(pos);
            if descer(doc, filho, alvo, trilha) {
                return true;
            }
            trilha.pop();
        }
        false
    }
    let mut trilha = Vec::new();
    descer(doc, doc.root, alvo, &mut trilha).then_some(trilha)
}

/// Resolve `USTUDIO_TEST_CLICK`: `id` (na página, senão em qualquer arquivo)
/// ou `*` (primeiro sem id da página). Devolve (chave, esperado).
fn resolver_teste(teste: &str, estado: &EstadoCanvas) -> Result<(String, String), String> {
    if teste.is_empty() {
        return Ok((String::new(), String::new()));
    }
    let pagina_nome = estado.pagina.rsplit('/').next().unwrap_or(&estado.pagina);
    let na_pagina = |item: &&ItemInstrumentado| item.arquivo == pagina_nome;
    let alvo = if teste == "*" {
        estado
            .todos
            .iter()
            .filter(na_pagina)
            .find(|item| item.id.is_none())
            .or_else(|| estado.todos.iter().find(|item| item.id.is_none()))
    } else {
        estado
            .todos
            .iter()
            .filter(na_pagina)
            .find(|item| item.id.as_deref() == Some(teste))
            .or_else(|| {
                estado
                    .todos
                    .iter()
                    .find(|item| item.id.as_deref() == Some(teste))
            })
    };
    match alvo {
        Some(item) => {
            let esperado = rotulo(item);
            println!("teste: {teste} → {esperado}");
            Ok((item.chave.clone(), esperado))
        }
        None => Err(format!("teste sem alvo: {teste}")),
    }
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

/// Gera o `Host.qml` (e a `CaixaCinza.qml` com loader off no uDecibel).
///
/// O Host é um `Item` com `anchors.fill`, NUNCA um `MainView`: MainView
/// aninhado via Loader colapsa (0x-64, sondado na T8).
fn gerar_host(
    destino: &Path,
    pagina: &str,
    ligado: bool,
    itens: &[ItemInstrumentado],
) -> Result<(), String> {
    let host = if !pagina.contains("MeterPage") {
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
