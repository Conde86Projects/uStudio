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
    apply, instrumentar, marcavel, parse, proximo_id, rotulo, snippet_catalogo, EditOp,
    ItemInstrumentado, ObjectRef,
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
    /// Hash por `.qml` real (o observador compara com o disco).
    pub visto: HashMap<PathBuf, u64>,
    /// Aviso de sintaxe (`Erro em Arq.qml:linha`, vazio = tudo certo).
    pub aviso: Option<String>,
    /// Arquivo do aviso (com ele, toda edição visual fica travada: o
    /// reestaging relê todos os arquivos e falharia no quebrado).
    pub aviso_arquivo: Option<PathBuf>,
    /// Cor do auto-teste (`""` = sem teste de cor).
    pub teste_cor: String,
    /// O auto-teste termina com `desfazer()`.
    pub teste_desfaz: bool,
    /// Auto-soltar (`<id-pai>,<indice>`, `""` = sem teste).
    pub teste_soltar: String,
}

/// Partilha staging → ponte.
pub static PRONTO: OnceLock<Mutex<EstadoCanvas>> = OnceLock::new();

/// Pasta do catálogo (`catalog/<componente>.toml`).
const CATALOGO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog");

/// Prepara a versão inicial (`v0`) e publica o estado.
pub fn preparar(
    modo: &str,
    loader: &str,
    teste: &str,
    tema: &str,
    teste_cor: &str,
    teste_desfaz: bool,
    teste_soltar: &str,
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
        teste_soltar: teste_soltar.to_string(),
        visto: HashMap::new(),
        aviso: None,
        aviso_arquivo: None,
    };
    let antes = hash_fontes(&estado.origem)?;
    reestagiar(&mut estado)?;
    let depois = hash_fontes(&estado.origem)?;
    if antes != depois {
        return Err("o original mudou durante o staging (recusado)".to_string());
    }
    estado.visto = crate::watch::instantaneo(&estado.origem)?;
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

/// Tipos que têm a propriedade `color` (o painel só oferece cor a eles; o
/// M1 tira isso do catálogo). `Page`, `Column` & cia. não têm: gravar
/// `color` neles relê, mas a página não monta.
const TIPOS_COM_COR: &[&str] = &[
    "Button",
    "Label",
    "Text",
    "TextField",
    "TextArea",
    "Rectangle",
    "Icon",
];

/// A chave aponta para um objeto cujo tipo tem `color`.
pub fn aceita_cor(chave: &str) -> bool {
    PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .and_then(|estado| estado.alvos.get(chave).map(|alvo| tem_cor(&alvo.tipo)))
        .unwrap_or(false)
}

/// O tipo (sem qualificador, `QQC2.Button` → `Button`) tem `color`.
fn tem_cor(tipo: &str) -> bool {
    let nome = tipo.rsplit('.').next().unwrap_or(tipo);
    TIPOS_COM_COR.contains(&nome)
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
    travado(&estado)?;
    if !tem_cor(&alvo.tipo) {
        return Err(format!("{} não tem a propriedade color", alvo.tipo));
    }
    let texto = std::fs::read_to_string(&alvo.caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&alvo.caminho, &texto).map_err(|e| format!("parse: {e}"))?;
    let objeto = doc
        .objects
        .get(alvo.indice)
        .ok_or("objeto sumiu do arquivo")?;
    if objeto.type_name != alvo.tipo || objeto.id != alvo.id {
        return Err("arquivo mudou desde o staging (chave trocou de dono)".to_string());
    }
    let referencia = referencia_do(&doc, &alvo)?;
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
    escrever_real(&mut estado, &alvo.caminho, &novo)?;
    estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("chave sumiu no reestaging".to_string())
}

/// Insere um Button do catálogo no contêiner, na posição entre os irmãos.
/// Devolve `chave|rótulo` do botão novo (para selecionar).
pub fn inserir_botao(pai_chave: &str, indice: usize) -> Result<(String, String), String> {
    let guarda = PRONTO.get().ok_or("staging ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    if !estado.editavel {
        return Err("só a amostra é editável (uDecibel é somente-leitura)".to_string());
    }
    let alvo = estado
        .alvos
        .get(pai_chave)
        .ok_or("pai fora do mapa")?
        .clone();
    travado(&estado)?;
    let texto = std::fs::read_to_string(&alvo.caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&alvo.caminho, &texto).map_err(|e| format!("parse: {e}"))?;
    let objeto = doc
        .objects
        .get(alvo.indice)
        .ok_or("objeto sumiu do arquivo")?;
    if objeto.type_name != alvo.tipo || objeto.id != alvo.id {
        return Err("arquivo mudou desde o staging (chave trocou de dono)".to_string());
    }
    let bloco = snippet_catalogo(Path::new(CATALOGO), &doc, "Button")
        .map_err(|e| format!("catálogo: {e}"))?;
    let novo_id = proximo_id(&doc, "button");
    let referencia = referencia_do(&doc, &alvo)?;
    // O QML conta só irmãos marcados; o índice real pula os nós que o
    // tree-sitter vê e o canvas não (`anchors { }` agrupado, `Component`).
    let mut vistos_marcados = 0;
    let mut indice_real = doc.objeto(alvo.indice).children.len();
    for (pos, &filho) in doc.objeto(alvo.indice).children.iter().enumerate() {
        if vistos_marcados >= indice {
            indice_real = pos;
            break;
        }
        if marcavel(&doc.objeto(filho)) {
            vistos_marcados += 1;
        }
    }
    let patch = apply(
        &doc,
        &EditOp::InsertObject {
            parent: referencia,
            index: indice_real,
            snippet: bloco,
        },
    )
    .map_err(|e| format!("InsertObject: {e}"))?;
    let novo = patch.aplicar(&texto).map_err(|e| format!("patch: {e}"))?;
    estado.undo.push(Desfeito {
        caminho: alvo.caminho.clone(),
        texto,
    });
    escrever_real(&mut estado, &alvo.caminho, &novo)?;
    // A chave do botão novo: mesmo arquivo, id recém-criado.
    let alvo_nome = alvo
        .caminho
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let (chave, rotulo) = estado
        .todos
        .iter()
        .filter(|item| item.id.as_deref() == Some(novo_id.as_str()) && item.arquivo == alvo_nome)
        .map(|item| (item.chave.clone(), rotulo(item)))
        .next()
        .ok_or("botão novo sumiu no reestaging".to_string())?;
    Ok((chave, rotulo))
}

/// Referência do alvo: pelo `id:` ou pelo caminho na árvore.
fn referencia_do(
    doc: &ustudio_core::qml_source::QmlDocument,
    alvo: &Alvo,
) -> Result<ObjectRef, String> {
    match &alvo.id {
        Some(id) => Ok(ObjectRef::Id(id.clone())),
        None => Ok(ObjectRef::Path(
            achar_caminho(doc, alvo.indice).ok_or("objeto fora da árvore")?,
        )),
    }
}

/// Grava o arquivo real, atualiza o visto do observador e reestagia.
fn escrever_real(estado: &mut EstadoCanvas, caminho: &Path, novo: &str) -> Result<(), String> {
    std::fs::write(caminho, novo).map_err(|e| format!("gravar: {e}"))?;
    estado.visto.insert(
        caminho.to_path_buf(),
        crate::watch::hash_bytes(novo.as_bytes()),
    );
    reestagiar(estado)
}

/// Desfaz a última aplicação (texto anterior de volta ao disco) e reestagia.
pub fn desfazer() -> Result<String, String> {
    let guarda = PRONTO.get().ok_or("staging ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    // Antes do `pop`: recusado, o passo continua na pilha.
    travado(&estado)?;
    let desfeito = estado.undo.pop().ok_or("nada a desfazer")?;
    escrever_real(&mut estado, &desfeito.caminho, &desfeito.texto)?;
    Ok("ok".to_string())
}

/// Recusa edição visual enquanto algum `.qml` da pasta está quebrado.
fn travado(estado: &EstadoCanvas) -> Result<(), String> {
    match &estado.aviso_arquivo {
        Some(caminho) => Err(format!(
            "{} com erro de sintaxe; corrija fora do Designer",
            nome_arquivo(caminho)?
        )),
        None => Ok(()),
    }
}

/// Uma passada do observador (o QML chama a cada 250 ms).
pub fn conferir() -> String {
    let guarda = match PRONTO.get() {
        Some(g) => g,
        None => return "erro: staging ausente".to_string(),
    };
    let mut estado = match guarda.lock() {
        Ok(e) => e,
        Err(_) => return "erro: ponte ocupada".to_string(),
    };
    let raiz = estado.origem.clone();
    let (veredito, atual) = match crate::watch::verificar(&raiz, &estado.visto) {
        Ok(v) => v,
        Err(e) => return format!("erro: {e}"),
    };
    match veredito {
        crate::watch::Veredito::Igual => "igual".to_string(),
        crate::watch::Veredito::Mudou(caminho) => {
            let nome = nome_arquivo(&caminho).unwrap_or_else(|_| "?".to_string());
            estado.visto = atual;
            estado.undo.retain(|d| d.caminho != caminho);
            estado.aviso = None;
            estado.aviso_arquivo = None;
            match reestagiar(&mut estado) {
                Ok(()) => format!("mudou {nome}"),
                Err(e) => format!("erro: {e}"),
            }
        }
        crate::watch::Veredito::Quebrou(caminho, onde) => {
            estado.visto = atual;
            estado.undo.retain(|d| d.caminho != caminho);
            estado.aviso = Some(format!("Erro em {onde}"));
            estado.aviso_arquivo = Some(caminho);
            format!("erro {onde}")
        }
    }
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
    let editavel = estado.editavel;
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
            if editavel {
                alvos.insert(
                    item.chave.clone(),
                    Alvo {
                        caminho: estado.origem.join(&relativo),
                        indice: item_n(&item.chave),
                        tipo: item.tipo.clone(),
                        id: item.id.clone(),
                    },
                );
            }
            todos.push(item);
        }
    }
    println!(
        "staging: v{versao} com {} .qml instrumentados",
        arquivos.len()
    );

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
        &todos,
    )?;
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
pub(crate) fn nome_arquivo(caminho: &Path) -> Result<String, String> {
    caminho
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("nome inválido: {}", caminho.display()))
}

/// Todos os `.qml` sob a pasta (o resto — `qmldir`, imagens — copia sem tocar).
pub(crate) fn coletar_qml(raiz: &Path) -> Result<Vec<PathBuf>, String> {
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
        )
    } else if ligado {
        format!(
            "import QtQuick 2.12
import Lomiri.Components 1.3
import AudioBridge 1.0

Item {{
    id: raiz
    anchors.fill: parent
    // A página montou? (`currentPage` fica null quando o QML dela não monta.)
    property bool paginaOk: false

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
        Component.onCompleted: {{
            pilha.push(Qt.resolvedUrl(\"{pagina}\"),
                       {{ bridge: audioBridge, stack: pilha }});
            raiz.paginaOk = pilha.currentPage !== null;
        }}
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
    // A página montou? (`currentPage` fica null quando o QML dela não monta.)
    property bool paginaOk: false

    PageStack {{
        id: pilha
        anchors.fill: parent
        Component.onCompleted: {{
            pilha.push(Qt.resolvedUrl(\"{pagina}\"),
                       {{ bridge: null, stack: pilha }});
            raiz.paginaOk = pilha.currentPage !== null;
        }}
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
