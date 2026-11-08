//! Geradores de código do painel: modelos de dados, estados e
//! transições, persistência, rede, fila e sincronia, mídia, sensores,
//! câmera, Bluetooth, vibração e gestos. Cada um audita a entrada e
//! grava pela sessão de edição do `stage`.

use super::*;

/// Base do id a partir do asset de dados (M35.2, D1/D4: só nome):
/// minúsculas, resto vira `_` (sempre id válido após o prefixo).
pub(crate) fn base_dados_do_asset(nome: &str) -> String {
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
        return "dados".to_string();
    }
    if base
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
    {
        base
    } else {
        format!("f_{base}")
    }
}

/// Id livre para a fiação (M35.2): reaproveita o já referenciado no
/// vínculo atual; senão o base ou `base_2`, `base_3`, … (sem duplicar
/// `id:`, que quebraria o QML).
pub(crate) fn id_livre_para(doc: &QmlDocument, base: &str, em_uso: &str) -> String {
    let mut n = 0;
    loop {
        let candidato = if n == 0 {
            base.to_string()
        } else {
            format!("{base}_{}", n + 1)
        };
        let tomado = doc.por_id(&candidato).is_some() && !em_uso.contains(&candidato);
        if !tomado {
            return candidato;
        }
        n += 1;
    }
}

/// Nome para gravar uma lista de vínculo (`chaves`, `requisicoes`,
/// `outboxes`): as peças do Lomiri não têm essas propriedades, então a
/// primeira vez entra declarada (`property var chaves`); depois o parser a
/// enxerga como `chaves` e a troca só muda o valor.
pub(crate) fn nome_da_lista(doc: &QmlDocument, obj: usize, nome: &str) -> String {
    if texto_vinculo(doc, obj, nome).is_some() {
        nome.to_string()
    } else {
        format!("property var {nome}")
    }
}

/// Valor do vínculo atual (`model:`/`delegate:`) como escrito no
/// arquivo, com o prefixo (M35.2): prop direta ou filho binding-objeto.
pub(crate) fn texto_vinculo(doc: &QmlDocument, obj: usize, nome: &str) -> Option<String> {
    let objeto = doc.objeto(obj);
    if let Some(prop) = objeto.props.iter().find(|p| p.name == nome) {
        return Some(format!("{nome}: {}", prop.text.trim()));
    }
    let prefixo = format!("{nome}:");
    objeto.children.iter().find_map(|filho| {
        let trecho = doc.text[doc.objeto(*filho).member_span.clone()]
            .trim()
            .to_string();
        trecho
            .strip_prefix(&prefixo)
            .map(|_| format!("{nome}: {}", trecho[prefixo.len()..].trim()))
            .map(|valor| valor.trim().to_string())
            .map(|_| trecho)
    })
}

/// Bloco `model:` com leitura JSON na inicialização (M35.2, D1/D4: só
/// id e caminho genérico).
pub(crate) fn bloco_modelo_json(id: &str, relativo: &str) -> String {
    format!(
        "ListModel {{\n    id: {id}\n    Component.onCompleted: {{\n        var xhr = new XMLHttpRequest();\n        xhr.open(\"GET\", \"{relativo}\");\n        xhr.onreadystatechange = function() {{\n            if (xhr.readyState === XMLHttpRequest.DONE) {{\n                var raiz = JSON.parse(xhr.responseText);\n                var lista = Array.isArray(raiz) ? raiz : [raiz];\n                for (var i = 0; i < lista.length; i = i + 1) {{\n                    append(lista[i]);\n                }}\n            }}\n        }};\n        xhr.send();\n    }}\n}}"
    )
}

/// Conversão do campo XML para o `append` (M35.2): texto cru, número via
/// `Number`, bool via comparação.
pub(crate) fn expressao_campo_xml(tipo: &str, campo: &str) -> String {
    match tipo {
        "numero" => format!("Number(textoDe(no, \"{campo}\"))"),
        "bool" => format!("textoDe(no, \"{campo}\") === \"true\""),
        _ => format!("textoDe(no, \"{campo}\")"),
    }
}

/// Bloco `model:` com leitura XML na inicialização (M35.2): lista de
/// registros (`Some(tag)`) ou registro único (`None`).
pub(crate) fn bloco_modelo_xml(
    id: &str,
    relativo: &str,
    registro: Option<&str>,
    esquema: &[(String, String)],
) -> String {
    let campos = esquema
        .iter()
        .map(|(campo, tipo)| format!("                            {}: {},", campo, expressao_campo_xml(tipo, campo)))
        .collect::<Vec<_>>()
        .join("\n");
    let carga = match registro {
        Some(tag) => format!(
            "var filhos = xhr.responseXML.documentElement.childNodes;\n                for (var i = 0; i < filhos.length; i = i + 1) {{\n                    var no = filhos[i];\n                    if (no.nodeName === \"{tag}\") {{\n                        append({{\n{campos}\n                        }});\n                    }}\n                }}"
        ),
        None => format!(
            "var no = xhr.responseXML.documentElement;\n                append({{\n{campos}\n                }});"
        ),
    };
    format!(
        "ListModel {{\n    id: {id}\n    Component.onCompleted: {{\n        var xhr = new XMLHttpRequest();\n        xhr.open(\"GET\", \"{relativo}\");\n        xhr.onreadystatechange = function() {{\n            if (xhr.readyState === XMLHttpRequest.DONE) {{\n                {carga}\n            }}\n        }};\n        xhr.send();\n    }}\n    function textoDe(no, campo) {{\n        var filhos = no.childNodes;\n        for (var j = 0; j < filhos.length; j = j + 1) {{\n            if (filhos[j].nodeName === campo) {{\n                return filhos[j].textContent;\n            }}\n        }}\n        return \"\";\n    }}\n}}"
    )
}

/// Bloco `delegate:` espelhando o esquema (M35.2, D1/D4: só nomes de
/// campo genéricos): um rótulo reativo por campo (`text: model.campo`).
pub(crate) fn bloco_delegate(id: &str, esquema: &[(String, String)]) -> String {
    let rotulos = esquema
        .iter()
        .map(|(campo, _)| {
            format!("        Label {{\n            text: model.{campo}\n        }}")
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("Component {{\n    id: {id}\n    Column {{\n{rotulos}\n    }}\n}}")
}

/// Modo do XML para a carga (M35.2): `Some(tag)` quando os filhos da raiz
/// formam lista de registros (mesma regra do esquema); `None` quando a
/// raiz é o registro único.
pub(crate) fn registro_xml(doc: &DocXml) -> Option<String> {
    let filhos = &doc.raiz.filhos;
    if eh_lista_registros(filhos) {
        Some(filhos[0].nome.clone())
    } else {
        None
    }
}

/// Vincula o dado indexado ao `model` da ListView e refaz o delegate
/// pelo esquema (M35.2, um passo só do desfazer via mescla).
///
/// Para cada asset `.json` / `.xml`, garante o carregador
/// (`model: ListModel { … }`, leitura na inicialização) e o delegate
/// (`delegate: Component { … }`, um rótulo reativo por campo). Troca de
/// fonte reescreve sem órfãos; vínculo igual não grava nem empilha.
/// Dado ausente, fora do projeto ou com leitura que não resolve recusa
/// em português sem tocar no QML. Devolve chave e rótulo novos.
pub fn vincular_modelo_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let tipo_objeto = doc.objeto(obj).type_name.clone();
    if tipo_objeto != "ListView" {
        return Err(format!("modelo de dados só em ListView (não {tipo_objeto})"));
    }
    let dado = dados_em(estado)?
        .into_iter()
        .find(|d| d.nome == nome)
        .ok_or_else(|| format!("dado não indexado: {nome}"))?;
    let raiz = estado
        .origem
        .parent()
        .ok_or_else(|| "origem sem raiz para dados".to_string())?
        .to_path_buf();
    let base = alvo
        .caminho
        .parent()
        .ok_or_else(|| "página sem pasta".to_string())?
        .to_path_buf();
    // Valida tudo antes de tocar na sessão: nenhum vínculo parcial.
    let relativo = caminho_relativo(&base, &raiz.join("assets").join(&dado.nome))?;
    let registro = if dado.formato == "xml" {
        let bytes =
            std::fs::read(raiz.join("assets").join(&dado.nome)).map_err(|e| format!("ler dado: {e}"))?;
        let doc_xml = parse_xml_minimo(&bytes)
            .map_err(|e| format!("esquema inválido: {nome} ({e})"))?;
        registro_xml(&doc_xml)
    } else {
        None
    };
    let em_uso = format!(
        "{}\n{}",
        texto_vinculo(&doc, obj, "model").unwrap_or_default(),
        texto_vinculo(&doc, obj, "delegate").unwrap_or_default()
    );
    let base_id = base_dados_do_asset(&dado.nome);
    let id_modelo = id_livre_para(&doc, &format!("model_{base_id}"), &em_uso);
    let id_delegate = id_livre_para(&doc, &format!("delegate_{base_id}"), &em_uso);
    let valor_modelo = if dado.formato == "xml" {
        bloco_modelo_xml(&id_modelo, &relativo, registro.as_deref(), &dado.esquema)
    } else {
        bloco_modelo_json(&id_modelo, &relativo)
    };
    let valor_delegate = bloco_delegate(&id_delegate, &dado.esquema);
    let esperado_modelo = format!("model: {valor_modelo}");
    let esperado_delegate = format!("delegate: {valor_delegate}");
    if texto_vinculo(&doc, obj, "model").as_deref() == Some(esperado_modelo.trim())
        && texto_vinculo(&doc, obj, "delegate").as_deref() == Some(esperado_delegate.trim())
    {
        let rotulo = estado
            .mapa
            .get(chave)
            .cloned()
            .ok_or("vinculado sumiu do mapa")?;
        return Ok((chave.to_string(), rotulo));
    }
    // Amarra as duas pontas sob a mesma mescla: um passo só.
    let mescla = format!("{chave}|modelo-dados");
    let referencia = doc.referencia(obj);
    let op_modelo = EditOp::SetProperty {
        obj: referencia.clone(),
        name: "model".to_string(),
        value: valor_modelo,
    };
    aplicar_e_gravar_mesclando(estado, &alvo, &op_modelo, &mescla)?;
    let op_delegate = EditOp::SetProperty {
        obj: referencia,
        name: "delegate".to_string(),
        value: valor_delegate,
    };
    aplicar_e_gravar_mesclando(estado, &alvo, &op_delegate, &mescla)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("vinculado sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Cara de dado indexado (M35.2): nome simples terminando em `.json`
/// ou `.xml`, sem caixa.
pub(crate) fn parece_dado(texto: &str) -> bool {
    let limpo = texto.trim();
    if limpo.len() < 6 || limpo.contains('/') || limpo.contains('\\') {
        return false;
    }
    let baixo = limpo.to_ascii_lowercase();
    baixo.ends_with(".json") || baixo.ends_with(".xml")
}

/// Propriedades visuais genéricas aceitas em qualquer alvo de estado
/// (M36.1, espelho do `anchors.margins` global do M27.1): nome → categoria.
pub(crate) const ESTADOS_GENERICAS: &[(&str, &str)] = &[
    ("opacity", "numero"),
    ("visible", "bool"),
    ("enabled", "bool"),
    ("scale", "numero"),
    ("rotation", "numero"),
    ("x", "medida"),
    ("y", "medida"),
    ("width", "medida"),
    ("height", "medida"),
];

/// Categoria da propriedade no alvo (M36.1): catálogo por tipo, senão
/// genéricas visuais; ausente nos dois recusa em português.
pub(crate) fn categoria_estado(
    cat: &ustudio_core::catalog::Catalogo,
    tipo_alvo: &str,
    prop: &str,
) -> Result<String, String> {
    if let Some(p) = cat.propriedade(tipo_alvo, prop) {
        return Ok(p.tipo);
    }
    if let Some((_, categoria)) = ESTADOS_GENERICAS.iter().find(|(n, _)| *n == prop) {
        return Ok(categoria.to_string());
    }
    Err(format!(
        "propriedade incompatível: {prop} (não {tipo_alvo})"
    ))
}

/// Interpreta o payload de mudanças (M36.1): registros `propriedade=valor`
/// separados por U+001E (ou quebra de linha, legado do M22.1).
pub(crate) fn parse_mudancas(texto: &str) -> Result<Vec<(String, String)>, String> {
    let mut saidas = Vec::new();
    for registro in quebrar_registros(texto) {
        let (nome, valor) = registro
            .split_once('=')
            .ok_or_else(|| format!("mudança sem `=`: {registro}"))?;
        let (nome, valor) = (nome.trim(), valor.trim());
        if nome.is_empty() {
            return Err(format!("mudança sem propriedade: {registro}"));
        }
        if valor.is_empty() {
            return Err(format!("valor vazio: {nome} (a remoção usa o ↺)"));
        }
        saidas.push((nome.to_string(), valor.to_string()));
    }
    if saidas.is_empty() {
        return Err("estado sem mudanças: informe propriedade=valor".to_string());
    }
    Ok(saidas)
}

/// Bloco `State` canônico (M36.1, D1/D4: só nomes genéricos): primeira
/// linha sem recuo, resto absoluto a partir de `dentro`.
pub(crate) fn bloco_estado(
    dentro: &str,
    passo: &str,
    nome: &str,
    id_alvo: &str,
    mudancas: &[(String, String)],
) -> String {
    let linhas = mudancas
        .iter()
        .map(|(prop, valor)| format!("{dentro}{passo}{prop}: {valor}"))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "State {{\n{dentro}name: \"{nome}\"\n{dentro}PropertyChanges {{\n{dentro}{passo}target: {id_alvo}\n{linhas}\n{dentro}}}\n{dentro}}}"
    )
}

/// Divide o valor do array em peças de topo (M36.1): respeita
/// `{}`/`[]`/`()`, textos com escape e comentários; vírgula de topo
/// separa, resto (inclusive comentários soltos) vira peça verbatim.
pub(crate) fn dividir_pecas(array: &str) -> Result<Vec<String>, String> {
    let dentro = array.trim();
    let corpo = dentro
        .strip_prefix('[')
        .ok_or_else(|| "estados ilegíveis: sem `[`".to_string())?;
    let corpo = corpo
        .strip_suffix(']')
        .ok_or_else(|| "estados ilegíveis: sem `]`".to_string())?;
    let cs: Vec<char> = corpo.chars().collect();
    let mut pecas = Vec::new();
    let mut inicio = 0;
    let mut prof = 0;
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '"' | '\'' => {
                let aspas = cs[i];
                i += 1;
                while i < cs.len() && cs[i] != aspas {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '/' if cs.get(i + 1) == Some(&'/') => {
                while i < cs.len() && cs[i] != '\n' {
                    i += 1;
                }
            }
            '/' if cs.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < cs.len() && !(cs[i] == '*' && cs[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            '{' | '[' | '(' => {
                prof += 1;
                i += 1;
            }
            '}' | ']' | ')' => {
                prof -= 1;
                i += 1;
            }
            ',' if prof == 0 => {
                pecas.push(cs[inicio..i].iter().collect::<String>());
                i += 1;
                inicio = i;
            }
            _ => {
                i += 1;
            }
        }
    }
    pecas.push(cs[inicio..].iter().collect::<String>());
    Ok(pecas)
}

/// Nome do `State` na peça (M36.1): `name: "…"` no primeiro nível;
/// resto (comentários, sem nome) volta `None` e segue verbatim.
pub(crate) fn nome_do_estado(peca: &str) -> Option<String> {
    let cs: Vec<char> = peca.chars().collect();
    let mut prof: i32 = 0;
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '"' => {
                i += 1;
                while i < cs.len() && cs[i] != '"' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '\'' => {
                i += 1;
                while i < cs.len() && cs[i] != '\'' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '/' if cs.get(i + 1) == Some(&'/') => {
                while i < cs.len() && cs[i] != '\n' {
                    i += 1;
                }
            }
            '/' if cs.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < cs.len() && !(cs[i] == '*' && cs[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            '{' => {
                prof += 1;
                i += 1;
            }
            '}' => {
                prof -= 1;
                i += 1;
            }
            _ => {
                if prof == 1 && peca[i..].starts_with("name") {
                    let antes = if i == 0 { ' ' } else { cs[i - 1] };
                    if antes.is_ascii_alphanumeric() || antes == '_' {
                        i += 1;
                        continue;
                    }
                    let mut j = i + 4;
                    while j < cs.len() && matches!(cs[j], ' ' | '\t' | '\n' | '\r') {
                        j += 1;
                    }
                    if cs.get(j) != Some(&':') {
                        i += 1;
                        continue;
                    }
                    j += 1;
                    while j < cs.len() && matches!(cs[j], ' ' | '\t' | '\n' | '\r') {
                        j += 1;
                    }
                    if cs.get(j) != Some(&'"') {
                        return None;
                    }
                    j += 1;
                    let mut nome = String::new();
                    while j < cs.len() && cs[j] != '"' {
                        if cs[j] == '\\' && j + 1 < cs.len() {
                            nome.push(cs[j + 1]);
                            j += 2;
                            continue;
                        }
                        nome.push(cs[j]);
                        j += 1;
                    }
                    return Some(nome);
                }
                i += 1;
            }
        }
    }
    None
}

/// Funde o bloco no array (M36.1): substitui o `State` de mesmo nome,
/// senão anexa; peças alheias seguem verbatim, tudo reindentado sob
/// `dentro`, fecho sob `nivel`.
pub(crate) fn fundir_estados(
    atual: Option<&str>,
    nivel: &str,
    dentro: &str,
    nome: &str,
    bloco: &str,
) -> Result<String, String> {
    let mut pecas: Vec<String> = match atual {
        None => Vec::new(),
        Some(texto) => dividir_pecas(texto)?,
    };
    let mut achou = false;
    pecas = pecas
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            if nome_do_estado(&p).as_deref() == Some(nome) {
                achou = true;
                bloco.to_string()
            } else {
                p.trim().to_string()
            }
        })
        .collect();
    if !achou {
        pecas.push(bloco.to_string());
    }
    // Normaliza o recuo pelo menor prefixo comum: o canônico sai com
    // indentação simples, o artesanal converge nela e o ponto fixo
    // garante a idempotência.
    let corpo = pecas
        .iter()
        .map(|p| {
            let linhas: Vec<&str> = p.lines().collect();
            let minimo = linhas
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.len() - l.trim_start_matches(' ').len())
                .min()
                .unwrap_or(0);
            linhas
                .iter()
                .map(|l| {
                    if l.trim().is_empty() {
                        String::new()
                    } else {
                        format!("{dentro}{}", &l[minimo.min(l.len())..])
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join(",\n");
    Ok(format!("[\n{corpo}\n{nivel}]"))
}

/// Vincula o estado ao componente (M36.1, um passo só do desfazer):
/// garante `states: [ … ]` com o `State` + `PropertyChanges` do alvo.
/// Troca de estado reescreve sem órfãos; vínculo igual não grava nem
/// empilha. Alvo inexistente, propriedade incompatível ou array
/// ilegível recusa em português sem tocar no QML.
pub fn vincular_estado_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome_estado: &str,
    id_alvo: &str,
    mudancas: &[(String, String)],
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let nome_limpo = nome_estado.trim();
    if nome_limpo.is_empty() || nome_limpo.contains(['"', '\n', '\r']) {
        return Err(format!("nome de estado inválido: {nome_estado}"));
    }
    if mudancas.is_empty() {
        return Err("estado sem mudanças: informe propriedade=valor".to_string());
    }
    let alvo_id = doc
        .por_id(id_alvo)
        .ok_or_else(|| format!("alvo inexistente: {id_alvo}"))?;
    let tipo_alvo = doc.objeto(alvo_id).type_name.clone();
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let mut formatadas = Vec::with_capacity(mudancas.len());
    for (prop, valor) in mudancas {
        let categoria = categoria_estado(&cat, &tipo_alvo, prop)?;
        let valor_fmt = formatar_valor(&categoria, valor).map_err(|e| format!("{e} ({prop})"))?;
        formatadas.push((prop.clone(), valor_fmt));
    }
    let recuo = doc.objeto(obj).indent.clone();
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    let nivel = format!("{recuo}{passo}");
    let dentro = format!("{nivel}{passo}");
    let bloco = bloco_estado(&dentro, passo, nome_limpo, id_alvo, &formatadas);
    let atual = texto_vinculo(&doc, obj, "states");
    let valor_atual = atual
        .as_deref()
        .map(|texto| texto.strip_prefix("states:").unwrap_or(texto).trim());
    let valor_novo = fundir_estados(valor_atual, &nivel, &dentro, nome_limpo, &bloco)?;
    let esperado = format!("states: {valor_novo}");
    if atual.as_deref() == Some(esperado.trim()) {
        let rotulo = estado
            .mapa
            .get(chave)
            .cloned()
            .ok_or("vinculado sumiu do mapa")?;
        return Ok((chave.to_string(), rotulo));
    }
    let op = EditOp::SetProperty {
        obj: doc.referencia(obj),
        name: "states".to_string(),
        value: valor_novo,
    };
    let mescla = format!("{chave}|estados");
    aplicar_e_gravar_mesclando(estado, &alvo, &op, &mescla)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("vinculado sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Durações homologadas (M36.2, mesma lei do `verificar_movimento` em
/// `estilo.rs`): `estilo.duracao*` do catálogo e
/// `LomiriAnimation.*Duration`. Milissegundo cru recusa.
pub(crate) const DURACOES_ANIMACAO: &[&str] = &[
    "estilo.duracaoBreve",
    "estilo.duracaoRapida",
    "estilo.duracaoMedia",
    "estilo.duracaoLenta",
    "estilo.duracaoLonga",
    "LomiriAnimation.SnapDuration",
    "LomiriAnimation.FastDuration",
    "LomiriAnimation.BriskDuration",
    "LomiriAnimation.SlowDuration",
    "LomiriAnimation.SleepyDuration",
];

/// Curvas homologadas (M36.2, `doc/padroes-ut.md` §6): o objeto
/// `StandardEasing` (nunca `easing.type:`, que o lint proíbe e só aceita
/// enum int). `Bouncy` e `estilo.duracaoCurta` não constam do padrão e
/// recusam.
pub(crate) const CURVAS_ANIMACAO: &[(&str, &str)] = &[
    ("StandardEasing", "LomiriAnimation.StandardEasing"),
    (
        "LomiriAnimation.StandardEasing",
        "LomiriAnimation.StandardEasing",
    ),
    (
        "StandardEasingReverse",
        "LomiriAnimation.StandardEasingReverse",
    ),
    (
        "LomiriAnimation.StandardEasingReverse",
        "LomiriAnimation.StandardEasingReverse",
    ),
];

/// Tipos de animação aceitos (M36.2).
pub(crate) const TIPOS_ANIMACAO: &[&str] = &["NumberAnimation", "ColorAnimation"];

/// Animação validada pronta para serializar (M36.2).
pub(crate) struct Animacao {
    tipo: String,
    propriedades: Vec<String>,
    duracao: String,
    curva: String,
}

/// Nome de propriedade simples, com pontos de repasse (`anchors.margins`
/// vale; vazio e símbolos recusam).
pub(crate) fn nome_propriedade_valido(nome: &str) -> bool {
    let mut partes = nome.split('.');
    let primeira = match partes.next() {
        Some(p) if !p.is_empty() => p,
        _ => return false,
    };
    if !primeira
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    {
        return false;
    }
    std::iter::once(primeira)
        .chain(partes)
        .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// Interpreta a animação (M36.2, D1/D4: só nomes e tokens genéricos):
/// chaves `tipo`, `propriedades`, `duracao` e `curva`. Token fora do
/// padrão ou tipo incompatível com as propriedades recusa em português.
pub(crate) fn parse_animacao(mudancas: &[(String, String)]) -> Result<Animacao, String> {
    let mut tipo: Option<&str> = None;
    let mut propriedades: Option<&str> = None;
    let mut duracao: Option<&str> = None;
    let mut curva: Option<&str> = None;
    for (chave, valor) in mudancas {
        match chave.as_str() {
            "tipo" => tipo = Some(valor),
            "propriedades" => propriedades = Some(valor),
            "duracao" => duracao = Some(valor),
            "curva" => curva = Some(valor),
            _ => return Err(format!("chave desconhecida: {chave}")),
        }
    }
    let tipo = tipo.ok_or_else(|| "animação sem tipo (NumberAnimation|ColorAnimation)".to_string())?;
    if !TIPOS_ANIMACAO.contains(&tipo) {
        return Err(format!("animação incompatível: {tipo}"));
    }
    let propriedades = propriedades
        .ok_or_else(|| "animação sem propriedades".to_string())?
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    if propriedades.is_empty() {
        return Err("animação sem propriedades".to_string());
    }
    for prop in &propriedades {
        if !nome_propriedade_valido(prop) {
            return Err(format!("propriedade incompatível: {prop}"));
        }
    }
    let duracao = duracao.ok_or_else(|| "animação sem duração".to_string())?;
    if !DURACOES_ANIMACAO.contains(&duracao) {
        return Err(format!(
            "duração fora do padrão: {duracao} (use estilo.duracao* ou LomiriAnimation.*Duration)"
        ));
    }
    let curva = curva.ok_or_else(|| "animação sem curva".to_string())?;
    let (_, curva) = CURVAS_ANIMACAO
        .iter()
        .find(|(aceita, _)| *aceita == curva)
        .ok_or_else(|| {
            format!("curva fora do padrão: {curva} (use LomiriAnimation.StandardEasing)")
        })?;
    let cor = propriedades.iter().any(|p| p.contains("color"));
    if tipo == "ColorAnimation" && !cor {
        return Err("animação incompatível: ColorAnimation pede propriedade de cor".to_string());
    }
    if tipo == "NumberAnimation" && cor {
        return Err("animação incompatível: NumberAnimation não anima cor (use ColorAnimation)".to_string());
    }
    Ok(Animacao {
        tipo: tipo.to_string(),
        propriedades,
        duracao: duracao.to_string(),
        curva: curva.to_string(),
    })
}

/// Propriedade citada no primeiro nível da peça (M36.2, D1/D4: só nomes
/// genéricos): `nome: "…"`. Generaliza o `nome_do_estado`.
pub(crate) fn propriedade_citada(peca: &str, nome: &str) -> Option<String> {
    let cs: Vec<char> = peca.chars().collect();
    let mut prof: i32 = 0;
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '"' => {
                i += 1;
                while i < cs.len() && cs[i] != '"' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '\'' => {
                i += 1;
                while i < cs.len() && cs[i] != '\'' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '/' if cs.get(i + 1) == Some(&'/') => {
                while i < cs.len() && cs[i] != '\n' {
                    i += 1;
                }
            }
            '/' if cs.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < cs.len() && !(cs[i] == '*' && cs[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            '{' => {
                prof += 1;
                i += 1;
            }
            '}' => {
                prof -= 1;
                i += 1;
            }
            _ => {
                if prof == 1 && peca[i..].starts_with(nome) {
                    let antes = if i == 0 { ' ' } else { cs[i - 1] };
                    if antes.is_ascii_alphanumeric() || antes == '_' {
                        i += 1;
                        continue;
                    }
                    let mut j = i + nome.len();
                    while j < cs.len() && matches!(cs[j], ' ' | '\t' | '\n' | '\r') {
                        j += 1;
                    }
                    if cs.get(j) != Some(&':') {
                        i += 1;
                        continue;
                    }
                    j += 1;
                    while j < cs.len() && matches!(cs[j], ' ' | '\t' | '\n' | '\r') {
                        j += 1;
                    }
                    if cs.get(j) != Some(&'"') {
                        return None;
                    }
                    j += 1;
                    let mut valor = String::new();
                    while j < cs.len() && cs[j] != '"' {
                        if cs[j] == '\\' && j + 1 < cs.len() {
                            valor.push(cs[j + 1]);
                            j += 2;
                            continue;
                        }
                        valor.push(cs[j]);
                        j += 1;
                    }
                    return Some(valor);
                }
                i += 1;
            }
        }
    }
    None
}

/// Par `(from, to)` da peça de transição (M36.2): sem o par, verbatim.
pub(crate) fn par_transicao(peca: &str) -> Option<(String, String)> {
    Some((propriedade_citada(peca, "from")?, propriedade_citada(peca, "to")?))
}

/// Blocos de animação da peça (`<Tipo>Animation { … }` no primeiro nível,
/// verbatim para preservar o artesanal).
pub(crate) fn animacoes_da_peca(peca: &str) -> Vec<(String, String)> {
    let cs: Vec<char> = peca.chars().collect();
    let mut saidas = Vec::new();
    let mut i = 0;
    let mut prof: i32 = 0;
    while i < cs.len() {
        match cs[i] {
            '"' => {
                i += 1;
                while i < cs.len() && cs[i] != '"' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '\'' => {
                i += 1;
                while i < cs.len() && cs[i] != '\'' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '/' if cs.get(i + 1) == Some(&'/') => {
                while i < cs.len() && cs[i] != '\n' {
                    i += 1;
                }
            }
            '/' if cs.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < cs.len() && !(cs[i] == '*' && cs[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            '{' => {
                prof += 1;
                i += 1;
            }
            '}' => {
                prof -= 1;
                i += 1;
            }
            _ => {
                if prof == 1 && peca[i..].chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                    let mut j = i;
                    while j < cs.len() && (cs[j].is_ascii_alphanumeric() || cs[j] == '_') {
                        j += 1;
                    }
                    let ident: String = cs[i..j].iter().collect();
                    if ident.ends_with("Animation") {
                        let mut k = j;
                        while k < cs.len() && matches!(cs[k], ' ' | '\t' | '\n' | '\r') {
                            k += 1;
                        }
                        if cs.get(k) == Some(&'{') {
                            let mut p = 1;
                            let mut f = k + 1;
                            let mut dentro = false;
                            while f < cs.len() {
                                if cs[f] == '"' {
                                    dentro = !dentro;
                                }
                                if !dentro {
                                    if cs[f] == '{' {
                                        p += 1;
                                    } else if cs[f] == '}' {
                                        p -= 1;
                                        if p == 0 {
                                            break;
                                        }
                                    }
                                }
                                f += 1;
                            }
                            if p == 0 {
                                let bloco: String = cs[i..=f].iter().collect();
                                saidas.push((ident, bloco));
                                i = f + 1;
                                continue;
                            }
                        }
                    }
                }
                i += 1;
            }
        }
    }
    saidas
}

/// Bloco de animação canônico (M36.2): primeira linha sem recuo, resto
/// absoluto a partir de `dentro`. Gera `easing:` (objeto), nunca
/// `easing.type:` (o lint proíbe).
pub(crate) fn bloco_animacao(anim: &Animacao, dentro: &str) -> String {
    let props = anim.propriedades.join(",");
    format!(
        "{} {{\n{dentro}properties: \"{props}\"\n{dentro}duration: {}\n{dentro}easing: {}\n{dentro}}}",
        anim.tipo, anim.duracao, anim.curva
    )
}

/// Bloco `Transition` canônico (M36.2): primeira linha sem recuo, resto
/// absoluto a partir de `dentro`.
pub(crate) fn bloco_transicao(dentro: &str, passo: &str, de: &str, para: &str, animacoes: &[String]) -> String {
    let corpo = animacoes
        .iter()
        .map(|a| {
            a.lines()
                .map(|l| {
                    if l.trim().is_empty() {
                        String::new()
                    } else {
                        format!("{dentro}{passo}{l}")
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "Transition {{\n{dentro}from: \"{de}\"\n{dentro}to: \"{para}\"\n{corpo}\n{dentro}}}"
    )
}

/// Emite a coleção com indentação normalizada (M36.1+M36.2): menor prefixo
/// comum vira `dentro`, fecho sob `nivel`; ponto fixo idempotente.
pub(crate) fn emitir_colecao(pecas: &[String], nivel: &str, dentro: &str) -> String {
    let corpo = pecas
        .iter()
        .map(|p| {
            let linhas: Vec<&str> = p.lines().collect();
            let minimo = linhas
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.len() - l.trim_start_matches(' ').len())
                .min()
                .unwrap_or(0);
            linhas
                .iter()
                .map(|l| {
                    if l.trim().is_empty() {
                        String::new()
                    } else {
                        format!("{dentro}{}", &l[minimo.min(l.len())..])
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join(",\n");
    format!("[\n{corpo}\n{nivel}]")
}

/// Funde a transição no array (M36.2): substitui a animação do mesmo tipo
/// no par `(from, to)`, senão anexa a animação; sem o par, anexa o bloco.
/// Peças sem par seguem verbatim.
pub(crate) fn fundir_transicoes(
    atual: Option<&str>,
    nivel: &str,
    dentro: &str,
    passo: &str,
    de: &str,
    para: &str,
    anim: &Animacao,
) -> Result<String, String> {
    let mut pecas: Vec<String> = match atual {
        None => Vec::new(),
        Some(texto) => dividir_pecas(texto)?,
    };
    let mut achou = false;
    pecas = pecas
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            if par_transicao(&p) == Some((de.to_string(), para.to_string())) {
                achou = true;
                let mut anims = animacoes_da_peca(&p);
                let novo = bloco_animacao(anim, "    ");
                let mut trocou = false;
                for (tipo, bloco) in anims.iter_mut() {
                    if *tipo == anim.tipo {
                        *bloco = novo.clone();
                        trocou = true;
                    }
                }
                if !trocou {
                    anims.push((anim.tipo.clone(), novo));
                }
                let corpo = anims
                    .into_iter()
                    .map(|(_, b)| b)
                    .collect::<Vec<_>>()
                    .join("\n");
                bloco_transicao("    ", passo, de, para, &[corpo])
            } else {
                p.trim().to_string()
            }
        })
        .collect();
    if !achou {
        pecas.push(bloco_transicao("    ", passo, de, para, &[bloco_animacao(anim, "    ")]));
    }
    Ok(emitir_colecao(&pecas, nivel, dentro))
}

/// Vincula a transição ao componente (M36.2, um passo só do desfazer).
///
/// Garante `transitions: [ Transition { … } ]` com a animação validada
/// contra os tokens (`duracao` e `curva` homologados, tipo compatível com
/// as propriedades). `from`/`to` precisam existir nos `states` (ou ser
/// `"*"`). Troca reescreve sem órfãos; vínculo igual não grava nem
/// empilha. Recusa em português sem tocar no QML.
pub fn vincular_transicao_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    de: &str,
    para: &str,
    mudancas: &[(String, String)],
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    for (rotulo, valor) in [("origem", de), ("destino", para)] {
        let limpo = valor.trim();
        if limpo.is_empty() || limpo.contains(['"', '\n', '\r']) {
            return Err(format!("estado {rotulo} inválido: {valor}"));
        }
    }
    let de = de.trim();
    let para = para.trim();
    let anim = parse_animacao(mudancas)?;
    let nomes: Vec<String> = texto_vinculo(&doc, obj, "states")
        .as_deref()
        .and_then(|t| t.strip_prefix("states:"))
        .map(str::trim)
        .map(dividir_pecas)
        .transpose()?
        .unwrap_or_default()
        .iter()
        .filter_map(|p| nome_do_estado(p))
        .collect();
    for (rotulo, valor) in [("origem", de), ("destino", para)] {
        if valor != "*" && !nomes.iter().any(|n| n.as_str() == valor) {
            return Err(format!("estado {rotulo} inexistente: {valor}"));
        }
    }
    let recuo = doc.objeto(obj).indent.clone();
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    let nivel = format!("{recuo}{passo}");
    let dentro = format!("{nivel}{passo}");
    let atual = texto_vinculo(&doc, obj, "transitions");
    let valor_atual = atual
        .as_deref()
        .map(|texto| texto.strip_prefix("transitions:").unwrap_or(texto).trim());
    let valor_novo = fundir_transicoes(valor_atual, &nivel, &dentro, passo, de, para, &anim)?;
    let esperado = format!("transitions: {valor_novo}");
    if atual.as_deref() == Some(esperado.trim()) {
        let rotulo = estado
            .mapa
            .get(chave)
            .cloned()
            .ok_or("vinculado sumiu do mapa")?;
        return Ok((chave.to_string(), rotulo));
    }
    let op = EditOp::SetProperty {
        obj: doc.referencia(obj),
        name: "transitions".to_string(),
        value: valor_novo,
    };
    let mescla = format!("{chave}|transicoes");
    aplicar_e_gravar_mesclando(estado, &alvo, &op, &mescla)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("vinculado sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Chave de persistência válida (M37.1, D1/D4: só o formato genérico):
/// ASCII `[A-Za-z_][A-Za-z0-9_]*`, sem vazio. Passa byte a byte quando
/// válida (chave é dado do usuário: nunca transformar, só recusar).
pub(crate) fn chave_valida(nome: &str) -> bool {
    let mut letras = nome.chars();
    match letras.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => (),
        _ => return false,
    }
    letras.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Desfaz as aspas da peça de chave (M37.1): `"nome"` vira `nome`;
/// sem aspas, `None` (segue verbatim, fora do índice).
pub(crate) fn chave_citada(peca: &str) -> Option<String> {
    let recorte = peca.trim();
    recorte
        .strip_prefix('"')
        .and_then(|dentro| dentro.strip_suffix('"'))
        .map(str::to_string)
}

/// Funde a chave no array (M37.1): substitui a entrada de mesmo nome,
/// senão anexa citada; peças sem aspas seguem verbatim. Reusa o divisor
/// e o emissor das máquinas de estados.
pub(crate) fn fundir_chaves(
    atual: Option<&str>,
    nivel: &str,
    dentro: &str,
    chave: &str,
) -> Result<String, String> {
    let mut pecas: Vec<String> = match atual {
        None => Vec::new(),
        Some(texto) => dividir_pecas(texto)?,
    };
    let mut achou = false;
    pecas = pecas
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            if chave_citada(&p).as_deref() == Some(chave) {
                achou = true;
                format!("\"{chave}\"")
            } else {
                p.trim().to_string()
            }
        })
        .collect();
    if !achou {
        pecas.push(format!("\"{chave}\""));
    }
    Ok(emitir_colecao(&pecas, nivel, dentro))
}

/// Vincula a chave de persistência ao componente (M37.1, um passo só do
/// desfazer).
///
/// Garante `chaves: [ "nome", … ]` com a entrada validada (ASCII
/// estrito, sem transformar). Vínculo igual não grava nem empilha.
/// Alvo inexistente, chave inválida ou array ilegível recusa em português
/// sem tocar no QML.
pub fn vincular_chave_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let limpa = nome.trim();
    if !chave_valida(limpa) {
        return Err(format!("chave inválida: {nome}"));
    }
    let recuo = doc.objeto(obj).indent.clone();
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    let nivel = format!("{recuo}{passo}");
    let dentro = format!("{nivel}{passo}");
    let atual = texto_vinculo(&doc, obj, "chaves");
    let valor_atual = atual
        .as_deref()
        .map(|texto| texto.strip_prefix("chaves:").unwrap_or(texto).trim());
    let valor_novo = fundir_chaves(valor_atual, &nivel, &dentro, limpa)?;
    let esperado = format!("chaves: {valor_novo}");
    if atual.as_deref() == Some(esperado.trim()) {
        let rotulo = estado
            .mapa
            .get(chave)
            .cloned()
            .ok_or("vinculado sumiu do mapa")?;
        return Ok((chave.to_string(), rotulo));
    }
    let op = EditOp::SetProperty {
        obj: doc.referencia(obj),
        name: nome_da_lista(&doc, obj, "chaves"),
        value: valor_novo,
    };
    let mescla = format!("{chave}|chaves");
    aplicar_e_gravar_mesclando(estado, &alvo, &op, &mescla)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("vinculado sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Índice determinístico das chaves de persistência do projeto (M37.1):
/// união ordenada dos arrays `chaves:` de todas as Páginas, só entradas
/// válidas. Página ilegível é pulada (a trava de sintaxe mora na
/// edição); projeto sem chaves vira lista vazia, sem erro.
pub fn chaves_em(estado: &EstadoCanvas) -> Result<Vec<String>, String> {
    use std::collections::BTreeSet;
    let mut paginas: Vec<std::path::PathBuf> = estado
        .alvos
        .values()
        .map(|alvo| alvo.caminho.clone())
        .collect();
    paginas.sort();
    paginas.dedup();
    let mut chaves = BTreeSet::new();
    for pagina in paginas {
        let Ok(texto) = std::fs::read_to_string(&pagina) else {
            continue;
        };
        let Ok(doc) = ustudio_core::qml_source::parse(&pagina, &texto) else {
            continue;
        };
        for objeto in &doc.objects {
            let Some(prop) = objeto.props.iter().find(|p| p.name == "chaves") else {
                continue;
            };
            let Ok(pecas) = dividir_pecas(&prop.text) else {
                continue;
            };
            for peca in pecas {
                if let Some(nome) = chave_citada(&peca) {
                    if chave_valida(&nome) {
                        chaves.insert(nome);
                    }
                }
            }
        }
    }
    Ok(chaves.into_iter().collect())
}

/// Lista as chaves de persistência pelo `PRONTO` (M37.1, síncrono, sem
/// recarregar): um nome por linha, ou `"erro: …"`.
pub fn chaves() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match chaves_em(&guarda) {
        Ok(chaves) => chaves.join("\n"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula a chave de persistência pelo `PRONTO` (`"ok|chave|rotulo"` ou
/// `"erro: …"`).
pub fn vincular_chave(chave: &str, nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_chave_em(&mut guarda, chave, nome) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Edição que acrescenta o `import` depois do último import da página (ou
/// no topo, sem nenhum), quando o módulo ainda não é importado. A mesma
/// regra para todo gerador.
pub(crate) fn edicao_import(texto: &str, import: &str) -> Option<(usize, usize, String)> {
    let modulo = import.split_whitespace().nth(1)?;
    let ja_tem = texto.lines().any(|l| {
        let l = l.trim_start();
        l.starts_with("import ") && l.split_whitespace().nth(1) == Some(modulo)
    });
    if ja_tem {
        return None;
    }
    let mut fim = 0;
    let mut comeco = 0;
    for linha in texto.split_inclusive('\n') {
        if linha.trim_start().starts_with("import ") {
            fim = comeco + linha.len();
        }
        comeco += linha.len();
    }
    Some((fim, fim, format!("{import}\n")))
}

/// Import do banco local (M37.2): `QtQuick.LocalStorage 2.0`, exigido
/// pelas rotinas de leitura/escrita.
pub(crate) const IMPORT_ARMAZENAMENTO: &str = "import QtQuick.LocalStorage 2.0";

/// Tipos primitivos da persistência (M37.2, D1/D4: só o vocabulário
/// genérico do M21.2): `texto`, `numero` ou `bool`.
pub(crate) fn tipo_persistencia(tipo: &str) -> Result<&'static str, String> {
    match tipo.trim() {
        "texto" => Ok("texto"),
        "numero" => Ok("numero"),
        "bool" => Ok("bool"),
        outro => Err(format!("tipo \"{outro}\": use texto|numero|bool")),
    }
}

/// Um nível a mais de recuo (M37.2): preserva o passo do arquivo
/// (espaço ou `tab`).
pub(crate) fn mais_um(recuo: &str) -> String {
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    format!("{recuo}{passo}")
}

/// Abre (e cria, na primeira vez) o banco `uStudio` com a tabela de
/// chaves (M37.2, D1/D4: só SQL genérico, sem regra de negócio).
pub(crate) fn bloco_banco_dados(nivel: &str, dentro: &str, fundo: &str) -> String {
    format!(
        "{nivel}function bancoDados() {{\n\
         {dentro}var banco = LocalStorage.openDatabaseSync(\"uStudio\", \"1.0\", \"uStudio\", 100000);\n\
         {dentro}banco.transaction(function(tx) {{\n\
         {fundo}tx.executeSql(\"CREATE TABLE IF NOT EXISTS chaves (nome TEXT UNIQUE, valor TEXT)\");\n\
         {dentro}}});\n\
         {dentro}return banco;\n\
         {nivel}}}"
    )
}

/// Escrita crua (M37.2): serializa via `String()` e grava com
/// `INSERT OR REPLACE`, então repetir nunca duplica linha.
pub(crate) fn bloco_definir_item(nivel: &str, dentro: &str, fundo: &str) -> String {
    format!(
        "{nivel}function setItem(chave, valor) {{\n\
         {dentro}bancoDados().transaction(function(tx) {{\n\
         {fundo}tx.executeSql(\"INSERT OR REPLACE INTO chaves (nome, valor) VALUES (?, ?)\", [chave, String(valor)]);\n\
         {dentro}}});\n\
         {nivel}}}"
    )
}

/// Leitura crua (M37.2): `null` quando a chave ainda não foi gravada,
/// para a restauração nunca esmagar o valor-padrão do QML.
pub(crate) fn bloco_obter_item(nivel: &str, dentro: &str, fundo: &str) -> String {
    format!(
        "{nivel}function getItem(chave) {{\n\
         {dentro}var saida = null;\n\
         {dentro}bancoDados().readTransaction(function(tx) {{\n\
         {fundo}var leitura = tx.executeSql(\"SELECT valor FROM chaves WHERE nome = ?\", [chave]);\n\
         {fundo}if (leitura.rows.length > 0) {{\n\
         {fundo}    saida = leitura.rows.item(0).valor;\n\
         {fundo}}}\n\
         {dentro}}});\n\
         {dentro}return saida;\n\
         {nivel}}}"
    )
}

/// Escrita por chave (M37.2): salva a propriedade atual no banco.
pub(crate) fn bloco_guardar_chave(nivel: &str, dentro: &str, chave: &str, prop: &str) -> String {
    format!(
        "{nivel}function guardar_{chave}() {{\n\
         {dentro}setItem(\"{chave}\", {prop});\n\
         {nivel}}}"
    )
}

/// Restauração por chave e tipo (M37.2): lê no `Component.onCompleted`
/// e converte (`texto` direto, `numero` via `Number`, `bool` via
/// comparação com `"true"`); `null` preserva o padrão.
pub(crate) fn linhas_restaurar(dentro: &str, fundo: &str, chave: &str, prop: &str, tipo: &str) -> String {
    let conversao = match tipo {
        "numero" => format!("Number(lido_{chave})"),
        "bool" => format!("lido_{chave} === \"true\""),
        _ => format!("lido_{chave}"),
    };
    format!(
        "{dentro}var lido_{chave} = getItem(\"{chave}\");\n\
         {dentro}if (lido_{chave} !== null) {{\n\
         {fundo}{prop} = {conversao};\n\
         {dentro}}}"
    )
}

/// Fim exclusivo do bloco `function … { … }` a partir de `abre`
/// (M37.2): conta chaves ignorando texto entre aspas e comentários.
pub(crate) fn fim_de_funcao(corpo: &str, abre: usize) -> Option<usize> {
    let bytes = corpo.as_bytes();
    let mut i = abre;
    while i < bytes.len() && bytes[i] != b'{' {
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }
    let mut prof = 0usize;
    let mut aspas: Option<u8> = None;
    let mut linha = false;
    let mut bloco = false;
    let mut j = i;
    while j < bytes.len() {
        let b = bytes[j];
        if let Some(a) = aspas {
            if b == b'\\' {
                j += 1;
            } else if b == a {
                aspas = None;
            }
        } else if linha {
            if b == b'\n' {
                linha = false;
            }
        } else if bloco {
            if b == b'*' && bytes.get(j + 1) == Some(&b'/') {
                bloco = false;
                j += 1;
            }
        } else if b == b'"' || b == b'\'' || b == b'`' {
            aspas = Some(b);
        } else if b == b'/' && bytes.get(j + 1) == Some(&b'/') {
            linha = true;
            j += 1;
        } else if b == b'/' && bytes.get(j + 1) == Some(&b'*') {
            bloco = true;
            j += 1;
        } else if b == b'{' {
            prof += 1;
        } else if b == b'}' {
            prof -= 1;
            if prof == 0 {
                return Some(j + 1);
            }
        }
        j += 1;
    }
    None
}

/// Vincula a persistência da propriedade ao banco local (M37.2, D1/D4:
/// só texto genérico): exige a chave registrada no M37.1, injeta o
/// `import QtQuick.LocalStorage`, os auxiliares (`bancoDados`,
/// `setItem`, `getItem`), a escrita `guardar_<chave>` e a restauração
/// no `Component.onCompleted`. Uma chamada empilha exatamente um
/// passo; repetir sem mudar nada não toca no disco.
pub fn vincular_persistencia_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
    propriedade: &str,
    tipo: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let limpa = nome.trim();
    if !chave_valida(limpa) {
        return Err(format!("chave inválida: {nome}"));
    }
    let tipo = tipo_persistencia(tipo)?;
    let objeto = doc.objeto(obj);
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let prop = propriedade.trim();
    if !objeto.props.iter().any(|p| p.name == prop) {
        return Err(format!("propriedade \"{prop}\" ausente em \"{rotulo}\""));
    }
    let registrada = match objeto.props.iter().find(|p| p.name == "chaves") {
        Some(colecao) => dividir_pecas(&colecao.text)
            .map_err(|e| format!("chaves ilegíveis: {e}"))?
            .iter()
            .filter_map(|peca| chave_citada(peca))
            .any(|citada| citada == limpa),
        None => false,
    };
    if !registrada {
        return Err(format!("chave \"{limpa}\" sem registro; vincule primeiro"));
    }
    let faixa = objeto.span.clone();
    let nome_base = "Component.onCompleted".to_string();
    let ao_completar = objeto
        .props
        .iter()
        .find(|p| p.name == nome_base)
        .map(|p| (p.span.clone(), p.text.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let fundo = mais_um(&dentro);
    let corpo = &texto[faixa.clone()];
    let fecha = faixa.end - 1;

    // Peças canônicas (D1/D4: só SQL/JS genérico).
    let pecas = [
        (
            "bancoDados".to_string(),
            bloco_banco_dados(&nivel, &dentro, &fundo),
        ),
        (
            "setItem".to_string(),
            bloco_definir_item(&nivel, &dentro, &fundo),
        ),
        (
            "getItem".to_string(),
            bloco_obter_item(&nivel, &dentro, &fundo),
        ),
        (
            format!("guardar_{limpa}"),
            bloco_guardar_chave(&nivel, &dentro, limpa, prop),
        ),
    ];
    // (início, fim, substituto); vazio = já está canônico.
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    // Membros ausentes compõem uma única inserção no fecho do corpo.
    let mut novos: Vec<String> = Vec::new();
    for (nome_funcao, canonico) in &pecas {
        let marca_atual = format!("function {nome_funcao}(");
        match corpo.find(marca_atual.as_str()) {
            Some(rel) => {
                let abs = faixa.start + rel;
                match fim_de_funcao(&texto, abs) {
                    Some(fim) => {
                        let nucleo = canonico.strip_prefix(nivel.as_str()).unwrap_or(canonico);
                        if texto[abs..fim] != *nucleo {
                            // Recua até o início da linha: o substituto
                            // canônico já traz o próprio recuo.
                            let mut inicio = abs;
                            while inicio > faixa.start
                                && (texto.as_bytes()[inicio - 1] == b' '
                                    || texto.as_bytes()[inicio - 1] == b'\t')
                            {
                                inicio -= 1;
                            }
                            trocas.push((inicio, fim, canonico.clone()));
                        }
                    }
                    None => {
                        return Err(format!("função \"{nome_funcao}\" ilegível em \"{rotulo}\""));
                    }
                }
            }
            None => novos.push(canonico.clone()),
        }
    }
    let restaurar = linhas_restaurar(&dentro, &fundo, limpa, prop, tipo);
    let sentinela = format!("var lido_{limpa} = getItem(\"{limpa}\");");
    match &ao_completar {
        Some((faixa_codigo, codigo)) if codigo.contains(&sentinela) => (),
        Some((faixa_codigo, codigo)) => {
            let recorte = codigo.trim();
            if recorte.starts_with('{') {
                let fim = faixa_codigo.end - 1;
                trocas.push((fim, fim, format!("\n{restaurar}\n{nivel}")));
            } else {
                let antigo = recorte.trim_end_matches(';');
                let bloco = format!("{{\n{dentro}{antigo};\n{restaurar}\n{nivel}}}");
                trocas.push((faixa_codigo.start, faixa_codigo.end, bloco));
            }
        }
        None => novos.push(format!(
            "{nivel}Component.onCompleted: {{\n{restaurar}\n{nivel}}}"
        )),
    }

    let mut edicoes = trocas;
    if !novos.is_empty() {
        let mut inicio_branco = fecha;
        while inicio_branco > faixa.start
            && texto.as_bytes()[inicio_branco - 1].is_ascii_whitespace()
        {
            inicio_branco -= 1;
        }
        let cauda = novos.join("\n");
        edicoes.push((
            inicio_branco,
            fecha + 1,
            format!("\n{cauda}\n{recuo}}}"),
        ));
    }
    // Import após a última linha de `import` (ou no topo).
    edicoes.extend(edicao_import(&texto, IMPORT_ARMAZENAMENTO));
    if edicoes.is_empty() {
        return Ok((limpa.to_string(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((limpa.to_string(), rotulo))
}

/// Vincula a persistência pelo `PRONTO`
/// (`"ok|chave|id"` ou `"erro: …"`).
pub fn vincular_persistencia(chave: &str, nome: &str, propriedade: &str, tipo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_persistencia_em(&mut guarda, chave, nome, propriedade, tipo) {
        Ok((nome_chave, rotulo)) => format!("ok|{nome_chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// URL de endpoint válida (M38.1, D1/D4: só o formato genérico):
/// `http://` ou `https://`, com host, sem branco/controle e sem
/// `"` ou `\` (quebrariam o literal QML). Devolve aparada; nunca
/// transforma, só recusa.
pub(crate) fn url_valida(url: &str) -> Result<String, String> {
    let limpa = url.trim();
    let resto = limpa
        .strip_prefix("https://")
        .or_else(|| limpa.strip_prefix("http://"));
    match resto {
        Some(corpo)
            if !corpo.is_empty()
                && corpo
                    .chars()
                    .all(|c| !c.is_whitespace() && !c.is_control() && c != '"' && c != '\\') =>
        {
            Ok(limpa.to_string())
        }
        _ => Err(format!("url inválida: {url}")),
    }
}

/// Método HTTP permitido (M38.1, D1/D4: só o vocabulário genérico do
/// catálogo): `GET` ou `POST`, em maiúsculo.
pub(crate) fn metodo_rede(metodo: &str) -> Result<&'static str, String> {
    match metodo.trim() {
        "GET" => Ok("GET"),
        "POST" => Ok("POST"),
        outro => Err(format!("método \"{outro}\": use GET|POST")),
    }
}

/// Origem de mídia válida (M39.1, D1/D4: só formato genérico): URL
/// http/https pelo validador do M38.1, ou caminho portátil
/// `assets/…` com extensão de áudio/vídeo do tipo. Devolve o literal
/// QML citado; nunca transforma, só recusa.
pub(crate) fn validar_origem_midia(tipo_objeto: &str, texto: &str) -> Result<String, String> {
    let limpa = texto.trim();
    if url_valida(limpa).is_ok() {
        return Ok(format!("\"{limpa}\""));
    }
    let resto = limpa.strip_prefix("assets/").unwrap_or("");
    let aceita_ext = if tipo_objeto == "Video" { eh_video } else { eh_audio };
    let so_nome = resto.rsplit('/').next().unwrap_or("");
    let valida = !resto.is_empty()
        && !limpa.contains("..")
        && !limpa.contains('\\')
        && resto.chars().all(|c| !c.is_whitespace() && !c.is_control())
        && so_nome.contains('.')
        && aceita_ext(so_nome.rsplit('.').next().unwrap_or(""));
    if valida {
        return Ok(format!("\"{limpa}\""));
    }
    Err(format!("origem inválida: {texto}"))
}

/// Destino da foto (M45.2, D1/D4: só formato genérico): caminho
/// portátil `assets/…` com extensão de imagem; absoluto cru, fuga
/// com `..` ou fora de `assets/` recusa em português. Devolve
/// citado; nunca transforma.
pub(crate) fn validar_destino_camera(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Err(
            "destino vazio: informe o arquivo em assets/ (ex.: assets/foto.jpg)".to_string(),
        );
    }
    if limpo.starts_with('/') {
        return Err(format!("destino absoluto: use assets/… (não {texto})"));
    }
    let resto = limpo.strip_prefix("assets/").unwrap_or("");
    if resto.is_empty() || limpo.contains("..") {
        return Err(format!("destino fora de assets/: use assets/… (não {texto})"));
    }
    if limpo.contains('\\') || resto.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!("destino inválido: {texto}"));
    }
    let so_nome = resto.rsplit('/').next().unwrap_or("");
    if !so_nome.contains('.') || !eh_imagem(so_nome.rsplit('.').next().unwrap_or("")) {
        return Err(format!(
            "destino com extensão inválida: use jpg, jpeg ou png (não {texto})"
        ));
    }
    Ok(format!("\"{limpo}\""))
}

/// Texto de IPC (M44.1, D1/D4: só formato genérico): aparado, sem
/// vazio e sem `"`, `\` ou controles (quebrariam o literal QML).
/// Devolve citado; nunca transforma, só recusa.
pub(crate) fn validar_texto_ipc(campo: &str, texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty()
        || limpo
            .chars()
            .any(|c| c.is_control() || c == '"' || c == '\\')
    {
        return Err(format!("{campo} inválido: {texto}"));
    }
    Ok(format!("\"{limpo}\""))
}


/// Volume de mídia (M39.1) e intensidade háptica: número real entre 0.0
/// e 1.0; `nome` vai na mensagem ("volume", "intensidade").
pub(crate) fn validar_volume(texto: &str, nome: &str) -> Result<(), String> {
    let valor: f64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("{nome} inválido: {texto}"))?;
    if !(0.0..=1.0).contains(&valor) {
        return Err(format!("{nome} fora de 0.0 a 1.0: {texto}"));
    }
    Ok(())
}

/// Intervalo de sensor (M41.1): inteiro de 1 ou mais (ms ou Hz).
pub(crate) fn validar_intervalo_sensor(texto: &str) -> Result<(), String> {
    let valor: i64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("intervalo inválido: {texto}"))?;
    if valor < 1 {
        return Err(format!("intervalo mínimo é 1 ms: {texto}"));
    }
    Ok(())
}

/// Opção do catálogo (M41.1, D1/D4: só vocabulário do TOML):
/// precisa constar nas `opcoes` da propriedade.
pub(crate) fn validar_opcao_catalogo(
    cat: &ustudio_core::catalog::Catalogo,
    tipo_objeto: &str,
    nome: &str,
    texto: &str,
) -> Result<String, String> {
    let limpo = texto.trim();
    let opcoes = cat
        .propriedade(tipo_objeto, nome)
        .map(|p| p.opcoes)
        .unwrap_or_default();
    if opcoes.iter().any(|o| o == limpo) {
        Ok(limpo.to_string())
    } else {
        Err(format!("{nome} desconhecido: {texto}"))
    }
}

/// Limite de pinça (M49.1, D1/D4: só número genérico): real
/// finito e não negativo (fração de escala); texto malformado,
/// negativo ou vazio recusa em português antes do disco.
pub(crate) fn validar_limite_pinca(texto: &str) -> Result<(), String> {
    let valor: f64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("escala inválida: {texto}"))?;
    if !valor.is_finite() || valor < 0.0 {
        return Err(format!("escala inválida: {texto}"));
    }
    Ok(())
}

/// Filtro UUID de bluetooth (M46.1, D1/D4: só formato genérico):
/// UUID canônico de 128 bits (`8-4-4-4-12` hex) ou forma curta de
/// 16/32 bits; vazio ou corrompido recusa em português antes do
/// disco. Devolve citado; nunca transforma.
pub(crate) fn validar_uuid_bluetooth(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Err("uuid vazio: informe o filtro (ex.: 0000180d-0000-1000-8000-00805f9b34fb)".to_string());
    }
    let hex = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit());
    let valido = if limpo.contains('-') {
        let partes: Vec<&str> = limpo.split('-').collect();
        partes.len() == 5
            && [8, 4, 4, 4, 12]
                .iter()
                .zip(partes.iter())
                .all(|(n, p)| p.len() == *n && hex(p))
    } else {
        (limpo.len() == 4 || limpo.len() == 8) && hex(limpo)
    };
    if valido {
        return Ok(format!("\"{limpo}\""));
    }
    Err(format!("uuid inválido: {texto}"))
}

/// Resolução de hardware (M45.1 câmera, M47.1 impressão; D1/D4: só
/// metadados genéricos): texto não vazio (ex.: `1280x720`,
/// `300dpi`), citado; vazio ou com controle/aspas recusa em
/// português antes do disco.
pub(crate) fn validar_resolucao(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Err("resolução vazia: informe os metadados (ex.: 1280x720)".to_string());
    }
    if limpo.chars().any(|c| c.is_control() || c == '"' || c == '\\') {
        return Err(format!("resolução inválida: {texto}"));
    }
    Ok(format!("\"{limpo}\""))
}

/// Nome do endpoint na peça (M38.1): `nome: "…"` no primeiro nível
/// de chaves; resto (comentários, sem nome) volta `None` e segue
/// verbatim.
pub(crate) fn nome_da_requisicao(peca: &str) -> Option<String> {
    campo_da_requisicao(peca, "nome")
}

/// Campo citado da peça (M38.2): `campo: "…"` no primeiro nível de
/// chaves; `None` quando ausente ou sem aspas.
pub(crate) fn campo_da_requisicao(peca: &str, campo: &str) -> Option<String> {
    let cs: Vec<char> = peca.chars().collect();
    let mut prof = 0i32;
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '"' => {
                i += 1;
                while i < cs.len() && cs[i] != '"' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '\'' => {
                i += 1;
                while i < cs.len() && cs[i] != '\'' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            '{' => {
                prof += 1;
                i += 1;
            }
            '}' => {
                prof -= 1;
                i += 1;
            }
            c if (c.is_ascii_alphabetic() || c == '_') && prof == 1 => {
                let inicio = i;
                while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '_') {
                    i += 1;
                }
                let palavra: String = cs[inicio..i].iter().collect();
                let mut j = i;
                while j < cs.len() && (cs[j] == ' ' || cs[j] == '\t') {
                    j += 1;
                }
                if palavra == campo && cs.get(j) == Some(&':') {
                    j += 1;
                    while j < cs.len() && (cs[j] == ' ' || cs[j] == '\t') {
                        j += 1;
                    }
                    if cs.get(j) == Some(&'"') {
                        j += 1;
                        let mut valor = String::new();
                        while j < cs.len() && cs[j] != '"' {
                            if cs[j] == '\\' {
                                j += 1;
                                if j < cs.len() {
                                    valor.push(cs[j]);
                                    j += 1;
                                }
                            } else {
                                valor.push(cs[j]);
                                j += 1;
                            }
                        }
                        return Some(valor);
                    }
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    None
}

/// Peça canônica do endpoint (M38.1, D1/D4: só texto genérico).
pub(crate) fn bloco_requisicao(nome: &str, url: &str, metodo: &str) -> String {
    format!("{{ nome: \"{nome}\", url: \"{url}\", metodo: \"{metodo}\" }}")
}

/// Funde o endpoint no array (M38.1): substitui a entrada de mesmo
/// nome, senão anexa; peças sem nome seguem verbatim. Ponto fixo:
/// fundir o canônico duas vezes não muda bytes.
pub(crate) fn fundir_requisicoes(
    atual: Option<&str>,
    nivel: &str,
    dentro: &str,
    nome: &str,
    bloco: &str,
) -> Result<String, String> {
    let mut pecas: Vec<String> = match atual {
        None => Vec::new(),
        Some(texto) => dividir_pecas(texto).map_err(|e| format!("requisições ilegíveis: {e}"))?,
    };
    let mut achou = false;
    pecas = pecas
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            if nome_da_requisicao(&p).as_deref() == Some(nome) {
                achou = true;
                bloco.to_string()
            } else {
                p.trim().to_string()
            }
        })
        .collect();
    if !achou {
        pecas.push(bloco.to_string());
    }
    Ok(emitir_colecao(&pecas, nivel, dentro))
}

/// Vincula o endpoint ao componente (M38.1, um passo só do desfazer):
/// valida nome, URL e método antes de encostar no disco, garante
/// `requisicoes: [ … ]` com o registro do alvo. Vínculo igual não
/// grava nem empilha; inválido recusa em português sem tocar.
pub fn vincular_requisicao_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
    url: &str,
    metodo: &str,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let limpo = nome.trim();
    if !chave_valida(limpo) {
        return Err(format!("nome inválido: {nome}"));
    }
    let url = url_valida(url)?;
    let metodo = metodo_rede(metodo)?;
    let recuo = doc.objeto(obj).indent.clone();
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    let nivel = format!("{recuo}{passo}");
    let dentro = format!("{nivel}{passo}");
    let atual = texto_vinculo(&doc, obj, "requisicoes");
    let valor_atual = atual
        .as_deref()
        .map(|texto| texto.strip_prefix("requisicoes:").unwrap_or(texto).trim());
    let bloco = bloco_requisicao(limpo, &url, metodo);
    let valor_novo = fundir_requisicoes(valor_atual, &nivel, &dentro, limpo, &bloco)?;
    let esperado = format!("requisicoes: {valor_novo}");
    if atual.as_deref() == Some(esperado.trim()) {
        let rotulo = estado
            .mapa
            .get(chave)
            .cloned()
            .ok_or("vinculado sumiu do mapa")?;
        return Ok((limpo.to_string(), rotulo));
    }
    let op = EditOp::SetProperty {
        obj: doc.referencia(obj),
        name: nome_da_lista(&doc, obj, "requisicoes"),
        value: valor_novo,
    };
    let mescla = format!("{chave}|requisicoes");
    aplicar_e_gravar_mesclando(estado, &alvo, &op, &mescla)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("vinculado sumiu do mapa")?;
    Ok((limpo.to_string(), rotulo))
}

/// Índice determinístico das requisições do projeto (M38.1): união
/// ordenada dos nomes nos arrays `requisicoes:` de todas as Páginas.
/// Página ilegível é pulada (a trava de sintaxe mora na edição);
/// projeto sem endpoints vira lista vazia, sem erro.
pub fn requisicoes_em(estado: &EstadoCanvas) -> Result<Vec<String>, String> {
    use std::collections::BTreeSet;
    let mut paginas: Vec<std::path::PathBuf> = estado
        .alvos
        .values()
        .map(|alvo| alvo.caminho.clone())
        .collect();
    paginas.sort();
    paginas.dedup();
    let mut nomes = BTreeSet::new();
    for pagina in paginas {
        let Ok(texto) = std::fs::read_to_string(&pagina) else {
            continue;
        };
        let Ok(doc) = ustudio_core::qml_source::parse(&pagina, &texto) else {
            continue;
        };
        for objeto in &doc.objects {
            let Some(prop) = objeto.props.iter().find(|p| p.name == "requisicoes") else {
                continue;
            };
            let Ok(pecas) = dividir_pecas(&prop.text) else {
                continue;
            };
            for peca in &pecas {
                if let Some(nome) = nome_da_requisicao(peca) {
                    nomes.insert(nome);
                }
            }
        }
    }
    Ok(nomes.into_iter().collect())
}

/// Nomes dos endpoints pelo `PRONTO` (um por linha ou `"erro: …"`).
pub fn requisicoes() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match requisicoes_em(&guarda) {
        Ok(nomes) => nomes.join("\n"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula a requisição pelo `PRONTO` (`"ok|nome|id"` ou `"erro: …"`).
pub fn vincular_requisicao(chave: &str, nome: &str, url: &str, metodo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_requisicao_em(&mut guarda, chave, nome, url, metodo) {
        Ok((nome_limpo, rotulo)) => format!("ok|{nome_limpo}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Nome da tabela outbox (M40.1, D1/D4: só formato genérico):
/// `outbox_<nome>` quando o nome é ASCII estrito; `None` recusa sem
/// transformar.
pub(crate) fn tabela_da_caixa(nome: &str) -> Option<String> {
    if chave_valida(nome) {
        Some(format!("outbox_{nome}"))
    } else {
        None
    }
}

/// SQL canônico da tabela outbox (M40.1, D1/D4: só DDL genérico):
/// id sequencial, timestamp de inserção e payload textual.
pub(crate) fn bloco_tabela_outbox(nome: &str) -> String {
    format!(
        "CREATE TABLE IF NOT EXISTS outbox_{nome} (id INTEGER PRIMARY KEY AUTOINCREMENT, criado_em INTEGER NOT NULL, carga TEXT NOT NULL);"
    )
}

/// Peça canônica da caixa (M40.1, D1/D4: só texto genérico).
pub(crate) fn bloco_outbox(nome: &str, endpoint: &str) -> String {
    format!("{{ nome: \"{nome}\", endpoint: \"{endpoint}\" }}")
}

/// Vincula a caixa de saída ao componente (M40.1, um passo só do
/// desfazer): valida nome e endpoint (registrado no M38.1 no alvo)
/// antes de encostar no disco, garante `outboxes: [ … ]` com o
/// registro. Vínculo igual não grava nem empilha; inválido recusa em
/// português sem tocar.
pub fn vincular_outbox_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
    endpoint: &str,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let limpo = nome.trim();
    if tabela_da_caixa(limpo).is_none() {
        return Err(format!("nome inválido: {nome}"));
    }
    let destino = endpoint.trim();
    if !chave_valida(destino) {
        return Err(format!("nome inválido: {endpoint}"));
    }
    let objeto = doc.objeto(obj);
    let registrado = objeto
        .props
        .iter()
        .find(|p| p.name == "requisicoes")
        .and_then(|colecao| dividir_pecas(&colecao.text).ok())
        .map(|pecas| {
            pecas
                .iter()
                .filter_map(|p| nome_da_requisicao(p))
                .any(|n| n == destino)
        })
        .unwrap_or(false);
    if !registrado {
        return Err(format!("endpoint \"{destino}\" sem registro; vincule primeiro"));
    }
    let recuo = doc.objeto(obj).indent.clone();
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    let nivel = format!("{recuo}{passo}");
    let dentro = format!("{nivel}{passo}");
    let atual = texto_vinculo(&doc, obj, "outboxes");
    let valor_atual = atual
        .as_deref()
        .map(|texto| texto.strip_prefix("outboxes:").unwrap_or(texto).trim());
    let bloco = bloco_outbox(limpo, destino);
    let valor_novo = fundir_requisicoes(valor_atual, &nivel, &dentro, limpo, &bloco)
        .map_err(|e| e.replace("requisições ilegíveis", "outboxes ilegíveis"))?;
    let esperado = format!("outboxes: {valor_novo}");
    if atual.as_deref() == Some(esperado.trim()) {
        let rotulo = estado
            .mapa
            .get(chave)
            .cloned()
            .ok_or("vinculado sumiu do mapa")?;
        return Ok((limpo.to_string(), rotulo));
    }
    let op = EditOp::SetProperty {
        obj: doc.referencia(obj),
        name: nome_da_lista(&doc, obj, "outboxes"),
        value: valor_novo,
    };
    let mescla = format!("{chave}|outboxes");
    aplicar_e_gravar_mesclando(estado, &alvo, &op, &mescla)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("vinculado sumiu do mapa")?;
    Ok((limpo.to_string(), rotulo))
}

/// Índice determinístico das caixas do projeto (M40.1): união ordenada
/// dos nomes nos arrays `outboxes:` de todas as Páginas. Página
/// ilegível é pulada (a trava de sintaxe mora na edição); projeto sem
/// caixas vira lista vazia, sem erro.
pub fn outboxes_em(estado: &EstadoCanvas) -> Result<Vec<String>, String> {
    use std::collections::BTreeSet;
    let mut paginas: Vec<std::path::PathBuf> = estado
        .alvos
        .values()
        .map(|alvo| alvo.caminho.clone())
        .collect();
    paginas.sort();
    paginas.dedup();
    let mut nomes = BTreeSet::new();
    for pagina in paginas {
        let Ok(texto) = std::fs::read_to_string(&pagina) else {
            continue;
        };
        let Ok(doc) = ustudio_core::qml_source::parse(&pagina, &texto) else {
            continue;
        };
        for objeto in &doc.objects {
            let Some(prop) = objeto.props.iter().find(|p| p.name == "outboxes") else {
                continue;
            };
            let Ok(pecas) = dividir_pecas(&prop.text) else {
                continue;
            };
            for peca in &pecas {
                if let Some(nome) = nome_da_requisicao(peca) {
                    nomes.insert(nome);
                }
            }
        }
    }
    Ok(nomes.into_iter().collect())
}

/// Nomes das caixas pelo `PRONTO` (um por linha ou `"erro: …"`).
pub fn outboxes() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match outboxes_em(&guarda) {
        Ok(nomes) => nomes.join("\n"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula a caixa pelo `PRONTO` (`"ok|nome|id"` ou `"erro: …"`).
pub fn vincular_outbox(chave: &str, nome: &str, endpoint: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_outbox_em(&mut guarda, chave, nome, endpoint) {
        Ok((nome_limpo, rotulo)) => format!("ok|{nome_limpo}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Banco da sincronia (M40.2): abre o `uStudio` local; a tabela de
/// cada caixa nasce no `criar_outbox_<nome>`.
pub(crate) fn bloco_banco_sincronia(nivel: &str, dentro: &str) -> String {
    format!(
        "{nivel}function bancoSincronia() {{\n\
         {dentro}return LocalStorage.openDatabaseSync(\"uStudio\", \"1.0\", \"uStudio\", 100000);\n\
         {nivel}}}"
    )
}

/// Cria a tabela da caixa (M40.2): DDL idempotente do M40.1.
pub(crate) fn bloco_criar_outbox(nivel: &str, dentro: &str, fundo: &str, nome: &str) -> String {
    let ddl = bloco_tabela_outbox(nome);
    format!(
        "{nivel}function criar_outbox_{nome}() {{\n\
         {dentro}bancoSincronia().transaction(function(tx) {{\n\
         {fundo}tx.executeSql(\"{ddl}\");\n\
         {dentro}}});\n\
         {nivel}}}"
    )
}

/// Enfileira a carga (M40.2): garante a tabela e grava com timestamp.
pub(crate) fn bloco_enfileirar(nivel: &str, dentro: &str, fundo: &str, nome: &str) -> String {
    format!(
        "{nivel}function enfileirar_{nome}(carga) {{\n\
         {dentro}criar_outbox_{nome}();\n\
         {dentro}bancoSincronia().transaction(function(tx) {{\n\
         {fundo}tx.executeSql(\"INSERT INTO outbox_{nome} (criado_em, carga) VALUES (?, ?)\", [Date.now(), String(carga)]);\n\
         {dentro}}});\n\
         {nivel}}}"
    )
}

/// Redespacha em FIFO (M40.2): lê por id crescente, reenvia cada carga
/// e apaga só a linha confirmada com HTTP 200.
pub(crate) fn bloco_sincronizar(
    nivel: &str,
    dentro: &str,
    fundo: &str,
    nome: &str,
    url: &str,
    metodo: &str,
) -> String {
    format!(
        "{nivel}function sincronizar_{nome}() {{\n\
         {dentro}criar_outbox_{nome}();\n\
         {dentro}bancoSincronia().readTransaction(function(tx) {{\n\
         {fundo}var filas = tx.executeSql(\"SELECT id, carga FROM outbox_{nome} ORDER BY id\");\n\
         {fundo}for (var i = 0; i < filas.rows.length; i = i + 1) {{\n\
         {fundo}    (function(identificador, carga) {{\n\
         {fundo}        var xhr = new XMLHttpRequest();\n\
         {fundo}        xhr.onreadystatechange = function() {{\n\
         {fundo}            if (xhr.readyState === XMLHttpRequest.DONE && xhr.status === 200) {{\n\
         {fundo}                bancoSincronia().transaction(function(apagar) {{\n\
         {fundo}                    apagar.executeSql(\"DELETE FROM outbox_{nome} WHERE id = ?\", [identificador]);\n\
         {fundo}                }});\n\
         {fundo}            }}\n\
         {fundo}        }};\n\
         {fundo}        xhr.open(\"{metodo}\", \"{url}\");\n\
         {fundo}        xhr.send(carga);\n\
         {fundo}    }})(filas.rows.item(i).id, filas.rows.item(i).carga);\n\
         {fundo}}}\n\
         {dentro}}});\n\
         {nivel}}}"
    )
}

/// Vincula a sincronia à caixa (M40.2, D1/D4: só texto genérico):
/// exige a caixa registrada no M40.1, injeta as quatro funções e os
/// dois disparos no `Component.onCompleted`. Uma chamada empilha
/// exatamente um passo; repetir sem mudar nada não toca no disco.
pub fn vincular_sincronia_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let limpo = nome.trim();
    if tabela_da_caixa(limpo).is_none() {
        return Err(format!("nome inválido: {nome}"));
    }
    let objeto = doc.objeto(obj);
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let destino = match objeto.props.iter().find(|p| p.name == "outboxes") {
        Some(colecao) => {
            let peca = dividir_pecas(&colecao.text)
                .map_err(|e| format!("outboxes ilegíveis: {e}"))?
                .into_iter()
                .find(|p| nome_da_requisicao(p).as_deref() == Some(limpo))
                .ok_or_else(|| format!("caixa \"{limpo}\" sem registro; vincule primeiro"))?;
            campo_da_requisicao(&peca, "endpoint")
                .ok_or_else(|| format!("caixa \"{limpo}\" sem registro; vincule primeiro"))?
        }
        None => {
            return Err(format!("caixa \"{limpo}\" sem registro; vincule primeiro"));
        }
    };
    let (url, metodo) = match objeto.props.iter().find(|p| p.name == "requisicoes") {
        Some(colecao) => {
            let peca = dividir_pecas(&colecao.text)
                .map_err(|e| format!("requisições ilegíveis: {e}"))?
                .into_iter()
                .find(|p| nome_da_requisicao(p).as_deref() == Some(destino.as_str()))
                .ok_or_else(|| format!("endpoint \"{destino}\" sem registro; vincule primeiro"))?;
            let url = campo_da_requisicao(&peca, "url")
                .ok_or_else(|| format!("endpoint \"{destino}\" sem registro; vincule primeiro"))?;
            let metodo = campo_da_requisicao(&peca, "metodo")
                .ok_or_else(|| format!("endpoint \"{destino}\" sem registro; vincule primeiro"))?;
            (url_valida(&url)?, metodo_rede(&metodo)?.to_string())
        }
        None => {
            return Err(format!("endpoint \"{destino}\" sem registro; vincule primeiro"));
        }
    };
    let faixa = objeto.span.clone();
    let ao_completar = objeto
        .props
        .iter()
        .find(|p| p.name == "Component.onCompleted")
        .map(|p| (p.span.clone(), p.text.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let fundo = mais_um(&dentro);
    let corpo = &texto[faixa.clone()];
    let fecha = faixa.end - 1;

    let pecas = [
        (
            "bancoSincronia".to_string(),
            bloco_banco_sincronia(&nivel, &dentro),
        ),
        (
            format!("criar_outbox_{limpo}"),
            bloco_criar_outbox(&nivel, &dentro, &fundo, limpo),
        ),
        (
            format!("enfileirar_{limpo}"),
            bloco_enfileirar(&nivel, &dentro, &fundo, limpo),
        ),
        (
            format!("sincronizar_{limpo}"),
            bloco_sincronizar(&nivel, &dentro, &fundo, limpo, &url, &metodo),
        ),
    ];
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    let mut novos: Vec<String> = Vec::new();
    for (nome_funcao, canonico) in &pecas {
        let marca_atual = format!("function {nome_funcao}(");
        match corpo.find(marca_atual.as_str()) {
            Some(rel) => {
                let abs = faixa.start + rel;
                match fim_de_funcao(&texto, abs) {
                    Some(fim) => {
                        let nucleo = canonico.strip_prefix(nivel.as_str()).unwrap_or(canonico);
                        if texto[abs..fim] != *nucleo {
                            let mut inicio = abs;
                            while inicio > faixa.start
                                && (texto.as_bytes()[inicio - 1] == b' '
                                    || texto.as_bytes()[inicio - 1] == b'\t')
                            {
                                inicio -= 1;
                            }
                            trocas.push((inicio, fim, canonico.clone()));
                        }
                    }
                    None => {
                        return Err(format!("função \"{nome_funcao}\" ilegível em \"{rotulo}\""));
                    }
                }
            }
            None => novos.push(canonico.clone()),
        }
    }
    let disparos = [
        format!("criar_outbox_{limpo}();"),
        format!("sincronizar_{limpo}();"),
    ];
    match &ao_completar {
        Some((faixa_codigo, codigo))
            if disparos.iter().all(|d| codigo.contains(d)) => {}
        Some((faixa_codigo, codigo)) => {
            let faltam: Vec<String> = disparos
                .iter()
                .filter(|d| !codigo.contains(*d))
                .map(|d| format!("{dentro}{d}"))
                .collect();
            let recorte = codigo.trim();
            if recorte.starts_with('{') {
                let fim = faixa_codigo.end - 1;
                trocas.push((fim, fim, format!("\n{}\n{nivel}", faltam.join("\n"))));
            } else {
                let antigo = recorte.trim_end_matches(';');
                let bloco = format!("{{\n{dentro}{antigo};\n{}\n{nivel}}}", faltam.join("\n"));
                trocas.push((faixa_codigo.start, faixa_codigo.end, bloco));
            }
        }
        None => novos.push(format!(
            "{nivel}Component.onCompleted: {{\n{dentro}{}\n{dentro}{}\n{nivel}}}",
            disparos[0], disparos[1]
        )),
    }

    let mut edicoes = trocas;
    if !novos.is_empty() {
        let mut inicio_branco = fecha;
        while inicio_branco > faixa.start
            && texto.as_bytes()[inicio_branco - 1].is_ascii_whitespace()
        {
            inicio_branco -= 1;
        }
        let cauda = novos.join("\n");
        edicoes.push((
            inicio_branco,
            fecha + 1,
            format!("\n{cauda}\n{recuo}}}"),
        ));
    }
    edicoes.extend(edicao_import(&texto, IMPORT_ARMAZENAMENTO));
    if edicoes.is_empty() {
        return Ok((limpo.to_string(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((limpo.to_string(), rotulo))
}

/// Vincula a sincronia pelo `PRONTO` (`"ok|nome|id"` ou `"erro: …"`).
pub fn vincular_sincronia(chave: &str, nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_sincronia_em(&mut guarda, chave, nome) {
        Ok((nome_limpo, rotulo)) => format!("ok|{nome_limpo}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Formato da resposta (M38.2, D1/D4: só o vocabulário genérico):
/// `json` (via `JSON.parse`) ou `texto` (corpo cru).
pub(crate) fn formato_resposta(formato: &str) -> Result<&'static str, String> {
    match formato.trim() {
        "json" => Ok("json"),
        "texto" => Ok("texto"),
        outro => Err(format!("formato \"{outro}\": use json|texto")),
    }
}

/// Busca síncrona por endpoint (M38.2): `timeout` canônico de 15 s,
/// escuta `onreadystatechange`, só atribui com status 200; `json`
/// passa por `JSON.parse` atômico (malformado preserva o padrão),
/// `texto` atribui o corpo cru.
pub(crate) fn bloco_carregar(
    nivel: &str,
    dentro: &str,
    nome: &str,
    url: &str,
    metodo: &str,
    prop: &str,
    formato: &str,
) -> String {
    let fundo = mais_um(dentro);
    let entrega = match formato {
        "texto" => format!("{prop} = xhr.responseText;"),
        _ => format!("{prop} = JSON.parse(xhr.responseText);"),
    };
    format!(
        "{nivel}function carregar_{nome}() {{\n\
         {dentro}var xhr = new XMLHttpRequest();\n\
         {dentro}xhr.timeout = 15000;\n\
         {dentro}xhr.onreadystatechange = function() {{\n\
         {fundo}if (xhr.readyState === XMLHttpRequest.DONE) {{\n\
         {fundo}    if (xhr.status === 200) {{\n\
         {fundo}        try {{\n\
         {fundo}            {entrega}\n\
         {fundo}        }} catch (ignorado) {{}}\n\
         {fundo}    }}\n\
         {fundo}}}\n\
         {dentro}}};\n\
         {dentro}xhr.open(\"{metodo}\", \"{url}\");\n\
         {dentro}xhr.send();\n\
         {nivel}}}"
    )
}

/// Vincula a conexão ao componente (M38.2, D1/D4: só texto genérico):
/// exige o endpoint registrado no M38.1, injeta `carregar_<nome>` e
/// o disparo no `Component.onCompleted`. Uma chamada empilha
/// exatamente um passo; repetir sem mudar nada não toca no disco.
pub fn vincular_conexao_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
    propriedade: &str,
    formato: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let limpo = nome.trim();
    if !chave_valida(limpo) {
        return Err(format!("nome inválido: {nome}"));
    }
    let prop = propriedade.trim();
    let objeto = doc.objeto(obj);
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    if !objeto.props.iter().any(|p| p.name == prop) {
        return Err(format!("propriedade \"{prop}\" ausente em \"{rotulo}\""));
    }
    let formato = formato_resposta(formato)?;
    let (url, metodo) = match objeto.props.iter().find(|p| p.name == "requisicoes") {
        Some(colecao) => {
            let peca = dividir_pecas(&colecao.text)
                .map_err(|e| format!("requisições ilegíveis: {e}"))?
                .into_iter()
                .find(|p| nome_da_requisicao(p).as_deref() == Some(limpo))
                .ok_or_else(|| format!("endpoint \"{limpo}\" sem registro; vincule primeiro"))?;
            let url = campo_da_requisicao(&peca, "url")
                .ok_or_else(|| format!("endpoint \"{limpo}\" sem registro; vincule primeiro"))?;
            let metodo = campo_da_requisicao(&peca, "metodo")
                .ok_or_else(|| format!("endpoint \"{limpo}\" sem registro; vincule primeiro"))?;
            (url_valida(&url)?, metodo_rede(&metodo)?.to_string())
        }
        None => {
            return Err(format!("endpoint \"{limpo}\" sem registro; vincule primeiro"));
        }
    };
    let faixa = objeto.span.clone();
    let ao_completar = objeto
        .props
        .iter()
        .find(|p| p.name == "Component.onCompleted")
        .map(|p| (p.span.clone(), p.text.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let corpo = &texto[faixa.clone()];
    let fecha = faixa.end - 1;

    let canonico = bloco_carregar(&nivel, &dentro, limpo, &url, &metodo, prop, formato);
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    let mut novos: Vec<String> = Vec::new();
    let marca = format!("function carregar_{limpo}(");
    match corpo.find(marca.as_str()) {
        Some(rel) => {
            let abs = faixa.start + rel;
            match fim_de_funcao(&texto, abs) {
                Some(fim) => {
                    let nucleo = canonico.strip_prefix(nivel.as_str()).unwrap_or(&canonico);
                    if texto[abs..fim] != *nucleo {
                        let mut inicio = abs;
                        while inicio > faixa.start
                            && (texto.as_bytes()[inicio - 1] == b' '
                                || texto.as_bytes()[inicio - 1] == b'\t')
                        {
                            inicio -= 1;
                        }
                        trocas.push((inicio, fim, canonico.clone()));
                    }
                }
                None => {
                    return Err(format!("função \"carregar_{limpo}\" ilegível em \"{rotulo}\""));
                }
            }
        }
        None => novos.push(canonico.clone()),
    }
    let chamada = format!("carregar_{limpo}();");
    match &ao_completar {
        Some((faixa_codigo, codigo)) if codigo.contains(&chamada) => (),
        Some((faixa_codigo, codigo)) => {
            let recorte = codigo.trim();
            if recorte.starts_with('{') {
                let fim = faixa_codigo.end - 1;
                trocas.push((fim, fim, format!("\n{dentro}{chamada}\n{nivel}")));
            } else {
                let antigo = recorte.trim_end_matches(';');
                let bloco = format!("{{\n{dentro}{antigo};\n{dentro}{chamada}\n{nivel}}}");
                trocas.push((faixa_codigo.start, faixa_codigo.end, bloco));
            }
        }
        None => novos.push(format!("{nivel}Component.onCompleted: {{\n{dentro}{chamada}\n{nivel}}}")),
    }

    let mut edicoes = trocas;
    if !novos.is_empty() {
        let mut inicio_branco = fecha;
        while inicio_branco > faixa.start
            && texto.as_bytes()[inicio_branco - 1].is_ascii_whitespace()
        {
            inicio_branco -= 1;
        }
        let cauda = novos.join("\n");
        edicoes.push((
            inicio_branco,
            fecha + 1,
            format!("\n{cauda}\n{recuo}}}"),
        ));
    }
    if edicoes.is_empty() {
        return Ok((limpo.to_string(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((limpo.to_string(), rotulo))
}

/// Método de playback (M39.2, D1/D4: só o vocabulário genérico):
/// `play`, `pause` ou `stop`.
pub(crate) fn metodo_playback(metodo: &str) -> Result<&'static str, String> {
    match metodo.trim() {
        "play" => Ok("play"),
        "pause" => Ok("pause"),
        "stop" => Ok("stop"),
        outro => Err(format!("método \"{outro}\": use play|pause|stop")),
    }
}

/// Vincula o playback ao gatilho (M39.2, D1/D4: só texto genérico):
/// audita o método, exige a mídia (`Audio`/`Video` com esse `id`) na
/// mesma página e fia `<id>.<metodo>();` no `onClicked` do gatilho.
/// Uma chamada empilha exatamente um passo; repetir sem mudar nada
/// não toca no disco.
pub fn vincular_playback_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_midia: &str,
    metodo: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let metodo = metodo_playback(metodo)?;
    let midia = id_midia.trim();
    if !eh_id_qml(midia) {
        return Err(format!("id de mídia inválido: {id_midia}"));
    }
    let eh_midia = doc.objects.iter().any(|o| {
        o.id.as_deref() == Some(midia) && matches!(o.type_name.as_str(), "Audio" | "Video")
    });
    if !eh_midia {
        return Err(format!("sem mídia \"{midia}\" em Audio|Video"));
    }
    let objeto = doc.objeto(obj);
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let faixa = objeto.span.clone();
    let ao_clicar = objeto
        .handlers
        .iter()
        .find(|h| h.signal == "onClicked")
        .map(|h| (h.span.clone(), h.code.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let fecha = faixa.end - 1;

    let chamada = format!("{midia}.{metodo}();");
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    let mut novos: Vec<String> = Vec::new();
    match &ao_clicar {
        Some((faixa_codigo, codigo)) if codigo.contains(&chamada) => (),
        Some((faixa_codigo, codigo)) => {
            let recorte = codigo.trim();
            if recorte.starts_with('{') {
                let fim = faixa_codigo.end - 1;
                trocas.push((fim, fim, format!("\n{dentro}{chamada}\n{nivel}")));
            } else {
                let antigo = recorte.trim_end_matches(';');
                let bloco = format!("{{\n{dentro}{antigo};\n{dentro}{chamada}\n{nivel}}}");
                trocas.push((faixa_codigo.start, faixa_codigo.end, bloco));
            }
        }
        None => novos.push(format!("{nivel}onClicked: {{\n{dentro}{chamada}\n{nivel}}}")),
    }

    let mut edicoes = trocas;
    if !novos.is_empty() {
        let mut inicio_branco = fecha;
        while inicio_branco > faixa.start
            && texto.as_bytes()[inicio_branco - 1].is_ascii_whitespace()
        {
            inicio_branco -= 1;
        }
        let cauda = novos.join("\n");
        edicoes.push((
            inicio_branco,
            fecha + 1,
            format!("\n{cauda}\n{recuo}}}"),
        ));
    }
    if edicoes.is_empty() {
        return Ok((midia.to_string(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((midia.to_string(), rotulo))
}

/// Vincula o playback pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_playback(chave: &str, id_midia: &str, metodo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_playback_em(&mut guarda, chave, id_midia, metodo) {
        Ok((midia, rotulo)) => format!("ok|{midia}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula a telemetria ao sensor (M41.2, D1/D4: só texto genérico):
/// exige o sensor (`PositionSource`/`Accelerometer` com esse `id`) na
/// mesma página, resolve sinal e campos no catálogo e fia as leituras
/// nas props do gatilho dentro do manipulador do sensor. Uma chamada
/// empilha exatamente um passo; repetir sem mudar nada não toca.
pub fn vincular_telemetria_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_sensor: &str,
    canais: &str,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let sensor_id = id_sensor.trim();
    if !eh_id_qml(sensor_id) {
        return Err(format!("id de sensor inválido: {id_sensor}"));
    }
    let sensor = doc
        .objects
        .iter()
        .find(|o| {
            o.id.as_deref() == Some(sensor_id)
                && matches!(o.type_name.as_str(), "PositionSource" | "Accelerometer")
        })
        .ok_or_else(|| format!("sem sensor \"{sensor_id}\" em PositionSource|Accelerometer"))?;
    let tipo_sensor = sensor.type_name.clone();
    let faixa_sensor = sensor.span.clone();
    let sinal = match tipo_sensor.as_str() {
        "PositionSource" => "positionChanged",
        "Accelerometer" => "readingChanged",
        _ => return Err(format!("sem sensor \"{sensor_id}\" em PositionSource|Accelerometer")),
    };
    let manipulador = Catalogo::nome_handler(sinal);
    let gancho = sensor
        .handlers
        .iter()
        .find(|h| h.signal == manipulador)
        .map(|h| (h.span.clone(), h.code.clone()));
    let (objeto_param, campos) = cat
        .parametro_de(&tipo_sensor, sinal)
        .ok_or_else(|| format!("sinal \"{sinal}\" sem parâmetros no catálogo"))?;
    let objeto = doc.objeto(obj);
    let id_gatilho = objeto.id.clone().ok_or_else(|| {
        format!(
            "gatilho sem id para fiar telemetria: {}",
            objeto.type_name
        )
    })?;
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let lista: Vec<&str> = canais.split(',').map(str::trim).collect();
    if lista.len() != campos.len() {
        return Err(format!(
            "canais fora de {} ({}): {canais}",
            campos.len(),
            campos.join(",")
        ));
    }
    for prop in &lista {
        if !objeto.props.iter().any(|p| p.name == *prop) {
            return Err(format!("propriedade \"{prop}\" ausente em \"{rotulo}\""));
        }
    }
    let texto = doc.text.clone();
    let sensor_obj = doc
        .objects
        .iter()
        .find(|o| o.id.as_deref() == Some(sensor_id))
        .expect("sensor relido");
    let recuo = sensor_obj.indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let fecha = faixa_sensor.end - 1;

    let linhas: Vec<String> = lista
        .iter()
        .zip(campos.iter())
        .map(|(prop, campo)| format!("{dentro}{id_gatilho}.{prop} = {objeto_param}.{campo};"))
        .collect();
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    let mut novos: Vec<String> = Vec::new();
    match &gancho {
        Some((faixa_codigo, codigo)) => {
            let faltam: Vec<&String> = linhas.iter().filter(|l| !codigo.contains(*l)).collect();
            if !faltam.is_empty() {
                let recorte = codigo.trim();
                if recorte.starts_with('{') {
                    let fim = faixa_codigo.end - 1;
                    let bloco = faltam
                        .iter()
                        .map(|l| l.to_string())
                        .collect::<Vec<_>>()
                        .join("\n");
                    trocas.push((fim, fim, format!("\n{bloco}\n{nivel}")));
                } else {
                    let antigo = recorte.trim_end_matches(';');
                    let bloco = faltam
                        .iter()
                        .map(|l| l.to_string())
                        .collect::<Vec<_>>()
                        .join("\n");
                    trocas.push((
                        faixa_codigo.start,
                        faixa_codigo.end,
                        format!("{{\n{dentro}{antigo};\n{bloco}\n{nivel}}}"),
                    ));
                }
            }
        }
        None => novos.push(format!(
            "{nivel}{manipulador}: {{\n{}\n{nivel}}}",
            linhas.join("\n")
        )),
    }

    let mut edicoes = trocas;
    if !novos.is_empty() {
        let mut inicio_branco = fecha;
        while inicio_branco > faixa_sensor.start
            && texto.as_bytes()[inicio_branco - 1].is_ascii_whitespace()
        {
            inicio_branco -= 1;
        }
        let cauda = novos.join("\n");
        edicoes.push((
            inicio_branco,
            fecha + 1,
            format!("\n{cauda}\n{recuo}}}"),
        ));
    }
    if edicoes.is_empty() {
        return Ok((sensor_id.to_string(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((sensor_id.to_string(), rotulo))
}

// 5.12: carrega no Qt do 20.04 e do 24.04 (5.15 só no 24.04).
pub(crate) const IMPORT_MULTIMIDIA: &str = "import QtMultimedia 5.12";
pub(crate) const IMPORT_BLUETOOTH: &str = "import QtBluetooth 5.12";
// M49.2: QtSensors declara a versão 5.0 nos exemplos de todas as
// versões do Qt 5 (inclusive 5.15) — `5.15` não resolveria aqui.
pub(crate) const IMPORT_SENSORES: &str = "import QtSensors 5.0";
/// Import háptico (M52.2, D1/D4: só o nome do módulo).
pub(crate) const IMPORT_HAPTICO: &str = "import QtFeedback 5.0";

/// Vincula a câmera ao gatilho (M45.2, D1/D4: só id e caminho
/// genérico): audita o destino portátil, exige a `Camera` com esse
/// `id` na mesma página e fia a chamada no `onClicked` do gatilho
/// (`<id>.imageCapture.capture();`). O destino declara o contrato
/// de salvamento em `assets/` (recusado aqui quando absoluto, fora
/// da pasta ou sem extensão de foto). Uma chamada empilha
/// exatamente um passo; repetir sem mudar nada não toca no disco.
pub fn vincular_camera_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_camera: &str,
    destino: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let camera = id_camera.trim();
    if !eh_id_qml(camera) {
        return Err(format!("id de câmera inválido: {id_camera}"));
    }
    let eh_camera = doc
        .objects
        .iter()
        .any(|o| o.id.as_deref() == Some(camera) && o.type_name == "Camera");
    if !eh_camera {
        return Err(format!("sem câmera \"{camera}\""));
    }
    validar_destino_camera(destino)?;
    let chamada = format!("{camera}.imageCapture.capture();");
    let objeto = doc.objeto(obj);
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let faixa = objeto.span.clone();
    let ao_clicar = objeto
        .handlers
        .iter()
        .find(|h| h.signal == "onClicked")
        .map(|h| (h.span.clone(), h.code.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let fecha = faixa.end - 1;
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    let mut novos: Vec<String> = Vec::new();
    match &ao_clicar {
        Some((faixa_codigo, codigo)) if codigo.contains(&chamada) => (),
        Some((faixa_codigo, codigo)) => {
            let recorte = codigo.trim();
            if recorte.starts_with('{') {
                let fim = faixa_codigo.end - 1;
                trocas.push((fim, fim, format!("\n{dentro}{chamada}\n{nivel}")));
            } else {
                let antigo = recorte.trim_end_matches(';');
                let bloco = format!("{{\n{dentro}{antigo};\n{dentro}{chamada}\n{nivel}}}");
                trocas.push((faixa_codigo.start, faixa_codigo.end, bloco));
            }
        }
        None => novos.push(format!("{nivel}onClicked: {{\n{dentro}{chamada}\n{nivel}}}")),
    }
    // Edição própria no topo: o import não ancora no fecho.
    trocas.extend(edicao_import(&texto, IMPORT_MULTIMIDIA));
    let mut edicoes = trocas;
    if !novos.is_empty() {
        let mut inicio_branco = fecha;
        while inicio_branco > faixa.start
            && texto.as_bytes()[inicio_branco - 1].is_ascii_whitespace()
        {
            inicio_branco -= 1;
        }
        let cauda = novos.join("\n");
        edicoes.push((
            inicio_branco,
            fecha + 1,
            format!("\n{cauda}\n{recuo}}}"),
        ));
    }
    if edicoes.is_empty() {
        return Ok((camera.to_string(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((camera.to_string(), rotulo))
}

/// Vincula a câmera pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_camera(chave: &str, camera: &str, destino: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_camera_em(&mut guarda, chave, camera, destino) {
        Ok((id_camera, rotulo)) => format!("ok|{id_camera}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Fia uma chamada num handler (M46.2, D1/D4: só sintaxe genérica):
/// expressão vira bloco, bloco ganha a linha, verbatim preservado;
/// quando o código já contém a chamada, nada a fazer. Devolve as
/// trocas e, no máximo, um bloco novo para o fecho do objeto.
pub(crate) fn fiar_chamada(
    existente: Option<(usize, usize, &str)>,
    sinal: &str,
    nivel: &str,
    dentro: &str,
    chamada: &str,
) -> (Vec<(usize, usize, String)>, Option<String>) {
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    let mut novo = None;
    match existente {
        Some((_, _, codigo)) if codigo.contains(chamada) => (),
        Some((inicio, fim, codigo)) => {
            let recorte = codigo.trim();
            if recorte.starts_with('{') {
                trocas.push((fim - 1, fim - 1, format!("\n{dentro}{chamada}\n{nivel}")));
            } else {
                let antigo = recorte.trim_end_matches(';');
                let bloco = format!("{{\n{dentro}{antigo};\n{dentro}{chamada}\n{nivel}}}");
                trocas.push((inicio, fim, bloco));
            }
        }
        None => novo = Some(format!("{nivel}{sinal}: {{\n{dentro}{chamada}\n{nivel}}}")),
    }
    (trocas, novo)
}

/// Edição que anexa blocos no fecho do objeto (M46.2): troca só a
/// chave `}` final, preservando o resto byte a byte.
pub(crate) fn anexar_no_fecho(
    texto: &str,
    inicio: usize,
    fecha: usize,
    recuo: &str,
    cauda: &str,
) -> (usize, usize, String) {
    let mut inicio_branco = fecha;
    while inicio_branco > inicio && texto.as_bytes()[inicio_branco - 1].is_ascii_whitespace() {
        inicio_branco -= 1;
    }
    (inicio_branco, fecha + 1, format!("\n{cauda}\n{recuo}}}"))
}

/// Vincula o rádio ao gatilho (M46.2, D1/D4: só ids genéricos):
/// audita o modelo, exige o `BluetoothDiscoveryModel` com esse `id`
/// na mesma página, fia `<id>.running = true;` no `onClicked` do
/// gatilho e a coleta (`device.name`/`device.address`) no
/// `onDeviceDiscovered` do modelo. Import, disparo e escuta fundem
/// exatamente um passo; repetir sem mudar nada não toca no disco.
pub fn vincular_bluetooth_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_descoberta: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let radio = id_descoberta.trim();
    if !eh_id_qml(radio) {
        return Err(format!("id de descoberta inválido: {id_descoberta}"));
    }
    let modelo = doc.objects.iter().position(|o| {
        o.id.as_deref() == Some(radio) && o.type_name == "BluetoothDiscoveryModel"
    });
    let Some(modelo) = modelo else {
        return Err(format!("sem descoberta \"{radio}\""));
    };
    let chamada = format!("{radio}.running = true;");
    let coleta = "console.log(device.name + \" \" + device.address);".to_string();
    let objeto = doc.objeto(obj);
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let faixa = objeto.span.clone();
    let ao_clicar = objeto
        .handlers
        .iter()
        .find(|h| h.signal == "onClicked")
        .map(|h| (h.span.clone(), h.code.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let (mut trocas, novos_gatilho) = fiar_chamada(
        ao_clicar
            .as_ref()
            .map(|(faixa_codigo, codigo)| (faixa_codigo.start, faixa_codigo.end, codigo.as_str())),
        "onClicked",
        &nivel,
        &dentro,
        &chamada,
    );
    let escuta = doc.objeto(modelo);
    let faixa_modelo = escuta.span.clone();
    let ao_descobrir = escuta
        .handlers
        .iter()
        .find(|h| h.signal == "onDeviceDiscovered")
        .map(|h| (h.span.clone(), h.code.clone()));
    let recuo_modelo = doc.objeto(modelo).indent.clone();
    let nivel_modelo = mais_um(&recuo_modelo);
    let dentro_modelo = mais_um(&nivel_modelo);
    let (mut trocas_modelo, novos_modelo) = fiar_chamada(
        ao_descobrir
            .as_ref()
            .map(|(faixa_codigo, codigo)| (faixa_codigo.start, faixa_codigo.end, codigo.as_str())),
        "onDeviceDiscovered",
        &nivel_modelo,
        &dentro_modelo,
        &coleta,
    );
    let mut edicoes = std::mem::take(&mut trocas);
    edicoes.append(&mut trocas_modelo);
    // Mesmo objeto funde os dois blocos numa edição só (o fecho é
    // um); objetos distintos ganham uma edição cada — faixas disjuntas.
    if obj == modelo {
        let mut cauda = String::new();
        for bloco in novos_gatilho.into_iter().chain(novos_modelo) {
            if !cauda.is_empty() {
                cauda.push('\n');
            }
            cauda.push_str(&bloco);
        }
        if !cauda.is_empty() {
            edicoes.push(anexar_no_fecho(&texto, faixa.start, faixa.end - 1, &recuo, &cauda));
        }
    } else {
        if let Some(bloco) = novos_gatilho {
            edicoes.push(anexar_no_fecho(&texto, faixa.start, faixa.end - 1, &recuo, &bloco));
        }
        if let Some(bloco) = novos_modelo {
            edicoes.push(anexar_no_fecho(
                &texto,
                faixa_modelo.start,
                faixa_modelo.end - 1,
                &recuo_modelo,
                &bloco,
            ));
        }
    }
    // Edição própria no topo: o import não ancora no fecho.
    edicoes.extend(edicao_import(&texto, IMPORT_BLUETOOTH));
    if edicoes.is_empty() {
        return Ok((radio.to_string(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((radio.to_string(), rotulo))
}

/// Vincula o rádio pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_bluetooth(chave: &str, descoberta: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_bluetooth_em(&mut guarda, chave, descoberta) {
        Ok((id_radio, rotulo)) => format!("ok|{id_radio}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula o efeito háptico ao gatilho (M52.2, D1/D4: só ids
/// genéricos): audita o receptor, exige o `HapticsEffect` ou
/// `ThemeEffect` com esse `id` na mesma página e fia
/// `<id>.play();` no `onClicked` do gatilho, com o import do
/// QtFeedback. Uma chamada empilha exatamente um passo; repetir
/// sem mudar nada não toca no disco.
pub fn vincular_haptico_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_efeito: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let efeito = id_efeito.trim();
    if !eh_id_qml(efeito) {
        return Err(format!("id de háptico inválido: {id_efeito}"));
    }
    let eh_haptico = doc.objects.iter().any(|o| {
        o.id.as_deref() == Some(efeito)
            && matches!(o.type_name.as_str(), "HapticsEffect" | "ThemeEffect")
    });
    if !eh_haptico {
        return Err(format!("sem háptico \"{efeito}\""));
    }
    let chamada = format!("{efeito}.play();");
    let objeto = doc.objeto(obj);
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let faixa = objeto.span.clone();
    let ao_clicar = objeto
        .handlers
        .iter()
        .find(|h| h.signal == "onClicked")
        .map(|h| (h.span.clone(), h.code.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let (mut edicoes, novos) = fiar_chamada(
        ao_clicar
            .as_ref()
            .map(|(faixa_codigo, codigo)| (faixa_codigo.start, faixa_codigo.end, codigo.as_str())),
        "onClicked",
        &nivel,
        &dentro,
        &chamada,
    );
    if let Some(bloco) = novos {
        edicoes.push(anexar_no_fecho(&texto, faixa.start, faixa.end - 1, &recuo, &bloco));
    }
    // Edição própria no topo: o import não ancora no fecho.
    edicoes.extend(edicao_import(&texto, IMPORT_HAPTICO));
    if edicoes.is_empty() {
        return Ok((efeito.to_string(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((efeito.to_string(), rotulo))
}

/// Vincula o háptico pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_haptico(chave: &str, efeito: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_haptico_em(&mut guarda, chave, efeito) {
        Ok((id_efeito, rotulo)) => format!("ok|{id_efeito}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula a escuta gestual ao componente (M49.2, D1/D4: só sintaxe
/// genérica): despacha pelo tipo — `MultiPointTouchArea` fia
/// `touchPoints` no `onUpdated`, `PinchArea` fia `pinch.scale` e
/// `pinch.rotation` no `onPinchUpdated`, `ProximitySensor` fia
/// `reading.near` no `onReadingChanged` (com import de sensores).
/// M51.2: `AmbientLightSensor` fia `reading.lightLevel` no
/// `onReadingChanged` (mesmo import). M53.2: `OrientationSensor`
/// fia `reading.orientation` no `onReadingChanged` (mesmo
/// import). M54.2: `Magnetometer` fia `reading.x/y/z` e
/// `Compass` fia `reading.azimuth` no `onReadingChanged`
/// (mesmo import). M55.2: `Gyroscope` fia `reading.x/y/z` no
/// `onReadingChanged` (mesmo import).
/// Tipo fora dos homologados recusa em português. Uma chamada
/// empilha exatamente um passo; repetir sem mudar nada não
/// toca no disco.
pub fn vincular_gesto_em(
    estado: &mut EstadoCanvas,
    chave: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let objeto = doc.objeto(obj);
    let tipo = objeto.type_name.clone();
    let (sinal, coleta, import) = match tipo.as_str() {
        "MultiPointTouchArea" => ("onUpdated", "console.log(touchPoints);".to_string(), None),
        "PinchArea" => (
            "onPinchUpdated",
            "console.log(pinch.scale + \" \" + pinch.rotation);".to_string(),
            None,
        ),
        "ProximitySensor" => (
            "onReadingChanged",
            "console.log(reading.near);".to_string(),
            Some(IMPORT_SENSORES),
        ),
        // M51.2: luz ambiente lê o nível canônico (mesmo import
        // `QtSensors 5.0` do desvio M49).
        "AmbientLightSensor" => (
            "onReadingChanged",
            "console.log(reading.lightLevel);".to_string(),
            Some(IMPORT_SENSORES),
        ),
        // M53.2: orientação lê o giro canônico (mesmo import).
        "OrientationSensor" => (
            "onReadingChanged",
            "console.log(reading.orientation);".to_string(),
            Some(IMPORT_SENSORES),
        ),
        // M54.2: magnetismo lê o vetor (x/y/z) e o norte
        // (azimute) no mesmo `onReadingChanged` (mesmo import).
        "Magnetometer" => (
            "onReadingChanged",
            "console.log(reading.x + \" \" + reading.y + \" \" + reading.z);".to_string(),
            Some(IMPORT_SENSORES),
        ),
        "Compass" => (
            "onReadingChanged",
            "console.log(reading.azimuth);".to_string(),
            Some(IMPORT_SENSORES),
        ),
        // M55.2: giroscópio lê a velocidade angular (x/y/z) no
        // mesmo `onReadingChanged` (mesmo import).
        "Gyroscope" => (
            "onReadingChanged",
            "console.log(reading.x + \" \" + reading.y + \" \" + reading.z);".to_string(),
            Some(IMPORT_SENSORES),
        ),
        _ => {
            return Err(format!(
                "sem gesto \"{tipo}\": use MultiPointTouchArea, PinchArea, ProximitySensor, AmbientLightSensor, OrientationSensor, Magnetometer, Compass ou Gyroscope"
            ));
        }
    };
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let faixa = objeto.span.clone();
    let escuta = objeto
        .handlers
        .iter()
        .find(|h| h.signal == sinal)
        .map(|h| (h.span.clone(), h.code.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let (mut edicoes, novos) = fiar_chamada(
        escuta
            .as_ref()
            .map(|(faixa_codigo, codigo)| (faixa_codigo.start, faixa_codigo.end, codigo.as_str())),
        sinal,
        &nivel,
        &dentro,
        &coleta,
    );
    if let Some(bloco) = novos {
        edicoes.push(anexar_no_fecho(&texto, faixa.start, faixa.end - 1, &recuo, &bloco));
    }
    // Edição própria no topo: o import não ancora no fecho.
    if let Some(import) = import {
        edicoes.extend(edicao_import(&texto, import));
    }
    if edicoes.is_empty() {
        return Ok((rotulo.clone(), rotulo));
    }
    edicoes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut novo = texto;
    for (inicio, fim, peca) in &edicoes {
        novo.replace_range(*inicio..*fim, peca);
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok((rotulo.clone(), rotulo))
}

/// Vincula a escuta gestual pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_gesto(chave: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_gesto_em(&mut guarda, chave) {
        Ok((id_gesto, rotulo)) => format!("ok|{id_gesto}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula a telemetria pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_telemetria(chave: &str, sensor: &str, canais: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_telemetria_em(&mut guarda, chave, sensor, canais) {
        Ok((sensor_id, rotulo)) => format!("ok|{sensor_id}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula a conexão pelo `PRONTO` (`"ok|nome|id"` ou `"erro: …"`).
pub fn vincular_conexao(chave: &str, nome: &str, propriedade: &str, formato: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_conexao_em(&mut guarda, chave, nome, propriedade, formato) {
        Ok((nome_limpo, rotulo)) => format!("ok|{nome_limpo}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}
