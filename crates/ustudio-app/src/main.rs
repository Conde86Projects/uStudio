//! Binário do Designer (M2): abre a janela QML com a ponte Rust registrada.
//!
//! T27: abre a amostra no canvas. Abrir projeto chega na T28; os modos de
//! teste por ambiente (`USTUDIO_TEST_*`) ficam no POC.

// A verificação do ambiente mora no núcleo (a CLI `ustudio doctor` usa a mesma).
pub use ustudio_core::ambiente;
pub use ustudio_core::preparar;
// O criar_projeto da ponte leva um parâmetro por campo do formulário.
#[allow(clippy::too_many_arguments)]
pub mod bridge;
#[cfg(test)]
pub mod teste_util;
pub mod notificacoes;
pub mod configuracao;
pub mod console;
pub mod dispositivos;
mod fundo;
mod observar;
pub mod estilo;
pub mod localidade;
pub mod recentes;
mod ponte_amb;
mod ponte_idioma;
mod ponte_inicio;
mod ponte_conf;
mod ponte_cons;
mod ponte_disp;
pub use ustudio_core::processos;
pub use ustudio_core::projeto;
mod rodar;
mod empacotar;
mod sessao;
mod stage;

use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQmlEngine, QUrl};
use std::pin::Pin;

/// Destino do boot: pasta explícita cai no canvas; sem pasta, na T1.
#[derive(Debug, PartialEq)]
enum DestinoBoot {
    Pasta(std::path::PathBuf),
    Inicio,
    /// `--help`/`-h`: a ajuda no terminal, sem janela.
    Ajuda,
    /// `--version`/`-V`: a versão no terminal, sem janela.
    Versao,
}

/// Ajuda e versão primeiro; depois, a primeira não-flag (`--x`) é a pasta;
/// só flags ou nada cai na T1.
fn decidir_boot(args: &[String]) -> DestinoBoot {
    let resto = &args[args.len().min(1)..];
    if resto.iter().any(|a| a == "--help" || a == "-h") {
        return DestinoBoot::Ajuda;
    }
    if resto.iter().any(|a| a == "--version" || a == "-V") {
        return DestinoBoot::Versao;
    }
    match resto.iter().find(|a| !a.starts_with("--")) {
        Some(pasta) => DestinoBoot::Pasta(std::path::PathBuf::from(pasta)),
        None => DestinoBoot::Inicio,
    }
}

/// Texto do `--help` no idioma (uma linha do dicionário por linha).
fn ajuda(idioma: &str) -> String {
    [
        "uStudio — estúdio para criar apps do Ubuntu Touch.",
        "",
        "Uso: ustudio-app [PASTA_DO_PROJETO]",
        "",
        "Sem pasta, abre o Início (projetos recentes e Novo projeto).",
        "  -h, --help     mostra esta ajuda",
        "  -V, --version  mostra a versão",
        "",
        "Idioma: ⚙ Configurações › Idioma (Automático segue o sistema).",
    ]
    .iter()
    .map(|l| crate::localidade::tr_em(idioma, l))
    .collect::<Vec<_>>()
    .join("\n")
}

/// O que a moldura da janela depende: o ambiente gráfico da pessoa.
#[derive(Debug, Clone, Copy)]
struct Ambiente<'a> {
    /// `XDG_CURRENT_DESKTOP` (`ubuntu:GNOME`, `KDE`…).
    desktop: &'a str,
    /// `XDG_SESSION_TYPE` (`wayland`, `x11`).
    sessao: &'a str,
    /// Há XWayland (`DISPLAY`) para cair nele.
    tem_x11: bool,
    /// A moldura Adwaita para Qt (`qadwaitadecorations`) está instalada.
    tem_adwaita: bool,
    /// A pessoa já escolheu (`QT_QPA_PLATFORM`/`QT_WAYLAND_DECORATION`).
    ja_definido: bool,
}

/// Variável que dá a moldura nativa, ou `None` quando o padrão já é nativo.
/// Só o GNOME no Wayland precisa: ele não desenha moldura para apps Qt, e
/// o Qt cairia na genérica dele. KDE desenha a Breeze; no X11 o gerenciador
/// de janelas desenha; os outros compositores decidem sozinhos.
fn moldura_para(amb: &Ambiente) -> Option<(&'static str, &'static str)> {
    let gnome = amb.desktop.split(':').any(|d| d.eq_ignore_ascii_case("GNOME"));
    if amb.ja_definido || amb.sessao != "wayland" || !gnome {
        return None;
    }
    if amb.tem_adwaita {
        Some(("QT_WAYLAND_DECORATION", "adwaita"))
    } else if amb.tem_x11 {
        Some(("QT_QPA_PLATFORM", "xcb"))
    } else {
        None
    }
}

/// Lê o ambiente e ajusta a moldura antes de o Qt abrir a janela.
fn ajustar_moldura() {
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    let tem_adwaita = ["/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib64", "/usr/lib"]
        .iter()
        .any(|base| {
            std::fs::read_dir(format!("{base}/qt5/plugins/wayland-decoration-client"))
                .map(|d| d.flatten().any(|f| f.file_name().to_string_lossy().contains("adwaita")))
                .unwrap_or(false)
        });
    let desktop = var("XDG_CURRENT_DESKTOP");
    let sessao = var("XDG_SESSION_TYPE");
    let amb = Ambiente {
        desktop: &desktop,
        sessao: &sessao,
        tem_x11: !var("DISPLAY").is_empty(),
        tem_adwaita,
        ja_definido: !var("QT_QPA_PLATFORM").is_empty() || !var("QT_WAYLAND_DECORATION").is_empty(),
    };
    if let Some((nome, valor)) = moldura_para(&amb) {
        std::env::set_var(nome, valor);
        // No XWayland a escala do GNOME só chega pelo Xft.dpi.
        let saida = |cmd: &str, arg: &str| {
            std::process::Command::new(cmd)
                .arg(arg)
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default()
        };
        if valor == "xcb"
            && var("QT_SCALE_FACTOR").is_empty()
            && gnome_escala_xwayland(&saida("gnome-shell", "--version"))
        {
            if let Some(f) = escala_do_xft(&saida("xrdb", "-query")) {
                std::env::set_var("QT_SCALE_FACTOR", f);
            }
        }
    }
}

/// O GNOME desta versão (`gnome-shell --version`) deixa o app do XWayland
/// desenhar na escala da tela (GNOME 47+). Antes disso o GNOME amplia a
/// janela sozinho, e o app não deve escalar.
fn gnome_escala_xwayland(versao: &str) -> bool {
    versao
        .split_whitespace()
        .last()
        .and_then(|v| v.split('.').next()?.parse::<u32>().ok())
        .is_some_and(|maior| maior >= 47)
}

/// Fator de escala a partir da saída do `xrdb -query` (`Xft.dpi`/96).
fn escala_do_xft(recursos: &str) -> Option<String> {
    let dpi: f64 = recursos
        .lines()
        .find_map(|l| l.strip_prefix("Xft.dpi:"))?
        .trim()
        .parse()
        .ok()?;
    let fator = dpi / 96.0;
    (fator > 1.0).then(|| format!("{}", (fator * 100.0).round() / 100.0))
}

/// Num snap, o `LD_LIBRARY_PATH` aponta para as bibliotecas do snap, que só
/// valem para o próprio app (o loader o lê uma vez, na partida). Se ficar no
/// ambiente, os programas do computador do usuário que o app chama
/// (`gnome-shell`, `xrdb`, `qemu`, `docker`, `clickable`…) carregam as
/// bibliotecas do snap no lugar das deles e falham.
fn soltar_bibliotecas_do_snap() {
    if std::env::var_os("SNAP").is_some() {
        std::env::remove_var("LD_LIBRARY_PATH");
    }
}

fn main() {
    soltar_bibliotecas_do_snap();
    ajustar_moldura();
    // Idioma da interface: o das Configurações, ou o do sistema (`auto`).
    let cfg = crate::configuracao::carregar().unwrap_or_default();
    let _ = crate::localidade::ativar_idioma(crate::localidade::idioma_efetivo(
        &cfg.idioma,
        crate::localidade::idioma_do_ambiente(),
    ));
    // Sem o catálogo, a Paleta fica vazia e o painel não monta: avisa já.
    let catalogo = crate::stage::catalogo();
    if !catalogo.is_dir() {
        eprintln!(
            "{}",
            crate::localidade::msg(&format!(
                "uStudio: catálogo das peças não encontrado em {} (reinstale o pacote ou defina USTUDIO_CATALOGO)",
                catalogo.display()
            ))
        );
    }
    let pasta = match decidir_boot(&std::env::args().collect::<Vec<_>>()) {
        DestinoBoot::Pasta(pasta) => pasta,
        DestinoBoot::Inicio => return ligar(),
        DestinoBoot::Ajuda => {
            println!("{}", ajuda(crate::localidade::idioma_ativo()));
            return;
        }
        DestinoBoot::Versao => {
            println!("ustudio-app {}", env!("CARGO_PKG_VERSION"));
            return;
        }
    };
    match crate::projeto::abrir(&pasta) {
        Err(e) => {
            eprintln!("{}", crate::localidade::msg(&e));
            crate::bridge::definir_erro_inicial(&e);
        }
        Ok(projeto) => {
            // Aberto pela linha de comando também entra nos recentes (a captura
            // de teste, sem janela, não conta).
            if !std::env::args().any(|a| a.starts_with("--captura")) {
                crate::recentes::tocar(&pasta.to_string_lossy());
            }
            let rota = projeto
                .home
                .clone()
                .or_else(|| projeto.paginas.first().cloned())
                .and_then(|p| stage::rota_pagina(&projeto.qml, &p));
            let Some(pagina) = rota else {
                let e = format!("sem páginas para abrir: nenhum .qml com Page na raiz em {}", projeto.qml.display());
                eprintln!("{e}");
                crate::bridge::definir_erro_inicial(&e);
                return ligar();
            };
            if let Err(e) = stage::preparar(&projeto.qml, &pagina) {
                eprintln!("staging falhou: {e}");
                std::process::exit(1);
            }
        }
    }
    ligar();
}

/// Sobe o motor com a casca (`main.qml` registra `Ponte`).
fn ligar() {
    println!(
        "canvas {} (v{})",
        stage::pagina_url(),
        stage::versao_atual()
    );

    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/com/ustudio/app/qml/main.qml"));
    }
    if let Some(engine) = engine.as_mut() {
        let engine: Pin<&mut QQmlEngine> = engine.upcast_pin();
        engine
            .on_quit(|_| {
                println!("QML saiu; fechando.");
            })
            .release();
    }
    if let Some(app) = app.as_mut() {
        app.exec();
        // "Desligar VMs ao sair" (T7): só a janela de verdade, não a captura.
        if !std::env::args().any(|a| a.starts_with("--captura"))
            && configuracao::carregar().is_ok_and(|c| c.desligar_vms) {
            if let Ok(base) = dispositivos::pasta_base() {
                let _ = dispositivos::desligar_todos_em(&base);
            }
        }
    }
    // A pasta da sessão mora na RAM (XDG_RUNTIME_DIR): não sobra ao fechar.
    let _ = std::fs::remove_dir_all(stage::pasta_privada());
}

#[cfg(test)]
mod testes {
    use super::{escala_do_xft, gnome_escala_xwayland, moldura_para, Ambiente};

    /// A moldura segue o ambiente: GNOME no Wayland usa a Adwaita para Qt
    /// se houver, senão o XWayland (o GNOME desenha a barra igual à dos
    /// apps GTK); KDE, X11 e os outros ficam como estão; o que a pessoa
    /// definiu vence.
    #[test]
    fn moldura_por_ambiente() {
        let gnome = Ambiente {
            desktop: "ubuntu:GNOME",
            sessao: "wayland",
            tem_x11: true,
            tem_adwaita: false,
            ja_definido: false,
        };
        assert_eq!(moldura_para(&gnome), Some(("QT_QPA_PLATFORM", "xcb")));
        let com_adwaita = Ambiente { tem_adwaita: true, ..gnome };
        assert_eq!(moldura_para(&com_adwaita), Some(("QT_WAYLAND_DECORATION", "adwaita")));
        assert_eq!(moldura_para(&Ambiente { tem_x11: false, ..gnome }), None, "sem XWayland");
        assert_eq!(moldura_para(&Ambiente { desktop: "KDE", ..gnome }), None, "KDE desenha a Breeze");
        assert_eq!(moldura_para(&Ambiente { sessao: "x11", ..gnome }), None, "X11 já é nativo");
        assert_eq!(moldura_para(&Ambiente { ja_definido: true, ..gnome }), None, "a pessoa manda");
    }

    /// No XWayland o Qt 5 não lê a escala do GNOME: ela vem do `Xft.dpi`
    /// (96 = 1×). Sem escala ou 1×, nada a fazer.
    #[test]
    fn escala_vem_do_xft_dpi() {
        assert_eq!(escala_do_xft("Xft.antialias:\t1\nXft.dpi:\t192\n"), Some("2".into()));
        assert_eq!(escala_do_xft("Xft.dpi:\t144\n"), Some("1.5".into()));
        assert_eq!(escala_do_xft("Xft.dpi:\t96\n"), None);
        assert_eq!(escala_do_xft(""), None);
        assert_eq!(escala_do_xft("Xft.dpi:\tlixo\n"), None);
    }

    /// Só do GNOME 47 em diante o XWayland desenha na escala da tela; antes
    /// o próprio GNOME amplia a janela, e escalar de novo dobraria.
    #[test]
    fn escala_so_no_gnome_47_ou_mais() {
        assert!(gnome_escala_xwayland("GNOME Shell 51.0\n"));
        assert!(gnome_escala_xwayland("GNOME Shell 47.2"));
        assert!(!gnome_escala_xwayland("GNOME Shell 46.0"));
        assert!(!gnome_escala_xwayland("GNOME Shell 42.9"));
        assert!(!gnome_escala_xwayland(""), "sem versão, sem escala");
    }

    /// M8.4: sem pasta cai na T1; pasta explícita vai ao canvas.
    #[test]
    fn boot_sem_pasta_cai_na_t1() {
        let prog = |resto: &[&str]| {
            std::iter::once("ustudio-app")
                .chain(resto.iter().copied())
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert_eq!(super::decidir_boot(&prog(&[])), super::DestinoBoot::Inicio);
        assert_eq!(
            super::decidir_boot(&prog(&["/casa/MeuApp"])),
            super::DestinoBoot::Pasta(std::path::PathBuf::from("/casa/MeuApp"))
        );
    }

    /// `--help`/`-h` e `--version`/`-V` respondem no terminal sem abrir a
    /// janela (antes abriam o Início, e `-h` virava pasta).
    #[test]
    fn boot_ajuda_e_versao_nao_abrem_janela() {
        let prog = |resto: &[&str]| {
            std::iter::once("ustudio-app")
                .chain(resto.iter().copied())
                .map(String::from)
                .collect::<Vec<_>>()
        };
        for a in ["--help", "-h"] {
            assert_eq!(super::decidir_boot(&prog(&[a])), super::DestinoBoot::Ajuda, "{a}");
        }
        for a in ["--version", "-V"] {
            assert_eq!(super::decidir_boot(&prog(&[a])), super::DestinoBoot::Versao, "{a}");
        }
        assert_eq!(super::decidir_boot(&prog(&["/casa/MeuApp", "--help"])), super::DestinoBoot::Ajuda);
        let texto = super::ajuda("en");
        assert!(texto.contains("ustudio-app [PROJECT_FOLDER]"), "{texto}");
        assert!(super::ajuda("pt-BR").contains("ustudio-app [PASTA_DO_PROJETO]"));
    }

    /// M8.4: flags (`--captura`, `--tamanho`) não são pasta; pasta vale em
    /// qualquer posição.
    #[test]
    fn boot_flags_nao_sao_pasta() {
        let prog = |resto: &[&str]| {
            std::iter::once("ustudio-app")
                .chain(resto.iter().copied())
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            super::decidir_boot(&prog(&["--tamanho=1280x800", "--captura=/tmp/b.png"])),
            super::DestinoBoot::Inicio
        );
        assert_eq!(
            super::decidir_boot(&prog(&["--captura=/tmp/b.png", "/casa/MeuApp"])),
            super::DestinoBoot::Pasta(std::path::PathBuf::from("/casa/MeuApp"))
        );
    }
}
