//! Storyboard: grafo de navegação lido dos handlers.
//!
//! Só leitura: cada página vira um nó, cada `pageStack.push("X.qml")` vira
//! uma seta e o `pop()` vira um distintivo de voltar. Alertas: destino
//! quebrado (push para arquivo fora da lista), inalcançável (sem caminho
//! desde a inicial) e sem saída (sem nenhum push).

use std::collections::HashSet;

use crate::qml_source::QmlDocument;

/// Uma página no mapa.
#[derive(Debug, PartialEq)]
pub struct No {
    /// Arquivo (`Sobre.qml`).
    pub pagina: String,
    /// É a inicial do projeto.
    pub inicial: bool,
    /// Objetos marcados (tamanho da página).
    pub n_itens: usize,
    /// Tem `pageStack.pop()` em algum handler.
    pub tem_voltar: bool,
}

/// Uma navegação (`push`) lida de um handler.
#[derive(Debug, PartialEq)]
pub struct Seta {
    /// Página de origem.
    pub de: String,
    /// Página de destino (`X.qml`, mesmo quebrada — vira alerta).
    pub para: String,
    /// Rótulo (`id` do objeto ou tipo + sinal).
    pub rotulo: String,
    /// Índice do objeto no documento de origem (vira a chave `us:…#n`).
    pub objeto: usize,
    /// Sinal (`onClicked`).
    pub sinal: String,
}

/// Um problema no mapa.
#[derive(Debug, PartialEq)]
pub struct Alerta {
    /// `destino-quebrado`, `inalcancavel` ou `sem-saida`.
    pub tipo: &'static str,
    /// Detalhe (`Sobre.qml → Fantasma.qml`, `Ajuda.qml`, …).
    pub detalhe: String,
}

/// O mapa pronto para a ponte.
#[derive(Debug, PartialEq)]
pub struct Mapa {
    pub nos: Vec<No>,
    pub setas: Vec<Seta>,
    pub alertas: Vec<Alerta>,
}

/// Todos os destinos `push("X.qml")` no código (ignora sem string válida).
pub fn destinos_push(codigo: &str) -> Vec<String> {
    let mut saidas = Vec::new();
    let mut resto = codigo;
    while let Some(i) = resto.find("push(") {
        resto = &resto[i + "push(".len()..];
        let mut campos = resto.split('"');
        campos.next();
        let Some(alvo) = campos.next() else { break };
        // Com pasta (`"../ui/X.qml"`, como os apps reais escrevem): vale o arquivo.
        if alvo.ends_with(".qml") && !alvo.contains('\\') {
            saidas.push(alvo.rsplit('/').next().unwrap_or(alvo).to_string());
        }
    }
    saidas
}

/// Páginas que o código abre: `push("X.qml")` e as que ele monta direto pelo
/// tipo (`MainPage {`, como o `Main.qml` do Clock), entre `nomes` (`X.qml`).
pub fn destinos_no_texto(codigo: &str, nomes: &[&str]) -> Vec<String> {
    let mut saida = destinos_push(codigo);
    for nome in nomes {
        let tipo = nome.trim_end_matches(".qml");
        let monta = codigo.lines().any(|l| l.trim_start().strip_prefix(tipo).is_some_and(|r| r.trim_start().starts_with('{')));
        if monta && !saida.iter().any(|s| s == nome) {
            saida.push((*nome).to_string());
        }
    }
    saida
}

/// Monta o mapa a partir dos documentos já parseados (ordem da lista).
/// `da_entrada`: as páginas que o arquivo de entrada do app (`Main.qml`, que não
/// é página) empilha — os apps reais navegam muito de lá (menu do cabeçalho).
pub fn montar(paginas: &[(String, QmlDocument)], inicial: &str, da_entrada: &[String]) -> Mapa {
    let nomes: HashSet<&str> = paginas.iter().map(|(n, _)| n.as_str()).collect();
    let mut nos = Vec::new();
    let mut setas = Vec::new();
    for (nome, doc) in paginas {
        let mut tem_voltar = false;
        for (n, objeto) in doc.objects.iter().enumerate() {
            for handler in &objeto.handlers {
                if handler.code.contains("pop(") {
                    tem_voltar = true;
                }
                for para in destinos_push(&handler.code) {
                    let rotulo = match &objeto.id {
                        Some(id) => format!("{id} · {}", handler.signal),
                        None => format!("{} · {}", objeto.type_name, handler.signal),
                    };
                    setas.push(Seta {
                        de: nome.clone(),
                        para,
                        rotulo,
                        objeto: n,
                        sinal: handler.signal.clone(),
                    });
                }
            }
        }
        nos.push(No {
            pagina: nome.clone(),
            inicial: nome == inicial,
            n_itens: doc.objects.len(),
            tem_voltar,
        });
    }
    let mut alertas = Vec::new();
    for seta in &setas {
        if !nomes.contains(seta.para.as_str()) {
            alertas.push(Alerta {
                tipo: "destino-quebrado",
                detalhe: format!("{} → {}", seta.de, seta.para),
            });
        }
    }
    // Para os avisos vale o texto inteiro: pushs em `actions: [ Action {…} ]` e
    // funções não viram seta editável, mas são caminho de verdade.
    let lista: Vec<&str> = nomes.iter().copied().collect();
    let caminhos: Vec<(&str, String)> = paginas
        .iter()
        .flat_map(|(nome, doc)| destinos_no_texto(&doc.text, &lista).into_iter().filter(move |p| p != nome).map(move |p| (nome.as_str(), p)))
        .collect();
    let push_de: HashSet<&str> = paginas.iter().filter(|(_, d)| !destinos_push(&d.text).is_empty()).map(|(n, _)| n.as_str()).collect();
    // Alcançáveis desde a inicial seguindo os pushs válidos.
    let mut vistos = HashSet::new();
    let mut pilha: Vec<String> = std::iter::once(inicial.to_string()).chain(da_entrada.iter().cloned()).collect();
    while let Some(atual) = pilha.pop() {
        if !vistos.insert(atual.clone()) {
            continue;
        }
        for (_, para) in caminhos.iter().filter(|(de, _)| *de == atual) {
            if nomes.contains(para.as_str()) {
                pilha.push(para.clone());
            }
        }
    }
    for (nome, _) in paginas {
        if !vistos.contains(nome.as_str()) {
            alertas.push(Alerta {
                tipo: "inalcancavel",
                detalhe: nome.clone(),
            });
        }
    }
    // Página empilhada tem a seta de voltar do cabeçalho: não é beco sem saída.
    let empilhadas: HashSet<&str> = caminhos.iter().map(|(_, p)| p.as_str()).chain(da_entrada.iter().map(String::as_str)).collect();
    for (nome, doc) in paginas {
        let volta = doc.text.contains("pop(");
        let com_saida = push_de.contains(nome.as_str());
        if !com_saida && !volta && !empilhadas.contains(nome.as_str()) {
            alertas.push(Alerta {
                tipo: "sem-saida",
                detalhe: nome.clone(),
            });
        }
    }
    Mapa {
        nos,
        setas,
        alertas,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(texto: &str) -> QmlDocument {
        let caminho = std::path::Path::new("t.qml");
        crate::qml_source::parse(caminho, texto).expect("parse")
    }

    const A: &str = "import QtQuick 2.12\n\nPage {\n    Button {\n        id: ir\n        onClicked: { pageStack.push(Qt.resolvedUrl(\"B.qml\")); pageStack.push(Qt.resolvedUrl(\"C.qml\")) }\n    }\n    Button {\n        id: volta\n        onClicked: { pageStack.pop() }\n    }\n}\n";
    const B: &str = "import QtQuick 2.12\n\nPage {\n    Button {\n        id: ruim\n        onClicked: { pageStack.push(Qt.resolvedUrl(\"Fantasma.qml\")) }\n    }\n}\n";
    const C: &str = "import QtQuick 2.12\n\nPage {\n    id: sozinha\n}\n";

    /// Setas, voltar, quebrado, inalcançável e sem saída.
    #[test]
    fn mapa_com_setas_e_alertas() {
        let mapa = montar(
            &[
                ("A.qml".to_string(), doc(A)),
                ("B.qml".to_string(), doc(B)),
                ("C.qml".to_string(), doc(C)),
            ],
            "A.qml",
            &[],
        );
        assert_eq!(mapa.nos.len(), 3);
        assert!(mapa.nos[0].inicial);
        assert!(mapa.nos[0].tem_voltar);
        assert!(!mapa.nos[1].tem_voltar);
        assert_eq!(mapa.setas.len(), 3);
        let ida = mapa.setas.iter().find(|s| s.para == "B.qml").expect("A→B");
        assert_eq!(ida.de, "A.qml");
        assert_eq!(ida.rotulo, "ir · onClicked");
        assert_eq!(ida.sinal, "onClicked");
        assert!(mapa
            .setas
            .iter()
            .any(|s| s.de == "A.qml" && s.para == "C.qml"));
        let tipos: Vec<(&str, &str)> = mapa
            .alertas
            .iter()
            .map(|a| (a.tipo, a.detalhe.as_str()))
            .collect();
        assert!(tipos.contains(&("destino-quebrado", "B.qml → Fantasma.qml")));
        assert!(!tipos
            .iter()
            .any(|(t, d)| *t == "inalcancavel" && *d == "C.qml"));
        // C entra por push: o cabeçalho dá a seta de voltar.
        assert!(!tipos.contains(&("sem-saida", "C.qml")));
        assert!(!tipos
            .iter()
            .any(|(t, d)| *t == "sem-saida" && *d == "B.qml"));
        assert!(!tipos
            .iter()
            .any(|(t, d)| *t == "sem-saida" && *d == "A.qml"));
    }

    /// O que o arquivo de entrada empilha conta como alcançável; página solta,
    /// sem saída e que ninguém empilha, é beco.
    #[test]
    fn entrada_alcanca_e_beco_so_sem_volta() {
        let mapa = montar(
            &[("A.qml".to_string(), doc(A)), ("B.qml".to_string(), doc(B)), ("C.qml".to_string(), doc(C)), ("D.qml".to_string(), doc(C))],
            "",
            &["D.qml".to_string(), "A.qml".to_string()],
        );
        let tipos: Vec<(&str, &str)> = mapa.alertas.iter().map(|a| (a.tipo, a.detalhe.as_str())).collect();
        assert!(!tipos.iter().any(|(t, _)| *t == "inalcancavel"), "{tipos:?}");
        assert!(!tipos.iter().any(|(t, _)| *t == "sem-saida"), "{tipos:?}");
        let solta = montar(&[("C.qml".to_string(), doc(C))], "", &[]);
        let tipos: Vec<&str> = solta.alertas.iter().map(|a| a.tipo).collect();
        assert_eq!(tipos, ["inalcancavel", "sem-saida"]);
    }

    /// Como o Clock: push dentro de `actions: [ Action {…} ]` e página montada
    /// direto pelo tipo (`Edita {`) contam para os avisos.
    #[test]
    fn push_em_lista_e_pagina_montada_contam() {
        const M: &str = "import QtQuick 2.12\n\nPage {\n    header: PageHeader {\n        trailingActionBar.actions: [\n            Action { onTriggered: mainStack.push(Qt.resolvedUrl(\"./alarm/Alarme.qml\")) }\n        ]\n    }\n}\n";
        const AL: &str = "import QtQuick 2.12\n\nPage {\n    Edita {\n    }\n}\n";
        const VAZIA: &str = "import QtQuick 2.12\n\nPage {\n}\n";
        assert_eq!(destinos_no_texto("PageStack {\n    Principal {\n    }\n}", &["Principal.qml", "Alarme.qml"]), ["Principal.qml"]);
        let mapa = montar(
            &[("Principal.qml".to_string(), doc(M)), ("Alarme.qml".to_string(), doc(AL)), ("Edita.qml".to_string(), doc(VAZIA))],
            "Principal.qml",
            &[],
        );
        let tipos: Vec<(&str, &str)> = mapa.alertas.iter().map(|a| (a.tipo, a.detalhe.as_str())).collect();
        assert!(!tipos.iter().any(|(t, _)| *t == "inalcancavel"), "{tipos:?}");
        assert!(!tipos.iter().any(|(t, d)| *t == "sem-saida" && *d != "Edita.qml"), "{tipos:?}");
    }

    /// Sem push em código com `push(` sem string válida: ignora.
    #[test]
    fn push_sem_destino_valido_ignora() {
        let vazio: Vec<String> = Vec::new();
        assert_eq!(destinos_push("pageStack.push(variavel)"), vazio);
        assert_eq!(destinos_push("pageStack.push(\"x.txt\")"), vazio);
        assert_eq!(destinos_push("nada aqui"), vazio);
        assert_eq!(
            destinos_push("pageStack.push(Qt.resolvedUrl(\"B.qml\"), { stack: stack })"),
            vec!["B.qml".to_string()]
        );
        assert_eq!(
            destinos_push("pageStack.push(Qt.resolvedUrl(\"A.qml\")); pageStack.push(Qt.resolvedUrl(\"B.qml\"))"),
            vec!["A.qml".to_string(), "B.qml".to_string()]
        );
    }
}
