//! Ponte do ambiente (T0, #37): roda o `doctor` e devolve as linhas.
//!
//! Sem estado: lê o disco a cada chamada. Os caminhos que o usuário pode
//! trocar (binário do clickable, pasta dos projetos) vêm do `config.toml`
//! (regras da T7); sem config legível, valem os padrões.

use core::pin::Pin;

use cxx_qt_lib::QString;

/// Ponte do ambiente (T0).
#[cxx_qt::bridge]
pub mod ponte_amb {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das respostas.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `PonteAmbiente`.
        #[qobject]
        #[qml_element]
        type PonteAmbiente = super::PonteAmbienteRust;

        /// Roda o doctor (`"id|rotulo|estado|detalhe|comando"`, um por linha).
        #[qinvokable]
        fn verificar(self: Pin<&mut Self>) -> QString;

        /// Telemetria por projeto (`"id|rotulo|estado|detalhe|comando"`, uma
        /// linha por raiz; a T0 consome por polling).
        #[qinvokable]
        fn telemetria_projetos(self: Pin<&mut Self>) -> QString;
    }
}

/// Implementação Rust do `PonteAmbiente` (sem estado: lê o disco a cada chamada).
#[derive(Default)]
pub struct PonteAmbienteRust;

impl crate::ponte_amb::ponte_amb::PonteAmbiente {
    /// Roda o doctor (`"id|rotulo|estado|detalhe|comando"`, um por linha).
    pub fn verificar(self: Pin<&mut Self>) -> QString {
        // Sem config legível, os padrões valem (a T0 mostra o que falta
        // mesmo com o `config.toml` quebrado).
        let cfg = crate::configuracao::carregar().unwrap_or_default();
        let fatos = crate::ambiente::coletar(&cfg.clickable, &cfg.pasta_projetos);
        QString::from(&crate::ambiente::para_linhas(&crate::ambiente::verificar(
            &fatos,
        )))
    }

    /// Telemetria por projeto (`"id|rotulo|estado|detalhe|comando"`, uma
    /// linha por raiz; só leitura, sem mutar as instâncias).
    pub fn telemetria_projetos(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::telemetria_projetos())
    }
}
