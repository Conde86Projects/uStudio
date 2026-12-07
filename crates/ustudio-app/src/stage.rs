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
    instrumentar_com_dica, marcavel, parse, rotulo, ItemInstrumentado, QmlDocument,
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
            criar_privada(&base, std::process::id())
        })
        .clone()
}

/// Cria `<base>/ustudio-<pid>` só para o dono (0700): em `/tmp` (sem
/// `XDG_RUNTIME_DIR`) outro usuário não pode ter criado a pasta antes nem
/// trocar o `Host.qml` que o motor QML vai carregar. Sobra nossa do mesmo
/// pid (pid reaproveitado) vale e é apertada; link ou pasta de outro dono
/// leva para `ustudio-<pid>-1`, `-2`…
pub(crate) fn criar_privada(base: &Path, pid: u32) -> PathBuf {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let meu_uid = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
    for n in 0..20 {
        let nome = if n == 0 { format!("ustudio-{pid}") } else { format!("ustudio-{pid}-{n}") };
        let pasta = base.join(nome);
        match std::fs::DirBuilder::new().mode(0o700).create(&pasta) {
            Ok(()) => return pasta,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let minha = std::fs::symlink_metadata(&pasta)
                    .is_ok_and(|m| m.is_dir() && Some(m.uid()) == meu_uid);
                if minha {
                    let _ = std::fs::set_permissions(&pasta, std::fs::Permissions::from_mode(0o700));
                    return pasta;
                }
            }
            Err(_) => break,
        }
    }
    // Último recurso: como era antes (o staging acusa se não der para gravar).
    base.join(format!("ustudio-{pid}"))
}

/// Apaga as pastas `ustudio-<pid>[-n]` de processos que já não existem (app
/// fechado à força, travado, ou uma rodada de testes): a pasta mora na RAM.
pub(crate) fn limpar_mortas(base: &Path) {
    // Sem /proc não dá para saber quem está vivo: não apaga nada.
    if !Path::new("/proc/self").exists() {
        return;
    }
    for entrada in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let nome = entrada.file_name().to_string_lossy().into_owned();
        let Some(resto) = nome.strip_prefix("ustudio-") else { continue };
        // `ustudio-<pid>` ou `ustudio-<pid>-<n>` (nome alternativo).
        let pid = resto.split('-').next().unwrap_or("");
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
    crate::projeto::raiz_de(origem).and_then(|r| r.file_name().map(|n| n.to_string_lossy().into_owned()))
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
    previa::limpar();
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
        previa::limpar();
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
            // A versão é da janela, não do projeto: continua da atual para
            // a URL do canvas nunca repetir (a tela só recarrega se mudar).
            novo.versao = novo.versao.max(estado.versao);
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
            versao: estado.versao,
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
/// Arquivo de uma página existente, em qualquer pasta dos QML (estrutura livre, #16).
pub(crate) fn arquivo_da_pagina(estado: &EstadoCanvas, nome: &str) -> Result<PathBuf, String> {
    let nome = com_qml(nome);
    crate::projeto::caminho_pagina(&estado.origem, &nome).ok_or_else(|| format!("página não encontrada: {nome}"))
}

/// `Sobre` → `Sobre.qml` (o painel e a CLI mandam com ou sem a extensão).
pub(crate) fn com_qml(nome: &str) -> String {
    if nome.ends_with(".qml") { nome.to_string() } else { format!("{nome}.qml") }
}

/// A rota (`qml/<caminho>`) da página `nome` sob a pasta dos QML `qml`.
pub fn rota_pagina(qml: &Path, nome: &str) -> Option<String> {
    let arquivo = crate::projeto::caminho_pagina(qml, nome)?;
    Some(format!("qml/{}", arquivo.strip_prefix(qml).unwrap_or(&arquivo).display()))
}

/// O `estado.pagina` (relativo à versão, `qml/<caminho>`) de um arquivo da origem.
pub(crate) fn rota_de(estado: &EstadoCanvas, arquivo: &Path) -> String {
    format!("qml/{}", arquivo.strip_prefix(&estado.origem).unwrap_or(arquivo).display())
}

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
    let nome = nome_chave(estado, &caminho)?;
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

/// Busca global no estado local (as páginas do projeto, em qualquer pasta, T38).
///
/// Casa por id, tipo, texto visível, cor, nome de página e função; o
/// primeiro motivo na ordem acima vale. Página quebrada é pulada (a
/// trava do T34 já avisa). No máximo 50 achados.
pub fn busca_em(estado: &EstadoCanvas, consulta: &str) -> Vec<Achado> {
    let pedaco = consulta.trim().to_lowercase();
    if pedaco.is_empty() {
        return Vec::new();
    }
    let mut saidas = Vec::new();
    for (pagina, rel) in crate::projeto::paginas_em(&estado.origem) {
        let caminho = estado.origem.join(rel);
        if saidas.len() >= 50 {
            break;
        }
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
                chave: format!("us:{}#{n}", nome_chave(estado, &caminho).unwrap_or_else(|_| pagina.clone())),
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
    let nome = nome_chave(estado, &caminho)?;
    let ignorados = crate::projeto::raiz_de(&estado.origem).and_then(|raiz| crate::projeto::abrir(&raiz).ok())
        .map(|p| p.ignorar)
        .unwrap_or_default();
    let destaques = crate::projeto::raiz_de(&estado.origem).map(|r| ustudio_core::destacar::ler(&r))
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
    let nome = nome_chave(estado, &caminho)?;
    let destaques = crate::projeto::raiz_de(&estado.origem).map(|r| ustudio_core::destacar::ler(&r))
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
    let estado = PRONTO.get().and_then(|m| m.lock().ok())?;
    if let Some((objeto, barra, indice)) = rotas::separar_acao(chave) {
        // Action do cabeçalho: `texto · Action · Arq.qml:linha` (a linha é a do cabeçalho).
        let local = estado.mapa.get(objeto)?.rsplit(" · ").next()?.to_string();
        let (_, doc, obj) = alvo_por_chave(&estado, objeto).ok()?;
        let acoes = rotas::acoes_da_barra(&doc, obj, barra).ok()?;
        let texto = acoes.get(indice)?.split('|').nth(1)?.to_string();
        return Some(format!("{texto} · Action · {local}"));
    }
    estado.mapa.get(chave).cloned()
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
    espelhar_dir(&estado.origem, &versao_qml)?;
    // `assets/` ao lado de `qml/`, como no projeto: `../../assets/x.png`
    // abre no canvas. Link, não cópia (mídia grande a cada edição).
    let assets = crate::projeto::raiz_de(&estado.origem).and_then(|r| r.join("assets").canonicalize().ok());
    if let Some(assets) = assets.filter(|a| a.is_dir()) {
        std::os::unix::fs::symlink(&assets, versao_dir.join("assets"))
            .map_err(|e| format!("assets no canvas: {e}"))?;
    }
    let pagina = estado.pagina.clone();

    let mut arquivos = coletar_qml(&versao_qml)?;
    arquivos.sort();
    // Mesmo nome em pastas diferentes (gitlab #10): o de `qml/pages` (senão
    // o primeiro em ordem) fica com a chave de sempre, `us:Nome.qml#n`, que
    // é a gravada no designer.json; os outros levam o caminho na chave.
    let paginas_dir = versao_qml.join("pages");
    let mut dono: HashMap<String, &PathBuf> = HashMap::new();
    // Depois de `pages/`, o mais raso (a mesma regra do `paginas_em`).
    let mut por_nivel: Vec<&PathBuf> = arquivos.iter().collect();
    por_nivel.sort_by_key(|c| (c.components().count(), c.to_path_buf()));
    for caminho in arquivos
        .iter()
        .filter(|c| c.starts_with(&paginas_dir))
        .chain(por_nivel)
    {
        dono.entry(nome_arquivo(caminho)?).or_insert(caminho);
    }
    let mut mapa: HashMap<String, String> = HashMap::new();
    let mut alvos: HashMap<String, Alvo> = HashMap::new();
    let mut todos: Vec<ItemInstrumentado> = Vec::new();
    for caminho in &arquivos {
        let texto = std::fs::read_to_string(caminho).map_err(|e| format!("ler: {e}"))?;
        let nome = nome_arquivo(caminho)?;
        // O alvo real sai da raiz qml (a origem JÁ é a pasta qml).
        let relativo = caminho
            .strip_prefix(&versao_qml)
            .map_err(|_| "fora da versão")?
            .to_string_lossy()
            .into_owned();
        let na_chave = if dono.get(&nome) == Some(&caminho) { nome.as_str() } else { relativo.as_str() };
        let com_previa = previa::texto_com_previa(caminho, &nome, &texto);
        let texto = com_previa.clone().unwrap_or(texto);
        let doc = parse(caminho, &texto).map_err(|e| format!("parse {nome}: {e}"))?;
        let mut inst = instrumentar_com_dica(&doc, na_chave, Some(&crate::localidade::tr("solte aqui")))
            .map_err(|e| format!("instrumentar {nome}: {e}"))?;
        if com_previa.is_some() {
            // Para o resto do uStudio o objeto continua sendo o Dialog.
            for item in inst.itens.iter_mut().filter(|i| i.tipo == "DialogoVivo") {
                item.tipo = "Dialog".to_string();
            }
            previa::gravar_componente(caminho.parent().ok_or("página sem pasta")?)?;
        }
        std::fs::write(caminho, &inst.texto).map_err(|e| format!("gravar {nome}: {e}"))?;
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
    if let Ok(mut t) = TEMA_BASE.lock() {
        *t = base.clone();
    }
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
/// Nome que as chaves `us:<nome>#n` do arquivo usam: o do arquivo, ou o
/// caminho a partir de `qml/` quando outro arquivo já tem o mesmo nome.
/// Quem monta chave a partir de um arquivo passa por aqui.
pub(crate) fn nome_chave(estado: &EstadoCanvas, caminho: &Path) -> Result<String, String> {
    match estado.alvos.iter().find(|(_, alvo)| alvo.caminho == caminho) {
        Some((chave, _)) => {
            let sem_prefixo = chave.strip_prefix("us:").unwrap_or(chave);
            Ok(sem_prefixo.rsplit_once('#').map_or(sem_prefixo, |(nome, _)| nome).to_string())
        }
        None => nome_arquivo(caminho),
    }
}

pub(crate) fn nome_arquivo(caminho: &Path) -> Result<String, String> {
    caminho
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("nome inválido: {}", caminho.display()))
}

/// `caminho` é um atalho para a pasta `dentro` ou para uma acima dela? Entrar
/// nele giraria em círculo ("Too many levels of symbolic links").
fn volta_para_cima(caminho: &Path, dentro: &Path) -> bool {
    match (std::fs::canonicalize(caminho), std::fs::canonicalize(dentro)) {
        (Ok(alvo), Ok(aqui)) => aqui.starts_with(&alvo),
        _ => false,
    }
}

/// Todos os `.qml` sob a pasta (o resto — `qmldir`, imagens — copia sem tocar), pelo
/// percurso único do núcleo: sem `.git`, `build`, `tests`, `node_modules`.
pub(crate) fn coletar_qml(raiz: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::read_dir(raiz).map_err(|e| format!("listar: {e}"))?;
    Ok(crate::projeto::qml_sob(raiz))
}

/// Monta a árvore do staging: `.qml`, `.js` e `qmldir` são copiados (os
/// `.qml` são instrumentados depois, e o original nunca pode ser tocado);
/// todo o resto (imagem, fonte, áudio, vídeo, dados, plugin) vira link para o
/// arquivo do projeto, como já é o `assets/`. A pasta mora na RAM: mídia
/// grande em `qml/` era copiada inteira, duas vezes, a cada edição.
/// Nada grava num arquivo ligado: só o instrumentador grava, e só em `.qml`.
fn espelhar_dir(origem: &Path, destino: &Path) -> Result<(), String> {
    std::fs::create_dir_all(destino).map_err(|e| format!("criar: {e}"))?;
    let entradas = std::fs::read_dir(origem).map_err(|e| format!("listar {origem:?}: {e}"))?;
    for entrada in entradas {
        let caminho = entrada.map_err(|e| format!("listar: {e}"))?.path();
        let nome = caminho.file_name().ok_or("nome inválido")?;
        let alvo = destino.join(nome);
        // As mesmas pastas de fora do percurso dos `.qml`: sem `.git` nem `build` no espelho.
        if caminho.is_dir() && crate::projeto::pasta_de_fora(&nome.to_string_lossy()) {
            continue;
        }
        if caminho.is_dir() && !volta_para_cima(&caminho, origem) {
            espelhar_dir(&caminho, &alvo)?;
            continue;
        }
        let codigo = nome == "qmldir"
            || matches!(
                caminho.extension().and_then(|e| e.to_str()),
                Some("qml" | "js" | "mjs")
            );
        if codigo {
            std::fs::copy(&caminho, &alvo).map_err(|e| format!("copiar: {e}"))?;
        } else {
            // Alvo absoluto: o link vive em outra pasta.
            let real = std::fs::canonicalize(&caminho).map_err(|e| format!("ligar: {e}"))?;
            std::os::unix::fs::symlink(real, &alvo).map_err(|e| format!("ligar: {e}"))?;
        }
    }
    Ok(())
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
            if (!raiz.paginaOk && raiz.motivo === "") raiz.motivo = @T_NAO_MONTOU@;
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
            text: @T_TITULO@
            textSize: Label.Large
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            // Só os conhecidos: de módulo desconhecido não dá para garantir o aparelho.
            readonly property var conhecidos: raiz.faltam.filter(function (m) { return raiz.pacotes[m]; })
            visible: conhecidos.length > 0
            text: (conhecidos.length > 1 ? @T_USA_VARIOS@ : @T_USA_UM@).arg(conhecidos.join(@T_E@))
            color: theme.palette.normal.baseText
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            visible: raiz.desconhecidos.length > 0
            text: @T_DESCONHECIDO@.arg(raiz.desconhecidos.join(@T_E@))
            color: theme.palette.normal.baseText
            textSize: Label.Small
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
        Label {
            width: parent.width
            visible: raiz.faltam.length > raiz.desconhecidos.length
            text: @T_INSTALE@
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
            text: @T_NOME_ANTIGO@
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
    // Textos do aviso no idioma da interface (literal JavaScript).
    let t = |texto: &str| format!("{:?}", crate::localidade::tr(texto));
    let host = host
        .replace("@T_NAO_MONTOU@", &t("a página não montou"))
        .replace("@T_TITULO@", &t("Esta página não aparece no canvas"))
        .replace("@T_USA_UM@", &t("Ela usa %1, que não está instalado neste computador. No aparelho funciona normalmente."))
        .replace("@T_USA_VARIOS@", &t("Ela usa %1, que não estão instalados neste computador. No aparelho funciona normalmente."))
        .replace("@T_E@", &t(" e "))
        .replace("@T_DESCONHECIDO@", &t("%1: confira se o nome do módulo está certo; o uStudio não conhece um pacote que o instale."))
        .replace("@T_INSTALE@", &t("Para ver aqui, instale:"))
        .replace(
            "@T_NOME_ANTIGO@",
            &t("Ela importa Ubuntu.Components, o nome antigo do toolkit. No Ubuntu Touch atual o certo é Lomiri.Components: troque a linha do import no código."),
        );
    std::fs::write(destino.join("Host.qml"), host).map_err(|e| format!("gravar Host: {e}"))?;
    Ok(())
}

#[cfg(test)]
pub(crate) use ustudio_core::catalog::{catalogo_de, CATALOGO};

/// Pasta do catálogo em uso (uma vez por processo): ver [`ustudio_core::catalog::catalogo_de`].
pub fn catalogo() -> PathBuf {
    static PASTA: OnceLock<PathBuf> = OnceLock::new();
    PASTA.get_or_init(ustudio_core::catalog::pasta_do_catalogo).clone()
}

/// Ficha da paleta (T3.3): `"descricao|doc|rótulos"` com as quatro primeiras
/// propriedades; `""` para tipo fora do catálogo.
pub fn ficha(tipo: &str) -> String {
    let Ok(cat) = ustudio_core::catalog::Catalogo::carregar(&catalogo()) else {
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

/// Uso de `AppVars.x` numa página sem o import do singleton: grava a edição **e** o import num
/// passo só do Desfazer e devolve `true`. `false` = nada a fazer aqui (a edição segue o caminho normal).
fn grava_com_import_do_app(estado: &mut EstadoCanvas, alvo: &Alvo, op: &ustudio_core::qml_source::EditOp) -> Result<bool, String> {
    if !format!("{op:?}").contains("AppVars.") {
        return Ok(false);
    }
    let texto = std::fs::read_to_string(&alvo.caminho).map_err(|e| format!("ler: {e}"))?;
    let Some(import) = appvars::import_do_app(estado, &alvo.caminho, &texto) else { return Ok(false) };
    let doc = parse(&alvo.caminho, &texto).map_err(|e| format!("parse: {e}"))?;
    let mut novo = ustudio_core::qml_source::apply(&doc, op)
        .and_then(|p| p.aplicar(&texto))
        .map_err(|e| format!("editar: {e}"))?;
    novo.insert_str(import.0, &import.2);
    registrar(estado, &alvo.caminho, &novo)?;
    Ok(true)
}

/// Edita pela sessão (trava, pilha por arquivo e hash ficam lá) e reestagia.
fn aplicar_e_gravar(
    estado: &mut EstadoCanvas,
    alvo: &Alvo,
    _doc: &QmlDocument,
    op: &ustudio_core::qml_source::EditOp,
) -> Result<(), String> {
    if grava_com_import_do_app(estado, alvo, op)? {
        return Ok(());
    }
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
    if grava_com_import_do_app(estado, alvo, op)? {
        return Ok(());
    }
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
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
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
    if let Some(raiz) = crate::projeto::raiz_de(&estado.origem).as_deref() {
        if let Some(fw) = crate::projeto::ler_framework(raiz) {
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
        && (matches!(tipo_pai, "Column" | "Row" | "Grid" | "Flow") || painel::LAYOUTS.contains(&tipo_pai))
    {
        return Err(format!("{componente} não entra em {tipo_pai}: solte na página"));
    }
    Ok(())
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

mod geradores;
mod codigo;
mod dados;
mod midia;
mod linha;
mod paginas;
mod previa;
mod painel;
mod rotas;
mod tema;
mod appvars;
mod variaveis;

pub use codigo::*;
pub use dados::*;
pub use midia::*;
pub use linha::alinhar_linha_em;
pub use paginas::*;
pub use previa::*;
pub use painel::*;
pub use rotas::*;
pub use tema::*;
pub use variaveis::*;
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

/// Tema do app (`Ambiance` ou `SuruDark`) visto pela última montagem do staging.
/// O `ThemeSettings` de uma peça leva o nome explícito dele: com
/// `name: parentTheme.name`, duas peças com paleta na mesma página fazem a
/// primeira perder a cor (visto no Lomiri 24.04 do snap).
static TEMA_BASE: Mutex<String> = Mutex::new(String::new());

fn tema_do_app() -> String {
    TEMA_BASE.lock().ok().map(|t| t.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| "Ambiance".to_string())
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
        .and_then(|p| sem_aspas(&p.text).rsplit('.').next().map(str::to_string))
        // O nome do tema do app escrito por nós não é escolha da peça: segue o app.
        .filter(|t| *t != tema_do_app());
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
            let nome_tema = format!("\"Lomiri.Components.Themes.{}\"", tema.clone().unwrap_or_else(tema_do_app));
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
    let mut novo = ustudio_core::qml_source::apply(&doc, &op)
        .and_then(|p| p.aplicar(&doc.text))
        .map_err(|e| format!("tema: {e}"))?;
    // As outras peças da página ainda com `parentTheme.name` (de versões
    // antigas) passam ao nome explícito no mesmo passo do Desfazer.
    novo = novo.replace("name: parentTheme.name", &format!("name: \"Lomiri.Components.Themes.{}\"", tema_do_app()));
    if let Some((pos, _, linha)) = import {
        novo.insert_str(pos, &linha);
    }
    registrar(estado, &alvo.caminho, &novo)?;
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
    if nome == "alinharFilhos" {
        return alinhar_linha_em(estado, chave, texto.trim());
    }
    if nome == "theme" || nome == COR_AJUDA {
        return gravar_tema_em(estado, chave, nome, Some(texto));
    }
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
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
    } else if matches!(nome, "Layout.fillWidth" | "Layout.fillHeight") {
        "bool".to_string()
    } else if nome == "Layout.alignment" {
        "nome".to_string()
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
    // Fundo novo num Campo/Área de texto: o texto nunca some. Sem cor de texto
    // (o tema escuro pinta de branco) ou com uma ilegível sobre o fundo, grava
    // preto ou branco, o que contrastar mais. Só vale para fundo literal.
    if nome == "StyleHints.backgroundColor" && matches!(tipo_objeto.as_str(), "TextField" | "TextArea") {
        let atual = doc.objeto(obj).props.iter().find(|p| p.name == "color").map(|p| p.text.trim().to_string());
        if let Some(nova) = cor_que_legibiliza(texto, atual.as_deref()) {
            definir_em(estado, chave, "color", &format!("\"{nova}\""))?;
        }
    }
    let rotulo = estado
        .mapa
        .get(chave)
        .cloned()
        .ok_or("definido sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// Luminância relativa (WCAG) de `#RRGGBB`, com ou sem aspas; `None` se não
/// for literal. shortcut: `#RRGGBBAA` ignorado (não se sabe sobre o que o
/// fundo transparente é pintado), tratar quando houver fundo com alfa.
fn luminancia_hex(texto: &str) -> Option<f64> {
    let limpo = sem_aspas(texto);
    let corpo = limpo.trim().strip_prefix('#')?;
    if corpo.len() != 6 || !corpo.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let canal = |i: usize| {
        let v = f64::from(u8::from_str_radix(&corpo[i..i + 2], 16).ok()?) / 255.0;
        Some(if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) })
    };
    Some(0.2126 * canal(0)? + 0.7152 * canal(2)? + 0.0722 * canal(4)?)
}

fn contraste(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Cor de texto a gravar para o texto continuar legível sobre `fundo`
/// (`"#000000"` ou `"#ffffff"`), ou `None` quando não é preciso mexer: o
/// fundo não é literal, ou a cor atual já contrasta (≥ 3:1) ou é uma
/// expressão (não dá para saber o valor).
fn cor_que_legibiliza(fundo: &str, atual: Option<&str>) -> Option<&'static str> {
    let lum_fundo = luminancia_hex(fundo)?;
    if let Some(atual) = atual {
        if luminancia_hex(atual).is_none_or(|lum| contraste(lum_fundo, lum) >= 3.0) {
            return None;
        }
    }
    Some(if contraste(lum_fundo, 0.0) >= contraste(lum_fundo, 1.0) { "#000000" } else { "#ffffff" })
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
    if nome == "alinharFilhos" {
        return alinhar_linha_em(estado, chave, "Esquerda");
    }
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
    let tipo = doc.objeto(obj).type_name.clone();
    // O corpo pronto do sinal (quando há) ou a leitura dos parâmetros que o
    // catálogo declara (`console.log(point.x, point.y)`), como no gesto.
    let corpo = doc
        .objeto(obj)
        .id
        .clone()
        .and_then(|id| codigo_sinal(&tipo, sinal, &id))
        .or_else(|| {
            let cat = Catalogo::carregar(&catalogo()).ok()?;
            let (nome, campos) = cat.parametro_de(&tipo, sinal)?;
            let usos: Vec<String> = campos.iter().map(|c| format!("{nome}.{c}")).collect();
            Some(format!("console.log({})", usos.join(", ")))
        });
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
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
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
    // `trocar:X.qml`: tira a página atual e empilha a outra (o Lomiri não tem `replace`).
    if let Some(pagina) = destino.strip_prefix("trocar:") {
        let push = codigo_navegar(pagina)?;
        if push == "pageStack.pop()" || pagina.starts_with("trocar:") {
            return Err(format!("troca sem página: {destino}"));
        }
        return Ok(format!("pageStack.pop(); {push}"));
    }
    // Com pasta relativa (`../alarm/Dois.qml`, páginas em pastas diferentes, #16).
    let (pasta, arquivo) = destino.rsplit_once('/').unwrap_or(("", destino));
    let pasta_ok = pasta.split('/').all(|s| {
        s == ".." || (!s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
    });
    if !pasta.is_empty() && !pasta_ok {
        return Err(format!("nome de página inválido: {destino}"));
    }
    let base = normalizar_existente(arquivo)?;
    let alvo = if pasta.is_empty() { base } else { format!("{pasta}/{base}") };
    Ok(format!("pageStack.push(Qt.resolvedUrl(\"{alvo}\"))"))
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
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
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

/// O código abre o objeto `id` (`id.open(`, `.commit(` ou `.show(`), pelo nome
/// inteiro: `mydialog1.open()` não conta para `dialog1`.
fn chama_overlay(codigo: &str, id: &str) -> bool {
    ["open(", "commit(", "show("].iter().any(|metodo| {
        let alvo = format!("{id}.{metodo}");
        codigo.match_indices(&alvo).any(|(i, _)| {
            !codigo[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
    })
}

/// Mapa do storyboard (T43): linhas `pag|…`, `seta|…`, `alerta|…`.
/// Erro quando alguma página não parseia (o observador já avisa a quebra).
/// Página montada na entrada e empilhada pelo id (`MainPage { id: mainPage }` +
/// `push(mainPage)`, como no Clock): é a primeira tela do app.
fn empilhada_por_id(arquivo: Option<&std::path::Path>, texto: &str, nomes: &[&str]) -> Option<String> {
    let doc = ustudio_core::qml_source::parse(arquivo?, texto).ok()?;
    doc.objects.iter().find_map(|o| {
        let nome = format!("{}.qml", o.type_name);
        let id = o.id.as_deref()?;
        (nomes.contains(&nome.as_str()) && texto.contains(&format!("push({id})"))).then_some(nome)
    })
}

/// `condicao|ramo` de uma seta (`logado|se`, `logado|senao`, `!logado|se`); vazio = sempre.
fn campo_condicao(condicao: Option<&ustudio_core::qml_source::Condicao>, senao: bool) -> String {
    condicao.map_or_else(String::new, |c| format!("{}|{}", c.texto(), if senao { "senao" } else { "se" }))
}

pub fn mapa_em(estado: &EstadoCanvas) -> Result<String, String> {
    use ustudio_core::qml_source::{montar_storyboard, parse};
    let todas = crate::projeto::paginas_em(&estado.origem);
    if todas.is_empty() {
        return Err("sem páginas: nenhum .qml com Page na raiz".to_string());
    }
    let mut paginas = Vec::new();
    // `(nome, caminho)` para resolver os `push` pela pasta de quem os escreve.
    let caminhos: Vec<(String, std::path::PathBuf)> = todas.iter().map(|(n, r)| (n.clone(), estado.origem.join(r))).collect();
    for (nome, rel) in todas {
        let caminho = &estado.origem.join(rel);
        let texto = std::fs::read_to_string(caminho).map_err(|e| format!("ler: {e}"))?;
        let doc = parse(caminho, &texto).map_err(|e| format!("parse {nome}: {e}"))?;
        paginas.push((nome, doc));
    }
    let raiz = &crate::projeto::raiz_de(&estado.origem).ok_or("sem raiz do projeto".to_string())?;
    let projeto = crate::projeto::abrir(raiz).map_err(|e| format!("projeto: {e}"))?;
    // O que o arquivo de entrada (`Main.qml`, não é página) abre também é caminho:
    // `push` ou a página montada direto (`MainPage {` no Clock).
    let nomes: Vec<&str> = paginas.iter().map(|(n, _)| n.as_str()).collect();
    let arq_entrada = crate::projeto::entrada_qml(raiz);
    let entrada = arq_entrada.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let pasta_da = |arq: &std::path::Path| arq.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let mut da_entrada = match &arq_entrada {
        Some(arq) => ustudio_core::qml_source::destinos_no_texto(&entrada, &pasta_da(arq), &caminhos),
        None => Vec::new(),
    };
    // Sem inicial marcada: a primeira que a entrada abre; se a entrada tem a
    // primeira tela dentro dela (`Page {` no Main.qml), nenhuma página é a inicial.
    let tela_na_entrada = entrada.lines().any(|l| {
        let l = l.trim_start();
        // `QC.Page {` (tedit) vale como `Page {`.
        let l = l.split_once('.').filter(|(q, _)| q.chars().all(char::is_alphanumeric)).map_or(l, |(_, r)| r);
        l.strip_prefix("Page").is_some_and(|r| r.trim_start().starts_with('{'))
    });
    let inicial = match projeto.home {
        Some(h) => h,
        None if tela_na_entrada => String::new(),
        None => empilhada_por_id(arq_entrada.as_deref(), &entrada, &nomes)
            .or_else(|| ustudio_core::qml_source::destinos_push(&entrada).into_iter().find(|d| nomes.contains(&d.as_str())))
            .or_else(|| da_entrada.iter().find(|d| d.ends_with("Page.qml")).cloned())
            .or_else(|| da_entrada.first().cloned())
            .or_else(|| paginas.first().map(|(n, _)| n.clone()))
            .ok_or("sem páginas".to_string())?,
    };
    // Componentes (não páginas) que abrem páginas: `AlarmList` empilha a edição.
    // shortcut: conta mesmo se o componente não for usado; ligar ao uso se der falso negativo.
    for arquivo in crate::projeto::qml_sob(&estado.origem) {
        if caminhos.iter().any(|(_, c)| *c == arquivo) || Some(&arquivo) == arq_entrada.as_ref() {
            continue;
        }
        let texto = std::fs::read_to_string(&arquivo).unwrap_or_default();
        da_entrada.extend(ustudio_core::qml_source::destinos_no_texto(&texto, &pasta_da(&arquivo), &caminhos));
    }
    let mapa = montar_storyboard(&paginas, &inicial, &da_entrada);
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
            "seta|{}|{}|{}|us:{}#{}|{}|{}",
            seta.de, seta.para, seta.rotulo, seta.de, seta.objeto, if seta.troca { "trocar" } else { "push" },
            campo_condicao(seta.condicao.as_ref(), seta.senao)
        ));
    }
    for volta in &mapa.voltas {
        linhas.push(format!("volta|{}|{}|us:{}#{}|{}", volta.de, volta.rotulo, volta.de, volta.objeto, campo_condicao(volta.condicao.as_ref(), volta.senao)));
    }
    for alerta in &mapa.alertas {
        linhas.push(format!("alerta|{}|{}", alerta.tipo, alerta.detalhe));
    }
    // Ações do cabeçalho (`trailingActionBar.actions: [Action {…}]`) no formato que o painel escreve:
    // cada uma ganha uma alça no cabeçalho da miniatura e, se vai para uma página, a seta.
    for (pagina, doc) in &paginas {
        let pasta = caminhos.iter().find(|(n, _)| n == pagina).and_then(|(_, c)| c.parent()).map(std::path::Path::to_path_buf).unwrap_or_default();
        for n in doc.objects.iter().enumerate().filter(|(_, o)| o.type_name == "PageHeader").map(|(n, _)| n) {
            for barra in ["leading", "trailing"] {
                let Ok(acoes) = rotas::acoes_da_barra(doc, n, barra) else { continue };
                for (i, linha) in acoes.iter().enumerate() {
                    let partes: Vec<&str> = linha.split('|').collect();
                    // 3 campos (sempre) ou 5 (com `if`): icone|texto|destino|condicao|destino do senão.
                    let (icone, texto, destino, cond, senao) = match partes[..] {
                        [i, t, d] => (i, t, d, "", ""),
                        [i, t, d, c, s] => (i, t, d, c, s),
                        _ => continue,
                    };
                    let chave = format!("us:{pagina}#{n}@{barra}.{i}");
                    linhas.push(format!("acao|{pagina}|{chave}|{icone}|{}|{destino}|{cond}|{senao}", texto.replace('|', "/")));
                    let rotulo = format!("{texto} · {}", "onTriggered");
                    let ramos = if cond.is_empty() { vec![(destino, "")] } else { vec![(destino, "se"), (senao, "senao")] };
                    for (destino, ramo) in ramos.into_iter().filter(|(d, _)| !d.is_empty()) {
                        let campo = if ramo.is_empty() { String::new() } else { format!("{cond}|{ramo}") };
                        if destino == "voltar" {
                            linhas.push(format!("volta|{pagina}|{rotulo}|{chave}|{campo}"));
                            continue;
                        }
                        let (modo, destino) = destino.strip_prefix("trocar:").map_or(("push", destino), |d| ("trocar", d));
                        let codigo = format!("pageStack.push(Qt.resolvedUrl(\"{destino}\"))");
                        for para in ustudio_core::qml_source::destinos_no_texto(&codigo, &pasta, &caminhos) {
                            linhas.push(format!("seta|{pagina}|{para}|{rotulo}|{chave}|{modo}|{campo}"));
                        }
                    }
                }
            }
        }
    }
    // Variáveis da página (`property bool x: false` na raiz), como chips no mapa.
    for (pagina, doc) in &paginas {
        for d in doc.declaracoes.iter().filter(|d| matches!(d.tipo.as_str(), "bool" | "int" | "real" | "string")) {
            linhas.push(format!("var|{pagina}|{}|{}|{}", d.nome, d.tipo, d.padrao.replace('|', "/")));
        }
    }
    // Variáveis do app (`AppVars.qml`): uma faixa própria, fora de qualquer página.
    for (nome, tipo, padrao) in appvars::ler_app_vars(estado) {
        linhas.push(format!("varapp|{nome}|{tipo}|{}", padrao.replace('|', "/")));
    }
    // Diálogos e folhas da página, com quem os abre (`dialog1.open()`).
    for (pagina, doc) in &paginas {
        for (n, obj) in doc.objects.iter().enumerate() {
            let (Some(id), "Dialog" | "Popover" | "BottomEdge") = (obj.id.as_deref(), obj.type_name.as_str()) else {
                continue;
            };
            let quem: Vec<String> = doc
                .objects
                .iter()
                .flat_map(|o| {
                    let dono = o.id.clone().unwrap_or_else(|| o.type_name.clone());
                    o.handlers.iter().filter(|h| chama_overlay(&h.code, id)).map(move |h| format!("{dono} · {}", h.signal))
                })
                .collect();
            linhas.push(format!("ovl|{pagina}|{id}|{}|{}|us:{pagina}#{n}", obj.type_name, quem.join(", ").replace('|', "/")));
            // Botões de dentro dele: o diálogo é escondido e fora da miniatura, então
            // o mapa dá a eles uma alça própria ao lado do chip.
            let mut dentro = Vec::new();
            let mut pilha = obj.children.clone();
            while let Some(f) = pilha.pop() {
                let o = doc.objeto(f);
                if matches!(o.type_name.as_str(), "Button" | "ListItem" | "ComboButton" | "Switch" | "CheckBox" | "MouseArea") {
                    dentro.push(f);
                }
                pilha.extend(o.children.iter().copied());
            }
            dentro.sort_unstable();
            for f in dentro {
                linhas.push(format!("ovlbtn|{pagina}|{id}|us:{pagina}#{f}|{}", doc.objeto(f).type_name));
            }
        }
    }
    Ok(linhas.join("\n"))
}

/// URL `file://` da página estagiada para a miniatura do storyboard.
/// `""` com erro quando a página não existe no staging (a QML mostra a caixa).
pub fn miniatura_em(estado: &EstadoCanvas, nome: &str) -> Result<String, String> {
    let rota = rota_pagina(&estado.origem, nome).ok_or_else(|| format!("sem miniatura: {nome}"))?;
    let limpo = nome;
    let arquivo = Path::new(destino()).join(format!("v{}/{rota}", estado.versao));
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
    crate::projeto::raiz_de(&estado.origem).ok_or("sem raiz do projeto".to_string())
}

/// Guarda a posição da caixa no `.ustudio/canvas.json` (M21.1): funde com
/// o salvo, poda páginas apagadas e ancora em zero. Devolve se gravou.
pub fn guardar_posicao_em(
    estado: &mut EstadoCanvas,
    nome: &str,
    x: i64,
    y: i64,
) -> Result<bool, String> {
    let paginas: Vec<String> = crate::projeto::paginas_em(&estado.origem).into_iter().map(|(n, _)| n).collect();
    if !paginas.iter().any(|p| p == nome) {
        return Err(format!("página não encontrada: {nome}"));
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

/// "Enviar quando houver conexão" (M40): no objeto com sinal (um botão),
/// registra o endereço (POST), cria a caixa de saída e a sincronia, e o
/// primeiro sinal passa a guardar `<campo>.text` na caixa e tentar enviar.
/// Tudo é validado antes de gravar; devolve a chave do objeto.
pub fn enviar_quando_online_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    url: &str,
    id_campo: &str,
) -> Result<String, String> {
    use ustudio_core::catalog::Catalogo;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let Some(id) = doc.objeto(obj).id.clone() else {
        return Err("dê um id à peça antes de ligar o envio".to_string());
    };
    url_valida(url)?;
    if !doc.objects.iter().any(|o| o.id.as_deref() == Some(id_campo)) {
        return Err(format!("campo fora da página: {id_campo}"));
    }
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
    let sinal = cat
        .sinais_de(&alvo.tipo)
        .into_iter()
        .next()
        .ok_or_else(|| format!("{} não tem sinal para disparar o envio", alvo.tipo))?;
    let nome = format!("{id}_envio");
    // Os vínculos de rede devolvem o nome; só acrescentam propriedades e
    // funções à peça, então a chave dela não muda entre um passo e outro.
    vincular_requisicao_em(estado, chave, &nome, url, "POST")?;
    vincular_outbox_em(estado, chave, &nome, &nome)?;
    vincular_sincronia_em(estado, chave, &nome)?;
    let codigo = format!("{id}.enfileirar_{nome}({id_campo}.text); {id}.sincronizar_{nome}()");
    let (c, _) = acao_em(estado, chave, &sinal, "js", &codigo)?;
    Ok(c)
}

/// Envio pelo `PRONTO` (`"ok|chave"` ou `"erro: …"`).
pub fn enviar_quando_online(chave: &str, url: &str, id_campo: &str) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    enviar_quando_online_em(&mut guarda, chave, url, id_campo)
        .map_or_else(|e| format!("erro: {e}"), |c| format!("ok|{c}"))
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
    let cat = Catalogo::carregar(&catalogo()).map_err(|e| format!("catálogo: {e}"))?;
    Ok(cat.sinais_de(&alvo.tipo))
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
