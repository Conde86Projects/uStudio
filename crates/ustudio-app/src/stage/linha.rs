//! Alinhar os filhos de uma `RowLayout` (botões de um diálogo, por exemplo):
//! esquerda, centro, direita ou espaçados (um em cada ponta). O QML não tem
//! "justify" na linha: o uStudio põe peças `Item { Layout.fillWidth: true }`
//! (molas) antes, depois ou entre os filhos, e reconhece o padrão para ler.
use super::*;

/// Opções do painel, na ordem da lista.
pub(super) const MODOS: [&str; 4] = ["Esquerda", "Centro", "Direita", "Espaçados"];
const MOLA: &str = "Item {\n    Layout.fillWidth: true\n}";

/// `Item` solto que só expande na largura: a mola que o uStudio escreve.
fn eh_mola(doc: &QmlDocument, id: usize) -> bool {
    let o = doc.objeto(id);
    o.type_name == "Item"
        && o.id.is_none()
        && o.children.is_empty()
        && o.props.len() == 1
        && o.props[0].name == "Layout.fillWidth"
        && o.props[0].text.trim() == "true"
}

/// O modo que as molas da linha desenham (`None` = arranjo escrito à mão).
pub(super) fn modo_da_linha(doc: &QmlDocument, obj: usize) -> Option<&'static str> {
    let molas: Vec<bool> = doc.objeto(obj).children.iter().map(|f| eh_mola(doc, *f)).collect();
    let n = molas.len();
    let ultima = n.checked_sub(1);
    let primeiro = molas.first().copied().unwrap_or(false);
    let ultimo = ultima.map(|u| molas[u]).unwrap_or(false);
    let total = molas.iter().filter(|m| **m).count();
    match (total, primeiro, ultimo) {
        (0, _, _) => Some(MODOS[0]),
        (1, true, _) => Some(MODOS[2]),
        (2, true, true) => Some(MODOS[1]),
        _ if !primeiro && !ultimo && molas.windows(2).all(|w| !(w[0] && w[1])) => Some(MODOS[3]),
        _ => None,
    }
}

/// Reescreve as molas da linha para o `modo`; um passo só do Desfazer.
pub fn alinhar_linha_em(estado: &mut EstadoCanvas, chave: &str, modo: &str) -> Result<(String, String), String> {
    use ustudio_core::qml_source::{apply, EditOp};
    travado(estado)?;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    if doc.objeto(obj).type_name != "RowLayout" {
        return Err("alinhar vale para Linha flexível (RowLayout)".to_string());
    }
    if !MODOS.contains(&modo) {
        return Err(format!("alinhamento inválido (Esquerda|Centro|Direita|Espaçados): {modo}"));
    }
    let id = doc.objeto(obj).id.clone().ok_or("a linha precisa de um id: dê um id a ela")?;
    let editar = |texto: &str, op: &dyn Fn(&QmlDocument, usize) -> Option<EditOp>| -> Result<Option<String>, String> {
        let doc = parse(&alvo.caminho, texto).map_err(|e| format!("parse: {e}"))?;
        let linha = doc.por_id(&id).ok_or("a linha sumiu")?;
        let Some(op) = op(&doc, linha) else { return Ok(None) };
        let patch = apply(&doc, &op).map_err(|e| format!("alinhar: {e}"))?;
        patch.aplicar(texto).map(Some).map_err(|e| format!("alinhar: {e}"))
    };
    let mut texto = doc.text.clone();
    // 1. Tira as molas de antes (a última primeiro: nada se desloca).
    while let Some(novo) = editar(&texto, &|d, linha| {
        let m = d.objeto(linha).children.iter().rev().copied().find(|f| eh_mola(d, *f))?;
        Some(EditOp::DeleteObject { obj: d.referencia(m) })
    })? {
        texto = novo;
    }
    // 2. Põe as do modo (de trás para a frente: os índices valem).
    let n = parse(&alvo.caminho, &texto).map_err(|e| format!("parse: {e}"))?;
    let filhos = n.objeto(n.por_id(&id).ok_or("a linha sumiu")?).children.len();
    let posicoes: Vec<usize> = match modo {
        "Direita" => vec![0],
        "Centro" => vec![filhos, 0],
        "Espaçados" => (1..filhos).rev().collect(),
        _ => Vec::new(),
    };
    for pos in posicoes {
        let novo = editar(&texto, &|d, linha| {
            Some(EditOp::InsertObject { parent: d.referencia(linha), index: pos, snippet: MOLA.to_string() })
        })?;
        texto = novo.ok_or("inserir mola falhou")?;
    }
    registrar(estado, &alvo.caminho, &texto)?;
    let rotulo = estado.mapa.get(chave).cloned().ok_or("a linha sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}
