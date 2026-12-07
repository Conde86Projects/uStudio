//! Variável do app (0.5.1): `AppVars.qml`, um singleton QML ao lado do `Theme.qml`, com uma
//! `property` por variável, para a página de entrada gravar `logado` e outra página (ou a seta
//! dela) ler. É código comum e legível; o Mapa só calcula do arquivo. O valor não persiste
//! entre execuções do app.
//!
//! Regra: nunca sobrescrever, nunca quebrar. Cada situação do projeto que o uStudio não
//! reconhece é recusada com uma mensagem que diz o arquivo e a linha, antes de tocar em qualquer
//! byte.

use super::*;

/// Nome do singleton (e do arquivo, `AppVars.qml`).
pub(super) const NOME: &str = "AppVars";

const ESQUELETO: &str = "pragma Singleton\nimport QtQuick 2.12\n\nQtObject {\n}\n";

/// Caminho do `AppVars.qml` (a mesma pasta do `Theme.qml`).
pub(super) fn caminho_app_vars(estado: &EstadoCanvas) -> PathBuf {
    estado.origem.join("AppVars.qml")
}

/// O `import` do singleton que falta na página `caminho` (`"."` na pasta dos QML, `".."`,
/// `"../.."`… nas de dentro), como o `edicao_import` o devolve; `None` se já tem.
pub(super) fn import_do_app(estado: &EstadoCanvas, caminho: &Path, texto: &str) -> Option<(usize, usize, String)> {
    let fundo = caminho.parent()?.strip_prefix(&estado.origem).ok()?.components().count();
    let rel = if fundo == 0 { ".".to_string() } else { vec![".."; fundo].join("/") };
    super::geradores::edicao_import(texto, &format!("import \"{rel}\""))
}

/// O arquivo só tem o que o uStudio escreve: `pragma`, `import`, `QtObject {`, comentário e
/// `property bool|int|real|string nome: <literal>`.
fn formato_do_ustudio(texto: &str) -> Result<(), String> {
    for (n, linha) in texto.lines().enumerate() {
        let l = linha.trim();
        let literal = |v: &str| {
            let v = v.trim();
            matches!(v, "true" | "false") || v.parse::<f64>().is_ok() || (v.len() >= 2 && v.starts_with('"') && v.ends_with('"') && !v[1..v.len() - 1].contains(['"', '\\']))
        };
        let propriedade = l.strip_prefix("property ").and_then(|r| {
            let (tipo, r) = r.split_once(' ')?;
            let (nome, valor) = r.split_once(':')?;
            (super::variaveis::TIPOS.contains(&tipo) && super::variaveis::nome_de_variavel_valido(nome.trim()) && literal(valor)).then_some(())
        });
        let ok = l.is_empty()
            || l.starts_with("//")
            || matches!(l, "pragma Singleton" | "QtObject {" | "}")
            || l.starts_with("import QtQuick ")
            || propriedade.is_some();
        if !ok {
            return Err(format!("AppVars.qml:{}: `{l}` não é do formato do uStudio (só `property` bool, int, real ou string com valor literal)", n + 1));
        }
    }
    Ok(())
}

/// Lê o `qmldir`: `Ok(true)` = `AppVars` registrado como singleton do `AppVars.qml`; `Ok(false)`
/// = sem registro; erro = a pasta é módulo ou o nome está registrado de outro jeito.
fn registro_no_qmldir(qmldir: &str) -> Result<bool, String> {
    let mut achou = false;
    for (n, linha) in qmldir.lines().enumerate() {
        let t: Vec<&str> = linha.split_whitespace().collect();
        match t.as_slice() {
            ["plugin" | "typeinfo" | "module" | "classname", ..] => {
                return Err(format!("qmldir:{}: `{}`: esta pasta é um módulo QML, o uStudio não mexe no qmldir dela", n + 1, linha.trim()));
            }
            ["singleton", NOME, _, "AppVars.qml"] => achou = true,
            [NOME, ..] | ["singleton", NOME, ..] | ["internal", NOME, ..] => {
                return Err(format!("qmldir:{}: `{}`: AppVars já está registrado de outro jeito", n + 1, linha.trim()));
            }
            _ => {}
        }
    }
    Ok(achou)
}

/// Deixa o `AppVars.qml` pronto para escrita: cria o arquivo e a linha do `qmldir` se faltam, ou
/// adota o que já está no formato do uStudio. Não entra no Desfazer (idempotente e inofensivo:
/// o arquivo volta ao esqueleto, nunca some).
///
/// # Erros
///
/// Qualquer situação da tabela do plano que não seja criar ou adotar; nada é tocado.
pub(super) fn garantir_app_vars(estado: &mut EstadoCanvas) -> Result<(), String> {
    let qmldir = std::fs::read_to_string(estado.origem.join("qmldir")).unwrap_or_default();
    let registrado = registro_no_qmldir(&qmldir)?;
    let caminho = caminho_app_vars(estado);
    match (registrado, caminho.is_file()) {
        (false, true) => return Err("AppVars.qml já existe e não é do uStudio (não está no qmldir): o uStudio não mexe nele".to_string()),
        (_, true) => formato_do_ustudio(&std::fs::read_to_string(&caminho).map_err(|e| format!("ler AppVars.qml: {e}"))?)?,
        (_, false) => crate::sessao::gravar_atomico(&caminho, ESQUELETO).map_err(|e| format!("gravar AppVars.qml: {e}"))?,
    }
    if !registrado {
        super::tema::registrar_singleton(estado, NOME)?;
    }
    Ok(())
}

/// As variáveis do app `(nome, tipo, padrão)`, lidas do `AppVars.qml` registrado no `qmldir`
/// (vazio se não há, ou se o arquivo não é lido). Serve ao Mapa mesmo quando a escrita é recusada.
pub(super) fn ler_app_vars(estado: &EstadoCanvas) -> Vec<(String, String, String)> {
    let qmldir = std::fs::read_to_string(estado.origem.join("qmldir")).unwrap_or_default();
    if !registro_no_qmldir(&qmldir).unwrap_or(false) {
        return Vec::new();
    }
    let caminho = caminho_app_vars(estado);
    let Ok(texto) = std::fs::read_to_string(&caminho) else { return Vec::new() };
    let Ok(doc) = parse(&caminho, &texto) else { return Vec::new() };
    doc.declaracoes
        .iter()
        .filter(|d| super::variaveis::TIPOS.contains(&d.tipo.as_str()))
        .map(|d| (d.nome.clone(), d.tipo.clone(), d.padrao.clone()))
        .collect()
}

/// Variável de página (qualquer `.qml` do projeto) que já tem esse nome: `Some(arquivo)`.
pub(super) fn pagina_com_variavel(estado: &EstadoCanvas, nome: &str) -> Option<String> {
    crate::projeto::paginas_em(&estado.origem).into_iter().find_map(|(pagina, rel)| {
        let caminho = estado.origem.join(rel);
        let texto = std::fs::read_to_string(&caminho).ok()?;
        let doc = parse(&caminho, &texto).ok()?;
        doc.declaracoes.iter().any(|d| d.nome == nome).then_some(pagina)
    })
}

/// Recusa o nome que o outro lado já usa: variável do app que é de uma página, ou o contrário.
/// Com o prefixo `AppVars.` o QML não confunde, mas o Mapa e o painel ficariam ambíguos.
pub(super) fn colisao_do_app(estado: &EstadoCanvas, nome: &str) -> Result<(), String> {
    if ler_app_vars(estado).iter().any(|(n, _, _)| n == nome) {
        return Err(format!("{nome} já é variável do app: escolha outro nome"));
    }
    match pagina_com_variavel(estado, nome) {
        Some(pagina) => Err(format!("{nome} já é variável de {pagina}: escolha outro nome")),
        None => Ok(()),
    }
}

/// Primeiro uso de `AppVars.<nome>` (palavra inteira) em qualquer `.qml` do projeto, como
/// `arquivo:linha`, sem contar a própria declaração (que não leva o prefixo).
pub(super) fn primeiro_uso(estado: &EstadoCanvas, nome: &str) -> Option<String> {
    let alvo = format!("{NOME}.{nome}");
    for caminho in crate::projeto::qml_sob(&estado.origem) {
        let Ok(texto) = std::fs::read_to_string(&caminho) else { continue };
        for (n, linha) in texto.lines().enumerate() {
            let mut resto = linha;
            while let Some(i) = resto.find(&alvo) {
                let depois = resto[i + alvo.len()..].chars().next();
                if !depois.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    let rel = caminho.strip_prefix(&estado.origem).unwrap_or(&caminho).display();
                    return Some(format!("{rel}:{}", n + 1));
                }
                resto = &resto[i + alvo.len()..];
            }
        }
    }
    None
}
