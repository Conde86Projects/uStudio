//! Patch mínimo de texto: a unidade de edição do Designer e do desfazer.
//!
//! Um [`TextPatch`] troca exatamente um trecho; aplicar e depois aplicar o
//! [`TextPatch::inverso`] devolve o texto idêntico, byte a byte.

use std::ops::Range;

use crate::qml_source::document::Error;

/// Troca de `trecho` por `novo` num texto.
#[derive(Debug, PartialEq, Clone)]
pub struct TextPatch {
    /// Intervalo de bytes substituído no texto original.
    pub trecho: Range<usize>,
    /// Texto que entra no lugar.
    pub novo: String,
    /// Texto que estava lá (confere na aplicação; volta no inverso).
    pub antigo: String,
}

impl TextPatch {
    /// Monta um patch conferindo depois em [`TextPatch::aplicar`].
    #[must_use]
    pub fn substituir(trecho: Range<usize>, antigo: String, novo: String) -> Self {
        TextPatch {
            trecho,
            antigo,
            novo,
        }
    }

    /// Aplica no texto; recusa quando o trecho não confere mais.
    ///
    /// # Erros
    ///
    /// Devolve [`Error::TextoDivergiu`] se o texto mudou desde a leitura.
    pub fn aplicar(&self, texto: &str) -> Result<String, Error> {
        if texto.get(self.trecho.clone()) != Some(self.antigo.as_str()) {
            return Err(Error::TextoDivergiu);
        }
        let mut saida = String::with_capacity(texto.len() + self.novo.len());
        saida.push_str(&texto[..self.trecho.start]);
        saida.push_str(&self.novo);
        saida.push_str(&texto[self.trecho.end..]);
        Ok(saida)
    }

    /// Patch que desfaz este (vale sobre o texto já aplicado).
    #[must_use]
    pub fn inverso(&self) -> Self {
        TextPatch {
            trecho: self.trecho.start..self.trecho.start + self.novo.len(),
            antigo: self.novo.clone(),
            novo: self.antigo.clone(),
        }
    }
}
