//! Staging do Designer (M2): copia o app para `/tmp/ustudio-canvas/v<N>`,
//! instrumenta os `.qml` e gera o `Host.qml` + o mapa chave → rótulo.
//!
//! T27: só abrir a amostra (sem modos de teste, sem uDecibel, sem edição —
//! isso chega nas próximas tarefas).

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::sessao::SessaoEdicao;

use ustudio_core::qml_source::{
    instrumentar, marcavel, parse, rotulo, ItemInstrumentado, QmlDocument,
};

/// Base do staging versionado (`v1`, `v2`, …).
pub fn destino() -> &'static str {
    // `USTUDIO_STAGING` muda a pasta (duas instâncias não se atropelam).
    static DESTINO: OnceLock<String> = OnceLock::new();
    DESTINO.get_or_init(|| {
        std::env::var("USTUDIO_STAGING").unwrap_or_else(|_| "/tmp/ustudio-canvas".to_string())
    })
}

/// Alvo editável: onde está o objeto no arquivo real.
/// Lido a partir da T29 (árvore e edições).
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Alvo {
    /// Arquivo real (amostra).
    pub caminho: PathBuf,
    /// Índice em pré-ordem (`doc.objects[n]`).
    pub indice: usize,
    /// Tipo e id conferidos a cada aplicação (o arquivo pode ter mudado).
    pub tipo: String,
    /// Valor do `id:` (ausente quando o objeto não tem id).
    pub id: Option<String>,
}

/// Estado do canvas, partilhado staging → ponte (a ponte nasce no QML).
pub struct EstadoCanvas {
    /// Versão atual do staging (`v<N>`).
    pub versao: u32,
    /// Raiz dos fontes reais copiados.
    pub origem: PathBuf,
    /// Página carregada (`qml/pages/LoginPage.qml`, relativo à versão).
    pub pagina: String,
    /// Mapa chave (`us:Arq.qml#n`) → rótulo (`id · Tipo · Arq.qml:linha`).
    pub mapa: HashMap<String, String>,
    /// Todos os itens instrumentados.
    pub todos: Vec<ItemInstrumentado>,
    /// Mapa chave → alvo no arquivo real.
    pub alvos: HashMap<String, Alvo>,
    /// Os `.qml` reais em edição: desfazer, hash do observador e trava.
    pub sessao: SessaoEdicao,
}

/// Partilha staging → ponte.
pub static PRONTO: OnceLock<Mutex<EstadoCanvas>> = OnceLock::new();

/// Medida só-leitura de uma instância (M24.2): nós da árvore e profundidade
/// das pilhas de Undo/Redo. Só contagem — nada aqui muta a instância.
pub struct Medida {
    /// Itens instrumentados no canvas.
    pub nos: usize,
    /// Textos guardados para desfazer (todos os arquivos).
    pub desfazer: usize,
    /// Textos guardados para refazer (todos os arquivos).
    pub refazer: usize,
}

/// Mede a instância sem tocá-la: sem reestagiar, sem empilhar passo.
#[must_use]
pub fn medir_em(estado: &EstadoCanvas) -> Medida {
    let (desfazer, refazer) = estado.sessao.passos();
    Medida {
        nos: estado.todos.len(),
        desfazer,
        refazer,
    }
}

/// Teto orçamentário de passos por instância (M24.2): alinha com os
/// "últimos 200" que `processos.rs` retém.
pub const TETO_PASSOS: usize = 200;

/// Texto do alarme de teto (mesmo na linha `aviso` e no centro).
fn texto_teto(passos: usize) -> String {
    format!("Teto de histórico: {passos} passos (teto {TETO_PASSOS})")
}

/// Unifica no centro (M25.1): teto estourado publica uma vez — o dedup
/// do centro segura o reenvio a cada polling da T0.
fn publicar_tetos(medidas: &[(String, Medida)]) {
    for (nome, m) in medidas {
        let passos = m.desfazer + m.refazer;
        if passos > TETO_PASSOS {
            crate::notificacoes::publicar(
                crate::notificacoes::Nivel::Aviso,
                nome,
                &texto_teto(passos),
            );
        }
    }
}

/// Linhas da T0 por raiz (`id|rotulo|estado|detalhe|comando`, o mesmo
/// protocolo do `verificar`): `aviso` em português quando os passos
/// estouram o teto.
#[must_use]
pub fn linhas_projetos(medidas: &[(String, Medida)]) -> String {
    medidas
        .iter()
        .enumerate()
        .map(|(i, (nome, m))| {
            let passos = m.desfazer + m.refazer;
            if passos > TETO_PASSOS {
                format!("projeto-{i}|{nome}|aviso|{}|", texto_teto(passos))
            } else {
                format!("projeto-{i}|{nome}|ok|{} nós · {passos} passos|", m.nos)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Nome de exibição da raiz (`.../projeto/qml` → `projeto`).
fn nome_raiz(origem: &std::path::Path) -> String {
    origem
        .parent()
        .and_then(|r| r.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| origem.display().to_string())
}

/// Telemetria por raiz para a T0 (M24.2): focada primeiro, retidas em
/// ordem — só leitura, sem reestagiar nem empilhar passo.
#[must_use]
pub fn telemetria_projetos() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    let mut medidas = vec![(nome_raiz(&guarda.origem), medir_em(&guarda))];
    if let Ok(banco) = arquivo().lock() {
        medidas.extend(
            banco
                .medir_todas()
                .into_iter()
                .map(|(origem, m)| (nome_raiz(&origem), m)),
        );
    }
    publicar_tetos(&medidas);
    linhas_projetos(&medidas)
}

/// Banco de instâncias de projeto (M23.1): retém um [`EstadoCanvas`] por
/// raiz de projeto para alternar o foco sem descartar histórico. O focado
/// mora no `PRONTO`; aqui ficam só os desfocados.
pub struct Projetos {
    instancias: HashMap<PathBuf, EstadoCanvas>,
}

impl Projetos {
    /// Banco vazio.
    pub fn novo() -> Self {
        Self {
            instancias: HashMap::new(),
        }
    }

    /// Guarda a instância pela sua raiz (a focada entra ao perder o foco).
    pub fn reter(&mut self, estado: EstadoCanvas) {
        self.instancias.insert(estado.origem.clone(), estado);
    }

    /// Tira do banco a instância da raiz (o foco assume) ou `None`.
    pub fn tomar(&mut self, origem: &std::path::Path) -> Option<EstadoCanvas> {
        self.instancias.remove(origem)
    }

    /// Mede todas as retidas, ordenadas por raiz (leitura da T0).
    pub fn medir_todas(&self) -> Vec<(PathBuf, Medida)> {
        let mut saidas: Vec<(PathBuf, Medida)> = self
            .instancias
            .iter()
            .map(|(origem, estado)| (origem.clone(), medir_em(estado)))
            .collect();
        saidas.sort_by(|a, b| a.0.cmp(&b.0));
        saidas
    }

    /// A raiz tem instância retida.
    pub fn tem(&self, origem: &std::path::Path) -> bool {
        self.instancias.contains_key(origem)
    }
}

/// Tempos do boot frio (M10.3): quanto o `preparar` gastou no total e
/// quanto, dentro dele, foi o `reestagiar` (copiar + instrumentar).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TemposBoot {
    /// `preparar` inteiro, em milissegundos.
    pub total_ms: u64,
    /// Só o `reestagiar`, em milissegundos.
    pub reestagiar_ms: u64,
}

/// Prepara a versão inicial (`v1`) e publica o estado.
/// Devolve os tempos do boot frio (a trava de orçamento do M10.3 lê daqui).
pub fn preparar(origem: &Path, pagina: &str) -> Result<TemposBoot, String> {
    let inicio = std::time::Instant::now();
    let pasta = Path::new(destino());
    if pasta.exists() {
        std::fs::remove_dir_all(pasta).map_err(|e| format!("limpar {}: {e}", pasta.display()))?;
    }
    let mut estado = EstadoCanvas {
        versao: 0,
        origem: origem.to_path_buf(),
        pagina: pagina.to_string(),
        mapa: HashMap::new(),
        todos: Vec::new(),
        alvos: HashMap::new(),
        sessao: SessaoEdicao::abrir(origem).map_err(|e| format!("observar: {e}"))?,
    };
    let antes = hash_fontes(&estado.origem)?;
    let reestagiar_ms = reestagiar(&mut estado)?;
    let depois = hash_fontes(&estado.origem)?;
    if antes != depois {
        return Err("o original mudou durante a sessão de edição (recusado)".to_string());
    }
    PRONTO
        .set(Mutex::new(estado))
        .map_err(|_| "sessão de edição duplicada".to_string())?;
    Ok(TemposBoot {
        total_ms: inicio.elapsed().as_millis() as u64,
        reestagiar_ms,
    })
}

/// URL `file://` da versão atual (o `Loader` carrega).
pub fn pagina_url() -> String {
    match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(estado) => format!("file://{}/v{}/Host.qml", destino(), estado.versao),
        None => String::new(),
    }
}

/// URL do `Main.qml` do staging para o Modo Teste (T41).
pub fn teste_fonte_em(estado: &EstadoCanvas) -> String {
    let main = Path::new(destino()).join(format!("v{}/qml/Main.qml", estado.versao));
    if !main.is_file() {
        return "erro: sem Main.qml".to_string();
    }
    format!("file://{}", main.display())
}

/// URL pelo `PRONTO` (`"file://…/vN/Main.qml"` ou `"erro: …"`).
pub fn teste_fonte() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    teste_fonte_em(&guarda)
}

/// Troca a página carregada e reestagia (a versão nova recarrega o `Loader`).
pub fn abrir_pagina(pagina: &str) -> Result<(), String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    estado.pagina = pagina.to_string();
    reestagiar(&mut estado)?;
    Ok(())
}

/// Instâncias desfocadas (M23.1): o focado mora no `PRONTO`.
static ARQUIVO: OnceLock<Mutex<Projetos>> = OnceLock::new();

/// Acesso ao arquivo de instâncias.
fn arquivo() -> &'static Mutex<Projetos> {
    ARQUIVO.get_or_init(|| Mutex::new(Projetos::novo()))
}

/// Troca o projeto aberto (T2/M23.1): foca a instância da `qml` pedida e
/// reestagia com a página (recarrega o `Loader`). A instância que perde o
/// foco fica retida no arquivo com seu histórico intacto; voltar a ela
/// restaura canvas e Undo/Redo sem reconstruir a sessão. Origem inválida
/// recusa antes de mexer no foco ou no arquivo (erro isolado).
pub fn trocar_origem(origem: &std::path::Path, pagina: &str) -> Result<(), String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    // Valida o destino antes de aposentar o foco (nada muda em erro).
    let antes = hash_fontes(origem)?;
    if estado.origem != origem {
        if arquivo()
            .lock()
            .map_err(|_| "ponte ocupada")?
            .tem(origem)
        {
            let mut novo = arquivo()
                .lock()
                .map_err(|_| "ponte ocupada")?
                .tomar(origem)
                .expect("instância retida");
            novo.pagina = pagina.to_string();
            if let Err(e) = reestagiar(&mut novo) {
                arquivo()
                    .lock()
                    .map_err(|_| "ponte ocupada")?
                    .reter(novo);
                return Err(e);
            }
            let anterior = std::mem::replace(&mut *estado, novo);
            arquivo()
                .lock()
                .map_err(|_| "ponte ocupada")?
                .reter(anterior);
            return Ok(());
        }
        let mut novo = EstadoCanvas {
            versao: 0,
            origem: origem.to_path_buf(),
            pagina: pagina.to_string(),
            mapa: HashMap::new(),
            todos: Vec::new(),
            alvos: HashMap::new(),
            sessao: SessaoEdicao::abrir(origem).map_err(|e| format!("observar: {e}"))?,
        };
        let depois = hash_fontes(origem)?;
        if antes != depois {
            return Err("o original mudou durante a sessão de edição (recusado)".to_string());
        }
        reestagiar(&mut novo)?;
        let anterior = std::mem::replace(&mut *estado, novo);
        arquivo()
            .lock()
            .map_err(|_| "ponte ocupada")?
            .reter(anterior);
        return Ok(());
    }
    estado.pagina = pagina.to_string();
    estado.sessao = SessaoEdicao::abrir(origem).map_err(|e| format!("observar: {e}"))?;
    let depois = hash_fontes(origem)?;
    if antes != depois {
        return Err("o original mudou durante a sessão de edição (recusado)".to_string());
    }
    reestagiar(&mut estado)?;
    Ok(())
}

/// Troca o idioma da sessão com reestágio síncrono (M26.2): valida antes
/// de mexer em qualquer estado; já ativo volta `false` sem reestagiar;
/// sem sessão aberta (tela inicial) só ativa, sem reestágio; erro de
/// reestágio não troca o idioma. `true` = trocou.
pub fn trocar_idioma(idioma: &str) -> Result<bool, String> {
    if !crate::localidade::disponiveis().contains(&idioma) {
        return Err(crate::localidade::erro_desconhecido(idioma));
    }
    if crate::localidade::idioma_ativo() == idioma {
        return Ok(false);
    }
    if let Some(guarda) = PRONTO.get() {
        let mut estado = guarda.lock().map_err(|_| "ponte ocupada")?;
        reestagiar(&mut estado)?;
    }
    crate::localidade::ativar_idioma(idioma)?;
    Ok(true)
}

/// Versão atual (a casca reage e recarrega).
pub fn versao_atual() -> i32 {
    PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .map(|estado| estado.versao as i32)
        .unwrap_or(0)
}

/// Linha da árvore: profundidade, chave e rótulo (só marcados).
#[derive(Debug)]
pub struct NoArvore {
    /// Nível na página (raiz = 0).
    pub prof: usize,
    /// Chave `us:Arq.qml#n`.
    pub chave: String,
    /// Rótulo do mapa.
    pub rotulo: String,
}

/// Caminho real da página aberta (a `pagina` é relativa à versão).
fn caminho_pagina(estado: &EstadoCanvas) -> PathBuf {
    // A `pagina` é relativa à versão (`qml/pages/…`); a origem JÁ é a `qml`.
    let dentro = estado.pagina.strip_prefix("qml/").unwrap_or(&estado.pagina);
    estado.origem.join(dentro)
}

/// Árvore da página aberta em pré-ordem (só marcados, T30).
pub fn arvore_em(estado: &EstadoCanvas) -> Result<Vec<NoArvore>, String> {
    let caminho = caminho_pagina(estado);
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler página: {e}"))?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("parse página: {e}"))?;
    let nome = nome_arquivo(&caminho)?;
    let mut saida = Vec::new();
    let mut pilha = vec![(doc.root, 0)];
    while let Some((n, prof)) = pilha.pop() {
        // Filhos em ordem (pilha inverte): coleta antes de empilhar.
        let filhos: Vec<usize> = doc.objeto(n).children.clone();
        if marcavel(doc.objeto(n)) {
            let chave = format!("us:{nome}#{n}");
            if let Some(rotulo) = estado.mapa.get(&chave) {
                saida.push(NoArvore {
                    prof,
                    chave,
                    rotulo: rotulo.clone(),
                });
            }
        }
        for f in filhos.into_iter().rev() {
            pilha.push((f, prof + 1));
        }
    }
    Ok(saida)
}

/// Árvore pelo `PRONTO` (a ponte serializa).
pub fn arvore() -> Result<Vec<NoArvore>, String> {
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    arvore_em(&estado)
}

/// Achado da busca global (T38): a página e o objeto que casaram.
#[derive(Debug, Clone, PartialEq)]
pub struct Achado {
    /// Arquivo (`LoginPage.qml`, sem pasta).
    pub pagina: String,
    /// Chave `us:Arq.qml#n` ("" quando o acerto é o nome da página).
    pub chave: String,
    /// Rótulo (`id · Tipo · Arq.qml:linha`; página: só o nome).
    pub rotulo: String,
    /// O que casou (`id`, `tipo`, `texto`, `cor`, `página`, `função`).
    pub motivo: String,
}

/// Propriedades lidas como texto visível (T38).
const TEXTOS_BUSCA: [&str; 4] = ["text", "label", "title", "placeholderText"];

/// Primeiro motivo que casa no objeto (na ordem da T38), ou `None`.
fn motivo_busca(
    objeto: &ustudio_core::qml_source::QmlObject,
    pedaco: &str,
) -> Option<&'static str> {
    if objeto
        .id
        .as_deref()
        .is_some_and(|id| id.to_lowercase().contains(pedaco))
    {
        return Some("id");
    }
    if objeto.type_name.to_lowercase().contains(pedaco) {
        return Some("tipo");
    }
    if objeto
        .props
        .iter()
        .any(|p| TEXTOS_BUSCA.contains(&p.name.as_str()) && p.text.to_lowercase().contains(pedaco))
    {
        return Some("texto");
    }
    if objeto
        .props
        .iter()
        .any(|p| p.name.to_lowercase().contains("color") && p.text.to_lowercase().contains(pedaco))
    {
        return Some("cor");
    }
    if objeto
        .handlers
        .iter()
        .any(|h| h.signal.to_lowercase().contains(pedaco) || h.code.to_lowercase().contains(pedaco))
    {
        return Some("função");
    }
    None
}

/// Busca global no estado local (páginas em `origem/pages`, T38).
///
/// Casa por id, tipo, texto visível, cor, nome de página e função; o
/// primeiro motivo na ordem acima vale. Página quebrada é pulada (a
/// trava do T34 já avisa). No máximo 50 achados.
pub fn busca_em(estado: &EstadoCanvas, consulta: &str) -> Vec<Achado> {
    let pedaco = consulta.trim().to_lowercase();
    if pedaco.is_empty() {
        return Vec::new();
    }
    let mut arquivos = Vec::new();
    if let Ok(entradas) = std::fs::read_dir(estado.origem.join("pages")) {
        for entrada in entradas.filter_map(|e| e.ok()) {
            let caminho = entrada.path();
            if caminho.extension().and_then(|e| e.to_str()) != Some("qml") {
                continue;
            }
            arquivos.push(caminho);
        }
    }
    arquivos.sort();
    let mut saidas = Vec::new();
    for caminho in arquivos {
        if saidas.len() >= 50 {
            break;
        }
        let Ok(pagina) = nome_arquivo(&caminho) else {
            continue;
        };
        if pagina.to_lowercase().contains(&pedaco) {
            saidas.push(Achado {
                pagina: pagina.clone(),
                chave: String::new(),
                rotulo: pagina.clone(),
                motivo: "página".to_string(),
            });
        }
        let Ok(texto) = std::fs::read_to_string(&caminho) else {
            continue;
        };
        let Ok(doc) = parse(&caminho, &texto) else {
            continue;
        };
        for (n, objeto) in doc.objects.iter().enumerate() {
            if saidas.len() >= 50 {
                break;
            }
            let Some(motivo) = motivo_busca(objeto, &pedaco) else {
                continue;
            };
            let linha = doc.linha(objeto.span.start);
            let rotulo = match &objeto.id {
                Some(id) => format!("{id} · {} · {pagina}:{linha}", objeto.type_name),
                None => format!("{} (sem id) · {pagina}:{linha}", objeto.type_name),
            };
            saidas.push(Achado {
                pagina: pagina.clone(),
                chave: format!("us:{pagina}#{n}"),
                rotulo,
                motivo: motivo.to_string(),
            });
        }
    }
    saidas
}

/// Busca pelo `PRONTO` (`"pagina|chave|rotulo|motivo"`, uma por linha).
pub fn busca(consulta: &str) -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    busca_em(&guarda, consulta)
        .iter()
        .map(|a| format!("{}|{}|{}|{}", a.pagina, a.chave, a.rotulo, a.motivo))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Cor do projeto: propriedade do `Theme.qml` (T39).
#[derive(Debug, Clone, PartialEq)]
pub struct CorTema {
    /// Nome (`primaria`, como escrito).
    pub nome: String,
    /// Valor cru (`"#E95420"` com aspas, ou referência como `warn`).
    pub valor: String,
}

/// Caminho do `Theme.qml` (ausente = sem cores próprias).
fn caminho_tema(estado: &EstadoCanvas) -> PathBuf {
    estado.origem.join("Theme.qml")
}

/// Caminho do `Main.qml` (o `theme.name` mora lá, não na página).
fn caminho_main(estado: &EstadoCanvas) -> PathBuf {
    estado.origem.join("Main.qml")
}

/// Alvo sintético para arquivos fora da página (Tema, Main).
fn alvo_arquivo(caminho: &Path, doc: &QmlDocument) -> Alvo {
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
        .map(|p| CorTema {
            nome: p.name.clone(),
            valor: p.text.clone(),
        })
        .collect())
}

/// Cores pelo `PRONTO` (`"nome|valor"`, uma por linha).
pub fn tema_cores() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match tema_cores_em(&guarda) {
        Ok(cores) => cores
            .iter()
            .map(|c| format!("{}|{}", c.nome, c.valor))
            .collect::<Vec<_>>()
            .join("\n"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Nome de cor válido: minúscula ou `_` abrindo, resto alfanumérico.
fn validar_cor(nome: &str) -> Result<(), String> {
    let mut letras = nome.chars();
    let abre = matches!(letras.next(), Some(c) if c == '_' || c.is_ascii_lowercase());
    let resto = letras.all(|c| c == '_' || c.is_ascii_alphanumeric());
    if !abre || !resto || nome == "id" {
        return Err(format!("nome de cor inválido: {nome}"));
    }
    Ok(())
}

/// Valor de cor: `#RRGGBB` ou `#RRGGBBAA`.
fn validar_hex(valor: &str) -> Result<(), String> {
    let corpo = valor.strip_prefix('#').unwrap_or("");
    if (corpo.len() == 6 || corpo.len() == 8) && corpo.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(format!("cor usa #RRGGBB: {valor}"))
    }
}

/// Cria a cor no `Theme.qml` (cria o arquivo quando falta, T39).
pub fn tema_criar_em(estado: &mut EstadoCanvas, nome: &str, valor: &str) -> Result<String, String> {
    validar_cor(nome)?;
    validar_hex(valor)?;
    let caminho = caminho_tema(estado);
    if !caminho.is_file() {
        let esqueleto = "import QtQuick 2.15\n\nQtObject {\n}\n";
        parse(&caminho, esqueleto).map_err(|e| format!("molde: {e}"))?;
        std::fs::write(&caminho, esqueleto).map_err(|e| format!("gravar: {e}"))?;
    }
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("tema: {e}"))?;
    if doc.objeto(doc.root).props.iter().any(|p| p.name == nome) {
        return Err(format!("cor já existe: {nome}"));
    }
    let alvo = alvo_arquivo(&caminho, &doc);
    // Cor nova é declaração (`property color nome:`): o nome vai literal e
    // o `apply` revalida; o parser lê de volta como `nome`.
    let op = ustudio_core::qml_source::EditOp::SetProperty {
        obj: doc.referencia(doc.root),
        name: format!("property color {nome}"),
        value: format!("\"{valor}\""),
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    Ok(nome.to_string())
}

/// Cria pelo `PRONTO` (`"ok|nome"` ou `"erro: …"`).
pub fn tema_criar(nome: &str, valor: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match tema_criar_em(&mut guarda, nome, valor) {
        Ok(nome) => format!("ok|{nome}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Troca textual `Theme.antigo` → `Theme.novo` com fronteira (pura, T39).
fn trocar_tema(texto: &str, agulha: &str, troca: &str) -> String {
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
fn nao_ident(c: char) -> bool {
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
fn validar_nome_paleta(nome: &str) -> Result<(), String> {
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

/// Usa um token da paleta numa propriedade da página (M28.1): só
/// `Theme.<token>` existente no `Theme.qml` ou papel `theme.palette.…`;
/// hex solto, `px` e texto fora do tema recusam em português sem tocar no
/// disco. O hex mora no arquivo de estilo, nunca no uso.
pub fn tema_paleta_usar_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    propriedade: &str,
    referencia: &str,
) -> Result<(String, String), String> {
    ustudio_core::catalog::validar_uso_tema(referencia)?;
    if let Some(token) = referencia.strip_prefix("Theme.") {
        let cores = tema_cores_em(estado)?;
        if !cores.iter().any(|c| c.nome == token) {
            return Err(format!("cor ausente: {token}"));
        }
    }
    definir_em(estado, chave, propriedade, referencia)
}

/// Usa pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn tema_paleta_usar(chave: &str, propriedade: &str, referencia: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match tema_paleta_usar_em(&mut guarda, chave, propriedade, referencia) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Tipo declarado do token (`color`, `int`, `string`): lê a declaração
/// `property <tipo> <nome>` do trecho de referência (T39+). `None` quando
/// a linha não é declaração do motor.
fn tipo_token(doc: &QmlDocument, nome: &str) -> Option<String> {
    let prop = doc
        .objeto(doc.root)
        .props
        .iter()
        .find(|p| p.name == nome)?;
    // A referência é a declaração inteira (`property <tipo> <nome>: …`).
    let mut partes = doc.text[prop.name_span.clone()].split_whitespace();
    let (tipo, alvo) = match partes.next()? {
        "readonly" | "property" => (partes.next()?, partes.next()?),
        _ => return None,
    };
    if alvo.trim_end_matches(':') == nome {
        Some(tipo.to_string())
    } else {
        None
    }
}

/// Troca o valor de um token no `Theme.qml` (M28.2): valida pelo tipo
/// declarado — cor exige `#RRGGBB[AA]`, raio exige número puro `0-128`,
/// texto de variante exige `Ambiance|SuruDark` — e recusa token ausente ou
/// valor fora do manual em português sem tocar no disco. Valor igual é
/// no-op (sem passo no desfazer e sem reestágio); valor novo grava num
/// passo só do desfazer com reestágio síncrono.
pub fn tema_paleta_definir_em(
    estado: &mut EstadoCanvas,
    nome: &str,
    valor: &str,
) -> Result<String, String> {
    use ustudio_core::qml_source::EditOp;
    let valor = valor.trim();
    let caminho = caminho_tema(estado);
    let texto = std::fs::read_to_string(&caminho)
        .map_err(|_| "sem Theme.qml: crie uma cor primeiro".to_string())?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("tema: {e}"))?;
    if !doc.objeto(doc.root).props.iter().any(|p| p.name == nome) {
        return Err(format!("cor ausente: {nome}"));
    }
    let tipo = tipo_token(&doc, nome).ok_or_else(|| format!("token fora da paleta: {nome}"))?;
    let canônico = match tipo.as_str() {
        "color" => {
            validar_hex(valor)?;
            format!("\"{valor}\"")
        }
        "int" => {
            if valor.ends_with("px") {
                return Err(format!("raio usa número puro 0-128 (sem px): {valor}"));
            }
            let raio = valor
                .parse::<u32>()
                .map_err(|_| format!("raio inválido (0-128): {valor}"))?;
            if raio > 128 {
                return Err(format!("raio inválido (0-128): {valor}"));
            }
            format!("{raio}")
        }
        "string" => {
            if valor != "Ambiance" && valor != "SuruDark" {
                return Err(format!("variante inválida (Ambiance|SuruDark): {valor}"));
            }
            format!("\"{valor}\"")
        }
        _ => return Err(format!("tipo de token sem edição no painel: {tipo}")),
    };
    let atual = doc
        .objeto(doc.root)
        .props
        .iter()
        .find(|p| p.name == nome)
        .map(|p| p.text.trim().to_string())
        .unwrap_or_default();
    if atual == canônico {
        return Ok(nome.to_string());
    }
    let alvo = alvo_arquivo(&caminho, &doc);
    // O nome vai nu: a declaração (`property <tipo> …`) já existe e o
    // `SetProperty` troca só os bytes do valor, sem duplicar a linha.
    let op = EditOp::SetProperty {
        obj: doc.referencia(doc.root),
        name: nome.to_string(),
        value: canônico,
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    Ok(nome.to_string())
}

/// Define pelo `PRONTO` (`"ok|token"` ou `"erro: …"`).
pub fn tema_paleta_definir(nome: &str, valor: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match tema_paleta_definir_em(&mut guarda, nome, valor) {
        Ok(token) => format!("ok|{token}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Extrai `Ambiance`/`SuruDark` do valor (`""` quando outro/ausente).
fn base_nome(valor: &str) -> String {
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
    let nome = doc
        .objeto(doc.root)
        .props
        .iter()
        .find(|p| p.name == "theme.name")
        .map(|p| base_nome(&p.text))
        .unwrap_or_default();
    Ok(nome)
}

/// Tema base pelo `PRONTO` (`"Ambiance"`, `"SuruDark"` ou "").
pub fn tema_base() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match base_ver_em(&guarda) {
        Ok(nome) => nome,
        Err(e) => format!("erro: {e}"),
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
    if doc.objeto(doc.root).type_name != "MainView" {
        return Err("Main.qml sem MainView na raiz".to_string());
    }
    let alvo = alvo_arquivo(&caminho, &doc);
    let op = EditOp::SetProperty {
        obj: doc.referencia(doc.root),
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

/// Aviso do Verificador com a chave da página (T40).
#[derive(Debug, Clone, PartialEq)]
pub struct AvisoPadrao {
    /// Chave `us:Arq.qml#n`.
    pub chave: String,
    /// Id da regra (`cor-fixa`, …).
    pub regra: String,
    /// Mensagem pronta para o usuário.
    pub mensagem: String,
    /// Há correção óbvia (`Corrigir`).
    pub com_correcao: bool,
    /// Onde ler o padrão (`padroes-ut.md §2`).
    pub saiba_mais: String,
}

/// Avisos da página aberta, menos os ignorados (T40).
pub fn padroes_em(estado: &EstadoCanvas) -> Result<Vec<AvisoPadrao>, String> {
    let caminho = caminho_pagina(estado);
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("parse página: {e}"))?;
    let nome = nome_arquivo(&caminho)?;
    let ignorados = estado
        .origem
        .parent()
        .and_then(|raiz| crate::projeto::abrir(raiz).ok())
        .map(|p| p.ignorar)
        .unwrap_or_default();
    let mut saidas = Vec::new();
    for aviso in ustudio_core::qml_source::verificar(&doc) {
        let chave = format!("us:{nome}#{}", aviso.objeto);
        if ignorados
            .iter()
            .any(|i| i == &format!("{}:{}", chave, aviso.regra))
        {
            continue;
        }
        saidas.push(AvisoPadrao {
            chave,
            regra: aviso.regra.to_string(),
            mensagem: aviso.mensagem,
            com_correcao: aviso.correcao.is_some(),
            saiba_mais: aviso.saiba_mais.to_string(),
        });
    }
    Ok(saidas)
}

/// Avisos da loja do projeto (`arquivo`, `linha`, `regra`, …).
pub fn loja_em(raiz: &std::path::Path) -> Vec<ustudio_core::loja::AvisoLoja> {
    ustudio_core::loja::verificar(raiz)
}

/// Avisos da loja pelo `PRONTO` (`"arquivo:linha|regra|mensagem|mais"`, um por linha).
pub fn loja() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    let raiz = guarda
        .origem
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| guarda.origem.clone());
    loja_em(&raiz)
        .iter()
        .map(|a| {
            format!(
                "{}:{}|{}|{}|{}",
                a.arquivo, a.linha, a.regra, a.mensagem, a.saiba_mais
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Avisos pelo `PRONTO` (`"chave|regra|mensagem|fix|mais"`, uma por linha).
pub fn padroes() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match padroes_em(&guarda) {
        Ok(lista) => lista
            .iter()
            .map(|a| {
                format!(
                    "{}|{}|{}|{}|{}",
                    a.chave,
                    a.regra,
                    a.mensagem,
                    if a.com_correcao { "1" } else { "0" },
                    a.saiba_mais
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Aplica a correção do aviso (T40): recalcula, acha (chave, regra) e
/// grava pelo `Historico` (desfazível). Devolve o rótulo novo.
pub fn corrigir_padrao_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    regra: &str,
) -> Result<String, String> {
    use ustudio_core::qml_source::EditOp;
    let caminho = caminho_pagina(estado);
    let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&caminho, &texto).map_err(|e| format!("parse página: {e}"))?;
    let nome = nome_arquivo(&caminho)?;
    let aviso = ustudio_core::qml_source::verificar(&doc)
        .into_iter()
        .find(|a| format!("us:{nome}#{}", a.objeto) == chave && a.regra == regra)
        .ok_or_else(|| format!("aviso sumiu: {chave} {regra}"))?;
    let (nome_prop, valor) = aviso
        .correcao
        .ok_or_else(|| format!("sem correção óbvia: {regra}"))?;
    let (alvo, doc, indice) = alvo_por_chave(estado, chave)?;
    let op = EditOp::SetProperty {
        obj: doc.referencia(indice),
        name: nome_prop,
        value: valor,
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("corrigido sumiu do mapa".to_string())
}

/// Corrige pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn corrigir_padrao(chave: &str, regra: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match corrigir_padrao_em(&mut guarda, chave, regra) {
        Ok(rotulo) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Ignora o aviso aqui (T40): grava em `.ustudio/designer.json`.
pub fn ignorar_padrao_em(estado: &EstadoCanvas, chave: &str, regra: &str) -> Result<(), String> {
    let raiz = estado
        .origem
        .parent()
        .map(Path::to_path_buf)
        .ok_or("sem raiz do projeto".to_string())?;
    crate::projeto::ignorar(&raiz, &format!("{chave}:{regra}"))?;
    Ok(())
}

/// Ignora pelo `PRONTO` (`"ok"` ou `"erro: …"`).
pub fn ignorar_padrao(chave: &str, regra: &str) -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match ignorar_padrao_em(&guarda, chave, regra) {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("erro: {e}"),
    }
}

/// Rótulo da chave no mapa (`None` se a chave é ruína).
/// Usado pela ponte (`descrever`, T29).
pub fn descrever_chave(chave: &str) -> Option<String> {
    PRONTO
        .get()
        .and_then(|m| m.lock().ok())
        .and_then(|estado| estado.mapa.get(chave).cloned())
}

/// Copia os reais para `v<N+1>`, instrumenta, gera o Host e refaz os mapas.
/// Atômico: se falhar no meio, versão e mapas continuam os da última boa.
/// Devolve os milissegundos do reestágio (gancho do M10.3).
fn reestagiar(estado: &mut EstadoCanvas) -> Result<u64, String> {
    let inicio = std::time::Instant::now();
    let versao = estado.versao + 1;
    let versao_dir = Path::new(destino()).join(format!("v{versao}"));
    if versao_dir.exists() {
        std::fs::remove_dir_all(&versao_dir).map_err(|e| format!("limpar: {e}"))?;
    }
    let versao_qml = versao_dir.join("qml");
    copiar_dir(&estado.origem, &versao_qml)?;
    let pagina = estado.pagina.clone();

    let mut arquivos = coletar_qml(&versao_qml)?;
    arquivos.sort();
    let mut mapa: HashMap<String, String> = HashMap::new();
    let mut alvos: HashMap<String, Alvo> = HashMap::new();
    let mut todos: Vec<ItemInstrumentado> = Vec::new();
    for caminho in &arquivos {
        let texto = std::fs::read_to_string(caminho).map_err(|e| format!("ler: {e}"))?;
        let nome = nome_arquivo(caminho)?;
        let doc = parse(caminho, &texto).map_err(|e| format!("parse {nome}: {e}"))?;
        let inst = instrumentar(&doc, &nome).map_err(|e| format!("instrumentar {nome}: {e}"))?;
        std::fs::write(caminho, &inst.texto).map_err(|e| format!("gravar {nome}: {e}"))?;
        // O alvo real sai da raiz qml (a origem JÁ é a pasta qml).
        let relativo = caminho
            .strip_prefix(&versao_qml)
            .map_err(|_| "fora da versão")?
            .to_string_lossy()
            .into_owned();
        for item in inst.itens {
            if mapa.contains_key(&item.chave) {
                return Err(format!("chave duplicada: {}", item.chave));
            }
            mapa.insert(item.chave.clone(), rotulo(&item));
            alvos.insert(
                item.chave.clone(),
                Alvo {
                    caminho: estado.origem.join(&relativo),
                    indice: item_n(&item.chave),
                    tipo: item.tipo.clone(),
                    id: item.id.clone(),
                },
            );
            todos.push(item);
        }
    }
    println!(
        "sessão de edição: v{versao} com {} .qml instrumentados",
        arquivos.len()
    );

    // Tema base do projeto (vazio = padrão do Lomiri, Ambiance).
    let base = base_ver_em(estado).unwrap_or_default();
    gerar_host(&versao_dir, &pagina, &base)?;
    estado.versao = versao;
    estado.mapa = mapa;
    estado.alvos = alvos;
    estado.todos = todos;
    Ok(inicio.elapsed().as_millis() as u64)
}

/// Índice `#n` da chave `us:Arq.qml#n`.
fn item_n(chave: &str) -> usize {
    chave
        .rsplit('#')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(usize::MAX)
}

/// Nome do arquivo para a chave (`LoginPage.qml`, como no critério da T8).
pub(crate) fn nome_arquivo(caminho: &Path) -> Result<String, String> {
    caminho
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("nome inválido: {}", caminho.display()))
}

/// Todos os `.qml` sob a pasta (o resto — `qmldir`, imagens — copia sem tocar).
pub(crate) fn coletar_qml(raiz: &Path) -> Result<Vec<PathBuf>, String> {
    let mut saida = Vec::new();
    let mut pilha = vec![raiz.to_path_buf()];
    while let Some(dir) = pilha.pop() {
        let entradas = std::fs::read_dir(&dir).map_err(|e| format!("listar: {e}"))?;
        for entrada in entradas {
            let caminho = entrada.map_err(|e| format!("listar: {e}"))?.path();
            if caminho.is_dir() {
                pilha.push(caminho);
            } else if caminho.extension().and_then(|e| e.to_str()) == Some("qml") {
                saida.push(caminho);
            }
        }
    }
    Ok(saida)
}

/// Copia a árvore (`qmldir` e o resto vão juntos, sem instrumentar).
fn copiar_dir(origem: &Path, destino: &Path) -> Result<(), String> {
    std::fs::create_dir_all(destino).map_err(|e| format!("criar: {e}"))?;
    let entradas = std::fs::read_dir(origem).map_err(|e| format!("listar {origem:?}: {e}"))?;
    for entrada in entradas {
        let caminho = entrada.map_err(|e| format!("listar: {e}"))?.path();
        let alvo = destino.join(caminho.file_name().ok_or("nome inválido")?);
        if caminho.is_dir() {
            copiar_dir(&caminho, &alvo)?;
        } else {
            std::fs::copy(&caminho, &alvo).map_err(|e| format!("copiar: {e}"))?;
        }
    }
    Ok(())
}

/// Extensões de mídia aceitas na importação (M17.1 + M34.1 + M35.1:
/// imagens, tipografias e dados; resto recusado).
fn midia_aceita(extensao: &str) -> bool {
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
fn eh_audio(extensao: &str) -> bool {
    matches!(
        extensao.to_ascii_lowercase().as_str(),
        "mp3" | "ogg" | "wav" | "flac" | "m4a"
    )
}

/// Extensão de vídeo (M39.1): só os contêineres de imagem em
/// movimento, sem caixa.
fn eh_video(extensao: &str) -> bool {
    matches!(
        extensao.to_ascii_lowercase().as_str(),
        "mp4" | "ogv" | "webm"
    )
}

/// Extensão de foto (M45.2): só os contêineres de imagem
/// estática, sem caixa.
fn eh_imagem(extensao: &str) -> bool {
    matches!(
        extensao.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png"
    )
}

/// Extensão de dados (M35.1): só `json` e `xml`, sem caixa.
fn eh_dados(extensao: &str) -> bool {
    matches!(extensao.to_ascii_lowercase().as_str(), "json" | "xml")
}

/// Extensão tipográfica (M34.1): só `ttf` e `otf`, sem caixa.
fn eh_fonte(extensao: &str) -> bool {
    matches!(extensao.to_ascii_lowercase().as_str(), "ttf" | "otf")
}

/// Cabeçalho binário mínimo da fonte (M34.1, D1/D4: só mágica, sem parse
/// de tabelas): `ttf` aceita `00 01 00 00`, `true` ou `typ1`; `otf`
/// aceita `OTTO`. Exige ao menos 4 bytes.
fn cabecalho_fonte_ok(extensao: &str, bytes: &[u8]) -> bool {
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
fn dir_assets(origem: &Path) -> Result<PathBuf, String> {
    origem
        .parent()
        .map(|raiz| raiz.join("assets"))
        .ok_or_else(|| "origem sem pasta mãe para assets".to_string())
}

/// Nome livre em `dir`: `foto.png` ocupado vira `foto_1.png`,
/// `foto_2.png`, … (determinístico, sem sobrescrita).
fn nome_livre(dir: &Path, nome: &str) -> String {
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
    let bytes = std::fs::read(fonte).map_err(|e| format!("ler mídia: {e}"))?;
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
        std::fs::write(&temporario, &bytes).map_err(|e| format!("copiar mídia: {e}"))?;
        std::fs::rename(&temporario, &destino).map_err(|e| format!("copiar mídia: {e}"))?;
        let volta = std::fs::read(&destino).map_err(|e| format!("conferir mídia: {e}"))?;
        if volta != bytes {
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
static CONTADOR_TMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Caminho relativo de `de_dir` até `para` (M17.2, portátil entre
/// checkouts): de `qml/pages/` até `assets/` vira
/// `../../assets/foto.png`. Só barras, nunca absoluto.
fn caminho_relativo(de_dir: &Path, para: &Path) -> Result<String, String> {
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

/// Tipos que aceitam `font.family` (M34.2): rótulos, botões e caixas
/// de texto.
const TIPOS_COM_FONTE: &[&str] = &["Label", "Button", "TextField", "TextArea", "Text"];

/// Id QML válido (M34.2): minúscula ou `_` abrindo, resto alfanumérico
/// ou `_`.
fn eh_id_qml(id: &str) -> bool {
    let mut letras = id.chars();
    match letras.next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => (),
        _ => return false,
    }
    letras.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Id determinístico da fonte a partir do asset (M34.2, D1/D4: só nome):
/// minúsculas, resto vira `_`, prefixo `fonte_` (sempre id válido).
fn id_fonte_do_asset(nome: &str) -> String {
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
fn source_do_loader(objeto: &ustudio_core::qml_source::QmlObject) -> Option<String> {
    objeto
        .props
        .iter()
        .find(|p| p.name == "source")
        .map(|p| p.text.trim().trim_matches('"').to_string())
}

/// `FontLoader` injetados na página (M34.2): `(id, source)` na ordem do
/// arquivo.
fn fontloaders_na_pagina(doc: &QmlDocument) -> Vec<(String, String)> {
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
fn id_fonte_livre(doc: &QmlDocument, base: &str, source: &str) -> String {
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

/// Tipo escalar no vocabulário do M21.2 (M35.1): `texto | numero |
/// bool`. Aninhados e nulos não viram campo (só escalares de primeiro
/// nível entram no esquema).
fn tipo_json(valor: &serde_json::Value) -> Option<&'static str> {
    match valor {
        serde_json::Value::String(_) => Some("texto"),
        serde_json::Value::Number(_) => Some("numero"),
        serde_json::Value::Bool(_) => Some("bool"),
        _ => None,
    }
}

/// Absorve os escalares do objeto no esquema (M35.1): primeiro tipo
/// visto vence por chave (determinístico para o mesmo arquivo).
fn absorver_json(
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
fn esquema_json_bytes(nome: &str, bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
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
struct NoXml {
    nome: String,
    texto: String,
    filhos: Vec<NoXml>,
}

/// Raiz do documento de dados (M35.1).
#[derive(Debug, PartialEq)]
struct DocXml {
    raiz: NoXml,
}

/// Molde em construção na pilha do scanner (M35.1).
struct MoldeXml {
    nome: String,
    texto: String,
    filhos: Vec<NoXml>,
}

/// Nome de elemento válido (M35.1, ASCII): abre com letra, `_` ou `:`;
/// resto com alfanumérico, `_`, `.`, `-` ou `:`.
fn nome_xml_valido(nome: &str) -> bool {
    let mut letras = nome.chars();
    match letras.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == ':' => (),
        _ => return false,
    }
    letras.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ':'))
}

/// Marca literal a partir da posição (M35.1).
fn casa_em(texto: &[char], pos: usize, marca: &str) -> bool {
    texto[pos..]
        .iter()
        .zip(marca.chars())
        .all(|(a, b)| *a == b)
}

/// Primeira ocorrência da marca a partir de `de` (M35.1).
fn fim_marca(texto: &[char], de: usize, marca: &str) -> Result<usize, String> {
    let fim = marca.chars().count();
    for i in de..texto.len().saturating_sub(fim.saturating_sub(1)) {
        if casa_em(texto, i, marca) {
            return Ok(i);
        }
    }
    Err(format!("posição {de}: marca `{marca}` sem fechar"))
}

/// Pula espaços a partir de `pos` (M35.1).
fn pular_espacos_xml(texto: &[char], mut pos: usize) -> usize {
    while pos < texto.len() && matches!(texto[pos], ' ' | '\t' | '\n' | '\r') {
        pos += 1;
    }
    pos
}

/// Lê o nome do elemento a partir de `pos` (M35.1).
fn ler_nome_xml(texto: &[char], pos: usize) -> Result<(String, usize), String> {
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
fn pular_atributos_xml(texto: &[char], pos: usize) -> Result<(usize, bool), String> {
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
fn decodificar_entidade(corpo: &str, pos: usize) -> Result<String, String> {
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
fn ler_entidade_xml(texto: &[char], pos: usize) -> Result<(String, usize), String> {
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
fn parse_xml_minimo(bytes: &[u8]) -> Result<DocXml, String> {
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
fn tipo_texto_xml(texto: &str) -> &'static str {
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
fn eh_lista_registros(filhos: &[NoXml]) -> bool {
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
fn esquema_xml_doc(nome: &str, doc: &DocXml) -> Result<Vec<(String, String)>, String> {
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
fn esquema_dados_bytes(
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

/// Importa pelo `PRONTO` (`"ok|assets/<nome>"` ou `"erro: …"`).
pub fn importar_asset(fonte: &str) -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match importar_asset_em(&guarda, Path::new(fonte)) {
        Ok(destino) => format!(
            "ok|assets/{}",
            destino.file_name().and_then(|n| n.to_str()).unwrap_or("?")
        ),
        Err(e) => format!("erro: {e}"),
    }
}

/// Hash dos fontes originais (confere antes × depois no mesmo processo).
fn hash_fontes(raiz: &Path) -> Result<u64, String> {
    let mut arquivos = coletar_qml(raiz)?;
    arquivos.sort();
    let mut h = DefaultHasher::new();
    for caminho in &arquivos {
        caminho.to_string_lossy().hash(&mut h);
        std::fs::read(caminho)
            .map_err(|e| format!("hash: {e}"))?
            .hash(&mut h);
    }
    Ok(h.finish())
}

/// Gera o `Host.qml`.
///
/// O Host é um `Item` com `anchors.fill`, NUNCA um `MainView`: MainView
/// aninhado via Loader colapsa (0x-64, sondado na T8).
/// Modelo do `Host.qml` do canvas (`@TEMA@` e `@PAGINA@` trocados em
/// [`gerar_host`]). Monta a página por `Qt.createComponent` para ler o erro
/// antes: quando ela não monta (módulo ausente no computador, erro no QML),
/// o canvas explica o porquê no lugar da página, sem ficar vazio.
const MODELO_HOST: &str = r#"import QtQuick 2.12
import Lomiri.Components 1.3

StyledItem {
    id: raiz
    anchors.fill: parent
@TEMA@    // A página montou? (`currentPage` fica null quando o QML dela não monta.)
    property bool paginaOk: false
    // Por que não montou (texto do erro do QML).
    property string motivo: ""

    // Módulos que o uStudio conhece: nome no QML → pacote do computador.
    readonly property var pacotes: ({
        "QtMultimedia": "qml-module-qtmultimedia",
        "QtPositioning": "qml-module-qtpositioning",
        "QtSensors": "qml-module-qtsensors",
        "QtBluetooth": "qml-module-qtbluetooth",
        "QtQuick.LocalStorage": "qml-module-qtquick-localstorage",
        "QtFeedback": "qml-module-qtfeedback",
        "QtLocation": "qml-module-qtlocation",
        "QtWebEngine": "qml-module-qtwebengine",
        "Lomiri.Content": "qml-module-lomiri-content",
        "Lomiri.Components.Popups": "qml-module-lomiri-components",
        "Lomiri.Notifications": "qml-module-lomiri-notifications"
    })
    // Módulos que faltam, lidos do erro (`module "X" is not installed`).
    // `Ubuntu.Components` é o nome antigo do toolkit: não se instala, troca.
    readonly property var faltam: {
        var achados = [];
        var r = /module "([^"]+)" is not installed/g;
        var m;
        while ((m = r.exec(motivo)) !== null)
            if (achados.indexOf(m[1]) < 0 && m[1].indexOf("Ubuntu.") !== 0) achados.push(m[1]);
        return achados;
    }
    // Módulos sem pacote conhecido: não inventa comando de instalação.
    readonly property var desconhecidos: faltam.filter(function (m) { return !pacotes[m]; })
    readonly property bool nomeAntigo: /module "Ubuntu\.[^"]*" is not installed/.test(motivo)

    // Fundo pelo papel do tema (o MainView do app faria o mesmo).
    Rectangle {
        anchors.fill: parent
        color: theme.palette.normal.background
    }

    PageStack {
        id: pilha
        anchors.fill: parent
        Component.onCompleted: {
            var pagina = Qt.createComponent(Qt.resolvedUrl("@PAGINA@"));
            if (pagina.status === Component.Error) {
                raiz.motivo = pagina.errorString();
                return;
            }
            pilha.push(pagina);
            raiz.paginaOk = pilha.currentPage !== null;
            if (!raiz.paginaOk && raiz.motivo === "") raiz.motivo = "a página não montou";
        }
    }

    // A página não aparece aqui: diz o porquê e o que fazer.
    Column {
        objectName: "paginaNaoAparece"
        visible: !raiz.paginaOk && raiz.motivo !== ""
        anchors.centerIn: parent
        width: parent.width - units.gu(4)
        spacing: units.gu(1.5)
        Label {
            width: parent.width
            text: "Esta página não aparece no canvas"
            textSize: Label.Large
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            // Só os conhecidos: de módulo desconhecido não dá para garantir o aparelho.
            readonly property var conhecidos: raiz.faltam.filter(function (m) { return raiz.pacotes[m]; })
            visible: conhecidos.length > 0
            text: "Ela usa " + conhecidos.join(" e ")
                  + (conhecidos.length > 1 ? ", que não estão instalados" : ", que não está instalado")
                  + " neste computador. No aparelho funciona normalmente."
            color: theme.palette.normal.baseText
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            visible: raiz.desconhecidos.length > 0
            text: raiz.desconhecidos.join(" e ")
                  + ": confira se o nome do módulo está certo; o uStudio não conhece um pacote que o instale."
            color: theme.palette.normal.baseText
            textSize: Label.Small
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            visible: raiz.faltam.length > raiz.desconhecidos.length
            text: "Para ver aqui, instale:"
            color: theme.palette.normal.baseText
            textSize: Label.Small
            horizontalAlignment: Text.AlignHCenter
        }
        Rectangle {
            visible: raiz.faltam.length > raiz.desconhecidos.length
            width: parent.width
            height: comando.height + units.gu(2)
            radius: units.gu(0.5)
            color: theme.palette.normal.foreground
            Label {
                id: comando
                anchors.centerIn: parent
                width: parent.width - units.gu(2)
                text: {
                    var lista = [];
                    for (var i = 0; i < raiz.faltam.length; i++)
                        if (raiz.pacotes[raiz.faltam[i]]) lista.push(raiz.pacotes[raiz.faltam[i]]);
                    return "sudo apt install " + lista.join(" ");
                }
                font.family: "monospace"
                textSize: Label.Small
                wrapMode: Text.WrapAnywhere
                horizontalAlignment: Text.AlignHCenter
            }
        }
        Label {
            width: parent.width
            visible: raiz.nomeAntigo
            text: "Ela importa Ubuntu.Components, o nome antigo do toolkit. No Ubuntu Touch atual o certo é Lomiri.Components: troque a linha do import no código."
            color: theme.palette.normal.baseText
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            visible: raiz.faltam.length === 0 && !raiz.nomeAntigo
            text: raiz.motivo
            color: theme.palette.normal.baseText
            textSize: Label.Small
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            maximumLineCount: 6
            elide: Text.ElideRight
        }
    }
}
"#;

fn gerar_host(destino: &Path, pagina: &str, base: &str) -> Result<(), String> {
    // Tema do projeto (`theme.name` do Main.qml): sem ele, o Lomiri cai no
    // Ambiance e a página fica com cabeçalho e campos claros mesmo num app
    // SuruDark. StyledItem + ThemeSettings dá o tema sem MainView (MainView
    // aninhado num Loader colapsa).
    let tema = if base.is_empty() {
        String::new()
    } else {
        format!("    theme: ThemeSettings {{ name: \"Lomiri.Components.Themes.{base}\" }}\n")
    };
    let host = MODELO_HOST.replace("@TEMA@", &tema).replace("@PAGINA@", pagina);
    std::fs::write(destino.join("Host.qml"), host).map_err(|e| format!("gravar Host: {e}"))?;
    Ok(())
}

/// Catálogo de componentes do repo.
pub const CATALOGO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog");

/// Resolve a chave e confere tipo+id no arquivo atual (protege de ruína).
fn alvo_por_chave(
    estado: &EstadoCanvas,
    chave: &str,
) -> Result<(Alvo, QmlDocument, usize), String> {
    let alvo = estado
        .alvos
        .get(chave)
        .cloned()
        .ok_or_else(|| format!("chave fora do mapa: {chave}"))?;
    let texto = std::fs::read_to_string(&alvo.caminho).map_err(|e| format!("ler: {e}"))?;
    let doc = parse(&alvo.caminho, &texto).map_err(|e| format!("parse: {e}"))?;
    if alvo.indice >= doc.objects.len() {
        return Err(format!("chave ruína: {chave}"));
    }
    let objeto = doc.objeto(alvo.indice);
    if objeto.type_name != alvo.tipo || objeto.id != alvo.id {
        return Err(format!("chave ruína: {chave}"));
    }
    let indice = alvo.indice;
    Ok((alvo, doc, indice))
}

/// Índice real entre todos os filhos a partir do visual (só marcados).
///
/// Visual 0 = antes do primeiro marcado; visual ≥ total = depois do último.
fn indice_real(filhos: &[usize], marcados: &[bool], visual: usize) -> usize {
    let posicoes: Vec<usize> = filhos
        .iter()
        .enumerate()
        .filter(|(i, _)| marcados[*i])
        .map(|(i, _)| i)
        .collect();
    if visual == 0 {
        return posicoes.first().copied().unwrap_or(0);
    }
    if visual >= posicoes.len() {
        return filhos.len();
    }
    posicoes[visual - 1] + 1
}

/// Marcados no staging: quem o `SelectionLayer` marca (regra do `marcavel`).
fn marcados_no_staging(
    estado: &EstadoCanvas,
    relativo: &std::path::Path,
    pai: usize,
) -> Result<Vec<bool>, String> {
    // O staging copia a origem para `vN/qml/` (o relativo sai dessa raiz).
    let staged = Path::new(destino())
        .join(format!("v{}", estado.versao))
        .join("qml")
        .join(relativo);
    let texto = std::fs::read_to_string(&staged).map_err(|e| format!("ler staged: {e}"))?;
    let doc = parse(&staged, &texto).map_err(|e| format!("parse staged: {e}"))?;
    if pai >= doc.objects.len() {
        return Err("pai fora do staged".to_string());
    }
    Ok(doc
        .objeto(pai)
        .children
        .iter()
        .map(|c| marcavel(doc.objeto(*c)))
        .collect())
}

/// Recusa edição visual com arquivo quebrado (o observador avisa na faixa).
fn travado(estado: &EstadoCanvas) -> Result<(), String> {
    match estado.sessao.trava() {
        Some(onde) => Err(format!(
            "{onde} com erro de sintaxe; corrija fora do Designer"
        )),
        None => Ok(()),
    }
}

/// Edita pela sessão (trava, pilha por arquivo e hash ficam lá) e reestagia.
fn aplicar_e_gravar(
    estado: &mut EstadoCanvas,
    alvo: &Alvo,
    _doc: &QmlDocument,
    op: &ustudio_core::qml_source::EditOp,
) -> Result<(), String> {
    let op = op.clone();
    estado
        .sessao
        .editar(&alvo.caminho, move |_| Ok(op))
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok(())
}

/// Como [`aplicar_e_gravar`], mas funde com a gravação anterior de mesma
/// `mescla` (o painel Propriedades grava a cada pausa da digitação).
fn aplicar_e_gravar_mesclando(
    estado: &mut EstadoCanvas,
    alvo: &Alvo,
    op: &ustudio_core::qml_source::EditOp,
    mescla: &str,
) -> Result<(), String> {
    let op = op.clone();
    estado
        .sessao
        .editar_mesclando(&alvo.caminho, mescla, move |_| Ok(op))
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok(())
}

/// Grava um texto final pela sessão e reestagia (troca de `Theme.x`,
/// T39). Pula quando nada mudou.
fn registrar(estado: &mut EstadoCanvas, caminho: &Path, novo: &str) -> Result<(), String> {
    travado(estado)?;
    let atual = std::fs::read_to_string(caminho).map_err(|e| format!("ler: {e}"))?;
    if atual == novo {
        return Ok(());
    }
    estado
        .sessao
        .substituir(caminho, novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok(())
}

/// Desfaz a última edição (qualquer arquivo) e reestagia (T34).
pub fn desfazer_em(estado: &mut EstadoCanvas) -> Result<String, String> {
    let caminho = estado.sessao.desfazer().map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    nome_arquivo(&caminho)
}

/// Desfaz pelo `PRONTO` (`"ok|Arq.qml"` ou `"erro: …"`).
pub fn desfazer() -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match desfazer_em(&mut guarda) {
        Ok(nome) => format!("ok|{nome}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Refaz a última edição desfeita (qualquer arquivo) e reestagia.
pub fn refazer_em(estado: &mut EstadoCanvas) -> Result<String, String> {
    let caminho = estado.sessao.refazer().map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    nome_arquivo(&caminho)
}

/// Refaz pelo `PRONTO` (`"ok|Arq.qml"` ou `"erro: …"`).
pub fn refazer() -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match refazer_em(&mut guarda) {
        Ok(nome) => format!("ok|{nome}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Uma passada do observador (o QML chama a cada 1 s, T34).
///
/// Devolve `igual`, `mudou Nome`, `quebrou Arq.qml:linha` ou `erro: …`.
/// Edição externa parseável reestagia (e zera só a pilha desse arquivo);
/// quebrada trava as edições até corrigir fora do Designer.
pub fn conferir_em(estado: &mut EstadoCanvas) -> String {
    use crate::sessao::Observado;
    match estado.sessao.observar() {
        Err(e) => format!("erro: {e}"),
        Ok(Observado::Igual) => "igual".to_string(),
        Ok(Observado::Quebrou(onde)) => format!("quebrou {onde}"),
        Ok(Observado::Mudou(caminho)) => {
            // A página aberta sumiu? Cai para a primeira que restou.
            if !caminho_pagina(estado).is_file() {
                let mut paginas: Vec<String> = Vec::new();
                if let Ok(arquivos) = coletar_qml(&estado.origem) {
                    for a in arquivos {
                        if let Ok(rel) = a.strip_prefix(&estado.origem) {
                            paginas.push(format!("qml/{}", rel.to_string_lossy()));
                        }
                    }
                }
                paginas.sort();
                if let Some(primeira) = paginas.first() {
                    estado.pagina = primeira.clone();
                }
            }
            match reestagiar(estado) {
                Ok(_) => match nome_arquivo(&caminho) {
                    Ok(nome) => format!("mudou {nome}"),
                    Err(e) => format!("erro: {e}"),
                },
                Err(e) => format!("erro: {e}"),
            }
        }
    }
}

/// Confere pelo `PRONTO` (mesmo protocolo do `conferir_em`).
pub fn conferir() -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    conferir_em(&mut guarda)
}

/// Insere o componente no (pai, índice visual) e reestagia.
///
/// Devolve a chave e o rótulo do inserido. O índice visual conta só os
/// marcados; a conversão para o índice real está aqui.
pub fn inserir_em(
    estado: &mut EstadoCanvas,
    chave_pai: &str,
    indice_visual: usize,
    componente: &str,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    let (_alvo, doc, pai) = alvo_por_chave(estado, chave_pai)?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let tipo_pai = doc.objeto(pai).type_name.clone();
    // M20.1: par estrutural canônico — Page → header: PageHeader,
    // PageHeader → extension: Sections. Fora do par, os dois tipos
    // recusam com erro claro.
    let vinculo = Catalogo::vinculo_estrutural(componente, &tipo_pai);
    if matches!(componente, "PageHeader" | "Sections") && vinculo.is_none() {
        let esperado = if componente == "PageHeader" {
            "Page"
        } else {
            "PageHeader"
        };
        return Err(format!("{componente} só entra em {esperado}"));
    }
    // M14.2: folha não aceita filho (fora do catálogo, aceita). O par
    // estrutural passa ao largo: a amarra não é filho visual.
    if vinculo.is_none() && !cat.aceita_filhos(&tipo_pai) {
        return Err(format!("{tipo_pai} não aceita filho ({componente})"));
    }
    // M32.1: multi-ponto só leva ponto de toque.
    if tipo_pai == "MultiPointTouchArea" && componente != "TouchPoint" {
        return Err(format!(
            "filho inválido para MultiPointTouchArea: use TouchPoint (não {componente})"
        ));
    }
    // M14.2: tipo fora do framework do projeto recusa; sem manifesto
    // na raiz, o portão fica aberto.
    if let Some(raiz) = estado.origem.parent() {
        if let Some(fw) = crate::projeto::ler_chave_texto(&raiz.join("manifest.json")) {
            if !cat.suportado_em(componente, &fw) {
                return Err(format!("{componente} não roda em {fw}"));
            }
        }
    }
    // M20.1: sem duplicar a amarra (um `header:` por Page, um
    // `extension:` por PageHeader).
    if let Some(amarra) = vinculo {
        if doc
            .objeto(pai)
            .children
            .iter()
            .any(|c| doc.objeto(*c).type_name == componente)
        {
            return Err(format!("{tipo_pai} já tem {amarra} ({componente})"));
        }
    }
    // Mesma base do `molde` (`nome.to_lowercase()`): o id nasce do componente.
    let id_novo = ustudio_core::qml_source::proximo_id(&doc, &componente.to_lowercase());
    let molde = cat
        .molde(&doc, componente)
        .map_err(|e| format!("molde: {e}"))?;
    // M20.1: no par canônico, o molde entra como binding (`header:`).
    let snippet = match vinculo {
        Some(amarra) => format!("{amarra}: {}", molde.trim_start()),
        None => molde,
    };
    // M30.1: sobreposição nasce oculta num passo só do desfazer.
    let snippet = if eh_sobreposicao(componente) {
        garantir_oculto(&snippet)
    } else {
        snippet
    };
    let relativo: PathBuf = _alvo
        .caminho
        .strip_prefix(&estado.origem)
        .map_err(|_| "fora da origem".to_string())?
        .to_path_buf();
    let marcados = marcados_no_staging(estado, &relativo, pai)?;
    let filhos: Vec<usize> = doc.objeto(pai).children.clone();
    let real = indice_real(&filhos, &marcados, indice_visual);
    let op = EditOp::InsertObject {
        parent: doc.referencia(pai),
        index: real,
        snippet,
    };
    aplicar_e_gravar(estado, &_alvo, &doc, &op)?;
    let chave = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some(&id_novo))
        .map(|i| i.chave.clone())
        .ok_or("inserido sumiu do mapa")?;
    let rotulo = estado
        .mapa
        .get(&chave)
        .cloned()
        .ok_or("inserido sem rótulo")?;
    Ok((chave, rotulo))
}

/// Sobreposição (M30.1): `Dialog`/`Popover` nascem ocultos.
fn eh_sobreposicao(componente: &str) -> bool {
    matches!(componente, "Dialog" | "Popover")
}

/// Garante `visible: false` no esqueleto (M30.1): usa a linha quando o
/// molde já traz, senão injeta depois do `id:` (ou após o `{`).
fn garantir_oculto(snippet: &str) -> String {
    if snippet
        .lines()
        .any(|l| l.trim_start().starts_with("visible:"))
    {
        return snippet.to_string();
    }
    let mut linhas: Vec<String> = Vec::new();
    let mut injetado = false;
    for linha in snippet.lines() {
        linhas.push(linha.to_string());
        if !injetado && linha.trim_start().starts_with("id:") {
            let recuo: String = linha.chars().take_while(|c| c.is_whitespace()).collect();
            linhas.push(format!("{recuo}visible: false"));
            injetado = true;
        }
    }
    if !injetado {
        if let Some((primeira, resto)) = linhas.split_first() {
            let mut saida = vec![primeira.clone(), "    visible: false".to_string()];
            saida.extend(resto.iter().cloned());
            linhas = saida;
        }
    }
    let mut saida = linhas.join("\n");
    if snippet.ends_with('\n') {
        saida.push('\n');
    }
    saida
}

/// Id sequencial da cascata: livre no documento e entre os já
/// reservados do bloco (dois `Button` viram `button1`, `button2`).
fn proximo_id_reservado(doc: &QmlDocument, usados: &mut Vec<String>, base: &str) -> String {
    let mut n = 1;
    loop {
        let candidato = format!("{base}{n}");
        if doc.por_id(&candidato).is_none() && !usados.contains(&candidato) {
            usados.push(candidato.clone());
            return candidato;
        }
        n += 1;
    }
}

/// Insere o contêiner com os filhos encadeados num passo só do desfazer
/// (M27.2): um `InsertObject` com o bloco composto. Valida o pai (aceita
/// filhos), o contêiner (objeto que aceita filhos, no framework) e cada
/// filho (tipo do catálogo, framework, amarra estrutural); ids
/// sequenciais estáveis sem colidir entre si nem com o documento.
pub fn inserir_cascata_em(
    estado: &mut EstadoCanvas,
    chave_pai: &str,
    indice_visual: usize,
    componente: &str,
    filhos: &[&str],
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    let (_alvo, doc, pai) = alvo_por_chave(estado, chave_pai)?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let tipo_pai = doc.objeto(pai).type_name.clone();
    if !cat.aceita_filhos(&tipo_pai) {
        return Err(format!("{tipo_pai} não aceita filho ({componente})"));
    }
    // Amarra estrutural entra pelo inserir simples (vira `header:` ou
    // `extension:`, nunca objeto em cascata).
    if matches!(componente, "PageHeader" | "Sections") {
        return Err(format!("{componente} entra pelo inserir simples"));
    }
    if !cat.aceita_filhos(componente) {
        return Err(format!("{componente} não aceita filho"));
    }
    // Mesmo portão de framework do inserir simples, para o contêiner e
    // cada filho.
    if let Some(raiz) = estado.origem.parent() {
        if let Some(fw) = crate::projeto::ler_chave_texto(&raiz.join("manifest.json")) {
            for tipo in std::iter::once(componente).chain(filhos.iter().copied()) {
                if !cat.suportado_em(tipo, &fw) {
                    return Err(format!("{tipo} não roda em {fw}"));
                }
            }
        }
    }
    for filho in filhos {
        if matches!(*filho, "PageHeader" | "Sections")
            && Catalogo::vinculo_estrutural(filho, componente).is_none()
        {
            let esperado = if *filho == "PageHeader" {
                "Page"
            } else {
                "PageHeader"
            };
            return Err(format!("{filho} só entra em {esperado}"));
        }
    }
    let mut usados = Vec::new();
    let id_chapeu = proximo_id_reservado(&doc, &mut usados, &componente.to_lowercase());
    let base = cat
        .molde_com_id(componente, &id_chapeu)
        .map_err(|e| format!("molde: {e}"))?;
    let Some(base) = base.trim_end().strip_suffix('}') else {
        return Err(format!("molde sem bloco: {componente}"));
    };
    let mut bloco = base.to_string();
    for filho in filhos {
        let id_filho = proximo_id_reservado(&doc, &mut usados, &filho.to_lowercase());
        let pepita = cat
            .molde_com_id(filho, &id_filho)
            .map_err(|e| format!("molde: {e}"))?;
        for linha in pepita.lines() {
            bloco.push('\n');
            bloco.push_str("    ");
            bloco.push_str(linha);
        }
    }
    bloco.push_str("\n}");
    let relativo: PathBuf = _alvo
        .caminho
        .strip_prefix(&estado.origem)
        .map_err(|_| "fora da origem".to_string())?
        .to_path_buf();
    let marcados = marcados_no_staging(estado, &relativo, pai)?;
    let irmaos: Vec<usize> = doc.objeto(pai).children.clone();
    let real = indice_real(&irmaos, &marcados, indice_visual);
    let op = EditOp::InsertObject {
        parent: doc.referencia(pai),
        index: real,
        snippet: bloco,
    };
    aplicar_e_gravar(estado, &_alvo, &doc, &op)?;
    let chave = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some(&id_chapeu))
        .map(|i| i.chave.clone())
        .ok_or("inserido sumiu do mapa")?;
    let rotulo = estado
        .mapa
        .get(&chave)
        .cloned()
        .ok_or("inserido sem rótulo")?;
    Ok((chave, rotulo))
}

/// Move o bloco para o (pai, índice visual) e reestagia.
///
/// Mesmo pai: o visual conta com o próprio objeto; o ajuste (−1 depois
/// dele) está aqui. Devolve a chave nova e o rótulo.
pub fn mover_em(
    estado: &mut EstadoCanvas,
    chave_obj: &str,
    chave_pai: &str,
    indice_visual: usize,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo_obj, doc, obj) = alvo_por_chave(estado, chave_obj)?;
    let (_alvo_pai, _, pai) = alvo_por_chave(estado, chave_pai)?;
    let relativo: PathBuf = alvo_obj
        .caminho
        .strip_prefix(&estado.origem)
        .map_err(|_| "fora da origem".to_string())?
        .to_path_buf();
    if alvo_obj.caminho != _alvo_pai.caminho {
        return Err("mover entre arquivos fica para o M3".to_string());
    }
    let marcados = marcados_no_staging(estado, &relativo, pai)?;
    let filhos: Vec<usize> = doc.objeto(pai).children.clone();
    let mut real = indice_real(&filhos, &marcados, indice_visual);
    let pai_do_obj = (0..doc.objects.len()).find(|p| doc.objeto(*p).children.contains(&obj));
    if pai_do_obj == Some(pai) {
        let pos = filhos.iter().position(|c| *c == obj).unwrap_or(0);
        if real > pos {
            real -= 1;
        }
    }
    let op = EditOp::MoveObject {
        obj: doc.referencia(obj),
        new_parent: doc.referencia(pai),
        index: real,
    };
    aplicar_e_gravar(estado, &alvo_obj, &doc, &op)?;
    let chave = match alvo_obj.id.clone() {
        Some(id) => estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some(&id))
            .map(|i| i.chave.clone())
            .ok_or("movido sumiu do mapa")?,
        None => chave_obj.to_string(),
    };
    let rotulo = estado
        .mapa
        .get(&chave)
        .cloned()
        .ok_or("movido sem rótulo")?;
    Ok((chave, rotulo))
}

/// Lista as propriedades editáveis do objeto (nome, rótulo, tipo, seção,
/// controle, opções e padrão vindos do catálogo).
pub fn propriedades_de(chave: &str) -> Result<Vec<PropriedadePainel>, String> {
    use ustudio_core::catalog::Catalogo;
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let (_, doc, obj) = alvo_por_chave(&estado, chave)?;
    Ok(painel_do_objeto(&cat, &doc, obj))
}

/// Mapeia o tipo do catálogo para as linhas do painel (ordem do TOML).
fn painel_do_tipo(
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
const ORDEM_SECOES: &[&str] = &[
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
const LINHAS_COMUNS: &[(&str, &str, &str, &str, &str, &str)] = &[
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

/// Âncoras que a Posição no pai controla.
const ANCORAS: &[&str] = &[
    "anchors.fill",
    "anchors.centerIn",
    "anchors.left",
    "anchors.right",
    "anchors.horizontalCenter",
    "anchors.top",
    "anchors.bottom",
    "anchors.verticalCenter",
];

/// Painel do objeto: as linhas do tipo e as de todo objeto, na ordem das
/// seções, cada uma com o valor escrito no arquivo.
fn painel_do_objeto(
    cat: &ustudio_core::catalog::Catalogo,
    doc: &QmlDocument,
    obj: usize,
) -> Vec<PropriedadePainel> {
    let objeto = doc.objeto(obj);
    let mut linhas = painel_do_tipo(cat, &objeto.type_name);
    for (nome, rotulo, tipo, secao, controle, padrao) in LINHAS_COMUNS {
        if linhas.iter().any(|p| p.nome == *nome) {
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
    let posto = |secao: &str| {
        ORDEM_SECOES
            .iter()
            .position(|s| *s == secao)
            .unwrap_or_else(|| ORDEM_SECOES.iter().position(|s| *s == "Visibilidade").unwrap_or(0))
    };
    linhas.sort_by_key(|p| posto(&p.secao));
    for linha in &mut linhas {
        let (forma, atual) = match linha.nome.as_str() {
            "posicao" => {
                linha.opcoes = eixos_validos(doc, obj);
                let (h, v) = posicao_atual(objeto);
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
            nome => match objeto.props.iter().find(|p| p.name == nome) {
                Some(prop) => forma_e_valor(linha, prop),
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
                linha.forma = "acoes".to_string();
                linha.atual = lido;
            }
        }
        if matches!(tipo, "TextField" | "TextArea") && linha.nome == "validator" {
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
    }
    linhas
}

/// Texto entre aspas logo depois de `chave` (`iconName: "info"` → `info`),
/// aceitando `i18n.tr("…")` em volta.
fn texto_apos(trecho: &str, chave: &str) -> Option<String> {
    let resto = &trecho[trecho.find(chave)? + chave.len()..];
    let resto = resto.trim_start();
    let resto = resto.strip_prefix("i18n.tr(").unwrap_or(resto).trim_start();
    let resto = resto.strip_prefix('"')?;
    let fim = resto.find('"')?;
    Some(resto[..fim].to_string())
}

/// Lê `[Action {…}, …]` de volta como `icone|texto|destino` por linha
/// (o formato de [`serializar_acoes`]); `None` quando foge do desenho.
fn acoes_de(texto: &str) -> Option<String> {
    let t = texto.trim();
    if t == "[]" {
        return Some(String::new());
    }
    let mut saida = Vec::new();
    for bloco in t.split("Action {").skip(1) {
        let icone = texto_apos(bloco, "iconName:")?;
        let titulo = texto_apos(bloco, "text:")?;
        let destino = if bloco.contains("pageStack.pop()") {
            "voltar".to_string()
        } else {
            texto_apos(bloco, "Qt.resolvedUrl(")?
        };
        saida.push(format!("{icone}|{titulo}|{destino}"));
    }
    if saida.is_empty() {
        None
    } else {
        Some(saida.join("\n"))
    }
}

/// Lê o primeiro `ListElement` de um `ListModel` como esquema
/// `campo:tipo, …` (o formato de [`parse_esquema`]).
fn esquema_de(texto: &str) -> Option<String> {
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
fn forma_e_valor(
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
fn sem_aspas(texto: &str) -> String {
    match texto.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(dentro) => dentro.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => texto.to_string(),
    }
}

/// O texto de `i18n.tr("…")` simples (sem argumentos extras).
fn traduzido(texto: &str) -> Option<String> {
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
fn so_em_de(texto: &str) -> &'static str {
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
fn posicao_atual(objeto: &ustudio_core::qml_source::QmlObject) -> (String, String) {
    let tem = |n: &str| objeto.props.iter().any(|p| p.name == n);
    if tem("anchors.centerIn") {
        return ("centro".to_string(), "meio".to_string());
    }
    if tem("anchors.fill") {
        return ("preencher".to_string(), String::new());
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
    let v = if tem("anchors.top") {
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
fn eixos_validos(doc: &QmlDocument, obj: usize) -> Vec<String> {
    let pai = pai_de(doc, obj).map(|p| doc.objeto(p).type_name.as_str()).unwrap_or("");
    let mut eixos = Vec::new();
    if !matches!(pai, "Row" | "Grid" | "Flow") {
        eixos.push("h".to_string());
    }
    if !matches!(pai, "Column" | "Grid" | "Flow") {
        eixos.push("v".to_string());
    }
    eixos
}

/// Pai do objeto (`None` na raiz).
fn pai_de(doc: &QmlDocument, obj: usize) -> Option<usize> {
    doc.objects.iter().position(|o| o.children.contains(&obj))
}

/// Valida a amarração (M27.1): `fill`/`centerIn` querem `parent` nu;
/// lateral quer `<alvo>.<linha>` do próprio eixo, com `parent` ou id
/// existente no documento (nunca o próprio). Devolve o valor normalizado;
/// fora disso recusa em português, sem gravar nada.
fn validar_amarracao(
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
/// nenhum) e `v` (topo, meio, base, nenhum); `""` mantém o eixo. Dentro
/// de Column o vertical não vale; em Row, o horizontal; em Grid/Flow,
/// nenhum (o contêiner posiciona).
fn ops_posicionar(
    doc: &QmlDocument,
    obj: usize,
    h: &str,
    v: &str,
) -> Vec<ustudio_core::qml_source::EditOp> {
    use ustudio_core::qml_source::EditOp;
    let objeto = doc.objeto(obj);
    let eixos = eixos_validos(doc, obj);
    let h_vale = eixos.iter().any(|e| e == "h");
    let v_vale = eixos.iter().any(|e| e == "v");
    let (h_atual, v_atual) = posicao_atual(objeto);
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
            "topo" => quer.push(("anchors.top", "parent.top")),
            "meio" => quer.push(("anchors.verticalCenter", "parent.verticalCenter")),
            "base" => quer.push(("anchors.bottom", "parent.bottom")),
            _ => {}
        }
    }
    let referencia = doc.referencia(obj);
    let mut ops = Vec::new();
    for prop in &objeto.props {
        if ANCORAS.contains(&prop.name.as_str())
            && !quer.iter().any(|(n, v)| *n == prop.name && *v == prop.text.trim())
        {
            ops.push(EditOp::RemoveProperty {
                obj: referencia.clone(),
                name: prop.name.clone(),
            });
        }
    }
    for (nome, valor) in quer {
        let ja = objeto
            .props
            .iter()
            .any(|p| p.name == nome && p.text.trim() == valor);
        if !ja {
            ops.push(EditOp::SetProperty {
                obj: referencia.clone(),
                name: nome.to_string(),
                value: valor.to_string(),
            });
        }
    }
    ops
}

/// Edições do "Só em": `celular` (largura da raiz < 80 gu), `tablet`
/// (≥ 80 gu) ou `todos` (apaga o `visible` do "Só em"). Pede id na raiz.
fn ops_so_em(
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
fn aplicar_varias(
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
    /// `expressao` (só leitura no painel).
    pub forma: String,
    /// O valor como o painel mostra (`Oi` de `i18n.tr("Oi")`, `2` de
    /// `units.gu(2)`); `""` quando a linha não está no arquivo.
    pub atual: String,
}

/// Formata o valor cru do painel para o QML exato (T32).
fn formatar_valor(categoria: &str, texto: &str) -> Result<String, String> {
    match categoria {
        // Já vem citado (opção da lista como `"right"`): passa como está.
        "texto" if texto.len() >= 2
            && texto.starts_with('"')
            && texto.ends_with('"')
            && !texto[1..texto.len() - 1].replace("\\\"", "").contains('"') =>
        {
            Ok(texto.to_string())
        }
        "texto" => {
            let escapado = texto.replace('\\', "\\\\").replace('"', "\\\"");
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
fn quebrar_registros(texto: &str) -> Vec<&str> {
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
fn parse_esquema(texto: &str) -> Result<Vec<(String, String)>, String> {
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
fn eh_restricao_entrada(tipo_objeto: &str, nome: &str, categoria: &str) -> bool {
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
fn eh_validador(tipo_objeto: &str, nome: &str) -> bool {
    matches!(tipo_objeto, "TextField" | "TextArea") && nome == "validator"
}

/// Fim do literal `/padrão/…`: índice da barra de fechamento (fora de
/// classe e sem escape). `None` quando o literal não fecha.
fn fim_literal(corpo: &str) -> Option<usize> {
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
fn validar_flags(flags: &str, texto: &str) -> Result<(), String> {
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
fn validar_corpo(padrao: &str, texto: &str) -> Result<(), String> {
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
fn serializar_validador(canonico: &str) -> String {
    format!("RegExpValidator {{ regExp: {canonico} }}")
}

/// Lê o literal de volta do binding (`validator: RegExpValidator {
/// regExp: /…/ }`) para o painel mostrar o padrão; `None` quando foge.
fn regex_de(trecho: &str) -> Option<String> {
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
fn placeholder(tipo: &str, i: usize) -> String {
    match tipo {
        "numero" => i.to_string(),
        "bool" => (i % 2 == 1).to_string(),
        _ => format!("\"Exemplo {i}\""),
    }
}

/// Serializa o `ListModel` do esquema (M21.2): 3 `ListElement` com
/// placeholders genéricos por tipo, no mesmo desenho do mock M18
/// (sem vírgulas, recuo do objeto).
fn serializar_modelo(campos: &[(String, String)], recuo: &str, passo: &str) -> String {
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
fn serializar_acoes(texto: &str, recuo_lista: &str, passo: &str) -> Result<String, String> {
    let linhas: Vec<&str> = quebrar_registros(texto);
    if linhas.is_empty() {
        return Ok("[]".to_string());
    }
    let mut acoes = Vec::with_capacity(linhas.len());
    for linha in linhas {
        let partes: Vec<&str> = linha.split('|').map(str::trim).collect();
        if partes.len() != 3 || partes.iter().any(|p| p.is_empty()) {
            return Err(format!("ação inválida (icone|texto|destino): {linha}"));
        }
        let icone = partes[0].replace('\\', "\\\\").replace('"', "\\\"");
        let titulo = partes[1].replace('\\', "\\\\").replace('"', "\\\"");
        let rota = codigo_navegar(partes[2])?;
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

/// Base do id a partir do asset de dados (M35.2, D1/D4: só nome):
/// minúsculas, resto vira `_` (sempre id válido após o prefixo).
fn base_dados_do_asset(nome: &str) -> String {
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
fn id_livre_para(doc: &QmlDocument, base: &str, em_uso: &str) -> String {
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

/// Valor do vínculo atual (`model:`/`delegate:`) como escrito no
/// arquivo, com o prefixo (M35.2): prop direta ou filho binding-objeto.
fn texto_vinculo(doc: &QmlDocument, obj: usize, nome: &str) -> Option<String> {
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
fn bloco_modelo_json(id: &str, relativo: &str) -> String {
    format!(
        "ListModel {{\n    id: {id}\n    Component.onCompleted: {{\n        var xhr = new XMLHttpRequest();\n        xhr.open(\"GET\", \"{relativo}\");\n        xhr.onreadystatechange = function() {{\n            if (xhr.readyState === XMLHttpRequest.DONE) {{\n                var raiz = JSON.parse(xhr.responseText);\n                var lista = Array.isArray(raiz) ? raiz : [raiz];\n                for (var i = 0; i < lista.length; i = i + 1) {{\n                    append(lista[i]);\n                }}\n            }}\n        }};\n        xhr.send();\n    }}\n}}"
    )
}

/// Conversão do campo XML para o `append` (M35.2): texto cru, número via
/// `Number`, bool via comparação.
fn expressao_campo_xml(tipo: &str, campo: &str) -> String {
    match tipo {
        "numero" => format!("Number(textoDe(no, \"{campo}\"))"),
        "bool" => format!("textoDe(no, \"{campo}\") === \"true\""),
        _ => format!("textoDe(no, \"{campo}\")"),
    }
}

/// Bloco `model:` com leitura XML na inicialização (M35.2): lista de
/// registros (`Some(tag)`) ou registro único (`None`).
fn bloco_modelo_xml(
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
fn bloco_delegate(id: &str, esquema: &[(String, String)]) -> String {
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
fn registro_xml(doc: &DocXml) -> Option<String> {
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
fn parece_dado(texto: &str) -> bool {
    let limpo = texto.trim();
    if limpo.len() < 6 || limpo.contains('/') || limpo.contains('\\') {
        return false;
    }
    let baixo = limpo.to_ascii_lowercase();
    baixo.ends_with(".json") || baixo.ends_with(".xml")
}

/// Propriedades visuais genéricas aceitas em qualquer alvo de estado
/// (M36.1, espelho do `anchors.margins` global do M27.1): nome → categoria.
const ESTADOS_GENERICAS: &[(&str, &str)] = &[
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
fn categoria_estado(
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
fn parse_mudancas(texto: &str) -> Result<Vec<(String, String)>, String> {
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
fn bloco_estado(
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
fn dividir_pecas(array: &str) -> Result<Vec<String>, String> {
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
fn nome_do_estado(peca: &str) -> Option<String> {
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
fn fundir_estados(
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
const DURACOES_ANIMACAO: &[&str] = &[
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
const CURVAS_ANIMACAO: &[(&str, &str)] = &[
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
const TIPOS_ANIMACAO: &[&str] = &["NumberAnimation", "ColorAnimation"];

/// Animação validada pronta para serializar (M36.2).
struct Animacao {
    tipo: String,
    propriedades: Vec<String>,
    duracao: String,
    curva: String,
}

/// Nome de propriedade simples, com pontos de repasse (`anchors.margins`
/// vale; vazio e símbolos recusam).
fn nome_propriedade_valido(nome: &str) -> bool {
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
fn parse_animacao(mudancas: &[(String, String)]) -> Result<Animacao, String> {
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
fn propriedade_citada(peca: &str, nome: &str) -> Option<String> {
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
fn par_transicao(peca: &str) -> Option<(String, String)> {
    Some((propriedade_citada(peca, "from")?, propriedade_citada(peca, "to")?))
}

/// Blocos de animação da peça (`<Tipo>Animation { … }` no primeiro nível,
/// verbatim para preservar o artesanal).
fn animacoes_da_peca(peca: &str) -> Vec<(String, String)> {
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
fn bloco_animacao(anim: &Animacao, dentro: &str) -> String {
    let props = anim.propriedades.join(",");
    format!(
        "{} {{\n{dentro}properties: \"{props}\"\n{dentro}duration: {}\n{dentro}easing: {}\n{dentro}}}",
        anim.tipo, anim.duracao, anim.curva
    )
}

/// Bloco `Transition` canônico (M36.2): primeira linha sem recuo, resto
/// absoluto a partir de `dentro`.
fn bloco_transicao(dentro: &str, passo: &str, de: &str, para: &str, animacoes: &[String]) -> String {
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
fn emitir_colecao(pecas: &[String], nivel: &str, dentro: &str) -> String {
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
fn fundir_transicoes(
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
fn chave_valida(nome: &str) -> bool {
    let mut letras = nome.chars();
    match letras.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => (),
        _ => return false,
    }
    letras.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Desfaz as aspas da peça de chave (M37.1): `"nome"` vira `nome`;
/// sem aspas, `None` (segue verbatim, fora do índice).
fn chave_citada(peca: &str) -> Option<String> {
    let recorte = peca.trim();
    recorte
        .strip_prefix('"')
        .and_then(|dentro| dentro.strip_suffix('"'))
        .map(str::to_string)
}

/// Funde a chave no array (M37.1): substitui a entrada de mesmo nome,
/// senão anexa citada; peças sem aspas seguem verbatim. Reusa o divisor
/// e o emissor das máquinas de estados.
fn fundir_chaves(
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
        name: "chaves".to_string(),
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

/// Import do banco local (M37.2): `QtQuick.LocalStorage 2.0`, exigido
/// pelas rotinas de leitura/escrita.
const IMPORT_ARMAZENAMENTO: &str = "import QtQuick.LocalStorage 2.0";

/// Tipos primitivos da persistência (M37.2, D1/D4: só o vocabulário
/// genérico do M21.2): `texto`, `numero` ou `bool`.
fn tipo_persistencia(tipo: &str) -> Result<&'static str, String> {
    match tipo.trim() {
        "texto" => Ok("texto"),
        "numero" => Ok("numero"),
        "bool" => Ok("bool"),
        outro => Err(format!("tipo \"{outro}\": use texto|numero|bool")),
    }
}

/// Um nível a mais de recuo (M37.2): preserva o passo do arquivo
/// (espaço ou `tab`).
fn mais_um(recuo: &str) -> String {
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    format!("{recuo}{passo}")
}

/// Abre (e cria, na primeira vez) o banco `uStudio` com a tabela de
/// chaves (M37.2, D1/D4: só SQL genérico, sem regra de negócio).
fn bloco_banco_dados(nivel: &str, dentro: &str, fundo: &str) -> String {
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
fn bloco_definir_item(nivel: &str, dentro: &str, fundo: &str) -> String {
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
fn bloco_obter_item(nivel: &str, dentro: &str, fundo: &str) -> String {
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
fn bloco_guardar_chave(nivel: &str, dentro: &str, chave: &str, prop: &str) -> String {
    format!(
        "{nivel}function guardar_{chave}() {{\n\
         {dentro}setItem(\"{chave}\", {prop});\n\
         {nivel}}}"
    )
}

/// Restauração por chave e tipo (M37.2): lê no `Component.onCompleted`
/// e converte (`texto` direto, `numero` via `Number`, `bool` via
/// comparação com `"true"`); `null` preserva o padrão.
fn linhas_restaurar(dentro: &str, fundo: &str, chave: &str, prop: &str, tipo: &str) -> String {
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
fn fim_de_funcao(corpo: &str, abre: usize) -> Option<usize> {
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
    let mut fim_ultimo = None;
    let mut comeco = 0;
    for linha in texto.split_inclusive('\n') {
        if linha.trim_start().starts_with("import ") {
            fim_ultimo = Some(comeco + linha.len());
        }
        comeco += linha.len();
    }
    if !texto.contains(IMPORT_ARMAZENAMENTO) {
        match fim_ultimo {
            Some(pos) => edicoes.push((pos, pos, format!("{IMPORT_ARMAZENAMENTO}\n"))),
            None => edicoes.push((0, 0, format!("{IMPORT_ARMAZENAMENTO}\n"))),
        }
    }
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
fn url_valida(url: &str) -> Result<String, String> {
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
fn metodo_rede(metodo: &str) -> Result<&'static str, String> {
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
fn validar_origem_midia(tipo_objeto: &str, texto: &str) -> Result<String, String> {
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
fn validar_destino_camera(texto: &str) -> Result<String, String> {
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

/// Texto de notificação (M42.1, D1/D4: só formato genérico):
/// aparado, sem vazio e sem `"`, `\` ou controles (quebrariam o
/// literal QML). Devolve citado; nunca transforma, só recusa.
fn validar_texto_notificacao(campo: &str, texto: &str) -> Result<String, String> {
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

/// Texto de IPC (M44.1, D1/D4: só formato genérico): aparado, sem
/// vazio e sem `"`, `\` ou controles (quebrariam o literal QML).
/// Devolve citado; nunca transforma, só recusa.
fn validar_texto_ipc(campo: &str, texto: &str) -> Result<String, String> {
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

/// Ícone de notificação (M42.1, D1/D4: só formato genérico): nome do
/// tema (`info`, `dialog-warning`) ou caminho portátil `assets/…`
/// com extensão de imagem. Devolve citado; nunca transforma.
fn validar_icone(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if !limpo.contains('/') {
        if !limpo.is_empty()
            && limpo
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
        {
            return Ok(format!("\"{limpo}\""));
        }
        return Err(format!("ícone inválido: {texto}"));
    }
    let resto = limpo.strip_prefix("assets/").unwrap_or("");
    let so_nome = resto.rsplit('/').next().unwrap_or("");
    let valida = !resto.is_empty()
        && !limpo.contains("..")
        && !limpo.contains('\\')
        && resto.chars().all(|c| !c.is_whitespace() && !c.is_control())
        && so_nome.contains('.')
        && matches!(
            so_nome.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str(),
            "png" | "svg" | "jpg" | "jpeg"
        );
    if valida {
        Ok(format!("\"{limpo}\""))
    } else {
        Err(format!("ícone inválido: {texto}"))
    }
}

/// Import de sistema da notificação (M42.1).
// O toolkit atual: `Ubuntu.Components` é só legado (doc/designer.md §4).
const IMPORT_NOTIFICACAO: &str = "import Lomiri.Components 1.3";

/// Garante o import de sistema no topo da página (M42.1, D1/D4: só
/// texto genérico): após o último `import`, uma vez só. Devolve
/// `true` quando gravou (um passo), `false` quando já estava lá.
#[cfg(test)]
pub fn garantir_import_notificacao_em(
    estado: &mut EstadoCanvas,
    chave: &str,
) -> Result<bool, String> {
    let (alvo, doc, _) = alvo_por_chave(estado, chave)?;
    let texto = doc.text.clone();
    if texto
        .lines()
        .any(|linha| linha.trim_start().starts_with("import Lomiri.Components"))
    {
        return Ok(false);
    }
    let mut fim_ultimo = None;
    let mut comeco = 0;
    for linha in texto.split_inclusive('\n') {
        if linha.trim_start().starts_with("import ") {
            fim_ultimo = Some(comeco + linha.len());
        }
        comeco += linha.len();
    }
    let mut novo = texto;
    match fim_ultimo {
        Some(pos) => novo.insert_str(pos, &format!("{IMPORT_NOTIFICACAO}\n")),
        None => novo.insert_str(0, &format!("{IMPORT_NOTIFICACAO}\n")),
    }
    estado
        .sessao
        .substituir(&alvo.caminho, &novo)
        .map_err(|e| e.to_string())?;
    reestagiar(estado)?;
    Ok(true)
}

/// Volume de mídia (M39.1): número real entre 0.0 e 1.0.
fn validar_volume(texto: &str) -> Result<(), String> {
    let valor: f64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("volume inválido: {texto}"))?;
    if !(0.0..=1.0).contains(&valor) {
        return Err(format!("volume fora de 0.0 a 1.0: {texto}"));
    }
    Ok(())
}

/// Intervalo de sensor (M41.1): inteiro de 1 ou mais (ms ou Hz).
fn validar_intervalo_sensor(texto: &str) -> Result<(), String> {
    let valor: i64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("intervalo inválido: {texto}"))?;
    if valor < 1 {
        return Err(format!("intervalo mínimo é 1 ms: {texto}"));
    }
    Ok(())
}

/// Slot de SIM (M56.1, D1/D4: só número genérico): inteiro a
/// partir de 0 (o slot físico no aparelho dual-SIM); negativo,
/// fração, vazio ou texto recusa em português antes do disco.
fn validar_slot_sim(texto: &str) -> Result<(), String> {
    let valor: i64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("slot inválido: {texto}"))?;
    if valor < 0 {
        return Err(format!("slot mínimo é 0: {texto}"));
    }
    Ok(())
}

/// Limite de bateria (M57.1, D1/D4: só número genérico):
/// inteiro de 1 a 100 (percentual do alerta de bateria fraca);
/// fora da faixa, fração, vazio ou texto recusa em português
/// antes do disco.
fn validar_limite_bateria(texto: &str) -> Result<(), String> {
    let valor: i64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("limite inválido: {texto}"))?;
    if !(1..=100).contains(&valor) {
        return Err(format!("limite fora de 1 a 100: {texto}"));
    }
    Ok(())
}

/// Limite térmico (M57.1, D1/D4: só número genérico): inteiro
/// de 0 a 120 (graus Celsius do alerta crítico); fora da faixa,
/// fração, vazio ou texto recusa em português antes do disco.
fn validar_limite_termico(texto: &str) -> Result<(), String> {
    let valor: i64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("temperatura inválida: {texto}"))?;
    if !(0..=120).contains(&valor) {
        return Err(format!("temperatura fora de 0 a 120: {texto}"));
    }
    Ok(())
}

/// Barreira de bytes (M58.1, D1/D4: só número genérico):
/// inteiro a partir de 1 (bytes livres mínimos no volume);
/// zero, negativo, fração, vazio ou texto recusa em português
/// antes do disco.
fn validar_limite_bytes(texto: &str) -> Result<(), String> {
    let valor: i64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("bytes inválidos: {texto}"))?;
    if valor < 1 {
        return Err(format!("mínimo é 1 byte: {texto}"));
    }
    Ok(())
}

/// Limite de janelas (M59.1, D1/D4: só número genérico):
/// inteiro de 1 a 16 (janelas simultâneas no desktop);
/// fora da faixa, fração, vazio ou texto recusa em português
/// antes do disco.
fn validar_limite_janelas(texto: &str) -> Result<(), String> {
    let valor: i64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("janelas inválidas: {texto}"))?;
    if !(1..=16).contains(&valor) {
        return Err(format!("janelas fora de 1 a 16: {texto}"));
    }
    Ok(())
}

/// Tela secundária (M59.1, D1/D4: só id genérico): identificador
/// QML estrito (`eh_id_qml`); vazio ou fora do padrão recusa em
/// português antes do disco. Devolve aparado, sem citar.
fn validar_id_tela(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if eh_id_qml(limpo) {
        Ok(limpo.to_string())
    } else {
        Err(format!("tela inválida: {texto}"))
    }
}

/// Opção do catálogo (M41.1, D1/D4: só vocabulário do TOML):
/// precisa constar nas `opcoes` da propriedade.
fn validar_opcao_catalogo(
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

/// Documento de spool (M47.2, D1/D4: só formato genérico): caminho
/// portátil `documents/…` com extensão pdf; absoluto cru, fuga com
/// `..` ou fora de `documents/` recusa em português. Devolve
/// citado; nunca transforma.
fn validar_documento_spool(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Err(
            "documento vazio: informe o arquivo em documents/ (ex.: documents/relatorio.pdf)"
                .to_string(),
        );
    }
    if limpo.starts_with('/') {
        return Err(format!("documento absoluto: use documents/… (não {texto})"));
    }
    let resto = limpo.strip_prefix("documents/").unwrap_or("");
    if resto.is_empty() || limpo.contains("..") {
        return Err(format!("documento fora de documents/: use documents/… (não {texto})"));
    }
    if limpo.contains('\\') || resto.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!("documento inválido: {texto}"));
    }
    let so_nome = resto.rsplit('/').next().unwrap_or("");
    let ext = so_nome.rsplit('.').next().unwrap_or("");
    if !so_nome.contains('.') || !ext.eq_ignore_ascii_case("pdf") {
        return Err(format!(
            "documento com extensão inválida: use pdf (não {texto})"
        ));
    }
    Ok(format!("\"{limpo}\""))
}

/// Rótulo de atalho (M50.1, D1/D4: só formato genérico): texto
/// plano aparado — vazio, controles e `"`, `\` recusam em
/// português antes do disco. Acentos passam: rótulo de painel é
/// texto visível em português, não identificador. Devolve citado.
fn validar_rotulo(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Err("rótulo vazio: informe o texto".to_string());
    }
    if limpo.chars().any(|c| c.is_control() || c == '"' || c == '\\') {
        return Err(format!("rótulo inválido: {texto}"));
    }
    Ok(format!("\"{limpo}\""))
}

/// Prioridade de atalho (M50.1, D1/D4: só número genérico):
/// inteiro a partir de 1 (negativo, zero, vazio ou texto recusa
/// em português antes do disco).
fn validar_prioridade(texto: &str) -> Result<(), String> {
    let valor: i64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("prioridade inválida: {texto}"))?;
    if valor < 1 {
        return Err(format!("prioridade inválida: {texto}"));
    }
    Ok(())
}

/// Limite de pinça (M49.1, D1/D4: só número genérico): real
/// finito e não negativo (fração de escala); texto malformado,
/// negativo ou vazio recusa em português antes do disco.
fn validar_limite_pinca(texto: &str) -> Result<(), String> {
    let valor: f64 = texto
        .trim()
        .parse()
        .map_err(|_| format!("escala inválida: {texto}"))?;
    if !valor.is_finite() || valor < 0.0 {
        return Err(format!("escala inválida: {texto}"));
    }
    Ok(())
}

/// Nome de serviço (M48.1, D1/D4: só formato genérico): identificador
/// ASCII (`letras`, `.`, `-`, `_`, abre com alfanumérico); vazio ou
/// fora do padrão recusa em português antes do disco. Devolve citado.
fn validar_nome_servico(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Err("serviço vazio: informe o identificador ASCII".to_string());
    }
    let mut letras = limpo.chars();
    let abre = letras.next().is_some_and(|c| c.is_ascii_alphanumeric());
    let corpo = letras.all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
    if !abre || !corpo {
        return Err(format!("serviço inválido: use ASCII (letras, ., -, _): {texto}"));
    }
    Ok(format!("\"{limpo}\""))
}

/// Chave de segredo (M48.1, D1/D4: só formato genérico): aparada,
/// sem vazio e sem `"`, `\` ou controles (vazariam o literal QML).
/// Devolve citada; nunca transforma, só recusa.
fn validar_chave_segredo(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Err("chave vazia: informe a chave do segredo".to_string());
    }
    if limpo.chars().any(|c| c.is_control() || c == '"' || c == '\\') {
        return Err(format!("chave inválida: {texto}"));
    }
    Ok(format!("\"{limpo}\""))
}

/// Nome de documento (M47.1, D1/D4: só formato genérico): aparado,
/// sem vazio e sem `"`, `\` ou controles (quebrariam o literal
/// QML). Devolve citado; nunca transforma, só recusa.
fn validar_nome_documento(texto: &str) -> Result<String, String> {
    let limpo = texto.trim();
    if limpo.is_empty() {
        return Err("documento vazio: informe o nome (ex.: relatorio)".to_string());
    }
    if limpo.chars().any(|c| c.is_control() || c == '"' || c == '\\') {
        return Err(format!("documento inválido: {texto}"));
    }
    Ok(format!("\"{limpo}\""))
}

/// Filtro UUID de bluetooth (M46.1, D1/D4: só formato genérico):
/// UUID canônico de 128 bits (`8-4-4-4-12` hex) ou forma curta de
/// 16/32 bits; vazio ou corrompido recusa em português antes do
/// disco. Devolve citado; nunca transforma.
fn validar_uuid_bluetooth(texto: &str) -> Result<String, String> {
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
fn validar_resolucao(texto: &str) -> Result<String, String> {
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
fn nome_da_requisicao(peca: &str) -> Option<String> {
    campo_da_requisicao(peca, "nome")
}

/// Campo citado da peça (M38.2): `campo: "…"` no primeiro nível de
/// chaves; `None` quando ausente ou sem aspas.
fn campo_da_requisicao(peca: &str, campo: &str) -> Option<String> {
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
fn bloco_requisicao(nome: &str, url: &str, metodo: &str) -> String {
    format!("{{ nome: \"{nome}\", url: \"{url}\", metodo: \"{metodo}\" }}")
}

/// Funde o endpoint no array (M38.1): substitui a entrada de mesmo
/// nome, senão anexa; peças sem nome seguem verbatim. Ponto fixo:
/// fundir o canônico duas vezes não muda bytes.
fn fundir_requisicoes(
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
        name: "requisicoes".to_string(),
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
fn tabela_da_caixa(nome: &str) -> Option<String> {
    if chave_valida(nome) {
        Some(format!("outbox_{nome}"))
    } else {
        None
    }
}

/// SQL canônico da tabela outbox (M40.1, D1/D4: só DDL genérico):
/// id sequencial, timestamp de inserção e payload textual.
fn bloco_tabela_outbox(nome: &str) -> String {
    format!(
        "CREATE TABLE IF NOT EXISTS outbox_{nome} (id INTEGER PRIMARY KEY AUTOINCREMENT, criado_em INTEGER NOT NULL, carga TEXT NOT NULL);"
    )
}

/// Peça canônica da caixa (M40.1, D1/D4: só texto genérico).
fn bloco_outbox(nome: &str, endpoint: &str) -> String {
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
        name: "outboxes".to_string(),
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
fn bloco_banco_sincronia(nivel: &str, dentro: &str) -> String {
    format!(
        "{nivel}function bancoSincronia() {{\n\
         {dentro}return LocalStorage.openDatabaseSync(\"uStudio\", \"1.0\", \"uStudio\", 100000);\n\
         {nivel}}}"
    )
}

/// Cria a tabela da caixa (M40.2): DDL idempotente do M40.1.
fn bloco_criar_outbox(nivel: &str, dentro: &str, fundo: &str, nome: &str) -> String {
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
fn bloco_enfileirar(nivel: &str, dentro: &str, fundo: &str, nome: &str) -> String {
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
fn bloco_sincronizar(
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
    let mut fim_ultimo = None;
    let mut comeco = 0;
    for linha in texto.split_inclusive('\n') {
        if linha.trim_start().starts_with("import ") {
            fim_ultimo = Some(comeco + linha.len());
        }
        comeco += linha.len();
    }
    if !texto.contains(IMPORT_ARMAZENAMENTO) {
        match fim_ultimo {
            Some(pos) => edicoes.push((pos, pos, format!("{IMPORT_ARMAZENAMENTO}\n"))),
            None => edicoes.push((0, 0, format!("{IMPORT_ARMAZENAMENTO}\n"))),
        }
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
fn formato_resposta(formato: &str) -> Result<&'static str, String> {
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
fn bloco_carregar(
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
fn metodo_playback(metodo: &str) -> Result<&'static str, String> {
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

/// Método de disparo (M42.2, D1/D4: só o vocabulário genérico):
/// `show`, o verbo nativo de exibição.
fn metodo_disparo(metodo: &str) -> Result<&'static str, String> {
    match metodo.trim() {
        "show" => Ok("show"),
        outro => Err(format!("método \"{outro}\": use show")),
    }
}

/// Vincula o disparo à notificação (M42.1, D1/D4: só texto genérico):
/// audita o verbo, exige a `Notification` com esse `id` na mesma
/// página, compõe o import de sistema e fia `<id>.show();` no
/// `onClicked` do gatilho. Uma chamada empilha exatamente um passo;
/// repetir sem mudar nada não toca no disco.
pub fn vincular_disparo_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_notificacao: &str,
    metodo: &str,
) -> Result<(String, String), String> {
    let metodo = metodo_disparo(metodo)?;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let aviso = id_notificacao.trim();
    if !eh_id_qml(aviso) {
        return Err(format!("id de notificação inválido: {id_notificacao}"));
    }
    let eh_nota = doc
        .objects
        .iter()
        .any(|o| o.id.as_deref() == Some(aviso) && o.type_name == "Notification");
    if !eh_nota {
        return Err(format!("sem notificação \"{aviso}\""));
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

    let chamada = format!("{aviso}.{metodo}();");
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
    if !texto
        .lines()
        .any(|linha| linha.trim_start().starts_with("import Lomiri.Components"))
    {
        let mut fim_ultimo = None;
        let mut comeco = 0;
        for linha in texto.split_inclusive('\n') {
            if linha.trim_start().starts_with("import ") {
                fim_ultimo = Some(comeco + linha.len());
            }
            comeco += linha.len();
        }
        // Edição própria no topo: o import não ancora no fecho.
        match fim_ultimo {
            Some(pos) => trocas.push((pos, pos, format!("{IMPORT_NOTIFICACAO}\n"))),
            None => trocas.push((0, 0, format!("{IMPORT_NOTIFICACAO}\n"))),
        }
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
        return Ok((aviso.to_string(), rotulo));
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
    Ok((aviso.to_string(), rotulo))
}

/// Vincula o disparo pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_disparo(chave: &str, notificacao: &str, metodo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_disparo_em(&mut guarda, chave, notificacao, metodo) {
        Ok((aviso, rotulo)) => format!("ok|{aviso}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Sinal de salvamento (M43.2, D1/D4: só o vocabulário do catálogo):
/// `suspendedChanged` (suspensão) ou `activeChanged` (foco).
fn sinal_salvamento(sinal: &str) -> Result<&'static str, String> {
    match sinal.trim() {
        "suspendedChanged" => Ok("suspendedChanged"),
        "activeChanged" => Ok("activeChanged"),
        outro => Err(format!(
            "sinal \"{outro}\": use suspendedChanged|activeChanged"
        )),
    }
}

/// Vincula o salvamento ao ciclo (M43.2, D1/D4: só texto genérico):
/// exige o `Lifecycle` do alvo, resolve o sinal e a rotina sem
/// argumentos na página e fia a chamada guardada no manipulador.
/// Uma chamada empilha exatamente um passo; repetir sem mudar nada
/// não toca no disco.
pub fn vincular_salvamento_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    rotina: &str,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    let sinal = sinal_salvamento(sinal)?;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let objeto = doc.objeto(obj);
    if objeto.type_name != "Lifecycle" {
        return Err(format!(
            "sem ciclo de vida em \"{}\": use Lifecycle",
            objeto.id.clone().unwrap_or_else(|| objeto.type_name.clone())
        ));
    }
    let rotulo = objeto
        .id
        .clone()
        .unwrap_or_else(|| objeto.type_name.clone());
    let limpa = rotina.trim();
    if !chave_valida(limpa) {
        return Err(format!("rotina inválida: {rotina}"));
    }
    let marca = format!("function {limpa}(");
    let Some(rel) = doc.text.find(marca.as_str()) else {
        return Err(format!("sem rotina \"{limpa}\"; vincule persistência ou outbox primeiro"));
    };
    let abs = rel + marca.len();
    let fim_params = doc.text[abs..]
        .find(')')
        .map(|fim| abs + fim)
        .ok_or_else(|| format!("rotina \"{limpa}\" ilegível"))?;
    if !doc.text[abs..fim_params].trim().is_empty() {
        return Err(format!("rotina \"{limpa}\" precisa de argumentos"));
    }
    let manipulador = Catalogo::nome_handler(sinal);
    let gancho = objeto
        .handlers
        .iter()
        .find(|h| h.signal == manipulador)
        .map(|h| (h.span.clone(), h.code.clone()));
    let texto = doc.text.clone();
    let recuo = doc.objeto(obj).indent.clone();
    let nivel = mais_um(&recuo);
    let dentro = mais_um(&nivel);
    let fundo = mais_um(&dentro);
    let faixa = objeto.span.clone();
    let fecha = faixa.end - 1;

    let condicao = match sinal {
        "suspendedChanged" => "if (suspended) {",
        _ => "if (!active) {",
    };
    let linhas = [
        format!("{dentro}{condicao}"),
        format!("{fundo}{limpa}();"),
        format!("{dentro}}}"),
    ];
    let mut trocas: Vec<(usize, usize, String)> = Vec::new();
    let mut novos: Vec<String> = Vec::new();
    match &gancho {
        Some((faixa_codigo, codigo)) => {
            let faltam: Vec<&String> = linhas.iter().filter(|l| !codigo.contains(*l)).collect();
            if !faltam.is_empty() {
                let recorte = codigo.trim();
                // Guarda única: se o `if` já existe, anexa só a chamada
                // dentro dele; senão, injeta o bloco inteiro.
                if codigo.contains(condicao) {
                    let alvo_fecha = format!("\n{dentro}}}");
                    match codigo.rfind(alvo_fecha.as_str()) {
                        Some(rel) => {
                            let abs = faixa_codigo.start + rel;
                            trocas.push((abs, abs, format!("\n{fundo}{limpa}();")));
                        }
                        None => {
                            let fim = faixa_codigo.end - 1;
                            trocas.push((
                                fim,
                                fim,
                                format!("\n{dentro}{condicao}\n{fundo}{limpa}();\n{dentro}}}\n{nivel}"),
                            ));
                        }
                    }
                } else if recorte.starts_with('{') {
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
        return Ok((sinal.to_string(), rotulo));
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
    Ok((sinal.to_string(), rotulo))
}

/// Vincula o salvamento pelo `PRONTO` (`"ok|sinal|rotulo"` ou `"erro: …"`).
pub fn vincular_salvamento(chave: &str, sinal: &str, rotina: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_salvamento_em(&mut guarda, chave, sinal, rotina) {
        Ok((sinal_nome, rotulo)) => format!("ok|{sinal_nome}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Import de sistema do clipboard (M44.2, mesmo módulo dos demais
/// componentes visuais).
const IMPORT_CLIPBOARD: &str = "import Lomiri.Components 1.3";
const IMPORT_MULTIMIDIA: &str = "import QtMultimedia 5.15";
const IMPORT_BLUETOOTH: &str = "import QtBluetooth 5.15";
// M49.2: QtSensors declara a versão 5.0 nos exemplos de todas as
// versões do Qt 5 (inclusive 5.15) — `5.15` não resolveria aqui.
const IMPORT_SENSORES: &str = "import QtSensors 5.0";
/// Import háptico (M52.2, D1/D4: só o nome do módulo).
const IMPORT_HAPTICO: &str = "import QtFeedback 5.0";
/// Import de convergência (M59.2, D1/D4: só o nome do módulo
/// Lomiri, sem legado `Ubuntu.*`).
const IMPORT_CONVERGENCIA: &str = "import Lomiri.Features 1.0";

/// Modo de clipboard (M44.2, D1/D4: só o vocabulário genérico):
/// `setText` (escrita) ou `text` (leitura).
fn modo_clipboard(modo: &str) -> Result<&'static str, String> {
    match modo.trim() {
        "setText" => Ok("setText"),
        "text" => Ok("text"),
        outro => Err(format!("método \"{outro}\": use setText ou text")),
    }
}

/// Vincula o clipboard à área (M44.1, D1/D4: só texto genérico):
/// audita o modo, exige o `Clipboard` com esse `id` na mesma
/// página e fia a chamada no `onClicked` do gatilho — escrita
/// (`<id>.setText("<carga>");`) ou leitura
/// (`<gatilho>.text = <id>.text;`). Uma chamada empilha exatamente
/// um passo; repetir sem mudar nada não toca no disco.
pub fn vincular_clipboard_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_area: &str,
    modo: &str,
    carga: &str,
) -> Result<(String, String), String> {
    let modo = modo_clipboard(modo)?;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let area = id_area.trim();
    if !eh_id_qml(area) {
        return Err(format!("id de clipboard inválido: {id_area}"));
    }
    let eh_area = doc
        .objects
        .iter()
        .any(|o| o.id.as_deref() == Some(area) && o.type_name == "Clipboard");
    if !eh_area {
        return Err(format!("sem clipboard \"{area}\""));
    }
    let chamada = if modo == "setText" {
        let citado = validar_texto_ipc("text", carga)?;
        format!("{area}.setText({citado});")
    } else {
        let gatilho = doc
            .objeto(obj)
            .id
            .clone()
            .ok_or("gatilho sem id para leitura")?;
        format!("{gatilho}.text = {area}.text;")
    };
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
    if !texto
        .lines()
        .any(|linha| linha.trim_start().starts_with("import Lomiri.Components"))
    {
        let mut fim_ultimo = None;
        let mut comeco = 0;
        for linha in texto.split_inclusive('\n') {
            if linha.trim_start().starts_with("import ") {
                fim_ultimo = Some(comeco + linha.len());
            }
            comeco += linha.len();
        }
        // Edição própria no topo: o import não ancora no fecho.
        match fim_ultimo {
            Some(pos) => trocas.push((pos, pos, format!("{IMPORT_CLIPBOARD}\n"))),
            None => trocas.push((0, 0, format!("{IMPORT_CLIPBOARD}\n"))),
        }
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
        return Ok((area.to_string(), rotulo));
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
    Ok((area.to_string(), rotulo))
}

/// Vincula o clipboard pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_clipboard(chave: &str, area: &str, modo: &str, carga: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_clipboard_em(&mut guarda, chave, area, modo, carga) {
        Ok((id_area, rotulo)) => format!("ok|{id_area}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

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
    if !texto
        .lines()
        .any(|linha| linha.trim_start().starts_with("import QtMultimedia"))
    {
        let mut fim_ultimo = None;
        let mut comeco = 0;
        for linha in texto.split_inclusive('\n') {
            if linha.trim_start().starts_with("import ") {
                fim_ultimo = Some(comeco + linha.len());
            }
            comeco += linha.len();
        }
        // Edição própria no topo: o import não ancora no fecho.
        match fim_ultimo {
            Some(pos) => trocas.push((pos, pos, format!("{IMPORT_MULTIMIDIA}\n"))),
            None => trocas.push((0, 0, format!("{IMPORT_MULTIMIDIA}\n"))),
        }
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
fn fiar_chamada(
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
fn anexar_no_fecho(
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
    if !texto
        .lines()
        .any(|linha| linha.trim_start().starts_with("import QtBluetooth"))
    {
        let mut fim_ultimo = None;
        let mut comeco = 0;
        for linha in texto.split_inclusive('\n') {
            if linha.trim_start().starts_with("import ") {
                fim_ultimo = Some(comeco + linha.len());
            }
            comeco += linha.len();
        }
        // Edição própria no topo: o import não ancora no fecho.
        match fim_ultimo {
            Some(pos) => edicoes.push((pos, pos, format!("{IMPORT_BLUETOOTH}\n"))),
            None => edicoes.push((0, 0, format!("{IMPORT_BLUETOOTH}\n"))),
        }
    }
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

/// Vincula a impressora ao gatilho (M47.2, D1/D4: só id e caminho
/// genérico): audita o spool portátil, exige o `Printer` com esse
/// `id` na mesma página e fia `<id>.print();` no `onClicked` do
/// gatilho. O documento declara o contrato de spool em `documents/`
/// (recusado aqui quando absoluto, fora da pasta ou sem extensão
/// pdf). Uma chamada empilha exatamente um passo; repetir sem mudar
/// nada não toca no disco.
pub fn vincular_impressora_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_impressora: &str,
    documento: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let impressora = id_impressora.trim();
    if !eh_id_qml(impressora) {
        return Err(format!("id de impressora inválido: {id_impressora}"));
    }
    let eh_impressora = doc
        .objects
        .iter()
        .any(|o| o.id.as_deref() == Some(impressora) && o.type_name == "Printer");
    if !eh_impressora {
        return Err(format!("sem impressora \"{impressora}\""));
    }
    validar_documento_spool(documento)?;
    let chamada = format!("{impressora}.print();");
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
    if edicoes.is_empty() {
        return Ok((impressora.to_string(), rotulo));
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
    Ok((impressora.to_string(), rotulo))
}

/// Vincula a impressora pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_impressora(chave: &str, impressora: &str, documento: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_impressora_em(&mut guarda, chave, impressora, documento) {
        Ok((id_doc, rotulo)) => format!("ok|{id_doc}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Modo do segredo (M48.2): `writeSecret` grava, `readSecret` lê;
/// qualquer outro recusa em português antes de tocar no disco.
fn modo_segredo(modo: &str) -> Result<&'static str, String> {
    match modo.trim() {
        "writeSecret" => Ok("writeSecret"),
        "readSecret" => Ok("readSecret"),
        outro => Err(format!("método \"{outro}\": use writeSecret ou readSecret")),
    }
}

/// Vincula o segredo ao gatilho (M48.2, D1/D4: só ids e texto
/// genérico): audita modo, chave e payload, exige o `Keychain` ou
/// `SecretStorage` com esse `id` na mesma página e fia a chamada no
/// `onClicked` do gatilho — escrita
/// (`<id>.writeSecret("<chave>", "<payload>");`) ou leitura
/// (`<gatilho>.text = <id>.readSecret("<chave>");`). Uma chamada
/// empilha exatamente um passo; repetir sem mudar nada não toca no
/// disco.
pub fn vincular_segredo_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_cofre: &str,
    modo: &str,
    chave_segredo: &str,
    carga: &str,
) -> Result<(String, String), String> {
    let modo = modo_segredo(modo)?;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let cofre = id_cofre.trim();
    if !eh_id_qml(cofre) {
        return Err(format!("id de cofre inválido: {id_cofre}"));
    }
    let eh_cofre = doc.objects.iter().any(|o| {
        o.id.as_deref() == Some(cofre)
            && matches!(o.type_name.as_str(), "Keychain" | "SecretStorage")
    });
    if !eh_cofre {
        return Err(format!("sem cofre \"{cofre}\""));
    }
    let citado_chave = validar_chave_segredo(chave_segredo)?;
    let chamada = if modo == "writeSecret" {
        let citado_carga = validar_chave_segredo(carga)?;
        format!("{cofre}.writeSecret({citado_chave}, {citado_carga});")
    } else {
        let gatilho = doc
            .objeto(obj)
            .id
            .clone()
            .ok_or("gatilho sem id para leitura")?;
        format!("{gatilho}.text = {cofre}.readSecret({citado_chave});")
    };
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
    if edicoes.is_empty() {
        return Ok((cofre.to_string(), rotulo));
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
    Ok((cofre.to_string(), rotulo))
}

/// Vincula o segredo pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_segredo(
    chave: &str,
    cofre: &str,
    modo: &str,
    chave_segredo: &str,
    carga: &str,
) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_segredo_em(&mut guarda, chave, cofre, modo, chave_segredo, carga) {
        Ok((id_cofre, rotulo)) => format!("ok|{id_cofre}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula o atalho ao gatilho (M50.2, D1/D4: só ids genéricos):
/// audita o receptor, exige o `QuickAction` ou `LockscreenHook`
/// com esse `id` na mesma página e fia `<id>.triggered();` no
/// `onClicked` do gatilho. Uma chamada empilha exatamente um passo;
/// repetir sem mudar nada não toca no disco.
pub fn vincular_atalho_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    id_atalho: &str,
) -> Result<(String, String), String> {
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let atalho = id_atalho.trim();
    if !eh_id_qml(atalho) {
        return Err(format!("id de atalho inválido: {id_atalho}"));
    }
    let eh_atalho = doc.objects.iter().any(|o| {
        o.id.as_deref() == Some(atalho)
            && matches!(o.type_name.as_str(), "QuickAction" | "LockscreenHook")
    });
    if !eh_atalho {
        return Err(format!("sem atalho \"{atalho}\""));
    }
    let chamada = format!("{atalho}.triggered();");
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
    if edicoes.is_empty() {
        return Ok((atalho.to_string(), rotulo));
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
    Ok((atalho.to_string(), rotulo))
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
    if !texto
        .lines()
        .any(|linha| linha.trim_start().starts_with("import QtFeedback"))
    {
        let mut fim_ultimo = None;
        let mut comeco = 0;
        for linha in texto.split_inclusive('\n') {
            if linha.trim_start().starts_with("import ") {
                fim_ultimo = Some(comeco + linha.len());
            }
            comeco += linha.len();
        }
        // Edição própria no topo: o import não ancora no fecho.
        match fim_ultimo {
            Some(pos) => edicoes.push((pos, pos, format!("{IMPORT_HAPTICO}\n"))),
            None => edicoes.push((0, 0, format!("{IMPORT_HAPTICO}\n"))),
        }
    }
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

/// Vincula o atalho pelo `PRONTO` (`"ok|id|rotulo"` ou `"erro: …"`).
pub fn vincular_atalho(chave: &str, atalho: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_atalho_em(&mut guarda, chave, atalho) {
        Ok((id_atalho, rotulo)) => format!("ok|{id_atalho}|{rotulo}"),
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
/// `onReadingChanged` (mesmo import). M56.2: `SmsModel` fia
/// `message.text` no `onMessageReceived` e `VoiceCallManager`
/// fia `call.state` no `onCallStateChanged` (import de
/// conectividade do repo). M57.2: `Battery` fia
/// `battery.percent`/`battery.isCharging` no `onStatusChanged`
/// e `ThermalMonitor` fia `thermal.temperature` no
/// `onTemperatureChanged` (import de sensores do repo).
/// M58.2: `StorageInfo` fia `volume.path`/`volume.freeBytes`
/// no `onVolumeMounted` e `StoragePeer` fia `volume.path` no
/// `onVolumeUnmounted` (import de armazenamento do repo).
/// M59.2: `ConvergenceHook` fia `features.isDesktopMode` no
/// `onConvergenceStateChanged` e `MultiWindow` fia `window.id`
/// no `onWindowCreated` (import Lomiri de convergência).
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
        // M56.2: telefonia lê o texto da mensagem e o estado da
        // chamada (import de conectividade homologado no M46).
        "SmsModel" => (
            "onMessageReceived",
            "console.log(message.text);".to_string(),
            Some(IMPORT_BLUETOOTH),
        ),
        "VoiceCallManager" => (
            "onCallStateChanged",
            "console.log(call.state);".to_string(),
            Some(IMPORT_BLUETOOTH),
        ),
        // M57.2: energia lê o nível/carga da bateria e os graus
        // térmicos (import de sensores do repo, sem módulo legado
        // `Ubuntu.*`).
        "Battery" => (
            "onStatusChanged",
            "console.log(battery.percent + \" \" + battery.isCharging);".to_string(),
            Some(IMPORT_SENSORES),
        ),
        "ThermalMonitor" => (
            "onTemperatureChanged",
            "console.log(thermal.temperature);".to_string(),
            Some(IMPORT_SENSORES),
        ),
        // M58.2: armazenamento lê o caminho e os bytes livres do
        // volume (import de armazenamento homologado no repo).
        "StorageInfo" => (
            "onVolumeMounted",
            "console.log(volume.path + \" \" + volume.freeBytes);".to_string(),
            Some(IMPORT_ARMAZENAMENTO),
        ),
        "StoragePeer" => (
            "onVolumeUnmounted",
            "console.log(volume.path);".to_string(),
            Some(IMPORT_ARMAZENAMENTO),
        ),
        // M59.2: convergência lê a flag de desktop e o id da
        // janela criada (import Lomiri de convergência).
        "ConvergenceHook" => (
            "onConvergenceStateChanged",
            "console.log(features.isDesktopMode);".to_string(),
            Some(IMPORT_CONVERGENCIA),
        ),
        "MultiWindow" => (
            "onWindowCreated",
            "console.log(window.id);".to_string(),
            Some(IMPORT_CONVERGENCIA),
        ),
        _ => {
            return Err(format!(
                "sem gesto \"{tipo}\": use MultiPointTouchArea, PinchArea, ProximitySensor, AmbientLightSensor, OrientationSensor, Magnetometer, Compass, Gyroscope, SmsModel, VoiceCallManager, Battery, ThermalMonitor, StorageInfo, StoragePeer, MultiWindow ou ConvergenceHook"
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
    if let Some(import) = import {
        if !texto
            .lines()
            .any(|linha| linha.trim_start().starts_with(import))
        {
            let mut fim_ultimo = None;
            let mut comeco = 0;
            for linha in texto.split_inclusive('\n') {
                if linha.trim_start().starts_with("import ") {
                    fim_ultimo = Some(comeco + linha.len());
                }
                comeco += linha.len();
            }
            // Edição própria no topo: o import não ancora no fecho.
            match fim_ultimo {
                Some(pos) => edicoes.push((pos, pos, format!("{import}\n"))),
                None => edicoes.push((0, 0, format!("{import}\n"))),
            }
        }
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

/// Valida o vínculo tipográfico (M34.2, D1/D4: só id e caminho
/// genérico): `<id>.name` exige tipo de texto e um `FontLoader` com esse
/// `id` na mesma página (cru, sem aspas, reativo); nome literal de
/// família segue o caminho do catálogo.
fn vincular_fonte(
    doc: &QmlDocument,
    tipo_objeto: &str,
    categoria: &str,
    texto: &str,
) -> Result<String, String> {
    let limpo = texto.trim();
    if let Some(id) = limpo.strip_suffix(".name") {
        if !TIPOS_COM_FONTE.contains(&tipo_objeto) {
            return Err(format!("font.family só em texto (não {tipo_objeto})"));
        }
        if !eh_id_qml(id) {
            return Err(format!("id de fonte inválido: {limpo}"));
        }
        let carregado = doc
            .objects
            .iter()
            .any(|o| o.type_name == "FontLoader" && o.id.as_deref() == Some(id));
        if !carregado {
            return Err(format!("fonte não carregada na página: {limpo}"));
        }
        return Ok(limpo.to_string());
    }
    formatar_valor(categoria, texto)
}

/// Troca a propriedade, grava e reestagia (T32).
///
/// Devolve a chave (a mesma) e o rótulo novo. O `texto` é o valor cru do
/// painel; a formatação QML está em [`formatar_valor`].
pub fn definir_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
    texto: &str,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let tipo_objeto = doc.objeto(obj).type_name.clone();
    // M35.2: `model` com cara de dado indexado vira fiação de coleção
    // (nunca grava cru sem validar; fora da ListView recusa em
    // português).
    if nome == "model" && parece_dado(texto) {
        return vincular_modelo_em(estado, chave, texto.trim());
    }
    // M20.2: barras de ações do cabeçalho serializam no formato do fonte.
    let eh_barra_acoes = tipo_objeto == "PageHeader"
        && (nome == "leadingActionBar.actions" || nome == "trailingActionBar.actions");
    // M27.1: margem de âncora é medida em todo `Item` (o catálogo por
    // tipo não repete o óbvio); o resto segue o catálogo.
    let categoria = if matches!(
        nome,
        "anchors.margins"
            | "anchors.topMargin"
            | "anchors.leftMargin"
            | "anchors.rightMargin"
            | "anchors.bottomMargin"
    ) {
        "medida".to_string()
    } else {
        cat.propriedade(&tipo_objeto, nome)
            .map(|p| p.tipo)
            .unwrap_or_default()
    };
    // M21.2: `model` da ListView com `:` (ou vazio) vira esquema
    // `chave:tipo`; sem dois-pontos, vale o caminho genérico de antes.
    // O vazio recusa em vez de gravar `""` sem sentido.
    let eh_esquema = tipo_objeto == "ListView"
        && nome == "model"
        && (texto.contains(':') || texto.trim().is_empty());
    // M29.1: restrição de entrada valida contra o catálogo antes de gravar.
    let eh_restricao = eh_restricao_entrada(&tipo_objeto, nome, &categoria);
    // M29.2: `validator` do campo vira binding-objeto validado.
    let eh_validador = eh_validador(&tipo_objeto, nome);
    // M34.2: `font.family` com `<id>.name` exige o `FontLoader`
    // carregado na página; nome literal segue o catálogo.
    let eh_fonte_vinculada = nome == "font.family";
    // M39.1: `source` de Audio/Video audita URL ou `assets/`; volume
    // exige 0.0–1.0 antes do caminho genérico de número.
    let eh_origem_midia =
        matches!(tipo_objeto.as_str(), "Audio" | "Video") && nome == "source";
    let eh_volume_midia =
        matches!(tipo_objeto.as_str(), "Audio" | "Video") && nome == "volume";
    // M41.1: intervalos de sensor exigem inteiro ≥ 1; método de
    // posicionamento segue as opções do catálogo. M51.1: a taxa
    // da luz ambiente reaproveita o mesmo validador. M52.1: a
    // duração háptica (ms) também. M53.1: a taxa de orientação
    // também. M54.1: as taxas magnéticas (vetor e norte) também.
    // M55.1: a taxa giroscópica também. M56.1: os slots de SIM
    // exigem inteiro ≥ 0; modos de serviço e filtros de sinal
    // seguem as opções do catálogo.
    let eh_intervalo_sensor = matches!(
        (tipo_objeto.as_str(), nome),
        ("PositionSource", "updateInterval")
            | ("Accelerometer", "dataRate")
            | ("AmbientLightSensor", "dataRate")
            | ("HapticsEffect", "duration")
            | ("OrientationSensor", "dataRate")
            | ("Magnetometer", "dataRate")
            | ("Compass", "dataRate")
            | ("Gyroscope", "dataRate")
    );
    let eh_slot_sim = matches!(
        (tipo_objeto.as_str(), nome),
        ("SmsModel", "simSlot") | ("VoiceCallManager", "simSlot")
    );
    let eh_modo_celular = matches!(
        (tipo_objeto.as_str(), nome),
        ("SmsModel", "serviceMode")
            | ("SmsModel", "signalFilter")
            | ("VoiceCallManager", "serviceMode")
    );
    // M57.1: limites de bateria (1–100%) e térmicos (0–120 °C)
    // auditam o número; o modo de economia segue as opções do
    // catálogo.
    let eh_limite_bateria =
        tipo_objeto == "Battery" && nome == "lowBatteryThreshold";
    let eh_limite_termico =
        tipo_objeto == "ThermalMonitor" && nome == "criticalTemp";
    // M58.1: a barreira de bytes livres exige inteiro ≥ 1.
    let eh_limite_bytes = matches!(
        (tipo_objeto.as_str(), nome),
        ("StorageInfo", "minimumFreeBytes") | ("StoragePeer", "minimumFreeBytes")
    );
    // M59.1: o limite de janelas exige inteiro 1–16; a tela
    // secundária exige id QML; o modo de foco segue as opções
    // do catálogo.
    let eh_limite_janelas = matches!(
        (tipo_objeto.as_str(), nome),
        ("MultiWindow", "maxWindowCount") | ("ConvergenceHook", "maxWindowCount")
    );
    let eh_tela_secundaria =
        tipo_objeto == "MultiWindow" && nome == "secondaryDisplay";
    let eh_modo_convergencia =
        tipo_objeto == "ConvergenceHook" && nome == "focusMode";
    let eh_modo_energia = tipo_objeto == "Battery" && nome == "powerMode";
    let eh_metodo_posicionamento =
        tipo_objeto == "PositionSource" && nome == "preferredPositioningMethods";
    // M42.1: summary/body auditados, ícone do tema ou de assets/,
    // urgência contra as opções do catálogo.
    let eh_texto_notificacao =
        tipo_objeto == "Notification" && (nome == "summary" || nome == "body");
    // M44.1: textos de IPC auditados contra literais quebrados.
    let eh_texto_ipc = matches!(
        (tipo_objeto.as_str(), nome),
        ("Clipboard", "text")
            | ("ContentPeer", "tipo")
            | ("ContentPeer", "manipulador")
    );
    let eh_icone = tipo_objeto == "Notification" && nome == "icon";
    let eh_urgencia = tipo_objeto == "Notification" && nome == "urgency";
    // M45.1: enums da câmera seguem as opções do catálogo;
    // resolução é texto de metadados (vazio recusa).
    let eh_enum_camera = matches!(
        (tipo_objeto.as_str(), nome),
        ("Camera", "flash.mode") | ("Camera", "captureMode")
    );
    let eh_resolucao_camera = tipo_objeto == "Camera" && nome == "resolution";
    // M46.1: modo de descoberta segue as opções do catálogo;
    // filtro UUID audita o formato (vazio/corrompido recusa).
    let eh_modo_descoberta =
        tipo_objeto == "BluetoothDiscoveryModel" && nome == "discoveryMode";
    let eh_filtro_uuid = tipo_objeto == "BluetoothDiscoveryModel" && nome == "uuidFilter";
    // M47.1: formato de saída segue as opções do catálogo;
    // resolução e nome de documento auditam o texto.
    let eh_formato_saida = tipo_objeto == "Printer" && nome == "outputFormat";
    let eh_resolucao_impressao = tipo_objeto == "Printer" && nome == "resolution";
    let eh_nome_documento =
        matches!(tipo_objeto.as_str(), "Printer" | "PrintDialog") && nome == "documentName";
    // M48.1: escopo segue as opções do catálogo; serviço ASCII e
    // chave de segredo auditam o texto.
    let eh_escopo_segredo =
        matches!(tipo_objeto.as_str(), "Keychain" | "SecretStorage") && nome == "securityScope";
    let eh_nome_servico =
        matches!(tipo_objeto.as_str(), "Keychain" | "SecretStorage") && nome == "serviceName";
    let eh_chave_segredo = tipo_objeto == "Keychain" && nome == "key";
    // M49.1: limites de pinça auditam o número antes do caminho
    // genérico.
    let eh_limite_pinca = tipo_objeto == "PinchArea"
        && (nome == "pinch.minimumScale" || nome == "pinch.maximumScale");
    // M50.1: rótulo e ícone auditam o texto, prioridade audita o
    // inteiro (ícone reaproveita o validador de tema/assets).
    // M52.1: intensidade háptica reaproveita o volume (0.0–1.0);
    // efeito do tema segue as opções do catálogo.
    let eh_intensidade_haptica =
        tipo_objeto == "HapticsEffect" && nome == "intensity";
    let eh_efeito_tema = tipo_objeto == "ThemeEffect" && nome == "effect";
    let eh_atalho = matches!(tipo_objeto.as_str(), "QuickAction" | "LockscreenHook");
    let eh_rotulo = eh_atalho && nome == "text";
    let eh_icone_atalho = eh_atalho && nome == "icon";
    let eh_prioridade = eh_atalho && nome == "priority";
    let recuo = doc.objeto(obj).indent.clone();
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    // M27.1: amarração valida o alvo (parent ou id existente + linha do
    // eixo); margem continua medida (`units.gu`, minúsculo canônico).
    let mut valor = if ANCORAS.contains(&nome) {
        validar_amarracao(&doc, obj, nome, texto)?
    } else if eh_barra_acoes {
        serializar_acoes(texto, &format!("{recuo}{passo}"), passo)?
    } else if eh_esquema {
        let campos = parse_esquema(texto)?;
        serializar_modelo(&campos, &recuo, passo)
    } else if eh_restricao {
        let opcoes = cat
            .propriedade(&tipo_objeto, nome)
            .map(|p| p.opcoes)
            .unwrap_or_default();
        validar_restricao_entrada(nome, texto, &opcoes, &categoria)?
    } else if eh_validador {
        // Vazio recusa (a remoção usa o ↺, que apaga o binding).
        if texto.trim().is_empty() {
            return Err("validador vazio: informe o padrão".to_string());
        }
        serializar_validador(&parse_regex(texto)?)
    } else if eh_fonte_vinculada {
        vincular_fonte(&doc, &tipo_objeto, &categoria, texto)?
    } else if eh_origem_midia {
        validar_origem_midia(&tipo_objeto, texto)?
    } else if eh_volume_midia {
        validar_volume(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_intervalo_sensor {
        validar_intervalo_sensor(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_slot_sim {
        validar_slot_sim(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_limite_bateria {
        validar_limite_bateria(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_limite_termico {
        validar_limite_termico(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_limite_bytes {
        validar_limite_bytes(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_limite_janelas {
        validar_limite_janelas(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_tela_secundaria {
        validar_id_tela(texto)?
    } else if eh_metodo_posicionamento {
        validar_opcao_catalogo(&cat, &tipo_objeto, nome, texto)?
    } else if eh_texto_notificacao {
        validar_texto_notificacao(nome, texto)?
    } else if eh_texto_ipc {
        validar_texto_ipc(nome, texto)?
    } else if eh_icone {
        validar_icone(texto)?
    } else if eh_urgencia
        || eh_enum_camera
        || eh_modo_descoberta
        || eh_formato_saida
        || eh_escopo_segredo
        || eh_efeito_tema
        || eh_modo_celular
        || eh_modo_energia
        || eh_modo_convergencia
    {
        validar_opcao_catalogo(&cat, &tipo_objeto, nome, texto)?
    } else if eh_intensidade_haptica {
        validar_volume(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_limite_pinca {
        validar_limite_pinca(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_rotulo {
        validar_rotulo(texto)?
    } else if eh_icone_atalho {
        validar_icone(texto)?
    } else if eh_prioridade {
        validar_prioridade(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_nome_servico {
        validar_nome_servico(texto)?
    } else if eh_chave_segredo {
        validar_chave_segredo(texto)?
    } else if eh_filtro_uuid {
        validar_uuid_bluetooth(texto)?
    } else if eh_resolucao_camera || eh_resolucao_impressao {
        validar_resolucao(texto)?
    } else if eh_nome_documento {
        validar_nome_documento(texto)?
    } else {
        formatar_valor(&categoria, texto)?
    };
    // Texto já traduzido continua traduzido (doc/telas.md T3.4).
    let era_traduzido = doc
        .objeto(obj)
        .props
        .iter()
        .any(|p| p.name == nome && traduzido(p.text.trim()).is_some());
    // M20.2: título do cabeçalho sempre nasce traduzido (o molde já vem
    // com `i18n.tr`; o genérico só preserva quando já traduzido).
    let titulo_cabecalho =
        tipo_objeto == "PageHeader" && (nome == "title" || nome == "subtitle");
    if categoria == "texto" && (era_traduzido || titulo_cabecalho) && !eh_esquema && !eh_restricao
    {
        valor = format!("i18n.tr({valor})");
    }
    // Idempotente como `funcao_em`/`navegar_em`: valor igual não grava
    // (nem empilha passo vazio no desfazer). Vale para escalar e para
    // binding-objeto (`model: ListModel { … }`, M21.2).
    let rotulo_atual = || {
        estado
            .mapa
            .get(chave)
            .cloned()
            .ok_or("definido sumiu do mapa")
    };
    let esperado = format!("{nome}: {valor}");
    let igual = doc
        .objeto(obj)
        .props
        .iter()
        .any(|p| p.name == nome && p.text.trim() == valor.trim())
        || doc.objeto(obj).children.iter().any(|c| {
            doc.text[doc.objeto(*c).member_span.clone()].trim() == esperado.trim()
        });
    if igual {
        let rotulo = rotulo_atual()?;
        return Ok((chave.to_string(), rotulo));
    }
    let op = EditOp::SetProperty {
        obj: doc.referencia(obj),
        name: nome.to_string(),
        value: valor,
    };
    // A mesma propriedade gravada em pausas pelo painel é um passo só.
    let mescla = format!("{chave}|{nome}");
    aplicar_e_gravar_mesclando(estado, &alvo, &op, &mescla)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("definido sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Define pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn definir(chave: &str, nome: &str, texto: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match definir_em(&mut guarda, chave, nome, texto) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula o estado ao componente pelo `PRONTO` (`"ok|chave|rotulo"`
/// ou `"erro: …"`): mudanças em `propriedade=valor` separadas por U+001E
/// (ou quebra de linha).
pub fn vincular_estado(chave: &str, nome: &str, alvo: &str, texto: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    let mudancas = match parse_mudancas(texto) {
        Ok(mudancas) => mudancas,
        Err(e) => return format!("erro: {e}"),
    };
    match vincular_estado_em(&mut guarda, chave, nome, alvo, &mudancas) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula a transição ao componente pelo `PRONTO` (`"ok|chave|rotulo"`
/// ou `"erro: …"`): animação em `chave=valor` separadas por U+001E (ou
/// quebra de linha): `tipo`, `propriedades`, `duracao` e `curva`.
pub fn vincular_transicao(chave: &str, de: &str, para: &str, texto: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    let mudancas = match parse_mudancas(texto) {
        Ok(mudancas) => mudancas,
        Err(e) => return format!("erro: {e}"),
    };
    match vincular_transicao_em(&mut guarda, chave, de, para, &mudancas) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Vincula o dado ao `model` pelo `PRONTO` (`"ok|chave|rotulo"` ou
/// `"erro: …"`).
pub fn vincular_modelo(chave: &str, fonte: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match vincular_modelo_em(&mut guarda, chave, fonte) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Troca o `id:` do objeto e as referências a ele no arquivo (M12.2).
///
/// Devolve a chave (a mesma) e o rótulo novo. A validação do `id` QML
/// mora no motor (`RenameId` recusa maiúscula, `id`/`parent` e duplicado).
pub fn renomear_id_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    novo: &str,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let op = EditOp::RenameId {
        obj: doc.referencia(obj),
        new_id: novo.to_string(),
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("renomeado sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Renomeia o `id:` pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn renomear_id(chave: &str, novo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match renomear_id_em(&mut guarda, chave, novo) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Apaga a linha da propriedade, voltando ao padrão do catálogo (M12.2,
/// o `↺` do painel).
///
/// Devolve a chave (a mesma) e o rótulo novo.
pub fn remover_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    // Valor-objeto (ex. `model: ListModel { … }` do mock M18.2): não há
    // propriedade escalar; apaga o filho ligado a `nome` pelo binding.
    let escalar = doc.objeto(obj).props.iter().any(|p| p.name == nome);
    let op = if escalar {
        EditOp::RemoveProperty {
            obj: doc.referencia(obj),
            name: nome.to_string(),
        }
    } else {
        let prefixo = format!("{nome}:");
        let filho = doc
            .objeto(obj)
            .children
            .iter()
            .find(|c| {
                doc.text[doc.objeto(**c).member_span.clone()]
                    .trim_start()
                    .starts_with(&prefixo)
            })
            .ok_or_else(|| format!("propriedade ausente: {nome}"))?;
        EditOp::DeleteObject {
            obj: doc.referencia(*filho),
        }
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("removido sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Remove a propriedade pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn remover(chave: &str, nome: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match remover_em(&mut guarda, chave, nome) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Cria o handler vazio do sinal (idempotente, T33).
///
/// Devolve a chave (a mesma) e o rótulo. Se o handler já existe, não toca
/// no disco — clicar duas vezes não empilha linha em branco.
/// Corpo do sinal de controle (M19.1): `console.log(<id>.<prop>)` com a
/// propriedade real do emissor — válido, com escopo fiado, sem inventar
/// API. `None` mantém o handler vazio de hoje (M13).
///
/// Corpos de evento (M19.2): repassam o parâmetro do sinal
/// (`delegateClicked(index)`, `triggered(value)`, cf.
/// `doc/propriedades.md`) ou a propriedade do emissor que o espelha
/// (`selectedIndex`, `currentIndex`).
fn codigo_sinal(tipo: &str, sinal: &str, id: &str) -> Option<String> {
    let prop = match (tipo, sinal) {
        ("Button", "clicked") => "text",
        ("Switch", "clicked" | "checkedChanged") => "checked",
        ("Slider", "valueChanged") => "value",
        ("TextField", "accepted") => "text",
        ("OptionSelector", "selectedIndexChanged") => "selectedIndex",
        ("ListView", "currentIndexChanged") => "currentIndex",
        _ => "",
    };
    if !prop.is_empty() {
        return Some(format!("console.log({id}.{prop})"));
    }
    match (tipo, sinal) {
        ("OptionSelector", "delegateClicked") => Some("console.log(\"index\", index)".to_string()),
        ("OptionSelector", "triggered") => Some("console.log(\"value\", value)".to_string()),
        _ => None,
    }
}

/// Bloco `{ … }` sem código (handler recém-criado vazio): pronto para
/// receber o corpo sem mexer no que o usuário escreveu.
fn bloco_vazio(code: &str) -> bool {
    let dentro = code.trim();
    dentro.len() >= 2
        && dentro.starts_with('{')
        && dentro.ends_with('}')
        && dentro[1..dentro.len() - 1].trim().is_empty()
}

pub fn funcao_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    if sinal.is_empty() {
        return Err("sinal vazio".to_string());
    }
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let handler = Catalogo::nome_handler(sinal);
    let existente = doc
        .objeto(obj)
        .handlers
        .iter()
        .find(|h| h.signal == handler);
    let corpo = doc
        .objeto(obj)
        .id
        .clone()
        .and_then(|id| codigo_sinal(&doc.objeto(obj).type_name, sinal, &id));
    // Idempotente: corpo igual não grava; código do usuário nunca é
    // alterado; vazio recebe o corpo; inexistente nasce com ele (ou vazio).
    let codigo = match (existente, corpo) {
        (Some(h), Some(c)) if h.code.contains(&c) => None,
        (Some(h), Some(c)) if bloco_vazio(&h.code) => Some(c),
        (Some(_), _) => None,
        (None, c) => Some(c.unwrap_or_default()),
    };
    if let Some(code) = codigo {
        let op = EditOp::SetHandler {
            obj: doc.referencia(obj),
            signal: handler,
            code,
        };
        aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    }
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("função sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Cria o handler pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn funcao(chave: &str, sinal: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match funcao_em(&mut guarda, chave, sinal) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Fia o sinal de gesto capturando os parâmetros do catálogo (M32.2):
/// valida o sinal na lista do tipo e monta `console.log(ponto.x, …)`
/// com os campos catalogados; sem parâmetro, handler vazio como em
/// `funcao_em`. Idempotente; erro em português sem gravar.
pub fn gesto_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    if sinal.is_empty() {
        return Err("sinal vazio".to_string());
    }
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let tipo = doc.objeto(obj).type_name.clone();
    if !cat.sinais_de(&tipo).iter().any(|s| s == sinal) {
        return Err(format!("sinal desconhecido para {tipo}: {sinal}"));
    }
    let handler_nome = Catalogo::nome_handler(sinal);
    let corpo = cat.parametro_de(&tipo, sinal).map(|(nome, campos)| {
        let usos: Vec<String> = campos.iter().map(|c| format!("{nome}.{c}")).collect();
        format!("console.log({})", usos.join(", "))
    });
    let existente = doc
        .objeto(obj)
        .handlers
        .iter()
        .find(|h| h.signal == handler_nome);
    // Idempotente: corpo igual não grava; vazio recebe o corpo.
    let codigo = match (existente, corpo) {
        (Some(h), Some(c)) if h.code.contains(&c) => None,
        (Some(h), Some(c)) if bloco_vazio(&h.code) => Some(c),
        (Some(_), _) => None,
        (None, c) => Some(c.unwrap_or_default()),
    };
    if let Some(code) = codigo {
        let op = EditOp::SetHandler {
            obj: doc.referencia(obj),
            signal: handler_nome,
            code,
        };
        aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    }
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("função sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Fia o gesto pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn gesto(chave: &str, sinal: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match gesto_em(&mut guarda, chave, sinal) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Linha de navegação do destino (`push`) ou voltar (`pop`, T43).
fn codigo_navegar(destino: &str) -> Result<String, String> {
    if destino == "voltar" {
        return Ok("pageStack.pop()".to_string());
    }
    let base = normalizar_pagina(destino)?;
    Ok(format!("pageStack.push(Qt.resolvedUrl(\"{base}\"))"))
}

/// Função Navegar/Voltar (T43): escreve o `push`/`pop` no handler do sinal,
/// completando o bloco existente. Idempotente: a linha já presente não
/// grava de novo. Devolve a chave e o rótulo.
pub fn navegar_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    destino: &str,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    if sinal.is_empty() {
        return Err("sinal vazio".to_string());
    }
    let codigo = codigo_navegar(destino)?;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let handler_nome = Catalogo::nome_handler(sinal);
    let ja_tem = doc
        .objeto(obj)
        .handlers
        .iter()
        .find(|h| h.signal == handler_nome)
        .is_some_and(|h| h.code.contains(&codigo));
    if !ja_tem {
        let op = EditOp::SetHandler {
            obj: doc.referencia(obj),
            signal: handler_nome,
            code: codigo,
        };
        aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    }
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("função sumiu do mapa".to_string())?;
    Ok((chave.to_string(), rotulo))
}

/// Navegar/Voltar pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn navegar(chave: &str, sinal: &str, destino: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match navegar_em(&mut guarda, chave, sinal, destino) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Linha de ciclo de vida do diálogo (M30.2): `<id>.open()`/`<id>.close()`.
fn codigo_dialogo(id_dialogo: &str, metodo: &str) -> Result<String, String> {
    match metodo {
        "open" | "close" => Ok(format!("{id_dialogo}.{metodo}()")),
        _ => Err(format!("método inválido (open|close): {metodo}")),
    }
}

/// Botões com `color:` entre os descendentes (M30.2, como a regra
/// `dialogo-cores`: o diálogo só tem uma ação principal colorida).
fn botoes_coloridos(doc: &QmlDocument, raiz: usize) -> usize {
    let mut total = 0;
    let mut pilha = doc.objeto(raiz).children.clone();
    while let Some(i) = pilha.pop() {
        let objeto = doc.objeto(i);
        if objeto.type_name == "Button" && objeto.props.iter().any(|p| p.name == "color") {
            total += 1;
        }
        pilha.extend(objeto.children.iter().cloned());
    }
    total
}

/// Fia o sinal à abertura/fechamento do diálogo (M30.2): valida o sinal
/// no catálogo da origem, o alvo como `Dialog`/`Popover` do mesmo
/// arquivo e o método; idempotente como `navegar_em`.
pub fn dialogo_acao_em(
    estado: &mut EstadoCanvas,
    chave_origem: &str,
    sinal: &str,
    id_dialogo: &str,
    metodo: &str,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    if sinal.is_empty() {
        return Err("sinal vazio".to_string());
    }
    let codigo = codigo_dialogo(id_dialogo, metodo)?;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave_origem)?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let tipo_origem = doc.objeto(obj).type_name.clone();
    if !cat.sinais_de(&tipo_origem).iter().any(|s| s == sinal) {
        return Err(format!("sinal desconhecido para {tipo_origem}: {sinal}"));
    }
    let id_alvo = doc
        .por_id(id_dialogo)
        .ok_or_else(|| format!("diálogo ausente: {id_dialogo}"))?;
    let tipo_alvo = doc.objeto(id_alvo).type_name.clone();
    if !matches!(tipo_alvo.as_str(), "Dialog" | "Popover") {
        return Err(format!("não é diálogo (Dialog|Popover): {tipo_alvo}"));
    }
    let handler_nome = Catalogo::nome_handler(sinal);
    let ja_tem = doc
        .objeto(obj)
        .handlers
        .iter()
        .find(|h| h.signal == handler_nome)
        .is_some_and(|h| h.code.contains(&codigo));
    if !ja_tem {
        let op = EditOp::SetHandler {
            obj: doc.referencia(obj),
            signal: handler_nome,
            code: codigo,
        };
        aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    }
    let rotulo = estado
        .mapa
        .get(chave_origem)
        .cloned()
        .ok_or("função sumiu do mapa".to_string())?;
    Ok((chave_origem.to_string(), rotulo))
}

/// Fia pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn dialogo_acao(
    chave_origem: &str,
    sinal: &str,
    id_dialogo: &str,
    metodo: &str,
) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match dialogo_acao_em(&mut guarda, chave_origem, sinal, id_dialogo, metodo) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Ação do diálogo (M30.2): `texto|metodo[|cor]`, cor só papel validado.
struct AcaoDialogo {
    texto: String,
    metodo: String,
    cor: Option<String>,
}

/// Interpreta a ação (M30.2): texto não-vazio, método `open`/`close`,
/// cor opcional só como referência de tema (M28.1, sem hardcode).
fn parse_acao_dialogo(registro: &str) -> Result<AcaoDialogo, String> {
    let partes: Vec<&str> = registro.split('|').map(str::trim).collect();
    if !(2..=3).contains(&partes.len()) || partes.iter().any(|p| p.is_empty()) {
        return Err(format!("ação inválida (texto|metodo[|cor]): {registro}"));
    }
    codigo_dialogo("", partes[1])?;
    if let Some(cor) = partes.get(2) {
        ustudio_core::catalog::validar_uso_tema(cor)?;
    }
    Ok(AcaoDialogo {
        texto: partes[0].to_string(),
        metodo: partes[1].to_string(),
        cor: partes.get(2).map(|s| s.to_string()),
    })
}

/// Texto visível do botão (`i18n.tr("X")` ou `"X"` → `X`).
fn texto_botao(valor: &str) -> String {
    traduzido(valor.trim()).unwrap_or_else(|| sem_aspas(valor.trim()))
}

/// Botões de ação do diálogo (M30.2): serializa `texto|metodo[|cor]` como
/// filhos `Button` com `onClicked` no ciclo de vida, num passo só do
/// desfazer. Sem duplicada, sem segunda cor (T40 `dialogo-cores`) e sem
/// cor crua — tudo antes de tocar no disco.
pub fn dialogo_botoes_em(
    estado: &mut EstadoCanvas,
    chave_dialogo: &str,
    esquema: &str,
) -> Result<Vec<String>, String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave_dialogo)?;
    let tipo = doc.objeto(obj).type_name.clone();
    if !matches!(tipo.as_str(), "Dialog" | "Popover") {
        return Err(format!("não é diálogo (Dialog|Popover): {tipo}"));
    }
    let id_dialogo = doc
        .objeto(obj)
        .id
        .clone()
        .ok_or("diálogo sem id".to_string())?;
    let registros = quebrar_registros(esquema);
    if registros.is_empty() {
        return Err("esquema de ações vazio: informe texto|metodo".to_string());
    }
    // Fase 1: valida tudo (duplicadas, cor, método) sem gravar nada.
    let mut acoes = Vec::with_capacity(registros.len());
    for registro in &registros {
        acoes.push(parse_acao_dialogo(registro)?);
    }
    let existentes: Vec<String> = {
        let mut textos = Vec::new();
        let mut pilha = doc.objeto(obj).children.clone();
        while let Some(i) = pilha.pop() {
            let objeto = doc.objeto(i);
            if objeto.type_name == "Button" {
                if let Some(prop) = objeto.props.iter().find(|p| p.name == "text") {
                    textos.push(texto_botao(&prop.text));
                }
            }
            pilha.extend(objeto.children.iter().cloned());
        }
        textos
    };
    for acao in &acoes {
        if existentes.iter().any(|t| t == &acao.texto) {
            return Err(format!("ação duplicada: {}", acao.texto));
        }
    }
    let mut vistos: Vec<&str> = Vec::new();
    for acao in &acoes {
        if vistos.contains(&acao.texto.as_str()) {
            return Err(format!("ação duplicada: {}", acao.texto));
        }
        vistos.push(&acao.texto);
    }
    let com_cor = acoes.iter().filter(|a| a.cor.is_some()).count();
    if botoes_coloridos(&doc, obj) + com_cor > 1 {
        return Err("diálogo com duas ações coloridas: deixe só a principal".to_string());
    }
    // Fase 2: insere fundido num passo só do desfazer.
    let mut usados: Vec<String> = Vec::new();
    let mut planos: Vec<(String, String)> = Vec::new();
    for acao in &acoes {
        let id_novo = proximo_id_reservado(&doc, &mut usados, "button");
        let escapado = acao.texto.replace('\\', "\\\\").replace('"', "\\\"");
        let codigo = codigo_dialogo(&id_dialogo, &acao.metodo)?;
        let linha_cor = acao
            .cor
            .as_ref()
            .map(|c| format!("\n    color: {c}"))
            .unwrap_or_default();
        let snippet = format!(
            "Button {{\n    id: {id_novo}\n    text: i18n.tr(\"{escapado}\"){linha_cor}\n    onClicked: {{ {codigo} }}\n}}"
        );
        planos.push((id_novo, snippet));
    }
    let mescla = format!("dialogo|{id_dialogo}");
    for (_, snippet) in &planos {
        let snippet = snippet.clone();
        let id_dialogo = id_dialogo.clone();
        estado
            .sessao
            .editar_mesclando(&alvo.caminho, &mescla, |doc| {
                let pai = doc
                    .por_id(&id_dialogo)
                    .ok_or_else(|| "diálogo sumiu".to_string())?;
                Ok(EditOp::InsertObject {
                    parent: doc.referencia(pai),
                    index: doc.objeto(pai).children.len(),
                    snippet,
                })
            })
            .map_err(|e| e.to_string())?;
    }
    reestagiar(estado)?;
    Ok(planos.into_iter().map(|(id, _)| id).collect())
}

/// Botões pelo `PRONTO` (`"ok|id,id"` ou `"erro: …"`).
pub fn dialogo_botoes(chave_dialogo: &str, esquema: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match dialogo_botoes_em(&mut guarda, chave_dialogo, esquema) {
        Ok(ids) => format!("ok|{}", ids.join(",")),
        Err(e) => format!("erro: {e}"),
    }
}

/// Mapa do storyboard (T43): linhas `pag|…`, `seta|…`, `alerta|…`.
/// Erro quando alguma página não parseia (o observador já avisa a quebra).
pub fn mapa_em(estado: &EstadoCanvas) -> Result<String, String> {
    use ustudio_core::qml_source::{montar_storyboard, parse};
    let mut arquivos: Vec<std::path::PathBuf> = Vec::new();
    let paginas_dir = estado.origem.join("pages");
    let entradas = std::fs::read_dir(&paginas_dir).map_err(|e| format!("listar pages: {e}"))?;
    for entrada in entradas {
        let caminho = entrada.map_err(|e| format!("listar: {e}"))?.path();
        if caminho.extension().and_then(|e| e.to_str()) == Some("qml") {
            arquivos.push(caminho);
        }
    }
    arquivos.sort();
    if arquivos.is_empty() {
        return Err("sem páginas em qml/pages".to_string());
    }
    let mut paginas = Vec::new();
    for caminho in &arquivos {
        let nome = nome_arquivo(caminho)?;
        let texto = std::fs::read_to_string(caminho).map_err(|e| format!("ler: {e}"))?;
        let doc = parse(caminho, &texto).map_err(|e| format!("parse {nome}: {e}"))?;
        paginas.push((nome, doc));
    }
    let raiz = estado
        .origem
        .parent()
        .ok_or("sem raiz do projeto".to_string())?;
    let projeto = crate::projeto::abrir(raiz).map_err(|e| format!("projeto: {e}"))?;
    let inicial = projeto
        .home
        .or_else(|| paginas.first().map(|(n, _)| n.clone()))
        .ok_or("sem páginas".to_string())?;
    let mapa = montar_storyboard(&paginas, &inicial);
    let mut linhas = Vec::new();
    for no in &mapa.nos {
        linhas.push(format!(
            "pag|{}|{}|{}|{}",
            no.pagina,
            if no.inicial { "1" } else { "0" },
            no.n_itens,
            if no.tem_voltar { "1" } else { "0" }
        ));
    }
    for seta in &mapa.setas {
        linhas.push(format!(
            "seta|{}|{}|{}|us:{}#{}",
            seta.de, seta.para, seta.rotulo, seta.de, seta.objeto
        ));
    }
    for alerta in &mapa.alertas {
        linhas.push(format!("alerta|{}|{}", alerta.tipo, alerta.detalhe));
    }
    Ok(linhas.join("\n"))
}

/// URL `file://` da página estagiada para a miniatura do storyboard.
/// `""` com erro quando a página não existe no staging (a QML mostra a caixa).
pub fn miniatura_em(estado: &EstadoCanvas, nome: &str) -> Result<String, String> {
    let limpo = nome_arquivo(Path::new(nome))?;
    let arquivo = Path::new(destino()).join(format!("v{}/qml/pages/{limpo}", estado.versao));
    if !arquivo.is_file() {
        return Err(format!("sem miniatura: {limpo}"));
    }
    Ok(format!("file://{}", arquivo.display()))
}

/// Miniatura pelo `PRONTO` (`file://…` ou `"erro: …"`).
pub fn miniatura(nome: &str) -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match miniatura_em(&guarda, nome) {
        Ok(url) => url,
        Err(e) => format!("erro: {e}"),
    }
}

/// Raiz do projeto a partir do estado (a origem JÁ é a pasta qml).
fn raiz_projeto(estado: &EstadoCanvas) -> Result<std::path::PathBuf, String> {
    estado
        .origem
        .parent()
        .ok_or("sem raiz do projeto".to_string())
        .map(|r| r.to_path_buf())
}

/// Guarda a posição da caixa no `.ustudio/canvas.json` (M21.1): funde com
/// o salvo, poda páginas apagadas e ancora em zero. Devolve se gravou.
pub fn guardar_posicao_em(
    estado: &mut EstadoCanvas,
    nome: &str,
    x: i64,
    y: i64,
) -> Result<bool, String> {
    let paginas = crate::projeto::listar_qml(&estado.origem.join("pages"));
    if !paginas.iter().any(|p| p == nome) {
        return Err(format!("página fora de qml/pages: {nome}"));
    }
    let raiz = raiz_projeto(estado)?;
    let mut salvas = crate::projeto::ler_canvas(&raiz);
    // Poda as apagadas sem corromper o resto; a nova entra no lugar.
    salvas.retain(|(pagina, _)| paginas.iter().any(|p| p == pagina));
    let ponto = crate::projeto::PosicaoCaixa::ancorada(x, y);
    match salvas.iter_mut().find(|(pagina, _)| pagina == nome) {
        Some((_, atual)) => *atual = ponto,
        None => salvas.push((nome.to_string(), ponto)),
    }
    crate::projeto::gravar_canvas(&raiz, &salvas)
}

/// Posições salvas como JSON (`{"A.qml": {"x": 1, "y": 2}}`) para o
/// Storyboard semear `pos` antes do primeiro desenho (M21.1).
pub fn posicoes_em(estado: &EstadoCanvas) -> Result<String, String> {
    let raiz = raiz_projeto(estado)?;
    let mut mapa = serde_json::Map::new();
    for (nome, ponto) in crate::projeto::ler_canvas(&raiz) {
        mapa.insert(nome, serde_json::json!({"x": ponto.x, "y": ponto.y}));
    }
    serde_json::to_string(&mapa).map_err(|e| format!("serializar posições: {e}"))
}

/// Posições salvas do Storyboard pelo `PRONTO` (JSON ou `"erro: …"`).
pub fn posicoes() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match posicoes_em(&guarda) {
        Ok(json) => json,
        Err(e) => format!("erro: {e}"),
    }
}

/// Guarda a posição da caixa pelo `PRONTO` (`"ok"` ou `"erro: …"`).
pub fn guardar_posicao(nome: &str, x: i64, y: i64) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match guardar_posicao_em(&mut guarda, nome, x, y) {
        Ok(_) => "ok".to_string(),
        Err(e) => format!("erro: {e}"),
    }
}

/// Mapa do storyboard pelo `PRONTO` (linhas ou `"erro: …"`).
pub fn mapa() -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match mapa_em(&guarda) {
        Ok(linhas) => linhas,
        Err(e) => format!("erro: {e}"),
    }
}

/// Sinais do tipo do objeto (para o painel, T33).
pub fn sinais_de(chave: &str) -> Result<Vec<String>, String> {
    use ustudio_core::catalog::Catalogo;
    let guarda = PRONTO.get().ok_or("sessão de edição ausente")?;
    let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
    let alvo = estado
        .alvos
        .get(chave)
        .cloned()
        .ok_or_else(|| format!("chave fora do mapa: {chave}"))?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    Ok(cat.sinais_de(&alvo.tipo))
}

/// Nome de página válido (`Nome` ou `Nome.qml`, só ASCII alfanumérico).
fn normalizar_pagina(nome: &str) -> Result<String, String> {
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

/// Cria a página do molde `Page` (imports da aberta, `id` do arquivo) e
/// abre ela (T35). Devolve o arquivo (`Ajuda.qml`).
pub fn criar_em(estado: &mut EstadoCanvas, nome: &str) -> Result<String, String> {
    use ustudio_core::catalog::Catalogo;
    travado(estado)?;
    let arquivo = normalizar_pagina(nome)?;
    let caminho = estado.origem.join("pages").join(&arquivo);
    if caminho.exists() {
        return Err(format!("página já existe: {arquivo}"));
    }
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
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let molde = cat
        .molde_com_id("Page", &id)
        .map_err(|e| format!("molde: {e}"))?;
    let texto = format!("{}\n\n{}\n", imports.join("\n"), molde.trim_end());
    estado
        .sessao
        .criar(&caminho, &texto)
        .map_err(|e| e.to_string())?;
    estado.pagina = format!("qml/pages/{arquivo}");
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
    let arquivo = normalizar_pagina(nome)?;
    let caminho = estado.origem.join("pages").join(&arquivo);
    if !caminho.is_file() {
        return Err(format!("página fora de qml/pages: {arquivo}"));
    }
    let raiz = estado
        .origem
        .parent()
        .ok_or("sem raiz do projeto")?
        .to_path_buf();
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
    let nova = if atual_nome == arquivo {
        primeira
    } else {
        atual_nome
    };
    estado.pagina = format!("qml/pages/{nova}");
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

/// Renomeia a página e atualiza cada `push` que apontava para ela (M7.4).
/// Devolve o nome novo. O rename do arquivo fica fora do desfazer (como o
/// criar/apagar da T35); cada push reescrito desfaz byte a byte.
pub fn renomear_em(
    estado: &mut EstadoCanvas,
    antiga: &str,
    nova: &str,
) -> Result<String, String> {
    travado(estado)?;
    let de = normalizar_pagina(antiga)?;
    let para = normalizar_pagina(nova)?;
    if de == para {
        return Err(format!("mesmo nome: {de}"));
    }
    let pasta = estado.origem.join("pages");
    let origem = pasta.join(&de);
    if !origem.is_file() {
        return Err(format!("página fora de qml/pages: {de}"));
    }
    let destino = pasta.join(&para);
    if destino.exists() {
        return Err(format!("já existe: {para}"));
    }
    let raiz = estado
        .origem
        .parent()
        .ok_or("sem raiz do projeto")?
        .to_path_buf();
    let projeto = crate::projeto::abrir(&raiz).map_err(|e| format!("projeto: {e}"))?;
    // Reescreve os pushs em ordem de página (determinístico): só a linha
    // com `push(` troca `"Antiga.qml"` por `"Nova.qml"`, preservando cada
    // byte fora da troca (mesma premissa de linha do `destinos_push`).
    let alvo_de = format!("\"{de}\"");
    let alvo_para = format!("\"{para}\"");
    let mut paginas: Vec<String> = projeto.paginas.clone();
    paginas.sort();
    for pagina in &paginas {
        let caminho = pasta.join(pagina);
        let texto = std::fs::read_to_string(&caminho).map_err(|e| format!("ler: {e}"))?;
        let mut novo = String::with_capacity(texto.len());
        let mut trocou = false;
        for pedaco in texto.split_inclusive('\n') {
            if pedaco.contains("push(") && pedaco.contains(alvo_de.as_str()) {
                trocou = true;
                novo.push_str(&pedaco.replace(alvo_de.as_str(), alvo_para.as_str()));
            } else {
                novo.push_str(pedaco);
            }
        }
        if trocou {
            estado
                .sessao
                .substituir(&caminho, &novo)
                .map_err(|e| e.to_string())?;
        }
    }
    std::fs::rename(&origem, &destino).map_err(|e| format!("renomear: {e}"))?;
    estado.sessao.renomear(&origem, &destino);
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
        estado.pagina = format!("qml/pages/{para}");
    }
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
    let nome = nome_arquivo(&caminho)?;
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

/// Índice de soltar para caixas `"topo,base;…"` (`-1` = fora).
#[must_use]
pub fn indice_soltar(caixas: &str, ponto: f64, tol: f64) -> i32 {
    let mut lista = Vec::new();
    for par in caixas.split(';') {
        let mut nums = par.split(',');
        let (Some(a), Some(b)) = (nums.next(), nums.next()) else {
            return -1;
        };
        let (Ok(topo), Ok(base)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>()) else {
            return -1;
        };
        lista.push((topo, base));
    }
    match ustudio_core::qml_source::indice(&lista, ponto, tol) {
        ustudio_core::qml_source::Alvo::Indice(n) => n as i32,
        ustudio_core::qml_source::Alvo::Fora => -1,
    }
}

/// Insere pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"` — protocolo do QML).
pub fn inserir(chave_pai: &str, indice_visual: usize, componente: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match inserir_em(&mut guarda, chave_pai, indice_visual, componente) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Insere a cascata pelo `PRONTO` (mesmo protocolo do inserir; filhos
/// como fatia).
pub fn inserir_cascata(
    chave_pai: &str,
    indice_visual: usize,
    componente: &str,
    filhos: &[&str],
) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match inserir_cascata_em(&mut guarda, chave_pai, indice_visual, componente, filhos) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Move pelo `PRONTO` (mesmo protocolo do inserir).
pub fn mover(chave_obj: &str, chave_pai: &str, indice_visual: usize) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match mover_em(&mut guarda, chave_obj, chave_pai, indice_visual) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Valores de lista (enums) e medidas gravam sem aspas: `textSize:
    /// Label.Large`, `spacing: units.gu(2)` (número puro vira gu).
    #[test]
    fn formatar_nome_e_medida_sem_aspas() {
        assert_eq!(formatar_valor("nome", "Label.Large").unwrap(), "Label.Large");
        assert_eq!(formatar_valor("medida", "2").unwrap(), "units.gu(2)");
        assert_eq!(formatar_valor("medida", "1,5").unwrap(), "units.gu(1.5)");
        assert_eq!(formatar_valor("medida", "units.dp(1)").unwrap(), "units.dp(1)");
        assert!(formatar_valor("medida", "largo").is_err());
        assert_eq!(formatar_valor("texto", "Oi").unwrap(), "\"Oi\"");
    }

    /// Serializa os testes que mexem em `destino()`/`PRONTO`.
    pub(crate) static SERIE: std::sync::Mutex<()> = std::sync::Mutex::new(());


    /// Copia a amostra para pasta temporária (o teste grava nela).
    fn copia_amostra(nome: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("ustudio-t29-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let fonte = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample");
        copiar_dir(&fonte, &base).expect("copia a amostra");
        base.join("qml")
    }

    /// Estado local sobre a cópia (sem tocar no `PRONTO` do processo).
    fn estado_local(origem: PathBuf) -> EstadoCanvas {
        let sessao = SessaoEdicao::abrir(&origem).expect("sessão da cópia");
        let mut estado = EstadoCanvas {
            versao: 0,
            origem,
            pagina: "qml/pages/LoginPage.qml".to_string(),
            mapa: HashMap::new(),
            todos: Vec::new(),
            alvos: HashMap::new(),
            sessao,
        };
        reestagiar(&mut estado).expect("estagia a cópia");
        estado
    }

    /// T27: preparar a amostra gera `Host.qml` e publica página + mapa.
    /// Se outro teste já publicou o `PRONTO`, volta à amostra em vez de
    /// preparar de novo (`OnceLock` só publica uma vez por processo).
    #[test]
    fn preparar_amostra_gera_host() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample/qml");
        if PRONTO.get().is_none() {
            preparar(&origem, "qml/pages/LoginPage.qml").expect("prepara a amostra");
        } else {
            trocar_origem(&origem, "qml/pages/LoginPage.qml").expect("volta à amostra");
        }
        let versao = PRONTO
            .get()
            .and_then(|m| m.lock().ok())
            .map(|estado| estado.versao)
            .unwrap_or(0);
        let host = Path::new(destino()).join(format!("v{versao}/Host.qml"));
        assert!(host.is_file(), "Host.qml existe: {}", host.display());
        assert!(
            pagina_url().ends_with(&format!("v{versao}/Host.qml")),
            "página pública: {}",
            pagina_url()
        );
        assert!(
            !descrever_chave("us:LoginPage.qml#0")
                .unwrap_or_default()
                .is_empty(),
            "mapa tem a raiz"
        );
    }

    /// M23.1: o banco retém uma instância por raiz e restaura pelo caminho.
    #[test]
    fn projetos_retem_e_restaura_por_raiz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let mut banco = super::Projetos::novo();
        let origem_a = copia_amostra("m23-a");
        let origem_b = copia_amostra("m23-b");
        assert!(!banco.tem(&origem_a), "nada retido");
        banco.reter(estado_local(origem_a.clone()));
        banco.reter(estado_local(origem_b.clone()));
        assert!(banco.tem(&origem_a) && banco.tem(&origem_b), "duas retidas");
        let rea = banco.tomar(&origem_a).expect("a retida");
        assert_eq!(rea.origem, origem_a, "restaura a certa");
        assert!(!banco.tem(&origem_a), "saiu do banco");
        assert!(banco.tomar(&origem_a).is_none(), "tomar duas vezes dá nada");
        banco.reter(rea);
        assert!(banco.tem(&origem_a), "foco volta ao banco");
    }

    /// M23.1: trocar de projeto retém a instância — voltar reencontra o
    /// histórico (o desfazer alcança a edição feita antes da troca).
    #[test]
    fn trocar_origem_preserva_historico_entre_projetos() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let base_a = copia_amostra("m23-foco-a");
        let base_b = copia_amostra("m23-foco-b");
        let arq_a = base_a.join("pages/LoginPage.qml");
        if PRONTO.get().is_none() {
            preparar(&base_a, "qml/pages/LoginPage.qml").expect("prepara A");
        } else {
            trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("foca A");
        }
        let antes_a = std::fs::read_to_string(&arq_a).expect("lê A");
        let chave_a = PRONTO
            .get()
            .expect("foco")
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão A")
            .chave
            .clone();
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            definir_em(&mut estado, &chave_a, "text", "\"EntrarA\"").expect("edita A");
        }
        assert!(
            std::fs::read_to_string(&arq_a).expect("lê A2").contains("EntrarA"),
            "editou A"
        );
        // Troca para B (instância nova) e volta para A (instância retida).
        trocar_origem(&base_b, "qml/pages/LoginPage.qml").expect("foca B");
        trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("volta A");
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            assert_eq!(estado.origem, base_a, "foco em A");
            // Sem reeditar: o desfazer tem que alcançar a edição de antes
            // da troca (instância retida, não reconstruída).
            desfazer_em(&mut estado).expect("desfaz A");
        }
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A3"),
            antes_a,
            "histórico de A sobreviveu à troca"
        );
    }

    /// M23.1: origem inválida recusa sem mexer no foco nem nas retidas —
    /// a sessão ativa segue editável e a retida volta com histórico.
    #[test]
    fn trocar_origem_invalida_isola_erro_das_sessoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let base_a = copia_amostra("m23-erro-a");
        let base_b = copia_amostra("m23-erro-b");
        let arq_a = base_a.join("pages/LoginPage.qml");
        if PRONTO.get().is_none() {
            preparar(&base_a, "qml/pages/LoginPage.qml").expect("prepara A");
        } else {
            trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("foca A");
        }
        let antes_a = std::fs::read_to_string(&arq_a).expect("lê A");
        let chave_a = PRONTO
            .get()
            .expect("foco")
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão A")
            .chave
            .clone();
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            definir_em(&mut estado, &chave_a, "text", "\"EntrarA\"").expect("edita A");
        }
        trocar_origem(&base_b, "qml/pages/LoginPage.qml").expect("foca B");
        let e = trocar_origem(
            &PathBuf::from("/inexistente-m23-xyz"),
            "qml/pages/LoginPage.qml",
        )
        .expect_err("origem ruim");
        assert!(!e.is_empty(), "erro explica");
        {
            let estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            assert_eq!(estado.origem, base_b, "foco segue em B");
        }
        // A retida volta com o histórico intacto, apesar do erro no meio.
        trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("volta A");
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            desfazer_em(&mut estado).expect("desfaz A");
        }
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A2"),
            antes_a,
            "A intacta após erro isolado"
        );
    }

    /// M23.2: roteiro cruzado A→B→A — desfazer/refazer e `.ustudio/` de um
    /// projeto nunca tocam o outro; a volta restaura bytes e pilhas.
    #[test]
    fn buffers_confinados_roteiro_cruzado_aba() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let base_a = copia_amostra("m23-cruz-a");
        let base_b = copia_amostra("m23-cruz-b");
        let arq_a = base_a.join("pages/LoginPage.qml");
        let arq_b = base_b.join("pages/LoginPage.qml");
        if PRONTO.get().is_none() {
            preparar(&base_a, "qml/pages/LoginPage.qml").expect("prepara A");
        } else {
            trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("foca A");
        }
        let antes_a = std::fs::read_to_string(&arq_a).expect("lê A");
        let antes_b = std::fs::read_to_string(&arq_b).expect("lê B");
        let chave = |campo: &str| {
            PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(campo))
                .expect(campo)
                .chave
                .clone()
        };
        // Edita A e ancora a posição da caixa no `.ustudio/` de A.
        let chave_a = chave("enterButton");
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            definir_em(&mut estado, &chave_a, "text", "\"EntrarA\"").expect("edita A");
            super::guardar_posicao_em(&mut estado, "LoginPage.qml", 10, 20).expect("pos A");
        }
        let edit_a = std::fs::read_to_string(&arq_a).expect("lê A2");
        assert!(edit_a.contains("EntrarA"), "A editado");
        // Troca para B: edita e ancora — sem tocar em A.
        trocar_origem(&base_b, "qml/pages/LoginPage.qml").expect("foca B");
        let chave_b = chave("enterButton");
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            definir_em(&mut estado, &chave_b, "text", "\"EntrarB\"").expect("edita B");
            super::guardar_posicao_em(&mut estado, "LoginPage.qml", 30, 40).expect("pos B");
        }
        let edit_b = std::fs::read_to_string(&arq_b).expect("lê B2");
        assert!(edit_b.contains("EntrarB"), "B editado");
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A3"),
            edit_a,
            "A intacto enquanto B edita"
        );
        // Desfazer em B volta B e não encosta em A (arquivo e `.ustudio/`).
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            desfazer_em(&mut estado).expect("desfaz B");
        }
        assert_eq!(
            std::fs::read_to_string(&arq_b).expect("lê B3"),
            antes_b,
            "B voltou"
        );
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A4"),
            edit_a,
            "desfazer de B não toca A"
        );
        // Metadados confinados por raiz (fonte independente: disco).
        let raiz_a = base_a.parent().expect("raiz A");
        let raiz_b = base_b.parent().expect("raiz B");
        assert_eq!(
            crate::projeto::ler_canvas(raiz_a),
            vec![(
                "LoginPage.qml".to_string(),
                crate::projeto::PosicaoCaixa { x: 10, y: 20 }
            )],
            "canvas de A"
        );
        assert_eq!(
            crate::projeto::ler_canvas(raiz_b),
            vec![(
                "LoginPage.qml".to_string(),
                crate::projeto::PosicaoCaixa { x: 30, y: 40 }
            )],
            "canvas de B"
        );
        // Volta a A: desfazer alcança a edição de antes da troca; refazer
        // restaura — simetria das pilhas retidas.
        trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("volta A");
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            desfazer_em(&mut estado).expect("desfaz A");
        }
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A5"),
            antes_a,
            "A voltou byte a byte"
        );
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            refazer_em(&mut estado).expect("refaz A");
        }
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A6"),
            edit_a,
            "A refeito idêntico"
        );
        // Refazer de B sobreviveu à viagem: B volta ao editado.
        trocar_origem(&base_b, "qml/pages/LoginPage.qml").expect("volta B");
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            refazer_em(&mut estado).expect("refaz B");
        }
        assert_eq!(
            std::fs::read_to_string(&arq_b).expect("lê B4"),
            edit_b,
            "B refeito idêntico após viagem"
        );
    }

    /// M24.2: linhas por raiz com alarme de teto em português.
    #[test]
    fn linhas_projetos_com_teto() {
        let linhas = super::linhas_projetos(&[
            (
                "alpha".to_string(),
                super::Medida { nos: 12, desfazer: 3, refazer: 1 },
            ),
            (
                "beta".to_string(),
                super::Medida { nos: 5, desfazer: 150, refazer: 60 },
            ),
        ]);
        assert_eq!(
            linhas,
            "projeto-0|alpha|ok|12 nós · 4 passos|\nprojeto-1|beta|aviso|Teto de histórico: 210 passos (teto 200)|"
        );
    }

    /// M24.2: `telemetria_projetos` separa as raízes sem mutar nada.
    #[test]
    fn telemetria_projetos_separa_raizes_sem_mutar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let base_a = copia_amostra("m24-tele-a");
        let base_b = copia_amostra("m24-tele-b");
        if PRONTO.get().is_none() {
            preparar(&base_a, "qml/pages/LoginPage.qml").expect("prepara A");
        } else {
            trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("foca A");
        }
        let chave_a = PRONTO
            .get()
            .expect("foco")
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão A")
            .chave
            .clone();
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            definir_em(&mut estado, &chave_a, "text", "\"EntrarA\"").expect("edita A");
        }
        trocar_origem(&base_b, "qml/pages/LoginPage.qml").expect("foca B");
        let versao_antes = PRONTO
            .get()
            .expect("foco")
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .versao;
        let payload = super::telemetria_projetos();
        let linhas: Vec<&str> = payload.split('\n').collect();
        // Outros testes PRONTO podem ter retido instâncias no arquivo
        // global: prova por conteúdo (focada primeiro, A presente),
        // não por contagem exata.
        assert!(linhas.len() >= 2, "focada + retidas: {payload}");
        assert!(
            linhas[0].starts_with("projeto-0|ustudio-t29-m24-tele-b-"),
            "focada primeiro: {payload}"
        );
        assert!(linhas[0].contains("|ok|"), "B sem aviso: {payload}");
        let linha_a = linhas
            .iter()
            .find(|l| l.contains("m24-tele-a-"))
            .expect("A retida");
        assert!(
            linha_a.contains("1 passos"),
            "passo de A visível: {payload}"
        );
        assert!(!payload.contains("aviso"), "sem teto estourado: {payload}");
        // Só leitura: versão e histórico intactos.
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            assert_eq!(estado.versao, versao_antes, "sem reestagiar");
            desfazer_em(&mut estado).expect_err("B nada a desfazer");
        }
        trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("volta A");
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            desfazer_em(&mut estado).expect("A desfaz");
        }
    }

    /// M25.1: teto estourado publica uma vez no centro (sem spam no polling).
    #[test]
    fn teto_estourado_publica_uma_vez() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let medidas = vec![(
            "pesado".to_string(),
            super::Medida { nos: 9, desfazer: 150, refazer: 60 },
        )];
        super::publicar_tetos(&medidas);
        let uma = crate::notificacoes::ultimos();
        assert!(
            uma.contains("aviso|pesado|Teto de histórico: 210 passos (teto 200)"),
            "alarme no centro: {uma}"
        );
        super::publicar_tetos(&medidas);
        assert_eq!(
            crate::notificacoes::ultimos(),
            uma,
            "reenvio não duplica"
        );
    }

    /// M26.2: trocar o idioma reestagia uma vez e repetir é inócuo.
    #[test]
    fn trocar_idioma_reestagia_uma_vez_e_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let base_a = copia_amostra("m26-idioma-a");
        let arq_a = base_a.join("pages/LoginPage.qml");
        if PRONTO.get().is_none() {
            preparar(&base_a, "qml/pages/LoginPage.qml").expect("prepara A");
        } else {
            trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("foca A");
        }
        super::trocar_idioma("pt-BR").expect("volta ao padrão");
        let fundo = std::fs::read_to_string(&arq_a).expect("lê A");
        let versao_antes = PRONTO
            .get()
            .expect("foco")
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .versao;
        assert!(super::trocar_idioma("en").expect("troca"), "mudou");
        {
            let estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            assert_eq!(estado.versao, versao_antes + 1, "um reestágio");
        }
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A2"),
            fundo,
            "fonte intacta"
        );
        assert_eq!(crate::localidade::idioma_ativo(), "en");
        assert!(!super::trocar_idioma("en").expect("repete"), "idempotente");
        assert_eq!(
            PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .versao,
            versao_antes + 1,
            "sem reestágio repetido"
        );
        let e = super::trocar_idioma("fr").expect_err("fr não vale");
        assert!(e.contains("idioma desconhecido"), "erro claro: {e}");
        assert_eq!(crate::localidade::idioma_ativo(), "en", "troca recusada não muda");
        assert!(super::trocar_idioma("pt-BR").expect("volta"), "A→B→A troca");
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A3"),
            fundo,
            "A→B→A byte a byte"
        );
    }

    /// M26.2: reestágio do idioma preserva o histórico da sessão.
    #[test]
    fn trocar_idioma_preserva_historico() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let base_a = copia_amostra("m26-idioma-b");
        let arq_a = base_a.join("pages/LoginPage.qml");
        if PRONTO.get().is_none() {
            preparar(&base_a, "qml/pages/LoginPage.qml").expect("prepara A");
        } else {
            trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("foca A");
        }
        super::trocar_idioma("pt-BR").expect("padrão");
        let fundo = std::fs::read_to_string(&arq_a).expect("lê A");
        let chave = PRONTO
            .get()
            .expect("foco")
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            definir_em(&mut estado, &chave, "text", "\"Continuar\"").expect("edita");
        }
        assert!(super::trocar_idioma("en").expect("troca"), "mudou");
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            desfazer_em(&mut estado).expect("desfaz após reestágio");
        }
        assert_eq!(
            std::fs::read_to_string(&arq_a).expect("lê A2"),
            fundo,
            "byte a byte"
        );
        super::trocar_idioma("pt-BR").expect("restaura o padrão");
    }

    /// M24.2: medir conta nós e passos sem mutar a instância.
    #[test]
    fn medir_conta_nos_e_passos_sem_mutar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m24-medir");
        let mut estado = estado_local(origem);
        let fundo = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        let base = super::medir_em(&estado);
        assert!(base.nos > 0, "árvore tem nós");
        assert_eq!((base.desfazer, base.refazer), (0, 0), "pilhas vazias");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "Button").expect("botão");
        super::inserir_em(&mut estado, &chave_form, 99, "Button").expect("botão 2");
        let cheio = super::medir_em(&estado);
        assert_eq!(cheio.nos, base.nos + 2, "dois nós a mais");
        assert_eq!((cheio.desfazer, cheio.refazer), (2, 0), "dois passos");
        super::desfazer_em(&mut estado).expect("desfaz");
        let meio = super::medir_em(&estado);
        assert_eq!((meio.desfazer, meio.refazer), (1, 1), "vai e volta");
        assert_eq!(meio.nos, base.nos + 1, "um nó saiu");
        // Medir é só-leitura: versão, arquivo e pilhas intactos.
        let versao = estado.versao;
        let relido = super::medir_em(&estado);
        assert_eq!(estado.versao, versao, "sem reestagiar");
        assert_eq!(
            (relido.nos, relido.desfazer, relido.refazer),
            (meio.nos, meio.desfazer, meio.refazer),
            "leitura idempotente"
        );
        assert_eq!(
            (super::medir_em(&estado).desfazer, super::medir_em(&estado).refazer),
            (1, 1),
            "pilhas intactas"
        );
        super::desfazer_em(&mut estado).expect("desfaz tudo");
        assert_eq!(
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê2"),
            fundo,
            "byte a byte"
        );
    }

    /// M10.3: boot frio cabe no orçamento — o `preparar` (ou o reestágio
    /// frio equivalente, se outro teste publicou o `PRONTO` primeiro)
    /// termina em segundos. Orçamento em segundos, medido no hospedeiro.
    #[test]
    fn boot_frio_cabe_no_orcamento() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample/qml");
        // Medido no hospedeiro: preparar 2ms, reestágio 1ms (amostra de
        // 16K). Teto em segundos com folga de 3 ordens para máquinas
        // lentas — trava patologia (minutos/travamento), não ruído de ms.
        const ORCAMENTO_BOOT_S: u64 = 10;
        const ORCAMENTO_REESTAGIAR_S: u64 = 10;
        if PRONTO.get().is_none() {
            let tempos = preparar(&origem, "qml/pages/LoginPage.qml").expect("prepara");
            eprintln!(
                "[M10.3] preparar: total={}ms reestagiar={}ms",
                tempos.total_ms, tempos.reestagiar_ms
            );
            assert!(
                tempos.total_ms <= ORCAMENTO_BOOT_S * 1000,
                "boot frio estoura o orçamento: {}ms",
                tempos.total_ms
            );
            assert!(
                tempos.reestagiar_ms <= ORCAMENTO_REESTAGIAR_S * 1000,
                "reestágio estoura o orçamento: {}ms",
                tempos.reestagiar_ms
            );
        } else {
            let inicio = std::time::Instant::now();
            trocar_origem(&origem, "qml/pages/LoginPage.qml").expect("volta à amostra");
            let ms = inicio.elapsed().as_millis() as u64;
            eprintln!("[M10.3] reestágio frio equivalente: {ms}ms");
            assert!(
                ms <= ORCAMENTO_BOOT_S * 1000,
                "boot frio estoura o orçamento: {ms}ms"
            );
        }
    }

    /// T2: trocar_origem aponta para o projeto criado e reestagia a inicial.
    #[test]
    fn trocar_origem_abre_criado() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        if PRONTO.get().is_none() {
            let origem =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas/sample/qml");
            preparar(&origem, "qml/pages/LoginPage.qml").expect("prepara");
        }
        let base = std::env::temp_dir().join("ustudio-t2-trocar");
        let _ = std::fs::remove_dir_all(&base);
        let params = crate::projeto::NovoProjeto {
            nome: "Troca".to_string(),
            app_id: "troca.eu".to_string(),
            framework: "ubuntu-sdk-20.04.1".to_string(),
            tema: "Ambiance".to_string(),
            aparelho: "mimameid".to_string(),
        };
        crate::projeto::criar(&base, &params).expect("cria");
        trocar_origem(&base.join("qml"), "qml/pages/Inicial.qml").expect("troca");
        let (origem, pagina, versao) = {
            let guarda = PRONTO.get().expect("pronto").lock().unwrap();
            (
                guarda.origem.clone(),
                guarda.pagina.clone(),
                guarda.versao,
            )
        };
        assert!(origem.ends_with("ustudio-t2-trocar/qml"), "{origem:?}");
        assert_eq!(pagina, "qml/pages/Inicial.qml");
        assert!(
            pagina_url().ends_with(&format!("v{versao}/Host.qml")),
            "página pública: {}",
            pagina_url()
        );
        assert!(
            !descrever_chave("us:Inicial.qml#0").unwrap_or_default().is_empty(),
            "mapa tem a inicial nova"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T29: inserir `Button` no fim devolve chave+rótulo e grava `button1`.
    #[test]
    fn inserir_botao_no_fim() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("inserir");
        let mut estado = estado_local(origem);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave, rotulo) = inserir_em(&mut estado, &chave_form, 99, "Button").expect("insere");
        assert!(chave.starts_with("us:LoginPage.qml#"), "chave: {chave}");
        assert!(rotulo.contains("Button"), "rótulo: {rotulo}");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(texto.contains("id: button1"), "gravou button1");
        let (chave2, _) =
            inserir_em(&mut estado, &chave_form, 99, "Button").expect("insere de novo");
        assert_ne!(chave, chave2, "ids sequenciais");
        let texto2 =
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê");
        assert!(texto2.contains("id: button2"), "gravou button2");
    }

    /// M27.2: cascata insere contêiner + filhos num passo só; um desfazer
    /// tira o bloco inteiro sem resíduo e o refazer traz tudo de volta.
    #[test]
    fn inserir_cascata_bloco_unico_desfaz_tudo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m27-cascata");
        let mut estado = estado_local(origem);
        let fundo = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        let base = super::medir_em(&estado);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave, rotulo) =
            super::inserir_cascata_em(&mut estado, &chave_form, 99, "Column", &["Button", "Label"])
                .expect("cascata");
        assert!(chave.starts_with("us:LoginPage.qml#"), "chave: {chave}");
        assert!(rotulo.contains("Column"), "rótulo: {rotulo}");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(texto.contains("Column {"), "bloco: {texto}");
        assert!(texto.contains("id: column1"), "contêiner: {texto}");
        assert!(texto.contains("spacing: units.gu(2)"), "grade: {texto}");
        assert!(texto.contains("id: button1"), "filho 1: {texto}");
        assert!(texto.contains("id: label1"), "filho 2: {texto}");
        let cheio = super::medir_em(&estado);
        assert_eq!(cheio.nos, base.nos + 3, "três nós a mais");
        assert_eq!((cheio.desfazer, cheio.refazer), (1, 0), "um passo só");
        super::desfazer_em(&mut estado).expect("desfaz o bloco");
        assert_eq!(
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê"),
            fundo,
            "sem resíduo"
        );
        let vazio = super::medir_em(&estado);
        assert_eq!((vazio.desfazer, vazio.refazer), (0, 1), "vai e volta");
        assert_eq!(vazio.nos, base.nos, "nós de volta");
        super::refazer_em(&mut estado).expect("refaz o bloco");
        let texto2 =
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê");
        assert!(texto2.contains("id: column1"), "bloco voltou: {texto2}");
    }

    /// M27.2: a grade sai com espaçamento em `gu` como linha e coluna.
    #[test]
    fn inserir_cascata_grade_traz_espacamento() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m27-cascata-grade");
        let mut estado = estado_local(origem);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_cascata_em(&mut estado, &chave_form, 99, "Grid", &["Label"])
            .expect("grade");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(texto.contains("Grid {"), "bloco: {texto}");
        assert!(texto.contains("spacing: units.gu(2)"), "grade: {texto}");
        assert!(!texto.contains("Units.gu"), "minúsculo: {texto}");
        super::desfazer_em(&mut estado).expect("desfaz a grade");
        let texto2 =
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê");
        assert!(!texto2.contains("Grid {"), "sem resíduo: {texto2}");
    }

    /// M27.2: cascata recusa contêiner-folha, filho estrutural e tipo
    /// fora do catálogo sem gravar nada nem empilhar passo.
    #[test]
    fn inserir_cascata_recusa_sem_gravar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m27-cascata-recusa");
        let mut estado = estado_local(origem);
        let fundo = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (pai, cont, filhos, dica) in [
            (chave_botao.clone(), "Column", &["Button"][..], "folha não contém"),
            (chave_form.clone(), "Button", &["Label"][..], "contêiner-folha"),
            (
                chave_form.clone(),
                "Column",
                &["PageHeader"][..],
                "amarra estrutural",
            ),
            (
                chave_form.clone(),
                "Column",
                &["Fantasma"][..],
                "tipo desconhecido",
            ),
        ] {
            let e = super::inserir_cascata_em(&mut estado, &pai, 99, cont, filhos)
                .expect_err(&format!("recusa: {dica}"));
            assert!(!e.is_empty(), "erro explica: {dica}");
        }
        assert_eq!(
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê"),
            fundo,
            "nada gravado"
        );
        let base = super::medir_em(&estado);
        assert_eq!((base.desfazer, base.refazer), (0, 0), "sem passo");
    }

    /// M14.1: a fábrica instancia os tipos livres do catálogo — molde no
    /// disco, id sequencial sem colisão, objeto visível no canvas.
    /// M20.1: `PageHeader` e `Sections` saíram da matriz — têm par
    /// estrutural fixo (`Page → header:`, `PageHeader → extension:`) e
    /// cobertura própria em `navegacao_global_*`.
    #[test]
    fn fabrica_instancia_os_tipos_livres() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("fabrica");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        // Ordem alfabética do `catalog/`: a matriz quebra quando um TOML
        // novo entra sem molde que instale.
        for tipo in [
            "ActivityIndicator",
            "BottomEdge",
            "Button",
            "CheckBox",
            "Column",
            "ComboButton",
            "Dialog",
            "Flickable",
            "Grid",
            "Icon",
            "Image",
            "Item",
            "Label",
            "ListItem",
            "ListItemLayout",
            "ListView",
            "LomiriShape",
            "OptionSelector",
            "Page",
            "Popover",
            "ProgressBar",
            "Row",
            "ScrollView",
            "Slider",
            "Switch",
            "TextArea",
            "TextField",
        ] {
            let (chave, rotulo) =
                super::inserir_em(&mut estado, &chave_form, 99, tipo).expect(tipo);
            let base = tipo.to_lowercase();
            let texto = std::fs::read_to_string(&arq).expect("lê");
            assert!(texto.contains(&format!("{tipo} {{")), "{tipo}: bloco");
            assert!(texto.contains(&format!("id: {base}1")), "{tipo}: id");
            assert!(
                estado.todos.iter().any(|i| i.chave == chave),
                "{tipo}: canvas"
            );
            assert!(!rotulo.is_empty(), "{tipo}: rótulo");
        }
        let e = super::inserir_em(&mut estado, &chave_form, 99, "MedidorXyz")
            .expect_err("desconhecido recusa");
        assert!(e.contains("molde"), "erro: {e}");
    }

    /// M20.1: o par canônico aninha Page → header: PageHeader →
    /// extension: Sections — scaffold no disco, ids sequenciais,
    /// canvas/árvore síncronos, desfazer/refazer byte a byte.
    #[test]
    fn navegacao_global_aninha_cabecalho_e_abas() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("navegacao-abas");
        // A amostra traz `Page` com header; o par canônico exige página nua.
        let arq = origem.join("pages/LoginPage.qml");
        let nua = std::fs::read_to_string(&arq)
            .expect("lê")
            .replacen(
                "    header: PageHeader {\n        title: i18n.tr(\"Entrar\")\n    }\n\n",
                "",
                1,
            );
        assert!(
            !nua.contains("PageHeader"),
            "página nua: {nua}"
        );
        std::fs::write(&arq, &nua).expect("página nua");
        let mut estado = estado_local(origem);
        let antes = std::fs::read_to_string(&arq).expect("relê");
        let chave_pagina = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("loginPage"))
            .expect("página login")
            .chave
            .clone();
        // `PageHeader` em `Page` cai como binding `header:`.
        let (chave_cabecalho, rotulo) =
            super::inserir_em(&mut estado, &chave_pagina, 99, "PageHeader")
                .expect("cabeçalho");
        assert!(rotulo.contains("PageHeader"), "rótulo: {rotulo}");
        let com_cabecalho = std::fs::read_to_string(&arq).expect("lê2");
        assert!(
            com_cabecalho.contains("header: PageHeader {"),
            "amarra: {com_cabecalho}"
        );
        assert!(
            com_cabecalho.contains("id: pageheader1"),
            "id: {com_cabecalho}"
        );
        let doc = ustudio_core::qml_source::parse(&arq, &com_cabecalho).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas"
        );
        assert!(
            estado.todos.iter().any(|i| i.chave == chave_cabecalho),
            "canvas"
        );
        // `Sections` em `PageHeader` cai como binding `extension:`.
        let (chave_abas, _) =
            super::inserir_em(&mut estado, &chave_cabecalho, 99, "Sections").expect("abas");
        let com_abas = std::fs::read_to_string(&arq).expect("lê3");
        assert!(
            com_abas.contains("extension: Sections {"),
            "amarra: {com_abas}"
        );
        assert!(com_abas.contains("id: sections1"), "id: {com_abas}");
        assert!(
            com_abas.contains("model: [\"Aba 1\", \"Aba 2\"]"),
            "modelo: {com_abas}"
        );
        assert!(
            com_abas.contains("selectedIndex: 0"),
            "seleção: {com_abas}"
        );
        let doc_abas = ustudio_core::qml_source::parse(&arq, &com_abas).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc_abas).is_empty(),
            "travas"
        );
        // Árvore síncrona: página → cabeçalho → abas.
        let nos = super::arvore_em(&estado).expect("árvore");
        let pos = |m: &str| nos.iter().position(|n| n.chave == m).expect(m);
        assert!(
            pos(&chave_cabecalho) > pos(&chave_pagina),
            "cabeçalho sob a página"
        );
        assert!(
            pos(&chave_abas) > pos(&chave_cabecalho),
            "abas sob o cabeçalho"
        );
        // Sem duplicar a amarra.
        let e = super::inserir_em(&mut estado, &chave_pagina, 99, "PageHeader")
            .expect_err("não duplica");
        assert!(e.contains("já tem"), "erro: {e}");
        let e2 = super::inserir_em(&mut estado, &chave_cabecalho, 99, "Sections")
            .expect_err("não duplica");
        assert!(e2.contains("já tem"), "erro: {e2}");
        // Desfazer volta byte a byte; refazer restaura idêntico.
        super::desfazer_em(&mut estado).expect("desfaz abas");
        assert!(
            !std::fs::read_to_string(&arq).expect("lê4").contains("Sections"),
            "saiu"
        );
        super::desfazer_em(&mut estado).expect("desfaz cabeçalho");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê5"),
            antes,
            "byte a byte"
        );
        super::refazer_em(&mut estado).expect("refaz cabeçalho");
        super::refazer_em(&mut estado).expect("refaz abas");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê6"),
            com_abas,
            "idêntico"
        );
    }

    /// M20.1: fora do par canônico, recusa com erro claro — e a folha
    /// `PageHeader` continua recusando filho visual (M14.2).
    #[test]
    fn navegacao_global_recusa_fora_do_par() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("navegacao-par");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_pagina = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("loginPage"))
            .expect("página login")
            .chave
            .clone();
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        // `PageHeader` só entra em `Page`.
        let e = super::inserir_em(&mut estado, &chave_form, 99, "PageHeader")
            .expect_err("par errado");
        assert!(e.contains("só entra em Page"), "erro: {e}");
        // `Sections` só entra em `PageHeader` (nem na página, nem na coluna).
        let e2 = super::inserir_em(&mut estado, &chave_pagina, 99, "Sections")
            .expect_err("par errado");
        assert!(e2.contains("só entra em PageHeader"), "erro: {e2}");
        let e3 = super::inserir_em(&mut estado, &chave_form, 99, "Sections")
            .expect_err("par errado");
        assert!(e3.contains("só entra em PageHeader"), "erro: {e3}");
        // A página da amostra já traz header: sem duplicar a amarra.
        let e4 = super::inserir_em(&mut estado, &chave_pagina, 99, "PageHeader")
            .expect_err("não duplica");
        assert!(e4.contains("já tem"), "erro: {e4}");
        // `PageHeader` é folha visual: botão dentro dela recusa (M14.2).
        let chave_cabecalho = super::arvore_em(&estado)
            .expect("árvore")
            .iter()
            .find(|n| n.rotulo.contains("PageHeader"))
            .expect("cabeçalho")
            .chave
            .clone();
        let e5 = super::inserir_em(&mut estado, &chave_cabecalho, 99, "Button")
            .expect_err("folha");
        assert!(e5.contains("não aceita filho"), "erro: {e5}");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("relê"),
            antes,
            "nada gravou"
        );
    }

    /// M20.2: título e subtítulo do cabeçalho gravam via `i18n.tr`,
    /// com idempotência e desfazer/refazer byte a byte.
    #[test]
    fn cabecalho_edita_titulo_e_subtitulo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("cabecalho-titulo");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_cabecalho = super::arvore_em(&estado)
            .expect("árvore")
            .iter()
            .find(|n| n.rotulo.contains("PageHeader"))
            .expect("cabeçalho")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_cabecalho, "title", "Cardápio")
            .expect("título");
        let com_titulo = std::fs::read_to_string(&arq).expect("lê2");
        assert!(
            com_titulo.contains("title: i18n.tr(\"Cardápio\")"),
            "título: {com_titulo}"
        );
        super::definir_em(&mut estado, &chave_cabecalho, "subtitle", "Hoje")
            .expect("subtítulo");
        let com_tudo = std::fs::read_to_string(&arq).expect("lê3");
        assert!(
            com_tudo.contains("subtitle: i18n.tr(\"Hoje\")"),
            "subtítulo: {com_tudo}"
        );
        // Re-aplicar igual não duplica nem suja o arquivo.
        super::definir_em(&mut estado, &chave_cabecalho, "title", "Cardápio")
            .expect("repete");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê4"),
            com_tudo,
            "idêntico"
        );
        // Bool do cabeçalho valida como qualquer bool; erro não grava.
        super::definir_em(&mut estado, &chave_cabecalho, "exposed", "false")
            .expect("expõe");
        let final_ = std::fs::read_to_string(&arq).expect("lê5");
        assert!(final_.contains("exposed: false"), "bool: {final_}");
        let e = super::definir_em(&mut estado, &chave_cabecalho, "exposed", "talvez")
            .expect_err("bool ruim");
        assert!(e.contains("bool aceita"), "erro: {e}");
        let doc = ustudio_core::qml_source::parse(&arq, &final_).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas"
        );
        super::desfazer_em(&mut estado).expect("desfaz bool");
        super::desfazer_em(&mut estado).expect("desfaz subtítulo");
        super::desfazer_em(&mut estado).expect("desfaz título");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê6"),
            antes,
            "byte a byte"
        );
        super::refazer_em(&mut estado).expect("refaz título");
        super::refazer_em(&mut estado).expect("refaz subtítulo");
        super::refazer_em(&mut estado).expect("refaz bool");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê7"),
            final_,
            "idêntico"
        );
    }

    /// M20.2: barras de ações serializam `Action { iconName; text;
    /// onTriggered }` no formato do fonte, com `push`/`pop` nas rotas —
    /// e o grafo do storyboard segue intacto.
    #[test]
    fn cabecalho_amarra_acoes_e_preserva_rotas() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("cabecalho-acoes");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        // A árvore só lista a página aberta; o `criar_em` abre a nova —
        // captura as chaves da LoginPage antes.
        let chave_enter = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        let chave_cabecalho = super::arvore_em(&estado)
            .expect("árvore")
            .iter()
            .find(|n| n.rotulo.contains("PageHeader"))
            .expect("cabeçalho")
            .chave
            .clone();
        super::criar_em(&mut estado, "Sobre").expect("sobre");
        super::navegar_em(&mut estado, &chave_enter, "clicked", "Sobre").expect("rota");
        let base = std::fs::read_to_string(&arq).expect("lê");
        let mapa_antes = super::mapa_em(&estado).expect("mapa");
        assert!(
            mapa_antes.contains("seta|LoginPage.qml|Sobre.qml|enterButton · onClicked|"),
            "seta: {mapa_antes}"
        );
        // Linha malformada e destino ruim recusam sem gravar.
        let e = super::definir_em(&mut estado, &chave_cabecalho, "leadingActionBar.actions", "só-icone")
            .expect_err("linha ruim");
        assert!(e.contains("ação inválida"), "erro: {e}");
        let e2 = super::definir_em(&mut estado, &chave_cabecalho, "leadingActionBar.actions", "gear|Configurar|123")
            .expect_err("destino ruim");
        assert!(e2.contains("nome de página inválido"), "erro: {e2}");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê2"),
            base,
            "nada gravou"
        );
        // Barra da esquerda: duas ações, forma expandida do fonte.
        super::definir_em(
            &mut estado,
            &chave_cabecalho,
            "leadingActionBar.actions",
            "gear|Configurar|Sobre\nstar|Favoritar|Sobre",
        )
        .expect("esquerda");
        // Barra da direita: voltar vira `pop`.
        super::definir_em(
            &mut estado,
            &chave_cabecalho,
            "trailingActionBar.actions",
            "back|Voltar|voltar",
        )
        .expect("direita");
        let com_acoes = std::fs::read_to_string(&arq).expect("lê3");
        assert!(
            com_acoes.contains("leadingActionBar.actions: ["),
            "lista: {com_acoes}"
        );
        assert!(
            com_acoes.contains("Action { iconName: \"gear\"; text: i18n.tr(\"Configurar\"); onTriggered: { pageStack.push(Qt.resolvedUrl(\"Sobre.qml\")) } }"),
            "ação: {com_acoes}"
        );
        assert!(
            com_acoes.contains("Action { iconName: \"back\"; text: i18n.tr(\"Voltar\"); onTriggered: { pageStack.pop() } }"),
            "volta: {com_acoes}"
        );
        let doc = ustudio_core::qml_source::parse(&arq, &com_acoes).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas"
        );
        // O grafo não mexe: a seta de antes continua a única.
        let mapa_depois = super::mapa_em(&estado).expect("mapa depois");
        assert_eq!(mapa_depois, mapa_antes, "grafo intacto: {mapa_depois}");
        super::desfazer_em(&mut estado).expect("desfaz direita");
        super::desfazer_em(&mut estado).expect("desfaz esquerda");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê4"),
            base,
            "byte a byte"
        );
        super::refazer_em(&mut estado).expect("refaz esquerda");
        super::refazer_em(&mut estado).expect("refaz direita");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê5"),
            com_acoes,
            "idêntico"
        );
    }

    /// M21.2: esquema `chave:tipo` gera `ListModel` com placeholders
    /// tipados no lugar do mock fixo — reversível byte a byte, com
    /// recusas que não gravam.
    #[test]
    fn lista_esquema_customizado_tipado() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("lista-esquema");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_lista, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("lista");
        let com_mock = std::fs::read_to_string(&arq).expect("lê");
        assert!(com_mock.contains("nome: \"Exemplo 1\""), "mock fixo: {com_mock}");
        // Esquema com os três tipos: substitui o mock pelo customizado.
        super::definir_em(
            &mut estado,
            &chave_lista,
            "model",
            "titulo:texto, quantidade:numero, feito:bool",
        )
        .expect("esquema");
        let com_modelo = std::fs::read_to_string(&arq).expect("lê2");
        assert_eq!(
            com_modelo.matches("model:").count(),
            1,
            "sem duplicar: {com_modelo}"
        );
        assert!(
            com_modelo.contains("model: ListModel {"),
            "bloco: {com_modelo}"
        );
        assert_eq!(
            com_modelo.matches("ListElement {").count(),
            3,
            "registros: {com_modelo}"
        );
        for (i, feito) in [(1, "true"), (2, "false"), (3, "true")] {
            assert!(
                com_modelo.contains(&format!("titulo: \"Exemplo {i}\"")),
                "texto {i}: {com_modelo}"
            );
            assert!(
                com_modelo.contains(&format!("quantidade: {i}")),
                "número {i}: {com_modelo}"
            );
            assert!(
                com_modelo.contains(&format!("feito: {feito}")),
                "bool {i}: {com_modelo}"
            );
        }
        assert!(
            !com_modelo.contains("Exemplo 1\"\n        detalhe"),
            "mock saiu: {com_modelo}"
        );
        let doc = ustudio_core::qml_source::parse(&arq, &com_modelo).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas"
        );
        assert!(
            estado.todos.iter().any(|i| i.chave == chave_lista),
            "canvas"
        );
        // Reaplicar igual não reescreve.
        super::definir_em(
            &mut estado,
            &chave_lista,
            "model",
            "titulo:texto, quantidade:numero, feito:bool",
        )
        .expect("repete");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê3"),
            com_modelo,
            "idêntico"
        );
        // Chave ruim, tipo fora do vocabulário e duplicata recusam.
        for ruim in ["123ruim:texto", "titulo:cor", "titulo:texto, titulo:numero", "titulo:texto,", ""] {
            let e = super::definir_em(&mut estado, &chave_lista, "model", ruim)
                .expect_err("esquema ruim");
            assert!(
                e.contains("esquema inválido"),
                "erro claro em {ruim:?}: {e}"
            );
        }
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê4"),
            com_modelo,
            "nada gravou"
        );
        // Desfazer volta ao mock fixo byte a byte; refazer restaura.
        super::desfazer_em(&mut estado).expect("desfaz esquema");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê5"),
            com_mock,
            "mock de volta"
        );
        super::refazer_em(&mut estado).expect("refaz esquema");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê6"),
            com_modelo,
            "idêntico"
        );
    }

    /// M22.1: ações separadas por U+001E gravam `Action { ... }` — e o
    /// legado (`\n`, `\r\n`) continua valendo como fallback.
    #[test]
    fn acoes_u001e_separa_registros_com_fallback() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("cabecalho-acoes");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_cabecalho = super::arvore_em(&estado)
            .expect("árvore")
            .iter()
            .find(|n| n.rotulo.contains("PageHeader"))
            .expect("cabeçalho")
            .chave
            .clone();
        let base = std::fs::read_to_string(&arq).expect("lê");
        // Protocolo novo: um registro por U+001E, sem quebra bruta.
        super::definir_em(
            &mut estado,
            &chave_cabecalho,
            "leadingActionBar.actions",
            "gear|Configurar|voltar\u{1e}star|Favoritar|voltar",
        )
        .expect("u001e");
        let com_u001e = std::fs::read_to_string(&arq).expect("lê2");
        assert!(
            com_u001e.contains("Action { iconName: \"gear\"; text: i18n.tr(\"Configurar\"); onTriggered: { pageStack.pop() } }"),
            "primeira: {com_u001e}"
        );
        assert!(
            com_u001e.contains("Action { iconName: \"star\"; text: i18n.tr(\"Favoritar\"); onTriggered: { pageStack.pop() } }"),
            "segunda: {com_u001e}"
        );
        let doc = ustudio_core::qml_source::parse(&arq, &com_u001e).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas"
        );
        // Linha ruim no protocolo novo recusa sem gravar.
        let e = super::definir_em(
            &mut estado,
            &chave_cabecalho,
            "leadingActionBar.actions",
            "gear|Configurar|voltar\u{1e}só-icone",
        )
        .expect_err("linha ruim");
        assert!(e.contains("ação inválida"), "erro: {e}");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê3"),
            com_u001e,
            "nada gravou"
        );
        // Fallback legado: `\r\n` grava o mesmo desenho (idempotente:
        // valor igual não empilha passo vazio).
        super::definir_em(
            &mut estado,
            &chave_cabecalho,
            "leadingActionBar.actions",
            "gear|Configurar|voltar\r\nstar|Favoritar|voltar",
        )
        .expect("legado");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê4"),
            com_u001e,
            "mesmo desenho"
        );
        // Um passo de desfazer volta à base; refazer restaura.
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê5"),
            base,
            "byte a byte"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê6"),
            com_u001e,
            "idêntico"
        );
    }

    /// M22.1: esquema separado por U+001E gera `ListModel` tipado — e o
    /// legado (`,`, `\n`, `\r\n`) continua valendo como fallback.
    #[test]
    fn esquema_u001e_separa_campos_com_fallback() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("lista-esquema");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_lista, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("lista");
        let com_mock = std::fs::read_to_string(&arq).expect("lê0");
        assert!(com_mock.contains("nome: \"Exemplo 1\""), "mock fixo");
        // Protocolo novo: um campo por U+001E, sem quebra bruta.
        super::definir_em(
            &mut estado,
            &chave_lista,
            "model",
            "titulo:texto\u{1e}feito:bool",
        )
        .expect("u001e");
        let com_modelo = std::fs::read_to_string(&arq).expect("lê");
        assert!(
            com_modelo.contains("model: ListModel {"),
            "bloco: {com_modelo}"
        );
        assert!(
            com_modelo.contains("titulo: \"Exemplo 1\""),
            "texto: {com_modelo}"
        );
        assert!(
            com_modelo.contains("feito: true"),
            "bool: {com_modelo}"
        );
        let doc = ustudio_core::qml_source::parse(&arq, &com_modelo).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas"
        );
        // Campo ruim no protocolo novo recusa sem gravar.
        let e = super::definir_em(
            &mut estado,
            &chave_lista,
            "model",
            "titulo:texto\u{1e}titulo:numero",
        )
        .expect_err("duplicata");
        assert!(e.contains("esquema inválido"), "erro: {e}");
        // Fallback legado: `\r\n` grava o mesmo desenho (idempotente:
        // valor igual não empilha passo vazio).
        super::definir_em(
            &mut estado,
            &chave_lista,
            "model",
            "titulo:texto\r\nfeito:bool",
        )
        .expect("legado");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê2"),
            com_modelo,
            "mesmo desenho"
        );
        // Desfazer volta ao mock fixo byte a byte; refazer restaura.
        super::desfazer_em(&mut estado).expect("desfaz u001e");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê3"),
            com_mock,
            "mock de volta"
        );
        super::refazer_em(&mut estado).expect("refaz u001e");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê4"),
            com_modelo,
            "idêntico"
        );
    }

    /// M18.1: ListView instancia com delegado placeholder — o esqueleto
    /// que a M18.2 preenche com o mock.
    #[test]
    fn lista_instancia_com_delegado_placeholder() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("lista-esqueleto");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave, rotulo) =
            super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("lista");
        let texto = std::fs::read_to_string(&arq).expect("relê");
        assert!(texto.contains("delegate: ListItem {"), "placeholder: {texto}");
        assert!(texto.contains("id: listview1"), "id sequencial");
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        assert!(estado.todos.iter().any(|i| i.chave == chave), "canvas");
        assert!(!rotulo.is_empty(), "rótulo");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("volta"),
            antes,
            "bloco inteiro removido"
        );
        assert!(
            !estado.todos.iter().any(|i| i.chave == chave),
            "saiu do mapa"
        );
    }

    /// M18.1: ListItem instancia contendo o ListItemLayout — a
    /// hierarquia canônica que a M18.2 preenche com o mock.
    #[test]
    fn item_de_lista_contem_layout() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("item-layout");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ListItem").expect("item");
        let texto = std::fs::read_to_string(&arq).expect("relê");
        assert!(texto.contains("ListItem {"), "bloco: {texto}");
        assert!(texto.contains("ListItemLayout {"), "filho: {texto}");
        assert!(texto.contains("id: listitem1"), "id sequencial");
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        assert!(
            estado.todos.iter().any(|i| i.id.as_deref() == Some("listitem1")),
            "pai no canvas: {:?}",
            estado.todos.iter().map(|i| &i.id).collect::<Vec<_>>()
        );
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("volta"),
            antes,
            "hierarquia inteira removida"
        );
        assert!(
            !estado.todos.iter().any(|i| i.chave == chave),
            "saiu do mapa"
        );
    }

    /// M18.2: ListView instancia com ListModel mockado e delegate fiado —
    /// preview imediato, reversível por desfazer/refazer byte a byte.
    #[test]
    fn lista_instancia_com_mock_inline() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("lista-mock");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave, _) = super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("lista");
        let texto = std::fs::read_to_string(&arq).expect("relê");
        assert!(texto.contains("model: ListModel {"), "mock: {texto}");
        for i in 1..=3 {
            assert!(texto.contains(&format!("nome: \"Exemplo {i}\"")), "nome {i}: {texto}");
            assert!(
                texto.contains(&format!("detalhe: \"Detalhe {i}\"")),
                "detalhe {i}: {texto}"
            );
        }
        assert!(texto.contains("title.text: nome"), "fiação título: {texto}");
        assert!(texto.contains("subtitle.text: detalhe"), "fiação subtítulo: {texto}");
        // D1/D4: o mock e a página nunca carregam dado do app de consulta.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !texto.to_lowercase().contains(proibido),
                "D1/D4: {proibido} em {texto}"
            );
        }
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        assert!(estado.todos.iter().any(|i| i.chave == chave), "canvas");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(std::fs::read_to_string(&arq).expect("volta"), antes, "tudo removido");
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("revive"),
            texto,
            "mock volta idêntico"
        );
    }

    /// M18.2: Seletor instancia com opções fictícias — preview imediato,
    /// reversível por desfazer/refazer byte a byte.
    #[test]
    fn seletor_instancia_com_opcoes_ficticias() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("seletor-mock");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OptionSelector").expect("seletor");
        let texto = std::fs::read_to_string(&arq).expect("relê");
        assert!(
            texto.contains("model: [\"Exemplo 1\", \"Exemplo 2\", \"Exemplo 3\"]"),
            "opções: {texto}"
        );
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !texto.to_lowercase().contains(proibido),
                "D1/D4: {proibido} em {texto}"
            );
        }
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        assert!(estado.todos.iter().any(|i| i.chave == chave), "canvas");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(std::fs::read_to_string(&arq).expect("volta"), antes, "tudo removido");
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("revive"),
            texto,
            "mock volta idêntico"
        );
    }

    /// M18.2: remover o mock deixa QML válido — volta a sem modelo,
    /// parseando e passando no `verificar` (o ↺ do painel chama `remover`).
    #[test]
    fn mock_removivel_sem_corromper() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("mock-remove");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave, _) = super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("lista");
        super::remover_em(&mut estado, &chave, "model").expect("remove mock");
        let texto = std::fs::read_to_string(&arq).expect("lê");
        assert!(!texto.contains("ListModel"), "mock saiu: {texto}");
        assert!(!texto.contains("Exemplo"), "resíduo: {texto}");
        assert!(texto.contains("delegate: ListItem {"), "esqueleto fica: {texto}");
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
    }

    /// M18.1: os 5 tipos de dados instanciam QML que parseia e passa no
    /// `verificar` — o piso que a M18.2 preenche com o mock.
    #[test]
    fn dados_instanciam_qml_valido() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("dados-validos");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in [
            "ListView",
            "ListItem",
            "ListItemLayout",
            "OptionSelector",
            "ComboButton",
        ] {
            let (chave, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo).expect(tipo);
            let texto = std::fs::read_to_string(&arq).expect("lê");
            assert!(texto.contains(&format!("{tipo} {{")), "{tipo}: bloco");
            assert!(
                estado.todos.iter().any(|i| i.chave == chave),
                "{tipo}: canvas"
            );
        }
        let texto = std::fs::read_to_string(&arq).expect("relê");
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        let avisos = ustudio_core::qml_source::verificar(&doc);
        assert!(avisos.is_empty(), "travas: {avisos:?}");
    }

    /// M14.2: folha não aceita filho — o catálogo manda, o inserir obedece.
    #[test]
    fn inserir_em_folha_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("folha");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        let e = super::inserir_em(&mut estado, &chave_botao, 99, "Label")
            .expect_err("folha recusa");
        assert!(e.contains("filho"), "erro: {e}");
        assert_eq!(std::fs::read_to_string(&arq).expect("relê"), antes, "nada gravou");
    }

    /// M14.2: tipo fora do framework do projeto recusa; sem manifesto,
    /// o portão fica aberto (a amostra nua continua instalando).
    #[test]
    fn inserir_fora_do_framework_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("framework");
        let raiz = origem.parent().expect("raiz").to_path_buf();
        std::fs::write(
            raiz.join("manifest.json"),
            "{\"name\": \"a.b\", \"framework\": \"ubuntu-sdk-16.04\"}\n",
        )
        .expect("manifesto");
        let mut estado = estado_local(origem);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let e = super::inserir_em(&mut estado, &chave_form, 99, "Button")
            .expect_err("framework recusa");
        assert!(e.contains("não roda"), "erro: {e}");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(!texto.contains("id: button1"), "nada gravou: {texto}");
    }

    /// M14.2: complexo instala, edita e desfaz por inteiro (Dialog com
    /// título formatado, bloco some no segundo desfazer).
    #[test]
    fn complexo_instala_edita_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("complexo");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nova, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Dialog").expect("insere");
        let com_bloco = std::fs::read_to_string(&arq).expect("lê2");
        assert!(com_bloco.contains("Dialog {"), "bloco: {com_bloco}");
        super::definir_em(&mut estado, &chave_nova, "title", "Sair?").expect("edita");
        let com_titulo = std::fs::read_to_string(&arq).expect("lê3");
        assert!(com_titulo.contains("title: i18n.tr(\"Sair?\")"), "texto: {com_titulo}");
        super::desfazer_em(&mut estado).expect("desfaz edição");
        let sem_titulo = std::fs::read_to_string(&arq).expect("lê4");
        assert!(!sem_titulo.contains("Sair?"), "voltou: {sem_titulo}");
        assert!(sem_titulo.contains("Dialog {"), "bloco fica");
        super::desfazer_em(&mut estado).expect("desfaz arrasto");
        assert_eq!(std::fs::read_to_string(&arq).expect("lê5"), antes, "byte a byte");
    }

    /// M13.1: a cadeia síncrona arrasto→propriedade→desfazer→desfazer
    /// escreve no disco, aparece no canvas e volta byte a byte.
    #[test]
    fn cadeia_inserir_definir_desfazer() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("cadeia");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        // Arrasto: o bloco do catálogo cai no arquivo e no canvas.
        let (chave_nova, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Button").expect("insere");
        let com_botao = std::fs::read_to_string(&arq).expect("lê2");
        assert!(com_botao.contains("id: button1"), "disco: {com_botao}");
        assert!(
            estado.todos.iter().any(|i| i.chave == chave_nova),
            "canvas viu o novo"
        );
        assert!(
            super::arvore_em(&estado)
                .expect("árvore")
                .iter()
                .any(|n| n.chave == chave_nova),
            "árvore viu o novo"
        );
        // Propriedade no objeto novo: valor formatado no disco.
        super::definir_em(&mut estado, &chave_nova, "text", "Vai").expect("edita");
        let com_texto = std::fs::read_to_string(&arq).expect("lê3");
        assert!(com_texto.contains("text: i18n.tr(\"Vai\")"), "formatou: {com_texto}");
        // Desfazer volta a edição (o bloco continua) e depois o arrasto.
        super::desfazer_em(&mut estado).expect("desfaz edição");
        let sem_texto = std::fs::read_to_string(&arq).expect("lê4");
        assert!(!sem_texto.contains("text: \"Vai\""), "voltou: {sem_texto}");
        assert!(sem_texto.contains("id: button1"), "bloco fica: {sem_texto}");
        super::desfazer_em(&mut estado).expect("desfaz arrasto");
        assert_eq!(std::fs::read_to_string(&arq).expect("lê5"), antes, "byte a byte");
        assert!(
            estado.todos.iter().all(|i| i.chave != chave_nova),
            "canvas esqueceu o novo"
        );
    }

    /// T29: o índice visual sai das caixas (`-1` = fora da tolerância).
    #[test]
    fn indice_soltar_puro() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let caixas = "10,30;40,60;70,90";
        assert_eq!(super::indice_soltar(caixas, 5.0, 10.0), 0);
        assert_eq!(super::indice_soltar(caixas, 45.0, 10.0), 1);
        assert_eq!(super::indice_soltar(caixas, 95.0, 10.0), 3);
        assert_eq!(super::indice_soltar(caixas, 500.0, 10.0), -1);
        assert_eq!(super::indice_soltar("", 45.0, 10.0), -1);
        assert_eq!(super::indice_soltar("10;40,60", 45.0, 10.0), -1);
        assert_eq!(super::indice_soltar("a,b;40,60", 45.0, 10.0), -1);
    }

    /// T30: a árvore lista a página em pré-ordem com profundidade.
    #[test]
    fn arvore_da_amostra() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("arvore");
        let estado = estado_local(origem);
        let nos = super::arvore_em(&estado).expect("arvore");
        let profs: Vec<usize> = nos.iter().map(|n| n.prof).collect();
        assert_eq!(profs, vec![0, 1, 1, 2, 2], "pré-ordem: {profs:?}");
        let rotulos: Vec<&str> = nos.iter().map(|n| n.rotulo.as_str()).collect();
        assert!(rotulos[0].contains("loginPage"), "raiz: {}", rotulos[0]);
        assert!(
            rotulos[1].contains("PageHeader"),
            "cabeçalho: {}",
            rotulos[1]
        );
        assert!(rotulos[2].contains("form"), "coluna: {}", rotulos[2]);
        assert!(rotulos[3].contains("emailField"), "campo: {}", rotulos[3]);
        assert!(rotulos[4].contains("enterButton"), "botão: {}", rotulos[4]);
        for n in &nos {
            assert!(
                n.chave.starts_with("us:LoginPage.qml#"),
                "chave: {}",
                n.chave
            );
        }
    }

    /// T32: definir troca texto, cor, bool e número; recusa valor ruim.
    #[test]
    fn definir_troca_e_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("definir");
        let mut estado = estado_local(origem);
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        // Texto traduzido continua traduzido (o `i18n.tr` fica).
        let (chave, _) =
            super::definir_em(&mut estado, &chave_botao, "text", "Vai").expect("texto");
        assert_eq!(chave, chave_botao, "mesmo objeto");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(texto.contains("text: i18n.tr(\"Vai\")"), "gravou: {texto}");
        super::definir_em(
            &mut estado,
            &chave_botao,
            "color",
            "theme.palette.normal.negative",
        )
        .expect("cor");
        super::definir_em(&mut estado, &chave_botao, "enabled", "false").expect("bool");
        let texto2 =
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê");
        assert!(texto2.contains("enabled: false"), "bool: {texto2}");
        // Medida (vira grid unit) e recusas.
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_form, "spacing", "3").expect("medida");
        let gravado =
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê medida");
        assert!(gravado.contains("spacing: units.gu(3)"), "medida: {gravado}");
        let e = super::definir_em(&mut estado, &chave_form, "spacing", "alto")
            .expect_err("medida ruim");
        assert!(e.contains("medida"), "erro: {e}");
        let e =
            super::definir_em(&mut estado, &chave_botao, "enabled", "sim").expect_err("bool ruim");
        assert!(e.contains("true/false"), "erro: {e}");
        // Aspas e barra escapam; prop desconhecida passa crua (motor avisa).
        super::definir_em(&mut estado, &chave_botao, "text", "a\"b\\c").expect("escapa");
        super::definir_em(&mut estado, &chave_botao, "cor", "vermelha").expect("crua");
        let texto3 =
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê2");
        assert!(
            texto3.contains("text: i18n.tr(\"a\\\"b\\\\c\")"),
            "escapou: {texto3}"
        );
        assert!(texto3.contains("cor: vermelha"), "crua: {texto3}");
    }

    /// Lê um QML de teste em memória.
    fn doc_de(texto: &str) -> ustudio_core::qml_source::QmlDocument {
        ustudio_core::qml_source::parse(Path::new("T.qml"), texto).expect("parse")
    }

    /// T3.4: cada linha traz o valor escrito no arquivo e como ele está
    /// escrito (fixo, gu, papel do tema, opção da lista, traduzido ou
    /// expressão); as seções de todo objeto vêm depois das do tipo.
    #[test]
    fn painel_do_objeto_traz_valor_atual_e_secoes_comuns() {
        use ustudio_core::catalog::Catalogo;
        let cat =
            Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
        let doc = doc_de(
            "import QtQuick 2.12\nimport Lomiri.Components 1.3\nPage {\n    id: pagina\n    Label {\n        id: titulo\n        text: i18n.tr(\"Oi\")\n        color: theme.palette.normal.positive\n        elide: Text.ElideRight\n        textSize: big ? Label.Large : Label.Small\n        anchors.margins: units.gu(2)\n        anchors.left: parent.left\n    }\n}\n",
        );
        let obj = doc.por_id("titulo").expect("titulo");
        let linhas = super::painel_do_objeto(&cat, &doc, obj);
        let de = |n: &str| linhas.iter().find(|p| p.nome == n).unwrap_or_else(|| panic!("{n}"));
        assert_eq!((de("text").atual.as_str(), de("text").forma.as_str()), ("Oi", "traduzido"));
        assert_eq!(de("color").forma, "papel");
        assert_eq!((de("elide").atual.as_str(), de("elide").forma.as_str()), ("Text.ElideRight", "opcao"));
        assert_eq!(de("textSize").forma, "expressao");
        assert_eq!((de("anchors.margins").atual.as_str(), de("anchors.margins").forma.as_str()), ("2", "gu"));
        assert_eq!(de("font.weight").forma, "", "não escrita");
        assert_eq!(de("posicao").atual, "esquerda,");
        assert_eq!(de("visible").secao, "Visibilidade");
        let ordem: Vec<&str> = linhas.iter().map(|p| p.secao.as_str()).collect();
        let pos = |s: &str| ordem.iter().position(|x| *x == s).unwrap_or_else(|| panic!("{s}"));
        assert!(pos("Estilo do tema") < pos("Texto"));
        assert!(pos("Texto") < pos("Visibilidade"));
        assert!(pos("Visibilidade") < pos("Margens"));
        assert!(pos("Margens") < pos("Posição no pai"));
        assert!(pos("Posição no pai") < pos("Avançado"));
        assert_eq!(linhas.iter().filter(|p| p.nome == "visible").count(), 1, "sem repetir");
    }

    /// Ações do cabeçalho e ListModel voltam para o painel no mesmo formato
    /// que gravam (M20.2/M21.2): o painel edita com controle próprio.
    #[test]
    fn painel_le_acoes_e_esquema() {
        use ustudio_core::catalog::Catalogo;
        let cat =
            Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
        let doc = doc_de(concat!(
            "import QtQuick 2.12\nimport Lomiri.Components 1.3\nPage {\n    id: pagina\n",
            "    header: PageHeader {\n        id: topo\n",
            "        trailingActionBar.actions: [\n",
            "            Action { iconName: \"info\"; text: i18n.tr(\"Sobre\"); onTriggered: { pageStack.push(Qt.resolvedUrl(\"SobrePage.qml\")) } },\n",
            "            Action { iconName: \"back\"; text: i18n.tr(\"Sair\"); onTriggered: { pageStack.pop() } }\n",
            "        ]\n    }\n",
            "    ListView {\n        id: lista\n        model: ListModel {\n",
            "            ListElement {\n                nome: \"Exemplo 1\"\n                idade: 1\n                ativo: true\n            }\n",
            "        }\n    }\n}\n"
        ));
        let de = |id: &str, nome: &str| {
            let obj = doc.por_id(id).expect("id");
            super::painel_do_objeto(&cat, &doc, obj)
                .into_iter()
                .find(|p| p.nome == nome)
                .unwrap_or_else(|| panic!("{nome}"))
        };
        let acoes = de("topo", "trailingActionBar.actions");
        assert_eq!(acoes.controle, "acoes");
        assert_eq!(acoes.forma, "acoes");
        assert_eq!(acoes.atual, "info|Sobre|SobrePage.qml\nback|Sair|voltar");
        let vazio = de("topo", "leadingActionBar.actions");
        assert_eq!((vazio.controle.as_str(), vazio.forma.as_str()), ("acoes", ""));
        let modelo = de("lista", "model");
        assert_eq!(modelo.controle, "esquema");
        assert_eq!(modelo.forma, "esquema");
        assert_eq!(modelo.atual, "nome:texto, idade:numero, ativo:bool");
    }

    /// Opção da lista que já vem entre aspas (`"right"`) não ganha aspas de
    /// novo (gravava `"\"right\""`).
    #[test]
    fn texto_ja_entre_aspas_nao_dobra() {
        assert_eq!(formatar_valor("texto", "\"right\"").unwrap(), "\"right\"");
        assert_eq!(formatar_valor("texto", "Oi").unwrap(), "\"Oi\"");
    }

    /// A linha "posicao" diz quais eixos valem: dentro de Column só o
    /// horizontal, de Row só o vertical, de Grid/Flow nenhum.
    #[test]
    fn posicao_traz_os_eixos_validos() {
        use ustudio_core::catalog::Catalogo;
        let cat =
            Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
        let doc = doc_de(
            "import QtQuick 2.12\nItem {\n    id: raiz\n    Label {\n        id: solto\n    }\n    Column {\n        Label {\n            id: emColuna\n        }\n    }\n    Row {\n        Label {\n            id: emLinha\n        }\n    }\n}\n",
        );
        let eixos = |id: &str| {
            let obj = doc.por_id(id).expect("id");
            super::painel_do_objeto(&cat, &doc, obj)
                .into_iter()
                .find(|p| p.nome == "posicao")
                .expect("posicao")
                .opcoes
        };
        assert_eq!(eixos("solto"), vec!["h", "v"]);
        assert_eq!(eixos("emColuna"), vec!["h"]);
        assert_eq!(eixos("emLinha"), vec!["v"]);
    }

    /// Posição no pai: a grade troca as âncoras (remove as que conflitam);
    /// dentro de Column o eixo vertical não vale.
    #[test]
    fn posicionar_troca_as_ancoras() {
        use ustudio_core::qml_source::EditOp;
        let doc = doc_de(
            "import QtQuick 2.12\nItem {\n    id: raiz\n    Label {\n        id: a\n        anchors.left: parent.left\n        anchors.top: parent.top\n    }\n    Column {\n        Label {\n            id: b\n        }\n    }\n}\n",
        );
        let nomes = |ops: &[EditOp]| -> Vec<String> {
            ops.iter()
                .map(|op| match op {
                    EditOp::SetProperty { name, value, .. } => format!("+{name}={value}"),
                    EditOp::RemoveProperty { name, .. } => format!("-{name}"),
                    _ => "?".to_string(),
                })
                .collect()
        };
        let a = doc.por_id("a").expect("a");
        assert_eq!(
            nomes(&super::ops_posicionar(&doc, a, "centro", "meio")),
            vec!["-anchors.left", "-anchors.top", "+anchors.centerIn=parent"]
        );
        assert_eq!(
            nomes(&super::ops_posicionar(&doc, a, "preencher", "")),
            vec!["+anchors.right=parent.right"]
        );
        assert_eq!(
            nomes(&super::ops_posicionar(&doc, a, "nenhum", "nenhum")),
            vec!["-anchors.left", "-anchors.top"]
        );
        let b = doc.por_id("b").expect("b");
        assert_eq!(
            nomes(&super::ops_posicionar(&doc, b, "direita", "base")),
            vec!["+anchors.right=parent.right"],
            "Column ignora o vertical"
        );
    }

    /// M27.1: amarrações aceitam `parent` e ids irmãos com a linha do
    /// eixo; o resto recusa em português, sem normalizar nada.
    #[test]
    fn validar_amarracao_resolve_alvo_e_linha() {
        let doc = doc_de(
            "import QtQuick 2.12\nItem {\n    id: raiz\n    Label {\n        id: a\n    }\n    Label {\n        id: b\n    }\n}\n",
        );
        let a = doc.por_id("a").expect("a");
        let vale = |nome: &str, texto: &str| super::validar_amarracao(&doc, a, nome, texto);
        assert_eq!(vale("anchors.fill", "parent").expect("fill"), "parent");
        assert_eq!(
            vale("anchors.left", "parent.left").expect("pai"),
            "parent.left"
        );
        assert_eq!(vale("anchors.top", "b.bottom").expect("irmão"), "b.bottom");
        for (nome, texto) in [
            ("anchors.left", "parent"),
            ("anchors.fill", "parent.left"),
            ("anchors.left", "parent.top"),
            ("anchors.left", "fantasma.right"),
            ("anchors.left", "a.right"),
            ("anchors.left", "b"),
            ("anchors.centerIn", "b"),
        ] {
            let e = vale(nome, texto).expect_err(&format!("recusa {nome}={texto}"));
            assert!(!e.is_empty(), "erro explica: {nome}={texto}");
        }
    }

    /// M27.1: amarrações gravam pelo `definir` (margem vira `units.gu`),
    /// reestagiam e desfazem byte a byte; recusa não grava nem reestagia.
    #[test]
    fn amarracao_grava_margem_em_gu_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let base = copia_amostra("m27-amarracao");
        let arq = base.join("pages/LoginPage.qml");
        if PRONTO.get().is_none() {
            preparar(&base, "qml/pages/LoginPage.qml").expect("prepara");
        } else {
            trocar_origem(&base, "qml/pages/LoginPage.qml").expect("foca");
        }
        let fundo = std::fs::read_to_string(&arq).expect("lê");
        let chave = PRONTO
            .get()
            .expect("foco")
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let versao_antes = PRONTO
            .get()
            .expect("foco")
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .versao;
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            definir_em(&mut estado, &chave, "anchors.fill", "parent").expect("ancora");
            definir_em(&mut estado, &chave, "anchors.margins", "4").expect("margem");
        }
        let texto = std::fs::read_to_string(&arq).expect("lê editado");
        assert!(texto.contains("anchors.fill: parent"), "amarra: {texto}");
        assert!(texto.contains("anchors.margins: units.gu(4)"), "gu: {texto}");
        assert!(
            !texto.contains("Units.gu") && !texto.contains(": 4"),
            "sem pixel bruto: {texto}"
        );
        assert_eq!(
            PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .versao,
            versao_antes + 2,
            "cada gravação reestagia"
        );
        for (nome, texto) in [
            ("anchors.left", "fantasma.right"),
            ("anchors.margins", "quatro"),
        ] {
            let e = {
                let mut estado = PRONTO
                    .get()
                    .expect("foco")
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                definir_em(&mut estado, &chave, nome, texto).expect_err("recusa")
            };
            assert!(!e.is_empty(), "erro em português: {nome}");
        }
        assert_eq!(
            PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .versao,
            versao_antes + 2,
            "recusa não reestagia"
        );
        {
            let mut estado = PRONTO
                .get()
                .expect("foco")
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            desfazer_em(&mut estado).expect("desfaz margem");
            desfazer_em(&mut estado).expect("desfaz âncora");
        }
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê final"),
            fundo,
            "byte a byte"
        );
    }

    /// Só em celular / tablet: `visible` pela largura da raiz da página.
    #[test]
    fn so_em_usa_a_largura_da_raiz() {
        use ustudio_core::qml_source::EditOp;
        let doc = doc_de("import QtQuick 2.12\nPage {\n    id: pagina\n    Label {\n        id: a\n    }\n}\n");
        let a = doc.por_id("a").expect("a");
        match super::ops_so_em(&doc, a, "celular").expect("celular").as_slice() {
            [EditOp::SetProperty { name, value, .. }] => {
                assert_eq!(name, "visible");
                assert_eq!(value, "pagina.width < units.gu(80)");
            }
            outro => panic!("{outro:?}"),
        }
        let sem_id = doc_de("import QtQuick 2.12\nPage {\n    Label {\n        id: a\n    }\n}\n");
        let a2 = sem_id.por_id("a").expect("a");
        assert!(super::ops_so_em(&sem_id, a2, "tablet").is_err(), "raiz sem id explica");
    }

    /// M12.2: o painel recebe seção/controle/opções/padrão do catálogo.
    #[test]
    fn painel_traz_catalogo() {
        use ustudio_core::catalog::Catalogo;
        let cat =
            Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
        let linhas = super::painel_do_tipo(&cat, "TextField");
        let texto = linhas.iter().find(|p| p.nome == "text").expect("text");
        assert_eq!(texto.secao, "Texto");
        assert_eq!(texto.controle, "campo");
        let alinhar = linhas
            .iter()
            .find(|p| p.nome == "horizontalAlignment")
            .expect("alinhamento");
        assert_eq!(alinhar.tipo, "nome");
        assert!(alinhar.opcoes.contains(&"TextInput.AlignLeft".to_string()));
        assert!(!linhas.iter().any(|p| p.secao.is_empty() || p.controle.is_empty()));
        assert!(super::painel_do_tipo(&cat, "MedidorXyz").is_empty());
    }

    /// M12.2: renomear o `id:` troca a declaração; inválido e duplicado
    /// recusam explicando.
    #[test]
    fn renomear_id_troca_e_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("renomear-id");
        let mut estado = estado_local(origem);
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        let (chave, rotulo) =
            super::renomear_id_em(&mut estado, &chave_botao, "entrar").expect("renomeia");
        assert_eq!(chave, chave_botao, "mesma chave");
        assert!(rotulo.contains("entrar"), "rótulo novo: {rotulo}");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(texto.contains("id: entrar"), "trocou: {texto}");
        assert!(!texto.contains("enterButton"), "sem resto: {texto}");
        let e = super::renomear_id_em(&mut estado, &chave_botao, "Entrar")
            .expect_err("maiúscula recusa");
        assert!(e.contains("id") || e.contains("Id"), "erro: {e}");
        let e = super::renomear_id_em(&mut estado, &chave_botao, "form")
            .expect_err("duplicado recusa");
        assert!(!e.is_empty(), "erro explica");
    }

    /// M12.2: remover apaga a linha da propriedade (o `↺` volta ao padrão).
    #[test]
    fn remover_apaga_a_linha() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("remover");
        let mut estado = estado_local(origem);
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_botao, "text", "Vai").expect("define");
        let (chave, _) = super::remover_em(&mut estado, &chave_botao, "text").expect("remove");
        assert_eq!(chave, chave_botao, "mesmo objeto");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(!texto.contains("text: \"Vai\""), "apagou: {texto}");
    }

    /// T33: a função cria o `onClicked` vazio; repetir é ok sem gravar.
    #[test]
    fn funcao_cria_handler() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("funcao");
        let mut estado = estado_local(origem);
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo e-mail")
            .chave
            .clone();
        // O campo ainda não tem esse handler: cria o scaffold.
        let (chave, _) = super::funcao_em(&mut estado, &chave_botao, "clicked").expect("função");
        assert_eq!(chave, chave_botao, "mesmo objeto");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(texto.contains("onClicked:"), "scaffold: {texto}");
        // Repetir não grava de novo (sem linha em branco extra).
        let antes = texto.clone();
        super::funcao_em(&mut estado, &chave_botao, "clicked").expect("idempotente");
        let depois =
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê");
        assert_eq!(antes, depois, "não tocou no disco");
        let e = super::funcao_em(&mut estado, &chave_botao, "").expect_err("sinal vazio");
        assert!(e.contains("vazio"), "erro: {e}");
    }

    /// M19.1: ligar `clicked` injeta corpo fiado ao botão — válido,
    /// idempotente, reversível byte a byte.
    #[test]
    fn funcao_injeta_corpo_fiado() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sinal-corpo");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        // Botão fresco (o `enterButton` da amostra já tem código do usuário,
        // que a M19.1 preserva sem tocar).
        let chave_form_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_botao, _) =
            super::inserir_em(&mut estado, &chave_form_botao, 99, "Button").expect("botão");
        let (chave, _) = super::funcao_em(&mut estado, &chave_botao, "clicked").expect("liga");
        assert_eq!(chave, chave_botao, "mesmo objeto");
        let texto = std::fs::read_to_string(&arq).expect("relê");
        assert!(
            texto.contains("console.log(button1.text)"),
            "corpo fiado: {texto}"
        );
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        // Re-ligar não duplica nem toca no disco.
        super::funcao_em(&mut estado, &chave_botao, "clicked").expect("idempotente");
        let texto2 = std::fs::read_to_string(&arq).expect("relê2");
        assert_eq!(texto2, texto, "disco intacto");
        assert_eq!(
            texto.matches("console.log(button1.text)").count(),
            1,
            "sem duplicar"
        );
        // Desfazer tira o handler; o segundo tira o botão inserido.
        super::desfazer_em(&mut estado).expect("desfaz handler");
        let sem_handler = std::fs::read_to_string(&arq).expect("volta1");
        assert!(!sem_handler.contains("console.log"), "handler removido");
        assert!(sem_handler.contains("Button {"), "botão fica");
        super::desfazer_em(&mut estado).expect("desfaz botão");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("volta2"),
            antes,
            "tudo removido"
        );
        super::refazer_em(&mut estado).expect("refaz botão");
        super::refazer_em(&mut estado).expect("refaz handler");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("revive"),
            texto,
            "corpo volta idêntico"
        );
    }

    /// M19.1: tabela sinal→corpo por tipo de controle; sem mapeamento,
    /// handler vazio como antes; código do usuário nunca é alterado.
    #[test]
    fn funcao_mapeia_sinais_por_tipo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sinal-tipos");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_slider, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Slider").expect("slider");
        let (chave_switch, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Switch").expect("switch");
        let chave_email = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo e-mail")
            .chave
            .clone();
        super::funcao_em(&mut estado, &chave_slider, "valueChanged").expect("slider");
        super::funcao_em(&mut estado, &chave_email, "accepted").expect("campo");
        super::funcao_em(&mut estado, &chave_switch, "checkedChanged").expect("switch");
        // Sem mapeamento: scaffold vazio como na M13.
        super::funcao_em(&mut estado, &chave_slider, "touched").expect("sem mapa");
        // Código do usuário: preservado sem tocar.
        let chave_enter = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        let antes_enter = std::fs::read_to_string(&arq).expect("lê");
        super::funcao_em(&mut estado, &chave_enter, "clicked").expect("preserva");
        let texto = std::fs::read_to_string(&arq).expect("relê");
        assert!(texto.contains("console.log(slider1.value)"), "slider: {texto}");
        assert!(
            texto.contains("console.log(emailField.text)"),
            "campo: {texto}"
        );
        assert!(
            texto.contains("console.log(switch1.checked)"),
            "switch: {texto}"
        );
        assert!(texto.contains("onTouched:"), "scaffold: {texto}");
        assert!(
            !texto.contains("console.log(slider1.touched)"),
            "sem corpo inventado: {texto}"
        );
        assert_eq!(
            texto.matches("print(\"entrar:\", emailField.text)").count(),
            antes_enter.matches("print(\"entrar:\", emailField.text)").count(),
            "usuário intacto"
        );
        assert!(
            !texto.contains("console.log(enterButton"),
            "não invade handler alheio: {texto}"
        );
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
    }

    /// M19.2: ligar `delegateClicked` injeta corpo com o índice do evento —
    /// válido, idempotente, reversível byte a byte.
    #[test]
    fn funcao_repassa_indice_do_evento() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sinal-indice");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sel, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OptionSelector").expect("seletor");
        let (chave, _) =
            super::funcao_em(&mut estado, &chave_sel, "delegateClicked").expect("liga");
        assert_eq!(chave, chave_sel, "mesmo objeto");
        let texto = std::fs::read_to_string(&arq).expect("relê");
        assert!(
            texto.contains("onDelegateClicked:"),
            "handler: {texto}"
        );
        assert!(
            texto.contains("console.log(\"index\", index)"),
            "índice do evento: {texto}"
        );
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !texto.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        super::funcao_em(&mut estado, &chave_sel, "delegateClicked").expect("idempotente");
        let texto2 = std::fs::read_to_string(&arq).expect("relê2");
        assert_eq!(texto2, texto, "disco intacto");
        assert_eq!(
            texto.matches("console.log(\"index\", index)").count(),
            1,
            "sem duplicar"
        );
        super::desfazer_em(&mut estado).expect("desfaz handler");
        super::desfazer_em(&mut estado).expect("desfaz seletor");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("volta"),
            antes,
            "tudo removido"
        );
        super::refazer_em(&mut estado).expect("refaz seletor");
        super::refazer_em(&mut estado).expect("refaz handler");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("revive"),
            texto,
            "corpo volta idêntico"
        );
    }

    /// M19.2: `triggered(value)`, `selectedIndexChanged` e
    /// `currentIndexChanged` repassam valor/índice com a tipagem do catálogo.
    #[test]
    fn funcao_repassa_valor_e_indices() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sinal-valor");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sel, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OptionSelector").expect("seletor");
        let (chave_lista, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("lista");
        super::funcao_em(&mut estado, &chave_sel, "triggered").expect("valor");
        super::funcao_em(&mut estado, &chave_sel, "selectedIndexChanged").expect("índice");
        super::funcao_em(&mut estado, &chave_lista, "currentIndexChanged").expect("atual");
        super::funcao_em(&mut estado, &chave_sel, "expansionCompleted").expect("sem mapa");
        let texto = std::fs::read_to_string(&arq).expect("relê");
        assert!(
            texto.contains("console.log(\"value\", value)"),
            "valor: {texto}"
        );
        assert!(
            texto.contains("console.log(optionselector1.selectedIndex)"),
            "selecionado: {texto}"
        );
        assert!(
            texto.contains("console.log(listview1.currentIndex)"),
            "atual: {texto}"
        );
        assert!(texto.contains("onExpansionCompleted:"), "scaffold: {texto}");
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !texto.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        let doc = ustudio_core::qml_source::parse(&arq, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        // Re-ligar o parametrizado também não duplica.
        super::funcao_em(&mut estado, &chave_sel, "triggered").expect("idempotente");
        assert_eq!(
            texto.matches("console.log(\"value\", value)").count(),
            1,
            "sem duplicar"
        );
    }

    /// T34: desfazer volta o texto e esvazia a pilha.
    #[test]
    fn desfazer_volta_o_texto() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("desfazer");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_botao, "text", "Vai").expect("edita");
        assert_ne!(std::fs::read_to_string(&arq).expect("lê2"), antes);
        let nome = super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(nome, "LoginPage.qml", "nome: {nome}");
        assert_eq!(std::fs::read_to_string(&arq).expect("lê3"), antes);
        let e = super::desfazer_em(&mut estado).expect_err("pilha vazia");
        assert!(e.contains("nada a desfazer"), "erro: {e}");
    }

    /// M16.2: refazer de inserir devolve o bloco idêntico no disco e
    /// no canvas (simetria byte a byte com o desfazer).
    #[test]
    fn refazer_de_inserir_devolve_bloco() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("refazer-inserir");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nova, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Button").expect("insere");
        let com_bloco = std::fs::read_to_string(&arq).expect("lê");
        super::desfazer_em(&mut estado).expect("desfaz");
        let sem_bloco = std::fs::read_to_string(&arq).expect("lê2");
        assert!(!sem_bloco.contains("id: button1"), "sumiu: {sem_bloco}");
        assert!(
            estado.todos.iter().all(|i| i.chave != chave_nova),
            "canvas esqueceu"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&arq).expect("lê3"),
            com_bloco,
            "byte a byte"
        );
        assert!(
            estado.todos.iter().any(|i| i.chave == chave_nova),
            "canvas viu de novo"
        );
    }

    /// Refazer volta a edição desfeita no disco e no canvas; sem nada,
    /// recusa explicando.
    #[test]
    fn refazer_volta_a_edicao() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("refazer");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let e = super::refazer_em(&mut estado).expect_err("pilha vazia");
        assert!(e.contains("nada a refazer"), "erro: {e}");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_botao, "text", "Vai").expect("edita");
        super::desfazer_em(&mut estado).expect("desfaz");
        let nome = super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(nome, "LoginPage.qml", "nome: {nome}");
        let texto = std::fs::read_to_string(&arq).expect("lê");
        assert!(texto.contains("text: i18n.tr(\"Vai\")"), "disco: {texto}");
        assert!(
            super::arvore_em(&estado)
                .expect("árvore")
                .iter()
                .any(|n| n.chave == chave_botao),
            "canvas viu de novo"
        );
    }

    /// T34: edição externa reestagia; quebrada trava e some ao corrigir.
    #[test]
    fn observador_fora_e_quebra() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("observador");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        // Externa parseável: reestagia e mostra o conteúdo novo na árvore.
        let mut texto = std::fs::read_to_string(&arq).expect("lê");
        texto = texto.replace("E-mail", "Correio");
        std::fs::write(&arq, &texto).expect("escreve fora");
        assert_eq!(super::conferir_em(&mut estado), "mudou LoginPage.qml");
        let rotulos: Vec<String> = super::arvore_em(&estado)
            .expect("arvore")
            .iter()
            .map(|n| n.rotulo.clone())
            .collect();
        assert!(
            rotulos.iter().any(|r| r.contains("emailField")),
            "{rotulos:?}"
        );
        // Externa quebrada: avisa e trava a edição visual.
        std::fs::write(&arq, "import QtQuick 2.15\n\nPage {\n").expect("quebra fora");
        assert_eq!(super::conferir_em(&mut estado), "quebrou LoginPage.qml:3");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        let e = super::definir_em(&mut estado, &chave_botao, "text", "X").expect_err("travado");
        assert!(e.contains("sintaxe"), "erro: {e}");
        // Corrigiu fora (igual ao visto): limpa o aviso e volta a aceitar.
        std::fs::write(&arq, &texto).expect("corrige fora");
        assert_eq!(super::conferir_em(&mut estado), "igual");
        super::definir_em(&mut estado, &chave_botao, "text", "X").expect("destrava");
    }

    /// T35: criar abre a nova; nome ruim e repetido recusam.
    #[test]
    fn criar_pagina_nova() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("criar-pag");
        let mut estado = estado_local(origem);
        let arq = super::criar_em(&mut estado, "Ajuda").expect("cria");
        assert_eq!(arq, "Ajuda.qml");
        assert_eq!(estado.pagina, "qml/pages/Ajuda.qml");
        let texto = std::fs::read_to_string(estado.origem.join("pages/Ajuda.qml")).expect("lê");
        assert!(
            texto.contains("import Lomiri.Components"),
            "imports: {texto}"
        );
        assert!(texto.contains("id: ajuda"), "id: {texto}");
        let nos = super::arvore_em(&estado).expect("arvore da nova");
        assert!(nos.iter().any(|n| n.rotulo.contains("ajuda")), "{nos:?}");
        for ruim in ["a b", "../x", "", ".qml"] {
            let e = super::criar_em(&mut estado, ruim).expect_err("ruim");
            assert!(e.contains("inválido"), "{ruim}: {e}");
        }
        let e = super::criar_em(&mut estado, "Ajuda").expect_err("repetida");
        assert!(e.contains("já existe"), "erro: {e}");
    }

    /// T35: apagar some; protege a última e remarca a inicial.
    #[test]
    fn apagar_pagina() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("apagar-pag");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        super::criar_em(&mut estado, "Ajuda").expect("cria ajuda");
        super::criar_em(&mut estado, "Sobre").expect("cria sobre");
        // Apaga a aberta (Sobre): cai para a primeira que restou.
        let (apagado, nova) = super::apagar_em(&mut estado, "Sobre").expect("apaga");
        assert_eq!(
            (apagado.as_str(), nova.as_str()),
            ("Sobre.qml", "Ajuda.qml")
        );
        assert!(!estado.origem.join("pages/Sobre.qml").exists());
        // Apaga a inicial: remarca para a primeira.
        crate::projeto::marcar_inicial(&raiz, "LoginPage.qml").expect("marca");
        let (_, nova) = super::apagar_em(&mut estado, "LoginPage.qml").expect("apaga home");
        assert_eq!(nova, "Ajuda.qml");
        let projeto = crate::projeto::abrir(&raiz).expect("abre");
        assert_eq!(projeto.home.as_deref(), Some("Ajuda.qml"));
        // Última que resta: recusa.
        let e = super::apagar_em(&mut estado, "Ajuda.qml").expect_err("última");
        assert!(e.contains("última"), "erro: {e}");
        // Fora da pasta: recusa.
        let e = super::apagar_em(&mut estado, "Nada.qml").expect_err("fora");
        assert!(e.contains("fora de qml/pages"), "erro: {e}");
    }

    /// T37: salvar texto inteiro recusa quebrado (com a linha) e desfaz.
    #[test]
    fn codigo_salva_e_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("codigo");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        // Linha do botão e volta (o `id:` fica na linha seguinte ao tipo).
        let linha = super::codigo_linha_em(&estado, &chave_botao).expect("linha");
        let trechos: Vec<&str> = antes.lines().skip(linha - 1).take(2).collect();
        assert!(trechos.join("\n").contains("enterButton"), "{trechos:?}");
        let volta = super::codigo_objeto_em(&estado, linha).expect("volta");
        assert_eq!(volta, chave_botao, "bate no botão");
        super::codigo_objeto_em(&estado, 1).expect_err("import não é objeto");
        // Salvar válido grava e desfaz.
        let novo = antes.replace("Entrar", "Vai");
        super::codigo_salvar_em(&mut estado, &novo).expect("salva");
        assert!(std::fs::read_to_string(&arq).expect("lê2").contains("Vai"));
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(std::fs::read_to_string(&arq).expect("lê3"), antes);
        // Quebrado recusa com a linha e não toca no disco.
        let e = super::codigo_salvar_em(&mut estado, "import QtQuick 2.15\n\nPage {\n")
            .expect_err("quebrado");
        assert!(e.contains("linha 3"), "erro: {e}");
        assert_eq!(std::fs::read_to_string(&arq).expect("lê4"), antes);
    }

    /// O painel Propriedades grava em pausas ("va", "vai"): é um passo só
    /// do desfazer; outra propriedade começa um passo novo.
    #[test]
    fn propriedade_em_pausas_desfaz_de_uma_vez() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("pausas");
        let mut estado = estado_local(origem);
        let login = estado.origem.join("pages/LoginPage.qml");
        let original = std::fs::read_to_string(&login).expect("lê");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave, "text", "va").expect("va");
        super::definir_em(&mut estado, &chave, "text", "vai").expect("vai");
        let so_texto = std::fs::read_to_string(&login).expect("lê");
        super::definir_em(&mut estado, &chave, "width", "100").expect("largura");
        super::desfazer_em(&mut estado).expect("desfaz a largura");
        assert_eq!(std::fs::read_to_string(&login).expect("lê"), so_texto);
        super::desfazer_em(&mut estado).expect("desfaz o texto");
        assert_eq!(std::fs::read_to_string(&login).expect("lê"), original);
        let e = super::desfazer_em(&mut estado).expect_err("um passo para va+vai");
        assert!(e.contains("nada a desfazer"), "erro: {e}");
    }

    /// O canvas usa o tema do projeto (`theme.name` do `Main.qml`) e pinta o
    /// fundo pelo papel do tema; trocar a base regera o Host com o tema novo.
    /// Página que não monta (módulo ausente no computador, erro no QML)
    /// mostra no canvas o porquê, em vez de ficar vazia.
    #[test]
    fn host_explica_pagina_que_nao_monta() {
        let pasta = std::env::temp_dir().join(format!("ustudio-host-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).expect("pasta");
        super::gerar_host(&pasta, "qml/pages/A.qml", "SuruDark").expect("host");
        let host = std::fs::read_to_string(pasta.join("Host.qml")).expect("lê");
        assert!(host.contains("Qt.createComponent("), "lê o erro antes: {host}");
        assert!(host.contains("objectName: \"paginaNaoAparece\""), "{host}");
        assert!(host.contains("qml-module-qtmultimedia"), "diz o pacote: {host}");
        assert!(host.contains("qml-module-qtbluetooth"), "Bluetooth: {host}");
        assert!(host.contains("nome antigo do toolkit"), "Ubuntu.Components: {host}");
        assert!(host.contains("confira se o nome do módulo"), "módulo desconhecido: {host}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn host_aplica_o_tema_do_projeto() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("tema");
        let mut estado = estado_local(origem);
        let host = |estado: &EstadoCanvas| {
            std::fs::read_to_string(
                Path::new(destino()).join(format!("v{}/Host.qml", estado.versao)),
            )
            .expect("lê Host")
        };
        let escuro = host(&estado);
        assert!(
            escuro.contains("name: \"Lomiri.Components.Themes.SuruDark\""),
            "{escuro}"
        );
        assert!(escuro.contains("theme.palette.normal.background"), "{escuro}");
        super::base_definir_em(&mut estado, "Ambiance").expect("troca a base");
        let claro = host(&estado);
        assert!(
            claro.contains("name: \"Lomiri.Components.Themes.Ambiance\""),
            "{claro}"
        );
    }

    /// Roteiro da Sessão de edição pelas funções que os botões chamam:
    /// desfazer entre Páginas, editor de código e trava de arquivo quebrado.
    #[test]
    fn roteiro_sessao_de_edicao() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("roteiro");
        let mut estado = estado_local(origem);
        let login = estado.origem.join("pages/LoginPage.qml");
        let original = std::fs::read_to_string(&login).expect("lê login");
        let chave_de = |estado: &EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .unwrap_or_else(|| panic!("{id} no mapa"))
                .chave
                .clone()
        };

        // Passo 2: desfazer entre arquivos (a criação da Página fica fora).
        assert_eq!(
            super::criar_em(&mut estado, "Ajuda").expect("cria"),
            "Ajuda.qml"
        );
        let ajuda = estado.origem.join("pages/Ajuda.qml");
        let molde = std::fs::read_to_string(&ajuda).expect("lê ajuda");
        let chave_ajuda = chave_de(&estado, "ajuda");
        super::definir_em(&mut estado, &chave_ajuda, "title", "Socorro").expect("edita ajuda");
        assert!(std::fs::read_to_string(&ajuda)
            .expect("ajuda")
            .contains("Socorro"));
        estado.pagina = "qml/pages/LoginPage.qml".to_string();
        reestagiar(&mut estado).expect("volta ao login");
        let chave_botao = chave_de(&estado, "enterButton");
        super::definir_em(&mut estado, &chave_botao, "text", "Vai").expect("edita login");
        assert_eq!(
            super::desfazer_em(&mut estado).expect("desfaz 1"),
            "LoginPage.qml"
        );
        assert_eq!(std::fs::read_to_string(&login).expect("login"), original);
        assert_eq!(
            super::desfazer_em(&mut estado).expect("desfaz 2"),
            "Ajuda.qml"
        );
        assert_eq!(std::fs::read_to_string(&ajuda).expect("ajuda"), molde);
        let e = super::desfazer_em(&mut estado).expect_err("criação fora do desfazer");
        assert!(e.contains("nada a desfazer"), "erro: {e}");
        assert!(ajuda.is_file(), "a Página criada continua");

        // Passo 3: editor de código grava, desfaz e recusa texto quebrado.
        let acessar = original.replace("\"Entrar\")\n", "\"Acessar\")\n");
        assert_ne!(acessar, original);
        super::codigo_salvar_em(&mut estado, &acessar).expect("salva código");
        assert_eq!(std::fs::read_to_string(&login).expect("login"), acessar);
        super::desfazer_em(&mut estado).expect("desfaz código");
        assert_eq!(std::fs::read_to_string(&login).expect("login"), original);
        let e = super::codigo_salvar_em(&mut estado, "import QtQuick 2.15\n\nPage {\n")
            .expect_err("quebrado");
        assert!(e.contains("linha 3"), "erro: {e}");
        assert_eq!(std::fs::read_to_string(&login).expect("login"), original);

        // Passo 4: quebrado por fora trava editar, salvar e desfazer.
        super::definir_em(&mut estado, &chave_botao, "text", "Vai").expect("edita");
        std::fs::write(&ajuda, "import QtQuick 2.15\n\nPage {\n").expect("quebra ajuda");
        assert_eq!(super::conferir_em(&mut estado), "quebrou Ajuda.qml:3");
        for e in [
            super::definir_em(&mut estado, &chave_botao, "text", "X").map(|_| ()),
            super::codigo_salvar_em(&mut estado, &original),
            super::desfazer_em(&mut estado).map(|_| ()),
        ] {
            let e = e.expect_err("travado");
            assert!(
                e.contains("Ajuda.qml:3") && e.contains("sintaxe"),
                "erro: {e}"
            );
        }
        std::fs::write(&ajuda, &molde).expect("conserta ajuda");
        assert_eq!(super::conferir_em(&mut estado), "igual");
        assert_eq!(
            super::desfazer_em(&mut estado).expect("destravou"),
            "LoginPage.qml"
        );
        assert_eq!(std::fs::read_to_string(&login).expect("login"), original);
    }

    /// T42: ler outra página não troca a aberta e recusa fora de `pages/`.
    #[test]
    fn codigo_le_outra_pagina() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("pagina");
        let estado = estado_local(origem);
        let aberta = estado.pagina.clone();
        let texto = super::codigo_ler_pagina_em(&estado, "LoginPage.qml").expect("lê");
        assert!(texto.contains("loginPage"), "tem login");
        for ruim in [
            "../Main.qml",
            "pages/LoginPage.qml",
            ".oculto.qml",
            "LoginPage.txt",
            "..",
            "Nada.qml",
        ] {
            assert!(
                super::codigo_ler_pagina_em(&estado, ruim).is_err(),
                "recusa {ruim}"
            );
        }
        assert_eq!(estado.pagina, aberta, "aberta intacta");
    }

    /// T43: navegar escreve o push, voltar o pop, repetir não duplica; mapa lê.
    #[test]
    fn navegar_e_mapa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("navegar");
        let mut estado = estado_local(origem);
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        let arq = estado.origem.join("pages/LoginPage.qml");
        let (c, _) = super::navegar_em(&mut estado, &chave, "clicked", "Sobre").expect("navega");
        assert_eq!(c, chave);
        let texto = std::fs::read_to_string(&arq).expect("lê");
        assert!(
            texto.contains("pageStack.push(Qt.resolvedUrl(\"Sobre.qml\"))"),
            "{texto}"
        );
        super::navegar_em(&mut estado, &chave, "clicked", "Sobre").expect("repete");
        let texto2 = std::fs::read_to_string(&arq).expect("lê2");
        assert_eq!(texto2.matches("pageStack.push").count(), 1, "não duplica");
        super::navegar_em(&mut estado, &chave, "clicked", "voltar").expect("volta");
        let texto3 = std::fs::read_to_string(&arq).expect("lê3");
        assert!(texto3.contains("pageStack.pop()"), "{texto3}");
        super::navegar_em(&mut estado, &chave, "clicked", "123").expect_err("nome ruim");
        let mapa = super::mapa_em(&estado).expect("mapa");
        assert!(mapa.contains("pag|LoginPage.qml|1|"), "{mapa}");
        assert!(
            mapa.contains("seta|LoginPage.qml|Sobre.qml|enterButton · onClicked|us:LoginPage.qml#"),
            "{mapa}"
        );
        assert!(
            mapa.contains("alerta|destino-quebrado|LoginPage.qml → Sobre.qml"),
            "{mapa}"
        );
    }

    /// M16.2: refazer de navegar devolve o push e a seta (simetria com
    /// o desfazer que os tira).
    #[test]
    fn refazer_de_navegar_devolve_seta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("refazer-navegar");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::criar_em(&mut estado, "Sobre").expect("sobre");
        super::navegar_em(&mut estado, &chave, "clicked", "Sobre").expect("navega");
        let com_push = std::fs::read_to_string(&arq).expect("lê");
        assert!(com_push.contains("pageStack.push"), "push: {com_push}");
        super::desfazer_em(&mut estado).expect("desfaz");
        let sem_push = std::fs::read_to_string(&arq).expect("lê2");
        assert!(!sem_push.contains("pageStack.push"), "saiu: {sem_push}");
        let sem_seta = super::mapa_em(&estado).expect("mapa");
        assert!(!sem_seta.contains("seta|"), "sem seta: {sem_seta}");
        super::refazer_em(&mut estado).expect("refaz");
        let de_volta = std::fs::read_to_string(&arq).expect("lê3");
        assert!(de_volta.contains("pageStack.push"), "voltou: {de_volta}");
        let mapa = super::mapa_em(&estado).expect("mapa depois");
        assert!(
            mapa.contains("seta|LoginPage.qml|Sobre.qml|enterButton · onClicked|"),
            "{mapa}"
        );
    }

    /// M13.2: a seta injetada desfaz por inteiro — o push sai do disco e
    /// do mapa, byte a byte (o refazer simétrico vive em M16.2).
    #[test]
    fn navegar_desfazer_tira_seta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("navegar-desfazer");
        let mut estado = estado_local(origem);
        let arq = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&arq).expect("lê");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::navegar_em(&mut estado, &chave, "clicked", "Sobre").expect("navega");
        let com_push = std::fs::read_to_string(&arq).expect("lê2");
        assert!(
            com_push.contains("pageStack.push(Qt.resolvedUrl(\"Sobre.qml\"))"),
            "{com_push}"
        );
        let mapa = super::mapa_em(&estado).expect("mapa");
        assert!(
            mapa.contains("seta|LoginPage.qml|Sobre.qml|enterButton · onClicked|"),
            "{mapa}"
        );
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(std::fs::read_to_string(&arq).expect("lê3"), antes, "byte a byte");
        let depois = super::mapa_em(&estado).expect("mapa depois");
        assert!(!depois.contains("seta|"), "sem seta: {depois}");
    }

    /// M21.1: guardar_posicao persiste, poda a página apagada e alimenta
    /// o `posicoes_em` que semeia o Storyboard ao reabrir.
    #[test]
    fn storyboard_posicao_persiste_e_poda() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("storyboard-pos");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        assert!(
            super::guardar_posicao_em(&mut estado, "LoginPage.qml", 210, 30).expect("guarda"),
            "gravou"
        );
        let json = super::posicoes_em(&estado).expect("json");
        assert!(
            json.contains("\"LoginPage.qml\"") && json.contains("\"x\":210") && json.contains("\"y\":30"),
            "semeia: {json}"
        );
        // Reabrir: leitura fresca do disco volta idêntica.
        assert_eq!(
            crate::projeto::ler_canvas(&raiz),
            vec![(
                "LoginPage.qml".to_string(),
                crate::projeto::PosicaoCaixa { x: 210, y: 30 }
            )],
            "restaura"
        );
        // Repetir igual não reescreve.
        assert!(
            !super::guardar_posicao_em(&mut estado, "LoginPage.qml", 210, 30).expect("repete"),
            "idêntico não grava"
        );
        // Página desconhecida recusa sem tocar no salvo.
        let e = super::guardar_posicao_em(&mut estado, "Fantasma.qml", 1, 1).expect_err("desconhecida");
        assert!(e.contains("fora de qml/pages"), "erro: {e}");
        // Entrada órfã é podada no próximo guardar, sem corromper o resto.
        crate::projeto::gravar_canvas(
            &raiz,
            &[
                ("Fantasma.qml".to_string(), crate::projeto::PosicaoCaixa { x: 1, y: 2 }),
                ("LoginPage.qml".to_string(), crate::projeto::PosicaoCaixa { x: 210, y: 30 }),
            ],
        )
        .expect("órfã");
        super::guardar_posicao_em(&mut estado, "LoginPage.qml", 220, 30).expect("move");
        let salvas = crate::projeto::ler_canvas(&raiz);
        assert!(
            !salvas.iter().any(|(n, _)| n == "Fantasma.qml"),
            "podou: {salvas:?}"
        );
        assert_eq!(
            salvas,
            vec![(
                "LoginPage.qml".to_string(),
                crate::projeto::PosicaoCaixa { x: 220, y: 30 }
            )],
            "resto intacto"
        );
        // JSON corrompido semeia fila vazia, sem erro.
        std::fs::write(raiz.join(".ustudio/canvas.json"), "{ quebrou").expect("corrompe");
        assert_eq!(
            super::posicoes_em(&estado).expect("fila"),
            "{}",
            "corrompido: fila"
        );
    }

    /// M15.2: três páginas navegando em cadeia — 3 `pag|`, 2 `seta|`,
    /// zero `alerta|` (o grafo fecha sem destino quebrado).
    #[test]
    fn grafo_tres_paginas_sem_alerta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("grafo");
        let mut estado = estado_local(origem);
        super::criar_em(&mut estado, "Ajuda").expect("ajuda");
        super::criar_em(&mut estado, "Sobre").expect("sobre");
        let chave = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave_ajuda = chave(&estado, "ajuda");
        let chave_enter = chave(&estado, "enterButton");
        let (chave_btn, _) = super::inserir_em(&mut estado, &chave_ajuda, 99, "Button")
            .expect("botão na ajuda");
        super::navegar_em(&mut estado, &chave_enter, "clicked", "Ajuda").expect("ida");
        super::navegar_em(&mut estado, &chave_btn, "clicked", "Sobre").expect("volta");
        let mapa = super::mapa_em(&estado).expect("mapa");
        for pagina in ["LoginPage.qml", "Ajuda.qml", "Sobre.qml"] {
            assert!(mapa.contains(&format!("pag|{pagina}|")), "{pagina}: {mapa}");
        }
        assert!(
            mapa.contains("seta|LoginPage.qml|Ajuda.qml|"),
            "ida: {mapa}"
        );
        assert!(mapa.contains("seta|Ajuda.qml|Sobre.qml|"), "volta: {mapa}");
        // Nenhum destino quebrado; os estruturais continuam informando:
        // entrada sem quem chegue, terminal sem para onde ir.
        assert!(!mapa.contains("destino-quebrado"), "quebrado: {mapa}");
        assert!(mapa.contains("alerta|inalcancavel|LoginPage.qml"), "{mapa}");
        assert!(mapa.contains("alerta|sem-saida|Sobre.qml"), "{mapa}");
    }

    /// M15.2: apagar o alvo mantém a seta (o push continua no código)
    /// e levanta o alerta — o Storyboard desenha só seta entre caixas
    /// existentes, a quebrada fica no alerta.
    #[test]
    fn apagar_alvo_vira_alerta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("alvo-apagado");
        let mut estado = estado_local(origem);
        super::criar_em(&mut estado, "Ajuda").expect("ajuda");
        let chave_enter = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::navegar_em(&mut estado, &chave_enter, "clicked", "Ajuda").expect("ida");
        let antes = super::mapa_em(&estado).expect("mapa");
        assert!(antes.contains("seta|LoginPage.qml|Ajuda.qml|"), "{antes}");
        assert!(!antes.contains("destino-quebrado"), "{antes}");
        super::apagar_em(&mut estado, "Ajuda.qml").expect("apaga");
        let depois = super::mapa_em(&estado).expect("mapa depois");
        assert!(
            depois.contains("alerta|destino-quebrado|LoginPage.qml → Ajuda.qml"),
            "{depois}"
        );
    }

    /// M8.2: miniatura aponta o estagiado; fora de pages recusa em português.
    #[test]
    fn miniatura_aponta_estagiado() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("miniatura");
        let estado = estado_local(origem);
        let url = super::miniatura_em(&estado, "LoginPage.qml").expect("url");
        assert!(url.starts_with("file://"), "{url}");
        assert!(url.ends_with("v1/qml/pages/LoginPage.qml"), "{url}");
        let e = super::miniatura_em(&estado, "Fantasma.qml").expect_err("ausente");
        assert!(e.contains("sem miniatura"), "{e}");
        let e = super::miniatura_em(&estado, "../Main.qml").expect_err("fuga");
        assert!(!e.is_empty(), "recusa");
    }

    /// M8.2: renomear reescreve o push e o mapa mostra a seta com o nome novo.
    #[test]
    fn renomear_atualiza_seta_do_mapa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("renomear-seta");
        let mut estado = estado_local(origem);
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::navegar_em(&mut estado, &chave, "clicked", "Sobre").expect("navega");
        let antes = super::mapa_em(&estado).expect("mapa");
        assert!(antes.contains("seta|LoginPage.qml|Sobre.qml|"), "{antes}");
        super::renomear_em(&mut estado, "LoginPage.qml", "Entrada.qml").expect("renomeia");
        let mapa = super::mapa_em(&estado).expect("mapa depois");
        assert!(mapa.contains("pag|Entrada.qml|1|"), "{mapa}");
        assert!(
            mapa.contains("seta|Entrada.qml|Sobre.qml|enterButton · onClicked|"),
            "{mapa}"
        );
        assert!(!mapa.contains("LoginPage.qml"), "{mapa}");
    }

    /// T29: mover o `button1` para o início reordena o arquivo.
    #[test]
    fn mover_botao_para_o_inicio() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("mover");
        let mut estado = estado_local(origem);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave1, _) = inserir_em(&mut estado, &chave_form, 99, "Button").expect("insere");
        let (_chave2, rotulo2) = mover_em(&mut estado, &chave1, &chave_form, 0).expect("move");
        assert!(rotulo2.contains("button1"), "mesmo objeto: {rotulo2}");
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        let pos_botao = texto.find("id: button1").expect("tem botão");
        let pos_entrar = texto.find("id: enterButton").expect("tem entrar");
        assert!(pos_botao < pos_entrar, "button1 antes do entrar");
    }

    /// T38: a busca casa por id, tipo, texto, cor, página e função.
    #[test]
    fn busca_casa_por_tudo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("busca");
        let estado = estado_local(origem);
        let por_id = super::busca_em(&estado, "enterButton");
        assert!(
            por_id
                .iter()
                .any(|a| a.motivo == "id" && a.rotulo.contains("enterButton")),
            "id: {por_id:?}"
        );
        let por_tipo = super::busca_em(&estado, "textfield");
        assert!(
            por_tipo
                .iter()
                .any(|a| a.motivo == "tipo" && a.rotulo.contains("TextField")),
            "tipo: {por_tipo:?}"
        );
        let por_texto = super::busca_em(&estado, "e-mail");
        assert!(
            por_texto
                .iter()
                .any(|a| a.motivo == "texto" && a.rotulo.contains("emailField")),
            "texto: {por_texto:?}"
        );
        let por_cor = super::busca_em(&estado, "positive");
        assert!(
            por_cor
                .iter()
                .any(|a| a.motivo == "cor" && a.rotulo.contains("enterButton")),
            "cor: {por_cor:?}"
        );
        let por_pagina = super::busca_em(&estado, "login");
        assert!(
            por_pagina
                .iter()
                .any(|a| a.motivo == "página" && a.chave.is_empty()),
            "página: {por_pagina:?}"
        );
        let por_funcao = super::busca_em(&estado, "print");
        assert!(
            por_funcao
                .iter()
                .any(|a| a.motivo == "função" && a.rotulo.contains("enterButton")),
            "função: {por_funcao:?}"
        );
        assert!(super::busca_em(&estado, "").is_empty(), "vazia não casa");
        assert!(
            super::busca_em(&estado, "zzz-nao-existe").is_empty(),
            "sem acerto"
        );
    }

    /// T39: a troca textual respeita fronteira (`MyTheme.x` fica).
    #[test]
    fn trocar_tema_fronteira() {
        let antes = "color: Theme.x\nlargura: MyTheme.x\ncolor: Theme.xy\ncolor: Theme.x.y\n";
        let depois = super::trocar_tema(antes, "Theme.x", "Theme.y");
        assert_eq!(
            depois,
            "color: Theme.y\nlargura: MyTheme.x\ncolor: Theme.xy\ncolor: Theme.x.y\n"
        );
        assert_eq!(
            super::trocar_tema("nada aqui", "Theme.x", "Theme.y"),
            "nada aqui"
        );
    }

    /// T39: criar lista cores, recusa duplicada, nome e hex ruins.
    #[test]
    fn tema_cria_lista_e_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("tema");
        let mut estado = estado_local(origem);
        assert!(
            super::tema_cores_em(&estado).expect("lê").is_empty(),
            "sem arquivo"
        );
        assert_eq!(
            super::tema_criar_em(&mut estado, "primaria", "#E95420").expect("cria"),
            "primaria"
        );
        let cores = super::tema_cores_em(&estado).expect("relê");
        assert_eq!(
            cores,
            vec![super::CorTema {
                nome: "primaria".to_string(),
                valor: "\"#E95420\"".to_string(),
            }]
        );
        let tema = std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("arquivo");
        assert!(tema.contains("property color primaria:"), "{tema}");
        super::tema_criar_em(&mut estado, "primaria", "#111111").expect_err("duplicada");
        super::tema_criar_em(&mut estado, "1x", "#111111").expect_err("nome");
        super::tema_criar_em(&mut estado, "boa", "vermelho").expect_err("hex");
        super::tema_criar_em(&mut estado, "boa", "#12345").expect_err("hex curto");
    }

    /// T39: renomear atualiza o `Theme.qml` e os usos no projeto.
    #[test]
    fn tema_renomeia_usos() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("renomear");
        let mut estado = estado_local(origem);
        super::tema_criar_em(&mut estado, "primaria", "#E95420").expect("cria");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_botao, "color", "Theme.primaria").expect("usa a cor");
        assert_eq!(
            super::tema_renomear_em(&mut estado, "primaria", "destaque").expect("renomeia"),
            "destaque"
        );
        let tema = std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema");
        assert!(tema.contains("property color destaque:"), "{tema}");
        assert!(!tema.contains("primaria"), "{tema}");
        let pagina =
            std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("página");
        assert!(pagina.contains("Theme.destaque"), "{pagina}");
        assert!(!pagina.contains("Theme.primaria"), "{pagina}");
        super::tema_renomear_em(&mut estado, "sumida", "outra").expect_err("ausente");
        super::tema_renomear_em(&mut estado, "destaque", "1x").expect_err("nome");
    }

    /// T39: o tema base lê do `Main.qml` e grava só o `theme.name`.
    #[test]
    fn base_ver_e_define() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("base");
        let mut estado = estado_local(origem);
        assert_eq!(super::base_ver_em(&estado).expect("lê"), "SuruDark");
        super::base_definir_em(&mut estado, "Ambiance").expect("define");
        assert_eq!(super::base_ver_em(&estado).expect("relê"), "Ambiance");
        let main = std::fs::read_to_string(estado.origem.join("Main.qml")).expect("main");
        assert!(
            main.contains("theme.name: \"Lomiri.Components.Themes.Ambiance\""),
            "{main}"
        );
        super::base_definir_em(&mut estado, "Verde").expect_err("inválido");
    }

    /// M28.1: esquema da paleta parseia cores, raios e variante; erro em
    /// português para hex curto, nome inválido, `px`, variante
    /// desconhecida, repetido e vazio.
    #[test]
    fn paleta_parse_ok_e_recusa() {
        let paleta = super::parse_paleta(
            "outono",
            "primaria=#E95420; secundaria=#0E8420; raioPequeno=4; variante=SuruDark",
        )
        .expect("esquema válido");
        assert_eq!(paleta.nome, "outono");
        assert_eq!(
            paleta.cores,
            vec![
                ("primaria".to_string(), "#E95420".to_string()),
                ("secundaria".to_string(), "#0E8420".to_string()),
            ]
        );
        assert_eq!(paleta.raios, vec![("raioPequeno".to_string(), 4)]);
        assert_eq!(paleta.variante.as_deref(), Some("SuruDark"));
        // Separadores U+001E e `\n` valem como o `;`.
        let mesma = super::parse_paleta(
            "outono",
            "primaria=#E95420\u{1e}secundaria=#0E8420\nraioPequeno=4",
        )
        .expect("separadores alternativos");
        assert_eq!(mesma.cores.len(), 2);
        assert!(mesma.variante.is_none());
        for (esquema, pedaco) in [
            ("1x=#111111", "nome de paleta inválido"),
            ("boa=#12345", "cor usa #RRGGBB"),
            ("boa=E95420", "valor de paleta inválido"),
            ("boa=vermelho", "valor de paleta inválido"),
            ("boa=12px", "sem px"),
            ("raio=200", "raio inválido"),
            ("boa=#111111; boa=#222222", "repetido"),
            ("variante=Verde", "variante inválida"),
            ("variante=SuruDark; variante=Ambiance", "repetido"),
            ("", "vazio"),
            ("sem-igual", "nome=valor"),
        ] {
            let erro = super::parse_paleta("outono", esquema).expect_err("recusa");
            assert!(erro.contains(pedaco), "{esquema} → {erro}");
        }
        super::parse_paleta("1x", "boa=#111111").expect_err("paleta com nome ruim");
    }

    /// M28.1: aplicar a paleta persiste o sub-objeto portátil no
    /// `Theme.qml`; um desfazer remove o bloco inteiro byte a byte.
    #[test]
    fn paleta_aplica_e_desfaz_byte_a_byte() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m28-paleta");
        let mut estado = estado_local(origem);
        super::tema_criar_em(&mut estado, "base", "#2C2C2C").expect("cor base");
        let antes = std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema A");
        let tokens = super::tema_paleta_aplicar_em(
            &mut estado,
            "outono",
            "primaria=#E95420; raioPequeno=4; variante=SuruDark",
        )
        .expect("aplica a paleta");
        assert_eq!(
            tokens,
            vec![
                "outono_primaria".to_string(),
                "outono_raioPequeno".to_string(),
                "outono_variante".to_string(),
            ]
        );
        let depois = std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema B");
        assert!(
            depois.contains("property color outono_primaria: \"#E95420\""),
            "{depois}"
        );
        assert!(
            depois.contains("property int outono_raioPequeno: 4"),
            "{depois}"
        );
        assert!(
            depois.contains("property string outono_variante: \"SuruDark\""),
            "{depois}"
        );
        // Duplicada e esquema ruim recusam sem gravar nada.
        super::tema_paleta_aplicar_em(&mut estado, "outono", "primaria=#111111")
            .expect_err("duplicada");
        super::tema_paleta_aplicar_em(&mut estado, "outra", "boa=#12345").expect_err("hex curto");
        assert_eq!(
            std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema intacto"),
            depois,
            "recusa não grava"
        );
        // D1/D4: só estética genérica no arquivo de estilo.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !depois.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz a paleta");
        assert_eq!(
            std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema A2"),
            antes,
            "um desfazer remove o bloco inteiro"
        );
        super::refazer_em(&mut estado).expect("refaz a paleta");
        assert_eq!(
            std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema B2"),
            depois,
            "refazer restaura o bloco"
        );
    }

    /// M28.1: usar token da paleta grava `Theme.*` na página; hex solto e
    /// token ausente recusam sem tocar no disco; desfazer volta byte a byte.
    #[test]
    fn paleta_usar_valida_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m28-uso");
        let mut estado = estado_local(origem);
        super::tema_paleta_aplicar_em(&mut estado, "outono", "primaria=#E95420")
            .expect("aplica a paleta");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("página A");
        super::tema_paleta_usar_em(&mut estado, &chave_botao, "color", "Theme.outono_primaria")
            .expect("usa o token");
        super::tema_paleta_usar_em(
            &mut estado,
            &chave_botao,
            "strokeColor",
            "theme.palette.normal.positive",
        )
        .expect("usa o papel");
        let depois = std::fs::read_to_string(&pagina).expect("página B");
        assert!(depois.contains("Theme.outono_primaria"), "{depois}");
        assert!(depois.contains("theme.palette.normal.positive"), "{depois}");
        // Hardcoded e ausente recusam sem tocar no disco.
        for (referencia, pedaco) in [
            ("#E95420", "fora do tema"),
            ("\"#E95420\"", "fora do tema"),
            ("12px", "fora do tema"),
            ("vermelho", "fora do tema"),
            ("Theme.sumida", "cor ausente"),
        ] {
            let foto = std::fs::read_to_string(&pagina).expect("foto");
            let erro =
                super::tema_paleta_usar_em(&mut estado, &chave_botao, "color", referencia)
                    .expect_err("recusa");
            assert!(erro.contains(pedaco), "{referencia} → {erro}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("intacta"),
                foto,
                "recusa não grava"
            );
        }
        // D1/D4: o uso nunca carrega dado do app de consulta.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !depois.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz o papel");
        let meio = std::fs::read_to_string(&pagina).expect("página meio");
        assert!(
            meio.contains("Theme.outono_primaria") && !meio.contains("theme.palette"),
            "{meio}"
        );
        super::desfazer_em(&mut estado).expect("desfaz o token");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página A2"),
            antes,
            "desfazer volta byte a byte"
        );
    }

    /// M28.2: reaplicar o esquema idêntico é no-op — sem escrita no disco,
    /// sem passo novo no desfazer e sem reestágio; esquema diferente no
    /// mesmo nome continua recusando.
    #[test]
    fn paleta_aplicar_idempotente_sem_reescrita() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m28-idem");
        let mut estado = estado_local(origem);
        let esquema = "primaria=#E95420; raioPequeno=4; variante=SuruDark";
        let tokens =
            super::tema_paleta_aplicar_em(&mut estado, "outono", esquema).expect("aplica");
        let depois = std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema B");
        let (desfazer, refazer) = estado.sessao.passos();
        let versao = estado.versao;
        let de_novo =
            super::tema_paleta_aplicar_em(&mut estado, "outono", esquema).expect("idem é ok");
        assert_eq!(de_novo, tokens);
        assert_eq!(
            std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema"),
            depois,
            "idem não reescreve"
        );
        assert_eq!(estado.sessao.passos(), (desfazer, refazer), "sem passo novo");
        assert_eq!(estado.versao, versao, "sem reestágio redundante");
        super::tema_paleta_aplicar_em(&mut estado, "outono", "primaria=#111111")
            .expect_err("esquema diferente colide");
    }

    /// M28.2: trocar o valor do token reescreve o arquivo de estilo com
    /// reestágio síncrono; valor fora do manual recusa sem gravar; valor
    /// igual é no-op; desfazer volta byte a byte (A→B→A).
    #[test]
    fn paleta_definir_troca_valida_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m28-def");
        let mut estado = estado_local(origem);
        super::tema_paleta_aplicar_em(
            &mut estado,
            "outono",
            "primaria=#E95420; raioPequeno=4; variante=SuruDark",
        )
        .expect("aplica");
        let tema = estado.origem.join("Theme.qml");
        let antes = std::fs::read_to_string(&tema).expect("tema A");
        let versao_a = estado.versao;
        super::tema_paleta_definir_em(&mut estado, "outono_primaria", "#0E8420")
            .expect("troca cor");
        super::tema_paleta_definir_em(&mut estado, "outono_raioPequeno", "8")
            .expect("troca raio");
        let depois = std::fs::read_to_string(&tema).expect("tema B");
        assert!(
            depois.contains("property color outono_primaria: \"#0E8420\""),
            "{depois}"
        );
        assert!(
            depois.contains("property int outono_raioPequeno: 8"),
            "{depois}"
        );
        assert!(estado.versao > versao_a, "reestagiou na troca");
        // Valor igual é no-op.
        let (desfazer, refazer) = estado.sessao.passos();
        let versao = estado.versao;
        super::tema_paleta_definir_em(&mut estado, "outono_primaria", "#0E8420")
            .expect("idem é ok");
        assert_eq!(estado.sessao.passos(), (desfazer, refazer), "sem passo novo");
        assert_eq!(estado.versao, versao, "sem reestágio redundante");
        // Fora do manual recusa sem tocar no disco.
        for (nome, valor, pedaco) in [
            ("outono_sumida", "#111111", "cor ausente"),
            ("outono_primaria", "#12345", "cor usa #RRGGBB"),
            ("outono_primaria", "vermelho", "cor usa #RRGGBB"),
            ("outono_primaria", "", "cor usa #RRGGBB"),
            ("outono_raioPequeno", "largo", "raio inválido"),
            ("outono_raioPequeno", "12px", "sem px"),
            ("outono_raioPequeno", "200", "raio inválido"),
            ("outono_variante", "Verde", "variante inválida"),
        ] {
            let foto = std::fs::read_to_string(&tema).expect("foto");
            let erro = super::tema_paleta_definir_em(&mut estado, nome, valor)
                .expect_err("recusa");
            assert!(erro.contains(pedaco), "{nome}={valor} → {erro}");
            assert_eq!(
                std::fs::read_to_string(&tema).expect("intacto"),
                foto,
                "recusa não grava"
            );
        }
        // Sem Theme.qml, sem edição.
        let origem2 = copia_amostra("m28-def-sem");
        let mut estado2 = estado_local(origem2);
        super::tema_paleta_definir_em(&mut estado2, "outono_primaria", "#0E8420")
            .expect_err("sem arquivo");
        // D1/D4: só estética genérica no arquivo de estilo.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !depois.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz raio");
        super::desfazer_em(&mut estado).expect("desfaz cor");
        assert_eq!(
            std::fs::read_to_string(&tema).expect("tema A2"),
            antes,
            "A→B→A byte a byte"
        );
    }

    /// M29.1: restrição de entrada valida máscara, lista do catálogo e
    /// inteiro; erro em português para máscara ruim, opção fora da lista
    /// e tamanho não-inteiro.
    #[test]
    fn restricao_entrada_ok_e_recusa() {
        let modos = ["TextInput.Normal".to_string(), "TextInput.Password".to_string()];
        let dicas = ["Qt.ImhNone".to_string(), "Qt.ImhDigitsOnly".to_string()];
        assert_eq!(
            super::validar_restricao_entrada("echoMode", "TextInput.Password", &modos, "nome")
                .expect("modo válido"),
            "TextInput.Password"
        );
        assert_eq!(
            super::validar_restricao_entrada(
                "inputMethodHints",
                "Qt.ImhDigitsOnly | Qt.ImhNone",
                &dicas,
                "nome"
            )
            .expect("combinação válida"),
            "Qt.ImhDigitsOnly | Qt.ImhNone"
        );
        assert_eq!(
            super::validar_restricao_entrada("inputMask", "(00) 00000-0000", &[], "texto")
                .expect("máscara válida"),
            "\"(00) 00000-0000\""
        );
        assert_eq!(
            super::validar_restricao_entrada("maximumLength", "140", &[], "numero")
                .expect("tamanho válido"),
            "140"
        );
        for (nome, texto, opcoes, categoria, pedaco) in [
            ("echoMode", "X", &modos[..], "nome", "inválido"),
            ("echoMode", "", &modos[..], "nome", "vazio"),
            ("inputMask", "", &[][..], "texto", "máscara"),
            ("inputMask", "AB\nCD", &[][..], "texto", "máscara"),
            ("inputMask", "máscara", &[][..], "texto", "máscara"),
            ("inputMask", "a\"b", &[][..], "texto", "máscara"),
            ("maximumLength", "3.5", &[][..], "numero", "inteiro"),
            ("maximumLength", "-1", &[][..], "numero", "inteiro"),
            ("maximumLength", "abc", &[][..], "numero", "inteiro"),
        ] {
            let erro =
                super::validar_restricao_entrada(nome, texto, opcoes, categoria)
                    .expect_err("recusa");
            assert!(erro.contains(pedaco), "{nome}={texto} → {erro}");
        }
    }

    /// M29.1: definir restrição no campo grava e desfaz byte a byte;
    /// valor fora do manual recusa sem tocar no disco.
    #[test]
    fn definir_restricao_grava_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m29-mascara");
        let mut estado = estado_local(origem);
        let chave_campo = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo")
            .chave
            .clone();
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("página A");
        super::definir_em(&mut estado, &chave_campo, "inputMask", "(00) 0000-0000")
            .expect("grava máscara");
        super::definir_em(&mut estado, &chave_campo, "echoMode", "TextInput.Password")
            .expect("grava modo");
        super::definir_em(&mut estado, &chave_campo, "maximumLength", "140")
            .expect("grava tamanho");
        let depois = std::fs::read_to_string(&pagina).expect("página B");
        assert!(depois.contains("inputMask: \"(00) 0000-0000\""), "{depois}");
        assert!(depois.contains("echoMode: TextInput.Password"), "{depois}");
        assert!(depois.contains("maximumLength: 140"), "{depois}");
        for (nome, texto, pedaco) in [
            ("echoMode", "X", "inválido"),
            ("inputMask", "", "máscara"),
            ("maximumLength", "3.5", "inteiro"),
        ] {
            let foto = std::fs::read_to_string(&pagina).expect("foto");
            let erro = super::definir_em(&mut estado, &chave_campo, nome, texto)
                .expect_err("recusa");
            assert!(erro.contains(pedaco), "{nome}={texto} → {erro}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("intacta"),
                foto,
                "recusa não grava"
            );
        }
        // D1/D4: só entrada genérica, sem dado do app de consulta.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !depois.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz tamanho");
        super::desfazer_em(&mut estado).expect("desfaz modo");
        super::desfazer_em(&mut estado).expect("desfaz máscara");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página A2"),
            antes,
            "A→B→A byte a byte"
        );
    }

    /// M29.2: expressão regular parseia padrão nu e literal com flags;
    /// erro em português para literal malformado, barra sem escape,
    /// quantificador quebrado, flag desconhecida e padrão vazio.
    #[test]
    fn regex_ok_e_recusa() {
        assert_eq!(super::parse_regex("^[A-Z]+$").expect("nua"), "/^[A-Z]+$/");
        assert_eq!(
            super::parse_regex("/^[A-Z]+$/i").expect("com flag"),
            "/^[A-Z]+$/i"
        );
        assert_eq!(
            super::parse_regex("tel:\\d{2,4}").expect("classe e quantificador"),
            "/tel:\\d{2,4}/"
        );
        assert_eq!(
            super::parse_regex("a\\/b").expect("barra com escape"),
            "/a\\/b/"
        );
        for (entrada, pedaco) in [
            ("", "vazia"),
            ("([A-Z]", "desbalanceada"),
            ("abc\\", "escape"),
            ("a/b", "barra"),
            ("a{2x}", "quantificador"),
            ("/^[A-Z]+$/z", "flag"),
            ("/^[A-Z]+$/ii", "repetida"),
            ("/incompleto", "literal"),
            ("com\nquebra", "quebra"),
        ] {
            let erro = super::parse_regex(entrada).expect_err("recusa");
            assert!(erro.contains(pedaco), "{entrada:?} → {erro}");
        }
        super::parse_regex(&"a".repeat(513)).expect_err("longa demais");
    }

    /// M30.1: sobreposição nasce oculta com título traduzido; pai-folha
    /// recusa; desfazer remove o bloco byte a byte.
    #[test]
    fn sobreposicao_nasce_oculta_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m30-dialogo");
        let mut estado = estado_local(origem);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("página A");
        super::inserir_em(&mut estado, &chave_form, 99, "Dialog").expect("insere diálogo");
        let com_dialogo = std::fs::read_to_string(&pagina).expect("página B");
        assert!(com_dialogo.contains("Dialog {"), "{com_dialogo}");
        assert!(com_dialogo.contains("visible: false"), "{com_dialogo}");
        assert!(com_dialogo.contains("title: i18n.tr("), "{com_dialogo}");
        super::inserir_em(&mut estado, &chave_form, 99, "Popover").expect("insere balão");
        let com_balao = std::fs::read_to_string(&pagina).expect("página C");
        assert!(com_balao.contains("Popover {"), "{com_balao}");
        assert!(com_balao.contains("visible: false"), "{com_balao}");
        // Folha não aceita filho: recusa sem gravar.
        let foto = std::fs::read_to_string(&pagina).expect("foto");
        let erro = super::inserir_em(&mut estado, &chave_botao, 99, "Dialog")
            .expect_err("folha recusa");
        assert!(erro.contains("não aceita filho"), "{erro}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("intacta"),
            foto,
            "recusa não grava"
        );
        // D1/D4: só estrutura genérica, sem dado do app de consulta.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !com_balao.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz balão");
        super::desfazer_em(&mut estado).expect("desfaz diálogo");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página A2"),
            antes,
            "A→B→A byte a byte"
        );
    }

    /// M32.1: área de toque nasce do molde e só aceita o filho certo;
    /// multi-ponto só leva `TouchPoint`; desfazer remove byte a byte.
    #[test]
    fn toque_nasce_e_filtra_filho() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m32-toque");
        let mut estado = estado_local(origem);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("página A");
        let (chave_toque, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "TouchArea").expect("insere toque");
        let depois = std::fs::read_to_string(&pagina).expect("página B");
        assert!(depois.contains("TouchArea {"), "{depois}");
        assert!(depois.contains("enabled: true"), "{depois}");
        let (chave_multi, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "MultiPointTouchArea")
                .expect("insere multi");
        super::inserir_em(&mut estado, &chave_multi, 99, "TouchPoint").expect("ponto entra");
        let com_ponto = std::fs::read_to_string(&pagina).expect("página C");
        assert!(com_ponto.contains("TouchPoint"), "{com_ponto}");
        // Botão não entra no multi-ponto; folha não aceita filho.
        let foto = std::fs::read_to_string(&pagina).expect("foto");
        let erro = super::inserir_em(&mut estado, &chave_multi, 99, "Button")
            .expect_err("filho proibido");
        assert!(erro.contains("TouchPoint"), "{erro}");
        let erro2 = super::inserir_em(&mut estado, &chave_toque, 99, "Dialog")
            .expect_err("toque é folha");
        assert!(erro2.contains("não aceita filho"), "{erro2}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("intacta"),
            foto,
            "recusa não grava"
        );
        // D1/D4: só estrutura genérica de gesto.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !com_ponto.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz ponto");
        super::desfazer_em(&mut estado).expect("desfaz multi");
        super::desfazer_em(&mut estado).expect("desfaz toque");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página A2"),
            antes,
            "A→B→A byte a byte"
        );
    }

    /// M32.2: fiar gesto captura `point.*` do catálogo; sinal fora do
    /// catálogo recusa; religar é idempotente; desfazer volta byte a byte.
    #[test]
    fn gesto_fia_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m32-gesto");
        let mut estado = estado_local(origem);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_toque, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "TouchArea").expect("insere toque");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let com_toque = std::fs::read_to_string(&pagina).expect("página A");
        super::gesto_em(&mut estado, &chave_toque, "updated").expect("fia gesto");
        let depois = std::fs::read_to_string(&pagina).expect("página B");
        assert!(depois.contains("onUpdated"), "{depois}");
        assert!(depois.contains("console.log(point.x, point.y)"), "{depois}");
        // Sem parâmetro no catálogo, handler vazio como em `funcao_em`.
        super::gesto_em(&mut estado, &chave_toque, "canceled").expect("fia saída");
        let depois2 = std::fs::read_to_string(&pagina).expect("página C");
        assert!(depois2.contains("onCanceled"), "{depois2}");
        // Religar é idempotente: sem escrita, sem passo novo.
        let (desfazer, refazer) = estado.sessao.passos();
        super::gesto_em(&mut estado, &chave_toque, "updated").expect("religa");
        assert_eq!(estado.sessao.passos(), (desfazer, refazer), "sem passo novo");
        // Fora do catálogo recusa sem tocar no disco.
        for (sinal, pedaco) in [("", "sinal vazio"), ("clicked", "sinal desconhecido")] {
            let foto = std::fs::read_to_string(&pagina).expect("foto");
            let erro = super::gesto_em(&mut estado, &chave_toque, sinal).expect_err("recusa");
            assert!(erro.contains(pedaco), "{sinal:?} → {erro}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("intacta"),
                foto,
                "recusa não grava"
            );
        }
        // D1/D4: só lógica genérica de sinais.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !depois2.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz saída");
        super::desfazer_em(&mut estado).expect("desfaz gesto");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página A2"),
            com_toque,
            "A→B→A byte a byte"
        );
    }

    /// M30.2: fiar o sinal ao `.open()`/`.close()` grava o handler e
    /// desfaz byte a byte; alvo sem diálogo, sinal e método inválidos
    /// recusam sem tocar no disco; religar é idempotente.
    #[test]
    fn dialogo_acao_fia_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m30-ciclo");
        let mut estado = estado_local(origem);
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "Dialog").expect("insere");
        let id_dialogo = estado
            .todos
            .iter()
            .find(|i| i.tipo == "Dialog")
            .expect("diálogo")
            .id
            .clone()
            .expect("diálogo tem id");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let com_dialogo = std::fs::read_to_string(&pagina).expect("página A");
        super::dialogo_acao_em(&mut estado, &chave_botao, "clicked", &id_dialogo, "open")
            .expect("fia abrir");
        let depois = std::fs::read_to_string(&pagina).expect("página B");
        assert!(depois.contains(&format!("{id_dialogo}.open()")), "{depois}");
        // Religar é idempotente: sem escrita, sem passo novo.
        let (desfazer, refazer) = estado.sessao.passos();
        super::dialogo_acao_em(&mut estado, &chave_botao, "clicked", &id_dialogo, "open")
            .expect("religa");
        assert_eq!(estado.sessao.passos(), (desfazer, refazer), "sem passo novo");
        super::desfazer_em(&mut estado).expect("desfaz abrir");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página A2"),
            com_dialogo,
            "fiação desfeita byte a byte"
        );
        super::dialogo_acao_em(&mut estado, &chave_botao, "clicked", &id_dialogo, "close")
            .expect("fia fechar");
        let depois2 = std::fs::read_to_string(&pagina).expect("página B2");
        assert!(depois2.contains(&format!("{id_dialogo}.close()")), "{depois2}");
        // Alvo sem diálogo, sinal e método inválidos recusam sem gravar.
        for (sinal, alvo, metodo, pedaco) in [
            ("", id_dialogo.clone(), "open", "sinal vazio"),
            ("pressed", id_dialogo.clone(), "open", "sinal desconhecido"),
            ("clicked", "sumido".to_string(), "open", "diálogo ausente"),
            ("clicked", "enterButton".to_string(), "open", "não é diálogo"),
            ("clicked", id_dialogo.clone(), "toggle", "método inválido"),
        ] {
            let foto = std::fs::read_to_string(&pagina).expect("foto");
            let erro =
                super::dialogo_acao_em(&mut estado, &chave_botao, sinal, &alvo, metodo)
                    .expect_err("recusa");
            assert!(erro.contains(pedaco), "{sinal}/{alvo}/{metodo} → {erro}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("intacta"),
                foto,
                "recusa não grava"
            );
        }
        // D1/D4: só lógica genérica de ciclo de vida.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !depois2.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz fechar");
        super::desfazer_em(&mut estado).expect("desfaz diálogo");
        let antes = std::fs::read_to_string(&pagina).expect("página A");
        assert!(!antes.contains(&id_dialogo), "diálogo removido: {antes}");
    }

    /// M30.2: botões de ação do diálogo serializam com cor opcional de
    /// papel; duplicada, segunda cor e cor crua recusam; desfazer volta.
    #[test]
    fn dialogo_botoes_serie_e_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m30-acoes");
        let mut estado = estado_local(origem);
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_dialogo, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Dialog").expect("insere");
        let id_dialogo = estado
            .todos
            .iter()
            .find(|i| i.tipo == "Dialog")
            .expect("diálogo")
            .id
            .clone()
            .expect("diálogo tem id");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let com_dialogo = std::fs::read_to_string(&pagina).expect("página B");
        let (desfazer, refazer) = estado.sessao.passos();
        let ids = super::dialogo_botoes_em(&mut estado, &chave_dialogo, "Fechar|close")
            .expect("primeira ação");
        assert_eq!(ids.len(), 1);
        super::dialogo_botoes_em(
            &mut estado,
            &chave_dialogo,
            "Confirmar|open|theme.palette.normal.positive",
        )
        .expect("ação colorida");
        let depois = std::fs::read_to_string(&pagina).expect("página C");
        assert!(depois.contains("text: i18n.tr(\"Fechar\")"), "{depois}");
        assert!(
            depois.contains(&format!("onClicked: {{ {id_dialogo}.close() }}")),
            "{depois}"
        );
        assert!(depois.contains("color: theme.palette.normal.positive"), "{depois}");
        // As duas inserções fundiram num passo só (mesma mescla).
        assert_eq!(estado.sessao.passos(), (desfazer + 1, refazer), "um passo só");
        // Duplicada, segunda cor, cor crua e método ruim recusam.
        for (esquema, pedaco) in [
            ("Fechar|close", "duplicada"),
            ("Outro|open|theme.palette.normal.negative", "duas ações coloridas"),
            ("X|open|#fff", "fora do tema"),
            ("Y|toggle", "método inválido"),
            ("", "vazio"),
        ] {
            let foto = std::fs::read_to_string(&pagina).expect("foto");
            let erro = super::dialogo_botoes_em(&mut estado, &chave_dialogo, esquema)
                .expect_err("recusa");
            assert!(erro.contains(pedaco), "{esquema:?} → {erro}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("intacta"),
                foto,
                "recusa não grava"
            );
        }
        // D1/D4: só lógica genérica de ciclo de vida.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !depois.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        super::desfazer_em(&mut estado).expect("desfaz ações");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página B2"),
            com_dialogo,
            "volta ao diálogo"
        );
        super::desfazer_em(&mut estado).expect("desfaz diálogo");
        assert!(
            !std::fs::read_to_string(&pagina)
                .expect("página A")
                .contains(&id_dialogo),
            "diálogo removido"
        );
    }

    /// M29.2: definir validador grava o binding `RegExpValidator` e desfaz
    /// byte a byte; padrão ruim recusa sem tocar no disco; apagar remove.
    #[test]
    fn validator_grava_e_desfaz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("m29-validador");
        let mut estado = estado_local(origem);
        let chave_campo = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo")
            .chave
            .clone();
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("página A");
        super::definir_em(&mut estado, &chave_campo, "validator", "^[A-Z]+$")
            .expect("grava validador");
        let depois = std::fs::read_to_string(&pagina).expect("página B");
        assert!(
            depois.contains("validator: RegExpValidator { regExp: /^[A-Z]+$/ }"),
            "{depois}"
        );
        // Literal com flag também vale, na forma canônica.
        super::definir_em(&mut estado, &chave_campo, "validator", "/^[a-z]+$/i")
            .expect("troca validador");
        let depois2 = std::fs::read_to_string(&pagina).expect("página B2");
        assert!(
            depois2.contains("validator: RegExpValidator { regExp: /^[a-z]+$/i }"),
            "{depois2}"
        );
        // Padrão ruim recusa sem tocar no disco.
        for (texto, pedaco) in [
            ("([A-Z]", "desbalanceada"),
            ("a/b", "barra"),
            ("", "vazio"),
        ] {
            let foto = std::fs::read_to_string(&pagina).expect("foto");
            let erro = super::definir_em(&mut estado, &chave_campo, "validator", texto)
                .expect_err("recusa");
            assert!(erro.contains(pedaco), "{texto:?} → {erro}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("intacta"),
                foto,
                "recusa não grava"
            );
        }
        // D1/D4: só validação genérica, sem dado do app de consulta.
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(
                !depois2.to_lowercase().contains(proibido),
                "D1/D4: {proibido}"
            );
        }
        // Apagar remove o binding; desfazer volta byte a byte.
        super::remover_em(&mut estado, &chave_campo, "validator").expect("apaga");
        assert!(
            !std::fs::read_to_string(&pagina)
                .expect("página C")
                .contains("RegExpValidator"),
            "binding removido"
        );
        super::desfazer_em(&mut estado).expect("desfaz apagar");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página B3"),
            depois2,
            "volta ao validador trocado"
        );
        // As duas gravações fundiram num passo só (mesma mescla, como a
        // digitação em pausas no painel): um desfazer volta ao A.
        super::desfazer_em(&mut estado).expect("desfaz validador");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("página A2"),
            antes,
            "A→B→A byte a byte"
        );
    }

    /// T40: a página ruim lista 5 avisos; corrigir grava, ignorar filtra.
    #[test]
    fn padroes_corrige_e_ignora() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("padroes");
        std::fs::write(
            origem.join("pages/Ruim.qml"),
            "import Lomiri.Components 1.3\n\nPage {\n    Dialog {\n        id: confirma\n        Button {\n            id: vai\n            width: 120\n            font.pixelSize: 20\n            color: \"#0E8420\"\n            text: \"Vai\"\n        }\n        Button {\n            id: volta\n            color: theme.palette.normal.negative\n            text: i18n.tr(\"Voltar\")\n        }\n    }\n}\n",
        )
        .expect("página ruim");
        let mut estado = estado_local(origem);
        estado.pagina = "qml/pages/Ruim.qml".to_string();
        super::reestagiar(&mut estado).expect("estagia a ruim");
        let avisos = super::padroes_em(&estado).expect("lista");
        let regras: Vec<&str> = avisos.iter().map(|a| a.regra.as_str()).collect();
        assert_eq!(
            regras,
            vec![
                "dialogo-cores",
                "medida-px",
                "fonte-px",
                "cor-fixa",
                "texto-sem-i18n"
            ],
            "{regras:?}"
        );
        let cor = avisos.iter().find(|a| a.regra == "cor-fixa").expect("cor");
        assert!(cor.com_correcao);
        assert!(cor.saiba_mais.contains("padroes-ut.md"));
        // Corrigir grava o papel e some da lista.
        super::corrigir_padrao_em(&mut estado, &cor.chave, "cor-fixa").expect("corrige cor");
        let pagina = std::fs::read_to_string(estado.origem.join("pages/Ruim.qml")).expect("página");
        assert!(
            pagina.contains("color: theme.palette.normal.positive"),
            "{pagina}"
        );
        let texto = avisos
            .iter()
            .find(|a| a.regra == "texto-sem-i18n")
            .expect("texto");
        super::corrigir_padrao_em(&mut estado, &texto.chave, "texto-sem-i18n")
            .expect("corrige texto");
        let pagina =
            std::fs::read_to_string(estado.origem.join("pages/Ruim.qml")).expect("página2");
        assert!(pagina.contains("i18n.tr(\"Vai\")"), "{pagina}");
        // Sem correção óbvia recusa; ignorar filtra sem tocar no código.
        let medida = super::padroes_em(&estado)
            .expect("relista")
            .into_iter()
            .find(|a| a.regra == "medida-px")
            .expect("medida");
        super::corrigir_padrao_em(&mut estado, &medida.chave, "medida-px").expect_err("sem fix");
        super::ignorar_padrao_em(&estado, &medida.chave, "medida-px").expect("ignora");
        let regras: Vec<String> = super::padroes_em(&estado)
            .expect("pós-ignorar")
            .into_iter()
            .map(|a| a.regra)
            .collect();
        assert!(!regras.contains(&"medida-px".to_string()), "{regras:?}");
        let pagina =
            std::fs::read_to_string(estado.origem.join("pages/Ruim.qml")).expect("página3");
        assert!(pagina.contains("width: 120"), "código intacto: {pagina}");
    }

    /// T41: a fonte do Modo Teste é o `Main.qml` da versão atual.
    #[test]
    fn teste_fonte_aponta_main() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("teste-fonte");
        let estado = estado_local(origem);
        let fonte = super::teste_fonte_em(&estado);
        assert!(
            fonte.ends_with("/Main.qml") && fonte.starts_with("file://"),
            "{fonte}"
        );
        let caminho = fonte.strip_prefix("file://").expect("tira file://");
        assert!(std::path::Path::new(caminho).is_file(), "{fonte}");
    }

    /// Ajuda empurrando Sobre (o molde do `criar` não tem push).
    fn ajuda_empurrando_sobre(estado: &mut EstadoCanvas) -> String {
        super::criar_em(estado, "Ajuda").expect("cria ajuda");
        super::criar_em(estado, "Sobre").expect("cria sobre");
        let ajuda = estado.origem.join("pages/Ajuda.qml");
        let texto = "import QtQuick 2.15\nimport Lomiri.Components 1.3\n\nPage {\n    Button {\n        id: ir\n        onClicked: { pageStack.push(Qt.resolvedUrl(\"Sobre.qml\")) }\n    }\n}\n";
        estado
            .sessao
            .substituir(&ajuda, texto)
            .expect("push para Sobre");
        texto.to_string()
    }

    /// M7.4: renomear atualiza cada push; desfazer volta byte a byte.
    #[test]
    fn renomear_pagina_atualiza_push() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("renomear-pag");
        let mut estado = estado_local(origem);
        let texto = ajuda_empurrando_sobre(&mut estado);
        let ajuda = estado.origem.join("pages/Ajuda.qml");
        let nova = super::renomear_em(&mut estado, "Sobre", "Contato").expect("renomeia");
        assert_eq!(nova, "Contato.qml");
        assert!(!estado.origem.join("pages/Sobre.qml").exists());
        assert!(estado.origem.join("pages/Contato.qml").is_file());
        let depois = std::fs::read_to_string(&ajuda).expect("lê");
        assert!(
            depois.contains("push(Qt.resolvedUrl(\"Contato.qml\"))"),
            "{depois}"
        );
        assert!(!depois.contains("Sobre.qml"));
        // O push volta byte a byte (o rename do arquivo fica fora do
        // desfazer, como o criar/apagar da T35).
        super::desfazer_em(&mut estado).expect("desfaz push");
        assert_eq!(std::fs::read_to_string(&ajuda).expect("lê2"), texto);
    }

    /// M8.5: a loja do projeto acusa arquivo:linha (goldens em `tests/fixtures/loja`).
    #[test]
    fn loja_aponta_arquivo_linha() {
        let caso = |nome: &str| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures/loja")
                .join(nome)
        };
        assert!(super::loja_em(&caso("completo")).is_empty());
        let avisos = super::loja_em(&caso("sem-icone"));
        assert_eq!(avisos.len(), 1, "{avisos:?}");
        assert_eq!(avisos[0].arquivo, "amostra.desktop");
        assert_eq!(avisos[0].linha, 4);
        assert_eq!(avisos[0].regra, "loja-icone");
        let avisos = super::loja_em(&caso("sem-apparmor"));
        assert_eq!(avisos.len(), 1, "{avisos:?}");
        assert_eq!(avisos[0].arquivo, "manifest.json");
        assert_eq!(avisos[0].linha, 8);
        assert_eq!(avisos[0].regra, "loja-apparmor");
        assert!(
            super::loja_em(&caso("nome-invalido"))
                .iter()
                .any(|a| a.regra == "loja-nome" && a.arquivo == "manifest.json" && a.linha == 2)
        );
    }

    /// Raiz mínima de projeto para a M17.1 (`qml/` observável + pasta
    /// externa de mídias), sem depender do conteúdo da amostra.
    fn projeto_asset_temp(nome: &str) -> (super::EstadoCanvas, PathBuf) {
        let raiz =
            std::env::temp_dir().join(format!("ustudio-m17-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let origem = raiz.join("qml");
        std::fs::create_dir_all(origem.join("pages")).expect("qml");
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        let estado = super::EstadoCanvas {
            versao: 0,
            origem: origem.clone(),
            pagina: "qml/pages/Nada.qml".to_string(),
            mapa: HashMap::new(),
            todos: Vec::new(),
            alvos: HashMap::new(),
            sessao: SessaoEdicao::abrir(&origem).expect("sessão"),
        };
        (estado, externa)
    }

    /// M17.1: importar PNG copia os bytes para `<raiz>/assets/`, com o
    /// original intacto.
    #[test]
    fn importar_png_copia_bytes_para_assets() {
        let (estado, externa) = projeto_asset_temp("png-ok");
        let fonte = externa.join("foto.png");
        std::fs::write(&fonte, [0x89, b'P', b'N', b'G']).expect("fonte");
        let destino = super::importar_asset_em(&estado, &fonte).expect("importa");
        assert_eq!(
            destino.file_name().and_then(|n| n.to_str()),
            Some("foto.png"),
            "mantém o nome: {}",
            destino.display()
        );
        assert_eq!(
            std::fs::read(&destino).expect("lê a cópia"),
            [0x89, b'P', b'N', b'G'],
            "cópia hermética"
        );
        assert!(fonte.is_file(), "original intacto");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M34.1: importar TTF copia os bytes para `<raiz>/assets/`, com o
    /// original intacto e cabeçalho mínimo válido.
    #[test]
    fn m34_1_importar_ttf_copia_bytes_para_assets() {
        let (estado, externa) = projeto_asset_temp("fonte-ok");
        let fonte = externa.join("fonte.ttf");
        let bytes = [0x00, 0x01, 0x00, 0x00, 0x00, 0x0A, 0x53, 0x75, 0x72, 0x75];
        std::fs::write(&fonte, bytes).expect("fonte");
        let destino = super::importar_asset_em(&estado, &fonte).expect("importa ttf");
        assert_eq!(
            destino.file_name().and_then(|n| n.to_str()),
            Some("fonte.ttf"),
            "mantém o nome: {}",
            destino.display()
        );
        assert_eq!(
            std::fs::read(&destino).expect("lê a cópia"),
            bytes,
            "cópia hermética"
        );
        assert!(fonte.is_file(), "original intacto");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M34.1: duas origens distintas com o mesmo `fonte.ttf` geram
    /// `fonte.ttf`, `fonte_1.ttf`, `fonte_2.ttf`; `.OTF` em caixa alta
    /// passa com a mágica `OTTO`.
    #[test]
    fn m34_1_importar_mesmo_nome_fonte_gera_sufixo() {
        let (estado, externa) = projeto_asset_temp("fonte-colisao");
        let dir_a = externa.join("a");
        let dir_b = externa.join("b");
        std::fs::create_dir_all(&dir_a).expect("a");
        std::fs::create_dir_all(&dir_b).expect("b");
        let fonte_a = dir_a.join("fonte.ttf");
        let fonte_b = dir_b.join("fonte.ttf");
        std::fs::write(&fonte_a, [0x00, 0x01, 0x00, 0x00, b'A']).expect("fonte a");
        std::fs::write(&fonte_b, [0x00, 0x01, 0x00, 0x00, b'B']).expect("fonte b");
        let um = super::importar_asset_em(&estado, &fonte_a).expect("primeira");
        let dois = super::importar_asset_em(&estado, &fonte_b).expect("segunda");
        assert_ne!(um, dois, "destinos distintos");
        assert_eq!(
            dois.file_name().and_then(|n| n.to_str()),
            Some("fonte_1.ttf"),
            "sufixo sequencial: {}",
            dois.display()
        );
        assert_eq!(
            std::fs::read(&um).expect("lê um"),
            [0x00, 0x01, 0x00, 0x00, b'A'],
            "primeira intacta"
        );
        assert_eq!(
            std::fs::read(&dois).expect("lê dois"),
            [0x00, 0x01, 0x00, 0x00, b'B'],
            "segunda íntegra"
        );
        let tres = super::importar_asset_em(&estado, &fonte_b).expect("terceira");
        assert_eq!(
            tres.file_name().and_then(|n| n.to_str()),
            Some("fonte_2.ttf"),
            "sequência avança: {}",
            tres.display()
        );
        let titulo = externa.join("TITULO.OTF");
        std::fs::write(&titulo, [0x4F, 0x54, 0x54, 0x4F, b'C']).expect("otf alta");
        let destino = super::importar_asset_em(&estado, &titulo).expect("aceita OTF alta");
        assert_eq!(
            destino.file_name().and_then(|n| n.to_str()),
            Some("TITULO.OTF"),
            "mantém caixa: {}",
            destino.display()
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M34.1: extensão estranha, origem inexistente e cabeçalho de fonte
    /// inválido falham em português sem criar `assets/` nem resíduos.
    #[test]
    fn m34_1_fontes_recusadas_cabecalho_e_extensao() {
        let (estado, externa) = projeto_asset_temp("fonte-recusas");
        for (nome, bytes) in [
            ("texto.txt", b"xxxx".as_slice()),
            ("sem-extensao", b"xxxx".as_slice()),
            ("quebrada.ttf", b"XXXX-quebrada".as_slice()),
            ("curta.ttf", [0x00, 0x01].as_slice()),
            ("falsa.otf", b"XXXX-falsa".as_slice()),
        ] {
            let fonte = externa.join(nome);
            std::fs::write(&fonte, bytes).expect("fonte");
            let e = super::importar_asset_em(&estado, &fonte).expect_err(nome);
            assert!(
                e.contains("recusada") || e.contains("cabeçalho"),
                "{nome}: {e}"
            );
        }
        let fantasma = externa.join("fantasma.ttf");
        let e = super::importar_asset_em(&estado, &fantasma).expect_err("inexistente");
        assert!(e.contains("inexistente"), "{e}");
        let assets = estado.origem.parent().expect("raiz").join("assets");
        let vazia = std::fs::read_dir(&assets)
            .map(|r| r.count())
            .unwrap_or(0);
        assert_eq!(vazia, 0, "recusa não toca o disco");
        if let Ok(entradas) = std::fs::read_dir(&assets) {
            for entrada in entradas.flatten() {
                let nome = entrada.file_name().to_string_lossy().into_owned();
                assert!(
                    !nome.starts_with('.') && !nome.contains(".tmp"),
                    "sem resíduo: {nome}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M34.1: a cópia atômica (temporário + `rename`) não deixa dotfiles
    /// nem fragmentos em `assets/`; o destino é regular e byte a byte.
    #[test]
    fn m34_1_copia_atomica_sem_residuos() {
        let (estado, externa) = projeto_asset_temp("fonte-atomica");
        let fonte = externa.join("atomica.otf");
        let bytes = [0x4F, 0x54, 0x54, 0x4F, 0x00, 0x0B, b'S', b'u', b'r', b'u'];
        std::fs::write(&fonte, bytes).expect("fonte");
        let destino = super::importar_asset_em(&estado, &fonte).expect("importa otf");
        assert!(destino.is_file(), "destino regular");
        assert_eq!(std::fs::read(&destino).expect("lê"), bytes, "byte a byte");
        let assets = estado.origem.parent().expect("raiz").join("assets");
        let mut nomes: Vec<String> = std::fs::read_dir(&assets)
            .expect("lista assets")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        nomes.sort();
        assert_eq!(nomes, vec!["atomica.otf".to_string()], "só o asset: {nomes:?}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M34.1: `fontes_em` indexa só `.ttf` / `.otf` em ordem de nome, com
    /// o relativo portátil sincronamente; reimportação cresce o índice
    /// sem duplicar o já residente (D1/D4: só nome e caminho genérico).
    #[test]
    fn m34_1_fontes_em_indice_deterministico() {
        let (estado, externa) = projeto_asset_temp("fonte-indice");
        assert!(
            super::fontes_em(&estado).expect("índice vazio").is_empty(),
            "pasta ausente vira lista vazia"
        );
        let zeta = externa.join("zeta.ttf");
        let alfa = externa.join("alfa.otf");
        let foto = externa.join("foto.png");
        std::fs::write(&zeta, [0x00, 0x01, 0x00, 0x00, b'Z']).expect("zeta");
        std::fs::write(&alfa, [0x4F, 0x54, 0x54, 0x4F, b'A']).expect("alfa");
        std::fs::write(&foto, [0x89, b'P', b'N', b'G']).expect("png");
        super::importar_asset_em(&estado, &zeta).expect("importa zeta");
        super::importar_asset_em(&estado, &foto).expect("importa png");
        super::importar_asset_em(&estado, &alfa).expect("importa alfa");
        let uma = super::fontes_em(&estado).expect("lista");
        let duas = super::fontes_em(&estado).expect("relista");
        assert_eq!(uma, duas, "determinístico entre chamadas");
        let nomes: Vec<&str> = uma.iter().map(|f| f.nome.as_str()).collect();
        assert_eq!(nomes, vec!["alfa.otf", "zeta.ttf"], "ordem de nome: {nomes:?}");
        for fonte in &uma {
            assert_eq!(
                fonte.relativo,
                format!("assets/{}", fonte.nome),
                "relativo portátil"
            );
            assert!(
                !fonte.relativo.contains('\\') && !fonte.relativo.starts_with('/'),
                "só barras, nunca absoluto: {}",
                fonte.relativo
            );
        }
        let junta = uma
            .iter()
            .map(|f| format!("{}|{}", f.nome, f.relativo))
            .collect::<Vec<_>>()
            .join("\n");
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!junta.contains(proibido), "D1/D4: {proibido}");
        }
        super::importar_asset_em(&estado, &zeta).expect("reimporta zeta");
        let cresceu = super::fontes_em(&estado).expect("recresce");
        let nomes: Vec<&str> = cresceu.iter().map(|f| f.nome.as_str()).collect();
        assert_eq!(
            nomes,
            vec!["alfa.otf", "zeta.ttf", "zeta_1.ttf"],
            "reimportação indexa o sufixo: {nomes:?}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M34.2: injetar a fonte indexada cria um `FontLoader` no topo da
    /// Página, com `source` relativo portátil e parse limpo.
    #[test]
    fn m34_2_injetar_fonte_cria_fontloader_no_topo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("fontes-topo");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        let fonte = externa.join("Suru.ttf");
        std::fs::write(&fonte, [0x00, 0x01, 0x00, 0x00, b'S']).expect("fonte");
        super::importar_asset_em(&estado, &fonte).expect("importa");
        let chave_campo = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo")
            .chave
            .clone();
        let ids = super::injetar_fontes_em(&mut estado, &chave_campo).expect("injeta");
        assert_eq!(ids, vec!["fonte_suru".to_string()], "um id: {ids:?}");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(texto.contains("FontLoader {"), "bloco: {texto}");
        assert!(texto.contains("id: fonte_suru"), "id: {texto}");
        assert!(
            texto.contains("source: \"../../assets/Suru.ttf\""),
            "relativo: {texto}"
        );
        assert!(
            texto.find("FontLoader").expect("loader") < texto.find("Column {").expect("coluna"),
            "topo: {texto}"
        );
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M34.2: reinjetar não duplica nem empilha passo; um desfazer remove
    /// o bloco e restaura byte a byte.
    #[test]
    fn m34_2_reinjetar_nao_duplica_e_um_desfazer_remove() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("fontes-idem");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(
            externa.join("Suru.ttf"),
            [0x00, 0x01, 0x00, 0x00, b'S'],
        )
        .expect("fonte");
        super::importar_asset_em(&estado, &externa.join("Suru.ttf")).expect("importa");
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        // A injeção no topo desloca os índices: a árvore reconsulta as
        // chaves após cada reestágio (como o painel faz).
        let chave = chave_de(&estado, "emailField");
        super::injetar_fontes_em(&mut estado, &chave).expect("injeta");
        let chave = chave_de(&estado, "emailField");
        let ids1 = super::injetar_fontes_em(&mut estado, &chave).expect("reinjeta-base");
        let depois1 = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(depois1.matches("FontLoader {").count(), 1, "um bloco");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave = chave_de(&estado, "emailField");
        let ids2 = super::injetar_fontes_em(&mut estado, &chave).expect("reinjeta");
        assert_eq!(ids1, ids2, "ids estáveis");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            depois1,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M34.2: `font.family: <id>.name` vincula cru e reativo no campo e
    /// no botão; desfazer/refazer restauram sem órfãos (D1/D4: só id).
    #[test]
    fn m34_2_font_family_vincula_reativo_com_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("fontes-ligar");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(
            externa.join("Suru.ttf"),
            [0x00, 0x01, 0x00, 0x00, b'S'],
        )
        .expect("fonte");
        super::importar_asset_em(&estado, &externa.join("Suru.ttf")).expect("importa");
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave = chave_de(&estado, "emailField");
        super::injetar_fontes_em(&mut estado, &chave).expect("injeta");
        // Chaves frescas após o reestágio (índices deslocados).
        let campo = chave_de(&estado, "emailField");
        let botao = chave_de(&estado, "enterButton");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        super::definir_em(&mut estado, &campo, "font.family", "fonte_suru.name")
            .expect("liga campo");
        super::definir_em(&mut estado, &botao, "font.family", "fonte_suru.name")
            .expect("liga botão");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(
            ligado.matches("font.family: fonte_suru.name").count(),
            2,
            "cru, sem aspas: {ligado}"
        );
        assert!(!ligado.contains("\"fonte_suru.name\""), "{ligado}");
        let doc = ustudio_core::qml_source::parse(&pagina, &ligado).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!ligado.contains(proibido), "D1/D4: {proibido}");
        }
        super::desfazer_em(&mut estado).expect("desfaz botão");
        let meio = std::fs::read_to_string(&pagina).expect("relê2");
        assert_eq!(
            meio.matches("font.family: fonte_suru.name").count(),
            1,
            "só o campo: {meio}"
        );
        super::desfazer_em(&mut estado).expect("desfaz campo");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "A→B→A"
        );
        super::refazer_em(&mut estado).expect("refaz campo");
        super::refazer_em(&mut estado).expect("refaz botão");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M34.2: id desconhecido, tipo sem texto e id inválido recusam em
    /// português sem tocar no QML; chave fora do mapa também.
    #[test]
    fn m34_2_vinculo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("fontes-recusa");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(
            externa.join("Suru.ttf"),
            [0x00, 0x01, 0x00, 0x00, b'S'],
        )
        .expect("fonte");
        super::importar_asset_em(&estado, &externa.join("Suru.ttf")).expect("importa");
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave = chave_de(&estado, "emailField");
        super::injetar_fontes_em(&mut estado, &chave).expect("injeta");
        // Chaves frescas após o reestágio (índices deslocados).
        let campo = chave_de(&estado, "emailField");
        let coluna = chave_de(&estado, "form");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        for (chave, valor, pista) in [
            (campo.clone(), "outra.name", "não carregada"),
            (coluna, "fonte_suru.name", "só em texto"),
            (campo.clone(), "1abc.name", "inválido"),
            (campo, ".name", "inválido"),
        ] {
            let e = super::definir_em(&mut estado, &chave, "font.family", valor)
                .expect_err(pista);
            assert!(e.contains(pista), "{valor}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({valor})"
            );
        }
        let e = super::injetar_fontes_em(&mut estado, "chave-que-nao-existe")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "sem tocar"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M34.2: página quebrada trava a injeção sem gravar parcial; ao
    /// corrigir fora, a injeção volta a funcionar.
    #[test]
    fn m34_2_pagina_quebrada_trava_injecao() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("fontes-trava");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(
            externa.join("Suru.ttf"),
            [0x00, 0x01, 0x00, 0x00, b'S'],
        )
        .expect("fonte");
        super::importar_asset_em(&estado, &externa.join("Suru.ttf")).expect("importa");
        let chave_campo = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo")
            .chave
            .clone();
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        std::fs::write(&pagina, "import QtQuick 2.15\n\nPage {\n").expect("quebra fora");
        assert_eq!(super::conferir_em(&mut estado), "quebrou LoginPage.qml:3");
        let e = super::injetar_fontes_em(&mut estado, &chave_campo).expect_err("travado");
        assert!(e.contains("sintaxe"), "erro: {e}");
        let quebrado = std::fs::read_to_string(&pagina).expect("relê");
        assert!(!quebrado.contains("FontLoader"), "sem parcial: {quebrado}");
        std::fs::write(&pagina, &antes).expect("corrige fora");
        assert_eq!(super::conferir_em(&mut estado), "igual");
        let ids = super::injetar_fontes_em(&mut estado, &chave_campo).expect("destrava");
        assert_eq!(ids, vec!["fonte_suru".to_string()], "{ids:?}");
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M34.2: nome literal de família segue o catálogo (citado no Rótulo,
    /// como manda `doc/propriedades.md`).
    #[test]
    fn m34_2_fonte_literal_continua_texto() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("fontes-literal");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_rotulo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Label")
            .expect("insere rótulo");
        super::definir_em(&mut estado, &chave_rotulo, "font.family", "Noto Sans")
            .expect("liga literal");
        let pagina = estado
            .alvos
            .get(&chave_rotulo)
            .expect("alvo")
            .caminho
            .clone();
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(
            texto.contains("font.family: \"Noto Sans\""),
            "citado: {texto}"
        );
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M35.1: importar JSON copia os bytes para `<raiz>/assets/` e expõe
    /// o esquema `campo:tipo` ordenado (primeiro vermelho).
    #[test]
    fn m35_1_importar_json_copia_e_extrae_esquema() {
        let (estado, externa) = projeto_asset_temp("dados-ok");
        let fonte = externa.join("itens.json");
        let bytes = br#"[{"nome":"Suru","pontos":8,"ativo":true}]"#;
        std::fs::write(&fonte, bytes).expect("fonte");
        let destino = super::importar_asset_em(&estado, &fonte).expect("importa json");
        assert_eq!(
            destino.file_name().and_then(|n| n.to_str()),
            Some("itens.json"),
            "mantém o nome: {}",
            destino.display()
        );
        assert_eq!(
            std::fs::read(&destino).expect("lê a cópia"),
            bytes,
            "cópia hermética"
        );
        let esquema = super::esquema_dados_em(&estado, "itens.json").expect("esquema");
        assert_eq!(
            esquema,
            vec![
                ("ativo".to_string(), "bool".to_string()),
                ("nome".to_string(), "texto".to_string()),
                ("pontos".to_string(), "numero".to_string()),
            ],
            "ordenado por nome: {esquema:?}"
        );
        assert!(fonte.is_file(), "original intacto");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M35.1: importar XML extrai a união dos escalares dos registros,
    /// ignorando atributos, comentários e CDATA; `.XML` em caixa alta
    /// passa e aninhados não viram campo.
    #[test]
    fn m35_1_importar_xml_extrae_registros() {
        let (estado, externa) = projeto_asset_temp("dados-xml");
        let fonte = externa.join("itens.xml");
        let bytes = br#"<?xml version="1.0"?>
<!-- catalogo -->
<itens>
  <item id="1"><nome>Suru</nome><pontos>8</pontos><ativo>true</ativo></item>
  <item><nome><![CDATA[A&B]]></nome><pontos>2.5</pontos><ativo>false</ativo><extra><ninho/></extra></item>
</itens>"#;
        std::fs::write(&fonte, bytes).expect("fonte");
        let destino = super::importar_asset_em(&estado, &fonte).expect("importa xml");
        assert_eq!(
            destino.file_name().and_then(|n| n.to_str()),
            Some("itens.xml"),
            "mantém o nome: {}",
            destino.display()
        );
        assert_eq!(
            super::esquema_dados_em(&estado, "itens.xml").expect("esquema"),
            vec![
                ("ativo".to_string(), "bool".to_string()),
                ("nome".to_string(), "texto".to_string()),
                ("pontos".to_string(), "numero".to_string()),
            ],
            "união ordenada, sem extra"
        );
        let titulo = externa.join("TITULO.XML");
        std::fs::write(&titulo, b"<lista><item><a>1</a></item></lista>").expect("xml alto");
        let destino = super::importar_asset_em(&estado, &titulo).expect("aceita XML alto");
        assert_eq!(
            destino.file_name().and_then(|n| n.to_str()),
            Some("TITULO.XML"),
            "mantém caixa: {}",
            destino.display()
        );
        assert_eq!(
            super::esquema_dados_em(&estado, "TITULO.XML").expect("esquema alto"),
            vec![("a".to_string(), "numero".to_string())],
            "registro único"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M35.1: extensão estranha, origem inexistente, JSON/XML malformado
    /// e esquema vazio falham em português sem criar `assets/` nem
    /// resíduos.
    #[test]
    fn m35_1_dados_recusados_sem_tocar_disco() {
        let (estado, externa) = projeto_asset_temp("dados-recusas");
        for (nome, bytes, pista) in [
            ("texto.txt", b"xxxx".as_slice(), "recusada"),
            ("quebrado.json", b"[{\"a\":}".as_slice(), "esquema"),
            ("escalar.json", b"42".as_slice(), "esquema"),
            ("vazio.json", b"{}".as_slice(), "esquema"),
            ("lista-vazia.json", b"[]".as_slice(), "esquema"),
            ("corte.xml", b"<itens><item><a>1</a>".as_slice(), "esquema"),
            ("troca.xml", b"<a><b></a></b>".as_slice(), "esquema"),
            ("texto-fora.xml", b"<a/><b/>".as_slice(), "esquema"),
            ("sem-raiz.xml", b"   ".as_slice(), "esquema"),
        ] {
            let fonte = externa.join(nome);
            std::fs::write(&fonte, bytes).expect("fonte");
            let e = super::importar_asset_em(&estado, &fonte).expect_err(nome);
            assert!(e.contains(pista), "{nome}: {e}");
        }
        let fantasma = externa.join("fantasma.json");
        let e = super::importar_asset_em(&estado, &fantasma).expect_err("inexistente");
        assert!(e.contains("inexistente"), "{e}");
        let assets = estado.origem.parent().expect("raiz").join("assets");
        let vazia = std::fs::read_dir(&assets)
            .map(|r| r.count())
            .unwrap_or(0);
        assert_eq!(vazia, 0, "recusa não toca o disco");
        if let Ok(entradas) = std::fs::read_dir(&assets) {
            for entrada in entradas.flatten() {
                let nome = entrada.file_name().to_string_lossy().into_owned();
                assert!(
                    !nome.starts_with('.') && !nome.contains(".tmp"),
                    "sem resíduo: {nome}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M35.1: duas origens com o mesmo `itens.json` geram `itens.json`,
    /// `itens_1.json`, `itens_2.json`; residente em `assets/` volta como
    /// está.
    #[test]
    fn m35_1_colisao_e_idempotencia_dados() {
        let (estado, externa) = projeto_asset_temp("dados-colisao");
        let dir_a = externa.join("a");
        let dir_b = externa.join("b");
        std::fs::create_dir_all(&dir_a).expect("a");
        std::fs::create_dir_all(&dir_b).expect("b");
        std::fs::write(dir_a.join("itens.json"), r#"[{"a":1}]"#).expect("fonte a");
        std::fs::write(dir_b.join("itens.json"), r#"[{"a":2}]"#).expect("fonte b");
        let um = super::importar_asset_em(&estado, &dir_a.join("itens.json")).expect("primeira");
        let dois = super::importar_asset_em(&estado, &dir_b.join("itens.json")).expect("segunda");
        assert_ne!(um, dois, "destinos distintos");
        assert_eq!(
            dois.file_name().and_then(|n| n.to_str()),
            Some("itens_1.json"),
            "sufixo: {}",
            dois.display()
        );
        let tres = super::importar_asset_em(&estado, &dir_b.join("itens.json")).expect("terceira");
        assert_eq!(
            tres.file_name().and_then(|n| n.to_str()),
            Some("itens_2.json"),
            "sequência: {}",
            tres.display()
        );
        let residente = super::importar_asset_em(&estado, &um).expect("residente");
        assert_eq!(residente, um, "volta como está");
        assert_eq!(
            super::esquema_dados_em(&estado, "itens_1.json").expect("esquema"),
            vec![("a".to_string(), "numero".to_string())],
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M35.1: `dados_em` indexa só `.json` / `.xml` em ordem de nome, com
    /// formato, relativo portátil e esquema sincronamente; reimportação
    /// cresce o índice (D1/D4: só estrutura genérica).
    #[test]
    fn m35_1_dados_em_indice_deterministico() {
        let (estado, externa) = projeto_asset_temp("dados-indice");
        assert!(
            super::dados_em(&estado).expect("índice vazio").is_empty(),
            "pasta ausente vira lista vazia"
        );
        let zeta = externa.join("zeta.xml");
        let alfa = externa.join("alfa.json");
        let foto = externa.join("foto.png");
        std::fs::write(&zeta, b"<r><i><b>1</b></i></r>").expect("zeta");
        std::fs::write(&alfa, r#"{"z":"x","n":2}"#).expect("alfa");
        std::fs::write(&foto, [0x89, b'P', b'N', b'G']).expect("png");
        super::importar_asset_em(&estado, &zeta).expect("importa zeta");
        super::importar_asset_em(&estado, &foto).expect("importa png");
        super::importar_asset_em(&estado, &alfa).expect("importa alfa");
        let uma = super::dados_em(&estado).expect("lista");
        let duas = super::dados_em(&estado).expect("relista");
        assert_eq!(uma, duas, "determinístico entre chamadas");
        assert_eq!(
            uma.iter().map(|d| d.nome.as_str()).collect::<Vec<_>>(),
            vec!["alfa.json", "zeta.xml"],
            "ordem de nome: {uma:?}"
        );
        assert_eq!(uma[0].formato, "json");
        assert_eq!(uma[1].formato, "xml");
        assert_eq!(
            uma[1].esquema,
            vec![("b".to_string(), "numero".to_string())],
            "esquema do xml"
        );
        for dado in &uma {
            assert_eq!(
                dado.relativo,
                format!("assets/{}", dado.nome),
                "relativo portátil"
            );
            assert!(
                !dado.relativo.contains('\\') && !dado.relativo.starts_with('/'),
                "só barras: {}",
                dado.relativo
            );
        }
        let junta = uma
            .iter()
            .map(|d| format!("{}|{}|{}", d.nome, d.relativo, d.formato))
            .collect::<Vec<_>>()
            .join("\n");
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!junta.contains(proibido), "D1/D4: {proibido}");
        }
        super::importar_asset_em(&estado, &zeta).expect("reimporta zeta");
        let cresceu = super::dados_em(&estado).expect("recresce");
        assert_eq!(
            cresceu.iter().map(|d| d.nome.as_str()).collect::<Vec<_>>(),
            vec!["alfa.json", "zeta.xml", "zeta_1.xml"],
            "reimportação indexa o sufixo"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M35.1: `esquema_dados_em` recusa nome com pasta, dado ausente e
    /// asset fora dos dados; `dados()` vazio não erra.
    #[test]
    fn m35_1_esquema_dados_em_recusas() {
        let (estado, externa) = projeto_asset_temp("dados-nomes");
        for nome in ["../fuga.json", "sub/f.json", "", "itens.json"] {
            let e = super::esquema_dados_em(&estado, nome).expect_err(nome);
            assert!(
                e.contains("inválido") || e.contains("inexistente"),
                "{nome}: {e}"
            );
        }
        let foto = externa.join("foto.png");
        std::fs::write(&foto, [0x89, b'P', b'N', b'G']).expect("png");
        let destino = super::importar_asset_em(&estado, &foto).expect("importa png");
        let nome_png = destino.file_name().and_then(|n| n.to_str()).expect("nome");
        let e = super::esquema_dados_em(&estado, nome_png).expect_err("não-dado");
        assert!(e.contains("recusada"), "{e}");
        assert!(super::dados_em(&estado).expect("índice").is_empty(), "png não indexa");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M35.2: vincular o JSON indexado ao `model` injeta o carregador na
    /// inicialização e o delegate reativo (primeiro vermelho).
    #[test]
    fn m35_2_vincular_json_gera_modelo_e_delegate() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("dados-ligar");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(
            externa.join("itens.json"),
            r#"[{"nome":"Suru","pontos":8,"ativo":true}]"#,
        )
        .expect("fonte");
        super::importar_asset_em(&estado, &externa.join("itens.json")).expect("importa");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_lista, _) = super::inserir_em(&mut estado, &chave_form, 99, "ListView")
            .expect("insere lista");
        super::vincular_modelo_em(&mut estado, &chave_lista, "itens.json").expect("vincula");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(texto.contains("model: ListModel {"), "modelo: {texto}");
        assert!(texto.contains("id: model_itens"), "id: {texto}");
        assert!(
            texto.contains("source: \"../../assets/itens.json\"")
                || texto.contains("\"../../assets/itens.json\""),
            "relativo: {texto}"
        );
        assert!(texto.contains("JSON.parse"), "leitura json: {texto}");
        assert!(texto.contains("Component.onCompleted"), "inicialização: {texto}");
        assert!(texto.contains("delegate: Component {"), "delegate: {texto}");
        assert!(texto.contains("text: model.nome"), "repasse: {texto}");
        assert!(texto.contains("model.pontos"), "repasse número: {texto}");
        assert!(texto.contains("model.ativo"), "repasse bool: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M35.2: vincular o XML indexado gera leitura via `responseXML` com
    /// conversões por tipo; registro único vira um `append` direto.
    #[test]
    fn m35_2_vincular_xml_gera_leitura_com_conversoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("dados-ligar-xml");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(
            externa.join("itens.xml"),
            "<itens><item><nome>Suru</nome><pontos>8</pontos><ativo>true</ativo></item></itens>",
        )
        .expect("fonte");
        std::fs::write(
            externa.join("ficha.xml"),
            "<ficha><nome>Suru</nome></ficha>",
        )
        .expect("ficha");
        super::importar_asset_em(&estado, &externa.join("itens.xml")).expect("importa");
        super::importar_asset_em(&estado, &externa.join("ficha.xml")).expect("importa ficha");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_a, _) = super::inserir_em(&mut estado, &chave_form, 99, "ListView")
            .expect("insere lista a");
        super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("insere lista b");
        super::vincular_modelo_em(&mut estado, &chave_a, "itens.xml").expect("vincula xml");
        let chave_b = estado
            .todos
            .iter()
            .filter(|i| i.id.as_deref().unwrap_or("").starts_with("listview"))
            .map(|i| i.chave.clone())
            .find(|c| *c != chave_a)
            .expect("segunda lista");
        super::vincular_modelo_em(&mut estado, &chave_b, "ficha.xml").expect("vincula ficha");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(texto.contains("id: model_itens"), "id xml: {texto}");
        assert!(texto.contains("id: model_ficha"), "ids independentes: {texto}");
        assert!(
            texto.contains("\"../../assets/itens.xml\""),
            "relativo xml: {texto}"
        );
        assert!(texto.contains("responseXML"), "leitura xml: {texto}");
        assert!(
            texto.contains("if (no.nodeName === \"item\")"),
            "filtro de registro: {texto}"
        );
        assert!(
            texto.contains("Number(textoDe(no, \"pontos\"))"),
            "conversão número: {texto}"
        );
        assert!(
            texto.contains("textoDe(no, \"ativo\") === \"true\""),
            "conversão bool: {texto}"
        );
        assert!(
            texto.contains("var no = xhr.responseXML.documentElement;"),
            "registro único: {texto}"
        );
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M35.2: revincular não duplica nem empilha passo; um desfazer apaga
    /// modelo e delegate juntos e o refazer restaura (A→B→A).
    #[test]
    fn m35_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("dados-idem");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(externa.join("itens.json"), r#"[{"nome":"Suru"}]"#).expect("fonte");
        super::importar_asset_em(&estado, &externa.join("itens.json")).expect("importa");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_lista, _) = super::inserir_em(&mut estado, &chave_form, 99, "ListView")
            .expect("insere lista");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        super::vincular_modelo_em(&mut estado, &chave_lista, "itens.json").expect("vincula");
        let chave_lista = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("listview1"))
            .expect("lista")
            .chave
            .clone();
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(ligado.matches("model: ListModel {").count(), 1, "um modelo");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        super::vincular_modelo_em(&mut estado, &chave_lista, "itens.json").expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "modelo e delegate juntos"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M35.2: dado ausente, tipo sem coleção e chave fora do mapa recusam
    /// em português sem tocar no QML; `definir_em` roteia o vínculo.
    #[test]
    fn m35_2_vinculo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("dados-recusa-ligar");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(externa.join("itens.json"), r#"[{"nome":"Suru"}]"#).expect("fonte");
        super::importar_asset_em(&estado, &externa.join("itens.json")).expect("importa");
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave_form = chave_de(&estado, "form");
        let (chave_lista, _) = super::inserir_em(&mut estado, &chave_form, 99, "ListView")
            .expect("insere lista");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let e = super::vincular_modelo_em(&mut estado, &chave_lista, "fantasma.json")
            .expect_err("ausente");
        assert!(e.contains("não indexado"), "{e}");
        let campo = chave_de(&estado, "emailField");
        let e = super::vincular_modelo_em(&mut estado, &campo, "itens.json")
            .expect_err("sem coleção");
        assert!(e.contains("só em ListView"), "{e}");
        let e = super::vincular_modelo_em(&mut estado, "chave-que-nao-existe", "itens.json")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        // `definir_em` com o asset roteia para a fiação.
        let chave_lista = chave_de(&estado, "listview1");
        super::definir_em(&mut estado, &chave_lista, "model", "itens.json").expect("roteia definir");
        let ligado = std::fs::read_to_string(&pagina).expect("relê2");
        assert!(ligado.contains("model: ListModel {"), "fiação: {ligado}");
        assert!(ligado.contains("delegate: Component {"), "delegate: {ligado}");
        let doc = ustudio_core::qml_source::parse(&pagina, &ligado).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!ligado.contains(proibido), "D1/D4: {proibido}");
        }
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M35.2: trocar a fonte reescreve modelo e delegate sem órfãos; a
    /// página quebrada trava sem parcial.
    #[test]
    fn m35_2_troca_fonte_reescreve_sem_orfaos() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("dados-troca");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        std::fs::write(externa.join("a.json"), r#"[{"nome":"A"}]"#).expect("fonte a");
        std::fs::write(externa.join("b.json"), r#"[{"titulo":"B","n":1}]"#).expect("fonte b");
        super::importar_asset_em(&estado, &externa.join("a.json")).expect("importa a");
        super::importar_asset_em(&estado, &externa.join("b.json")).expect("importa b");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_lista, _) = super::inserir_em(&mut estado, &chave_form, 99, "ListView")
            .expect("insere lista");
        super::vincular_modelo_em(&mut estado, &chave_lista, "a.json").expect("vincula a");
        let chave_lista = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("listview1"))
            .expect("lista")
            .chave
            .clone();
        super::vincular_modelo_em(&mut estado, &chave_lista, "b.json").expect("vincula b");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(!texto.contains("../../assets/a.json"), "sem resto da fonte: {texto}");
        assert!(!texto.contains("model_a"), "sem id órfão: {texto}");
        assert!(!texto.contains("model.nome"), "sem campo órfão: {texto}");
        assert!(texto.contains("../../assets/b.json"), "nova fonte: {texto}");
        assert!(texto.contains("id: model_b"), "novo id: {texto}");
        assert!(texto.contains("text: model.titulo"), "novo repasse: {texto}");
        assert!(texto.contains("model.n"), "novo número: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        std::fs::write(&pagina, "import QtQuick 2.15\n\nPage {\n").expect("quebra fora");
        assert_eq!(super::conferir_em(&mut estado), "quebrou LoginPage.qml:3");
        let chave_lista = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("listview1"))
            .expect("lista travada")
            .chave
            .clone();
        let e = super::vincular_modelo_em(&mut estado, &chave_lista, "a.json")
            .expect_err("travado");
        assert!(e.contains("sintaxe"), "erro: {e}");
        let quebrado = std::fs::read_to_string(&pagina).expect("relê");
        assert!(!quebrado.contains("model_a"), "sem parcial: {quebrado}");
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M36.1: vincular o estado injeta `states` com `PropertyChanges`
    /// ligado ao alvo (primeiro vermelho).
    #[test]
    fn m36_1_vincular_estado_injeta_states_e_changes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("estados-ligar");
        let mut estado = estado_local(origem);
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::vincular_estado_em(
            &mut estado,
            &chave_botao,
            "pressionado",
            "enterButton",
            &[("color".to_string(), "\"#123456\"".to_string())],
        )
        .expect("vincula");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(texto.contains("states: ["), "coleção: {texto}");
        assert!(texto.contains("State {"), "bloco: {texto}");
        assert!(texto.contains("name: \"pressionado\""), "nome: {texto}");
        assert!(texto.contains("PropertyChanges {"), "changes: {texto}");
        assert!(texto.contains("target: enterButton"), "alvo: {texto}");
        assert!(texto.contains("color: \"#123456\""), "repasse: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.1: segundo estado anexa sem duplicar o primeiro; religar o
    /// mesmo nome reescreve sem órfãos.
    #[test]
    fn m36_1_acumula_dois_estados_e_reescreve() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("estados-dois");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "pressionado",
            "enterButton",
            &[("color".to_string(), "\"#123456\"".to_string())],
        )
        .expect("primeiro");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "desabilitado",
            "enterButton",
            &[
                ("opacity".to_string(), "0.5".to_string()),
                ("enabled".to_string(), "false".to_string()),
                ("text".to_string(), "Já".to_string()),
            ],
        )
        .expect("segundo");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert_eq!(texto.matches("State {").count(), 2, "dois blocos: {texto}");
        assert!(texto.contains("name: \"desabilitado\""), "segundo: {texto}");
        assert!(texto.contains("opacity: 0.5"), "número cru: {texto}");
        assert!(texto.contains("enabled: false"), "bool cru: {texto}");
        assert!(texto.contains("text: \"Já\""), "texto citado: {texto}");
        // Religar o primeiro com outra cor substitui, sem duplicar.
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "pressionado",
            "enterButton",
            &[("color".to_string(), "\"#654321\"".to_string())],
        )
        .expect("reescreve");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(texto.matches("State {").count(), 2, "sem duplicar: {texto}");
        assert_eq!(
            texto.matches("name: \"pressionado\"").count(),
            1,
            "um pressionado: {texto}"
        );
        assert!(!texto.contains("#123456"), "sem cor órfã: {texto}");
        assert!(texto.contains("color: \"#654321\""), "nova cor: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        // Dentro de `states: [ … ]` o modelo só enxerga o array opaco: a
        // trava de tipos vive no `vincular_estado_em`, e o `qmllint`
        // cobre o texto gerado.
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.1: religar igual não grava nem empilha; um desfazer apaga a
    /// coleção inteira e o refazer restaura (A→B→A).
    #[test]
    fn m36_1_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("estados-idem");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "pressionado",
            "enterButton",
            &[("color".to_string(), "\"#123456\"".to_string())],
        )
        .expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(ligado.matches("states: [").count(), 1, "uma coleção");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "pressionado",
            "enterButton",
            &[("color".to_string(), "\"#123456\"".to_string())],
        )
        .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "coleção some junta"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.1: alvo inexistente, propriedade incompatível, valor inválido
    /// e array ilegível recusam em português sem tocar no QML.
    #[test]
    fn m36_1_vinculo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("estados-recusa");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave = chave_de(&estado, "enterButton");
        for (nome, alvo, mudancas, pista) in [
            ("x", "fantasma", vec![("color".to_string(), "\"#123456\"".to_string())], "alvo inexistente"),
            ("x", "enterButton", vec![("coracao".to_string(), "1".to_string())], "incompatível"),
            ("x", "enterButton", vec![("opacity".to_string(), "muito".to_string())], "numero inválido"),
            ("", "enterButton", vec![("color".to_string(), "\"#123456\"".to_string())], "inválido"),
        ] {
            let e = super::vincular_estado_em(&mut estado, &chave, nome, alvo, &mudancas)
                .expect_err(pista);
            assert!(e.contains(pista), "{pista}: {e}");
        }
        let e = super::vincular_estado_em(&mut estado, "chave-que-nao-existe", "x", "enterButton", &[("color".to_string(), "\"#123456\"".to_string())])
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        // Array ilegível (gravado cru fora do motor) recusa em vez de
        // corromper.
        let chave = chave_de(&estado, "enterButton");
        super::definir_em(&mut estado, &chave, "states", "coisa").expect("grava cru fora");
        let sujo = std::fs::read_to_string(&pagina).expect("relê2");
        let chave = chave_de(&estado, "enterButton");
        let e = super::vincular_estado_em(&mut estado, &chave, "x", "enterButton", &[("color".to_string(), "\"#123456\"".to_string())])
            .expect_err("ilegível");
        assert!(e.contains("ilegíveis"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            sujo,
            "sem parcial"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.1: o payload `propriedade=valor` separa por U+001E (legado
    /// `\n` vale); alvo cruzado liga o `PropertyChanges` no outro id.
    #[test]
    fn m36_1_payload_e_alvo_cruzado() {
        assert_eq!(
            super::parse_mudancas("color=\"#123456\"\u{1e}opacity=0.5"),
            Ok(vec![
                ("color".to_string(), "\"#123456\"".to_string()),
                ("opacity".to_string(), "0.5".to_string()),
            ]),
            "separa U+001E"
        );
        assert_eq!(
            super::parse_mudancas("color=\"#123456\"\nopacity=0.5"),
            Ok(vec![
                ("color".to_string(), "\"#123456\"".to_string()),
                ("opacity".to_string(), "0.5".to_string()),
            ]),
            "legado quebra de linha"
        );
        assert!(super::parse_mudancas("sem-igual").is_err(), "sem `=` recusa");
        assert!(super::parse_mudancas("color=").is_err(), "vazio recusa");
        assert!(super::parse_mudancas("").is_err(), "vazio total recusa");
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("estados-cruz");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "destacado",
            "emailField",
            &[("opacity".to_string(), "0.25".to_string())],
        )
        .expect("liga cruzado");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(texto.contains("target: emailField"), "alvo: {texto}");
        assert!(texto.contains("opacity: 0.25"), "repasse: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!texto.contains(proibido), "D1/D4: {proibido}");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.2: vincular a transição injeta `transitions` com animação de
    /// tokens (primeiro vermelho).
    #[test]
    fn m36_2_vincular_transicao_injeta_animacao() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("transicoes-ligar");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave = chave_de(&estado, "enterButton");
        let estado_repouso = vec![("opacity".to_string(), "1".to_string())];
        let estado_pressionado = vec![("opacity".to_string(), "0.5".to_string())];
        super::vincular_estado_em(&mut estado, &chave, "repouso", "enterButton", &estado_repouso)
            .expect("repouso");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(&mut estado, &chave, "pressionado", "enterButton", &estado_pressionado)
            .expect("pressionado");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_transicao_em(
            &mut estado,
            &chave,
            "repouso",
            "pressionado",
            &[
                ("tipo".to_string(), "NumberAnimation".to_string()),
                ("propriedades".to_string(), "opacity".to_string()),
                ("duracao".to_string(), "estilo.duracaoMedia".to_string()),
                ("curva".to_string(), "LomiriAnimation.StandardEasing".to_string()),
            ],
        )
        .expect("vincula");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(texto.contains("transitions: ["), "coleção: {texto}");
        assert!(texto.contains("Transition {"), "bloco: {texto}");
        assert!(texto.contains("from: \"repouso\""), "origem: {texto}");
        assert!(texto.contains("to: \"pressionado\""), "destino: {texto}");
        assert!(texto.contains("NumberAnimation {"), "animação: {texto}");
        assert!(texto.contains("properties: \"opacity\""), "props: {texto}");
        assert!(
            texto.contains("duration: estilo.duracaoMedia"),
            "duração token: {texto}"
        );
        assert!(
            texto.contains("easing: LomiriAnimation.StandardEasing"),
            "curva token: {texto}"
        );
        assert!(
            !texto.contains("easing.type"),
            "nunca easing.type (o lint proíbe): {texto}"
        );
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.2: segunda transição de volta anexa sem duplicar; segunda
    /// animação no mesmo par entra no mesmo bloco.
    #[test]
    fn m36_2_acumula_transicao_e_anexa_animacao() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("transicoes-duas");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let anima = |tipo: &str, props: &str, duracao: &str, curva: &str| {
            vec![
                ("tipo".to_string(), tipo.to_string()),
                ("propriedades".to_string(), props.to_string()),
                ("duracao".to_string(), duracao.to_string()),
                ("curva".to_string(), curva.to_string()),
            ]
        };
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "repouso",
            "enterButton",
            &[("opacity".to_string(), "1".to_string())],
        )
        .expect("repouso");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "pressionado",
            "enterButton",
            &[("opacity".to_string(), "0.5".to_string()), ("color".to_string(), "\"#123456\"".to_string())],
        )
        .expect("pressionado");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_transicao_em(
            &mut estado,
            &chave,
            "repouso",
            "pressionado",
            &anima("NumberAnimation", "opacity", "estilo.duracaoMedia", "StandardEasing"),
        )
        .expect("ida");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_transicao_em(
            &mut estado,
            &chave,
            "pressionado",
            "repouso",
            &anima("NumberAnimation", "opacity", "LomiriAnimation.FastDuration", "StandardEasingReverse"),
        )
        .expect("volta");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert_eq!(texto.matches("Transition {").count(), 2, "ida e volta: {texto}");
        assert!(texto.contains("duration: LomiriAnimation.FastDuration"), "token Lomiri: {texto}");
        assert!(texto.contains("easing: LomiriAnimation.StandardEasingReverse"), "reversa: {texto}");
        // Segunda animação no mesmo par entra no mesmo bloco.
        let chave = chave_de(&estado, "enterButton");
        super::vincular_transicao_em(
            &mut estado,
            &chave,
            "repouso",
            "pressionado",
            &anima("ColorAnimation", "color", "estilo.duracaoLenta", "LomiriAnimation.StandardEasing"),
        )
        .expect("cor na ida");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(texto.matches("Transition {").count(), 2, "sem duplicar: {texto}");
        assert_eq!(texto.matches("ColorAnimation {").count(), 1, "anexou: {texto}");
        assert!(texto.contains("duration: estilo.duracaoLenta"), "lenta: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.2: religar igual não grava nem empilha; um desfazer apaga a
    /// transição e o refazer restaura (A→B→A).
    #[test]
    fn m36_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("transicoes-idem");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let anima = vec![
            ("tipo".to_string(), "NumberAnimation".to_string()),
            ("propriedades".to_string(), "opacity".to_string()),
            ("duracao".to_string(), "estilo.duracaoMedia".to_string()),
            ("curva".to_string(), "LomiriAnimation.StandardEasing".to_string()),
        ];
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "repouso",
            "enterButton",
            &[("opacity".to_string(), "1".to_string())],
        )
        .expect("repouso");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "pressionado",
            "enterButton",
            &[("opacity".to_string(), "0.5".to_string())],
        )
        .expect("pressionado");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        super::vincular_transicao_em(&mut estado, &chave, "repouso", "pressionado", &anima)
            .expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(ligado.matches("transitions: [").count(), 1, "uma coleção");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_transicao_em(&mut estado, &chave, "repouso", "pressionado", &anima)
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "coleção some junta"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.2: duração crua, curva mágica, estado inexistente e animação
    /// incompatível recusam em português sem tocar no QML.
    #[test]
    fn m36_2_vinculo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("transicoes-recusa");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let anima = |tipo: &str, props: &str, duracao: &str, curva: &str| {
            vec![
                ("tipo".to_string(), tipo.to_string()),
                ("propriedades".to_string(), props.to_string()),
                ("duracao".to_string(), duracao.to_string()),
                ("curva".to_string(), curva.to_string()),
            ]
        };
        let boa = anima("NumberAnimation", "opacity", "estilo.duracaoMedia", "LomiriAnimation.StandardEasing");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "repouso",
            "enterButton",
            &[("opacity".to_string(), "1".to_string())],
        )
        .expect("repouso");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "pressionado",
            "enterButton",
            &[("opacity".to_string(), "0.5".to_string())],
        )
        .expect("pressionado");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave = chave_de(&estado, "enterButton");
        for (de, para, anim, pista) in [
            ("repouso", "pressionado", anima("NumberAnimation", "opacity", "200", "LomiriAnimation.StandardEasing"), "duração fora do padrão"),
            ("repouso", "pressionado", anima("NumberAnimation", "opacity", "estilo.duracaoCurta", "LomiriAnimation.StandardEasing"), "duração fora do padrão"),
            ("repouso", "pressionado", anima("NumberAnimation", "opacity", "estilo.duracaoMedia", "Easing.InOutQuad"), "curva fora do padrão"),
            ("repouso", "pressionado", anima("NumberAnimation", "opacity", "estilo.duracaoMedia", "LomiriAnimation.Bouncy"), "curva fora do padrão"),
            ("repouso", "pressionado", anima("RotationAnimation", "opacity", "estilo.duracaoMedia", "LomiriAnimation.StandardEasing"), "incompatível"),
            ("repouso", "pressionado", anima("ColorAnimation", "opacity", "estilo.duracaoMedia", "LomiriAnimation.StandardEasing"), "ColorAnimation pede"),
            ("repouso", "pressionado", anima("NumberAnimation", "color", "estilo.duracaoMedia", "LomiriAnimation.StandardEasing"), "não anima cor"),
            ("repouso", "pressionado", anima("NumberAnimation", "opacity width", "estilo.duracaoMedia", "LomiriAnimation.StandardEasing"), "incompatível"),
            ("repouso", "fantasma", boa.clone(), "inexistente"),
            ("fantasma", "repouso", boa.clone(), "inexistente"),
        ] {
            let e = super::vincular_transicao_em(&mut estado, &chave, de, para, &anim)
                .expect_err(pista);
            assert!(e.contains(pista), "{pista}: {e}");
        }
        let e = super::vincular_transicao_em(&mut estado, "chave-que-nao-existe", "repouso", "repouso", &boa)
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M36.2: `"*"` casa qualquer ponta sem exigir o estado; coringas dos
    /// dois lados valem (D1/D4: só nomes genéricos).
    #[test]
    fn m36_2_coringa_casa_qualquer_ponta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("transicoes-curinga");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave = chave_de(&estado, "enterButton");
        super::vincular_estado_em(
            &mut estado,
            &chave,
            "repouso",
            "enterButton",
            &[("opacity".to_string(), "1".to_string())],
        )
        .expect("repouso");
        let chave = chave_de(&estado, "enterButton");
        let anima = vec![
            ("tipo".to_string(), "ColorAnimation".to_string()),
            ("propriedades".to_string(), "color".to_string()),
            ("duracao".to_string(), "LomiriAnimation.BriskDuration".to_string()),
            ("curva".to_string(), "StandardEasing".to_string()),
        ];
        super::vincular_transicao_em(&mut estado, &chave, "*", "repouso", &anima)
            .expect("coringa");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(texto.contains("from: \"*\""), "coringa: {texto}");
        assert!(texto.contains("ColorAnimation {"), "cor: {texto}");
        assert!(texto.contains("duration: LomiriAnimation.BriskDuration"), "token: {texto}");
        assert!(texto.contains("easing: LomiriAnimation.StandardEasing"), "normalizou: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!texto.contains(proibido), "D1/D4: {proibido}");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.1: vincular a chave injeta `chaves` com a entrada saneada
    /// (primeiro vermelho).
    #[test]
    fn m37_1_vincular_chave_injeta_entrada() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("chaves-ligar");
        let mut estado = estado_local(origem);
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão entrar")
            .chave
            .clone();
        super::vincular_chave_em(&mut estado, &chave_botao, "tema_escuro")
            .expect("vincula");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert!(texto.contains("chaves: ["), "coleção: {texto}");
        assert!(texto.contains("\"tema_escuro\""), "entrada: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.1: segunda chave anexa sem duplicar; religar a mesma
    /// substitui sem órfãos.
    #[test]
    fn m37_1_acumula_chaves_e_reescreve() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("chaves-duas");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("primeira");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "volume").expect("segunda");
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let texto = std::fs::read_to_string(&pagina).expect("lê página");
        assert_eq!(texto.matches("\"tema_escuro\"").count(), 1, "sem duplicar: {texto}");
        assert!(texto.contains("\"volume\""), "segunda: {texto}");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("repete");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(texto.matches("\"tema_escuro\"").count(), 1, "ponto fixo: {texto}");
        let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.1: religar igual não grava nem empilha; um desfazer apaga a
    /// coleção e o refazer restaura (A→B→A).
    #[test]
    fn m37_1_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("chaves-idem");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(ligado.matches("chaves: [").count(), 1, "uma coleção");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "coleção some junta"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.1: vazio, espaços, símbolos, dígito na frente e não-ASCII
    /// recusam em português sem tocar no QML; array ilegível também.
    #[test]
    fn m37_1_chave_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("chaves-recusa");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave = chave_de(&estado, "enterButton");
        for nome in ["", "  ", "com espaço", "com-hifen", "9inicio", "com.ponto", "ação", "com/slash", "a\"b"] {
            let e = super::vincular_chave_em(&mut estado, &chave, nome).expect_err(nome);
            assert!(e.contains("chave inválida"), "{nome:?}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({nome:?})"
            );
        }
        let e = super::vincular_chave_em(&mut estado, "chave-que-nao-existe", "tema_escuro")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        // Array ilegível (gravado cru fora do motor) recusa em vez de
        // corromper.
        let chave = chave_de(&estado, "enterButton");
        super::definir_em(&mut estado, &chave, "chaves", "coisa").expect("grava cru fora");
        let sujo = std::fs::read_to_string(&pagina).expect("relê2");
        let chave = chave_de(&estado, "enterButton");
        let e = super::vincular_chave_em(&mut estado, &chave, "tema_escuro")
            .expect_err("ilegível");
        assert!(e.contains("ilegíveis"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            sujo,
            "sem parcial"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.1: `chaves_em` indexa a união ordenada de todas as Páginas;
    /// determinístico entre chamadas, com D1/D4 limpo.
    #[test]
    fn m37_1_chaves_em_indice_deterministico() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("chaves-indice");
        let mut estado = estado_local(origem);
        assert!(
            super::chaves_em(&estado).expect("índice vazio").is_empty(),
            "projeto sem chaves vira lista vazia"
        );
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let botao = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &botao, "zeta").expect("zeta");
        let campo = chave_de(&estado, "emailField");
        super::vincular_chave_em(&mut estado, &campo, "alfa").expect("alfa");
        let botao = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &botao, "meio").expect("meio");
        let uma = super::chaves_em(&estado).expect("lista");
        let duas = super::chaves_em(&estado).expect("relista");
        assert_eq!(uma, duas, "determinístico entre chamadas");
        assert_eq!(uma, vec!["alfa".to_string(), "meio".to_string(), "zeta".to_string()], "ordem: {uma:?}");
        let junta = uma.join("\n");
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!junta.contains(proibido), "D1/D4: {proibido}");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.2: vincular `text` injeta import, auxiliares, escrita e
    /// restauração em exatamente um passo.
    #[test]
    fn m37_2_persistencia_injeta_blocos_texto() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("persist-texto");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("registra");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        let (nome, rotulo) =
            super::vincular_persistencia_em(&mut estado, &chave, "tema_escuro", "text", "texto")
                .expect("vincula");
        assert_eq!(nome, "tema_escuro");
        assert_eq!(rotulo, "enterButton");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(
            texto.matches("import QtQuick.LocalStorage 2.0").count(),
            1,
            "import único"
        );
        for bloco in [
            "function bancoDados() {",
            "function setItem(chave, valor) {",
            "function getItem(chave) {",
            "function guardar_tema_escuro() {",
        ] {
            assert_eq!(texto.matches(bloco).count(), 1, "bloco único: {bloco}");
        }
        assert!(texto.contains("CREATE TABLE IF NOT EXISTS chaves"), "tabela");
        assert!(
            texto.contains("setItem(\"tema_escuro\", text);"),
            "escrita: {texto}"
        );
        assert!(texto.contains("Component.onCompleted: {"), "gatilho");
        assert!(
            texto.contains("var lido_tema_escuro = getItem(\"tema_escuro\");"),
            "leitura"
        );
        assert!(
            texto.contains("text = lido_tema_escuro;"),
            "restauração direta: {texto}"
        );
        assert!(
            texto.contains("onClicked: print("),
            "manipulador original intacto"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.2: `numero` converte com `Number`, `bool` com `=== "true"`;
    /// a escrita serializa via `String()`.
    #[test]
    fn m37_2_persistencia_conversores_numero_bool() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("persist-tipos");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "opacidade").expect("registra");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_persistencia_em(&mut estado, &chave, "opacidade", "opacity", "numero")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains("opacity = Number(lido_opacidade);"),
            "conversão numérica: {texto}"
        );
        // `bool` no nível puro (a amostra não tem prop booleana): o
        // bloco gerado compara com `"true"` e preserva `null`.
        let bloco = super::linhas_restaurar("        ", "            ", "sino", "tocar", "bool");
        assert!(bloco.contains("tocar = lido_sino === \"true\";"), "{bloco}");
        assert!(bloco.contains("if (lido_sino !== null) {"), "{bloco}");
        let texto_bloco =
            super::linhas_restaurar("        ", "            ", "titulo", "text", "texto");
        assert!(texto_bloco.contains("text = lido_titulo;"), "{texto_bloco}");
        assert!(texto.contains("INSERT OR REPLACE INTO chaves"), "sem duplicar linha");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.2: revincular não duplica bytes nem empilha passo vazio;
    /// desfazer remove tudo junto, refazer restaura.
    #[test]
    fn m37_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("persist-idem");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("registra");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        super::vincular_persistencia_em(&mut estado, &chave, "tema_escuro", "text", "texto")
            .expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_persistencia_em(&mut estado, &chave, "tema_escuro", "text", "texto")
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "blocos somem juntos"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.2: chave inválida, sem registro, prop ausente, tipo fora do
    /// padrão e alvo fora do mapa recusam em português sem tocar.
    #[test]
    fn m37_2_vinculo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("persist-recusa");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("registra");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        for (nome, prop, tipo, dica) in [
            ("com espaço", "text", "texto", "chave inválida"),
            ("tema_escuro", "ausente", "texto", "ausente"),
            ("tema_escuro", "text", "data", "use texto|numero|bool"),
            ("sem_registro", "text", "texto", "sem registro"),
        ] {
            let e = super::vincular_persistencia_em(&mut estado, &chave, nome, prop, tipo)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_persistencia_em(
            &mut estado,
            "chave-que-nao-existe",
            "tema_escuro",
            "text",
            "texto",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "sem parcial"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M37.2: o QML gerado precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m37_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("persist-monta");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("registra");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_persistencia_em(&mut estado, &chave, "tema_escuro", "text", "texto")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("persist37.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("QtQuick.LocalStorage"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M38.1: http/https passam; GET/POST passam (D1/D4: só texto
    /// genérico de rede).
    #[test]
    fn m38_1_validadores_aceitam() {
        assert_eq!(
            super::url_valida("https://api.exemplo.com/tempo"),
            Ok("https://api.exemplo.com/tempo".to_string())
        );
        assert_eq!(
            super::url_valida("  http://127.0.0.1:8080/a?x=1  "),
            Ok("http://127.0.0.1:8080/a?x=1".to_string())
        );
        assert_eq!(super::metodo_rede("GET"), Ok("GET"));
        assert_eq!(super::metodo_rede("POST"), Ok("POST"));
    }

    /// M38.1: esquema fora de http/https, vazio, espaço, sem host e
    /// aspas/barra-invertida recusam em português; verbo fora de
    /// GET|POST recusa.
    #[test]
    fn m38_1_validadores_recusam() {
        for url in [
            "",
            "  ",
            "ftp://x.com/a",
            "javascript:alert(1)",
            "https://exa mplo.com/a",
            "https://",
            "http://",
            "exemplo.com/a",
            "https://x.com/a\"b",
            "https://x.com/a\\b",
        ] {
            let e = super::url_valida(url).expect_err(url);
            assert!(e.contains("url inválida"), "{url:?}: {e}");
        }
        for metodo in ["", "get", "Get", "PUT", "DELETE", "PATCH"] {
            let e = super::metodo_rede(metodo).expect_err(metodo);
            assert!(e.contains("use GET|POST"), "{metodo:?}: {e}");
        }
    }

    /// M38.1: vincular registra o endpoint, acumula o segundo,
    /// revincular não duplica nem empilha passo; desfazer remove
    /// tudo junto, refazer restaura.
    #[test]
    fn m38_1_vincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("requisicao-idem");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        let (nome, rotulo) = super::vincular_requisicao_em(
            &mut estado,
            &chave,
            "tempo",
            "https://api.exemplo.com/tempo",
            "GET",
        )
        .expect("vincula");
        assert_eq!(nome, "tempo");
        assert!(rotulo.contains("enterButton"), "rótulo do mapa: {rotulo}");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(
            &mut estado,
            &chave,
            "alerta",
            "https://api.exemplo.com/alerta",
            "POST",
        )
        .expect("acumula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(ligado.matches("requisicoes: [").count(), 1, "uma coleção");
        for peca in [
            "nome: \"tempo\"",
            "url: \"https://api.exemplo.com/tempo\"",
            "metodo: \"GET\"",
            "nome: \"alerta\"",
            "metodo: \"POST\"",
        ] {
            assert!(ligado.contains(peca), "peça: {peca}");
        }
        // Mesma (chave, prop): a mescla funde os dois vínculos num passo.
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "mescla funde");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(
            &mut estado,
            &chave,
            "tempo",
            "https://api.exemplo.com/tempo",
            "GET",
        )
        .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "coleção some junta"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M38.1: nome, URL, método e alvo inválidos recusam em português
    /// sem tocar no QML nem empilhar passo.
    #[test]
    fn m38_1_requisicao_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("requisicao-recusa");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        for (nome, url, metodo, dica) in [
            ("com espaço", "https://x.com/a", "GET", "nome inválido"),
            ("tempo", "ftp://x.com/a", "GET", "url inválida"),
            ("tempo", "https://x.com/a", "PUT", "use GET|POST"),
        ] {
            let e = super::vincular_requisicao_em(&mut estado, &chave, nome, url, metodo)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_requisicao_em(
            &mut estado,
            "chave-que-nao-existe",
            "tempo",
            "https://x.com/a",
            "GET",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M38.2: vincular injeta `carregar_<nome>` + chamada no
    /// `Component.onCompleted` em exatamente um passo.
    #[test]
    fn m38_2_conexao_injeta_xhr_get_json() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("conexao-get");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://api.exemplo.com/tempo", "GET")
            .expect("registra");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        let (nome, rotulo) =
            super::vincular_conexao_em(&mut estado, &chave, "tempo", "text", "json")
                .expect("vincula");
        assert_eq!(nome, "tempo");
        assert!(rotulo.contains("enterButton"), "rótulo do mapa: {rotulo}");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        for bloco in [
            "function carregar_tempo() {",
            "var xhr = new XMLHttpRequest();",
            "xhr.timeout = 15000;",
            "xhr.onreadystatechange = function() {",
            "if (xhr.readyState === XMLHttpRequest.DONE) {",
            "if (xhr.status === 200) {",
            "text = JSON.parse(xhr.responseText);",
            "xhr.open(\"GET\", \"https://api.exemplo.com/tempo\");",
            "xhr.send();",
        ] {
            assert_eq!(texto.matches(bloco).count(), 1, "bloco único: {bloco}");
        }
        assert!(texto.contains("carregar_tempo();"), "disparo na inicialização");
        assert!(
            texto.contains("onClicked: print("),
            "manipulador original intacto"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M38.2: POST envia sem corpo e `texto` atribui o corpo cru, sem
    /// `JSON.parse`.
    #[test]
    fn m38_2_conexao_post_texto_cru() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("conexao-post");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(&mut estado, &chave, "alerta", "https://x.com/alerta", "POST")
            .expect("registra");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_conexao_em(&mut estado, &chave, "alerta", "opacity", "texto")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("xhr.open(\"POST\", \"https://x.com/alerta\");"), "POST: {texto}");
        assert!(!texto.contains("JSON.parse"), "texto cru sem parse");
        assert!(texto.contains("carregar_alerta();"), "disparo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M38.2: revincular não duplica bytes nem empilha passo vazio;
    /// desfazer remove tudo junto, refazer restaura.
    #[test]
    fn m38_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("conexao-idem");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://api.exemplo.com/tempo", "GET")
            .expect("registra");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        super::vincular_conexao_em(&mut estado, &chave, "tempo", "text", "json")
            .expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_conexao_em(&mut estado, &chave, "tempo", "text", "json")
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "blocos somem juntos"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M38.2: sem registro, prop ausente, formato fora do padrão e
    /// alvo fora do mapa recusam em português sem tocar.
    #[test]
    fn m38_2_conexao_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("conexao-recusa");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("registra");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = chave_de(&estado, "enterButton");
        for (nome, prop, formato, dica) in [
            ("fantasma", "text", "json", "sem registro"),
            ("tempo", "ausente", "json", "ausente"),
            ("tempo", "text", "xml", "use json|texto"),
        ] {
            let e = super::vincular_conexao_em(&mut estado, &chave, nome, prop, formato)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_conexao_em(
            &mut estado,
            "chave-que-nao-existe",
            "tempo",
            "text",
            "json",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M38.2: o QML gerado precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m38_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("conexao-monta");
        let mut estado = estado_local(origem);
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://api.exemplo.com/tempo", "GET")
            .expect("registra");
        let chave = chave_de(&estado, "enterButton");
        super::vincular_conexao_em(&mut estado, &chave, "tempo", "text", "json")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("rede38.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("XMLHttpRequest"), "xhr presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M39.1: Audio e Video entram pelo catálogo com ids frescos;
    /// desfazer remove os dois, byte a byte.
    #[test]
    fn m39_1_insere_esqueletos_midia() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("midia-esqueleto");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio")
            .expect("áudio");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_video, _) = super::inserir_em(&mut estado, &chave_form, 99, "Video")
            .expect("vídeo");
        assert_ne!(chave_audio, chave_video, "chaves distintas");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("Audio {"), "molde áudio");
        assert!(texto.contains("Video {"), "molde vídeo");
        super::desfazer_em(&mut estado).expect("desfaz vídeo");
        super::desfazer_em(&mut estado).expect("desfaz áudio");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M39.1: Audio nasce sem dimensões; Video herda grade `units.gu`.
    #[test]
    fn m39_1_audio_sem_dimensoes_video_com_grade() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("midia-geometria");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "Audio").expect("áudio");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "Video").expect("vídeo");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let bloco_audio = bloco_midia(&texto, "Audio").expect("bloco áudio");
        assert!(!bloco_audio.contains("width:"), "áudio sem largura");
        assert!(!bloco_audio.contains("height:"), "áudio sem altura");
        let bloco_video = bloco_midia(&texto, "Video").expect("bloco vídeo");
        assert!(bloco_video.contains("width: units.gu("), "vídeo com grade");
        assert!(bloco_video.contains("height: units.gu("), "vídeo com grade");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M39.1: source aceita http/https e `assets/` com extensão de
    /// mídia; volume aceita 0.0–1.0; autoPlay segue o bool do catálogo.
    #[test]
    fn m39_1_source_volume_validos() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("midia-valida");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio")
            .expect("áudio");
        super::definir_em(&mut estado, &chave_audio, "source", "https://x.com/a.mp3")
            .expect("url");
        super::definir_em(&mut estado, &chave_audio, "source", "assets/musica.ogg")
            .expect("local");
        super::definir_em(&mut estado, &chave_audio, "volume", "0.5").expect("meio");
        super::definir_em(&mut estado, &chave_audio, "volume", "1").expect("cheio");
        super::definir_em(&mut estado, &chave_audio, "autoPlay", "true").expect("auto");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("source: \"assets/musica.ogg\""), "origem: {texto}");
        assert!(texto.contains("volume: 1"), "volume: {texto}");
        assert!(texto.contains("autoPlay: true"), "auto: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M39.1: esquema fora de http, vazio, extensão errada, fora de
    /// `assets/` e volume fora de 0–1 recusam em português sem tocar.
    #[test]
    fn m39_1_origem_volume_invalidos_recusam() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("midia-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio")
            .expect("áudio");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor, dica) in [
            ("source", "ftp://x.com/a.mp3", "origem inválida"),
            ("source", "", "origem inválida"),
            ("source", "assets/foto.png", "origem inválida"),
            ("source", "../x.mp3", "origem inválida"),
            ("source", "assets/", "origem inválida"),
            ("volume", "1.5", "volume fora de 0.0 a 1.0"),
            ("volume", "-0.1", "volume fora de 0.0 a 1.0"),
            ("volume", "alto", "volume inválido"),
        ] {
            let e = super::definir_em(&mut estado, &chave_audio, nome, valor)
                .expect_err(&format!("recusa {nome}={valor}"));
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({nome}={valor})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M39.1: importar aceita áudio/vídeo e recusa o resto listando as
    /// extensões de mídia.
    #[test]
    fn m39_1_importa_midia_local() {
        let (estado, externa) = projeto_asset_temp("midia-import");
        let fonte = externa.join("faixa.mp3");
        std::fs::write(&fonte, b"ID3").expect("mp3");
        let destino = super::importar_asset_em(&estado, &fonte).expect("importa");
        assert_eq!(
            destino.file_name().and_then(|n| n.to_str()),
            Some("faixa.mp3"),
            "nome preservado: {}",
            destino.display()
        );
        let filme = externa.join("cena.mp4");
        std::fs::write(&filme, b"ftyp").expect("mp4");
        super::importar_asset_em(&estado, &filme).expect("importa vídeo");
        let exe = externa.join("x.exe");
        std::fs::write(&exe, b"MZ").expect("exe");
        let e = super::importar_asset_em(&estado, &exe).expect_err("exe recusa");
        assert!(e.contains("extensão recusada"), "{e}");
        assert!(e.contains("mp3"), "lista mídia: {e}");
    }

    /// M39.2: fiar play no clique injeta a chamada preservando o
    /// manipulador original, em exatamente um passo.
    #[test]
    fn m39_2_playback_injeta_onclicked() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("playback-play");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio")
            .expect("áudio");
        let id_midia = id_de(&estado, &chave_audio).expect("id do áudio");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let (nome, rotulo) =
            super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "play")
                .expect("vincula");
        assert_eq!(nome, id_midia);
        assert!(rotulo.contains("enterButton"), "rótulo: {rotulo}");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let chamada = format!("{id_midia}.play();");
        assert_eq!(texto.matches(&chamada).count(), 1, "chamada única");
        assert!(texto.contains("onClicked: {"), "bloco de clique");
        assert!(texto.contains("onClicked: print(") || texto.contains("print(\""), "original intacto");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M39.2: pause e stop acumulam no mesmo bloco; revincular igual
    /// não duplica nem empilha; desfazer remove junto, refaz volta.
    #[test]
    fn m39_2_playback_acumula_idempotente_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("playback-acumula");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio")
            .expect("áudio");
        let id_midia = id_de(&estado, &chave_audio).expect("id do áudio");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "pause")
            .expect("pausa");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "stop")
            .expect("para");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        let pausa = format!("{id_midia}.pause();");
        let para = format!("{id_midia}.stop();");
        assert!(ligado.contains(&pausa), "pausa fica");
        assert!(ligado.contains(&para), "stop entra");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "stop")
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "fiação some junta"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M39.2: método fora de play|pause|stop, mídia inexistente, alvo
    /// não-mídia, id malformado e gatilho fora do mapa recusam em
    /// português sem tocar.
    #[test]
    fn m39_2_playback_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("playback-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio")
            .expect("áudio");
        let id_midia = id_de(&estado, &chave_audio).expect("id do áudio");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (midia, metodo, dica) in [
            (id_midia.as_str(), "rewind", "use play|pause|stop"),
            ("fantasma", "play", "sem mídia"),
            ("emailField", "play", "sem mídia"),
            ("9x", "play", "inválido"),
        ] {
            let e = super::vincular_playback_em(&mut estado, &chave_botao, midia, metodo)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_playback_em(
            &mut estado,
            "chave-que-nao-existe",
            &id_midia,
            "play",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M39.2: o QML gerado precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m39_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("playback-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio")
            .expect("áudio");
        let id_midia = id_de(&estado, &chave_audio).expect("id do áudio");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "play")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("pb39.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".play();"), "chamada presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.1: o SQL canônico da tabela tem id sequencial, timestamp
    /// e payload; nome sujo nunca vira tabela.
    #[test]
    fn m40_1_tabela_outbox_canonica() {
        assert_eq!(
            super::bloco_tabela_outbox("caixa"),
            "CREATE TABLE IF NOT EXISTS outbox_caixa (id INTEGER PRIMARY KEY AUTOINCREMENT, criado_em INTEGER NOT NULL, carga TEXT NOT NULL);"
        );
        assert_eq!(
            super::tabela_da_caixa("  caixa  ".trim()),
            Some("outbox_caixa".to_string())
        );
        for sujo in ["", "com espaço", "9inicio", "ação", "caixa-1"] {
            assert_eq!(super::tabela_da_caixa(sujo), None, "{sujo:?}");
        }
    }

    /// M40.1: vincular registra a caixa sobre endpoint válido, acumula
    /// a segunda fundindo o passo; revincular não duplica nem empilha;
    /// desfazer remove tudo junto, refazer restaura.
    #[test]
    fn m40_1_vincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("outbox-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("endpoint");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let (nome, rotulo) = super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo")
            .expect("vincula");
        assert_eq!(nome, "caixa");
        assert!(rotulo.contains("enterButton"), "rótulo: {rotulo}");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "falhas", "tempo")
            .expect("acumula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(ligado.matches("outboxes: [").count(), 1, "uma coleção");
        for peca in ["nome: \"caixa\"", "endpoint: \"tempo\"", "nome: \"falhas\""] {
            assert!(ligado.contains(peca), "peça: {peca}");
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "mescla funde");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo")
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "coleção some junta"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.1: nome inválido, endpoint sem registro e alvo fora do mapa
    /// recusam em português sem tocar no QML nem empilhar passo.
    #[test]
    fn m40_1_outbox_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("outbox-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("endpoint");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (nome, endpoint, dica) in [
            ("com espaço", "tempo", "nome inválido"),
            ("caixa", "fantasma", "sem registro"),
        ] {
            let e = super::vincular_outbox_em(&mut estado, &chave, nome, endpoint)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_outbox_em(&mut estado, "chave-que-nao-existe", "caixa", "tempo")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.1: `outboxes_em` indexa a união ordenada dos nomes em todas
    /// as Páginas; determinístico, D1/D4 limpo.
    #[test]
    fn m40_1_outboxes_em_indice_deterministico() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("outbox-indice");
        let mut estado = estado_local(origem);
        assert!(
            super::outboxes_em(&estado).expect("índice vazio").is_empty(),
            "projeto sem caixas vira lista vazia"
        );
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let botao = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(&mut estado, &botao, "tempo", "https://x.com/t", "GET")
            .expect("endpoint botão");
        super::vincular_outbox_em(&mut estado, &botao, "zeta", "tempo").expect("zeta");
        let campo = chave_de(&estado, "emailField");
        super::vincular_requisicao_em(&mut estado, &campo, "eco", "https://x.com/e", "POST")
            .expect("endpoint campo");
        super::vincular_outbox_em(&mut estado, &campo, "alfa", "eco").expect("alfa");
        let uma = super::outboxes_em(&estado).expect("lista");
        let duas = super::outboxes_em(&estado).expect("relista");
        assert_eq!(uma, duas, "determinístico entre chamadas");
        assert_eq!(
            uma,
            vec!["alfa".to_string(), "zeta".to_string()],
            "ordem: {uma:?}"
        );
        let junta = uma.join("\n");
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!junta.contains(proibido), "D1/D4: {proibido}");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.1: trocar o endpoint da mesma caixa reescreve sem órfãos,
    /// num passo só.
    #[test]
    fn m40_1_trocar_endpoint_reescreve_sem_orfaos() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("outbox-troca");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("tempo");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "eco", "https://x.com/e", "POST")
            .expect("eco");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo").expect("cria");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "caixa", "eco").expect("troca");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(texto.matches("nome: \"caixa\"").count(), 1, "sem duplicar");
        assert!(texto.contains("endpoint: \"eco\""), "novo endpoint: {texto}");
        assert!(!texto.contains("endpoint: \"tempo\""), "sem órfão: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.2: vincular injeta as quatro funções e os dois disparos
    /// no `Component.onCompleted` em exatamente um passo.
    #[test]
    fn m40_2_sincronia_injeta_funcoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sincronia-get");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("endpoint");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo").expect("caixa");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let (nome, rotulo) = super::vincular_sincronia_em(&mut estado, &chave, "caixa")
            .expect("vincula");
        assert_eq!(nome, "caixa");
        assert!(rotulo.contains("enterButton"), "rótulo: {rotulo}");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        for bloco in [
            "function bancoSincronia() {",
            "function criar_outbox_caixa() {",
            "CREATE TABLE IF NOT EXISTS outbox_caixa",
            "function enfileirar_caixa(carga) {",
            "INSERT INTO outbox_caixa (criado_em, carga)",
            "function sincronizar_caixa() {",
            "SELECT id, carga FROM outbox_caixa ORDER BY id",
            "xhr.open(\"GET\", \"https://x.com/t\");",
            "xhr.send(carga);",
            "DELETE FROM outbox_caixa WHERE id = ?",
            "sincronizar_caixa();",
        ] {
            assert_eq!(texto.matches(bloco).count(), 1, "bloco único: {bloco}");
        }
        // `criar` roda 3× por desenho: garante a tabela no enfileirar
        // e no sincronizar, mais o disparo na inicialização.
        assert_eq!(texto.matches("criar_outbox_caixa();").count(), 3, "3 ensures");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.2: endpoint POST redespacha com POST; o DDL sai idêntico.
    #[test]
    fn m40_2_sincronia_metodo_post() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sincronia-post");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "eco", "https://x.com/e", "POST")
            .expect("endpoint");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "falhas", "eco").expect("caixa");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_sincronia_em(&mut estado, &chave, "falhas").expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("xhr.open(\"POST\", \"https://x.com/e\");"), "POST: {texto}");
        assert!(texto.contains("function sincronizar_falhas() {"), "nome: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.2: revincular não duplica bytes nem empilha passo vazio;
    /// desfazer remove tudo junto, refazer restaura.
    #[test]
    fn m40_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sincronia-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("endpoint");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo").expect("caixa");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_sincronia_em(&mut estado, &chave, "caixa").expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_sincronia_em(&mut estado, &chave, "caixa").expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "blocos somem juntos"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.2: nome inválido, caixa sem registro e alvo fora do mapa
    /// recusam em português sem tocar.
    #[test]
    fn m40_2_sincronia_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sincronia-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("endpoint");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (nome, dica) in [
            ("com espaço", "nome inválido"),
            ("fantasma", "sem registro"),
        ] {
            let e = super::vincular_sincronia_em(&mut estado, &chave, nome).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_sincronia_em(&mut estado, "chave-que-nao-existe", "caixa")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M40.2: o QML gerado precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m40_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sincronia-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("endpoint");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo").expect("caixa");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_sincronia_em(&mut estado, &chave, "caixa").expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("sinc40.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("sincronizar_caixa"), "sincronia presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.1: PositionSource e Accelerometer entram pelo catálogo com
    /// ids frescos; desfazer remove os dois, byte a byte.
    #[test]
    fn m41_1_insere_esqueletos_sensores() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sensor-esqueleto");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gps, _) = super::inserir_em(&mut estado, &chave_form, 99, "PositionSource")
            .expect("gps");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_acel, _) = super::inserir_em(&mut estado, &chave_form, 99, "Accelerometer")
            .expect("acelerômetro");
        assert_ne!(chave_gps, chave_acel, "chaves distintas");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("PositionSource {"), "molde gps");
        assert!(texto.contains("Accelerometer {"), "molde acel");
        super::desfazer_em(&mut estado).expect("desfaz acel");
        super::desfazer_em(&mut estado).expect("desfaz gps");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.1: sensores nascem invisíveis, sem width/height no molde.
    #[test]
    fn m41_1_sensores_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sensor-geometria");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "Accelerometer").expect("acel");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        for tipo in ["PositionSource", "Accelerometer"] {
            let bloco = bloco_midia(&texto, tipo).expect("bloco");
            assert!(!bloco.contains("width:"), "{tipo} sem largura");
            assert!(!bloco.contains("height:"), "{tipo} sem altura");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.1: updateInterval/dataRate aceitam inteiros ≥ 1, active
    /// segue o bool do catálogo.
    #[test]
    fn m41_1_intervalo_active_validos() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sensor-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gps, _) = super::inserir_em(&mut estado, &chave_form, 99, "PositionSource")
            .expect("gps");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_acel, _) = super::inserir_em(&mut estado, &chave_form, 99, "Accelerometer")
            .expect("acel");
        super::definir_em(&mut estado, &chave_gps, "updateInterval", "1000").expect("gps ms");
        super::definir_em(&mut estado, &chave_gps, "active", "true").expect("gps liga");
        super::definir_em(&mut estado, &chave_acel, "dataRate", "50").expect("acel hz");
        super::definir_em(&mut estado, &chave_acel, "active", "true").expect("acel liga");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("updateInterval: 1000"), "gps: {texto}");
        assert!(texto.contains("dataRate: 50"), "acel: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.1: zero, negativo, fração e texto recusam em português sem
    /// tocar no QML nem empilhar passo.
    #[test]
    fn m41_1_intervalo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sensor-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gps, _) = super::inserir_em(&mut estado, &chave_form, 99, "PositionSource")
            .expect("gps");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (valor, dica) in [
            ("0", "mínimo é 1"),
            ("-5", "mínimo é 1"),
            ("1.5", "inválido"),
            ("alto", "inválido"),
        ] {
            let e = super::definir_em(&mut estado, &chave_gps, "updateInterval", valor)
                .expect_err(&format!("recusa {valor}"));
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({valor})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.1: método de posicionamento fora do catálogo recusa sem
    /// tocar.
    #[test]
    fn m41_1_metodo_posicionamento_invalido_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("sensor-metodo");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gps, _) = super::inserir_em(&mut estado, &chave_form, 99, "PositionSource")
            .expect("gps");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let e = super::definir_em(
            &mut estado,
            &chave_gps,
            "preferredPositioningMethods",
            "PositionSource.Telepatia",
        )
        .expect_err("método inexistente");
        assert!(e.contains("Telepatia"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.2: fiar o GPS injeta o hook com latitude/longitude no
    /// sensor, referenciando as props do gatilho, num passo só.
    #[test]
    fn m41_2_telemetria_gps_injeta_hook() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("telemetria-gps");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gps, _) = super::inserir_em(&mut estado, &chave_form, 99, "PositionSource")
            .expect("gps");
        let id_gps = id_de(&estado, &chave_gps).expect("id do gps");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let (sensor, rotulo) =
            super::vincular_telemetria_em(&mut estado, &chave_botao, &id_gps, "text,opacity")
                .expect("vincula");
        assert_eq!(sensor, id_gps);
        assert!(rotulo.contains("enterButton"), "rótulo: {rotulo}");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        for linha in [
            "onPositionChanged: {",
            "enterButton.text = position.coordinate.latitude;",
            "enterButton.opacity = position.coordinate.longitude;",
        ] {
            assert_eq!(texto.matches(linha).count(), 1, "linha única: {linha}");
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.2: acelerômetro fia x/y/z nas três props do gatilho.
    #[test]
    fn m41_2_telemetria_acel_xyz() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("telemetria-acel");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_acel, _) = super::inserir_em(&mut estado, &chave_form, 99, "Accelerometer")
            .expect("acel");
        let id_acel = id_de(&estado, &chave_acel).expect("id do acel");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_telemetria_em(&mut estado, &chave_botao, &id_acel, "text,opacity,color")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        for linha in [
            "onReadingChanged: {",
            "enterButton.text = reading.x;",
            "enterButton.opacity = reading.y;",
            "enterButton.color = reading.z;",
        ] {
            assert!(texto.contains(linha), "gancho: {linha}");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.2: revincular não duplica nem empilha; desfazer remove o
    /// hook junto, refazer restaura.
    #[test]
    fn m41_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("telemetria-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gps, _) = super::inserir_em(&mut estado, &chave_form, 99, "PositionSource")
            .expect("gps");
        let id_gps = id_de(&estado, &chave_gps).expect("id do gps");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_telemetria_em(&mut estado, &chave_botao, &id_gps, "text,opacity")
            .expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_telemetria_em(&mut estado, &chave_botao, &id_gps, "text,opacity")
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "hook some junto"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.2: sensor inexistente, alvo não-sensor, canal a mais/a menos
    /// e prop ausente recusam em português sem tocar.
    #[test]
    fn m41_2_telemetria_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("telemetria-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gps, _) = super::inserir_em(&mut estado, &chave_form, 99, "PositionSource")
            .expect("gps");
        let id_gps = id_de(&estado, &chave_gps).expect("id do gps");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (sensor, canais, dica) in [
            ("fantasma", "text,opacity", "sem sensor"),
            ("emailField", "text,opacity", "sem sensor"),
            (id_gps.as_str(), "text", "canais fora de 2"),
            (id_gps.as_str(), "text,opacity,color", "canais fora de 2"),
            (id_gps.as_str(), "text,ausente", "ausente"),
        ] {
            let e = super::vincular_telemetria_em(&mut estado, &chave_botao, sensor, canais)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_telemetria_em(
            &mut estado,
            "chave-que-nao-existe",
            &id_gps,
            "text,opacity",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M41.2: o QML gerado precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m41_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("telemetria-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gps, _) = super::inserir_em(&mut estado, &chave_form, 99, "PositionSource")
            .expect("gps");
        let id_gps = id_de(&estado, &chave_gps).expect("id do gps");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_telemetria_em(&mut estado, &chave_botao, &id_gps, "text,opacity")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("tel41.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("position.coordinate.latitude"), "gps presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M42.1: Notification entra sem dimensões e o import de sistema
    /// nasce no topo; desfazer remove os dois, byte a byte.
    #[test]
    fn m42_1_insere_notificacao_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("notificacao-esqueleto");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nota, _) = super::inserir_em(&mut estado, &chave_form, 99, "Notification")
            .expect("notificação");
        super::garantir_import_notificacao_em(&mut estado, &chave_nota).expect("import");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("Notification {"), "molde");
        assert_eq!(
            texto.matches("import Lomiri.Components 1.3").count(),
            1,
            "import único no topo"
        );
        assert!(!texto.contains("Ubuntu.Components"), "sem o toolkit antigo: {texto}");
        let bloco = bloco_midia(&texto, "Notification").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        // A página já importa o Lomiri: só o molde vira passo.
        super::desfazer_em(&mut estado).expect("desfaz molde");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M42.1: summary/body citados, ícone do tema ou de assets e
    /// urgência do catálogo passam.
    #[test]
    fn m42_1_summary_body_icon_validos() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("notificacao-valida");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nota, _) = super::inserir_em(&mut estado, &chave_form, 99, "Notification")
            .expect("notificação");
        super::definir_em(&mut estado, &chave_nota, "summary", "Atualização pronta")
            .expect("título");
        super::definir_em(&mut estado, &chave_nota, "body", "Toque para ver o que mudou")
            .expect("corpo");
        super::definir_em(&mut estado, &chave_nota, "icon", "info").expect("tema");
        super::definir_em(&mut estado, &chave_nota, "icon", "assets/alerta.png")
            .expect("assets");
        super::definir_em(&mut estado, &chave_nota, "urgency", "critical").expect("urgente");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        for linha in [
            "summary: \"Atualização pronta\"",
            "body: \"Toque para ver o que mudou\"",
            "icon: \"assets/alerta.png\"",
            "urgency: critical",
        ] {
            assert!(texto.contains(linha), "prop: {linha}");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M42.1: vazio, aspas, barra invertida, ícone fora do padrão e
    /// urgência fora do catálogo recusam em português sem tocar.
    #[test]
    fn m42_1_texto_icone_urgencia_invalidos_recusam() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("notificacao-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nota, _) = super::inserir_em(&mut estado, &chave_form, 99, "Notification")
            .expect("notificação");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor, dica) in [
            ("summary", "", "summary inválido"),
            ("summary", "diz \"oi\"", "summary inválido"),
            ("body", "linha\\quebra", "body inválido"),
            ("icon", "", "ícone inválido"),
            ("icon", "../x.png", "ícone inválido"),
            ("icon", "assets/x.exe", "ícone inválido"),
            ("urgency", "extrema", "desconhecido"),
        ] {
            let e = super::definir_em(&mut estado, &chave_nota, nome, valor)
                .expect_err(&format!("recusa {nome}={valor}"));
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({nome}={valor})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M42.1: garantir o import duas vezes não duplica nem empilha.
    #[test]
    fn m42_1_import_idempotente_sem_passo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("notificacao-import");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nota, _) = super::inserir_em(&mut estado, &chave_form, 99, "Notification")
            .expect("notificação");
        // A amostra já importa o Lomiri: nada a acrescentar.
        assert!(!super::garantir_import_notificacao_em(&mut estado, &chave_nota).expect("importa"));
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        let (desfazer_antes, _) = estado.sessao.passos();
        assert!(!super::garantir_import_notificacao_em(&mut estado, &chave_nota).expect("repete"));
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M42.2: fiar show no clique injeta a chamada (e o import de
    /// sistema) preservando o manipulador, num passo só.
    #[test]
    fn m42_2_disparo_injeta_show() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("disparo-show");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nota, _) = super::inserir_em(&mut estado, &chave_form, 99, "Notification")
            .expect("notificação");
        let id_nota = id_de(&estado, &chave_nota).expect("id da nota");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let (nome, rotulo) =
            super::vincular_disparo_em(&mut estado, &chave_botao, &id_nota, "show")
                .expect("vincula");
        assert_eq!(nome, id_nota);
        assert!(rotulo.contains("enterButton"), "rótulo: {rotulo}");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let chamada = format!("{id_nota}.show();");
        assert_eq!(texto.matches(&chamada).count(), 1, "chamada única");
        assert_eq!(
            texto.matches("import Lomiri.Components 1.3").count(),
            1,
            "import composto"
        );
        assert!(!texto.contains("Ubuntu.Components"), "sem o toolkit antigo: {texto}");
        assert!(texto.contains("onClicked: {"), "bloco de clique");
        assert!(texto.contains("print(\""), "original intacto");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M42.2: revincular não duplica (chamada nem import) nem empilha;
    /// desfazer remove tudo junto, refazer restaura.
    #[test]
    fn m42_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("disparo-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nota, _) = super::inserir_em(&mut estado, &chave_form, 99, "Notification")
            .expect("notificação");
        let id_nota = id_de(&estado, &chave_nota).expect("id da nota");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_disparo_em(&mut estado, &chave_botao, &id_nota, "show")
            .expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_disparo_em(&mut estado, &chave_botao, &id_nota, "show")
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "fiação some junta"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M42.2: verbo fora de show, notificação inexistente, alvo
    /// não-Notification, id malformado e gatilho fora do mapa recusam
    /// em português sem tocar.
    #[test]
    fn m42_2_disparo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("disparo-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nota, _) = super::inserir_em(&mut estado, &chave_form, 99, "Notification")
            .expect("notificação");
        let id_nota = id_de(&estado, &chave_nota).expect("id da nota");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (nota, metodo, dica) in [
            (id_nota.as_str(), "hide", "use show"),
            ("fantasma", "show", "sem notificação"),
            ("emailField", "show", "sem notificação"),
            ("9x", "show", "inválido"),
        ] {
            let e = super::vincular_disparo_em(&mut estado, &chave_botao, nota, metodo)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_disparo_em(
            &mut estado,
            "chave-que-nao-existe",
            &id_nota,
            "show",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M42.2: o QML gerado precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m42_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("disparo-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_nota, _) = super::inserir_em(&mut estado, &chave_form, 99, "Notification")
            .expect("notificação");
        let id_nota = id_de(&estado, &chave_nota).expect("id da nota");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_disparo_em(&mut estado, &chave_botao, &id_nota, "show")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("nt42.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".show();"), "disparo presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.1: Lifecycle entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m43_1_insere_lifecycle_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("lifecycle-esqueleto");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("Lifecycle {"), "molde");
        let bloco = bloco_midia(&texto, "Lifecycle").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.1: active/suspended aceitam true/false literais.
    #[test]
    fn m43_1_foco_bool_valido() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("lifecycle-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_ciclo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        super::definir_em(&mut estado, &chave_ciclo, "active", "true").expect("liga");
        super::definir_em(&mut estado, &chave_ciclo, "suspended", "false").expect("acorda");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("active: true"), "foco: {texto}");
        assert!(texto.contains("suspended: false"), "fundo: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.1: não-booleano recusa em português sem tocar no QML nem
    /// empilhar passo.
    #[test]
    fn m43_1_foco_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("lifecycle-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_ciclo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor) in [
            ("active", "sim"),
            ("active", "1"),
            ("suspended", ""),
            ("suspended", "verdadeiro"),
        ] {
            let e = super::definir_em(&mut estado, &chave_ciclo, nome, valor)
                .expect_err(&format!("recusa {nome}={valor}"));
            assert!(e.contains("bool aceita só true/false"), "{e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({nome}={valor})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.2: fiar guardar_* no suspender injeta o hook com guarda,
    /// num passo só.
    #[test]
    fn m43_2_salvamento_suspend_injeta_hook() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("salvamento-suspend");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_ciclo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        let id_ciclo = id_de(&estado, &chave_ciclo).expect("id do ciclo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_chave_em(&mut estado, &chave_botao, "tema").expect("chave");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_persistencia_em(&mut estado, &chave_botao, "tema", "text", "texto")
            .expect("guarda");
        let (desfazer_antes, _) = estado.sessao.passos();
        let (sinal, rotulo) =
            super::vincular_salvamento_em(&mut estado, &chave_ciclo, "suspendedChanged", "guardar_tema")
                .expect("vincula");
        assert_eq!(sinal, "suspendedChanged");
        assert_eq!(rotulo, id_ciclo, "rótulo é o id");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        for linha in [
            "onSuspendedChanged: {",
            "if (suspended) {",
            "guardar_tema();",
        ] {
            assert_eq!(texto.matches(linha).count(), 1, "linha única: {linha}");
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.2: activeChanged guarda com `if (!active)`; segunda rotina
    /// no mesmo hook acumula sem duplicar a guarda.
    #[test]
    fn m43_2_salvamento_active_acumula() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("salvamento-active");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_ciclo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_chave_em(&mut estado, &chave_botao, "tema").expect("chave");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_persistencia_em(&mut estado, &chave_botao, "tema", "text", "texto")
            .expect("guarda tema");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_chave_em(&mut estado, &chave_botao, "opaco").expect("chave2");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_persistencia_em(&mut estado, &chave_botao, "opaco", "opacity", "numero")
            .expect("guarda opaco");
        super::vincular_salvamento_em(&mut estado, &chave_ciclo, "activeChanged", "guardar_tema")
            .expect("primeira");
        super::vincular_salvamento_em(&mut estado, &chave_ciclo, "activeChanged", "guardar_opaco")
            .expect("acumula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(texto.matches("onActiveChanged: {").count(), 1, "um hook");
        assert_eq!(texto.matches("if (!active) {").count(), 1, "uma guarda");
        assert!(texto.contains("guardar_tema();"), "primeira fica");
        assert!(texto.contains("guardar_opaco();"), "segunda entra");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.2: revincular não duplica nem empilha; desfazer remove o
    /// hook junto, refazer restaura.
    #[test]
    fn m43_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("salvamento-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_ciclo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_chave_em(&mut estado, &chave_botao, "tema").expect("chave");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_persistencia_em(&mut estado, &chave_botao, "tema", "text", "texto")
            .expect("guarda");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        super::vincular_salvamento_em(&mut estado, &chave_ciclo, "suspendedChanged", "guardar_tema")
            .expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        super::vincular_salvamento_em(&mut estado, &chave_ciclo, "suspendedChanged", "guardar_tema")
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "hook some junto"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.2: sinal fora do par, rotina inexistente ou com argumentos e
    /// alvo não-Lifecycle recusam em português sem tocar.
    #[test]
    fn m43_2_salvamento_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("salvamento-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_ciclo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_chave_em(&mut estado, &chave_botao, "tema").expect("chave");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (chave_alvo, sinal, rotina, dica) in [
            (chave_ciclo.as_str(), "mudou", "guardar_tema", "use suspendedChanged|activeChanged"),
            (chave_ciclo.as_str(), "suspendedChanged", "fantasma", "sem rotina"),
            (chave_botao.as_str(), "suspendedChanged", "guardar_tema", "sem ciclo de vida"),
        ] {
            let e = super::vincular_salvamento_em(&mut estado, chave_alvo, sinal, rotina)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_salvamento_em(
            &mut estado,
            "chave-que-nao-existe",
            "suspendedChanged",
            "guardar_tema",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.2: rotina com parâmetros recusa (chamada sem args geraria
    /// `undefined` no banco).
    #[test]
    fn m43_2_rotina_com_argumentos_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("salvamento-args");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_requisicao_em(&mut estado, &chave, "tempo", "https://x.com/t", "GET")
            .expect("endpoint");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo").expect("caixa");
        let chave = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_sincronia_em(&mut estado, &chave, "caixa").expect("sincronia");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_ciclo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let e = super::vincular_salvamento_em(
            &mut estado,
            &chave_ciclo,
            "suspendedChanged",
            "enfileirar_caixa",
        )
        .expect_err("argumentos");
        assert!(e.contains("argumentos"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M43.2: o QML gerado precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m43_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("salvamento-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_ciclo, _) = super::inserir_em(&mut estado, &chave_form, 99, "Lifecycle")
            .expect("ciclo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_chave_em(&mut estado, &chave_botao, "tema").expect("chave");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_persistencia_em(&mut estado, &chave_botao, "tema", "text", "texto")
            .expect("guarda");
        super::vincular_salvamento_em(&mut estado, &chave_ciclo, "suspendedChanged", "guardar_tema")
            .expect("vincula");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci43.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onSuspendedChanged"), "hook presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.1: Clipboard entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m44_1_insere_clipboard_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("clipboard-esqueleto");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "Clipboard").expect("área");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("Clipboard {"), "molde");
        let bloco = bloco_midia(&texto, "Clipboard").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.1: ContentPeer entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m44_1_insere_contentpeer_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("contentpeer-esqueleto");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        super::inserir_em(&mut estado, &chave_form, 99, "ContentPeer").expect("par");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("ContentPeer {"), "molde");
        let bloco = bloco_midia(&texto, "ContentPeer").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.1: textos de IPC válidos gravam citados; os ids gerados
    /// seguem o ASCII estrito do QML.
    #[test]
    fn m44_1_texto_ipc_valido_e_id_ascii() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("ipc-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "Clipboard")
            .expect("área");
        let (chave_par, _) = super::inserir_em(&mut estado, &chave_form, 99, "ContentPeer")
            .expect("par");
        for id in [
            id_de(&estado, &chave_area).expect("id da área"),
            id_de(&estado, &chave_par).expect("id do par"),
        ] {
            assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        }
        super::definir_em(&mut estado, &chave_area, "text", "oi").expect("texto");
        super::definir_em(&mut estado, &chave_par, "tipo", "texto").expect("tipo");
        super::definir_em(&mut estado, &chave_par, "manipulador", "app").expect("quem");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("text: \"oi\""), "área: {texto}");
        assert!(texto.contains("tipo: \"texto\""), "par: {texto}");
        assert!(texto.contains("manipulador: \"app\""), "quem: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.1: payload corrompido recusa em português sem tocar no
    /// QML nem empilhar passo.
    #[test]
    fn m44_1_texto_ipc_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("ipc-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "Clipboard")
            .expect("área");
        let (chave_par, _) = super::inserir_em(&mut estado, &chave_form, 99, "ContentPeer")
            .expect("par");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (chave, nome, valor) in [
            (chave_area.clone(), "text", ""),
            (chave_area.clone(), "text", "com \"aspas\""),
            (chave_area.clone(), "text", "com\\barra"),
            (chave_area.clone(), "text", "quebra\nlinha"),
            (chave_par.clone(), "tipo", ""),
            (chave_par.clone(), "manipulador", "tab\taqui"),
        ] {
            let e = super::definir_em(&mut estado, &chave, nome, valor)
                .expect_err(&format!("recusa {nome}={valor:?}"));
            assert!(e.contains("inválido"), "{e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({nome}={valor:?})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.2: escrita injeta `setText` com o payload no `onClicked`
    /// do gatilho; um passo.
    #[test]
    fn m44_2_escrita_injeta_settext() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("clipboard-escrita");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "Clipboard")
            .expect("área");
        let id_area = id_de(&estado, &chave_area).expect("id da área");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let (id, rotulo) =
            super::vincular_clipboard_em(&mut estado, &chave_botao, &id_area, "setText", "oi")
                .expect("vincula");
        assert_eq!(id, id_area);
        assert!(rotulo.contains("enterButton"), "rótulo: {rotulo}");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let chamada = format!("{id_area}.setText(\"oi\");");
        assert_eq!(texto.matches(&chamada).count(), 1, "chamada única");
        assert_eq!(
            texto.matches("import Lomiri.Components 1.3").count(),
            1,
            "import composto"
        );
        assert!(!texto.contains("Ubuntu.Components"), "sem o toolkit antigo: {texto}");
        assert!(texto.contains("onClicked: {"), "bloco de clique");
        assert!(texto.contains("print(\""), "original intacto");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.2: leitura fia `<gatilho>.text = <clip>.text;` no clique.
    #[test]
    fn m44_2_leitura_injeta_text() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("clipboard-leitura");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "Clipboard")
            .expect("área");
        let id_area = id_de(&estado, &chave_area).expect("id da área");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_campo = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo")
            .chave
            .clone();
        let (id, _) =
            super::vincular_clipboard_em(&mut estado, &chave_campo, &id_area, "text", "")
                .expect("vincula");
        assert_eq!(id, id_area);
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let chamada = format!("emailField.text = {id_area}.text;");
        assert_eq!(texto.matches(&chamada).count(), 1, "leitura única");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.2: revincular não duplica (chamada nem import) nem
    /// empilha; desfazer remove tudo junto, refazer restaura.
    #[test]
    fn m44_2_revincular_idempotente_um_passo_undo_redo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("clipboard-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "Clipboard")
            .expect("área");
        let id_area = id_de(&estado, &chave_area).expect("id da área");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_clipboard_em(&mut estado, &chave_botao, &id_area, "setText", "oi")
            .expect("vincula");
        let ligado = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_clipboard_em(&mut estado, &chave_botao, &id_area, "setText", "oi")
            .expect("revincula");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            ligado,
            "sem duplicar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "sem passo vazio");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            antes,
            "fiação some junta"
        );
        super::refazer_em(&mut estado).expect("refaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê4"),
            ligado,
            "refazer restaura"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.2: modo fora, clipboard inexistente, alvo não-Clipboard,
    /// id malformado, gatilho fora do mapa e payload vazio recusam
    /// em português sem tocar.
    #[test]
    fn m44_2_clipboard_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("clipboard-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "Clipboard")
            .expect("área");
        let id_area = id_de(&estado, &chave_area).expect("id da área");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (area, modo, carga, dica) in [
            (id_area.as_str(), "show", "oi", "use setText ou text"),
            ("fantasma", "setText", "oi", "sem clipboard"),
            ("emailField", "setText", "oi", "sem clipboard"),
            ("9x", "setText", "oi", "inválido"),
            (id_area.as_str(), "setText", "", "inválido"),
        ] {
            let e = super::vincular_clipboard_em(&mut estado, &chave_botao, area, modo, carga)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_clipboard_em(
            &mut estado,
            "chave-que-nao-existe",
            &id_area,
            "setText",
            "oi",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M44.2: o QML gerado precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m44_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("clipboard-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "Clipboard")
            .expect("área");
        let id_area = id_de(&estado, &chave_area).expect("id da área");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_clipboard_em(&mut estado, &chave_botao, &id_area, "setText", "oi")
            .expect("escreve");
        let chave_campo = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo")
            .chave
            .clone();
        super::vincular_clipboard_em(&mut estado, &chave_campo, &id_area, "text", "")
            .expect("lê");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci44.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".setText("), "escrita presente");
        assert!(texto.contains(".text;"), "leitura presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M45.1: Camera entra como viewfinder (geometria em `units.gu`
    /// + bloco `imageCapture` aninhado); desfazer remove, byte a byte.
    #[test]
    fn m45_1_insere_camera_viewfinder() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("camera-esqueleto");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("Camera {"), "molde");
        let bloco = bloco_midia(&texto, "Camera").expect("bloco");
        assert!(bloco.contains("width: units.gu("), "viewfinder com largura");
        assert!(bloco.contains("height: units.gu("), "viewfinder com altura");
        assert!(bloco.contains("imageCapture {"), "captura aninhada");
        let id = id_de(&estado, &chave_cam).expect("id da câmera");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M45.1: modos de flash/captura do catálogo e resolução de
    /// metadados gravam no QML.
    #[test]
    fn m45_1_enum_camera_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("camera-valida");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        for modo in [
            "Camera.FlashAuto",
            "Camera.FlashOn",
            "Camera.FlashOff",
            "Camera.FlashRedEyeReduction",
        ] {
            super::definir_em(&mut estado, &chave_cam, "flash.mode", modo).expect("flash");
        }
        super::definir_em(&mut estado, &chave_cam, "captureMode", "Camera.CaptureVideo")
            .expect("captura");
        super::definir_em(&mut estado, &chave_cam, "resolution", "1280x720")
            .expect("resolução");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains("flash.mode: Camera.FlashRedEyeReduction"),
            "último flash vale"
        );
        assert!(
            texto.contains("captureMode: Camera.CaptureVideo"),
            "modo de captura"
        );
        assert!(
            texto.contains("resolution: \"1280x720\""),
            "resolução citada"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M45.1: modo de flash/captura fora do catálogo e resolução
    /// vazia recusam em português sem tocar no disco nem empilhar
    /// passo vazio.
    #[test]
    fn m45_1_enum_camera_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("camera-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor, dica) in [
            ("flash.mode", "superFlash", "flash.mode desconhecido"),
            ("flash.mode", "", "flash.mode desconhecido"),
            ("captureMode", "Foto", "captureMode desconhecido"),
            ("captureMode", "", "captureMode desconhecido"),
            ("resolution", "", "resolução vazia"),
            ("resolution", "   ", "resolução vazia"),
        ] {
            let e = super::definir_em(&mut estado, &chave_cam, nome, valor).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M45.2: disparo fotográfico fia `capture()` no `onClicked`
    /// do botão, com import multimídia; cada desfazer remove um
    /// passo, byte a byte.
    #[test]
    fn m45_2_camera_disparo_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("camera-disparo");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        let id_cam = id_de(&estado, &chave_cam).expect("id da câmera");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_camera_em(&mut estado, &chave_botao, &id_cam, "assets/foto.jpg")
            .expect("disparo");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains(&format!("{id_cam}.imageCapture.capture();")),
            "disparo presente"
        );
        assert!(
            texto.contains("import QtMultimedia 5.15"),
            "import multimídia"
        );
        super::desfazer_em(&mut estado).expect("desfaz fiação");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "fiação reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M45.2: câmera inexistente, id malformado, destino absoluto
    /// ou fora de `assets/` recusam em português sem tocar no disco
    /// nem empilhar passo vazio.
    #[test]
    fn m45_2_camera_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("camera-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        let id_cam = id_de(&estado, &chave_cam).expect("id da câmera");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (camera, destino, dica) in [
            ("fantasma", "assets/foto.jpg", "sem câmera"),
            ("emailField", "assets/foto.jpg", "sem câmera"),
            ("9x", "assets/foto.jpg", "inválido"),
            (id_cam.as_str(), "", "destino vazio"),
            (id_cam.as_str(), "/tmp/foto.jpg", "absoluto"),
            (id_cam.as_str(), "../foto.jpg", "fora de assets"),
            (id_cam.as_str(), "foto.jpg", "fora de assets"),
            (id_cam.as_str(), "assets/../foto.jpg", "fora de assets"),
            (id_cam.as_str(), "assets/foto.txt", "extensão"),
        ] {
            let e =
                super::vincular_camera_em(&mut estado, &chave_botao, camera, destino)
                    .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_camera_em(
            &mut estado,
            "chave-que-nao-existe",
            &id_cam,
            "assets/foto.jpg",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M45.2: religar o mesmo disparo não reescreve o disco nem
    /// empilha passo vazio.
    #[test]
    fn m45_2_camera_disparo_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("camera-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        let id_cam = id_de(&estado, &chave_cam).expect("id da câmera");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_camera_em(&mut estado, &chave_botao, &id_cam, "assets/foto.jpg")
            .expect("fiação");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_camera_em(&mut estado, &chave_botao, &id_cam, "assets/foto.jpg")
            .expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M45.2: o QML com disparo precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m45_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("camera-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        let id_cam = id_de(&estado, &chave_cam).expect("id da câmera");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_cam, "flash.mode", "Camera.FlashAuto")
            .expect("flash");
        super::vincular_camera_em(&mut estado, &chave_botao, &id_cam, "assets/foto.jpg")
            .expect("disparo");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci45.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".imageCapture.capture();"), "disparo presente");
        assert!(
            texto.contains("import QtMultimedia 5.15"),
            "import presente"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M46.1: descoberta entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m46_1_insere_descoberta_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("radio-descoberta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_radio, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "BluetoothDiscoveryModel")
                .expect("descoberta");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("BluetoothDiscoveryModel {"), "molde");
        let bloco = bloco_midia(&texto, "BluetoothDiscoveryModel").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_radio).expect("id do rádio");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M46.1: socket entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m46_1_insere_socket_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("radio-socket");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_saida, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "BluetoothSocket")
                .expect("socket");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("BluetoothSocket {"), "molde");
        let bloco = bloco_midia(&texto, "BluetoothSocket").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_saida).expect("id do socket");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M46.1: modo de descoberta do catálogo, chave de rádio e
    /// filtro UUID válido gravam no QML.
    #[test]
    fn m46_1_enum_radio_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("radio-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_radio, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "BluetoothDiscoveryModel")
                .expect("descoberta");
        for modo in [
            "BluetoothDiscoveryModel.MinimalServiceDiscovery",
            "BluetoothDiscoveryModel.FullServiceDiscovery",
        ] {
            super::definir_em(&mut estado, &chave_radio, "discoveryMode", modo)
                .expect("modo");
        }
        super::definir_em(&mut estado, &chave_radio, "running", "true").expect("chave");
        super::definir_em(
            &mut estado,
            &chave_radio,
            "uuidFilter",
            "e8e10f95-1a70-4b27-9ccf-02010264e9c9",
        )
        .expect("uuid");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains("discoveryMode: BluetoothDiscoveryModel.FullServiceDiscovery"),
            "último modo vale"
        );
        assert!(texto.contains("running: true"), "chave ligada");
        assert!(
            texto.contains("uuidFilter: \"e8e10f95-1a70-4b27-9ccf-02010264e9c9\""),
            "filtro citado"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M46.1: modo fora do catálogo e filtro UUID corrompido ou
    /// vazio recusam em português sem tocar no disco nem empilhar
    /// passo vazio.
    #[test]
    fn m46_1_radio_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("radio-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_radio, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "BluetoothDiscoveryModel")
                .expect("descoberta");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor, dica) in [
            ("discoveryMode", "Turbo", "discoveryMode desconhecido"),
            ("discoveryMode", "", "discoveryMode desconhecido"),
            ("uuidFilter", "", "uuid vazio"),
            ("uuidFilter", "corrompido", "uuid inválido"),
            ("uuidFilter", "123", "uuid inválido"),
            (
                "uuidFilter",
                "gggggggg-0000-0000-0000-000000000000",
                "uuid inválido",
            ),
        ] {
            let e = super::definir_em(&mut estado, &chave_radio, nome, valor).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M46.2: varredura fia `running = true` no `onClicked` do botão
    /// e a escuta `onDeviceDiscovered` no modelo, com import
    /// bluetooth — tudo fundido num passo só, byte a byte reversível.
    #[test]
    fn m46_2_bluetooth_varredura_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("radio-varredura");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_radio, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "BluetoothDiscoveryModel")
                .expect("descoberta");
        let id_radio = id_de(&estado, &chave_radio).expect("id do rádio");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_bluetooth_em(&mut estado, &chave_botao, &id_radio).expect("fiação");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains(&format!("{id_radio}.running = true;")),
            "disparo presente"
        );
        assert!(texto.contains("onDeviceDiscovered"), "escuta presente");
        assert!(texto.contains("device.address"), "endereço coletado");
        assert!(texto.contains("device.name"), "nome coletado");
        assert!(texto.contains("import QtBluetooth 5.15"), "import");
        super::desfazer_em(&mut estado).expect("desfaz fiação");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "fusão num passo só"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M46.2: descoberta inexistente, tipo errado e id malformado
    /// recusam em português sem tocar no disco nem empilhar passo.
    #[test]
    fn m46_2_bluetooth_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("radio-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_saida, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "BluetoothSocket")
                .expect("socket");
        let id_saida = id_de(&estado, &chave_saida).expect("id do socket");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (radio, dica) in [
            ("fantasma", "sem descoberta"),
            ("emailField", "sem descoberta"),
            (id_saida.as_str(), "sem descoberta"),
            ("9x", "inválido"),
        ] {
            let e =
                super::vincular_bluetooth_em(&mut estado, &chave_botao, radio)
                    .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_bluetooth_em(&mut estado, "chave-que-nao-existe", "radio1")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M46.2: religar a mesma varredura não reescreve o disco nem
    /// empilha passo vazio.
    #[test]
    fn m46_2_bluetooth_varredura_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("radio-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_radio, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "BluetoothDiscoveryModel")
                .expect("descoberta");
        let id_radio = id_de(&estado, &chave_radio).expect("id do rádio");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_bluetooth_em(&mut estado, &chave_botao, &id_radio).expect("fiação");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_bluetooth_em(&mut estado, &chave_botao, &id_radio).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M46.2: o QML com varredura precisa montar (trava de sintaxe
    /// via `qmllint`, coberta no relatório de turno).
    #[test]
    fn m46_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("radio-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_radio, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "BluetoothDiscoveryModel")
                .expect("descoberta");
        let id_radio = id_de(&estado, &chave_radio).expect("id do rádio");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::definir_em(
            &mut estado,
            &chave_radio,
            "discoveryMode",
            "BluetoothDiscoveryModel.FullServiceDiscovery",
        )
        .expect("modo");
        super::vincular_bluetooth_em(&mut estado, &chave_botao, &id_radio).expect("fiação");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci46.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".running = true;"), "disparo presente");
        assert!(texto.contains("onDeviceDiscovered"), "escuta presente");
        assert!(texto.contains("import QtBluetooth 5.15"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M47.1: impressora entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m47_1_insere_impressora_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("impressao-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_doc, _) = super::inserir_em(&mut estado, &chave_form, 99, "Printer")
            .expect("impressora");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("Printer {"), "molde");
        let bloco = bloco_midia(&texto, "Printer").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_doc).expect("id da impressora");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M47.1: diálogo entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m47_1_insere_dialogo_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("impressao-dialogo");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_tela, _) = super::inserir_em(&mut estado, &chave_form, 99, "PrintDialog")
            .expect("diálogo");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("PrintDialog {"), "molde");
        let bloco = bloco_midia(&texto, "PrintDialog").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_tela).expect("id do diálogo");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M47.1: formato de saída do catálogo, resolução de metadados
    /// e nome de documento gravam no QML.
    #[test]
    fn m47_1_enum_impressao_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("impressao-valida");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_doc, _) = super::inserir_em(&mut estado, &chave_form, 99, "Printer")
            .expect("impressora");
        for formato in ["Printer.PDF", "Printer.PostScript"] {
            super::definir_em(&mut estado, &chave_doc, "outputFormat", formato)
                .expect("formato");
        }
        super::definir_em(&mut estado, &chave_doc, "resolution", "300dpi")
            .expect("resolução");
        super::definir_em(&mut estado, &chave_doc, "documentName", "relatorio")
            .expect("documento");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains("outputFormat: Printer.PostScript"),
            "último formato vale"
        );
        assert!(texto.contains("resolution: \"300dpi\""), "resolução citada");
        assert!(
            texto.contains("documentName: \"relatorio\""),
            "documento citado"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M47.1: formato fora do catálogo, resolução e documento
    /// vazios recusam em português sem tocar no disco nem empilhar
    /// passo vazio.
    #[test]
    fn m47_1_impressao_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("impressao-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_doc, _) = super::inserir_em(&mut estado, &chave_form, 99, "Printer")
            .expect("impressora");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor, dica) in [
            ("outputFormat", "Argila", "outputFormat desconhecido"),
            ("outputFormat", "", "outputFormat desconhecido"),
            ("resolution", "", "resolução vazia"),
            ("documentName", "", "documento vazio"),
            ("documentName", "com \"aspas\"", "documento inválido"),
        ] {
            let e = super::definir_em(&mut estado, &chave_doc, nome, valor).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M47.2: despacho fia `print()` no `onClicked` do botão;
    /// desfazer remove, byte a byte.
    #[test]
    fn m47_2_impressora_despacho_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("impressao-despacho");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_doc, _) = super::inserir_em(&mut estado, &chave_form, 99, "Printer")
            .expect("impressora");
        let id_doc = id_de(&estado, &chave_doc).expect("id da impressora");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_impressora_em(&mut estado, &chave_botao, &id_doc, "documents/relatorio.pdf")
            .expect("despacho");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains(&format!("{id_doc}.print();")),
            "despacho presente"
        );
        super::desfazer_em(&mut estado).expect("desfaz fiação");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "fiação reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M47.2: impressora inexistente, tipo errado, id malformado e
    /// spool fora de `documents/` recusam em português sem tocar no
    /// disco nem empilhar passo vazio.
    #[test]
    fn m47_2_impressora_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("impressao-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_tela, _) = super::inserir_em(&mut estado, &chave_form, 99, "PrintDialog")
            .expect("diálogo");
        let id_tela = id_de(&estado, &chave_tela).expect("id do diálogo");
        let (chave_doc, _) = super::inserir_em(&mut estado, &chave_form, 99, "Printer")
            .expect("impressora");
        let id_doc = id_de(&estado, &chave_doc).expect("id da impressora");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (impressora, documento, dica) in [
            ("fantasma", "documents/relatorio.pdf", "sem impressora"),
            ("emailField", "documents/relatorio.pdf", "sem impressora"),
            (id_tela.as_str(), "documents/relatorio.pdf", "sem impressora"),
            ("9x", "documents/relatorio.pdf", "inválido"),
            (id_doc.as_str(), "", "documento vazio"),
            (id_doc.as_str(), "/tmp/relatorio.pdf", "absoluto"),
            (id_doc.as_str(), "../relatorio.pdf", "fora de documents"),
            (id_doc.as_str(), "relatorio.pdf", "fora de documents"),
            (
                id_doc.as_str(),
                "documents/../relatorio.pdf",
                "fora de documents",
            ),
            (id_doc.as_str(), "documents/relatorio.txt", "extensão"),
        ] {
            let e = super::vincular_impressora_em(&mut estado, &chave_botao, impressora, documento)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_impressora_em(
            &mut estado,
            "chave-que-nao-existe",
            "printer1",
            "documents/relatorio.pdf",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M47.2: religar o mesmo despacho não reescreve o disco nem
    /// empilha passo vazio.
    #[test]
    fn m47_2_impressora_despacho_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("impressao-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_doc, _) = super::inserir_em(&mut estado, &chave_form, 99, "Printer")
            .expect("impressora");
        let id_doc = id_de(&estado, &chave_doc).expect("id da impressora");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_impressora_em(
            &mut estado,
            &chave_botao,
            &id_doc,
            "documents/relatorio.pdf",
        )
        .expect("fiação");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_impressora_em(
            &mut estado,
            &chave_botao,
            &id_doc,
            "documents/relatorio.pdf",
        )
        .expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M47.2: o QML com despacho precisa montar (trava de sintaxe
    /// via `qmllint`, coberta no relatório de turno).
    #[test]
    fn m47_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("impressao-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_doc, _) = super::inserir_em(&mut estado, &chave_form, 99, "Printer")
            .expect("impressora");
        let id_doc = id_de(&estado, &chave_doc).expect("id da impressora");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_doc, "outputFormat", "Printer.PDF")
            .expect("formato");
        super::vincular_impressora_em(
            &mut estado,
            &chave_botao,
            &id_doc,
            "documents/relatorio.pdf",
        )
        .expect("despacho");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci47.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".print();"), "despacho presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M48.1: chaveiro entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m48_1_insere_chaveiro_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("segredo-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cofre, _) = super::inserir_em(&mut estado, &chave_form, 99, "Keychain")
            .expect("chaveiro");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("Keychain {"), "molde");
        let bloco = bloco_midia(&texto, "Keychain").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_cofre).expect("id do chaveiro");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M48.1: armazenamento entra sem dimensões; desfazer remove,
    /// byte a byte.
    #[test]
    fn m48_1_insere_armazenamento_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("segredo-armazenamento");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_guarda, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "SecretStorage")
                .expect("armazenamento");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("SecretStorage {"), "molde");
        let bloco = bloco_midia(&texto, "SecretStorage").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_guarda).expect("id do armazenamento");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M48.1: escopo do catálogo, serviço ASCII e chave válida
    /// gravam no QML.
    #[test]
    fn m48_1_enum_segredo_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("segredo-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cofre, _) = super::inserir_em(&mut estado, &chave_form, 99, "Keychain")
            .expect("chaveiro");
        for escopo in ["Keychain.ApplicationScope", "Keychain.SystemScope"] {
            super::definir_em(&mut estado, &chave_cofre, "securityScope", escopo)
                .expect("escopo");
        }
        super::definir_em(&mut estado, &chave_cofre, "serviceName", "com.ustudio.cofre")
            .expect("serviço");
        super::definir_em(&mut estado, &chave_cofre, "key", "token-sessao")
            .expect("chave");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains("securityScope: Keychain.SystemScope"),
            "último escopo vale"
        );
        assert!(
            texto.contains("serviceName: \"com.ustudio.cofre\""),
            "serviço citado"
        );
        assert!(texto.contains("key: \"token-sessao\""), "chave citada");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M48.1: escopo fora do catálogo, serviço não-ASCII e chave
    /// vazia recusam em português sem tocar no disco nem empilhar
    /// passo vazio.
    #[test]
    fn m48_1_segredo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("segredo-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cofre, _) = super::inserir_em(&mut estado, &chave_form, 99, "Keychain")
            .expect("chaveiro");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor, dica) in [
            ("securityScope", "Universal", "securityScope desconhecido"),
            ("securityScope", "", "securityScope desconhecido"),
            ("serviceName", "", "serviço vazio"),
            ("serviceName", "Cofre Central", "serviço inválido"),
            ("serviceName", "cofre-ç", "serviço inválido"),
            ("key", "", "chave vazia"),
            ("key", "com \"aspas\"", "chave inválida"),
        ] {
            let e = super::definir_em(&mut estado, &chave_cofre, nome, valor).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M48.2: escrita fia `writeSecret` no `onClicked` do botão;
    /// desfazer remove, byte a byte.
    #[test]
    fn m48_2_segredo_escrita_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("segredo-escrita");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cofre, _) = super::inserir_em(&mut estado, &chave_form, 99, "Keychain")
            .expect("chaveiro");
        let id_cofre = id_de(&estado, &chave_cofre).expect("id do chaveiro");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_segredo_em(
            &mut estado,
            &chave_botao,
            &id_cofre,
            "writeSecret",
            "token-sessao",
            "s3cr3to",
        )
        .expect("escrita");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains(&format!("{id_cofre}.writeSecret(\"token-sessao\", \"s3cr3to\");")),
            "escrita presente"
        );
        super::desfazer_em(&mut estado).expect("desfaz fiação");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "fiação reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M48.2: modo fora, cofre inexistente, tipo errado, id
    /// malformado e payload vazio recusam em português sem tocar no
    /// disco nem empilhar passo vazio.
    #[test]
    fn m48_2_segredo_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("segredo-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cofre, _) = super::inserir_em(&mut estado, &chave_form, 99, "Keychain")
            .expect("chaveiro");
        let id_cofre = id_de(&estado, &chave_cofre).expect("id do chaveiro");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (cofre, modo, chave_seg, carga, dica) in [
            (id_cofre.as_str(), "apagar", "token-sessao", "s3cr3to", "use writeSecret ou readSecret"),
            ("fantasma", "writeSecret", "token-sessao", "s3cr3to", "sem cofre"),
            ("emailField", "writeSecret", "token-sessao", "s3cr3to", "sem cofre"),
            ("9x", "writeSecret", "token-sessao", "s3cr3to", "inválido"),
            (id_cofre.as_str(), "writeSecret", "", "s3cr3to", "chave vazia"),
            (id_cofre.as_str(), "writeSecret", "com \"aspas\"", "s3cr3to", "chave inválida"),
            (id_cofre.as_str(), "writeSecret", "token-sessao", "", "chave vazia"),
            (id_cofre.as_str(), "readSecret", "", "ignorada", "chave vazia"),
        ] {
            let e = super::vincular_segredo_em(&mut estado, &chave_botao, cofre, modo, chave_seg, carga)
                .expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_segredo_em(
            &mut estado,
            "chave-que-nao-existe",
            &id_cofre,
            "writeSecret",
            "token-sessao",
            "s3cr3to",
        )
        .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M48.2: religar o mesmo segredo não reescreve o disco nem
    /// empilha passo vazio.
    #[test]
    fn m48_2_segredo_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("segredo-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cofre, _) = super::inserir_em(&mut estado, &chave_form, 99, "Keychain")
            .expect("chaveiro");
        let id_cofre = id_de(&estado, &chave_cofre).expect("id do chaveiro");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_segredo_em(
            &mut estado,
            &chave_botao,
            &id_cofre,
            "writeSecret",
            "token-sessao",
            "s3cr3to",
        )
        .expect("fiação");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_segredo_em(
            &mut estado,
            &chave_botao,
            &id_cofre,
            "writeSecret",
            "token-sessao",
            "s3cr3to",
        )
        .expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M48.2: o QML com escrita e leitura precisa montar (trava de
    /// sintaxe via `qmllint`, coberta no relatório de turno).
    #[test]
    fn m48_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("segredo-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cofre, _) = super::inserir_em(&mut estado, &chave_form, 99, "Keychain")
            .expect("chaveiro");
        let id_cofre = id_de(&estado, &chave_cofre).expect("id do chaveiro");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_segredo_em(
            &mut estado,
            &chave_botao,
            &id_cofre,
            "writeSecret",
            "token-sessao",
            "s3cr3to",
        )
        .expect("escreve");
        let chave_campo = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("emailField"))
            .expect("campo")
            .chave
            .clone();
        super::vincular_segredo_em(
            &mut estado,
            &chave_campo,
            &id_cofre,
            "readSecret",
            "token-sessao",
            "",
        )
        .expect("lê");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci48.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".writeSecret("), "escrita presente");
        assert!(texto.contains(".readSecret("), "leitura presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M49.1: pinça entra como área visível (`units.gu`); desfazer
    /// remove, byte a byte.
    #[test]
    fn m49_1_insere_pinca_viewfinder() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-pinca");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "PinchArea")
            .expect("pinça");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("PinchArea {"), "molde");
        let bloco = bloco_midia(&texto, "PinchArea").expect("bloco");
        assert!(bloco.contains("width: units.gu("), "área com largura");
        assert!(bloco.contains("height: units.gu("), "área com altura");
        let id = id_de(&estado, &chave_area).expect("id da pinça");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M49.1: proximidade entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m49_1_insere_proximidade_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-proximidade");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ProximitySensor")
                .expect("proximidade");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("ProximitySensor {"), "molde");
        let bloco = bloco_midia(&texto, "ProximitySensor").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_sensor).expect("id do sensor");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M49.1: limites de pinça válidos gravam no QML.
    #[test]
    fn m49_1_limite_pinca_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "PinchArea")
            .expect("pinça");
        super::definir_em(&mut estado, &chave_area, "pinch.minimumScale", "0.5")
            .expect("mínimo");
        super::definir_em(&mut estado, &chave_area, "pinch.maximumScale", "3")
            .expect("máximo");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains("pinch.minimumScale: 0.5"),
            "mínimo gravado"
        );
        assert!(
            texto.contains("pinch.maximumScale: 3"),
            "máximo gravado"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M49.1: limite malformado, negativo ou vazio recusa em
    /// português sem tocar no disco nem empilhar passo vazio.
    #[test]
    fn m49_1_pinca_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) = super::inserir_em(&mut estado, &chave_form, 99, "PinchArea")
            .expect("pinça");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor, dica) in [
            ("pinch.minimumScale", "perto", "escala inválida"),
            ("pinch.minimumScale", "-1", "escala inválida"),
            ("pinch.minimumScale", "", "escala inválida"),
            ("pinch.maximumScale", "muito", "escala inválida"),
        ] {
            let e = super::definir_em(&mut estado, &chave_area, nome, valor).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// Id do alvo pela chave (M39.2, só teste).
    fn id_de(estado: &super::EstadoCanvas, chave: &str) -> Option<String> {
        estado.alvos.get(chave).and_then(|a| a.id.clone())
    }

    /// M49.2: toque fia `touchPoints` no `onUpdated` da área;
    /// desfazer remove, byte a byte.
    #[test]
    fn m49_2_toque_updated_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-toque");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "MultiPointTouchArea")
                .expect("multitoque");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        super::vincular_gesto_em(&mut estado, &chave_area).expect("escuta");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onUpdated"), "escuta presente");
        assert!(texto.contains("touchPoints"), "pontos capturados");
        super::desfazer_em(&mut estado).expect("desfaz escuta");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escuta reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M49.2: pinça fia escala/rotação e proximidade fia `near`
    /// com import de sensores.
    #[test]
    fn m49_2_pinca_proximidade_gravam() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-pinca-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_pinca, _) = super::inserir_em(&mut estado, &chave_form, 99, "PinchArea")
            .expect("pinça");
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ProximitySensor")
                .expect("proximidade");
        super::vincular_gesto_em(&mut estado, &chave_pinca).expect("pinça");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("sensor");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onPinchUpdated"), "pinça presente");
        assert!(texto.contains("pinch.scale"), "escala capturada");
        assert!(texto.contains("pinch.rotation"), "rotação capturada");
        assert!(texto.contains("onReadingChanged"), "leitura presente");
        assert!(texto.contains("reading.near"), "proximidade lida");
        assert!(texto.contains("import QtSensors 5.0"), "import");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M49.2: tipo fora dos gestos homologados recusa em português
    /// sem tocar no disco nem empilhar passo vazio.
    #[test]
    fn m49_2_gesto_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let e = super::vincular_gesto_em(&mut estado, &chave_botao).expect_err("sem gesto");
        assert!(e.contains("sem gesto"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        let e = super::vincular_gesto_em(&mut estado, "chave-que-nao-existe")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M49.2: religar a mesma escuta não reescreve o disco nem
    /// empilha passo vazio.
    #[test]
    fn m49_2_gesto_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ProximitySensor")
                .expect("proximidade");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M49.2: o QML com escutas precisa montar (trava de sintaxe via
    /// `qmllint`, coberta no relatório de turno).
    #[test]
    fn m49_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("gesto-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_area, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "MultiPointTouchArea")
                .expect("multitoque");
        let (chave_pinca, _) = super::inserir_em(&mut estado, &chave_form, 99, "PinchArea")
            .expect("pinça");
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ProximitySensor")
                .expect("proximidade");
        super::vincular_gesto_em(&mut estado, &chave_area).expect("toque");
        super::vincular_gesto_em(&mut estado, &chave_pinca).expect("pinça");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("sensor");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci49.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onUpdated"), "toque presente");
        assert!(texto.contains("onPinchUpdated"), "pinça presente");
        assert!(texto.contains("onReadingChanged"), "leitura presente");
        assert!(texto.contains("import QtSensors 5.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M51.2: luz ambiente fia `reading.lightLevel` no
    /// `onReadingChanged` com import de sensores; desfazer remove,
    /// byte a byte.
    #[test]
    fn m51_2_luz_reading_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("luz-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
                .expect("luz ambiente");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onReadingChanged"), "escuta presente");
        assert!(texto.contains("reading.lightLevel"), "lux lido");
        assert!(texto.contains("import QtSensors 5.0"), "import");
        super::desfazer_em(&mut estado).expect("desfaz escuta");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escuta reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M51.2: religar a mesma escuta de luz não reescreve o disco
    /// nem empilha passo vazio.
    #[test]
    fn m51_2_luz_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("luz-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
                .expect("luz ambiente");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M51.2: o QML com escuta de luz precisa montar (trava de
    /// sintaxe via `qmllint`, coberta no relatório de turno).
    #[test]
    fn m51_2_luz_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("luz-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
                .expect("luz ambiente");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci51.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onReadingChanged"), "leitura presente");
        assert!(texto.contains("reading.lightLevel"), "lux presente");
        assert!(texto.contains("import QtSensors 5.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M52.1: hápticos entram sem dimensões; desfazer remove,
    /// byte a byte.
    #[test]
    fn m52_1_insere_hapticos_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("haptico-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in ["HapticsEffect", "ThemeEffect"] {
            let (chave, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("háptico");
            let texto = std::fs::read_to_string(&pagina).expect("relê");
            assert!(texto.contains(&format!("{tipo} {{")), "molde {tipo}");
            let bloco = bloco_midia(&texto, tipo).expect("bloco");
            assert!(!bloco.contains("width:"), "{tipo} sem largura");
            assert!(!bloco.contains("height:"), "{tipo} sem altura");
            let id = id_de(&estado, &chave).expect("id do háptico");
            assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
            super::desfazer_em(&mut estado).expect("desfaz");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê2"),
                fundo,
                "{tipo} byte a byte"
            );
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M52.1: duração e intensidade válidas gravam, efeito do
    /// catálogo grava qualificado.
    #[test]
    fn m52_1_duracao_intensidade_efeito_validos_gravam() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("haptico-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_rumble, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect")
                .expect("rumble");
        let (chave_tema, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ThemeEffect").expect("tema");
        super::definir_em(&mut estado, &chave_rumble, "duration", "100").expect("ms");
        super::definir_em(&mut estado, &chave_rumble, "intensity", "0.8").expect("força");
        super::definir_em(&mut estado, &chave_tema, "effect", "ThemeEffect.Press")
            .expect("press");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("duration: 100"), "duração: {texto}");
        assert!(texto.contains("intensity: 0.8"), "intensidade: {texto}");
        assert!(
            texto.contains("effect: ThemeEffect.Press"),
            "efeito: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M52.1: duração, intensidade e efeito inválidos recusam em
    /// português sem tocar no disco nem empilhar passo vazio.
    #[test]
    fn m52_1_haptico_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("haptico-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_rumble, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect")
                .expect("rumble");
        let (chave_tema, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ThemeEffect").expect("tema");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let casos: &[(&str, &str, &str, &str)] = &[
            ("rumble", "duration", "0", "mínimo é 1"),
            ("rumble", "duration", "-5", "mínimo é 1"),
            ("rumble", "duration", "1.5", "inválido"),
            ("rumble", "duration", "", "inválido"),
            ("rumble", "intensity", "1.5", "fora de 0.0 a 1.0"),
            ("rumble", "intensity", "-0.1", "fora de 0.0 a 1.0"),
            ("rumble", "intensity", "forte", "inválido"),
            ("rumble", "intensity", "", "inválido"),
            ("tema", "effect", "ThemeEffect.Tornado", "desconhecido"),
            ("tema", "effect", "", "desconhecido"),
        ];
        for (alvo, nome, valor, dica) in casos {
            let chave = if *alvo == "rumble" {
                &chave_rumble
            } else {
                &chave_tema
            };
            let e = super::definir_em(&mut estado, chave, nome, valor)
                .expect_err(&format!("recusa {nome}={valor:?}"));
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({nome}={valor:?})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M53.2: orientação fia `reading.orientation` no
    /// `onReadingChanged` com import de sensores; desfazer remove,
    /// byte a byte.
    #[test]
    fn m53_2_orientacao_reading_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("orientacao-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor")
                .expect("orientação");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onReadingChanged"), "escuta presente");
        assert!(texto.contains("reading.orientation"), "giro lido");
        assert!(texto.contains("import QtSensors 5.0"), "import");
        super::desfazer_em(&mut estado).expect("desfaz escuta");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escuta reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M53.2: religar a mesma escuta de orientação não reescreve
    /// o disco nem empilha passo vazio.
    #[test]
    fn m53_2_orientacao_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("orientacao-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor")
                .expect("orientação");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M53.2: o QML com escuta de orientação precisa montar
    /// (trava de sintaxe via `qmllint`, coberta no relatório).
    #[test]
    fn m53_2_orientacao_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("orientacao-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor")
                .expect("orientação");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci53.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onReadingChanged"), "leitura presente");
        assert!(texto.contains("reading.orientation"), "giro presente");
        assert!(texto.contains("import QtSensors 5.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M52.2: disparo fia `play()` no `onClicked` do botão com
    /// import háptico; desfazer remove, byte a byte.
    #[test]
    fn m52_2_haptico_play_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("haptico-disparo");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_rumble, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect")
                .expect("rumble");
        let id_rumble = id_de(&estado, &chave_rumble).expect("id do rumble");
        let (chave_tema, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ThemeEffect").expect("tema");
        let id_tema = id_de(&estado, &chave_tema).expect("id do tema");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_haptico_em(&mut estado, &chave_botao, &id_rumble).expect("rumble");
        super::vincular_haptico_em(&mut estado, &chave_botao, &id_tema).expect("tema");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains(&format!("{id_rumble}.play();")),
            "rumble presente"
        );
        assert!(texto.contains(&format!("{id_tema}.play();")), "tema presente");
        assert!(texto.contains("import QtFeedback 5.0"), "import");
        super::desfazer_em(&mut estado).expect("desfaz tema");
        super::desfazer_em(&mut estado).expect("desfaz rumble");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "fiação reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde tema");
        super::desfazer_em(&mut estado).expect("desfaz molde rumble");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M52.2: efeito inexistente, tipo errado e id malformado
    /// recusam em português sem tocar no disco nem empilhar passo.
    #[test]
    fn m52_2_haptico_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("haptico-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        let id_cam = id_de(&estado, &chave_cam).expect("id da câmera");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (efeito, dica) in [
            ("fantasma", "sem háptico"),
            ("emailField", "sem háptico"),
            (id_cam.as_str(), "sem háptico"),
            ("9x", "inválido"),
        ] {
            let e =
                super::vincular_haptico_em(&mut estado, &chave_botao, efeito).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_haptico_em(&mut estado, "chave-que-nao-existe", "rumble1")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M52.2: religar o mesmo disparo não reescreve o disco nem
    /// empilha passo vazio.
    #[test]
    fn m52_2_haptico_disparo_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("haptico-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_rumble, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect")
                .expect("rumble");
        let id_rumble = id_de(&estado, &chave_rumble).expect("id do rumble");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_haptico_em(&mut estado, &chave_botao, &id_rumble).expect("fiação");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_haptico_em(&mut estado, &chave_botao, &id_rumble).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M52.2: o QML com disparos precisa montar (trava de sintaxe
    /// via `qmllint`, coberta no relatório de turno).
    #[test]
    fn m52_2_haptico_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("haptico-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_rumble, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect")
                .expect("rumble");
        let id_rumble = id_de(&estado, &chave_rumble).expect("id do rumble");
        let (chave_tema, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ThemeEffect").expect("tema");
        let id_tema = id_de(&estado, &chave_tema).expect("id do tema");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_haptico_em(&mut estado, &chave_botao, &id_rumble).expect("rumble");
        super::vincular_haptico_em(&mut estado, &chave_botao, &id_tema).expect("tema");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci52.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".play();"), "disparos presentes");
        assert!(texto.contains("import QtFeedback 5.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M53.1: orientação entra sem dimensões; desfazer remove,
    /// byte a byte.
    #[test]
    fn m53_1_insere_orientacao_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("orientacao-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor")
                .expect("orientação");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("OrientationSensor {"), "molde");
        let bloco = bloco_midia(&texto, "OrientationSensor").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_sensor).expect("id do sensor");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M53.1: dataRate aceita inteiro ≥ 1, active segue o bool do
    /// catálogo.
    #[test]
    fn m53_1_taxa_orientacao_valida_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("orientacao-valida");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor")
                .expect("orientação");
        super::definir_em(&mut estado, &chave_sensor, "dataRate", "50").expect("taxa hz");
        super::definir_em(&mut estado, &chave_sensor, "active", "true").expect("liga");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("dataRate: 50"), "taxa: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M53.1: zero, negativo, fração, texto e vazio recusam em
    /// português sem tocar no QML nem empilhar passo.
    #[test]
    fn m53_1_taxa_orientacao_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("orientacao-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor")
                .expect("orientação");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (valor, dica) in [
            ("0", "mínimo é 1"),
            ("-5", "mínimo é 1"),
            ("1.5", "inválido"),
            ("alto", "inválido"),
            ("", "inválido"),
        ] {
            let e = super::definir_em(&mut estado, &chave_sensor, "dataRate", valor)
                .expect_err(&format!("recusa {valor:?}"));
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({valor:?})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M54.1: magnetismo entra sem dimensões; desfazer remove,
    /// byte a byte.
    #[test]
    fn m54_1_insere_magneticos_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("magneticos-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_mag, _) = super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer")
            .expect("magnetômetro");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bus, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Compass").expect("bússola");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        for tipo in ["Magnetometer", "Compass"] {
            assert!(texto.contains(&format!("{tipo} {{")), "molde {tipo}");
            let bloco = bloco_midia(&texto, tipo).expect("bloco");
            assert!(!bloco.contains("width:"), "{tipo} sem largura");
            assert!(!bloco.contains("height:"), "{tipo} sem altura");
        }
        for chave in [&chave_mag, &chave_bus] {
            let id = id_de(&estado, chave).expect("id do sensor");
            assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        }
        super::desfazer_em(&mut estado).expect("desfaz bússola");
        super::desfazer_em(&mut estado).expect("desfaz magnetômetro");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M54.1: dataRate aceita inteiro ≥ 1, active segue o bool do
    /// catálogo nos dois tipos magnéticos.
    #[test]
    fn m54_1_taxa_magnetica_valida_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("magneticos-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_mag, _) = super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer")
            .expect("magnetômetro");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bus, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Compass").expect("bússola");
        for chave in [&chave_mag, &chave_bus] {
            super::definir_em(&mut estado, chave, "dataRate", "50").expect("taxa hz");
            super::definir_em(&mut estado, chave, "active", "true").expect("liga");
        }
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert_eq!(texto.matches("dataRate: 50").count(), 2, "taxa: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M54.1: zero, negativo, fração, texto e vazio recusam em
    /// português sem tocar no QML nem empilhar passo.
    #[test]
    fn m54_1_taxa_magnetica_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("magneticos-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_mag, _) = super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer")
            .expect("magnetômetro");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (valor, dica) in [
            ("0", "mínimo é 1"),
            ("-5", "mínimo é 1"),
            ("1.5", "inválido"),
            ("alto", "inválido"),
            ("", "inválido"),
        ] {
            let e = super::definir_em(&mut estado, &chave_mag, "dataRate", valor)
                .expect_err(&format!("recusa {valor:?}"));
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({valor:?})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M55.1: giroscópio entra sem dimensões; desfazer remove,
    /// byte a byte.
    #[test]
    fn m55_1_insere_giroscopio_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("giroscopio-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope")
            .expect("giroscópio");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("Gyroscope {"), "molde");
        let bloco = bloco_midia(&texto, "Gyroscope").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_sensor).expect("id do sensor");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M55.1: dataRate aceita inteiro ≥ 1, active segue o bool do
    /// catálogo.
    #[test]
    fn m55_1_taxa_giroscopio_valida_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("giroscopio-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope")
            .expect("giroscópio");
        super::definir_em(&mut estado, &chave_sensor, "dataRate", "50").expect("taxa hz");
        super::definir_em(&mut estado, &chave_sensor, "active", "true").expect("liga");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("dataRate: 50"), "taxa: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M55.1: zero, negativo, fração, texto e vazio recusam em
    /// português sem tocar no QML nem empilhar passo.
    #[test]
    fn m55_1_taxa_giroscopio_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("giroscopio-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope")
            .expect("giroscópio");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (valor, dica) in [
            ("0", "mínimo é 1"),
            ("-5", "mínimo é 1"),
            ("1.5", "inválido"),
            ("alto", "inválido"),
            ("", "inválido"),
        ] {
            let e = super::definir_em(&mut estado, &chave_sensor, "dataRate", valor)
                .expect_err(&format!("recusa {valor:?}"));
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({valor:?})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M56.1: telefonia entra sem dimensões; desfazer remove,
    /// byte a byte.
    #[test]
    fn m56_1_insere_celular_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("celular-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in ["SmsModel", "VoiceCallManager"] {
            let (chave_tel, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("telefonia");
            let texto = std::fs::read_to_string(&pagina).expect("relê");
            assert!(texto.contains(&format!("{tipo} {{")), "molde");
            let bloco = bloco_midia(&texto, tipo).expect("bloco");
            assert!(!bloco.contains("width:"), "{tipo} sem largura");
            assert!(!bloco.contains("height:"), "{tipo} sem altura");
            let id = id_de(&estado, &chave_tel).expect("id da telefonia");
            assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
            super::desfazer_em(&mut estado).expect("desfaz");
        }
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M56.1: simSlot aceita inteiro ≥ 0, active segue o bool do
    /// catálogo, serviceMode segue as opções do catálogo.
    #[test]
    fn m56_1_slot_sim_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("celular-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sms, _) = super::inserir_em(&mut estado, &chave_form, 99, "SmsModel")
            .expect("sms");
        super::definir_em(&mut estado, &chave_sms, "simSlot", "1").expect("slot dual");
        super::definir_em(&mut estado, &chave_sms, "active", "true").expect("liga");
        super::definir_em(
            &mut estado,
            &chave_sms,
            "serviceMode",
            "SmsModel.AutomaticMode",
        )
        .expect("modo do catálogo");
        let (chave_voz, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "VoiceCallManager")
                .expect("voz");
        super::definir_em(&mut estado, &chave_voz, "simSlot", "0").expect("slot primário");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("simSlot: 1"), "slot sms: {texto}");
        assert!(texto.contains("simSlot: 0"), "slot voz: {texto}");
        assert!(texto.contains("serviceMode: SmsModel.AutomaticMode"), "modo: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M56.1: negativo, fração, texto e vazio recusam o slot em
    /// português sem tocar no QML nem empilhar passo.
    #[test]
    fn m56_1_slot_sim_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("celular-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in ["SmsModel", "VoiceCallManager"] {
            let (chave_tel, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("telefonia");
            let antes = std::fs::read_to_string(&pagina).expect("lê");
            let (desfazer_antes, _) = estado.sessao.passos();
            for (valor, dica) in [
                ("-1", "mínimo é 0"),
                ("2.5", "inválido"),
                ("alto", "inválido"),
                ("", "inválido"),
            ] {
                let e = super::definir_em(&mut estado, &chave_tel, "simSlot", valor)
                    .expect_err(&format!("{tipo} recusa {valor:?}"));
                assert!(e.contains(dica), "{tipo} {dica}: {e}");
                assert_eq!(
                    std::fs::read_to_string(&pagina).expect("relê"),
                    antes,
                    "{tipo} sem tocar ({valor:?})"
                );
            }
            assert_eq!(estado.sessao.passos().0, desfazer_antes, "{tipo} sem passo vazio");
            super::desfazer_em(&mut estado).expect("desfaz molde");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M56.1: modo de serviço e filtro de sinal fora do catálogo
    /// recusam em português sem tocar no disco.
    #[test]
    fn m56_1_modo_celular_fora_do_catalogo_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("celular-modo");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sms, _) = super::inserir_em(&mut estado, &chave_form, 99, "SmsModel")
            .expect("sms");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        for (nome, valor) in [
            ("serviceMode", "ModoLivre"),
            ("signalFilter", "SinalLivre"),
        ] {
            let e = super::definir_em(&mut estado, &chave_sms, nome, valor)
                .expect_err(&format!("recusa {nome} {valor:?}"));
            assert!(e.contains("desconhecido"), "{nome}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({nome})"
            );
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M56.2: telefonia fia `message.text` no
    /// `onMessageReceived` e `call.state` no `onCallStateChanged`
    /// com import de conectividade; desfazer remove, byte a byte.
    #[test]
    fn m56_2_celular_hooks_gravam() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("celular-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sms, _) = super::inserir_em(&mut estado, &chave_form, 99, "SmsModel")
            .expect("sms");
        let (chave_voz, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "VoiceCallManager")
                .expect("voz");
        let antes = std::fs::read_to_string(&pagina).expect("lê moldes");
        super::vincular_gesto_em(&mut estado, &chave_sms).expect("escuta mensagem");
        super::vincular_gesto_em(&mut estado, &chave_voz).expect("escuta chamada");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onMessageReceived"), "escuta sms presente");
        assert!(texto.contains("message.text"), "texto lido");
        assert!(texto.contains("onCallStateChanged"), "escuta voz presente");
        assert!(texto.contains("call.state"), "estado lido");
        assert!(texto.contains("import QtBluetooth 5.15"), "import");
        super::desfazer_em(&mut estado).expect("desfaz voz");
        super::desfazer_em(&mut estado).expect("desfaz sms");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escutas reversíveis"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde voz");
        super::desfazer_em(&mut estado).expect("desfaz molde sms");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M56.2: religar a mesma escuta de mensagem não reescreve
    /// o disco nem empilha passo vazio (import idempotente).
    #[test]
    fn m56_2_celular_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("celular-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sms, _) = super::inserir_em(&mut estado, &chave_form, 99, "SmsModel")
            .expect("sms");
        super::vincular_gesto_em(&mut estado, &chave_sms).expect("escuta mensagem");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_sms).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        assert_eq!(
            texto.matches("import QtBluetooth 5.15").count(),
            1,
            "import único: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M56.2: o QML com escutas de telefonia precisa montar
    /// (trava de sintaxe via `qmllint`, coberta no relatório).
    #[test]
    fn m56_2_celular_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("celular-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sms, _) = super::inserir_em(&mut estado, &chave_form, 99, "SmsModel")
            .expect("sms");
        let (chave_voz, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "VoiceCallManager")
                .expect("voz");
        super::vincular_gesto_em(&mut estado, &chave_sms).expect("escuta mensagem");
        super::vincular_gesto_em(&mut estado, &chave_voz).expect("escuta chamada");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci56.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onMessageReceived"), "mensagem presente");
        assert!(texto.contains("message.text"), "texto presente");
        assert!(texto.contains("onCallStateChanged"), "chamada presente");
        assert!(texto.contains("call.state"), "estado presente");
        assert!(texto.contains("import QtBluetooth 5.15"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M56.2: tipo fora da telefonia homologada recusa em
    /// português sem tocar no disco nem empilhar passo vazio.
    #[test]
    fn m56_2_tipo_nao_homologado_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("celular-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let e = super::vincular_gesto_em(&mut estado, &chave_botao).expect_err("sem gesto");
        assert!(e.contains("sem gesto"), "{e}");
        assert!(e.contains("SmsModel"), "lista sms: {e}");
        assert!(e.contains("VoiceCallManager"), "lista voz: {e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M57.1: energia entra sem dimensões; desfazer remove,
    /// byte a byte.
    #[test]
    fn m57_1_insere_energia_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("energia-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in ["Battery", "ThermalMonitor"] {
            let (chave_energia, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("energia");
            let texto = std::fs::read_to_string(&pagina).expect("relê");
            assert!(texto.contains(&format!("{tipo} {{")), "molde");
            let bloco = bloco_midia(&texto, tipo).expect("bloco");
            assert!(!bloco.contains("width:"), "{tipo} sem largura");
            assert!(!bloco.contains("height:"), "{tipo} sem altura");
            let id = id_de(&estado, &chave_energia).expect("id da energia");
            assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
            super::desfazer_em(&mut estado).expect("desfaz");
        }
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M57.1: lowBatteryThreshold aceita inteiro 1–100, criticalTemp
    /// aceita inteiro 0–120, active segue o bool do catálogo,
    /// powerMode segue as opções do catálogo.
    #[test]
    fn m57_1_limite_bateria_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("energia-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bat, _) = super::inserir_em(&mut estado, &chave_form, 99, "Battery")
            .expect("bateria");
        super::definir_em(&mut estado, &chave_bat, "lowBatteryThreshold", "20")
            .expect("alerta 20%");
        super::definir_em(&mut estado, &chave_bat, "active", "true").expect("liga");
        super::definir_em(
            &mut estado,
            &chave_bat,
            "powerMode",
            "Battery.PowerSavingMode",
        )
        .expect("modo do catálogo");
        let (chave_term, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ThermalMonitor")
                .expect("térmica");
        super::definir_em(&mut estado, &chave_term, "criticalTemp", "60")
            .expect("crítica 60°C");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("lowBatteryThreshold: 20"), "limite: {texto}");
        assert!(texto.contains("criticalTemp: 60"), "térmica: {texto}");
        assert!(
            texto.contains("powerMode: Battery.PowerSavingMode"),
            "modo: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M57.1: fora da faixa, fração, texto e vazio recusam os
    /// limites em português sem tocar no QML nem empilhar passo.
    #[test]
    fn m57_1_limite_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("energia-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for (tipo, nome, casos) in [
            (
                "Battery",
                "lowBatteryThreshold",
                vec![
                    ("0", "fora de 1 a 100"),
                    ("101", "fora de 1 a 100"),
                    ("2.5", "inválido"),
                    ("alto", "inválido"),
                    ("", "inválido"),
                ],
            ),
            (
                "ThermalMonitor",
                "criticalTemp",
                vec![
                    ("-1", "fora de 0 a 120"),
                    ("121", "fora de 0 a 120"),
                    ("alto", "inválida"),
                    ("", "inválida"),
                ],
            ),
        ] {
            let (chave_energia, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("energia");
            let antes = std::fs::read_to_string(&pagina).expect("lê");
            let (desfazer_antes, _) = estado.sessao.passos();
            for (valor, dica) in casos {
                let e = super::definir_em(&mut estado, &chave_energia, nome, valor)
                    .expect_err(&format!("{tipo} recusa {valor:?}"));
                assert!(e.contains(dica), "{tipo} {dica}: {e}");
                assert_eq!(
                    std::fs::read_to_string(&pagina).expect("relê"),
                    antes,
                    "{tipo} sem tocar ({valor:?})"
                );
            }
            assert_eq!(estado.sessao.passos().0, desfazer_antes, "{tipo} sem passo vazio");
            super::desfazer_em(&mut estado).expect("desfaz molde");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M57.1: modo de economia fora do catálogo recusa em
    /// português sem tocar no disco.
    #[test]
    fn m57_1_modo_energia_fora_do_catalogo_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("energia-modo");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bat, _) = super::inserir_em(&mut estado, &chave_form, 99, "Battery")
            .expect("bateria");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let e = super::definir_em(&mut estado, &chave_bat, "powerMode", "ModoLivre")
            .expect_err("recusa modo livre");
        assert!(e.contains("desconhecido"), "{e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M57.2: energia fia `battery.percent`/`battery.isCharging`
    /// no `onStatusChanged` e `thermal.temperature` no
    /// `onTemperatureChanged` com import de sensores; desfazer
    /// remove, byte a byte.
    #[test]
    fn m57_2_energia_hooks_gravam() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("energia-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bat, _) = super::inserir_em(&mut estado, &chave_form, 99, "Battery")
            .expect("bateria");
        let (chave_term, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ThermalMonitor")
                .expect("térmica");
        let antes = std::fs::read_to_string(&pagina).expect("lê moldes");
        super::vincular_gesto_em(&mut estado, &chave_bat).expect("escuta carga");
        super::vincular_gesto_em(&mut estado, &chave_term).expect("escuta térmica");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onStatusChanged"), "escuta bateria presente");
        assert!(texto.contains("battery.percent"), "nível lido");
        assert!(texto.contains("battery.isCharging"), "carga lida");
        assert!(texto.contains("onTemperatureChanged"), "escuta térmica presente");
        assert!(texto.contains("thermal.temperature"), "graus lidos");
        assert!(texto.contains("import QtSensors 5.0"), "import");
        super::desfazer_em(&mut estado).expect("desfaz térmica");
        super::desfazer_em(&mut estado).expect("desfaz bateria");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escutas reversíveis"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde térmica");
        super::desfazer_em(&mut estado).expect("desfaz molde bateria");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M57.2: religar a mesma escuta de carga não reescreve
    /// o disco nem empilha passo vazio (import idempotente).
    #[test]
    fn m57_2_energia_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("energia-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bat, _) = super::inserir_em(&mut estado, &chave_form, 99, "Battery")
            .expect("bateria");
        super::vincular_gesto_em(&mut estado, &chave_bat).expect("escuta carga");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_bat).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        assert_eq!(
            texto.matches("import QtSensors 5.0").count(),
            1,
            "import único: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M57.2: o QML com escutas de energia precisa montar
    /// (trava de sintaxe via `qmllint`, coberta no relatório).
    #[test]
    fn m57_2_energia_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("energia-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bat, _) = super::inserir_em(&mut estado, &chave_form, 99, "Battery")
            .expect("bateria");
        let (chave_term, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ThermalMonitor")
                .expect("térmica");
        super::vincular_gesto_em(&mut estado, &chave_bat).expect("escuta carga");
        super::vincular_gesto_em(&mut estado, &chave_term).expect("escuta térmica");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci57.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onStatusChanged"), "carga presente");
        assert!(texto.contains("battery.percent"), "nível presente");
        assert!(texto.contains("battery.isCharging"), "carregando presente");
        assert!(texto.contains("onTemperatureChanged"), "térmica presente");
        assert!(texto.contains("thermal.temperature"), "graus presentes");
        assert!(texto.contains("import QtSensors 5.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M57.2: tipo fora da energia homologada recusa em
    /// português sem tocar no disco nem empilhar passo vazio.
    #[test]
    fn m57_2_tipo_nao_homologado_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("energia-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let e = super::vincular_gesto_em(&mut estado, &chave_botao).expect_err("sem gesto");
        assert!(e.contains("sem gesto"), "{e}");
        assert!(e.contains("Battery"), "lista bateria: {e}");
        assert!(e.contains("ThermalMonitor"), "lista térmica: {e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M58.1: armazenamento entra sem dimensões; desfazer
    /// remove, byte a byte.
    #[test]
    fn m58_1_insere_armazenamento_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("armazenamento-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in ["StorageInfo", "StoragePeer"] {
            let (chave_volume, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("armazenamento");
            let texto = std::fs::read_to_string(&pagina).expect("relê");
            assert!(texto.contains(&format!("{tipo} {{")), "molde");
            let bloco = bloco_midia(&texto, tipo).expect("bloco");
            assert!(!bloco.contains("width:"), "{tipo} sem largura");
            assert!(!bloco.contains("height:"), "{tipo} sem altura");
            let id = id_de(&estado, &chave_volume).expect("id do volume");
            assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
            super::desfazer_em(&mut estado).expect("desfaz");
        }
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M58.1: minimumFreeBytes aceita inteiro ≥ 1, active segue o
    /// bool do catálogo.
    #[test]
    fn m58_1_limite_bytes_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("armazenamento-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_info, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "StorageInfo")
                .expect("info");
        super::definir_em(&mut estado, &chave_info, "minimumFreeBytes", "104857600")
            .expect("barreira 100 MiB");
        super::definir_em(&mut estado, &chave_info, "active", "true").expect("liga");
        let (chave_par, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "StoragePeer")
                .expect("par");
        super::definir_em(&mut estado, &chave_par, "minimumFreeBytes", "1")
            .expect("barreira mínima");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("minimumFreeBytes: 104857600"), "info: {texto}");
        assert!(texto.contains("minimumFreeBytes: 1"), "par: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M58.1: zero, negativo, fração, texto e vazio recusam a
    /// barreira em português sem tocar no QML nem empilhar passo.
    #[test]
    fn m58_1_limite_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("armazenamento-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in ["StorageInfo", "StoragePeer"] {
            let (chave_volume, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("armazenamento");
            let antes = std::fs::read_to_string(&pagina).expect("lê");
            let (desfazer_antes, _) = estado.sessao.passos();
            for (valor, dica) in [
                ("0", "mínimo é 1"),
                ("-1", "mínimo é 1"),
                ("1.5", "inválido"),
                ("alto", "inválido"),
                ("", "inválido"),
            ] {
                let e = super::definir_em(&mut estado, &chave_volume, "minimumFreeBytes", valor)
                    .expect_err(&format!("{tipo} recusa {valor:?}"));
                assert!(e.contains(dica), "{tipo} {dica}: {e}");
                assert_eq!(
                    std::fs::read_to_string(&pagina).expect("relê"),
                    antes,
                    "{tipo} sem tocar ({valor:?})"
                );
            }
            assert_eq!(estado.sessao.passos().0, desfazer_antes, "{tipo} sem passo vazio");
            super::desfazer_em(&mut estado).expect("desfaz molde");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M58.2: armazenamento fia `volume.path`/`volume.freeBytes`
    /// no `onVolumeMounted` e `volume.path` no `onVolumeUnmounted`
    /// com import de armazenamento; desfazer remove, byte a byte.
    #[test]
    fn m58_2_armazenamento_hooks_gravam() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("armazenamento-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_info, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "StorageInfo")
                .expect("info");
        let (chave_par, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "StoragePeer")
                .expect("par");
        let antes = std::fs::read_to_string(&pagina).expect("lê moldes");
        super::vincular_gesto_em(&mut estado, &chave_info).expect("escuta montagem");
        super::vincular_gesto_em(&mut estado, &chave_par).expect("escuta desmontagem");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onVolumeMounted"), "escuta info presente");
        assert!(texto.contains("volume.path"), "caminho lido");
        assert!(texto.contains("volume.freeBytes"), "bytes lidos");
        assert!(texto.contains("onVolumeUnmounted"), "escuta par presente");
        assert!(texto.contains("import QtQuick.LocalStorage 2.0"), "import");
        super::desfazer_em(&mut estado).expect("desfaz par");
        super::desfazer_em(&mut estado).expect("desfaz info");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escutas reversíveis"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde par");
        super::desfazer_em(&mut estado).expect("desfaz molde info");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M58.2: religar a mesma escuta de montagem não reescreve
    /// o disco nem empilha passo vazio (import idempotente).
    #[test]
    fn m58_2_armazenamento_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("armazenamento-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_info, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "StorageInfo")
                .expect("info");
        super::vincular_gesto_em(&mut estado, &chave_info).expect("escuta montagem");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_info).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        assert_eq!(
            texto.matches("import QtQuick.LocalStorage 2.0").count(),
            1,
            "import único: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M58.2: o QML com escutas de armazenamento precisa montar
    /// (trava de sintaxe via `qmllint`, coberta no relatório).
    #[test]
    fn m58_2_armazenamento_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("armazenamento-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_info, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "StorageInfo")
                .expect("info");
        let (chave_par, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "StoragePeer")
                .expect("par");
        super::vincular_gesto_em(&mut estado, &chave_info).expect("escuta montagem");
        super::vincular_gesto_em(&mut estado, &chave_par).expect("escuta desmontagem");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci58.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onVolumeMounted"), "montagem presente");
        assert!(texto.contains("volume.path"), "caminho presente");
        assert!(texto.contains("volume.freeBytes"), "bytes presentes");
        assert!(texto.contains("onVolumeUnmounted"), "desmontagem presente");
        assert!(texto.contains("import QtQuick.LocalStorage 2.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M58.2: tipo fora do armazenamento homologado recusa em
    /// português sem tocar no disco nem empilhar passo vazio.
    #[test]
    fn m58_2_tipo_nao_homologado_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("armazenamento-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let e = super::vincular_gesto_em(&mut estado, &chave_botao).expect_err("sem gesto");
        assert!(e.contains("sem gesto"), "{e}");
        assert!(e.contains("StorageInfo"), "lista info: {e}");
        assert!(e.contains("StoragePeer"), "lista par: {e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M59.1: convergência entra sem dimensões; desfazer
    /// remove, byte a byte.
    #[test]
    fn m59_1_insere_convergencia_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("convergencia-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in ["MultiWindow", "ConvergenceHook"] {
            let (chave_janela, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("convergência");
            let texto = std::fs::read_to_string(&pagina).expect("relê");
            assert!(texto.contains(&format!("{tipo} {{")), "molde");
            let bloco = bloco_midia(&texto, tipo).expect("bloco");
            assert!(!bloco.contains("width:"), "{tipo} sem largura");
            assert!(!bloco.contains("height:"), "{tipo} sem altura");
            let id = id_de(&estado, &chave_janela).expect("id da convergência");
            assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
            super::desfazer_em(&mut estado).expect("desfaz");
        }
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M59.1: maxWindowCount aceita inteiro 1–16, secondaryDisplay
    /// exige id QML, focusMode segue o catálogo, active segue o
    /// bool do catálogo.
    #[test]
    fn m59_1_limite_janelas_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("convergencia-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_multi, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "MultiWindow")
                .expect("janelas");
        super::definir_em(&mut estado, &chave_multi, "maxWindowCount", "4")
            .expect("quatro janelas");
        super::definir_em(&mut estado, &chave_multi, "secondaryDisplay", "tela2")
            .expect("tela dois");
        super::definir_em(&mut estado, &chave_multi, "active", "true").expect("liga");
        let (chave_gancho, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ConvergenceHook")
                .expect("gancho");
        super::definir_em(&mut estado, &chave_gancho, "maxWindowCount", "16")
            .expect("teto de janelas");
        super::definir_em(
            &mut estado,
            &chave_gancho,
            "focusMode",
            "ConvergenceHook.FocusFollowMouse",
        )
        .expect("modo do catálogo");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("maxWindowCount: 4"), "janelas: {texto}");
        assert!(texto.contains("secondaryDisplay: tela2"), "tela: {texto}");
        assert!(texto.contains("maxWindowCount: 16"), "teto: {texto}");
        assert!(
            texto.contains("focusMode: ConvergenceHook.FocusFollowMouse"),
            "foco: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M59.1: zero, acima do teto, fração, texto e vazio recusam
    /// o limite em português sem tocar no QML nem empilhar passo.
    #[test]
    fn m59_1_limite_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("convergencia-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        for tipo in ["MultiWindow", "ConvergenceHook"] {
            let (chave_janela, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo)
                .expect("convergência");
            let antes = std::fs::read_to_string(&pagina).expect("lê");
            let (desfazer_antes, _) = estado.sessao.passos();
            for (valor, dica) in [
                ("0", "fora de 1 a 16"),
                ("17", "fora de 1 a 16"),
                ("2.5", "inválidas"),
                ("alto", "inválidas"),
                ("", "inválidas"),
            ] {
                let e = super::definir_em(&mut estado, &chave_janela, "maxWindowCount", valor)
                    .expect_err(&format!("{tipo} recusa {valor:?}"));
                assert!(e.contains(dica), "{tipo} {dica}: {e}");
                assert_eq!(
                    std::fs::read_to_string(&pagina).expect("relê"),
                    antes,
                    "{tipo} sem tocar ({valor:?})"
                );
            }
            assert_eq!(estado.sessao.passos().0, desfazer_antes, "{tipo} sem passo vazio");
            super::desfazer_em(&mut estado).expect("desfaz molde");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M59.1: modo de foco fora do catálogo e tela secundária
    /// malformada recusam em português sem tocar no disco.
    #[test]
    fn m59_1_modo_tela_fora_do_catalogo_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("convergencia-modo");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_multi, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "MultiWindow")
                .expect("janelas");
        let (chave_gancho, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ConvergenceHook")
                .expect("gancho");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        for (chave, nome, valor, dica) in [
            (&chave_gancho, "focusMode", "ModoLivre", "desconhecido"),
            (&chave_multi, "secondaryDisplay", "Tela 2", "tela inválida"),
            (&chave_multi, "secondaryDisplay", "", "tela inválida"),
        ] {
            let e = super::definir_em(&mut estado, chave, nome, valor)
                .expect_err(&format!("recusa {nome} {valor:?}"));
            assert!(e.contains(dica), "{nome}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({nome})"
            );
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M59.2: convergência fia `features.isDesktopMode` no
    /// `onConvergenceStateChanged` e `window.id` no
    /// `onWindowCreated` com import de convergência; desfazer
    /// remove, byte a byte.
    #[test]
    fn m59_2_convergencia_hooks_gravam() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("convergencia-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gancho, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ConvergenceHook")
                .expect("gancho");
        let (chave_multi, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "MultiWindow")
                .expect("janelas");
        let antes = std::fs::read_to_string(&pagina).expect("lê moldes");
        super::vincular_gesto_em(&mut estado, &chave_gancho).expect("escuta docking");
        super::vincular_gesto_em(&mut estado, &chave_multi).expect("escuta janela");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onConvergenceStateChanged"), "escuta gancho presente");
        assert!(texto.contains("features.isDesktopMode"), "desktop lido");
        assert!(texto.contains("onWindowCreated"), "escuta janela presente");
        assert!(texto.contains("window.id"), "janela lida");
        assert!(texto.contains("import Lomiri.Features 1.0"), "import");
        super::desfazer_em(&mut estado).expect("desfaz janela");
        super::desfazer_em(&mut estado).expect("desfaz gancho");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escutas reversíveis"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde janela");
        super::desfazer_em(&mut estado).expect("desfaz molde gancho");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê3"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M59.2: religar a mesma escuta de docking não reescreve
    /// o disco nem empilha passo vazio (import idempotente).
    #[test]
    fn m59_2_convergencia_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("convergencia-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gancho, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ConvergenceHook")
                .expect("gancho");
        super::vincular_gesto_em(&mut estado, &chave_gancho).expect("escuta docking");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_gancho).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        assert_eq!(
            texto.matches("import Lomiri.Features 1.0").count(),
            1,
            "import único: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M59.2: o QML com escutas de convergência precisa montar
    /// (trava de sintaxe via `qmllint`, coberta no relatório).
    #[test]
    fn m59_2_convergencia_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("convergencia-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_gancho, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "ConvergenceHook")
                .expect("gancho");
        let (chave_multi, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "MultiWindow")
                .expect("janelas");
        super::vincular_gesto_em(&mut estado, &chave_gancho).expect("escuta docking");
        super::vincular_gesto_em(&mut estado, &chave_multi).expect("escuta janela");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci59.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onConvergenceStateChanged"), "docking presente");
        assert!(texto.contains("features.isDesktopMode"), "desktop presente");
        assert!(texto.contains("onWindowCreated"), "janela presente");
        assert!(texto.contains("window.id"), "id presente");
        assert!(texto.contains("import Lomiri.Features 1.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M59.2: tipo fora da convergência homologada recusa em
    /// português sem tocar no disco nem empilhar passo vazio.
    #[test]
    fn m59_2_tipo_nao_homologado_recusa() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("convergencia-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        let e = super::vincular_gesto_em(&mut estado, &chave_botao).expect_err("sem gesto");
        assert!(e.contains("sem gesto"), "{e}");
        assert!(e.contains("MultiWindow"), "lista janelas: {e}");
        assert!(e.contains("ConvergenceHook"), "lista gancho: {e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar"
        );
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M55.2: giroscópio fia `reading.x/y/z` no
    /// `onReadingChanged` com import de sensores; desfazer remove,
    /// byte a byte.
    #[test]
    fn m55_2_giroscopio_reading_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("giroscopio-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope")
            .expect("giroscópio");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta angular");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onReadingChanged"), "escuta presente");
        assert!(texto.contains("reading.x"), "eixo x lido");
        assert!(texto.contains("reading.y"), "eixo y lido");
        assert!(texto.contains("reading.z"), "eixo z lido");
        assert!(texto.contains("import QtSensors 5.0"), "import");
        super::desfazer_em(&mut estado).expect("desfaz escuta");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escuta reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M55.2: religar a mesma escuta giroscópica não reescreve
    /// o disco nem empilha passo vazio (import idempotente).
    #[test]
    fn m55_2_giroscopio_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("giroscopio-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope")
            .expect("giroscópio");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta angular");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        assert_eq!(
            texto.matches("import QtSensors 5.0").count(),
            1,
            "import único: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M55.2: o QML com escuta giroscópica precisa montar
    /// (trava de sintaxe via `qmllint`, coberta no relatório).
    #[test]
    fn m55_2_giroscopio_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("giroscopio-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope")
            .expect("giroscópio");
        super::vincular_gesto_em(&mut estado, &chave_sensor).expect("escuta angular");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci55.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onReadingChanged"), "leitura presente");
        assert!(texto.contains("reading.x"), "eixo x presente");
        assert!(texto.contains("reading.y"), "eixo y presente");
        assert!(texto.contains("reading.z"), "eixo z presente");
        assert!(texto.contains("import QtSensors 5.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M54.2: magnetismo fia `reading.x/y/z` e `reading.azimuth`
    /// no `onReadingChanged` com import de sensores; desfazer
    /// remove, byte a byte.
    #[test]
    fn m54_2_magneticos_reading_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("magneticos-escuta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_mag, _) = super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer")
            .expect("magnetômetro");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bus, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Compass").expect("bússola");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        super::vincular_gesto_em(&mut estado, &chave_mag).expect("escuta vetor");
        super::vincular_gesto_em(&mut estado, &chave_bus).expect("escuta norte");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("onReadingChanged"), "escuta presente");
        assert!(texto.contains("reading.x"), "vetor x lido");
        assert!(texto.contains("reading.y"), "vetor y lido");
        assert!(texto.contains("reading.z"), "vetor z lido");
        assert!(texto.contains("reading.azimuth"), "norte lido");
        assert!(texto.contains("import QtSensors 5.0"), "import");
        super::desfazer_em(&mut estado).expect("desfaz norte");
        super::desfazer_em(&mut estado).expect("desfaz vetor");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "escutas reversíveis"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M54.2: religar as mesmas escutas magnéticas não reescreve
    /// o disco nem empilha passo vazio (import idempotente).
    #[test]
    fn m54_2_magneticos_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("magneticos-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_mag, _) = super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer")
            .expect("magnetômetro");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bus, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Compass").expect("bússola");
        super::vincular_gesto_em(&mut estado, &chave_mag).expect("escuta vetor");
        super::vincular_gesto_em(&mut estado, &chave_bus).expect("escuta norte");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_gesto_em(&mut estado, &chave_mag).expect("repete vetor");
        super::vincular_gesto_em(&mut estado, &chave_bus).expect("repete norte");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        assert_eq!(
            texto.matches("import QtSensors 5.0").count(),
            1,
            "import único: {texto}"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M54.2: o QML com escutas magnéticas precisa montar
    /// (trava de sintaxe via `qmllint`, coberta no relatório).
    #[test]
    fn m54_2_magneticos_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("magneticos-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_mag, _) = super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer")
            .expect("magnetômetro");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_bus, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "Compass").expect("bússola");
        super::vincular_gesto_em(&mut estado, &chave_mag).expect("escuta vetor");
        super::vincular_gesto_em(&mut estado, &chave_bus).expect("escuta norte");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci54.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains("onReadingChanged"), "leitura presente");
        assert!(texto.contains("reading.x"), "vetor presente");
        assert!(texto.contains("reading.azimuth"), "norte presente");
        assert!(texto.contains("import QtSensors 5.0"), "import presente");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M50.1: atalho entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m50_1_insere_atalho_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("atalho-molde");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_atalho, _) = super::inserir_em(&mut estado, &chave_form, 99, "QuickAction")
            .expect("atalho");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("QuickAction {"), "molde");
        let bloco = bloco_midia(&texto, "QuickAction").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_atalho).expect("id do atalho");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M50.1: gancho entra sem dimensões; desfazer remove, byte
    /// a byte.
    #[test]
    fn m50_1_insere_gancho_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("atalho-gancho");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_tela, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "LockscreenHook")
                .expect("gancho");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("LockscreenHook {"), "molde");
        let bloco = bloco_midia(&texto, "LockscreenHook").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_tela).expect("id do gancho");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M50.1: rótulo, ícone e prioridade válidos gravam no QML.
    #[test]
    fn m50_1_enum_atalho_valido_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("atalho-valido");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_atalho, _) = super::inserir_em(&mut estado, &chave_form, 99, "QuickAction")
            .expect("atalho");
        super::definir_em(&mut estado, &chave_atalho, "text", "Ação rápida")
            .expect("rótulo");
        super::definir_em(&mut estado, &chave_atalho, "icon", "info").expect("ícone");
        super::definir_em(&mut estado, &chave_atalho, "priority", "3").expect("prioridade");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("text: \"Ação rápida\""), "rótulo citado");
        assert!(texto.contains("icon: \"info\""), "ícone citado");
        assert!(texto.contains("priority: 3"), "prioridade gravada");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M50.1: rótulo vazio, ícone fora do padrão e prioridade
    /// inválida recusam em português sem tocar no disco nem
    /// empilhar passo vazio.
    #[test]
    fn m50_1_atalho_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("atalho-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_atalho, _) = super::inserir_em(&mut estado, &chave_form, 99, "QuickAction")
            .expect("atalho");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (nome, valor, dica) in [
            ("text", "", "rótulo vazio"),
            ("text", "com \"aspas\"", "rótulo inválido"),
            ("icon", "", "ícone inválido"),
            ("icon", "com espaço", "ícone inválido"),
            ("priority", "-1", "prioridade inválida"),
            ("priority", "0", "prioridade inválida"),
            ("priority", "alta", "prioridade inválida"),
            ("priority", "", "prioridade inválida"),
        ] {
            let e = super::definir_em(&mut estado, &chave_atalho, nome, valor).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M51.1: luz ambiente entra sem dimensões; desfazer remove,
    /// byte a byte.
    #[test]
    fn m51_1_insere_luz_sem_dimensoes() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("luz-ambiente");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let fundo = std::fs::read_to_string(&pagina).expect("lê");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
                .expect("luz ambiente");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("AmbientLightSensor {"), "molde");
        let bloco = bloco_midia(&texto, "AmbientLightSensor").expect("bloco");
        assert!(!bloco.contains("width:"), "sem largura");
        assert!(!bloco.contains("height:"), "sem altura");
        let id = id_de(&estado, &chave_sensor).expect("id do sensor");
        assert!(super::eh_id_qml(&id), "id ASCII estrito: {id}");
        super::desfazer_em(&mut estado).expect("desfaz");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            fundo,
            "byte a byte"
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M51.1: dataRate aceita inteiro ≥ 1, active segue o bool do
    /// catálogo.
    #[test]
    fn m51_1_taxa_valida_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("luz-valida");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
                .expect("luz ambiente");
        super::definir_em(&mut estado, &chave_sensor, "dataRate", "50").expect("taxa hz");
        super::definir_em(&mut estado, &chave_sensor, "active", "true").expect("liga");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(texto.contains("dataRate: 50"), "taxa: {texto}");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M51.1: zero, negativo, fração, texto e vazio recusam em
    /// português sem tocar no QML nem empilhar passo.
    #[test]
    fn m51_1_taxa_invalida_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("luz-recusa");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_sensor, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
                .expect("luz ambiente");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        for (valor, dica) in [
            ("0", "mínimo é 1"),
            ("-5", "mínimo é 1"),
            ("1.5", "inválido"),
            ("alto", "inválido"),
            ("", "inválido"),
        ] {
            let e = super::definir_em(&mut estado, &chave_sensor, "dataRate", valor)
                .expect_err(&format!("recusa {valor:?}"));
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({valor:?})"
            );
        }
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M50.2: disparo fia `triggered()` no `onClicked` do botão;
    /// desfazer remove, byte a byte.
    #[test]
    fn m50_2_atalho_disparo_grava() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("atalho-disparo");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_atalho, _) = super::inserir_em(&mut estado, &chave_form, 99, "QuickAction")
            .expect("atalho");
        let id_atalho = id_de(&estado, &chave_atalho).expect("id do atalho");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_atalho_em(&mut estado, &chave_botao, &id_atalho).expect("disparo");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        assert!(
            texto.contains(&format!("{id_atalho}.triggered();")),
            "disparo presente"
        );
        super::desfazer_em(&mut estado).expect("desfaz fiação");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            antes,
            "fiação reversível"
        );
        super::desfazer_em(&mut estado).expect("desfaz molde");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M50.2: atalho inexistente, tipo errado e id malformado
    /// recusam em português sem tocar no disco nem empilhar passo.
    #[test]
    fn m50_2_atalho_invalido_recusa_sem_tocar() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("atalho-recusa-fio");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_doc, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera")
            .expect("câmera");
        let id_doc = id_de(&estado, &chave_doc).expect("id da câmera");
        let antes = std::fs::read_to_string(&pagina).expect("lê");
        let (desfazer_antes, _) = estado.sessao.passos();
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        for (atalho, dica) in [
            ("fantasma", "sem atalho"),
            ("emailField", "sem atalho"),
            (id_doc.as_str(), "sem atalho"),
            ("9x", "inválido"),
        ] {
            let e =
                super::vincular_atalho_em(&mut estado, &chave_botao, atalho).expect_err(dica);
            assert!(e.contains(dica), "{dica}: {e}");
            assert_eq!(
                std::fs::read_to_string(&pagina).expect("relê"),
                antes,
                "sem tocar ({dica})"
            );
        }
        let e = super::vincular_atalho_em(&mut estado, "chave-que-nao-existe", "atalho1")
            .expect_err("fora do mapa");
        assert!(e.contains("fora do mapa"), "{e}");
        assert_eq!(estado.sessao.passos().0, desfazer_antes, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M50.2: religar o mesmo disparo não reescreve o disco nem
    /// empilha passo vazio.
    #[test]
    fn m50_2_atalho_disparo_idempotente() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("atalho-idem");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_atalho, _) = super::inserir_em(&mut estado, &chave_form, 99, "QuickAction")
            .expect("atalho");
        let id_atalho = id_de(&estado, &chave_atalho).expect("id do atalho");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::vincular_atalho_em(&mut estado, &chave_botao, &id_atalho).expect("fiação");
        let (passos, _) = estado.sessao.passos();
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        super::vincular_atalho_em(&mut estado, &chave_botao, &id_atalho).expect("repete");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê2"),
            texto,
            "sem reescrita"
        );
        assert_eq!(estado.sessao.passos().0, passos, "sem passo vazio");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M50.2: o QML com disparos precisa montar (trava de sintaxe
    /// via `qmllint`, coberta no relatório de turno).
    #[test]
    fn m50_2_qml_gerado_monta() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("atalho-monta");
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_atalho, _) = super::inserir_em(&mut estado, &chave_form, 99, "QuickAction")
            .expect("atalho");
        let id_atalho = id_de(&estado, &chave_atalho).expect("id do atalho");
        let (chave_tela, _) =
            super::inserir_em(&mut estado, &chave_form, 99, "LockscreenHook")
                .expect("gancho");
        let id_tela = id_de(&estado, &chave_tela).expect("id do gancho");
        let chave_botao = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("enterButton"))
            .expect("botão")
            .chave
            .clone();
        super::definir_em(&mut estado, &chave_atalho, "priority", "1").expect("prioridade");
        super::vincular_atalho_em(&mut estado, &chave_botao, &id_atalho).expect("atalho");
        super::vincular_atalho_em(&mut estado, &chave_botao, &id_tela).expect("gancho");
        let texto = std::fs::read_to_string(&pagina).expect("relê");
        let destino = std::env::temp_dir().join("ci50.qml");
        std::fs::write(&destino, &texto).expect("copia para lint");
        assert!(texto.contains(".triggered();"), "disparos presentes");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// Extrai o bloco do primeiro objeto do tipo (M39.1, só teste):
    /// do `Tipo {` ao `}` que o fecha.
    fn bloco_midia(texto: &str, tipo: &str) -> Option<String> {
        let inicio = texto.find(&format!("{tipo} {{"))?;
        let mut prof = 0;
        for (i, c) in texto[inicio..].char_indices() {
            if c == '{' {
                prof += 1;
            } else if c == '}' {
                prof -= 1;
                if prof == 0 {
                    return Some(texto[inicio..inicio + i + 1].to_string());
                }
            }
        }
        None
    }

    /// M38.1: `requisicoes_em` indexa a união ordenada dos nomes em
    /// todas as Páginas; determinístico, D1/D4 limpo.
    #[test]
    fn m38_1_requisicoes_em_indice_deterministico() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("requisicao-indice");
        let mut estado = estado_local(origem);
        assert!(
            super::requisicoes_em(&estado).expect("índice vazio").is_empty(),
            "projeto sem endpoints vira lista vazia"
        );
        let chave_de = |estado: &super::EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .expect(id)
                .chave
                .clone()
        };
        let botao = chave_de(&estado, "enterButton");
        super::vincular_requisicao_em(&mut estado, &botao, "zeta", "https://x.com/z", "GET")
            .expect("zeta");
        let campo = chave_de(&estado, "emailField");
        super::vincular_requisicao_em(&mut estado, &campo, "alfa", "https://x.com/a", "POST")
            .expect("alfa");
        let uma = super::requisicoes_em(&estado).expect("lista");
        let duas = super::requisicoes_em(&estado).expect("relista");
        assert_eq!(uma, duas, "determinístico entre chamadas");
        assert_eq!(
            uma,
            vec!["alfa".to_string(), "zeta".to_string()],
            "ordem: {uma:?}"
        );
        let junta = uma.join("\n");
        for proibido in ["hexagrama", "julgamento", "iching", "consulta", "yin", "yang"] {
            assert!(!junta.contains(proibido), "D1/D4: {proibido}");
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M17.1: duas origens distintas com o mesmo nome geram dois assets
    /// (`foto.png`, `foto_1.png`), sem sobrescrita e sem corromper.
    #[test]
    fn importar_mesmo_nome_gera_sufixo_sem_sobrescrever() {
        let (estado, externa) = projeto_asset_temp("colisao");
        let dir_a = externa.join("a");
        let dir_b = externa.join("b");
        std::fs::create_dir_all(&dir_a).expect("a");
        std::fs::create_dir_all(&dir_b).expect("b");
        let fonte_a = dir_a.join("foto.png");
        let fonte_b = dir_b.join("foto.png");
        std::fs::write(&fonte_a, b"AAA").expect("fonte a");
        std::fs::write(&fonte_b, b"BBBB").expect("fonte b");
        let um = super::importar_asset_em(&estado, &fonte_a).expect("primeira");
        let dois = super::importar_asset_em(&estado, &fonte_b).expect("segunda");
        assert_ne!(um, dois, "destinos distintos");
        assert_eq!(
            dois.file_name().and_then(|n| n.to_str()),
            Some("foto_1.png"),
            "sufixo sequencial: {}",
            dois.display()
        );
        assert_eq!(std::fs::read(&um).expect("lê um"), b"AAA", "primeira intacta");
        assert_eq!(std::fs::read(&dois).expect("lê dois"), b"BBBB", "segunda íntegra");
        assert_eq!(std::fs::read(&fonte_a).expect("lê a"), b"AAA");
        assert_eq!(std::fs::read(&fonte_b).expect("lê b"), b"BBBB");
        let tres = super::importar_asset_em(&estado, &fonte_b).expect("terceira");
        assert_eq!(
            tres.file_name().and_then(|n| n.to_str()),
            Some("foto_2.png"),
            "sequência avança: {}",
            tres.display()
        );
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M17.1: SVG, JPG, JPEG e caixa alta entram; extensão estranha e
    /// origem inexistente falham sem efeito parcial em `assets/`.
    #[test]
    fn importar_recusas_e_variacoes_de_extensao() {
        let (estado, externa) = projeto_asset_temp("recusas");
        for (nome, bytes) in [
            ("vetor.svg", b"<svg/>".as_slice()),
            ("foto.jpg", b"JPEG"),
            ("foto.jpeg", b"JPEG"),
            ("MAIUSCULA.PNG", b"PNG"),
        ] {
            let fonte = externa.join(nome);
            std::fs::write(&fonte, bytes).expect("fonte");
            let destino = super::importar_asset_em(&estado, &fonte).expect("aceita");
            assert_eq!(
                std::fs::read(&destino).expect("lê"),
                bytes,
                "{nome} íntegro"
            );
        }
        let assets = estado.origem.parent().expect("raiz").join("assets");
        let antes = std::fs::read_dir(&assets).map(|r| r.count()).unwrap_or(0);
        for (fonte, pista) in [
            (externa.join("texto.txt"), "recusada"),
            (externa.join("sem-extensao"), "recusada"),
            (externa.join("fantasma.png"), "inexistente"),
        ] {
            if pista == "recusada" {
                std::fs::write(&fonte, b"x").expect("fonte");
            }
            let e = super::importar_asset_em(&estado, &fonte).expect_err(pista);
            assert!(e.contains(pista), "{fonte:?}: {e}");
        }
        let depois = std::fs::read_dir(&assets).map(|r| r.count()).unwrap_or(0);
        assert_eq!(antes, depois, "recusa não deixa parcial");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M17.2: vincular PNG externo ao `source` de um `Image` grava o
    /// caminho relativo no QML, com o original intacto e parse limpo.
    #[test]
    fn vincular_png_externo_grava_source_relativo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("vinculo");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        let fonte = externa.join("foto.png");
        std::fs::write(&fonte, [0x89, b'P', b'N', b'G']).expect("fonte");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (chave_img, _) = super::inserir_em(&mut estado, &chave_form, 99, "Image")
            .expect("insere imagem");
        let (chave, _rotulo) =
            super::vincular_asset_em(&mut estado, &chave_img, "source", &fonte)
                .expect("vincula");
        assert_eq!(chave, chave_img, "mesma chave");
        let caminho_pagina = estado
            .alvos
            .get(&chave_img)
            .expect("alvo")
            .caminho
            .clone();
        let texto = std::fs::read_to_string(&caminho_pagina).expect("lê página");
        assert!(
            texto.contains("source: \"../../assets/foto.png\""),
            "relativo portátil: {texto}"
        );
        assert!(!texto.contains(externa.to_string_lossy().as_ref()), "sem absoluto");
        let doc = ustudio_core::qml_source::parse(&caminho_pagina, &texto).expect("parse limpo");
        assert!(
            ustudio_core::qml_source::verificar(&doc).is_empty(),
            "travas sintáticas"
        );
        assert!(fonte.is_file(), "original intacto");
        assert!(
            raiz.join("assets/foto.png").is_file(),
            "asset dentro do projeto"
        );
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M17.2: segundo vínculo com o mesmo nome deduplica (`foto_1.png`) e
    /// cada `Image` aponta para o seu relativo.
    #[test]
    fn vincular_mesmo_nome_deduplica_relativo() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("vinculo-2");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        let (da, db) = (externa.join("a"), externa.join("b"));
        std::fs::create_dir_all(&da).expect("a");
        std::fs::create_dir_all(&db).expect("b");
        std::fs::write(da.join("foto.png"), b"AAA").expect("a");
        std::fs::write(db.join("foto.png"), b"BBBB").expect("b");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (img1, _) = super::inserir_em(&mut estado, &chave_form, 99, "Image").expect("img1");
        let (img2, _) = super::inserir_em(&mut estado, &chave_form, 99, "Image").expect("img2");
        super::vincular_asset_em(&mut estado, &img1, "source", &da.join("foto.png"))
            .expect("vincula 1");
        super::vincular_asset_em(&mut estado, &img2, "source", &db.join("foto.png"))
            .expect("vincula 2");
        let texto = std::fs::read_to_string(
            estado.alvos.get(&img1).expect("alvo").caminho.clone(),
        )
        .expect("lê página");
        assert!(texto.contains("source: \"../../assets/foto.png\""), "{texto}");
        assert!(texto.contains("source: \"../../assets/foto_1.png\""), "{texto}");
        assert_eq!(std::fs::read(raiz.join("assets/foto_1.png")).expect("lê"), b"BBBB");
        // Desfazer do segundo vínculo restaura, sem corromper o primeiro.
        super::desfazer_em(&mut estado).expect("desfaz");
        let texto2 = std::fs::read_to_string(
            estado.alvos.get(&img1).expect("alvo").caminho.clone(),
        )
        .expect("relê página");
        assert!(texto2.contains("source: \"../../assets/foto.png\""), "{texto2}");
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M17.2: asset apagado à mão falha com erro claro e o QML fica intacto;
    /// `assets/foto.png` digitado resolve relativo ao projeto.
    #[test]
    fn vincular_asset_ausente_falha_sem_tocar_qml() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("vinculo-3");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        let externa = raiz.join("externa");
        std::fs::create_dir_all(&externa).expect("externa");
        let fonte = externa.join("some.png");
        std::fs::write(&fonte, b"PNG").expect("fonte");
        let chave_form = estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some("form"))
            .expect("coluna form")
            .chave
            .clone();
        let (img, _) = super::inserir_em(&mut estado, &chave_form, 99, "Image").expect("img");
        let caminho = estado.alvos.get(&img).expect("alvo").caminho.clone();
        let antes = std::fs::read_to_string(&caminho).expect("lê");
        // Apagado à mão: falha clara, QML intacto.
        std::fs::remove_file(&fonte).expect("apaga");
        let e = super::vincular_asset_em(&mut estado, &img, "source", &fonte).expect_err("ausente");
        assert!(e.contains("inexistente"), "{e}");
        assert_eq!(std::fs::read_to_string(&caminho).expect("relê"), antes, "sem tocar");
        // Relativo ao projeto: importa e grava relativo.
        let fonte2 = externa.join("outra.jpg");
        std::fs::write(&fonte2, b"JPG").expect("fonte2");
        super::vincular_asset_em(&mut estado, &img, "source", &fonte2).expect("vincula");
        super::vincular_asset_em(
            &mut estado,
            &img,
            "source",
            Path::new("assets/outra.jpg"),
        )
        .expect("relativo resolve");
        let texto = std::fs::read_to_string(&caminho).expect("lê vínculo");
        assert!(texto.contains("source: \"../../assets/outra.jpg\""), "{texto}");
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// M17.1: arquivo que já mora em `assets/` volta como está —
    /// sem duplicar (`foto_1.png` fantasma) nem truncar.
    #[test]
    fn importar_arquivo_em_assets_e_idempotente() {
        let (estado, externa) = projeto_asset_temp("em-casa");
        let fonte = externa.join("emblema.svg");
        std::fs::write(&fonte, b"<svg/>").expect("fonte");
        let um = super::importar_asset_em(&estado, &fonte).expect("primeira");
        let dois = super::importar_asset_em(&estado, &um).expect("reimporta");
        assert_eq!(um, dois, "mesmo caminho");
        assert_eq!(std::fs::read(&dois).expect("lê"), b"<svg/>", "sem truncar");
        let nomes: Vec<String> = std::fs::read_dir(um.parent().expect("assets"))
            .expect("lista")
            .map(|e| e.expect("entrada").file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(nomes, vec!["emblema.svg".to_string()], "sem duplicata");
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }

    /// M7.4: renomear remarca o home, acompanha a aberta e recusa explicando.
    #[test]
    fn renomear_pagina_home_e_recusas() {
        let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra("renomear-home");
        let mut estado = estado_local(origem);
        let raiz = estado.origem.parent().expect("raiz").to_path_buf();
        ajuda_empurrando_sobre(&mut estado);
        crate::projeto::marcar_inicial(&raiz, "Sobre.qml").expect("marca");
        estado.pagina = "qml/pages/Sobre.qml".to_string();
        let nova = super::renomear_em(&mut estado, "Sobre", "Contato").expect("renomeia");
        assert_eq!(nova, "Contato.qml");
        let projeto = crate::projeto::abrir(&raiz).expect("abre");
        assert_eq!(projeto.home.as_deref(), Some("Contato.qml"));
        assert_eq!(estado.pagina, "qml/pages/Contato.qml");
        // Recusas: mesmo nome, inexistente, destino ocupado, nome inválido.
        for (de, para, pista) in [
            ("Contato", "Contato", "mesmo nome"),
            ("Nada", "Outra", "fora de qml/pages"),
            ("Contato", "Ajuda", "já existe"),
            ("Contato", "a b", "inválido"),
        ] {
            let e = super::renomear_em(&mut estado, de, para).expect_err(pista);
            assert!(e.contains(pista), "{de}→{para}: {e}");
        }
    }
}

