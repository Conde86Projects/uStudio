//! Variáveis da página (0.3.0, mapa editável): `property bool logado: false`
//! na raiz da página, e as ligações de botões e interruptores a elas.
//!
//! Tudo é QML comum e legível: a variável é uma `property` da raiz e a ligação
//! é uma linha no handler (`logado = !logado`) ou um `checked: logado`. Nada
//! fica fora do arquivo da página, então o Desfazer e o código mostram tudo.

use super::*;

/// "Página" que, nas pontes, quer dizer o `AppVars.qml` (variável do app).
pub(super) const APP: &str = "@app";

/// Tipos de variável que o mapa oferece (os do QML que um botão mexe).
pub(super) const TIPOS: &[&str] = &["bool", "int", "real", "string"];

/// Palavras que não servem de nome de variável (do QML/JavaScript).
const RESERVADAS: &[&str] = &[
    "property", "id", "function", "signal", "import", "parent", "true", "false", "null", "undefined", "var", "let",
    "const", "if", "else", "for", "while", "return", "new", "delete", "this", "default", "readonly", "alias", "on",
    "as", "in", "of", "do", "switch", "case", "break", "continue", "try", "catch", "finally", "throw", "typeof",
    "void", "with", "class", "enum", "export", "super",
];

/// Propriedades que toda raiz (`Page`, `Item`) já tem: declarar uma com o
/// mesmo nome faz o QML recusar a página.
const DA_RAIZ: &[&str] = &[
    "x", "y", "z", "width", "height", "visible", "opacity", "enabled", "state", "states", "transitions", "children",
    "data", "resources", "anchors", "clip", "scale", "rotation", "focus", "activeFocus", "objectName", "title",
    "header", "footer", "flickable", "implicitWidth", "implicitHeight", "baselineOffset", "layer", "transform",
    "smooth", "antialiasing", "containmentMask", "palette", "font", "contentItem", "background", "padding",
    "theme", "text",
];

/// Valor inicial de cada tipo.
fn inicial(tipo: &str) -> &'static str {
    match tipo {
        "bool" => "false",
        "int" => "0",
        "real" => "0.0",
        _ => "\"\"",
    }
}

/// Nome de variável válido: identificador que começa em minúscula ou `_`,
/// só ASCII, e que não é palavra do QML.
pub(super) fn nome_de_variavel_valido(nome: &str) -> bool {
    let mut letras = nome.chars();
    let comeca = letras.next().is_some_and(|c| c.is_ascii_lowercase() || c == '_');
    comeca && nome.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !RESERVADAS.contains(&nome)
}

/// Declara `property <tipo> <nome>: <inicial>` na raiz da página
/// (`Pagina.qml`), num passo do Desfazer.
///
/// # Erros
///
/// Tipo fora de bool/int/real/string, nome que não é identificador (ou é
/// palavra do QML, ou propriedade que a raiz já tem, ou um `id`), ou nome já
/// declarado na página.
pub fn criar_variavel_em(
    estado: &mut EstadoCanvas,
    pagina: &str,
    nome: &str,
    tipo: &str,
) -> Result<(), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::{EditOp, ObjectRef};
    travado(estado)?;
    if !TIPOS.contains(&tipo) {
        return Err(format!("tipo de variável desconhecido (bool|int|real|string): {tipo}"));
    }
    if !nome_de_variavel_valido(nome) {
        return Err(format!("nome de variável inválido (minúscula, letras, números e _): {nome}"));
    }
    if pagina == APP {
        return criar_variavel_do_app(estado, nome, tipo);
    }
    let caminho = arquivo_da_pagina(estado, pagina)?;
    let arquivo = pagina;
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler {arquivo}: {e}"))?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("parse {arquivo}: {e}"))?;
    let raiz = doc.objeto(doc.root);
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
    let em_uso = DA_RAIZ.contains(&nome)
        || cat.propriedade(&raiz.type_name, nome).is_some()
        || raiz.props.iter().any(|p| p.name == nome)
        || doc.declaracoes.iter().any(|d| d.nome == nome)
        || doc.objects.iter().any(|o| o.id.as_deref() == Some(nome));
    if em_uso {
        return Err(format!("{nome} já existe na página (ou é uma propriedade dela): escolha outro nome"));
    }
    if super::appvars::ler_app_vars(estado).iter().any(|(n, _, _)| n == nome) {
        return Err(format!("{nome} já é variável do app: escolha outro nome"));
    }
    let alvo = Alvo { caminho, indice: 0, tipo: raiz.type_name.clone(), id: raiz.id.clone() };
    let op = EditOp::SetProperty {
        obj: ObjectRef::Path(Vec::new()),
        name: format!("property {tipo} {nome}"),
        value: inicial(tipo).to_string(),
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)
}

/// `property <tipo> <nome>: <inicial>` no `AppVars.qml` (criado e registrado se falta), num passo.
fn criar_variavel_do_app(estado: &mut EstadoCanvas, nome: &str, tipo: &str) -> Result<(), String> {
    use ustudio_core::qml_source::{EditOp, ObjectRef};
    super::appvars::colisao_do_app(estado, nome)?;
    super::appvars::garantir_app_vars(estado)?;
    let caminho = super::appvars::caminho_app_vars(estado);
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler AppVars.qml: {e}"))?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("parse AppVars.qml: {e}"))?;
    if doc.declaracoes.iter().any(|d| d.nome == nome) {
        return Err(format!("{nome} já é variável do app: escolha outro nome"));
    }
    let alvo = Alvo { caminho, indice: 0, tipo: "QtObject".to_string(), id: None };
    let op = EditOp::SetProperty { obj: ObjectRef::Path(Vec::new()), name: format!("property {tipo} {nome}"), value: inicial(tipo).to_string() };
    aplicar_e_gravar(estado, &alvo, &doc, &op)
}

/// Código da ação sobre a variável, conferido contra o tipo dela.
fn codigo_da_variavel(variavel: &str, tipo: &str, acao: &str) -> Result<String, String> {
    let numero = matches!(tipo, "int" | "real");
    match (acao, tipo) {
        ("alternar", "bool") => Ok(format!("{variavel} = !{variavel}")),
        ("verdadeiro", "bool") => Ok(format!("{variavel} = true")),
        ("falso", "bool") => Ok(format!("{variavel} = false")),
        ("somar", _) if numero => Ok(format!("{variavel} += 1")),
        ("subtrair", _) if numero => Ok(format!("{variavel} -= 1")),
        ("zerar", _) if numero => Ok(format!("{variavel} = 0")),
        ("limpar", "string") => Ok(format!("{variavel} = \"\"")),
        ("alternar" | "verdadeiro" | "falso", _) => Err(format!("{acao} vale só para variável bool ({variavel} é {tipo})")),
        ("somar" | "subtrair" | "zerar", _) => Err(format!("{acao} vale só para variável int ou real ({variavel} é {tipo})")),
        ("limpar", _) => Err(format!("limpar vale só para variável string ({variavel} é {tipo})")),
        _ => Err(format!("ação desconhecida: {acao}")),
    }
}

/// Liga a peça à variável da página dela:
/// - `alternar`, `verdadeiro`, `falso`, `somar`, `subtrair`, `zerar`, `limpar`
///   acrescentam a linha ao handler do sinal (a que já estiver lá não repete);
/// - `valor` (Interruptor e Caixa de opção, variável bool) amarra o `checked`
///   nos dois sentidos: `checked: v` e `onCheckedChanged: v = checked`.
///
/// # Erros
///
/// Variável que a página da peça não declara, ação que não combina com o tipo,
/// ou `valor` numa peça sem `checked`.
pub fn ligar_variavel_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    variavel: &str,
    acao: &str,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    travado(estado)?;
    if chave.contains('@') {
        return Err("a ação do cabeçalho só navega para páginas".to_string());
    }
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    // `AppVars.logado` é do app (vale em peça de qualquer página); sem prefixo, da página.
    let tipo = match variavel.strip_prefix("AppVars.") {
        Some(n) => super::appvars::ler_app_vars(estado)
            .into_iter()
            .find(|(nome, _, _)| nome == n)
            .map(|(_, t, _)| t)
            .ok_or_else(|| format!("o app não tem a variável {variavel}"))?,
        None => doc
            .declaracoes
            .iter()
            .find(|d| d.nome == variavel)
            .map(|d| d.tipo.clone())
            .ok_or_else(|| format!("a página desta peça não tem a variável {variavel}"))?,
    };
    if acao == "valor" {
        if tipo != "bool" {
            return Err(format!("valor liga o checked a uma variável bool ({variavel} é {tipo})"));
        }
        if !matches!(doc.objeto(obj).type_name.as_str(), "Switch" | "CheckBox") {
            return Err("só Interruptor e Caixa de opção têm checked".to_string());
        }
        let op = EditOp::SetProperty { obj: doc.referencia(obj), name: "checked".to_string(), value: variavel.to_string() };
        aplicar_e_gravar(estado, &alvo, &doc, &op)?;
        return completar_handler(estado, chave, "checkedChanged", format!("{variavel} = checked"));
    }
    let codigo = codigo_da_variavel(variavel, &tipo, acao)?;
    completar_handler(estado, chave, sinal, codigo)
}

/// Tira a declaração `property <tipo> <nome>` da raiz da página. Recusa se a
/// página ainda usa o nome (o código ficaria quebrado): o aviso diz a linha.
pub fn remover_variavel_em(estado: &mut EstadoCanvas, pagina: &str, nome: &str) -> Result<(), String> {
    travado(estado)?;
    let (caminho, arquivo) = if pagina == APP {
        super::appvars::garantir_app_vars(estado)?;
        // Usada por qualquer `.qml` (página, `Main.qml`, condição de seta), não só pelo arquivo dela.
        if let Some(uso) = super::appvars::primeiro_uso(estado, nome) {
            return Err(format!("{nome} ainda é usada em {uso}: tire o uso antes"));
        }
        (super::appvars::caminho_app_vars(estado), "AppVars.qml")
    } else {
        (arquivo_da_pagina(estado, pagina)?, pagina)
    };
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler {arquivo}: {e}"))?;
    let palavras = |l: &str| l.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let decl = |l: &str| {
        let t = palavras(l);
        t.len() >= 3 && t[0] == "property" && TIPOS.contains(&t[1].as_str()) && t[2] == nome
    };
    let n_decl = texto.lines().position(decl).ok_or_else(|| format!("{nome} não é uma variável declarada em {arquivo}"))?;
    if let Some((n, _)) = texto.lines().enumerate().find(|(n, l)| *n != n_decl && palavras(l).iter().any(|w| w == nome)) {
        return Err(format!("{nome} ainda é usada em {arquivo}:{}: tire o uso antes", n + 1));
    }
    // Declaração que continua na linha de baixo (`: "a" +`, `({`…): tirar só a primeira deixaria resto.
    let linha = texto.lines().nth(n_decl).unwrap_or("").trim_end();
    if linha.ends_with(['+', '-', '*', '/', '(', '{', '[', ',', '?', ':', '&', '|']) {
        return Err(format!("{nome} é declarada em mais de uma linha em {arquivo}:{}: apague no código", n_decl + 1));
    }
    let novo: String = texto.split_inclusive('\n').enumerate().filter(|(n, _)| *n != n_decl).map(|(_, l)| l).collect();
    registrar(estado, &caminho, &novo)
}

/// Tira a variável pelo `PRONTO` (`"ok|nome"` ou `"erro: …"`).
pub fn remover_variavel(pagina: &str, nome: &str) -> String {
    com_estado(|e| remover_variavel_em(e, pagina, nome).map(|()| nome.to_string()))
}

/// Cria a variável pelo `PRONTO` (`"ok|…"` ou `"erro: …"`).
pub fn criar_variavel(pagina: &str, nome: &str, tipo: &str) -> String {
    com_estado(|e| criar_variavel_em(e, pagina, nome, tipo).map(|()| nome.to_string()))
}

/// Liga a peça à variável pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn ligar_variavel(chave: &str, sinal: &str, variavel: &str, acao: &str) -> String {
    com_estado(|e| ligar_variavel_em(e, chave, sinal, variavel, acao).map(|(c, r)| format!("{c}|{r}")))
}
