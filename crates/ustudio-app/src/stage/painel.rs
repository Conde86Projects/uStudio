//! Painel de Propriedades: linhas por objeto, validadores e posição.
//!
//! Código movido do `stage.rs` sem mudar o comportamento: os itens
//! `pub` seguem acessíveis como `crate::stage::nome` (reexportados).

use super::*;

/// Lista as propriedades editáveis do objeto (nome, rótulo, tipo, seção,
/// controle, opções e padrão vindos do catálogo).
pub fn propriedades_de(chave: &str) -> Result<Vec<PropriedadePainel>, String> {
    use ustudio_core::catalog::Catalogo;
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
    let (_, doc, obj) = alvo_por_chave(&estado, chave)?;
    Ok(painel_do_objeto(&cat, &doc, obj))
}

/// Mapeia o tipo do catálogo para as linhas do painel (ordem do TOML).
pub(super) fn painel_do_tipo(
    cat: &ustudio_core::catalog::Catalogo,
    tipo: &str,
) -> Vec<PropriedadePainel> {
    cat.propriedades_de(tipo)
        .iter()
        .filter_map(|n| {
            cat.propriedade(tipo, n).map(|p| PropriedadePainel {
                nome: p.nome,
                rotulo: p.rotulo,
                tipo: p.tipo,
                secao: p.secao,
                controle: p.controle,
                opcoes: p.opcoes,
                padrao: p.padrao.unwrap_or_default(),
                forma: String::new(),
                atual: String::new(),
            })
        })
        .collect()
}

/// Ordem fixa das seções no painel (T3.4): as do tipo, depois as de todo
/// objeto; seção desconhecida fica antes de Visibilidade.
pub(super) const ORDEM_SECOES: &[&str] = &[
    "Estilo do tema",
    "Texto",
    "Botão",
    "Entrada",
    "Valor",
    "Imagem",
    "Forma",
    "Página",
    "Lista",
    "Layout",
    "Visibilidade",
    "Margens",
    "Posição no pai",
    "Avançado",
];

/// Linhas que todo objeto tem (doc/propriedades.md, "Seções de todo
/// objeto"): `nome, rótulo, tipo, seção, controle, padrão`. `so_em` e
/// `posicao` são linhas do painel que gravam várias propriedades.
pub(super) const LINHAS_COMUNS: &[(&str, &str, &str, &str, &str, &str)] = &[
    ("visible", "Visível", "bool", "Visibilidade", "interruptor", "true"),
    ("so_em", "Só em", "nome", "Visibilidade", "so_em", ""),
    ("opacity", "Opacidade", "numero", "Visibilidade", "intervalo", "1"),
    ("anchors.margins", "Margens iguais", "medida", "Margens", "margens", "0"),
    ("anchors.topMargin", "Em cima", "medida", "Margens", "margens", "0"),
    ("anchors.leftMargin", "À esquerda", "medida", "Margens", "margens", "0"),
    ("anchors.rightMargin", "À direita", "medida", "Margens", "margens", "0"),
    ("anchors.bottomMargin", "Embaixo", "medida", "Margens", "margens", "0"),
    ("posicao", "Posição", "nome", "Posição no pai", "posicao", ""),
    ("width", "Largura", "medida", "Avançado", "medida", "tamanho natural"),
    ("height", "Altura", "medida", "Avançado", "medida", "tamanho natural"),
    ("z", "Camada", "numero", "Avançado", "campo", "0"),
    ("clip", "Cortar o que sai", "bool", "Avançado", "interruptor", "false"),
];

/// Contêineres do `QtQuick.Layouts`: eles posicionam e dimensionam os filhos.
pub(super) const LAYOUTS: &[&str] = &["ColumnLayout", "RowLayout", "GridLayout"];

/// Linhas `Layout.*` do filho de um Layout: Expandir na largura e na altura
/// (o `Expanded` do Flutter) e, em Coluna ou Linha, Alinhar no eixo cruzado.
/// O Qt 5.15 não tem fator de proporção (`flex`): só expandir ou fixo.
fn linhas_de_layout(pai: &str) -> Vec<PropriedadePainel> {
    let linha = |nome: &str, rotulo: &str, tipo: &str, controle: &str, opcoes: &[&str]| PropriedadePainel {
        nome: nome.to_string(),
        rotulo: rotulo.to_string(),
        tipo: tipo.to_string(),
        secao: "Layout".to_string(),
        controle: controle.to_string(),
        opcoes: opcoes.iter().map(|o| (*o).to_string()).collect(),
        padrao: if controle == "interruptor" { "false".to_string() } else { String::new() },
        forma: String::new(),
        atual: String::new(),
    };
    let mut linhas = vec![
        linha("Layout.fillWidth", "Expandir na largura", "bool", "interruptor", &[]),
        linha("Layout.fillHeight", "Expandir na altura", "bool", "interruptor", &[]),
    ];
    match pai {
        "ColumnLayout" => linhas.push(linha(
            "Layout.alignment",
            "Alinhar",
            "nome",
            "lista",
            &["Qt.AlignLeft", "Qt.AlignHCenter", "Qt.AlignRight"],
        )),
        "RowLayout" => linhas.push(linha(
            "Layout.alignment",
            "Alinhar",
            "nome",
            "lista",
            &["Qt.AlignTop", "Qt.AlignVCenter", "Qt.AlignBottom"],
        )),
        _ => {}
    }
    linhas
}

/// Âncoras que a Posição no pai controla.
pub(super) const ANCORAS: &[&str] = &[
    "anchors.fill",
    "anchors.centerIn",
    "anchors.left",
    "anchors.right",
    "anchors.horizontalCenter",
    "anchors.top",
    "anchors.bottom",
    "anchors.verticalCenter",
];

/// Propriedades próprias do componente na instância (item 1, rodada 2):
/// cada `property` com valor da raiz de `qml/components/{Tipo}.qml` vira
/// linha na seção "Propriedades do {Tipo}". Só os tipos com controle no
/// painel entram (`string`, `color`, `bool`, `int`, `real`); arquivo
/// ausente ou ilegível rende nada (só as seções comuns aparecem).
/// Pasta `qml/components` a partir de um arquivo do projeto: dentro de
/// `components/` ela é o próprio pai; dentro de `pages/`, a irmã.
pub(super) fn pasta_componentes(caminho: &std::path::Path) -> Option<std::path::PathBuf> {
    let pai = caminho.parent()?;
    match pai.file_name()?.to_str()? {
        "components" => Some(pai.to_path_buf()),
        "pages" => pai
            .parent()
            .map(|qml| qml.join("components")),
        _ => None,
    }
}

pub(super) fn linhas_do_componente(doc: &QmlDocument, obj: usize) -> Vec<PropriedadePainel> {
    let tipo = doc.objeto(obj).type_name.clone();
    let Some(pasta) = pasta_componentes(&doc.path) else {
        return Vec::new();
    };
    let secao = format!("Propriedades do {tipo}");
    declaracoes_do_componente(&pasta, &tipo)
        .into_iter()
        .filter_map(|d| {
            let tipo_linha = tipo_no_painel(&d)?;
            let controle = match tipo_linha {
                "cor" => "cor",
                "bool" => "interruptor",
                _ => "campo",
            };
            Some(PropriedadePainel {
                rotulo: rotulo_legivel(&d.nome),
                nome: d.nome,
                tipo: tipo_linha.to_string(),
                secao: secao.clone(),
                controle: controle.to_string(),
                opcoes: Vec::new(),
                // O alias não tem padrão próprio (o texto é o caminho).
                padrao: if d.tipo == "alias" { String::new() } else { d.padrao },
                forma: String::new(),
                atual: String::new(),
            })
        })
        .collect()
}

/// As `property` da raiz de `{pasta}/{Tipo}.qml` (vazio se o arquivo
/// falta ou não parseia: só as seções comuns aparecem).
pub(super) fn declaracoes_do_componente(
    pasta: &std::path::Path,
    tipo: &str,
) -> Vec<ustudio_core::qml_source::Declaracao> {
    let caminho = pasta.join(format!("{tipo}.qml"));
    std::fs::read_to_string(&caminho)
        .ok()
        .and_then(|texto| parse(&caminho, &texto).ok())
        .map(|doc| doc.declaracoes)
        .unwrap_or_default()
}

/// Tipo da linha no painel (`texto`, `cor`, `bool`, `numero`) pelo tipo
/// declarado; o alias segue a propriedade de destino (`legenda.text` →
/// texto, `legenda.color` → cor). Sem controle (`var`, objeto): `None`.
pub(super) fn tipo_no_painel(d: &ustudio_core::qml_source::Declaracao) -> Option<&'static str> {
    let tipo = if d.tipo == "alias" {
        match d.padrao.rsplit('.').next().filter(|_| d.padrao.contains('.'))? {
            "text" | "title" | "placeholderText" => "string",
            c if c == "color" || c.ends_with("Color") => "color",
            "checked" | "visible" | "enabled" => "bool",
            _ => return None,
        }
    } else {
        d.tipo.as_str()
    };
    match tipo {
        "string" => Some("texto"),
        "color" => Some("cor"),
        "bool" => Some("bool"),
        "int" | "real" | "double" => Some("numero"),
        _ => None,
    }
}

/// Rótulo legível do nome da propriedade: `corFundo` → `Cor fundo`.
pub(super) fn rotulo_legivel(nome: &str) -> String {
    let mut saida = String::new();
    for (i, c) in nome.chars().enumerate() {
        if i == 0 {
            saida.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            saida.push(' ');
            saida.extend(c.to_lowercase());
        } else {
            saida.push(c);
        }
    }
    saida
}

/// Categoria de formatação de uma propriedade própria do componente
/// (a mesma do painel); desconhecida ou ausente rende `""` (grava cru).
pub(super) fn categoria_propriedade_componente(estado: &EstadoCanvas, tipo: &str, nome: &str) -> String {
    declaracoes_do_componente(&estado.origem.join("components"), tipo)
        .iter()
        .find(|d| d.nome == nome)
        .and_then(tipo_no_painel)
        .unwrap_or_default()
        .to_string()
}

/// Painel do objeto: as linhas do tipo e as de todo objeto, na ordem das
/// seções, cada uma com o valor escrito no arquivo.
pub(super) fn painel_do_objeto(
    cat: &ustudio_core::catalog::Catalogo,
    doc: &QmlDocument,
    obj: usize,
) -> Vec<PropriedadePainel> {
    let objeto = doc.objeto(obj);
    let mut linhas = painel_do_tipo(cat, &objeto.type_name);
    // Instância de componente do projeto: as propriedades próprias entram
    // junto (o catálogo não conhece o tipo).
    if cat.por_nome(&objeto.type_name).is_none() {
        linhas.extend(linhas_do_componente(doc, obj));
    }
    // Peça sem tela (sensor, efeito…) não é `Item`: sem linhas de tela.
    let visual = cat.por_nome(&objeto.type_name).is_none_or(|t| t.visual);
    for (nome, rotulo, tipo, secao, controle, padrao) in LINHAS_COMUNS {
        if !visual || linhas.iter().any(|p| p.nome == *nome) {
            continue;
        }
        linhas.push(PropriedadePainel {
            nome: (*nome).to_string(),
            rotulo: (*rotulo).to_string(),
            tipo: (*tipo).to_string(),
            secao: (*secao).to_string(),
            controle: (*controle).to_string(),
            opcoes: Vec::new(),
            padrao: (*padrao).to_string(),
            forma: String::new(),
            atual: String::new(),
        });
    }
    // Filho de Coluna/Linha flexível (QtQuick.Layouts): Expandir e Alinhar
    // (`Layout.*`, que só valem dentro de um Layout).
    if visual {
        let pai = pai_de(doc, obj).map(|p| doc.objeto(p).type_name.as_str()).unwrap_or("");
        if LAYOUTS.contains(&pai) {
            linhas.extend(linhas_de_layout(pai));
        }
    }
    let posto = |secao: &str| {
        ORDEM_SECOES
            .iter()
            .position(|s| *s == secao)
            .unwrap_or_else(|| ORDEM_SECOES.iter().position(|s| *s == "Visibilidade").unwrap_or(0))
    };
    linhas.sort_by_key(|p| posto(&p.secao));
    let todas = props_com_ancoras(doc, obj);
    // A página raiz é posta na tela pelo PageStack: margem, posição e
    // tamanho nela brigam com ele. Só aparecem já gravados (para o ↺).
    if obj == doc.root && objeto.type_name == "Page" {
        let eh_margem =
            |n: &str| n.starts_with("anchors.") && (n.ends_with("Margin") || n.ends_with("margins"));
        let gravada = |quer: &dyn Fn(&str) -> bool| todas.iter().any(|(n, _)| quer(n));
        let margem = gravada(&eh_margem);
        let posicao = gravada(&|n| ANCORAS.contains(&n));
        linhas.retain(|l| match l.nome.as_str() {
            "posicao" => posicao,
            "width" | "height" => gravada(&|n| n == l.nome),
            n if eh_margem(n) => margem,
            _ => true,
        });
    }
    // Campo que guarda o id de outro objeto: os ids da página, menos o dele.
    let mut ids: Vec<String> = (0..doc.objects.len())
        .filter(|o| *o != obj)
        .filter_map(|o| doc.objeto(o).id.clone())
        .collect();
    ids.sort();
    for linha in &mut linhas {
        if linha.tipo == "id" {
            linha.opcoes = ids.clone();
        }
        let (forma, atual) = match linha.nome.as_str() {
            "posicao" => {
                linha.opcoes = eixos_validos(doc, obj);
                let (h, v) = posicao_atual(&todas);
                if h.is_empty() && v.is_empty() {
                    (String::new(), String::new())
                } else {
                    ("literal".to_string(), format!("{h},{v}"))
                }
            }
            "so_em" => {
                let qual = objeto
                    .props
                    .iter()
                    .find(|p| p.name == "visible")
                    .map(|p| so_em_de(&p.text))
                    .unwrap_or("");
                if qual.is_empty() {
                    (String::new(), String::new())
                } else {
                    ("literal".to_string(), qual.to_string())
                }
            }
            nome => match todas.iter().find(|(n, _)| n == nome) {
                Some((_, prop)) => forma_e_valor(linha, prop),
                None => (String::new(), String::new()),
            },
        };
        linha.forma = forma;
        linha.atual = atual;
        // Editores próprios (M20.2/M21.2): ações do cabeçalho e o esquema
        // do ListModel voltam no formato que o painel grava.
        let tipo = objeto.type_name.as_str();
        if tipo == "PageHeader" && linha.nome.ends_with("ActionBar.actions") {
            linha.controle = "acoes".to_string();
            if let Some(lido) = objeto
                .props
                .iter()
                .find(|p| p.name == linha.nome)
                .and_then(|p| acoes_de(&p.text))
            {
                // O editor do painel só entende `icone|texto|destino`: ação com `if` fica no texto cru, sem perder a condição.
                if lido.lines().all(|l| l.split('|').count() == 3) {
                    linha.forma = "acoes".to_string();
                    linha.atual = lido;
                }
            }
        }
        if linha.nome == "alinharFilhos" {
            if let Some(modo) = super::linha::modo_da_linha(doc, obj) {
                linha.forma = "opcao".to_string();
                linha.atual = modo.to_string();
            }
        }
        if linha.nome == "theme" || linha.nome == COR_AJUDA {
            // Os dois moram no `theme: ThemeSettings { … }` (um filho).
            let (_, tema, ajuda) = tema_da_peca(doc, obj);
            let lido = if linha.nome == "theme" {
                tema.map(|t| ("opcao".to_string(), t))
            } else {
                ajuda.map(|cor| {
                    let forma = if cor.starts_with('"') { "literal" } else { "papel" };
                    (forma.to_string(), sem_aspas(&cor))
                })
            };
            if let Some((forma, atual)) = lido {
                linha.forma = forma;
                linha.atual = atual;
            }
        }
        if tipo == "OptionSelector" && linha.nome == "model" {
            linha.controle = "opcoes".to_string();
            if let Some(lido) = objeto
                .props
                .iter()
                .find(|p| p.name == "model")
                .and_then(|p| opcoes_de(&p.text))
            {
                linha.forma = "opcoes".to_string();
                linha.atual = lido;
            }
        }
        if tipo == "TextField" && linha.nome == "validator" {
            // `validator: RegExpValidator { … }` é um filho (objeto como
            // valor), não uma propriedade: lê o literal do filho ligado.
            let do_filho = objeto.children.iter().map(|f| doc.objeto(*f)).find(|f| {
                f.type_name == "RegExpValidator"
                    && doc.text[f.member_span.clone()]
                        .trim_start()
                        .starts_with("validator:")
            });
            let trecho = do_filho.map(|f| doc.text[f.span.clone()].to_string());
            if let Some(lido) = trecho.as_deref().and_then(regex_de) {
                linha.forma = "regex".to_string();
                linha.atual = lido;
            }
        }
        if tipo == "ListView" && linha.nome == "model" {
            linha.controle = "esquema".to_string();
            // `model: ListModel { … }` é um filho (objeto como valor), não
            // uma propriedade: lê o trecho do filho ligado a `model:`.
            let do_filho = objeto.children.iter().map(|f| doc.objeto(*f)).find(|f| {
                f.type_name == "ListModel"
                    && doc.text[f.member_span.clone()].trim_start().starts_with("model:")
            });
            let trecho = do_filho
                .map(|f| doc.text[f.span.clone()].to_string())
                .or_else(|| {
                    objeto.props.iter().find(|p| p.name == "model").map(|p| p.text.clone())
                });
            if let Some(lido) = trecho.as_deref().and_then(esquema_de) {
                linha.forma = "esquema".to_string();
                linha.atual = lido;
            }
        }
        // `model: Algo { … }` que o painel não edita como valor (ListModel de um Repetidor, ListModel
        // sem esquema simples, XmlListModel…): mostra o tipo, fixo; trocar por valor é um passo à parte.
        if matches!(tipo, "Repeater" | "ListView") && linha.nome == "model" && linha.forma != "esquema" {
            let do_filho = objeto.children.iter().map(|f| doc.objeto(*f)).find(|f| {
                doc.text[f.member_span.clone()].trim_start().starts_with("model:")
            });
            if let Some(f) = do_filho {
                linha.forma = "objeto".to_string();
                linha.opcoes = vec![f.type_name.clone()];
                linha.atual = String::new();
            }
        }
    }
    linhas
}

/// Texto entre aspas logo depois de `chave` (`iconName: "info"` → `info`),
/// aceitando `i18n.tr("…")` em volta.
pub(super) fn texto_apos(trecho: &str, chave: &str) -> Option<String> {
    let resto = &trecho[trecho.find(chave)? + chave.len()..];
    let resto = resto.trim_start();
    let resto = resto.strip_prefix("i18n.tr(").unwrap_or(resto).trim_start();
    let resto = resto.strip_prefix('"')?;
    let fim = resto.find('"')?;
    Some(resto[..fim].to_string())
}

/// O corpo (entre as chaves) do `onTriggered:` de uma Action.
fn corpo_do_on_triggered(bloco: &str) -> Option<&str> {
    let depois = &bloco[bloco.find("onTriggered:")? + "onTriggered:".len()..];
    let abre = depois.find('{')?;
    let mut fundo = 0;
    for (i, c) in depois[abre..].char_indices() {
        match c {
            '{' => fundo += 1,
            '}' => {
                fundo -= 1;
                if fundo == 0 {
                    return Some(&depois[abre + 1..abre + i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// A Action cujo `onTriggered` é só `if (variavel) …` com `else` opcional (formato do uStudio), como
/// `icone|texto|destino|condicao|destino do senão`; `None` = não é esse formato.
fn acao_com_condicao(bloco: &str, icone: &str, titulo: &str) -> Option<String> {
    use ustudio_core::qml_source::{ramos_do_handler, Nav};
    let (ramos, resto) = ramos_do_handler(corpo_do_on_triggered(bloco)?);
    if !resto.trim().is_empty() || ramos.is_empty() {
        return None;
    }
    let token = |n: &Nav| match n {
        Nav::Push(d) => d.clone(),
        Nav::Pop => "voltar".to_string(),
        Nav::Trocar(d) => format!("trocar:{d}"),
    };
    let se = ramos.iter().find(|r| !r.senao)?;
    let senao = ramos.iter().find(|r| r.senao).map(|r| token(&r.nav)).unwrap_or_default();
    Some(format!("{icone}|{titulo}|{}|{}|{senao}", token(&se.nav), se.condicao.texto()))
}

/// Lê `[Action {…}, …]` de volta como `icone|texto|destino` por linha
/// (o formato de [`serializar_acoes`]); `None` quando foge do desenho.
pub(super) fn acoes_de(texto: &str) -> Option<String> {
    let t = texto.trim();
    if t == "[]" {
        return Some(String::new());
    }
    let mut saida = Vec::new();
    for bloco in t.split("Action {").skip(1) {
        let icone = texto_apos(bloco, "iconName:")?;
        let titulo = texto_apos(bloco, "text:")?;
        if let Some(linha) = acao_com_condicao(bloco, &icone, &titulo) {
            saida.push(linha);
            continue;
        }
        let destino = match (bloco.contains("pageStack.pop()"), texto_apos(bloco, "Qt.resolvedUrl(")) {
            (true, Some(pagina)) => format!("trocar:{pagina}"),
            (true, None) => "voltar".to_string(),
            (false, pagina) => pagina?,
        };
        saida.push(format!("{icone}|{titulo}|{destino}"));
    }
    if saida.is_empty() {
        None
    } else {
        Some(saida.join("\n"))
    }
}

/// Lê `["a", i18n.tr("b")]` como um texto por linha (o formato de
/// [`serializar_opcoes`]); `None` quando há algo além de textos.
pub(super) fn opcoes_de(texto: &str) -> Option<String> {
    let dentro = texto.trim().strip_prefix('[')?.strip_suffix(']')?;
    let (mut saida, mut fora, mut atual) = (Vec::new(), String::new(), None::<String>);
    let mut chars = dentro.chars();
    while let Some(c) = chars.next() {
        match (&mut atual, c) {
            (Some(t), '\\') => t.push(chars.next()?),
            (Some(_), '"') => saida.push(atual.take()?),
            (Some(t), c) => t.push(c),
            (None, '"') => atual = Some(String::new()),
            (None, c) => fora.push(c),
        }
    }
    // Fora das aspas só pode haver vírgulas, espaços e `i18n.tr( … )`.
    let limpo = fora
        .replace("i18n.tr(", "")
        .chars()
        .all(|c| c.is_whitespace() || c == ',' || c == ')');
    (atual.is_none() && limpo && !saida.is_empty()).then(|| saida.join("\n"))
}

/// Uma opção por registro (U+001E ou `\n`) → `["a", "b"]`; sem opção recusa.
pub(super) fn serializar_opcoes(texto: &str) -> Result<String, String> {
    let itens: Vec<String> = quebrar_registros(texto)
        .iter()
        .map(|o| format!("\"{}\"", o.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();
    if itens.is_empty() {
        return Err("a lista precisa de pelo menos uma opção".to_string());
    }
    Ok(format!("[{}]", itens.join(", ")))
}

/// Lê o primeiro `ListElement` de um `ListModel` como esquema
/// `campo:tipo, …` (o formato de [`parse_esquema`]).
pub(super) fn esquema_de(texto: &str) -> Option<String> {
    let resto = &texto[texto.find("ListElement")?..];
    let dentro = &resto[resto.find('{')? + 1..resto.find('}')?];
    let mut campos = Vec::new();
    for parte in dentro.split(['\n', ';']) {
        let Some((nome, valor)) = parte.split_once(':') else {
            continue;
        };
        let (nome, valor) = (nome.trim(), valor.trim());
        if nome.is_empty() {
            continue;
        }
        let tipo = if valor == "true" || valor == "false" {
            "bool"
        } else if valor.parse::<f64>().is_ok() {
            "numero"
        } else {
            "texto"
        };
        campos.push(format!("{nome}:{tipo}"));
    }
    if campos.is_empty() {
        None
    } else {
        Some(campos.join(", "))
    }
}

/// Como o painel mostra um valor escrito (forma, valor).
pub(super) fn forma_e_valor(
    linha: &PropriedadePainel,
    prop: &ustudio_core::qml_source::Property,
) -> (String, String) {
    use ustudio_core::qml_source::ValueKind;
    let texto = prop.text.trim();
    let par = |forma: &str, valor: &str| (forma.to_string(), valor.to_string());
    match prop.kind {
        ValueKind::Literal => par("literal", &sem_aspas(texto)),
        ValueKind::Gu => match texto.strip_prefix("units.gu(").and_then(|r| r.strip_suffix(')')) {
            Some(numero) => par("gu", numero.trim()),
            None => par("gu", texto),
        },
        ValueKind::PaletteRole => par("papel", texto),
        ValueKind::Expression => {
            // Número negativo (`-23.55`): o parser vê um `-` e um número, mas para o painel é um valor
            // simples (latitude e longitude do Map são quase sempre negativas no Brasil).
            if texto.strip_prefix('-').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit() || c == '.') && r.parse::<f64>().is_ok()) {
                return par("literal", texto);
            }
            // Cor do app (`Theme.textoPrincipal`): nome, como um papel do tema.
            let cor_do_app = texto
                .strip_prefix("Theme.")
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c == '_' || c.is_ascii_alphanumeric()));
            if cor_do_app {
                return par("papel", texto);
            }
            if let Some(dentro) = traduzido(texto) {
                par("traduzido", &dentro)
            } else if linha.opcoes.iter().any(|o| o == texto) {
                par("opcao", texto)
            } else {
                par("expressao", &texto.replace('\n', " "))
            }
        }
    }
}

/// `"Oi"` → `Oi` (desfaz o escape); outros literais passam como estão.
pub(super) fn sem_aspas(texto: &str) -> String {
    match texto.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(dentro) => dentro.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => texto.to_string(),
    }
}

/// O texto de `i18n.tr("…")` simples (sem argumentos extras).
pub(super) fn traduzido(texto: &str) -> Option<String> {
    let dentro = texto.strip_prefix("i18n.tr(")?.strip_suffix(')')?.trim();
    if dentro.len() >= 2 && dentro.starts_with('"') && dentro.ends_with('"')
        && !dentro[1..dentro.len() - 1].contains("\",")
    {
        Some(sem_aspas(dentro))
    } else {
        None
    }
}

/// `celular`/`tablet` quando o `visible` é a expressão do "Só em".
pub(super) fn so_em_de(texto: &str) -> &'static str {
    if texto.contains("< units.gu(80)") {
        "celular"
    } else if texto.contains(">= units.gu(80)") {
        "tablet"
    } else {
        ""
    }
}

/// Posição atual pelas âncoras (`h`, `v`): esquerda/centro/direita/
/// preencher e topo/meio/base; vazio sem âncora no eixo.
/// Filhos que agrupam propriedades do objeto: os blocos `anchors { … }`
/// e `font { … }` (o parser os lê como filhos de tipo minúsculo) e o
/// `StyleHints { … }` do Lomiri (dicas para o estilo do tema, como a cor
/// de fundo).
pub(super) const GRUPOS: &[&str] = &["anchors", "font", "StyleHints"];

/// O filho-grupo `tipo` do objeto (`anchors`, `StyleHints`).
pub(super) fn bloco_de(doc: &QmlDocument, obj: usize, tipo: &str) -> Option<usize> {
    doc.objeto(obj)
        .children
        .iter()
        .copied()
        .find(|c| doc.objeto(*c).type_name == tipo)
}

/// As propriedades do objeto, com as dos grupos como `grupo.x`
/// (`anchors { left }` vale `anchors.left`; `StyleHints {
/// backgroundColor }` vale `StyleHints.backgroundColor`).
pub(super) fn props_com_ancoras(
    doc: &QmlDocument,
    obj: usize,
) -> Vec<(String, &ustudio_core::qml_source::Property)> {
    let mut todas: Vec<_> = doc.objeto(obj).props.iter().map(|p| (p.name.clone(), p)).collect();
    for grupo in GRUPOS {
        if let Some(bloco) = bloco_de(doc, obj, grupo) {
            todas.extend(doc.objeto(bloco).props.iter().map(|p| (format!("{grupo}.{}", p.name), p)));
        }
    }
    todas
}

/// Onde gravar `nome`: dentro do grupo quando o objeto já o tem (fora
/// dele, a mesma âncora ficaria repetida). `None` para `StyleHints.x`
/// sem o filho: ele precisa ser criado (`StyleHints.x:` em linha não é QML).
pub(super) fn alvo_ancora(
    doc: &QmlDocument,
    obj: usize,
    nome: &str,
) -> Option<(ustudio_core::qml_source::ObjectRef, String)> {
    for grupo in GRUPOS {
        if let Some(resto) = nome.strip_prefix(grupo).and_then(|r| r.strip_prefix('.')) {
            return match bloco_de(doc, obj, grupo) {
                Some(bloco) => Some((doc.referencia(bloco), resto.to_string())),
                // Sem bloco, `anchors.x`/`font.x` em linha valem; só o
                // `StyleHints` precisa ser criado.
                None if *grupo != "StyleHints" => Some((doc.referencia(obj), nome.to_string())),
                None => None,
            };
        }
    }
    Some((doc.referencia(obj), nome.to_string()))
}

pub(super) fn posicao_atual(props: &[(String, &ustudio_core::qml_source::Property)]) -> (String, String) {
    let tem = |n: &str| props.iter().any(|(nome, _)| nome == n);
    if tem("anchors.centerIn") {
        return ("centro".to_string(), "meio".to_string());
    }
    if tem("anchors.fill") {
        return ("preencher".to_string(), "preencher".to_string());
    }
    let h = if tem("anchors.left") && tem("anchors.right") {
        "preencher"
    } else if tem("anchors.left") {
        "esquerda"
    } else if tem("anchors.horizontalCenter") {
        "centro"
    } else if tem("anchors.right") {
        "direita"
    } else {
        ""
    };
    let v = if tem("anchors.top") && tem("anchors.bottom") {
        "preencher"
    } else if tem("anchors.top") {
        "topo"
    } else if tem("anchors.verticalCenter") {
        "meio"
    } else if tem("anchors.bottom") {
        "base"
    } else {
        ""
    };
    (h.to_string(), v.to_string())
}

/// Eixos que a Posição no pai pode mudar (`h`, `v`): o contêiner que
/// posiciona os filhos (Column, Row, Grid, Flow) tira o eixo dele.
pub(super) fn eixos_validos(doc: &QmlDocument, obj: usize) -> Vec<String> {
    let pai = pai_de(doc, obj).map(|p| doc.objeto(p).type_name.as_str()).unwrap_or("");
    let mut eixos = Vec::new();
    // Coluna, Linha e Grade flexíveis posicionam os dois eixos.
    if !matches!(pai, "Row" | "Grid" | "Flow") && !LAYOUTS.contains(&pai) {
        eixos.push("h".to_string());
    }
    if !matches!(pai, "Column" | "Grid" | "Flow") && !LAYOUTS.contains(&pai) {
        eixos.push("v".to_string());
    }
    eixos
}

/// Pai do objeto (`None` na raiz).
pub(super) fn pai_de(doc: &QmlDocument, obj: usize) -> Option<usize> {
    doc.objects.iter().position(|o| o.children.contains(&obj))
}

/// Valida a amarração (M27.1): `fill`/`centerIn` querem `parent` nu;
/// lateral quer `<alvo>.<linha>` do próprio eixo, com `parent` ou id
/// existente no documento (nunca o próprio). Devolve o valor normalizado;
/// fora disso recusa em português, sem gravar nada.
pub(super) fn validar_amarracao(
    doc: &QmlDocument,
    obj: usize,
    nome: &str,
    texto: &str,
) -> Result<String, String> {
    let limpo = texto.trim();
    if nome == "anchors.fill" || nome == "anchors.centerIn" {
        return if limpo == "parent" {
            Ok(limpo.to_string())
        } else {
            Err(format!("{nome} aceita só parent: {texto}"))
        };
    }
    let (alvo, linha) = limpo
        .split_once('.')
        .ok_or_else(|| format!("{nome} quer alvo.linha (ex.: parent.left): {texto}"))?;
    let eixo_h = matches!(
        nome,
        "anchors.left" | "anchors.right" | "anchors.horizontalCenter"
    );
    let linha_ok = if eixo_h {
        matches!(linha, "left" | "right" | "horizontalCenter")
    } else {
        matches!(linha, "top" | "bottom" | "verticalCenter")
    };
    if !linha_ok {
        return Err(format!("{nome} fora do eixo ({linha}): {texto}"));
    }
    if alvo == "parent" {
        return Ok(format!("parent.{linha}"));
    }
    let proprio = doc.objeto(obj).id.as_deref().unwrap_or("");
    if !alvo.is_empty() && alvo == proprio {
        return Err(format!("âncora no próprio id ({alvo}): {texto}"));
    }
    let existe = doc.objects.iter().any(|o| o.id.as_deref() == Some(alvo));
    if !existe {
        return Err(format!("alvo da âncora não existe ({alvo}): {texto}"));
    }
    Ok(format!("{alvo}.{linha}"))
}

/// Edições da Posição no pai: `h` (esquerda, centro, direita, preencher,
/// nenhum) e `v` (topo, meio, base, preencher, nenhum); `""` mantém o eixo. Dentro
/// de Column o vertical não vale; em Row, o horizontal; em Grid/Flow,
/// nenhum (o contêiner posiciona).
pub(super) fn ops_posicionar(
    doc: &QmlDocument,
    obj: usize,
    h: &str,
    v: &str,
) -> Vec<ustudio_core::qml_source::EditOp> {
    use ustudio_core::qml_source::EditOp;
    let todas = props_com_ancoras(doc, obj);
    let eixos = eixos_validos(doc, obj);
    let h_vale = eixos.iter().any(|e| e == "h");
    let v_vale = eixos.iter().any(|e| e == "v");
    let (h_atual, v_atual) = posicao_atual(&todas);
    let escolha = |pedido: &str, vale: bool, atual: String| -> String {
        if pedido.is_empty() || !vale {
            atual
        } else if pedido == "nenhum" {
            String::new()
        } else {
            pedido.to_string()
        }
    };
    let h2 = escolha(h, h_vale, h_atual);
    let v2 = escolha(v, v_vale, v_atual);
    let mut quer: Vec<(&str, &str)> = Vec::new();
    if h2 == "centro" && v2 == "meio" {
        quer.push(("anchors.centerIn", "parent"));
    } else if h2 == "preencher" && v2 == "preencher" {
        quer.push(("anchors.fill", "parent"));
    } else {
        match h2.as_str() {
            "esquerda" => quer.push(("anchors.left", "parent.left")),
            "centro" => quer.push(("anchors.horizontalCenter", "parent.horizontalCenter")),
            "direita" => quer.push(("anchors.right", "parent.right")),
            "preencher" => {
                quer.push(("anchors.left", "parent.left"));
                quer.push(("anchors.right", "parent.right"));
            }
            _ => {}
        }
        match v2.as_str() {
            "preencher" => {
                quer.push(("anchors.top", "parent.top"));
                quer.push(("anchors.bottom", "parent.bottom"));
            }
            "topo" => quer.push(("anchors.top", "parent.top")),
            "meio" => quer.push(("anchors.verticalCenter", "parent.verticalCenter")),
            "base" => quer.push(("anchors.bottom", "parent.bottom")),
            _ => {}
        }
    }
    let mut ops = Vec::new();
    for (nome, prop) in &todas {
        if ANCORAS.contains(&nome.as_str())
            && !quer.iter().any(|(n, v)| n == nome && *v == prop.text.trim())
        {
            if let Some((obj, name)) = alvo_ancora(doc, obj, nome) {
                ops.push(EditOp::RemoveProperty { obj, name });
            }
        }
    }
    for (nome, valor) in quer {
        let ja = todas.iter().any(|(n, p)| n == nome && p.text.trim() == valor);
        if !ja {
            if let Some((obj, name)) = alvo_ancora(doc, obj, nome) {
                ops.push(EditOp::SetProperty {
                    obj,
                    name,
                    value: valor.to_string(),
                });
            }
        }
    }
    ops
}

/// Edições do "Só em": `celular` (largura da raiz < 80 gu), `tablet`
/// (≥ 80 gu) ou `todos` (apaga o `visible` do "Só em"). Pede id na raiz.
pub(super) fn ops_so_em(
    doc: &QmlDocument,
    obj: usize,
    qual: &str,
) -> Result<Vec<ustudio_core::qml_source::EditOp>, String> {
    use ustudio_core::qml_source::EditOp;
    let referencia = doc.referencia(obj);
    let atual = doc
        .objeto(obj)
        .props
        .iter()
        .find(|p| p.name == "visible")
        .map(|p| p.text.clone());
    if qual == "todos" {
        return Ok(match atual {
            Some(t) if !so_em_de(&t).is_empty() => vec![EditOp::RemoveProperty {
                obj: referencia,
                name: "visible".to_string(),
            }],
            _ => Vec::new(),
        });
    }
    let raiz = doc
        .objects
        .first()
        .and_then(|o| o.id.clone())
        .ok_or("dê um id à raiz da página para usar \"Só em\"")?;
    let comparar = match qual {
        "celular" => "<",
        "tablet" => ">=",
        outro => return Err(format!("só em: {outro}?")),
    };
    Ok(vec![EditOp::SetProperty {
        obj: referencia,
        name: "visible".to_string(),
        value: format!("{raiz}.width {comparar} units.gu(80)"),
    }])
}

/// Aplica várias edições como um passo só do desfazer (mescla pela chave).
pub(super) fn aplicar_varias(
    estado: &mut EstadoCanvas,
    chave: &str,
    rotulo_mescla: &str,
    montar: impl FnOnce(&QmlDocument, usize) -> Result<Vec<ustudio_core::qml_source::EditOp>, String>,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let ops = montar(&doc, obj)?;
    let mescla = format!("{chave}|{rotulo_mescla}");
    for op in &ops {
        aplicar_e_gravar_mesclando(estado, &alvo, op, &mescla)?;
    }
    let rotulo = estado.mapa.get(chave).cloned().ok_or("objeto sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Posição no pai (T3.4): troca as âncoras num passo só do desfazer.
pub fn posicionar(chave: &str, h: &str, v: &str) -> Result<(String, String), String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    aplicar_varias(&mut estado, chave, "posicao", |doc, obj| {
        Ok(ops_posicionar(doc, obj, h, v))
    })
}

/// Só em celular / tablet / todos (T3.4).
pub fn so_em(chave: &str, qual: &str) -> Result<(String, String), String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    aplicar_varias(&mut estado, chave, "so_em", |doc, obj| ops_so_em(doc, obj, qual))
}

/// Propriedade para o painel
/// (`nome|rotulo|tipo|secao|controle|opcoes|padrao`, opções com `,`).
pub struct PropriedadePainel {
    /// Nome QML (`text`).
    pub nome: String,
    /// Rótulo em português.
    pub rotulo: String,
    /// Tipo do valor (`texto`, `cor`, `numero`, `bool`, `nome`, `medida`).
    pub tipo: String,
    /// Seção do painel (`Texto`, `Entrada`, `Avançado`, …).
    pub secao: String,
    /// Controle do painel (`campo`, `cor`, `interruptor`, `lista`, …).
    pub controle: String,
    /// Opções do controle, como se escrevem em QML.
    pub opcoes: Vec<String>,
    /// Padrão do catálogo (`""` quando não há).
    pub padrao: String,
    /// Como a linha está escrita no arquivo: `""` (não está), `literal`,
    /// `gu`, `papel`, `opcao` (valor da lista), `traduzido` (`i18n.tr`) ou
    /// `expressao` (só leitura no painel) ou `objeto` (`model: ListModel { … }`: o tipo vem em
    /// `opcoes[0]`, só leitura até o usuário pedir "Trocar por valor").
    pub forma: String,
    /// O valor como o painel mostra (`Oi` de `i18n.tr("Oi")`, `2` de
    /// `units.gu(2)`); `""` quando a linha não está no arquivo.
    pub atual: String,
}

/// Formata o valor cru do painel para o QML exato (T32).
pub(super) fn formatar_valor(categoria: &str, texto: &str) -> Result<String, String> {
    match categoria {
        // Já vem citado (opção da lista como `"right"`): passa como está.
        "texto" if texto.len() >= 2
            && texto.starts_with('"')
            && texto.ends_with('"')
            && !texto[1..texto.len() - 1].replace("\\\"", "").contains('"')
            // `"abc\"` não fecha: a barra final escapa a aspa de fechamento.
            && texto[1..texto.len() - 1].chars().rev().take_while(|&c| c == '\\').count() % 2 == 0 =>
        {
            Ok(texto.to_string())
        }
        "texto" => {
            let escapado = texto
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r");
            Ok(format!("\"{escapado}\""))
        }
        "bool" => match texto {
            "true" | "false" => Ok(texto.to_string()),
            _ => Err(format!("bool aceita só true/false: {texto}")),
        },
        "numero" => texto
            .parse::<f64>()
            .map(|_| texto.to_string())
            .map_err(|_| format!("numero inválido: {texto}")),
        // Medida: número puro (vírgula ou ponto) vira grid unit; `units.…`
        // passa como está.
        "medida" => {
            let limpo = texto.trim();
            if limpo.starts_with("units.") {
                return Ok(limpo.to_string());
            }
            // Com a unidade px (Configurações), o painel manda `16px`: em
            // QML, px é o número puro.
            if let Some(px) = limpo.strip_suffix("px") {
                let numero = px.trim().replace(',', ".");
                return numero
                    .parse::<f64>()
                    .map(|_| numero.clone())
                    .map_err(|_| format!("medida inválida: {texto} (ex.: 16px)"));
            }
            let numero = limpo.replace(',', ".");
            numero
                .parse::<f64>()
                .map(|_| format!("units.gu({numero})"))
                .map_err(|_| format!("medida inválida: {texto} (ex.: 2 ou units.dp(1))"))
        }
        // `cor`, `nome` (valor da API, como `Label.Large`) e o resto passam
        // crus (o painel manda `theme.…` ou `"#hex"`);
        // desconhecido o motor grava e avisa.
        _ => Ok(texto.to_string()),
    }
}

/// Quebra o payload multilinha do painel em registros (M22.1): o
/// protocolo novo separa por U+001E (separador de registro, sem quebra
/// bruta no fio); `\n` e `\r\n` legados valem como fallback.
pub(super) fn quebrar_registros(texto: &str) -> Vec<&str> {
    texto
        .split(['\u{1e}', '\n'])
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .collect()
}

/// Interpreta o esquema de lista (M21.2) `chave:tipo[, chave:tipo]`:
/// só o vocabulário do catálogo (`texto`, `numero`, `bool`); chave é
/// identificador QML válido, único e diferente de `id` (vira papel do
/// `ListElement`, sem colidir com a identidade do objeto). Campos
/// chegam separados por U+001E (protocolo M22.1) ou pelos legados
/// `,`, `\n`, `\r\n`.
pub(super) fn parse_esquema(texto: &str) -> Result<Vec<(String, String)>, String> {
    let invalido = || format!("esquema inválido (chave:tipo, tipos texto|numero|bool): {texto}");
    let partes: Vec<&str> = texto.split([',', '\u{1e}', '\n']).map(str::trim).collect();
    if partes.iter().any(|p| p.is_empty()) {
        return Err(invalido());
    }
    let mut campos = Vec::with_capacity(partes.len());
    for parte in partes {
        let (nome, tipo) = parte.split_once(':').ok_or_else(invalido)?;
        let (nome, tipo) = (nome.trim(), tipo.trim());
        // Papel vira propriedade QML: ASCII como o `id` (`normalizar_pagina`).
        let nome_ok = !nome.is_empty()
            && nome != "id"
            && nome.chars().next().is_some_and(|c| {
                c.is_ascii_alphabetic() || c == '_'
            })
            && nome
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !nome_ok || !matches!(tipo, "texto" | "numero" | "bool") {
            return Err(invalido());
        }
        if campos.iter().any(|(n, _): &(String, String)| n == nome) {
            return Err(invalido());
        }
        campos.push((nome.to_string(), tipo.to_string()));
    }
    if campos.is_empty() {
        return Err(invalido());
    }
    Ok(campos)
}

/// Restrição semântica de entrada (M29.1): só `TextField`/`TextArea`.
pub(super) fn eh_restricao_entrada(tipo_objeto: &str, nome: &str, categoria: &str) -> bool {
    matches!(tipo_objeto, "TextField" | "TextArea")
        && (categoria == "nome" || nome == "inputMask" || nome == "maximumLength")
}

/// Valida restrição de entrada (M29.1) e devolve o valor canônico QML:
/// máscara ASCII imprimível sem aspas (1–64), lista contra `opcoes` do
/// catálogo (`inputMethodHints` aceita `|`), inteiro não-negativo para
/// tamanho. Erro em português antes de tocar no disco.
pub fn validar_restricao_entrada(
    nome: &str,
    texto: &str,
    opcoes: &[String],
    categoria: &str,
) -> Result<String, String> {
    if categoria == "nome" {
        let partes: Vec<String> = texto
            .split('|')
            .map(|p| p.trim().to_string())
            .collect();
        if partes.iter().any(String::is_empty) {
            return Err(format!("{nome} vazio: escolha um valor da lista"));
        }
        for parte in &partes {
            if !opcoes.iter().any(|o| o == parte) {
                return Err(format!(
                    "{nome} inválido (opções: {}): {parte}",
                    opcoes.join("|")
                ));
            }
        }
        return Ok(partes.join(" | "));
    }
    if nome == "inputMask" {
        let mascara = texto.trim();
        if mascara.is_empty() || mascara.len() > 64 {
            return Err(format!("máscara inválida (1–64 caracteres): {texto}"));
        }
        if !mascara.bytes().all(|b| (0x20..0x7F).contains(&b)) || mascara.contains(['"', '\\']) {
            return Err(format!("máscara usa só ASCII imprimível sem aspas: {texto}"));
        }
        let escapada = mascara.replace('\\', "\\\\").replace('"', "\\\"");
        return Ok(format!("\"{escapada}\""));
    }
    if nome == "maximumLength" {
        return texto
            .trim()
            .parse::<u32>()
            .map(|n| n.to_string())
            .map_err(|_| format!("tamanho máximo usa inteiro 0 ou mais: {texto}"));
    }
    Err(format!("restrição sem validador: {nome}"))
}

/// Validador de campo (M29.2): `validator` de `TextField`/`TextArea`.
pub(super) fn eh_validador(tipo_objeto: &str, nome: &str) -> bool {
    tipo_objeto == "TextField" && nome == "validator"
}

/// Fim do literal `/padrão/…`: índice da barra de fechamento (fora de
/// classe e sem escape). `None` quando o literal não fecha.
pub(super) fn fim_literal(corpo: &str) -> Option<usize> {
    let b = corpo.as_bytes();
    let mut i = 0;
    let mut classe = false;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'[' if !classe => {
                classe = true;
                i += 1;
            }
            b']' if classe => {
                classe = false;
                i += 1;
            }
            b'/' if !classe => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// Flags do literal: só `dgimsuvy`, sem repetição, em português.
pub(super) fn validar_flags(flags: &str, texto: &str) -> Result<(), String> {
    for f in flags.chars() {
        if !"dgimsuvy".contains(f) {
            return Err(format!("flag inválida (dgimsuvy): {texto}"));
        }
    }
    let mut vistos = String::new();
    for f in flags.chars() {
        if vistos.contains(f) {
            return Err(format!("flag repetida: {texto}"));
        }
        vistos.push(f);
    }
    Ok(())
}

/// Corpo do padrão (M29.2): delimitadores balanceados, escapes fechados,
/// classes fechadas, quantificadores com forma e barra só com escape.
/// Erro em português antes de tocar no disco.
pub(super) fn validar_corpo(padrao: &str, texto: &str) -> Result<(), String> {
    if padrao.is_empty() {
        return Err(format!("padrão vazio em: {texto}"));
    }
    let b = padrao.as_bytes();
    let mut i = 0;
    let mut profundos = 0usize;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                if i + 1 >= b.len() {
                    return Err(format!("escape no fim da expressão: {texto}"));
                }
                i += 2;
            }
            b'[' => {
                i += 1;
                if i < b.len() && b[i] == b'^' {
                    i += 1;
                }
                if i < b.len() && b[i] == b']' {
                    i += 1;
                }
                let mut fechou = false;
                while i < b.len() {
                    if b[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if b[i] == b']' {
                        fechou = true;
                        i += 1;
                        break;
                    }
                    if b[i] == b'\n' || b[i] == b'\r' {
                        break;
                    }
                    i += 1;
                }
                if !fechou {
                    return Err(format!("classe desbalanceada: {texto}"));
                }
            }
            b'(' => {
                profundos += 1;
                i += 1;
            }
            b')' => {
                if profundos == 0 {
                    return Err(format!("expressão desbalanceada: {texto}"));
                }
                profundos -= 1;
                i += 1;
            }
            b'/' => return Err(format!("barra sem escape (use \\/): {texto}")),
            b'{' => {
                let mut j = i + 1;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
                if j == i + 1 {
                    i += 1;
                    continue;
                }
                let mut k = j;
                if k < b.len() && b[k] == b',' {
                    k += 1;
                    while k < b.len() && b[k].is_ascii_digit() {
                        k += 1;
                    }
                }
                if k < b.len() && b[k] == b'}' {
                    i = k + 1;
                } else {
                    return Err(format!("quantificador inválido: {texto}"));
                }
            }
            _ => i += 1,
        }
    }
    if profundos > 0 {
        return Err(format!("expressão desbalanceada: {texto}"));
    }
    Ok(())
}

/// Interpreta a expressão do painel (M29.2): literal `/padrão/flags` ou
/// padrão nu; valida a estrutura e devolve a notação canônica do QML
/// (`/padrão/flags`). Erro em português antes de tocar no disco.
pub fn parse_regex(texto: &str) -> Result<String, String> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Err("expressão vazia: informe o padrão".to_string());
    }
    if texto.len() > 512 {
        return Err("expressão longa demais (512 caracteres)".to_string());
    }
    if texto.bytes().any(|b| b < 0x20) {
        return Err(format!("expressão com controle ou quebra de linha: {texto}"));
    }
    let (padrao, flags) = if let Some(corpo) = texto.strip_prefix('/') {
        let fim =
            fim_literal(corpo).ok_or_else(|| format!("literal incompleto: {texto}"))?;
        let (padrao, resto) = corpo.split_at(fim);
        let flags = resto[1..].trim();
        validar_flags(flags, texto)?;
        (padrao, flags.to_string())
    } else {
        (texto, String::new())
    };
    validar_corpo(padrao, texto)?;
    Ok(format!("/{padrao}/{flags}"))
}

/// Serializa o validador no formato do fonte (M29.2): binding-objeto de
/// uma linha, como o `ListModel` do M21.2.
pub(super) fn serializar_validador(canonico: &str) -> String {
    format!("RegExpValidator {{ regExp: {canonico} }}")
}

/// Lê o literal de volta do binding (`validator: RegExpValidator {
/// regExp: /…/ }`) para o painel mostrar o padrão; `None` quando foge.
pub(super) fn regex_de(trecho: &str) -> Option<String> {
    let resto = trecho.split_once("regExp:")?.1.trim_start();
    let corpo = resto.strip_prefix('/')?;
    let fim = fim_literal(corpo)?;
    let flags = corpo[fim + 1..]
        .trim_start()
        .split([' ', '}', ';'])
        .next()
        .unwrap_or_default();
    parse_regex(&format!("/{}/{flags}", &corpo[..fim])).ok()
}

/// Placeholder genérico do papel (M21.2): texto espelha o M18
/// (`"Exemplo i"`), número e bool variam por linha com o tipo certo.
pub(super) fn placeholder(tipo: &str, i: usize) -> String {
    match tipo {
        "numero" => i.to_string(),
        "bool" => (i % 2 == 1).to_string(),
        _ => format!("\"Exemplo {i}\""),
    }
}

/// Serializa o `ListModel` do esquema (M21.2): 3 `ListElement` com
/// placeholders genéricos por tipo, no mesmo desenho do mock M18
/// (sem vírgulas, recuo do objeto).
pub(super) fn serializar_modelo(campos: &[(String, String)], recuo: &str, passo: &str) -> String {
    let recuo_elem = format!("{recuo}{passo}{passo}");
    let recuo_papel = format!("{recuo_elem}{passo}");
    let mut elementos = Vec::with_capacity(3);
    for i in 1..=3 {
        let mut linhas = Vec::with_capacity(campos.len());
        for (nome, tipo) in campos {
            linhas.push(format!("{recuo_papel}{nome}: {}", placeholder(tipo, i)));
        }
        elementos.push(format!(
            "{recuo_elem}ListElement {{\n{}\n{recuo_elem}}}",
            linhas.join("\n")
        ));
    }
    format!(
        "ListModel {{\n{}\n{recuo}{passo}}}",
        elementos.join("\n")
    )
}

/// Serializa a lista de ações do cabeçalho (M20.2) no formato do fonte:
/// uma ação por registro `icone|texto|destino`, onde o destino é a página
/// (`pageStack.push`, mesmo protocolo de [`codigo_navegar`]) ou `voltar`
/// (`pageStack.pop`); vazio vira `[]`. Registros chegam separados por
/// U+001E (protocolo M22.1) ou pelos legados `\n`, `\r\n`. Sem inventar
/// API fora de `doc/propriedades.md`: `Action { iconName; text; onTriggered }`.
pub(super) fn serializar_acoes(texto: &str, recuo_lista: &str, passo: &str) -> Result<String, String> {
    let linhas: Vec<&str> = quebrar_registros(texto);
    if linhas.is_empty() {
        return Ok("[]".to_string());
    }
    let mut acoes = Vec::with_capacity(linhas.len());
    for linha in linhas {
        let partes: Vec<&str> = linha.split('|').map(str::trim).collect();
        // Com `if`: icone|texto|destino|condicao|destino do senão (o do senão pode ficar vazio).
        let invalida = match partes.len() {
            3 => partes.iter().any(|p| p.is_empty()),
            5 => partes[..4].iter().any(|p| p.is_empty()) || ustudio_core::qml_source::Condicao::de_texto(partes[3]).is_none(),
            _ => true,
        };
        if invalida {
            return Err(format!("ação inválida (icone|texto|destino): {linha}"));
        }
        let icone = partes[0].replace('\\', "\\\\").replace('"', "\\\"");
        let titulo = partes[1].replace('\\', "\\\\").replace('"', "\\\"");
        let mut rota = codigo_navegar(partes[2])?;
        if partes.len() == 5 {
            let cond = ustudio_core::qml_source::Condicao::de_texto(partes[3]).map(|c| c.texto()).unwrap_or_default();
            // A troca (duas instruções) leva chaves no ramo, senão o `else` não compila.
            let ramo = |c: String| if c.contains("; ") { format!("{{ {c} }}") } else { c };
            rota = format!("if ({cond}) {}", ramo(rota));
            if !partes[4].is_empty() {
                rota = format!("{rota}\n{recuo_lista}{passo}{passo}else {}", ramo(codigo_navegar(partes[4])?));
            }
        }
        acoes.push(format!(
            "Action {{ iconName: \"{icone}\"; text: i18n.tr(\"{titulo}\"); onTriggered: {{ {rota} }} }}"
        ));
    }
    if acoes.len() == 1 {
        return Ok(format!("[{}]", acoes[0]));
    }
    let dentro = acoes.join(&format!(",\n{recuo_lista}{passo}"));
    Ok(format!("[\n{recuo_lista}{passo}{dentro}\n{recuo_lista}]"))
}
