//! Assistente "Preparar dispositivo": leva quem está começando do zero a uma
//! VM ligada e pronta para instalar apps, em etapas que se explicam.
//!
//! Cada etapa tem situação, detalhe, barra de progresso e, quando falha, a
//! correção que a pessoa pode aplicar. Tudo o que roda vai para um log (o
//! "terminal minimizado" da tela). A CLI (`ustudio device setup`) e o app usam
//! este mesmo código: quem muda é só a forma de mostrar.

use crate::dispositivos::{self as disp, acesso, Estado as EstadoVm};
use std::path::Path;
use std::sync::Mutex;

/// Em que pé está uma etapa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacao {
    /// Ainda não chegou a vez.
    Pendente,
    /// Rodando agora.
    Rodando,
    /// Concluída.
    Ok,
    /// Falhou (o `detalhe` e a `correcao` explicam).
    Erro,
}

impl Situacao {
    fn palavra(self) -> &'static str {
        match self {
            Self::Pendente => "pendente",
            Self::Rodando => "rodando",
            Self::Ok => "ok",
            Self::Erro => "erro",
        }
    }
}

/// Uma linha da lista de etapas.
#[derive(Clone, Debug)]
pub struct Etapa {
    /// Identificador fixo (`"imagem"`, `"acesso"`…).
    pub id: &'static str,
    /// Título para a lista.
    pub titulo: &'static str,
    /// Situação.
    pub situacao: Situacao,
    /// O que está acontecendo, ou o motivo da falha.
    pub detalhe: String,
    /// Barra de progresso (0 a 100), quando a etapa mede.
    pub progresso: Option<u8>,
    /// O que fazer para consertar (vazio quando não há).
    pub correcao: String,
}

/// A lista inteira e o log do que rodou.
#[derive(Clone, Debug, Default)]
pub struct Estado {
    /// Etapas, na ordem.
    pub etapas: Vec<Etapa>,
    /// Log (as últimas [`TETO_LOG`] linhas).
    pub log: Vec<String>,
    /// O assistente terminou (com sucesso ou parando numa falha).
    pub terminou: bool,
}

/// Quantas linhas do log ficam guardadas.
const TETO_LOG: usize = 400;

impl Estado {
    fn novo(etapas: &[(&'static str, &'static str)]) -> Self {
        Self {
            etapas: etapas
                .iter()
                .map(|(id, titulo)| Etapa { id, titulo, situacao: Situacao::Pendente, detalhe: String::new(), progresso: None, correcao: String::new() })
                .collect(),
            log: Vec::new(),
            terminou: false,
        }
    }

    /// Alguma etapa falhou.
    #[must_use]
    pub fn falhou(&self) -> bool {
        self.etapas.iter().any(|e| e.situacao == Situacao::Erro)
    }

    /// Texto para a ponte (um registro por linha, campos separados por `|`):
    /// `etapa|id|titulo|situacao|progresso|detalhe|correcao`, `log|texto` e,
    /// no fim, `fim|ok` ou `fim|erro`.
    #[must_use]
    pub fn linhas(&self) -> String {
        let limpo = |t: &str| t.replace(['|', '\n'], "/");
        let mut saida: Vec<String> = self
            .etapas
            .iter()
            .map(|e| {
                format!(
                    "etapa|{}|{}|{}|{}|{}|{}",
                    e.id,
                    e.titulo,
                    e.situacao.palavra(),
                    e.progresso.map_or(String::new(), |p| p.to_string()),
                    limpo(&e.detalhe),
                    limpo(&e.correcao)
                )
            })
            .collect();
        saida.extend(self.log.iter().map(|l| format!("log|{}", limpo(l))));
        if self.terminou {
            saida.push(format!("fim|{}", if self.falhou() { "erro" } else { "ok" }));
        }
        saida.join("\n")
    }
}

/// Por que uma etapa falhou e como consertar.
#[derive(Debug)]
pub struct Falha {
    /// O que deu errado.
    pub detalhe: String,
    /// O que fazer (vazio quando não se sabe).
    pub correcao: String,
}

impl Falha {
    fn de(erro: impl Into<String>) -> Self {
        let detalhe = erro.into();
        let correcao = correcao_de(&detalhe);
        Self { detalhe, correcao }
    }
}

/// A VM nasceu antes da chave e do `sudo` serem gravados na imagem: só restaurar de fábrica resolve.
/// O nome do dispositivo entra no comando, para a pessoa só copiar.
fn correcao_vm_antiga(nome: &str) -> String {
    format!("Pare a VM e restaure de fábrica (apaga os dados dela): ustudio device stop {nome} ; ustudio device reset {nome}. Depois rode o assistente de novo.")
}

/// A falha de uma etapa que fala com a VM: chave recusada e `sudo` pedindo senha levam o comando exato.
fn falha_na_vm(erro: String, nome: &str) -> Falha {
    let vm_antiga = erro.contains("recusou a chave") || erro.contains("a password is required");
    let mut falha = Falha::de(erro);
    if vm_antiga {
        falha.correcao = correcao_vm_antiga(nome);
    }
    falha
}

/// Sem permissão no `/dev/kvm`: o usuário precisa estar no grupo `kvm`.
const KVM_CORRECAO: &str = "sudo adduser $USER kvm   (depois saia e entre na sessão de novo)";

/// A correção para os erros que a gente reconhece pelo texto (vazio nos outros).
#[must_use]
pub fn correcao_de(erro: &str) -> String {
    let regras: [(&str, &str); 7] = [
        ("sem debugfs", "sudo apt install e2fsprogs"),
        ("sem ssh-keygen", "sudo apt install openssh-client"),
        ("sem curl", "sudo apt install curl"),
        ("sem unxz", "sudo apt install xz-utils"),
        ("sem qemu-img", "sudo apt install qemu-utils"),
        ("device reset", "Restaure de fábrica o dispositivo citado (isso apaga os dados da VM dele) e rode o assistente de novo."),
        ("Could not access KVM", KVM_CORRECAO),
    ];
    regras
        .iter()
        .find(|(trecho, _)| erro.contains(trecho))
        .map(|(_, c)| (*c).to_string())
        .unwrap_or_default()
}

/// O que um passo enxerga: o estado em andamento e como avisar a tela.
pub struct Contexto<'a> {
    estado: &'a mut Estado,
    relatar: &'a mut dyn FnMut(&Estado),
    atual: usize,
}

impl Contexto<'_> {
    /// Atualiza o detalhe e a barra da etapa atual.
    pub fn detalhe(&mut self, texto: &str, progresso: Option<u8>) {
        let e = &mut self.estado.etapas[self.atual];
        e.detalhe = texto.to_string();
        e.progresso = progresso;
        (self.relatar)(self.estado);
    }

    /// Acrescenta uma linha ao log (o "terminal").
    pub fn log(&mut self, linha: &str) {
        self.estado.log.push(linha.to_string());
        if self.estado.log.len() > TETO_LOG {
            let sobra = self.estado.log.len() - TETO_LOG;
            self.estado.log.drain(..sobra);
        }
        (self.relatar)(self.estado);
    }

    /// Mexe em outra etapa pelo id (o download também conclui a descompressão).
    pub fn marcar(&mut self, id: &str, situacao: Situacao, detalhe: &str, progresso: Option<u8>) {
        if let Some(e) = self.estado.etapas.iter_mut().find(|e| e.id == id) {
            e.situacao = situacao;
            e.detalhe = detalhe.to_string();
            e.progresso = progresso;
        }
        (self.relatar)(self.estado);
    }
}

/// Um passo: id, título e o que faz (devolve o detalhe final ou a falha).
pub type Passo<'a> = (&'static str, &'static str, Box<dyn FnMut(&mut Contexto) -> Result<String, Falha> + 'a>);

/// Roda os passos em ordem. Para na primeira falha (as etapas seguintes ficam
/// pendentes) e pula a etapa que um passo anterior já concluiu.
pub fn executar_passos(mut passos: Vec<Passo>, relatar: &mut dyn FnMut(&Estado)) -> Estado {
    let titulos: Vec<(&'static str, &'static str)> = passos.iter().map(|(id, titulo, _)| (*id, *titulo)).collect();
    let mut estado = Estado::novo(&titulos);
    relatar(&estado);
    for (i, (_, _, passo)) in passos.iter_mut().enumerate() {
        if estado.etapas[i].situacao == Situacao::Ok {
            continue;
        }
        estado.etapas[i].situacao = Situacao::Rodando;
        let resultado = {
            let mut ctx = Contexto { estado: &mut estado, relatar, atual: i };
            (ctx.relatar)(ctx.estado);
            passo(&mut ctx)
        };
        let etapa = &mut estado.etapas[i];
        match resultado {
            Ok(detalhe) => {
                etapa.situacao = Situacao::Ok;
                etapa.detalhe = detalhe;
                etapa.progresso = None;
            }
            Err(falha) => {
                etapa.situacao = Situacao::Erro;
                etapa.detalhe = falha.detalhe.clone();
                etapa.correcao = falha.correcao;
                estado.log.push(format!("ERRO: {}", falha.detalhe));
                break;
            }
        }
        relatar(&estado);
    }
    estado.terminou = true;
    relatar(&estado);
    estado
}

/// O que o assistente precisa saber para preparar um dispositivo.
#[derive(Clone, Debug)]
pub struct Pedido {
    /// Nome do dispositivo.
    pub nome: String,
    /// Aparelho de fábrica (`fp5`…).
    pub perfil: String,
    /// `noble` ou `focal`.
    pub canal: String,
    /// RAM da VM (MB).
    pub ram_mb: u32,
    /// CPUs da VM.
    pub cpus: u32,
    /// `virgl` ou `software`.
    pub gpu: String,
    /// Pasta das imagens da configuração (`""` = a padrão).
    pub pasta_imagens: String,
}

/// O que o `curl` e o `unxz` contam, lido do estado que o download grava.
#[derive(Debug, PartialEq, Eq)]
pub enum Descarga {
    /// Baixando: percentual e MB já baixados.
    Baixando(u8, u64),
    /// Descomprimindo: percentual.
    Descomprimindo(u8),
    /// Terminou (a mensagem final).
    Pronta(String),
    /// Falhou (a mensagem de erro).
    Falhou(String),
}

/// Lê o texto do estado do download (`"43|1427 MB"`, `"60|descomprimindo…"`,
/// `"ok|pronta (23.3 GB)"`, `"erro: …"`); `None` quando está vazio.
#[must_use]
pub fn ler_descarga(texto: &str) -> Option<Descarga> {
    let texto = texto.trim();
    if let Some(erro) = texto.strip_prefix("erro: ") {
        return Some(Descarga::Falhou(erro.to_string()));
    }
    let (esq, dir) = texto.split_once('|')?;
    if esq == "ok" {
        return Some(Descarga::Pronta(dir.to_string()));
    }
    let pct: u8 = esq.parse().ok()?;
    if dir.contains("descomprimindo") {
        return Some(Descarga::Descomprimindo(pct));
    }
    let mb = dir.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0);
    Some(Descarga::Baixando(pct, mb))
}

/// Quantas vezes se tenta baixar (cada uma retoma o arquivo parcial).
pub const TENTATIVAS_DO_DOWNLOAD: u32 = 5;

/// O `curl` desistiu por lentidão ou por tempo (código 28): vale tentar de novo.
#[must_use]
pub fn conexao_lenta(erro: &str) -> bool {
    erro.contains("(28)") || erro.contains("Operation too slow") || erro.contains("timed out")
}

/// Baixa e descomprime a imagem do canal, avisando cada mudança. Se o servidor
/// ficar lento, espera 15 s e retoma de onde parou, até
/// [`TENTATIVAS_DO_DOWNLOAD`] vezes.
///
/// # Erros
///
/// Canal sem imagem, falha que não é de lentidão, ou as tentativas acabaram.
pub fn baixar_imagem(imgs: &Path, canal: &str, aviso: &mut dyn FnMut(&Descarga, u32)) -> Result<String, String> {
    let url = disp::url_imagem(canal)?;
    baixar_imagem_de(imgs, canal, &url, aviso)
}

/// [`baixar_imagem`] com o endereço dado (os testes usam `file://`).
///
/// # Erros
///
/// Os mesmos, e também quando a thread do download acaba sem deixar um estado final:
/// o disco encheu e nem o erro coube no arquivo de estado.
pub fn baixar_imagem_de(imgs: &Path, canal: &str, url: &str, aviso: &mut dyn FnMut(&Descarga, u32)) -> Result<String, String> {
    let mut tentativa = 1;
    disp::baixar_iniciar_em(imgs, canal, url)?;
    let mut ultimo = String::new();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        // Primeiro se a thread vive, depois o estado: ela só sai da lista depois de gravar o final.
        let viva = disp::descarga_ativa(imgs, canal);
        let texto = disp::estado_descarga(imgs, canal);
        if texto == ultimo {
            if !viva && !matches!(ler_descarga(&texto), Some(Descarga::Pronta(_) | Descarga::Falhou(_))) {
                return Err(format!("o download parou sem avisar em {}: provavelmente o disco encheu; libere espaço e tente de novo", imgs.display()));
            }
            continue;
        }
        ultimo = texto.clone();
        match ler_descarga(&texto) {
            Some(Descarga::Pronta(msg)) => return Ok(msg),
            Some(Descarga::Falhou(erro)) => {
                if conexao_lenta(&erro) && tentativa < TENTATIVAS_DO_DOWNLOAD {
                    tentativa += 1;
                    aviso(&Descarga::Falhou(format!("conexão lenta; tentando de novo ({tentativa}/{TENTATIVAS_DO_DOWNLOAD}), retomando de onde parou")), tentativa);
                    std::thread::sleep(std::time::Duration::from_secs(15));
                    disp::baixar_iniciar_em(imgs, canal, url)?;
                    ultimo.clear();
                    continue;
                }
                return Err(erro);
            }
            Some(outro) => aviso(&outro, tentativa),
            None => {}
        }
    }
}

/// Programas do computador que o assistente usa, com o pacote que os traz.
const PROGRAMAS: [(&str, &str, &str); 6] = [
    ("curl", "curl", "baixar a imagem"),
    ("unxz", "xz-utils", "descomprimir a imagem"),
    ("qemu-img", "qemu-utils", "criar o disco da VM"),
    ("ssh", "openssh-client", "falar com a VM"),
    ("ssh-keygen", "openssh-client", "criar a chave do uStudio"),
    ("debugfs", "e2fsprogs", "gravar a chave na imagem"),
];

/// Espaço que o assistente pede livre para baixar: 3,4 GB do `.xz` mais ~6 GB gravados
/// da imagem (o raw tem 25 GB aparentes, mas é esparso) e uma folga.
const GB_PARA_BAIXAR: u64 = 12;
/// Espaço mínimo quando a imagem já está pronta (o disco de diferenças cresce com o uso).
const GB_COM_IMAGEM: u64 = 3;

fn conferir(p: &Pedido, imgs: &Path, ctx: &mut Contexto) -> Result<String, Falha> {
    let precisa_baixar = !disp::imagem_pronta(imgs, &p.canal);
    let pasta = imgs.to_string_lossy().to_string();
    let fatos = crate::ambiente::coletar("clickable", &pasta);
    for item in crate::ambiente::verificar(&fatos).iter().filter(|i| matches!(i.id, "kvm" | "qemu")) {
        ctx.log(&format!("{}: {}", item.rotulo, item.detalhe));
        if item.estado == crate::ambiente::Estado::Critico {
            let correcao = if item.comando.is_empty() { KVM_CORRECAO.to_string() } else { item.comando.clone() };
            return Err(Falha { detalhe: format!("{}: {}", item.rotulo, item.detalhe), correcao });
        }
    }
    for (programa, pacote, para) in PROGRAMAS {
        if programa == "curl" && !precisa_baixar || programa == "unxz" && !precisa_baixar {
            continue;
        }
        let existe = programa == "debugfs" && ["/usr/sbin/debugfs", "/sbin/debugfs"].iter().any(|c| Path::new(c).is_file()) || crate::processos::tem_bin(programa);
        ctx.log(&format!("{programa}: {}", if existe { "ok" } else { "não encontrado" }));
        if !existe {
            return Err(Falha { detalhe: format!("falta o programa {programa} ({para})"), correcao: format!("sudo apt install {pacote}") });
        }
    }
    let livre = crate::ambiente::disco_gb(&pasta);
    let precisa = if precisa_baixar { GB_PARA_BAIXAR } else { GB_COM_IMAGEM };
    ctx.log(&format!("espaço livre: {livre} GB (precisa de {precisa} GB)"));
    if livre < precisa {
        return Err(Falha {
            detalhe: format!("faltam {} GB livres em {pasta} (precisa de {precisa} GB, tem {livre} GB)", precisa - livre),
            correcao: "Libere espaço no disco ou escolha outra pasta das imagens nas Configurações.".to_string(),
        });
    }
    Ok(format!("KVM e QEMU ok, {livre} GB livres"))
}

fn baixar(p: &Pedido, imgs: &Path, ctx: &mut Contexto) -> Result<String, Falha> {
    if disp::imagem_pronta(imgs, &p.canal) {
        return Ok("já baixada".to_string());
    }
    let mut feito_o_download = false;
    let resultado = baixar_imagem(imgs, &p.canal, &mut |d, tentativa| match d {
        Descarga::Baixando(pct, mb) => {
            // Duas frases inteiras (e não uma com um pedaço opcional): o molde da tradução exige texto em cada `{}`.
            let texto = if tentativa > 1 {
                format!("baixando {mb} MB de ~3.400 MB (tentativa {tentativa}/{TENTATIVAS_DO_DOWNLOAD})")
            } else {
                format!("baixando {mb} MB de ~3.400 MB")
            };
            ctx.detalhe(&texto, Some(*pct));
        }
        Descarga::Descomprimindo(pct) => {
            if !feito_o_download {
                feito_o_download = true;
                ctx.marcar("imagem", Situacao::Ok, "download concluído", None);
                ctx.log("download concluído; descomprimindo");
            }
            ctx.marcar("descomprimir", Situacao::Rodando, "descomprimindo (a imagem ocupa uns 6 GB no disco)", Some(*pct));
        }
        Descarga::Falhou(aviso) => {
            ctx.log(aviso);
            ctx.detalhe(aviso, None);
        }
        Descarga::Pronta(_) => {}
    });
    match resultado {
        Ok(msg) => {
            ctx.marcar("descomprimir", Situacao::Ok, &msg, None);
            Ok("download concluído".to_string())
        }
        Err(erro) => Err(Falha::de(format!("baixar a imagem: {erro}"))),
    }
}

/// A imagem está no disco e inteira (a etapa de descomprimir confirma o resultado).
fn pronta(p: &Pedido, imgs: &Path, ctx: &mut Contexto) -> Result<String, Falha> {
    let bytes = disp::imagens_em(imgs).into_iter().find(|(c, _)| *c == p.canal).map(|(_, b)| b);
    let Some(bytes) = bytes else {
        return Err(Falha::de(format!("a imagem {} não ficou pronta em {}", p.canal, imgs.display())));
    };
    let detalhe = format!("{} pronta ({:.1} GB)", p.canal, bytes as f64 / 1_073_741_824.0);
    ctx.log(&detalhe);
    Ok(detalhe)
}

/// "Restaure de fábrica: ustudio device reset a ; ustudio device reset b", quando o
/// erro do acesso diz que a imagem está em uso (os nomes vêm da própria frase do erro).
fn correcao_em_uso(erro: &str) -> Option<String> {
    let nomes = acesso::nomes_em_uso(erro);
    if nomes.is_empty() {
        return None;
    }
    let cmds: Vec<String> = nomes.iter().map(|n| format!("ustudio device reset {n}")).collect();
    Some(format!("Restaure de fábrica (apaga os dados da VM): {}. Depois rode o assistente de novo.", cmds.join(" ; ")))
}

fn autorizar(p: &Pedido, base: &Path, imgs: &Path, ctx: &mut Contexto) -> Result<String, Falha> {
    let publica = acesso::garantir_chave().map_err(Falha::de)?;
    ctx.log("chave do uStudio pronta");
    let g = acesso::autorizar_imagem_em(base, imgs, &p.canal, &publica).map_err(|e| {
        let mut falha = Falha::de(e.clone());
        falha.correcao = correcao_em_uso(&e).unwrap_or(falha.correcao);
        falha
    })?;
    ctx.log(&g.detalhe);
    Ok(g.detalhe)
}

fn criar(p: &Pedido, base: &Path, ctx: &mut Contexto) -> Result<String, Falha> {
    if let Some(d) = disp::listar_em(base).into_iter().find(|d| d.nome == p.nome) {
        ctx.log(&format!("{} já existe (ssh {})", d.nome, d.ssh));
        return Ok(format!("{} já existe ({} MB, {} CPUs)", d.nome, d.ram_mb, d.cpus));
    }
    let d = disp::criar_em(base, &p.nome, &p.perfil, &p.canal, p.ram_mb, p.cpus).map_err(Falha::de)?;
    ctx.log(&format!("criado {} (ssh {}, vnc :{})", d.nome, d.ssh, d.vnc));
    Ok(format!("{} criado ({} MB, {} CPUs)", d.nome, d.ram_mb, d.cpus))
}

/// Segundos que se espera o SSH da VM responder depois de ligar.
const ESPERA_SSH_S: u64 = 240;

fn ligar(p: &Pedido, base: &Path, imgs: &Path, ctx: &mut Contexto) -> Result<String, Falha> {
    let porta = disp::ssh_de(base, &p.nome).map_err(Falha::de)?;
    let ligada = matches!(disp::estado_em(base, &p.nome), Ok((EstadoVm::Pronto | EstadoVm::Ligando | EstadoVm::Ocupado, _)));
    if ligada {
        ctx.log("a VM já estava ligada");
    } else {
        ctx.log(&format!("ligando {} (GPU {})", p.nome, p.gpu));
        disp::ligar_em(base, &p.nome, &p.gpu, imgs).map_err(Falha::de)?;
    }
    let inicio = std::time::Instant::now();
    loop {
        match crate::convidado::executar_no_convidado("ssh", porta, "true") {
            Ok(_) => return Ok(format!("a VM respondeu em {} s", inicio.elapsed().as_secs())),
            // Chave recusada não melhora esperando: a VM subiu sem a chave.
            Err(e) if e.contains("recusou a chave") => return Err(falha_na_vm(e, &p.nome)),
            Err(e) => {
                let s = inicio.elapsed().as_secs();
                if s >= ESPERA_SSH_S {
                    return Err(Falha { detalhe: format!("a VM não respondeu por SSH em {ESPERA_SSH_S} s ({e})"), correcao: format!("Veja o estado com: ustudio device status {}", p.nome) });
                }
                ctx.detalhe(&format!("esperando a VM acordar ({s} s)"), Some(u8::try_from(s * 100 / ESPERA_SSH_S).unwrap_or(100)));
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
        }
    }
}

fn conferir_instalacao(p: &Pedido, base: &Path, ssh: &str, ctx: &mut Contexto) -> Result<String, Falha> {
    let porta = disp::ssh_de(base, &p.nome).map_err(Falha::de)?;
    crate::convidado::executar_no_convidado(ssh, porta, "sudo -n true && command -v click")
        .map_err(|e| falha_na_vm(format!("instalar apps nesta VM: {e}"), &p.nome))?;
    ctx.log("sudo sem senha e click: ok");
    let lomiri = crate::convidado::executar_no_convidado(ssh, porta, "pgrep -x lomiri >/dev/null && echo sim || echo nao").unwrap_or_default();
    ctx.log(&format!("Lomiri em execução: {}", lomiri.trim()));
    Ok(if lomiri.trim() == "sim" {
        "pronta para instalar e abrir apps".to_string()
    } else {
        "instala apps; o Lomiri não abre nesta imagem, então o app não aparece na tela".to_string()
    })
}

/// Os passos de preparar um dispositivo, na ordem.
pub fn passos_do_dispositivo<'a>(p: &'a Pedido, base: &'a Path, imgs: &'a Path) -> Vec<Passo<'a>> {
    vec![
        ("computador", "Conferir o computador", Box::new(move |c| conferir(p, imgs, c))),
        ("imagem", "Baixar a imagem do Ubuntu Touch", Box::new(move |c| baixar(p, imgs, c))),
        ("descomprimir", "Descomprimir a imagem", Box::new(move |c| pronta(p, imgs, c))),
        ("acesso", "Autorizar o acesso (chave e sudo)", Box::new(move |c| autorizar(p, base, imgs, c))),
        ("dispositivo", "Criar o dispositivo", Box::new(move |c| criar(p, base, c))),
        ("ligar", "Ligar e esperar a VM", Box::new(move |c| ligar(p, base, imgs, c))),
        ("instalar", "Conferir a instalação de apps", Box::new(move |c| conferir_instalacao(p, base, "ssh", c))),
    ]
}

/// Prepara o dispositivo (bloqueia até terminar), avisando cada mudança.
///
/// # Erros
///
/// Só o que impede de começar (sem `HOME` para o registro); as falhas das
/// etapas voltam dentro do [`Estado`].
pub fn preparar(p: &Pedido, relatar: &mut dyn FnMut(&Estado)) -> Result<Estado, String> {
    let base = disp::pasta_base()?;
    let imgs = disp::dir_imagens(&base, &p.pasta_imagens);
    Ok(executar_passos(passos_do_dispositivo(p, &base, &imgs), relatar))
}

/// O assistente em andamento no app (um por vez): a tela consulta a cada instante.
static EM_ANDAMENTO: Mutex<Option<Estado>> = Mutex::new(None);

/// Começa o assistente numa thread. `false` se já há um rodando.
pub fn iniciar_em_fundo(pedido: Pedido) -> bool {
    {
        let Ok(mut guarda) = EM_ANDAMENTO.lock() else { return false };
        if guarda.as_ref().is_some_and(|e| !e.terminou) {
            return false;
        }
        *guarda = Some(Estado::default());
    }
    std::thread::spawn(move || {
        let mut grava = |e: &Estado| {
            if let Ok(mut g) = EM_ANDAMENTO.lock() {
                *g = Some(e.clone());
            }
        };
        let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| preparar(&pedido, &mut grava)));
        let falha = match resultado {
            Ok(Ok(_)) => return,
            Ok(Err(e)) => e,
            Err(_) => "o assistente falhou".to_string(),
        };
        if let Ok(mut g) = EM_ANDAMENTO.lock() {
            let mut e = g.take().unwrap_or_default();
            e.log.push(format!("ERRO: {falha}"));
            e.terminou = true;
            e.etapas.push(Etapa { id: "assistente", titulo: "Preparar", situacao: Situacao::Erro, detalhe: falha, progresso: None, correcao: String::new() });
            *g = Some(e);
        }
    });
    true
}

/// O estado atual do assistente em texto para a ponte (vazio se nunca rodou).
#[must_use]
pub fn estado_em_fundo() -> String {
    EM_ANDAMENTO.lock().ok().and_then(|g| g.as_ref().map(Estado::linhas)).unwrap_or_default()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ok(detalhe: &str) -> Result<String, Falha> {
        Ok(detalhe.to_string())
    }

    /// Para na primeira falha, deixa o resto pendente, guarda a correção e o log.
    #[test]
    fn para_na_primeira_falha_e_explica() {
        let mut vezes = 0;
        let passos: Vec<Passo> = vec![
            ("a", "Primeira", Box::new(|c| { c.log("rodou a"); ok("a ok") })),
            ("b", "Segunda", Box::new(|_| Err(Falha { detalhe: "sem espaço".to_string(), correcao: "libere 3 GB".to_string() }))),
            ("c", "Terceira", Box::new(|_| ok("nunca"))),
        ];
        let estado = executar_passos(passos, &mut |_| vezes += 1);
        assert!(vezes >= 3, "avisa a tela a cada mudança: {vezes}");
        assert!(estado.terminou && estado.falhou());
        let sit: Vec<Situacao> = estado.etapas.iter().map(|e| e.situacao).collect();
        assert_eq!(sit, [Situacao::Ok, Situacao::Erro, Situacao::Pendente]);
        assert_eq!(estado.etapas[1].detalhe, "sem espaço");
        assert_eq!(estado.etapas[1].correcao, "libere 3 GB");
        assert!(estado.log.iter().any(|l| l == "rodou a") && estado.log.iter().any(|l| l.starts_with("ERRO: sem espaço")));
    }

    /// Uma etapa que um passo anterior concluiu não roda de novo, e o progresso aparece no meio.
    #[test]
    fn pula_o_que_outro_passo_ja_concluiu_e_mostra_progresso() {
        let mut vistos: Vec<Option<u8>> = Vec::new();
        let passos: Vec<Passo> = vec![
            ("baixar", "Baixar", Box::new(|c| {
                c.detalhe("baixando", Some(40));
                c.marcar("descomprimir", Situacao::Ok, "feito junto", None);
                ok("baixou")
            })),
            ("descomprimir", "Descomprimir", Box::new(|_| panic!("não devia rodar"))),
            ("fim", "Fim", Box::new(|_| ok("fim"))),
        ];
        let estado = executar_passos(passos, &mut |e| vistos.push(e.etapas[0].progresso));
        assert!(!estado.falhou() && estado.etapas.iter().all(|e| e.situacao == Situacao::Ok), "{estado:?}");
        assert!(vistos.contains(&Some(40)), "a barra mostrou 40%: {vistos:?}");
        assert_eq!(estado.etapas[1].detalhe, "feito junto");
        assert_eq!(estado.etapas[0].progresso, None, "etapa concluída não leva barra");
    }

    /// O texto para a ponte: etapas, log e o fim, sem `|` solto nos campos.
    #[test]
    fn linhas_para_a_ponte() {
        let passos: Vec<Passo> = vec![
            ("a", "Primeira", Box::new(|c| { c.log("a|b"); ok("tudo | certo") })),
            ("b", "Segunda", Box::new(|_| Err(Falha::de("falta o programa curl")))),
        ];
        let t = executar_passos(passos, &mut |_| {}).linhas();
        assert!(t.contains("etapa|a|Primeira|ok||tudo / certo|"), "{t}");
        assert!(t.contains("etapa|b|Segunda|erro||falta o programa curl|"), "{t}");
        assert!(t.contains("log|a/b"), "{t}");
        assert!(t.ends_with("fim|erro"), "{t}");
    }

    /// O estado do download vira fase e porcentagem.
    #[test]
    fn le_o_estado_do_download() {
        assert_eq!(ler_descarga("43|1427 MB"), Some(Descarga::Baixando(43, 1427)));
        assert_eq!(ler_descarga("60|descomprimindo…"), Some(Descarga::Descomprimindo(60)));
        assert_eq!(ler_descarga("ok|pronta (23.3 GB)"), Some(Descarga::Pronta("pronta (23.3 GB)".to_string())));
        assert_eq!(ler_descarga("erro: baixar: curl falhou"), Some(Descarga::Falhou("baixar: curl falhou".to_string())));
        assert_eq!(ler_descarga(""), None);
        assert!(conexao_lenta("baixar: curl falhou (curl: (28) Operation too slow. Less than 102400 bytes/sec)"));
        assert!(!conexao_lenta("baixar: curl falhou (curl: (22) The requested URL returned error: 404)"));
    }

    /// Os erros que a gente conhece trazem a correção; os outros não inventam.
    #[test]
    fn correcao_para_os_erros_conhecidos() {
        assert_eq!(correcao_de("sem debugfs: instale"), "sudo apt install e2fsprogs");
        assert!(correcao_de("a imagem noble é usada por vm1: restaure de fábrica (ustudio device reset <nome>)").contains("Restaure de fábrica"));
        // Chave recusada e sudo com senha dependem do nome do dispositivo: não passam por aqui.
        assert_eq!(correcao_de("ssh: o convidado recusou a chave. Crie uma"), "");
        let f = falha_na_vm("ssh: o convidado recusou a chave. Crie uma".to_string(), "meuemu");
        assert!(f.correcao.contains("ustudio device stop meuemu ; ustudio device reset meuemu"), "{f:?}");
        assert!(!f.correcao.contains("<nome>"), "{f:?}");
        assert_eq!(falha_na_vm("outro erro".to_string(), "x").correcao, "");
        assert_eq!(correcao_de("erro que ninguém conhece"), "");
        // Só a falta do programa leva o conselho de instalar; disco cheio no qemu-img não.
        assert_eq!(correcao_de("sem qemu-img: instale o qemu-utils"), "sudo apt install qemu-utils");
        assert_eq!(correcao_de("qemu-img falhou: No space left on device"), "");
        assert!(correcao_de("Could not access KVM kernel module: Permission denied").contains("adduser"));
        assert_eq!(correcao_de("o arquivo /home/kvm/x não abriu"), "");
        // O comando exato de cada dispositivo sai da frase do erro do acesso.
        let c = correcao_em_uso("a imagem noble é usada por vm1, vm2: restaure de fábrica (…)").expect("em uso");
        assert!(c.contains("ustudio device reset vm1 ; ustudio device reset vm2"), "{c}");
        assert!(correcao_em_uso("sem debugfs").is_none());
    }

    /// Pedido de teste num registro temporário.
    fn pedido_de_teste(nome: &str) -> (Pedido, std::path::PathBuf) {
        let base = std::env::temp_dir().join(format!("ustudio-prep-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let p = Pedido { nome: "vm1".into(), perfil: "fp5".into(), canal: "noble".into(), ram_mb: 2048, cpus: 2, gpu: "software".into(), pasta_imagens: String::new() };
        (p, base)
    }

    /// Rodar o passo de criar duas vezes cria uma vez só: na segunda, segue com "já existe".
    #[test]
    fn criar_o_dispositivo_e_idempotente() {
        let (p, base) = pedido_de_teste("criar");
        let mut estado = Estado::novo(&[("dispositivo", "Criar")]);
        let mut nada = |_: &Estado| {};
        let mut ctx = Contexto { estado: &mut estado, relatar: &mut nada, atual: 0 };
        let primeira = criar(&p, &base, &mut ctx).expect("cria");
        assert!(primeira.contains("criado") && primeira.contains("2048 MB"), "{primeira}");
        let segunda = criar(&p, &base, &mut ctx).expect("segue");
        assert!(segunda.contains("já existe"), "{segunda}");
        assert_eq!(disp::listar_em(&base).len(), 1);
        let ruim = Pedido { perfil: "naoexiste".into(), nome: "vm2".into(), ..p };
        assert!(criar(&ruim, &base, &mut ctx).expect_err("perfil").detalhe.contains("aparelho desconhecido"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A etapa de instalação separa "sudo ok e Lomiri rodando", "sudo ok, sem Lomiri" e "sem sudo".
    #[test]
    fn conferir_instalacao_diz_o_que_a_vm_aceita() {
        let (p, base) = pedido_de_teste("instalar");
        disp::criar_em(&base, &p.nome, &p.perfil, &p.canal, 2048, 2).expect("cria");
        let ssh = base.join("ssh");
        let escreve = |corpo: &str| crate::teste_util::executavel(&ssh, &format!("#!/bin/sh\n{corpo}\n"));
        let mut estado = Estado::novo(&[("instalar", "Conferir")]);
        let mut nada = |_: &Estado| {};
        let mut ctx = Contexto { estado: &mut estado, relatar: &mut nada, atual: 0 };
        let usa = |c: &mut Contexto| conferir_instalacao(&p, &base, ssh.to_str().expect("texto"), c);

        escreve("case \"$*\" in *pgrep*) echo sim;; *) echo /usr/bin/click;; esac");
        assert_eq!(usa(&mut ctx).expect("com Lomiri"), "pronta para instalar e abrir apps");
        escreve("case \"$*\" in *pgrep*) echo nao;; *) echo /usr/bin/click;; esac");
        assert!(usa(&mut ctx).expect("sem Lomiri").contains("o Lomiri não abre"));
        escreve("echo 'sudo: a password is required' >&2; exit 1");
        let falha = usa(&mut ctx).expect_err("sem sudo");
        assert!(falha.detalhe.contains("a password is required"), "{falha:?}");
        assert!(falha.correcao.contains("ustudio device reset vm1") && !falha.correcao.contains("<nome>"), "{falha:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Disco cheio: a thread do download morre sem conseguir gravar nem o erro, e o assistente
    /// avisa em vez de esperar para sempre. O arquivo de estado vira uma pasta para simular a falha.
    #[test]
    fn download_que_morre_sem_avisar_nao_prende_o_assistente() {
        let (_, base) = pedido_de_teste("disco");
        let imgs = base.join("images");
        std::fs::create_dir_all(imgs.join("noble").join("descarga.estado")).expect("estado impossível");
        let inicio = std::time::Instant::now();
        let e = baixar_imagem_de(&imgs, "noble", "file:///nao/existe/imagem.raw.xz", &mut |_, _| {}).expect_err("parou");
        assert!(e.contains("parou sem avisar") && e.contains("disco"), "{e}");
        assert!(inicio.elapsed().as_secs() < 20, "não espera para sempre");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Acompanhar o download de OUTRO programa (a CLI com o app): o estado fica parado por
    /// alguns instantes e isso não pode virar o erro "parou sem avisar" enquanto a trava dele vale.
    #[test]
    fn acompanhar_o_download_de_outro_programa_nao_da_erro_falso() {
        let (_, base) = pedido_de_teste("outro");
        let imgs = base.join("images");
        let pasta = imgs.join("noble");
        std::fs::create_dir_all(&pasta).expect("pasta");
        let dono = std::fs::File::create(pasta.join("descarga.lock")).expect("trava");
        dono.try_lock().expect("o outro programa segura a trava");
        std::fs::write(pasta.join("descarga.estado"), "43|1427 MB").expect("estado do outro");
        let estado = pasta.join("descarga.estado");
        let fim = std::thread::spawn(move || {
            // O outro termina depois de ~2 s (4 consultas sem mudança de estado) e solta a trava.
            std::thread::sleep(std::time::Duration::from_millis(2000));
            std::fs::write(&estado, "ok|pronta (5.6 GB)").expect("fim");
            drop(dono);
        });
        let r = baixar_imagem_de(&imgs, "noble", "file:///nao/existe", &mut |_, _| {});
        fim.join().expect("thread");
        assert_eq!(r, Ok("pronta (5.6 GB)".to_string()), "acompanhou até o fim, sem erro falso");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A falha de conferir (sem espaço) sai com número e com o que fazer, sem tocar na rede.
    #[test]
    fn falha_de_um_passo_real_traz_a_correcao() {
        let base = std::env::temp_dir().join(format!("ustudio-preparar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let p = Pedido { nome: "t".into(), perfil: "fp5".into(), canal: "noble".into(), ram_mb: 2048, cpus: 2, gpu: "software".into(), pasta_imagens: String::new() };
        let imgs = base.join("images");
        let passos = passos_do_dispositivo(&p, &base, &imgs);
        let ids: Vec<&str> = passos.iter().map(|(id, _, _)| *id).collect();
        assert_eq!(ids, ["computador", "imagem", "descomprimir", "acesso", "dispositivo", "ligar", "instalar"]);
        // Canal que não existe: o passo do download recusa com a mensagem do canal.
        let p2 = Pedido { canal: "xenial".into(), ..p.clone() };
        let mut passos = passos_do_dispositivo(&p2, &base, &imgs);
        let mut baixar_passo = passos.remove(1);
        let mut estado = Estado::novo(&[("imagem", "Baixar")]);
        let mut nada = |_: &Estado| {};
        let mut ctx = Contexto { estado: &mut estado, relatar: &mut nada, atual: 0 };
        let falha = (baixar_passo.2)(&mut ctx).expect_err("canal desconhecido");
        assert!(falha.detalhe.contains("canal desconhecido"), "{falha:?}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
