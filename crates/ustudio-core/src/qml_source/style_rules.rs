//! Verificador de padrões (T40): avisos sobre o documento, sem bloquear.
//!
//! Regras de [`padroes-ut.md` §10](../../../../doc/padroes-ut.md):
//! medida em px onde caberia gu, fonte em px/pt em vez de `textSize`,
//! cor fixa onde há papel do tema, diálogo com duas ações coloridas e
//! texto visível sem `i18n.tr()`. Corrigir aplica um `SetProperty`
//! desfazível; ignorar grava em `.ustudio/designer.json`.

use crate::qml_source::QmlDocument;

/// Aviso do Verificador sobre um objeto.
#[derive(Debug, Clone, PartialEq)]
pub struct Aviso {
    /// Índice em `doc.objects`.
    pub objeto: usize,
    /// Id da regra (`medida-px`, `fonte-px`, `cor-fixa`, `dialogo-cores`,
    /// `texto-sem-i18n`).
    pub regra: &'static str,
    /// Mensagem pronta para o usuário (português).
    pub mensagem: String,
    /// Correção óbvia (`propriedade`, `novo valor`); ausente quando a
    /// decisão é do usuário (diálogo, medida).
    pub correcao: Option<(String, String)>,
    /// Onde ler o padrão (`padroes-ut.md §2`, …).
    pub saiba_mais: &'static str,
}

/// Propriedades lidas como texto visível.
const TEXTOS: [&str; 4] = ["text", "label", "title", "placeholderText"];

/// Medidas que aceitam `units.gu` (número puro vira aviso).
const MEDIDAS: [&str; 4] = ["width", "height", "spacing", "radius"];

/// Hex conhecido → papel do tema (`minúsculo` sem `#`).
const PAPEIS: [(&str, &str); 4] = [
    ("0e8420", "theme.palette.normal.positive"),
    ("0d7c0d", "theme.palette.normal.positive"),
    ("c7162b", "theme.palette.normal.negative"),
    ("e95420", "theme.palette.normal.focus"),
];

/// Verifica o documento e devolve os avisos em pré-ordem.
#[must_use]
pub fn verificar(doc: &QmlDocument) -> Vec<Aviso> {
    let mut avisos = Vec::new();
    for (n, objeto) in doc.objects.iter().enumerate() {
        for prop in &objeto.props {
            if let Some(aviso) = regra_medida(doc, n, prop) {
                avisos.push(aviso);
            }
            if let Some(aviso) = regra_fonte(doc, n, prop) {
                avisos.push(aviso);
            }
            if let Some(aviso) = regra_cor(n, prop) {
                avisos.push(aviso);
            }
            if let Some(aviso) = regra_texto(n, prop) {
                avisos.push(aviso);
            }
        }
        if let Some(aviso) = regra_dialogo(doc, n) {
            avisos.push(aviso);
        }
    }
    avisos
}

/// Número puro em medida (`width: 120`): prefira `units.gu`.
fn regra_medida(doc: &QmlDocument, n: usize, prop: &crate::qml_source::Property) -> Option<Aviso> {
    let medida = MEDIDAS.contains(&prop.name.as_str())
        || prop.name.contains("margin")
        || prop.name.contains("padding");
    if !medida {
        return None;
    }
    if prop.text.trim().parse::<f64>().is_err() {
        return None;
    }
    Some(Aviso {
        objeto: n,
        regra: "medida-px",
        mensagem: format!(
            "Medida em px ({}: {}): prefira units.gu",
            prop.name,
            prop.text.trim()
        ),
        correcao: None,
        saiba_mais: "padroes-ut.md §2",
    })
}

/// `font.pixelSize`/`font.pointSize`: use `textSize`.
fn regra_fonte(_doc: &QmlDocument, n: usize, prop: &crate::qml_source::Property) -> Option<Aviso> {
    if !prop.name.contains("pixelSize") && !prop.name.contains("pointSize") {
        return None;
    }
    Some(Aviso {
        objeto: n,
        regra: "fonte-px",
        mensagem: format!("Fonte em px ({}): use textSize", prop.name),
        correcao: None,
        saiba_mais: "padroes-ut.md §4",
    })
}

/// Hex com papel equivalente: troca pelo papel (corrigível, T40).
fn regra_cor(n: usize, prop: &crate::qml_source::Property) -> Option<Aviso> {
    if prop.name != "color" && prop.name != "backgroundColor" {
        return None;
    }
    let valor = prop.text.trim().trim_matches('"');
    let hex = valor.strip_prefix('#').unwrap_or("");
    let chave = hex.to_lowercase();
    let chave = chave.as_str();
    let Some((_, papel)) = PAPEIS.iter().find(|(hex, _)| *hex == chave) else {
        return None;
    };
    Some(Aviso {
        objeto: n,
        regra: "cor-fixa",
        mensagem: format!("Cor fixa #{hex}: o papel {papel} resolve (tema escuro)"),
        correcao: Some((prop.name.clone(), (*papel).to_string())),
        saiba_mais: "padroes-ut.md §2",
    })
}

/// Texto visível sem `i18n.tr()`: envolve (corrigível, T40).
fn regra_texto(n: usize, prop: &crate::qml_source::Property) -> Option<Aviso> {
    if !TEXTOS.contains(&prop.name.as_str()) {
        return None;
    }
    let valor = prop.text.trim();
    if !valor.starts_with('"') || !valor.ends_with('"') || valor.len() < 3 {
        return None;
    }
    let dentro = &valor[1..valor.len() - 1];
    if dentro.trim().is_empty() {
        return None;
    }
    if dentro.trim_start().starts_with("i18n.") || dentro.trim_start().starts_with("qsTr(") {
        return None;
    }
    Some(Aviso {
        objeto: n,
        regra: "texto-sem-i18n",
        mensagem: format!("Texto sem i18n.tr() ({}): {}", prop.name, valor),
        correcao: Some((prop.name.clone(), format!("i18n.tr({valor})"))),
        saiba_mais: "padroes-ut.md §8",
    })
}

/// Diálogo com duas ou mais ações coloridas: só a principal colore.
fn regra_dialogo(doc: &QmlDocument, n: usize) -> Option<Aviso> {
    if doc.objects[n].type_name != "Dialog" {
        return None;
    }
    let coloridos = contar_botoes_coloridos(doc, n);
    if coloridos < 2 {
        return None;
    }
    Some(Aviso {
        objeto: n,
        regra: "dialogo-cores",
        mensagem: format!("Diálogo com {coloridos} ações coloridas: deixe só a principal"),
        correcao: None,
        saiba_mais: "padroes-ut.md §7",
    })
}

/// Botões com `color:` entre os descendentes.
fn contar_botoes_coloridos(doc: &QmlDocument, n: usize) -> usize {
    let mut total = 0;
    let mut pilha = doc.objects[n].children.clone();
    while let Some(i) = pilha.pop() {
        let objeto = &doc.objects[i];
        if objeto.type_name == "Button" && objeto.props.iter().any(|p| p.name == "color") {
            total += 1;
        }
        pilha.extend(objeto.children.iter().cloned());
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qml_source::parse;
    use std::path::Path;

    /// Parseia o trecho e devolve os avisos.
    fn avisos_de(qml: &str) -> Vec<Aviso> {
        let doc = parse(Path::new("t.qml"), qml).expect("trecho parseia");
        verificar(&doc)
    }

    /// Regras disparam cada uma no seu objeto, com correção quando óbvia.
    #[test]
    fn regras_disparam() {
        let avisos = avisos_de(
            "import Lomiri.Components 1.3\n\nPage {\n    Button {\n        id: ruim\n        width: 120\n        font.pixelSize: 20\n        color: \"#0E8420\"\n        text: \"Entrar\"\n    }\n}\n",
        );
        let regras: Vec<&str> = avisos.iter().map(|a| a.regra).collect();
        assert_eq!(
            regras,
            vec!["medida-px", "fonte-px", "cor-fixa", "texto-sem-i18n"]
        );
        let cor = avisos.iter().find(|a| a.regra == "cor-fixa").expect("cor");
        assert_eq!(
            cor.correcao,
            Some((
                "color".to_string(),
                "theme.palette.normal.positive".to_string()
            ))
        );
        let texto = avisos
            .iter()
            .find(|a| a.regra == "texto-sem-i18n")
            .expect("texto");
        assert_eq!(
            texto.correcao,
            Some(("text".to_string(), "i18n.tr(\"Entrar\")".to_string()))
        );
        assert!(avisos.iter().all(|a| !a.saiba_mais.is_empty()));
    }

    /// Bom comportamento não avisa: gu, textSize, papel, i18n e Tema.
    #[test]
    fn bom_nao_avisa() {
        let avisos = avisos_de(
            "import Lomiri.Components 1.3\n\nPage {\n    Button {\n        width: units.gu(10)\n        color: theme.palette.normal.positive\n        text: i18n.tr(\"Entrar\")\n    }\n}\n",
        );
        assert!(avisos.is_empty(), "{avisos:?}");
        let tema = avisos_de(
            "import QtQuick 2.15\n\nQtObject {\n    property color primaria: \"#E95420\"\n}\n",
        );
        assert!(tema.is_empty(), "{tema:?}");
    }

    /// Diálogo com dois botões coloridos avisa (sem correção óbvia).
    #[test]
    fn dialogo_duas_cores() {
        let avisos = avisos_de(
            "import Lomiri.Components 1.3\n\nDialog {\n    id: confirma\n    Button {\n        color: theme.palette.normal.positive\n    }\n    Button {\n        color: theme.palette.normal.negative\n    }\n}\n",
        );
        assert_eq!(avisos.len(), 1);
        assert_eq!(avisos[0].regra, "dialogo-cores");
        assert_eq!(avisos[0].correcao, None);
    }
}
