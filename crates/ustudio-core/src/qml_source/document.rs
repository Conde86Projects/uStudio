//! Documento QML: o `.qml` lido com a posição exata de cada objeto,
//! propriedade e handler.
//!
//! Todo trecho (`span`) é um intervalo de bytes no [`QmlDocument::text`];
//! fatiar o texto pelo trecho devolve exatamente o código original.

use std::ops::Range;
use std::path::PathBuf;

/// Id de um objeto: o índice dele em [`QmlDocument::objects`].
pub type ObjectId = usize;

/// Um arquivo `.qml` lido: imports, objetos em pré-ordem e o texto original.
#[derive(Debug, PartialEq)]
pub struct QmlDocument {
    /// Caminho do arquivo no disco (só referência; leitura é de quem chama).
    pub path: PathBuf,
    /// Conteúdo exato do arquivo; todos os `span` apontam para cá.
    pub text: String,
    /// Imports na ordem do arquivo.
    pub imports: Vec<Import>,
    /// Objeto raiz (o `Page { … }` do arquivo).
    pub root: ObjectId,
    /// Todos os objetos em pré-ordem; o pai sempre vem antes dos filhos.
    pub objects: Vec<QmlObject>,
    /// `property tipo nome[: valor]` da raiz (com ou sem valor), na ordem do
    /// arquivo; o painel do Designer usa para as propriedades próprias
    /// dos componentes.
    pub declaracoes: Vec<Declaracao>,
}

/// Uma `property tipo nome: valor` declarada na raiz.
#[derive(Debug, PartialEq)]
pub struct Declaracao {
    /// Tipo declarado (`string`, `color`, `bool`, `int`, `real`, …).
    pub tipo: String,
    /// Nome da propriedade.
    pub nome: String,
    /// Texto exato do valor padrão (`""` quando a declaração não tem).
    pub padrao: String,
}

/// Um `Tipo { … }` do arquivo.
#[derive(Debug, PartialEq)]
pub struct QmlObject {
    /// Nome do tipo (`Button`, `Column`, …), como escrito no código.
    pub type_name: String,
    /// Valor do `id:` (ausente quando o objeto não tem id).
    pub id: Option<String>,
    /// Bytes do membro `id: nome` (ausente sem id); âncora das propriedades novas.
    pub id_span: Option<Range<usize>>,
    /// Bytes do bloco inteiro (`Button { … }`), do tipo ao `}` final.
    pub span: Range<usize>,
    /// Trecho do membro que introduziu o objeto: a definição direta ou o
    /// binding inteiro (`header: PageHeader { … }`); para apagar (T4).
    pub member_span: Range<usize>,
    /// Propriedades (`color: …`), sem o `id:` (que vira [`QmlObject::id`]).
    pub props: Vec<Property>,
    /// Handlers (`onClicked: …`, `function onFoo() …`).
    pub handlers: Vec<Handler>,
    /// Filhos na ordem do código (objetos aninhados e `prop: Tipo { … }`).
    pub children: Vec<ObjectId>,
    /// Recuo da linha do objeto (espaços/tabs), usado nas inserções.
    pub indent: String,
}

/// Uma propriedade (`nome: valor` ou `property tipo nome: valor`).
#[derive(Debug, PartialEq)]
pub struct Property {
    /// Nome como escrito (`color`, `anchors.fill`, `title.text`).
    pub name: String,
    /// Trecho de referência na linha: o nome (`cor:`) ou a declaração inteira
    /// (`property alias cor: …`); para operações de linha (T3+).
    pub name_span: Range<usize>,
    /// Como o painel do Designer deve tratar o valor.
    pub kind: ValueKind,
    /// Texto exato do valor (== `text[span]`, sem comentários ao redor).
    pub text: String,
    /// Bytes do valor no arquivo.
    pub span: Range<usize>,
}

/// Como o painel do Designer trata um valor ([`designer.md` §2.3](../doc/designer.md)).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum ValueKind {
    /// Texto, número, cor hexadecimal, booleano ou nulo (`"Entrar"`, `12`).
    Literal,
    /// Medida em grid units (`units.gu(2)`, `units.dp(1)`).
    Gu,
    /// Papel do tema ou cor nomeada (`theme.palette.normal.positive`).
    PaletteRole,
    /// Qualquer outra expressão (chamada, ternário, acesso): só leitura.
    Expression,
}

/// Um handler de sinal (`onClicked: …` ou `function onFoo() …`).
#[derive(Debug, PartialEq)]
pub struct Handler {
    /// Nome do handler (`onClicked`).
    pub signal: String,
    /// Código exato (== `text[span]`).
    pub code: String,
    /// Bytes do valor (expressão) ou do corpo (bloco `{ … }`).
    pub span: Range<usize>,
}

/// Um `import` do arquivo.
#[derive(Debug, PartialEq)]
pub struct Import {
    /// Fonte (`QtQuick`, `Lomiri.Components`, `"StayAwake.js"` sem aspas).
    pub source: String,
    /// Versão (`2.15`, `1.3`), quando escrita.
    pub version: Option<String>,
    /// Apelido (`as Foo`), quando escrito.
    pub alias: Option<String>,
}

/// Erro de leitura, com mensagem pronta para o usuário.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum Error {
    /// O tree-sitter achou erro; linha e coluna 1-based do primeiro problema.
    #[error("erro de sintaxe na linha {line}, coluna {column}")]
    Sintaxe {
        /// Linha 1-based do primeiro nó com erro.
        line: usize,
        /// Coluna 1-based (em caracteres) do primeiro nó com erro.
        column: usize,
    },
    /// O arquivo parseou mas não tem um `Tipo { … }` raiz.
    #[error("arquivo sem objeto raiz")]
    SemRaiz,
    /// A gramática não carregou ou o parser falhou (não é erro no código).
    #[error("gramática QML indisponível")]
    GramaticaIndisponivel,
    /// Trecho interno fora dos limites do texto (não é erro no código).
    #[error("trecho interno inválido")]
    TrechoInvalido,
    /// O `id:` ou caminho não aponta para nenhum objeto.
    #[error("objeto não achado: {0}")]
    ObjetoNaoAchado(String),
    /// Remover ou trocar o quê, se a propriedade não existe no objeto.
    #[error("propriedade ausente: {0}")]
    PropriedadeAusente(String),
    /// O texto mudou desde a leitura; o patch não confere mais.
    #[error("o arquivo mudou durante a edição")]
    TextoDivergiu,
    /// Posição de inserção fora da faixa de filhos do pai.
    #[error("posição inválida: {0}")]
    IndiceInvalido(usize),
    /// A edição deixaria o arquivo sem reler (valor inválido, por exemplo).
    #[error("a edição deixaria o arquivo inválido na linha {line}, coluna {column}")]
    EdicaoInvalida {
        /// Linha 1-based do primeiro problema no resultado.
        line: usize,
        /// Coluna 1-based (em caracteres) do primeiro problema no resultado.
        column: usize,
    },
    /// Componente fora do catálogo (falta o `.toml` ou o molde `insert`).
    #[error("componente fora do catálogo: {0}")]
    Catalogo(String),
    /// Novo `id:` inválido, duplicado ou reservado.
    #[error("id inválido: {0}")]
    IdInvalido(String),
    /// Novo nome de propriedade inválido, duplicado ou reservado.
    #[error("nome inválido: {0}")]
    NomeInvalido(String),
}

impl QmlDocument {
    /// Pega um objeto pelo id.
    #[must_use]
    pub fn objeto(&self, id: ObjectId) -> &QmlObject {
        &self.objects[id]
    }

    /// Pega um objeto pelo id, para editar (uso interno do parser e T3+).
    pub(crate) fn objeto_mut(&mut self, id: ObjectId) -> &mut QmlObject {
        &mut self.objects[id]
    }

    /// Acha um objeto pelo `id:` (o primeiro, que é o único válido em QML).
    #[must_use]
    pub fn por_id(&self, id: &str) -> Option<ObjectId> {
        self.objects
            .iter()
            .position(|objeto| objeto.id.as_deref() == Some(id))
    }

    /// Referência ao objeto: `Id` quando tem `id:`, senão o caminho.
    #[must_use]
    pub fn referencia(&self, id: ObjectId) -> crate::qml_source::ObjectRef {
        use crate::qml_source::ObjectRef;
        if let Some(nome) = self.objeto(id).id.clone() {
            return ObjectRef::Id(nome);
        }
        self.caminho(id)
    }

    /// Referência sempre pela posição (`root/0/1`), mesmo com `id:`: vale
    /// quando o mesmo id aparece duas vezes por um instante (envolver uma
    /// peça põe a cópia dela dentro do contêiner antes de tirar a original).
    #[must_use]
    pub fn caminho(&self, id: ObjectId) -> crate::qml_source::ObjectRef {
        use crate::qml_source::ObjectRef;
        let mut rev = vec![id];
        loop {
            let Some(atual) = rev.last().copied() else {
                return ObjectRef::Path(vec![]);
            };
            if atual == self.root {
                break;
            }
            match (0..self.objects.len()).find(|p| self.objeto(*p).children.contains(&atual)) {
                Some(pai) => rev.push(pai),
                None => return ObjectRef::Path(vec![]),
            }
        }
        rev.pop();
        let mut indices = Vec::new();
        let mut pai = self.root;
        for filho in rev.iter().rev() {
            match self.objeto(pai).children.iter().position(|c| c == filho) {
                Some(pos) => {
                    indices.push(pos);
                    pai = *filho;
                }
                None => return ObjectRef::Path(vec![]),
            }
        }
        ObjectRef::Path(indices)
    }

    /// Linha 1-based de um deslocamento em bytes.
    #[must_use]
    pub fn linha(&self, desloc: usize) -> usize {
        linha_coluna(&self.text, desloc).0
    }
}

/// Linha e coluna 1-based (coluna em caracteres) de um deslocamento em bytes.
pub(crate) fn linha_coluna(text: &str, desloc: usize) -> (usize, usize) {
    let ate = text.floor_char_boundary(desloc.min(text.len()));
    let antes = &text[..ate];
    let linha = antes.bytes().filter(|&b| b == b'\n').count() + 1;
    let inicio = antes.rfind('\n').map_or(0, |pos| pos + 1);
    let coluna = antes[inicio..].chars().count() + 1;
    (linha, coluna)
}
