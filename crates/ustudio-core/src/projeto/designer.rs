//! O `.ustudio/designer.json`: página inicial, avisos ignorados e nós recolhidos da Árvore.
//! Um só dono lê e grava o arquivo inteiro, então uma chave nunca apaga a outra.

use super::{abrir, pagina_canvas_valida};
use crate::arquivo::gravar_atomico;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// O conteúdo do arquivo. Ausente ou ilegível vale vazio, sem erro.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct Designer {
    /// Página inicial como foi gravada (quem abre o projeto só a usa se a página ainda existe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) home: Option<String>,
    /// Avisos ignorados do Verificador (`chave:regra`), em ordem.
    #[serde(default)]
    pub(super) ignorar: Vec<String>,
    /// Nós recolhidos da Árvore, por página.
    #[serde(default)]
    pub(super) fechados: BTreeMap<String, Vec<String>>,
}

impl Designer {
    fn caminho(raiz: &Path) -> std::path::PathBuf {
        raiz.join(".ustudio/designer.json")
    }

    /// Lê o arquivo; ausente vale vazio. Chave de página fora do formato e marca vazia são ignoradas.
    ///
    /// # Erros
    ///
    /// O arquivo existe mas não é um JSON do formato: quem grava em cima apagaria o que o usuário tinha.
    pub(super) fn ler(raiz: &Path) -> Result<Self, String> {
        let mut d: Self = match std::fs::read_to_string(Self::caminho(raiz)) {
            Ok(texto) => serde_json::from_str(&texto)
                .map_err(|e| format!("{} ilegível (conserte ou apague): {e}", Self::caminho(raiz).display()))?,
            Err(_) => Self::default(),
        };
        d.fechados.retain(|pagina, _| pagina_canvas_valida(pagina));
        for marcas in d.fechados.values_mut() {
            marcas.retain(|m| !m.is_empty());
        }
        Ok(d)
    }

    pub(super) fn gravar(&self, raiz: &Path) -> Result<(), String> {
        let caminho = Self::caminho(raiz);
        std::fs::create_dir_all(caminho.parent().unwrap_or(raiz)).map_err(|e| format!("criar .ustudio: {e}"))?;
        let texto = serde_json::to_string_pretty(self).map_err(|e| format!("serializar designer.json: {e}"))?;
        gravar_atomico(&caminho, &format!("{texto}\n")).map_err(|e| format!("gravar designer.json: {e}"))
    }
}

/// Ignora o aviso aqui: grava em `.ustudio/designer.json` sem tocar no
/// código. Devolve `false` quando já estava ignorado.
pub fn ignorar(raiz: &Path, item: &str) -> Result<bool, String> {
    if item.trim().is_empty() {
        return Err(format!("ignorado inválido: {item}"));
    }
    let mut d = Designer::ler(raiz)?;
    if d.ignorar.iter().any(|i| i == item) {
        return Ok(false);
    }
    d.ignorar.push(item.to_string());
    d.ignorar.sort();
    d.gravar(raiz)?;
    Ok(true)
}

/// Nós recolhidos da Árvore por página (`fechados` do
/// `.ustudio/designer.json`). Ausente ou inválido: vazio, sem erro.
#[must_use]
pub fn ler_fechados(raiz: &Path) -> BTreeMap<String, Vec<String>> {
    Designer::ler(raiz).map(|d| d.fechados).unwrap_or_default()
}

/// Guarda os nós recolhidos da Árvore de uma página (item 5): funde no
/// `designer.json` sem tocar em `home` nem `ignorar`. Lista vazia apaga a
/// entrada da página.
///
/// # Erros
///
/// Página fora de `qml/pages` e `qml/components`, ou gravação impossível.
pub fn gravar_fechados(raiz: &Path, pagina: &str, marcas: &[String]) -> Result<(), String> {
    let conhecidas: Vec<String> = abrir(raiz)
        .map(|p| p.paginas.into_iter().chain(p.componentes).collect())
        .unwrap_or_default();
    if !pagina_canvas_valida(pagina) || (!conhecidas.is_empty() && !conhecidas.iter().any(|p| p == pagina)) {
        return Err(format!("página inválida para fechados: {pagina}"));
    }
    let mut d = Designer::ler(raiz)?;
    if marcas.is_empty() {
        d.fechados.remove(pagina);
    } else {
        let mut lista = marcas.to_vec();
        lista.sort();
        d.fechados.insert(pagina.to_string(), lista);
    }
    d.gravar(raiz)
}

/// Marca a página inicial (`home` do `.ustudio/designer.json`).
///
/// # Erros
///
/// Página fora de `qml/pages` ou gravação impossível.
pub fn marcar_inicial(raiz: &Path, pagina: &str) -> Result<(), String> {
    let projeto = abrir(raiz)?;
    if !pagina_canvas_valida(pagina) || !projeto.paginas.iter().any(|p| p == pagina) {
        return Err(format!("página inválida para inicial: {pagina}"));
    }
    let mut d = Designer::ler(raiz)?;
    d.home = Some(pagina.to_string());
    d.gravar(raiz)
}
