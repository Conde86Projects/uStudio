//! Histórico de desfazer do Designer: pilha de textos anteriores.
//!
//! Um gesto = um `TextPatch` (o Move já devolve patch único). O canvas do
//! M2 chama [`Historico::desfazer`] quando a página não monta.

use crate::qml_source::document::Error;
use crate::qml_source::{EditOp, QmlDocument, TextPatch};

/// Pilha de desfazer sobre o texto atual do arquivo (`posteriores`
/// anda para frente, no refazer; qualquer edição nova zera o caminho).
#[derive(Debug, Default)]
pub struct Historico {
    anteriores: Vec<String>,
    atual: String,
    posteriores: Vec<String>,
}

impl Historico {
    /// Começa com o texto lido do disco.
    #[must_use]
    pub fn novo(texto_inicial: String) -> Self {
        Self {
            anteriores: Vec::new(),
            atual: texto_inicial,
            posteriores: Vec::new(),
        }
    }

    /// Texto atual.
    #[must_use]
    pub fn atual(&self) -> &str {
        &self.atual
    }

    /// Aplica a operação e empilha o texto anterior. Em erro, a pilha
    /// não muda.
    ///
    /// # Erros
    ///
    /// Os mesmos de [`crate::qml_source::apply`], mais
    /// [`Error::TextoDivergiu`] quando `doc` não é o texto atual.
    pub fn aplicar(&mut self, doc: &QmlDocument, op: &EditOp) -> Result<TextPatch, Error> {
        let patch = crate::qml_source::apply(doc, op)?;
        let novo = patch.aplicar(&self.atual)?;
        let anterior = std::mem::replace(&mut self.atual, novo);
        self.anteriores.push(anterior);
        self.posteriores.clear();
        Ok(patch)
    }

    /// Troca o texto inteiro (editor de código, T37): empilha o atual.
    pub fn substituir(&mut self, novo: String) {
        let anterior = std::mem::replace(&mut self.atual, novo);
        self.anteriores.push(anterior);
        self.posteriores.clear();
    }

    /// Profundidade das pilhas `(desfazer, refazer)` (M24.2: telemetria).
    #[must_use]
    pub fn passos(&self) -> (usize, usize) {
        (self.anteriores.len(), self.posteriores.len())
    }

    /// Volta um passo; `None` quando não há o que desfazer.
    pub fn desfazer(&mut self) -> Option<String> {
        let anterior = self.anteriores.pop()?;
        let atual = std::mem::replace(&mut self.atual, anterior);
        self.posteriores.push(atual);
        Some(self.atual.clone())
    }

    /// Anda um passo para frente; `None` quando não há o que refazer.
    pub fn refazer(&mut self) -> Option<String> {
        let proximo = self.posteriores.pop()?;
        let atual = std::mem::replace(&mut self.atual, proximo);
        self.anteriores.push(atual);
        Some(self.atual.clone())
    }

    /// Volta ao texto inicial.
    pub fn desfazer_tudo(&mut self) -> String {
        if let Some(primeiro) = self.anteriores.first().cloned() {
            self.anteriores.clear();
            self.posteriores.clear();
            self.atual = primeiro;
        }
        self.atual.clone()
    }

    /// Junta o último passo ao anterior (digitação em pausas vira um gesto
    /// só): o desfazer seguinte volta aos dois. `false` com menos de dois.
    pub fn fundir(&mut self) -> bool {
        if self.anteriores.len() < 2 {
            return false;
        }
        // O texto intermediário some; fica o de antes do primeiro passo.
        self.anteriores.pop();
        true
    }

    /// Mudança fora do Designer: zera a pilha, sem desfazer por cima.
    pub fn zerar(&mut self, texto_externo: String) {
        self.anteriores.clear();
        self.posteriores.clear();
        self.atual = texto_externo;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qml_source::parse;
    use std::path::Path;

    /// 20 edições aleatórias + desfazer tudo = original byte a byte.
    #[test]
    fn vinte_edicoes_e_desfazer_tudo() {
        let texto = "import Lomiri.Components 1.3\n\nPage {\n    id: pagina\n    Column {\n        id: coluna\n        Button {\n            id: b1\n            text: i18n.tr(\"Um\")\n        }\n        Button {\n            id: b2\n            text: i18n.tr(\"Dois\")\n        }\n        TextField {\n            id: campo\n            placeholderText: i18n.tr(\"Texto\")\n        }\n    }\n}\n";
        let mut rng = Rng(20261022);
        let mut hist = Historico::novo(texto.to_string());
        let mut aplicadas = 0;
        let mut tentativas = 0;
        while aplicadas < 20 && tentativas < 200 {
            tentativas += 1;
            let doc = parse(Path::new("h.qml"), hist.atual()).expect("atual parseia");
            let Some(op) = sortear(&doc, &mut rng) else {
                continue;
            };
            if hist.aplicar(&doc, &op).is_ok() {
                aplicadas += 1;
            }
        }
        assert_eq!(aplicadas, 20, "20 edições aplicadas");
        assert_eq!(hist.desfazer_tudo(), texto, "volta ao original");
    }

    /// T37: `substituir` troca tudo, empilha e desfaz.
    #[test]
    fn substituir_troca_e_desfaz() {
        let texto = "import QtQuick 2.15\n\nItem {\n}\n";
        let mut hist = Historico::novo(texto.to_string());
        hist.substituir("import QtQuick 2.15\n\nItem {\n    width: 1\n}\n".to_string());
        assert!(hist.atual().contains("width: 1"));
        assert_eq!(hist.desfazer().as_deref(), Some(texto));
        assert_eq!(hist.desfazer(), None);
    }

    /// `fundir` junta os dois últimos passos: um desfazer volta aos dois.
    #[test]
    fn fundir_junta_os_dois_ultimos_passos() {
        let texto = "import QtQuick 2.15\n\nItem {\n}\n";
        let va = "import QtQuick 2.15\n\nItem {\n    objectName: \"va\"\n}\n";
        let vai = "import QtQuick 2.15\n\nItem {\n    objectName: \"vai\"\n}\n";
        let mut hist = Historico::novo(texto.to_string());
        hist.substituir(va.to_string());
        assert!(!hist.fundir(), "um passo só: nada a fundir");
        hist.substituir(vai.to_string());
        assert!(hist.fundir());
        assert_eq!(hist.atual(), vai);
        assert_eq!(hist.desfazer().as_deref(), Some(texto));
        assert_eq!(hist.desfazer(), None);
    }

    /// Um passo volta um; vazio dá `None`; `zerar` impede desfazer por cima.
    #[test]
    fn desfazer_um_passo_e_zerar() {
        use crate::qml_source::ObjectRef;
        let texto = "import Lomiri.Components 1.3\n\nPage {\n    id: pagina\n}\n";
        let mut hist = Historico::novo(texto.to_string());
        assert_eq!(hist.desfazer(), None);
        let doc = parse(Path::new("h.qml"), hist.atual()).expect("parseia");
        let op = EditOp::SetProperty {
            obj: ObjectRef::parse("pagina"),
            name: "title".to_string(),
            value: "\"Oi\"".to_string(),
        };
        hist.aplicar(&doc, &op).expect("aplica");
        assert_ne!(hist.atual(), texto);
        assert_eq!(hist.desfazer().as_deref(), Some(texto));
        assert_eq!(hist.desfazer(), None);
        hist.zerar("externo".to_string());
        assert_eq!(hist.atual(), "externo");
        assert_eq!(hist.desfazer(), None);
    }

    /// Refazer anda para frente: desfazer→refazer volta ao texto;
    /// vazio dá `None`; editar de novo zera o caminho.
    #[test]
    fn refazer_anda_para_frente() {
        let texto = "import QtQuick 2.15\n\nItem {\n}\n";
        let largo = "import QtQuick 2.15\n\nItem {\n    width: 1\n}\n";
        let mut hist = Historico::novo(texto.to_string());
        assert_eq!(hist.refazer(), None);
        hist.substituir(largo.to_string());
        assert_eq!(hist.refazer(), None, "sem desfazer, nada a refazer");
        assert_eq!(hist.desfazer().as_deref(), Some(texto));
        assert_eq!(hist.refazer().as_deref(), Some(largo));
        assert_eq!(hist.refazer(), None, "fim do caminho");
        assert_eq!(hist.desfazer().as_deref(), Some(texto));
        hist.substituir(largo.to_string());
        assert_eq!(hist.refazer(), None, "editar zera o caminho");
    }

    /// Gerador determinístico próprio (semente fixa).
    struct Rng(u64);

    impl Rng {
        fn proximo(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }

        fn abaixo(&mut self, n: usize) -> usize {
            (self.proximo() % n.max(1) as u64) as usize
        }
    }

    /// Sorteia uma operação válida (ou `None` quando não há alvo).
    fn sortear(doc: &QmlDocument, rng: &mut Rng) -> Option<EditOp> {
        use crate::qml_source::ObjectRef;
        let id_para_ref = |doc: &QmlDocument, id: usize| -> ObjectRef {
            if let Some(nome) = doc.objeto(id).id.clone() {
                return ObjectRef::Id(nome);
            }
            let mut caminho = vec![id];
            loop {
                let atual = *caminho.last().expect("não vazio");
                if atual == doc.root {
                    break;
                }
                let pai = (0..doc.objects.len())
                    .find(|p| doc.objeto(*p).children.contains(&atual))
                    .expect("todo objeto tem pai");
                caminho.push(pai);
            }
            caminho.pop();
            let mut indices = Vec::new();
            let mut pai = doc.root;
            for filho in caminho.iter().rev() {
                let pos = doc
                    .objeto(pai)
                    .children
                    .iter()
                    .position(|c| c == filho)
                    .expect("filho do pai");
                indices.push(pos);
                pai = *filho;
            }
            ObjectRef::Path(indices)
        };
        match rng.abaixo(4) {
            0 => {
                let alvo = rng.abaixo(doc.objects.len());
                let nomes = ["text", "color", "nova1"];
                Some(EditOp::SetProperty {
                    obj: id_para_ref(doc, alvo),
                    name: nomes[rng.abaixo(nomes.len())].to_string(),
                    value: "\"v\"".to_string(),
                })
            }
            1 => {
                let com_props: Vec<usize> = doc
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| !o.props.is_empty())
                    .map(|(id, _)| id)
                    .collect();
                if com_props.is_empty() {
                    return None;
                }
                let id = com_props[rng.abaixo(com_props.len())];
                let p = rng.abaixo(doc.objeto(id).props.len());
                Some(EditOp::RemoveProperty {
                    obj: id_para_ref(doc, id),
                    name: doc.objeto(id).props[p].name.clone(),
                })
            }
            2 => {
                let pai = rng.abaixo(doc.objects.len());
                let max = doc.objeto(pai).children.len();
                let base = doc.objeto(pai).type_name.to_lowercase();
                let id_novo = crate::qml_source::proximo_id(doc, &base);
                Some(EditOp::InsertObject {
                    parent: id_para_ref(doc, pai),
                    index: rng.abaixo(max + 1),
                    snippet: format!("Button {{\n    id: {id_novo}\n}}\n"),
                })
            }
            _ => {
                let apagaveis: Vec<usize> = (0..doc.objects.len())
                    .filter(|id| *id != doc.root)
                    .collect();
                if apagaveis.is_empty() {
                    return None;
                }
                Some(EditOp::DeleteObject {
                    obj: id_para_ref(doc, apagaveis[rng.abaixo(apagaveis.len())]),
                })
            }
        }
    }
}
