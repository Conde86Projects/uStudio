//! Observador da pasta (T10, fluxo §5): sem dependências, por hash.
//!
//! Um `Timer` no QML chama `ponte.conferir()` a cada 250 ms; aqui cada
//! `.qml` real é relido e o hash comparado com o `visto` do estado:
//!
//! - mudou e parseia → reestagia (URL nova = recarrega ≤ 1 s), zera o
//!   desfazer só desse arquivo e limpa o aviso;
//! - mudou e não parseia → mantém a última versão boa, mostra o aviso
//!   (`Erro em Arq.qml:linha`) e trava as edições visuais desse arquivo;
//! - voltou a parsear → reestagia e limpa o aviso.
//!
//! Escritas do próprio canvas (`aplicar_cor`, `inserir_botao`, `desfazer`)
//! atualizam o `visto` (`marcar`), então nunca disparam o observador.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use ustudio_core::qml_source::parse;

/// Resultado de uma passada do observador.
pub enum Veredito {
    /// Nada mudou.
    Igual,
    /// Reestagiado após edição externa (devolve o arquivo).
    Mudou(PathBuf),
    /// Sintaxe quebrou (caminho + `Arq.qml:linha` para o aviso).
    Quebrou(PathBuf, String),
}

/// Hash dos bytes (o observador compara conteúdo, não data).
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Instantâneo inicial: um hash por `.qml` real.
pub fn instantaneo(raiz: &Path) -> Result<HashMap<PathBuf, u64>, String> {
    let mut mapa = HashMap::new();
    for caminho in crate::stage::coletar_qml(raiz)? {
        let bytes = std::fs::read(&caminho).map_err(|e| format!("ler: {e}"))?;
        mapa.insert(caminho, hash_bytes(&bytes));
    }
    Ok(mapa)
}

/// Uma passada: compara, valida a sintaxe e diz o que fazer.
pub fn verificar(
    raiz: &Path,
    visto: &HashMap<PathBuf, u64>,
) -> Result<(Veredito, HashMap<PathBuf, u64>), String> {
    let mut atual = HashMap::new();
    let mut mudado: Option<PathBuf> = None;
    for caminho in crate::stage::coletar_qml(raiz)? {
        let bytes = match std::fs::read(&caminho) {
            Ok(b) => b,
            Err(e) => return Err(format!("ler: {e}")),
        };
        let h = hash_bytes(&bytes);
        atual.insert(caminho.clone(), h);
        if visto.get(&caminho) != Some(&h) && mudado.is_none() {
            mudado = Some(caminho);
        }
    }
    let Some(caminho) = mudado else {
        return Ok((Veredito::Igual, atual));
    };
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
    match parse(&caminho, &texto) {
        Ok(_) => Ok((Veredito::Mudou(caminho), atual)),
        Err(e) => {
            let nome = crate::stage::nome_arquivo(&caminho)?;
            let onde = match e {
                ustudio_core::qml_source::Error::Sintaxe { line, .. } => {
                    format!("{nome}:{line}")
                }
                outra => format!("{nome} ({outra})"),
            };
            Ok((Veredito::Quebrou(caminho, onde), atual))
        }
    }
}
