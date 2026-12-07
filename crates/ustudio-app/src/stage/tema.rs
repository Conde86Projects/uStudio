//! Tema do projeto (cores, paletas, tema base) e versão do UT.
//!
//! Código movido do `stage.rs` sem mudar o comportamento: os itens
//! `pub` seguem acessíveis como `crate::stage::nome` (reexportados).

use super::*;

/// Cor do projeto: propriedade do `Theme.qml` (T39).
#[derive(Debug, Clone, PartialEq)]
pub struct CorTema {
    /// Nome (`primaria`, como escrito).
    pub nome: String,
    /// Valor cru (`"#E95420"` com aspas, ou referência como `warn`).
    pub valor: String,
}

/// Caminho do `Theme.qml` (ausente = sem cores próprias).
pub(super) fn caminho_tema(estado: &EstadoCanvas) -> PathBuf {
    estado.origem.join("Theme.qml")
}

/// Caminho do arquivo de entrada (o `theme.name` mora lá, não na página): o `.qml`
/// do `.desktop` ou o que abre o `MainView` (`lomiri-clock-app.qml`…), senão `Main.qml`.
pub(super) fn caminho_main(estado: &EstadoCanvas) -> PathBuf {
    crate::projeto::raiz_de(&estado.origem)
        .and_then(|raiz| crate::projeto::entrada_qml(&raiz))
        .unwrap_or_else(|| estado.origem.join("Main.qml"))
}

/// O `MainView` do arquivo de entrada: a raiz, ou o que mora dentro de um `Window`.
fn objeto_main(doc: &QmlDocument) -> Option<usize> {
    doc.objects.iter().position(|o| o.type_name == "MainView")
}

/// Alvo sintético para arquivos fora da página (Tema, Main).
pub(super) fn alvo_arquivo(caminho: &Path, doc: &QmlDocument) -> Alvo {
    let raiz = doc.objeto(doc.root);
    Alvo {
        caminho: caminho.to_path_buf(),
        indice: doc.root,
        tipo: raiz.type_name.clone(),
        id: raiz.id.clone(),
    }
}

/// Cores do projeto no estado local (T39). Sem arquivo, vazio.
pub fn tema_cores_em(estado: &EstadoCanvas) -> Result<Vec<CorTema>, String> {
    let caminho = caminho_tema(estado);
    let Ok(texto) = std::fs::read_to_string(&caminho) else {
        return Ok(Vec::new());
    };
    let doc = parse(&caminho, &texto).map_err(|e| format!("tema: {e}"))?;
    Ok(doc
        .objeto(doc.root)
        .props
        .iter()
        // `escuro` diz o tema (o Main.qml liga), não é cor.
        .filter(|p| p.name != "escuro")
        .map(|p| CorTema {
            nome: p.name.clone(),
            valor: p.text.clone(),
        })
        .collect())
}

/// Nome de cor válido: minúscula ou `_` abrindo, resto alfanumérico.
pub(super) fn validar_cor(nome: &str) -> Result<(), String> {
    let mut letras = nome.chars();
    let abre = matches!(letras.next(), Some(c) if c == '_' || c.is_ascii_lowercase());
    let resto = letras.all(|c| c == '_' || c.is_ascii_alphanumeric());
    if !abre || !resto || nome == "id" {
        return Err(format!("nome de cor inválido: {nome}"));
    }
    Ok(())
}

/// Valor de cor: `#RRGGBB` ou `#RRGGBBAA`.
pub(super) fn validar_hex(valor: &str) -> Result<(), String> {
    let corpo = valor.strip_prefix('#').unwrap_or("");
    if (corpo.len() == 6 || corpo.len() == 8) && corpo.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(format!("cor usa #RRGGBB: {valor}"))
    }
}

/// Cria a cor no `Theme.qml` (cria o arquivo quando falta, T39).
#[cfg(test)]
pub(crate) fn tema_criar_em(estado: &mut EstadoCanvas, nome: &str, valor: &str) -> Result<String, String> {
    validar_cor(nome)?;
    validar_hex(valor)?;
    if tema_cores_em(estado)?.iter().any(|c| c.nome == nome) {
        return Err(format!("cor já existe: {nome}"));
    }
    // Pelo mesmo caminho do painel de Tema: o Theme.qml sai singleton (sem
    // isso, `Theme.x` na página é `undefined`).
    tema_definir_em(estado, &[(nome.to_string(), valor.to_string(), valor.to_string())])?;
    Ok(nome.to_string())
}

/// Troca textual `Theme.antigo` → `Theme.novo` com fronteira (pura, T39).
pub(super) fn trocar_tema(texto: &str, agulha: &str, troca: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(pos) = resto.find(agulha) {
        let antes_ok = resto[..pos].chars().next_back().is_none_or(nao_ident);
        let depois = &resto[pos + agulha.len()..];
        let depois_ok = depois.chars().next().is_none_or(nao_ident);
        if antes_ok && depois_ok {
            saida.push_str(&resto[..pos]);
            saida.push_str(troca);
            resto = depois;
        } else {
            // Sem fronteira (`MyTheme.x`): anda um byte e tenta de novo.
            saida.push_str(&resto[..pos + 1]);
            resto = &resto[pos + 1..];
        }
    }
    saida.push_str(resto);
    saida
}

/// Fora de identificador (ou ponto: `Theme.x.y` não é uso simples).
pub(super) fn nao_ident(c: char) -> bool {
    !c.is_ascii_alphanumeric() && c != '_' && c != '.'
}

/// Renomeia a cor e atualiza os usos `Theme.antigo` (T39). Duas fases:
/// calcula e valida tudo antes de gravar o primeiro arquivo.
pub fn tema_renomear_em(
    estado: &mut EstadoCanvas,
    antigo: &str,
    novo: &str,
) -> Result<String, String> {
    use ustudio_core::qml_source::EditOp;
    let caminho = caminho_tema(estado);
    let texto = std::fs::read_to_string(&caminho)
        .map_err(|_| "sem Theme.qml: crie uma cor primeiro".to_string())?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("tema: {e}"))?;
    if !doc.objeto(doc.root).props.iter().any(|p| p.name == antigo) {
        return Err(format!("cor ausente: {antigo}"));
    }
    validar_cor(novo)?;
    if doc.objeto(doc.root).props.iter().any(|p| p.name == novo) {
        return Err(format!("cor já existe: {novo}"));
    }
    let alvo = alvo_arquivo(&caminho, &doc);
    let op = EditOp::RenameProperty {
        obj: doc.referencia(doc.root),
        old: antigo.to_string(),
        new: novo.to_string(),
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    let agulha = format!("Theme.{antigo}");
    let troca = format!("Theme.{novo}");
    let mut arquivos = coletar_qml(&estado.origem)?;
    arquivos.sort();
    let mut planos: Vec<(PathBuf, String)> = Vec::new();
    for caminho in &arquivos {
        let texto = std::fs::read_to_string(caminho).map_err(|e| format!("ler: {e}"))?;
        let novo_texto = trocar_tema(&texto, &agulha, &troca);
        if novo_texto == texto {
            continue;
        }
        parse(caminho, &novo_texto).map_err(|e| format!("uso quebrou: {e}"))?;
        planos.push((caminho.clone(), novo_texto));
    }
    for (caminho, novo_texto) in &planos {
        registrar(estado, caminho, novo_texto)?;
    }
    Ok(novo.to_string())
}

/// Valor de uma cor do app no claro e no escuro: `escuro ? "#E" : "#C"`
/// ou um valor só (`"#X"`, igual nos dois). Referência fica crua.
pub(super) fn cor_dupla(texto: &str) -> (String, String) {
    let t = texto.trim();
    if let Some(resto) = t.strip_prefix("escuro") {
        if let Some((e, c)) = resto.trim_start().strip_prefix('?').and_then(|r| r.split_once(':')) {
            return (sem_aspas(c.trim()), sem_aspas(e.trim()));
        }
    }
    (sem_aspas(t), sem_aspas(t))
}

/// Cores do app: `(nome, claro, escuro)` na ordem do `Theme.qml` (sem o
/// `escuro`, que diz o tema). Sem arquivo, vazio.
pub fn tema_cores_app_em(estado: &EstadoCanvas) -> Result<Vec<(String, String, String)>, String> {
    Ok(tema_cores_em(estado)?
        .into_iter()
        .map(|c| {
            let (claro, escuro) = cor_dupla(&c.valor);
            (c.nome, claro, escuro)
        })
        .collect())
}

/// Deixa o `Theme.qml` pronto para as páginas: singleton (`pragma` +
/// `qmldir`) com `property bool escuro`, e o `Main.qml` ligando o `escuro`
/// ao tema do app. Sem isso, `Theme.x` na página dá `undefined`.
pub(super) fn garantir_tema_singleton(estado: &mut EstadoCanvas) -> Result<(), String> {
    use ustudio_core::qml_source::EditOp;
    let caminho = caminho_tema(estado);
    if !caminho.is_file() {
        let esqueleto = "pragma Singleton\nimport QtQuick 2.12\n\nQtObject {\n    property bool escuro: false\n}\n";
        parse(&caminho, esqueleto).map_err(|e| format!("molde: {e}"))?;
        crate::sessao::gravar_atomico(&caminho, esqueleto).map_err(|e| format!("gravar: {e}"))?;
    } else {
        let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
        let mut novo = if texto.contains("pragma Singleton") {
            texto.clone()
        } else {
            format!("pragma Singleton\n{texto}")
        };
        let doc = parse(&caminho, &novo).map_err(|e| format!("tema: {e}"))?;
        if !doc.objeto(doc.root).props.iter().any(|p| p.name == "escuro") {
            let op = EditOp::SetProperty {
                obj: doc.referencia(doc.root),
                name: "property bool escuro".to_string(),
                value: "false".to_string(),
            };
            novo = ustudio_core::qml_source::apply(&doc, &op)
                .and_then(|p| p.aplicar(&novo))
                .map_err(|e| format!("tema: {e}"))?;
        }
        registrar(estado, &caminho, &novo)?;
    }
    registrar_singleton(estado, "Theme")?;
    let main = caminho_main(estado);
    if let Ok(texto) = std::fs::read_to_string(&main) {
        if !texto.contains("target: Theme") {
            let doc = parse(&main, &texto).map_err(|e| format!("Main: {e}"))?;
            let op = EditOp::InsertObject {
                parent: doc.referencia(doc.root),
                index: 0,
                snippet: "// O Theme.qml escolhe as cores do claro ou do escuro.\nBinding {\n    target: Theme\n    property: \"escuro\"\n    value: theme.name.indexOf(\"SuruDark\") >= 0\n}".to_string(),
            };
            let novo = ustudio_core::qml_source::apply(&doc, &op)
                .and_then(|p| p.aplicar(&texto))
                .map_err(|e| format!("Main: {e}"))?;
            registrar(estado, &main, &novo)?;
        }
    }
    Ok(())
}

/// Acrescenta `singleton <nome> 1.0 <nome>.qml` no fim do `qmldir` (cria o arquivo; nunca
/// reescreve o que já está lá; já registrado não repete).
pub(super) fn registrar_singleton(estado: &EstadoCanvas, nome: &str) -> Result<(), String> {
    let qmldir = estado.origem.join("qmldir");
    let atual = std::fs::read_to_string(&qmldir).unwrap_or_default();
    if atual.lines().any(|l| l.split_whitespace().take(2).eq(["singleton", nome])) {
        return Ok(());
    }
    let mut texto = atual;
    if !texto.is_empty() && !texto.ends_with('\n') {
        texto.push('\n');
    }
    texto.push_str(&format!("singleton {nome} 1.0 {nome}.qml\n"));
    crate::sessao::gravar_atomico(&qmldir, &texto).map_err(|e| format!("gravar qmldir: {e}"))
}

/// Grava cores do app `(nome, claro, escuro)` num passo só do desfazer:
/// cria ou troca cada uma; iguais viram um valor só.
pub fn tema_definir_em(
    estado: &mut EstadoCanvas,
    itens: &[(String, String, String)],
) -> Result<(), String> {
    use ustudio_core::qml_source::EditOp;
    for (nome, claro, escuro) in itens {
        validar_cor(nome)?;
        if nome == "escuro" {
            return Err("nome reservado: escuro".to_string());
        }
        validar_hex(claro)?;
        validar_hex(escuro)?;
    }
    garantir_tema_singleton(estado)?;
    let caminho = caminho_tema(estado);
    let mut texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
    for (nome, claro, escuro) in itens {
        let doc = parse(&caminho, &texto).map_err(|e| format!("tema: {e}"))?;
        let existe = doc.objeto(doc.root).props.iter().any(|p| p.name == *nome);
        let valor = if claro.eq_ignore_ascii_case(escuro) {
            format!("\"{claro}\"")
        } else {
            format!("escuro ? \"{escuro}\" : \"{claro}\"")
        };
        let op = EditOp::SetProperty {
            obj: doc.referencia(doc.root),
            name: if existe { nome.clone() } else { format!("property color {nome}") },
            value: valor,
        };
        texto = ustudio_core::qml_source::apply(&doc, &op)
            .and_then(|p| p.aplicar(&texto))
            .map_err(|e| format!("tema: {e}"))?;
    }
    registrar(estado, &caminho, &texto)
}

/// Grava pelo `PRONTO`: registros `nome|claro|escuro` separados por
/// U+001E (`"ok"` ou `"erro: …"`).
pub fn tema_definir(registros: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    let mut itens = Vec::new();
    for registro in quebrar_registros(registros) {
        let p: Vec<&str> = registro.split('|').map(str::trim).collect();
        if p.len() != 3 {
            return format!("erro: cor inválida (nome|claro|escuro): {registro}");
        }
        itens.push((p[0].to_string(), p[1].to_string(), p[2].to_string()));
    }
    match tema_definir_em(&mut guarda, &itens) {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("erro: {e}"),
    }
}

/// Paletas prontas do painel de Tema ("Começar de…"): a marca muda; texto,
/// fundos e status são os mesmos (legíveis no claro e no escuro).
/// Uma cor pronta: `(nome, claro, escuro)`.
pub(super) type CorPronta = (&'static str, &'static str, &'static str);
pub(super) const PRONTAS: &[(&str, &[CorPronta])] = &[
    ("Ubuntu (laranja)", &[("primaria", "#E95420", "#E95420"), ("secundaria", "#77216F", "#9B4194"), ("destaque", "#19B6EE", "#19B6EE")]),
    ("Oceano (azul)", &[("primaria", "#335280", "#19B6EE"), ("secundaria", "#0E8420", "#3EB34F"), ("destaque", "#F99B11", "#F99B11")]),
    ("Floresta (verde)", &[("primaria", "#0E8420", "#3EB34F"), ("secundaria", "#5E2750", "#9B4194"), ("destaque", "#E95420", "#E95420")]),
];
pub(super) const BASE_PRONTA: &[CorPronta] = &[
    ("textoPrincipal", "#111111", "#FFFFFF"),
    ("textoSecundario", "#5D5D5D", "#CDCDCD"),
    ("fundoPrincipal", "#FFFFFF", "#111111"),
    ("fundoSecundario", "#F7F7F7", "#3B3B3B"),
    ("campo", "#FFFFFF", "#1E1E1E"),
    ("sucesso", "#0E8420", "#3EB34F"),
    ("erro", "#C7162B", "#ED3146"),
    ("aviso", "#F99B11", "#F99B11"),
];

/// Nomes das paletas prontas com a cor primária (`"nome|#hex"`).
pub fn tema_prontas() -> String {
    PRONTAS
        .iter()
        .map(|(nome, cores)| format!("{nome}|{}", cores[0].1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Grava a paleta pronta inteira num passo só do desfazer.
pub fn tema_aplicar_pronta_em(estado: &mut EstadoCanvas, nome: &str) -> Result<(), String> {
    let (_, marca) = PRONTAS
        .iter()
        .find(|(n, _)| *n == nome)
        .ok_or_else(|| format!("paleta pronta desconhecida: {nome}"))?;
    let itens: Vec<(String, String, String)> = marca
        .iter()
        .chain(BASE_PRONTA)
        .map(|(n, c, e)| (n.to_string(), c.to_string(), e.to_string()))
        .collect();
    tema_definir_em(estado, &itens)
}

/// Aplica pelo `PRONTO` (`"ok"` ou `"erro: …"`).
pub fn tema_aplicar_pronta(nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match tema_aplicar_pronta_em(&mut guarda, nome) {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("erro: {e}"),
    }
}

/// Cores do app pelo `PRONTO` (`"nome|claro|escuro"`, uma por linha).
pub fn tema_cores_app() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match tema_cores_app_em(&guarda) {
        Ok(cores) => cores
            .iter()
            .map(|(n, c, e)| format!("{n}|{c}|{e}"))
            .collect::<Vec<_>>()
            .join("\n"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Renomeia pelo `PRONTO` (`"ok|novo"` ou `"erro: …"`).
pub fn tema_renomear(antigo: &str, novo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match tema_renomear_em(&mut guarda, antigo, novo) {
        Ok(novo) => format!("ok|{novo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Paleta customizada (M28.1): esquema validado pronto para injetar no
/// `Theme.qml` como sub-objeto portátil (`<paleta>_<token>`).
#[derive(Debug, Clone, PartialEq)]
pub struct Paleta {
    /// Nome da paleta (`outono`, prefixo de cada propriedade injetada).
    pub nome: String,
    /// Cores na ordem do esquema (`token`, `#RRGGBB[AA]` com `#`).
    pub cores: Vec<(String, String)>,
    /// Raios na ordem do esquema (`token`, `0-128`).
    pub raios: Vec<(String, u32)>,
    /// Variante semântica (`Ambiance`|`SuruDark`, ausente = mantém a base).
    pub variante: Option<String>,
}

/// Nome da paleta: mesma regra do nome de cor (T39).
pub(super) fn validar_nome_paleta(nome: &str) -> Result<(), String> {
    validar_cor(nome).map_err(|_| format!("nome de paleta inválido: {nome}"))
}

/// Interpreta o esquema da paleta (M28.1): registros `nome=valor` separados
/// por `;`, U+001E ou `\n` — cor `#RRGGBB[AA]`, raio `0-128`,
/// `variante=Ambiance|SuruDark`. Recusa hex curto, nome inválido, `px`,
/// hex sem `#` e variante desconhecida com erro em português, sem tocar
/// no disco.
pub fn parse_paleta(nome: &str, esquema: &str) -> Result<Paleta, String> {
    validar_nome_paleta(nome)?;
    let mut cores: Vec<(String, String)> = Vec::new();
    let mut raios: Vec<(String, u32)> = Vec::new();
    let mut variante: Option<String> = None;
    for registro in esquema.split([';', '\u{1e}', '\n']) {
        let registro = registro.trim();
        if registro.is_empty() {
            continue;
        }
        let (chave, valor) = registro
            .split_once('=')
            .map(|(c, v)| (c.trim(), v.trim()))
            .ok_or_else(|| format!("esquema de paleta inválido (nome=valor): {registro}"))?;
        if chave == "variante" {
            if valor != "Ambiance" && valor != "SuruDark" {
                return Err(format!("variante inválida (Ambiance|SuruDark): {valor}"));
            }
            if variante.is_some() {
                return Err("nome repetido na paleta: variante".to_string());
            }
            variante = Some(valor.to_string());
            continue;
        }
        validar_cor(chave).map_err(|_| format!("nome de paleta inválido: {chave}"))?;
        if cores.iter().any(|(n, _)| n == chave) || raios.iter().any(|(n, _)| n == chave) {
            return Err(format!("nome repetido na paleta: {chave}"));
        }
        if valor.starts_with('#') {
            validar_hex(valor)?;
            cores.push((chave.to_string(), valor.to_string()));
        } else if valor.ends_with("px") {
            return Err(format!("raio usa número puro 0-128 (sem px): {registro}"));
        } else if let Ok(raio) = valor.parse::<u32>() {
            if raio > 128 {
                return Err(format!("raio inválido (0-128): {valor}"));
            }
            raios.push((chave.to_string(), raio));
        } else {
            return Err(format!(
                "valor de paleta inválido (cor #RRGGBB, raio 0-128 ou variante): {registro}"
            ));
        }
    }
    if cores.is_empty() && raios.is_empty() && variante.is_none() {
        return Err("esquema de paleta vazio".to_string());
    }
    Ok(Paleta {
        nome: nome.to_string(),
        cores,
        raios,
        variante,
    })
}

/// Aplica a paleta no `Theme.qml` (M28.1): valida o esquema inteiro antes
/// de tocar no disco (duas fases, como `tema_renomear_em`) e injeta cada
/// token como propriedade prefixada (`<paleta>_<token>`: `property color`,
/// `property int`, `property string`) num passo só do desfazer — um
/// desfazer remove o bloco inteiro byte a byte. Devolve os tokens criados.
pub fn tema_paleta_aplicar_em(
    estado: &mut EstadoCanvas,
    nome: &str,
    esquema: &str,
) -> Result<Vec<String>, String> {
    use ustudio_core::qml_source::EditOp;
    let paleta = parse_paleta(nome, esquema)?;
    let caminho = caminho_tema(estado);
    if !caminho.is_file() {
        let esqueleto = "import QtQuick 2.15\n\nQtObject {\n}\n";
        parse(&caminho, esqueleto).map_err(|e| format!("molde: {e}"))?;
        std::fs::write(&caminho, esqueleto).map_err(|e| format!("gravar: {e}"))?;
    }
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("tema: {e}"))?;
    // Fase 1: nomes finais e colisões, sem gravar nada.
    let mut novos: Vec<(String, String)> = Vec::new();
    for (token, hex) in &paleta.cores {
        let final_nome = format!("{}_{token}", paleta.nome);
        novos.push((
            format!("property color {final_nome}"),
            format!("\"{hex}\""),
        ));
    }
    for (token, raio) in &paleta.raios {
        let final_nome = format!("{}_{token}", paleta.nome);
        novos.push((format!("property int {final_nome}"), format!("{raio}")));
    }
    if let Some(variante) = &paleta.variante {
        let final_nome = format!("{}_variante", paleta.nome);
        novos.push((
            format!("property string {final_nome}"),
            format!("\"{variante}\""),
        ));
    }
    let props = &doc.objeto(doc.root).props;
    let tokens: Vec<String> = novos
        .iter()
        .map(|(declaracao, _)| {
            declaracao
                .split_whitespace()
                .next_back()
                .unwrap_or_default()
                .to_string()
        })
        .collect();
    // M28.2: esquema idêntico é no-op — sem escrita, sem passo no desfazer
    // e sem reestágio. Colisão com valor diferente continua recusando; o
    // que já está igual nem entra na fase de injeção.
    let mut faltam: Vec<(String, String)> = Vec::new();
    for ((declaracao, valor), final_nome) in novos.iter().zip(tokens.iter()) {
        match props.iter().find(|p| &p.name == final_nome) {
            Some(p) if p.text.trim() == valor.trim() => {}
            Some(_) => return Err(format!("cor já existe: {final_nome}")),
            None => faltam.push((declaracao.clone(), valor.clone())),
        }
    }
    if faltam.is_empty() {
        return Ok(tokens);
    }
    // Fase 2: injeta tudo com a mesma mescla — um desfazer volta ao texto
    // de antes da paleta.
    let mescla = format!("paleta|{}", paleta.nome);
    for (declaracao, valor) in &faltam {
        let declaracao = declaracao.clone();
        let valor = valor.clone();
        estado
            .sessao
            .editar_mesclando(&caminho, &mescla, |doc| {
                Ok(EditOp::SetProperty {
                    obj: doc.referencia(doc.root),
                    name: declaracao,
                    value: valor,
                })
            })
            .map_err(|e| e.to_string())?;
    }
    reestagiar(estado)?;
    Ok(tokens)
}

/// Aplica pelo `PRONTO` (`"ok|token,token"` ou `"erro: …"`).
pub fn tema_paleta_aplicar(nome: &str, esquema: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match tema_paleta_aplicar_em(&mut guarda, nome, esquema) {
        Ok(tokens) => format!("ok|{}", tokens.join(",")),
        Err(e) => format!("erro: {e}"),
    }
}

/// Extrai `Ambiance`/`SuruDark` do valor (`""` quando outro/ausente).
pub(super) fn base_nome(valor: &str) -> String {
    let dentro = valor.trim().trim_matches('"');
    match dentro.rsplit('.').next() {
        Some("Ambiance") => "Ambiance".to_string(),
        Some("SuruDark") => "SuruDark".to_string(),
        _ => String::new(),
    }
}

/// Tema base (`theme.name` do `Main.qml`) no estado local (T39).
pub fn base_ver_em(estado: &EstadoCanvas) -> Result<String, String> {
    let caminho = caminho_main(estado);
    let Ok(texto) = std::fs::read_to_string(&caminho) else {
        return Ok(String::new());
    };
    let doc = parse(&caminho, &texto).map_err(|e| format!("main: {e}"))?;
    let Some(main) = objeto_main(&doc) else {
        return Ok(String::new());
    };
    let nome = doc
        .objeto(main)
        .props
        .iter()
        .find(|p| p.name == "theme.name")
        .map(|p| base_nome(&p.text))
        .unwrap_or_default();
    Ok(nome)
}

/// Erro de leitura vira ausente: nome de tema nunca carrega `"erro: …"`,
/// que vazava para o `ThemeSettings` (e registrava `Theme not found`).
pub(super) fn tema_ok(resultado: Result<String, String>) -> String {
    resultado.unwrap_or_default()
}

/// Tema base pelo `PRONTO` (`"Ambiance"`, `"SuruDark"` ou "").
/// Sem sessão ou com manifesto ilegível é `""` (o QML cai para o Ambiance).
pub fn tema_base() -> String {
    match PRONTO.get().and_then(|m| m.lock().ok()) {
        None => String::new(),
        Some(guarda) => tema_ok(base_ver_em(&guarda)),
    }
}

/// Grava o tema base no `MainView` (T39). Só o `theme.name` muda.
pub fn base_definir_em(estado: &mut EstadoCanvas, nome: &str) -> Result<(), String> {
    use ustudio_core::qml_source::EditOp;
    if nome != "Ambiance" && nome != "SuruDark" {
        return Err(format!("tema base inválido: {nome}"));
    }
    let caminho = caminho_main(estado);
    let texto = std::fs::read_to_string(&caminho).map_err(|_| "sem Main.qml".to_string())?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("main: {e}"))?;
    let Some(main) = objeto_main(&doc) else {
        return Err("o arquivo de entrada não tem MainView".to_string());
    };
    let alvo = alvo_arquivo(&caminho, &doc);
    let op = EditOp::SetProperty {
        obj: doc.referencia(main),
        name: "theme.name".to_string(),
        value: format!("\"Lomiri.Components.Themes.{nome}\""),
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)
}

/// Define pelo `PRONTO` (`"ok"` ou `"erro: …"`).
pub fn definir_base(nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match base_definir_em(&mut guarda, nome) {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("erro: {e}"),
    }
}

/// Versão do UT do projeto pelo `framework` do `manifest.json`
/// (`"24.04"`, `"20.04"` ou `""` quando ausente ou desconhecido).
pub fn versao_ut_em(estado: &EstadoCanvas) -> String {
    match raiz_projeto(estado)
        .ok()
        .and_then(|raiz| crate::projeto::ler_framework(&raiz))
    {
        Some(f) => ustudio_core::versoes_ut::do_framework(&f).map_or_else(String::new, |v| v.curta.to_string()),
        None => String::new(),
    }
}

/// Troca a versão do UT gravando o `framework` no `manifest.json`.
pub fn definir_versao_ut_em(estado: &mut EstadoCanvas, versao: &str) -> Result<(), String> {
    let Some(v) = ustudio_core::versoes_ut::da_curta(versao) else {
        return Err(format!("versão do UT desconhecida: {versao}"));
    };
    let raiz = raiz_projeto(estado)?;
    crate::projeto::gravar_framework(&raiz, v.framework)
}

/// Versão do UT pelo `PRONTO` (`""` sem sessão).
pub fn versao_ut() -> String {
    match PRONTO.get().and_then(|m| m.lock().ok()) {
        None => String::new(),
        Some(guarda) => versao_ut_em(&guarda),
    }
}

/// Define a versão do UT pelo `PRONTO` (`"ok"` ou `"erro: …"`).
pub fn definir_versao_ut(versao: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match definir_versao_ut_em(&mut guarda, versao) {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("erro: {e}"),
    }
}
