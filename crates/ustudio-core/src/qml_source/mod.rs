//! Leitura de QML para o Designer: [`document`] com os tipos e [`parse`] com a leitura.
//!
//! A partir da T3, as edições (`EditOp` → patch mínimo) moram aqui ao lado.

mod document;
mod parse;

pub use document::{Error, Handler, Import, ObjectId, Property, QmlDocument, QmlObject, ValueKind};
pub use parse::parse;
