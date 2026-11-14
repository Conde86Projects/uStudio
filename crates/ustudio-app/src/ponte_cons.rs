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

        /// Pede um trabalho lento em segundo plano (`tipo`: `convidado`,
        /// `reexecutar`, `shell`; `a` e `b` são os argumentos). Devolve `"ok"`
        /// ou `"ocupado"` (já há um desse tipo) ou `"erro: …"`.
        #[qinvokable]
        fn pedir(self: Pin<&mut Self>, tipo: QString, a: QString, b: QString) -> QString;

        /// Resposta do trabalho pedido (`"ok|…"` ou `"erro: …"`, uma vez só);
        /// `""` enquanto roda ou sem pedido.
        #[qinvokable]
        fn resultado(self: Pin<&mut Self>, tipo: QString) -> QString;

        /// Processos do registro (`"id|comando|pasta|duracao|estado|resumo"`, um por linha).
        #[qinvokable]
        fn processos_listar(self: Pin<&mut Self>, n: QString) -> QString;

        /// Abre a pasta no gerenciador (`"ok|…"` ou `"erro: …"`).
        #[qinvokable]
        fn processos_abrir_pasta(self: Pin<&mut Self>, pasta: QString) -> QString;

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

    /// Pede o trabalho lento numa thread: a janela não espera o SSH nem o shell.
    pub fn pedir(self: Pin<&mut Self>, tipo: QString, a: QString, b: QString) -> QString {
        let (tipo, a, b) = (String::from(&tipo), String::from(&a), String::from(&b));
        let trabalho: fn(&str, &str) -> String = match tipo.as_str() {
            "convidado" => log_convidado,
            "reexecutar" => reexecutar,
            "shell" => shell,
            _ => return QString::from(&format!("erro: trabalho desconhecido: {tipo}")),
        };
        QString::from(crate::fundo::pedir(&tipo, move || trabalho(&a, &b)))
    }

    /// Resposta do trabalho pedido (uma vez só); `""` enquanto roda.
    pub fn resultado(self: Pin<&mut Self>, tipo: QString) -> QString {
        QString::from(&crate::fundo::resultado(&String::from(&tipo)))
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

    /// Abre a pasta no gerenciador do sistema.
    pub fn processos_abrir_pasta(self: Pin<&mut Self>, pasta: QString) -> QString {
        match crate::processos::abrir_pasta_em("xdg-open", &String::from(&pasta)) {
            Ok(msg) => QString::from(&format!("ok|{msg}")),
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

/// Log do app no convidado (`n` linhas do dispositivo `b`).
fn log_convidado(n: &str, dispositivo: &str) -> String {
    let n: usize = n.parse().map(crate::console::normalizar_n).unwrap_or(200);
    let porta = match porta_do(dispositivo) {
        Ok(porta) => porta,
        Err(e) => return format!("erro: {e}"),
    };
    match crate::console::log_convidado_em("ssh", porta, n) {
        Ok(linhas) => format!("ok|{}", linhas.join("\n")),
        Err(e) => format!("erro: {e}"),
    }
}

/// Porta SSH do dispositivo.
fn porta_do(dispositivo: &str) -> Result<u16, String> {
    let base = crate::dispositivos::pasta_base()?;
    crate::dispositivos::ssh_de(&base, dispositivo)
}

/// Roda de novo e registra início e fim (`"ok|codigo|resumo"`).
fn reexecutar(comando: &str, pasta: &str) -> String {
    let id = match crate::processos::iniciar(comando, pasta) {
        Ok(id) => id,
        Err(e) => return format!("erro: {e}"),
    };
    match crate::processos::reexecutar_em(comando, pasta) {
        Ok((codigo, texto)) => {
            let _ = concluir_no_registro(&id, codigo, &texto);
            format!("ok|{codigo}|{}", uma_linha(&texto))
        }
        Err(e) => {
            let _ = concluir_no_registro(&id, 1, &e);
            format!("erro: {e}")
        }
    }
}

/// Executa no convidado e guarda o comando no histórico (`"ok|saída"`).
fn shell(comando: &str, dispositivo: &str) -> String {
    if let Ok(arq) = crate::console::caminho_historico() {
        crate::console::tocar_historico_em(&arq, comando);
    }
    let porta = match porta_do(dispositivo) {
        Ok(porta) => porta,
        Err(e) => return format!("erro: {e}"),
    };
    match crate::console::executar_no_convidado("ssh", porta, comando) {
        Ok(saida) => format!("ok|{saida}"),
        Err(e) => format!("erro: {e}"),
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
