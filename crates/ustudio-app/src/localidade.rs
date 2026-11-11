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
    format!(
        "idioma desconhecido ({}): {idioma}",
        disponiveis().join("|")
    )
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
        Self {
            ativo: IDIOMA_PADRAO,
        }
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
    catalogo.iter().find(|(k, _)| *k == chave).map(|(_, v)| *v)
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
    DIC.get_or_init(|| toml::from_str(include_str!("../traducoes/en.toml")).unwrap_or_default())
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

/// Traduz uma mensagem que o núcleo montou (erro, aviso, estado) para mostrar
/// na tela. O protocolo entre QML e núcleo continua em português: só a
/// exibição passa por aqui.
#[must_use]
pub fn msg_em(idioma: &str, texto: &str) -> String {
    if idioma != "en" {
        return texto.to_string();
    }
    traduzir_msg(texto, 0)
}

/// Traduz a mensagem para o idioma ativo da sessão.
#[must_use]
pub fn msg(texto: &str) -> String {
    msg_em(idioma_ativo(), texto)
}

fn traduzir_msg(texto: &str, profundidade: u8) -> String {
    let dic = dicionario_en();
    if let Some(t) = dic.get(texto) {
        return t.clone();
    }
    if profundidade > 4 || texto.is_empty() {
        return texto.to_string();
    }
    if texto.contains('\n') {
        return texto
            .split('\n')
            .map(|l| traduzir_msg(l, profundidade + 1))
            .collect::<Vec<_>>()
            .join("\n");
    }
    if let Some(resto) = texto.strip_prefix("erro: ") {
        return format!("error: {}", traduzir_msg(resto, profundidade + 1));
    }
    // O molde com mais texto fixo ganha ("nome inválido: {}" antes de
    // "{} inválido: {}").
    let mut melhor: Option<(usize, &str, Vec<&str>)> = None;
    for (molde, ingles) in dic.iter().filter(|(k, _)| k.contains("{}")) {
        if let Some(partes) = casar(molde, texto) {
            let fixo = molde.len() - 2 * partes.len();
            if melhor.as_ref().is_none_or(|(f, _, _)| fixo > *f) {
                melhor = Some((fixo, ingles, partes));
            }
        }
    }
    let Some((_, ingles, partes)) = melhor else {
        return texto.to_string();
    };
    let mut saida = String::new();
    let mut resto = ingles;
    for p in partes {
        let Some(i) = resto.find("{}") else { break };
        saida.push_str(&resto[..i]);
        saida.push_str(&traduzir_msg(p, profundidade + 1));
        resto = &resto[i + 2..];
    }
    saida.push_str(resto);
    saida
}

/// Encaixa o texto no molde com `{}`: devolve o que ocupa cada `{}`
/// (nunca vazio), ou `None`.
fn casar<'a>(molde: &str, texto: &'a str) -> Option<Vec<&'a str>> {
    let fixos: Vec<&str> = molde.split("{}").collect();
    let mut resto = texto.strip_prefix(fixos[0])?;
    let mut saida = Vec::new();
    for (i, fixo) in fixos.iter().enumerate().skip(1) {
        let ultimo = i == fixos.len() - 1;
        let fim = if ultimo {
            if !resto.ends_with(fixo) {
                return None;
            }
            resto.len() - fixo.len()
        } else {
            resto.get(1..)?.find(fixo)? + 1
        };
        if fim == 0 {
            return None;
        }
        saida.push(&resto[..fim]);
        resto = &resto[fim + fixo.len()..];
    }
    Some(saida)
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
        assert_eq!(
            sis(Some("en_US.UTF-8"), None, Some("pt_BR.UTF-8")),
            "en",
            "LC_ALL manda"
        );
        assert_eq!(
            sis(None, Some("pt_BR.UTF-8"), Some("en_US.UTF-8")),
            "pt-BR",
            "LC_MESSAGES antes de LANG"
        );
        assert_eq!(
            sis(Some(""), None, Some("pt_BR.UTF-8")),
            "pt-BR",
            "vazio não conta"
        );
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
        assert_eq!(
            super::idioma_efetivo("fr", "en"),
            "en",
            "desconhecido segue o sistema"
        );
    }

    /// Tradução da interface: em inglês, pelo `traducoes/en.toml`; sem
    /// entrada, ou em português, o texto volta como está.
    #[test]
    fn traduz_pelo_dicionario_com_reserva() {
        assert_eq!(super::tr_em("en", "Páginas"), "Pages");
        assert_eq!(
            super::tr_em("en", "texto sem tradução"),
            "texto sem tradução"
        );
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
            let valor: toml::Value =
                toml::from_str(&std::fs::read_to_string(&caminho).unwrap()).unwrap();
            let mut textos: Vec<String> = ["label", "group"]
                .iter()
                .filter_map(|k| valor.get(*k).and_then(|v| v.as_str()).map(str::to_string))
                .collect();
            for p in valor
                .get("propriedades")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
            {
                for k in ["rotulo", "secao"] {
                    if let Some(t) = p.get(k).and_then(|v| v.as_str()) {
                        textos.push(t.to_string());
                    }
                }
            }
            for t in textos {
                if !dic.contains_key(t.as_str()) {
                    faltam.push(format!(
                        "{}: {t}",
                        caminho.file_name().unwrap().to_string_lossy()
                    ));
                }
            }
        }
        assert!(
            faltam.is_empty(),
            "sem tradução em traducoes/en.toml:\n{}",
            faltam.join("\n")
        );
    }

    /// Trava: todo `Idioma.tr("…")` dos QML tem tradução no `en.toml`, e o
    /// dicionário não tem chave nem valor vazio.
    #[test]
    fn todo_texto_marcado_tem_traducao() {
        let dic = super::dicionario_en();
        assert!(dic
            .iter()
            .all(|(k, v)| !k.is_empty() && !v.trim().is_empty()));
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
        let mut faltam = Vec::new();
        for entrada in std::fs::read_dir(&pasta).expect("qml") {
            let caminho = entrada.expect("entrada").path();
            if caminho.extension().and_then(|e| e.to_str()) != Some("qml") {
                continue;
            }
            let texto = std::fs::read_to_string(&caminho).expect("lê");
            for pedaco in texto.split("Idioma.tr(\"").skip(1) {
                let Some(fim) = pedaco.find("\")") else {
                    continue;
                };
                let chave = pedaco[..fim].replace("\\\"", "\"");
                if !dic.contains_key(chave.as_str()) {
                    faltam.push(format!(
                        "{}: {chave}",
                        caminho.file_name().unwrap().to_string_lossy()
                    ));
                }
            }
        }
        assert!(
            faltam.is_empty(),
            "sem tradução em traducoes/en.toml:\n{}",
            faltam.join("\n")
        );
    }

    /// Mensagem do núcleo na tela: frase exata, prefixo "erro: " e moldes
    /// com `{}` (o que entra no `{}` também é traduzido); em português, ou
    /// sem molde, volta como está.
    #[test]
    fn traduz_mensagem_do_nucleo_por_molde() {
        use super::msg_em as msg;
        assert_eq!(
            msg("en", "erro: sessão de edição ausente"),
            "error: edit session missing"
        );
        assert_eq!(
            msg("en", "pasta não encontrada: /tmp/x"),
            "folder not found: /tmp/x"
        );
        assert_eq!(
            msg("en", "erro: pasta não encontrada: /tmp/x"),
            "error: folder not found: /tmp/x"
        );
        assert_eq!(
            msg("en", "fp5 está parado: ligue para ver a tela"),
            "fp5 is stopped: start it to see the screen"
        );
        assert_eq!(
            msg("en", "erro: saiu cedo (código 2): sem saída"),
            "error: exited early (code 2): no output",
            "o argumento também é traduzido"
        );
        assert_eq!(
            msg("en", "algo que ninguém traduziu"),
            "algo que ninguém traduziu"
        );
        assert_eq!(
            msg("pt-BR", "erro: sessão de edição ausente"),
            "erro: sessão de edição ausente"
        );
        assert_eq!(
            msg("en", "linha 1\nSem avisos."),
            "linha 1\nNo alerts.",
            "linha a linha"
        );
    }

    /// Frases do núcleo que não vão para a tela: protocolo com o QML,
    /// título da janela do zenity e código gerado para o app da pessoa.
    const NUCLEO_NAO_E_TELA: &[&str] = &[
        "projeto-{}|{}|ok|{} nós · {} passos|", "--title=Abrir projeto",
        "Teto de histórico: {} passos (teto {})",
        "CREATE TABLE IF NOT EXISTS outbox_{} (id INTEGER PRIMARY KEY AUTOINCREMENT, criado_em INTEGER NOT NULL, carga TEXT NOT NULL);",
        "{} <{}@example.com>",
    ];

    /// Trava: toda frase em português que o núcleo monta (fora dos testes)
    /// tem molde no `en.toml` (`{nome}` vira `{}`; o "erro: " do começo a
    /// tela traduz sozinha). Mensagem nova sem tradução reprova aqui.
    #[test]
    fn toda_mensagem_do_nucleo_tem_traducao() {
        let dic = super::dicionario_en();
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut arquivos = Vec::new();
        for pasta in ["crates/ustudio-app/src", "crates/ustudio-core/src"] {
            let mut pilha = vec![raiz.join(pasta)];
            while let Some(p) = pilha.pop() {
                for e in std::fs::read_dir(&p).unwrap() {
                    let c = e.unwrap().path();
                    if c.is_dir() {
                        pilha.push(c);
                    } else if c.extension().is_some_and(|x| x == "rs")
                        && !c.ends_with("stage/tests.rs")
                    {
                        arquivos.push(c);
                    }
                }
            }
        }
        arquivos.sort();
        let palavras = [
            "sem",
            "não",
            "erro",
            "falta",
            "arquivo",
            "página",
            "peça",
            "dispositivo",
            "projeto",
            "imagem",
            "nenhum",
            "nenhuma",
            "use",
            "dê",
            "escolha",
            "de",
            "do",
            "da",
            "em",
            "para",
            "com",
            "fora",
            "ausente",
            "ou",
            "mas",
            "ao",
            "pelo",
            "pela",
            "um",
            "uma",
            "os",
            "as",
            "já",
            "ainda",
            "precisa",
            "vazio",
            "vazia",
            // Verbos e sobras que escaparam (gitlab #5: "nada rodando no
            // momento" saía em português).
            "nada",
            "na",
            "criar",
            "gravar",
            "ler",
            "abrir",
            "apagar",
            "baixar",
            "desconhecido",
            "desconhecida",
            "inexistente",
            "rodando",
            "falhou",
            "esperar",
            "instalado",
            "parado",
        ];
        let mut faltam = Vec::new();
        for c in arquivos {
            let texto = std::fs::read_to_string(&c).unwrap();
            for (n, linha) in fora_dos_testes(&texto) {
                if linha.trim_start().starts_with("//") {
                    continue;
                }
                for (bruto, _) in literais(linha) {
                    if !bruto.contains(' ') || bruto.contains("\\n") || bruto.contains("objectName")
                    {
                        continue;
                    }
                    let pt = bruto.chars().any(|ch| !ch.is_ascii() && ch.is_alphabetic())
                        || bruto
                            .split(|ch: char| !ch.is_alphabetic())
                            .any(|w| palavras.contains(&w.to_lowercase().as_str()));
                    if !pt {
                        continue;
                    }
                    let molde = normalizar_molde(&bruto);
                    let molde = molde.strip_prefix("erro: ").unwrap_or(&molde).to_string();
                    if molde.is_empty()
                        || molde == "{}"
                        || NUCLEO_NAO_E_TELA.contains(&molde.as_str())
                    {
                        continue;
                    }
                    if !dic.contains_key(molde.as_str()) {
                        let nome = c.strip_prefix(&raiz).unwrap_or(&c).display().to_string();
                        faltam.push(format!("{nome}:{}: {molde}", n + 1));
                    }
                }
            }
        }
        assert!(
            faltam.is_empty(),
            "{} mensagens sem tradução:\n{}",
            faltam.len(),
            faltam.join("\n")
        );
    }

    /// Linhas (com o número, a partir de 0) fora dos itens marcados com
    /// `#[cfg(test)]`: pula só o item seguinte (módulo, função ou `use`),
    /// contando chaves, e não o resto do arquivo.
    fn fora_dos_testes(texto: &str) -> Vec<(usize, &str)> {
        let mut saida = Vec::new();
        let mut pulando = false;
        let mut nivel: i64 = 0;
        let mut abriu = false;
        for (n, linha) in texto.lines().enumerate() {
            if linha.trim() == "#[cfg(test)]" {
                pulando = true;
                nivel = 0;
                abriu = false;
                continue;
            }
            if pulando {
                for ch in linha.chars() {
                    match ch {
                        '{' => {
                            nivel += 1;
                            abriu = true;
                        }
                        '}' => nivel -= 1,
                        _ => {}
                    }
                }
                let item_de_uma_linha = !abriu && linha.trim_end().ends_with(';');
                if (abriu && nivel <= 0) || item_de_uma_linha {
                    pulando = false;
                }
                continue;
            }
            saida.push((n, linha));
        }
        saida
    }

    /// `{nome}`, `{0}` e `{:?}` viram `{}`; `{{`/`}}` viram chaves.
    fn normalizar_molde(texto: &str) -> String {
        let mut saida = String::new();
        let mut chars = texto.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' if chars.peek() == Some(&'{') => {
                    chars.next();
                    saida.push('{');
                }
                '}' if chars.peek() == Some(&'}') => {
                    chars.next();
                    saida.push('}');
                }
                '{' => {
                    for p in chars.by_ref() {
                        if p == '}' {
                            break;
                        }
                    }
                    saida.push_str("{}");
                }
                _ => saida.push(c),
            }
        }
        saida
    }

    /// Textos dos QML que parecem frase mas são código (comparação com o
    /// que o núcleo devolve, nomes da API, formatos); nunca aparecem.
    const NAO_SAO_TEXTO: &[&str] = &[
        "erro: ",
        "erro ",
        "erro: sem ",
        "(sem id)",
        " (sem id)",
        "fechou|",
        "pronto|",
        "erro-sintaxe|",
        "mudou ",
        "do tema",
        "Qt.rgba(0, 0, 0, 0)",
        "sem-nativo",
        "yyyyMMdd-hhmmss",
        "dd/MM/yyyy",
        "hh:mm",
        "text/uri-list",
        "qml/pages/",
        "Lomiri.Components.Themes.",
        "Theme.",
        "LomiriColors.",
        "theme-default",
        "destino-quebrado",
        "~/uStudio/",
        "Ctrl+K",
        "Ctrl+J",
        // Unidades iguais nos dois idiomas; "Ação" é o texto que vai para o
        // app da pessoa (conteúdo dela, não da interface).
        " GB",
        " MB",
        "Ação",
        "  ·  Theme.",
    ];

    /// Parece texto para gente ler: tem letra e (espaço, acento ou
    /// maiúscula no começo), e não é nome da API (`Text.WordWrap`), opção
    /// de linha de comando, chave=valor ou caminho.
    fn parece_texto(t: &str) -> bool {
        let letras = t.chars().filter(|c| c.is_alphabetic()).count();
        if letras < 2 || NAO_SAO_TEXTO.contains(&t) {
            return false;
        }
        let api = t.split('.').count() > 1
            && t.split('.')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()));
        let codigo = api
            || t.starts_with("--")
            || t.starts_with("qrc:")
            || t.starts_with("file:")
            || t.starts_with("http")
            || t.starts_with('#')
            || (t.contains('=') && !t.contains(' '))
            || t.contains("/") && !t.contains(' ');
        if codigo {
            return false;
        }
        t.contains(' ')
            || t.chars().any(|c| !c.is_ascii() && c.is_alphabetic())
            || t.chars().next().is_some_and(char::is_uppercase)
    }

    /// Trava: nenhum texto em português sobra nos QML. Todo literal que
    /// parece frase (fora de comentário, `print` e `console`) é chave do
    /// `en.toml`: ou está em `Idioma.tr`, ou é nome de opção que a tela
    /// traduz ao mostrar (Escolha, Seletor). Frase montada com pedaços usa
    /// `Idioma.tr("… %1 …").arg(x)`, nunca pedaço solto.
    #[test]
    fn nenhum_texto_dos_qml_sem_traducao() {
        let dic = super::dicionario_en();
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
        let mut faltam = Vec::new();
        let mut arquivos: Vec<_> = std::fs::read_dir(&pasta)
            .expect("qml")
            .map(|e| e.unwrap().path())
            .collect();
        arquivos.sort();
        for caminho in arquivos {
            if caminho.extension().and_then(|e| e.to_str()) != Some("qml") {
                continue;
            }
            let nome = caminho.file_name().unwrap().to_string_lossy().to_string();
            for (n, linha) in std::fs::read_to_string(&caminho)
                .unwrap()
                .lines()
                .enumerate()
            {
                let l = linha.trim_start();
                if l.starts_with("//")
                    || l.starts_with("import ")
                    || l.contains("print(")
                    || l.contains("console.")
                    || l.contains("objectName")
                {
                    continue;
                }
                for (t, marcado) in literais(linha) {
                    // Palavra solta sem acento fora de `Idioma.tr` é código
                    // (estado do núcleo, tipo QML); frase sempre conta.
                    let frase =
                        t.contains(' ') || t.chars().any(|c| !c.is_ascii() && c.is_alphabetic());
                    if (marcado || frase) && parece_texto(&t) && !dic.contains_key(t.as_str()) {
                        faltam.push(format!("{nome}:{}: {t}", n + 1));
                    }
                }
            }
        }
        assert!(
            faltam.is_empty(),
            "{} textos sem tradução:\n{}",
            faltam.len(),
            faltam.join("\n")
        );
    }

    /// Literais "…" de uma linha (sem os de comentário no fim da linha), e
    /// se cada um está logo dentro de `Idioma.tr(`.
    fn literais(linha: &str) -> Vec<(String, bool)> {
        let mut saida = Vec::new();
        let mut atual = String::new();
        let mut dentro = false;
        let mut marcado = false;
        let mut antes = String::new();
        let mut chars = linha.chars().peekable();
        while let Some(c) = chars.next() {
            if dentro {
                match c {
                    '\\' => {
                        if let Some(p) = chars.next() {
                            // `\"` e `\\` como ficam em tempo de execução.
                            if p == '"' || p == '\\' {
                                atual.push(p)
                            } else {
                                atual.push('\\');
                                atual.push(p)
                            }
                        }
                    }
                    '"' => {
                        dentro = false;
                        saida.push((std::mem::take(&mut atual), marcado));
                    }
                    _ => atual.push(c),
                }
            } else if c == '\'' {
                // '"' do JavaScript: pula o literal entre aspas simples.
                for p in chars.by_ref() {
                    if p == '\'' {
                        break;
                    }
                }
            } else if c == '"' {
                dentro = true;
                marcado = antes.trim_end().ends_with("Idioma.tr(");
            } else if c == '/' && chars.peek() == Some(&'/') {
                break;
            } else {
                antes.push(c);
            }
        }
        saida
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
