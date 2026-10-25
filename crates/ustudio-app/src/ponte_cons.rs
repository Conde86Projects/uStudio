//! Ponte do Console (T6): cauda do log e `arquivo:linha → chave` (fluxo 9).

use core::pin::Pin;

use cxx_qt_lib::QString;

/// Ponte do Console (T6).
#[cxx_qt::bridge]
pub mod ponte_cons {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das respostas.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `PonteConsole`.
        #[qobject]
        #[qml_element]
        type PonteConsole = super::PonteConsoleRust;

        /// Últimas linhas do log (`n` texto; vazio = sem log ainda).
        #[qinvokable]
        fn ler(self: Pin<&mut Self>, n: QString) -> QString;

        /// Log do app no convidado via SSH (`n` linhas do dispositivo).
        #[qinvokable]
        fn ler_convidado(self: Pin<&mut Self>, n: QString, dispositivo: QString) -> QString;

        /// Resolve e abre a página se preciso (`"ok|chave"` ou `"erro: …"`).
        #[qinvokable]
        fn ir_para(self: Pin<&mut Self>, pagina: QString, linha: QString) -> QString;
    }
}

/// Implementação Rust do `PonteConsole` (sem estado: lê o disco a cada chamada).
#[derive(Default)]
pub struct PonteConsoleRust;

impl crate::ponte_cons::ponte_cons::PonteConsole {
    /// Últimas linhas do log ativo.
    pub fn ler(self: Pin<&mut Self>, n: QString) -> QString {
        let n: usize = String::from(&n).parse().unwrap_or(200).clamp(1, 500);
        match crate::console::ler_cauda(
            std::path::Path::new(crate::rodar::caminho_log()),
            n,
        ) {
            Ok(linhas) => QString::from(&linhas.join("\n")),
            Err(_) => QString::from(""),
        }
    }

    /// Log do app no convidado via SSH (`n` linhas do dispositivo).
    pub fn ler_convidado(self: Pin<&mut Self>, n: QString, dispositivo: QString) -> QString {
        let n: usize = String::from(&n).parse().unwrap_or(200).clamp(1, 500);
        let base = match crate::dispositivos::pasta_base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let porta = match crate::dispositivos::ssh_de(&base, &String::from(&dispositivo)) {
            Ok(porta) => porta,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::console::log_convidado_em("ssh", porta, n) {
            Ok(linhas) => QString::from(&linhas.join("\n")),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Resolve `pagina:linha` e abre a página se preciso.
    pub fn ir_para(self: Pin<&mut Self>, pagina: QString, linha: QString) -> QString {
        let linha: usize = match String::from(&linha).parse() {
            Ok(linha) => linha,
            Err(_) => return QString::from("erro: linha inválida"),
        };
        match crate::console::ir_para(&String::from(&pagina), linha) {
            Ok(chave) => QString::from(&format!("ok|{chave}")),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }
}
