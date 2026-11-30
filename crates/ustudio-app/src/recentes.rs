//! Projetos recentes (T1, #38): histórico dos últimos projetos abertos.
//!
//! Arquivo próprio (`~/.config/ustudio/recentes.toml`) para não mexer no
//! escritor manual do `config.toml` da T7. As regras moram aqui, puras e
//! travadas pelos testes; a ponte (`ponte_inicio.rs`) só coleta e formata.

/// Máximo de entradas (a mais antiga cai fora).
pub const MAXIMO: usize = 10;

/// Caminho do arquivo (`~/.config/ustudio/recentes.toml`).
pub fn caminho() -> Result<std::path::PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "sem HOME para os recentes".to_string())?;
    Ok(home.join(".config/ustudio/recentes.toml"))
}

/// Interpreta o texto (`[]` quando ausente, vazio ou ilegível).
pub fn carregar_de(texto: &str) -> Vec<String> {
    let valor: toml::Value = match toml::from_str(texto) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    match valor.get("recentes").and_then(|v| v.as_array()) {
        Some(lista) => lista
            .iter()
            .filter_map(|v| v.as_str())
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    }
}

/// Grava a lista (cria a pasta quando preciso).
pub fn salvar_em(arquivo: &std::path::Path, itens: &[String]) -> Result<(), String> {
    if let Some(pasta) = arquivo.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| format!("criar pasta: {e}"))?;
    }
    let corpo = itens
        .iter()
        .map(|i| format!("  {},", toml::Value::String(i.clone())))
        .collect::<Vec<_>>()
        .join("\n");
    let texto = format!(
        "# Projetos recentes do uStudio (gerado; ordem: mais novo primeiro).\nrecentes = [\n{corpo}\n]\n"
    );
    crate::sessao::gravar_atomico(arquivo, &texto).map_err(|e| format!("gravar recentes: {e}"))

}

/// Lê um arquivo de lista (`[]` quando ausente ou ilegível).
fn ler_de(arquivo: &std::path::Path) -> Vec<String> {
    match std::fs::read_to_string(arquivo) {
        Ok(texto) => carregar_de(&texto),
        Err(_) => Vec::new(),
    }
}

/// Lê o arquivo (`[]` quando ausente ou ilegível).
pub fn carregar() -> Vec<String> {
    match caminho() {
        Ok(arquivo) => ler_de(&arquivo),
        Err(_) => Vec::new(),
    }
}

/// Registra a abertura: vai para o frente, sem duplicar, limitado a MAXIMO.
pub fn tocar(item: &str) -> Vec<String> {
    match caminho() {
        Ok(arquivo) => tocar_em(&arquivo, item),
        Err(_) => vec![item.to_string()],
    }
}

/// Variante testável do `tocar` sobre o arquivo dado.
pub fn tocar_em(arquivo: &std::path::Path, item: &str) -> Vec<String> {
    // Um projeto, um cartão: `App/`, `./App` e links viram o mesmo caminho.
    let item = &std::fs::canonicalize(item)
        .map_or_else(|_| item.to_string(), |c| c.to_string_lossy().into_owned());
    let mut itens = ler_de(arquivo);
    itens.retain(|i| i != item);
    itens.insert(0, item.to_string());
    itens.truncate(MAXIMO);
    let _ = salvar_em(arquivo, &itens);
    itens
}

/// Tira um projeto da lista (o "remover da lista" do Início).
pub fn remover(item: &str) {
    if let Ok(arquivo) = caminho() {
        remover_em(&arquivo, item);
    }
    // A miniatura sai junto: ninguém mais a mostra.
    if let Some(mini) = miniatura(item) {
        let _ = std::fs::remove_file(mini);
    }
}

/// Variante testável do `remover` sobre o arquivo dado.
pub fn remover_em(arquivo: &std::path::Path, item: &str) {
    let mut itens = ler_de(arquivo);
    let antes = itens.len();
    itens.retain(|i| i != item);
    if itens.len() != antes {
        let _ = salvar_em(arquivo, &itens);
    }
}

/// Manda o projeto para a lixeira do sistema (`gio trash`, o padrão dos
/// desktops Linux: dá para restaurar) e tira dos recentes, com a miniatura.
///
/// # Erros
///
/// Recusa pasta que não é projeto (`clickable.yaml`), o projeto aberto no
/// canvas (`aberto`) e quando não há lixeira; nunca apaga de vez.
pub fn para_lixeira(caminho: &str, aberto: Option<&std::path::Path>) -> Result<(), String> {
    let raiz = std::fs::canonicalize(caminho).map_err(|_| format!("pasta não encontrada: {caminho}"))?;
    if !crate::projeto::tem_clickable(&raiz) {
        return Err("não é um projeto (sem clickable.yaml)".to_string());
    }
    if aberto.and_then(|a| std::fs::canonicalize(a).ok()).as_deref() == Some(raiz.as_path()) {
        return Err("o projeto está aberto no Designer: abra outro antes".to_string());
    }
    let saida = std::process::Command::new("gio")
        .arg("trash")
        .arg(&raiz)
        .output()
        .map_err(|_| "lixeira indisponível (falta o gio)".to_string())?;
    if !saida.status.success() {
        return Err(format!("não foi para a lixeira: {}", String::from_utf8_lossy(&saida.stderr).trim()));
    }
    remover(caminho);
    remover(&raiz.to_string_lossy());
    Ok(())
}

/// Quando o projeto foi mexido por último: a página mais nova, em qualquer
/// pasta dos QML (segundos desde 1970; 0 se não der para ler).
pub fn quando(caminho: &str) -> u64 {
    let qml = crate::projeto::raiz_qml(std::path::Path::new(caminho));
    crate::projeto::paginas_em(&qml)
        .into_iter()
        .filter_map(|(_, rel)| std::fs::metadata(qml.join(rel)).ok()?.modified().ok())
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .max()
        .unwrap_or(0)
}

/// Arquivo da miniatura do projeto (`~/.cache/ustudio/miniaturas/…png`).
pub fn miniatura(caminho: &str) -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME")?;
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map_or_else(|| std::path::PathBuf::from(home).join(".cache"), std::path::PathBuf::from);
    Some(cache.join("ustudio/miniaturas").join(format!("{}.png", caminho.trim_matches('/').replace('_', "__").replace('/', "_"))))
}

/// Nome de exibição (último componente; caminho cru quando vazio).
pub fn nome_de(caminho: &str) -> String {
    let limpo = caminho.trim_end_matches('/');
    if limpo.is_empty() {
        return String::new();
    }
    match limpo.rfind('/') {
        Some(i) => limpo[i + 1..].to_string(),
        None => limpo.to_string(),
    }
}

/// Vale como projeto: pasta existente (o `clickable.yaml` o abrir confere).
pub fn existe(caminho: &str) -> bool {
    !caminho.is_empty() && std::path::Path::new(caminho).is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arquivo isolado por teste.
    fn arquivo(nome: &str) -> std::path::PathBuf {
        let base =
            std::env::temp_dir().join(format!("ustudio-t1-recentes-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta do teste");
        base.join("recentes.toml")
    }

    /// Texto ilegível devolve lista vazia, sem pânico.
    #[test]
    fn caminho_com_caractere_estranho_volta_inteiro() {
        let base = std::env::temp_dir().join(format!("ustudio-rec-escape-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let arq = base.join("recentes.toml");
        let itens = vec!["/h/a\u{200b}b".to_string(), "/h/\"x\"".to_string(), "C:\\p".to_string()];
        salvar_em(&arq, &itens).expect("salva");
        assert_eq!(ler_de(&arq), itens);
        assert_eq!(std::fs::read_dir(&base).expect("lista").count(), 1, "sem temporário");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn texto_invalido_devolve_vazio() {
        assert!(carregar_de("não é toml {{{").is_empty());
        assert!(carregar_de("").is_empty());
        assert!(carregar_de("outra = 1\n").is_empty());
    }

    /// Inserir vai para a frente, sem duplicar, limitado ao máximo.
    #[test]
    fn tocar_move_para_frente_e_limita() {
        let arq = arquivo("frente");
        for i in 0..12 {
            tocar_em(&arq, &format!("/proj/app{i:02}"));
        }
        let itens = carregar_de(&std::fs::read_to_string(&arq).expect("gravou"));
        assert_eq!(itens.len(), MAXIMO);
        assert_eq!(itens[0], "/proj/app11");
        assert_eq!(itens[9], "/proj/app02");
        // Retocar move para a frente sem duplicar.
        tocar_em(&arq, "/proj/app05");
        let itens = carregar_de(&std::fs::read_to_string(&arq).expect("gravou"));
        assert_eq!(itens.len(), MAXIMO);
        assert_eq!(itens[0], "/proj/app05");
        assert_eq!(itens.iter().filter(|i| *i == "/proj/app05").count(), 1);
    }

    /// O mesmo projeto escrito de dois jeitos vira um cartão só.
    #[test]
    fn tocar_junta_o_mesmo_projeto() {
        let arq = arquivo("mesmo");
        let pasta = arq.with_file_name("App");
        std::fs::create_dir_all(&pasta).expect("pasta");
        let limpo = pasta.to_string_lossy().into_owned();
        tocar_em(&arq, &format!("{limpo}/"));
        let itens = tocar_em(&arq, &limpo);
        assert_eq!(itens.len(), 1, "{itens:?}");
    }

    /// A lixeira recusa o que não é projeto e o projeto aberto, sem tocar
    /// em nada; um projeto de verdade sai da pasta (vai para a lixeira).
    #[test]
    fn lixeira_recusa_e_move() {
        let base = arquivo("lixeira").with_file_name("");
        let solta = base.join("solta");
        std::fs::create_dir_all(&solta).expect("pasta");
        let e = para_lixeira(&solta.to_string_lossy(), None).expect_err("sem yaml");
        assert!(e.contains("clickable.yaml"), "{e}");
        assert!(solta.is_dir(), "pasta solta intacta");
        let projeto = base.join("Proj");
        std::fs::create_dir_all(&projeto).expect("projeto");
        std::fs::write(projeto.join("clickable.yaml"), "builder: pure\n").expect("yaml");
        let e = para_lixeira(&projeto.to_string_lossy(), Some(&projeto)).expect_err("aberto");
        assert!(e.contains("aberto"), "{e}");
        assert!(projeto.is_dir(), "aberto intacto");
        if std::process::Command::new("gio").arg("--version").output().is_err() {
            eprintln!("sem gio: parte da lixeira pulada");
            return;
        }
        // O gio não usa lixeira em /tmp: o teste vai para ~/.cache, com uma
        // lixeira própria (XDG_DATA_HOME) no mesmo disco, e apaga tudo no fim.
        let Some(casa) = std::env::var_os("HOME") else { return };
        let teste = std::path::PathBuf::from(casa).join(format!(".cache/ustudio-teste-lixeira-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&teste);
        let proj = teste.join("Proj");
        std::fs::create_dir_all(&proj).expect("projeto em casa");
        std::fs::write(proj.join("clickable.yaml"), "builder: pure\n").expect("yaml");
        let saida = std::process::Command::new("gio")
            .arg("trash")
            .arg(&proj)
            .env("XDG_DATA_HOME", teste.join("dados"))
            .output()
            .expect("gio");
        let ok = saida.status.success() && !proj.exists();
        let _ = std::fs::remove_dir_all(&teste);
        assert!(ok, "{}", String::from_utf8_lossy(&saida.stderr));
    }

    /// Remover tira só o item pedido; o que não está na lista não muda nada.
    #[test]
    fn remover_tira_so_o_pedido() {
        let arq = arquivo("remover");
        salvar_em(&arq, &["/a/Um".to_string(), "/b/Dois".to_string()]).expect("salva");
        remover_em(&arq, "/a/Um");
        remover_em(&arq, "/nao/esta");
        let itens = carregar_de(&std::fs::read_to_string(&arq).expect("lê"));
        assert_eq!(itens, vec!["/b/Dois".to_string()]);
    }

    /// Cada projeto tem a sua miniatura; projeto sem páginas não tem data.
    #[test]
    fn miniatura_e_quando() {
        let um = miniatura("/casa/eu/Um").expect("caminho");
        assert!(um.ends_with("ustudio/miniaturas/casa_eu_Um.png"), "{um:?}");
        assert_ne!(Some(um), miniatura("/casa/eu/Dois"));
        assert_ne!(miniatura("/a/b_c"), miniatura("/a_b/c"), "nomes não colidem");
        assert_eq!(quando("/nao/existe"), 0);
        let base = arquivo("quando");
        let paginas = base.with_file_name("qml/pages");
        std::fs::create_dir_all(&paginas).expect("pasta");
        std::fs::write(paginas.join("A.qml"), "x").expect("grava");
        assert!(quando(&base.parent().expect("pai").to_string_lossy()) > 0);
    }

    /// Grava e relê byte a byte.
    #[test]
    fn roundtrip_grava_e_le() {
        let arq = arquivo("roundtrip");
        salvar_em(&arq, &["/a/Um".to_string(), "/b/Dois".to_string()]).expect("salva");
        let texto = std::fs::read_to_string(&arq).expect("lê");
        assert_eq!(
            carregar_de(&texto),
            vec!["/a/Um".to_string(), "/b/Dois".to_string()]
        );
    }

    /// Nome é o último componente; `~` e barra final não quebram.
    #[test]
    fn nome_da_pasta() {
        assert_eq!(nome_de("/casa/MeuApp"), "MeuApp");
        assert_eq!(nome_de("/casa/MeuApp/"), "MeuApp");
        assert_eq!(nome_de("MeuApp"), "MeuApp");
        assert_eq!(nome_de(""), "");
    }

    /// Existe só para pasta de verdade.
    #[test]
    fn existe_so_pasta() {
        let arq = arquivo("existe");
        let base = arq.parent().expect("pasta");
        let pasta = base.join("aqui");
        std::fs::create_dir_all(&pasta).expect("cria");
        assert!(existe(&pasta.to_string_lossy()));
        assert!(!existe(&base.join("sumiu").to_string_lossy()));
        assert!(!existe(""));
    }
}
