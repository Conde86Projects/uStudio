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
        std::env::var("USTUDIO_STAGING")
            .unwrap_or_else(|_| pasta_privada().join("canvas").to_string_lossy().to_string())
    })
}

/// Pasta só deste usuário e desta janela (`$XDG_RUNTIME_DIR/ustudio-<pid>`,
/// sem ele a pasta temporária do sistema): Rodar, Empacotar e canvas de
/// duas janelas não se atropelam, e outro usuário não a enxerga.
pub fn pasta_privada() -> PathBuf {
    static PASTA: OnceLock<PathBuf> = OnceLock::new();
    PASTA
        .get_or_init(|| {
            let base = std::env::var_os("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            limpar_mortas(&base);
            let pasta = base.join(format!("ustudio-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&pasta);
            pasta
        })
        .clone()
}

/// Apaga as pastas `ustudio-<pid>` de processos que já não existem (app
/// fechado à força, travado, ou uma rodada de testes): a pasta mora na RAM.
pub(crate) fn limpar_mortas(base: &Path) {
    // Sem /proc não dá para saber quem está vivo: não apaga nada.
    if !Path::new("/proc/self").exists() {
        return;
    }
    for entrada in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let nome = entrada.file_name().to_string_lossy().into_owned();
        let Some(pid) = nome.strip_prefix("ustudio-") else { continue };
        if !pid.is_empty()
            && pid.bytes().all(|b| b.is_ascii_digit())
            && !Path::new("/proc").join(pid).exists()
        {
            let _ = std::fs::remove_dir_all(entrada.path());
        }
    }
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
    // App aberto puro (no Início): o primeiro projeto cria a sessão.
    let Some(guarda) = PRONTO.get() else {
        return preparar(origem, pagina).map(|_| ());
    };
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
        // `escuro` diz o tema (o Main.qml liga), não é cor.
        .filter(|p| p.name != "escuro")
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
    if tema_cores_em(estado)?.iter().any(|c| c.nome == nome) {
        return Err(format!("cor já existe: {nome}"));
    }
    // Pelo mesmo caminho do painel de Tema: o Theme.qml sai singleton (sem
    // isso, `Theme.x` na página é `undefined`).
    tema_definir_em(estado, &[(nome.to_string(), valor.to_string(), valor.to_string())])?;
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

/// Valor de uma cor do app no claro e no escuro: `escuro ? "#E" : "#C"`
/// ou um valor só (`"#X"`, igual nos dois). Referência fica crua.
fn cor_dupla(texto: &str) -> (String, String) {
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
fn garantir_tema_singleton(estado: &mut EstadoCanvas) -> Result<(), String> {
    use ustudio_core::qml_source::EditOp;
    let caminho = caminho_tema(estado);
    if !caminho.is_file() {
        let esqueleto = "pragma Singleton\nimport QtQuick 2.15\n\nQtObject {\n    property bool escuro: false\n}\n";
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
    let qmldir = estado.origem.join("qmldir");
    let atual = std::fs::read_to_string(&qmldir).unwrap_or_default();
    if !atual.lines().any(|l| l.split_whitespace().take(2).eq(["singleton", "Theme"])) {
        let mut texto = atual;
        if !texto.is_empty() && !texto.ends_with('\n') {
            texto.push('\n');
        }
        texto.push_str("singleton Theme 1.0 Theme.qml\n");
        crate::sessao::gravar_atomico(&qmldir, &texto).map_err(|e| format!("gravar qmldir: {e}"))?;
    }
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
type CorPronta = (&'static str, &'static str, &'static str);
const PRONTAS: &[(&str, &[CorPronta])] = &[
    ("Ubuntu (laranja)", &[("primaria", "#E95420", "#E95420"), ("secundaria", "#77216F", "#9B4194"), ("destaque", "#19B6EE", "#19B6EE")]),
    ("Oceano (azul)", &[("primaria", "#335280", "#19B6EE"), ("secundaria", "#0E8420", "#3EB34F"), ("destaque", "#F99B11", "#F99B11")]),
    ("Floresta (verde)", &[("primaria", "#0E8420", "#3EB34F"), ("secundaria", "#5E2750", "#9B4194"), ("destaque", "#E95420", "#E95420")]),
];
const BASE_PRONTA: &[CorPronta] = &[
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

/// Erro de leitura vira ausente: nome de tema nunca carrega `"erro: …"`,
/// que vazava para o `ThemeSettings` (e registrava `Theme not found`).
fn tema_ok(resultado: Result<String, String>) -> String {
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

/// Versão do UT do projeto pelo `framework` do `manifest.json`
/// (`"24.04"`, `"20.04"` ou `""` quando ausente ou desconhecido).
pub fn versao_ut_em(estado: &EstadoCanvas) -> String {
    match raiz_projeto(estado)
        .ok()
        .and_then(|raiz| crate::projeto::ler_framework(&raiz))
    {
        Some(f) => match f.as_str() {
            "ubuntu-touch-24.04-1.x" => "24.04".to_string(),
            "ubuntu-sdk-20.04.1" => "20.04".to_string(),
            _ => String::new(),
        },
        None => String::new(),
    }
}

/// Troca a versão do UT gravando o `framework` no `manifest.json`.
pub fn definir_versao_ut_em(estado: &mut EstadoCanvas, versao: &str) -> Result<(), String> {
    let framework = match versao {
        "24.04" => "ubuntu-touch-24.04-1.x",
        "20.04" => "ubuntu-sdk-20.04.1",
        _ => return Err(format!("versão do UT desconhecida: {versao}")),
    };
    let raiz = raiz_projeto(estado)?;
    crate::projeto::gravar_framework(&raiz, framework)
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

/// Nome do arquivo da página do estado (`qml/pages/LoginPage.qml` → `LoginPage.qml`).
fn nome_pagina(estado: &EstadoCanvas) -> String {
    estado.pagina.split('/').next_back().unwrap_or("").to_string()
}

/// Nós recolhidos da Árvore na página atual (`"ok|marca1\nmarca2"`; `"ok|"` vazio).
pub fn arvore_fechados_em(estado: &EstadoCanvas) -> String {
    let marcas = raiz_projeto(estado)
        .ok()
        .and_then(|raiz| {
            crate::projeto::ler_fechados(&raiz)
                .get(&nome_pagina(estado))
                .cloned()
        })
        .unwrap_or_default();
    format!("ok|{}", marcas.join("\n"))
}

/// Guarda os nós recolhidos da Árvore na página atual (lista com `\n`).
pub fn arvore_gravar_em(estado: &mut EstadoCanvas, marcas: &str) -> Result<(), String> {
    let raiz = raiz_projeto(estado)?;
    let lista: Vec<String> = marcas
        .split('\n')
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map(str::to_string)
        .collect();
    crate::projeto::gravar_fechados(&raiz, &nome_pagina(estado), &lista)
}

/// Nós recolhidos pelo `PRONTO` (`"ok|…"`; `"ok|"` sem sessão).
pub fn arvore_fechados() -> String {
    match PRONTO.get().and_then(|m| m.lock().ok()) {
        None => "ok|".to_string(),
        Some(guarda) => arvore_fechados_em(&guarda),
    }
}

/// Guarda os recolhidos pelo `PRONTO` (`"ok"` ou `"erro: …"`).
pub fn arvore_gravar(marcas: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match arvore_gravar_em(&mut guarda, marcas) {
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
    let destaques = estado
        .origem
        .parent()
        .map(ustudio_core::destacar::ler)
        .unwrap_or_default();
    let mut saidas = Vec::new();
    for aviso in ustudio_core::qml_source::verificar_com_destaques(&doc, &destaques) {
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

/// Avisos da loja do projeto (`arquivo`, `linha`, `regra`, …) e, depois,
/// os lembretes que não barram (permissão reservada).
pub fn loja_em(raiz: &std::path::Path) -> Vec<ustudio_core::loja::AvisoLoja> {
    let mut avisos = ustudio_core::loja::verificar(raiz);
    avisos.extend(ustudio_core::loja::lembretes(raiz));
    avisos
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
    let destaques = estado
        .origem
        .parent()
        .map(ustudio_core::destacar::ler)
        .unwrap_or_default();
    let aviso = ustudio_core::qml_source::verificar_com_destaques(&doc, &destaques)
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
/// Contador de restages (só debug, para a métrica "zero restage ao digitar").
#[cfg(debug_assertions)]
static CONTAGEM_REESTAGIAR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Quantos restages aconteceram nesta sessão (só debug; consumo: harness do
/// piloto, ainda não ligado).
#[cfg(debug_assertions)]
#[allow(dead_code)]
pub fn contagem_reestagiar() -> u64 {
    CONTAGEM_REESTAGIAR.load(std::sync::atomic::Ordering::Relaxed)
}

fn reestagiar(estado: &mut EstadoCanvas) -> Result<u64, String> {
    #[cfg(debug_assertions)]
    CONTAGEM_REESTAGIAR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let inicio = std::time::Instant::now();
    let versao = estado.versao + 1;
    let versao_dir = Path::new(destino()).join(format!("v{versao}"));
    if versao_dir.exists() {
        std::fs::remove_dir_all(&versao_dir).map_err(|e| format!("limpar: {e}"))?;
    }
    let versao_qml = versao_dir.join("qml");
    copiar_dir(&estado.origem, &versao_qml)?;
    // `assets/` ao lado de `qml/`, como no projeto: `../../assets/x.png`
    // abre no canvas. Link, não cópia (mídia grande a cada edição).
    let assets = estado.origem.parent().and_then(|r| r.join("assets").canonicalize().ok());
    if let Some(assets) = assets.filter(|a| a.is_dir()) {
        std::os::unix::fs::symlink(&assets, versao_dir.join("assets"))
            .map_err(|e| format!("assets no canvas: {e}"))?;
    }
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
    // Só a atual e a anterior (que o canvas pode estar soltando): a pasta
    // fica na RAM e uma sessão longa a enchia.
    if let Some(velha) = versao.checked_sub(2).filter(|v| *v > 0) {
        let _ = std::fs::remove_dir_all(Path::new(destino()).join(format!("v{velha}")));
    }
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
pub(crate) struct DocXml {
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
@IMPORT_APP@
StyledItem {
    id: raiz
    anchors.fill: parent
@TEMA@@ESCURO@    // A página montou? (`currentPage` fica null quando o QML dela não monta.)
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
    // Cores do app (`Theme.qml` singleton): o canvas não carrega o Main.qml,
    // então liga aqui o `escuro` ao tema do projeto.
    let com_cores = std::fs::read_to_string(destino.join("qml/qmldir"))
        .is_ok_and(|t| t.lines().any(|l| l.split_whitespace().take(2).eq(["singleton", "Theme"])));
    let (import_app, escuro) = if com_cores {
        (
            "import \"qml\" as App\n".to_string(),
            format!(
                "    Binding {{ target: App.Theme; property: \"escuro\"; value: {} }}\n",
                base == "SuruDark"
            ),
        )
    } else {
        (String::new(), String::new())
    };
    let host = MODELO_HOST
        .replace("@IMPORT_APP@", &import_app)
        .replace("@TEMA@", &tema)
        .replace("@ESCURO@", &escuro)
        .replace("@PAGINA@", pagina);
    std::fs::write(destino.join("Host.qml"), host).map_err(|e| format!("gravar Host: {e}"))?;
    Ok(())
}

/// Catálogo de componentes do repo.
pub const CATALOGO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog");

/// Ficha da paleta (T3.3): `"descricao|doc|rótulos"` com as quatro primeiras
/// propriedades; `""` para tipo fora do catálogo.
pub fn ficha(tipo: &str) -> String {
    let Ok(cat) = ustudio_core::catalog::Catalogo::carregar(std::path::Path::new(CATALOGO)) else {
        return String::new();
    };
    cat.por_nome(tipo).map_or_else(String::new, |t| {
        let props: Vec<&str> = t.propriedades.iter().take(4).map(|p| p.rotulo.as_str()).collect();
        format!("{}|{}|{}", t.descricao, t.doc.as_deref().unwrap_or(""), props.join(", "))
    })
}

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
    // Componente do projeto (`qml/components/Cartao.qml`): fora do catálogo.
    let pasta_comp = estado.origem.join("components");
    let do_projeto = cat.por_nome(componente).is_none()
        && normalizar_pagina(componente).is_ok()
        && pasta_comp.join(format!("{componente}.qml")).is_file();
    if do_projeto && _alvo.caminho == pasta_comp.join(format!("{componente}.qml")) {
        return Err(format!("{componente} não entra dentro de si mesmo"));
    }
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
    regra_de_pai(componente, &tipo_pai)?;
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
    let molde = if do_projeto {
        format!("{componente} {{\n    id: {id_novo}\n}}")
    } else {
        cat.molde(&doc, componente)
            .map_err(|e| format!("molde: {e}"))?
    };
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
    // Componente de outro módulo (Câmera → QtMultimedia) leva o import
    // junto, no mesmo passo do desfazer: sem ele a página não monta.
    // O do projeto: `import "../components"` numa página, `"components"` na
    // raiz qml; outro componente já vê os da mesma pasta.
    let import = if do_projeto {
        match _alvo.caminho.parent() {
            Some(p) if p == pasta_comp => None,
            Some(p) if p == estado.origem => Some("import \"components\"".to_string()),
            _ => Some("import \"../components\"".to_string()),
        }
    } else {
        cat.import_de(componente)
    };
    match import.and_then(|i| edicao_import(&doc.text, &i)) {
        Some((pos, _, linha)) => {
            let com_objeto = ustudio_core::qml_source::apply(&doc, &op)
                .and_then(|p| p.aplicar(&doc.text))
                .map_err(|e| format!("inserir: {e}"))?;
            let mut novo = com_objeto;
            novo.insert_str(pos, &linha);
            registrar(estado, &_alvo.caminho, &novo)?;
        }
        None => aplicar_e_gravar(estado, &_alvo, &doc, &op)?,
    }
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

/// Onde as peças sobrepostas podem ficar: Diálogo e Balão travam dentro
/// de um posicionador (Column/Row/Grid/Flow) quando ficam visíveis, e a
/// Borda inferior se prende à base da página.
fn regra_de_pai(componente: &str, tipo_pai: &str) -> Result<(), String> {
    if componente == "BottomEdge" && tipo_pai != "Page" {
        return Err("BottomEdge só entra em Page: solte na página".to_string());
    }
    if matches!(componente, "Dialog" | "Popover")
        && matches!(tipo_pai, "Column" | "Row" | "Grid" | "Flow")
    {
        return Err(format!("{componente} não entra em {tipo_pai}: solte na página"));
    }
    Ok(())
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
    regra_de_pai(componente, &tipo_pai)?;
    for filho in filhos {
        regra_de_pai(filho, componente)?;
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
    // O novo pai não pode ser o próprio objeto nem algo dentro dele.
    let pai_de = |n: usize| (0..doc.objects.len()).find(|p| doc.objeto(*p).children.contains(&n));
    let mut acima = Some(pai);
    while let Some(p) = acima {
        if p == obj {
            return Err("não dá para mover um componente para dentro dele mesmo".to_string());
        }
        acima = pai_de(p);
    }
    regra_de_pai(&doc.objeto(obj).type_name, &doc.objeto(pai).type_name)?;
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

/// Propriedades próprias do componente na instância (item 1, rodada 2):
/// cada `property` com valor da raiz de `qml/components/{Tipo}.qml` vira
/// linha na seção "Propriedades do {Tipo}". Só os tipos com controle no
/// painel entram (`string`, `color`, `bool`, `int`, `real`); arquivo
/// ausente ou ilegível rende nada (só as seções comuns aparecem).
/// Pasta `qml/components` a partir de um arquivo do projeto: dentro de
/// `components/` ela é o próprio pai; dentro de `pages/`, a irmã.
fn pasta_componentes(caminho: &std::path::Path) -> Option<std::path::PathBuf> {
    let pai = caminho.parent()?;
    match pai.file_name()?.to_str()? {
        "components" => Some(pai.to_path_buf()),
        "pages" => pai
            .parent()
            .map(|qml| qml.join("components")),
        _ => None,
    }
}

fn linhas_do_componente(doc: &QmlDocument, obj: usize) -> Vec<PropriedadePainel> {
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
fn declaracoes_do_componente(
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
fn tipo_no_painel(d: &ustudio_core::qml_source::Declaracao) -> Option<&'static str> {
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
fn rotulo_legivel(nome: &str) -> String {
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
fn categoria_propriedade_componente(estado: &EstadoCanvas, tipo: &str, nome: &str) -> String {
    declaracoes_do_componente(&estado.origem.join("components"), tipo)
        .iter()
        .find(|d| d.nome == nome)
        .and_then(tipo_no_painel)
        .unwrap_or_default()
        .to_string()
}

/// Painel do objeto: as linhas do tipo e as de todo objeto, na ordem das
/// seções, cada uma com o valor escrito no arquivo.
fn painel_do_objeto(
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
                linha.forma = "acoes".to_string();
                linha.atual = lido;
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

/// Lê `["a", i18n.tr("b")]` como um texto por linha (o formato de
/// [`serializar_opcoes`]); `None` quando há algo além de textos.
fn opcoes_de(texto: &str) -> Option<String> {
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
fn serializar_opcoes(texto: &str) -> Result<String, String> {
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
/// Filhos que agrupam propriedades do objeto: os blocos `anchors { … }`
/// e `font { … }` (o parser os lê como filhos de tipo minúsculo) e o
/// `StyleHints { … }` do Lomiri (dicas para o estilo do tema, como a cor
/// de fundo).
const GRUPOS: &[&str] = &["anchors", "font", "StyleHints"];

/// O filho-grupo `tipo` do objeto (`anchors`, `StyleHints`).
fn bloco_de(doc: &QmlDocument, obj: usize, tipo: &str) -> Option<usize> {
    doc.objeto(obj)
        .children
        .iter()
        .copied()
        .find(|c| doc.objeto(*c).type_name == tipo)
}

/// As propriedades do objeto, com as dos grupos como `grupo.x`
/// (`anchors { left }` vale `anchors.left`; `StyleHints {
/// backgroundColor }` vale `StyleHints.backgroundColor`).
fn props_com_ancoras(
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
fn alvo_ancora(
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

fn posicao_atual(props: &[(String, &ustudio_core::qml_source::Property)]) -> (String, String) {
    let tem = |n: &str| props.iter().any(|(nome, _)| nome == n);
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
    tipo_objeto == "TextField" && nome == "validator"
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

mod geradores;
pub(crate) use geradores::*;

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

/// Linha do painel que troca a cor do texto de ajuda: o Lomiri a pinta
/// pela paleta do tema (`normal.baseText`), sem propriedade própria.
const COR_AJUDA: &str = "theme.palette.normal.baseText";

/// O `theme: ThemeSettings { … }` da peça: (objeto, tema escolhido, cor
/// de ajuda). `name: parentTheme.name` quer dizer "segue o tema do app".
fn tema_da_peca(doc: &QmlDocument, obj: usize) -> (Option<usize>, Option<String>, Option<String>) {
    let ligado = |pai: usize, tipo: &str, membro: &str| {
        doc.objeto(pai).children.iter().copied().find(|f| {
            doc.objeto(*f).type_name == tipo
                && doc.text[doc.objeto(*f).member_span.clone()].trim_start().starts_with(membro)
        })
    };
    let Some(ajustes) = ligado(obj, "ThemeSettings", "theme:") else {
        return (None, None, None);
    };
    let tema = doc
        .objeto(ajustes)
        .props
        .iter()
        .find(|p| p.name == "name")
        .filter(|p| p.text.trim() != "parentTheme.name")
        .and_then(|p| sem_aspas(&p.text).rsplit('.').next().map(str::to_string));
    let ajuda = ligado(ajustes, "Palette", "palette:").and_then(|paleta| {
        doc.objeto(paleta)
            .props
            .iter()
            .find(|p| p.name == "normal.baseText")
            .map(|p| p.text.trim().to_string())
    });
    (Some(ajustes), tema, ajuda)
}

/// Grava (ou tira, com `None`) o Tema deste componente ou a Cor do texto
/// de ajuda: os dois moram no mesmo `theme: ThemeSettings`, regravado
/// inteiro; sem nenhum dos dois, ele sai.
fn gravar_tema_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    nome: &str,
    texto: Option<&str>,
) -> Result<(String, String), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let (ajustes, mut tema, mut ajuda) = tema_da_peca(&doc, obj);
    if nome == "theme" {
        tema = match texto.map(str::trim) {
            Some(t @ ("Ambiance" | "SuruDark")) => Some(t.to_string()),
            Some(t) => return Err(format!("tema inválido (Ambiance ou SuruDark): {t}")),
            None => None,
        };
    } else {
        ajuda = match texto.map(str::trim) {
            Some("") => return Err("cor vazia: use o ↺ para voltar ao tema".to_string()),
            Some(cor) => Some(formatar_valor("cor", cor)?),
            None => None,
        };
    }
    let op = match (&tema, &ajuda) {
        (None, None) => match ajustes {
            Some(a) => EditOp::DeleteObject { obj: doc.referencia(a) },
            None => return Err(format!("propriedade ausente: {nome}")),
        },
        (Some(t), None) => EditOp::SetProperty {
            obj: doc.referencia(obj),
            name: "theme".to_string(),
            value: format!("ThemeSettings {{ name: \"Lomiri.Components.Themes.{t}\" }}"),
        },
        (_, Some(cor)) => {
            let recuo = format!("{}{}", doc.objeto(obj).indent, passo_de(&doc.objeto(obj).indent));
            let p = passo_de(&recuo);
            let nome_tema = tema
                .as_ref()
                .map_or("parentTheme.name".to_string(), |t| format!("\"Lomiri.Components.Themes.{t}\""));
            EditOp::SetProperty {
                obj: doc.referencia(obj),
                name: "theme".to_string(),
                value: format!(
                    "ThemeSettings {{\n{recuo}{p}name: {nome_tema}\n{recuo}{p}palette: Palette {{\n{recuo}{p}{p}normal.baseText: {cor}\n{recuo}{p}}}\n{recuo}}}"
                ),
            }
        }
    };
    // `Palette` mora em Lomiri.Components.Themes: o import vai junto, no
    // mesmo passo do desfazer (sem ele a página não monta).
    let import = ajuda
        .as_ref()
        .and_then(|_| edicao_import(&doc.text, "import Lomiri.Components.Themes 1.3"));
    match import {
        Some((pos, _, linha)) => {
            let mut novo = ustudio_core::qml_source::apply(&doc, &op)
                .and_then(|p| p.aplicar(&doc.text))
                .map_err(|e| format!("tema: {e}"))?;
            novo.insert_str(pos, &linha);
            registrar(estado, &alvo.caminho, &novo)?;
        }
        None => aplicar_e_gravar(estado, &alvo, &doc, &op)?,
    }
    let rotulo = estado.mapa.get(chave).cloned().ok_or("objeto sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Unidade de recuo do arquivo pelo recuo dado (tab ou 4 espaços).
fn passo_de(recuo: &str) -> &'static str {
    if recuo.contains('\t') {
        "\t"
    } else {
        "    "
    }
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
    if nome == "theme" || nome == COR_AJUDA {
        return gravar_tema_em(estado, chave, nome, Some(texto));
    }
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let cat = Catalogo::carregar(Path::new(CATALOGO)).map_err(|e| format!("catálogo: {e}"))?;
    let tipo_objeto = doc.objeto(obj).type_name.clone();
    // Campo/Área de texto: a Cor do texto pinta também o texto de ajuda (o
    // Lomiri o colore pelo tema), enquanto a ajuda não tem cor própria.
    let ajuda_segue = nome == "color" && matches!(tipo_objeto.as_str(), "TextField" | "TextArea") && {
        let antiga = doc.objeto(obj).props.iter().find(|p| p.name == "color").map(|p| p.text.trim().to_string());
        let (_, _, ajuda) = tema_da_peca(&doc, obj);
        ajuda.is_none() || ajuda == antiga
    };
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
        // Propriedade própria de componente do projeto: o tipo declarado
        // manda na formatação (o catálogo não conhece o nome).
        cat.propriedade(&tipo_objeto, nome).map(|p| p.tipo).unwrap_or_else(|| {
            categoria_propriedade_componente(estado, &tipo_objeto, nome)
        })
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
    let eh_metodo_posicionamento =
        tipo_objeto == "PositionSource" && nome == "preferredPositioningMethods";
    // M44.1: textos de IPC auditados contra literais quebrados.
    let eh_texto_ipc = matches!(
        (tipo_objeto.as_str(), nome),
        ("ContentPeer", "tipo") | ("ContentPeer", "manipulador")
    );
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
    // M49.1: limites de pinça auditam o número antes do caminho
    // genérico.
    let eh_limite_pinca = tipo_objeto == "PinchArea"
        && (nome == "pinch.minimumScale" || nome == "pinch.maximumScale");
    // M52.1: intensidade háptica reaproveita o volume (0.0–1.0);
    // efeito do tema segue as opções do catálogo.
    let eh_intensidade_haptica =
        tipo_objeto == "HapticsEffect" && nome == "intensity";
    let eh_efeito_tema = tipo_objeto == "ThemeEffect" && nome == "effect";
    let recuo = doc.objeto(obj).indent.clone();
    let passo: &str = if recuo.contains('\t') { "\t" } else { "    " };
    // M27.1: amarração valida o alvo (parent ou id existente + linha do
    // eixo); margem continua medida (`units.gu`, minúsculo canônico).
    let mut valor = if ANCORAS.contains(&nome) {
        validar_amarracao(&doc, obj, nome, texto)?
    } else if eh_barra_acoes {
        serializar_acoes(texto, &format!("{recuo}{passo}"), passo)?
    } else if categoria == "id" {
        // Id cru de outro objeto da página; inexistente quebraria a página.
        let id = texto.trim();
        if doc.por_id(id).is_none() {
            return Err(format!("não há objeto com id {id} nesta página"));
        }
        id.to_string()
    } else if tipo_objeto == "OptionSelector" && nome == "model" {
        serializar_opcoes(texto)?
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
        validar_volume(texto, "volume")?;
        formatar_valor("numero", texto)?
    } else if eh_intervalo_sensor {
        validar_intervalo_sensor(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_metodo_posicionamento {
        validar_opcao_catalogo(&cat, &tipo_objeto, nome, texto)?
    } else if eh_texto_ipc {
        validar_texto_ipc(nome, texto)?
    } else if eh_enum_camera || eh_modo_descoberta || eh_efeito_tema {
        validar_opcao_catalogo(&cat, &tipo_objeto, nome, texto)?
    } else if eh_intensidade_haptica {
        validar_volume(texto, "intensidade")?;
        formatar_valor("numero", texto)?
    } else if eh_limite_pinca {
        validar_limite_pinca(texto)?;
        formatar_valor("numero", texto)?
    } else if eh_filtro_uuid {
        validar_uuid_bluetooth(texto)?
    } else if eh_resolucao_camera {
        validar_resolucao(texto)?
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
    let igual = props_com_ancoras(&doc, obj)
        .iter()
        .any(|(n, p)| n == nome && p.text.trim() == valor.trim())
        || doc.objeto(obj).children.iter().any(|c| {
            doc.text[doc.objeto(*c).member_span.clone()].trim() == esperado.trim()
        });
    if igual {
        let rotulo = rotulo_atual()?;
        return Ok((chave.to_string(), rotulo));
    }
    // Cor do app (`Theme.x`) numa página fora de `qml/`: o singleton mora
    // lá, e a página precisa do `import ".."` (sem ele, `undefined`).
    let import_tema = if valor.trim_start().starts_with("Theme.") {
        alvo.caminho
            .parent()
            .and_then(|d| d.strip_prefix(&estado.origem).ok())
            .map(|rel| rel.components().count())
            .filter(|n| *n > 0)
            .and_then(|n| edicao_import(&doc.text, &format!("import \"{}\"", vec![".."; n].join("/"))))
    } else {
        None
    };
    let op = match alvo_ancora(&doc, obj, nome) {
        Some((destino, nome_destino)) => EditOp::SetProperty {
            obj: destino,
            name: nome_destino,
            value: valor,
        },
        // Primeira dica de estilo: cria o filho com ela.
        None => {
            let (grupo, resto) = nome.split_once('.').unwrap_or((nome, ""));
            EditOp::InsertObject {
                parent: doc.referencia(obj),
                index: 0,
                snippet: format!("{grupo} {{\n    {resto}: {valor}\n}}"),
            }
        }
    };
    if let Some((pos, _, linha)) = import_tema {
        // O import vai junto, no mesmo passo do desfazer.
        let mut novo = ustudio_core::qml_source::apply(&doc, &op)
            .and_then(|p| p.aplicar(&doc.text))
            .map_err(|e| format!("editar: {e}"))?;
        novo.insert_str(pos, &linha);
        registrar(estado, &alvo.caminho, &novo)?;
    } else {
        // A mesma propriedade gravada em pausas pelo painel é um passo só.
        let mescla = format!("{chave}|{nome}");
        aplicar_e_gravar_mesclando(estado, &alvo, &op, &mescla)?;
    }
    if ajuda_segue {
        gravar_tema_em(estado, chave, COR_AJUDA, Some(texto))?;
    }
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
    if nome == "theme" || nome == COR_AJUDA {
        return gravar_tema_em(estado, chave, nome, None);
    }
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    // Valor-objeto (ex. `model: ListModel { … }` do mock M18.2): não há
    // propriedade escalar; apaga o filho ligado a `nome` pelo binding.
    let escalar = props_com_ancoras(&doc, obj).iter().any(|(n, _)| n == nome);
    // Última dica do `StyleHints`: apaga o filho inteiro, não deixa vazio.
    let dica_sozinha = nome
        .strip_prefix("StyleHints.")
        .and_then(|_| bloco_de(&doc, obj, "StyleHints"))
        .filter(|b| doc.objeto(*b).props.len() == 1 && doc.objeto(*b).children.is_empty());
    let op = if let Some(bloco) = dica_sozinha {
        EditOp::DeleteObject {
            obj: doc.referencia(bloco),
        }
    } else if let Some((obj, name)) = escalar.then(|| alvo_ancora(&doc, obj, nome)).flatten() {
        EditOp::RemoveProperty { obj, name }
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

/// Exclui o componente (e o que está dentro dele) da página, num passo só
/// do Desfazer. A raiz da página não sai: sem ela o arquivo não é página.
pub fn excluir_em(estado: &mut EstadoCanvas, chave: &str) -> Result<(), String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    if !doc.objects.iter().any(|o| o.children.contains(&obj)) {
        return Err("a raiz da página não pode ser excluída".to_string());
    }
    let op = EditOp::DeleteObject { obj: doc.referencia(obj) };
    aplicar_e_gravar(estado, &alvo, &doc, &op)
}

/// O bloco do objeto sem o recuo de fora (recuo relativo: o
/// `InsertObject` toma a primeira linha como base e reindenta no lugar).
fn bloco_relativo(doc: &QmlDocument, obj: usize) -> String {
    let recuo = doc.objeto(obj).indent.as_str();
    doc.text[doc.objeto(obj).span.clone()]
        .lines()
        .map(|l| l.strip_prefix(recuo).unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Pai e posição de uma peça que dá para duplicar ou envolver: filha de
/// verdade (não a raiz, nem uma peça ligada a propriedade, `header: …`).
fn filho_livre(doc: &QmlDocument, obj: usize) -> Result<(usize, usize), String> {
    let pai = (0..doc.objects.len())
        .find(|p| doc.objeto(*p).children.contains(&obj))
        .ok_or("a raiz da página não pode ser duplicada nem envolvida")?;
    let o = doc.objeto(obj);
    if o.member_span != o.span {
        let membro = doc.text[o.member_span.clone()].split(':').next().unwrap_or("").trim().to_string();
        return Err(format!("{} está ligado a {membro}: do pai; mexa nele pelo código", o.type_name));
    }
    let pos = doc.objeto(pai).children.iter().position(|c| *c == obj).unwrap_or(0);
    Ok((pai, pos))
}

/// Os ids do objeto e de tudo dentro dele, na ordem do arquivo.
fn ids_da_subarvore(doc: &QmlDocument, obj: usize) -> Vec<String> {
    let mut saida = Vec::new();
    let mut pilha = vec![obj];
    while let Some(o) = pilha.pop() {
        if let Some(id) = &doc.objeto(o).id {
            saida.push(id.clone());
        }
        pilha.extend(doc.objeto(o).children.iter().rev());
    }
    saida
}

/// Troca identificadores inteiros (`emailField`, não `emailFieldX` nem
/// `x.emailField`) pelos novos, todos de uma vez (sem troca em cadeia).
fn trocar_ids(texto: &str, trocas: &[(String, String)]) -> String {
    let ident = |c: char| c == '_' || c.is_ascii_alphanumeric();
    let mut saida = String::with_capacity(texto.len());
    let mut i = 0;
    while i < texto.len() {
        let c = texto[i..].chars().next().unwrap_or(' ');
        let antes_ok = texto[..i].chars().next_back().is_none_or(|a| !ident(a) && a != '.');
        if antes_ok && ident(c) {
            let fim = texto[i..].find(|x: char| !ident(x)).map_or(texto.len(), |f| i + f);
            let palavra = &texto[i..fim];
            match trocas.iter().find(|(antigo, _)| antigo == palavra) {
                Some((_, novo)) => saida.push_str(novo),
                None => saida.push_str(palavra),
            }
            i = fim;
            continue;
        }
        let tam = c.len_utf8();
        saida.push_str(&texto[i..i + tam]);
        i += tam;
    }
    saida
}

/// Duplica a peça logo depois dela, no mesmo pai, com ids novos (as
/// referências de dentro da cópia acompanham). Devolve a chave da cópia
/// (a da original quando ela não tem id).
pub fn duplicar_em(estado: &mut EstadoCanvas, chave: &str) -> Result<String, String> {
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let (pai, pos) = filho_livre(&doc, obj)?;
    let mut usados = Vec::new();
    let trocas: Vec<(String, String)> = ids_da_subarvore(&doc, obj)
        .into_iter()
        .map(|id| {
            let base = id.trim_end_matches(|c: char| c.is_ascii_digit());
            let novo = proximo_id_reservado(&doc, &mut usados, if base.is_empty() { &id } else { base });
            (id, novo)
        })
        .collect();
    let id_copia = doc.objeto(obj).id.as_ref().and_then(|id| trocas.iter().find(|(a, _)| a == id)).map(|(_, n)| n.clone());
    let op = EditOp::InsertObject {
        parent: doc.referencia(pai),
        index: pos + 1,
        snippet: trocar_ids(&bloco_relativo(&doc, obj), &trocas),
    };
    aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    Ok(id_copia
        .and_then(|id| estado.todos.iter().find(|i| i.id.as_deref() == Some(&id)).map(|i| i.chave.clone()))
        .unwrap_or_else(|| chave.to_string()))
}

/// Envolve a peça num Column, Row ou Item, que toma o lugar dela: o
/// contêiner leva a largura/altura que dependiam do pai e as âncoras; a
/// peça vai para dentro. Um passo só do desfazer. Devolve a chave do
/// contêiner.
pub fn envolver_em(estado: &mut EstadoCanvas, chave: &str, tipo: &str) -> Result<String, String> {
    use ustudio_core::qml_source::EditOp;
    if !matches!(tipo, "Column" | "Row" | "Item") {
        return Err(format!("envolver só em Column, Row ou Item (não {tipo})"));
    }
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let (pai, pos) = filho_livre(&doc, obj)?;
    let id_novo = ustudio_core::qml_source::proximo_id(&doc, &tipo.to_lowercase());
    let objeto = doc.objeto(obj);
    let ref_obj = doc.referencia(obj);
    // O que passa para o contêiner: tamanho que depende do pai (copiado) e
    // as âncoras (movidas: dentro de Column/Row não valem).
    let tamanho: Vec<(String, String)> = objeto
        .props
        .iter()
        .filter(|p| matches!(p.name.as_str(), "width" | "height") && p.text.contains("parent."))
        .map(|p| (p.name.clone(), p.text.trim().to_string()))
        .collect();
    let ancoras: Vec<(String, String)> = objeto
        .props
        .iter()
        .filter(|p| p.name.starts_with("anchors."))
        .map(|p| (p.name.clone(), p.text.trim().to_string()))
        .collect();
    let bloco_ancoras = bloco_de(&doc, obj, "anchors");
    // Peça esticada pelas âncoras continua ocupando o contêiner no mesmo
    // eixo; o Item, num eixo sem âncora que o defina, mede pelo conteúdo
    // (sem isso a peça media pelo contêiner e o contêiner por ela: zero).
    let nomes: Vec<String> = props_com_ancoras(&doc, obj).into_iter().map(|(n, _)| n).collect();
    let tem = |n: &str| nomes.iter().any(|x| x == n);
    let esticado_h = tem("anchors.fill") || (tem("anchors.left") && tem("anchors.right"));
    let esticado_v = tem("anchors.fill") || (tem("anchors.top") && tem("anchors.bottom"));
    let tem_prop = |n: &str| objeto.props.iter().any(|p| p.name == n);
    let mut do_conteiner: Vec<(String, String)> = Vec::new();
    if tipo == "Item" && !esticado_h && !tem_prop("width") {
        do_conteiner.push(("width".into(), "childrenRect.width".into()));
    }
    if tipo == "Item" && !esticado_v && !tem_prop("height") {
        do_conteiner.push(("height".into(), "childrenRect.height".into()));
    }
    // 1) Tira as âncoras da peça (e a estica no contêiner, se era esticada).
    let mut texto = doc.text.clone();
    let mut ops: Vec<EditOp> = ancoras
        .iter()
        .map(|(n, _)| EditOp::RemoveProperty { obj: ref_obj.clone(), name: n.clone() })
        .collect();
    if let Some(b) = bloco_ancoras {
        ops.push(EditOp::DeleteObject { obj: doc.referencia(b) });
    }
    for (eixo, medida, esticado) in [("width", "parent.width", esticado_h), ("height", "parent.height", esticado_v)] {
        if esticado && !tem_prop(eixo) {
            ops.push(EditOp::SetProperty { obj: ref_obj.clone(), name: eixo.into(), value: medida.into() });
        }
    }
    for op in &ops {
        let d = parse(&alvo.caminho, &texto).map_err(|e| format!("envolver: {e}"))?;
        texto = ustudio_core::qml_source::apply(&d, op)
            .and_then(|p| p.aplicar(&texto))
            .map_err(|e| format!("envolver: {e}"))?;
    }
    // 2) Monta o contêiner com a peça (já sem âncoras) dentro.
    // Tirar propriedades e o bloco de âncoras (que vem depois da peça)
    // não muda o índice da peça nem o do pai.
    let d1 = parse(&alvo.caminho, &texto).map_err(|e| format!("envolver: {e}"))?;
    let obj1 = obj;
    // Recuo relativo: o `InsertObject` põe no recuo dos irmãos.
    let p = passo_de(&d1.objeto(obj1).indent);
    let dentro = |l: &str| if l.trim().is_empty() { String::new() } else { format!("{p}{l}") };
    let mut linhas = vec![format!("{tipo} {{"), format!("{p}id: {id_novo}")];
    for (n, v) in do_conteiner.iter().chain(&tamanho).chain(&ancoras) {
        linhas.push(format!("{p}{n}: {v}"));
    }
    if let Some(b) = bloco_ancoras {
        linhas.extend(bloco_relativo(&doc, b).lines().map(dentro));
    }
    linhas.push(String::new());
    linhas.extend(bloco_relativo(&d1, obj1).lines().map(dentro));
    linhas.push("}".to_string());
    // 3) Põe o contêiner no lugar e tira a peça de fora.
    let inserir = EditOp::InsertObject { parent: d1.referencia(pai), index: pos, snippet: linhas.join("\n") };
    texto = ustudio_core::qml_source::apply(&d1, &inserir)
        .and_then(|p| p.aplicar(&texto))
        .map_err(|e| format!("envolver: {e}"))?;
    let d2 = parse(&alvo.caminho, &texto).map_err(|e| format!("envolver: {e}"))?;
    // O pai vem antes do que entrou: o índice dele não muda.
    let original = *d2.objeto(pai).children.get(pos + 1).ok_or("envolver: peça sumiu")?;
    // Pela posição: o id da peça está duas vezes agora (cópia e original).
    let tirar = EditOp::DeleteObject { obj: d2.caminho(original) };
    texto = ustudio_core::qml_source::apply(&d2, &tirar)
        .and_then(|p| p.aplicar(&texto))
        .map_err(|e| format!("envolver: {e}"))?;
    registrar(estado, &alvo.caminho, &texto)?;
    Ok(estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some(&id_novo))
        .map(|i| i.chave.clone())
        .unwrap_or_else(|| chave.to_string()))
}

/// O bloco QML da peça como está no arquivo, sem o recuo de fora
/// (Copiar QML do menu do componente).
pub fn trecho_em(estado: &EstadoCanvas, chave: &str) -> Result<String, String> {
    let (_, doc, obj) = alvo_por_chave(estado, chave)?;
    Ok(bloco_relativo(&doc, obj))
}

/// Duplica pelo `PRONTO` (`"ok|chave"` ou `"erro: …"`).
pub fn duplicar(chave: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match duplicar_em(&mut guarda, chave) {
        Ok(nova) => format!("ok|{nova}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Envolve pelo `PRONTO` (`"ok|chave"` ou `"erro: …"`).
pub fn envolver(chave: &str, tipo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match envolver_em(&mut guarda, chave, tipo) {
        Ok(nova) => format!("ok|{nova}"),
        Err(e) => format!("erro: {e}"),
    }
}

/// Trecho pelo `PRONTO` (o QML, ou `"erro: …"`).
pub fn trecho(chave: &str) -> String {
    let guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    trecho_em(&guarda, chave).unwrap_or_else(|e| format!("erro: {e}"))
}

/// Exclui pelo `PRONTO` (`"ok"` ou `"erro: …"`).
pub fn excluir(chave: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match excluir_em(&mut guarda, chave) {
        Ok(()) => "ok".to_string(),
        Err(e) => format!("erro: {e}"),
    }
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
    if sinal.is_empty() {
        return Err("sinal vazio".to_string());
    }
    let codigo = codigo_navegar(destino)?;
    completar_handler(estado, chave, sinal, codigo)
}

/// Acrescenta `codigo` ao handler do sinal (cria se não houver); a linha já
/// presente não grava de novo. Devolve a chave e o rótulo.
fn completar_handler(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    codigo: String,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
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

/// Código de uma ação de função (T3.5): `url` abre no navegador do sistema,
/// `estado` troca o `state` da raiz da página, `js` é o código como veio.
fn codigo_acao(raiz: Option<&str>, tipo: &str, valor: &str) -> Result<String, String> {
    let valor = valor.trim();
    match tipo {
        "url" => {
            if valor.contains('"') || valor.contains('\\') {
                return Err("endereço com aspas ou barra invertida".to_string());
            }
            if !["http://", "https://", "mailto:", "tel:"].iter().any(|p| valor.starts_with(p)) {
                return Err(format!("endereço precisa começar com http://, https://, mailto: ou tel: ({valor})"));
            }
            Ok(format!("Qt.openUrlExternally(\"{valor}\")"))
        }
        "estado" => {
            if valor.is_empty() {
                return Err("nome do estado vazio".to_string());
            }
            if valor.contains('"') || valor.contains('\\') || valor.contains('\n') {
                return Err("nome do estado com aspas ou quebra de linha".to_string());
            }
            let raiz = raiz.ok_or("dê um id à raiz da página para trocar o estado dela")?;
            Ok(format!("{raiz}.state = \"{valor}\""))
        }
        "js" => {
            if valor.is_empty() {
                return Err("código vazio".to_string());
            }
            let teste = format!("Item {{\n    Component.onCompleted: {{\n{valor}\n    }}\n}}\n");
            ustudio_core::qml_source::parse(Path::new("acao.qml"), &teste)
                .map_err(|e| format!("erro de sintaxe no JavaScript: {e}"))?;
            Ok(valor.to_string())
        }
        _ => Err(format!("ação desconhecida (url|estado|js): {tipo}")),
    }
}

/// Abrir URL, Definir estado ou JavaScript livre no handler do sinal (T3.5).
pub fn acao_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    tipo: &str,
    valor: &str,
) -> Result<(String, String), String> {
    if sinal.is_empty() {
        return Err("sinal vazio".to_string());
    }
    let (_, doc, _) = alvo_por_chave(estado, chave)?;
    let raiz = doc.objects.first().and_then(|o| o.id.clone());
    let codigo = codigo_acao(raiz.as_deref(), tipo, valor)?;
    completar_handler(estado, chave, sinal, codigo)
}

/// Ação pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn acao(chave: &str, sinal: &str, tipo: &str, valor: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match acao_em(&mut guarda, chave, sinal, tipo, valor) {
        Ok((chave, rotulo)) => format!("ok|{chave}|{rotulo}"),
        Err(e) => format!("erro: {e}"),
    }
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
    if sinal.is_empty() {
        return Err("sinal vazio".to_string());
    }
    let codigo = codigo_dialogo(id_dialogo, metodo)?;
    let (_, doc, obj) = alvo_por_chave(estado, chave_origem)?;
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
    completar_handler(estado, chave_origem, sinal, codigo)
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
    nome_sem_uso(estado, &arquivo)?;
    let caminho = estado.origem.join("pages").join(&arquivo);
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
fn duplicar_arquivo_em(estado: &mut EstadoCanvas, pasta: &str, nome: &str) -> Result<String, String> {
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

/// Renomeia o componente e cada uso dele (`Antigo {` vira `Novo {` nas
/// páginas e nos outros componentes). Fora do desfazer, como renomear página.
pub fn renomear_componente_em(
    estado: &mut EstadoCanvas,
    antigo: &str,
    novo: &str,
) -> Result<String, String> {
    travado(estado)?;
    let de = normalizar_pagina(antigo)?;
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
                estado
                    .sessao
                    .substituir(&caminho, &saida)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    let destino = dir.join(&para);
    std::fs::rename(&origem, &destino).map_err(|e| format!("renomear: {e}"))?;
    estado.sessao.renomear(&origem, &destino);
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
    let arquivo = normalizar_pagina(nome)?;
    let alvo = format!("\"{arquivo}\"");
    let pasta = estado.origem.join("pages");
    let mut paginas: Vec<String> = std::fs::read_dir(&pasta)
        .map_err(|e| format!("páginas: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
        .filter(|n| n.ends_with(".qml") && *n != arquivo)
        .collect();
    paginas.sort();
    Ok(paginas
        .into_iter()
        .filter(|p| {
            std::fs::read_to_string(pasta.join(p))
                .is_ok_and(|t| t.lines().any(|l| l.contains("push(") && l.contains(alvo.as_str())))
        })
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
fn nome_sem_uso(estado: &EstadoCanvas, arquivo: &str) -> Result<(), String> {
    for pasta in ["pages", "components"] {
        if estado.origem.join(pasta).join(arquivo).exists() {
            return Err(format!("já existe em qml/{pasta}: {arquivo}"));
        }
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
    let arquivo = normalizar_pagina(nome)?;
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
    let arquivo = normalizar_pagina(nome)?;
    let caminho = estado.origem.join("components").join(&arquivo);
    if !caminho.is_file() {
        return Err(format!("componente fora de qml/components: {arquivo}"));
    }
    estado.sessao.apagar(&caminho).map_err(|e| e.to_string())?;
    if estado.pagina == format!("qml/components/{arquivo}") {
        let raiz = estado.origem.parent().ok_or("sem raiz do projeto")?;
        let projeto = crate::projeto::abrir(raiz).map_err(|e| format!("projeto: {e}"))?;
        let mut paginas = projeto.paginas.clone();
        paginas.sort();
        let volta = projeto
            .home
            .or_else(|| paginas.first().cloned())
            .ok_or("projeto sem páginas")?;
        estado.pagina = format!("qml/pages/{volta}");
    }
    reestagiar(estado)?;
    Ok(estado.pagina.rsplit('/').next().unwrap_or_default().to_string())
}

/// As páginas e componentes que usam este (`Nome {`): o aviso antes de apagar.
pub fn quem_usa_em(estado: &EstadoCanvas, nome: &str) -> Result<Vec<String>, String> {
    let arquivo = normalizar_pagina(nome)?;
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
fn apontar_main(estado: &mut EstadoCanvas, so_se: Option<&str>, para: &str) -> Result<bool, String> {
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
    nome_sem_uso(estado, &para)?;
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
            n == "clickable.yaml"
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
fn arquivo_do_projeto(estado: &EstadoCanvas, rel: &str) -> Result<PathBuf, String> {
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
pub(crate) mod tests;
