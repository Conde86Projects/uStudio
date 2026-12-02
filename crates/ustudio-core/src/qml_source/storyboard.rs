//! Storyboard: grafo de navegação lido dos handlers.
//!
//! Só leitura: cada página vira um nó, cada `pageStack.push("X.qml")` vira
//! uma seta e o `pop()` vira um distintivo de voltar. Alertas: destino
//! quebrado (push para arquivo fora da lista), inalcançável (sem caminho
//! desde a inicial) e sem saída (sem nenhum push).

use std::collections::HashSet;

use crate::qml_source::{ramos_do_handler, Condicao, Nav, QmlDocument};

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
    /// Troca a página atual (`pop` e `push` juntos) em vez de empilhar.
    pub troca: bool,
    /// `if (variavel)` que guarda a navegação (formato do uStudio); `None` = sempre.
    pub condicao: Option<Condicao>,
    /// É a linha do `else` (roda quando a condição não vale).
    pub senao: bool,
}

/// Um handler que só volta (`pageStack.pop()`), sem abrir página.
#[derive(Debug, PartialEq)]
pub struct Volta {
    /// Página de origem.
    pub de: String,
    /// Rótulo (`id` do objeto ou tipo + sinal).
    pub rotulo: String,
    /// Índice do objeto no documento de origem (vira a chave `us:…#n`).
    pub objeto: usize,
    /// Sinal (`onClicked`).
    pub sinal: String,
    /// `if (variavel)` que guarda o voltar; `None` = sempre.
    pub condicao: Option<Condicao>,
    /// É a linha do `else`.
    pub senao: bool,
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
    pub voltas: Vec<Volta>,
    pub alertas: Vec<Alerta>,
}

/// O código sem as linhas inteiras de comentário (`// pageStack.push("X.qml")`).
fn sem_comentarios(codigo: &str) -> String {
    codigo.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

/// Os destinos `push("…/X.qml")` como o código os escreve, com a pasta (ignora
/// sem string válida e linhas comentadas).
pub fn destinos_brutos(codigo: &str) -> Vec<String> {
    let codigo = sem_comentarios(codigo);
    let mut saidas = Vec::new();
    let mut resto = codigo.as_str();
    while let Some(i) = resto.find("push(") {
        resto = &resto[i + "push(".len()..];
        let mut campos = resto.split('"');
        campos.next();
        let Some(alvo) = campos.next() else { break };
        if alvo.ends_with(".qml") && !alvo.contains('\\') {
            saidas.push(alvo.to_string());
        }
    }
    saidas
}

/// Só o arquivo de cada destino (`"../ui/X.qml"` vira `X.qml`).
pub fn destinos_push(codigo: &str) -> Vec<String> {
    destinos_brutos(codigo).iter().map(|a| a.rsplit('/').next().unwrap_or(a).to_string()).collect()
}

/// O código volta uma página (`pageStack.pop()`, `mainStack.pop()`)? Um `lista.pop()`
/// de JavaScript não conta.
fn volta_no_codigo(codigo: &str) -> bool {
    let c = sem_comentarios(codigo);
    c.match_indices("pop(").any(|(i, _)| c[..i].to_ascii_lowercase().ends_with("stack."))
}

/// Caminho sem `.` e `..` (só no texto; não olha o disco nem segue link).
fn limpo(p: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut saida = std::path::PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                saida.pop();
            }
            outro => saida.push(outro),
        }
    }
    saida
}

/// Nome da página que `alvo` abre, escrito num arquivo da `pasta`: dois arquivos
/// de mesmo nome em pastas diferentes não se confundem. Sem página nesse caminho,
/// vale só o nome do arquivo (o destino quebrado aparece no Mapa).
fn pagina_de(alvo: &str, pasta: &std::path::Path, paginas: &[(String, std::path::PathBuf)]) -> String {
    let completo = limpo(&pasta.join(alvo));
    paginas
        .iter()
        .find(|(_, c)| limpo(c) == completo)
        .map_or_else(|| alvo.rsplit('/').next().unwrap_or(alvo).to_string(), |(n, _)| n.clone())
}

/// Páginas que o código (de um arquivo da `pasta`) abre: `push("X.qml")` e as que
/// ele monta direto pelo tipo (`MainPage {`, como o `Main.qml` do Clock).
/// `paginas`: `(nome, caminho do arquivo)`.
pub fn destinos_no_texto(codigo: &str, pasta: &std::path::Path, paginas: &[(String, std::path::PathBuf)]) -> Vec<String> {
    let mut saida: Vec<String> = destinos_brutos(codigo).iter().map(|a| pagina_de(a, pasta, paginas)).collect();
    for (nome, caminho) in paginas {
        let Some(tipo) = caminho.file_stem().and_then(|t| t.to_str()) else { continue };
        let monta = codigo.lines().any(|l| l.trim_start().strip_prefix(tipo).is_some_and(|r| r.trim_start().starts_with('{')));
        if monta && !saida.contains(nome) {
            saida.push(nome.clone());
        }
    }
    saida
}

/// Monta o mapa a partir dos documentos já parseados (ordem da lista).
/// `da_entrada`: as páginas que o arquivo de entrada do app (`Main.qml`, que não
/// é página) empilha — os apps reais navegam muito de lá (menu do cabeçalho).
pub fn montar(paginas: &[(String, QmlDocument)], inicial: &str, da_entrada: &[String]) -> Mapa {
    let nomes: HashSet<&str> = paginas.iter().map(|(n, _)| n.as_str()).collect();
    let lista: Vec<(String, std::path::PathBuf)> = paginas.iter().map(|(n, d)| (n.clone(), d.path.clone())).collect();
    let mut nos = Vec::new();
    let mut setas = Vec::new();
    let mut voltas = Vec::new();
    for (nome, doc) in paginas {
        let pasta = doc.path.parent().unwrap_or(std::path::Path::new(""));
        let mut tem_voltar = false;
        for (n, objeto) in doc.objects.iter().enumerate() {
            for handler in &objeto.handlers {
                if volta_no_codigo(&handler.code) {
                    tem_voltar = true;
                }
                let rotulo = match &objeto.id {
                    Some(id) => format!("{id} · {}", handler.signal),
                    None => format!("{} · {}", objeto.type_name, handler.signal),
                };
                // Primeiro o que está no formato do uStudio (`if (v) …` / `else …`); o resto segue como antes.
                let (ramos, resto) = ramos_do_handler(&handler.code);
                for ramo in ramos {
                    let (condicao, senao) = (Some(ramo.condicao), ramo.senao);
                    let por_troca = matches!(ramo.nav, Nav::Trocar(_));
                    match ramo.nav {
                        Nav::Pop => voltas.push(Volta { de: nome.clone(), rotulo: rotulo.clone(), objeto: n, sinal: handler.signal.clone(), condicao, senao }),
                        Nav::Push(d) | Nav::Trocar(d) => setas.push(Seta {
                            de: nome.clone(),
                            para: pagina_de(&d, pasta, &lista),
                            rotulo: rotulo.clone(),
                            objeto: n,
                            sinal: handler.signal.clone(),
                            troca: por_troca,
                            condicao,
                            senao,
                        }),
                    }
                }
                let alvos = destinos_brutos(&resto);
                let troca = sem_comentarios(&resto).split_whitespace().collect::<String>().contains("pageStack.pop();pageStack.push(");
                if alvos.is_empty() && volta_no_codigo(&resto) {
                    voltas.push(Volta { de: nome.clone(), rotulo: rotulo.clone(), objeto: n, sinal: handler.signal.clone(), condicao: None, senao: false });
                }
                for alvo in alvos {
                    let para = pagina_de(&alvo, pasta, &lista);
                    let rotulo = rotulo.clone();
                    setas.push(Seta {
                        de: nome.clone(),
                        para,
                        rotulo,
                        objeto: n,
                        sinal: handler.signal.clone(),
                        troca,
                        condicao: None,
                        senao: false,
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
    let caminhos: Vec<(&str, String)> = paginas
        .iter()
        .flat_map(|(nome, doc)| {
            let pasta = doc.path.parent().unwrap_or(std::path::Path::new(""));
            destinos_no_texto(&doc.text, pasta, &lista).into_iter().filter(move |p| p != nome).map(move |p| (nome.as_str(), p))
        })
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
        let volta = volta_no_codigo(&doc.text);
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
        voltas,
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
        let em = |caminho: &str, texto: &str| crate::qml_source::parse(std::path::Path::new(caminho), texto).expect("parse");
        let lista = [("Principal.qml".to_string(), std::path::PathBuf::from("/app/Principal.qml")), ("Alarme.qml".to_string(), std::path::PathBuf::from("/app/alarm/Alarme.qml"))];
        assert_eq!(destinos_no_texto("PageStack {\n    Principal {\n    }\n}", std::path::Path::new("/app"), &lista), ["Principal.qml"]);
        let mapa = montar(
            &[
                ("Principal.qml".to_string(), em("/app/Principal.qml", M)),
                ("Alarme.qml".to_string(), em("/app/alarm/Alarme.qml", AL)),
                ("Edita.qml".to_string(), em("/app/alarm/Edita.qml", VAZIA)),
            ],
            "Principal.qml",
            &[],
        );
        let tipos: Vec<(&str, &str)> = mapa.alertas.iter().map(|a| (a.tipo, a.detalhe.as_str())).collect();
        assert!(!tipos.iter().any(|(t, _)| *t == "inalcancavel"), "{tipos:?}");
        assert!(!tipos.iter().any(|(t, d)| *t == "sem-saida" && *d != "Edita.qml"), "{tipos:?}");
    }

    /// Duas páginas com o mesmo nome em pastas diferentes: a seta vai para a certa
    /// (pelo caminho escrito a partir da pasta do arquivo), nem destino quebrado
    /// nem a mais rasa.
    #[test]
    fn mesmo_nome_em_pastas_diferentes_nao_se_confunde() {
        let em = |caminho: &str, texto: &str| {
            crate::qml_source::parse(std::path::Path::new(caminho), texto).expect("parse")
        };
        let ir = "import QtQuick 2.12\n\nPage {\n    Button { id: ir\n        onClicked: pageStack.push(Qt.resolvedUrl(\"../timer/Main.qml\")) }\n}\n";
        let mapa = montar(
            &[
                ("Main.qml".to_string(), em("/app/alarm/Main.qml", ir)),
                ("timer/Main.qml".to_string(), em("/app/timer/Main.qml", "import QtQuick 2.12\n\nPage {\n}\n")),
            ],
            "Main.qml",
            &[],
        );
        assert!(mapa.setas.iter().any(|s| s.de == "Main.qml" && s.para == "timer/Main.qml"), "{:?}", mapa.setas);
        assert!(mapa.alertas.is_empty(), "{:?}", mapa.alertas.iter().map(|a| (a.tipo, &a.detalhe)).collect::<Vec<_>>());
    }

    /// Comentário e `lista.pop()` de JavaScript não contam como navegação.
    #[test]
    fn comentario_e_pop_de_lista_nao_contam() {
        assert_eq!(destinos_push("// pageStack.push(Qt.resolvedUrl(\"A.qml\"))\nx.push(1)"), Vec::<String>::new());
        assert!(volta_no_codigo("pageStack.pop()"));
        assert!(volta_no_codigo("mainStack.pop()"));
        assert!(!volta_no_codigo("tmp.pop()"));
        assert!(!volta_no_codigo("// pageStack.pop()"));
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
