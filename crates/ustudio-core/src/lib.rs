//! Núcleo do uStudio: edição de QML, catálogo, verificador, VM e build.
//!
//! T1: só ancora as dependências da trilha C (a gramática QML carrega aqui).
//! Os módulos (`qml_source`, …) chegam a partir da T2.

/// Erros do núcleo, prontos para exibir ao usuário.
///
/// Convenção (`doc/arquitetura.md` §10): o core só devolve enums `thiserror`
/// com mensagem em português; cada trilha detalha suas variantes.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Reservado: as variantes reais chegam com a trilha C (T2+).
    #[error("erro interno do núcleo (variantes chegam na T2)")]
    Interno,
}

#[cfg(test)]
mod tests {
    /// A gramática QML compila e carrega no parser (critério da T1).
    #[test]
    fn gramatica_qmljs_carrega() {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_qmljs::LANGUAGE.into())
            .expect("a gramática tree-sitter-qmljs carrega no parser");
    }
}
