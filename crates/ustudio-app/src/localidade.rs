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
