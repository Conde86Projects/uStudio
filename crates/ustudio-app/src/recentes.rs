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
        .map(|i| format!("  {i:?},"))
        .collect::<Vec<_>>()
        .join("\n");
    let texto = format!(
        "# Projetos recentes do uStudio (gerado; ordem: mais novo primeiro).\nrecentes = [\n{corpo}\n]\n"
    );
    std::fs::write(arquivo, &texto).map_err(|e| format!("gravar recentes: {e}"))?;
    Ok(())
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
    let mut itens = ler_de(arquivo);
    itens.retain(|i| i != item);
    itens.insert(0, item.to_string());
    itens.truncate(MAXIMO);
    let _ = salvar_em(arquivo, &itens);
    itens
}

/// Remove as pastas que não existem mais; devolve quantos saíram.
pub fn podar() -> usize {
    match caminho() {
        Ok(arquivo) => podar_em(&arquivo),
        Err(_) => 0,
    }
}

/// Variante testável do `podar` sobre o arquivo dado.
pub fn podar_em(arquivo: &std::path::Path) -> usize {
    let itens = ler_de(arquivo);
    let vivos: Vec<String> = itens.iter().filter(|i| existe(i)).cloned().collect();
    let saidos = itens.len() - vivos.len();
    if saidos > 0 {
        let _ = salvar_em(arquivo, &vivos);
    }
    saidos
}

/// Tira um projeto da lista (o "remover da lista" do Início).
pub fn remover(item: &str) {
    if let Ok(arquivo) = caminho() {
        remover_em(&arquivo, item);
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

/// Quando o projeto foi mexido por último: a página mais nova em
/// `qml/pages` (segundos desde 1970; 0 se não der para ler).
pub fn quando(caminho: &str) -> u64 {
    std::fs::read_dir(std::path::Path::new(caminho).join("qml/pages"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.metadata().ok()?.modified().ok())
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
    Some(cache.join("ustudio/miniaturas").join(format!("{}.png", caminho.trim_matches('/').replace('/', "_"))))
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

    /// Poda remove a pasta apagada e conta; mantém pasta sem `clickable.yaml`
    /// (o abrir recusa explicando, sem travar).
    #[test]
    fn podar_remove_pasta_apagada() {
        let arq = arquivo("podar");
        let base = arq.parent().expect("pasta");
        std::fs::create_dir_all(base.join("vivo")).expect("vivo");
        std::fs::create_dir_all(base.join("morto")).expect("morto");
        let vivo = base.join("vivo").to_string_lossy().to_string();
        let morto = base.join("morto").to_string_lossy().to_string();
        let solto = base.join("sem-yaml").to_string_lossy().to_string();
        std::fs::create_dir_all(&solto).expect("sem yaml");
        salvar_em(&arq, &[vivo.clone(), morto.clone(), solto.clone()]).expect("salva");
        std::fs::remove_dir_all(&morto).expect("apaga");
        assert_eq!(podar_em(&arq), 1);
        let itens = carregar_de(&std::fs::read_to_string(&arq).expect("lê"));
        assert_eq!(itens, vec![vivo, solto]);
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
