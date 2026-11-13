//! Dados do projeto: esquema de JSON e XML importados.
//!
//! Código movido do `stage.rs` sem mudar o comportamento: os itens
//! `pub` seguem acessíveis como `crate::stage::nome` (reexportados).

use super::*;

/// Tipo escalar no vocabulário do M21.2 (M35.1): `texto | numero |
/// bool`. Aninhados e nulos não viram campo (só escalares de primeiro
/// nível entram no esquema).
pub(super) fn tipo_json(valor: &serde_json::Value) -> Option<&'static str> {
    match valor {
        serde_json::Value::String(_) => Some("texto"),
        serde_json::Value::Number(_) => Some("numero"),
        serde_json::Value::Bool(_) => Some("bool"),
        _ => None,
    }
}

/// Absorve os escalares do objeto no esquema (M35.1): primeiro tipo
/// visto vence por chave (determinístico para o mesmo arquivo).
pub(super) fn absorver_json(
    objeto: &serde_json::Map<String, serde_json::Value>,
    esquema: &mut BTreeMap<String, String>,
) {
    for (chave, valor) in objeto {
        if let Some(tipo) = tipo_json(valor) {
            esquema
                .entry(chave.clone())
                .or_insert_with(|| tipo.to_string());
        }
    }
}

/// Extrai o esquema de bytes JSON (M35.1, D1/D4: só chaves e tipos
/// genéricos): objeto vira seus escalares; lista vira a união dos
/// escalares dos objetos (ordem por nome no `BTreeMap`).
pub(super) fn esquema_json_bytes(nome: &str, bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    let valor: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("esquema inválido: {nome} (json: {e})"))?;
    let mut esquema = BTreeMap::new();
    let mut objetos = 0;
    match &valor {
        serde_json::Value::Array(itens) => {
            for item in itens {
                if let serde_json::Value::Object(objeto) = item {
                    objetos += 1;
                    absorver_json(objeto, &mut esquema);
                }
            }
        }
        serde_json::Value::Object(objeto) => {
            objetos = 1;
            absorver_json(objeto, &mut esquema);
        }
        _ => return Err(format!("esquema inválido: {nome} (json sem objeto)")),
    }
    if objetos == 0 || esquema.is_empty() {
        return Err(format!("esquema vazio: {nome}"));
    }
    Ok(esquema.into_iter().collect())
}

/// Nó elementar do XML mínimo (M35.1): nome, texto direto e filhos.
#[derive(Debug, PartialEq)]
pub(super) struct NoXml {
    pub(super) nome: String,
    pub(super) texto: String,
    pub(super) filhos: Vec<NoXml>,
}

/// Raiz do documento de dados (M35.1).
#[derive(Debug, PartialEq)]
pub(crate) struct DocXml {
    pub(super) raiz: NoXml,
}

/// Molde em construção na pilha do scanner (M35.1).
pub(super) struct MoldeXml {
    pub(super) nome: String,
    pub(super) texto: String,
    pub(super) filhos: Vec<NoXml>,
}

/// Nome de elemento válido (M35.1, ASCII): abre com letra, `_` ou `:`;
/// resto com alfanumérico, `_`, `.`, `-` ou `:`.
pub(super) fn nome_xml_valido(nome: &str) -> bool {
    let mut letras = nome.chars();
    match letras.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == ':' => (),
        _ => return false,
    }
    letras.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ':'))
}

/// Marca literal a partir da posição (M35.1).
pub(super) fn casa_em(texto: &[char], pos: usize, marca: &str) -> bool {
    texto[pos..]
        .iter()
        .zip(marca.chars())
        .all(|(a, b)| *a == b)
}

/// Primeira ocorrência da marca a partir de `de` (M35.1).
pub(super) fn fim_marca(texto: &[char], de: usize, marca: &str) -> Result<usize, String> {
    let fim = marca.chars().count();
    for i in de..texto.len().saturating_sub(fim.saturating_sub(1)) {
        if casa_em(texto, i, marca) {
            return Ok(i);
        }
    }
    Err(format!("posição {de}: marca `{marca}` sem fechar"))
}

/// Pula espaços a partir de `pos` (M35.1).
pub(super) fn pular_espacos_xml(texto: &[char], mut pos: usize) -> usize {
    while pos < texto.len() && matches!(texto[pos], ' ' | '\t' | '\n' | '\r') {
        pos += 1;
    }
    pos
}

/// Lê o nome do elemento a partir de `pos` (M35.1).
pub(super) fn ler_nome_xml(texto: &[char], pos: usize) -> Result<(String, usize), String> {
    let mut fim = pos;
    while fim < texto.len()
        && (texto[fim].is_ascii_alphanumeric() || matches!(texto[fim], '_' | '.' | '-' | ':'))
    {
        fim += 1;
    }
    let nome: String = texto[pos..fim].iter().collect();
    if nome_xml_valido(&nome) {
        return Ok((nome, fim));
    }
    Err(format!("posição {pos}: nome de elemento inválido"))
}

/// Pula os atributos até `>` ou `/>` (M35.1, atributos ignorados):
/// devolve `(depois, vazio)`.
pub(super) fn pular_atributos_xml(texto: &[char], pos: usize) -> Result<(usize, bool), String> {
    let mut i = pular_espacos_xml(texto, pos);
    loop {
        if i >= texto.len() {
            return Err(format!("posição {i}: elemento sem fechar"));
        }
        if texto[i] == '>' {
            return Ok((i + 1, false));
        }
        if texto[i] == '/' {
            if texto.get(i + 1) == Some(&'>') {
                return Ok((i + 2, true));
            }
            return Err(format!("posição {i}: `/` fora de `/>`"));
        }
        let (_, depois_nome) = ler_nome_xml(texto, i)?;
        i = pular_espacos_xml(texto, depois_nome);
        if texto.get(i) != Some(&'=') {
            return Err(format!("posição {i}: atributo sem `=`"));
        }
        i = pular_espacos_xml(texto, i + 1);
        let aspas = texto.get(i).copied().unwrap_or(' ');
        if aspas != '"' && aspas != '\'' {
            return Err(format!("posição {i}: valor de atributo sem aspas"));
        }
        i += 1;
        while i < texto.len() && texto[i] != aspas {
            i += 1;
        }
        if i >= texto.len() {
            return Err(format!("posição {i}: atributo sem fechar"));
        }
        i = pular_espacos_xml(texto, i + 1);
    }
}

/// Decodifica o corpo da entidade (M35.1): as 5 predefinidas e as
/// numéricas (`&#65;`, `&#x41;`); resto recusa.
pub(super) fn decodificar_entidade(corpo: &str, pos: usize) -> Result<String, String> {
    match corpo {
        "amp" => Ok("&".to_string()),
        "lt" => Ok("<".to_string()),
        "gt" => Ok(">".to_string()),
        "quot" => Ok("\"".to_string()),
        "apos" => Ok("'".to_string()),
        _ => {
            let numero = corpo
                .strip_prefix("#x")
                .or_else(|| corpo.strip_prefix("#X"))
                .map(|n| (n, 16))
                .or_else(|| corpo.strip_prefix('#').map(|n| (n, 10)));
            match numero {
                Some((digitos, base)) => {
                    let ponto = u32::from_str_radix(digitos, base).map_err(|_| {
                        format!("posição {pos}: entidade inválida `&{corpo};`")
                    })?;
                    char::from_u32(ponto).map(|c| c.to_string()).ok_or_else(|| {
                        format!("posição {pos}: entidade inválida `&{corpo};`")
                    })
                }
                None => Err(format!("posição {pos}: entidade inválida `&{corpo};`")),
            }
        }
    }
}

/// Lê `&…;` a partir do `&` (M35.1).
pub(super) fn ler_entidade_xml(texto: &[char], pos: usize) -> Result<(String, usize), String> {
    let mut fim = pos + 1;
    while fim < texto.len() && texto[fim] != ';' && (texto[fim].is_ascii_alphanumeric() || texto[fim] == '#')
    {
        fim += 1;
    }
    if fim >= texto.len() || texto[fim] != ';' {
        return Err(format!("posição {pos}: `&` sem `;`"));
    }
    let corpo: String = texto[pos + 1..fim].iter().collect();
    Ok((decodificar_entidade(&corpo, pos)?, fim + 1))
}

/// Verifica a boa formação e extrai a árvore mínima (M35.1, D1/D4: só
/// nomes e texto genérico).
///
/// Subconjunto: prólogo/instruções `<?…?>`, comentários, CDATA,
/// `<!DOCTYPE…>` sem subconjunto interno e elementos com atributos
/// (ignorados). `&` cru, `<` cru e aninhamento trocado recusam.
pub(super) fn parse_xml_minimo(bytes: &[u8]) -> Result<DocXml, String> {
    let texto =
        std::str::from_utf8(bytes).map_err(|_| "codificação inválida (não é UTF-8)".to_string())?;
    let chars: Vec<char> = texto.chars().collect();
    let mut pos = 0;
    let mut pilha: Vec<MoldeXml> = Vec::new();
    let mut raiz: Option<NoXml> = None;
    let falha = |pos: usize, motivo: &str| format!("posição {pos}: {motivo}");
    while pos < chars.len() {
        if chars[pos] == '<' {
            if casa_em(&chars, pos, "<?") {
                pos = fim_marca(&chars, pos + 2, "?>").map_err(|e| falha(pos, &e))? + 2;
            } else if casa_em(&chars, pos, "<!--") {
                pos = fim_marca(&chars, pos + 4, "-->").map_err(|e| falha(pos, &e))? + 3;
            } else if casa_em(&chars, pos, "<![CDATA[") {
                let inicio = pos + 9;
                let fim = fim_marca(&chars, inicio, "]]>").map_err(|e| falha(pos, &e))?;
                let conteudo: String = chars[inicio..fim].iter().collect();
                if let Some(topo) = pilha.last_mut() {
                    topo.texto.push_str(&conteudo);
                } else if !conteudo.trim().is_empty() {
                    return Err(falha(pos, "conteúdo fora da raiz"));
                }
                pos = fim + 3;
            } else if casa_em(&chars, pos, "<!") {
                let mut fim = pos + 2;
                let mut aspas: Option<char> = None;
                while fim < chars.len() {
                    if let Some(a) = aspas {
                        if chars[fim] == a {
                            aspas = None;
                        }
                    } else if chars[fim] == '"' || chars[fim] == '\'' {
                        aspas = Some(chars[fim]);
                    } else if chars[fim] == '[' {
                        return Err(falha(pos, "subconjunto interno não suportado"));
                    } else if chars[fim] == '>' {
                        break;
                    }
                    fim += 1;
                }
                if fim >= chars.len() {
                    return Err(falha(pos, "marca `<!` sem fechar"));
                }
                pos = fim + 1;
            } else if casa_em(&chars, pos, "</") {
                let (nome, depois) = ler_nome_xml(&chars, pos + 2).map_err(|e| falha(pos, &e))?;
                let depois = pular_espacos_xml(&chars, depois);
                if chars.get(depois) != Some(&'>') {
                    return Err(falha(pos, "fecha sem `>`"));
                }
                pos = depois + 1;
                let molde = pilha.pop().ok_or_else(|| falha(pos, "fecha sem abrir"))?;
                if molde.nome != nome {
                    return Err(falha(pos, "aninhamento trocado"));
                }
                let no = NoXml {
                    nome: molde.nome,
                    texto: molde.texto,
                    filhos: molde.filhos,
                };
                if let Some(topo) = pilha.last_mut() {
                    topo.filhos.push(no);
                } else if raiz.is_none() {
                    raiz = Some(no);
                } else {
                    return Err(falha(pos, "conteúdo após a raiz"));
                }
            } else {
                let (nome, depois) = ler_nome_xml(&chars, pos + 1).map_err(|e| falha(pos, &e))?;
                let (depois, vazio) =
                    pular_atributos_xml(&chars, depois).map_err(|e| falha(pos, &e))?;
                pos = depois;
                let molde = MoldeXml {
                    nome,
                    texto: String::new(),
                    filhos: Vec::new(),
                };
                if vazio {
                    let no = NoXml {
                        nome: molde.nome,
                        texto: String::new(),
                        filhos: Vec::new(),
                    };
                    if let Some(topo) = pilha.last_mut() {
                        topo.filhos.push(no);
                    } else if raiz.is_none() {
                        raiz = Some(no);
                    } else {
                        return Err(falha(pos, "conteúdo após a raiz"));
                    }
                } else {
                    pilha.push(molde);
                }
            }
        } else if chars[pos] == '&' {
            let (decodificado, depois) =
                ler_entidade_xml(&chars, pos).map_err(|e| falha(pos, &e))?;
            if let Some(topo) = pilha.last_mut() {
                topo.texto.push_str(&decodificado);
            } else if !decodificado.trim().is_empty() {
                return Err(falha(pos, "conteúdo fora da raiz"));
            }
            pos = depois;
        } else {
            let inicio = pos;
            while pos < chars.len() && chars[pos] != '<' && chars[pos] != '&' {
                pos += 1;
            }
            let trecho: String = chars[inicio..pos].iter().collect();
            if let Some(topo) = pilha.last_mut() {
                topo.texto.push_str(&trecho);
            } else if !trecho.trim().is_empty() {
                return Err(falha(pos, "conteúdo fora da raiz"));
            }
        }
    }
    if !pilha.is_empty() {
        return Err(falha(pos, "elemento sem fechar"));
    }
    raiz.map(|no| DocXml { raiz: no })
        .ok_or_else(|| falha(pos, "sem raiz"))
}

/// Deduz o escalar do texto (M35.1): `true`/`false` vira bool, número
/// vira numero, resto (vazio incluso) vira texto.
pub(super) fn tipo_texto_xml(texto: &str) -> &'static str {
    let recorte = texto.trim();
    if recorte.eq_ignore_ascii_case("true") || recorte.eq_ignore_ascii_case("false") {
        return "bool";
    }
    if !recorte.is_empty() && recorte.parse::<f64>().is_ok() {
        return "numero";
    }
    "texto"
}

/// Diz se os filhos formam lista de registros (M35.1): dois ou mais
/// com o mesmo nome, ou um único com filhos (um item solitário ainda é
/// lista); filho único escalar faz da raiz o registro.
pub(super) fn eh_lista_registros(filhos: &[NoXml]) -> bool {
    if filhos.is_empty() {
        return false;
    }
    let mesmo_nome = filhos.iter().all(|f| f.nome == filhos[0].nome);
    mesmo_nome && (filhos.len() > 1 || !filhos[0].filhos.is_empty())
}

/// Extrai o esquema do XML (M35.1): filhos com o mesmo nome viram
/// registros e o esquema é a união dos escalares; senão a raiz é o
/// registro único. Só folhas entram (aninhados ignorados); ordem por
/// nome, primeiro tipo vence.
pub(super) fn esquema_xml_doc(nome: &str, doc: &DocXml) -> Result<Vec<(String, String)>, String> {
    let filhos = &doc.raiz.filhos;
    let registros: Vec<&NoXml> = if eh_lista_registros(filhos) {
        filhos.iter().collect()
    } else {
        vec![&doc.raiz]
    };
    let mut esquema = BTreeMap::new();
    for registro in registros {
        for campo in &registro.filhos {
            if !campo.filhos.is_empty() {
                continue;
            }
            esquema
                .entry(campo.nome.clone())
                .or_insert_with(|| tipo_texto_xml(&campo.texto).to_string());
        }
    }
    if esquema.is_empty() {
        return Err(format!("esquema vazio: {nome}"));
    }
    Ok(esquema.into_iter().collect())
}

/// Extrai o esquema de bytes de dados (M35.1, D1/D4: só chaves e tipos
/// genéricos): `json` ou `xml`, sem caixa.
pub(super) fn esquema_dados_bytes(
    nome: &str,
    extensao: &str,
    bytes: &[u8],
) -> Result<Vec<(String, String)>, String> {
    match extensao.to_ascii_lowercase().as_str() {
        "json" => esquema_json_bytes(nome, bytes),
        "xml" => {
            let doc = parse_xml_minimo(bytes)
                .map_err(|e| format!("esquema inválido: {nome} ({e})"))?;
            esquema_xml_doc(nome, &doc)
                .map_err(|e| format!("esquema inválido: {nome} ({e})"))
        }
        _ => Err(format!("extensão recusada: {extensao} (json, xml)")),
    }
}

/// Extrai o esquema do asset de dados do projeto (M35.1): `campo:tipo`
/// ordenado por nome, do arquivo em `<raiz>/assets/<nome>`.
pub fn esquema_dados_em(
    estado: &EstadoCanvas,
    nome: &str,
) -> Result<Vec<(String, String)>, String> {
    if nome.contains('/') || nome.contains('\\') || nome.contains("..") || nome.is_empty() {
        return Err(format!("nome de dados inválido: {nome}"));
    }
    let raiz = estado
        .origem
        .parent()
        .ok_or_else(|| "origem sem raiz para dados".to_string())?
        .to_path_buf();
    let caminho = raiz.join("assets").join(nome);
    if !caminho.is_file() {
        return Err(format!("dado inexistente: {nome}"));
    }
    let extensao = caminho
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_string();
    if !eh_dados(&extensao) {
        return Err(format!("extensão recusada: {extensao} (json, xml)"));
    }
    let bytes = std::fs::read(&caminho).map_err(|e| format!("ler dado: {e}"))?;
    esquema_dados_bytes(nome, &extensao, &bytes)
}

/// Dado indexado do projeto (M35.1, D1/D4: só nome, caminho, formato e
/// esquema genérico).
#[derive(Debug, Clone, PartialEq)]
pub struct DadoIndexado {
    /// Arquivo em `assets/` (`itens.json`).
    pub nome: String,
    /// Relativo portátil à raiz do projeto (`assets/itens.json`).
    pub relativo: String,
    /// Formato minúsculo (`json` ou `xml`).
    pub formato: String,
    /// Esquema `campo:tipo` ordenado por nome.
    pub esquema: Vec<(String, String)>,
}

/// Índice determinístico dos dados do projeto (M35.1): varre
/// `<raiz>/assets/`, filtra `.json` / `.xml` (sem caixa) e devolve por
/// ordem de nome, com o esquema extraído sincronamente. Pasta ausente
/// vira lista vazia, sem erro; asset ilegível barra em português.
pub fn dados_em(estado: &EstadoCanvas) -> Result<Vec<DadoIndexado>, String> {
    let raiz = estado
        .origem
        .parent()
        .ok_or_else(|| "origem sem raiz para dados".to_string())?
        .to_path_buf();
    let dir = raiz.join("assets");
    let entradas = match std::fs::read_dir(&dir) {
        Ok(entradas) => entradas,
        Err(_) => return Ok(Vec::new()),
    };
    let mut dados = Vec::new();
    for entrada in entradas {
        let caminho = entrada.map_err(|e| format!("listar dados: {e}"))?.path();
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
        if !eh_dados(extensao) {
            continue;
        }
        let esquema = esquema_dados_em(estado, &nome)?;
        dados.push(DadoIndexado {
            relativo: format!("assets/{nome}"),
            formato: extensao.to_ascii_lowercase(),
            esquema,
            nome,
        });
    }
    dados.sort_by(|a, b| a.nome.cmp(&b.nome));
    Ok(dados)
}

/// Lista os dados indexados pelo `PRONTO` (M35.1, síncrono, sem
/// recarregar): `"nome|assets/nome|formato|campo:tipo,…"`, uma por linha,
/// ou `"erro: …"`.
pub fn dados() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match dados_em(&guarda) {
        Ok(dados) => dados
            .iter()
            .map(|d| {
                let esquema = d
                    .esquema
                    .iter()
                    .map(|(campo, tipo)| format!("{campo}:{tipo}"))
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{}|{}|{}|{esquema}", d.nome, d.relativo, d.formato)
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Err(e) => format!("erro: {e}"),
    }
}
