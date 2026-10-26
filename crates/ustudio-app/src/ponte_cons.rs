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

        /// Últimas linhas do log do empacotar (M15.1).
        #[qinvokable]
        fn ler_empacotar(self: Pin<&mut Self>, n: QString) -> QString;

        /// Log do app no convidado via SSH (`n` linhas do dispositivo).
        #[qinvokable]
        fn ler_convidado(self: Pin<&mut Self>, n: QString, dispositivo: QString) -> QString;

        /// Processos do registro (`"id|comando|pasta|duracao|estado|resumo"`, um por linha).
        #[qinvokable]
        fn processos_listar(self: Pin<&mut Self>, n: QString) -> QString;

        /// Roda de novo e registra (`"ok|codigo|resumo"` ou `"erro: …"`).
        #[qinvokable]
        fn processos_reexecutar(self: Pin<&mut Self>, comando: QString, pasta: QString) -> QString;

        /// Abre a pasta no gerenciador (`"ok|…"` ou `"erro: …"`).
        #[qinvokable]
        fn processos_abrir_pasta(self: Pin<&mut Self>, pasta: QString) -> QString;

        /// Shell pontual no convidado (`"ok|saída"` ou `"erro: …"`; guarda histórico).
        #[qinvokable]
        fn shell_executar(self: Pin<&mut Self>, comando: QString, dispositivo: QString) -> QString;

        /// Histórico do Shell (mais novo primeiro, um por linha).
        #[qinvokable]
        fn shell_historico(self: Pin<&mut Self>) -> QString;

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
        let n: usize = String::from(&n)
            .parse()
            .map(crate::console::normalizar_n)
            .unwrap_or(200);
        match crate::console::ler_cauda(
            std::path::Path::new(crate::rodar::caminho_log()),
            n,
        ) {
            Ok(linhas) => QString::from(&linhas.join("\n")),
            Err(_) => QString::from(""),
        }
    }

    /// Últimas linhas do log do empacotar (M15.1).
    pub fn ler_empacotar(self: Pin<&mut Self>, n: QString) -> QString {
        let n: usize = String::from(&n)
            .parse()
            .map(crate::console::normalizar_n)
            .unwrap_or(200);
        match crate::console::ler_cauda(
            std::path::Path::new(crate::empacotar::caminho_log()),
            n,
        ) {
            Ok(linhas) => QString::from(&linhas.join("\n")),
            Err(_) => QString::from(""),
        }
    }

    /// Log do app no convidado via SSH (`n` linhas do dispositivo).
    pub fn ler_convidado(self: Pin<&mut Self>, n: QString, dispositivo: QString) -> QString {
        let n: usize = String::from(&n)
            .parse()
            .map(crate::console::normalizar_n)
            .unwrap_or(200);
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

    /// Últimos processos do registro (mais novos primeiro).
    pub fn processos_listar(self: Pin<&mut Self>, n: QString) -> QString {
        let n: usize = String::from(&n)
            .parse()
            .map(crate::console::normalizar_n)
            .unwrap_or(200);
        let linhas: Vec<String> = match crate::processos::caminho_registro() {
            Ok(arq) => crate::processos::listar_em(&arq, n)
                .iter()
                .map(crate::processos::para_linha)
                .collect(),
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        QString::from(&linhas.join("\n"))
    }

    /// Roda de novo com registro de início e fim.
    pub fn processos_reexecutar(self: Pin<&mut Self>, comando: QString, pasta: QString) -> QString {
        let comando = String::from(&comando);
        let pasta = String::from(&pasta);
        let id = match crate::processos::iniciar(&comando, &pasta) {
            Ok(id) => id,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let saida = crate::processos::reexecutar_em(&comando, &pasta);
        let (codigo, texto) = match saida {
            Ok(par) => par,
            Err(e) => {
                let _ = concluir_no_registro(&id, 1, &e);
                return QString::from(&format!("erro: {e}"));
            }
        };
        let _ = concluir_no_registro(&id, codigo, &texto);
        QString::from(&format!("ok|{codigo}|{}", uma_linha(&texto)))
    }

    /// Abre a pasta no gerenciador do sistema.
    pub fn processos_abrir_pasta(self: Pin<&mut Self>, pasta: QString) -> QString {
        match crate::processos::abrir_pasta_em("xdg-open", &String::from(&pasta)) {
            Ok(msg) => QString::from(&format!("ok|{msg}")),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Executa no convidado e guarda o comando no histórico.
    pub fn shell_executar(self: Pin<&mut Self>, comando: QString, dispositivo: QString) -> QString {
        let comando = String::from(&comando);
        if let Ok(arq) = crate::console::caminho_historico() {
            crate::console::tocar_historico_em(&arq, &comando);
        }
        let base = match crate::dispositivos::pasta_base() {
            Ok(base) => base,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        let porta = match crate::dispositivos::ssh_de(&base, &String::from(&dispositivo)) {
            Ok(porta) => porta,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::console::executar_no_convidado("ssh", porta, &comando) {
            Ok(saida) => QString::from(&format!("ok|{saida}")),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Histórico local do Shell (mais novo primeiro).
    pub fn shell_historico(self: Pin<&mut Self>) -> QString {
        let linhas = match crate::console::caminho_historico() {
            Ok(arq) => crate::console::ler_historico_em(&arq),
            Err(_) => vec![],
        };
        QString::from(&linhas.join("\n"))
    }
}

/// Conclui o registro no caminho padrão (melhor esforço da ponte).
fn concluir_no_registro(id: &str, codigo: i32, texto: &str) -> Result<bool, String> {
    let arq = crate::processos::caminho_registro()?;
    crate::processos::concluir_em(&arq, id, codigo, texto)
}

/// Uma linha para o protocolo (`" / "` no lugar da quebra; teto 500).
fn uma_linha(texto: &str) -> String {
    let junto: Vec<&str> = texto.lines().map(str::trim).collect();
    let mut texto = junto.join(" / ");
    if texto.chars().count() > 500 {
        texto = texto.chars().take(500).collect();
    }
    texto
}
