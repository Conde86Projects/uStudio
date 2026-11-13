//! Painel Código: ler e gravar o texto de páginas e arquivos do projeto.
//!
//! Código movido do `stage.rs` sem mudar o comportamento: os itens
//! `pub` seguem acessíveis como `crate::stage::nome` (reexportados).

use super::*;

/// Texto atual da página aberta (o editor lê o real, T37).
pub fn codigo_ler_em(estado: &EstadoCanvas) -> Result<String, String> {
    std::fs::read_to_string(caminho_pagina(estado)).map_err(|e| format!("ler: {e}"))
}

/// Texto pelo `PRONTO`.
pub fn codigo_ler() -> Result<String, String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    codigo_ler_em(&estado)
}

/// Texto de outra página (só leitura, sem trocar a aberta): o Rodar mostra a
/// quebrada na linha sem reestagiar (reestagiar parseia tudo e recusaria).
/// Recusa nome com separador, escondido ou fora de `pages/`.
pub fn codigo_ler_pagina_em(estado: &EstadoCanvas, nome: &str) -> Result<String, String> {
    if nome.contains(['/', '\\']) || nome.starts_with('.') || !nome.ends_with(".qml") {
        return Err(format!("página fora de qml/pages: {nome}"));
    }
    let caminho = estado.origem.join("pages").join(nome);
    std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))
}

/// Texto de outra página pelo `PRONTO`.
pub fn codigo_ler_pagina(nome: &str) -> Result<String, String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    codigo_ler_pagina_em(&estado, nome)
}

/// Linha 1-based do objeto (o `</>` pula para ela, T37).
pub fn codigo_linha_em(estado: &EstadoCanvas, chave: &str) -> Result<usize, String> {
    estado
        .todos
        .iter()
        .find(|i| i.chave == chave)
        .map(|i| i.linha)
        .ok_or_else(|| format!("chave fora do mapa: {chave}"))
}

/// Linha pelo `PRONTO`.
pub fn codigo_linha(chave: &str) -> Result<usize, String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    codigo_linha_em(&estado, chave)
}

/// Chave do objeto na linha (código→clique, T37): o mais interno, subindo
/// até um marcado. Erro quando nenhum cobre a linha.
pub fn codigo_objeto_em(estado: &EstadoCanvas, linha: usize) -> Result<String, String> {
    let caminho = caminho_pagina(estado);
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("parse: {e}"))?;
    let mut ini = 0;
    for _ in 1..linha {
        ini = texto[ini..]
            .find('\n')
            .map(|p| ini + p + 1)
            .unwrap_or(texto.len());
    }
    // Mira no conteúdo (o recuo pertence ao pai, não ao objeto).
    while texto[ini..].starts_with([' ', '\t']) {
        ini += 1;
    }
    let mut melhor: Option<usize> = None;
    for (n, objeto) in doc.objects.iter().enumerate() {
        if objeto.span.start <= ini && ini < objeto.span.end {
            let cabe = match melhor {
                Some(m) => doc.objects[m].span.len() > objeto.span.len(),
                None => true,
            };
            if cabe {
                melhor = Some(n);
            }
        }
    }
    let mut n = melhor.ok_or("nenhum objeto nessa linha")?;
    let nome = nome_chave(estado, &caminho)?;
    loop {
        let chave = format!("us:{nome}#{n}");
        if estado.mapa.contains_key(&chave) {
            return Ok(chave);
        }
        n = (0..doc.objects.len())
            .find(|p| doc.objeto(*p).children.contains(&n))
            .ok_or("nenhum objeto nessa linha")?;
    }
}

/// Chave pelo `PRONTO`.
pub fn codigo_objeto(linha: usize) -> Result<String, String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    codigo_objeto_em(&estado, linha)
}

/// Salva o texto inteiro do editor: parseia antes (recusa com a linha),
/// empilha no `Historico` e reestagia (T37).
pub fn codigo_salvar_em(estado: &mut EstadoCanvas, texto: &str) -> Result<(), String> {
    let caminho = caminho_pagina(estado);
    estado
        .sessao
        .substituir(&caminho, texto)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok(())
}

/// Salva pelo `PRONTO` (`"ok"` ou `"erro: …"` com a linha).
pub fn codigo_salvar(texto: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match codigo_salvar_em(&mut guarda, texto) {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("erro: {e}"),
    }
}

// ── Arquivos do projeto no painel Código (T3.8) ───────────────────────

/// Arquivos que o painel Código mostra, relativos à raiz: os do clickable
/// na raiz (`clickable.yaml`, manifesto, apparmor, desktop) e todo `.qml`.
pub fn codigo_arquivos_em(estado: &EstadoCanvas) -> Result<Vec<String>, String> {
    let raiz = raiz_projeto(estado)?;
    let mut lista: Vec<String> = std::fs::read_dir(&raiz)
        .map_err(|e| format!("ler a pasta do projeto: {e}"))?
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            ["clickable.yaml", "clickable.yml", "clickable.json"].contains(&n.as_str())
                || n.starts_with("manifest.json")
                || [".apparmor", ".desktop"].iter().any(|x| n.ends_with(x))
        })
        .collect();
    lista.sort();
    let mut qmls = Vec::new();
    let mut pendentes = vec![estado.origem.clone()];
    while let Some(dir) = pendentes.pop() {
        for e in std::fs::read_dir(&dir).map_err(|e| format!("ler {}: {e}", dir.display()))?.flatten() {
            let p = e.path();
            if p.is_dir() {
                pendentes.push(p);
            } else if p.extension().is_some_and(|x| x == "qml") {
                if let Ok(rel) = p.strip_prefix(&raiz) {
                    qmls.push(rel.to_string_lossy().into_owned());
                }
            }
        }
    }
    qmls.sort();
    lista.extend(qmls);
    Ok(lista)
}

/// Caminho absoluto de um arquivo da lista; o que não está nela recusa
/// (nada de `../` nem caminho de fora do projeto).
pub(super) fn arquivo_do_projeto(estado: &EstadoCanvas, rel: &str) -> Result<PathBuf, String> {
    if !codigo_arquivos_em(estado)?.iter().any(|a| a == rel) {
        return Err(format!("fora dos arquivos do projeto: {rel}"));
    }
    Ok(raiz_projeto(estado)?.join(rel))
}

/// Texto de um arquivo do projeto.
pub fn codigo_ler_arquivo_em(estado: &EstadoCanvas, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(arquivo_do_projeto(estado, rel)?).map_err(|e| format!("ler {rel}: {e}"))
}

/// Grava um arquivo do projeto: `.qml` pela sessão (desfazer e checagem de
/// sintaxe); os outros direto (gravação atômica), com JSON validado antes.
pub fn codigo_salvar_arquivo_em(estado: &mut EstadoCanvas, rel: &str, texto: &str) -> Result<(), String> {
    let caminho = arquivo_do_projeto(estado, rel)?;
    if rel.ends_with(".qml") {
        estado.sessao.substituir(&caminho, texto).map_err(|e| e.to_string())?;
        reestagiar(estado)?;
        return Ok(());
    }
    if (rel.starts_with("manifest.json") && !rel.ends_with(".in")) || rel.ends_with(".apparmor") {
        serde_json::from_str::<serde_json::Value>(texto)
            .map_err(|e| format!("JSON inválido em {rel}: linha {} ({e})", e.line()))?;
    }
    crate::sessao::gravar_atomico(&caminho, texto).map_err(|e| format!("gravar {rel}: {e}"))
}

/// `git diff` do arquivo (`""` = sem mudanças); projeto sem git explica.
pub fn codigo_diff_em(estado: &EstadoCanvas, rel: &str) -> Result<String, String> {
    let caminho = arquivo_do_projeto(estado, rel)?;
    let raiz = raiz_projeto(estado)?;
    let saida = std::process::Command::new("git")
        .args(["-C"])
        .arg(&raiz)
        .args(["diff", "--no-color", "--"])
        .arg(&caminho)
        .output()
        .map_err(|_| "sem git: instale o git para ver as mudanças".to_string())?;
    if !saida.status.success() {
        return Err("o projeto não usa git (sem histórico para comparar)".to_string());
    }
    Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
}

/// Os quatro pelo `PRONTO`: `"ok|…"` ou `"erro: …"`.
pub fn codigo_arquivo(acao: &str, rel: &str, texto: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    let r = match acao {
        "listar" => codigo_arquivos_em(&guarda).map(|l| l.join("\n")),
        "ler" => codigo_ler_arquivo_em(&guarda, rel),
        "salvar" => codigo_salvar_arquivo_em(&mut guarda, rel, texto).map(|()| String::new()),
        "diff" => codigo_diff_em(&guarda, rel),
        _ => Err(format!("ação desconhecida: {acao}")),
    };
    match r {
        Ok(t) => format!("ok|{t}"),
        Err(e) => format!("erro: {e}"),
    }
}
