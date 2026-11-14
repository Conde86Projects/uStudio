//! Edições mínimas no [`QmlDocument`]: cada operação do Designer vira um
//! [`TextPatch`] que só toca os bytes do trecho alvo.
//!
//! T3: [`EditOp::SetProperty`] e [`EditOp::RemoveProperty`]. Inserir, mover e
//! apagar objetos chegam na T4. O patch inverso (desfazer) sai de
//! [`TextPatch::inverso`].

use crate::qml_source::document::{Error, QmlDocument};
use crate::qml_source::patch::TextPatch;

/// Operação de edição do Designer.
#[derive(Debug, Clone, PartialEq)]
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
    /// Insere o bloco no pai, na posição entre os filhos.
    InsertObject {
        /// Objeto pai (o contêiner).
        parent: ObjectRef,
        /// Posição entre os filhos (0 = antes do primeiro).
        index: usize,
        /// Bloco QML com `${id}` já resolvido (vem do catálogo, via CLI).
        snippet: String,
    },
    /// Apaga o bloco (com os comentários `//` colados acima).
    DeleteObject {
        /// Objeto alvo.
        obj: ObjectRef,
    },
    /// Move o bloco (com os comentários `//` colados acima) para o
    /// (pai, índice), reindentando. No mesmo pai, o índice conta sem o
    /// próprio objeto.
    MoveObject {
        /// Objeto alvo.
        obj: ObjectRef,
        /// Novo pai (o contêiner).
        new_parent: ObjectRef,
        /// Posição entre os filhos do novo pai.
        index: usize,
    },
    /// Troca o `id:` e as referências a ele no mesmo arquivo. Sem id,
    /// adiciona `id: <novo>`.
    RenameId {
        /// Objeto alvo.
        obj: ObjectRef,
        /// Novo `id:`.
        new_id: String,
    },
    /// Troca o nome da propriedade (`old` → `new`), mantendo valor,
    /// posição e comentários.
    RenameProperty {
        /// Objeto alvo.
        obj: ObjectRef,
        /// Nome atual.
        old: String,
        /// Novo nome.
        new: String,
    },
    /// Troca o código do handler pelo texto dado (o valor inteiro: expressão
    /// ou bloco `{ … }`); `code: None` tira o handler do objeto.
    ReplaceHandler {
        /// Objeto alvo.
        obj: ObjectRef,
        /// Sinal (`onClicked`).
        signal: String,
        /// Novo valor do handler; `None` remove a linha.
        code: Option<String>,
    },
    /// Cria `sinal: { … }` ou completa o bloco existente.
    SetHandler {
        /// Objeto alvo.
        obj: ObjectRef,
        /// Sinal (`onClicked`).
        signal: String,
        /// Linha de código a acrescentar.
        code: String,
    },
}

/// Aponta para um objeto: pelo `id:` ou pelo caminho na árvore.
///
/// O caminho parte da raiz (`root`, `root/0`, `root/0/1`), com um índice de
/// filho por nível, na ordem do código.
#[derive(Debug, Clone, PartialEq)]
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
/// quando o alvo não existe e [`Error::EdicaoInvalida`] quando o resultado
/// não relê (nunca devolve patch que quebra o arquivo); nunca edita fora do
/// trecho alvo.
pub fn apply(doc: &QmlDocument, op: &EditOp) -> Result<TextPatch, Error> {
    let patch = match op {
        EditOp::SetProperty { obj, name, value } => set_property::aplicar(doc, obj, name, value),
        EditOp::RemoveProperty { obj, name } => remove_property::aplicar(doc, obj, name),
        EditOp::InsertObject {
            parent,
            index,
            snippet,
        } => insert_object::aplicar(doc, parent, *index, snippet),
        EditOp::DeleteObject { obj } => delete_object::aplicar(doc, obj),
        EditOp::MoveObject {
            obj,
            new_parent,
            index,
        } => move_object::aplicar(doc, obj, new_parent, *index),
        EditOp::RenameId { obj, new_id } => rename_id::aplicar(doc, obj, new_id),
        EditOp::RenameProperty { obj, old, new } => rename_property::aplicar(doc, obj, old, new),
        EditOp::SetHandler { obj, signal, code } => set_handler::aplicar(doc, obj, signal, code),
        EditOp::ReplaceHandler { obj, signal, code } => {
            replace_handler::aplicar(doc, obj, signal, code.as_deref())
        }
    }?;
    let resultado = patch.aplicar(&doc.text)?;
    match crate::qml_source::parse(&doc.path, &resultado) {
        Ok(_) => Ok(patch),
        Err(Error::Sintaxe { line, column }) => Err(Error::EdicaoInvalida { line, column }),
        Err(outro) => Err(outro),
    }
}

/// Menor `base + n` (n ≥ 1) livre no arquivo (`button1`, `button2`, …).
#[must_use]
pub fn proximo_id(doc: &QmlDocument, base: &str) -> String {
    let mut n = 1;
    loop {
        let candidato = format!("{base}{n}");
        if doc.por_id(&candidato).is_none() {
            return candidato;
        }
        n += 1;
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

/// Início da linha de um deslocamento (sem pânico em UTF-8).
fn inicio_linha(texto: &str, desloc: usize) -> usize {
    let ate = texto.floor_char_boundary(desloc.min(texto.len()));
    texto[..ate].rfind('\n').map_or(0, |pos| pos + 1)
}

/// Fim do conteúdo da linha de um deslocamento: no `\r\n`/`\n` ou no fim do texto.
fn fim_linha(texto: &str, desloc: usize) -> usize {
    let a_partir = texto.floor_char_boundary(desloc.min(texto.len()));
    let resto = &texto[a_partir..];
    match resto.find('\n') {
        Some(pos) if pos > 0 && resto.as_bytes()[pos - 1] == b'\r' => a_partir + pos - 1,
        Some(pos) => a_partir + pos,
        None => texto.len(),
    }
}

/// Atravessa a quebra de linha (`\r\n` ou `\n`) na posição, se houver.
fn pula_quebra(texto: &str, pos: usize) -> usize {
    let resto = texto.get(pos..).unwrap_or("");
    if resto.starts_with("\r\n") {
        pos + 2
    } else if resto.starts_with('\n') {
        pos + 1
    } else {
        pos
    }
}

/// Recuo da linha (espaços/tabs do início).
fn recuo_linha(texto: &str, desloc: usize) -> String {
    let inicio = inicio_linha(texto, desloc);
    texto[inicio..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

/// Um nível de recuo: tab se o recuo usa tab, senão 4 espaços.
fn unidade_recuo(recuo: &str) -> &'static str {
    if recuo.contains('\t') {
        "\t"
    } else {
        "    "
    }
}

/// Posição do `{` que abre o inicializador, a partir do fim do tipo.
fn abre_chave(texto: &str, a_partir: usize) -> Result<usize, Error> {
    texto[a_partir.min(texto.len())..]
        .find('{')
        .map(|pos| a_partir.min(texto.len()) + pos)
        .ok_or(Error::TrechoInvalido)
}

/// Só espaços/tabs no trecho.
fn so_espaco(trecho: &str) -> bool {
    trecho.chars().all(|c| c == ' ' || c == '\t')
}

/// Nada depois do valor (além de um `;`), ou só um comentário `//` ou `/*`.
fn comentario_ou_vazio(trecho: &str) -> bool {
    let resto = trecho.trim_start_matches([' ', '\t']);
    let resto = resto
        .strip_prefix(';')
        .unwrap_or(resto)
        .trim_start_matches([' ', '\t']);
    resto.is_empty() || resto.starts_with("//") || resto.starts_with("/*")
}

/// A linha anterior à posição é em branco (colada: sem ela no meio).
fn linha_anterior_vazia(texto: &str, pos: usize) -> bool {
    let antes = texto[..pos.min(texto.len())]
        .strip_suffix('\n')
        .unwrap_or("");
    let antes = antes.strip_suffix('\r').unwrap_or(antes);
    antes.ends_with('\n')
}

/// Troca ou cria uma propriedade.
pub mod set_property {
    use super::{abre_chave, fim_linha, quebra, recuo_linha, unidade_recuo};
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
        // Valor-objeto (`model: ListModel { … }`, M21.2): troca o binding
        // inteiro em vez de empilhar uma segunda linha `nome:`.
        let prefixo = format!("{nome}:");
        if let Some(filho) = objeto.children.iter().find(|c| {
            texto[doc.objeto(**c).member_span.clone()]
                .trim_start()
                .starts_with(&prefixo)
        }) {
            let trecho = doc.objeto(*filho).member_span.clone();
            let antigo = texto[trecho.clone()].to_string();
            return Ok(TextPatch::substituir(
                trecho,
                antigo,
                format!("{nome}: {valor}"),
            ));
        }
        // Propriedade nova: linha depois da última propriedade (ou do `id:`,
        // que continua primeiro), com o recuo dos irmãos.
        let ancora = objeto
            .props
            .last()
            .map(|ultima| ultima.span.clone())
            .or_else(|| objeto.id_span.clone());
        let (posicao, recuo) = if let Some(ancora) = ancora {
            let posicao = fim_linha(texto, ancora.end);
            // O `}` do objeto na mesma linha (`Label { text: "a" }`): uma
            // linha nova cairia fora do objeto; entra na linha, após um `;`.
            if objeto.span.end <= posicao {
                return Ok(TextPatch::substituir(
                    ancora.end..ancora.end,
                    String::new(),
                    format!("; {nome}: {valor}"),
                ));
            }
            (posicao, recuo_linha(texto, ancora.start))
        } else {
            // Sem propriedades nem id: depois do `{`, com o recuo dos filhos ou um nível.
            let abre = abre_chave(texto, objeto.span.start + objeto.type_name.len())?;
            // `{` e `}` na mesma linha (`Row { Label {} }`): entra logo após o `{`.
            if fim_linha(texto, abre) >= objeto.span.end {
                return Ok(TextPatch::substituir(
                    abre + 1..abre + 1,
                    String::new(),
                    format!(" {nome}: {valor};"),
                ));
            }
            let unidade = unidade_recuo(&objeto.indent);
            let recuo = objeto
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
                "set-prop-sem-props",
                "set-prop-uma-linha",
                "set-prop-uma-linha-filho",
                "set-prop-crlf",
            ] {
                golden(caso);
            }
        }

        /// Alvo inexistente não edita nada.
        #[test]
        fn alvo_inexistente() {
            alvo_inexistente_erro();
        }

        /// M21.2: trocar valor-objeto (`model: ListModel { … }`) substitui
        /// o binding inteiro em vez de empilhar uma segunda linha `model:`.
        #[test]
        fn troca_binding_objeto() {
            use super::super::{apply, EditOp, ObjectRef};
            use crate::qml_source::parse;
            use std::path::Path;
            let texto = "import Lomiri.Components 1.3\n\nListView {\n    id: lista1\n    model: ListModel {\n    }\n}\n";
            let doc = parse(Path::new("a.qml"), texto).expect("parseia");
            let op = EditOp::SetProperty {
                obj: ObjectRef::parse("lista1"),
                name: "model".to_string(),
                value: "ListModel {\n        ListElement {\n        }\n    }".to_string(),
            };
            let patch = apply(&doc, &op).expect("aplica");
            let novo = patch.aplicar(texto).expect("patch");
            assert_eq!(novo.matches("model:").count(), 1, "sem duplicar: {novo}");
            assert!(novo.contains("ListElement {"), "valor novo: {novo}");
            let relido = parse(Path::new("a.qml"), &novo).expect("relê");
            assert!(relido.por_id("lista1").is_some(), "id intacto");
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
    use super::{comentario_ou_vazio, fim_linha, inicio_linha, pula_quebra, so_espaco};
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
        Ok(remover_membro(texto, prop.name_span.start, prop.span.end))
    }

    /// Remove o membro `nome: valor` (propriedade ou handler) que vai de
    /// `nome_ini` até `valor_fim`: a linha inteira quando só ele mora nela,
    /// senão só o segmento (com o `;` vizinho).
    pub(super) fn remover_membro(texto: &str, nome_ini: usize, valor_fim: usize) -> TextPatch {
        let linha_nome = inicio_linha(texto, nome_ini);
        let linha_valor = fim_linha(texto, valor_fim);
        let antes = &texto[linha_nome..nome_ini];
        let depois = &texto[valor_fim..linha_valor];
        // Linha só da propriedade: some com ela (e o comentário junto).
        if so_espaco(antes) && comentario_ou_vazio(depois) {
            let fim = pula_quebra(texto, linha_valor);
            return TextPatch::substituir(
                linha_nome..fim,
                texto[linha_nome..fim].to_string(),
                String::new(),
            );
        }
        // Linha dividida com outro código (`a: 1; b: 2`): remove o segmento
        // `nome: valor` levando o `;` vizinho, para não largar resto.
        let mut seg_inicio = nome_ini;
        let antes_linha = &texto[linha_nome..nome_ini];
        if let Some(pos_pv) = antes_linha.rfind(';') {
            if so_espaco(&antes_linha[pos_pv + 1..]) {
                seg_inicio = linha_nome + pos_pv;
            }
        }
        let mut seg_fim = valor_fim;
        if seg_inicio == nome_ini {
            // Sem `;` antes: come o `;` de depois (e um espaço).
            seg_fim = fim_segmento(texto, valor_fim, linha_valor);
        }
        TextPatch::substituir(
            seg_inicio..seg_fim,
            texto[seg_inicio..seg_fim].to_string(),
            String::new(),
        )
    }

    /// Fim do segmento: valor, espaços, `;` eventual e um espaço depois.
    fn fim_segmento(texto: &str, mut fim: usize, linha_valor: usize) -> usize {
        fim += texto[fim..linha_valor].len().saturating_sub(
            texto[fim..linha_valor]
                .trim_start_matches([' ', '\t'])
                .len(),
        );
        if texto[fim..].starts_with(';') {
            fim += 1;
            fim += texto[fim..linha_valor].len().saturating_sub(
                texto[fim..linha_valor]
                    .trim_start_matches([' ', '\t'])
                    .len(),
            );
        }
        fim
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::{golden, propriedade_ausente_erro};

        /// Golden files `remove-prop-*`: simples e com comentário.
        #[test]
        fn golden_remove_prop() {
            for caso in [
                "remove-prop-simples",
                "remove-prop-comentario",
                "remove-prop-ponto-virgula",
                "remove-prop-crlf",
            ] {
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

/// Insere um bloco no pai, na posição entre os filhos.
pub mod insert_object {
    use super::{
        abre_chave, delete_object, fim_linha, inicio_linha, linha_anterior_vazia, pula_quebra,
        quebra, unidade_recuo,
    };
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, QmlDocument, TextPatch};

    /// Gera o patch de [`EditOp::InsertObject`][super::EditOp::InsertObject].
    ///
    /// O bloco entra reindentado no nível dos irmãos, com uma linha em branco
    /// de cada lado (a que já existe vale; depois do `{` e antes do `}` não
    /// há separador). Preserva as linhas em branco do arquivo.
    pub fn aplicar(
        doc: &QmlDocument,
        pai: &ObjectRef,
        indice: usize,
        snippet: &str,
    ) -> Result<TextPatch, Error> {
        let alvo = pai.resolver(doc)?;
        let objeto = doc.objeto(alvo);
        if indice > objeto.children.len() {
            return Err(Error::IndiceInvalido(indice));
        }
        let texto = &doc.text;
        let fim = quebra(texto);
        // Recuo dos irmãos; sem filhos, um nível abaixo do pai.
        let recuo = doc
            .objeto(alvo)
            .children
            .get(indice.min(objeto.children.len().saturating_sub(1)))
            .map(|filho| doc.objeto(*filho).indent.clone())
            .unwrap_or_else(|| format!("{}{}", objeto.indent, unidade_recuo(&objeto.indent)));
        let bloco = reindentar(snippet, &recuo, fim);
        // Contêiner de uma linha só com filhos não dá para expandir sem
        // reformatar: recusa em vez de corromper.
        if !objeto.children.is_empty()
            && fim_linha(texto, objeto.span.start) == fim_linha(texto, objeto.span.end)
        {
            return Err(Error::TrechoInvalido);
        }
        // Posição e separadores conforme o ponto de inserção.
        let (posicao, prefixo, sufixo) = if objeto.children.is_empty() {
            let abre = abre_chave(texto, objeto.span.start + objeto.type_name.len())?;
            if fim_linha(texto, abre) == fim_linha(texto, objeto.span.end) {
                // Com conteúdo entre as chaves (`Column { id: c }`) não dá
                // para expandir sem reformatar: recusa em vez de corromper.
                if !texto[abre + 1..objeto.span.end - 1].trim().is_empty() {
                    return Err(Error::TrechoInvalido);
                }
                // `QtObject {}` numa linha só: expande com o `}` na sua linha
                // (o bloco já vem com o recuo).
                (abre + 1, fim.to_string(), format!("{fim}{}", objeto.indent))
            } else {
                // Bloco novo antes da linha do `}`; o `id:` continua primeiro.
                let posicao = inicio_linha(texto, objeto.span.end);
                (posicao, String::new(), fim.to_string())
            }
        } else if indice == 0 {
            // Comentários grudados descrevem o primeiro filho: entra acima deles.
            let mut posicao = inicio_linha(texto, doc.objeto(objeto.children[0]).span.start);
            while let Some(acima) = delete_object::comentario_colado(texto, posicao) {
                posicao = acima;
            }
            (posicao, String::new(), format!("{fim}{fim}"))
        } else if indice == objeto.children.len() {
            let ultimo_id = objeto.children.last().ok_or(Error::TrechoInvalido)?;
            let ultimo = doc.objeto(*ultimo_id);
            // Começo da linha seguinte (ou fim do texto).
            let posicao = pula_quebra(texto, fim_linha(texto, ultimo.span.end));
            // Antes do `}` de fechamento não há separador depois do bloco.
            let fecha = texto[posicao..]
                .trim_start_matches([' ', '\t', '\n', '\r'])
                .starts_with('}');
            // Linha em branco a seguir vira o separador antes do bloco novo.
            if texto[posicao..].starts_with(fim) {
                let trecho = posicao..posicao + fim.len();
                let antigo = texto[trecho.clone()].to_string();
                let patch = TextPatch::substituir(trecho, antigo, format!("{fim}{bloco}{fim}"));
                return Ok(patch);
            }
            let sufixo = if fecha {
                fim.to_string()
            } else {
                format!("{fim}{fim}")
            };
            (posicao, fim.to_string(), sufixo)
        } else {
            let seguinte = doc.objeto(objeto.children[indice]);
            // Comentários grudados descrevem o seguinte: entra acima deles.
            let mut posicao = inicio_linha(texto, seguinte.span.start);
            while let Some(acima) = delete_object::comentario_colado(texto, posicao) {
                posicao = acima;
            }
            let prefixo = if linha_anterior_vazia(texto, posicao) {
                String::new()
            } else {
                fim.to_string()
            };
            (posicao, prefixo, format!("{fim}{fim}"))
        };
        Ok(TextPatch::substituir(
            posicao..posicao,
            String::new(),
            format!("{prefixo}{bloco}{sufixo}"),
        ))
    }

    /// Reindenta o bloco para o recuo dos irmãos, mantendo o relevo interno.
    fn reindentar(snippet: &str, recuo: &str, fim: &str) -> String {
        let linhas: Vec<&str> = snippet.trim().lines().collect();
        let base = linhas.first().map_or(0, |primeira| contar_recuo(primeira));
        let mut saida = Vec::with_capacity(linhas.len());
        for linha in linhas {
            if linha.trim().is_empty() {
                saida.push(String::new());
                continue;
            }
            let recuo_origem: String = linha
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .skip(base)
                .collect();
            let conteudo = linha.trim_start_matches([' ', '\t']);
            saida.push(format!("{recuo}{recuo_origem}{conteudo}"));
        }
        saida.join(fim)
    }

    /// Largura do recuo da linha, em caracteres.
    fn contar_recuo(linha: &str) -> usize {
        linha
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .count()
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::golden;

        /// Golden files `insert-*`: meio (fluxos §4), início, fim e vazia.
        #[test]
        fn golden_insert() {
            for caso in [
                "insert-meio",
                "insert-inicio",
                "insert-fim",
                "insert-vazia",
                "insert-crlf",
                "insert-uma-linha-vazia",
                "insert-comentario-colado",
            ] {
                golden(caso);
            }
        }

        /// Posição fora da faixa é erro.
        #[test]
        fn indice_invalido() {
            use super::super::{apply, EditOp, ObjectRef};
            use crate::qml_source::document::Error;
            use crate::qml_source::parse;
            use std::path::Path;
            let texto = "import Lomiri.Components 1.3\n\nPage {\n    Column {\n    }\n}\n";
            let doc = parse(Path::new("a.qml"), texto).expect("parseia");
            let op = EditOp::InsertObject {
                parent: ObjectRef::parse("root/0"),
                index: 5,
                snippet: "Button {}".to_string(),
            };
            assert_eq!(apply(&doc, &op), Err(Error::IndiceInvalido(5)));
        }

        /// Contêiner de uma linha com conteúdo (`Column { id: c }`) é recusado.
        #[test]
        fn uma_linha_com_conteudo_recusa() {
            use super::super::{apply, EditOp, ObjectRef};
            use crate::qml_source::document::Error;
            use crate::qml_source::parse;
            use std::path::Path;
            let texto = "import QtQuick 2.15\n\nItem {\n    Column { id: c }\n}\n";
            let doc = parse(Path::new("a.qml"), texto).expect("parseia");
            let op = EditOp::InsertObject {
                parent: ObjectRef::parse("c"),
                index: 0,
                snippet: "Button {}".to_string(),
            };
            assert_eq!(apply(&doc, &op), Err(Error::TrechoInvalido));
        }

        /// `button1` ocupado pula para o `button2`; vazio começa no 1.
        #[test]
        fn proximo_id_livre() {
            use crate::qml_source::{parse, proximo_id};
            use std::path::Path;
            let texto = "import Lomiri.Components 1.3\n\nPage {\n    Button {\n        id: button1\n    }\n    Button {\n        id: button3\n    }\n}\n";
            let doc = parse(Path::new("a.qml"), texto).expect("parseia");
            assert_eq!(proximo_id(&doc, "button"), "button2");
            let vazio = "import Lomiri.Components 1.3\n\nPage {\n}\n";
            let doc_vazio = parse(Path::new("b.qml"), vazio).expect("parseia");
            assert_eq!(proximo_id(&doc_vazio, "button"), "button1");
        }
    }
}

/// Apaga um objeto e os comentários `//` colados acima dele.
pub mod delete_object {
    use super::{
        comentario_ou_vazio, fim_linha, inicio_linha, linha_anterior_vazia, pula_quebra, so_espaco,
    };
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, QmlDocument, TextPatch};

    /// Gera o patch de [`EditOp::DeleteObject`][super::EditOp::DeleteObject].
    ///
    /// Remove o membro inteiro (`header: PageHeader { … }` sai com o binding)
    /// com os comentários de linha colados acima, sem deixar linha em branco
    /// duplicada. Quando o objeto divide a linha com outro código, remove só
    /// o bloco.
    pub fn aplicar(doc: &QmlDocument, obj: &ObjectRef) -> Result<TextPatch, Error> {
        let alvo = obj.resolver(doc)?;
        let objeto = doc.objeto(alvo);
        let texto = &doc.text;
        let membro = objeto.member_span.clone();
        let linha_membro = inicio_linha(texto, membro.start);
        let linha_fim = fim_linha(texto, objeto.span.end);
        let prefixo = &texto[linha_membro..membro.start];
        let sufixo = &texto[objeto.span.end..linha_fim];
        // Membro sozinho na linha: some com ela (e o comentário junto).
        if so_espaco(prefixo) && comentario_ou_vazio(sufixo) {
            let mut inicio = linha_membro;
            while let Some(acima) = comentario_colado(texto, inicio) {
                inicio = acima;
            }
            let mut fim = pula_quebra(texto, linha_fim);
            // Em branco dos dois lados: come uma linha para não duplicar.
            if linha_anterior_vazia(texto, inicio) && proxima_linha_vazia(texto, fim) {
                fim = fim_proxima_linha(texto, fim);
            }
            return Ok(TextPatch::substituir(
                inicio..fim,
                texto[inicio..fim].to_string(),
                String::new(),
            ));
        }
        // Linha dividida com outro código: remove só o bloco.
        Ok(TextPatch::substituir(
            objeto.span.clone(),
            texto[objeto.span.clone()].to_string(),
            String::new(),
        ))
    }

    /// Início da linha de comentário `//` (ou `/* … */` simples) colada acima.
    pub(super) fn comentario_colado(texto: &str, inicio_linha_atual: usize) -> Option<usize> {
        if inicio_linha_atual == 0 {
            return None;
        }
        let fim_anterior = inicio_linha_atual - 1;
        let inicio_anterior = inicio_linha(texto, fim_anterior);
        let linha = texto[inicio_anterior..fim_anterior].trim();
        let colado = linha.starts_with("//") || (linha.starts_with("/*") && linha.ends_with("*/"));
        colado.then_some(inicio_anterior)
    }

    /// A próxima linha a partir da posição é em branco.
    fn proxima_linha_vazia(texto: &str, pos: usize) -> bool {
        let fim = fim_linha(texto, pos);
        texto[pos.min(texto.len())..fim].trim().is_empty()
    }

    /// Fim da próxima linha, com a quebra.
    fn fim_proxima_linha(texto: &str, pos: usize) -> usize {
        pula_quebra(texto, fim_linha(texto, pos))
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::golden;

        /// Golden files `delete-*`: meio, comentário colado e binding.
        #[test]
        fn golden_delete() {
            for caso in [
                "delete-meio",
                "delete-comentario",
                "delete-binding",
                "delete-crlf",
            ] {
                golden(caso);
            }
        }
    }
}

/// Move um objeto para outro (pai, índice), com os comentários colados.
///
/// Recorta o bloco inteiro (como o Delete) e insere no destino (como o
/// Insert, reindentado). Devolve um patch só, cobrindo origem e destino:
/// um gesto = um desfazer.
pub mod move_object {
    use super::{delete_object, fim_linha, inicio_linha, insert_object};
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, QmlDocument, TextPatch};

    /// Gera o patch de [`EditOp::MoveObject`][super::EditOp::MoveObject].
    ///
    /// O índice conta sem o próprio objeto (vale para o mesmo pai e para
    /// outro pai). Membro com rótulo (`header: X`) não muda de lugar:
    /// o rótulo só vale onde está.
    pub fn aplicar(
        doc: &QmlDocument,
        obj: &ObjectRef,
        new_parent: &ObjectRef,
        index: usize,
    ) -> Result<TextPatch, Error> {
        let alvo = obj.resolver(doc)?;
        if alvo == doc.root {
            return Err(Error::TrechoInvalido);
        }
        let objeto = doc.objeto(alvo);
        if objeto.member_span != objeto.span {
            return Err(Error::TrechoInvalido);
        }
        let destino = new_parent.resolver(doc)?;
        if destino == alvo
            || (doc.objeto(destino).span.start >= objeto.span.start
                && doc.objeto(destino).span.end <= objeto.span.end)
        {
            return Err(Error::IndiceInvalido(index));
        }
        // Posição do objeto no pai atual (para o índice e o ajuste de caminho).
        let caminho = caminho_ate(doc, alvo)?;
        let (prefixo_pai, posicao) = match caminho.split_last() {
            Some((pos, prefixo)) => (prefixo.to_vec(), *pos),
            None => return Err(Error::TrechoInvalido),
        };
        let pai_atual = {
            let mut id = doc.root;
            for i in &prefixo_pai {
                id = doc.objeto(id).children[*i];
            }
            id
        };
        if destino == pai_atual && index == posicao {
            let nulo = objeto.span.start;
            return Ok(TextPatch::substituir(
                nulo..nulo,
                String::new(),
                String::new(),
            ));
        }
        // Bloco que viaja: comentários colados + membro, sem a quebra final
        // e com o recuo relativo (o Insert reindenta a partir da coluna 0;
        // também normaliza o `\r` interno para o CRLF não duplicar).
        // Os separadores do destino vêm da lógica do Insert.
        let texto = &doc.text;
        let mut inicio = inicio_linha(texto, objeto.member_span.start);
        while let Some(acima) = delete_object::comentario_colado(texto, inicio) {
            inicio = acima;
        }
        let recuo_base: String = texto[inicio..]
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        let bloco = texto[inicio..fim_linha(texto, objeto.span.end)]
            .split('\n')
            .map(|linha| {
                linha
                    .strip_suffix('\r')
                    .unwrap_or(linha)
                    .strip_prefix(recuo_base.as_str())
                    .unwrap_or(linha)
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        // Recorta (lógica do Delete, com o acerto de linhas em branco).
        let recorte = delete_object::aplicar(doc, obj)?;
        let texto1 = recorte.aplicar(texto)?;
        let doc1 = crate::qml_source::parse(&doc.path, &texto1)?;
        // O recorte desloca os irmãos depois da posição: ajusta o caminho.
        let pai1: ObjectRef = match new_parent {
            ObjectRef::Id(_) => (*new_parent).clone(),
            ObjectRef::Path(niveis) => {
                let mut ajustado = niveis.clone();
                if ajustado.len() > prefixo_pai.len()
                    && ajustado[..prefixo_pai.len()] == prefixo_pai
                    && ajustado[prefixo_pai.len()] > posicao
                {
                    ajustado[prefixo_pai.len()] -= 1;
                }
                ObjectRef::Path(ajustado)
            }
        };
        // Insere no destino (lógica do Insert, já no texto sem o objeto).
        let insercao = insert_object::aplicar(&doc1, &pai1, index, &bloco)?;
        let texto2 = insercao.aplicar(&texto1)?;
        // Um patch só, da origem ao destino (coordenadas do texto original).
        // O vão cobre a inserção inteira, então o começo mapeia para o
        // lado pré-inserção e o fim para o pós-inserção, sem ambiguidade.
        let removidos = recorte.trecho.end - recorte.trecho.start;
        let para_origem = |p: usize| {
            if p <= recorte.trecho.start {
                p
            } else {
                p + removidos
            }
        };
        let comeco = recorte.trecho.start.min(para_origem(insercao.trecho.start));
        let fim = recorte.trecho.end.max(para_origem(insercao.trecho.end));
        let para_intermediario = |p: usize| {
            if p <= recorte.trecho.start {
                p
            } else {
                p - removidos
            }
        };
        let comeco_novo = para_intermediario(comeco);
        let fim_novo = para_intermediario(fim) - (insercao.trecho.end - insercao.trecho.start)
            + insercao.novo.len();
        Ok(TextPatch::substituir(
            comeco..fim,
            texto[comeco..fim].to_string(),
            texto2[comeco_novo..fim_novo].to_string(),
        ))
    }

    /// Caminho da raiz até o objeto (índices, sem a raiz).
    fn caminho_ate(doc: &QmlDocument, id: usize) -> Result<Vec<usize>, Error> {
        let mut rev = vec![id];
        loop {
            let Some(atual) = rev.last().copied() else {
                return Err(Error::TrechoInvalido);
            };
            if atual == doc.root {
                break;
            }
            let Some(pai) =
                (0..doc.objects.len()).find(|p| doc.objeto(*p).children.contains(&atual))
            else {
                return Err(Error::TrechoInvalido);
            };
            rev.push(pai);
        }
        rev.pop();
        let mut indices = Vec::new();
        let mut pai = doc.root;
        for filho in rev.iter().rev() {
            let Some(pos) = doc.objeto(pai).children.iter().position(|c| c == filho) else {
                return Err(Error::TrechoInvalido);
            };
            indices.push(pos);
            pai = *filho;
        }
        Ok(indices)
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::golden;

        /// Golden files `move-*`: mesmo pai, outro pai, comentário colado.
        #[test]
        fn golden_move() {
            for caso in ["move-mesmo-pai", "move-outro-pai", "move-comentario"] {
                golden(caso);
            }
        }

        /// Objeto órfão (fora da árvore) recusa sem pânico.
        #[test]
        fn caminho_quebrado_recusa() {
            use super::super::{apply, EditOp, ObjectRef};
            use crate::qml_source::document::Error;
            use crate::qml_source::parse;
            use std::path::Path;
            let texto =
                "import Lomiri.Components 1.3\n\nPage {\n    Column {\n        id: coluna\n    }\n}\n";
            let mut doc = parse(Path::new("a.qml"), texto).expect("parseia");
            let coluna = doc.por_id("coluna").expect("coluna existe");
            let raiz = doc.root;
            doc.objects[raiz].children.retain(|c| *c != coluna);
            let op = EditOp::MoveObject {
                obj: ObjectRef::Id("coluna".to_string()),
                new_parent: ObjectRef::parse("root"),
                index: 0,
            };
            assert_eq!(apply(&doc, &op), Err(Error::TrechoInvalido));
        }
    }
}

/// Troca o `id:` e as referências a ele no mesmo arquivo.
///
/// Varre os `identifier` com o nome antigo, exceto: dentro de `string` e
/// `comment`; chaves de binding (`text:`, `id:`); nomes de tipo, `import`,
/// propriedade, sinal, função e parâmetro; chamadas nuas (`foo(…)`).
/// Parâmetro de função com o mesmo nome sombreia: o corpo da função fica
/// intacto. Sem `id:`, adiciona (igual ao SetProperty).
pub mod rename_id {
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, QmlDocument, TextPatch};

    /// Gera o patch de [`EditOp::RenameId`][super::EditOp::RenameId].
    ///
    /// Sem `id:`, adiciona (igual ao SetProperty). Limite conhecido: não
    /// faz análise de escopo — parâmetro de `for` ou de sinal com o mesmo
    /// nome não é detectado (parâmetro de função é).
    pub fn aplicar(doc: &QmlDocument, obj: &ObjectRef, new_id: &str) -> Result<TextPatch, Error> {
        validar_novo_id(new_id)?;
        let alvo = obj.resolver(doc)?;
        let objeto = doc.objeto(alvo);
        let Some(antigo) = objeto.id.clone() else {
            return super::set_property::aplicar(doc, obj, "id", new_id);
        };
        if antigo == new_id {
            let nulo = objeto.span.start;
            return Ok(TextPatch::substituir(
                nulo..nulo,
                String::new(),
                String::new(),
            ));
        }
        if doc.por_id(new_id).is_some() {
            return Err(Error::IdInvalido(new_id.to_string()));
        }
        let faixas = ocorrencias(&doc.text, &antigo)?;
        let mut final_ = String::with_capacity(doc.text.len());
        let mut pos = 0;
        for faixa in &faixas {
            final_.push_str(
                doc.text
                    .get(pos..faixa.start)
                    .ok_or(Error::TrechoInvalido)?,
            );
            final_.push_str(new_id);
            pos = faixa.end;
        }
        final_.push_str(doc.text.get(pos..).ok_or(Error::TrechoInvalido)?);
        let comeco = faixas.first().map(|f| f.start).unwrap_or(0);
        let fim = faixas.last().map(|f| f.end).unwrap_or(0);
        let desloc = faixas.len() as isize * (new_id.len() as isize - antigo.len() as isize);
        let fim_novo = (fim as isize + desloc) as usize;
        Ok(TextPatch::substituir(
            comeco..fim,
            doc.text
                .get(comeco..fim)
                .ok_or(Error::TrechoInvalido)?
                .to_string(),
            final_
                .get(comeco..fim_novo)
                .ok_or(Error::TrechoInvalido)?
                .to_string(),
        ))
    }

    /// `id` QML: minúscula ou `_` abrindo, resto alfanumérico; `id` e
    /// `parent` reservados.
    fn validar_novo_id(new_id: &str) -> Result<(), Error> {
        let mut letras = new_id.chars();
        let abre = matches!(letras.next(), Some(c) if c == '_' || c.is_ascii_lowercase());
        let resto = letras.all(|c| c == '_' || c.is_ascii_alphanumeric());
        if !abre || !resto || ["id", "parent"].contains(&new_id) {
            return Err(Error::IdInvalido(new_id.to_string()));
        }
        Ok(())
    }

    /// Trechos de cada `identifier` == `antigo` que é referência ao id:
    /// fora de `string`/`comment`, fora de posições que declaram
    /// (chave de binding, tipo, propriedade, sinal, função, parâmetro,
    /// chamada nua) e fora de função sombreada pelo parâmetro.
    fn ocorrencias(texto: &str, antigo: &str) -> Result<Vec<std::ops::Range<usize>>, Error> {
        use tree_sitter::Parser;
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_qmljs::LANGUAGE.into())
            .map_err(|_| Error::GramaticaIndisponivel)?;
        let tree = parser
            .parse(texto, None)
            .ok_or(Error::GramaticaIndisponivel)?;
        let raiz = tree.root_node();
        let mut sombras = Vec::new();
        coletar_sombras(raiz, texto, antigo, &mut sombras);
        let mut faixas = Vec::new();
        coletar(raiz, texto, antigo, &sombras, &mut faixas)?;
        Ok(faixas)
    }

    /// Vãos das `function_declaration` com parâmetro == `antigo`.
    fn coletar_sombras(
        no: tree_sitter::Node,
        texto: &str,
        antigo: &str,
        sombras: &mut Vec<std::ops::Range<usize>>,
    ) {
        if no.kind() == "function_declaration" && declara_parametro(no, texto, antigo) {
            sombras.push(no.byte_range());
            return;
        }
        let mut cursor = no.walk();
        for filho in no.children(&mut cursor) {
            coletar_sombras(filho, texto, antigo, sombras);
        }
    }

    /// A função declara parâmetro com este nome (`formal_parameters`)?
    fn declara_parametro(no: tree_sitter::Node, texto: &str, antigo: &str) -> bool {
        let mut pilha = vec![no];
        while let Some(atual) = pilha.pop() {
            if atual.kind() == "formal_parameters" {
                return contem_identificador(atual, texto, antigo);
            }
            let mut cursor = atual.walk();
            pilha.extend(atual.children(&mut cursor));
        }
        false
    }

    /// Algum `identifier` com este texto na subárvore?
    fn contem_identificador(no: tree_sitter::Node, texto: &str, antigo: &str) -> bool {
        if no.kind() == "identifier" && texto.get(no.byte_range()) == Some(antigo) {
            return true;
        }
        let mut cursor = no.walk();
        for filho in no.children(&mut cursor) {
            if contem_identificador(filho, texto, antigo) {
                return true;
            }
        }
        false
    }

    /// Junta os `identifier` == `antigo` que são referência (pré-ordem).
    fn coletar(
        no: tree_sitter::Node,
        texto: &str,
        antigo: &str,
        sombras: &[std::ops::Range<usize>],
        faixas: &mut Vec<std::ops::Range<usize>>,
    ) -> Result<(), Error> {
        if no.kind() == "identifier"
            && texto.get(no.byte_range()) == Some(antigo)
            && !sombreado(no, sombras)
            && !declara(no)
        {
            let trecho = no.byte_range();
            if faixas
                .last()
                .is_none_or(|anterior: &std::ops::Range<usize>| anterior.end <= trecho.start)
            {
                faixas.push(trecho);
            }
        }
        let mut cursor = no.walk();
        for filho in no.children(&mut cursor) {
            coletar(filho, texto, antigo, sombras, faixas)?;
        }
        Ok(())
    }

    /// O nó está dentro de função sombreada pelo parâmetro?
    fn sombreado(no: tree_sitter::Node, sombras: &[std::ops::Range<usize>]) -> bool {
        let trecho = no.byte_range();
        sombras
            .iter()
            .any(|s| s.start <= trecho.start && trecho.end <= s.end)
    }

    /// O `identifier` declara algo (não é referência ao id)?
    fn declara(no: tree_sitter::Node) -> bool {
        if dentro_de(no, &["string", "string_fragment", "comment"]) {
            return true;
        }
        let Some(pai) = no.parent() else {
            return false;
        };
        let campo_nome = |tipo: &str, campo: &str| {
            pai.kind() == tipo
                && pai
                    .child_by_field_name(campo)
                    .is_some_and(|n| n.id() == no.id())
        };
        pai.kind() == "ui_binding"
            && pai
                .child_by_field_name("name")
                .is_some_and(|n| n.id() == no.id())
            || campo_nome("ui_object_definition", "type_name")
            || campo_nome("function_declaration", "name")
            || campo_nome("ui_property", "name")
            || campo_nome("ui_signal", "name")
            || matches!(
                pai.kind(),
                "required_parameter"
                    | "formal_parameters"
                    | "ui_signal_parameter"
                    | "ui_import"
                    | "nested_identifier"
            )
            || pai.kind() == "call_expression"
                && pai
                    .child_by_field_name("function")
                    .is_some_and(|n| n.id() == no.id())
    }

    /// Algum ancestral tem um destes tipos?
    fn dentro_de(mut no: tree_sitter::Node, tipos: &[&str]) -> bool {
        while let Some(pai) = no.parent() {
            if tipos.contains(&pai.kind()) {
                return true;
            }
            no = pai;
        }
        false
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::golden;

        /// Golden files `rename-*`: simples, cria-id e sombra de parâmetro.
        #[test]
        fn golden_rename() {
            for caso in ["rename-simples", "rename-cria-id", "rename-sombra"] {
                golden(caso);
            }
        }

        /// Duplicado, inválido e reservado recusam sem gravar.
        #[test]
        fn renomear_recusas() {
            use super::super::tests::operacao;
            use super::super::{apply, EditOp, ObjectRef};
            use crate::qml_source::document::Error;
            use crate::qml_source::parse;
            use std::path::{Path, PathBuf};
            let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures/edit/rename-duplicado-recusa");
            let texto = std::fs::read_to_string(base.join("antes.qml")).expect("antes legível");
            let op_json = std::fs::read_to_string(base.join("op.json")).expect("op legível");
            let doc = parse(Path::new("a.qml"), &texto).expect("parseia");
            let op = operacao(&op_json, &doc);
            assert_eq!(
                apply(&doc, &op),
                Err(Error::IdInvalido("pagina".to_string()))
            );
            for novo in ["1abc", "parent", "id", "com espaco"] {
                let op = EditOp::RenameId {
                    obj: ObjectRef::parse("entrar"),
                    new_id: novo.to_string(),
                };
                assert!(
                    matches!(apply(&doc, &op), Err(Error::IdInvalido(_))),
                    "{novo} recusa"
                );
            }
        }
    }
}

/// Troca o nome de uma propriedade (`old` → `new`).
pub mod rename_property {
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, Property, QmlDocument, TextPatch};

    /// Gera o patch de
    /// [`EditOp::RenameProperty`][super::EditOp::RenameProperty].
    ///
    /// Troca só o nome declarado: no binding o `name_span` inteiro; na
    /// declaração (`property … nome:` ou `readonly …`), o identificador
    /// antes do `:`. Valor, posição e comentários ficam onde estão.
    pub fn aplicar(
        doc: &QmlDocument,
        obj: &ObjectRef,
        old: &str,
        new: &str,
    ) -> Result<TextPatch, Error> {
        validar_nome(new)?;
        let alvo = obj.resolver(doc)?;
        let objeto = doc.objeto(alvo);
        let prop = objeto
            .props
            .iter()
            .find(|p| p.name == old)
            .ok_or_else(|| Error::PropriedadeAusente(old.to_string()))?;
        if objeto.props.iter().any(|p| p.name == new) {
            return Err(Error::NomeInvalido(new.to_string()));
        }
        let faixa = faixa_nome(&doc.text, prop, old)?;
        Ok(TextPatch::substituir(
            faixa,
            old.to_string(),
            new.to_string(),
        ))
    }

    /// Nome de propriedade QML: minúscula ou `_` abrindo, resto
    /// alfanumérico; `id` é reservado (viraria identidade).
    fn validar_nome(nome: &str) -> Result<(), Error> {
        let mut letras = nome.chars();
        let abre = matches!(letras.next(), Some(c) if c == '_' || c.is_ascii_lowercase());
        let resto = letras.all(|c| c == '_' || c.is_ascii_alphanumeric());
        if !abre || !resto || nome == "id" {
            return Err(Error::NomeInvalido(nome.to_string()));
        }
        Ok(())
    }

    /// Faixa exata do nome: o `name_span` no binding; na declaração, o
    /// último identificador antes do `:` dentro do trecho.
    fn faixa_nome(
        texto: &str,
        prop: &Property,
        old: &str,
    ) -> Result<std::ops::Range<usize>, Error> {
        if texto.get(prop.name_span.clone()) == Some(old) {
            return Ok(prop.name_span.clone());
        }
        let decl = texto
            .get(prop.name_span.clone())
            .ok_or(Error::TrechoInvalido)?;
        let dois = decl.find(':').ok_or(Error::TrechoInvalido)?;
        let antes = decl[..dois].trim_end();
        let mut ini = antes.len();
        while ini > 0
            && (antes.as_bytes()[ini - 1].is_ascii_alphanumeric()
                || antes.as_bytes()[ini - 1] == b'_')
        {
            ini -= 1;
        }
        if &antes[ini..] != old {
            return Err(Error::TrechoInvalido);
        }
        Ok(prop.name_span.start + ini..prop.name_span.start + antes.len())
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::golden;

        /// Golden files `rename-prop-*`: binding, declarado e CRLF.
        #[test]
        fn golden_rename_prop() {
            for caso in [
                "rename-prop-simples",
                "rename-prop-declarada",
                "rename-prop-crlf",
            ] {
                golden(caso);
            }
        }

        /// Ausente, inválido e duplicado recusam sem gravar.
        #[test]
        fn renomear_prop_recusas() {
            use super::super::tests::operacao;
            use super::super::{apply, EditOp, ObjectRef};
            use crate::qml_source::document::Error;
            use crate::qml_source::parse;
            use std::path::{Path, PathBuf};
            let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures/edit/rename-prop-simples");
            let texto = std::fs::read_to_string(base.join("antes.qml")).expect("antes legível");
            let doc = parse(Path::new("a.qml"), &texto).expect("parseia");
            let op = operacao(
                "{\"op\": \"rename-prop\", \"alvo\": \"entrar\", \"nome\": \"texto\", \"novo\": \"rotulo\"}",
                &doc,
            );
            assert!(matches!(
                apply(&doc, &op),
                Err(Error::PropriedadeAusente(_))
            ));
            for novo in ["1abc", "Com Maiuscula", "id", "com espaco"] {
                let op = EditOp::RenameProperty {
                    obj: ObjectRef::parse("entrar"),
                    old: "text".to_string(),
                    new: novo.to_string(),
                };
                assert!(
                    matches!(apply(&doc, &op), Err(Error::NomeInvalido(_))),
                    "{novo} recusa"
                );
            }
            let op = EditOp::RenameProperty {
                obj: ObjectRef::parse("entrar"),
                old: "text".to_string(),
                new: "color".to_string(),
            };
            assert!(matches!(apply(&doc, &op), Err(Error::NomeInvalido(_))));
        }
    }
}

/// Troca o código de um handler, ou o tira.
pub mod replace_handler {
    use super::remove_property::remover_membro;
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, QmlDocument, TextPatch};

    /// Gera o patch de [`EditOp::ReplaceHandler`][super::EditOp::ReplaceHandler].
    ///
    /// Com `codigo`, troca só o valor do handler. Sem ele, tira a linha
    /// `sinal: valor` inteira (como o RemoveProperty).
    pub fn aplicar(
        doc: &QmlDocument,
        obj: &ObjectRef,
        sinal: &str,
        codigo: Option<&str>,
    ) -> Result<TextPatch, Error> {
        let alvo = obj.resolver(doc)?;
        let handler = doc
            .objeto(alvo)
            .handlers
            .iter()
            .find(|h| h.signal == sinal)
            .ok_or_else(|| Error::PropriedadeAusente(sinal.to_string()))?;
        if let Some(novo) = codigo {
            return Ok(TextPatch::substituir(
                handler.span.clone(),
                handler.code.clone(),
                novo.to_string(),
            ));
        }
        // O nome vem antes do valor: `onClicked` + espaços + `:` + espaços.
        let texto = &doc.text;
        let antes = texto
            .get(..handler.span.start)
            .ok_or(Error::TrechoInvalido)?
            .trim_end();
        let antes = antes.strip_suffix(':').ok_or(Error::TrechoInvalido)?.trim_end();
        let nome_ini = antes
            .len()
            .checked_sub(sinal.len())
            .filter(|i| antes.get(*i..) == Some(sinal))
            .ok_or(Error::TrechoInvalido)?;
        Ok(remover_membro(texto, nome_ini, handler.span.end))
    }

    #[cfg(test)]
    mod tests {
        use crate::qml_source::{apply, parse, EditOp, ObjectRef};
        use std::path::Path;

        fn rodar(texto: &str, codigo: Option<&str>) -> Result<String, String> {
            let doc = parse(Path::new("a.qml"), texto).map_err(|e| e.to_string())?;
            let op = EditOp::ReplaceHandler {
                obj: ObjectRef::Id("b".to_string()),
                signal: "onClicked".to_string(),
                code: codigo.map(str::to_string),
            };
            let patch = apply(&doc, &op).map_err(|e| e.to_string())?;
            let novo = patch.aplicar(&doc.text).map_err(|e| e.to_string())?;
            parse(Path::new("a.qml"), &novo).map_err(|e| format!("relê: {e}"))?;
            Ok(novo)
        }

        const BLOCO: &str = "Item {\n    Button {\n        id: b\n        onClicked: {\n            a()\n            pageStack.push(Qt.resolvedUrl(\"X.qml\"))\n        }\n        text: \"ok\"\n    }\n}\n";

        /// Troca só o valor do handler; o resto do arquivo não muda um byte.
        #[test]
        fn troca_o_valor() {
            let novo = rodar(BLOCO, Some("{\n            a()\n        }")).expect("troca");
            assert_eq!(
                novo,
                "Item {\n    Button {\n        id: b\n        onClicked: {\n            a()\n        }\n        text: \"ok\"\n    }\n}\n"
            );
        }

        /// Sem código, a linha do handler some inteira (bloco de várias linhas).
        #[test]
        fn tira_o_handler_em_bloco() {
            let novo = rodar(BLOCO, None).expect("tira");
            assert_eq!(novo, "Item {\n    Button {\n        id: b\n        text: \"ok\"\n    }\n}\n");
        }

        /// Handler de uma linha, em objeto de uma linha só: sai o segmento.
        #[test]
        fn tira_o_handler_em_linha_so() {
            let novo = rodar("Item {\n    Button { id: b; onClicked: a(); text: \"ok\" }\n}\n", None).expect("tira");
            assert_eq!(novo, "Item {\n    Button { id: b; text: \"ok\" }\n}\n");
        }

        /// Handler que não existe é erro, nunca apaga outra coisa.
        #[test]
        fn handler_ausente_erra() {
            let texto = "Item {\n    Button {\n        id: b\n    }\n}\n";
            assert!(rodar(texto, None).is_err());
            assert!(rodar(texto, Some("{}")).is_err());
        }
    }
}

/// Cria `sinal: { … }` ou completa o bloco existente.
///
/// Handler novo entra depois do último membro (propriedade, handler ou
/// `id:`), em bloco. Bloco existente ganha a linha antes do `}`.
/// Expressão (`onClicked: print(x)`) vira bloco preservando a linha.
pub mod set_handler {
    use crate::qml_source::document::Error;
    use crate::qml_source::{ObjectRef, QmlDocument, TextPatch};

    /// Gera o patch de [`EditOp::SetHandler`][super::EditOp::SetHandler].
    pub fn aplicar(
        doc: &QmlDocument,
        obj: &ObjectRef,
        signal: &str,
        code: &str,
    ) -> Result<TextPatch, Error> {
        use super::{abre_chave, fim_linha, inicio_linha, quebra, recuo_linha, unidade_recuo};
        let alvo = obj.resolver(doc)?;
        let objeto = doc.objeto(alvo);
        let texto = &doc.text;
        let fim = quebra(texto);
        // Handler existe: completa o bloco ou converte a expressão.
        if let Some(handler) = objeto.handlers.iter().find(|h| h.signal == signal) {
            let membro = recuo_linha(texto, handler.span.start);
            let corpo = format!("{membro}{}", unidade_recuo(&membro));
            if handler.code.trim_start().starts_with('{') {
                let fecha = handler.span.end - 1;
                if texto.get(fecha..).is_none_or(|r| !r.starts_with('}')) {
                    return Err(Error::TrechoInvalido);
                }
                let linha = inicio_linha(texto, fecha);
                // O `}` sozinho na linha já deixa o `\n`; só o `}` grudado
                // no código precisa da quebra.
                if texto.get(linha..fecha).is_some_and(|t| t.trim().is_empty()) {
                    let antigo = texto.get(linha..fecha).unwrap_or("").to_string();
                    return Ok(TextPatch::substituir(
                        linha..fecha,
                        antigo,
                        format!("{corpo}{code}{fim}{membro}"),
                    ));
                }
                return Ok(TextPatch::substituir(
                    fecha..fecha,
                    String::new(),
                    format!("{fim}{corpo}{code}{fim}{membro}"),
                ));
            }
            return Ok(TextPatch::substituir(
                handler.span.clone(),
                handler.code.clone(),
                format!(
                    "{{{fim}{corpo}{}{fim}{corpo}{code}{fim}{membro}}}",
                    handler.code,
                ),
            ));
        }
        // Handler novo: depois do último membro (propriedade, handler ou `id:`).
        let ancora = objeto
            .props
            .last()
            .map(|p| p.span.clone())
            .into_iter()
            .chain(objeto.handlers.last().map(|h| h.span.clone()))
            .chain(objeto.id_span.clone())
            .max_by_key(|t| t.end);
        let bloco = |recuo: &str| {
            let corpo = format!("{recuo}{}", unidade_recuo(recuo));
            format!("{signal}: {{{fim}{corpo}{code}{fim}{recuo}}}")
        };
        if let Some(ancora) = ancora {
            if objeto.span.end <= fim_linha(texto, ancora.end) {
                return Ok(TextPatch::substituir(
                    ancora.end..ancora.end,
                    String::new(),
                    format!("; {signal}: {{{code}}}"),
                ));
            }
            let recuo = recuo_linha(texto, ancora.start);
            return Ok(TextPatch::substituir(
                fim_linha(texto, ancora.end)..fim_linha(texto, ancora.end),
                String::new(),
                format!("{fim}{recuo}{}", bloco(&recuo)),
            ));
        }
        // Sem membros: espelha o SetProperty (uma linha vira `;`, vazio expande).
        let abre = abre_chave(texto, objeto.span.start + objeto.type_name.len())?;
        if fim_linha(texto, abre) >= objeto.span.end {
            return Ok(TextPatch::substituir(
                abre + 1..abre + 1,
                String::new(),
                format!(" {signal}: {{{code}}};"),
            ));
        }
        let unidade = unidade_recuo(&objeto.indent);
        let recuo = objeto
            .children
            .first()
            .map(|filho| doc.objeto(*filho).indent.clone())
            .unwrap_or_else(|| format!("{}{unidade}", objeto.indent));
        Ok(TextPatch::substituir(
            abre + 1..abre + 1,
            String::new(),
            format!("{fim}{recuo}{}", bloco(&recuo)),
        ))
    }

    #[cfg(test)]
    mod tests {
        use super::super::tests::golden;

        /// Golden files `handler-*`: novo, completa, navegar e voltar.
        #[test]
        fn golden_handler() {
            for caso in [
                "handler-novo",
                "handler-completa",
                "handler-navegar",
                "handler-voltar",
            ] {
                golden(caso);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{apply, EditOp, ObjectRef};
    use crate::qml_source::document::Error;
    use crate::qml_source::{parse, QmlDocument};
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

    /// Código da função: literal, navegar (`push`) ou voltar (`pop`).
    fn codigo_funcao(op: &serde_json::Value) -> String {
        if let Some(codigo) = op.get("codigo").and_then(|v| v.as_str()) {
            return codigo.to_string();
        }
        if let Some(pagina) = op.get("navegar_para").and_then(|v| v.as_str()) {
            let pagina = pagina.strip_suffix(".qml").unwrap_or(pagina);
            return format!("pageStack.push(Qt.resolvedUrl(\"{pagina}.qml\"))");
        }
        if op.get("voltar").and_then(|v| v.as_bool()).unwrap_or(false) {
            return "pageStack.pop()".to_string();
        }
        panic!("handler sem codigo, navegar_para ou voltar");
    }

    /// Monta o `EditOp` do `op.json` do caso.
    pub(super) fn operacao(op_json: &str, doc: &QmlDocument) -> EditOp {
        let op: serde_json::Value = serde_json::from_str(op_json).expect("op.json é JSON válido");
        let alvo = ObjectRef::parse(op["alvo"].as_str().expect("alvo é texto"));
        match op["op"].as_str().expect("op é texto") {
            "set-prop" => EditOp::SetProperty {
                obj: alvo,
                name: op["nome"].as_str().expect("nome é texto").to_string(),
                value: op["valor"].as_str().expect("valor é texto").to_string(),
            },
            "remove-prop" => EditOp::RemoveProperty {
                obj: alvo,
                name: op["nome"].as_str().expect("nome é texto").to_string(),
            },
            "insert" => EditOp::InsertObject {
                parent: alvo,
                index: op["index"].as_u64().expect("index é número") as usize,
                snippet: snippet_componente(
                    doc,
                    op["component"].as_str().expect("component é texto"),
                ),
            },
            "delete" => EditOp::DeleteObject { obj: alvo },
            "move" => EditOp::MoveObject {
                obj: alvo,
                new_parent: ObjectRef::parse(op["pai"].as_str().expect("pai é texto")),
                index: op["index"].as_u64().expect("index é número") as usize,
            },
            "rename" => EditOp::RenameId {
                obj: alvo,
                new_id: op["novo"].as_str().expect("novo é texto").to_string(),
            },
            "rename-prop" => EditOp::RenameProperty {
                obj: alvo,
                old: op["nome"].as_str().expect("nome é texto").to_string(),
                new: op["novo"].as_str().expect("novo é texto").to_string(),
            },
            "handler" => EditOp::SetHandler {
                obj: alvo,
                signal: op["sinal"].as_str().expect("sinal é texto").to_string(),
                code: codigo_funcao(&op),
            },
            outra => panic!("op desconhecida: {outra}"),
        }
    }

    /// Carrega o bloco do catálogo (`catalog/<componente>.toml`, na raiz do
    /// repositório) e resolve `${id}` (igual à CLI).
    fn snippet_componente(doc: &QmlDocument, componente: &str) -> String {
        use crate::qml_source::proximo_id;
        let caminho = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog")
            .join(format!("{componente}.toml"));
        let texto = std::fs::read_to_string(&caminho).expect("catalog/<componente>.toml legível");
        let valor: toml::Value = toml::from_str(&texto).expect("catálogo é TOML válido");
        let tipo = valor
            .get("type")
            .and_then(|v| v.as_str())
            .expect("catálogo tem type");
        let molde = valor
            .get("insert")
            .and_then(|v| v.as_str())
            .expect("catálogo tem insert");
        molde.replace("${id}", &proximo_id(doc, &tipo.to_lowercase()))
    }

    /// Roda um caso golden: aplica, confere byte a byte, desfaz, confere o
    /// invariante (nada muda fora do trecho) e relê o resultado.
    pub(super) fn golden(caso_nome: &str) {
        let (caminho, antes, op_json, depois_esperado) = caso(caso_nome);
        let doc = parse(&caminho, &antes).expect("antes.qml parseia");
        let op = operacao(&op_json, &doc);
        let patch = apply(&doc, &op).expect("operação aplica");
        let depois = patch.aplicar(&antes).expect("patch aplica");
        assert_eq!(depois, depois_esperado, "{caso_nome}: depois byte a byte");
        parse(&caminho, &depois).expect("resultado relê sem erro");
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

    /// Molde do catálogo com `${id}` resolvido; componente ausente erra.
    #[test]
    fn snippet_do_catalogo() {
        use crate::qml_source::parse;
        use std::path::PathBuf;
        let catalogo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
        let texto = "import QtQuick 2.15\n\nColumn {\n}\n";
        let doc = parse(Path::new("a.qml"), texto).expect("parseia");
        let bloco =
            crate::catalog::snippet_catalogo(&catalogo, &doc, "Button").expect("Button existe");
        assert!(bloco.contains("id: button1"), "bloco: {bloco}");
        assert!(bloco.contains("Button {"), "bloco: {bloco}");
        assert_eq!(
            crate::catalog::snippet_catalogo(&catalogo, &doc, "Inexistente"),
            Err(Error::Catalogo("Inexistente".to_string()))
        );
    }

    /// Valor que deixaria o arquivo inválido (`#E95420` sem aspas) é recusado.
    #[test]
    fn edicao_que_nao_rele_recusa() {
        let texto = "import QtQuick 2.15\n\nItem {\n    id: a\n    color: \"red\"\n}\n";
        let doc = parse(Path::new("a.qml"), texto).expect("parseia");
        let op = EditOp::SetProperty {
            obj: ObjectRef::parse("a"),
            name: "color".to_string(),
            value: "#E95420".to_string(),
        };
        assert!(
            matches!(apply(&doc, &op), Err(Error::EdicaoInvalida { line: 5, .. })),
            "{:?}",
            apply(&doc, &op)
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
