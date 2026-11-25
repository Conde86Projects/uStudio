//! Prévia do `Dialog` no Canvas: o diálogo é um popup escondido (fora da
//! página), então a cópia de staging troca o `Dialog` escolhido por um
//! `DialogoVivo` (uma `Column` com título, texto e as peças de dentro, sobre
//! fundo escurecido) que fica visível, selecionável e aceita peças soltas. O arquivo do projeto não muda.
use super::*;

/// `(arquivo, id)` do diálogo aberto no Canvas (id e não índice: as chaves
/// andam quando se insere algo antes dele).
static ABERTO: Mutex<Option<(String, String)>> = Mutex::new(None);

const DIALOGO_VIVO: &str = r##"import QtQuick 2.12
import Lomiri.Components 1.3

// Só existe no staging do Canvas: imita o Dialog aberto do Lomiri (caixa de 38 gu,
// 4 gu de margem, 2 gu entre as peças, peças esticadas na largura). A raiz é a
// própria coluna de conteúdo: a moldura de seleção cerca o diálogo e as peças
// soltas nele entram na coluna. O fundo escurecido e a placa ficam na página
// (parent trocado), fora da coluna.
Column {
    id: raiz
    property string title: ""
    property string text: ""
    property bool modal: true
    property var caller: null
    property var dismissArea: null
    property real edgeMargins: units.gu(2)
    signal opened()
    signal closed()
    function open() {}
    function close() {}
    function show() {}
    function hide() {}
    // Peças do usuário (as nossas não têm objectName).
    property int pecas: 0
    function esticar() {
        var n = 0;
        for (var i = 0; i < children.length; i++) {
            var f = children[i];
            if (f.objectName && f.objectName.indexOf("us:") === 0) {
                n++;
                f.width = raiz.width;
            }
        }
        pecas = n;
    }
    onChildrenChanged: esticar()
    onWidthChanged: esticar()
    Component.onCompleted: esticar()
    anchors.centerIn: parent
    width: Math.min(units.gu(38), parent.width) - units.gu(8)
    spacing: units.gu(2)
    z: 1001
    Rectangle { parent: raiz.parent; anchors.fill: parent; color: "#99000000"; z: 999 }
    Rectangle {
        parent: raiz.parent
        x: raiz.x - units.gu(4)
        y: raiz.y - units.gu(4)
        width: raiz.width + units.gu(8)
        height: raiz.height + units.gu(8)
        radius: units.gu(1)
        color: theme.palette.normal.background
        z: 1000
    }
    Label {
        visible: raiz.title !== ""
        width: parent.width
        text: raiz.title
        textSize: Label.Large
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
    }
    Label {
        visible: raiz.text !== ""
        width: parent.width
        text: raiz.text
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
    }
    Label {
        // Diálogo vazio: mostra onde soltar (some com a primeira peça).
        visible: raiz.title === "" && raiz.text === "" && raiz.pecas === 0
        width: parent.width
        height: units.gu(8)
        text: i18n.tr("solte aqui")
        color: "#2f9e8f"
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
"##;

/// Se o diálogo aberto mora neste arquivo: o texto com o `Dialog` trocado
/// por `DialogoVivo` (e o `visible` dele ligado), para instrumentar no lugar
/// do original. `None` = nada a trocar.
pub(super) fn texto_com_previa(caminho: &Path, nome: &str, texto: &str) -> Option<String> {
    let (arquivo, id) = ABERTO.lock().ok()?.clone()?;
    if arquivo != nome {
        return None;
    }
    let doc = parse(caminho, texto).ok()?;
    let obj = doc.objects.iter().find(|o| o.type_name == "Dialog" && o.id.as_deref() == Some(id.as_str()))?;
    // Da última edição para a primeira, para os deslocamentos valerem.
    let mut novo = texto.to_string();
    if let Some(p) = obj.props.iter().find(|p| p.name == "visible") {
        novo.replace_range(p.span.clone(), "true");
    }
    novo.replace_range(obj.span.start..obj.span.start + "Dialog".len(), "DialogoVivo");
    Some(novo)
}

/// Grava o componente ao lado da página trocada (só na versão de staging).
pub(super) fn gravar_componente(pasta: &Path) -> Result<(), String> {
    std::fs::write(pasta.join("DialogoVivo.qml"), DIALOGO_VIVO).map_err(|e| format!("gravar DialogoVivo: {e}"))
}

/// Esquece a prévia (outro projeto ou falha ao montar): sem isso o mesmo
/// arquivo e id de outro projeto abririam já com o diálogo na tela.
pub(super) fn limpar() {
    if let Ok(mut a) = ABERTO.lock() {
        *a = None;
    }
}

/// Abre o diálogo no Canvas (`"ok|id"`).
pub fn abrir_dialogo_em(estado: &mut EstadoCanvas, chave: &str) -> Result<String, String> {
    let alvo = estado.alvos.get(chave).ok_or_else(|| format!("objeto desconhecido: {chave}"))?;
    if alvo.tipo != "Dialog" {
        return Err(format!("não é um Dialog: {}", alvo.tipo));
    }
    let id = alvo.id.clone().ok_or("diálogo sem id: dê um id a ele")?;
    let arquivo = nome_arquivo(&alvo.caminho)?;
    *ABERTO.lock().map_err(|e| e.to_string())? = Some((arquivo, id.clone()));
    if let Err(e) = reestagiar(estado) {
        limpar();
        return Err(e);
    }
    Ok(id)
}

/// Fecha a prévia, se houver (`"ok|"`).
pub fn fechar_dialogo_em(estado: &mut EstadoCanvas) -> Result<String, String> {
    let havia = ABERTO.lock().map_err(|e| e.to_string())?.take().is_some();
    if havia {
        reestagiar(estado)?;
    }
    Ok(String::new())
}

pub fn abrir_dialogo(chave: &str) -> String {
    com_estado(|e| abrir_dialogo_em(e, chave))
}

pub fn fechar_dialogo() -> String {
    com_estado(fechar_dialogo_em)
}
