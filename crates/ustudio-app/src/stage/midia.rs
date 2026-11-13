//! Mídia do projeto: importar arquivo, vincular a uma peça e fontes.
//!
//! Código movido do `stage.rs` sem mudar o comportamento: os itens
//! `pub` seguem acessíveis como `crate::stage::nome` (reexportados).

use super::*;

/// Extensões de mídia aceitas na importação (M17.1 + M34.1 + M35.1:
/// imagens, tipografias e dados; resto recusado).
pub(super) fn midia_aceita(extensao: &str) -> bool {
    matches!(
        extensao.to_ascii_lowercase().as_str(),
        "png" | "svg"
            | "jpg"
            | "jpeg"
            | "ttf"
            | "otf"
            | "json"
            | "xml"
            | "mp3"
            | "ogg"
            | "wav"
            | "flac"
            | "m4a"
            | "mp4"
            | "ogv"
            | "webm"
    )
}

/// Extensão de áudio (M39.1): só os contêineres de som, sem caixa.
pub(super) fn eh_audio(extensao: &str) -> bool {
    matches!(
        extensao.to_ascii_lowercase().as_str(),
        "mp3" | "ogg" | "wav" | "flac" | "m4a"
    )
}

/// Extensão de vídeo (M39.1): só os contêineres de imagem em
/// movimento, sem caixa.
pub(super) fn eh_video(extensao: &str) -> bool {
    matches!(
        extensao.to_ascii_lowercase().as_str(),
        "mp4" | "ogv" | "webm"
    )
}

/// Extensão de foto (M45.2): só os contêineres de imagem
/// estática, sem caixa.
pub(super) fn eh_imagem(extensao: &str) -> bool {
    matches!(
        extensao.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png"
    )
}

/// Extensão de dados (M35.1): só `json` e `xml`, sem caixa.
pub(super) fn eh_dados(extensao: &str) -> bool {
    matches!(extensao.to_ascii_lowercase().as_str(), "json" | "xml")
}

/// Extensão tipográfica (M34.1): só `ttf` e `otf`, sem caixa.
pub(super) fn eh_fonte(extensao: &str) -> bool {
    matches!(extensao.to_ascii_lowercase().as_str(), "ttf" | "otf")
}

/// Cabeçalho binário mínimo da fonte (M34.1, D1/D4: só mágica, sem parse
/// de tabelas): `ttf` aceita `00 01 00 00`, `true` ou `typ1`; `otf`
/// aceita `OTTO`. Exige ao menos 4 bytes.
pub(super) fn cabecalho_fonte_ok(extensao: &str, bytes: &[u8]) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    let magia = &bytes[..4];
    match extensao.to_ascii_lowercase().as_str() {
        "ttf" => {
            magia == [0x00, 0x01, 0x00, 0x00]
                || magia == [0x74, 0x72, 0x75, 0x65]
                || magia == [0x74, 0x79, 0x70, 0x31]
        }
        "otf" => magia == [0x4F, 0x54, 0x54, 0x4F],
        _ => false,
    }
}

/// Fonte indexada do projeto (M34.1, D1/D4: só nome e caminho genérico).
#[derive(Debug, Clone, PartialEq)]
pub struct FonteIndexada {
    /// Arquivo em `assets/` (`fonte_1.ttf`).
    pub nome: String,
    /// Relativo portátil à raiz do projeto (`assets/fonte_1.ttf`).
    pub relativo: String,
}

/// Índice determinístico das fontes do projeto (M34.1): varre
/// `<raiz>/assets/`, filtra `.ttf` / `.otf` (sem caixa) e devolve por
/// ordem de nome, com o relativo portátil sincronamente. Pasta ausente
/// vira lista vazia, sem erro.
pub fn fontes_em(estado: &EstadoCanvas) -> Result<Vec<FonteIndexada>, String> {
    let raiz = estado
        .origem
        .parent()
        .ok_or_else(|| "origem sem raiz para fontes".to_string())?
        .to_path_buf();
    let dir = raiz.join("assets");
    let entradas = match std::fs::read_dir(&dir) {
        Ok(entradas) => entradas,
        Err(_) => return Ok(Vec::new()),
    };
    let mut fontes = Vec::new();
    for entrada in entradas {
        let caminho = entrada.map_err(|e| format!("listar fontes: {e}"))?.path();
        if !caminho.is_file() {
            continue;
        }
        let nome = caminho
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let extensao = caminho
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        if !eh_fonte(extensao) {
            continue;
        }
        fontes.push(FonteIndexada {
            relativo: format!("assets/{nome}"),
            nome,
        });
    }
    fontes.sort_by(|a, b| a.nome.cmp(&b.nome));
    Ok(fontes)
}

/// Pasta de assets do projeto (`<raiz>/assets/`, M17.1). A origem é a
/// pasta `qml`; a raiz do projeto é a mãe dela. O registro do emulador
/// (`dispositivos::dir_imagens`, M6.5) nunca é destino de mídia.
pub(super) fn dir_assets(origem: &Path) -> Result<PathBuf, String> {
    origem
        .parent()
        .map(|raiz| raiz.join("assets"))
        .ok_or_else(|| "origem sem pasta mãe para assets".to_string())
}

/// Nome livre em `dir`: `foto.png` ocupado vira `foto_1.png`,
/// `foto_2.png`, … (determinístico, sem sobrescrita).
pub(super) fn nome_livre(dir: &Path, nome: &str) -> String {
    let candidato = dir.join(nome);
    if !candidato.exists() {
        return nome.to_string();
    }
    let (base, extensao) = match nome.rsplit_once('.') {
        Some((b, e)) => (b, format!(".{e}")),
        None => (nome, String::new()),
    };
    let mut n = 1;
    loop {
        let proximo = format!("{base}_{n}{extensao}");
        if !dir.join(&proximo).exists() {
            return proximo;
        }
        n += 1;
    }
}

/// Importa a mídia externa para `<raiz>/assets/` (M17.1, cópia hermética;
/// M34.1: atômica para fontes e imagens; M35.1: idem para dados).
///
/// Só bytes, extensão, cabeçalho mínimo, estrutura e caminho: nenhuma
/// regra do app de consulta (D1/D4). Colisão de nome resolve com sufixo
/// sequencial (`foto_1.png`, `fonte_1.ttf`, `itens_1.json`); arquivo que
/// já mora em `assets/` volta como está, sem duplicar nem truncar. A
/// gravação usa temporário + `rename` no mesmo diretório e confere a
/// leitura de volta; falha remove o resíduo e não deixa parcial.
/// Arquivo de dados malformado ou sem esquema recusa antes de tocar no
/// disco. Devolve o caminho do asset gravado.
pub fn importar_asset_em(estado: &EstadoCanvas, fonte: &Path) -> Result<PathBuf, String> {
    if !fonte.is_file() {
        return Err(format!("mídia inexistente: {}", fonte.display()));
    }
    let nome = fonte
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("nome de mídia inválido: {}", fonte.display()))?;
    let extensao = fonte
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    if !midia_aceita(extensao) {
        return Err(format!(
            "extensão recusada: {extensao} (png, svg, jpg, ttf, otf, json, xml, mp3, ogg, wav, flac, m4a, mp4, ogv, webm)"
        ));
    }
    // Só fonte e dados precisam do conteúdo na memória (cabeçalho e esquema);
    // vídeo e áudio grandes são copiados em fluxo, sem ler o arquivo inteiro.
    let na_memoria = eh_fonte(extensao) || eh_dados(extensao);
    let bytes = if na_memoria {
        std::fs::read(fonte).map_err(|e| format!("ler mídia: {e}"))?
    } else {
        Vec::new()
    };
    if eh_fonte(extensao) && !cabecalho_fonte_ok(extensao, &bytes) {
        return Err(format!("cabeçalho de fonte inválido: {nome}"));
    }
    if eh_dados(extensao) {
        esquema_dados_bytes(nome, extensao, &bytes)?;
    }
    let dir = dir_assets(&estado.origem)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("criar assets: {e}"))?;
    let dir_canon = std::fs::canonicalize(&dir).map_err(|e| format!("ler assets: {e}"))?;
    let fonte_canon = std::fs::canonicalize(fonte).map_err(|e| format!("ler mídia: {e}"))?;
    if fonte_canon.parent() == Some(dir_canon.as_path()) {
        return Ok(fonte_canon);
    }
    let destino = dir.join(nome_livre(&dir, nome));
    let selo = CONTADOR_TMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temporario = dir.join(format!(".{nome}.tmp-{}-{selo}", std::process::id()));
    let copiar = || -> Result<(), String> {
        let mut origem = std::fs::File::open(fonte).map_err(|e| format!("ler mídia: {e}"))?;
        let mut saida = std::fs::File::create(&temporario).map_err(|e| format!("copiar mídia: {e}"))?;
        let copiados = std::io::copy(&mut origem, &mut saida).map_err(|e| format!("copiar mídia: {e}"))?;
        saida.sync_all().map_err(|e| format!("copiar mídia: {e}"))?;
        std::fs::rename(&temporario, &destino).map_err(|e| format!("copiar mídia: {e}"))?;
        let tamanho = std::fs::metadata(&destino).map_err(|e| format!("conferir mídia: {e}"))?.len();
        let igual = tamanho == copiados
            && (!na_memoria || std::fs::read(&destino).map_err(|e| format!("conferir mídia: {e}"))? == bytes);
        if !igual {
            let _ = std::fs::remove_file(&destino);
            return Err(format!("cópia divergiu: {}", destino.display()));
        }
        Ok(())
    };
    let resultado = copiar();
    let _ = std::fs::remove_file(&temporario);
    resultado?;
    Ok(destino)
}

/// Selo único do temporário da cópia atômica (M34.1): evita colisão entre
/// importações do mesmo processo.
pub(super) static CONTADOR_TMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Caminho relativo de `de_dir` até `para` (M17.2, portátil entre
/// checkouts): de `qml/pages/` até `assets/` vira
/// `../../assets/foto.png`. Só barras, nunca absoluto.
pub(super) fn caminho_relativo(de_dir: &Path, para: &Path) -> Result<String, String> {
    let de = std::fs::canonicalize(de_dir).map_err(|e| format!("relativo de: {e}"))?;
    let ate = std::fs::canonicalize(para).map_err(|e| format!("relativo para: {e}"))?;
    let dec: Vec<_> = de.components().collect();
    let atec: Vec<_> = ate.components().collect();
    let mut comum = 0;
    while comum < dec.len() && comum < atec.len() && dec[comum] == atec[comum] {
        comum += 1;
    }
    if comum == 0 {
        return Err("asset fora do projeto".to_string());
    }
    let mut partes: Vec<String> = vec!["..".to_string(); dec.len() - comum];
    for c in &atec[comum..] {
        partes.push(c.as_os_str().to_string_lossy().into_owned());
    }
    if partes.is_empty() {
        return Err("asset é a própria pasta".to_string());
    }
    Ok(partes.join("/"))
}

/// Vincula a mídia à propriedade (M17.2): importa o externo para
/// `<raiz>/assets/` quando preciso e grava o caminho relativo à
/// página/componente (nunca absoluto) via `definir_em` — desfazer e
/// refazer vêm de graça. Asset apagado ou ausente falha sem tocar no
/// QML. D1/D4: só bytes, caminho e propriedade genérica.
pub fn vincular_asset_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
    fonte: &Path,
) -> Result<(String, String), String> {
    let raiz = estado
        .origem
        .parent()
        .ok_or_else(|| "origem sem raiz".to_string())?
        .to_path_buf();
    // Relativo ao projeto primeiro (`assets/foto.png` digitado), depois
    // como veio (absoluto externo ou relativo ao processo).
    let candidata = if fonte.is_absolute() {
        fonte.to_path_buf()
    } else {
        let dentro = raiz.join(fonte);
        if dentro.is_file() {
            dentro
        } else {
            fonte.to_path_buf()
        }
    };
    if !candidata.is_file() {
        return Err(format!("asset inexistente: {}", fonte.display()));
    }
    let canon = std::fs::canonicalize(&candidata).map_err(|e| format!("ler asset: {e}"))?;
    let dir = dir_assets(&estado.origem)?;
    let em_casa = match std::fs::canonicalize(&dir) {
        Ok(d) => canon.parent() == Some(d.as_path()),
        Err(_) => false,
    };
    let asset = if em_casa {
        canon
    } else {
        let copiado = importar_asset_em(estado, &candidata)?;
        std::fs::canonicalize(&copiado).map_err(|e| format!("ler asset: {e}"))?
    };
    let (alvo, _, _) = alvo_por_chave(estado, chave)?;
    let base = alvo
        .caminho
        .parent()
        .ok_or_else(|| "página sem pasta".to_string())?;
    let relativo = caminho_relativo(base, &asset)?;
    definir_em(estado, chave, nome, &relativo)
}

/// Vincula pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn vincular_asset(chave: &str, nome: &str, fonte: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_asset_em(&mut guarda, chave, nome, Path::new(fonte)) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Usa uma fonte de `assets/` na peça de texto: carrega as fontes na
/// página (`injetar_fontes_em`) e grava `font.family: <id>.name`. O
/// carregador entra antes da peça, então a chave dela muda: devolve a nova.
pub fn usar_fonte_em(estado: &mut EstadoCanvas, chave: &str, arquivo: &str) -> Result<String, String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let tipo = doc.objeto(obj).type_name.clone();
    if !TIPOS_COM_FONTE.contains(&tipo.as_str()) {
        return Err(format!("fonte só em peça de texto (não {tipo})"));
    }
    if !fontes_em(estado)?.iter().any(|f| f.nome == arquivo) {
        return Err(format!("fonte fora de assets: {arquivo}"));
    }
    let carregadores = |d: &QmlDocument| d.objects.iter().filter(|o| o.type_name == "FontLoader").count();
    let antes = carregadores(&doc);
    injetar_fontes_em(estado, chave)?;
    let texto = std::fs::read_to_string(&alvo.caminho).map_err(|e| format!("ler: {e}"))?;
    let depois_doc = parse(&alvo.caminho, &texto).map_err(|e| format!("parse: {e}"))?;
    let fim = format!("/{arquivo}\"");
    let id = depois_doc
        .objects
        .iter()
        .find(|o| {
            o.type_name == "FontLoader"
                && o.props.iter().any(|p| p.name == "source" && p.text.ends_with(&fim))
        })
        .and_then(|o| o.id.clone())
        .ok_or_else(|| format!("fonte não carregou: {arquivo}"))?;
    // Os carregadores novos entram como primeiros filhos da raiz: em
    // pré-ordem, a peça anda tantas posições quantos entraram.
    let nova = format!(
        "us:{}#{}",
        nome_chave(estado, &alvo.caminho)?,
        obj + carregadores(&depois_doc) - antes
    );
    definir_em(estado, &nova, "font.family", &format!("{id}.name"))?;
    Ok(nova)
}

/// Usa a fonte pelo `PRONTO` (`"ok|chave"` ou `"erro: …"`).
pub fn usar_fonte(chave: &str, arquivo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    usar_fonte_em(&mut guarda, chave, arquivo).map_or_else(|e| format!("erro: {e}"), |c| format!("ok|{c}"))
}

/// Tipos que aceitam `font.family` (M34.2): rótulos, botões e caixas
/// de texto.
pub(super) const TIPOS_COM_FONTE: &[&str] = &["Label", "Button", "TextField", "TextArea", "Text"];

/// Id QML válido (M34.2): minúscula ou `_` abrindo, resto alfanumérico
/// ou `_`.
pub(super) fn eh_id_qml(id: &str) -> bool {
    let mut letras = id.chars();
    match letras.next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => (),
        _ => return false,
    }
    letras.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Id determinístico da fonte a partir do asset (M34.2, D1/D4: só nome):
/// minúsculas, resto vira `_`, prefixo `fonte_` (sempre id válido).
pub(super) fn id_fonte_do_asset(nome: &str) -> String {
    let base: String = nome
        .rsplit_once('.')
        .map(|(b, _)| b)
        .unwrap_or(nome)
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if base.is_empty() {
        return "fonte".to_string();
    }
    let base = if base
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
    {
        base
    } else {
        format!("f_{base}")
    };
    format!("fonte_{base}")
}

/// `source:` de um `FontLoader` do arquivo, sem as aspas.
pub(super) fn source_do_loader(objeto: &ustudio_core::qml_source::QmlObject) -> Option<String> {
    objeto
        .props
        .iter()
        .find(|p| p.name == "source")
        .map(|p| p.text.trim().trim_matches('"').to_string())
}

/// `FontLoader` injetados na página (M34.2): `(id, source)` na ordem do
/// arquivo.
pub(super) fn fontloaders_na_pagina(doc: &QmlDocument) -> Vec<(String, String)> {
    doc.objects
        .iter()
        .filter(|o| o.type_name == "FontLoader")
        .filter_map(|o| {
            Some((
                o.id.clone()?,
                source_do_loader(o).unwrap_or_default(),
            ))
        })
        .collect()
}

/// Id livre para a fonte na página (M34.2): reaproveita o `FontLoader`
/// com o mesmo `source`; senão o base ou `base_2`, `base_3`, … (sem
/// duplicar `id:`, que quebraria o QML).
pub(super) fn id_fonte_livre(doc: &QmlDocument, base: &str, source: &str) -> String {
    let mut n = 0;
    loop {
        let candidato = if n == 0 {
            base.to_string()
        } else {
            format!("{base}_{}", n + 1)
        };
        match doc.por_id(&candidato) {
            None => return candidato,
            Some(indice) => {
                let objeto = doc.objeto(indice);
                if objeto.type_name == "FontLoader"
                    && source_do_loader(objeto).as_deref() == Some(source)
                {
                    return candidato;
                }
            }
        }
        n += 1;
    }
}

/// Injeta as fontes indexadas (M34.1) no topo da Página (M34.2, um passo
/// só do desfazer).
///
/// Para cada asset `.ttf` / `.otf`, garante exatamente um
/// `FontLoader { id: <id>; source: "<relativo>" }` como primeiro filho
/// da raiz `Page`, com `source` portátil (só barras, nunca absoluto) e
/// `id` determinístico. Reinjeção não duplica nem empilha passo; página
/// quebrada, chave fora do mapa ou `source` que não resolve recusam em
/// português sem tocar no QML. Devolve os ids presentes, em ordem.
pub fn injetar_fontes_em(estado: &mut EstadoCanvas, chave: &str) -> Result<Vec<String>, String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, _) = alvo_por_chave(estado, chave)?;
    let raiz_tipo = doc.objeto(doc.root).type_name.clone();
    if raiz_tipo != "Page" {
        return Err(format!("fontes só injetam em Página (não {raiz_tipo})"));
    }
    let fontes = fontes_em(estado)?;
    let existentes = fontloaders_na_pagina(&doc);
    let base = alvo
        .caminho
        .parent()
        .ok_or_else(|| "página sem pasta".to_string())?
        .to_path_buf();
    let raiz = estado
        .origem
        .parent()
        .ok_or_else(|| "origem sem raiz para fontes".to_string())?
        .to_path_buf();
    // Valida tudo antes de tocar na sessão: nenhum `source` parcial.
    let mut blocos: Vec<(String, String)> = Vec::new();
    for fonte in &fontes {
        let asset = raiz.join("assets").join(&fonte.nome);
        let relativo = caminho_relativo(&base, &asset)?;
        let id_base = id_fonte_do_asset(&fonte.nome);
        let id = id_fonte_livre(&doc, &id_base, &relativo);
        let presente = existentes
            .iter()
            .any(|(atual, origem)| atual == &id && origem == &relativo);
        if !presente {
            blocos.push((id, relativo));
        }
    }
    if blocos.is_empty() {
        let mut ids: Vec<String> = existentes.into_iter().map(|(id, _)| id).collect();
        ids.sort();
        return Ok(ids);
    }
    let snippet = blocos
        .iter()
        .map(|(id, relativo)| {
            format!("FontLoader {{\n    id: {id}\n    source: \"{relativo}\"\n}}")
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let op = EditOp::InsertObject {
        parent: doc.referencia(doc.root),
        index: 0,
        snippet,
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    let mut ids: Vec<String> = existentes
        .into_iter()
        .map(|(id, _)| id)
        .chain(blocos.into_iter().map(|(id, _)| id))
        .collect();
    ids.sort();
    Ok(ids)
}

/// Injeta as fontes pelo `PRONTO` (`"ok|id,…"` ou `"erro: …"`).
pub fn injetar_fontes(chave: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match injetar_fontes_em(&mut guarda, chave) {
        Ok(ids) => format!("ok|{}", ids.join(",")),
        Err(e) => format!("erro: {e}"),
    }
}

/// Lista as fontes indexadas pelo `PRONTO` (M34.1, síncrono, sem
/// recarregar): `"nome|assets/nome"`, uma por linha, ou `"erro: …"`.
pub fn fontes() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match fontes_em(&guarda) {
        Ok(fontes) => fontes
            .iter()
            .map(|f| format!("{}|{}", f.nome, f.relativo))
            .collect::<Vec<_>>()
            .join("\n"),
        Err(e) => format!("erro: {e}"),
    }
}
