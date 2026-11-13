//! Gerente de dispositivos (T4): perfis de fábrica de `doc/dispositivos.md`,
//! registro em disco, ciclo de vida do fluxo 10 e linha do QEMU.
//!
//! Regras de teste: o que decide (perfis, transição, argumentos) é função
//! pura; o que toca em processo ou socket tem gêmea `_em` com a base
//! explícita, e os testes usam servidores Unix falsos e `qemu-img` falso no
//! `PATH` — nenhum teste boota QEMU de verdade.

use std::path::{Path, PathBuf};

/// Perfil de fábrica (`doc/dispositivos.md`): resolução `None` = "a confirmar"
/// (não chutamos); `alvos` vazio = combina com tudo até confirmarem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Perfil {
    /// `id` (`fp5`).
    pub id: &'static str,
    /// Nome de exibição (`Fairphone 5`).
    pub nome: &'static str,
    /// Grupo (`Comunidade` ou `Volla`).
    pub grupo: &'static str,
    /// Tela em px (`largura, altura`).
    pub tela: Option<(u32, u32)>,
    /// Diagonal da tela em polegadas (escala do canvas enquanto o
    /// `gridUnitPx` não é medido).
    pub polegadas: Option<f32>,
    /// Versões do UT que o aparelho real roda (`24.04`, `20.04`).
    pub alvos: &'static [&'static str],
    /// RAM padrão da VM (MB).
    pub ram_mb: u32,
    /// CPUs padrão da VM.
    pub cpus: u32,
}

/// Os 6 perfis de fábrica (T4.1 passo 1, `billie2` incluso).
pub const PERFIS: &[Perfil] = &[
    Perfil {
        id: "fp5",
        nome: "Fairphone 5",
        grupo: "Comunidade",
        tela: Some((1224, 2700)),
        polegadas: Some(6.46),
        alvos: &["24.04", "20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "fp4",
        nome: "Fairphone 4",
        grupo: "Comunidade",
        tela: Some((1080, 2340)),
        polegadas: Some(6.3),
        alvos: &["24.04", "20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "billie2",
        nome: "OnePlus Nord N100",
        grupo: "Comunidade",
        tela: Some((720, 1600)),
        polegadas: Some(6.52),
        alvos: &["24.04", "20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "mimameid",
        nome: "Volla Phone 22",
        grupo: "Volla",
        tela: Some((1080, 2340)),
        polegadas: Some(6.3),
        alvos: &["20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "algiz",
        nome: "Volla Phone Quintus",
        grupo: "Volla",
        tela: None,
        polegadas: None,
        alvos: &["20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "mimir",
        nome: "Volla Tablet",
        grupo: "Volla",
        tela: Some((2560, 1600)),
        polegadas: Some(12.6),
        alvos: &["24.04", "20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
];

/// Perfil pelo `id` (`None` = desconhecido).
#[must_use]
pub fn perfil(id: &str) -> Option<&'static Perfil> {
    PERFIS.iter().find(|p| p.id == id)
}

/// Nome de exibição (`None` = desconhecido).
#[must_use]
pub fn nome_aparelho(id: &str) -> Option<&'static str> {
    perfil(id).map(|p| p.nome)
}

/// Se o perfil roda a versão (`24.04`/`20.04`); sem alvos = combina.
#[must_use]
pub fn combina(perfil_id: &str, versao: &str) -> bool {
    match perfil(perfil_id) {
        None => false,
        Some(p) => p.alvos.is_empty() || p.alvos.contains(&versao),
    }
}

/// Estado do ciclo de vida (fluxo 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    /// Criado no registro, sem imagem.
    SemImagem,
    /// Imagem + overlay prontos, nunca ligado ou restaurado de fábrica.
    Criado,
    /// Processo subiu, QMP/SSH ainda não responde.
    Ligando,
    /// QMP responde, pronto para instalar/abrir.
    Pronto,
    /// Instalando ou abrindo app.
    Ocupado,
    /// `system_powerdown` enviado, esperando o QEMU sair.
    Desligando,
    /// Processo morto, overlay intacto.
    Desligado,
    /// Falha (timeout ou QEMU saiu): limpar volta a `Desligado`.
    Erro,
}

/// Nome estável do estado (ponte e QML).
#[must_use]
pub const fn estado_nome(estado: Estado) -> &'static str {
    match estado {
        Estado::SemImagem => "SemImagem",
        Estado::Criado => "Criado",
        Estado::Ligando => "Ligando",
        Estado::Pronto => "Pronto",
        Estado::Ocupado => "Ocupado",
        Estado::Desligando => "Desligando",
        Estado::Desligado => "Desligado",
        Estado::Erro => "Erro",
    }
}

/// Evento do ciclo de vida (fluxo 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evento {
    /// Imagem baixada + checksum ok + overlay criado.
    ImagemPronta,
    /// `start` no `Criado` ou `Desligado` (ou `RestaurarFoto` no `Desligado`).
    Iniciar,
    /// QMP conectou e SSH responde.
    QmpOk,
    /// `install`/`launch` começou.
    Ocupar,
    /// Terminou.
    Liberar,
    /// `stop` (`system_powerdown`).
    Parar,
    /// QEMU saiu.
    Saiu,
    /// Força após 20 s (`quit`).
    Forcar,
    /// Timeout (90 s no `Ligando`, QEMU sumiu).
    Falha,
    /// Salvar foto (fica `Pronto`).
    Foto,
    /// Restaurar foto (só `Desligado`, volta `Ligando`).
    RestaurarFoto,
    /// Restaurar de fábrica (só `Desligado`, apaga o overlay).
    Fabrica,
    /// Apagar o dispositivo (só `Desligado`, some do registro).
    Apagar,
    /// Limpar o erro (volta `Desligado`).
    Limpar,
}

/// Transição do fluxo 10 (`None` = evento inválido nesse estado).
#[must_use]
pub const fn transicao(de: Estado, evento: Evento) -> Option<Estado> {
    match (de, evento) {
        (Estado::SemImagem, Evento::ImagemPronta) => Some(Estado::Criado),
        (Estado::Criado, Evento::Iniciar) | (Estado::Desligado, Evento::Iniciar) => {
            Some(Estado::Ligando)
        }
        (Estado::Desligado, Evento::RestaurarFoto) => Some(Estado::Ligando),
        (Estado::Ligando, Evento::QmpOk) => Some(Estado::Pronto),
        (Estado::Ligando, Evento::Falha) => Some(Estado::Erro),
        (Estado::Pronto, Evento::Ocupar) => Some(Estado::Ocupado),
        (Estado::Ocupado, Evento::Liberar) => Some(Estado::Pronto),
        (Estado::Pronto, Evento::Parar) => Some(Estado::Desligando),
        (Estado::Desligando, Evento::Saiu) | (Estado::Desligando, Evento::Forcar) => {
            Some(Estado::Desligado)
        }
        (Estado::Pronto, Evento::Foto) => Some(Estado::Pronto),
        (Estado::Desligado, Evento::Fabrica) => Some(Estado::Criado),
        (Estado::Desligado, Evento::Apagar) => Some(Estado::SemImagem),
        (Estado::Erro, Evento::Limpar) => Some(Estado::Desligado),
        _ => None,
    }
}

/// Dispositivo registrado (`devices/<nome>/dispositivo.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct Dispositivo {
    /// Nome no registro (`fp5`, único).
    pub nome: String,
    /// Perfil de fábrica.
    pub perfil: String,
    /// Canal da imagem (`noble` ou `focal`).
    pub canal: String,
    /// RAM da VM (MB).
    pub ram_mb: u32,
    /// CPUs da VM.
    pub cpus: u32,
    /// Tela VNC (`:n`).
    pub vnc: u32,
    /// Porta SSH no host.
    pub ssh: u32,
    /// Vista da T5 (`false` = retrato, `true` = paisagem; o ⟳ alterna).
    pub paisagem: bool,
}

/// Texto do `dispositivo.json` (o mesmo ao criar e ao girar).
fn texto_dispositivo(d: &Dispositivo) -> String {
    format!(
        "{{\n    \"nome\": \"{nome}\",\n    \"perfil\": \"{perfil}\",\n    \"canal\": \"{canal}\",\n    \"ram_mb\": {ram},\n    \"cpus\": {cpus},\n    \"vnc\": {vnc},\n    \"ssh\": {ssh},\n    \"paisagem\": {paisagem}\n}}\n",
        nome = d.nome,
        perfil = d.perfil,
        canal = d.canal,
        ram = d.ram_mb,
        cpus = d.cpus,
        vnc = d.vnc,
        ssh = d.ssh,
        paisagem = d.paisagem,
    )
}

/// Base do registro (`~/.local/share/ustudio`, `doc/emulador.md` §2).
pub fn pasta_base() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "sem HOME para o registro de dispositivos".to_string())?;
    Ok(home.join(".local/share/ustudio"))
}

/// Pasta do dispositivo.
fn pasta_disp(base: &Path, nome: &str) -> PathBuf {
    base.join("devices").join(nome)
}

/// Pasta das imagens (`images/<canal>/`).
/// Pasta das imagens honrando a config (`""` = padrão do registro;
/// `~` = HOME). É a raiz que instalar, estado e boot compartilham (M6.5).
pub fn dir_imagens(base: &Path, cfg_pasta: &str) -> PathBuf {
    let limpa = cfg_pasta.trim();
    if limpa.is_empty() {
        return base.join("images");
    }
    if let Some(resto) = limpa.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(resto);
        }
    }
    PathBuf::from(limpa)
}

/// Arquivo da imagem base (`.raw` do CI ou `.qcow2` convertido) sob `imgs`.
fn base_imagem(canal: &str, imgs: &Path) -> Option<PathBuf> {
    for arq in ["base.qcow2", "base.raw"] {
        let caminho = pasta_canal(imgs, canal).join(arq);
        if caminho.is_file() {
            return Some(caminho);
        }
    }
    None
}

/// `<imgs>/<canal>/`: o layout que instalar, estado e boot compartilham
/// (M6.5, fonte única do sufixo por canal).
fn pasta_canal(imgs: &Path, canal: &str) -> PathBuf {
    imgs.join(canal)
}

/// Se a imagem do canal está baixada na pasta dada (M6.5, Opção A: estado e
/// boot concordam na mesma raiz resolvida — `dir_imagens`; sem `base`
/// implícito, sem sobreposição entre pastas).
#[must_use]
pub fn imagem_pronta(imgs: &Path, canal: &str) -> bool {
    base_imagem(canal, imgs).is_some()
}

/// Socket QMP do dispositivo (`$XDG_RUNTIME_DIR` ou `/tmp`).
fn sock_qmp(nome: &str) -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    runtime.join(format!("ustudio-{nome}.qmp"))
}

/// Lê `"chave": valor` raso (uma chave por linha; número ou texto entre aspas).
fn ler_campo(texto: &str, chave: &str) -> Option<String> {
    let (_, depois) = texto.split_once(&format!("\"{chave}\""))?;
    let (_, valor) = depois.split_once(':')?;
    let valor = valor
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches([',', '}'])
        .trim();
    Some(
        valor
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(valor)
            .to_string(),
    )
}

/// Nome válido no registro (minúsculas, dígitos e `-`).
fn validar_nome(nome: &str) -> Result<(), String> {
    let ok = !nome.is_empty()
        && nome
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(format!("nome inválido (minúsculas, dígitos e `-`): {nome}"))
    }
}

/// Opções da VM montadas num lugar só (M6.3): o que `criar`/`ligar` precisam
/// sem que a ponte conheça campos internos da `Configuracao`.
#[derive(Debug)]
pub struct OpcoesVm {
    /// RAM em MB já validada.
    pub ram_mb: u32,
    /// CPUs já validadas.
    pub cpus: u32,
    /// GPU (`virgl`/`software`; a recusa mora no `ligar_em`).
    pub gpu: String,
    /// Pasta das imagens já resolvida (`dir_imagens`).
    pub dir: PathBuf,
}

/// Monta as opções da config + texto da forma (`Err` em português).
pub fn opcoes_vm(
    base: &Path,
    cfg: &crate::configuracao::Configuracao,
    ram_txt: &str,
    cpus_txt: &str,
) -> Result<OpcoesVm, String> {
    let (ram_mb, cpus) = crate::configuracao::ram_cpus(cfg, ram_txt, cpus_txt)?;
    Ok(OpcoesVm {
        ram_mb,
        cpus,
        gpu: cfg.gpu.clone(),
        dir: dir_imagens(base, &cfg.pasta_imagens),
    })
}

/// Monta as opções do ligar (infalível: GPU e pasta vêm validadas da config).
pub fn opcoes_ligar(base: &Path, cfg: &crate::configuracao::Configuracao) -> OpcoesVm {
    OpcoesVm {
        ram_mb: cfg.ram_padrao,
        cpus: cfg.cpus_padrao,
        gpu: cfg.gpu.clone(),
        dir: dir_imagens(base, &cfg.pasta_imagens),
    }
}

/// Cria o dispositivo no registro (T4.1 sem o download: a imagem chega por
/// `instalar_imagem`, e `ligar` recusa sem ela explicando o `fetch`).
///
/// # Erros
///
/// Nome, perfil, canal, RAM/CPUs ou pasta inválidos; nome já registrado.
pub fn criar_em(
    base: &Path,
    nome: &str,
    perfil_id: &str,
    canal: &str,
    ram_mb: u32,
    cpus: u32,
) -> Result<Dispositivo, String> {
    validar_nome(nome)?;
    let _perfil = perfil(perfil_id).ok_or_else(|| format!("aparelho desconhecido: {perfil_id}"))?;
    if canal != "noble" && canal != "focal" {
        return Err(format!("canal desconhecido (noble|focal): {canal}"));
    }
    let ram_mb = crate::configuracao::validar_ram_mb(ram_mb)?;
    let cpus = crate::configuracao::validar_cpus(cpus)?;
    let pasta = pasta_disp(base, nome);
    if pasta.exists() {
        return Err(format!("dispositivo já existe: {nome}"));
    }
    let existentes = listar_em(base);
    let vnc = existentes.iter().map(|d| d.vnc).max().unwrap_or(0) + 1;
    let ssh = existentes.iter().map(|d| d.ssh).max().unwrap_or(22200) + 1;
    std::fs::create_dir_all(&pasta).map_err(|e| format!("criar {nome}: {e}"))?;
    let disp = Dispositivo {
        nome: nome.to_string(),
        perfil: perfil_id.to_string(),
        canal: canal.to_string(),
        ram_mb,
        cpus,
        vnc,
        ssh,
        paisagem: false,
    };
    std::fs::write(pasta.join("dispositivo.json"), texto_dispositivo(&disp))
        .map_err(|e| format!("gravar {nome}: {e}"))?;
    Ok(disp)
}

/// Lê um dispositivo do registro (`None` = fora do registro).
fn ler_em(base: &Path, nome: &str) -> Option<Dispositivo> {
    let texto = std::fs::read_to_string(pasta_disp(base, nome).join("dispositivo.json")).ok()?;
    let numero = |chave: &str| ler_campo(&texto, chave)?.parse().ok();
    Some(Dispositivo {
        nome: ler_campo(&texto, "nome")?,
        perfil: ler_campo(&texto, "perfil")?,
        canal: ler_campo(&texto, "canal")?,
        ram_mb: numero("ram_mb")?,
        cpus: numero("cpus")?,
        vnc: numero("vnc")?,
        ssh: numero("ssh")?,
        // Registro antigo sem o campo: retrato (o M4 não girava).
        paisagem: ler_campo(&texto, "paisagem").is_some_and(|v| v == "true"),
    })
}

/// Orientação da vista da T5 (`true` = paisagem).
///
/// # Erros
///
/// Fora do registro.
pub fn orientacao_em(base: &Path, nome: &str) -> Result<bool, String> {
    ler_em(base, nome)
        .map(|d| d.paisagem)
        .ok_or_else(|| format!("fora do registro: {nome}"))
}

/// Alterna a vista retrato↔paisagem e persiste (`Ok(true)` = paisagem agora).
/// É estado da vista: o QMP não gira o convidado, então o retrato sai com o
/// PPM girado e o toque remapeia as coordenadas (ver `toque_json`).
///
/// # Erros
///
/// Fora do registro ou falha de disco.
pub fn girar_em(base: &Path, nome: &str) -> Result<bool, String> {
    let mut disp = ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    disp.paisagem = !disp.paisagem;
    std::fs::write(
        pasta_disp(base, nome).join("dispositivo.json"),
        texto_dispositivo(&disp),
    )
    .map_err(|e| format!("girar {nome}: {e}"))?;
    Ok(disp.paisagem)
}

/// Perfil registrado do dispositivo (`None` = fora do registro).
pub fn perfil_de(base: &Path, nome: &str) -> Option<String> {
    ler_em(base, nome).map(|d| d.perfil)
}

/// Todos os registrados, por nome (pasta sem `dispositivo.json` é ignorada).
/// Entradas da amostra de telemetria (M24.1): caminhos explícitos para a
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
fn disco_sondar(pasta: &Path) -> &'static str {
    if !pasta.exists() {
        return "ausente";
    }
    let prova = pasta.join(".ustudio-sonda");
    match std::fs::write(&prova, "sonda").and_then(|()| std::fs::remove_file(&prova)) {
        Ok(()) => "ok",
        Err(_) => "restrito",
    }
}

/// Amostra do GuardaCadeia (M24.1): `"fonte|estado|detalhe"`, uma linha por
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

/// Última amostra publicada (M24.1): a ponte lê aqui a cada polling.
static ULTIMA: std::sync::OnceLock<std::sync::Mutex<String>> = std::sync::OnceLock::new();

fn ultima() -> &'static std::sync::Mutex<String> {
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

/// Sonda periódica (M24.1): o fio amostra e publica até parar.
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

impl Drop for Sonda {
    fn drop(&mut self) {
        self.parar();
    }
}

/// Sonda ligada pela ponte (M24.1): só uma por vez, troca a anterior.
static SONDA: std::sync::OnceLock<std::sync::Mutex<Option<Sonda>>> =
    std::sync::OnceLock::new();

fn sonda() -> &'static std::sync::Mutex<Option<Sonda>> {
    SONDA.get_or_init(|| std::sync::Mutex::new(None))
}

/// Amostra padrão (M24.1): resolve os caminhos reais do hospedeiro; nunca
/// explode — base ausente vira contagem zero e disco ausente.
#[must_use]
pub fn amostra_padrao() -> String {
    let base = pasta_base().unwrap_or_else(|_| PathBuf::from(""));
    let registro = crate::processos::caminho_registro().unwrap_or_else(|_| PathBuf::from(""));
    let bins = [
        ("qemu-img", crate::rodar::tem_bin("qemu-img")),
        ("clickable", crate::rodar::tem_bin("clickable")),
    ];
    let pastas = [base.as_path(), std::path::Path::new(crate::stage::destino())];
    amostrar_em(&Fontes {
        base: &base,
        registro_processos: &registro,
        pastas: &pastas,
        bins: &bins,
    })
}

/// Liga a sonda padrão (troca a anterior; mínimo 100 ms).
pub fn sonda_iniciar(intervalo_ms: u64) -> std::io::Result<()> {
    let mut guarda = sonda().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut antiga) = guarda.take() {
        antiga.parar();
    }
    *guarda = Some(Sonda::iniciar(intervalo_ms.max(100), amostra_padrao)?);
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

pub fn listar_em(base: &Path) -> Vec<Dispositivo> {
    let Ok(entradas) = std::fs::read_dir(base.join("devices")) else {
        return Vec::new();
    };
    let mut nomes: Vec<String> = entradas
        .filter_map(|e| e.ok().map(|e| e.file_name()))
        .filter_map(|n| n.into_string().ok())
        .collect();
    nomes.sort();
    nomes.into_iter().filter_map(|n| ler_em(base, &n)).collect()
}

/// URL do CI da UBports por canal.
pub fn url_imagem(canal: &str) -> Result<String, String> {
    const BASE: &str = "https://ci.ubports.com/job/ubuntu-touch-rootfs/job";
    const ARQ: &str = "lastSuccessfulBuild/artifact/ubuntu-touch-pdk-img-amd64.raw.xz";
    match canal {
        // O `main` parou de gerar a imagem PDK; a estável 24.04-1.x gera.
        "noble" => Ok(format!("{BASE}/ubports%252F24.04-1.x/{ARQ}")),
        "focal" => Err("a UBports não publica mais a imagem PDK do 20.04 (focal) no CI: \
                        use o 24.04 ou instale uma imagem local"
            .to_string()),
        _ => Err(format!("canal desconhecido (noble|focal): {canal}")),
    }
}

/// Percentual concluído (0 sem total; satura em 100).
pub fn pct(feitos: u64, total: Option<u64>) -> u8 {
    match total {
        Some(t) if t > 0 => ((feitos.saturating_mul(100) / t).min(100)) as u8,
        _ => 0,
    }
}

/// Tamanho remoto via `Content-Length` (`None` sem cabeçalho).
pub fn tamanho_remoto(url: &str) -> Option<u64> {
    let saida = std::process::Command::new("curl")
        .args(["-sSI", "--max-time", "15", url])
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    let texto = String::from_utf8_lossy(&saida.stdout);
    texto.lines().find_map(|l| {
        let (_, valor) = l.split_once(':')?;
        if valor.trim().is_empty() || !l.to_ascii_lowercase().starts_with("content-length") {
            return None;
        }
        valor.trim().parse().ok()
    })
}

/// Baixa com `curl` (retoma com `-C -`), relatando `(pct, bytes)`; devolve
/// os bytes finais. Falha de rede vira erro em português.
pub fn baixar_em(
    url: &str,
    destino: &Path,
    relatar: &mut dyn FnMut(u8, u64),
) -> Result<u64, String> {
    if let Some(pai) = destino.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("criar pasta: {e}"))?;
    }
    let total = tamanho_remoto(url);
    let mut filho = std::process::Command::new("curl")
        .args([
            "-L",
            "--proto",
            "=https,http,file",
            "--proto-redir",
            "=https",
            "--fail",
            "-sS",
            "-C",
            "-",
            "--max-time",
            "600",
            "-o",
            destino.to_str().ok_or("destino inválido")?,
            url,
        ])
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("baixar: sem curl ({e})"))?;
    loop {
        let bytes = std::fs::metadata(destino).map(|m| m.len()).unwrap_or(0);
        relatar(pct(bytes, total), bytes);
        match filho
            .try_wait()
            .map_err(|e| format!("baixar: esperar ({e})"))?
        {
            Some(saida) => {
                if !saida.success() {
                    let mut detalhe = String::new();
                    if let Some(saida) = filho.stderr {
                        use std::io::Read as _;
                        let _ = saida.take(512).read_to_string(&mut detalhe);
                    }
                    let detalhe = detalhe.trim().replace('\n', " ");
                    return Err(format!(
                        "baixar: curl falhou{}",
                        if detalhe.is_empty() {
                            String::new()
                        } else {
                            format!(" ({detalhe})")
                        }
                    ));
                }
                break;
            }
            None => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
    let bytes = std::fs::metadata(destino).map(|m| m.len()).unwrap_or(0);
    relatar(pct(bytes, total.or(Some(bytes))), bytes);
    Ok(bytes)
}

/// Verifica o `.xz` (`unxz -t`); devolve `"verificado (N MB)"`.
pub fn verificar_xz(caminho: &Path) -> Result<String, String> {
    let estado = std::process::Command::new("unxz")
        .arg("-t")
        .arg(caminho)
        .output()
        .map_err(|e| format!("verificar: sem unxz ({e})"))?;
    if !estado.status.success() {
        return Err(format!("verificar: {} íntegro", caminho.display()));
    }
    let mb = std::fs::metadata(caminho)
        .map(|m| m.len() / 1_048_576)
        .unwrap_or(0);
    Ok(format!("verificado ({mb} MB)"))
}

/// Mapeia bytes saídos no progresso da fase 2 (90→100; sem total, 90).
fn pct_fase2(feitos: u64, total: u64) -> u8 {
    if total == 0 {
        return 90;
    }
    90 + (feitos.saturating_mul(10) / total).min(10) as u8
}

/// Total descomprimido pelo `xz --robot --list` (`None` sem `xz`/dado ruim).
fn total_xz(origem: &Path) -> Option<u64> {
    let saida = std::process::Command::new("xz")
        .args(["--robot", "--list"])
        .arg(origem)
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    let texto = String::from_utf8_lossy(&saida.stdout);
    texto.lines().find_map(|linha| {
        let campos: Vec<&str> = linha.split('\t').collect();
        if campos.first() == Some(&"totals") {
            campos.get(4)?.parse().ok()
        } else {
            None
        }
    })
}

/// Descomprime com o `unxz` do sistema (binário injetável no `_em`).
pub fn descomprimir_xz(
    origem: &Path,
    destino: &Path,
    relatar: &mut dyn FnMut(u8),
) -> Result<String, String> {
    descomprimir_xz_em("unxz", origem, destino, relatar)
}

/// Descomprime o `.xz` para o `.raw` final, relatando o pct da fase 2.
/// Parcial sai de cena em qualquer falha; erro sempre em português.
pub fn descomprimir_xz_em(
    unxz_bin: &str,
    origem: &Path,
    destino: &Path,
    relatar: &mut dyn FnMut(u8),
) -> Result<String, String> {
    if !origem.is_file() {
        return Err(format!(
            "descomprimir: fonte ausente ({})",
            origem.display()
        ));
    }
    let parcial = destino.with_extension("raw.tmp");
    if let Some(pai) = parcial.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("descomprimir: criar pasta ({e})"))?;
    }
    let saida_tmp = std::fs::File::create(&parcial)
        .map_err(|e| format!("descomprimir: criar parcial ({e})"))?;
    relatar(90);
    let mut filho = std::process::Command::new(unxz_bin)
        .arg("-c")
        .arg(origem)
        .stdout(std::process::Stdio::from(saida_tmp))
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            let _ = std::fs::remove_file(&parcial);
            format!("descomprimir: sem {unxz_bin} ({e})")
        })?;
    let esperado = total_xz(origem);
    let codigo = loop {
        match filho
            .try_wait()
            .map_err(|e| format!("descomprimir: esperar ({e})"))?
        {
            Some(saida) => break saida,
            None => {
                if let Some(total) = esperado.filter(|t| *t > 0) {
                    let feito = std::fs::metadata(&parcial).map(|m| m.len()).unwrap_or(0);
                    relatar(pct_fase2(feito, total));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    };
    if !codigo.success() {
        let mut detalhe = String::new();
        if let Some(saida) = filho.stderr {
            use std::io::Read as _;
            let _ = saida.take(512).read_to_string(&mut detalhe);
        }
        let detalhe = detalhe.trim().replace('\n', " ");
        let _ = std::fs::remove_file(&parcial);
        if detalhe.is_empty() {
            let n = codigo.code().map_or("sinal".to_string(), |c| c.to_string());
            return Err(format!("descomprimir: unxz falhou (código {n})"));
        }
        return Err(format!("descomprimir: arquivo corrompido ({detalhe})"));
    }
    relatar(100);
    std::fs::rename(&parcial, destino).map_err(|e| {
        let _ = std::fs::remove_file(&parcial);
        format!("descomprimir: publicar final ({e})")
    })?;
    let gb = std::fs::metadata(destino).map(|m| m.len()).unwrap_or(0) as f64 / 1_073_741_824.0;
    Ok(format!("pronta ({gb:.1} GB)"))
}

/// Arquivo do estado do fundo (`<pasta do canal>/descarga.estado`).
fn arquivo_estado(imgs: &Path, canal: &str) -> std::path::PathBuf {
    pasta_canal(imgs, canal).join("descarga.estado")
}

/// Grava o estado (troca atômica: escreve e renomeia).
fn gravar_estado(imgs: &Path, canal: &str, linha: &str) {
    let alvo = arquivo_estado(imgs, canal);
    if std::fs::create_dir_all(alvo.parent().expect("pasta")).is_err() {
        return;
    }
    let tmp = alvo.with_extension("estado.tmp");
    if std::fs::write(&tmp, linha).is_err() {
        return;
    }
    let _ = std::fs::rename(&tmp, &alvo);
}

/// Começa o download em segundo plano; devolve o canal (o estado sai em
/// `<pasta do canal>/descarga.estado`). Chamar de novo é a nova tentativa.
pub fn baixar_iniciar_em(imgs: &Path, canal: &str, url: &str) -> Result<String, String> {
    if canal != "noble" && canal != "focal" {
        return Err(format!("canal desconhecido (noble|focal): {canal}"));
    }
    let destino = pasta_canal(imgs, canal).join("fonte.raw.xz");
    let url = url.to_string();
    let canal_id = canal.to_string();
    let imgs_base = imgs.to_path_buf();
    gravar_estado(&imgs_base, &canal_id, "0|iniciando…");
    std::thread::spawn(move || {
        let fundo = |p: u8, b: u64| {
            gravar_estado(&imgs_base, &canal_id, &format!("{p}|{} MB", b / 1_048_576));
        };
        let mut fundo = fundo;
        match baixar_em(&url, &destino, &mut fundo) {
            Ok(_) => match verificar_xz(&destino) {
                Ok(_) => {
                    gravar_estado(&imgs_base, &canal_id, "90|descomprimindo…");
                    let final_raw = pasta_canal(&imgs_base, &canal_id).join("base.raw");
                    let mut fase2 = |p: u8| {
                        gravar_estado(&imgs_base, &canal_id, &format!("{p}|descomprimindo…"));
                    };
                    match descomprimir_xz(&destino, &final_raw, &mut fase2) {
                        Ok(msg) => gravar_estado(&imgs_base, &canal_id, &format!("ok|{msg}")),
                        Err(e) => gravar_estado(&imgs_base, &canal_id, &format!("erro: {e}")),
                    }
                }
                Err(e) => gravar_estado(&imgs_base, &canal_id, &format!("erro: {e}")),
            },
            Err(e) => gravar_estado(&imgs_base, &canal_id, &format!("erro: {e}")),
        }
    });
    Ok(canal.to_string())
}

/// Imagens baixadas (T4 Gerir imagens): `(canal, bytes)` de cada canal
/// com a base pronta, na ordem noble, focal.
pub fn imagens_em(imgs: &Path) -> Vec<(String, u64)> {
    ["noble", "focal"]
        .iter()
        .filter(|c| imagem_pronta(imgs, c))
        .map(|c| {
            let bytes = std::fs::read_dir(pasta_canal(imgs, c))
                .map(|ls| ls.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum())
                .unwrap_or(0);
            ((*c).to_string(), bytes)
        })
        .collect()
}

/// Recusa mexer na imagem que algum dispositivo usa: o disco dele (overlay)
/// é a diferença sobre essa base.
fn imagem_livre(base: &Path, canal: &str) -> Result<(), String> {
    if canal != "noble" && canal != "focal" {
        return Err(format!("canal desconhecido (noble|focal): {canal}"));
    }
    let usam: Vec<String> = listar_em(base).into_iter().filter(|d| d.canal == canal).map(|d| d.nome).collect();
    if usam.is_empty() {
        Ok(())
    } else {
        Err(format!("a imagem {canal} é usada por {}: apague esses dispositivos antes", usam.join(", ")))
    }
}

/// Apaga a imagem do canal (a pasta inteira, com o estado do download).
pub fn apagar_imagem_em(base: &Path, imgs: &Path, canal: &str) -> Result<(), String> {
    imagem_livre(base, canal)?;
    std::fs::remove_dir_all(pasta_canal(imgs, canal)).map_err(|e| format!("apagar a imagem {canal}: {e}"))
}

/// Baixa de novo a versão atual do canal (mesmo caminho do primeiro download).
pub fn atualizar_imagem_em(base: &Path, imgs: &Path, canal: &str, url: &str) -> Result<String, String> {
    imagem_livre(base, canal)?;
    baixar_iniciar_em(imgs, canal, url)
}

/// Estado do download (`"pct|detalhe"`, `"ok|verificado…"`, `"erro: …"` ou
/// `""` quando nunca baixou). Lê o arquivo que o fundo grava.
pub fn estado_descarga(imgs: &Path, canal: &str) -> String {
    std::fs::read_to_string(arquivo_estado(imgs, canal))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Porta SSH do dispositivo (`Err` fora do registro).
pub fn ssh_de(base: &Path, nome: &str) -> Result<u16, String> {
    let disp = ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    Ok(disp.ssh as u16)
}

/// Copia a imagem local para a pasta dada (`<imgs>/<canal>/`, por extensão;
/// M6.5, Opção A: a mesma raiz resolvida que o boot usa — `dir_imagens`).
/// Baixar da rede com progresso é o `baixar_iniciar_em` (M7.5).
///
/// # Erros
///
/// Canal desconhecido, origem ausente ou cópia impossível.
pub fn instalar_imagem_em(imgs: &Path, canal: &str, origem: &Path) -> Result<PathBuf, String> {
    if canal != "noble" && canal != "focal" {
        return Err(format!("canal desconhecido (noble|focal): {canal}"));
    }
    if !origem.is_file() {
        return Err(format!("imagem ausente: {}", origem.display()));
    }
    let destino = match origem.extension().and_then(|e| e.to_str()) {
        Some("qcow2") => "base.qcow2",
        _ => "base.raw",
    };
    let pasta = pasta_canal(imgs, canal);
    std::fs::create_dir_all(&pasta).map_err(|e| format!("criar {}: {e}", pasta.display()))?;
    let destino = pasta.join(destino);
    std::fs::copy(origem, &destino).map_err(|e| format!("copiar imagem: {e}"))?;
    Ok(destino)
}

/// Apaga o dispositivo (só parado: recusa com o processo vivo).
///
/// # Erros
///
/// Fora do registro, ligado, ou falha de disco.
pub fn apagar_em(base: &Path, nome: &str) -> Result<(), String> {
    let disp = ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    let _ = disp;
    if pid_vivo(base, nome).is_some() {
        return Err(format!("pare o {nome} antes de apagar"));
    }
    // Higiene M10.2: a pasta some, então o socket não tem mais dono —
    // sem isso, a queda da VM deixava `ustudio-*.qmp` órfão no runtime.
    let _ = std::fs::remove_file(sock_qmp(nome));
    std::fs::remove_dir_all(pasta_disp(base, nome)).map_err(|e| format!("apagar {nome}: {e}"))
}

/// Restaura de fábrica (só parado: apaga o overlay, volta a `Criado`).
///
/// # Erros
///
/// Fora do registro, ligado, ou falha de disco.
pub fn fabrica_em(base: &Path, nome: &str) -> Result<(), String> {
    ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    if pid_vivo(base, nome).is_some() {
        return Err(format!("pare o {nome} antes de restaurar"));
    }
    let overlay = pasta_disp(base, nome).join("disk.qcow2");
    if overlay.exists() {
        std::fs::remove_file(&overlay).map_err(|e| format!("apagar overlay: {e}"))?;
    }
    Ok(())
}

/// Linha do QEMU (`doc/emulador.md` §2), função pura: resolução só quando o
/// perfil a confirma; sem ela, o QEMU escolhe.
/// VGA pela GPU da config (`virgl` = GL do host, `software` = llvmpipe).
/// Total por construção: o `ligar_em` recusa GPU desconhecida antes de
/// chegar aqui, então o `else` nunca recebe valor inválido por esse caminho.
fn vga_para(gpu: &str, tela: Option<(u32, u32)>) -> String {
    let base = if gpu == "software" {
        "virtio-vga"
    } else {
        "virtio-vga-gl"
    };
    match tela {
        Some((larg, alt)) => format!("{base},xres={larg},yres={alt}"),
        None => base.to_string(),
    }
}

#[must_use]
pub fn args_qemu(disp: &Dispositivo, overlay: &Path, sock: &Path, gpu: &str) -> Vec<String> {
    let mut args = vec![
        "-name".to_string(),
        format!("ustudio-{}", disp.nome),
        "-machine".to_string(),
        "q35".to_string(),
        "-accel".to_string(),
        "kvm".to_string(),
        "-cpu".to_string(),
        "host".to_string(),
        "-smp".to_string(),
        disp.cpus.to_string(),
        "-m".to_string(),
        disp.ram_mb.to_string(),
    ];
    let vga = vga_para(gpu, perfil(&disp.perfil).and_then(|p| p.tela));
    args.extend([
        "-device".to_string(),
        vga,
        "-display".to_string(),
        "egl-headless".to_string(),
    ]);
    args.extend([
        "-vnc".to_string(),
        format!("127.0.0.1:{}", disp.vnc),
        "-device".to_string(),
        "virtio-multitouch-pci".to_string(),
        "-drive".to_string(),
        format!("file={},if=virtio,format=qcow2", overlay.display()),
        "-netdev".to_string(),
        format!("user,id=n0,hostfwd=tcp:127.0.0.1:{}-:22", disp.ssh),
        "-device".to_string(),
        "virtio-net-pci,netdev=n0".to_string(),
        "-qmp".to_string(),
        format!("unix:{},server=on,wait=off", sock.display()),
    ]);
    args
}

/// Cria o overlay sobre a base (restaura de fábrica = apagar ele).
/// `imgs` é a raiz das imagens já resolvida (`dir_imagens`).
///
/// # Erros
///
/// Sem imagem no canal, sem `qemu-img`, ou falha de disco.
pub fn garantir_overlay(base: &Path, disp: &Dispositivo, imgs: &Path) -> Result<PathBuf, String> {
    let overlay = pasta_disp(base, &disp.nome).join("disk.qcow2");
    if overlay.is_file() {
        return Ok(overlay);
    }
    let origem = base_imagem(&disp.canal, imgs).ok_or_else(|| {
        format!(
            "sem imagem {}: use \"Baixar imagem\" em Dispositivos",
            disp.canal
        )
    })?;
    let formato = if origem.extension().and_then(|e| e.to_str()) == Some("qcow2") {
        "qcow2"
    } else {
        "raw"
    };
    let saida = std::process::Command::new("qemu-img")
        .args(["create", "-f", "qcow2", "-F", formato, "-b"])
        .arg(&origem)
        .arg(&overlay)
        .output()
        .map_err(|_| "sem qemu-img: instale o qemu-utils".to_string())?;
    if !saida.status.success() {
        return Err(format!(
            "qemu-img falhou: {}",
            String::from_utf8_lossy(&saida.stderr).trim()
        ));
    }
    Ok(overlay)
}

/// `cmdline` do processo contém a marca (`false` = morreu ou é outro).
fn cmdline_tem(pid: u32, marca: &str) -> bool {
    // Argumento inteiro, não trecho: `ustudio-app` não pode casar com o
    // próprio uStudio, nem `ustudio-a` com `ustudio-a-2`.
    std::fs::read_to_string(format!("/proc/{pid}/cmdline"))
        .is_ok_and(|linha| linha.split('\0').any(|arg| arg == marca))
}

/// Procura o QEMU pela `-name ustudio-<nome>` (acha mesmo o do `boot.sh`).
fn procurar_pid(marca: &str) -> Option<u32> {
    let entradas = std::fs::read_dir("/proc").ok()?;
    let mut pids: Vec<u32> = entradas
        .filter_map(|e| e.ok().map(|e| e.file_name()))
        .filter_map(|n| n.into_string().ok())
        .filter_map(|n| n.parse().ok())
        .collect();
    pids.sort_unstable();
    pids.into_iter().find(|pid| cmdline_tem(*pid, marca))
}

/// PID do QEMU (`None` = sem processo vivo): valida o `qemu.pid` e, sem
/// ele, varre o `/proc` (e grava o achado).
fn pid_vivo(base: &Path, nome: &str) -> Option<u32> {
    let marca = format!("ustudio-{nome}");
    let pid_arq = pasta_disp(base, nome).join("qemu.pid");
    if let Ok(texto) = std::fs::read_to_string(&pid_arq) {
        if let Ok(pid) = texto.trim().parse() {
            if cmdline_tem(pid, &marca) {
                return Some(pid);
            }
        }
    }
    let pid = procurar_pid(&marca)?;
    let _ = std::fs::write(&pid_arq, pid.to_string());
    Some(pid)
}

/// Grupo do processo (`/proc/<pid>/stat`, campo `pgrp`); cai para o
/// próprio pid quando ilegível (pid morto ou reuso).
fn grupo_de(pid: u32) -> u32 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    stat.rsplit(')')
        .next()
        .and_then(|depois| depois.split_whitespace().nth(2)?.parse().ok())
        .unwrap_or(pid)
}

/// Mata a árvore inteira (`kill -9` no grupo, não só no líder): o QEMU
/// sobe destacado via `setsid`, então o grupo é só dele. Sem processo
/// vivo, não faz nada.
pub fn matar_grupo(pid: u32) {
    let grupo = grupo_de(pid);
    let _ = std::process::Command::new("kill")
        .args(["-9", &format!("-{grupo}")])
        .output();
}

/// Envia um comando QMP e devolve o `return` cru (`Err` quando há `error`).
///
/// Fala o mínimo do protocolo: saudação, `qmp_capabilities`, comando.
pub fn qmp_comando(sock: &Path, comando: &str) -> Result<String, String> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    let prazo = Some(std::time::Duration::from_secs(5));
    let mut tentativa: Option<UnixStream> = None;
    for _ in 0..10 {
        match UnixStream::connect(sock) {
            Ok(tubo) => {
                tentativa = Some(tubo);
                break;
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
    let tubo = tentativa.ok_or_else(|| format!("sem QMP: {}", sock.display()))?;
    tubo.set_read_timeout(prazo)
        .map_err(|e| format!("QMP: {e}"))?;
    tubo.set_write_timeout(prazo)
        .map_err(|e| format!("QMP: {e}"))?;
    let mut leitor = BufReader::new(tubo.try_clone().map_err(|e| format!("QMP: {e}"))?);
    let mut linha = String::new();
    leitor
        .read_line(&mut linha)
        .map_err(|e| format!("QMP saudação: {e}"))?;
    let mut tubo = leitor.into_inner();
    let fala = |tubo: &mut UnixStream, texto: &str| -> Result<String, String> {
        tubo.write_all(texto.as_bytes())
            .map_err(|e| format!("QMP enviar: {e}"))?;
        tubo.write_all(b"\n")
            .map_err(|e| format!("QMP enviar: {e}"))?;
        let mut resposta = String::new();
        BufReader::new(tubo.try_clone().map_err(|e| format!("QMP: {e}"))?)
            .read_line(&mut resposta)
            .map_err(|e| format!("QMP ler: {e}"))?;
        Ok(resposta)
    };
    fala(&mut tubo, r#"{"execute": "qmp_capabilities"}"#)?;
    let resposta = fala(&mut tubo, comando)?;
    if resposta.contains("\"error\"") {
        return Err(format!("QMP recusou: {}", resposta.trim()));
    }
    Ok(resposta.trim().to_string())
}

/// Estado real por sondagem (overlay, processo, QMP).
pub fn estado_em(base: &Path, nome: &str) -> Result<(Estado, String), String> {
    let disp = ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    let _ = disp;
    if !pasta_disp(base, nome).join("disk.qcow2").is_file() {
        return Ok((
            Estado::SemImagem,
            "sem imagem: instale a do canal".to_string(),
        ));
    }
    if pid_vivo(base, nome).is_none() {
        if pasta_disp(base, nome).join("qemu.pid").is_file() {
            return Ok((Estado::Desligado, "parado".to_string()));
        }
        return Ok((Estado::Criado, "pronto para ligar".to_string()));
    }
    let sock = sock_qmp(nome);
    match qmp_comando(&sock, r#"{"execute": "query-status"}"#) {
        Ok(resposta) if resposta.contains("\"running\"") => {
            Ok((Estado::Pronto, "ligado".to_string()))
        }
        Ok(_) => Ok((Estado::Ligando, "subindo".to_string())),
        Err(_) => Ok((Estado::Ligando, "subindo".to_string())),
    }
}

/// Liga o dispositivo (sobe o QEMU destacado, como o `boot.sh start`).
/// Devolve `Ligando`: o `Pronto` chega quando QMP/SSH responderem.
///
/// # Erros
///
/// Fora do registro, já ligado, sem imagem, sem QEMU, ou falha de spawn.
pub fn ligar_em(base: &Path, nome: &str, gpu: &str, dir: &Path) -> Result<Estado, String> {
    let disp = ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    // Regra única em `validar_gpu`; a mensagem canônica (maiúscula) vale aqui
    // também — nenhum teste ou tela travava a minúscula antiga.
    crate::configuracao::validar_gpu(gpu)?;
    // O diagrama (transicao) exige `Criado`; aqui o `SemImagem` com imagem
    // no canal dobra `ImagemPronta` + `Iniciar` (o overlay sai no `garantir`).
    match estado_em(base, nome)?.0 {
        Estado::Criado | Estado::Desligado | Estado::SemImagem => {}
        outro => return Err(format!("{} não liga de {}", nome, estado_nome(outro))),
    }
    let overlay = garantir_overlay(base, &disp, dir)?;
    let qemu_bin = std::env::var_os("USTUDIO_QEMU")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("qemu-system-x86_64"));
    let tem_qemu = std::process::Command::new(&qemu_bin)
        .arg("--version")
        .output()
        .is_ok_and(|saida| saida.status.success());
    if !tem_qemu {
        return Err("sem qemu-system-x86_64: instale o qemu-system-x86".to_string());
    }
    let pasta = pasta_disp(base, nome);
    let sock = sock_qmp(nome);
    let _ = std::fs::remove_file(&sock);
    let log = std::fs::File::create(pasta.join("qemu.log")).map_err(|e| format!("log: {e}"))?;
    let filho = std::process::Command::new("setsid")
        .arg("-f")
        .arg(&qemu_bin)
        .args(args_qemu(&disp, &overlay, &sock, gpu))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(
            log.try_clone().map_err(|e| format!("log: {e}"))?,
        ))
        .stderr(std::process::Stdio::from(log))
        .current_dir(&pasta)
        .spawn()
        .map_err(|e| format!("sem setsid/qemu: {e}"))?;
    drop(filho);
    for _ in 0..30 {
        if sock.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    match procurar_pid(&format!("ustudio-{nome}")) {
        Some(pid) => {
            let _ = std::fs::write(pasta.join("qemu.pid"), pid.to_string());
            Ok(Estado::Ligando)
        }
        None => {
            // Higiene de falha (M10.2): o filho pode ter subido sem
            // responder — uma varredura após 1 s fecha a janela de corrida
            // do `setsid -f`, e o grupo + socket caem antes do erro.
            std::thread::sleep(std::time::Duration::from_secs(1));
            if let Some(pid) = procurar_pid(&format!("ustudio-{nome}")) {
                matar_grupo(pid);
            }
            let _ = std::fs::remove_file(&sock);
            Err(format!(
                "o QEMU de {nome} saiu cedo: veja {}",
                pasta.join("qemu.log").display()
            ))
        }
    }
}

/// Desliga limpo via QMP (`system_powerdown`), com força após 20 s.
///
/// # Erros
///
/// Fora do registro ou já parado.
pub fn parar_em(base: &Path, nome: &str) -> Result<Estado, String> {
    ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    let pid = pid_vivo(base, nome).ok_or_else(|| format!("{nome} já está parado"))?;
    let sock = sock_qmp(nome);
    if sock.exists() {
        let _ = qmp_comando(&sock, r#"{"execute": "system_powerdown"}"#);
        for _ in 0..20 {
            if pid_vivo(base, nome).is_none() {
                let _ = std::fs::remove_file(&sock);
                return Ok(Estado::Desligado);
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    // Força no GRUPO (M10.2): o QEMU sobe destacado, então só os dele
    // caem — filhos que o `kill` no líder deixava órfãos morrem juntos.
    matar_grupo(pid);
    let _ = std::fs::remove_file(&sock);
    Ok(Estado::Desligado)
}

/// Desliga todos os ligados, em paralelo (T7 "Desligar VMs ao sair").
/// Devolve os nomes que pararam; o que falha fica ligado, sem travar a saída.
pub fn desligar_todos_em(base: &Path) -> Vec<String> {
    let ligados: Vec<String> = listar_em(base)
        .into_iter()
        .map(|d| d.nome)
        .filter(|nome| pid_vivo(base, nome).is_some())
        .collect();
    std::thread::scope(|s| {
        let tarefas: Vec<_> = ligados
            .iter()
            .map(|nome| s.spawn(move || parar_em(base, nome).ok().map(|_| nome.clone())))
            .collect();
        tarefas.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
    })
}

/// Salva a foto via QMP (só ligado).
pub fn foto_em(base: &Path, nome: &str, rotulo: &str) -> Result<(), String> {
    valido_foto(rotulo)?;
    ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    if pid_vivo(base, nome).is_none() {
        return Err(format!("{nome} está parado: ligue para fotografar"));
    }
    qmp_comando(
        &sock_qmp(nome),
        &format!(r#"{{"execute": "savevm", "arguments": {{"name": "{rotulo}"}}}}"#),
    )?;
    Ok(())
}

/// Fotos guardadas no disco do dispositivo (nomes, na ordem em que foram
/// tiradas); sem disco ainda, nenhuma. `-U` lê mesmo com a VM ligada.
pub fn fotos_em(base: &Path, nome: &str) -> Result<Vec<String>, String> {
    ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    let disco = pasta_disp(base, nome).join("disk.qcow2");
    if !disco.is_file() {
        return Ok(Vec::new());
    }
    let saida = std::process::Command::new("qemu-img")
        .args(["snapshot", "-U", "-l"])
        .arg(&disco)
        .output()
        .map_err(|_| "sem qemu-img: instale o qemu-utils".to_string())?;
    if !saida.status.success() {
        return Err(format!("ler as fotos: {}", String::from_utf8_lossy(&saida.stderr).trim()));
    }
    // Tabela do qemu-img: "ID  TAG  VM SIZE …"; a TAG é a 2ª coluna.
    Ok(String::from_utf8_lossy(&saida.stdout)
        .lines()
        .filter(|l| l.split_whitespace().next().is_some_and(|id| id.chars().all(|c| c.is_ascii_digit())))
        .filter_map(|l| l.split_whitespace().nth(1).map(str::to_string))
        .collect())
}

/// Volta o disco a uma foto (só parado; o próximo ligar sobe nela). O QMP
/// não serve aqui: com a VM parada não há socket, então vai pelo `qemu-img`.
pub fn voltar_em(base: &Path, nome: &str, rotulo: &str) -> Result<(), String> {
    valido_foto(rotulo)?;
    ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    if pid_vivo(base, nome).is_some() {
        return Err(format!("pare o {nome} antes de restaurar a foto"));
    }
    if !fotos_em(base, nome)?.iter().any(|f| f == rotulo) {
        return Err(format!("{nome} não tem a foto {rotulo}"));
    }
    let saida = std::process::Command::new("qemu-img")
        .args(["snapshot", "-a", rotulo])
        .arg(pasta_disp(base, nome).join("disk.qcow2"))
        .output()
        .map_err(|_| "sem qemu-img: instale o qemu-utils".to_string())?;
    if saida.status.success() {
        Ok(())
    } else {
        Err(format!("voltar à foto: {}", String::from_utf8_lossy(&saida.stderr).trim()))
    }
}

/// Troca RAM e CPUs (só parado: valem no próximo ligar).
pub fn recursos_em(base: &Path, nome: &str, ram_mb: u32, cpus: u32) -> Result<(), String> {
    let mut disp = ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    if pid_vivo(base, nome).is_some() {
        return Err(format!("pare o {nome} antes de mudar os recursos"));
    }
    disp.ram_mb = crate::configuracao::validar_ram_mb(ram_mb)?;
    disp.cpus = crate::configuracao::validar_cpus(cpus)?;
    crate::sessao::gravar_atomico(&pasta_disp(base, nome).join("dispositivo.json"), &texto_dispositivo(&disp))
        .map_err(|e| format!("gravar {nome}: {e}"))
}

/// Visualizadores VNC conhecidos, na ordem de preferência, com os
/// argumentos para a tela `:n` (porta 5900 + n).
const VISUALIZADORES: [(&str, &str); 5] = [
    ("remmina", "-c vnc://127.0.0.1:{porta}"),
    ("krdc", "vnc://127.0.0.1:{porta}"),
    ("vncviewer", "127.0.0.1:{n}"),
    ("gvncviewer", "127.0.0.1:{n}"),
    ("vinagre", "127.0.0.1:{porta}"),
];

/// Comando da janela separada (T5 ⧉) com o primeiro visualizador que
/// `existe`; `None` sem nenhum.
pub fn comando_janela(vnc: u32, existe: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    VISUALIZADORES.iter().find(|(bin, _)| existe(bin)).map(|(bin, args)| {
        let args = args.replace("{porta}", &(5900 + vnc).to_string()).replace("{n}", &vnc.to_string());
        std::iter::once((*bin).to_string()).chain(args.split(' ').map(str::to_string)).collect()
    })
}

/// Abre a tela do dispositivo ligado num visualizador VNC do sistema, em
/// janela própria (o QEMU sobe sem janela; a tela sai só pelo VNC).
pub fn abrir_janela_em(base: &Path, nome: &str) -> Result<String, String> {
    let disp = ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    if pid_vivo(base, nome).is_none() {
        return Err(format!("ligue o {nome} para abrir a tela em outra janela"));
    }
    let cmd = comando_janela(disp.vnc, crate::rodar::tem_bin).ok_or(
        "sem visualizador VNC: instale o Remmina, o KRDC ou o TigerVNC (vncviewer)",
    )?;
    let mut filho = std::process::Command::new(&cmd[0])
        .args(&cmd[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("abrir {}: {e}", cmd[0]))?;
    // Colhe o processo quando ele fechar (sem zumbi), sem travar a tela.
    std::thread::spawn(move || filho.wait());
    Ok(cmd[0].clone())
}

/// Resolução confirmada do perfil (não chutamos, `doc/dispositivos.md`).
fn resolucao(perfil_id: &str) -> Result<(u32, u32), String> {
    perfil(perfil_id)
        .and_then(|p| p.tela)
        .ok_or_else(|| format!("sem resolução confirmada para {perfil_id}"))
}

/// 0..1 da vista vira px do convidado (gira + grampa + arredonda) — o mapa
/// que toque, deslize e pinça compartilham (M6.6, fio único do F5).
fn ponto_para(perfil_id: &str, x: f64, y: f64, paisagem: bool) -> Result<(u32, u32), String> {
    let (larg, alt) = resolucao(perfil_id)?;
    let (xn, yn) = if paisagem { (y, 1.0 - x) } else { (x, y) };
    Ok((
        (xn.clamp(0.0, 1.0) * larg as f64).round() as u32,
        (yn.clamp(0.0, 1.0) * alt as f64).round() as u32,
    ))
}

/// Monta o toque absoluto: 0..1 viram px da resolução confirmada do perfil.
/// Sem resolução confirmada, recusa (não chutamos, `doc/dispositivos.md`).
///
/// Com a vista em paisagem, o 0..1 corre sobre o quadro exibido (girado):
/// x exibido vira y do convidado, e vice-versa (`girar_em`).
///
/// O botão é `left`: o `input-send-event` do QEMU o entrega como toque na
/// tela `virtio-multitouch-pci` (pinça com dois dedos é follow-up).
pub fn toque_json(
    perfil_id: &str,
    x: f64,
    y: f64,
    baixo: bool,
    paisagem: bool,
) -> Result<String, String> {
    let (px, py) = ponto_para(perfil_id, x, y, paisagem)?;
    let baixo = if baixo { "true" } else { "false" };
    Ok(format!(
        concat!(
            "{{\"execute\": \"input-send-event\", \"arguments\": {{\"events\": [",
            "{{\"type\": \"abs\", \"data\": {{\"axis\": \"x\", \"value\": {x}}}}}, ",
            "{{\"type\": \"abs\", \"data\": {{\"axis\": \"y\", \"value\": {y}}}}}, ",
            "{{\"type\": \"btn\", \"data\": {{\"down\": {baixo}, \"button\": \"left\"}}}}",
            "]}}}}"
        ),
        x = px,
        y = py,
        baixo = baixo
    ))
}

/// Um passo absoluto (`abs` x/y) na rajada de eventos.
fn empurra_abs(eventos: &mut String, coord: &str, valor: u32) {
    eventos.push_str(&format!(
        "{{\"type\": \"abs\", \"data\": {{\"axis\": \"{coord}\", \"value\": {valor}}}}}, "
    ));
}

/// Monta o deslize (arrasto com o dedo embaixo): uma rajada só de
/// `input-send-event` — `down` no início, 5 pontos interpolados e `up` no fim
/// (atômico: sem idas e vindas por ponto como no arrasto transmitido). A
/// borda esquerda abre o launcher e a de cima, as notificações (a T5 decide).
/// Como no toque, a vista girada corre sobre o quadro exibido.
pub fn deslize_json(
    perfil_id: &str,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    paisagem: bool,
) -> Result<String, String> {
    let ponto = |x: f64, y: f64| ponto_para(perfil_id, x, y, paisagem);
    let mut eventos = String::new();
    let (ax, ay) = ponto(x0, y0)?;
    empurra_abs(&mut eventos, "x", ax);
    empurra_abs(&mut eventos, "y", ay);
    eventos.push_str("{\"type\": \"btn\", \"data\": {\"down\": true, \"button\": \"left\"}}, ");
    for i in 1..=5 {
        let t = f64::from(i) / 5.0;
        let (px, py) = ponto(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)?;
        empurra_abs(&mut eventos, "x", px);
        empurra_abs(&mut eventos, "y", py);
    }
    eventos.push_str("{\"type\": \"btn\", \"data\": {\"down\": false, \"button\": \"left\"}}");
    Ok(format!(
        "{{\"execute\": \"input-send-event\", \"arguments\": {{\"events\": [{eventos}]}}}}"
    ))
}

/// Monta a pinça (dois dedos juntos no centro e 4 passos até a abertura
/// total ao longo do vetor): uma rajada só de `input-send-event` com `mtt`
/// em dois slots — `begin`, 4 passos de `update` e `end` (o `end` solta na
/// abertura final). O vetor chega em 0..1 da vista e vira px euclidiano do
/// convidado (gira sem transladar); cada dedo grampa nas bordas. O formato
/// segue o esquema do QEMU real (`query-qmp-schema`: `type`, `slot`,
/// `tracking-id`, `axis`, `value`). Como no toque, a vista girada corre
/// sobre o quadro exibido.
pub fn pinca_json(
    perfil_id: &str,
    cx: f64,
    cy: f64,
    dx: f64,
    dy: f64,
    paisagem: bool,
) -> Result<String, String> {
    let (larg, alt) = resolucao(perfil_id)?;
    let (ccx, ccy) = ponto_para(perfil_id, cx, cy, paisagem)?;
    let (vx, vy) = if paisagem {
        (dy * larg as f64, -dx * alt as f64)
    } else {
        (dx * larg as f64, dy * alt as f64)
    };
    let mtt = |tipo: &str, slot: u32, tid: u32, eixo: &str, valor: u32| {
        format!("{{\"type\": \"mtt\", \"data\": {{\"type\": \"{tipo}\", \"slot\": {slot}, \"tracking-id\": {tid}, \"axis\": \"{eixo}\", \"value\": {valor}}}}}")
    };
    let mut eventos = Vec::new();
    let dedo = |lado: f64, t: f64| {
        (
            (ccx as f64 + lado * vx * t).clamp(0.0, larg as f64).round() as u32,
            (ccy as f64 + lado * vy * t).clamp(0.0, alt as f64).round() as u32,
        )
    };
    let (ax0, ay0) = dedo(-1.0, 0.0);
    let (bx0, by0) = dedo(1.0, 0.0);
    eventos.push(mtt("begin", 0, 1, "x", ax0));
    eventos.push(mtt("update", 0, 1, "y", ay0));
    eventos.push(mtt("begin", 1, 2, "x", bx0));
    eventos.push(mtt("update", 1, 2, "y", by0));
    for i in 1..=4 {
        let t = f64::from(i) / 4.0;
        let (ax, ay) = dedo(-1.0, t);
        let (bx, by) = dedo(1.0, t);
        eventos.push(mtt("update", 0, 1, "x", ax));
        eventos.push(mtt("update", 0, 1, "y", ay));
        eventos.push(mtt("update", 1, 2, "x", bx));
        eventos.push(mtt("update", 1, 2, "y", by));
    }
    let (ax, _) = dedo(-1.0, 1.0);
    let (bx, _) = dedo(1.0, 1.0);
    eventos.push(mtt("end", 0, 1, "x", ax));
    eventos.push(mtt("end", 1, 2, "x", bx));
    let eventos = eventos.join(", ");
    Ok(format!(
        "{{\"execute\": \"input-send-event\", \"arguments\": {{\"events\": [{eventos}]}}}}"
    ))
}

/// Monta a tecla (`volume_up`, `power`, …) para o `input-send-event`.
pub fn tecla_json(codigo: &str, baixo: bool) -> Result<String, String> {
    let ok = !codigo.is_empty()
        && codigo
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !ok {
        return Err(format!("tecla inválida: {codigo}"));
    }
    let baixo = if baixo { "true" } else { "false" };
    Ok(format!(
        concat!(
            "{{\"execute\": \"input-send-event\", \"arguments\": {{\"events\": [",
            "{{\"type\": \"key\", \"data\": {{\"down\": {baixo}, ",
            "\"key\": {{\"type\": \"qcode\", \"data\": \"{codigo}\"}}}}}}",
            "]}}}}"
        ),
        baixo = baixo,
        codigo = codigo
    ))
}

/// Comando `screendump` para o destino (`.ppm`, como o `qmp.py`).
#[must_use]
pub fn comando_tela(destino: &Path) -> String {
    format!(
        "{{\"execute\": \"screendump\", \"arguments\": {{\"filename\": \"{}\"}}}}",
        destino.display()
    )
}

/// Gira um PPM P6 90° no sentido horário (a vista paisagem da T5).
/// Devolve os bytes inteiros (cabeçalho com as dims trocadas + pixels).
///
/// # Erros
///
/// Magia, máximo ou tamanho que não formam um P6 íntegro.
pub fn girar_ppm(ppm: &[u8]) -> Result<Vec<u8>, String> {
    fn branco(b: u8) -> bool {
        b == b' ' || b == b'\t' || b == b'\n' || b == b'\r'
    }
    // Lê um átomo pulando brancos e comentários (`#` até a quebra).
    fn atomo(bytes: &[u8], pos: &mut usize) -> Result<String, String> {
        loop {
            while *pos < bytes.len() && branco(bytes[*pos]) {
                *pos += 1;
            }
            if *pos < bytes.len() && bytes[*pos] == b'#' {
                while *pos < bytes.len() && bytes[*pos] != b'\n' {
                    *pos += 1;
                }
                continue;
            }
            break;
        }
        let inicio = *pos;
        while *pos < bytes.len() && !branco(bytes[*pos]) {
            *pos += 1;
        }
        if inicio == *pos {
            return Err("ppm cortado no cabeçalho".to_string());
        }
        String::from_utf8(bytes[inicio..*pos].to_vec())
            .map_err(|_| "ppm com cabeçalho inválido".to_string())
    }
    let mut pos = 0;
    if atomo(ppm, &mut pos)? != "P6" {
        return Err("ppm sem magia P6".to_string());
    }
    let larg: usize = atomo(ppm, &mut pos)?
        .parse()
        .map_err(|_| "ppm com largura inválida".to_string())?;
    let alt: usize = atomo(ppm, &mut pos)?
        .parse()
        .map_err(|_| "ppm com altura inválida".to_string())?;
    if atomo(ppm, &mut pos)? != "255" {
        return Err("ppm com máximo diferente de 255".to_string());
    }
    if larg == 0 || alt == 0 {
        return Err("ppm com dimensão zero".to_string());
    }
    // Um branco separa o cabeçalho dos pixels; o resto é `larg*alt*3` bytes.
    if pos >= ppm.len() || !branco(ppm[pos]) {
        return Err("ppm sem separador antes dos pixels".to_string());
    }
    pos += 1;
    let px = &ppm[pos..];
    if px.len() != larg * alt * 3 {
        return Err(format!(
            "ppm com {} bytes, esperava {}",
            px.len(),
            larg * alt * 3
        ));
    }
    // Horário: o pixel exibido (dx, dy) no quadro (alt×larg) é o (dy, alt-1-dx)
    // da imagem original (larg×alt, linha com passo `larg`).
    let mut fora = format!("P6\n{alt} {larg}\n255\n").into_bytes();
    fora.reserve(alt * larg * 3);
    for dy in 0..larg {
        for dx in 0..alt {
            let de = ((alt - 1 - dx) * larg + dy) * 3;
            fora.extend_from_slice(&px[de..de + 3]);
        }
    }
    Ok(fora)
}

/// Foto da tela via QMP (`devices/<nome>/tela.ppm`). Com a vista em
/// paisagem, o arquivo sai com o PPM girado (`girar_em`).
///
/// # Erros
///
/// Fora do registro, parado, QMP mudo, a tela não saiu no arquivo, ou o PPM
/// saiu ilegível com a vista girada.
pub fn retrato_em(base: &Path, nome: &str) -> Result<PathBuf, String> {
    let disp = ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    if pid_vivo(base, nome).is_none() {
        return Err(format!("{nome} está parado: ligue para ver a tela"));
    }
    let destino = pasta_disp(base, nome).join("tela.ppm");
    let _ = std::fs::remove_file(&destino);
    qmp_comando(&sock_qmp(nome), &comando_tela(&destino))?;
    if !destino.is_file() {
        return Err(format!("a tela de {nome} não saiu no arquivo"));
    }
    if disp.paisagem {
        let bytes = std::fs::read(&destino).map_err(|e| format!("ler a tela de {nome}: {e}"))?;
        let girados =
            girar_ppm(&bytes).map_err(|e| format!("a tela de {nome} saiu ilegível: {e}"))?;
        std::fs::write(&destino, girados).map_err(|e| format!("girar a tela de {nome}: {e}"))?;
    }
    Ok(destino)
}

/// Envia um `input-send-event` pronto (`toque_json`/`tecla_json`).
///
/// # Erros
///
/// Fora do registro, parado, ou QMP mudo.
pub fn entrada_em(base: &Path, nome: &str, evento: &str) -> Result<(), String> {
    ler_em(base, nome).ok_or_else(|| format!("fora do registro: {nome}"))?;
    if pid_vivo(base, nome).is_none() {
        return Err(format!("{nome} está parado: ligue para tocar"));
    }
    qmp_comando(&sock_qmp(nome), evento)?;
    Ok(())
}

/// Pasta das capturas (`~/Imagens/uStudio`, spec T5), criando se faltar.
pub fn pasta_capturas() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "sem HOME para as capturas".to_string())?;
    let pasta = home.join("Imagens/uStudio");
    std::fs::create_dir_all(&pasta).map_err(|e| format!("criar capturas: {e}"))?;
    Ok(pasta)
}

/// Rótulo da foto (o QMP aceita pouco: letras, dígitos, `-` e `_`).
fn valido_foto(rotulo: &str) -> Result<(), String> {
    let ok = !rotulo.is_empty()
        && rotulo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(format!("foto inválida: {rotulo}"))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn base_temp(nome: &str) -> PathBuf {
        let base = std::env::temp_dir().join(nome);
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("base temp");
        base
    }

    fn disp_novo(base: &Path, nome: &str) -> Dispositivo {
        criar_em(base, nome, "fp5", "noble", 3072, 4).expect("cria")
    }

    /// T4: 6 perfis de fábrica, sem resolução chutada (`billie2` sem tela).
    #[test]
    fn perfis_seis_e_sem_chute() {
        assert_eq!(
            PERFIS.len(),
            6,
            "fábrica: {:?}",
            PERFIS.iter().map(|p| p.id).collect::<Vec<_>>()
        );
        assert_eq!(nome_aparelho("billie2"), Some("OnePlus Nord N100"));
        assert_eq!(perfil("fp5").and_then(|p| p.tela), Some((1224, 2700)));
        assert_eq!(perfil("nokia"), None);
        // Confirmados em devices.ubuntu-touch.io (2026-10-23).
        assert_eq!(perfil("billie2").and_then(|p| p.tela), Some((720, 1600)));
        assert_eq!(perfil("billie2").and_then(|p| p.polegadas), Some(6.52));
        assert_eq!(
            perfil("billie2").map(|p| p.alvos),
            Some(&["24.04", "20.04"][..])
        );
        assert_eq!(perfil("mimir").and_then(|p| p.tela), Some((2560, 1600)));
        assert_eq!(perfil("mimir").and_then(|p| p.polegadas), Some(12.6));
        assert_eq!(perfil("fp5").and_then(|p| p.polegadas), Some(6.46));
        // A página do Quintus não informa a tela: segue sem chute.
        assert_eq!(perfil("algiz").and_then(|p| p.tela), None);
        assert_eq!(perfil("algiz").and_then(|p| p.polegadas), None);
    }

    /// T4: compatibilidade aparelho ↔ versão (vazio = a confirmar, combina).
    #[test]
    fn combina_versao() {
        assert!(combina("fp5", "24.04"));
        assert!(combina("fp5", "20.04"));
        assert!(!combina("mimameid", "24.04"));
        assert!(combina("mimameid", "20.04"));
        assert!(combina("mimir", "24.04"));
        assert!(combina("billie2", "20.04"));
        assert!(!combina("nokia", "24.04"));
    }

    /// M24.1: amostra com stubs — payload em português, sem QEMU de verdade.
    #[test]
    fn amostra_hospedeiro_com_stubs() {
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp("m24-amostra-base");
        let disco_ok = base.join("imagens");
        std::fs::create_dir_all(&disco_ok).expect("pasta");
        let fontes = super::Fontes {
            base: &base,
            registro_processos: &base.join("rodando.log"),
            pastas: &[&disco_ok, std::path::Path::new("/inexistente-m24-xyz")],
            bins: &[("qemu-img", true), ("clickable", false)],
        };
        let esperado = format!(
            "aparelhos|0|registrados\nprocessos|0|ativos\nbin|ok|qemu-img\nbin|ausente|clickable\ndisco|ok|{}\ndisco|ausente|/inexistente-m24-xyz",
            disco_ok.display()
        );
        assert_eq!(super::amostrar_em(&fontes), esperado);
    }

    /// M24.1: a sonda publica amostras e para sem vazar thread.
    #[test]
    fn sonda_publica_e_para_sem_vazar() {
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let contador = std::sync::Arc::new(std::sync::Mutex::new(0usize));
        let fonte = {
            let contador = contador.clone();
            move || {
                let mut n = contador.lock().unwrap_or_else(|e| e.into_inner());
                *n += 1;
                format!("sonda|ok|{n}")
            }
        };
        let mut sonda = super::Sonda::iniciar(5, fonte).expect("inicia");
        std::thread::sleep(std::time::Duration::from_millis(100));
        sonda.parar();
        let n = *contador.lock().unwrap_or_else(|e| e.into_inner());
        assert!(n >= 3, "amostrou: {n}");
        assert_eq!(
            super::ultima_amostra(),
            format!("sonda|ok|{n}"),
            "última publicada"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(
            *contador.lock().unwrap_or_else(|e| e.into_inner()),
            n,
            "parada não amostra"
        );
    }

    /// M24.1: a entrada de produção publica amostra real e para sem vazar.
    #[test]
    fn sonda_padrao_publica_e_para() {
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        super::sonda_parar();
        super::sonda_iniciar(100).expect("liga");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let payload = super::ultima_amostra();
        assert!(
            payload.starts_with("aparelhos|"),
            "cabeçalho: {payload}"
        );
        for fonte in ["processos|", "\nbin|", "\ndisco|"] {
            assert!(payload.contains(fonte), "tem {fonte}: {payload}");
        }
        assert!(super::sonda_parar(), "estava ligada");
        assert!(!super::sonda_parar(), "segunda para dá falso");
    }

    /// T4: o fluxo 10 inteiro passa nas transições, e inválida recusa.
    #[test]
    fn transicao_cobre_fluxo10() {
        use Estado::*;
        use Evento::*;
        let vai = |de: Estado, ev: Evento| transicao(de, ev).expect("transição válida");
        assert_eq!(vai(SemImagem, ImagemPronta), Criado);
        assert_eq!(vai(Criado, Iniciar), Ligando);
        assert_eq!(vai(Desligado, Iniciar), Ligando);
        assert_eq!(vai(Desligado, RestaurarFoto), Ligando);
        assert_eq!(vai(Ligando, QmpOk), Pronto);
        assert_eq!(vai(Ligando, Falha), Erro);
        assert_eq!(vai(Pronto, Ocupar), Ocupado);
        assert_eq!(vai(Ocupado, Liberar), Pronto);
        assert_eq!(vai(Pronto, Foto), Pronto);
        assert_eq!(vai(Pronto, Parar), Desligando);
        assert_eq!(vai(Desligando, Saiu), Desligado);
        assert_eq!(vai(Desligando, Forcar), Desligado);
        assert_eq!(vai(Desligado, Fabrica), Criado);
        assert_eq!(vai(Desligado, Apagar), SemImagem);
        assert_eq!(vai(Erro, Limpar), Desligado);
        for invalida in [
            (Criado, Parar),
            (Pronto, Iniciar),
            (Ligando, Apagar),
            (SemImagem, Iniciar),
            (Desligado, QmpOk),
            (Criado, Fabrica),
        ] {
            assert_eq!(transicao(invalida.0, invalida.1), None, "{invalida:?}");
        }
    }

    /// T4: criar lista reler; recusas não escrevem nada.
    #[test]
    fn criar_listar_apagar() {
        let base = base_temp("ustudio-t4-registro");
        assert!(listar_em(&base).is_empty());
        let disp = disp_novo(&base, "fp5");
        assert_eq!((disp.vnc, disp.ssh), (1, 22201));
        let segundo = criar_em(&base, "volla22", "mimameid", "focal", 2048, 2).expect("cria");
        assert_eq!((segundo.vnc, segundo.ssh), (2, 22202));
        let nomes: Vec<_> = listar_em(&base).iter().map(|d| d.nome.clone()).collect();
        assert_eq!(nomes, vec!["fp5".to_string(), "volla22".to_string()]);
        assert!(
            criar_em(&base, "fp5", "fp5", "noble", 3072, 4).is_err_and(|e| e.contains("já existe"))
        );
        assert!(criar_em(&base, "FP5", "fp5", "noble", 3072, 4).is_err());
        assert!(criar_em(&base, "novo", "nokia", "noble", 3072, 4)
            .is_err_and(|e| e.contains("desconhecido")));
        assert!(
            criar_em(&base, "novo", "fp5", "jammy", 3072, 4).is_err_and(|e| e.contains("canal"))
        );
        assert!(criar_em(&base, "novo", "fp5", "noble", 512, 4).is_err_and(|e| e.contains("RAM")));
        assert!(criar_em(&base, "novo", "fp5", "noble", 3072, 32).is_err_and(|e| e.contains("CPU")));
        apagar_em(&base, "fp5").expect("apaga");
        assert_eq!(listar_em(&base).len(), 1);
        apagar_em(&base, "fp5").expect_err("fora do registro");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M6.1: bordas das faixas no criar travadas byte a byte.
    #[test]
    fn criar_faixas_travadas() {
        let base = base_temp("ustudio-m61-faixas");
        criar_em(&base, "min", "fp5", "noble", 1024, 1).expect("mínimos");
        criar_em(&base, "max", "fp5", "noble", 16384, 16).expect("máximos");
        assert_eq!(
            criar_em(&base, "rc", "fp5", "noble", 512, 4).expect_err("ram abaixo"),
            "RAM inválida (1024–16384 MB): 512"
        );
        assert_eq!(
            criar_em(&base, "ra", "fp5", "noble", 32768, 4).expect_err("ram acima"),
            "RAM inválida (1024–16384 MB): 32768"
        );
        assert_eq!(
            criar_em(&base, "cb", "fp5", "noble", 2048, 0).expect_err("cpus abaixo"),
            "CPUs inválidas (1–16): 0"
        );
        assert_eq!(
            criar_em(&base, "ca", "fp5", "noble", 2048, 17).expect_err("cpus acima"),
            "CPUs inválidas (1–16): 17"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A marca casa o argumento inteiro: `ustudio-a` não acha `ustudio-a-2`
    /// nem o `ustudio-app` do próprio uStudio.
    #[test]
    fn cmdline_tem_casa_argumento_inteiro() {
        let mut filho = std::process::Command::new("bash")
            .args(["-c", "exec -a ustudio-a-2 sleep 30"])
            .spawn()
            .expect("filho");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let pid = filho.id();
        let casa = (cmdline_tem(pid, "ustudio-a-2"), cmdline_tem(pid, "ustudio-a"));
        let _ = filho.kill();
        let _ = filho.wait();
        assert_eq!(casa, (true, false));
    }

    /// M6.5: instalar + estado concordam na mesma pasta (fio único, Opção A;
    /// red antes da nova assinatura). Pastas distintas não se enxergam.
    #[test]
    fn instalar_estado_mesma_pasta() {
        let base = base_temp("ustudio-m65-pasta");
        let padrao = dir_imagens(&base, "");
        let fora = base.join("fora");
        let falsa = base.join("falsa.raw");
        std::fs::write(&falsa, b"raw").expect("falsa");
        // Custom primeiro: o padrão continua sem a imagem (sem sobreposição).
        let destino_fora = instalar_imagem_em(&fora, "noble", &falsa).expect("instala fora");
        assert!(
            destino_fora.ends_with("fora/noble/base.raw"),
            "{}",
            destino_fora.display()
        );
        assert!(imagem_pronta(&fora, "noble"));
        assert!(!imagem_pronta(&padrao, "noble"));
        // Padrão: comportamento antigo preservado no fio único.
        let destino = instalar_imagem_em(&padrao, "noble", &falsa).expect("instala");
        assert!(destino.ends_with("images/noble/base.raw"));
        assert!(imagem_pronta(&padrao, "noble"));
        assert!(!imagem_pronta(&padrao, "focal"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M7.5: URL do CI por canal (o 24.04 sai do job 24.04-1.x, com o nome
    /// que o CI publica); o 20.04 saiu do CI e recusa explicando.
    #[test]
    fn url_imagem_por_canal() {
        let noble = super::url_imagem("noble").expect("noble");
        assert_eq!(
            noble,
            "https://ci.ubports.com/job/ubuntu-touch-rootfs/job/ubports%252F24.04-1.x/lastSuccessfulBuild/artifact/ubuntu-touch-pdk-img-amd64.raw.xz"
        );
        let focal = super::url_imagem("focal").expect_err("focal fora do CI");
        assert!(focal.contains("20.04"), "{focal}");
        super::url_imagem("outro").expect_err("canal");
    }

    /// M7.5: percentual satura e zera sem total.
    #[test]
    fn pct_satura_e_zero() {
        assert_eq!(super::pct(50, Some(100)), 50);
        assert_eq!(super::pct(0, None), 0);
        assert_eq!(super::pct(200, Some(100)), 100);
        assert_eq!(super::pct(1, Some(3)), 33);
    }

    /// M7.5: `file://` baixa, retoma do meio e falha em português.
    #[test]
    fn baixar_file_resume_e_erro() {
        let base = base_temp("ustudio-t4-baixar");
        let fonte = base.join("fonte.bin");
        let conteudo = vec![7u8; 200_000];
        std::fs::write(&fonte, &conteudo).expect("fonte");
        let url = format!("file://{}", fonte.display());
        let destino = base.join("baixada.bin");
        let mut visitas: Vec<(u8, u64)> = Vec::new();
        let bytes =
            super::baixar_em(&url, &destino, &mut |p, b| visitas.push((p, b))).expect("baixa");
        assert_eq!(bytes, conteudo.len() as u64);
        assert_eq!(std::fs::read(&destino).expect("lê"), conteudo);
        // Retoma do meio: corta e baixa de novo.
        let metade = conteudo.len() as u64 / 2;
        let arq = std::fs::OpenOptions::new()
            .write(true)
            .open(&destino)
            .expect("abre");
        arq.set_len(metade).expect("corta");
        drop(arq);
        let bytes = super::baixar_em(&url, &destino, &mut |_, _| {}).expect("retoma");
        assert_eq!(bytes, conteudo.len() as u64);
        assert_eq!(std::fs::read(&destino).expect("lê2"), conteudo);
        // Origem ausente: erro em português.
        let e =
            super::baixar_em("file:///nada-aqui-xyz", &destino, &mut |_, _| {}).expect_err("falha");
        assert!(e.contains("baixar"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M7.5: `http://` local informa o total e o progresso chega a 100.
    #[test]
    fn baixar_http_com_total() {
        let base = base_temp("ustudio-t4-http");
        let conteudo = vec![9u8; 100_000];
        std::fs::write(base.join("a.bin"), &conteudo).expect("serve");
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").expect("porta");
        let porta = ouvinte.local_addr().expect("addr").port();
        drop(ouvinte);
        let raiz = base.clone();
        let _fundo = std::thread::spawn(move || {
            let _ = std::process::Command::new("python3")
                .args([
                    "-m",
                    "http.server",
                    &porta.to_string(),
                    "--directory",
                    raiz.to_str().expect("texto"),
                ])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        });
        std::thread::sleep(std::time::Duration::from_millis(800));
        let url = format!("http://127.0.0.1:{porta}/a.bin");
        assert!(super::tamanho_remoto(&url).is_some_and(|t| t == 100_000));
        let destino = base.join("b.bin");
        let mut maximo = 0u8;
        let bytes = super::baixar_em(&url, &destino, &mut |p, _| {
            maximo = maximo.max(p);
        })
        .expect("baixa http");
        assert_eq!(bytes, 100_000);
        assert_eq!(maximo, 100, "progresso chega a 100");
        assert_eq!(std::fs::read(&destino).expect("lê"), conteudo);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M7.5: `unxz -t` aprova o íntegro e recusa o corrompido.
    #[test]
    fn verificar_xz_ok_e_ruim() {
        let base = base_temp("ustudio-t4-xz");
        std::fs::write(base.join("a.txt"), b"0123456789".repeat(100)).expect("txt");
        let saida = std::process::Command::new("xz")
            .args(["-c", "a.txt"])
            .current_dir(&base)
            .output()
            .expect("xz");
        assert!(saida.status.success(), "xz existe");
        std::fs::write(base.join("ok.xz"), &saida.stdout).expect("ok");
        let msg = super::verificar_xz(&base.join("ok.xz")).expect("íntegro");
        assert!(msg.contains("verificado"), "{msg}");
        std::fs::write(base.join("ruim.xz"), "não é xz".as_bytes()).expect("ruim");
        super::verificar_xz(&base.join("ruim.xz")).expect_err("corrompido");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M8.3: pct da fase 2 vai de 90 a 100 e satura sem total.
    #[test]
    fn pct_fase2_vai_90_a_100() {
        assert_eq!(super::pct_fase2(0, 100), 90);
        assert_eq!(super::pct_fase2(50, 100), 95);
        assert_eq!(super::pct_fase2(100, 100), 100);
        assert_eq!(super::pct_fase2(200, 100), 100);
        assert_eq!(super::pct_fase2(0, 0), 90);
    }

    /// M8.3: monta um `.xz` real para os testes de descompressão.
    fn xz_teste(base: &Path, nome: &str, cru: &[u8]) -> PathBuf {
        std::fs::write(base.join("cru.bin"), cru).expect("cru");
        let saida = std::process::Command::new("xz")
            .args(["-c", "cru.bin"])
            .current_dir(base)
            .output()
            .expect("xz");
        assert!(saida.status.success(), "xz existe");
        let xz = base.join(nome);
        std::fs::write(&xz, &saida.stdout).expect("xz ok");
        xz
    }

    /// M8.3: descomprime ok (90→100 monotônico, parcial some, vira pronta).
    #[test]
    fn descomprimir_ok_com_progresso() {
        let base = base_temp("ustudio-t4-raw-ok");
        let cru = b"0123456789abcdef".repeat(20_000);
        let xz = xz_teste(&base, "ok.raw.xz", &cru);
        let imgs = base.join("imgs");
        let alvo = imgs.join("noble").join("base.raw");
        let mut pcts: Vec<u8> = Vec::new();
        let msg = super::descomprimir_xz_em("unxz", &xz, &alvo, &mut |p| pcts.push(p))
            .expect("descomprime");
        assert!(msg.contains("pronta"), "{msg}");
        assert_eq!(std::fs::read(&alvo).expect("lê"), cru);
        assert!(!alvo.with_extension("raw.tmp").exists(), "sem parcial");
        assert!(!pcts.is_empty() && pcts[0] == 90, "{pcts:?}");
        assert_eq!(*pcts.last().unwrap(), 100, "{pcts:?}");
        assert!(
            pcts.windows(2).all(|w| w[0] <= w[1]),
            "monotônico: {pcts:?}"
        );
        assert!(super::imagem_pronta(&imgs, "noble"), "liga acha");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M8.3: `.xz` cortado (interrupção) vira erro PT sem parcial nem final.
    #[test]
    fn descomprimir_cortado_limpa() {
        let base = base_temp("ustudio-t4-raw-corta");
        let cru = b"0123456789abcdef".repeat(20_000);
        let xz = xz_teste(&base, "corta.raw.xz", &cru);
        let tamanho = std::fs::metadata(&xz).expect("meta").len();
        let arq = std::fs::OpenOptions::new()
            .write(true)
            .open(&xz)
            .expect("abre");
        arq.set_len(tamanho * 6 / 10).expect("corta");
        drop(arq);
        let alvo = base.join("base.raw");
        let mut pcts: Vec<u8> = Vec::new();
        let e = super::descomprimir_xz_em("unxz", &xz, &alvo, &mut |p| pcts.push(p))
            .expect_err("cortado");
        assert!(e.contains("descomprimir"), "{e}");
        assert_eq!(pcts.first(), Some(&90), "{pcts:?}");
        assert!(!alvo.with_extension("raw.tmp").exists(), "parcial some");
        assert!(!alvo.exists(), "sem final pela metade");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M8.3: sem descompactador, erro PT sem criar nada.
    #[test]
    fn descomprimir_sem_ferramenta() {
        let base = base_temp("ustudio-t4-raw-sem");
        let alvo = base.join("base.raw");
        let e = super::descomprimir_xz_em(
            "/bin/inexistente-xyz",
            &base.join("q.xz"),
            &alvo,
            &mut |_| {},
        )
        .expect_err("sem bin");
        assert!(e.contains("descomprimir"), "{e}");
        assert!(!alvo.exists(), "nada criado");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M7.5: o fundo grava o estado; erro de rede aparece em português.
    #[test]
    fn descarga_thread_atualiza_estado() {
        let base = base_temp("ustudio-t4-fundo");
        let imgs = base.join("imgs");
        std::fs::write(base.join("f.txt"), b"0123456789".repeat(5000)).expect("txt");
        let saida = std::process::Command::new("xz")
            .args(["-c", "f.txt"])
            .current_dir(&base)
            .output()
            .expect("xz");
        assert!(saida.status.success(), "xz existe");
        let fonte = base.join("fonte.raw.xz");
        std::fs::write(&fonte, &saida.stdout).expect("fonte");
        let url = format!("file://{}", fonte.display());
        let id = super::baixar_iniciar_em(&imgs, "noble", &url).expect("inicia");
        assert_eq!(id, "noble");
        let mut estado = String::new();
        for _ in 0..100 {
            estado = super::estado_descarga(&imgs, "noble");
            if estado.starts_with("ok|") || estado.starts_with("erro:") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(estado.starts_with("ok|"), "estado: {estado}");
        assert!(imgs.join("noble").join("fonte.raw.xz").is_file());
        // M8.3: o fim do download descomprime sozinho para `base.raw`.
        let cru = b"0123456789".repeat(5000);
        assert_eq!(
            std::fs::read(imgs.join("noble").join("base.raw")).expect("raw"),
            cru
        );
        assert!(super::imagem_pronta(&imgs, "noble"), "liga acha");
        // Rede morta: erro em português, e chamar de novo tenta de novo.
        let id =
            super::baixar_iniciar_em(&imgs, "focal", "http://127.0.0.1:1/nada").expect("inicia2");
        assert_eq!(id, "focal");
        let mut estado = String::new();
        for _ in 0..150 {
            estado = super::estado_descarga(&imgs, "focal");
            if estado.starts_with("erro:") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(estado.contains("baixar"), "estado: {estado}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T4: instala a imagem local e o overlay sai do `qemu-img` falso no PATH.
    #[test]
    fn instalar_imagem_e_overlay() {
        // Troca o PATH do processo: em série com quem roda programas.
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp("ustudio-t4-imagem");
        let falsa = base.join("base-falsa.raw");
        std::fs::write(&falsa, b"raw falsa").expect("falsa");
        let padrao = dir_imagens(&base, "");
        let destino = instalar_imagem_em(&padrao, "noble", &falsa).expect("instala");
        assert!(destino.ends_with("images/noble/base.raw"));
        assert!(imagem_pronta(&padrao, "noble"));
        assert!(!imagem_pronta(&padrao, "focal"));
        instalar_imagem_em(&padrao, "jammy", &falsa).expect_err("canal");
        instalar_imagem_em(&padrao, "noble", &base.join("sem-arquivo.raw")).expect_err("ausente");

        // `qemu-img` falso: só materializa o overlay.
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        crate::teste_util::executavel(&bin.join("qemu-img"), "#!/bin/sh\ntouch \"$8\"\n");
        let caminho = std::env::var_os("PATH").unwrap_or_default();
        let novo = format!("{}:{}", bin.display(), Path::new(&caminho).display());
        std::env::set_var("PATH", &novo);
        let disp = disp_novo(&base, "fp5");
        let overlay = garantir_overlay(&base, &disp, &dir_imagens(&base, "")).expect("overlay");
        assert!(overlay.is_file());
        assert_eq!(
            garantir_overlay(&base, &disp, &dir_imagens(&base, "")).expect("de novo"),
            overlay
        );
        std::env::set_var("PATH", &caminho);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T4: sem imagem no canal, o overlay manda usar o "Baixar imagem".
    #[test]
    fn overlay_sem_imagem_explica() {
        let base = base_temp("ustudio-t4-sem-imagem");
        let disp = disp_novo(&base, "fp5");
        let erro = garantir_overlay(&base, &disp, &dir_imagens(&base, "")).expect_err("sem base");
        assert!(erro.contains("Baixar imagem"), "{erro}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T4: linha do QEMU segue a spec, com e sem resolução confirmada.
    #[test]
    fn args_qemu_golden() {
        let base = base_temp("ustudio-t4-args");
        let disp = disp_novo(&base, "fp5");
        let overlay = PathBuf::from("/b/fp5/disk.qcow2");
        let sock = PathBuf::from("/run/u/ustudio-fp5.qmp");
        let args = args_qemu(&disp, &overlay, &sock, "virgl");
        let linha = args.join(" ");
        assert!(linha.contains("-name ustudio-fp5"), "{linha}");
        assert!(
            linha.contains("-machine q35 -accel kvm -cpu host -smp 4 -m 3072"),
            "{linha}"
        );
        assert!(
            linha.contains("virtio-vga-gl,xres=1224,yres=2700"),
            "{linha}"
        );
        assert!(linha.contains("-vnc 127.0.0.1:1"), "{linha}");
        assert!(linha.contains("hostfwd=tcp:127.0.0.1:22201-:22"), "{linha}");
        assert!(
            linha.contains("unix:/run/u/ustudio-fp5.qmp,server=on,wait=off"),
            "{linha}"
        );
        // O Quintus segue sem resolução confirmada (a página não informa).
        let sem_tela = criar_em(&base, "quintus", "algiz", "focal", 3072, 4).expect("algiz");
        let linha2 = args_qemu(&sem_tela, &overlay, &sock, "virgl").join(" ");
        assert!(
            linha2.contains("-device virtio-vga-gl -display"),
            "{linha2}"
        );
        assert!(!linha2.contains("xres="), "{linha2}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M5.3: `software` troca o VGA (llvmpipe) mantendo o resto da linha.
    #[test]
    fn args_qemu_gpu_software() {
        let base = base_temp("ustudio-m53-gpu");
        let disp = disp_novo(&base, "fp5");
        let overlay = PathBuf::from("/b/fp5/disk.qcow2");
        let sock = PathBuf::from("/run/u/ustudio-fp5.qmp");
        let linha = args_qemu(&disp, &overlay, &sock, "software").join(" ");
        assert!(linha.contains("virtio-vga,xres=1224,yres=2700"), "{linha}");
        assert!(!linha.contains("virtio-vga-gl"), "{linha}");
        assert!(linha.contains("-display egl-headless"), "{linha}");
        assert!(
            linha.contains("-machine q35 -accel kvm -cpu host -smp 4 -m 3072"),
            "{linha}"
        );
        ligar_em(&base, "fp5", "metal", &dir_imagens(&base, "")).expect_err("gpu desconhecida");
        ligar_em(&base, "fantasma", "virgl", &dir_imagens(&base, ""))
            .expect_err("fora do registro");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M6.2: recusa da GPU no ligar travada byte a byte.
    #[test]
    fn ligar_gpu_travada() {
        let base = base_temp("ustudio-m62-gpu");
        disp_novo(&base, "fp5");
        assert_eq!(
            ligar_em(&base, "fp5", "metal", &base.join("images")).expect_err("desconhecida"),
            "GPU desconhecida (virgl|software): metal"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M6.3: montagem única das opções (red antes de existir).
    #[test]
    fn opcoes_vm_monta_tudo() {
        let base = base_temp("ustudio-m63-opcoes");
        let cfg = crate::configuracao::Configuracao::default();
        let op = opcoes_vm(&base, &cfg, "", "").expect("padrões");
        assert_eq!((op.ram_mb, op.cpus), (3072, 4));
        assert_eq!(op.gpu, "virgl");
        assert_eq!(op.dir, base.join("images"));
        let op = opcoes_vm(&base, &cfg, "2048", "2").expect("forma");
        assert_eq!((op.ram_mb, op.cpus), (2048, 2));
        opcoes_vm(&base, &cfg, "512", "2").expect_err("ram curta");
        let mut cfg2 = crate::configuracao::Configuracao::default();
        crate::configuracao::definir(&mut cfg2, "gpu", "software").expect("gpu");
        let liga = opcoes_ligar(&base, &cfg2);
        assert_eq!(liga.gpu, "software");
        assert_eq!(liga.dir, base.join("images"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M5.3: a pasta de imagens da config vale no lookup; vazio é o registro.
    #[test]
    fn dir_imagens_honra_config() {
        let base = base_temp("ustudio-m53-pasta");
        assert_eq!(dir_imagens(&base, ""), base.join("images"));
        assert_eq!(dir_imagens(&base, "  "), base.join("images"));
        let fora = std::env::temp_dir().join("ustudio-m53-pasta-imgs");
        let _ = std::fs::remove_dir_all(&fora);
        std::fs::create_dir_all(fora.join("noble")).expect("dir");
        std::fs::write(fora.join("noble").join("base.raw"), b"raw").expect("raw");
        let fora_txt = fora.to_str().expect("utf8");
        assert_eq!(dir_imagens(&base, fora_txt), fora);
        assert_eq!(
            base_imagem("noble", &dir_imagens(&base, fora_txt)).expect("acha"),
            fora.join("noble").join("base.raw")
        );
        assert!(base_imagem("noble", &dir_imagens(&base, "")).is_none());
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&fora);
    }

    /// Servidor QMP falso: saudação, capacidades, e as respostas na ordem.
    /// Teto de comandos por conexão no servidor falso (todos os clientes
    /// mandam 2: `capabilities` + comando; folga para o futuro sem loop cego).
    const MAX_COMANDOS: usize = 4;

    /// Servidor QMP falso único (M6.4): até `conexoes` conexões; cada comando
    /// não-vazio passa por `rotear`, que devolve os bytes da resposta. O
    /// screendump e a coleta de eventos vivem no `rotear` de cada teste.
    fn servidor_qmp_unico(
        sock: PathBuf,
        conexoes: usize,
        rotear: impl Fn(&str) -> Vec<u8> + Send + 'static,
    ) -> std::thread::JoinHandle<()> {
        let _ = std::fs::remove_file(&sock);
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write};
            let ouvido = UnixListener::bind(&sock).expect("bind falso");
            for _ in 0..conexoes {
                let Ok((mut tubo, _)) = ouvido.accept() else {
                    break;
                };
                let mut leitor = BufReader::new(tubo.try_clone().expect("clone"));
                tubo.write_all(br#"{"QMP": {"version": {"qemu": {"micro": 0}}}}"#)
                    .expect("saudar");
                tubo.write_all(b"\n").expect("nl");
                for _ in 0..MAX_COMANDOS {
                    let mut linha = String::new();
                    match leitor.read_line(&mut linha) {
                        Ok(0) => break,
                        Ok(_) => {}
                        Err(_) => break,
                    }
                    if linha.trim().is_empty() {
                        break;
                    }
                    let resposta = rotear(linha.trim());
                    tubo.write_all(&resposta).expect("responder");
                    tubo.write_all(b"\n").expect("nl");
                }
            }
        })
    }

    /// T4: o QMP mínimo fala com servidor de verdade (falso) e recusa erro.
    #[test]
    fn qmp_fala_e_recusa() {
        let sock = std::env::temp_dir().join(format!("ustudio-t4-qmp-{}.sock", std::process::id()));
        // Red (M6.4): um servidor falso para os dois testes (some o duplo).
        let junta = servidor_qmp_unico(sock.clone(), 2, |pedido| {
            if pedido.contains("savevm") {
                br#"{"error": {}}"#.to_vec()
            } else if pedido.contains("query-status") {
                br#"{"return": {"status": "running"}}"#.to_vec()
            } else {
                br#"{"return": {}}"#.to_vec()
            }
        });
        let r = qmp_comando(&sock, r#"{"execute": "query-status"}"#).expect("fala");
        assert!(r.contains("running"), "{r}");
        // Segunda conexão: capabilities + comando com erro.
        let erro = qmp_comando(&sock, r#"{"execute": "savevm"}"#).expect_err("recusa");
        assert!(erro.contains("recusou"), "{erro}");
        junta.join().expect("servidor");
        let _ = std::fs::remove_file(&sock);
    }

    /// Processo falso: `argv[0]` com a marca (o `/proc` o entrega).
    fn proc_falso(marca: &str) -> std::process::Child {
        std::process::Command::new("bash")
            .args(["-c", &format!("exec -a {marca} sleep 120")])
            .spawn()
            .expect("sleep falso")
    }

    /// T4: sondagem real — overlay+processo+QMP viram `Pronto`; sem socket, `Ligando`.
    #[test]
    fn estado_sonda_processo_e_qmp() {
        let base = base_temp("ustudio-t4-sonda");
        let _disp = disp_novo(&base, "sonda");
        assert_eq!(
            estado_em(&base, "sonda").expect("estado").0,
            Estado::SemImagem
        );
        std::fs::write(pasta_disp(&base, "sonda").join("disk.qcow2"), b"falso").expect("overlay");
        assert_eq!(estado_em(&base, "sonda").expect("estado").0, Estado::Criado);
        estado_em(&base, "fantasma").expect_err("fora do registro");

        let marca = "ustudio-sonda";
        let mut falso = proc_falso(marca);
        // Sem socket: processo vivo, QMP mudo = Ligando.
        assert_eq!(
            estado_em(&base, "sonda").expect("estado").0,
            Estado::Ligando
        );
        // Com QMP `running`: Pronto.
        let sock = sock_qmp("sonda");
        let junta = servidor_qmp_unico(sock.clone(), 1, |pedido| {
            if pedido.contains("query-status") {
                br#"{"return": {"status": "running", "singlestep": false}}"#.to_vec()
            } else {
                br#"{"return": {}}"#.to_vec()
            }
        });
        assert_eq!(estado_em(&base, "sonda").expect("estado").0, Estado::Pronto);
        junta.join().expect("servidor");
        let _ = falso.kill();
        let _ = falso.wait();
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_file(sock_qmp("sonda"));
    }

    /// T4: fábrica apaga só o overlay; com processo vivo, recusa.
    #[test]
    fn fabrica_apaga_overlay() {
        let base = base_temp("ustudio-t4-fabrica");
        let disp = disp_novo(&base, "faca");
        let _ = disp;
        std::fs::write(pasta_disp(&base, "faca").join("disk.qcow2"), b"falso").expect("overlay");
        let mut falso = proc_falso("ustudio-faca");
        fabrica_em(&base, "faca").expect_err("ligado recusa");
        let _ = falso.kill();
        let _ = falso.wait();
        // Sem o processo, o pid some do /proc: limpar o resto e restaurar.
        std::thread::sleep(std::time::Duration::from_millis(100));
        fabrica_em(&base, "faca").expect("restaura");
        assert!(!pasta_disp(&base, "faca").join("disk.qcow2").exists());
        apagar_em(&base, "faca").expect("apaga parado");
        assert!(listar_em(&base).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T4: ligar recusa fora do registro, sem imagem e sem QEMU (rápido).
    #[test]
    fn ligar_recusas_rapidas() {
        // Trava o ambiente global (M6.4: `USTUDIO_QEMU` é processo todo).
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp("ustudio-t4-ligar");
        ligar_em(&base, "fantasma", "virgl", &dir_imagens(&base, ""))
            .expect_err("fora do registro");
        let _ = disp_novo(&base, "novo");
        let erro =
            ligar_em(&base, "novo", "virgl", &dir_imagens(&base, "")).expect_err("sem imagem");
        assert!(erro.contains("Baixar imagem"), "{erro}");
        // `false --version` sai 1: sem QEMU, sem esperar 30 s.
        std::env::set_var("USTUDIO_QEMU", "/bin/false");
        std::fs::write(pasta_disp(&base, "novo").join("disk.qcow2"), b"falso").expect("overlay");
        let erro = ligar_em(&base, "novo", "virgl", &dir_imagens(&base, "")).expect_err("sem qemu");
        assert!(erro.contains("qemu-system"), "{erro}");
        std::env::remove_var("USTUDIO_QEMU");
        // Foto e voltar com o dispositivo parado recusam explicando.
        foto_em(&base, "novo", "antes").expect_err("parado");
        voltar_em(&base, "novo", "antes").expect_err("parado");
        foto_em(&base, "novo", "tem espaço").expect_err("rótulo");
        parar_em(&base, "novo").expect_err("já parado");
        parar_em(&base, "fantasma").expect_err("fora do registro");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T5: toque vira px da resolução confirmada; sem ela, recusa sem chutar.
    #[test]
    fn toque_json_golden() {
        let pressionado = toque_json("fp5", 0.5, 0.25, true, false).expect("fp5");
        assert!(
            pressionado.contains(r#""axis": "x", "value": 612"#),
            "{pressionado}"
        );
        assert!(
            pressionado.contains(r#""axis": "y", "value": 675"#),
            "{pressionado}"
        );
        assert!(
            pressionado.contains(r#""down": true, "button": "left""#),
            "{pressionado}"
        );
        let solto = toque_json("fp5", 2.0, -1.0, false, false).expect("limites");
        assert!(solto.contains(r#""value": 1224"#), "{solto}");
        assert!(solto.contains(r#""value": 0"#), "{solto}");
        assert!(solto.contains(r#""down": false"#), "{solto}");
        toque_json("algiz", 0.5, 0.5, true, false).expect_err("sem resolução");
        toque_json("nokia", 0.5, 0.5, true, false).expect_err("desconhecido");
    }

    /// M5.1: na vista girada, o 0..1 corre sobre o quadro exibido (2700×1224
    /// no fp5): x exibido vira y do convidado, e vice-versa.
    #[test]
    fn toque_json_paisagem_golden() {
        let girado = toque_json("fp5", 0.5, 0.25, true, true).expect("paisagem");
        assert!(girado.contains(r#""axis": "x", "value": 306"#), "{girado}");
        assert!(girado.contains(r#""axis": "y", "value": 1350"#), "{girado}");
        assert!(
            girado.contains(r#""down": true, "button": "left""#),
            "{girado}"
        );
        let canto = toque_json("fp5", 2.0, 0.5, false, true).expect("limites");
        assert!(canto.contains(r#""axis": "x", "value": 612"#), "{canto}");
        assert!(canto.contains(r#""axis": "y", "value": 0"#), "{canto}");
        // O centro não se move ao girar.
        let centro_retrato = toque_json("fp5", 0.5, 0.5, true, false).expect("centro");
        let centro_girado = toque_json("fp5", 0.5, 0.5, true, true).expect("centro");
        assert!(
            centro_girado.contains(r#""axis": "x", "value": 612"#),
            "{centro_girado}"
        );
        assert!(
            centro_girado.contains(r#""axis": "y", "value": 1350"#),
            "{centro_girado}"
        );
        assert!(
            centro_retrato.contains(r#""axis": "y", "value": 1350"#),
            "{centro_retrato}"
        );
        toque_json("algiz", 0.5, 0.5, true, true).expect_err("sem resolução girada");
    }

    /// M5.2: deslize vira uma rajada só (`down`, interpolados, `up`); sem
    /// resolução, recusa sem chutar.
    #[test]
    fn deslize_json_golden() {
        let ida = deslize_json("fp5", 0.1, 0.1, 0.5, 0.9, false).expect("fp5");
        assert_eq!(ida.matches("input-send-event").count(), 1, "{ida}");
        assert!(ida.contains(r#""axis": "x", "value": 122"#), "{ida}");
        assert!(ida.contains(r#""axis": "y", "value": 270"#), "{ida}");
        assert!(ida.contains(r#""axis": "y", "value": 2430"#), "{ida}");
        assert!(ida.contains(r#""down": true"#), "{ida}");
        assert!(ida.contains(r#""down": false"#), "{ida}");
        // Interpola de verdade (t=3/5), não só os extremos.
        assert!(ida.contains(r#""axis": "x", "value": 416"#), "{ida}");
        assert!(ida.contains(r#""axis": "y", "value": 1566"#), "{ida}");
        // Na vista girada, o 0..1 corre sobre o quadro exibido.
        let girado = deslize_json("fp5", 0.1, 0.1, 0.5, 0.9, true).expect("paisagem");
        assert!(girado.contains(r#""axis": "x", "value": 122"#), "{girado}");
        assert!(girado.contains(r#""axis": "y", "value": 2430"#), "{girado}");
        assert!(girado.contains(r#""axis": "x", "value": 1102"#), "{girado}");
        assert!(girado.contains(r#""axis": "y", "value": 1350"#), "{girado}");
        deslize_json("algiz", 0.1, 0.1, 0.5, 0.9, false).expect_err("sem resolução");
        deslize_json("algiz", 0.1, 0.1, 0.5, 0.9, true).expect_err("sem resolução girada");
    }

    /// M6.6: deslize grampa fora-da-faixa (F1; o toque já travava os limites).
    #[test]
    fn deslize_json_grampos() {
        let fora = deslize_json("fp5", -0.5, 0.5, 1.5, 0.5, false).expect("grampos");
        assert_eq!(fora.matches("input-send-event").count(), 1, "{fora}");
        assert!(fora.contains(r#""axis": "x", "value": 0"#), "{fora}");
        assert!(fora.contains(r#""axis": "x", "value": 1224"#), "{fora}");
        assert!(fora.contains(r#""axis": "y", "value": 1350"#), "{fora}");
        let fora_girado = deslize_json("fp5", -1.0, 0.5, 2.0, 0.5, true).expect("grampos");
        assert!(
            fora_girado.contains(r#""axis": "y", "value": 2700"#),
            "{fora_girado}"
        );
        assert!(
            fora_girado.contains(r#""axis": "y", "value": 0"#),
            "{fora_girado}"
        );
        assert!(
            fora_girado.contains(r#""axis": "x", "value": 612"#),
            "{fora_girado}"
        );
    }

    /// M6.6: pinça horizontal — centro (612,1350), vetor 0.3 vira 367.2 px
    /// para cada lado: começa junta, termina em 245/979 (F3+F4; o formato
    /// `mtt` de dois slots segue o esquema do QEMU 11).
    #[test]
    fn pinca_json_vetor() {
        let abre = pinca_json("fp5", 0.5, 0.5, 0.3, 0.0, false).expect("fp5");
        assert_eq!(abre.matches("input-send-event").count(), 1, "{abre}");
        assert_eq!(abre.matches(r#""type": "begin""#).count(), 2, "{abre}");
        assert!(abre.contains(r#""tracking-id": 1"#), "{abre}");
        assert!(abre.contains(r#""tracking-id": 2"#), "{abre}");
        // Começa junta no centro (dedos em 612/1350 nos dois slots).
        assert!(abre.contains(
            r#"{"type": "mtt", "data": {"type": "begin", "slot": 0, "tracking-id": 1, "axis": "x", "value": 612}}"#
        ), "{abre}");
        assert!(abre.contains(
            r#"{"type": "mtt", "data": {"type": "begin", "slot": 1, "tracking-id": 2, "axis": "x", "value": 612}}"#
        ), "{abre}");
        // Termina na abertura total (245/979, y parado em 1350).
        assert!(abre.contains(r#""axis": "x", "value": 245"#), "{abre}");
        assert!(abre.contains(r#""axis": "x", "value": 979"#), "{abre}");
        assert!(abre.contains(r#""axis": "y", "value": 1350"#), "{abre}");
        assert!(abre.contains(r#""type": "end""#), "{abre}");
        pinca_json("algiz", 0.5, 0.5, 0.3, 0.0, false).expect_err("sem resolução");
    }

    /// M6.6: pinça diagonal usa a distância euclidiana (F3): vetor (0.24,
    /// 0.1) vira (293.76, 270.0) px, norma ≈ 399 — termina em (318, 1080) e
    /// (906, 1620), cada dedo a 399 px do centro.
    #[test]
    fn pinca_json_diagonal_euclidiana() {
        let abre = pinca_json("fp5", 0.5, 0.5, 0.24, 0.1, false).expect("diagonal");
        assert_eq!(abre.matches("input-send-event").count(), 1, "{abre}");
        assert!(abre.contains(r#""axis": "x", "value": 318"#), "{abre}");
        assert!(abre.contains(r#""axis": "y", "value": 1080"#), "{abre}");
        assert!(abre.contains(r#""axis": "x", "value": 906"#), "{abre}");
        assert!(abre.contains(r#""axis": "y", "value": 1620"#), "{abre}");
        // Começa junta no centro, como na horizontal (F4).
        assert!(abre.contains(
            r#"{"type": "mtt", "data": {"type": "begin", "slot": 0, "tracking-id": 1, "axis": "x", "value": 612}}"#
        ), "{abre}");
    }

    /// M6.6: em paisagem o vetor gira sem transladar (F3): arrasto +x na
    /// vista (0.2) abre na vertical do convidado — 810/1890 herdados do
    /// golden antigo, eixo trocado de propósito, x parado em 612.
    #[test]
    fn pinca_json_paisagem_gira_vetor() {
        let girada = pinca_json("fp5", 0.5, 0.5, 0.2, 0.0, true).expect("paisagem");
        assert!(girada.contains(r#""axis": "x", "value": 612"#), "{girada}");
        assert!(girada.contains(r#""axis": "y", "value": 1890"#), "{girada}");
        assert!(girada.contains(r#""axis": "y", "value": 810"#), "{girada}");
    }

    /// M6.6: pinça grampa nas bordas (F1): vetor 2.0 larga os dedos em 0/1224.
    #[test]
    fn pinca_json_grampos() {
        let fora = pinca_json("fp5", 0.5, 0.5, 2.0, 0.0, false).expect("grampos");
        assert!(fora.contains(r#""axis": "x", "value": 0"#), "{fora}");
        assert!(fora.contains(r#""axis": "x", "value": 1224"#), "{fora}");
        pinca_json("algiz", 0.5, 0.5, 2.0, 0.0, true).expect_err("sem resolução girada");
    }

    /// M6.6: vetor nulo não abre nem quebra (F4 explícito): os 22 eventos
    /// ficam no centro — se o raio inicial voltar, este golden quebra.
    #[test]
    fn pinca_json_vetor_nulo() {
        let junta = pinca_json("fp5", 0.5, 0.5, 0.0, 0.0, false).expect("nulo");
        assert_eq!(
            junta.matches(r#""axis": "x", "value": 612"#).count(),
            12,
            "{junta}"
        );
        assert_eq!(
            junta.matches(r#""axis": "y", "value": 1350"#).count(),
            10,
            "{junta}"
        );
    }

    /// M6.6: paisagem + vetor estourado grampa nos dois eixos (F1×F3):
    /// dedos em (612, 0)/(612, 2700).
    #[test]
    fn pinca_json_paisagem_grampos() {
        let fora = pinca_json("fp5", 0.5, 0.5, 2.0, 0.0, true).expect("grampos");
        assert!(fora.contains(r#""axis": "x", "value": 612"#), "{fora}");
        assert!(fora.contains(r#""axis": "y", "value": 0"#), "{fora}");
        assert!(fora.contains(r#""axis": "y", "value": 2700"#), "{fora}");
    }

    /// M6.6: 0..1 da vista vira px numa função só (red antes de existir).
    #[test]
    fn ponto_para_unico() {
        assert_eq!(
            ponto_para("fp5", 0.5, 0.25, false).expect("retrato"),
            (612, 675)
        );
        assert_eq!(
            ponto_para("fp5", 0.5, 0.25, true).expect("paisagem"),
            (306, 1350)
        );
        assert_eq!(
            ponto_para("fp5", 2.0, -1.0, false).expect("grampos"),
            (1224, 0)
        );
        ponto_para("nokia", 0.5, 0.5, false).expect_err("desconhecido");
    }

    /// M5.1: girar um PPM P6 90° no sentido horário, byte a byte.
    #[test]
    fn girar_ppm_golden() {
        fn ppm(larg: u32, alt: u32, px: &[u8]) -> Vec<u8> {
            let mut v = format!("P6\n{larg} {alt}\n255\n").into_bytes();
            v.extend_from_slice(px);
            v
        }
        // 2×3 vira 3×2: o canto de cima-esquerdo vai para cima-direita.
        let antes = ppm(
            2,
            3,
            &[
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
            ],
        );
        let depois = girar_ppm(&antes).expect("gira");
        assert_eq!(
            depois,
            ppm(
                3,
                2,
                &[13, 14, 15, 7, 8, 9, 1, 2, 3, 16, 17, 18, 10, 11, 12, 4, 5, 6]
            )
        );
        girar_ppm(b"P6 falso").expect_err("não é ppm");
        girar_ppm(b"P5\n2 3\n255\n").expect_err("magia errada");
        girar_ppm(&ppm(2, 3, &[1, 2, 3])).expect_err("curto");
        let mut sobrando = ppm(
            2,
            3,
            &[
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
            ],
        );
        sobrando.push(0);
        girar_ppm(&sobrando).expect_err("sobrando");
    }

    /// M5.1: a orientação alterna, persiste e volta; registro antigo sem o
    /// campo continua retrato.
    #[test]
    fn girar_alterna_e_persiste() {
        let base = base_temp("ustudio-m51-giro");
        let _disp = disp_novo(&base, "giro");
        assert!(!orientacao_em(&base, "giro").expect("retrato inicial"));
        assert!(girar_em(&base, "giro").expect("vira paisagem"));
        assert!(orientacao_em(&base, "giro").expect("lê paisagem"));
        assert!(!girar_em(&base, "giro").expect("volta retrato"));
        assert!(!orientacao_em(&base, "giro").expect("lê retrato"));
        // Registro antigo, sem o campo `paisagem`: retrato, e gira normal.
        let antigo = "{\n    \"nome\": \"giro\",\n    \"perfil\": \"fp5\",\n    \"canal\": \"noble\",\n    \"ram_mb\": 3072,\n    \"cpus\": 4,\n    \"vnc\": 1,\n    \"ssh\": 22201\n}\n";
        std::fs::write(pasta_disp(&base, "giro").join("dispositivo.json"), antigo).expect("antigo");
        assert!(!orientacao_em(&base, "giro").expect("antigo é retrato"));
        assert!(girar_em(&base, "giro").expect("antigo gira"));
        girar_em(&base, "fantasma").expect_err("fora do registro");
        orientacao_em(&base, "fantasma").expect_err("fora do registro");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T5: tecla vira `qcode`; código estranho recusa.
    #[test]
    fn tecla_json_golden() {
        let volume = tecla_json("volume_up", true).expect("volume");
        assert!(volume.contains(r#""down": true"#), "{volume}");
        assert!(
            volume.contains(r#""type": "qcode", "data": "volume_up""#),
            "{volume}"
        );
        let solta = tecla_json("power", false).expect("power");
        assert!(solta.contains(r#""down": false"#), "{solta}");
        tecla_json("Volume Up", true).expect_err("maiúsculas e espaço");
        tecla_json("", true).expect_err("vazia");
    }

    /// Servidor QMP que materializa o `screendump` (extrai o `filename`).
    fn servidor_tela(sock: PathBuf) -> std::thread::JoinHandle<Vec<String>> {
        servidor_tela_com(sock, b"P6 falso".to_vec())
    }

    /// Como o `servidor_tela`, mas a tela sai com os bytes dados.
    fn servidor_tela_com(sock: PathBuf, tela: Vec<u8>) -> std::thread::JoinHandle<Vec<String>> {
        let _ = std::fs::remove_file(&sock);
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write};
            let ouvido = UnixListener::bind(&sock).expect("bind tela");
            let mut comandos = Vec::new();
            for _ in 0..2 {
                let (mut tubo, _) = ouvido.accept().expect("accept tela");
                let mut leitor = BufReader::new(tubo.try_clone().expect("clone"));
                tubo.write_all(br#"{"QMP": {"version": {"qemu": {"micro": 0}}}}"#)
                    .expect("saudar");
                tubo.write_all(b"\n").expect("nl");
                for _ in 0..2 {
                    let mut linha = String::new();
                    leitor.read_line(&mut linha).expect("ler");
                    if linha.trim().is_empty() {
                        break;
                    }
                    comandos.push(linha.trim().to_string());
                    if let Some(inicio) = comandos.last().and_then(|c| c.find("\"filename\": \"")) {
                        let resto = &comandos.last().unwrap()[inicio + 13..];
                        if let Some(fim) = resto.find('"') {
                            std::fs::write(&resto[..fim], &tela).expect("tela");
                        }
                    }
                    tubo.write_all(br#"{"return": {}}"#).expect("responder");
                    tubo.write_all(b"\n").expect("nl");
                }
            }
            comandos
        })
    }

    /// T5: retrato e entrada falam com a VM (falsa) de ponta a ponta.
    #[test]
    fn retrato_e_entrada_ponta_a_ponta() {
        let base = base_temp("ustudio-t5-tela");
        let _disp = disp_novo(&base, "tela");
        retrato_em(&base, "tela").expect_err("parado recusa");
        entrada_em(&base, "tela", "{}").expect_err("parado recusa");
        retrato_em(&base, "fantasma").expect_err("fora do registro");

        let marca = "ustudio-tela";
        let mut falso = proc_falso(marca);
        std::thread::sleep(std::time::Duration::from_millis(100));
        let sock = sock_qmp("tela");
        let junta = servidor_tela(sock.clone());
        let destino = retrato_em(&base, "tela").expect("retrato");
        assert!(destino.ends_with("devices/tela/tela.ppm"));
        assert!(destino.is_file());
        let evento = toque_json("fp5", 0.1, 0.1, true, false).expect("toque");
        entrada_em(&base, "tela", &evento).expect("toque passa");
        drop(junta);
        let _ = falso.kill();
        let _ = falso.wait();
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_file(sock_qmp("tela"));
    }

    /// Espera o arquivo aparecer (poll de 50 ms até o prazo, sem sleep cego).
    fn esperar_arquivo(caminho: &Path, prazo: std::time::Duration) -> bool {
        let voltas = prazo.as_millis() / 50 + 1;
        for _ in 0..voltas {
            if caminho.exists() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        caminho.exists()
    }

    /// Guarda da cadeia (M6.4): mata o falso pelo pid, remove o socket,
    /// restaura o ambiente e apaga a casa — inclusive em pânico (o `drop`
    /// nunca panica: tudo com `let _ =`).
    struct GuardaCadeia {
        base: PathBuf,
        nome: String,
        casa: PathBuf,
        sock: PathBuf,
        home_antigo: Option<std::ffi::OsString>,
        qemu_antigo: Option<std::ffi::OsString>,
    }

    impl GuardaCadeia {
        fn limpar(&self) {
            if let Ok(pid) =
                std::fs::read_to_string(pasta_disp(&self.base, &self.nome).join("qemu.pid"))
            {
                let _ = std::process::Command::new("kill")
                    .args(["-9", pid.trim()])
                    .status();
            }
            let _ = std::fs::remove_file(&self.sock);
            match &self.home_antigo {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
            match &self.qemu_antigo {
                Some(v) => std::env::set_var("USTUDIO_QEMU", v),
                None => std::env::remove_var("USTUDIO_QEMU"),
            }
            let _ = std::fs::remove_dir_all(&self.casa);
        }
    }

    impl Drop for GuardaCadeia {
        fn drop(&mut self) {
            self.limpar();
        }
    }

    /// M6.4: registro corrompido vira `Err`, nunca pânico (barreira da cadeia).
    #[test]
    fn cadeia_registro_corrompido_nao_panica() {
        let base = base_temp("ustudio-m64-corrompido");
        disp_novo(&base, "ruim");
        std::fs::write(pasta_disp(&base, "ruim").join("dispositivo.json"), b"{lixo")
            .expect("corrompe");
        assert!(criar_em(&base, "ruim", "fp5", "noble", 2048, 2)
            .is_err_and(|e| e.contains("já existe")));
        assert!(orientacao_em(&base, "ruim").is_err());
        assert!(ligar_em(&base, "ruim", "virgl", &dir_imagens(&base, "")).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M6.4: QEMU que sai cedo vira `Err` sem deixar socket nem processo
    /// (interrupção abrupta não polui a próxima execução; ~30 s pelo prazo).
    #[test]
    fn ligar_morre_cedo_e_limpo() {
        // Trava o ambiente global (M6.4: `USTUDIO_QEMU` é processo todo).
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp("ustudio-m64-cai");
        disp_novo(&base, "cai");
        std::fs::write(pasta_disp(&base, "cai").join("disk.qcow2"), b"falso").expect("overlay");
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        crate::teste_util::executavel(&bin.join("qemu-system-x86_64"), "#!/bin/bash\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nexit 3\n");
        let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
        std::env::set_var("USTUDIO_QEMU", bin.join("qemu-system-x86_64"));
        let dir = dir_imagens(&base, "");
        let erro = ligar_em(&base, "cai", "virgl", &dir).expect_err("morre cedo");
        assert!(erro.contains("saiu cedo"), "{erro}");
        assert!(!sock_qmp("cai").exists(), "sem socket vazado");
        assert!(procurar_pid("ustudio-cai").is_none(), "sem processo vazado");
        match qemu_antigo {
            Some(v) => std::env::set_var("USTUDIO_QEMU", v),
            None => std::env::remove_var("USTUDIO_QEMU"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M10.2: apagar leva o socket junto (VM caída deixava `ustudio-*.qmp`
    /// órfão no runtime; o próximo ligar até tolera, mas o lixo ficava).
    #[test]
    fn apagar_remove_socket_orfao() {
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp("ustudio-m102-apagar");
        disp_novo(&base, "some");
        std::fs::write(pasta_disp(&base, "some").join("disk.qcow2"), b"falso").expect("overlay");
        let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
        std::env::set_var("XDG_RUNTIME_DIR", &base);
        let sock = sock_qmp("some");
        std::fs::write(&sock, b"restos de queda").expect("sock orfao");
        super::apagar_em(&base, "some").expect("apaga");
        assert!(!sock.exists(), "socket removido");
        match runtime_antigo {
            Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
            None => std::env::remove_var("XDG_RUNTIME_DIR"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M10.2: ligar que falha limpa grupo + socket (o filho subido sem
    /// responder não vira órfão nem polui a próxima execução).
    #[test]
    fn ligar_falha_limpa_grupo_e_socket() {
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp("ustudio-m102-falha");
        disp_novo(&base, "falha");
        std::fs::write(pasta_disp(&base, "falha").join("disk.qcow2"), b"falso").expect("overlay");
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nfor a in \"$@\"; do\n  case \"$a\" in unix:*) p=${a#unix:}; touch \"${p%%,*}\";;\n  esac\ndone\nexit 3\n");
        let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
        std::env::set_var("XDG_RUNTIME_DIR", &base);
        let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
        std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
        let dir = dir_imagens(&base, "");
        let erro = super::ligar_em(&base, "falha", "software", &dir).expect_err("falha");
        assert!(erro.contains("saiu cedo"), "{erro}");
        assert!(!sock_qmp("falha").exists(), "sem socket vazado");
        assert!(
            procurar_pid("ustudio-falha").is_none(),
            "sem processo vazado"
        );
        match qemu_antigo {
            Some(v) => std::env::set_var("USTUDIO_QEMU", v),
            None => std::env::remove_var("USTUDIO_QEMU"),
        }
        match runtime_antigo {
            Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
            None => std::env::remove_var("XDG_RUNTIME_DIR"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M10.2: filho que aparece DEPOIS da primeira varredura (janela de
    /// corrida do `setsid -f`) morre no grupo antes do erro.
    /// Determinístico pela grade de 1 s do `ligar`: o agente A toca o
    /// socket a +1,2 s (mãos limpas, sem a marca no texto) e o agente B
    /// nasce tardio a +2,2 s — a 1ª varredura cai em ~2,0 s sem ninguém,
    /// a 2ª em ~3,0 s pega o tardio e o mata. A marca chega por arquivo
    /// e ambiente para nenhuma cmdline a carregar antes da hora.
    /// Dispositivo único por execução (lição M6.4): strays de outra rodada
    /// nunca casam o prefixo `pid_vivo`.
    #[test]
    fn ligar_falha_mata_grupo_tardio() {
        static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let disp = format!("tardio-{unico}");
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp(&format!("ustudio-m102-tardio-{unico}"));
        disp_novo(&base, &disp);
        std::fs::write(pasta_disp(&base, &disp).join("disk.qcow2"), b"falso").expect("overlay");
        let marca = format!("ustudio-{disp}");
        std::fs::write(base.join("mark"), &marca).expect("marca");
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        // Sem `exec -a` (o `dash` não tem): a marca chega por arquivo e
        // ambiente para nenhuma cmdline a carregar antes da hora. O
        // principal só planta os dois agentes e MORRE (`exit 3`, como o
        // falso do teste-irmão) — a cmdline dele carrega `-name`, então
        // ela nunca pode estar viva na 1ª varredura; aqui ela morre em
        // ~ms, a 1ª varredura só chega em ~2 s, guiada pelo toque do A.
        // A toca o socket a +1,2 s e sai; B nasce tardio a +2,2 s e vira
        // o dorminhoco com a marca — a 2ª varredura (+1 s) o encontra.
        crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nsh -c 'sleep 1.2; : > \"$SOCK_TO_TOUCH\"' &\nsh -c 'sleep 2.2; M=$(cat \"$BASE_TARDIO/mark\"); touch \"$BASE_TARDIO/nascido\"; exec sleep 300 \"$M\"' &\nexit 3\n");
        let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
        std::env::set_var("XDG_RUNTIME_DIR", &base);
        let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
        std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
        let base_antiga = std::env::var_os("BASE_TARDIO");
        std::env::set_var("BASE_TARDIO", &base);
        let toque_antigo = std::env::var_os("SOCK_TO_TOUCH");
        std::env::set_var("SOCK_TO_TOUCH", sock_qmp(&disp));
        let dir = dir_imagens(&base, "");
        // Autolimpeza na entrada: rodada anterior que falhou no meio deixa
        // o tardio vivo, e o `estado_em` derivaria `Ligando` do prefixo —
        // só a nossa marca morre aqui, nada alheio casa `ustudio-tardio-N`.
        if let Some(pid) = procurar_pid(&marca) {
            super::matar_grupo(pid);
            for _ in 0..50 {
                if procurar_pid(&marca).is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        let erro = super::ligar_em(&base, &disp, "software", &dir).expect_err("falha");
        assert!(erro.contains("saiu cedo"), "{erro}");
        assert!(!sock_qmp(&disp).exists(), "sem socket vazado");
        // O tardio nasce a +2,2 s; espera limitada em vez de ponto seco.
        for _ in 0..50 {
            if base.join("nascido").is_file() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(base.join("nascido").is_file(), "tardio nasceu");
        // Autolimpeza na saída: em qualquer atraso de relógio que desvie
        // da grade, o tardio não sobrevive para envenenar a próxima rodada.
        if let Some(pid) = procurar_pid(&marca) {
            super::matar_grupo(pid);
            for _ in 0..50 {
                if procurar_pid(&marca).is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        assert!(procurar_pid(&marca).is_none(), "grupo tardio morto");
        match qemu_antigo {
            Some(v) => std::env::set_var("USTUDIO_QEMU", v),
            None => std::env::remove_var("USTUDIO_QEMU"),
        }
        match runtime_antigo {
            Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
            None => std::env::remove_var("XDG_RUNTIME_DIR"),
        }
        match base_antiga {
            Some(v) => std::env::set_var("BASE_TARDIO", v),
            None => std::env::remove_var("BASE_TARDIO"),
        }
        match toque_antigo {
            Some(v) => std::env::set_var("SOCK_TO_TOUCH", v),
            None => std::env::remove_var("SOCK_TO_TOUCH"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M10.2: ciclo criar→ligar→parar→apagar ×3 sem restos — o falso
    /// some o socket logo após o `ligar` o ver (VM sem QMP: o `parar`
    /// cai direto no `matar_grupo`, sem os 20 s de `powerdown`), então
    /// cada volta é rápida e o final prova registro vazio, sem socket
    /// e sem processo de nenhuma das voltas.
    #[test]
    fn ciclo_sem_restos_tres_voltas() {
        static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Com o pid: duas rodadas (`cargo test` em paralelo ou resto de
        // uma anterior morta no meio) não dividem pasta nem marca.
        let disp = format!("ciclo-{}-{}", std::process::id(), unico);
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp(&format!("ustudio-m102-ciclo-{unico}"));
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        // Fica vivo com a marca visível (`sleep` filho do `sh`: a cmdline
        // do líder guarda o `-name`) até o `parar` levar o grupo.
        crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nfor a in \"$@\"; do\n  case \"$a\" in unix:*) p=${a#unix:}; : > \"${p%%,*}\";;\n  esac\ndone\nsleep 300\n");
        let marca = format!("ustudio-{disp}");
        let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
        std::env::set_var("XDG_RUNTIME_DIR", &base);
        let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
        std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
        let dir = dir_imagens(&base, "");
        if let Some(pid) = procurar_pid(&marca) {
            super::matar_grupo(pid);
        }
        for volta in 0..3 {
            disp_novo(&base, &disp);
            std::fs::write(pasta_disp(&base, &disp).join("disk.qcow2"), b"falso").expect("overlay");
            let estado = super::ligar_em(&base, &disp, "software", &dir).expect("liga");
            assert_eq!(estado, super::Estado::Ligando, "volta {volta}");
            // O QMP cai entre o ligar e o parar (cenário real): sem socket,
            // o `parar` pula os 20 s de `powerdown` e vai direto ao grupo.
            let _ = std::fs::remove_file(sock_qmp(&disp));
            let estado = super::parar_em(&base, &disp).expect("para");
            assert_eq!(estado, super::Estado::Desligado, "volta {volta}");
            super::apagar_em(&base, &disp).expect("apaga");
        }
        assert!(super::listar_em(&base).is_empty(), "registro vazio");
        assert!(!sock_qmp(&disp).exists(), "sem socket vazado");
        assert!(procurar_pid(&marca).is_none(), "sem processo vazado");
        if let Some(pid) = procurar_pid(&marca) {
            super::matar_grupo(pid);
        }
        match qemu_antigo {
            Some(v) => std::env::set_var("USTUDIO_QEMU", v),
            None => std::env::remove_var("USTUDIO_QEMU"),
        }
        match runtime_antigo {
            Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
            None => std::env::remove_var("XDG_RUNTIME_DIR"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T4 ⋮: fotos do disco (lista e volta com o dispositivo parado, pelo
    /// `qemu-img`) e recursos (RAM/CPUs) trocados com ele parado.
    #[test]
    fn fotos_e_recursos() {
        // Outros testes trocam o PATH por um `qemu-img` falso: em série.
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp(&format!("ustudio-t4-fotos-{}", std::process::id()));
        disp_novo(&base, "fp5");
        assert!(super::fotos_em(&base, "fp5").expect("sem disco").is_empty());
        super::voltar_em(&base, "fp5", "antes").expect_err("sem disco");
        super::recursos_em(&base, "fp5", 2048, 2).expect("recursos");
        let d = super::ler_em(&base, "fp5").expect("relê");
        assert_eq!((d.ram_mb, d.cpus, d.canal.as_str()), (2048, 2, "noble"));
        super::recursos_em(&base, "fp5", 100, 2).expect_err("RAM baixa");
        super::recursos_em(&base, "fantasma", 2048, 2).expect_err("fora do registro");
        if !crate::rodar::tem_bin("qemu-img") {
            eprintln!("sem qemu-img: fotos não testadas");
            return;
        }
        let disco = pasta_disp(&base, "fp5").join("disk.qcow2");
        let img = |args: &[&str]| {
            let ok = std::process::Command::new("qemu-img").args(args).arg(&disco).status().expect("qemu-img").success();
            assert!(ok, "qemu-img {args:?}");
        };
        // `create` recebe o tamanho depois do arquivo.
        let ok = std::process::Command::new("qemu-img").args(["create", "-q", "-f", "qcow2"]).arg(&disco).arg("1M").status().expect("cria").success();
        assert!(ok);
        img(&["snapshot", "-c", "antes"]);
        img(&["snapshot", "-c", "depois"]);
        assert_eq!(super::fotos_em(&base, "fp5").expect("lista"), vec!["antes", "depois"]);
        super::voltar_em(&base, "fp5", "antes").expect("volta parado");
        super::voltar_em(&base, "fp5", "nenhuma").expect_err("foto que não existe");
        super::voltar_em(&base, "fp5", "a b").expect_err("rótulo");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T5 ⧉: o primeiro visualizador VNC instalado, com a porta da tela;
    /// sem nenhum, nada.
    #[test]
    fn janela_separada_escolhe_visualizador() {
        let so = |nomes: &'static [&'static str]| move |b: &str| nomes.contains(&b);
        assert_eq!(comando_janela(2, so(&["vinagre", "remmina"])).expect("remmina"), ["remmina", "-c", "vnc://127.0.0.1:5902"]);
        assert_eq!(comando_janela(1, so(&["vncviewer"])).expect("tiger"), ["vncviewer", "127.0.0.1:1"]);
        assert!(comando_janela(1, so(&[])).is_none());
        let base = base_temp(&format!("ustudio-t5-janela-{}", std::process::id()));
        disp_novo(&base, "fp5");
        let e = abrir_janela_em(&base, "fp5").expect_err("parado");
        assert!(e.contains("ligue"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T4 Gerir imagens: lista as baixadas com o tamanho; apagar e atualizar
    /// recusam a imagem que um dispositivo usa (o disco dele depende dela).
    #[test]
    fn gerir_imagens() {
        let base = base_temp(&format!("ustudio-t4-imagens-{}", std::process::id()));
        let imgs = base.join("images");
        for canal in ["noble", "focal"] {
            std::fs::create_dir_all(imgs.join(canal)).expect("canal");
            std::fs::write(imgs.join(canal).join("base.raw"), vec![0u8; 2048]).expect("base");
        }
        disp_novo(&base, "fp5"); // usa noble
        let lista = super::imagens_em(&imgs);
        assert_eq!(lista, vec![("noble".to_string(), 2048), ("focal".to_string(), 2048)]);
        let e = super::apagar_imagem_em(&base, &imgs, "noble").expect_err("em uso");
        assert!(e.contains("fp5"), "{e}");
        let e = super::atualizar_imagem_em(&base, &imgs, "noble", "http://127.0.0.1:9/x").expect_err("em uso");
        assert!(e.contains("fp5"), "{e}");
        super::apagar_imagem_em(&base, &imgs, "focal").expect("apaga");
        assert!(!imgs.join("focal").exists());
        assert_eq!(super::imagens_em(&imgs).len(), 1);
        super::apagar_imagem_em(&base, &imgs, "outro").expect_err("canal desconhecido");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T7 "Desligar VMs ao sair": só os ligados param (cada um em paralelo);
    /// o desligado fica de fora da lista.
    #[test]
    fn desligar_todos_para_so_os_ligados() {
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let unico = std::process::id();
        let (ligado, parado) = (format!("ligado-{unico}"), format!("parado-{unico}"));
        let base = base_temp(&format!("ustudio-t7-sair-{unico}"));
        disp_novo(&base, &ligado);
        disp_novo(&base, &parado);
        std::fs::write(pasta_disp(&base, &ligado).join("disk.qcow2"), b"falso").expect("overlay");
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        // Falso que sai sozinho em 3 s, como um QEMU que atende o powerdown.
        crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nfor a in \"$@\"; do\n  case \"$a\" in unix:*) p=${a#unix:}; : > \"${p%%,*}\";;\n  esac\ndone\nsleep 3\n");
        let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
        std::env::set_var("XDG_RUNTIME_DIR", &base);
        let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
        std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
        let dir = dir_imagens(&base, "");
        super::ligar_em(&base, &ligado, "software", &dir).expect("liga");
        let parados = super::desligar_todos_em(&base);
        assert_eq!(parados, vec![ligado.clone()]);
        assert!(super::pid_vivo(&base, &ligado).is_none(), "desligou");
        match qemu_antigo {
            Some(v) => std::env::set_var("USTUDIO_QEMU", v),
            None => std::env::remove_var("USTUDIO_QEMU"),
        }
        match runtime_antigo {
            Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
            None => std::env::remove_var("XDG_RUNTIME_DIR"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M10.2: `parar` com `powerdown` ignorado cai no grupo após os 20 s —
    /// o falso segura o socket (QMP tentado, sem resposta) e dorme; o
    /// `matar_grupo` leva líder + dorminhoco e o socket cai junto.
    #[test]
    fn parar_mata_grupo_apos_powerdown_ignorado() {
        static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let disp = format!("teimoso-{unico}");
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = base_temp(&format!("ustudio-m102-teimoso-{unico}"));
        disp_novo(&base, &disp);
        std::fs::write(pasta_disp(&base, &disp).join("disk.qcow2"), b"falso").expect("overlay");
        let marca = format!("ustudio-{disp}");
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nfor a in \"$@\"; do\n  case \"$a\" in unix:*) p=${a#unix:}; : > \"${p%%,*}\";;\n  esac\ndone\nsleep 300\n");
        let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
        std::env::set_var("XDG_RUNTIME_DIR", &base);
        let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
        std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
        let dir = dir_imagens(&base, "");
        if let Some(pid) = procurar_pid(&marca) {
            super::matar_grupo(pid);
        }
        let estado = super::ligar_em(&base, &disp, "software", &dir).expect("liga");
        assert_eq!(estado, super::Estado::Ligando);
        let estado = super::parar_em(&base, &disp).expect("para pelo grupo");
        assert_eq!(estado, super::Estado::Desligado);
        assert!(!sock_qmp(&disp).exists(), "sem socket vazado");
        assert!(procurar_pid(&marca).is_none(), "grupo morto");
        if let Some(pid) = procurar_pid(&marca) {
            super::matar_grupo(pid);
        }
        match qemu_antigo {
            Some(v) => std::env::set_var("USTUDIO_QEMU", v),
            None => std::env::remove_var("USTUDIO_QEMU"),
        }
        match runtime_antigo {
            Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
            None => std::env::remove_var("XDG_RUNTIME_DIR"),
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M10.2: `matar_grupo` derruba a árvore inteira (líder + filhos),
    /// não só o pid — o `kill -9` no líder deixava o filho órfão (probe).
    #[test]
    fn mata_grupo_mata_arvore() {
        static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let marca = format!("M10ARVORE-{}-{unico}", std::process::id());
        let base = base_temp(&format!("ustudio-m102-arvore-{unico}"));
        let stub = base.join("arvore.sh");
        crate::teste_util::executavel(&stub, &format!(
                "#!/bin/sh\nsh -c 'sleep 300' \"{marca}-FILHO\" &\nexec sh -c 'sleep 300' \"{marca}-LIDER\"\n"
            ));
        // O pai do `setsid -f` sai de imediato: o `wait` volta na hora e
        // colhe o zumbi (sem ele o clippy acusa `spawn` sem `wait`).
        let mut _filho = std::process::Command::new("setsid")
            .arg("-f")
            .arg(&stub)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("sobe a árvore");
        let _ = _filho.wait();
        let lider = format!("{marca}-LIDER");
        let filho = format!("{marca}-FILHO");
        let mut achado = None;
        for _ in 0..50 {
            if let Some(pid) = procurar_pid(&lider) {
                achado = Some(pid);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let pid = achado.expect("líder no ar");
        assert!(procurar_pid(&filho).is_some(), "filho no ar");
        super::matar_grupo(pid);
        for _ in 0..50 {
            if procurar_pid(&lider).is_none() && procurar_pid(&filho).is_none() {
                let _ = std::fs::remove_dir_all(&base);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("árvore sobreviveu: {lider} {filho}");
    }

    /// M6.4: a cadeia T4→T5→T6 hermética — nomes únicos por execução (pid),
    /// teardown pela guarda (vale em pânico), sem `pkill` nem sleep cego;
    /// o QMP é o servidor único e a cópia é a compartilhada com o T6.
    #[test]
    fn cadeia_integrada_t4_t5_t6() {
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let nome = format!("cadeia-{}", std::process::id());
        let casa = base_temp("ustudio-m64-casa");
        let _ = std::fs::remove_dir_all(&casa);
        let home_antigo = std::env::var_os("HOME");
        let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
        std::env::set_var("HOME", &casa);
        let base = pasta_base().expect("base");
        let sock = sock_qmp(&nome);
        let _guarda = GuardaCadeia {
            base: base.clone(),
            nome: nome.clone(),
            casa: casa.clone(),
            sock: sock.clone(),
            home_antigo,
            qemu_antigo,
        };
        // 1. T7 dirige a VM (o ausente vira padrão, como no #22).
        let mut cfg = crate::configuracao::Configuracao::default();
        crate::configuracao::definir(&mut cfg, "gpu", "software").expect("gpu");
        crate::configuracao::definir(&mut cfg, "ram_padrao", "2048").expect("ram");
        crate::configuracao::definir(&mut cfg, "cpus_padrao", "2").expect("cpus");
        crate::configuracao::salvar(&cfg).expect("salva");
        let lida = crate::configuracao::carregar().expect("lê");
        assert_eq!(
            (lida.gpu.as_str(), lida.ram_padrao, lida.cpus_padrao),
            ("software", 2048, 2)
        );
        let (ram, cpus) = crate::configuracao::ram_cpus(&lida, "", "").expect("padrão");
        // 2. T4 cria com os padrões (a forma envia vazio).
        let disp = criar_em(&base, &nome, "fp5", "noble", ram, cpus).expect("cria");
        assert_eq!((disp.ram_mb, disp.cpus), (2048, 2));
        // 3. Overlay pronto + QEMU falso (loga os args, dorme nomeado único).
        std::fs::write(pasta_disp(&base, &nome).join("disk.qcow2"), b"falso").expect("overlay");
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        let args_log = base.join("args.txt");
        crate::teste_util::executavel(
            &bin.join("qemu-system-x86_64"),
            &format!(
                "#!/bin/bash\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\necho \"$@\" > {}\nshift $#\nexec -a ustudio-{nome} sleep 30\n",
                args_log.display()
            ),
        );
        std::env::set_var("USTUDIO_QEMU", bin.join("qemu-system-x86_64"));
        let mut ppm = b"P6\n2 3\n255\n".to_vec();
        ppm.extend_from_slice(&[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ]);
        // 4. T4 liga com a GPU e a pasta da config; o QMP sobe depois do
        // spawn, como o QEMU real (o `ligar` remove o socket antes). O poll
        // espera o falso spawnar (prazo, sem sleep cego).
        let dir = dir_imagens(&base, &lida.pasta_imagens);
        let tela = ppm.clone();
        let entradas = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let rotear_entradas = entradas.clone();
        let junta = std::thread::scope(|s| {
            let liga = s.spawn(|| ligar_em(&base, &nome, &lida.gpu, &dir));
            assert!(
                esperar_arquivo(&args_log, std::time::Duration::from_secs(10)),
                "qemu falso não spawnou"
            );
            let junta = servidor_qmp_unico(sock.clone(), 5, move |pedido| {
                if pedido.contains("query-status") {
                    br#"{"return": {"status": "running", "running": true}}"#.to_vec()
                } else if let Some(inicio) = pedido.find("\"filename\": \"") {
                    let resto = &pedido[inicio + 13..];
                    if let Some(fim) = resto.find('"') {
                        std::fs::write(&resto[..fim], &tela).expect("tela");
                    }
                    br#"{"return": {}}"#.to_vec()
                } else if pedido.contains("input-send-event") {
                    rotear_entradas
                        .lock()
                        .expect("cadeado")
                        .push(pedido.to_string());
                    br#"{"return": {}}"#.to_vec()
                } else {
                    br#"{"return": {}}"#.to_vec()
                }
            });
            assert_eq!(liga.join().expect("thread"), Ok(Estado::Ligando));
            junta
        });
        let linha = std::fs::read_to_string(&args_log).expect("args");
        assert!(linha.contains("-m 2048"), "{linha}");
        assert!(linha.contains("-smp 2"), "{linha}");
        assert!(linha.contains("virtio-vga,xres=1224,yres=2700"), "{linha}");
        assert!(!linha.contains("virtio-vga-gl"), "{linha}");
        // 5. T5 vê, toca, desliza e pinça pelo QMP.
        assert_eq!(estado_em(&base, &nome).expect("estado").0, Estado::Pronto);
        let destino = retrato_em(&base, &nome).expect("retrato");
        assert_eq!(std::fs::read(&destino).expect("lê"), ppm);
        let evento = toque_json("fp5", 0.1, 0.1, true, false).expect("toque");
        entrada_em(&base, &nome, &evento).expect("toque passa");
        let evento = deslize_json("fp5", 0.03, 0.5, 0.3, 0.5, false).expect("deslize");
        entrada_em(&base, &nome, &evento).expect("deslize passa");
        let evento = pinca_json("fp5", 0.5, 0.5, 0.0, 0.2, false).expect("pinça");
        entrada_em(&base, &nome, &evento).expect("pinça passa");
        junta.join().expect("servidor");
        let coletadas = entradas.lock().expect("cadeado");
        let entradas = coletadas.as_slice();
        assert_eq!(entradas.len(), 3);
        assert!(entradas[0].contains("input-send-event"), "{:?}", entradas);
        assert!(entradas[2].contains("\"type\": \"mtt\""), "{:?}", entradas);
        // 6. T5 captura onde a spec manda.
        let pasta = pasta_capturas().expect("pasta");
        assert!(pasta.ends_with("Imagens/uStudio"), "{}", pasta.display());
        assert!(pasta.is_dir());
        // 7. T6: o log chega e vira Botão clicável.
        let projeto = casa.join("app");
        let amostra = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra");
        crate::console::copiar_dir(&amostra, &projeto).expect("copiar");
        let origem = projeto.join("qml");
        if crate::stage::PRONTO.get().is_none() {
            crate::stage::preparar(&origem, "qml/pages/LoginPage.qml").expect("prepara");
        } else {
            crate::stage::trocar_origem(&origem, "qml/pages/LoginPage.qml").expect("troca");
        }
        let log = casa.join("console.log");
        std::fs::write(
            &log,
            "ustudio rodando\nqml/pages/LoginPage.qml:31: ReferenceError: vai is not defined\n",
        )
        .expect("log");
        let cauda = crate::console::ler_cauda(&log, 4).expect("cauda");
        let (pagina, linha) =
            crate::console::extrair_referencia(cauda.last().expect("tem")).expect("ref");
        assert_eq!((pagina.as_str(), linha), ("LoginPage.qml", 31));
        let chave = crate::console::ir_para(&pagina, linha).expect("ir");
        assert!(chave.starts_with("us:LoginPage.qml#"), "{chave}");
        let rotulo = crate::stage::descrever_chave(&chave).unwrap_or_default();
        assert!(rotulo.contains("enterButton"), "{rotulo} <- {chave}");
        // 8. A guarda apaga tudo no `drop` (inclusive em pânico): nada manual.
    }

    /// M5.1: com a vista em paisagem, o retrato sai com o PPM girado.
    #[test]
    fn retrato_paisagem_gira_ppm() {
        fn ppm(larg: u32, alt: u32, px: &[u8]) -> Vec<u8> {
            let mut v = format!("P6\n{larg} {alt}\n255\n").into_bytes();
            v.extend_from_slice(px);
            v
        }
        let base = base_temp("ustudio-m51-tela");
        let _disp = disp_novo(&base, "giro");
        assert!(girar_em(&base, "giro").expect("paisagem"));
        let mut falso = proc_falso("ustudio-giro");
        std::thread::sleep(std::time::Duration::from_millis(100));
        let antes = ppm(
            2,
            3,
            &[
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
            ],
        );
        let sock = sock_qmp("giro");
        let junta = servidor_tela_com(sock.clone(), antes);
        let destino = retrato_em(&base, "giro").expect("retrato girado");
        let depois = std::fs::read(&destino).expect("lê");
        assert_eq!(
            depois,
            ppm(
                3,
                2,
                &[13, 14, 15, 7, 8, 9, 1, 2, 3, 16, 17, 18, 10, 11, 12, 4, 5, 6]
            )
        );
        drop(junta);
        let _ = falso.kill();
        let _ = falso.wait();
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_file(sock_qmp("giro"));
    }

    /// T5: pasta de capturas nasce sob o HOME.
    #[test]
    fn pasta_capturas_sob_home() {
        // Trava o ambiente global (M6.4: `HOME` é processo todo).
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let casa = std::env::temp_dir().join("ustudio-t5-casa");
        let _ = std::fs::remove_dir_all(&casa);
        let antes = std::env::var_os("HOME");
        std::env::set_var("HOME", &casa);
        let pasta = pasta_capturas().expect("cria");
        assert_eq!(pasta, casa.join("Imagens/uStudio"));
        assert!(pasta.is_dir());
        match antes {
            Some(h) => std::env::set_var("HOME", h),
            None => std::env::remove_var("HOME"),
        }
        let _ = std::fs::remove_dir_all(&casa);
    }
}
