//! Núcleo do uStudio: edição de QML, catálogo, verificador, VM e build.
//!
//! Trilha C (T2+): [`qml_source`] lê o `.qml` para o Documento QML.

pub mod ambiente;
pub mod arquivo;
pub mod catalog;
pub mod chave_ssh;
pub mod convidado;
pub mod dispositivos;
pub mod destacar;
pub mod loja;
pub mod perfis;
pub mod preparar;
pub mod processos;
pub mod sistema;
pub mod traducao;
pub mod versoes_ut;
pub mod projeto;
pub mod qml_source;
#[cfg(test)]
pub mod teste_util;
