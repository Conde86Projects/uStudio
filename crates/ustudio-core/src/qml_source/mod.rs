//! Leitura de QML para o Designer: [`document`] com os tipos e [`parse`] com a leitura.
//!
//! A partir da T3, as edições (`EditOp` → patch mínimo) moram aqui ao lado.

mod document;
mod edit;
mod instrument;
mod parse;
mod patch;

pub use document::{Error, Handler, Import, ObjectId, Property, QmlDocument, QmlObject, ValueKind};
pub use edit::{apply, proximo_id, snippet_catalogo, EditOp, ObjectRef};
pub use instrument::{instrumentar, marcavel, rotulo, Instrumentado, ItemInstrumentado};
pub use parse::parse;
pub use patch::TextPatch;
