//! Leitura de QML para o Designer: [`document`] com os tipos e [`parse`] com a leitura.
//!
//! As edições (`EditOp` → patch mínimo) moram aqui ao lado.

mod document;
mod edit;
mod historico;
mod instrument;
mod parse;
mod patch;
mod soltar;
mod storyboard;
mod style_rules;

pub use document::{
    Declaracao, Error, Handler, Import, ObjectId, Property, QmlDocument, QmlObject, ValueKind,
};
pub use edit::{apply, proximo_id, EditOp, ObjectRef};
pub use historico::Historico;
pub use instrument::{chave_do_objeto, instrumentar_com_dica, marcavel, rotulo, Instrumentado, ItemInstrumentado};
pub use parse::parse;
pub use patch::TextPatch;
pub use soltar::{indice, Alvo};
mod navegacao;
pub use navegacao::{destino_do_push, navegacao_da_linha, ramos_do_handler, se_da_linha, senao_da_linha, Condicao, Nav, Ramo};
pub use storyboard::{
    destinos_brutos, destinos_no_texto, destinos_push, montar as montar_storyboard, Alerta as AlertaMapa, Mapa as MapaStoryboard, No as NoMapa, Volta as VoltaMapa,
    Seta as SetaMapa,
};
pub use style_rules::{verificar, verificar_com_destaques, Aviso};

