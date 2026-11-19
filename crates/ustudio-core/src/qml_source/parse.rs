//! Leitura de um `.qml` para [`QmlDocument`]: imports, objetos em pré-ordem
//! com tipo, `id`, propriedades classificadas, handlers, filhos e trechos.
//!
//! Mapeamento da gramática `tree-sitter-qmljs` (sondado em `poc/`):
//!
//! - `program` tem campo `root` (o objeto raiz) e filhos `ui_import`;
//! - objeto é `ui_object_definition` (campos `type_name`, `initializer`);
//! - `id: x`, `cor: …`, `onClicked: …` e `header: PageHeader { … }` são
//!   `ui_binding` (campos `name`, `value`); objeto como valor vira filho;
//! - valor simples vem embrulhado em `expression_statement`, às vezes com o
//!   comentário do fim da linha junto — por isso vale o primeiro filho
//!   nomeado, nunca o embrulho;
//! - handler em bloco (`onClicked: { … }`) tem valor `statement_block`;
//! - handler função (`function onFoo() { … }`, Qt 5.15+) é
//!   `function_declaration` (campos `name`, `body`).
//!
//! Limites: declarações `signal`,
//! `required`, `property` sem valor e componentes `inline` são ignorados;
//! referências ao tema do projeto (`Theme.cor`) contam como expressão.

use std::ops::Range;
use std::path::Path;
use tree_sitter::{Node, Parser};

use crate::qml_source::document::{
    linha_coluna, Declaracao, Error, Handler, Import, ObjectId, Property, QmlDocument, QmlObject,
    ValueKind,
};

/// Lê um `.qml` para o [`QmlDocument`].
///
/// # Erros
///
/// Devolve [`Error::Sintaxe`] com linha e coluna do primeiro problema quando
/// o arquivo não parseia, sem pânico.
pub fn parse(path: &Path, text: &str) -> Result<QmlDocument, Error> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_qmljs::LANGUAGE.into())
        .map_err(|_| Error::GramaticaIndisponivel)?;
    let tree = parser
        .parse(text, None)
        .ok_or(Error::GramaticaIndisponivel)?;
    let raiz = tree.root_node();
    if raiz.has_error() {
        let no = primeiro_problema(raiz).ok_or(Error::TrechoInvalido)?;
        let (line, column) = linha_coluna(text, no.start_byte());
        return Err(Error::Sintaxe { line, column });
    }

    let mut doc = QmlDocument {
        path: path.to_path_buf(),
        text: text.to_string(),
        imports: Vec::new(),
        root: 0,
        objects: Vec::new(),
        declaracoes: Vec::new(),
    };
    let mut cursor = raiz.walk();
    for filho in raiz.children(&mut cursor) {
        if filho.kind() == "ui_import" {
            doc.imports.push(ler_import(filho, text)?);
        }
    }
    let no_raiz = raiz
        .child_by_field_name("root")
        .filter(|no| no.kind() == "ui_object_definition")
        .ok_or(Error::SemRaiz)?;
    doc.root = construir(&mut doc, no_raiz, text)?;
    Ok(doc)
}

/// Primeiro nó com erro (`ERROR`) ou ausente (`MISSING`) em pré-ordem.
fn primeiro_problema(no: Node) -> Option<Node> {
    if no.is_error() || no.is_missing() {
        return Some(no);
    }
    let mut cursor = no.walk();
    for filho in no.children(&mut cursor) {
        if let Some(achado) = primeiro_problema(filho) {
            return Some(achado);
        }
    }
    None
}

fn fatiar(text: &str, trecho: Range<usize>) -> Result<&str, Error> {
    text.get(trecho).ok_or(Error::TrechoInvalido)
}

fn campo<'a>(no: Node, campo: &str, text: &'a str) -> Result<&'a str, Error> {
    let filho = no.child_by_field_name(campo).ok_or(Error::TrechoInvalido)?;
    fatiar(text, filho.byte_range())
}

/// Recuo da linha onde o objeto começa (espaços/tabs do início da linha).
pub(super) fn indentacao(text: &str, inicio: usize) -> String {
    let ate = text.floor_char_boundary(inicio.min(text.len()));
    let inicio_linha = text[..ate].rfind('\n').map_or(0, |pos| pos + 1);
    text[inicio_linha..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

/// Um nível de recuo: tab se o recuo usa tab, senão 4 espaços.
pub(super) fn unidade_recuo(recuo: &str) -> &'static str {
    if recuo.contains('\t') {
        "\t"
    } else {
        "    "
    }
}

fn ler_import(no: Node, text: &str) -> Result<Import, Error> {
    let fonte_no = no
        .child_by_field_name("source")
        .ok_or(Error::TrechoInvalido)?;
    let fonte = match fonte_no.kind() {
        // "StayAwake.js": tira as aspas.
        "string" => fatiar(text, fonte_no.byte_range())?
            .trim_matches('"')
            .to_string(),
        _ => fatiar(text, fonte_no.byte_range())?.to_string(),
    };
    let versao = no
        .child_by_field_name("version")
        .map(|v| fatiar(text, v.byte_range()).map(str::to_string))
        .transpose()?;
    let apelido = no
        .child_by_field_name("alias")
        .map(|a| fatiar(text, a.byte_range()).map(str::to_string))
        .transpose()?;
    Ok(Import {
        source: fonte,
        version: versao,
        alias: apelido,
    })
}

/// Registra um `ui_object_definition` (e os membros) e devolve o id.
fn construir(doc: &mut QmlDocument, no: Node, text: &str) -> Result<ObjectId, Error> {
    let id = doc.objects.len();
    doc.objects.push(QmlObject {
        type_name: campo(no, "type_name", text)?.to_string(),
        id: None,
        id_span: None,
        span: no.byte_range(),
        member_span: no.byte_range(),
        props: Vec::new(),
        handlers: Vec::new(),
        children: Vec::new(),
        indent: indentacao(text, no.start_byte()),
    });
    let inic = no
        .child_by_field_name("initializer")
        .ok_or(Error::TrechoInvalido)?;
    let mut cursor = inic.walk();
    for membro in inic.named_children(&mut cursor) {
        match membro.kind() {
            "ui_binding" => ler_binding(doc, id, membro, text)?,
            "ui_object_definition" => {
                let filho = construir(doc, membro, text)?;
                doc.objeto_mut(id).children.push(filho);
            }
            // `property tipo nome: valor` entra quando tem valor.
            "ui_property" => ler_declaracao(doc, id, membro, text)?,
            // `function onFoo() { … }` (Qt 5.15+) vira handler.
            "function_declaration" => ler_funcao(doc, id, membro, text)?,
            // Comentários, `signal`, `required`, funções comuns e
            // `inline component`: fora da T2, ignorados sem pânico.
            _ => {}
        }
    }
    Ok(id)
}

/// `function onFoo() { … }`: handler função; função comum é ignorada.
fn ler_funcao(doc: &mut QmlDocument, dono: ObjectId, no: Node, text: &str) -> Result<(), Error> {
    let nome = campo(no, "name", text)?.to_string();
    if !eh_manipulador(&nome) {
        return Ok(());
    }
    let corpo = no
        .child_by_field_name("body")
        .filter(|no| no.kind() == "statement_block")
        .ok_or(Error::TrechoInvalido)?;
    let trecho = corpo.byte_range();
    doc.objeto_mut(dono).handlers.push(Handler {
        signal: nome,
        code: fatiar(text, trecho.clone())?.to_string(),
        span: trecho,
    });
    Ok(())
}

/// `ui_property` (`property tipo nome: valor`): vira propriedade só com
/// valor; na raiz, toda declaração (com ou sem valor) entra em
/// `declaracoes` (`property string titulo` sem padrão é o caso comum).
fn ler_declaracao(
    doc: &mut QmlDocument,
    dono: ObjectId,
    no: Node,
    text: &str,
) -> Result<(), Error> {
    let nome_no = no
        .child_by_field_name("name")
        .ok_or(Error::TrechoInvalido)?;
    let nome_trecho = nome_no.byte_range();
    let nome = fatiar(text, nome_trecho.clone())?.to_string();
    let valor_no = no.child_by_field_name("value");
    if dono == doc.root {
        let tipo = no
            .child_by_field_name("type")
            .and_then(|t| text.get(t.byte_range()))
            .unwrap_or("")
            .to_string();
        let padrao = match valor_no {
            Some(v) => fatiar(text, normalizar(v).byte_range())?.to_string(),
            None => String::new(),
        };
        doc.declaracoes.push(Declaracao {
            tipo,
            nome: nome.clone(),
            padrao,
        });
    }
    let Some(valor_no) = valor_no else {
        return Ok(());
    };
    let valor = normalizar(valor_no);
    let trecho = valor.byte_range();
    let padrao = fatiar(text, trecho.clone())?.to_string();
    doc.objeto_mut(dono).props.push(Property {
        name: nome,
        // Referência de linha: a declaração inteira (`property …`).
        name_span: no.byte_range(),
        kind: classificar(valor, text),
        text: padrao,
        span: trecho,
    });
    Ok(())
}

/// `ui_binding` (`nome: valor`): `id`, objeto-filho, handler ou propriedade.
fn ler_binding(doc: &mut QmlDocument, dono: ObjectId, no: Node, text: &str) -> Result<(), Error> {
    let nome_no = no
        .child_by_field_name("name")
        .ok_or(Error::TrechoInvalido)?;
    let nome_trecho = nome_no.byte_range();
    let nome = fatiar(text, nome_trecho.clone())?.to_string();
    let valor_no = no
        .child_by_field_name("value")
        .ok_or(Error::TrechoInvalido)?;
    let valor = normalizar(valor_no);

    // Objeto como valor (`header: PageHeader { … }`, `delegate: …`) vira filho.
    if valor.kind() == "ui_object_definition" {
        let filho = construir(doc, valor, text)?;
        // O membro é o binding inteiro (`header: …`), para apagar.
        doc.objeto_mut(filho).member_span = no.byte_range();
        doc.objeto_mut(dono).children.push(filho);
        return Ok(());
    }
    // `id: nome` vira a identidade do objeto (só vale identificador).
    if nome == "id" && valor.kind() == "identifier" {
        let trecho = valor.byte_range();
        doc.objeto_mut(dono).id = Some(fatiar(text, trecho)?.to_string());
        doc.objeto_mut(dono).id_span = Some(no.byte_range());
        return Ok(());
    }
    // `onClicked: …` vira handler.
    if eh_manipulador(&nome) {
        let trecho = valor.byte_range();
        doc.objeto_mut(dono).handlers.push(Handler {
            signal: nome,
            code: fatiar(text, trecho.clone())?.to_string(),
            span: trecho,
        });
        return Ok(());
    }
    let trecho = valor.byte_range();
    doc.objeto_mut(dono).props.push(Property {
        name: nome,
        name_span: nome_trecho,
        kind: classificar(valor, text),
        text: fatiar(text, trecho.clone())?.to_string(),
        span: trecho,
    });
    Ok(())
}

/// Tira o embrulho `expression_statement` (que às vezes carrega o comentário
/// do fim da linha junto); vale o primeiro filho nomeado.
fn normalizar(valor: Node) -> Node {
    if valor.kind() == "expression_statement" {
        if let Some(expr) = valor.named_child(0) {
            return expr;
        }
    }
    valor
}

/// `onClicked`, `onTextChanged`, … (`on` + maiúscula; `once` não vale).
fn eh_manipulador(nome: &str) -> bool {
    nome.len() > 2
        && nome.starts_with("on")
        && nome[2..].chars().next().is_some_and(|c| c.is_uppercase())
}

/// Classifica o valor para o painel do Designer.
fn classificar(expr: Node, text: &str) -> ValueKind {
    match expr.kind() {
        "string" | "number" | "true" | "false" | "null" => ValueKind::Literal,
        "call_expression" => {
            let funcao = expr
                .child_by_field_name("function")
                .filter(|no| no.kind() == "member_expression");
            if let Some(membro) = funcao {
                let objeto = membro
                    .child_by_field_name("object")
                    .and_then(|no| text.get(no.byte_range()));
                let prop = membro
                    .child_by_field_name("property")
                    .and_then(|no| text.get(no.byte_range()));
                if objeto == Some("units") && matches!(prop, Some("gu" | "dp")) {
                    return ValueKind::Gu;
                }
            }
            ValueKind::Expression
        }
        "member_expression" => {
            if matches!(base(expr, text), "theme" | "LomiriColors") {
                ValueKind::PaletteRole
            } else {
                ValueKind::Expression
            }
        }
        _ => ValueKind::Expression,
    }
}

/// Identificador mais à esquerda de uma cadeia `a.b.c`.
fn base<'a>(mut expr: Node<'a>, text: &'a str) -> &'a str {
    loop {
        match expr.child_by_field_name("object") {
            Some(obj) if obj.kind() == "member_expression" => expr = obj,
            Some(obj) => return text.get(obj.byte_range()).unwrap_or(""),
            None => return "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qml_source::document::ValueKind;
    use std::path::PathBuf;

    /// Lê um fixture de `tests/fixtures/parse/` (caminho relativo a este arquivo).
    fn fixture(nome: &str) -> (PathBuf, String) {
        let caminho = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/parse")
            .join(nome);
        let texto = std::fs::read_to_string(&caminho)
            .unwrap_or_else(|_| panic!("fixture legível: {}", caminho.display()));
        (caminho, texto)
    }

    /// A gramática QML carrega no parser (âncora da T1, agora no seu módulo).
    #[test]
    fn gramatica_carrega() {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_qmljs::LANGUAGE.into())
            .expect("a gramática tree-sitter-qmljs carrega no parser");
    }

    /// Estrutura da página simples: imports, pré-ordem, ids, filhos e linhas.
    #[test]
    fn simples_estrutura() {
        let (caminho, texto) = fixture("simples.qml");
        let doc = parse(&caminho, &texto).expect("página simples parseia");
        assert_eq!(doc.imports.len(), 2);
        assert_eq!(doc.imports[0].source, "QtQuick");
        assert_eq!(doc.imports[0].version.as_deref(), Some("2.15"));
        assert_eq!(doc.imports[1].source, "Lomiri.Components");
        assert_eq!(doc.imports[1].version.as_deref(), Some("1.3"));

        let tipos: Vec<&str> = doc.objects.iter().map(|o| o.type_name.as_str()).collect();
        assert_eq!(
            tipos,
            ["Page", "PageHeader", "Column", "TextField", "Button"]
        );
        assert_eq!(doc.objeto(doc.root).id.as_deref(), Some("loginPage"));
        // Filhos na ordem do código: Page tem header e Column; Column tem os campos.
        assert_eq!(doc.objeto(doc.root).children, [1, 2]);
        assert_eq!(doc.objeto(2).children, [3, 4]);
        assert_eq!(doc.por_id("enterButton"), Some(4));
        assert_eq!(doc.por_id("inexistente"), None);
        // Linhas 1-based do início de cada objeto.
        let linhas: Vec<usize> = doc
            .objects
            .iter()
            .map(|o| doc.linha(o.span.start))
            .collect();
        assert_eq!(linhas, [4, 7, 11, 14, 19]);
    }

    /// Classificação dos valores da página simples.
    #[test]
    fn simples_valores() {
        let (caminho, texto) = fixture("simples.qml");
        let doc = parse(&caminho, &texto).expect("página simples parseia");
        let botao = doc.objeto(doc.por_id("enterButton").expect("enterButton existe"));
        let prop = |nome: &str| {
            botao
                .props
                .iter()
                .find(|p| p.name == nome)
                .unwrap_or_else(|| panic!("propriedade {nome} existe"))
        };
        assert_eq!(prop("text").kind, ValueKind::Expression);
        assert_eq!(prop("color").kind, ValueKind::PaletteRole);
        assert_eq!(prop("color").text, "theme.palette.normal.positive");
        assert_eq!(prop("enabled").kind, ValueKind::Literal);
        assert_eq!(prop("enabled").text, "true");
        let coluna = doc.objeto(2);
        let espacamento = coluna
            .props
            .iter()
            .find(|p| p.name == "spacing")
            .expect("spacing existe");
        assert_eq!(espacamento.kind, ValueKind::Gu);
        assert_eq!(espacamento.text, "units.gu(2)");
        // Handler de expressão: código é a chamada, sem embrulho.
        assert_eq!(botao.handlers.len(), 1);
        assert_eq!(botao.handlers[0].signal, "onClicked");
        assert!(
            botao.handlers[0].code.starts_with("pageStack.push("),
            "código: {}",
            botao.handlers[0].code
        );
    }

    /// Invariante da T2: todo trecho guardado fatia o texto original exato.
    #[test]
    fn trechos_fatiam_o_original() {
        for nome in [
            "simples.qml",
            "comentarios.qml",
            "listview.qml",
            "propriedade-objeto.qml",
        ] {
            let (caminho, texto) = fixture(nome);
            let doc = parse(&caminho, &texto).expect("fixture parseia");
            for objeto in &doc.objects {
                assert!(
                    texto.get(objeto.span.clone()).is_some(),
                    "{nome} trecho do objeto dentro do texto"
                );
                for prop in &objeto.props {
                    assert_eq!(&texto[prop.span.clone()], prop.text, "{nome} {}", prop.name);
                }
                for handler in &objeto.handlers {
                    assert_eq!(&texto[handler.span.clone()], handler.code);
                }
            }
        }
    }

    /// Comentários não quebram nada; o valor ignora o comentário do fim da linha.
    #[test]
    fn comentarios() {
        let (caminho, texto) = fixture("comentarios.qml");
        let doc = parse(&caminho, &texto).expect("fixture com comentários parseia");
        let botao = doc.objeto(doc.por_id("enterButton").expect("enterButton existe"));
        let cor = botao
            .props
            .iter()
            .find(|p| p.name == "color")
            .expect("color existe");
        assert_eq!(cor.kind, ValueKind::Literal);
        assert_eq!(cor.text, "\"#E95420\"");
        // Handler em bloco: código é o bloco `{ … }` inteiro.
        assert_eq!(botao.handlers.len(), 1);
        assert!(botao.handlers[0].code.starts_with('{'));
        assert!(botao.handlers[0].code.contains("pageStack.push("));
    }

    /// ListView: delegate vira filho, model é expressão, nomes com ponto valem.
    #[test]
    fn listview() {
        let (caminho, texto) = fixture("listview.qml");
        let doc = parse(&caminho, &texto).expect("listview parseia");
        let lista = doc.objeto(doc.por_id("lista").expect("lista existe"));
        assert_eq!(lista.type_name, "ListView");
        assert_eq!(lista.children.len(), 1);
        let delegado = doc.objeto(lista.children[0]);
        assert_eq!(delegado.type_name, "ListItem");
        assert_eq!(delegado.children.len(), 1);
        assert_eq!(doc.objeto(delegado.children[0]).type_name, "ListItemLayout");
        let modelo = lista
            .props
            .iter()
            .find(|p| p.name == "model")
            .expect("model existe");
        assert_eq!(modelo.kind, ValueKind::Expression);
        let ancora = lista
            .props
            .iter()
            .find(|p| p.name == "anchors.fill")
            .expect("anchors.fill existe");
        assert_eq!(ancora.kind, ValueKind::Expression);
        assert_eq!(ancora.text, "parent");
    }

    /// `header: PageHeader { … }` aninhado vira filho, com id e unicode intactos.
    #[test]
    fn propriedade_objeto() {
        let (caminho, texto) = fixture("propriedade-objeto.qml");
        let doc = parse(&caminho, &texto).expect("fixture parseia");
        let pagina = doc.objeto(doc.root);
        assert_eq!(pagina.children.len(), 1);
        let cabecalho = doc.objeto(pagina.children[0]);
        assert_eq!(cabecalho.type_name, "PageHeader");
        assert_eq!(cabecalho.id.as_deref(), Some("cabecalho"));
        let titulo = cabecalho
            .props
            .iter()
            .find(|p| p.name == "title")
            .expect("title existe");
        assert_eq!(titulo.text, "i18n.tr(\"Início\")");
    }

    /// Arquivo inválido devolve linha e coluna, sem pânico.
    #[test]
    fn invalido() {
        let (caminho, texto) = fixture("invalido.qml");
        let erro = parse(&caminho, &texto).expect_err("fixture inválida falha");
        // Última linha do arquivo (os dois `}` que faltam), fim do conteúdo.
        assert_eq!(
            erro,
            Error::Sintaxe {
                line: 8,
                column: 38
            }
        );
    }

    /// Handler função (`function onFoo()`, Qt 5.15+) também é handler.
    #[test]
    fn handler_funcao() {
        let texto = "import QtQuick 2.15\n\nItem {\n    id: raiz\n    Connections {\n        target: bridge\n        function onMedido(valor) {\n            console.log(valor)\n        }\n    }\n}\n";
        let doc = parse(Path::new("conexoes.qml"), texto).expect("connections parseia");
        let raiz = doc.objeto(doc.por_id("raiz").expect("raiz existe"));
        // A função está dentro do objeto Connections, filho da raiz.
        assert_eq!(raiz.children.len(), 1);
        let alvo = doc.objeto(raiz.children[0]);
        assert_eq!(alvo.type_name, "Connections");
        assert_eq!(alvo.handlers.len(), 1);
        assert_eq!(alvo.handlers[0].signal, "onMedido");
        assert!(alvo.handlers[0].code.contains("console.log(valor)"));
    }

    /// Declarações da raiz (`property tipo nome: valor`): tipo, nome e
    /// padrão entram em `declaracoes`; as de dentro dos filhos, não; sem
    /// valor também entra (padrão vazio).
    #[test]
    fn componente_declaracoes_raiz() {
        let (caminho, texto) = fixture("componente-props.qml");
        let doc = parse(&caminho, &texto).expect("componente parseia");
        let trios: Vec<(&str, &str, &str)> = doc
            .declaracoes
            .iter()
            .map(|d| (d.tipo.as_str(), d.nome.as_str(), d.padrao.as_str()))
            .collect();
        assert_eq!(
            trios,
            [
                ("string", "titulo", "\"Olá\""),
                ("color", "fundo", "\"#336699\""),
                ("bool", "ativo", "true"),
                ("int", "vezes", "2"),
                ("real", "peso", "1.5"),
                ("var", "livre", "1"),
                ("alias", "texto", "etiqueta.text"),
                ("string", "semPadrao", ""),
            ]
        );
    }

    /// Botão Lomiri (`Button { text; onClicked }`) parseia como objeto com handler.
    #[test]
    fn botao_lomiri() {
        let texto = "import QtQuick 2.15\nimport Lomiri.Components 1.3\n\nColumn {\n    Button {\n        id: salvar\n        text: \"Salvar\"\n        color: \"#3a3a3a\"\n        onClicked: codigo.salvar()\n    }\n}\n";
        let doc = parse(Path::new("painel.qml"), texto).expect("button parseia");
        let botao = doc.objeto(doc.por_id("salvar").expect("botão existe"));
        assert_eq!(botao.type_name, "Button");
        let texto_prop = botao.props.iter().find(|p| p.name == "text").expect("texto");
        assert_eq!(texto_prop.text, "\"Salvar\"");
        assert_eq!(botao.handlers.len(), 1);
        assert_eq!(botao.handlers[0].signal, "onClicked");
        assert!(botao.handlers[0].code.contains("codigo.salvar()"));
    }
}
