//! Tradução português → inglês: o dicionário (`traducoes/en.toml`, embutido) e as
//! duas formas de usar: o texto fixo da interface (`tr_em`) e a mensagem que o núcleo
//! monta com valores no meio (`msg_em`, que casa a frase com um molde `{}`). O app e a
//! CLI usam o mesmo motor; quem muda é só de onde vem o idioma.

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

/// Dicionário português → inglês da interface (`traducoes/en.toml`,
/// embutido no programa e lido uma vez).
pub fn dicionario_en() -> &'static std::collections::HashMap<String, String> {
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

pub fn traduzir_msg(texto: &str, profundidade: u8) -> String {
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
pub fn casar<'a>(molde: &str, texto: &'a str) -> Option<Vec<&'a str>> {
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

#[cfg(test)]
mod testes {
    use super::*;

    /// O que o assistente mostra durante o download chega em inglês também no caso comum
    /// (sem nova tentativa) e na imagem pronta; o molde exige texto em cada `{}`.
    #[test]
    fn detalhes_do_assistente_chegam_em_ingles() {
        assert_eq!(msg_em("en", "baixando 1427 MB de ~3.400 MB"), "downloading 1427 MB of ~3,400 MB");
        assert_eq!(msg_em("en", "baixando 1427 MB de ~3.400 MB (tentativa 2/5)"), "downloading 1427 MB of ~3,400 MB (attempt 2/5)");
        assert_eq!(msg_em("en", "noble pronta (5.6 GB)"), "noble ready (5.6 GB)");
        assert_eq!(msg_em("en", "KVM e QEMU ok, 61 GB livres"), "KVM and QEMU ok, 61 GB free");
        // Português não muda, e o que não tem tradução fica como está.
        assert_eq!(msg_em("pt-BR", "baixando 1427 MB de ~3.400 MB"), "baixando 1427 MB de ~3.400 MB");
        assert_eq!(msg_em("en", "texto sem tradução nenhuma"), "texto sem tradução nenhuma");
    }

    /// O idioma vem das variáveis do POSIX: português vira `pt-BR`, o resto `en`.
    #[test]
    fn idioma_do_sistema_pelo_posix() {
        assert_eq!(idioma_do_sistema(None, None, Some("pt_BR.UTF-8")), "pt-BR");
        assert_eq!(idioma_do_sistema(Some("en_US.UTF-8"), None, Some("pt_BR.UTF-8")), "en");
        assert_eq!(idioma_do_sistema(Some(""), None, Some("pt_BR.UTF-8")), "pt-BR");
        assert_eq!(idioma_do_sistema(None, None, None), "en");
    }
}
