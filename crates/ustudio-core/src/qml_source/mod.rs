//! Leitura de QML para o Designer: [`document`] com os tipos e [`parse`] com a leitura.
//!
//! A partir da T3, as edições (`EditOp` → patch mínimo) moram aqui ao lado.

mod document;
mod edit;
mod historico;
mod instrument;
mod parse;
mod patch;
mod soltar;
mod storyboard;
mod style_rules;

pub use crate::catalog::{marcavel, snippet_catalogo};
pub use document::{
    Declaracao, Error, Handler, Import, ObjectId, Property, QmlDocument, QmlObject, ValueKind,
};
pub use edit::{apply, proximo_id, EditOp, ObjectRef};
pub use historico::Historico;
pub use instrument::{instrumentar, instrumentar_com_dica, rotulo, Instrumentado, ItemInstrumentado};
pub use parse::parse;
pub use patch::TextPatch;
pub use soltar::{indice, Alvo};
pub use storyboard::{
    montar as montar_storyboard, Alerta as AlertaMapa, Mapa as MapaStoryboard, No as NoMapa,
    Seta as SetaMapa,
};
pub use style_rules::{verificar, verificar_com_destaques, Aviso};
