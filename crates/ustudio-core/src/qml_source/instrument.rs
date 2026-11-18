//! Cópia instrumentada para o canvas: cada objeto ganha um
//! `objectName: "us:<arquivo>#<n>"` como primeira declaração do corpo,
//! com `n` = o índice do objeto em pré-ordem ([`QmlDocument::objects`]).
//!
//! Regras (contrato com o canvas):
//!
//! - a chave `us:<arquivo>#<n>` identifica o objeto na página carregada;
//!   a camada de seleção lê o `objectName` do item clicado e resolve o
//!   rótulo `id · Tipo · arquivo:linha` pelo mapa ([`Instrumentado::itens`]);
//! - objetos com tipo em minúscula (`anchors { }`, `font { }`: propriedade
//!   agrupada, não objeto de verdade) são pulados: injetar `objectName`
//!   ali quebraria a página;
//! - objetos que já têm `objectName` são pulados (sem duplicar a
//!   declaração) e ficam fora do mapa;
//! - `Component { }` é pulado (o QML só aceita `id` direto nele —
//!   `Component elements may not contain properties other than id`);
//!   os filhos do `Component` instrumentam normalmente;
//! - a unidade de recuo da linha injetada é `\t` quando o objeto usa tabs,
//!   senão 4 espaços;
//! - a instrumentação vale sobre a CÓPIA de staging; o original nunca é
//!   tocado (a T8 checa isso com hash antes e depois).
//!
//! Limites anotados (critério da T8): delegados de `Repeater` e conteúdo de
//! `Loader`/`Component` instanciam a mesma chave várias vezes (o rótulo
//! mostra o local da declaração, não a instância); itens sobrepostos
//! resolvem pelo primeiro filho que contém o ponto, sem garantia de `z`.

use crate::qml_source::document::{Error, QmlDocument, QmlObject};

/// Um objeto instrumentado: a entrada do mapa chave → rótulo.
#[derive(Debug, PartialEq)]
pub struct ItemInstrumentado {
    /// Chave gravada no `objectName` (`us:LoginPage.qml#4`).
    pub chave: String,
    /// Valor do `id:` (ausente quando o objeto não tem id).
    pub id: Option<String>,
    /// Nome do tipo (`Button`), como escrito no código.
    pub tipo: String,
    /// Nome do arquivo para exibição (`LoginPage.qml`).
    pub arquivo: String,
    /// Linha 1-based do início do objeto no original.
    pub linha: usize,
}

/// Resultado da instrumentação: o texto da cópia e o mapa chave → objeto.
#[derive(Debug, PartialEq)]
pub struct Instrumentado {
    /// Texto com os `objectName` injetados (relê sem erro).
    pub texto: String,
    /// Um item por objeto injetado (pulados ficam fora).
    pub itens: Vec<ItemInstrumentado>,
}

/// Rótulo da camada de seleção: `id · Tipo · arquivo:linha`.
/// Sem id, o nome do tipo ocupa o lugar do id (`Button (sem id)`).
#[must_use]
pub fn rotulo(item: &ItemInstrumentado) -> String {
    let quem = match &item.id {
        Some(id) => id.clone(),
        None => format!("{} (sem id)", item.tipo),
    };
    format!("{} · {} · {}:{}", quem, item.tipo, item.arquivo, item.linha)
}

/// Diz se o objeto ganha `objectName` (e entra no mapa): tipo com
/// maiúscula (não é propriedade agrupada como `anchors`), não é
/// `Component` (o QML só aceita `id` nele) nem `StyleHints`/`ThemeSettings`
/// (estilo e tema do pai: configuração, não peça) e
/// ainda não tem `objectName`.
///
/// O canvas usa a mesma regra para contar irmãos (QML enxerga só os
/// marcados; o índice marcado vira índice real aqui no `stage` da T10).
#[must_use]
pub fn marcavel(objeto: &QmlObject) -> bool {
    let eh_objeto = objeto
        .type_name
        .chars()
        .next()
        .is_some_and(|c| c.is_uppercase());
    let proibido = matches!(objeto.type_name.as_str(), "Component" | "StyleHints" | "ThemeSettings");
    let ja_tem = objeto.props.iter().any(|p| p.name == "objectName");
    eh_objeto && !proibido && !ja_tem
}

/// A chave de um objeto (`us:Pagina.qml#3`): vai no `objectName` do código instrumentado e é como a
/// seleção, os destaques e o Verificador falam do mesmo objeto.
#[must_use]
pub fn chave_do_objeto(arquivo: &str, indice: usize) -> String {
    format!("us:{arquivo}#{indice}")
}

/// Contêineres que, vazios, têm tamanho 0 × 0 e não dão onde soltar.
const CONTEINERES: &[&str] = &["Column", "Row", "Grid", "Flow", "ColumnLayout", "RowLayout", "GridLayout"];

/// Como [`instrumentar`]; com `dica`, o contêiner vazio sem tamanho próprio
/// ganha na cópia uma caixa com o texto (`solte aqui`), para o canvas mostrar
/// onde soltar. A caixa não tem a marca `us:` (a seleção a ignora e cai no
/// contêiner) e nunca chega ao arquivo do projeto.
///
/// # Erros
///
/// Os mesmos de [`instrumentar`].
pub fn instrumentar_com_dica(
    doc: &QmlDocument,
    arquivo: &str,
    dica: Option<&str>,
) -> Result<Instrumentado, Error> {
    let mut insercoes: Vec<(usize, String)> = Vec::new();
    let mut itens = Vec::new();
    for (n, objeto) in doc.objects.iter().enumerate() {
        if !marcavel(objeto) {
            continue;
        }
        let apos_tipo = doc
            .text
            .get(objeto.span.start..)
            .ok_or(Error::TrechoInvalido)?;
        let abre = abertura_corpo(apos_tipo)
            .map(|i| objeto.span.start + i + 1)
            .ok_or(Error::TrechoInvalido)?;
        let unidade = super::parse::unidade_recuo(&objeto.indent);
        let chave = chave_do_objeto(arquivo, n);
        let mut pedaco = format!(
            "\n{}{unidade}objectName: \"{chave}\";",
            objeto.indent
        );
        let tem_tamanho = objeto.props.iter().any(|p| matches!(p.name.as_str(), "width" | "height" | "anchors.fill"));
        if let Some(dica) = dica.filter(|_| {
            objeto.children.is_empty() && !tem_tamanho && CONTEINERES.contains(&objeto.type_name.as_str())
        }) {
            // Em Layout o tamanho vem do `Layout.preferred*`; nos outros, de width/height.
            let tamanho = if objeto.type_name.ends_with("Layout") {
                "Layout.preferredWidth: 96; Layout.preferredHeight: 48;"
            } else {
                "width: 96; height: 48;"
            };
            pedaco.push_str(&format!(
                "\n{}{unidade}Rectangle {{ objectName: \"us-vazio\"; {tamanho} color: \"#142f9e8f\"; border.width: 1; border.color: \"#2f9e8f\"; \
                 Text {{ anchors.centerIn: parent; text: {dica:?}; color: \"#2f9e8f\"; font.pixelSize: 12 }} }}",
                objeto.indent
            ));
        }
        insercoes.push((abre, pedaco));
        itens.push(ItemInstrumentado {
            chave,
            id: objeto.id.clone(),
            tipo: objeto.type_name.clone(),
            arquivo: arquivo.to_string(),
            linha: doc.linha(objeto.span.start),
        });
    }
    // Da última para a primeira: os deslocamentos são do texto original.
    insercoes.sort_by_key(|(pos, _)| std::cmp::Reverse(*pos));
    let mut texto = doc.text.clone();
    for (pos, pedaco) in &insercoes {
        texto.insert_str(*pos, pedaco);
    }
    Ok(Instrumentado { texto, itens })
}

/// Deslocamento do `{` que abre o corpo, pulando comentários e strings
/// (um `{` dentro de `/* { */` não abre nada).
fn abertura_corpo(apos_tipo: &str) -> Option<usize> {
    let bytes = apos_tipo.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => return Some(i),
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i += 2;
            }
            b'"' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qml_source::parse;
    use std::path::PathBuf;

    /// Lê um caso golden `tests/fixtures/instrument/<caso>/`.
    fn caso(caso: &str) -> (PathBuf, String, String) {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/instrument")
            .join(caso);
        let ler = |nome: &str| {
            std::fs::read_to_string(base.join(nome))
                .unwrap_or_else(|_| panic!("{caso}/{nome} legível"))
        };
        (base.join("antes.qml"), ler("antes.qml"), ler("depois.qml"))
    }

    /// Roda um caso golden: confere byte a byte, relê o resultado e confere
    /// que cada chave do mapa está gravada no texto.
    fn golden(caso_nome: &str, arquivo: &str, itens_esperados: usize) -> Instrumentado {
        let (caminho, antes, depois_esperado) = caso(caso_nome);
        let doc = parse(&caminho, &antes).expect("antes.qml parseia");
        let inst = instrumentar_com_dica(&doc, arquivo, None).expect("instrumenta");
        assert_eq!(
            inst.texto, depois_esperado,
            "{caso_nome}: depois byte a byte"
        );
        parse(&caminho, &inst.texto).expect("resultado relê sem erro");
        assert_eq!(
            inst.itens.len(),
            itens_esperados,
            "{caso_nome}: mapa completo"
        );
        for item in &inst.itens {
            assert!(
                inst.texto
                    .contains(&format!("objectName: \"{}\"", item.chave)),
                "{caso_nome}: chave {} gravada",
                item.chave
            );
        }
        inst
    }

    /// Página aninhada: um `objectName` por objeto, chaves em pré-ordem.
    #[test]
    fn simples() {
        let inst = golden("simples", "simples.qml", 5);
        let chaves: Vec<&str> = inst.itens.iter().map(|i| i.chave.as_str()).collect();
        assert_eq!(
            chaves,
            [
                "us:simples.qml#0",
                "us:simples.qml#1",
                "us:simples.qml#2",
                "us:simples.qml#3",
                "us:simples.qml#4",
            ]
        );
        let botao = &inst.itens[4];
        assert_eq!(botao.id.as_deref(), Some("enterButton"));
        assert_eq!(botao.tipo, "Button");
        assert_eq!(botao.linha, 20);
        assert_eq!(rotulo(botao), "enterButton · Button · simples.qml:20");
        assert_eq!(rotulo(&inst.itens[0]), "loginPage · Page · simples.qml:4");
    }

    /// Agrupado (`anchors`) e `objectName` pré-existente ficam fora do mapa.
    #[test]
    fn agrupado() {
        let inst = golden("agrupado", "agrupado.qml", 1);
        let botao = &inst.itens[0];
        assert_eq!(botao.chave, "us:agrupado.qml#2");
        assert_eq!(botao.id, None);
        assert_eq!(rotulo(botao), "Button (sem id) · Button · agrupado.qml:12");
        assert!(
            !inst.texto.contains("us:agrupado.qml#0"),
            "objectName pré-existente não duplica"
        );
        assert!(
            !inst.texto.contains("us:agrupado.qml#1"),
            "anchors agrupado não é instrumentado"
        );
    }

    /// Contêiner de uma linha quebra depois do `{`; `{` em comentário é pulado.
    #[test]
    fn uma_linha() {
        let inst = golden("uma-linha", "uma-linha.qml", 4);
        assert_eq!(inst.itens[1].tipo, "Rectangle");
        assert_eq!(inst.itens[1].linha, 5);
        assert_eq!(rotulo(&inst.itens[0]), "raiz · QtObject · uma-linha.qml:3");
        assert_eq!(
            rotulo(&inst.itens[2]),
            "Timer (sem id) · Timer · uma-linha.qml:6"
        );
        assert_eq!(
            rotulo(&inst.itens[3]),
            "Label (sem id) · Label · uma-linha.qml:7"
        );
    }

    /// Arquivo com tabs: a linha injetada usa tab.
    #[test]
    fn tab() {
        let inst = golden("tab", "tab.qml", 2);
        assert_eq!(
            rotulo(&inst.itens[1]),
            "Button (sem id) · Button · tab.qml:6"
        );
    }

    /// `Component` não recebe `objectName` (o QML proíbe); o filho sim.
    #[test]
    fn componente() {
        let inst = golden("componente", "componente.qml", 2);
        assert_eq!(inst.itens[0].chave, "us:componente.qml#0");
        assert_eq!(inst.itens[1].chave, "us:componente.qml#2");
        assert_eq!(
            rotulo(&inst.itens[1]),
            "caixa · Rectangle · componente.qml:7"
        );
        assert!(
            !inst.texto.contains("us:componente.qml#1"),
            "Component não é instrumentado"
        );
    }

    /// Contêiner vazio e sem tamanho ganha a caixa "solte aqui" na cópia (sem a
    /// marca `us:`); com filho ou com tamanho próprio, nada muda; o texto
    /// relê sem erro; sem dica, a cópia é a de sempre.
    #[test]
    fn conteiner_vazio_ganha_caixa_de_soltar() {
        let fonte = "import QtQuick 2.12\nimport QtQuick.Layouts 1.15\nItem {\n    Column {\n        id: vazia\n    }\n    Row {\n        width: 50\n    }\n    ColumnLayout {\n        id: flex\n    }\n    Column {\n        Item {}\n    }\n}\n";
        let doc = parse(std::path::Path::new("a.qml"), fonte).expect("parseia");
        let com = instrumentar_com_dica(&doc, "a.qml", Some("solte aqui")).expect("instrumenta");
        assert_eq!(com.texto.matches("us-vazio").count(), 2, "só a Column vazia e o ColumnLayout:\n{}", com.texto);
        assert!(com.texto.contains("width: 96; height: 48;"), "{}", com.texto);
        assert!(com.texto.contains("Layout.preferredWidth: 96"), "{}", com.texto);
        assert!(com.texto.contains("text: \"solte aqui\""), "{}", com.texto);
        assert_eq!(com.itens.len(), 6, "a caixa não entra no mapa");
        parse(std::path::Path::new("a.qml"), &com.texto).expect("a cópia relê sem erro");
        let sem = instrumentar_com_dica(&doc, "a.qml", None).expect("instrumenta");
        assert!(!sem.texto.contains("us-vazio"), "sem dica, nada de caixa");
    }
}
