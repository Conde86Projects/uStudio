//! Projeto aberto no Designer (T28): pasta com `clickable.yaml`.
//!
//! Lista `qml/pages/*.qml` (+ `qml/components/`), lê o `framework` do
//! `manifest.json` e o `home` de `.ustudio/designer.json`.

/// Projeto aberto: pastas relativas à raiz do projeto.
#[derive(Debug, Clone, PartialEq)]
pub struct Projeto {
    /// Raiz do projeto.
    pub raiz: std::path::PathBuf,
    /// `framework` do `manifest.json` (`None` quando ausente ou variável).
    pub framework: Option<String>,
    /// Páginas (`qml/pages/*.qml`, só o arquivo).
    pub paginas: Vec<String>,
    /// Componentes (`qml/components/*.qml`, só o arquivo).
    pub componentes: Vec<String>,
    /// Página inicial (`home` do `.ustudio/designer.json`).
    pub home: Option<String>,
    /// Avisos ignorados do Verificador (`chave:regra`, T40).
    pub ignorar: Vec<String>,
}

/// Abre a pasta como projeto clickable.
///
/// # Erros
///
/// Sem `clickable.yaml` na raiz, recusa com faixa explicando.
/// Lista subpastas para o seletor do Abrir… (M8.4).
/// Vazio ou `~` começa no HOME; erro em português quando não lê.
pub fn pastas_em(caminho: &str) -> Result<(String, Vec<String>), String> {
    let limpo = caminho.trim().trim_end_matches('/');
    let texto = if limpo.is_empty() || limpo == "~" {
        std::env::var("HOME").map_err(|_| "sem pasta HOME".to_string())?
    } else if let Some(resto) = limpo.strip_prefix("~/") {
        let casa = std::env::var("HOME").map_err(|_| "sem pasta HOME".to_string())?;
        format!("{casa}/{resto}")
    } else {
        limpo.to_string()
    };
    if texto.contains(['|', '\n']) {
        return Err(format!("caminho inválido: {texto}"));
    }
    let pasta = std::path::PathBuf::from(&texto);
    if !pasta.is_dir() {
        return Err(format!("pasta não encontrada: {texto}"));
    }
    let mut filhas = Vec::new();
    let entradas = std::fs::read_dir(&pasta).map_err(|e| format!("listar pastas ({e})"))?;
    for entrada in entradas {
        let caminho = entrada.map_err(|e| format!("listar pastas ({e})"))?.path();
        if caminho.is_dir() {
            if let Some(nome) = caminho.file_name().and_then(|n| n.to_str()) {
                // Fora do protocolo (`|`/quebra): some da lista em vez de
                // quebrar o seletor (nomes assim são patológicos).
                if !nome.contains(['|', '\n']) {
                    filhas.push(nome.to_string());
                }
            }
        }
    }
    filhas.sort();
    Ok((pasta.to_string_lossy().into_owned(), filhas))
}

/// A pasta tem a configuração do clickable? Os três nomes que o clickable
/// aceita (`constants.py` do 8.10); o `.json` é o dos apps mais antigos.
#[must_use]
pub fn tem_clickable(raiz: &std::path::Path) -> bool {
    ["clickable.yaml", "clickable.yml", "clickable.json"]
        .iter()
        .any(|nome| raiz.join(nome).is_file())
}

pub fn abrir(raiz: &std::path::Path) -> Result<Projeto, String> {
    if !tem_clickable(raiz) {
        return Err(
            "pasta sem clickable.yaml: abra a raiz do app (onde está o clickable.yaml)".to_string(),
        );
    }
    let paginas = listar_qml(&raiz.join("qml/pages"));
    let componentes = listar_qml(&raiz.join("qml/components"));
    let framework = ler_framework(raiz);
    let mut projeto = Projeto {
        raiz: raiz.to_path_buf(),
        framework,
        paginas,
        componentes,
        home: None,
        ignorar: Vec::new(),
    };
    let designer = raiz.join(".ustudio/designer.json");
    if let Some(home) = ler_chave_texto(&designer) {
        if projeto.paginas.iter().any(|p| p == &home) {
            projeto.home = Some(home);
        }
    }
    projeto.ignorar = ler_ignorar(&designer);
    Ok(projeto)
}

/// `framework` do `manifest.json` (`.in` como reserva; `$…` = ausente).
pub fn ler_framework(raiz: &std::path::Path) -> Option<String> {
    ler_chave_texto(&raiz.join("manifest.json"))
        .or_else(|| ler_chave_texto(&raiz.join("manifest.json.in")))
        .filter(|valor| !valor.starts_with('$'))
}

/// Grava o `framework` no `manifest.json` (seletor de versão do UT).
///
/// # Erros
///
/// Sem `manifest.json`, só com o modelo (`.in`, que é variável) ou sem a
/// linha do `framework`, recusa sem tocar o disco.
pub fn gravar_framework(raiz: &std::path::Path, framework: &str) -> Result<(), String> {
    let caminho = raiz.join("manifest.json");
    let texto = std::fs::read_to_string(&caminho).map_err(|_| {
        if raiz.join("manifest.json.in").is_file() {
            "versão no modelo (manifest.json.in): edite o modelo".to_string()
        } else {
            "sem manifest.json no projeto".to_string()
        }
    })?;
    let mut trocou = false;
    let saida: Vec<String> = texto
        .lines()
        .map(|linha| {
            // Só o valor entre aspas muda: recuo, espaços e a vírgula ficam.
            let valor = (!trocou)
                .then(|| linha.find("\"framework\""))
                .flatten()
                .and_then(|k| linha[k..].find(':').map(|d| k + d))
                .and_then(|d| linha[d..].find('"').map(|a| d + a + 1))
                .and_then(|ini| linha[ini..].find('"').map(|f| (ini, ini + f)));
            match valor {
                Some((ini, fim)) => {
                    trocou = true;
                    format!("{}{framework}{}", &linha[..ini], &linha[fim..])
                }
                None => linha.to_string(),
            }
        })
        .collect();
    if !trocou {
        return Err("manifest.json sem linha de framework".to_string());
    }
    std::fs::write(&caminho, saida.join("\n") + "\n")
        .map_err(|e| format!("gravar manifest.json: {e}"))?;
    alinhar_apparmor(raiz, framework)
}

/// `policy_version` que o clickable espera para o framework (tabela
/// `default_framework_base_policy_mapping` do clickable 8.10).
#[must_use]
pub fn versao_politica(framework: &str) -> &'static str {
    if framework == "ubuntu-touch-24.04-1.x" {
        "2404.1"
    } else {
        "20.04"
    }
}

/// Põe a `policy_version` do framework nos `.apparmor` da raiz; só o número
/// muda (variável de modelo como `$ENV{…}` vem entre aspas e fica).
fn alinhar_apparmor(raiz: &std::path::Path, framework: &str) -> Result<(), String> {
    let versao = versao_politica(framework);
    let Ok(itens) = std::fs::read_dir(raiz) else {
        return Ok(());
    };
    for caminho in itens.flatten().map(|e| e.path()) {
        if caminho.extension().is_none_or(|x| x != "apparmor") {
            continue;
        }
        let Ok(texto) = std::fs::read_to_string(&caminho) else {
            continue;
        };
        let novo: Vec<String> = texto
            .lines()
            .map(|linha| {
                let Some(d) = linha
                    .find("\"policy_version\"")
                    .and_then(|k| linha[k..].find(':').map(|d| k + d + 1))
                else {
                    return linha.to_string();
                };
                let resto = linha[d..].trim();
                let numero = resto.trim_end_matches(',');
                if numero.parse::<f64>().is_err() {
                    return linha.to_string();
                }
                format!("{} {versao}{}", &linha[..d], &resto[numero.len()..])
            })
            .collect();
        let novo = novo.join("\n") + "\n";
        if novo != texto {
            std::fs::write(&caminho, novo).map_err(|e| format!("gravar apparmor: {e}"))?;
        }
    }
    Ok(())
}

/// Itens ignorados (`"ignorar": ["chave:regra", …]`, T40).
fn ler_ignorar(caminho: &std::path::Path) -> Vec<String> {
    let Ok(texto) = std::fs::read_to_string(caminho) else {
        return Vec::new();
    };
    let Some(inicio) = texto.find("\"ignorar\"") else {
        return Vec::new();
    };
    let Some(abre) = texto[inicio..].find('[') else {
        return Vec::new();
    };
    let resto = &texto[inicio + abre + 1..];
    let fim = resto.find(']').unwrap_or(resto.len());
    resto[..fim]
        .split('"')
        .map(str::trim)
        .filter(|p| !p.is_empty() && *p != ",")
        .map(str::to_string)
        .collect()
}

/// Ignora o aviso aqui: grava em `.ustudio/designer.json` sem tocar no
/// código (T40). Devolve `false` quando já estava ignorado.
pub fn ignorar(raiz: &std::path::Path, item: &str) -> Result<bool, String> {
    if item.contains(['"', '\\']) || item.trim().is_empty() {
        return Err(format!("ignorado inválido: {item}"));
    }
    let caminho = raiz.join(".ustudio/designer.json");
    let (home, mut itens) = match abrir(raiz) {
        Ok(projeto) => (projeto.home, projeto.ignorar),
        Err(_) => (None, ler_ignorar(&caminho)),
    };
    if itens.iter().any(|i| i == item) {
        return Ok(false);
    }
    itens.push(item.to_string());
    itens.sort();
    gravar_designer(raiz, home.as_deref(), &itens, &ler_fechados(raiz))?;
    Ok(true)
}

/// Posição da caixa de uma página no Storyboard (M21.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PosicaoCaixa {
    /// Coluna em px (inteiro ≥ 0, como o `moverPara` do QML).
    pub x: i64,
    /// Linha em px (inteiro ≥ 0).
    pub y: i64,
}

impl PosicaoCaixa {
    /// Ancora em zero, como o `moverPara` do Storyboard.
    #[must_use]
    pub fn ancorada(x: i64, y: i64) -> Self {
        Self {
            x: x.max(0),
            y: y.max(0),
        }
    }
}

/// Nome de página válido para o canvas: termina em `.qml`, base não
/// vazia, sem pastas nem caracteres que quebram JSON/chave/ponte. Segue
/// o que `listar_qml` aceita (qualquer nome de arquivo `.qml`), não a
/// regra estrita de criação de páginas.
fn pagina_canvas_valida(nome: &str) -> bool {
    nome.ends_with(".qml")
        && nome
            .strip_suffix(".qml")
            .is_some_and(|b| !b.is_empty() && !b.contains(['/', '\\', '"', ':', '|', '\n']))
}

/// Lê `.ustudio/canvas.json` (`{"posicoes": {"A.qml": {"x": 1, "y": 2}}}`).
/// Ausente ou inválido: fila padrão (vazio), sem erro. Negativo ancora
/// em zero; chave fora do formato de página é ignorada; com páginas
/// listadas, entradas órfãs são podadas (a apagada some ao reabrir).
pub fn ler_canvas(raiz: &std::path::Path) -> Vec<(String, PosicaoCaixa)> {
    let texto = match std::fs::read_to_string(raiz.join(".ustudio/canvas.json")) {
        Ok(texto) => texto,
        Err(_) => return Vec::new(),
    };
    let valor: serde_json::Value = match serde_json::from_str(&texto) {
        Ok(valor) => valor,
        Err(_) => return Vec::new(),
    };
    let mut saidas: Vec<(String, PosicaoCaixa)> = valor
        .get("posicoes")
        .and_then(|p| p.as_object())
        .map(|mapa| {
            mapa.iter()
                .filter(|(nome, _)| pagina_canvas_valida(nome))
                .map(|(nome, ponto)| {
                    let x = ponto.get("x").and_then(serde_json::Value::as_i64).unwrap_or(0);
                    let y = ponto.get("y").and_then(serde_json::Value::as_i64).unwrap_or(0);
                    (nome.clone(), PosicaoCaixa::ancorada(x, y))
                })
                .collect()
        })
        .unwrap_or_default();
    // Poda as órfãs sem tocar no arquivo (a próxima guarda reescreve).
    let paginas = listar_qml(&raiz.join("qml/pages"));
    if !paginas.is_empty() {
        saidas.retain(|(pagina, _)| paginas.iter().any(|p| p == pagina));
    }
    saidas.sort_by(|a, b| a.0.cmp(&b.0));
    saidas
}

/// Grava `.ustudio/canvas.json` ordenado por página, com clamp ≥ 0.
/// Idêntico ao salvo: não reescreve o arquivo (devolve `false`). Nome
/// fora do formato de página recusa sem gravar.
pub fn gravar_canvas(
    raiz: &std::path::Path,
    posicoes: &[(String, PosicaoCaixa)],
) -> Result<bool, String> {
    for (nome, _) in posicoes {
        if !pagina_canvas_valida(nome) {
            return Err(format!("página inválida para o canvas: {nome}"));
        }
    }
    // Última ocorrência vence; coordenadas ancoradas no construtor.
    let mut mapa = std::collections::BTreeMap::new();
    for (nome, ponto) in posicoes {
        let ponto = PosicaoCaixa::ancorada(ponto.x, ponto.y);
        mapa.insert(nome.clone(), serde_json::json!({"x": ponto.x, "y": ponto.y}));
    }
    let texto = format!(
        "{{\n  \"posicoes\": {}\n}}\n",
        serde_json::to_string_pretty(&mapa).map_err(|e| format!("serializar canvas: {e}"))?
    );
    let caminho = raiz.join(".ustudio/canvas.json");
    if std::fs::read_to_string(&caminho).map(|atual| atual == texto).unwrap_or(false) {
        return Ok(false);
    }
    if let Some(pai) = caminho.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("criar .ustudio: {e}"))?;
    }
    std::fs::write(&caminho, &texto).map_err(|e| format!("gravar canvas.json: {e}"))?;
    Ok(true)
}

/// Único escritor do `.ustudio/designer.json`: grava `home`, `ignorar` e
/// `fechados` juntos, para uma chave nunca apagar a outra.
fn gravar_designer(
    raiz: &std::path::Path,
    home: Option<&str>,
    ignorar: &[String],
    fechados: &std::collections::BTreeMap<String, Vec<String>>,
) -> Result<(), String> {
    let lista = ignorar
        .iter()
        .map(|i| format!("\"{i}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let home = home
        .map(|h| format!("\"home\": \"{h}\",\n"))
        .unwrap_or_default();
    let mapa = fechados
        .iter()
        .map(|(pagina, marcas)| {
            let marcas = marcas
                .iter()
                .map(|m| {
                    serde_json::to_string(m).map_err(|e| format!("serializar fechados: {e}"))
                })
                .collect::<Result<Vec<_>, _>>()?
                .join(", ");
            Ok(format!("\"{pagina}\": [{marcas}]"))
        })
        .collect::<Result<Vec<_>, String>>()?
        .join(", ");
    let texto = format!("{{\n{home}\"ignorar\": [{lista}],\n\"fechados\": {{{mapa}}}\n}}\n");
    let dir = raiz.join(".ustudio");
    std::fs::create_dir_all(&dir).map_err(|e| format!("criar .ustudio: {e}"))?;
    std::fs::write(dir.join("designer.json"), &texto)
        .map_err(|e| format!("gravar designer.json: {e}"))
}

/// Nós recolhidos da Árvore por página (`fechados` do
/// `.ustudio/designer.json`). Ausente ou inválido: vazio, sem erro; chave
/// fora do formato de página é ignorada.
pub fn ler_fechados(raiz: &std::path::Path) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut saidas = std::collections::BTreeMap::new();
    let texto = match std::fs::read_to_string(raiz.join(".ustudio/designer.json")) {
        Ok(texto) => texto,
        Err(_) => return saidas,
    };
    let valor: serde_json::Value = match serde_json::from_str(&texto) {
        Ok(valor) => valor,
        Err(_) => return saidas,
    };
    let mapa = match valor.get("fechados").and_then(|f| f.as_object()) {
        Some(mapa) => mapa,
        None => return saidas,
    };
    for (pagina, marcas) in mapa {
        if !pagina_canvas_valida(pagina) {
            continue;
        }
        let lista = marcas
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m.as_str())
                    .filter(|m| !m.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        saidas.insert(pagina.clone(), lista);
    }
    saidas
}

/// Guarda os nós recolhidos da Árvore de uma página (item 5): funde no
/// `designer.json` sem tocar em `home` nem `ignorar`. Lista vazia apaga a
/// entrada da página.
///
/// # Erros
///
/// Página fora de `qml/pages` e `qml/components`, ou gravação impossível.
pub fn gravar_fechados(
    raiz: &std::path::Path,
    pagina: &str,
    marcas: &[String],
) -> Result<(), String> {
    let projeto = abrir(raiz).ok();
    let conhecidas: Vec<&String> = projeto
        .as_ref()
        .map(|p| p.paginas.iter().chain(p.componentes.iter()).collect())
        .unwrap_or_default();
    if !pagina_canvas_valida(pagina)
        || (!conhecidas.is_empty() && !conhecidas.iter().any(|p| p.as_str() == pagina))
    {
        return Err(format!("página inválida para fechados: {pagina}"));
    }
    let mut mapa = ler_fechados(raiz);
    if marcas.is_empty() {
        mapa.remove(pagina);
    } else {
        let mut lista = marcas.to_vec();
        lista.sort();
        mapa.insert(pagina.to_string(), lista);
    }
    let (home, ignorar) = projeto
        .map(|p| (p.home, p.ignorar))
        .unwrap_or((None, ler_ignorar(&raiz.join(".ustudio/designer.json"))));
    gravar_designer(raiz, home.as_deref(), &ignorar, &mapa)
}

/// Marca a página inicial (`home` do `.ustudio/designer.json`).
///
/// # Erros
///
/// Página fora de `qml/pages` ou gravação impossível.
pub fn marcar_inicial(raiz: &std::path::Path, pagina: &str) -> Result<(), String> {
    let projeto = abrir(raiz)?;
    if !pagina.ends_with(".qml")
        || pagina.contains(['/', '\\', '"', ':'])
        || !projeto.paginas.iter().any(|p| p == pagina)
    {
        return Err(format!("página inválida para inicial: {pagina}"));
    }
    gravar_designer(raiz, Some(pagina), &projeto.ignorar, &ler_fechados(raiz))
}

/// Parâmetros do assistente de Novo projeto (T2): o diálogo coleta e o
/// `criar` valida e escreve um projeto clickable comum.
#[derive(Debug, Clone, PartialEq)]
pub struct NovoProjeto {
    /// Nome de exibição (`title` do `manifest.json`, título da inicial).
    pub nome: String,
    /// `nome.autor` em minúsculas, sem espaços (exige o clickable).
    pub app_id: String,
    /// `ubuntu-sdk-20.04.1` (20.04 focal) ou `ubuntu-touch-24.04-1.x` (24.04).
    pub framework: String,
    /// `Ambiance` ou `SuruDark`.
    pub tema: String,
    /// Perfil do canvas (`fp5`, `fp4`, `mimameid`, `algiz`, `mimir`).
    pub aparelho: String,
    /// Página de partida: um de [`MODELOS`] (`vazio` = em branco).
    pub modelo: String,
}

/// Modelos de página inicial que a tela de Início oferece.
pub const MODELOS: [&str; 4] = ["vazio", "login", "lista", "abas"];

/// Página inicial de todo projeto novo (o assistente só oferece em branco).
pub const PAGINA_INICIAL: &str = "Inicial.qml";

/// Cria o projeto na pasta e devolve ele aberto.
///
/// # Erros
///
/// Recusa explicando: pasta existente e não vazia, `app_id` fora do formato
/// `nome.autor`, `framework`/`tema`/`aparelho` desconhecidos, ou falha de disco.
pub fn criar(raiz: &std::path::Path, params: &NovoProjeto) -> Result<Projeto, String> {
    if !raiz.is_absolute() {
        return Err("pasta precisa ser caminho absoluto".to_string());
    }
    let nome = params.nome.trim();
    if nome.is_empty() || nome.contains(['/', '\\', '"']) || nome.chars().any(char::is_control) {
        return Err("nome do app inválido".to_string());
    }
    validar_app_id(&params.app_id)?;
    if params.framework != "ubuntu-sdk-20.04.1" && params.framework != "ubuntu-touch-24.04-1.x" {
        return Err(format!("versão do UT desconhecida: {}", params.framework));
    }
    if params.tema != "Ambiance" && params.tema != "SuruDark" {
        return Err(format!("tema desconhecido: {}", params.tema));
    }
    nome_aparelho(&params.aparelho)
        .ok_or_else(|| format!("aparelho desconhecido: {}", params.aparelho))?;
    if !MODELOS.contains(&params.modelo.as_str()) {
        return Err(format!("modelo desconhecido: {}", params.modelo));
    }
    if raiz.exists() {
        let vazio = std::fs::read_dir(raiz)
            .map(|mut e| e.next().is_none())
            .unwrap_or(false);
        if !vazio {
            return Err("pasta já existe e não está vazia".to_string());
        }
    }
    // Falha no meio não deixa projeto pela metade (o retry recusaria a pasta
    // "não vazia"): desfaz só o que esta chamada criou.
    let existia = raiz.exists();
    if let Err(e) = gravar_arquivos_novos(raiz, params, nome) {
        if existia {
            for entrada in std::fs::read_dir(raiz).into_iter().flatten().flatten() {
                let caminho = entrada.path();
                let _ = if caminho.is_dir() { std::fs::remove_dir_all(&caminho) } else { std::fs::remove_file(&caminho) };
            }
        } else {
            let _ = std::fs::remove_dir_all(raiz);
        }
        return Err(e);
    }
    abrir(raiz)
}

/// Grava os arquivos do projeto novo (`criar` valida antes e limpa se falhar).
fn gravar_arquivos_novos(
    raiz: &std::path::Path,
    params: &NovoProjeto,
    nome: &str,
) -> Result<(), String> {
    let paginas = raiz.join("qml/pages");
    std::fs::create_dir_all(&paginas).map_err(|e| format!("criar qml/pages: {e}"))?;
    std::fs::create_dir_all(raiz.join("qml/components"))
        .map_err(|e| format!("criar qml/components: {e}"))?;
    std::fs::write(
        raiz.join("clickable.yaml"),
        "clickable_minimum_required: 8.0.0\nbuilder: pure\n",
    )
    .map_err(|e| format!("gravar clickable.yaml: {e}"))?;
    let autor = params.app_id.rsplit('.').next().unwrap_or("voce");
    // A loja exige "Nome <email>" (M12.1): o nome de exibição mais um
    // e-mail provisório derivado do autor, como no golden de exemplo.
    let mantenedor = format!("{nome} <{autor}@example.com>");
    // Hooks do Rodar (T42) e da loja (M11.2): o clickable 8 executa o
    // `Exec` do desktop com a raiz instalada como cwd; o qmlscene abre o
    // Main.qml do projeto. QtQuick 2.12 roda no Qt 5.12 (20.04) e no 5.15
    // (24.04); o 2.15 quebrava no 20.04 ("module is not installed").
    let manifesto = format!(
        "{{\n    \"name\": \"{id}\",\n    \"description\": \"{nome}\",\n    \"architecture\": \"all\",\n    \"title\": \"{nome}\",\n    \"hooks\": {{\n        \"{id}\": {{\n            \"apparmor\": \"{id}.apparmor\",\n            \"desktop\": \"{id}.desktop\"\n        }}\n    }},\n    \"version\": \"0.1.0\",\n    \"maintainer\": \"{mantenedor}\",\n    \"framework\" : \"{fw}\"\n}}\n",
        id = params.app_id,
        nome = nome,
        mantenedor = mantenedor,
        fw = params.framework,
    );
    std::fs::write(raiz.join("manifest.json"), manifesto)
        .map_err(|e| format!("gravar manifest.json: {e}"))?;
    std::fs::write(
        raiz.join(format!("{}.apparmor", params.app_id)),
        format!(
            "{{\n    \"policy_groups\": [\n        \"networking\"\n    ],\n    \"policy_version\": {}\n}}\n",
            versao_politica(&params.framework)
        ),
    )
    .map_err(|e| format!("gravar apparmor: {e}"))?;
    std::fs::write(
        raiz.join(format!("{}.desktop", params.app_id)),
        format!(
            "[Desktop Entry]\nName={nome}\nExec=qmlscene qml/Main.qml\nIcon=assets/logo.svg\nTerminal=false\nType=Application\nX-Lomiri-Touch=true\n"
        ),
    )
    .map_err(|e| format!("gravar desktop: {e}"))?;
    std::fs::create_dir_all(raiz.join("assets")).map_err(|e| format!("criar assets: {e}"))?;
    std::fs::write(
        raiz.join("assets/logo.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"96\" height=\"96\"><rect width=\"96\" height=\"96\" fill=\"#0e8420\"/></svg>\n",
    )
    .map_err(|e| format!("gravar ícone: {e}"))?;
    let principal = format!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nMainView {{\n    applicationName: \"{id}\"\n    width: units.gu(47)\n    height: units.gu(104)\n    theme.name: \"Lomiri.Components.Themes.{tema}\"\n\n    PageStack {{\n        id: pageStack\n        anchors.fill: parent\n        Component.onCompleted: pageStack.push(Qt.resolvedUrl(\"pages/{pag}\"))\n    }}\n}}\n",
        id = params.app_id,
        tema = params.tema,
        pag = PAGINA_INICIAL,
    );
    std::fs::write(raiz.join("qml/Main.qml"), principal)
        .map_err(|e| format!("gravar qml/Main.qml: {e}"))?;
    let inicial = pagina_do_modelo(&params.modelo, nome);
    std::fs::write(paginas.join(PAGINA_INICIAL), inicial)
        .map_err(|e| format!("gravar {PAGINA_INICIAL}: {e}"))?;
    gravar_designer(raiz, Some(PAGINA_INICIAL), &[], &std::collections::BTreeMap::new())?;
    Ok(())
}

/// Texto da página inicial conforme o modelo (só componentes do Lomiri 1.3).
fn pagina_do_modelo(modelo: &str, nome: &str) -> String {
    let cabeca = "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: inicialPage\n\n";
    let titulo = format!("        title: i18n.tr(\"{nome}\")\n");
    let coluna = |filhos: &str| {
        format!(
            "    Column {{\n        anchors {{\n            left: parent.left\n            right: parent.right\n            top: inicialPage.header.bottom\n            margins: units.gu(2)\n        }}\n        spacing: units.gu(2)\n{filhos}    }}\n"
        )
    };
    let corpo = match modelo {
        "login" => format!(
            "    header: PageHeader {{\n{titulo}    }}\n\n{}",
            coluna(concat!(
                "\n        TextField {\n            id: emailField\n            width: parent.width\n            placeholderText: i18n.tr(\"E-mail\")\n        }\n",
                "\n        TextField {\n            id: senhaField\n            width: parent.width\n            placeholderText: i18n.tr(\"Senha\")\n            echoMode: TextInput.Password\n        }\n",
                "\n        Button {\n            id: entrarButton\n            width: parent.width\n            text: i18n.tr(\"Entrar\")\n            color: theme.palette.normal.positive\n        }\n",
            ))
        ),
        "lista" => format!(
            "    header: PageHeader {{\n{titulo}    }}\n\n    ListView {{\n        id: lista\n        anchors {{\n            left: parent.left\n            right: parent.right\n            top: inicialPage.header.bottom\n            bottom: parent.bottom\n        }}\n        model: ListModel {{\n            ListElement {{ titulo: \"Primeiro item\" }}\n            ListElement {{ titulo: \"Segundo item\" }}\n            ListElement {{ titulo: \"Terceiro item\" }}\n        }}\n        delegate: ListItem {{\n            ListItemLayout {{\n                title.text: titulo\n            }}\n        }}\n    }}\n"
        ),
        "abas" => format!(
            "    header: PageHeader {{\n{titulo}        extension: Sections {{\n            id: abas\n            model: [i18n.tr(\"Início\"), i18n.tr(\"Busca\"), i18n.tr(\"Perfil\")]\n        }}\n    }}\n\n    Label {{\n        id: conteudo\n        anchors.centerIn: parent\n        text: abas.model[abas.selectedIndex]\n    }}\n"
        ),
        _ => format!("    header: PageHeader {{\n{titulo}    }}\n\n{}", coluna("")),
    };
    format!("{cabeca}{corpo}}}\n")
}

/// `nome.autor` em minúsculas, sem espaços (como exige o clickable).
fn validar_app_id(app_id: &str) -> Result<(), String> {
    let partes: Vec<&str> = app_id.split('.').collect();
    let ok = partes.len() >= 2
        && partes.iter().all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        });
    if ok {
        Ok(())
    } else {
        Err(format!(
            "app id inválido (use nome.autor em minúsculas, sem espaços): {app_id}"
        ))
    }
}

/// Nome de exibição do perfil do canvas (`None` = desconhecido).
#[must_use]
pub fn nome_aparelho(aparelho: &str) -> Option<&'static str> {
    crate::dispositivos::nome_aparelho(aparelho)
}

/// Avisa quando o aparelho não roda a versão do projeto (`None` = combina).
/// Tabela canônica em `dispositivos` (o `mimir` está "a confirmar" e combina).
#[must_use]
pub fn aviso_aparelho(aparelho: &str, framework: &str) -> Option<String> {
    let nome = crate::dispositivos::nome_aparelho(aparelho)?;
    let versao = match framework {
        "ubuntu-sdk-20.04.1" => "20.04",
        "ubuntu-touch-24.04-1.x" => "24.04",
        _ => framework,
    };
    if crate::dispositivos::combina(aparelho, versao) {
        None
    } else {
        Some(format!("{nome} não roda essa versão do UT"))
    }
}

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
fn raiz_e_pagina(texto: &str) -> bool {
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
            ustudio_core::qml_source::parse(caminho, &texto)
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
fn copia_de_seguranca(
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
fn arrumar(caminho: &std::path::Path) -> std::path::PathBuf {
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
fn relativo(alvo: &std::path::Path, de: &std::path::Path) -> String {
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
fn trocar_caminhos(texto: &str, troca: impl Fn(&str) -> Option<String>) -> String {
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

/// `.qml` da pasta (só o arquivo, ordenado); pasta ausente = vazio.
pub(crate) fn listar_qml(dir: &std::path::Path) -> Vec<String> {
    let Ok(entradas) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut nomes: Vec<String> = entradas
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("qml"))
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string))
        .collect();
    nomes.sort();
    nomes
}

/// Valor texto da chave de cima do JSON: `home` no `designer.json`, `framework`
/// no manifesto. JSON quebrado ou valor que não é texto: `None`.
pub(crate) fn ler_chave_texto(caminho: &std::path::Path) -> Option<String> {
    let chave = if caminho.ends_with("designer.json") {
        "home"
    } else {
        "framework"
    };
    let texto = std::fs::read_to_string(caminho).ok()?;
    let json: serde_json::Value = serde_json::from_str(&texto).ok()?;
    json.get(chave)?.as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T28: a amostra abre com páginas, framework e sem home.
    /// Trocar a versão do UT mexe só no valor do `framework`: a vírgula e
    /// as outras chaves ficam (o `framework` no meio é o caso comum).
    #[test]
    fn gravar_framework_no_meio_mantem_json() {
        let base = std::env::temp_dir().join(format!("ustudio-framework-meio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let antes = "{\n    \"name\": \"a.b\",\n    \"framework\" : \"ubuntu-sdk-20.04.1\",\n    \"version\": \"1.0\"\n}\n";
        std::fs::write(base.join("manifest.json"), antes).unwrap();
        super::gravar_framework(&base, "ubuntu-touch-24.04-1.x").expect("grava");
        let depois = std::fs::read_to_string(base.join("manifest.json")).unwrap();
        assert_eq!(depois, antes.replace("ubuntu-sdk-20.04.1", "ubuntu-touch-24.04-1.x"));
        let json: serde_json::Value = serde_json::from_str(&depois).expect("json válido");
        assert_eq!(json["version"], "1.0");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Trocar a versão do UT leva a `policy_version` junto (gitlab #9):
    /// o clickable espera 2404.1 no 24.04-1.x e 20.04 no focal.
    #[test]
    fn framework_alinha_apparmor() {
        let base = std::env::temp_dir().join(format!("ustudio-fw-aa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("cria");
        std::fs::write(
            base.join("manifest.json"),
            "{\n    \"framework\": \"ubuntu-sdk-20.04.1\"\n}\n",
        )
        .expect("manifest");
        let aa = |v: &str| {
            format!("{{\n    \"policy_version\": {v},\n    \"policy_groups\": []\n}}\n")
        };
        std::fs::write(base.join("a.apparmor"), aa("20.04")).expect("apparmor");
        std::fs::write(base.join("m.apparmor"), aa("\"$ENV{APPARMOR_POLICY}\"")).expect("modelo");
        super::gravar_framework(&base, "ubuntu-touch-24.04-1.x").expect("grava");
        let ler = |n: &str| std::fs::read_to_string(base.join(n)).expect("lê");
        assert_eq!(ler("a.apparmor"), aa("2404.1"));
        assert_eq!(ler("m.apparmor"), aa("\"$ENV{APPARMOR_POLICY}\""));
        super::gravar_framework(&base, "ubuntu-sdk-20.04.1").expect("volta");
        assert_eq!(ler("a.apparmor"), aa("20.04"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn abrir_amostra() {
        let raiz =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra");
        let projeto = abrir(&raiz).expect("amostra abre");
        assert!(
            projeto.paginas.iter().any(|p| p == "LoginPage.qml"),
            "lista páginas: {:?}",
            projeto.paginas
        );
        assert_eq!(projeto.framework.as_deref(), Some("ubuntu-sdk-20.04.1"));
        assert_eq!(projeto.home, None);
    }

    /// M8.4: o seletor lista só subpastas, ordenadas; `~` e vazio partem do HOME.
    #[test]
    fn pastas_lista_e_recusa() {
        let base = std::env::temp_dir().join("ustudio-t46-pastas");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("b")).expect("b");
        std::fs::create_dir_all(base.join("a")).expect("a");
        std::fs::write(base.join("arq.txt"), b"x").expect("arquivo some");
        let (abs, filhas) = super::pastas_em(base.to_str().expect("texto")).expect("lista");
        assert_eq!(abs, base.to_string_lossy());
        assert_eq!(filhas, vec!["a".to_string(), "b".to_string()]);
        let (abs_home, _) = super::pastas_em("").expect("vazio=HOME");
        assert!(std::path::Path::new(&abs_home).is_dir(), "{abs_home}");
        let (abs_til, _) = super::pastas_em("~/").expect("til=HOME");
        assert_eq!(abs_til, abs_home);
        let e =
            super::pastas_em(base.join("sumida").to_str().expect("texto")).expect_err("ausente");
        assert!(e.contains("não encontrada"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Apaga as pastas `<base>.antes-do-importar-*` que o Importar deixa ao lado.
    fn apagar_copias(base: &std::path::Path) {
        let prefixo = format!("{}.antes-do-importar-", base.file_name().unwrap().to_string_lossy());
        for e in std::fs::read_dir(base.parent().unwrap()).unwrap().flatten() {
            if e.file_name().to_string_lossy().starts_with(&prefixo) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    /// Todos os arquivos sob `raiz` (caminho relativo → bytes).
    fn fotografia(raiz: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
        let mut saida = std::collections::BTreeMap::new();
        let mut pilha = vec![raiz.to_path_buf()];
        while let Some(pasta) = pilha.pop() {
            for e in std::fs::read_dir(&pasta).unwrap().flatten() {
                let c = e.path();
                if c.is_dir() {
                    saida.insert(format!("{}/", c.strip_prefix(raiz).unwrap().display()), Vec::new());
                    pilha.push(c);
                } else {
                    saida.insert(c.strip_prefix(raiz).unwrap().display().to_string(), std::fs::read(&c).unwrap());
                }
            }
        }
        saida
    }

    /// Falha no meio do Importar (um arquivo que precisa mudar não aceita
    /// gravação): o projeto volta byte a byte ao que era e não sobra cópia.
    #[test]
    fn importar_que_falha_no_meio_desfaz() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("ustudio-imp-falha-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml")).expect("pastas");
        let grava = |rel: &str, texto: &str| std::fs::write(base.join(rel), texto).expect("grava");
        grava("clickable.yaml", "builder: pure\n");
        // Em ordem de caminho, `Home.qml` (movido, gravado antes) vem antes
        // do `Main.qml` (reescrito no lugar, sem permissão de gravar).
        grava("qml/Home.qml", "import QtQuick 2.7\n\nPage {\n}\n");
        grava(
            "qml/Main.qml",
            "import QtQuick 2.7\n\nItem {\n    property url s: Qt.resolvedUrl(\"Home.qml\")\n}\n",
        );
        std::fs::set_permissions(base.join("qml/Main.qml"), std::fs::Permissions::from_mode(0o444))
            .expect("somente leitura");
        if std::fs::write(base.join("qml/Main.qml"), "x").is_ok() {
            // root escreve em qualquer arquivo: o cenário não existe.
            let _ = std::fs::remove_dir_all(&base);
            return;
        }
        let antes = fotografia(&base);
        let erro = importar(&base).expect_err("não grava o Main.qml");
        assert!(erro.contains("Main.qml"), "{erro}");
        assert_eq!(fotografia(&base), antes, "projeto igual ao de antes");
        assert!(!base.join("qml/pages").exists());
        let nome = base.file_name().unwrap().to_string_lossy().into_owned();
        let sobra = std::fs::read_dir(base.parent().unwrap())
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(&format!("{nome}.antes-do-importar-")));
        assert!(!sobra, "a cópia de segurança sai quando tudo voltou");
        std::fs::set_permissions(base.join("qml/Main.qml"), std::fs::Permissions::from_mode(0o644))
            .expect("libera");
        let _ = std::fs::remove_dir_all(&base);
        apagar_copias(&base);
    }

    /// A chave é a do JSON, não a palavra solta numa linha: "framework:"
    /// na descrição não vira o framework; JSON quebrado não lê nada.
    #[test]
    fn ler_chave_texto_acha_a_chave_certa() {
        let base = std::env::temp_dir().join(format!("ustudio-chave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join(".ustudio")).expect("pasta");
        let manifesto = base.join("manifest.json");
        std::fs::write(
            &manifesto,
            "{\n  \"description\": \"Qt framework: demo\",\n  \"framework\" : \"ubuntu-touch-24.04-1.x\"\n}\n",
        )
        .expect("manifesto");
        assert_eq!(ler_chave_texto(&manifesto).as_deref(), Some("ubuntu-touch-24.04-1.x"));
        std::fs::write(&manifesto, "{ \"framework\": \"$ENV{CLICK_FRAMEWORK}\" }").expect("modelo");
        assert_eq!(ler_chave_texto(&manifesto).as_deref(), Some("$ENV{CLICK_FRAMEWORK}"));
        std::fs::write(&manifesto, "{ \"framework\": \"x\",").expect("quebrado");
        assert_eq!(ler_chave_texto(&manifesto), None);
        let designer = base.join(".ustudio/designer.json");
        std::fs::write(&designer, "{\n\"home\": \"Inicial.qml\",\n\"ignorar\": [\"us:home.qml#1:x\"]\n}\n").expect("designer");
        assert_eq!(ler_chave_texto(&designer).as_deref(), Some("Inicial.qml"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// gitlab #11: `clickable.json` (o formato antigo) e `.yml` também abrem.
    #[test]
    fn abre_com_clickable_json() {
        let base = std::env::temp_dir().join(format!("ustudio-cjson-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        std::fs::write(base.join("qml/pages/A.qml"), "Item {\n}\n").expect("página");
        assert!(abrir(&base).is_err());
        for nome in ["clickable.json", "clickable.yml"] {
            std::fs::write(base.join(nome), "{}").expect("config");
            assert_eq!(abrir(&base).expect("abre").paginas, ["A.qml"], "{nome}");
            std::fs::remove_file(base.join(nome)).expect("tira");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// gitlab #4: páginas soltas em `qml/` ou em outra subpasta vão para
    /// `qml/pages` com os caminhos acertados, e o projeto passa a abrir.
    #[test]
    fn importar_move_paginas_e_acerta_caminhos() {
        let base = std::env::temp_dir().join(format!("ustudio-importar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for pasta in ["qml/components", "qml/ui", "assets"] {
            std::fs::create_dir_all(base.join(pasta)).expect("pastas");
        }
        let grava = |rel: &str, texto: &str| std::fs::write(base.join(rel), texto).expect("grava");
        grava("clickable.yaml", "builder: pure-qml-cmake\n");
        grava("assets/a.png", "");
        grava(
            "qml/Main.qml",
            "import QtQuick 2.7\nimport \"components\"\n\nMainView {\n    Component.onCompleted: stack.push(Qt.resolvedUrl(\"Home.qml\"))\n    property url s: Qt.resolvedUrl(\"ui/Settings.qml\")\n    Card { title: \"x: y\" }\n}\n",
        );
        grava(
            "qml/Home.qml",
            "import QtQuick 2.7\nimport \"components\"\n\nPage {\n    Image { source: \"../assets/a.png\" }\n    Button { text: \"About.qml\"; onClicked: stack.push(Qt.resolvedUrl('About.qml')) }\n}\n",
        );
        grava("qml/About.qml", "import QtQuick 2.7\n\nItem {\n}\n");
        grava("qml/components/Card.qml", "import QtQuick 2.7\nimport \"..\"\n\nItem {\n}\n");
        // Subpasta: só o que tem Page na raiz é página; a Linha fica.
        grava(
            "qml/ui/Settings.qml",
            "// ajustes\nimport QtQuick 2.7\n\nPage {\n    Linha { }\n    Image { source: \"../../assets/a.png\" }\n}\n",
        );
        grava("qml/ui/Linha.qml", "import QtQuick 2.7\n\nItem {\n}\n");
        grava("qml/qml.qrc", "<RCC><qresource>\n  <file>Main.qml</file>\n  <file>ui/Settings.qml</file>\n</qresource></RCC>\n");
        // gitlab #10: a entrada do app nem sempre é Main.qml; a que o
        // .desktop abre fica onde está. Cópia velha em build/ não atrapalha.
        grava("app.desktop", "[Desktop Entry]\nExec=qmlscene qml/Jogo.qml\n");
        grava("qml/Jogo.qml", "import QtQuick 2.7\n\nItem {\n    Image { source: \"ui/\" + nome }\n}\n");
        grava("qml/Logica.js", "function cria() {\n    return Qt.createComponent(\"Home.qml\");\n}\n");
        std::fs::create_dir_all(base.join("qml/build")).expect("build");
        grava("qml/build/Home.qml", "import QtQuick 2.7\n\nItem {\n}\n");
        assert!(abrir(&base).expect("abre").paginas.is_empty());
        assert_eq!(importaveis(&base), ["About.qml", "Home.qml", "ui/Settings.qml"]);
        // .qml que o Designer não lê: recusa sem mover nada.
        grava("qml/build/Ruim.qml", "Item {\n");
        assert!(importar(&base).expect_err("ruim").contains("build/Ruim.qml"));
        assert!(base.join("qml/Home.qml").is_file() && !base.join("qml/pages").exists());
        std::fs::remove_file(base.join("qml/build/Ruim.qml")).expect("tira");

        assert_eq!(importar(&base), Ok(3));

        let le = |rel: &str| std::fs::read_to_string(base.join(rel)).expect("lê");
        assert_eq!(
            le("qml/Main.qml"),
            "import QtQuick 2.7\nimport \"components\"\nimport \"pages\"\n\nMainView {\n    Component.onCompleted: stack.push(Qt.resolvedUrl(\"pages/Home.qml\"))\n    property url s: Qt.resolvedUrl(\"pages/Settings.qml\")\n    Card { title: \"x: y\" }\n}\n",
        );
        assert_eq!(
            le("qml/pages/Home.qml"),
            "import QtQuick 2.7\nimport \"../components\"\n\nPage {\n    Image { source: \"../../assets/a.png\" }\n    Button { text: \"About.qml\"; onClicked: stack.push(Qt.resolvedUrl('About.qml')) }\n}\n",
        );
        assert_eq!(
            le("qml/pages/Settings.qml"),
            "// ajustes\nimport QtQuick 2.7\nimport \"../ui\"\n\nPage {\n    Linha { }\n    Image { source: \"../../assets/a.png\" }\n}\n",
        );
        assert_eq!(
            le("qml/components/Card.qml"),
            "import QtQuick 2.7\nimport \"..\"\nimport \"../pages\"\n\nItem {\n}\n",
        );
        assert_eq!(le("qml/ui/Linha.qml"), "import QtQuick 2.7\nimport \"../pages\"\n\nItem {\n}\n");
        assert_eq!(
            le("qml/qml.qrc"),
            "<RCC><qresource>\n  <file>Main.qml</file>\n  <file>pages/Settings.qml</file>\n</qresource></RCC>\n",
        );
        assert!(!base.join("qml/Home.qml").exists() && !base.join("qml/ui/Settings.qml").exists());
        // A cópia de segurança fica ao lado do projeto, com os originais.
        let nome = base.file_name().unwrap().to_string_lossy().into_owned();
        let copia = std::fs::read_dir(base.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|c| c.file_name().unwrap().to_string_lossy().starts_with(&format!("{nome}.antes-do-importar-")))
            .expect("cópia ao lado do projeto");
        assert!(std::fs::read_to_string(copia.join("qml/Home.qml")).expect("Home original").contains("Page {"));
        assert!(std::fs::read_to_string(copia.join("qml/Main.qml")).expect("Main original").contains("Home.qml"));
        assert!(!base.join(".ustudio").exists(), "nada dentro do projeto");
        assert_eq!(
            le("qml/Jogo.qml"),
            "import QtQuick 2.7\nimport \"pages\"\n\nItem {\n    Image { source: \"ui/\" + nome }\n}\n",
        );
        assert_eq!(
            le("qml/Logica.js"),
            "function cria() {\n    return Qt.createComponent(\"pages/Home.qml\");\n}\n",
        );
        assert!(tem_clickable(&base));
        assert_eq!(
            abrir(&base).expect("abre").paginas,
            ["About.qml", "Home.qml", "Settings.qml"]
        );
        // De novo não há o que mover; nome repetido recusa sem mexer.
        assert!(importar(&base).is_err());
        grava("qml/Home.qml", "x");
        assert_eq!(importar(&base), Err("já existe qml/pages/Home.qml".to_string()));
        std::fs::remove_file(base.join("qml/Home.qml")).expect("tira");
        grava("qml/Nova.qml", "Page {\n}\n");
        grava("qml/ui/Nova.qml", "Page {\n}\n");
        assert_eq!(importar(&base), Err("duas páginas com o mesmo nome: Nova.qml".to_string()));
        assert_eq!(le("qml/Nova.qml"), "Page {\n}\n");
        let _ = std::fs::remove_dir_all(&base);
        apagar_copias(&base);
    }

    /// T28: pasta sem `clickable.yaml` recusa explicando.
    #[test]
    fn sem_clickable_recusa() {
        let raiz = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas");
        let erro = abrir(&raiz).expect_err("sem clickable.yaml recusa");
        assert!(erro.contains("clickable.yaml"), "explica o motivo: {erro}");
    }

    /// T28: marcar e reler a inicial.
    #[test]
    fn marcar_inicial_volta() {
        let base = std::env::temp_dir().join("ustudio-t28-home");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        std::fs::write(base.join("clickable.yaml"), "builder: pure\n").expect("yaml");
        std::fs::write(base.join("qml/pages/A.qml"), "import QtQuick 2.15\n").expect("página");
        marcar_inicial(&base, "A.qml").expect("marca");
        let projeto = abrir(&base).expect("reabre");
        assert_eq!(projeto.home.as_deref(), Some("A.qml"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T40: ignorar grava sem tocar no código e preserva a inicial.
    #[test]
    fn ignorar_preserva_home() {
        let base = std::env::temp_dir().join("ustudio-t40-ignorar");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        std::fs::write(base.join("clickable.yaml"), "builder: pure\n").expect("yaml");
        std::fs::write(base.join("qml/pages/A.qml"), "import QtQuick 2.15\n").expect("página");
        marcar_inicial(&base, "A.qml").expect("marca");
        assert!(ignorar(&base, "us:A.qml#1:cor-fixa").expect("ignora"));
        assert!(!ignorar(&base, "us:A.qml#1:cor-fixa").expect("de novo"));
        ignorar(&base, "").expect_err("vazio");
        ignorar(&base, "tem \"aspas\"").expect_err("aspas");
        let projeto = abrir(&base).expect("reabre");
        assert_eq!(projeto.home.as_deref(), Some("A.qml"));
        assert_eq!(projeto.ignorar, vec!["us:A.qml#1:cor-fixa".to_string()]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T2: criar escreve o projeto clicável e devolve ele aberto.
    #[test]
    fn criar_ok_volta_abrindo() {
        let base = std::env::temp_dir().join("ustudio-t2-criar");
        let _ = std::fs::remove_dir_all(&base);
        let params = NovoProjeto {
            nome: "MeuApp".to_string(),
            app_id: "meuapp.seunome".to_string(),
            framework: "ubuntu-touch-24.04-1.x".to_string(),
            tema: "SuruDark".to_string(),
            aparelho: "fp5".to_string(),
            modelo: "vazio".to_string(),
        };
        let projeto = criar(&base, &params).expect("cria");
        assert_eq!(projeto.paginas, vec!["Inicial.qml".to_string()]);
        assert_eq!(projeto.home.as_deref(), Some("Inicial.qml"));
        assert_eq!(
            projeto.framework.as_deref(),
            Some("ubuntu-touch-24.04-1.x")
        );
        let manifesto =
            std::fs::read_to_string(base.join("manifest.json")).expect("manifesto existe");
        assert!(manifesto.contains("\"name\": \"meuapp.seunome\""), "{manifesto}");
        assert!(
            manifesto.contains("\"framework\" : \"ubuntu-touch-24.04-1.x\""),
            "{manifesto}"
        );
        let apparmor = std::fs::read_to_string(base.join("meuapp.seunome.apparmor"))
            .expect("apparmor existe");
        assert!(apparmor.contains("\"policy_version\": 2404.1"), "{apparmor}");
        let principal =
            std::fs::read_to_string(base.join("qml/Main.qml")).expect("Main.qml existe");
        assert!(principal.contains("theme.name: \"Lomiri.Components.Themes.SuruDark\""));
        assert!(principal.contains("pages/Inicial.qml"));
        // O abrir relê o que o criar escreveu.
        let relido = abrir(&base).expect("reabre");
        assert_eq!(relido, projeto);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Rodar (T42): o app criado sai publicável e rodável — `builder`
    /// aceito pelo clickable 8, hooks com desktop/apparmor presentes,
    /// `Exec` via qmlscene, imports que o framework atende e zero avisos.
    #[test]
    fn criar_gera_app_rodavel_e_publicavel() {
        let base = std::env::temp_dir().join("ustudio-rodar-criar");
        let _ = std::fs::remove_dir_all(&base);
        let params = NovoProjeto {
            nome: "Roda".to_string(),
            app_id: "roda.teste".to_string(),
            framework: "ubuntu-sdk-20.04.1".to_string(),
            tema: "Ambiance".to_string(),
            aparelho: "mimameid".to_string(),
            modelo: "vazio".to_string(),
        };
        criar(&base, &params).expect("cria");
        let clicavel = std::fs::read_to_string(base.join("clickable.yaml")).expect("yaml existe");
        assert!(clicavel.contains("builder: pure\n"), "{clicavel}");
        let principal =
            std::fs::read_to_string(base.join("qml/Main.qml")).expect("Main.qml existe");
        assert!(principal.contains("import QtQuick 2.12"), "{principal}");
        let atalho =
            std::fs::read_to_string(base.join("roda.teste.desktop")).expect("desktop existe");
        assert!(atalho.contains("Exec=qmlscene qml/Main.qml"), "{atalho}");
        assert!(
            base.join("roda.teste.apparmor").is_file(),
            "apparmor existe"
        );
        // M12.1: o contrato do manifesto fica travado — `policy_version`
        // numeral (a loja recusa texto) e `maintainer` em "Nome <email>".
        let apparmor =
            std::fs::read_to_string(base.join("roda.teste.apparmor")).expect("apparmor legível");
        assert!(
            apparmor.contains("\"policy_version\": 20.04"),
            "{apparmor}"
        );
        let manifesto =
            std::fs::read_to_string(base.join("manifest.json")).expect("manifest legível");
        assert!(
            manifesto.contains("\"maintainer\": \"Roda <teste@example.com>\""),
            "{manifesto}"
        );
        assert!(
            ustudio_core::loja::verificar(&base).is_empty(),
            "criado já publica"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T2: `app_id` fora do `nome.autor` recusa explicando.
    #[test]
    fn criar_app_id_invalido() {
        let base = std::env::temp_dir().join("ustudio-t2-appid");
        for app_id in ["Meu App", "MEUAPP", "semautor", "tem espaço.x"] {
            let params = NovoProjeto {
                nome: "App".to_string(),
                app_id: app_id.to_string(),
                framework: "ubuntu-sdk-20.04.1".to_string(),
                tema: "Ambiance".to_string(),
                aparelho: "mimameid".to_string(),
                modelo: "vazio".to_string(),
            };
            let erro = criar(&base, &params).expect_err(app_id);
            assert!(erro.contains("nome.autor"), "{app_id}: {erro}");
        }
        assert!(!base.exists(), "nada escrito quando recusa");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T2: pasta existente e cheia recusa; versão, tema e aparelho errados também.
    #[test]
    fn criar_recusas() {
        let base = std::env::temp_dir().join("ustudio-t2-recusas");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        std::fs::write(base.join("coisa.txt"), "x").expect("arquivo");
        let boa = NovoProjeto {
            nome: "App".to_string(),
            app_id: "app.eu".to_string(),
            framework: "ubuntu-sdk-20.04.1".to_string(),
            tema: "Ambiance".to_string(),
            aparelho: "mimameid".to_string(),
            modelo: "vazio".to_string(),
        };
        let erro = criar(&base, &boa).expect_err("pasta cheia recusa");
        assert!(erro.contains("não está vazia"), "{erro}");
        let _ = std::fs::remove_dir_all(&base);

        let mut params = boa.clone();
        params.framework = "ubuntu-16.04".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("versão do UT")));
        let mut params = boa.clone();
        params.tema = "Solar".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("tema desconhecido")));
        let mut params = boa.clone();
        params.aparelho = "nokia".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("aparelho desconhecido")));
        let mut params = boa;
        params.nome = "  ".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("nome do app")));
        assert!(!base.exists(), "nada escrito quando recusa");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Nome com quebra de linha é recusado; falha no meio da criação não deixa
    /// projeto pela metade (pasta nova some, pasta vazia volta vazia).
    #[test]
    fn criar_nome_com_controle_e_falha_no_meio_limpam() {
        let boa = NovoProjeto {
            nome: "App".to_string(),
            app_id: "app.eu".to_string(),
            framework: "ubuntu-sdk-20.04.1".to_string(),
            tema: "Ambiance".to_string(),
            aparelho: "mimameid".to_string(),
            modelo: "vazio".to_string(),
        };
        let base = std::env::temp_dir().join(format!("ustudio-t2-limpa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let mut params = boa.clone();
        params.nome = "Meu\nApp".to_string();
        assert!(criar(&base, &params).is_err_and(|e| e.contains("nome do app")));
        assert!(!base.exists(), "nada escrito quando recusa");
        // app-id longo demais para o nome do arquivo: falha depois do manifest.
        let mut params = boa;
        params.app_id = format!("a.{}", "b".repeat(260));
        assert!(criar(&base, &params).is_err());
        assert!(!base.exists(), "pasta nova some");
        std::fs::create_dir_all(&base).expect("pasta vazia");
        assert!(criar(&base, &params).is_err());
        assert_eq!(std::fs::read_dir(&base).expect("lê").count(), 0, "pasta volta vazia");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T2: aviso só quando o aparelho não roda a versão (mimir nunca avisa).
    /// Alvos canônicos em `dispositivos` (`doc/dispositivos.md`: fp5 mira
    /// 24.04 e 20.04; Volla 22/Quintus só 20.04).
    #[test]
    fn aviso_aparelho_compativel() {
        assert_eq!(aviso_aparelho("fp5", "ubuntu-touch-24.04-1.x"), None);
        assert_eq!(aviso_aparelho("fp5", "ubuntu-sdk-20.04.1"), None);
        assert_eq!(aviso_aparelho("mimameid", "ubuntu-sdk-20.04.1"), None);
        assert_eq!(aviso_aparelho("mimir", "ubuntu-sdk-20.04.1"), None);
        assert_eq!(aviso_aparelho("mimir", "ubuntu-touch-24.04-1.x"), None);
        let aviso =
            aviso_aparelho("mimameid", "ubuntu-touch-24.04-1.x").expect("volla é 20.04");
        assert!(aviso.contains("Volla Phone 22"), "{aviso}");
        let aviso = aviso_aparelho("algiz", "ubuntu-touch-24.04-1.x").expect("quintus é 20.04");
        assert!(aviso.contains("Volla Phone Quintus"), "{aviso}");
    }

    /// Marcar a inicial depois de ignorar avisos não apaga os ignorados.
    #[test]
    fn marcar_inicial_preserva_ignorar() {
        let base = std::env::temp_dir().join("ustudio-inicial-ignorar");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        std::fs::write(base.join("clickable.yaml"), "builder: pure\n").expect("yaml");
        std::fs::write(base.join("qml/pages/A.qml"), "import QtQuick 2.15\n").expect("página");
        std::fs::write(base.join("qml/pages/B.qml"), "import QtQuick 2.15\n").expect("página");
        assert!(ignorar(&base, "us:A.qml#1:cor-fixa").expect("ignora"));
        marcar_inicial(&base, "B.qml").expect("marca");
        let projeto = abrir(&base).expect("reabre");
        assert_eq!(projeto.home.as_deref(), Some("B.qml"));
        assert_eq!(projeto.ignorar, vec!["us:A.qml#1:cor-fixa".to_string()]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M21.1: canvas.json salva e restaura posições; regravar igual não
    /// toca o arquivo; nome fora do formato recusa sem gravar.
    #[test]
    fn canvas_salva_e_restaura_posicoes() {
        let base = std::env::temp_dir().join("ustudio-m211-canvas");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        let pos = |x: i64, y: i64| PosicaoCaixa { x, y };
        // Fora de ordem: o arquivo sai ordenado por página.
        let gravadas = vec![
            ("Sobre.qml".to_string(), pos(410, 10)),
            ("LoginPage.qml".to_string(), pos(210, 30)),
        ];
        assert!(gravar_canvas(&base, &gravadas).expect("grava"));
        let texto = std::fs::read_to_string(base.join(".ustudio/canvas.json")).expect("lê");
        assert!(
            texto.find("LoginPage.qml").expect("página") < texto.find("Sobre.qml").expect("página2"),
            "ordenado: {texto}"
        );
        // Reabrir: as posições voltam idênticas.
        assert_eq!(
            ler_canvas(&base),
            vec![
                ("LoginPage.qml".to_string(), pos(210, 30)),
                ("Sobre.qml".to_string(), pos(410, 10)),
            ],
            "restaura"
        );
        // Reaplicar igual não reescreve o arquivo.
        let mtime = std::fs::metadata(base.join(".ustudio/canvas.json"))
            .expect("meta")
            .modified()
            .expect("tempo");
        assert!(!gravar_canvas(&base, &gravadas).expect("repete"));
        assert_eq!(
            std::fs::metadata(base.join(".ustudio/canvas.json"))
                .expect("meta2")
                .modified()
                .expect("tempo2"),
            mtime,
            "arquivo intacto"
        );
        // Nome fora do formato recusa sem gravar por cima.
        let ruim = vec![("../fora.qml".to_string(), pos(1, 1))];
        let e = gravar_canvas(&base, &ruim).expect_err("nome ruim");
        assert!(e.contains("página inválida"), "erro: {e}");
        assert_eq!(ler_canvas(&base).len(), 2, "nada gravou");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// M21.1: ausente ou corrompido cai na fila padrão (vazio), sem erro;
    /// negativo ancora em zero.
    #[test]
    fn canvas_tolerante_e_ancorado() {
        let base = std::env::temp_dir().join("ustudio-m211-canvas-tolerante");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("qml/pages")).expect("pastas");
        assert!(ler_canvas(&base).is_empty(), "sem arquivo: fila");
        std::fs::create_dir_all(base.join(".ustudio")).expect("oculto");
        std::fs::write(base.join(".ustudio/canvas.json"), "{ quebrou").expect("corrompe");
        assert!(ler_canvas(&base).is_empty(), "corrompido: fila");
        let pos = |x: i64, y: i64| PosicaoCaixa { x, y };
        assert!(gravar_canvas(&base, &[("A.qml".to_string(), pos(-5, 7))]).expect("grava"));
        assert_eq!(
            ler_canvas(&base),
            vec![("A.qml".to_string(), pos(0, 7))],
            "ancora em zero"
        );
        // Órfã some ao reabrir (poda na leitura, sem tocar no arquivo).
        std::fs::write(base.join("qml/pages/A.qml"), "import QtQuick 2.15\n").expect("página");
        assert!(gravar_canvas(
            &base,
            &[("A.qml".to_string(), pos(0, 7)), ("Zzz.qml".to_string(), pos(1, 1))]
        )
        .expect("órfã"));
        assert_eq!(
            ler_canvas(&base),
            vec![("A.qml".to_string(), pos(0, 7))],
            "podou"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
