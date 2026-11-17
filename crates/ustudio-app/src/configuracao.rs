//! Configurações (T7): `~/.config/ustudio/config.toml` (`doc/telas.md`).
//!
//! O arquivo é TOML lido pelo `toml` (mesmo do catálogo) e gravado à mão em
//! ordem fixa; campo ausente volta ao padrão, valor inválido recusa explicando.

use std::path::{Path, PathBuf};

/// Configurações globais do uStudio (uma por campo da T7).
#[derive(Debug, Clone, PartialEq)]
pub struct Configuracao {
    /// Pasta onde nascem os projetos (`~/uStudio`).
    pub pasta_projetos: String,
    /// `pt-BR` ou `en`.
    pub idioma: String,
    /// `claro` ou `escuro`.
    pub tema: String,
    /// `gu` ou `px`.
    pub unidade: String,
    /// Mostra `id · Tipo` sempre.
    pub etiquetas: bool,
    /// Salva o arquivo a cada edição.
    pub salvar_auto: bool,
    /// Pasta das imagens (`""` = padrão do registro).
    pub pasta_imagens: String,
    /// RAM padrão da VM (MB).
    pub ram_padrao: u32,
    /// CPUs padrão da VM.
    pub cpus_padrao: u32,
    /// `virgl` ou `software`.
    pub gpu: String,
    /// Desliga as VMs ao sair.
    pub desligar_vms: bool,
    /// Binário do clickable.
    pub clickable: String,
    /// `all` ou `amd64`.
    pub arch: String,
    /// Largura da coluna esquerda do Designer, em px (fixa, não estica).
    pub largura_esquerda: u32,
    /// Largura da coluna direita (painel do objeto), em px.
    pub largura_direita: u32,
    /// Painel da coluna esquerda do Designer: `paginas`, `arvore` ou `componentes`.
    pub painel_esquerdo: String,
}

impl Default for Configuracao {
    fn default() -> Self {
        Self {
            pasta_projetos: "~/uStudio".to_string(),
            // `auto`: o idioma do sistema (português ou inglês).
            idioma: "auto".to_string(),
            tema: "escuro".to_string(),
            unidade: "gu".to_string(),
            etiquetas: true,
            salvar_auto: true,
            pasta_imagens: String::new(),
            ram_padrao: 3072,
            cpus_padrao: 4,
            gpu: "virgl".to_string(),
            desligar_vms: true,
            clickable: "clickable".to_string(),
            arch: "all".to_string(),
            largura_esquerda: 260,
            largura_direita: 340,
            painel_esquerdo: "paginas".to_string(),
        }
    }
}

/// Chaves na ordem do arquivo (a ponte lista nessa ordem).
pub const CHAVES: &[&str] = &[
    "pasta_projetos",
    "idioma",
    "tema",
    "unidade",
    "etiquetas",
    "salvar_auto",
    "pasta_imagens",
    "ram_padrao",
    "cpus_padrao",
    "gpu",
    "desligar_vms",
    "clickable",
    "arch",
    "largura_esquerda",
    "largura_direita",
    "painel_esquerdo",
];

/// Faixa das larguras das colunas do Designer (px).
pub const FAIXA_COLUNA: std::ops::RangeInclusive<u32> = 200..=900;

/// Argumentos para reabrir o uStudio (troca de idioma): o projeto aberto,
/// se houver; senão os da abertura sem as opções `--…` (de teste e captura).
#[must_use]
pub fn argumentos_ao_reabrir(atuais: &[String], projeto_aberto: Option<&str>) -> Vec<String> {
    match projeto_aberto {
        Some(raiz) => vec![raiz.to_string()],
        None => atuais.iter().filter(|a| !a.starts_with("--")).cloned().collect(),
    }
}

/// Caminho do arquivo (`~/.config/ustudio/config.toml`).
pub fn caminho() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "sem HOME para as configurações".to_string())?;
    Ok(home.join(".config/ustudio/config.toml"))
}

/// Faixas canônicas de RAM (MB) e CPUs — fonte única (M6.1). Valores vigentes
/// desde o M5; cada mensagem foi preservada byte a byte para não quebrar goldens.
pub const FAIXA_RAM_MB: std::ops::RangeInclusive<u32> = 1024..=16384;
/// Faixa canônica de CPUs — fonte única (M6.1); vale o mesmo que diz a
/// `FAIXA_RAM_MB` sobre valores vigentes e mensagens preservadas.
pub const FAIXA_CPUS: std::ops::RangeInclusive<u32> = 1..=16;

/// RAM em MB dentro da faixa (`Err` em português, mesma mensagem do `criar_em`).
pub fn validar_ram_mb(ram: u32) -> Result<u32, String> {
    if FAIXA_RAM_MB.contains(&ram) {
        Ok(ram)
    } else {
        Err(format!(
            "RAM inválida ({}–{} MB): {ram}",
            FAIXA_RAM_MB.start(),
            FAIXA_RAM_MB.end()
        ))
    }
}

/// CPUs dentro da faixa (`Err` em português, mesma mensagem do `criar_em`).
pub fn validar_cpus(cpus: u32) -> Result<u32, String> {
    if FAIXA_CPUS.contains(&cpus) {
        Ok(cpus)
    } else {
        Err(format!(
            "CPUs inválidas ({}–{}): {cpus}",
            FAIXA_CPUS.start(),
            FAIXA_CPUS.end()
        ))
    }
}

/// GPUs conhecidas — fonte única (M6.2). As mensagens de cada chamador foram
/// preservadas byte a byte; a lista aparece uma vez e cada mensagem a cita
/// via `join` em vez de repetir literais.
pub const GPUS: &[&str] = &["virgl", "software"];

/// GPU conhecida (`Err` em português, mesma mensagem do `definir`).
pub fn validar_gpu(valor: &str) -> Result<(), String> {
    if GPUS.contains(&valor) {
        Ok(())
    } else {
        Err(format!("GPU desconhecida ({}): {valor}", GPUS.join("|")))
    }
}

/// RAM/CPUs para criar: vazio (ou só branco) cai no padrão da config;
/// número vale nas faixas do `criar_em`; o resto explica sem chutar.
pub fn ram_cpus(cfg: &Configuracao, ram_txt: &str, cpus_txt: &str) -> Result<(u32, u32), String> {
    let numero = |texto: &str, padrao: u32, nome: &str| -> Result<u32, String> {
        let limpo = texto.trim();
        if limpo.is_empty() {
            return Ok(padrao);
        }
        limpo
            .parse::<u32>()
            .map_err(|_| format!("{nome} inválida: {texto}"))
    };
    let ram = numero(ram_txt, cfg.ram_padrao, "RAM")?;
    let cpus = numero(cpus_txt, cfg.cpus_padrao, "CPUs")?;
    Ok((validar_ram_mb(ram)?, validar_cpus(cpus)?))
}

/// Valor do campo (`None` = chave desconhecida).
#[must_use]
pub fn valor_da(cfg: &Configuracao, chave: &str) -> Option<String> {
    match chave {
        "pasta_projetos" => Some(cfg.pasta_projetos.clone()),
        "idioma" => Some(cfg.idioma.clone()),
        "tema" => Some(cfg.tema.clone()),
        "unidade" => Some(cfg.unidade.clone()),
        "etiquetas" => Some(verdade(cfg.etiquetas)),
        "salvar_auto" => Some(verdade(cfg.salvar_auto)),
        "pasta_imagens" => Some(cfg.pasta_imagens.clone()),
        "ram_padrao" => Some(cfg.ram_padrao.to_string()),
        "cpus_padrao" => Some(cfg.cpus_padrao.to_string()),
        "gpu" => Some(cfg.gpu.clone()),
        "desligar_vms" => Some(verdade(cfg.desligar_vms)),
        "clickable" => Some(cfg.clickable.clone()),
        "arch" => Some(cfg.arch.clone()),
        "largura_esquerda" => Some(cfg.largura_esquerda.to_string()),
        "largura_direita" => Some(cfg.largura_direita.to_string()),
        "painel_esquerdo" => Some(cfg.painel_esquerdo.clone()),
        _ => None,
    }
}

/// Um campo do arquivo explícito (`""` quando ausente; `Err` se ilegível).
///
/// É a lógica por trás do `valor` da ponte: a ponte só embrulha em `QString`
/// (a ponte é intestável sem Qt e sem `HOME` real; aqui o caminho é explícito).
pub fn valor_em(caminho: &Path, chave: &str) -> Result<String, String> {
    let cfg = carregar_em(caminho)?;
    Ok(valor_da(&cfg, chave).unwrap_or_default())
}

fn verdade(valor: bool) -> String {
    if valor { "true".to_string() } else { "false".to_string() }
}

/// Troca um campo validando (`Err` explica; nada muda quando recusa).
pub fn definir(cfg: &mut Configuracao, chave: &str, valor: &str) -> Result<(), String> {
    // Campo apagado volta ao padrão (como no painel de Propriedades).
    let padrao = Configuracao::default();
    let vazio = valor.trim().is_empty();
    match chave {
        "pasta_projetos" if vazio => cfg.pasta_projetos = padrao.pasta_projetos,
        "ram_padrao" if vazio => cfg.ram_padrao = padrao.ram_padrao,
        "cpus_padrao" if vazio => cfg.cpus_padrao = padrao.cpus_padrao,
        "clickable" if vazio => cfg.clickable = padrao.clickable,
        "pasta_projetos" => {
            if valor.trim().is_empty() {
                return Err("pasta de projetos vazia".to_string());
            }
            cfg.pasta_projetos = valor.trim().to_string();
        }
        "idioma" => {
            if valor != "auto" && !crate::localidade::disponiveis().contains(&valor) {
                return Err(crate::localidade::erro_desconhecido(valor));
            }
            cfg.idioma = valor.to_string();
        }
        "tema" => {
            if valor != "claro" && valor != "escuro" {
                return Err(format!("tema desconhecido (claro|escuro): {valor}"));
            }
            cfg.tema = valor.to_string();
        }
        "unidade" => {
            if valor != "gu" && valor != "px" {
                return Err(format!("unidade desconhecida (gu|px): {valor}"));
            }
            cfg.unidade = valor.to_string();
        }
        "etiquetas" => cfg.etiquetas = logico(chave, valor)?,
        "salvar_auto" => cfg.salvar_auto = logico(chave, valor)?,
        "pasta_imagens" => cfg.pasta_imagens = valor.trim().to_string(),
        "ram_padrao" => cfg.ram_padrao = faixa(chave, valor, &FAIXA_RAM_MB)?,
        "cpus_padrao" => cfg.cpus_padrao = faixa(chave, valor, &FAIXA_CPUS)?,
        "gpu" => {
            validar_gpu(valor)?;
            cfg.gpu = valor.to_string();
        }
        "desligar_vms" => cfg.desligar_vms = logico(chave, valor)?,
        "clickable" => {
            if valor.trim().is_empty() {
                return Err("caminho do clickable vazio".to_string());
            }
            cfg.clickable = valor.trim().to_string();
        }
        "arch" => {
            if valor != "all" && valor != "amd64" {
                return Err(format!("arch desconhecido (all|amd64): {valor}"));
            }
            cfg.arch = valor.to_string();
        }
        "largura_esquerda" => cfg.largura_esquerda = faixa(chave, valor, &FAIXA_COLUNA)?,
        "largura_direita" => cfg.largura_direita = faixa(chave, valor, &FAIXA_COLUNA)?,
        "painel_esquerdo" => {
            if !matches!(valor, "paginas" | "arvore" | "componentes") {
                return Err(format!("painel desconhecido (paginas|arvore|componentes): {valor}"));
            }
            cfg.painel_esquerdo = valor.to_string();
        }
        _ => return Err(format!("configuração desconhecida: {chave}")),
    }
    Ok(())
}

/// `true`/`false` (`Err` no resto).
fn logico(chave: &str, valor: &str) -> Result<bool, String> {
    match valor {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("{chave} quer true|false: {valor}")),
    }
}

/// Inteiro na faixa canônica (`Err` fora dela ou ilegível).
fn faixa(chave: &str, valor: &str, limites: &std::ops::RangeInclusive<u32>) -> Result<u32, String> {
    let numero: i64 = valor
        .trim()
        .parse()
        .map_err(|_| format!("{chave} quer número: {valor}"))?;
    let (min, max) = (*limites.start() as i64, *limites.end() as i64);
    if (min..=max).contains(&numero) {
        Ok(numero as u32)
    } else {
        Err(format!("{chave} quer {min}–{max}: {valor}"))
    }
}

/// Lê o arquivo (ausente = padrão).
///
/// # Erros
///
/// TOML ilegível.
pub fn carregar_em(caminho: &Path) -> Result<Configuracao, String> {
    let Ok(texto) = std::fs::read_to_string(caminho) else {
        return Ok(Configuracao::default());
    };
    let valor: toml::Value =
        toml::from_str(&texto).map_err(|e| format!("config.toml ilegível: {e}"))?;
    let mut cfg = Configuracao::default();
    let texto_de = |chave: &str| valor.get(chave).and_then(|v| v.as_str());
    let numero_de = |chave: &str| valor.get(chave).and_then(|v| v.as_integer());
    let logico_de = |chave: &str| valor.get(chave).and_then(|v| v.as_bool());
    if let Some(v) = texto_de("pasta_projetos") {
        definir(&mut cfg, "pasta_projetos", v)?;
    }
    if let Some(v) = texto_de("idioma") {
        definir(&mut cfg, "idioma", v)?;
    }
    if let Some(v) = texto_de("tema") {
        definir(&mut cfg, "tema", v)?;
    }
    if let Some(v) = texto_de("unidade") {
        definir(&mut cfg, "unidade", v)?;
    }
    if let Some(v) = logico_de("etiquetas") {
        cfg.etiquetas = v;
    }
    if let Some(v) = logico_de("salvar_auto") {
        cfg.salvar_auto = v;
    }
    if let Some(v) = texto_de("pasta_imagens") {
        definir(&mut cfg, "pasta_imagens", v)?;
    }
    if let Some(v) = numero_de("ram_padrao") {
        definir(&mut cfg, "ram_padrao", &v.to_string())?;
    }
    if let Some(v) = numero_de("cpus_padrao") {
        definir(&mut cfg, "cpus_padrao", &v.to_string())?;
    }
    if let Some(v) = texto_de("gpu") {
        definir(&mut cfg, "gpu", v)?;
    }
    if let Some(v) = logico_de("desligar_vms") {
        cfg.desligar_vms = v;
    }
    if let Some(v) = texto_de("clickable") {
        definir(&mut cfg, "clickable", v)?;
    }
    if let Some(v) = texto_de("arch") {
        definir(&mut cfg, "arch", v)?;
    }
    if let Some(v) = texto_de("painel_esquerdo") {
        definir(&mut cfg, "painel_esquerdo", v)?;
    }
    for chave in ["largura_esquerda", "largura_direita"] {
        if let Some(v) = numero_de(chave) {
            definir(&mut cfg, chave, &v.to_string())?;
        }
    }
    Ok(cfg)
}

/// Grava o arquivo (cria a pasta).
///
/// # Erros
///
/// Pasta ou arquivo impossíveis.
pub fn salvar_em(caminho: &Path, cfg: &Configuracao) -> Result<(), String> {
    if let Some(pasta) = caminho.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| format!("criar config: {e}"))?;
    }
    let mut texto = String::from("# uStudio — edite pelo painel Configurações (T7).\n");
    for chave in CHAVES {
        let valor = valor_da(cfg, chave).unwrap_or_default();
        match *chave {
            "etiquetas" | "salvar_auto" | "desligar_vms" | "ram_padrao" | "cpus_padrao"
            | "largura_esquerda" | "largura_direita" => {
                texto.push_str(&format!("{chave} = {valor}\n"));
            }
            // `toml` escapa aspas, barras e controles (caminho com `"` ou `\`).
            _ => texto.push_str(&format!("{chave} = {}\n", toml::Value::String(valor))),
        }
    }
    crate::sessao::gravar_atomico(caminho, &texto).map_err(|e| format!("gravar config.toml: {e}"))
}

/// Lê do caminho padrão (ausente = padrão).
pub fn carregar() -> Result<Configuracao, String> {
    carregar_em(&caminho()?)
}

/// Grava no caminho padrão.
pub fn salvar(cfg: &Configuracao) -> Result<(), String> {
    salvar_em(&caminho()?, cfg)
}

#[cfg(test)]
mod testes {
    /// "Reabrir agora" (troca de idioma): reabre no projeto aberto; sem
    /// projeto, com os argumentos da abertura, sem os de teste (`--captura`,
    /// `--tamanho`…), que fechariam o app de novo.
    #[test]
    fn argumentos_para_reabrir() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            argumentos_ao_reabrir(&args(&["poc/sample", "--captura=x.png"]), Some("/home/a/MeuApp")),
            args(&["/home/a/MeuApp"])
        );
        assert_eq!(
            argumentos_ao_reabrir(&args(&["/p/App", "--tamanho=800x600", "--tela=cores"]), None),
            args(&["/p/App"])
        );
        assert!(argumentos_ao_reabrir(&args(&[]), None).is_empty());
    }

    use super::*;

    /// T7: o padrão segue a spec (pt-BR, gu, virgl, all).
    #[test]
    fn padrao_da_spec() {
        let cfg = Configuracao::default();
        assert_eq!(cfg.pasta_projetos, "~/uStudio");
        assert_eq!(cfg.idioma, "auto", "segue o idioma do sistema");
        let mut outra = Configuracao::default();
        definir(&mut outra, "idioma", "auto").expect("auto vale");
        definir(&mut outra, "idioma", "en").expect("en vale");
        assert!(definir(&mut outra, "idioma", "fr").is_err());
        assert_eq!(cfg.tema, "escuro");
        assert_eq!(cfg.unidade, "gu");
        assert!(cfg.etiquetas && cfg.salvar_auto && cfg.desligar_vms);
        assert_eq!((cfg.ram_padrao, cfg.cpus_padrao), (3072, 4));
        assert_eq!(cfg.gpu, "virgl");
        assert_eq!((cfg.clickable.as_str(), cfg.arch.as_str()), ("clickable", "all"));
        assert_eq!(CHAVES.len(), 16);
        assert!(CHAVES.iter().all(|c| valor_da(&cfg, c).is_some()));
        assert_eq!(valor_da(&cfg, "inexiste"), None);
    }

    /// Chaves que saíram (fonte, salvamento global, teto de telemetria):
    /// um config.toml antigo com elas ainda abre, e elas somem ao gravar.
    #[test]
    fn chaves_antigas_sao_ignoradas() {
        let base = std::env::temp_dir().join(format!("ustudio-chaves-antigas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let caminho = base.join("config.toml");
        std::fs::write(
            &caminho,
            "idioma = \"en\"\ntamanho_fonte = 7\nsalvamento_automatico = \"sim\"\nlimite_telemetria = 1\n",
        )
        .expect("antigo");
        let cfg = carregar_em(&caminho).expect("abre mesmo com chaves velhas");
        assert_eq!(cfg.idioma, "en");
        salvar_em(&caminho, &cfg).expect("salva");
        let texto = std::fs::read_to_string(&caminho).expect("lê");
        assert!(!texto.contains("tamanho_fonte"), "{texto}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M31.2: ordem fixa do arquivo preservada — as novas chaves fecham
    /// a lista, sem deslocar os índices posicionais que a T7 já usa.
    #[test]
    fn chaves_novas_no_fim() {
        assert_eq!(
            CHAVES,
            &[
                "pasta_projetos",
                "idioma",
                "tema",
                "unidade",
                "etiquetas",
                "salvar_auto",
                "pasta_imagens",
                "ram_padrao",
                "cpus_padrao",
                "gpu",
                "desligar_vms",
                "clickable",
                "arch",
                "largura_esquerda",
                "largura_direita",
                "painel_esquerdo",
            ]
        );
    }


    /// Colunas do Designer: largura fixa padrão (não estica com o monitor),
    /// guardada ao arrastar a divisória e recusada fora da faixa.
    #[test]
    fn larguras_das_colunas() {
        let mut cfg = Configuracao::default();
        assert_eq!((cfg.largura_esquerda, cfg.largura_direita), (260, 340));
        definir(&mut cfg, "largura_direita", "420").expect("dentro");
        assert!(definir(&mut cfg, "largura_direita", "90").is_err(), "estreita demais");
        assert!(definir(&mut cfg, "largura_esquerda", "5000").is_err(), "larga demais");
        let arq = std::env::temp_dir().join(format!("ustudio-larguras-{}.toml", std::process::id()));
        salvar_em(&arq, &cfg).expect("grava");
        let lido = carregar_em(&arq).expect("lê");
        assert_eq!(lido.largura_direita, 420);
        assert_eq!(valor_em(&arq, "largura_esquerda").expect("valor"), "260");
        let _ = std::fs::remove_file(&arq);
    }

    /// O painel da coluna esquerda é guardado e só aceita os três nomes.
    #[test]
    fn painel_esquerdo_guarda_e_recusa() {
        let mut cfg = Configuracao::default();
        assert_eq!(cfg.painel_esquerdo, "paginas");
        definir(&mut cfg, "painel_esquerdo", "arvore").expect("válido");
        assert!(definir(&mut cfg, "painel_esquerdo", "tema").is_err(), "tema é outro painel");
        let arq = std::env::temp_dir().join(format!("ustudio-painel-{}.toml", std::process::id()));
        salvar_em(&arq, &cfg).expect("grava");
        assert_eq!(carregar_em(&arq).expect("lê").painel_esquerdo, "arvore");
        let _ = std::fs::remove_file(&arq);
    }

    /// M5.3: vazio usa o padrão da config; número vale nas faixas do criar;
    /// resto explica sem chutar.
    #[test]
    fn ram_cpus_cai_no_padrao() {
        let cfg = Configuracao::default();
        assert_eq!(ram_cpus(&cfg, "", "").expect("vazio"), (3072, 4));
        assert_eq!(ram_cpus(&cfg, "2048", "2").expect("digits"), (2048, 2));
        assert_eq!(ram_cpus(&cfg, "  ", " ").expect("branco"), (3072, 4));
        ram_cpus(&cfg, "512", "2").expect_err("ram curta");
        ram_cpus(&cfg, "2048", "32").expect_err("cpus demais");
        ram_cpus(&cfg, "dez", "2").expect_err("ram texto");
        ram_cpus(&cfg, "2048", "duas").expect_err("cpus texto");
        let mut outra = Configuracao::default();
        definir(&mut outra, "ram_padrao", "2048").expect("ram");
        definir(&mut outra, "cpus_padrao", "2").expect("cpus");
        assert_eq!(ram_cpus(&outra, "", "").expect("padrão novo"), (2048, 2));
    }

    /// M6.1: bordas das faixas travadas byte a byte (fonte da centralização).
    #[test]
    fn faixas_bordas_travadas() {
        let cfg = Configuracao::default();
        assert_eq!(ram_cpus(&cfg, "1024", "1").expect("mínimos"), (1024, 1));
        assert_eq!(ram_cpus(&cfg, "16384", "16").expect("máximos"), (16384, 16));
        assert_eq!(
            ram_cpus(&cfg, "1023", "4").expect_err("ram abaixo"),
            "RAM inválida (1024–16384 MB): 1023"
        );
        assert_eq!(
            ram_cpus(&cfg, "32768", "4").expect_err("ram acima"),
            "RAM inválida (1024–16384 MB): 32768"
        );
        assert_eq!(
            ram_cpus(&cfg, "2048", "0").expect_err("cpus abaixo"),
            "CPUs inválidas (1–16): 0"
        );
        assert_eq!(
            ram_cpus(&cfg, "2048", "17").expect_err("cpus acima"),
            "CPUs inválidas (1–16): 17"
        );
        assert_eq!(
            ram_cpus(&cfg, "-5", "4").expect_err("ram negativa"),
            "RAM inválida: -5"
        );
        assert_eq!(ram_cpus(&cfg, "", "2").expect("ram vazia isola"), (3072, 2));
        assert_eq!(
            ram_cpus(&cfg, "2048", "").expect("cpus vazias isolam"),
            (2048, 4)
        );
        let mut cfg = Configuracao::default();
        assert_eq!(
            definir(&mut cfg, "ram_padrao", "512").expect_err("ram curta"),
            "ram_padrao quer 1024–16384: 512"
        );
        assert_eq!(
            definir(&mut cfg, "ram_padrao", "dez").expect_err("ram texto"),
            "ram_padrao quer número: dez"
        );
        assert_eq!(
            definir(&mut cfg, "cpus_padrao", "0").expect_err("cpus abaixo"),
            "cpus_padrao quer 1–16: 0"
        );
        assert_eq!(
            definir(&mut cfg, "cpus_padrao", "duas").expect_err("cpus texto"),
            "cpus_padrao quer número: duas"
        );
    }

    /// M6.1: validadores canônicos, fonte única das faixas (red antes de existir).
    #[test]
    fn faixas_fonte_canonica() {
        assert_eq!(validar_ram_mb(2048).expect("dentro"), 2048);
        assert_eq!(
            validar_ram_mb(512).expect_err("fora"),
            "RAM inválida (1024–16384 MB): 512"
        );
        assert_eq!(validar_cpus(4).expect("dentro"), 4);
        assert_eq!(
            validar_cpus(32).expect_err("fora"),
            "CPUs inválidas (1–16): 32"
        );
    }

    /// M6.2: parse canônico da GPU, fonte única (red antes de existir).
    #[test]
    fn gpu_fonte_canonica() {
        validar_gpu("virgl").expect("virgl entra");
        validar_gpu("software").expect("software entra");
        assert_eq!(
            validar_gpu("").expect_err("vazia"),
            "GPU desconhecida (virgl|software): "
        );
        assert_eq!(
            validar_gpu("x").expect_err("desconhecida"),
            "GPU desconhecida (virgl|software): x"
        );
    }

    /// T7: volta redonda em arquivo temporário.
    #[test]
    fn volta_redonda() {
        let base = std::env::temp_dir().join("ustudio-t7-volta");
        let _ = std::fs::remove_dir_all(&base);
        let caminho = base.join("config.toml");
        assert_eq!(carregar_em(&caminho).expect("ausente vira padrão"), Configuracao::default());
        let mut cfg = Configuracao::default();
        definir(&mut cfg, "idioma", "en").expect("en");
        definir(&mut cfg, "ram_padrao", "2048").expect("ram");
        definir(&mut cfg, "etiquetas", "false").expect("etiquetas");
        salvar_em(&caminho, &cfg).expect("salva");
        assert_eq!(carregar_em(&caminho).expect("relê"), cfg);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M6.3: um campo por vez, arquivo explícito (red antes de existir).
    #[test]
    fn valor_em_campo() {
        let base = std::env::temp_dir().join("ustudio-m63-valor");
        let _ = std::fs::remove_dir_all(&base);
        let caminho = base.join("config.toml");
        assert_eq!(
            valor_em(&caminho, "ram_padrao").expect("ausente vira padrão"),
            "3072"
        );
        assert_eq!(
            valor_em(&caminho, "inexiste").expect("desconhecida vira vazio"),
            ""
        );
        let mut cfg = Configuracao::default();
        definir(&mut cfg, "ram_padrao", "2048").expect("ram");
        salvar_em(&caminho, &cfg).expect("salva");
        assert_eq!(valor_em(&caminho, "ram_padrao").expect("relê"), "2048");
        std::fs::write(&caminho, "idioma = [").expect("ruim");
        valor_em(&caminho, "ram_padrao").expect_err("corrompido");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Apagar um campo dos Ajustes volta ao padrão, em vez de dar erro.
    #[test]
    fn campo_apagado_volta_ao_padrao() {
        let padrao = Configuracao::default();
        let mut cfg = Configuracao::default();
        for (chave, valor) in [
            ("pasta_projetos", "~/Apps"),
            ("ram_padrao", "4096"),
            ("cpus_padrao", "2"),
            ("clickable", "/opt/clickable"),
        ] {
            definir(&mut cfg, chave, valor).expect(chave);
        }
        assert_ne!(cfg, padrao, "mudou");
        for chave in ["pasta_projetos", "ram_padrao", "cpus_padrao", "clickable"] {
            definir(&mut cfg, chave, " ").expect(chave);
        }
        assert_eq!(cfg, padrao, "apagar volta ao padrão");
    }

    /// T7: cada regra recusa o inválido e aceita o válido sem tocar o resto.
    #[test]
    fn salvar_e_ler_caminho_com_aspas_e_barra() {
        let base = std::env::temp_dir().join(format!("ustudio-cfg-escape-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let arq = base.join("config.toml");
        for caminho in ["/home/x/meu \"app\"", "C:\\proj\\x", "a\tb"] {
            let mut cfg = Configuracao::default();
            definir(&mut cfg, "pasta_projetos", caminho).expect("define");
            salvar_em(&arq, &cfg).expect("salva");
            assert_eq!(carregar_em(&arq).expect("lê").pasta_projetos, caminho);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn definir_valida_tudo() {
        let mut cfg = Configuracao::default();
        for (chave, ruim) in [
            ("idioma", "fr"),
            ("tema", "solar"),
            ("unidade", "pxx"),
            ("etiquetas", "sim"),
            ("ram_padrao", "512"),
            ("ram_padrao", "dez"),
            ("cpus_padrao", "0"),
            ("gpu", "metal"),
            ("arch", "arm64"),
            ("inexiste", "x"),
        ] {
            let antes = cfg.clone();
            definir(&mut cfg, chave, ruim).expect_err(format!("{chave}={ruim}").as_str());
            assert_eq!(cfg, antes, "{chave} intacta");
        }
        for (chave, bom) in [
            ("pasta_projetos", "~/Apps"),
            ("idioma", "en"),
            ("tema", "claro"),
            ("unidade", "px"),
            ("etiquetas", "false"),
            ("salvar_auto", "false"),
            ("pasta_imagens", "/img"),
            ("ram_padrao", "1024"),
            ("cpus_padrao", "16"),
            ("gpu", "software"),
            ("desligar_vms", "false"),
            ("clickable", "/usr/bin/clickable"),
            ("arch", "amd64"),
        ] {
            let detalhe = format!("{chave}={bom}");
            definir(&mut cfg, chave, bom).expect(&detalhe);
        }
        assert_eq!(cfg.idioma, "en");
        assert_eq!(cfg.arch, "amd64");
    }

    /// M6.2: mensagens da GPU travadas byte a byte (fonte da centralização).
    #[test]
    fn gpu_mensagens_travadas() {
        let mut cfg = Configuracao::default();
        assert_eq!(
            definir(&mut cfg, "gpu", "metal").expect_err("desconhecida"),
            "GPU desconhecida (virgl|software): metal"
        );
        assert_eq!(
            definir(&mut cfg, "gpu", "").expect_err("vazia"),
            "GPU desconhecida (virgl|software): "
        );
        definir(&mut cfg, "gpu", "software").expect("software entra");
        assert_eq!(cfg.gpu, "software");
    }

    /// T7: TOML corrompido explica; parcial completa com o padrão.
    #[test]
    fn corrompido_e_parcial() {
        let base = std::env::temp_dir().join("ustudio-t7-ruim");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("base");
        let ruim = base.join("ruim.toml");
        std::fs::write(&ruim, "idioma = [").expect("ruim");
        carregar_em(&ruim).expect_err("corrompido");
        let parcial = base.join("parcial.toml");
        std::fs::write(&parcial, "idioma = \"en\"\nram_padrao = 2048\n").expect("parcial");
        let cfg = carregar_em(&parcial).expect("parcial");
        assert_eq!((cfg.idioma.as_str(), cfg.ram_padrao), ("en", 2048));
        assert_eq!(cfg.tema, "escuro");
        let valor_invalido = base.join("invalido.toml");
        std::fs::write(&valor_invalido, "gpu = \"metal\"\n").expect("invalido");
        carregar_em(&valor_invalido).expect_err("valor inválido");
        let _ = std::fs::remove_dir_all(&base);
    }
}
