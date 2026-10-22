//! Leitura de QML para o Designer: [`document`] com os tipos e [`parse`] com a leitura.
//!
//! A partir da T3, as edições (`EditOp` → patch mínimo) moram aqui ao lado.

mod document;
mod edit;
mod parse;
mod patch;

pub use document::{Error, Handler, Import, ObjectId, Property, QmlDocument, QmlObject, ValueKind};
pub use edit::{apply, proximo_id, EditOp, ObjectRef};
pub use parse::parse;
pub use patch::TextPatch;
