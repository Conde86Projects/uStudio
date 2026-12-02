//! Páginas e componentes: criar, apagar, duplicar, renomear, Main.qml.
//!
//! Código movido do `stage.rs` sem mudar o comportamento: os itens
//! `pub` seguem acessíveis como `crate::stage::nome` (reexportados).

use super::*;

/// Nome de página válido (`Nome` ou `Nome.qml`, só ASCII alfanumérico).
pub(super) fn normalizar_pagina(nome: &str) -> Result<String, String> {
    let base = nome.strip_suffix(".qml").unwrap_or(nome);
    let valido = !base.is_empty()
        && base.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && base.chars().all(|c| c.is_ascii_alphanumeric());
    if valido {
        Ok(format!("{base}.qml"))
    } else {
        Err(format!("nome de página inválido: {nome}"))
    }
}

/// Nome de arquivo que JÁ existe no app (a estrutura livre aceita `minha_pagina.qml`,
/// `Pagina-2.qml`…): só recusa o que sairia da pasta. O nome de um arquivo NOVO
/// passa pelo `normalizar_pagina`, que exige nome de tipo QML.
pub(super) fn normalizar_existente(nome: &str) -> Result<String, String> {
    let base = nome.rsplit('/').next().unwrap_or(nome);
    let base = base.strip_suffix(".qml").unwrap_or(base);
    if base.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && base.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        Ok(format!("{base}.qml"))
    } else {
        Err(format!("nome de página inválido: {nome}"))
    }
}

/// Cria a página do molde `Page` (imports da aberta, `id` do arquivo) e
/// abre ela (T35). Devolve o arquivo (`Ajuda.qml`).
pub fn criar_em(estado: &mut EstadoCanvas, nome: &str) -> Result<String, String> {
    use ustudio_core::catalog::Catalogo;
    travado(estado)?;
    let arquivo = normalizar_pagina(nome)?;
    nome_sem_uso(estado, &arquivo)?;
    // Nasce na pasta da página aberta (a estrutura do app manda, #16); aberto um
    // componente, em `pages/`.
    let aberta = caminho_pagina(estado);
    let caminho = match aberta.parent() {
        Some(pasta) if !estado.pagina.starts_with("qml/components/") => pasta.join(&arquivo),
        _ => estado.origem.join("pages").join(&arquivo),
    };
    // A nova nasce no mesmo mundo da aberta (mesmos `import`).
    let atual =
        std::fs::read_to_string(caminho_pagina(estado)).map_err(|e| format!("ler página: {e}"))?;
    let mut imports: Vec<String> = atual
        .lines()
        .take_while(|l| l.starts_with("import "))
        .map(str::to_string)
        .collect();
    if imports.is_empty() {
        imports = vec![
            "import QtQuick 2.15".to_string(),
            "import Lomiri.Components 1.3".to_string(),
        ];
    }
    let base = arquivo.strip_suffix(".qml").unwrap_or(&arquivo);
    let mut letra = base.chars();
    let Some(inicial) = letra.next() else {
        return Err(format!("nome de página inválido: {nome}"));
    };
    let id = format!("{}{}", inicial.to_lowercase(), letra.as_str());
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
    let molde = cat
        .molde_com_id("Page", &id)
        .map_err(|e| format!("molde: {e}"))?;
    let texto = format!("{}\n\n{}\n", imports.join("\n"), molde.trim_end());
    estado
        .sessao
        .criar(&caminho, &texto)
        .map_err(|e| e.to_string())?;
    estado.pagina = rota_de(estado, &caminho);
    reestagiar(estado)?;
    Ok(arquivo)
}

/// Cria pelo `PRONTO` (`"ok|Arq.qml"` ou `"erro: …"`).
pub fn criar(nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match criar_em(&mut guarda, nome) {
        Ok(arquivo) => format!("ok|{arquivo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Apaga a página (T35). Devolve o apagado e a página aberta depois: se
/// era a aberta ou a inicial, cai para a primeira que restou (a inicial é
/// remarcada). Recusa a última.
pub fn apagar_em(estado: &mut EstadoCanvas, nome: &str) -> Result<(String, String), String> {
    travado(estado)?;
    let caminho = arquivo_da_pagina(estado, nome)?;
    let arquivo = com_qml(nome);
    let raiz = crate::projeto::raiz_de(&estado.origem).ok_or("sem raiz do projeto")?;
    let projeto = crate::projeto::abrir(&raiz).map_err(|e| format!("projeto: {e}"))?;
    let mut restantes: Vec<String> = projeto
        .paginas
        .into_iter()
        .filter(|p| p != &arquivo)
        .collect();
    restantes.sort();
    let Some(primeira) = restantes.first().cloned() else {
        return Err("última página: não apago".to_string());
    };
    let atual_nome = estado
        .pagina
        .rsplit('/')
        .next()
        .unwrap_or(&estado.pagina)
        .to_string();
    estado.sessao.apagar(&caminho).map_err(|e| e.to_string())?;
    if projeto.home.as_deref() == Some(arquivo.as_str()) {
        crate::projeto::marcar_inicial(&raiz, &primeira).map_err(|e| format!("inicial: {e}"))?;
    }
    // O app não pode abrir a página apagada: passa a abrir a inicial.
    let inicial = projeto
        .home
        .clone()
        .filter(|h| *h != arquivo)
        .unwrap_or_else(|| primeira.clone());
    apontar_main(estado, Some(&arquivo), &inicial)?;
    let nova = if atual_nome == arquivo {
        primeira
    } else {
        atual_nome
    };
    estado.pagina = rota_de(estado, &arquivo_da_pagina(estado, &nova)?);
    reestagiar(estado)?;
    Ok((arquivo, nova))
}

/// Apaga pelo `PRONTO` (`"ok|aberta"` ou `"erro: …"`).
pub fn apagar(nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match apagar_em(&mut guarda, nome) {
        Ok((_, nova)) => format!("ok|{nova}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Duplica a página como `NomeCopia.qml` (ou `NomeCopia2.qml`…), com o
/// mesmo texto, e a abre. Fora do desfazer, como criar e apagar (T35).
pub fn duplicar_pagina_em(estado: &mut EstadoCanvas, nome: &str) -> Result<String, String> {
    duplicar_arquivo_em(estado, "pages", nome)
}

/// Duplica o componente como `NomeCopia.qml` e abre a cópia.
pub fn duplicar_componente_em(estado: &mut EstadoCanvas, nome: &str) -> Result<String, String> {
    duplicar_arquivo_em(estado, "components", nome)
}

/// Cópia de `qml/{pasta}/Nome.qml` no primeiro `NomeCopia{n}.qml` livre
/// (nem página nem componente com o nome), aberta no canvas.
pub(super) fn duplicar_arquivo_em(estado: &mut EstadoCanvas, pasta: &str, nome: &str) -> Result<String, String> {
    travado(estado)?;
    let arquivo = normalizar_pagina(nome)?;
    let dir = estado.origem.join(pasta);
    let texto = std::fs::read_to_string(dir.join(&arquivo))
        .map_err(|_| format!("fora de qml/{pasta}: {arquivo}"))?;
    let base = arquivo.strip_suffix(".qml").unwrap_or(&arquivo);
    let copia = (1..)
        .map(|n| if n == 1 { format!("{base}Copia.qml") } else { format!("{base}Copia{n}.qml") })
        .find(|c| nome_sem_uso(estado, c).is_ok())
        .unwrap_or_default();
    estado
        .sessao
        .criar(&dir.join(&copia), &texto)
        .map_err(|e| e.to_string())?;
    estado.pagina = format!("qml/{pasta}/{copia}");
    reestagiar(estado)?;
    Ok(copia)
}

/// Reescreve vários arquivos e depois roda `depois` (o `rename` do arquivo),
/// tudo ou nada: o texto novo de cada um é conferido antes de gravar qualquer
/// um, e se algo falhar no meio (ou o `depois` falhar) o que já foi gravado é
/// desfeito, sem deixar referência apontando para o nome que não existe.
pub(super) fn trocar_e_depois(
    estado: &mut EstadoCanvas,
    trocas: &[(PathBuf, String)],
    depois: impl FnOnce(&mut EstadoCanvas) -> Result<(), String>,
) -> Result<(), String> {
    for (caminho, novo) in trocas {
        ustudio_core::qml_source::parse(caminho, novo)
            .map_err(|e| format!("{}: {e}", caminho.display()))?;
    }
    let mut feitas = 0;
    let mut falha = None;
    for (caminho, novo) in trocas {
        match estado.sessao.substituir(caminho, novo) {
            Ok(_) => feitas += 1,
            Err(e) => {
                falha = Some(e.to_string());
                break;
            }
        }
    }
    if falha.is_none() {
        falha = depois(estado).err();
    }
    match falha {
        None => Ok(()),
        Some(e) => {
            for _ in 0..feitas {
                let _ = estado.sessao.desfazer();
            }
            Err(e)
        }
    }
}

/// Renomeia o componente e cada uso dele (`Antigo {` vira `Novo {` nas
/// páginas e nos outros componentes). Fora do desfazer, como renomear página.
pub fn renomear_componente_em(
    estado: &mut EstadoCanvas,
    antigo: &str,
    novo: &str,
) -> Result<String, String> {
    travado(estado)?;
    let de = normalizar_existente(antigo)?;
    let para = normalizar_pagina(novo)?;
    if de == para {
        return Err(format!("mesmo nome: {de}"));
    }
    let dir = estado.origem.join("components");
    let origem = dir.join(&de);
    if !origem.is_file() {
        return Err(format!("componente fora de qml/components: {de}"));
    }
    nome_sem_uso(estado, &para)?;
    let tipo_de = de.trim_end_matches(".qml");
    let tipo_para = para.trim_end_matches(".qml");
    let mut trocas: Vec<(PathBuf, String)> = Vec::new();
    for pasta in ["pages", "components"] {
        let mut nomes: Vec<String> = std::fs::read_dir(estado.origem.join(pasta))
            .map(|d| d.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string())).collect())
            .unwrap_or_default();
        nomes.sort();
        for n in nomes.into_iter().filter(|n| n.ends_with(".qml") && *n != de) {
            let caminho = estado.origem.join(pasta).join(&n);
            let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
            let mut saida = String::with_capacity(texto.len());
            let mut trocou = false;
            for pedaco in texto.split_inclusive('\n') {
                // Mesma regra do `quem_usa_em`: o tipo no começo da linha, seguido de `{`.
                let recuo = pedaco.len() - pedaco.trim_start().len();
                match pedaco[recuo..].strip_prefix(tipo_de) {
                    Some(depois) if depois.trim_start().starts_with('{') => {
                        trocou = true;
                        saida.push_str(&pedaco[..recuo]);
                        saida.push_str(tipo_para);
                        saida.push_str(depois);
                    }
                    _ => saida.push_str(pedaco),
                }
            }
            if trocou {
                trocas.push((caminho, saida));
            }
        }
    }
    let destino = dir.join(&para);
    trocar_e_depois(estado, &trocas, |estado| {
        std::fs::rename(&origem, &destino).map_err(|e| format!("renomear: {e}"))?;
        estado.sessao.renomear(&origem, &destino);
        Ok(())
    })?;
    if estado.pagina == format!("qml/components/{de}") {
        estado.pagina = format!("qml/components/{para}");
    }
    reestagiar(estado)?;
    Ok(para)
}

/// Renomeia o componente pelo `PRONTO` (`"ok|Novo.qml"` ou `"erro: …"`).
pub fn renomear_componente(antigo: &str, novo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    renomear_componente_em(&mut guarda, antigo, novo)
        .map_or_else(|e| format!("erro: {e}"), |n| format!("ok|{n}"))
}

/// Duplica pelo `PRONTO` (`"ok|Copia.qml"` ou `"erro: …"`).
pub fn duplicar_pagina(nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match duplicar_pagina_em(&mut guarda, nome) {
        Ok(copia) => format!("ok|{copia}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// As páginas que abrem esta (um `push` para `"Nome.qml"`, a mesma regra
/// do renomear): o aviso antes de apagar.
pub fn quem_abre_em(estado: &EstadoCanvas, nome: &str) -> Result<Vec<String>, String> {
    let caminho = arquivo_da_pagina(estado, nome)?;
    let arquivo = nome_arquivo(&caminho)?;
    // `"Nome.qml"` ou com pasta (`"../ui/Nome.qml"`), como os apps escrevem.
    let (so, com_pasta) = (format!("\"{arquivo}\""), format!("/{arquivo}\""));
    Ok(crate::projeto::paginas_em(&estado.origem)
        .into_iter()
        .filter(|(n, _)| *n != com_qml(nome))
        .filter(|(_, rel)| {
            std::fs::read_to_string(estado.origem.join(rel)).is_ok_and(|t| {
                t.lines().any(|l| l.contains("push(") && (l.contains(so.as_str()) || l.contains(com_pasta.as_str())))
            })
        })
        .map(|(n, _)| n)
        .collect())
}

/// Quem abre pelo `PRONTO` (páginas separadas por vírgula, ou `"erro: …"`).
pub fn quem_abre(nome: &str) -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    quem_abre_em(&guarda, nome).map_or_else(|e| format!("erro: {e}"), |v| v.join(", "))
}

/// Onde o `id` do componente é usado fora do bloco dele (`Arquivo.qml:linha`):
/// o aviso antes de excluir. O `id` só vale no próprio arquivo.
pub fn usos_do_id_em(estado: &EstadoCanvas, chave: &str) -> Result<Vec<String>, String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let Some(id) = doc.objeto(obj).id.clone() else {
        return Ok(Vec::new());
    };
    let proprio = doc.objeto(obj).member_span.clone();
    let arquivo = nome_arquivo(&alvo.caminho)?;
    let ident = |c: char| c == '_' || c.is_ascii_alphanumeric();
    let texto = &doc.text;
    let mut linhas = Vec::new();
    let mut i = 0;
    while let Some(achou) = texto[i..].find(id.as_str()) {
        let pos = i + achou;
        let fim = pos + id.len();
        i = fim;
        let antes_ok = texto[..pos].chars().next_back().is_none_or(|a| !ident(a) && a != '.');
        let depois_ok = texto[fim..].chars().next().is_none_or(|d| !ident(d));
        if antes_ok && depois_ok && !proprio.contains(&pos) {
            let linha = doc.linha(pos);
            if !linhas.contains(&linha) {
                linhas.push(linha);
            }
        }
    }
    Ok(linhas.into_iter().map(|l| format!("{arquivo}:{l}")).collect())
}

/// Usos pelo `PRONTO` (separados por vírgula, ou `"erro: …"`).
pub fn usos_do_id(chave: &str) -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    usos_do_id_em(&guarda, chave).map_or_else(|e| format!("erro: {e}"), |v| v.join(", "))
}

/// O nome não pode estar em uso por página nem por componente: as chaves
/// do canvas usam só o nome do arquivo (`us:Cartao.qml#0`).
pub(super) fn nome_sem_uso(estado: &EstadoCanvas, arquivo: &str) -> Result<(), String> {
    for pasta in ["pages", "components"] {
        if estado.origem.join(pasta).join(arquivo).exists() {
            return Err(format!("já existe em qml/{pasta}: {arquivo}"));
        }
    }
    if crate::projeto::caminho_pagina(&estado.origem, arquivo).is_some() {
        return Err(format!("já existe uma página {arquivo}"));
    }
    Ok(())
}

/// Os componentes do projeto (`qml/components/*.qml`), em ordem.
pub fn componentes_em(estado: &EstadoCanvas) -> Vec<String> {
    let mut lista: Vec<String> = std::fs::read_dir(estado.origem.join("components"))
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
                .filter(|n| n.ends_with(".qml"))
                .collect()
        })
        .unwrap_or_default();
    lista.sort();
    lista
}

/// Componentes pelo `PRONTO`, um por linha.
pub fn componentes() -> String {
    PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .map(|estado| componentes_em(&estado).join("\n"))
        .unwrap_or_default()
}

/// Cria `qml/components/Nome.qml` (um `Item` com `id` e tamanho) e o abre
/// no canvas. Fora do desfazer, como criar página.
pub fn criar_componente_em(estado: &mut EstadoCanvas, nome: &str) -> Result<String, String> {
    travado(estado)?;
    let arquivo = normalizar_pagina(nome)?;
    nome_sem_uso(estado, &arquivo)?;
    let base = arquivo.strip_suffix(".qml").unwrap_or(&arquivo);
    let mut letra = base.chars();
    let id = letra
        .next()
        .map(|c| format!("{}{}", c.to_lowercase(), letra.as_str()))
        .unwrap_or_default();
    let texto = format!(
        "import QtQuick 2.15\nimport Lomiri.Components 1.3\n\nItem {{\n    id: {id}\n    width: units.gu(30)\n    height: units.gu(8)\n}}\n"
    );
    let caminho = estado.origem.join("components").join(&arquivo);
    estado
        .sessao
        .criar(&caminho, &texto)
        .map_err(|e| e.to_string())?;
    estado.pagina = format!("qml/components/{arquivo}");
    reestagiar(estado)?;
    Ok(arquivo)
}

/// Abre o componente no canvas.
pub fn abrir_componente_em(estado: &mut EstadoCanvas, nome: &str) -> Result<String, String> {
    let arquivo = normalizar_existente(nome)?;
    if !estado.origem.join("components").join(&arquivo).is_file() {
        return Err(format!("componente fora de qml/components: {arquivo}"));
    }
    estado.pagina = format!("qml/components/{arquivo}");
    reestagiar(estado)?;
    Ok(arquivo)
}

/// Apaga o componente. Se era o aberto, o canvas volta à página inicial.
/// Devolve o arquivo aberto depois.
pub fn apagar_componente_em(estado: &mut EstadoCanvas, nome: &str) -> Result<String, String> {
    travado(estado)?;
    let arquivo = normalizar_existente(nome)?;
    let caminho = estado.origem.join("components").join(&arquivo);
    if !caminho.is_file() {
        return Err(format!("componente fora de qml/components: {arquivo}"));
    }
    estado.sessao.apagar(&caminho).map_err(|e| e.to_string())?;
    if estado.pagina == format!("qml/components/{arquivo}") {
        let raiz = &crate::projeto::raiz_de(&estado.origem).ok_or("sem raiz do projeto")?;
        let projeto = crate::projeto::abrir(raiz).map_err(|e| format!("projeto: {e}"))?;
        let mut paginas = projeto.paginas.clone();
        paginas.sort();
        let volta = projeto
            .home
            .or_else(|| paginas.first().cloned())
            .ok_or("projeto sem páginas")?;
        estado.pagina = rota_de(estado, &arquivo_da_pagina(estado, &volta)?);
    }
    reestagiar(estado)?;
    Ok(estado.pagina.rsplit('/').next().unwrap_or_default().to_string())
}

/// As páginas e componentes que usam este (`Nome {`): o aviso antes de apagar.
pub fn quem_usa_em(estado: &EstadoCanvas, nome: &str) -> Result<Vec<String>, String> {
    let arquivo = normalizar_existente(nome)?;
    let tipo = arquivo.strip_suffix(".qml").unwrap_or(&arquivo);
    let mut quem = Vec::new();
    for pasta in ["pages", "components"] {
        let mut nomes: Vec<String> = std::fs::read_dir(estado.origem.join(pasta))
            .map(|d| d.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string())).collect())
            .unwrap_or_default();
        nomes.sort();
        for n in nomes.into_iter().filter(|n| n.ends_with(".qml") && *n != arquivo) {
            let texto = std::fs::read_to_string(estado.origem.join(pasta).join(&n)).unwrap_or_default();
            let usa = texto.lines().any(|l| {
                let l = l.trim_start();
                l.strip_prefix(tipo).is_some_and(|resto| resto.trim_start().starts_with('{'))
            });
            if usa {
                quem.push(n);
            }
        }
    }
    Ok(quem)
}

/// Pelo `PRONTO`: `"ok|Arq.qml"` ou `"erro: …"` (criar, abrir, apagar) e a
/// lista separada por vírgula (quem usa).
pub fn componente(acao: &str, nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    let r = match acao {
        "criar" => criar_componente_em(&mut guarda, nome),
        "abrir" => abrir_componente_em(&mut guarda, nome),
        "apagar" => apagar_componente_em(&mut guarda, nome),
        "duplicar" => duplicar_componente_em(&mut guarda, nome),
        "quem_usa" => return quem_usa_em(&guarda, nome).map_or_else(|e| format!("erro: {e}"), |v| v.join(", ")),
        _ => Err(format!("ação desconhecida: {acao}")),
    };
    r.map_or_else(|e| format!("erro: {e}"), |a| format!("ok|{a}"))
}

/// Marca a página inicial (⌂): o Designer abre nela e o app também. A
/// linha `push(…"pages/X.qml"…)` do `Main.qml` passa a abrir a nova; sem
/// essa linha, só o Designer muda. Fora do desfazer, como criar página.
pub fn marcar_inicial_em(estado: &mut EstadoCanvas, nome: &str) -> Result<(), String> {
    travado(estado)?;
    let raiz = raiz_projeto(estado)?;
    crate::projeto::marcar_inicial(&raiz, nome)?;
    if apontar_main(estado, None, nome)? {
        reestagiar(estado)?;
    }
    Ok(())
}

/// Troca a página que o `Main.qml` abre primeiro (a linha com `push(` e
/// `"pages/X.qml"`) para `para`; com `so_se`, só quando ela abria essa.
/// Só o nome do arquivo muda. Devolve se gravou (quem chama reestagia).
pub(super) fn apontar_main(estado: &mut EstadoCanvas, so_se: Option<&str>, para: &str) -> Result<bool, String> {
    let main = estado.origem.join("Main.qml");
    let Ok(texto) = std::fs::read_to_string(&main) else {
        return Ok(false);
    };
    let mut trocou = false;
    let mut novo = String::with_capacity(texto.len());
    for pedaco in texto.split_inclusive('\n') {
        let alvo = (!trocou && pedaco.contains("push("))
            .then(|| pedaco.find("\"pages/"))
            .flatten()
            .and_then(|i| {
                let ini = i + "\"pages/".len();
                pedaco[ini..].find('"').map(|f| (ini, ini + f))
            })
            .filter(|(ini, fim)| so_se.is_none_or(|de| &pedaco[*ini..*fim] == de));
        match alvo {
            Some((ini, fim)) => {
                trocou = true;
                novo.push_str(&pedaco[..ini]);
                novo.push_str(para);
                novo.push_str(&pedaco[fim..]);
            }
            None => novo.push_str(pedaco),
        }
    }
    if !trocou || novo == texto {
        return Ok(false);
    }
    estado
        .sessao
        .substituir(&main, &novo)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Marca a inicial pelo `PRONTO` (`"ok"` ou `"erro: …"`).
pub fn marcar_inicial(nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    marcar_inicial_em(&mut guarda, nome).map_or_else(|e| format!("erro: {e}"), |()| "ok".to_string())
}

/// Renomeia a página e atualiza cada `push` que apontava para ela (M7.4).
/// Devolve o nome novo. O rename do arquivo fica fora do desfazer (como o
/// criar/apagar da T35); cada push reescrito desfaz byte a byte.
pub fn renomear_em(
    estado: &mut EstadoCanvas,
    antiga: &str,
    nova: &str,
) -> Result<String, String> {
    travado(estado)?;
    let origem = arquivo_da_pagina(estado, antiga)?;
    let de = nome_arquivo(&origem)?;
    let para = normalizar_pagina(nova)?;
    if de == para {
        return Err(format!("mesmo nome: {de}"));
    }
    nome_sem_uso(estado, &para)?;
    // Fica na mesma pasta (a estrutura do app manda, #16).
    let destino = origem.with_file_name(&para);
    if destino.exists() {
        return Err(format!("já existe: {para}"));
    }
    let raiz = crate::projeto::raiz_de(&estado.origem).ok_or("sem raiz do projeto")?;
    let projeto = crate::projeto::abrir(&raiz).map_err(|e| format!("projeto: {e}"))?;
    // Reescreve os pushs em ordem de página (determinístico): só a linha
    // com `push(` troca `"Antiga.qml"` por `"Nova.qml"`, preservando cada
    // byte fora da troca (mesma premissa de linha do `destinos_push`).
    // `"Antiga.qml"` e `/Antiga.qml"` (com pasta), como os apps escrevem.
    let pares = [(format!("\"{de}\""), format!("\"{para}\"")), (format!("/{de}\""), format!("/{para}\""))];
    let mut trocas: Vec<(PathBuf, String)> = Vec::new();
    for (_, rel) in crate::projeto::paginas_em(&estado.origem) {
        let caminho = estado.origem.join(rel);
        let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
        let mut novo = String::with_capacity(texto.len());
        let mut trocou = false;
        for pedaco in texto.split_inclusive('\n') {
            if pedaco.contains("push(") && pares.iter().any(|(a, _)| pedaco.contains(a.as_str())) {
                trocou = true;
                novo.push_str(&pares.iter().fold(pedaco.to_string(), |t, (a, b)| t.replace(a.as_str(), b.as_str())));
            } else {
                novo.push_str(pedaco);
            }
        }
        if trocou {
            trocas.push((caminho, novo));
        }
    }
    trocar_e_depois(estado, &trocas, |estado| {
        std::fs::rename(&origem, &destino).map_err(|e| format!("renomear: {e}"))?;
        estado.sessao.renomear(&origem, &destino);
        Ok(())
    })?;
    if projeto.home.as_deref() == Some(de.as_str()) {
        crate::projeto::marcar_inicial(&raiz, &para).map_err(|e| format!("inicial: {e}"))?;
    }
    let atual_nome = estado
        .pagina
        .rsplit('/')
        .next()
        .unwrap_or(&estado.pagina)
        .to_string();
    if atual_nome == de {
        estado.pagina = rota_de(estado, &destino);
    }
    // A primeira página do app segue o nome novo.
    apontar_main(estado, Some(&de), &para)?;
    reestagiar(estado)?;
    Ok(para)
}

/// Renomeia pelo `PRONTO` (`"ok|Nova.qml"` ou `"erro: …"`).
pub fn renomear(nome: &str, nova: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match renomear_em(&mut guarda, nome, nova) {
        Ok(para) => format!("ok|{para}"),
        Err(e) => format!("erro: {e}"),
    }
}
