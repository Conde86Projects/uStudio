//! A navegação de um handler no formato que o uStudio escreve (Mapa): uma instrução por linha,
//! sozinha ou sob um `if (variavel)` / `else` de uma linha. O que sair desse formato (expressão livre,
//! chaves, `else if`) é escrita à mão: o Mapa continua lendo os `push`, mas sem condição.

/// Uma instrução de navegação.
#[derive(Debug, Clone, PartialEq)]
pub enum Nav {
    /// `pageStack.push(Qt.resolvedUrl("X.qml"))`.
    Push(String),
    /// `pageStack.pop()`.
    Pop,
    /// `pageStack.pop(); pageStack.push(Qt.resolvedUrl("X.qml"))` (o Lomiri não tem `replace`).
    Trocar(String),
}

impl Nav {
    /// `voltar`, `trocar:X.qml` ou `X.qml` (o destino que o Mapa e o painel de Ações usam).
    #[must_use]
    pub fn de_token(token: &str) -> Self {
        if token == "voltar" {
            Self::Pop
        } else if let Some(d) = token.strip_prefix("trocar:") {
            Self::Trocar(d.to_string())
        } else {
            Self::Push(token.to_string())
        }
    }

    /// O inverso de [`Nav::de_token`].
    #[must_use]
    pub fn token(&self) -> String {
        match self {
            Self::Push(d) => d.clone(),
            Self::Pop => "voltar".to_string(),
            Self::Trocar(d) => format!("trocar:{d}"),
        }
    }

    /// O código da instrução, solta no handler.
    #[must_use]
    pub fn codigo(&self) -> String {
        match self {
            Self::Push(d) => format!("pageStack.push(Qt.resolvedUrl(\"{d}\"))"),
            Self::Pop => "pageStack.pop()".to_string(),
            Self::Trocar(d) => format!("pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"{d}\"))"),
        }
    }

    /// O código sob `if`/`else`: a troca leva chaves (duas instruções), as outras não.
    #[must_use]
    pub fn codigo_no_ramo(&self) -> String {
        match self {
            Self::Trocar(_) => format!("{{ {} }}", self.codigo()),
            _ => self.codigo(),
        }
    }
}

/// `if (logado)` (`valor` verdadeiro) ou `if (!logado)` (falso).
#[derive(Debug, Clone, PartialEq)]
pub struct Condicao {
    pub variavel: String,
    pub valor: bool,
}

impl Condicao {
    /// Como se escreve no código e no Mapa: `logado` ou `!logado`.
    #[must_use]
    pub fn texto(&self) -> String {
        format!("{}{}", if self.valor { "" } else { "!" }, self.variavel)
    }

    /// Lê `logado` ou `!logado` (só um identificador, nada de expressão); a variável do app leva
    /// o prefixo: `AppVars.logado`.
    #[must_use]
    pub fn de_texto(texto: &str) -> Option<Self> {
        let t = texto.trim();
        let (valor, nome) = t.strip_prefix('!').map_or((true, t), |r| (false, r.trim_start()));
        let simples = nome.strip_prefix("AppVars.").unwrap_or(nome);
        let mut chars = simples.chars();
        let primeiro = chars.next()?;
        let ok = (primeiro.is_ascii_alphabetic() || primeiro == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        (ok && !matches!(simples, "true" | "false" | "null" | "undefined")).then(|| Self { variavel: nome.to_string(), valor })
    }
}

/// Uma navegação que só acontece num ramo do `if`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ramo {
    pub condicao: Condicao,
    /// `true` = a linha do `else` (roda quando a condição **não** vale).
    pub senao: bool,
    pub nav: Nav,
}

/// O destino de uma linha que é só `pageStack.push(Qt.resolvedUrl("X.qml"))`
/// (ou `pageStack.push("X.qml")`), com `;` opcional.
#[must_use]
pub fn destino_do_push(linha: &str) -> Option<String> {
    let limpa = linha.trim().trim_end_matches(';').trim();
    let args = limpa.strip_prefix("pageStack.push(")?.strip_suffix(')')?.trim();
    let args = match args.strip_prefix("Qt.resolvedUrl(") {
        Some(resto) => resto.strip_suffix(')')?.trim(),
        None => args,
    };
    let nome = args.strip_prefix('"')?.strip_suffix('"')?;
    (!nome.contains('"') && nome.ends_with(".qml")).then(|| nome.to_string())
}

/// A navegação de uma linha, só no formato do uStudio (`None` = não é, ou foi escrita à mão).
#[must_use]
pub fn navegacao_da_linha(linha: &str) -> Option<Nav> {
    let limpa = linha.trim().trim_end_matches(';').trim();
    if limpa == "pageStack.pop()" {
        return Some(Nav::Pop);
    }
    if let Some(resto) = limpa.strip_prefix("pageStack.pop();") {
        return destino_do_push(resto).map(Nav::Trocar);
    }
    destino_do_push(limpa).map(Nav::Push)
}

/// A navegação de um ramo. A troca tem duas instruções, então precisa de chaves na mesma linha
/// (`if (v) { pageStack.pop(); pageStack.push(…) }`): sem elas o `else` seguinte não compila. Push e
/// pop não levam chaves; qualquer outra combinação é escrita à mão.
fn nav_do_ramo(texto: &str) -> Option<Nav> {
    let t = texto.trim();
    match t.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
        Some(dentro) => navegacao_da_linha(dentro).filter(|n| matches!(n, Nav::Trocar(_))),
        None => navegacao_da_linha(t).filter(|n| !matches!(n, Nav::Trocar(_))),
    }
}

/// `if (logado) <navegação>` numa linha só.
#[must_use]
pub fn se_da_linha(linha: &str) -> Option<(Condicao, Nav)> {
    let resto = linha.trim().strip_prefix("if")?.trim_start().strip_prefix('(')?;
    let (cond, nav) = resto.split_once(')')?;
    Some((Condicao::de_texto(cond)?, nav_do_ramo(nav)?))
}

/// `else <navegação>` numa linha só.
#[must_use]
pub fn senao_da_linha(linha: &str) -> Option<Nav> {
    let resto = linha.trim().strip_prefix("else")?;
    // `else if`, `elsewhere()`: não é o formato.
    resto.starts_with(char::is_whitespace).then(|| nav_do_ramo(resto)).flatten()
}

/// Separa o handler em ramos no formato do uStudio e o resto do código (o que não foi lido como
/// ramo, inclusive `if` escrito à mão). `corpo` é o handler, com ou sem as chaves de fora. Só vale
/// no nível de fora: `if` dentro de chaves é escrito à mão.
#[must_use]
pub fn ramos_do_handler(corpo: &str) -> (Vec<Ramo>, String) {
    let sem_comentarios: Vec<&str> = corpo.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
    let aparado = sem_comentarios.join("\n");
    let aparado = aparado.trim();
    let interno = if aparado.starts_with('{') && aparado.ends_with('}') { &aparado[1..aparado.len() - 1] } else { aparado };
    let linhas: Vec<&str> = interno.lines().filter(|l| !l.trim().is_empty()).collect();
    let (mut ramos, mut resto) = (Vec::new(), Vec::new());
    let mut profundidade: i32 = 0;
    let mut i = 0;
    while i < linhas.len() {
        let linha = linhas[i];
        if profundidade == 0 {
            if let Some((condicao, nav)) = se_da_linha(linha) {
                ramos.push(Ramo { condicao: condicao.clone(), senao: false, nav });
                i += 1;
                if let Some(nav) = linhas.get(i).and_then(|l| senao_da_linha(l)) {
                    ramos.push(Ramo { condicao, senao: true, nav });
                    i += 1;
                }
                continue;
            }
        }
        profundidade += linha.matches('{').count() as i32 - linha.matches('}').count() as i32;
        resto.push(linha);
        i += 1;
    }
    (ramos, resto.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push(d: &str) -> Nav {
        Nav::Push(d.to_string())
    }

    #[test]
    fn condicao_aceita_variavel_do_app_com_prefixo() {
        let c = Condicao::de_texto("!AppVars.logado").expect("do app");
        assert_eq!((c.variavel.as_str(), c.valor, c.texto().as_str()), ("AppVars.logado", false, "!AppVars.logado"));
        assert!(Condicao::de_texto("AppVars.true").is_none() && Condicao::de_texto("AppVars.a.b").is_none() && Condicao::de_texto("Outro.x").is_none());
        let (r, _) = ramos_do_handler("if (AppVars.logado) pageStack.pop()");
        assert_eq!(r[0].condicao.variavel, "AppVars.logado");
    }

    #[test]
    fn le_se_e_senao_com_push_pop_e_troca() {
        let (r, resto) = ramos_do_handler("{\n  console.log(1)\n  if (logado) pageStack.push(Qt.resolvedUrl(\"Home.qml\"))\n  else pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))\n}");
        assert_eq!(resto, "  console.log(1)");
        let c = Condicao { variavel: "logado".into(), valor: true };
        assert_eq!(r, vec![Ramo { condicao: c.clone(), senao: false, nav: push("Home.qml") }, Ramo { condicao: c, senao: true, nav: push("Erro.qml") }]);
        let (r, _) = ramos_do_handler("if (!logado) pageStack.pop()\nelse { pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"Home.qml\")) }");
        assert_eq!(r[0], Ramo { condicao: Condicao { variavel: "logado".into(), valor: false }, senao: false, nav: Nav::Pop });
        assert_eq!(r[1].nav, Nav::Trocar("Home.qml".into()));
        assert!(r[1].senao && r[1].condicao.texto() == "!logado");
    }

    #[test]
    fn if_sem_senao_e_senao_solto() {
        let (r, resto) = ramos_do_handler("if (ok) pageStack.push(Qt.resolvedUrl(\"A.qml\"));");
        assert_eq!((r.len(), resto.as_str()), (1, ""));
        let (r, resto) = ramos_do_handler("else pageStack.pop()");
        assert!(r.is_empty() && resto == "else pageStack.pop()", "else sem if fica no resto: {resto}");
    }

    #[test]
    fn escrito_a_mao_fica_no_resto() {
        for codigo in [
            "if (a && b) pageStack.push(Qt.resolvedUrl(\"A.qml\"))",
            "if (a > 3) pageStack.push(Qt.resolvedUrl(\"A.qml\"))",
            "if (a) { pageStack.push(Qt.resolvedUrl(\"A.qml\")) }",
            "if (a) pageStack.push(Qt.resolvedUrl(\"A.qml\")); outra()",
            "if (true) pageStack.pop()",
            // Sem chaves a troca são duas instruções (a segunda sai do `if`); com chaves o push puro também é à mão.
            "if (a) pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"A.qml\"))",
            "if (a) { pageStack.push(Qt.resolvedUrl(\"A.qml\")) }",
        ] {
            let (r, resto) = ramos_do_handler(codigo);
            assert!(r.is_empty() && resto == codigo, "{codigo}: {r:?}");
        }
        // `else if` não vira senão; o `if` de cima segue lido.
        let (r, resto) = ramos_do_handler("if (a) pageStack.pop()\nelse if (b) pageStack.pop()");
        assert_eq!((r.len(), resto.as_str()), (1, "else if (b) pageStack.pop()"));
        // `if` dentro de chaves (função, bloco): só o nível de fora vale.
        let (r, _) = ramos_do_handler("function f() {\n  if (a) pageStack.pop()\n}");
        assert!(r.is_empty());
    }
}
