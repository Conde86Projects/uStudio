//! Localidade dinâmica (M26.1): idiomas suportados, idioma ativo da sessão
//! e catálogos mínimos com fallback. Sem Qt e sem disco: `&'static` puro.

/// Idioma padrão (o mesmo da T7 em `configuracao.rs`).
pub const IDIOMA_PADRAO: &str = "pt-BR";

/// Idiomas suportados (mesmo vocabulário do validador da T7).
pub fn disponiveis() -> Vec<&'static str> {
    vec!["pt-BR", "en"]
}

/// Erro padrão de idioma fora da lista (fonte única da mensagem).
#[must_use]
pub fn erro_desconhecido(idioma: &str) -> String {
    format!("idioma desconhecido ({}): {idioma}", disponiveis().join("|"))
}

/// Idioma ativo da sessão (M26.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Localidade {
    ativo: &'static str,
}

impl Localidade {
    /// Começa no padrão.
    #[must_use]
    pub fn nova() -> Self {
        Self { ativo: IDIOMA_PADRAO }
    }

    /// Idioma ativo.
    #[must_use]
    pub fn ativo(&self) -> &'static str {
        self.ativo
    }

    /// Troca o ativo (`Err` explica em português; nada muda quando recusa).
    pub fn ativar(&mut self, idioma: &str) -> Result<(), String> {
        match disponiveis().into_iter().find(|d| *d == idioma) {
            Some(ativo) => {
                self.ativo = ativo;
                Ok(())
            }
            None => Err(erro_desconhecido(idioma)),
        }
    }
}

impl Default for Localidade {
    fn default() -> Self {
        Self::nova()
    }
}

/// Catálogo pt-BR (chaves reais da UI, sem dado de app).
const CATALOGO_PT: &[(&str, &str)] = &[
    ("sem_avisos", "Sem avisos."),
    ("projetos_abertos", "Projetos abertos"),
    ("verificando_ambiente", "Verificando ambiente…"),
    ("sem_projeto", "Sem projeto aberto."),
    ("desfazer", "Desfazer"),
    ("refazer", "Refazer"),
    ("fechar", "Fechar"),
    ("salvar", "Salvar"),
];

/// Catálogo en (mesmas chaves, mesma ordem).
const CATALOGO_EN: &[(&str, &str)] = &[
    ("sem_avisos", "No alerts."),
    ("projetos_abertos", "Open projects"),
    ("verificando_ambiente", "Checking environment…"),
    ("sem_projeto", "No project open."),
    ("desfazer", "Undo"),
    ("refazer", "Redo"),
    ("fechar", "Close"),
    ("salvar", "Save"),
];

/// Catálogo do idioma (desconhecido cai no padrão).
fn catalogo(idioma: &str) -> &'static [(&'static str, &'static str)] {
    match idioma {
        "en" => CATALOGO_EN,
        _ => CATALOGO_PT,
    }
}

/// Procura a chave no catálogo.
fn buscar(catalogo: &[(&'static str, &'static str)], chave: &str) -> Option<&'static str> {
    catalogo
        .iter()
        .find(|(k, _)| *k == chave)
        .map(|(_, v)| *v)
}

impl Localidade {
    /// Traduz pela cadeia ativo → padrão → chave (nunca explode).
    #[must_use]
    pub fn traduzir<'a>(&'a self, chave: &'a str) -> &'a str {
        buscar(catalogo(self.ativo), chave)
            .or_else(|| buscar(catalogo(IDIOMA_PADRAO), chave))
            .unwrap_or(chave)
    }
}

/// Idioma do sistema pelas variáveis do POSIX (`LC_ALL`, `LC_MESSAGES`,
/// `LANG`, nesta ordem; vazia não conta): português vira `pt-BR`, qualquer
/// outro (ou nenhum) vira `en`.
#[must_use]
pub fn idioma_do_sistema(
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> &'static str {
    let valor = [lc_all, lc_messages, lang]
        .into_iter()
        .flatten()
        .find(|v| !v.is_empty())
        .unwrap_or("");
    if valor.starts_with("pt") {
        "pt-BR"
    } else {
        "en"
    }
}

/// Idioma do sistema lido do ambiente deste processo.
#[must_use]
pub fn idioma_do_ambiente() -> &'static str {
    let var = |n: &str| std::env::var(n).ok();
    idioma_do_sistema(
        var("LC_ALL").as_deref(),
        var("LC_MESSAGES").as_deref(),
        var("LANG").as_deref(),
    )
}

/// Idioma em uso: o da configuração quando é um dos disponíveis; `auto`
/// (o padrão) ou desconhecido segue o sistema.
#[must_use]
pub fn idioma_efetivo<'a>(configurado: &'a str, sistema: &'a str) -> &'a str {
    if disponiveis().contains(&configurado) {
        configurado
    } else {
        sistema
    }
}

/// Dicionário português → inglês da interface (`traducoes/en.toml`,
/// embutido no programa e lido uma vez).
pub(crate) fn dicionario_en() -> &'static std::collections::HashMap<String, String> {
    static DIC: std::sync::OnceLock<std::collections::HashMap<String, String>> =
        std::sync::OnceLock::new();
    DIC.get_or_init(|| {
        toml::from_str(include_str!("../traducoes/en.toml")).unwrap_or_default()
    })
}

/// Traduz o texto da interface para o idioma: em inglês, pelo dicionário;
/// sem entrada, ou em português, devolve o texto como está.
#[must_use]
pub fn tr_em(idioma: &str, texto: &str) -> String {
    if idioma == "en" {
        if let Some(t) = dicionario_en().get(texto) {
            return t.clone();
        }
    }
    texto.to_string()
}

/// Traduz para o idioma ativo da sessão.
#[must_use]
pub fn tr(texto: &str) -> String {
    tr_em(idioma_ativo(), texto)
}

/// Localidade da sessão (M26.2): um idioma por processo, thread-safe.
static SESSAO: std::sync::OnceLock<std::sync::Mutex<Localidade>> = std::sync::OnceLock::new();

fn sessao() -> &'static std::sync::Mutex<Localidade> {
    SESSAO.get_or_init(|| std::sync::Mutex::new(Localidade::nova()))
}

/// Idioma ativo da sessão.
#[must_use]
pub fn idioma_ativo() -> &'static str {
    // `&'static` é `Copy`: sai por valor, sem prender o guarda.
    sessao().lock().unwrap_or_else(|e| e.into_inner()).ativo
}

/// Ativa o idioma da sessão (`Ok(true)` trocou, `Ok(false)` já estava).
pub fn ativar_idioma(idioma: &str) -> Result<bool, String> {
    let mut guarda = sessao().lock().unwrap_or_else(|e| e.into_inner());
    if guarda.ativo == idioma {
        return Ok(false);
    }
    guarda.ativar(idioma)?;
    Ok(true)
}

#[cfg(test)]
mod testes {
    /// Idioma do sistema pelas variáveis do ambiente (na ordem do POSIX):
    /// português vira pt-BR; qualquer outro, ou nenhum, vira inglês.
    #[test]
    fn idioma_do_sistema_pelo_ambiente() {
        use super::idioma_do_sistema as sis;
        assert_eq!(sis(None, None, Some("pt_BR.UTF-8")), "pt-BR");
        assert_eq!(sis(None, None, Some("pt_PT.UTF-8")), "pt-BR");
        assert_eq!(sis(None, None, Some("en_US.UTF-8")), "en");
        assert_eq!(sis(None, None, Some("de_DE.UTF-8")), "en");
        assert_eq!(sis(Some("en_US.UTF-8"), None, Some("pt_BR.UTF-8")), "en", "LC_ALL manda");
        assert_eq!(sis(None, Some("pt_BR.UTF-8"), Some("en_US.UTF-8")), "pt-BR", "LC_MESSAGES antes de LANG");
        assert_eq!(sis(Some(""), None, Some("pt_BR.UTF-8")), "pt-BR", "vazio não conta");
        assert_eq!(sis(None, None, Some("C.UTF-8")), "en");
        assert_eq!(sis(None, None, None), "en");
    }

    /// A configuração escolhe; "auto" (o padrão) segue o sistema.
    #[test]
    fn idioma_efetivo_config_ou_sistema() {
        assert_eq!(super::idioma_efetivo("auto", "pt-BR"), "pt-BR");
        assert_eq!(super::idioma_efetivo("auto", "en"), "en");
        assert_eq!(super::idioma_efetivo("en", "pt-BR"), "en");
        assert_eq!(super::idioma_efetivo("pt-BR", "en"), "pt-BR");
        assert_eq!(super::idioma_efetivo("fr", "en"), "en", "desconhecido segue o sistema");
    }

    /// Tradução da interface: em inglês, pelo `traducoes/en.toml`; sem
    /// entrada, ou em português, o texto volta como está.
    #[test]
    fn traduz_pelo_dicionario_com_reserva() {
        assert_eq!(super::tr_em("en", "Páginas"), "Pages");
        assert_eq!(super::tr_em("en", "texto sem tradução"), "texto sem tradução");
        assert_eq!(super::tr_em("pt-BR", "Páginas"), "Páginas");
    }

    /// Trava: todo rótulo, grupo e seção do catálogo (`catalog/*.toml`) tem
    /// tradução: peça nova não aparece metade em português na Paleta.
    #[test]
    fn todo_rotulo_do_catalogo_tem_traducao() {
        let dic = super::dicionario_en();
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
        let mut faltam = Vec::new();
        for entrada in std::fs::read_dir(&pasta).expect("catalog") {
            let caminho = entrada.expect("entrada").path();
            if caminho.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            let valor: toml::Value = toml::from_str(&std::fs::read_to_string(&caminho).unwrap()).unwrap();
            let mut textos: Vec<String> = ["label", "group"]
                .iter()
                .filter_map(|k| valor.get(*k).and_then(|v| v.as_str()).map(str::to_string))
                .collect();
            for p in valor.get("propriedades").and_then(|v| v.as_array()).into_iter().flatten() {
                for k in ["rotulo", "secao"] {
                    if let Some(t) = p.get(k).and_then(|v| v.as_str()) {
                        textos.push(t.to_string());
                    }
                }
            }
            for t in textos {
                if !dic.contains_key(t.as_str()) {
                    faltam.push(format!("{}: {t}", caminho.file_name().unwrap().to_string_lossy()));
                }
            }
        }
        assert!(faltam.is_empty(), "sem tradução em traducoes/en.toml:\n{}", faltam.join("\n"));
    }

    /// Trava: todo `Idioma.tr("…")` dos QML tem tradução no `en.toml`, e o
    /// dicionário não tem chave nem valor vazio.
    #[test]
    fn todo_texto_marcado_tem_traducao() {
        let dic = super::dicionario_en();
        assert!(dic.iter().all(|(k, v)| !k.is_empty() && !v.trim().is_empty()));
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
        let mut faltam = Vec::new();
        for entrada in std::fs::read_dir(&pasta).expect("qml") {
            let caminho = entrada.expect("entrada").path();
            if caminho.extension().and_then(|e| e.to_str()) != Some("qml") {
                continue;
            }
            let texto = std::fs::read_to_string(&caminho).expect("lê");
            for pedaco in texto.split("Idioma.tr(\"").skip(1) {
                let Some(fim) = pedaco.find("\")") else { continue };
                let chave = pedaco[..fim].replace("\\\"", "\"");
                if !dic.contains_key(chave.as_str()) {
                    faltam.push(format!("{}: {chave}", caminho.file_name().unwrap().to_string_lossy()));
                }
            }
        }
        assert!(faltam.is_empty(), "sem tradução em traducoes/en.toml:\n{}", faltam.join("\n"));
    }

    /// M26.1: começa em pt-BR, ativa en, recusa desconhecido sem mudar.
    #[test]
    fn ativar_troca_e_recusa_sem_mudar() {
        let mut local = super::Localidade::nova();
        assert_eq!(local.ativo(), "pt-BR", "padrão");
        assert_eq!(super::disponiveis(), vec!["pt-BR", "en"]);
        local.ativar("en").expect("en vale");
        assert_eq!(local.ativo(), "en", "trocou");
        let e = local.ativar("fr").expect_err("fr não vale");
        assert_eq!(e, "idioma desconhecido (pt-BR|en): fr");
        assert_eq!(local.ativo(), "en", "recusa não muda");
    }

    /// M26.1: traduz no ativo, cai no padrão e devolve a chave.
    #[test]
    fn traduzir_cadeia_com_fallback() {
        let pt = super::Localidade::nova();
        assert_eq!(pt.traduzir("sem_avisos"), "Sem avisos.");
        let mut en = super::Localidade::nova();
        en.ativar("en").expect("en vale");
        assert_eq!(en.traduzir("sem_avisos"), "No alerts.");
        assert_eq!(en.traduzir("projetos_abertos"), "Open projects");
        // Fora dos dois catálogos: devolve a chave, nunca explode.
        assert_eq!(en.traduzir("chave_que_nao_existe"), "chave_que_nao_existe");
        assert_eq!(pt.traduzir("chave_que_nao_existe"), "chave_que_nao_existe");
    }

    /// M26.1: trava de simetria — toda chave vive nos dois idiomas.
    #[test]
    fn catalogos_completos_nos_dois_idiomas() {
        for idioma in super::disponiveis() {
            for (chave, _) in super::catalogo(idioma) {
                for outro in super::disponiveis() {
                    let texto = super::buscar(super::catalogo(outro), chave);
                    assert!(
                        texto.is_some_and(|t| !t.is_empty()),
                        "{chave} falta em {outro}"
                    );
                }
            }
        }
    }
}
