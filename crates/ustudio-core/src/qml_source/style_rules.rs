//! Verificador de padrões (T40): avisos sobre o documento, sem bloquear.
//!
//! Cada regra tem seus dados em `rules/<id>.toml` (um arquivo por regra,
//! como prevê o mapa de módulos); o motor que casa e sugere fica aqui.
//! Regras de [`padroes-ut.md` §10](../../../../doc/padroes-ut.md).
//! Corrigir aplica um `SetProperty` desfazível; ignorar grava em
//! `.ustudio/designer.json`.

use std::collections::HashMap;
use std::sync::OnceLock;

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

/// Dados das regras, vindos de `rules/<id>.toml` (fonte única de verdade;
/// o `.toml` é embutido em tempo de compilação, sem caminho de runtime).
struct Regras {
    medida_props: Vec<String>,
    medida_contem: Vec<String>,
    fonte_contem: Vec<String>,
    cor_props: Vec<String>,
    papeis: HashMap<String, String>,
    textos: Vec<String>,
    dialogo_tipo: String,
    dialogo_botao: String,
    dialogo_minimo: usize,
}

/// Lê um `rules/<id>.toml` embutido e confere o `id` declarado.
fn ler_regra(id: &str) -> toml::Value {
    let texto = match id {
        "medida-px" => include_str!("../../../../rules/medida-px.toml"),
        "fonte-px" => include_str!("../../../../rules/fonte-px.toml"),
        "cor-fixa" => include_str!("../../../../rules/cor-fixa.toml"),
        "texto-sem-i18n" => include_str!("../../../../rules/texto-sem-i18n.toml"),
        "dialogo-cores" => include_str!("../../../../rules/dialogo-cores.toml"),
        outro => panic!("regra desconhecida: {outro}"),
    };
    let valor: toml::Value =
        toml::from_str(texto).unwrap_or_else(|e| panic!("rules/{id}.toml inválido: {e}"));
    let declarado = valor
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| panic!("rules/{id}.toml sem `id`"));
    assert_eq!(declarado, id, "rules/{id}.toml com `id` errado");
    valor
}

/// Lista de strings de uma chave (`rules/<id>.toml`).
fn lista(valor: &toml::Value, id: &str, chave: &str) -> Vec<String> {
    valor
        .get(chave)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .map(|i| {
                    i.as_str()
                        .unwrap_or_else(|| panic!("rules/{id}.toml: [{chave}] só aceita texto"))
                        .to_string()
                })
                .collect()
        })
        .unwrap_or_else(|| panic!("rules/{id}.toml: falta [{chave}]"))
}

/// Texto de uma chave (`rules/<id>.toml`).
fn texto(valor: &toml::Value, id: &str, chave: &str) -> String {
    valor
        .get(chave)
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| panic!("rules/{id}.toml: falta `{chave}`"))
        .to_string()
}

fn carregar_regras() -> Regras {
    let medida = ler_regra("medida-px");
    let fonte = ler_regra("fonte-px");
    let cor = ler_regra("cor-fixa");
    let texto_regra = ler_regra("texto-sem-i18n");
    let dialogo = ler_regra("dialogo-cores");
    let papeis = cor
        .get("papeis")
        .and_then(|v| v.as_table())
        .unwrap_or_else(|| panic!("rules/cor-fixa.toml: falta [papeis]"))
        .iter()
        .map(|(hex, papel)| {
            (
                hex.clone(),
                papel
                    .as_str()
                    .unwrap_or_else(|| panic!("rules/cor-fixa.toml: papel de {hex} não é texto"))
                    .to_string(),
            )
        })
        .collect();
    Regras {
        medida_props: lista(&medida, "medida-px", "propriedades"),
        medida_contem: lista(&medida, "medida-px", "contem"),
        fonte_contem: lista(&fonte, "fonte-px", "contem"),
        cor_props: lista(&cor, "cor-fixa", "propriedades"),
        papeis,
        textos: lista(&texto_regra, "texto-sem-i18n", "propriedades"),
        dialogo_tipo: texto(&dialogo, "dialogo-cores", "tipo"),
        dialogo_botao: texto(&dialogo, "dialogo-cores", "botao"),
        dialogo_minimo: dialogo
            .get("minimo")
            .and_then(|v| v.as_integer())
            .unwrap_or_else(|| panic!("rules/dialogo-cores.toml: falta `minimo`"))
            as usize,
    }
}

/// Regras (carregadas uma vez, dos `.toml` embutidos).
fn regras() -> &'static Regras {
    static REGRAS: OnceLock<Regras> = OnceLock::new();
    REGRAS.get_or_init(carregar_regras)
}

/// Verifica o documento e devolve os avisos em pré-ordem.
#[must_use]
pub fn verificar(doc: &QmlDocument) -> Vec<Aviso> {
    verificar_com_destaques(doc, &[])
}

/// Como [`verificar`], mas pula `cor-fixa` nos slots com registro de detach
/// (override explícito, não hex acidental); o resto é igual.
#[must_use]
pub fn verificar_com_destaques(
    doc: &QmlDocument,
    destaques: &[crate::destacar::Registro],
) -> Vec<Aviso> {
    let arquivo = doc
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let mut avisos = Vec::new();
    for (n, objeto) in doc.objects.iter().enumerate() {
        for prop in &objeto.props {
            if let Some(aviso) = regra_medida(doc, n, prop) {
                avisos.push(aviso);
            }
            if let Some(aviso) = regra_fonte(doc, n, prop) {
                avisos.push(aviso);
            }
            let chave = crate::destacar::chave_para(arquivo, n);
            let destacado = destaques
                .iter()
                .any(|r| crate::destacar::confere(r, arquivo, &chave, &prop.name));
            if !destacado {
                if let Some(aviso) = regra_cor(n, prop) {
                    avisos.push(aviso);
                }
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
fn regra_medida(_doc: &QmlDocument, n: usize, prop: &crate::qml_source::Property) -> Option<Aviso> {
    let r = regras();
    let medida = r.medida_props.iter().any(|p| p == &prop.name)
        || r.medida_contem.iter().any(|c| prop.name.contains(c));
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
    if !regras()
        .fonte_contem
        .iter()
        .any(|c| prop.name.contains(c))
    {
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
    if !regras().cor_props.iter().any(|p| p == &prop.name) {
        return None;
    }
    let valor = prop.text.trim().trim_matches('"');
    let hex = valor.strip_prefix('#').unwrap_or("");
    let chave = hex.to_lowercase();
    let papel = regras().papeis.get(chave.as_str())?;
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
    if !regras().textos.iter().any(|p| p == &prop.name) {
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
    if doc.objects[n].type_name != regras().dialogo_tipo {
        return None;
    }
    let coloridos = contar_botoes_coloridos(doc, n);
    if coloridos < regras().dialogo_minimo {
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
        if objeto.type_name == regras().dialogo_botao
            && objeto.props.iter().any(|p| p.name == "color")
        {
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
