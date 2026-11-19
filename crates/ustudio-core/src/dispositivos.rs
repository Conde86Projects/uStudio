//! Gerente de dispositivos: perfis de fábrica de `doc/dispositivos.md`,
//! registro em disco, ciclo de vida do fluxo 10 e linha do QEMU.
//!
//! Regras de teste: o que decide (perfis, transição, argumentos) é função
//! pura; o que toca em processo ou socket tem gêmea `_em` com a base
//! explícita, e os testes usam servidores Unix falsos e `qemu-img` falso no
//! `PATH` — nenhum teste boota QEMU de verdade.


// Os perfis de fábrica ficam em `perfis.rs`; os nomes continuam os mesmos aqui.
pub use crate::perfis::{combina, nome_aparelho, perfil, Perfil, PERFIS};

pub mod acesso;
mod entrada;
mod fotos;
mod imagem;
mod qmp;
mod registro;
mod telemetria;
mod vm;

pub use entrada::*;
pub use fotos::*;
pub use imagem::*;
pub use qmp::*;
pub use registro::*;
pub use telemetria::*;
pub use vm::*;

#[cfg(test)]
mod testes;
