//! Ponte do início (T1, #38): recentes, miniaturas e o seletor de pasta.

use core::pin::Pin;

use cxx_qt_lib::QString;

/// Ponte do início (T1).
#[cxx_qt::bridge]
pub mod ponte_inicio {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das respostas.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `PonteInicio`.
        #[qobject]
        #[qml_element]
        type PonteInicio = super::PonteInicioRust;

        /// Recentes (`"caminho|nome|existe(0/1)|página|quando|miniatura"`,
        /// um por linha; `quando` em segundos, miniatura vazia se não há).
        #[qinvokable]
        fn recentes(self: Pin<&mut Self>) -> QString;

        /// Tira o projeto da lista de recentes (`"ok"`).
        #[qinvokable]
        fn esquecer(self: Pin<&mut Self>, caminho: QString) -> QString;

        /// Manda o projeto para a lixeira do sistema (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn lixeira(self: Pin<&mut Self>, caminho: QString) -> QString;

        /// Arquivo onde gravar a miniatura do projeto (`""` se não houver).
        #[qinvokable]
        fn miniatura(self: Pin<&mut Self>, caminho: QString) -> QString;

        /// Abre o seletor de pasta do sistema (`"ok"`), `"ocupado"` se já
        /// está aberto, ou `"sem-nativo"`.
        #[qinvokable]
        fn escolher_pasta(self: Pin<&mut Self>) -> QString;

        /// Resposta do seletor: `""` (aberto), `"ok|pasta"` ou `"cancelado"`.
        #[qinvokable]
        fn pasta_escolhida(self: Pin<&mut Self>) -> QString;
    }
}

/// Implementação Rust do `PonteInicio` (sem estado: lê o disco a cada chamada).
#[derive(Default)]
pub struct PonteInicioRust;

impl crate::ponte_inicio::ponte_inicio::PonteInicio {
    /// Recentes (`"caminho|nome|existe(0/1)"`, um por linha).
    pub fn recentes(self: Pin<&mut Self>) -> QString {
        let linhas: Vec<String> = crate::recentes::carregar()
            .iter()
            .map(|c| {
                let existe = crate::recentes::existe(c);
                let pagina = existe
                    .then(|| crate::projeto::abrir(std::path::Path::new(c)).ok())
                    .flatten()
                    .and_then(|p| p.home.or_else(|| p.paginas.first().cloned()))
                    .map(|p| p.trim_end_matches(".qml").to_string())
                    .unwrap_or_default();
                let mini = crate::recentes::miniatura(c)
                    .filter(|m| m.is_file())
                    .map(|m| m.to_string_lossy().into_owned())
                    .unwrap_or_default();
                format!(
                    "{}|{}|{}|{pagina}|{}|{mini}",
                    c.replace('|', "/"),
                    crate::recentes::nome_de(c),
                    if existe { "1" } else { "0" },
                    crate::recentes::quando(c)
                )
            })
            .collect();
        QString::from(&linhas.join("\n"))
    }

    /// Tira o projeto da lista de recentes (`"ok"`).
    pub fn esquecer(self: Pin<&mut Self>, caminho: QString) -> QString {
        crate::recentes::remover(&String::from(&caminho));
        QString::from("ok")
    }

    /// Manda o projeto para a lixeira do sistema (`"ok"` ou `"erro: …"`).
    pub fn lixeira(self: Pin<&mut Self>, caminho: QString) -> QString {
        let aberto = crate::stage::PRONTO
            .get()
            .and_then(|m| m.lock().ok())
            .and_then(|e| e.origem.parent().map(std::path::Path::to_path_buf));
        match crate::recentes::para_lixeira(&String::from(&caminho), aberto.as_deref()) {
            Ok(()) => QString::from("ok"),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Arquivo onde gravar a miniatura do projeto (`""` se não houver).
    pub fn miniatura(self: Pin<&mut Self>, caminho: QString) -> QString {
        let Some(arq) = crate::recentes::miniatura(&String::from(&caminho)) else {
            return QString::default();
        };
        if let Some(pasta) = arq.parent() {
            let _ = std::fs::create_dir_all(pasta);
        }
        QString::from(&arq.to_string_lossy().into_owned())
    }
}

/// Resposta do seletor nativo, preenchida pela thread que o espera.
static ESCOLHA: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// Um seletor por vez: o clique duplo no Abrir… não abre dois.
static ABERTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl crate::ponte_inicio::ponte_inicio::PonteInicio {
    /// Abre o seletor de pasta do sistema numa thread (a janela não trava).
    pub fn escolher_pasta(self: Pin<&mut Self>) -> QString {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let Some(cmd) = seletor_nativo(&desktop, &crate::localidade::tr("Abrir projeto"), existe_programa) else {
            return QString::from("sem-nativo");
        };
        use std::sync::atomic::Ordering;
        if ABERTO.swap(true, Ordering::SeqCst) {
            return QString::from("ocupado");
        }
        if let Ok(mut e) = ESCOLHA.lock() {
            *e = None;
        }
        std::thread::spawn(move || {
            let saida = std::process::Command::new(&cmd[0]).args(&cmd[1..]).output();
            let pasta = saida
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|p| !p.is_empty());
            if let Ok(mut e) = ESCOLHA.lock() {
                *e = Some(pasta.map_or("cancelado".into(), |p| format!("ok|{p}")));
            }
            ABERTO.store(false, Ordering::SeqCst);
        });
        QString::from("ok")
    }

    /// Resposta do seletor: `""` (aberto), `"ok|pasta"` ou `"cancelado"`.
    pub fn pasta_escolhida(self: Pin<&mut Self>) -> QString {
        let r = ESCOLHA.lock().ok().and_then(|mut e| e.take()).unwrap_or_default();
        QString::from(&r)
    }
}

/// O programa está no PATH.
fn existe_programa(nome: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(nome).is_file()))
}

/// Comando do seletor de pasta do ambiente: o do KDE (Dolphin) no Plasma, o
/// GTK (Nautilus) nos outros; `None` se não houver nenhum.
fn seletor_nativo(desktop: &str, titulo: &str, tem: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let kde = desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE"));
    let texto = |partes: &[&str]| partes.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    let kdialog = texto(&["kdialog", "--title", titulo, "--getexistingdirectory"]);
    let zenity = texto(&["zenity", "--file-selection", "--directory", &format!("--title={titulo}")]);
    let ordem = if kde { [kdialog, zenity] } else { [zenity, kdialog] };
    ordem.into_iter().find(|c| tem(&c[0]))
}

#[cfg(test)]
mod testes {
    use super::seletor_nativo;

    /// Cada ambiente abre o seletor dele; sem nenhum, cai no do uStudio.
    #[test]
    fn seletor_por_ambiente() {
        let todos = |_: &str| true;
        assert_eq!(seletor_nativo("ubuntu:GNOME", "T", todos).unwrap()[0], "zenity");
        assert_eq!(seletor_nativo("KDE", "T", todos).unwrap()[0], "kdialog");
        assert_eq!(seletor_nativo("MATE", "T", todos).unwrap()[0], "zenity");
        assert_eq!(seletor_nativo("KDE", "T", |p: &str| p == "zenity").unwrap()[0], "zenity");
        assert_eq!(seletor_nativo("GNOME", "T", |p: &str| p == "kdialog").unwrap()[0], "kdialog");
        assert_eq!(seletor_nativo("GNOME", "T", |_: &str| false), None);
    }
}
