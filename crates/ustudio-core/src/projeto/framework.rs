//! O framework do app (`manifest.json`) e o que deriva dele: a policy do AppArmor e o aviso por aparelho.

/// `framework` do `manifest.json` (`.in` como reserva; `$…` = ausente).
pub fn ler_framework(raiz: &std::path::Path) -> Option<String> {
    let do_arquivo = |nome: &str| {
        let texto = std::fs::read_to_string(raiz.join(nome)).ok()?;
        let json: serde_json::Value = serde_json::from_str(&texto).ok()?;
        json.get("framework")?.as_str().map(str::to_string)
    };
    do_arquivo("manifest.json")
        .or_else(|| do_arquivo("manifest.json.in"))
        .filter(|valor| !valor.starts_with('$'))
}

/// Grava o `framework` no `manifest.json` (seletor de versão do UT).
///
/// # Erros
///
/// Sem `manifest.json`, só com o modelo (`.in`, que é variável) ou sem a
/// linha do `framework`, recusa sem tocar o disco.
pub fn gravar_framework(raiz: &std::path::Path, framework: &str) -> Result<(), String> {
    let caminho = raiz.join("manifest.json");
    let texto = std::fs::read_to_string(&caminho).map_err(|_| {
        if raiz.join("manifest.json.in").is_file() {
            "versão no modelo (manifest.json.in): edite o modelo".to_string()
        } else {
            "sem manifest.json no projeto".to_string()
        }
    })?;
    let mut trocou = false;
    let saida: Vec<String> = texto
        .lines()
        .map(|linha| {
            // Só o valor entre aspas muda: recuo, espaços e a vírgula ficam.
            let valor = (!trocou)
                .then(|| linha.find("\"framework\""))
                .flatten()
                .and_then(|k| linha[k..].find(':').map(|d| k + d))
                .and_then(|d| linha[d..].find('"').map(|a| d + a + 1))
                .and_then(|ini| linha[ini..].find('"').map(|f| (ini, ini + f)));
            match valor {
                Some((ini, fim)) => {
                    trocou = true;
                    format!("{}{framework}{}", &linha[..ini], &linha[fim..])
                }
                None => linha.to_string(),
            }
        })
        .collect();
    if !trocou {
        return Err("manifest.json sem linha de framework".to_string());
    }
    std::fs::write(&caminho, saida.join("\n") + "\n")
        .map_err(|e| format!("gravar manifest.json: {e}"))?;
    alinhar_apparmor(raiz, framework)
}

/// `policy_version` que o clickable espera para o framework (um framework fora da tabela
/// usa a da versão mais antiga, como o `.apparmor` sempre usou).
#[must_use]
pub fn versao_politica(framework: &str) -> &'static str {
    crate::versoes_ut::do_framework(framework).unwrap_or(&crate::versoes_ut::VERSOES[1]).policy
}

/// Põe a `policy_version` do framework nos `.apparmor` da raiz; só o número
/// muda (variável de modelo como `$ENV{…}` vem entre aspas e fica).
fn alinhar_apparmor(raiz: &std::path::Path, framework: &str) -> Result<(), String> {
    let versao = versao_politica(framework);
    let Ok(itens) = std::fs::read_dir(raiz) else {
        return Ok(());
    };
    for caminho in itens.flatten().map(|e| e.path()) {
        if caminho.extension().is_none_or(|x| x != "apparmor") {
            continue;
        }
        let Ok(texto) = std::fs::read_to_string(&caminho) else {
            continue;
        };
        let novo: Vec<String> = texto
            .lines()
            .map(|linha| {
                let Some(d) = linha
                    .find("\"policy_version\"")
                    .and_then(|k| linha[k..].find(':').map(|d| k + d + 1))
                else {
                    return linha.to_string();
                };
                let resto = linha[d..].trim();
                let numero = resto.trim_end_matches(',');
                if numero.parse::<f64>().is_err() {
                    return linha.to_string();
                }
                format!("{} {versao}{}", &linha[..d], &resto[numero.len()..])
            })
            .collect();
        let novo = novo.join("\n") + "\n";
        if novo != texto {
            std::fs::write(&caminho, novo).map_err(|e| format!("gravar apparmor: {e}"))?;
        }
    }
    Ok(())
}

/// Avisa quando o aparelho não roda a versão do projeto (`None` = combina).
/// Tabela canônica em `dispositivos` (o `mimir` está "a confirmar" e combina).
#[must_use]
pub fn aviso_aparelho(aparelho: &str, framework: &str) -> Option<String> {
    let nome = crate::perfis::nome_aparelho(aparelho)?;
    // Framework fora da tabela: não há versão para comparar, então não há aviso.
    let versao = crate::versoes_ut::do_framework(framework)?.curta;
    if crate::perfis::combina(aparelho, versao) {
        None
    } else {
        Some(format!("{nome} não roda essa versão do UT"))
    }
}
