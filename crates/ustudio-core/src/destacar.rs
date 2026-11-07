//! Registros de detach de cor (override explícito) por projeto.
//!
//! Um slot é uma propriedade de cor de um objeto (`arquivo`, `chave`,
//! `propriedade`). Quando o usuário fixa um literal, o vínculo deslocado
//! (papel do tema, token do app ou `theme-default`) fica guardado aqui para
//! revert de um clique. O arquivo mora ao lado do projeto e nunca dentro do
//! `.qml`, então o documento continua reproduzível sozinho.

use std::path::{Path, PathBuf};

/// Nome do sidecar ao lado do projeto.
pub const ARQUIVO: &str = "ustudio.destacar.json";
/// Versão do schema; conteúdo com outra versão é ignorado.
pub const VERSAO: u32 = 1;

/// Um override explícito com o vínculo que ele deslocou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registro {
    /// Nome do arquivo, ex. `"LoginPage.qml"`.
    pub arquivo: String,
    /// Chave instrumentada, ex. `"us:LoginPage.qml#4"`.
    pub chave: String,
    /// Nome da propriedade, ex. `"color"`.
    pub propriedade: String,
    /// Vínculo deslocado (`theme.palette.…`, `Theme.…` ou `"theme-default"`).
    pub ligacao: String,
    /// Literal fixado, ex. `"\"#FFFFFF\""` (forma do arquivo, com aspas).
    pub literal: String,
}

/// Caminho do sidecar para a raiz do projeto.
pub fn caminho(raiz: &Path) -> PathBuf {
    raiz.join(ARQUIVO)
}

/// Chave canônica para (`arquivo`, índice do objeto).
pub fn chave_para(arquivo: &str, objeto: usize) -> String {
    format!("us:{arquivo}#{objeto}")
}

/// Verdadeiro quando o registro cobre exatamente este slot.
pub fn confere(registro: &Registro, arquivo: &str, chave: &str, propriedade: &str) -> bool {
    registro.arquivo == arquivo && registro.chave == chave && registro.propriedade == propriedade
}

/// Registro que cobre o slot, se houver.
pub fn por_slot<'a>(
    registros: &'a [Registro],
    arquivo: &str,
    chave: &str,
    propriedade: &str,
) -> Option<&'a Registro> {
    registros
        .iter()
        .find(|r| confere(r, arquivo, chave, propriedade))
}

fn de_objeto(v: &serde_json::Value) -> Option<Registro> {
    let objeto = v.as_object()?;
    let texto = |chave: &str| objeto.get(chave)?.as_str().map(str::to_string);
    Some(Registro {
        arquivo: texto("arquivo")?,
        chave: texto("chave")?,
        propriedade: texto("propriedade")?,
        ligacao: texto("ligacao")?,
        literal: texto("literal")?,
    })
}

fn para_objeto(registro: &Registro) -> serde_json::Value {
    serde_json::json!({
        "arquivo": registro.arquivo,
        "chave": registro.chave,
        "propriedade": registro.propriedade,
        "ligacao": registro.ligacao,
        "literal": registro.literal,
    })
}

/// Lê os registros; sidecar ausente, inválido ou de outra versão devolve
/// lista vazia (nunca falha: o painel trata ausência como "sem detach").
pub fn ler(raiz: &Path) -> Vec<Registro> {
    let texto = match std::fs::read_to_string(caminho(raiz)) {
        Ok(texto) => texto,
        Err(_) => return Vec::new(),
    };
    let valor: serde_json::Value = match serde_json::from_str(&texto) {
        Ok(valor) => valor,
        Err(_) => return Vec::new(),
    };
    if valor.get("version").and_then(|n| n.as_u64()) != Some(u64::from(VERSAO)) {
        return Vec::new();
    }
    valor
        .get("records")
        .and_then(|lista| lista.as_array())
        .map(|lista| lista.iter().filter_map(de_objeto).collect())
        .unwrap_or_default()
}

/// Grava a lista inteira de uma vez (tmp+rename na mesma pasta; queda de
/// energia ou disco cheio no meio deixa o original intacto).
pub fn salvar(raiz: &Path, registros: &[Registro]) -> Result<(), String> {
    let valor = serde_json::json!({
        "version": VERSAO,
        "records": registros.iter().map(para_objeto).collect::<Vec<_>>(),
    });
    let texto = serde_json::to_string_pretty(&valor).map_err(|e| format!("json: {e}"))?;
    let arquivo = caminho(raiz);
    let nome = arquivo
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let temporario = arquivo.with_file_name(format!(".{nome}.ustudio-tmp"));
    let resultado = std::fs::write(&temporario, &texto)
        .and_then(|()| std::fs::File::open(&temporario)?.sync_all())
        .and_then(|()| std::fs::rename(&temporario, &arquivo));
    if let Err(e) = resultado {
        let _ = std::fs::remove_file(&temporario);
        return Err(format!("gravar sidecar: {e}"));
    }
    Ok(())
}

/// Insere ou substitui o registro do slot.
pub fn definir(raiz: &Path, registro: Registro) -> Result<(), String> {
    let mut registros = ler(raiz);
    if let Some(atual) = registros.iter_mut().find(|r| {
        r.arquivo == registro.arquivo
            && r.chave == registro.chave
            && r.propriedade == registro.propriedade
    }) {
        *atual = registro;
    } else {
        registros.push(registro);
    }
    salvar(raiz, &registros)
}

/// Remove o registro do slot; devolve `true` quando algo saiu.
pub fn reverter(
    raiz: &Path,
    arquivo: &str,
    chave: &str,
    propriedade: &str,
) -> Result<bool, String> {
    let mut registros = ler(raiz);
    let antes = registros.len();
    registros.retain(|r| !confere(r, arquivo, chave, propriedade));
    if registros.len() == antes {
        return Ok(false);
    }
    salvar(raiz, &registros)?;
    Ok(true)
}
