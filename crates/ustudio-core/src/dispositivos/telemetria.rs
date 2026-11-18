//! Telemetria: o que a VM e o registro ocupam de disco e de processos, numa amostra que o app lê.

use std::path::{Path, PathBuf};
use super::registro::*;

/// Entradas da amostra de telemetria: caminhos explícitos para a
/// suite não depender do hospedeiro; a produção resolve os reais.
pub struct Fontes<'a> {
    /// Registro de aparelhos (`devices/`).
    pub base: &'a Path,
    /// Arquivo de registro de processos (`processos.rs`).
    pub registro_processos: &'a Path,
    /// Pastas a sondar no disco.
    pub pastas: &'a [&'a Path],
    /// `(nome, presente)` dos binários exigidos.
    pub bins: &'a [(&'a str, bool)],
}

/// Sonda de escrita numa pasta: cria e apaga um arquivo de prova.
pub(super) fn disco_sondar(pasta: &Path) -> &'static str {
    if !pasta.exists() {
        return "ausente";
    }
    let prova = pasta.join(".ustudio-sonda");
    match std::fs::write(&prova, "sonda").and_then(|()| std::fs::remove_file(&prova)) {
        Ok(()) => "ok",
        Err(_) => "restrito",
    }
}

/// Amostra: `"fonte|estado|detalhe"`, uma linha por
/// fonte, em português para a T0 consumir (`aparelhos`, `processos`, `bin`,
/// `disco`). Sem QEMU de verdade: só registro, contagens e sondas de disco.
#[must_use]
pub fn amostrar_em(fontes: &Fontes) -> String {
    let mut linhas = vec![
        format!(
            "aparelhos|{}|registrados",
            listar_em(fontes.base).len()
        ),
        format!(
            "processos|{}|ativos",
            crate::processos::listar_em(fontes.registro_processos, usize::MAX).len()
        ),
    ];
    for (nome, presente) in fontes.bins {
        linhas.push(format!(
            "bin|{}|{nome}",
            if *presente { "ok" } else { "ausente" }
        ));
    }
    for pasta in fontes.pastas {
        linhas.push(format!("disco|{}|{}", disco_sondar(pasta), pasta.display()));
    }
    linhas.join("\n")
}

/// Última amostra publicada: a ponte lê aqui a cada polling.
pub(super) static ULTIMA: std::sync::OnceLock<std::sync::Mutex<String>> = std::sync::OnceLock::new();

pub(super) fn ultima() -> &'static std::sync::Mutex<String> {
    ULTIMA.get_or_init(|| std::sync::Mutex::new(String::new()))
}

/// Guarda a amostra para a ponte (`telemetria`).
pub fn publicar_amostra(texto: &str) {
    if let Ok(mut guarda) = ultima().lock() {
        *guarda = texto.to_string();
    }
}

/// Amostra mais recente (vazia antes da primeira).
#[must_use]
pub fn ultima_amostra() -> String {
    ultima().lock().map(|g| g.clone()).unwrap_or_default()
}

/// Sonda periódica: o fio amostra e publica até parar.
pub struct Sonda {
    parada: std::sync::Arc<std::sync::atomic::AtomicBool>,
    fio: Option<std::thread::JoinHandle<()>>,
}

impl Sonda {
    /// Liga o fio (`fonte` a cada `intervalo_ms`; 0 = sem pausa, só teste).
    pub fn iniciar(
        intervalo_ms: u64,
        fonte: impl Fn() -> String + Send + 'static,
    ) -> std::io::Result<Self> {
        use std::sync::atomic::Ordering;
        let parada = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let volta = parada.clone();
        let fio = std::thread::Builder::new()
            .name("telemetria".to_string())
            .spawn(move || {
                while !volta.load(Ordering::Relaxed) {
                    publicar_amostra(&fonte());
                    std::thread::sleep(std::time::Duration::from_millis(intervalo_ms));
                }
            })?;
        Ok(Self {
            parada,
            fio: Some(fio),
        })
    }

    /// Para e espera o fio (idempotente).
    pub fn parar(&mut self) {
        use std::sync::atomic::Ordering;
        self.parada.store(true, Ordering::Relaxed);
        if let Some(fio) = self.fio.take() {
            let _ = fio.join();
        }
    }
}

/// Sonda ligada pela ponte: só uma por vez, troca a anterior.
pub(super) static SONDA: std::sync::OnceLock<std::sync::Mutex<Option<Sonda>>> =
    std::sync::OnceLock::new();

pub(super) fn sonda() -> &'static std::sync::Mutex<Option<Sonda>> {
    SONDA.get_or_init(|| std::sync::Mutex::new(None))
}

/// Amostra padrão: resolve os caminhos reais do hospedeiro; nunca
/// explode — base ausente vira contagem zero e disco ausente.
#[must_use]
pub fn amostra_padrao(destino: &str) -> String {
    let base = pasta_base().unwrap_or_else(|_| PathBuf::from(""));
    let registro = crate::processos::caminho_registro().unwrap_or_else(|_| PathBuf::from(""));
    let bins = [
        ("qemu-img", crate::sistema::tem_bin("qemu-img")),
        ("clickable", crate::sistema::tem_bin("clickable")),
    ];
    let pastas = [base.as_path(), std::path::Path::new(destino)];
    amostrar_em(&Fontes {
        base: &base,
        registro_processos: &registro,
        pastas: &pastas,
        bins: &bins,
    })
}

/// Liga a sonda padrão (troca a anterior; mínimo 100 ms).
pub fn sonda_iniciar(intervalo_ms: u64, destino: &str) -> std::io::Result<()> {
    let destino = destino.to_string();
    let mut guarda = sonda().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut antiga) = guarda.take() {
        antiga.parar();
    }
    *guarda = Some(Sonda::iniciar(intervalo_ms.max(100), move || amostra_padrao(&destino))?);
    Ok(())
}

/// Para a sonda (`true` se estava ligada).
pub fn sonda_parar() -> bool {
    let mut guarda = sonda().lock().unwrap_or_else(|e| e.into_inner());
    guarda.take().map(|mut s| {
        s.parar();
        true
    }).unwrap_or(false)
}

impl Drop for Sonda {
    fn drop(&mut self) {
        self.parar();
    }
}
