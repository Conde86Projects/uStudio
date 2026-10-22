//! Edições mínimas no [`QmlDocument`]: cada operação do Designer vira um
//! [`TextPatch`] que só toca os bytes do trecho alvo.
//!
//! T3: [`EditOp::SetProperty`] e [`EditOp::RemoveProperty`]. Inserir, mover e
//! apagar objetos chegam na T4. O patch inverso (desfazer) sai de
//! [`TextPatch::inverso`].

use crate::qml_source::document::{Error, QmlDocument};
use crate::qml_source::patch::TextPatch;

/// Operação de edição do Designer.
#[derive(Debug, PartialEq)]
pub enum EditOp {
    /// Troca o valor (ou cria a propriedade com a indentação dos irmãos).
    SetProperty {
        /// Objeto alvo.
        obj: ObjectRef,
        /// Nome da propriedade (`color`, `anchors.fill`).
        name: String,
        /// Novo valor exato (`theme.palette.normal.positive`).
        value: String,
    },
    /// Remove a linha da propriedade (com o comentário do fim da linha).
    RemoveProperty {
        /// Objeto alvo.
        obj: ObjectRef,
        /// Nome da propriedade.
        name: String,
    },
}

/// Aponta para um objeto: pelo `id:` ou pelo caminho na árvore.
///
/// O caminho parte da raiz (`root`, `root/0`, `root/0/1`), com um índice de
/// filho por nível, na ordem do código.
#[derive(Debug, PartialEq)]
pub enum ObjectRef {
    /// Pelo `id:` (`enterButton`).
    Id(String),
    /// Pelo caminho (`root/0/1`).
    Path(Vec<usize>),
}

impl ObjectRef {
    /// Lê `root/0/1` como caminho; qualquer outra coisa como `id:`.
    #[must_use]
    pub fn parse(texto: &str) -> Self {
        if let Some(resto) = texto.strip_prefix("root") {
            if resto.is_empty() {
                return ObjectRef::Path(Vec::new());
            }
            if let Some(indices) = resto.strip_prefix('/') {
                if let Ok(niveis) = indices
                    .split('/')
                    .map(str::parse::<usize>)
                    .collect::<Result<Vec<usize>, _>>()
                {
                    return ObjectRef::Path(niveis);
                }
            }
        }
        ObjectRef::Id(texto.to_string())
    }

    /// Resolve para o id interno do documento.
    fn resolver(&self, doc: &QmlDocument) -> Result<crate::qml_source::ObjectId, Error> {
        match self {
            ObjectRef::Id(id) => doc
                .por_id(id)
                .ok_or_else(|| Error::ObjetoNaoAchado(id.clone())),
            ObjectRef::Path(niveis) => {
                let mut atual = doc.root;
                for nivel in niveis {
                    atual = doc
                        .objeto(atual)
                        .children
                        .get(*nivel)
                        .copied()
                        .ok_or_else(|| {
                            Error::ObjetoNaoAchado(format!(
                                "root{}",
                                niveis.iter().map(|n| format!("/{n}")).collect::<String>()
                            ))
                        })?;
                }
                Ok(atual)
            }
        }
    }
}

/// Aplica a operação e devolve o patch (para gravar no disco e desfazer).
///
/// # Erros
///
/// Devolve [`Error::ObjetoNaoAchado`] ou [`Error::PropriedadeAusente`]
/// quando o alvo não existe; nunca edita fora do trecho alvo.
pub fn apply(doc: &QmlDocument, op: &EditOp) -> Result<TextPatch, Error> {
    match op {
        EditOp::SetProperty { obj, name, value } => set_property::aplicar(doc, obj, name, value),
        EditOp::RemoveProperty { obj, name } => remove_property::aplicar(doc, obj, name),
    }
}

/// Quebra de linha do arquivo (`\r\n` ou `\n`).
fn quebra(texto: &str) -> &'static str {
    if texto.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// Início da linha de um deslocamento.
fn inicio_linha(texto: &str, desloc: usize) -> usize {
    texto[..desloc.min(texto.len())]
        .rfind('\n')
        .map_or(0, |pos| pos + 1)
}

/// Fim da linha de um deslocamento (no `\n` ou no fim do texto).
fn fim_linha(texto: &str, desloc: usize) -> usize {
    let resto = &texto[desloc.min(texto.len())..];
    resto
        .find('\n')
        .map_or(texto.len(), |pos| desloc.min(texto.len()) + pos)
}

/// Recuo da linha (espaços/tabs do início).
fn recuo_linha(texto: &str, desloc: usize) -> String {
    let inicio = inicio_linha(texto, desloc);
    texto[inicio..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

/// Troca ou cria uma propriedade.
pub mod set_property {
    use super::{fim_linha, quebra, recuo_linha};
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, QmlDocument, TextPatch};

    /// Gera o patch de [`EditOp::SetProperty`][super::EditOp::SetProperty].
    pub fn aplicar(
        doc: &QmlDocument,
        obj: &ObjectRef,
        nome: &str,
        valor: &str,
    ) -> Result<TextPatch, Error> {
        let alvo = obj.resolver(doc)?;
        let objeto = doc.objeto(alvo);
        let texto = &doc.text;
        // Propriedade existe: troca só os bytes do valor; o comentário fica.
        if let Some(prop) = objeto.props.iter().find(|p| p.name == nome) {
            return Ok(TextPatch::substituir(
                prop.span.clone(),
                prop.text.clone(),
                valor.to_string(),
            ));
        }
        // Propriedade nova: linha depois da última propriedade, com o recuo dos irmãos.
        let (posicao, recuo) = if let Some(ultima) = objeto.props.last() {
            (
                fim_linha(texto, ultima.span.end),
                recuo_linha(texto, ultima.span.start),
            )
        } else {
            // Sem propriedades: depois do `{`, com o recuo dos filhos ou um nível.
            let abre = objeto.span.start + objeto.type_name.len();
            let unidade = unidade_recuo(&objeto.indent);
            let recuo = doc
                .objeto(alvo)
                .children
                .first()
                .map(|filho| doc.objeto(*filho).indent.clone())
                .unwrap_or_else(|| format!("{}{unidade}", objeto.indent));
            (abre + 1, recuo)
        };
        let fim = quebra(texto);
        Ok(TextPatch::substituir(
            posicao..posicao,
            String::new(),
            format!("{fim}{recuo}{nome}: {valor}"),
        ))
    }

    /// Um nível de recuo: tab se o objeto usa tab, senão 4 espaços.
    fn unidade_recuo(recuo: &str) -> &'static str {
        if recuo.contains('\t') {
            "\t"
        } else {
            "    "
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::{alvo_inexistente_erro, golden, ref_parse};

        /// Golden files `set-prop-*`: troca, comentário, inserção, sem id, tab.
        #[test]
        fn golden_set_prop() {
            for caso in [
                "set-prop-troca-simples",
                "set-prop-troca-comentario",
                "set-prop-insercao",
                "set-prop-sem-id",
                "set-prop-tab",
            ] {
                golden(caso);
            }
        }

        /// Alvo inexistente não edita nada.
        #[test]
        fn alvo_inexistente() {
            alvo_inexistente_erro();
        }

        /// `root`, `root/0/1` e ids parseiam para a referência certa.
        #[test]
        fn ref_parse_ok() {
            ref_parse();
        }
    }
}

/// Remove a linha de uma propriedade.
pub mod remove_property {
    use super::{fim_linha, inicio_linha};
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, QmlDocument, TextPatch};

    /// Gera o patch de [`EditOp::RemoveProperty`][super::EditOp::RemoveProperty].
    ///
    /// Remove a linha da propriedade com o comentário do fim da linha, sem
    /// deixar linha em branco. Quando a linha tem outro código junto (objeto
    /// de uma linha só), remove só o trecho `nome: valor`.
    pub fn aplicar(doc: &QmlDocument, obj: &ObjectRef, nome: &str) -> Result<TextPatch, Error> {
        let alvo = obj.resolver(doc)?;
        let objeto = doc.objeto(alvo);
        let texto = &doc.text;
        let prop = objeto
            .props
            .iter()
            .find(|p| p.name == nome)
            .ok_or_else(|| Error::PropriedadeAusente(nome.to_string()))?;
        let linha_nome = inicio_linha(texto, prop.name_span.start);
        let linha_valor = fim_linha(texto, prop.span.end);
        let antes = &texto[linha_nome..prop.name_span.start];
        let depois = &texto[prop.span.end..linha_valor];
        // Linha só da propriedade: some com ela (e o comentário junto).
        if so_espaco(antes) && comentario_ou_vazio(depois) {
            let fim = if texto.as_bytes().get(linha_valor) == Some(&b'\n') {
                linha_valor + 1
            } else {
                linha_valor
            };
            return Ok(TextPatch::substituir(
                linha_nome..fim,
                texto[linha_nome..fim].to_string(),
                String::new(),
            ));
        }
        // Linha dividida com outro código: remove só o trecho mínimo.
        Ok(TextPatch::substituir(
            prop.span.start..prop.span.end,
            prop.text.clone(),
            String::new(),
        ))
    }

    /// Só espaços/tabs antes do nome na linha.
    fn so_espaco(trecho: &str) -> bool {
        trecho.chars().all(|c| c == ' ' || c == '\t')
    }

    /// Nada depois do valor, ou só um comentário `//` ou `/*`.
    fn comentario_ou_vazio(trecho: &str) -> bool {
        let resto = trecho.trim_start_matches([' ', '\t']);
        resto.is_empty() || resto.starts_with("//") || resto.starts_with("/*")
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::{golden, propriedade_ausente_erro};

        /// Golden files `remove-prop-*`: simples e com comentário.
        #[test]
        fn golden_remove_prop() {
            for caso in ["remove-prop-simples", "remove-prop-comentario"] {
                golden(caso);
            }
        }

        /// Remover propriedade ausente é erro (não apaga nada por engano).
        #[test]
        fn ausente_erra() {
            propriedade_ausente_erro();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{apply, EditOp, ObjectRef};
    use crate::qml_source::document::Error;
    use crate::qml_source::parse;
    use std::path::{Path, PathBuf};

    /// Lê um caso golden `tests/fixtures/edit/<caso>/`.
    fn caso(caso: &str) -> (PathBuf, String, String, String) {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/edit")
            .join(caso);
        let ler = |nome: &str| {
            std::fs::read_to_string(base.join(nome))
                .unwrap_or_else(|_| panic!("{caso}/{nome} legível"))
        };
        (
            base.join("antes.qml"),
            ler("antes.qml"),
            ler("op.json"),
            ler("depois.qml"),
        )
    }

    /// Monta o `EditOp` do `op.json` do caso.
    fn operacao(op_json: &str) -> EditOp {
        let op: serde_json::Value = serde_json::from_str(op_json).expect("op.json é JSON válido");
        let alvo = ObjectRef::parse(op["alvo"].as_str().expect("alvo é texto"));
        let nome = op["nome"].as_str().expect("nome é texto").to_string();
        match op["op"].as_str().expect("op é texto") {
            "set-prop" => EditOp::SetProperty {
                obj: alvo,
                name: nome,
                value: op["valor"].as_str().expect("valor é texto").to_string(),
            },
            "remove-prop" => EditOp::RemoveProperty {
                obj: alvo,
                name: nome,
            },
            outra => panic!("op desconhecida: {outra}"),
        }
    }

    /// Roda um caso golden: aplica, confere byte a byte, desfaz e confere o
    /// invariante (nada muda fora do trecho).
    pub(super) fn golden(caso_nome: &str) {
        let (caminho, antes, op_json, depois_esperado) = caso(caso_nome);
        let doc = parse(&caminho, &antes).expect("antes.qml parseia");
        let op = operacao(&op_json);
        let patch = apply(&doc, &op).expect("operação aplica");
        let depois = patch.aplicar(&antes).expect("patch aplica");
        assert_eq!(depois, depois_esperado, "{caso_nome}: depois byte a byte");
        // Invariante: fora do trecho, nada muda.
        assert_eq!(&antes[..patch.trecho.start], &depois[..patch.trecho.start]);
        assert_eq!(
            &antes[patch.trecho.end..],
            &depois[patch.trecho.start + patch.novo.len()..]
        );
        // Desfazer devolve o original idêntico.
        let de_volta = patch.inverso().aplicar(&depois).expect("inverso aplica");
        assert_eq!(de_volta, antes, "{caso_nome}: desfazer devolve o original");
    }

    /// Alvo inexistente devolve erro, sem patch.
    pub(super) fn alvo_inexistente_erro() {
        let texto = "import Lomiri.Components 1.3\n\nPage {\n    id: a\n}\n";
        let doc = parse(Path::new("a.qml"), texto).expect("parseia");
        let op = EditOp::SetProperty {
            obj: ObjectRef::parse("naoExiste"),
            name: "text".to_string(),
            value: "\"x\"".to_string(),
        };
        assert_eq!(
            apply(&doc, &op),
            Err(Error::ObjetoNaoAchado("naoExiste".to_string()))
        );
        let ruim = EditOp::SetProperty {
            obj: ObjectRef::parse("root/9"),
            name: "text".to_string(),
            value: "\"x\"".to_string(),
        };
        assert_eq!(
            apply(&doc, &ruim),
            Err(Error::ObjetoNaoAchado("root/9".to_string()))
        );
    }

    /// Formatos de referência do `id|caminho`.
    pub(super) fn ref_parse() {
        use super::ObjectRef::{Id, Path};
        assert_eq!(ObjectRef::parse("root"), Path(vec![]));
        assert_eq!(ObjectRef::parse("root/0/1"), Path(vec![0, 1]));
        assert_eq!(
            ObjectRef::parse("enterButton"),
            Id("enterButton".to_string())
        );
    }

    /// Remover propriedade ausente é erro (não apaga nada por engano).
    pub(super) fn propriedade_ausente_erro() {
        let texto = "import Lomiri.Components 1.3\n\nPage {\n    id: a\n}\n";
        let doc = parse(Path::new("a.qml"), texto).expect("parseia");
        let op = EditOp::RemoveProperty {
            obj: ObjectRef::parse("a"),
            name: "text".to_string(),
        };
        assert_eq!(
            apply(&doc, &op),
            Err(Error::PropriedadeAusente("text".to_string()))
        );
    }

    /// Patch recusa texto que mudou desde a leitura.
    #[test]
    fn patch_recusa_texto_divergente() {
        use crate::qml_source::TextPatch;
        let patch = TextPatch::substituir(0..5, "hello".to_string(), "olá".to_string());
        assert_eq!(patch.aplicar("hello mundo"), Ok("olá mundo".to_string()));
        assert_eq!(patch.aplicar("outro texto"), Err(Error::TextoDivergiu));
    }
}
