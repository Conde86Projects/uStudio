//! Importar um projeto QML solto: acha as páginas e componentes, copia o original e ajusta os caminhos.

use super::listar_qml;

/// Páginas fora do lugar (gitlab #4), como caminho a partir de `qml/`: os
/// `.qml` soltos em `qml/` e, nas subpastas, os que têm uma `Page` na raiz.
/// O arquivo de entrada do app fica onde está: o `Main.qml` e o que o
/// `.desktop` manda abrir (`Exec=qmlscene qml/MeuApp.qml`). `qml/pages` e `qml/components` já estão no lugar.
/// É o que o Importar leva para `qml/pages`.
#[must_use]
pub fn importaveis(raiz: &std::path::Path) -> Vec<String> {
    let qml = raiz.join("qml");
    let atalhos: Vec<String> = std::fs::read_dir(raiz)
        .map(|itens| {
            itens
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().contains(".desktop"))
                .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                .collect()
        })
        .unwrap_or_default();
    let entrada = |n: &str| {
        n.eq_ignore_ascii_case("main.qml")
            || atalhos.iter().any(|t| t.contains(&format!("qml/{n}")))
    };
    let mut achados: Vec<String> = listar_qml(&qml).into_iter().filter(|n| !entrada(n)).collect();
    let mut pilha: Vec<std::path::PathBuf> = std::fs::read_dir(&qml)
        .map(|itens| itens.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    pilha.retain(|p| p.is_dir() && p != &qml.join("pages") && p != &qml.join("components"));
    while let Some(pasta) = pilha.pop() {
        for nome in listar_qml(&pasta) {
            let caminho = pasta.join(&nome);
            if std::fs::read_to_string(&caminho).is_ok_and(|t| raiz_e_pagina(&t)) {
                achados.push(relativo(&caminho, &qml));
            }
        }
        if let Ok(itens) = std::fs::read_dir(&pasta) {
            pilha.extend(itens.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
        }
    }
    achados.sort();
    achados
}

/// O objeto raiz do QML é uma página (`Page`, `MinhaPage`…)?
pub(super) fn raiz_e_pagina(texto: &str) -> bool {
    let mut em_comentario = false;
    for linha in texto.lines().map(str::trim) {
        if em_comentario {
            em_comentario = !linha.contains("*/");
            continue;
        }
        if linha.starts_with("/*") {
            em_comentario = !linha.contains("*/");
            continue;
        }
        if linha.is_empty()
            || linha.starts_with("//")
            || linha.starts_with("import ")
            || linha.starts_with("pragma ")
            || linha.starts_with(".pragma")
        {
            continue;
        }
        let tipo = linha.split(|c: char| c == '{' || c.is_whitespace()).next().unwrap_or("");
        return tipo.ends_with("Page");
    }
    false
}

/// Importar: move as páginas de [`importaveis`] para `qml/pages` e acerta
/// os caminhos (`import "…"`, `Qt.resolvedUrl("…")`,
/// `Qt.createComponent("…")`, `source: "…"`, e as entradas de `.qrc`) nos
/// arquivos movidos e nos `.qml` e `.js` que apontavam para eles.
/// Quem usava as páginas pelo nome ganha o `import` da pasta nova, e a
/// página que usava vizinhos que ficaram ganha o da pasta antiga. Devolve
/// quantas moveu.
///
/// # Erros
///
/// Nada a mover, nome repetido (entre as páginas ou em `qml/pages`) ou
/// `.qml` que o Designer não consegue ler recusam sem tocar o disco.
pub fn importar(raiz: &std::path::Path) -> Result<usize, String> {
    use std::path::{Path, PathBuf};
    let qml = raiz.join("qml");
    let paginas = qml.join("pages");
    let mover: Vec<PathBuf> = importaveis(raiz).iter().map(|r| qml.join(r)).collect();
    if mover.is_empty() {
        return Err("nada a importar: sem páginas fora de qml/pages".to_string());
    }
    let nome_de = |c: &Path| c.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut nomes = std::collections::HashSet::new();
    for caminho in &mover {
        let nome = nome_de(caminho);
        if paginas.join(&nome).exists() {
            return Err(format!("já existe qml/pages/{nome}"));
        }
        if !nomes.insert(nome.clone()) {
            return Err(format!("duas páginas com o mesmo nome: {nome}"));
        }
    }
    let movido = |alvo: &Path| mover.iter().any(|m| m == alvo);
    // Onde o alvo vai estar depois do Importar.
    let destino = |alvo: &Path| {
        if movido(alvo) {
            paginas.join(nome_de(alvo))
        } else {
            alvo.to_path_buf()
        }
    };
    let saiu_pagina = |pasta: &Path| mover.iter().any(|m| m.parent() == Some(pasta));

    let mut arquivos = Vec::new();
    let mut pilha = vec![qml.clone()];
    while let Some(pasta) = pilha.pop() {
        for caminho in std::fs::read_dir(&pasta)
            .map_err(|e| format!("ler {}: {e}", pasta.display()))?
            .flatten()
            .map(|e| e.path())
        {
            if caminho.is_dir() {
                pilha.push(caminho);
            } else if caminho.extension().is_some_and(|x| x == "qml" || x == "js") {
                arquivos.push(caminho);
            }
        }
    }
    arquivos.sort();
    // Tudo calculado antes de gravar: erro de leitura não deixa pela metade.
    let mut gravar: Vec<(PathBuf, String, Option<PathBuf>)> = Vec::new();
    for caminho in &arquivos {
        let antiga = caminho.parent().unwrap_or(&qml);
        let vai = movido(caminho);
        let nova = if vai { paginas.as_path() } else { antiga };
        let texto = std::fs::read_to_string(caminho)
            .map_err(|e| format!("ler {}: {e}", caminho.display()))?;
        // O Designer lê todo `.qml` ao abrir: se algum não passa, o projeto
        // não abriria depois de movido. Recusa antes de mexer.
        // O `.js` só tem caminhos a acertar (`Qt.createComponent("…")`).
        let e_qml = caminho.extension().is_some_and(|x| x == "qml");
        if e_qml {
            crate::qml_source::parse(caminho, &texto)
                .map_err(|e| format!("parse {}: {e}", relativo(caminho, &qml)))?;
        }
        let mut novo = trocar_caminhos(&texto, |p| {
            let alvo = arrumar(&antiga.join(p));
            if !alvo.exists() || !(vai || movido(&alvo)) {
                return None;
            }
            let r = relativo(&destino(&alvo), nova);
            let r = if r.is_empty() { ".".to_string() } else { r };
            // `"imagens/" + nome`: a barra do fim faz parte do texto.
            let r = if p.ends_with('/') { format!("{r}/") } else { r };
            (r != p).then_some(r)
        });
        // Tipos usados só pelo nome (mesma pasta) deixam de ser vizinhos.
        let extra = if !e_qml {
            None
        } else if vai {
            arquivos
                .iter()
                // Em `qml/` só fica a entrada do app, que ninguém usa como tipo.
                .any(|a| antiga != qml && a.parent() == Some(antiga) && !movido(a))
                .then(|| relativo(antiga, &paginas))
        } else {
            let importa_pasta = texto.lines().any(|l| {
                l.trim_start().starts_with("import ")
                    && l.split('"').nth(1).is_some_and(|p| saiu_pagina(&arrumar(&antiga.join(p))))
            });
            (antiga != paginas && (saiu_pagina(antiga) || importa_pasta))
                .then(|| relativo(&paginas, antiga))
        };
        if let Some(pasta) = extra {
            let fim = novo
                .lines()
                .take_while(|l| !l.contains('{'))
                .filter(|l| l.trim_start().starts_with("import "))
                .last()
                .map(|l| l.as_ptr() as usize - novo.as_ptr() as usize + l.len());
            if let Some(fim) = fim {
                novo.insert_str(fim, &format!("\nimport \"{pasta}\""));
            }
        }
        if vai || novo != texto {
            gravar.push((nova.join(nome_de(caminho)), novo, vai.then(|| caminho.clone())));
        }
    }
    // `.qrc` lista cada arquivo: a entrada acompanha a página.
    for pasta in [raiz, qml.as_path()] {
        let Ok(itens) = std::fs::read_dir(pasta) else {
            continue;
        };
        let mut qrcs: Vec<PathBuf> = itens.flatten().map(|e| e.path()).collect();
        qrcs.sort();
        for qrc in qrcs {
            if qrc.extension().is_none_or(|x| x != "qrc") {
                continue;
            }
            let texto = std::fs::read_to_string(&qrc)
                .map_err(|e| format!("ler {}: {e}", qrc.display()))?;
            let novo: String = texto
                .split_inclusive('\n')
                .map(|linha| {
                    let entrada = linha.find("</file>").and_then(|fim| {
                        linha[..fim].rfind('>').map(|ini| (ini + 1, fim))
                    });
                    match entrada {
                        Some((ini, fim)) if movido(&arrumar(&pasta.join(linha[ini..fim].trim()))) => {
                            let alvo = destino(&arrumar(&pasta.join(linha[ini..fim].trim())));
                            format!("{}{}{}", &linha[..ini], relativo(&alvo, pasta), &linha[fim..])
                        }
                        _ => linha.to_string(),
                    }
                })
                .collect();
            if novo != texto {
                gravar.push((qrc, novo, None));
            }
        }
    }
    // Cópia de segurança dos arquivos que já existem e vão mudar ou sair,
    // numa pasta AO LADO do projeto (dentro dele o clickable a empacotaria).
    // Se algo falhar no meio, o projeto volta ao que era.
    let tocados: Vec<PathBuf> = gravar
        .iter()
        .flat_map(|(d, _, a)| [Some(d), a.as_ref()])
        .flatten()
        .filter(|c| c.exists())
        .cloned()
        .collect();
    let copia = copia_de_seguranca(raiz, &tocados)?;
    let pages_existia = paginas.exists();
    let escrever = || -> Result<(), String> {
        std::fs::create_dir_all(&paginas).map_err(|e| format!("criar qml/pages: {e}"))?;
        for (destino, texto, _) in &gravar {
            std::fs::write(destino, texto)
                .map_err(|e| format!("gravar {}: {e}", destino.display()))?;
        }
        // O original só sai depois que a cópia nova está no disco.
        for antigo in gravar.iter().filter_map(|(_, _, antigo)| antigo.as_ref()) {
            std::fs::remove_file(antigo)
                .map_err(|e| format!("apagar {}: {e}", antigo.display()))?;
        }
        Ok(())
    };
    if let Err(e) = escrever() {
        // Desfaz: o que existia volta da cópia, o que era novo sai.
        let mut voltou = true;
        for c in &tocados {
            let de = copia.join(c.strip_prefix(raiz).unwrap_or(c));
            // Só o que mudou (o arquivo que nem aceitou a gravação segue igual).
            if std::fs::read(c).ok() != std::fs::read(&de).ok() {
                voltou &= std::fs::copy(&de, c).is_ok();
            }
        }
        for (destino, _, _) in &gravar {
            if !tocados.contains(destino) {
                let _ = std::fs::remove_file(destino);
            }
        }
        if !pages_existia {
            let _ = std::fs::remove_dir(&paginas);
        }
        if voltou {
            let _ = std::fs::remove_dir_all(&copia);
        }
        return Err(e);
    }
    Ok(mover.len())
}

/// Copia `arquivos` (dentro de `raiz`, mesma árvore) para
/// `<raiz>.antes-do-importar-<segundos>`, ao lado do projeto.
pub(super) fn copia_de_seguranca(
    raiz: &std::path::Path,
    arquivos: &[std::path::PathBuf],
) -> Result<std::path::PathBuf, String> {
    let segundos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let nome = raiz.file_name().unwrap_or_default().to_string_lossy();
    let copia = raiz.with_file_name(format!("{nome}.antes-do-importar-{segundos}"));
    for c in arquivos {
        let destino = copia.join(c.strip_prefix(raiz).unwrap_or(c));
        let pasta = destino.parent().unwrap_or(&copia);
        std::fs::create_dir_all(pasta)
            .and_then(|()| std::fs::copy(c, &destino).map(|_| ()))
            .map_err(|e| format!("cópia de segurança: {e}"))?;
    }
    Ok(copia)
}

/// Tira `.` e resolve `..` no texto do caminho (sem ir ao disco).
pub(super) fn arrumar(caminho: &std::path::Path) -> std::path::PathBuf {
    let mut saida = std::path::PathBuf::new();
    for parte in caminho.components() {
        match parte {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                saida.pop();
            }
            outra => saida.push(outra),
        }
    }
    saida
}

/// Caminho de `de` até `alvo` com `/` (os dois absolutos e arrumados).
pub(super) fn relativo(alvo: &std::path::Path, de: &std::path::Path) -> String {
    let comum = alvo
        .components()
        .zip(de.components())
        .take_while(|(a, b)| a == b)
        .count();
    let sobe = de.components().count() - comum;
    let mut partes: Vec<String> = vec!["..".to_string(); sobe];
    partes.extend(
        alvo.components()
            .skip(comum)
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    partes.join("/")
}

/// Passa `troca` em cada caminho relativo do QML: o do `import "…"`, o do
/// `resolvedUrl("…")`, o do `createComponent("…")` e o de `source: "…"` ou
/// `source = "…"`. `None` deixa como está.
pub(super) fn trocar_caminhos(texto: &str, troca: impl Fn(&str) -> Option<String>) -> String {
    let mut saida = String::with_capacity(texto.len());
    for linha in texto.split_inclusive('\n') {
        let importa = linha.trim_start().starts_with("import ");
        let mut resto = linha;
        let mut primeiro = true;
        while let Some(abre) = resto.find(['"', '\'']) {
            let aspas = resto.as_bytes()[abre] as char;
            let Some(fecha) = resto[abre + 1..].find(aspas).map(|f| abre + 1 + f) else {
                break;
            };
            let antes = resto[..abre].trim_end();
            let valor = &resto[abre + 1..fecha];
            let e_caminho = (importa && primeiro)
                || antes.ends_with("resolvedUrl(")
                || antes.ends_with("createComponent(")
                || antes.ends_with("ource:")
                || antes.ends_with("ource =")
                || antes.ends_with("ource=");
            let relativo = !valor.is_empty() && !valor.starts_with('/') && !valor.contains(':');
            saida.push_str(&resto[..=abre]);
            match (e_caminho && relativo).then(|| troca(valor)).flatten() {
                Some(novo) => saida.push_str(&novo),
                None => saida.push_str(valor),
            }
            saida.push(aspas);
            resto = &resto[fecha + 1..];
            primeiro = false;
        }
        saida.push_str(resto);
    }
    saida
}
