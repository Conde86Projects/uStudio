//! Comandos de emulador e de app: `image`, `device`, `install`, `launch`,
//! `logs`, `build` e `run`. A lógica mora no `ustudio-core` (a mesma do app);
//! aqui só se lê a configuração, se chama e se imprime.

use anyhow::{bail, Context};
use clap::Subcommand;
use std::path::{Path, PathBuf};
use crate::idioma;
use ustudio_core::convidado;
use ustudio_core::dispositivos::{self as disp, acesso, estado_nome};
use ustudio_core::preparar::{self, Descarga, Pedido, Situacao};

/// O `ssh` do computador (o mesmo que o Console do app usa).
const SSH: &str = "ssh";

#[derive(Debug, Subcommand)]
pub enum Imagem {
    /// Mostra as imagens do emulador (noble = 24.04, focal = 20.04).
    List,
    /// Baixa e prepara a imagem de um canal (`noble` ou `focal`; vários GB).
    Pull {
        /// Canal da imagem.
        canal: String,
    },
    /// Apaga a imagem baixada de um canal (libera o espaço; só se nenhum dispositivo a usa).
    Delete {
        /// Canal da imagem.
        canal: String,
    },
    /// Grava a chave do uStudio e o sudo sem senha na imagem baixada (precisa de e2fsprogs).
    Authorize {
        /// Canal da imagem.
        canal: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum Dispositivo {
    /// Prepara tudo para um dispositivo funcionar: confere o computador, baixa a imagem,
    /// autoriza o acesso, cria e liga a VM, e mostra o que fazer quando algo falha.
    Setup {
        /// Nome do dispositivo (padrão: `emulador`).
        #[arg(default_value = "emulador")]
        nome: String,
        /// Aparelho de fábrica.
        #[arg(long, default_value = "fp5")]
        profile: String,
        /// Imagem: `noble` (24.04) ou `focal` (20.04).
        #[arg(long, default_value = "noble")]
        canal: String,
        /// RAM em MB (padrão: o das Configurações do app, ou 3072).
        #[arg(long)]
        ram: Option<u32>,
        /// CPUs (padrão: o das Configurações do app, ou 4).
        #[arg(long)]
        cpus: Option<u32>,
        /// `software` (padrão: aceita fotos) ou `virgl` (mais rápida, sem fotos).
        #[arg(long)]
        gpu: Option<String>,
        /// Mostra o log inteiro no fim (o "terminal"), e não só quando falha.
        #[arg(long)]
        log: bool,
    },
    /// Lista os dispositivos e o estado de cada um.
    List,
    /// Registra um dispositivo novo (ainda sem ligar).
    Create {
        /// Nome (minúsculas, dígitos e `-`).
        nome: String,
        /// Aparelho de fábrica (`fp5`, `fp4`, `billie2`, `mimameid`, `algiz`, `mimir`).
        #[arg(long, default_value = "fp5")]
        profile: String,
        /// Imagem: `noble` (24.04) ou `focal` (20.04).
        #[arg(long, default_value = "noble")]
        canal: String,
        /// RAM em MB (padrão: o das Configurações do app, ou 3072).
        #[arg(long)]
        ram: Option<u32>,
        /// CPUs (padrão: o das Configurações do app, ou 4).
        #[arg(long)]
        cpus: Option<u32>,
    },
    /// Liga a VM em segundo plano (sem janela; use `open` para ver a tela).
    Start {
        /// Nome do dispositivo.
        nome: String,
        /// `virgl` (padrão, mais rápida) ou `software`; fotos só funcionam com `software`.
        #[arg(long)]
        gpu: Option<String>,
    },
    /// Desliga a VM (powerdown e, se preciso, força).
    Stop {
        /// Nome do dispositivo.
        nome: String,
    },
    /// Mostra o estado de um dispositivo.
    Status {
        /// Nome do dispositivo.
        nome: String,
    },
    /// Restaura de fábrica (apaga o disco do dispositivo; ele precisa estar parado).
    Reset {
        /// Nome do dispositivo.
        nome: String,
    },
    /// Apaga o dispositivo (parado). Se a imagem do Ubuntu Touch ficar sem uso, diz quanto
    /// espaço ela ocupa; com `--imagem`, apaga ela também.
    Delete {
        /// Nome do dispositivo.
        nome: String,
        /// Apaga também a imagem, se nenhum outro dispositivo a usar (libera de 6 a 30 GB).
        #[arg(long)]
        imagem: bool,
    },
    /// Tira uma foto (snapshot) da VM ligada.
    Snapshot {
        /// Nome do dispositivo.
        nome: String,
        /// Nome da foto (letras, números, `-` e `_`).
        rotulo: String,
    },
    /// Lista as fotos do dispositivo.
    Snapshots {
        /// Nome do dispositivo.
        nome: String,
    },
    /// Volta a uma foto (VM parada).
    Restore {
        /// Nome do dispositivo.
        nome: String,
        /// Nome da foto.
        rotulo: String,
    },
    /// Abre a janela com a tela da VM ligada.
    Open {
        /// Nome do dispositivo.
        nome: String,
    },
}

/// Valor de uma chave de texto do `config.toml` do app (`None` = ausente).
fn config(chave: &str) -> Option<toml::Value> {
    let casa = std::env::var_os("HOME")?;
    let texto = std::fs::read_to_string(PathBuf::from(casa).join(".config/ustudio/config.toml")).ok()?;
    texto.parse::<toml::Table>().ok()?.remove(chave)
}

fn config_texto(chave: &str, padrao: &str) -> String {
    config(chave).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| padrao.to_string())
}

fn config_numero(chave: &str, padrao: u32) -> u32 {
    config(chave).and_then(|v| v.as_integer()).and_then(|n| u32::try_from(n).ok()).unwrap_or(padrao)
}

/// Registro de dispositivos e pasta das imagens (as mesmas do app).
fn pastas() -> anyhow::Result<(PathBuf, PathBuf)> {
    let base = disp::pasta_base().map_err(anyhow::Error::msg)?;
    let imgs = disp::dir_imagens(&base, &config_texto("pasta_imagens", ""));
    Ok((base, imgs))
}

fn porta(base: &Path, nome: &str) -> anyhow::Result<u16> {
    disp::ssh_de(base, nome).map_err(anyhow::Error::msg)
}

/// `ustudio image …`
pub fn imagem(comando: Imagem) -> anyhow::Result<()> {
    let (_, imgs) = pastas()?;
    match comando {
        Imagem::List => {
            let prontas = disp::imagens_em(&imgs);
            for ustudio_core::versoes_ut::VersaoUt { canal, curta: versao, .. } in ustudio_core::versoes_ut::VERSOES {
                match prontas.iter().find(|(c, _)| c == canal) {
                    Some((_, bytes)) => diz!("{canal} ({versao}): pronta ({:.1} GB)", *bytes as f64 / 1_073_741_824.0),
                    None => diz!("{canal} ({versao}): não baixada"),
                }
            }
            Ok(())
        }
        Imagem::Pull { canal } => {
            let mut ultimo = String::new();
            let msg = preparar::baixar_imagem(&imgs, &canal, &mut |d, _| {
                let linha = match d {
                    Descarga::Baixando(pct, mb) => format!("{} {pct}%  baixando ({mb} MB)", barra(*pct)),
                    Descarga::Descomprimindo(pct) => format!("{} {pct}%  descomprimindo", barra(*pct)),
                    Descarga::Falhou(aviso) => aviso.clone(),
                    Descarga::Pronta(_) => return,
                };
                if linha != ultimo {
                    diz!("{linha}");
                    ultimo = linha;
                }
            })
            .map_err(anyhow::Error::msg)?;
            diz!("ok: {msg}");
            Ok(())
        }
        Imagem::Delete { canal } => {
            let (base, imgs) = pastas()?;
            let antes = imagem_gb(&imgs, &canal);
            disp::apagar_imagem_em(&base, &imgs, &canal).map_err(anyhow::Error::msg)?;
            diz!("ok: imagem {canal} apagada ({antes} liberados)");
            Ok(())
        }
        Imagem::Authorize { canal } => {
            let (base, imgs) = pastas()?;
            let publica = ustudio_core::chave_ssh::garantir_chave().map_err(anyhow::Error::msg)?;
            let g = acesso::autorizar_imagem_em(&base, &imgs, &canal, &publica).map_err(anyhow::Error::msg)?;
            diz!("ok: {}", g.detalhe);
            Ok(())
        }
    }
}

/// O espaço que a imagem do canal ocupa no disco, em texto (`5.8 GB`).
fn imagem_gb(imgs: &Path, canal: &str) -> String {
    let bytes = disp::imagens_em(imgs).into_iter().find(|(c, _)| c == canal).map_or(0, |(_, b)| b);
    format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
}

/// Barra de progresso de 20 casas (`[████░░░░]`).
fn barra(pct: u8) -> String {
    let cheias = usize::from(pct.min(100)) * 20 / 100;
    format!("[{}{}]", "█".repeat(cheias), "░".repeat(20 - cheias))
}

/// A linha de uma etapa: `[2/7] ✔ Título — detalhe`, com a barra quando mede.
fn linha_da_etapa(n: usize, total: usize, e: &preparar::Etapa, traduz: &dyn Fn(&str) -> String) -> String {
    let marca = match e.situacao {
        Situacao::Pendente => "·",
        Situacao::Rodando => "…",
        Situacao::Ok => "✔",
        Situacao::Erro => "✖",
    };
    let barra = e.progresso.map_or(String::new(), |p| format!(" {} {p}%", barra(p)));
    let detalhe = if e.detalhe.is_empty() { String::new() } else { format!(" — {}", traduz(&e.detalhe)) };
    format!("[{n}/{total}] {marca} {}{detalhe}{barra}", traduz(e.titulo))
}

/// `ustudio device setup`: imprime a lista de etapas conforme anda; no fim,
/// o que fazer se algo falhou e o log do "terminal".
fn preparar_dispositivo(pedido: &Pedido, log_inteiro: bool) -> anyhow::Result<()> {
    use std::collections::HashMap;
    let mut impresso: HashMap<&'static str, String> = HashMap::new();
    let mut linhas_de_log = 0;
    let estado = preparar::preparar(pedido, &mut |estado| {
        let total = estado.etapas.len();
        for (i, e) in estado.etapas.iter().enumerate() {
            if e.situacao == Situacao::Pendente {
                continue;
            }
            // Barra: reimprime a cada 10%; o resto, a cada mudança de situação ou de texto.
            let chave = format!("{:?}|{}|{}", e.situacao, e.detalhe, e.progresso.map(|p| p / 10).unwrap_or(255));
            if impresso.get(e.id) != Some(&chave) {
                println!("{}", linha_da_etapa(i + 1, total, e, &idioma::t));
                impresso.insert(e.id, chave);
            }
        }
        if log_inteiro {
            for l in &estado.log[linhas_de_log.min(estado.log.len())..] {
                println!("    $ {}", idioma::t(l));
            }
            linhas_de_log = estado.log.len();
        }
    })
    .map_err(anyhow::Error::msg)?;
    if let Some(e) = estado.etapas.iter().find(|e| e.situacao == Situacao::Erro) {
        diz!();
        diz!("✖ Parou em: {}", e.titulo);
        println!("  {}", idioma::t(&e.detalhe));
        if !e.correcao.is_empty() {
            println!("  → {}", idioma::t(&format!("Para consertar: {}", e.correcao)));
        }
        if !log_inteiro {
            diz!("\nÚltimas linhas do log (use --log para ver tudo):");
            for l in estado.log.iter().rev().take(8).rev() {
                println!("    $ {}", idioma::t(l));
            }
        }
        bail!("o dispositivo {} não ficou pronto", pedido.nome);
    }
    diz!("\n✔ {} está pronto. Instale um app com: ustudio install {} <app.click>", pedido.nome, pedido.nome);
    Ok(())
}

/// `ustudio device …`
pub fn dispositivo(comando: Dispositivo) -> anyhow::Result<()> {
    let (base, imgs) = pastas()?;
    let erro = anyhow::Error::msg;
    match comando {
        Dispositivo::Setup { nome, profile, canal, ram, cpus, gpu, log } => {
            let pedido = Pedido {
                nome,
                perfil: profile,
                canal,
                ram_mb: ram.unwrap_or_else(|| config_numero("ram_padrao", 3072)),
                cpus: cpus.unwrap_or_else(|| config_numero("cpus_padrao", 4)),
                gpu: gpu.unwrap_or_else(|| "software".to_string()),
                pasta_imagens: config_texto("pasta_imagens", ""),
            };
            return preparar_dispositivo(&pedido, log);
        }
        Dispositivo::List => {
            let todos = disp::listar_em(&base);
            if todos.is_empty() {
                diz!("nenhum dispositivo (crie um: ustudio device create <nome>)");
            }
            for d in todos {
                let estado = disp::estado_em(&base, &imgs, &d.nome).map_or_else(|e| format!("erro: {e}"), |(e, _)| estado_nome(e).to_string());
                diz!("{}  {}  {}  {} MB  {} CPUs  ssh {}  {estado}", d.nome, d.perfil, d.canal, d.ram_mb, d.cpus, d.ssh);
            }
        }
        Dispositivo::Create { nome, profile, canal, ram, cpus } => {
            let ram = ram.unwrap_or_else(|| config_numero("ram_padrao", 3072));
            let cpus = cpus.unwrap_or_else(|| config_numero("cpus_padrao", 4));
            let d = disp::criar_em(&base, &nome, &profile, &canal, ram, cpus).map_err(erro)?;
            diz!("ok: {} criado ({} MB, {} CPUs, ssh {}). Ligue com: ustudio device start {}", d.nome, d.ram_mb, d.cpus, d.ssh, d.nome);
            if !disp::imagem_pronta(&imgs, &canal) {
                diz!("aviso: falta a imagem {canal}; baixe com: ustudio image pull {canal}");
            }
        }
        Dispositivo::Start { nome, gpu } => {
            let gpu = gpu.unwrap_or_else(|| config_texto("gpu", "virgl"));
            let estado = disp::ligar_em(&base, &nome, &gpu, &imgs).map_err(erro)?;
            diz!("{nome}: {} (a VM leva um tempo para ficar pronta; veja com: ustudio device status {nome})", estado_nome(estado));
        }
        Dispositivo::Stop { nome } => {
            let estado = disp::parar_em(&base, &nome).map_err(erro)?;
            diz!("{nome}: {}", estado_nome(estado));
        }
        Dispositivo::Status { nome } => {
            let (estado, detalhe) = disp::estado_em(&base, &imgs, &nome).map_err(erro)?;
            diz!("{nome}: {} ({detalhe})", estado_nome(estado));
        }
        Dispositivo::Reset { nome } => {
            disp::fabrica_em(&base, &nome).map_err(erro)?;
            diz!("ok: {nome} voltou de fábrica (o disco é refeito ao ligar)");
        }
        Dispositivo::Delete { nome, imagem } => {
            let canal = disp::listar_em(&base).into_iter().find(|d| d.nome == nome).map(|d| d.canal);
            disp::apagar_em(&base, &nome).map_err(erro)?;
            diz!("ok: {nome} apagado do disco");
            // A imagem é o que pesa (de 6 a 30 GB) e é compartilhada: só sobra "sem dono" aqui.
            if let Some(canal) = canal.filter(|c| disp::dispositivos_da_imagem(&base, c).is_empty() && disp::imagem_pronta(&imgs, c)) {
                let gb = imagem_gb(&imgs, &canal);
                if imagem {
                    disp::apagar_imagem_em(&base, &imgs, &canal).map_err(erro)?;
                    diz!("ok: imagem {canal} apagada também ({gb} liberados)");
                } else {
                    diz!("A imagem {canal} ocupa {gb} e nenhum dispositivo a usa. Para liberar esse espaço: ustudio image delete {canal}");
                }
            }
        }
        Dispositivo::Snapshot { nome, rotulo } => {
            disp::foto_em(&base, &nome, &rotulo).map_err(erro)?;
            diz!("ok: foto {rotulo} guardada");
        }
        Dispositivo::Snapshots { nome } => {
            let fotos = disp::fotos_em(&base, &nome).map_err(erro)?;
            if fotos.is_empty() {
                diz!("nenhuma foto");
            }
            for f in fotos {
                println!("{f}");
            }
        }
        Dispositivo::Restore { nome, rotulo } => {
            disp::voltar_em(&base, &nome, &rotulo).map_err(erro)?;
            diz!("ok: {nome} voltou à foto {rotulo}");
        }
        Dispositivo::Open { nome } => {
            println!("{}", disp::abrir_janela_em(&base, &nome).map_err(erro)?);
        }
    }
    Ok(())
}

/// Instala e tenta abrir: instalar é o que conta; não abrir (a imagem do emulador
/// não tem o Lomiri rodando) vira aviso, não erro.
fn instalar_e_abrir(porta: u16, click: &Path) -> anyhow::Result<String> {
    let app_id = convidado::instalar_sem_abrir_em(SSH, porta, click).map_err(anyhow::Error::msg)?;
    match convidado::abrir_app_em(SSH, porta, &app_id) {
        Ok(()) => diz!("ok: instalado e aberto: {app_id}"),
        Err(e) => {
            diz!("ok: instalado: {app_id}");
            diz!("aviso: não abriu na VM ({e}). Nesta imagem o Lomiri não roda; o app fica instalado.");
        }
    }
    Ok(app_id)
}

/// `ustudio install <nome> <app.click>`
pub fn instalar(nome: &str, click: &Path) -> anyhow::Result<()> {
    let (base, _) = pastas()?;
    instalar_e_abrir(porta(&base, nome)?, click)?;
    Ok(())
}

/// `ustudio launch <nome> <app-id>`
pub fn abrir(nome: &str, app_id: &str) -> anyhow::Result<()> {
    let (base, _) = pastas()?;
    convidado::abrir_app_em(SSH, porta(&base, nome)?, app_id).map_err(anyhow::Error::msg)?;
    diz!("ok: {app_id} aberto em {nome}");
    Ok(())
}

/// O que há de novo em `atuais` depois da última linha já impressa.
fn linhas_novas(atuais: &[String], ultima: Option<&str>) -> Vec<String> {
    let desde = ultima.and_then(|u| atuais.iter().rposition(|l| l == u)).map_or(0, |i| i + 1);
    atuais[desde..].to_vec()
}

/// `ustudio logs <nome> [app-id] [-n N] [--follow]`
pub fn logs(nome: &str, app_id: Option<&str>, n: usize, seguir: bool) -> anyhow::Result<()> {
    let (base, _) = pastas()?;
    let porta = porta(&base, nome)?;
    let filtra = |l: &String| app_id.is_none_or(|id| l.contains(id));
    let mut ultima: Option<String> = None;
    loop {
        let linhas = convidado::log_convidado_em(SSH, porta, n).map_err(anyhow::Error::msg)?;
        for l in linhas_novas(&linhas, ultima.as_deref()).iter().filter(|l| filtra(l)) {
            println!("{l}");
        }
        if let Some(l) = linhas.last() {
            ultima = Some(l.clone());
        }
        if !seguir {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

/// `ustudio build <pasta>`: `clickable build --arch all` (a saída aparece direto).
pub fn compilar(pasta: &Path, clickable: &str) -> anyhow::Result<PathBuf> {
    let estado = std::process::Command::new(clickable)
        .args(["build", "--arch", "all"])
        .current_dir(pasta)
        .status()
        .with_context(|| format!("não consegui rodar {clickable} (instale o clickable)"))?;
    if !estado.success() {
        bail!("o clickable falhou ({estado})");
    }
    let click = click_mais_novo(&pasta.join("build")).with_context(|| format!("o build terminou, mas não achei um .click em {}/build", pasta.display()))?;
    diz!("ok: {}", click.display());
    Ok(click)
}

/// O `.click` mais recente sob a pasta (o `clickable` põe em `build/<arch>/app/`).
fn click_mais_novo(pasta: &Path) -> Option<PathBuf> {
    let mut achados: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    let mut pilha = vec![pasta.to_path_buf()];
    while let Some(dir) = pilha.pop() {
        for entrada in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let caminho = entrada.path();
            let tipo = entrada.file_type().ok()?;
            if tipo.is_dir() {
                pilha.push(caminho);
            } else if caminho.extension().is_some_and(|e| e == "click") {
                if let Ok(quando) = entrada.metadata().and_then(|m| m.modified()) {
                    achados.push((quando, caminho));
                }
            }
        }
    }
    achados.into_iter().max().map(|(_, c)| c)
}

/// Espera o convidado responder por SSH (a VM leva um tempo depois de ligar).
fn esperar_convidado(porta: u16, segundos: u64) -> anyhow::Result<()> {
    let prazo = std::time::Instant::now() + std::time::Duration::from_secs(segundos);
    loop {
        if convidado::executar_no_convidado(SSH, porta, "true").is_ok() {
            return Ok(());
        }
        if std::time::Instant::now() >= prazo {
            bail!("o dispositivo não respondeu por SSH em {segundos} s (ligue com: ustudio device start <nome>)");
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

/// `ustudio run <nome> <pasta|app.click>`: build (se for pasta), instala, abre e mostra o log.
pub fn rodar(nome: &str, alvo: &Path, clickable: &str, espera: u64) -> anyhow::Result<()> {
    let (base, _) = pastas()?;
    let porta = porta(&base, nome)?;
    let click = if alvo.is_dir() { compilar(alvo, clickable)? } else { alvo.to_path_buf() };
    esperar_convidado(porta, espera)?;
    instalar_e_abrir(porta, &click)?;
    for linha in convidado::log_convidado_em(SSH, porta, 30).map_err(anyhow::Error::msg)? {
        println!("{linha}");
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn v(linhas: &[&str]) -> Vec<String> {
        linhas.iter().map(|l| (*l).to_string()).collect()
    }

    /// O `--follow` só imprime o que apareceu depois da última linha vista.
    #[test]
    fn linhas_novas_so_depois_da_ultima_vista() {
        assert_eq!(linhas_novas(&v(&["a", "b"]), None), v(&["a", "b"]));
        assert_eq!(linhas_novas(&v(&["a", "b", "c"]), Some("b")), v(&["c"]));
        assert!(linhas_novas(&v(&["a", "b"]), Some("b")).is_empty());
        // A janela rolou e a última vista saiu: imprime tudo.
        assert_eq!(linhas_novas(&v(&["x", "y"]), Some("a")), v(&["x", "y"]));
        // Linha repetida: vale a última ocorrência.
        assert_eq!(linhas_novas(&v(&["a", "b", "a", "c"]), Some("a")), v(&["c"]));
    }

    /// A barra tem sempre 20 casas e nunca passa de 100%.
    #[test]
    fn barra_de_progresso() {
        assert_eq!(barra(0), format!("[{}]", "░".repeat(20)));
        assert_eq!(barra(50), format!("[{}{}]", "█".repeat(10), "░".repeat(10)));
        assert_eq!(barra(100), format!("[{}]", "█".repeat(20)));
        assert_eq!(barra(250), barra(100));
    }

    /// A linha da etapa mostra o número, a marca, o detalhe e a barra só quando mede.
    #[test]
    fn linha_da_etapa_mostra_marca_detalhe_e_barra() {
        let mut e = preparar::Etapa { id: "imagem", titulo: "Baixar a imagem", situacao: Situacao::Rodando, detalhe: "baixando 700 MB".to_string(), progresso: Some(20), correcao: String::new() };
        let l = linha_da_etapa(2, 7, &e, &|t| t.to_string());
        assert!(l.starts_with("[2/7] … Baixar a imagem — baixando 700 MB [████"), "{l}");
        assert!(l.ends_with("20%"), "{l}");
        e.situacao = Situacao::Ok;
        e.progresso = None;
        assert_eq!(linha_da_etapa(2, 7, &e, &|t| t.to_string()), "[2/7] ✔ Baixar a imagem — baixando 700 MB");
        e.situacao = Situacao::Erro;
        e.detalhe.clear();
        assert_eq!(linha_da_etapa(2, 7, &e, &|t| t.to_string()), "[2/7] ✖ Baixar a imagem");
    }
}
