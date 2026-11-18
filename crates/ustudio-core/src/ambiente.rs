//! Verificação do ambiente (T0, #37): o `ustudio doctor` embutido no app.
//!
//! A ponte (`ponte_amb.rs`) coleta os fatos do sistema e devolve as linhas
//! para a tela; as regras (o que é ok/aviso/crítico) moram aqui, puras e
//! travadas pelos testes abaixo. Severidades: crítico bloqueia o que depende
//! dele (sem KVM, o emulador desabilita, mas o Designer funciona); aviso
//! aceita "Continuar mesmo assim".

/// Estado de um item (o QML desenha ✔/⚠/✖).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    /// Tudo certo.
    Ok,
    /// Funciona sem isso ("Continuar mesmo assim").
    Aviso,
    /// Bloqueia o que depende do item.
    Critico,
}

/// Um item da lista (`"id|rotulo|estado|detalhe|comando"`, um por linha).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Identificador fixo (`"qemu"`, `"kvm"`, …).
    pub id: &'static str,
    /// Rótulo em português (`"QEMU ≥ 9.0"`).
    pub rotulo: &'static str,
    /// Severidade.
    pub estado: Estado,
    /// Detalhe medido (`"9.2.0"`, `"sem leitura/escrita em /dev/kvm"`).
    pub detalhe: String,
    /// Comando que resolve (`""` quando não há o que rodar).
    pub comando: String,
}

/// Fatos coletados do sistema (a ponte coleta; os testes injetam).
#[derive(Debug, Clone)]
pub struct Fatos {
    /// Saída de `rustc --version` (`None` = ausente).
    pub rustc: Option<String>,
    /// Saída de `git --version` (`None` = ausente).
    pub git: Option<String>,
    /// `/dev/kvm` abre para leitura e escrita.
    pub kvm: bool,
    /// Saída de `qemu-system-* --version` (`None` = ausente).
    pub qemu: Option<String>,
    /// Qual binário respondeu (`"qemu-system-x86_64"`, `"qemu-system-aarch64"` ou `""`).
    pub qemu_bin: &'static str,
    /// Daemon do Docker respondendo.
    pub docker: bool,
    /// Saída de `<clickable> --version` (`None` = ausente).
    pub clickable: Option<String>,
    /// `"5.15.19 / 1.3.5908"` (`None` = pacotes ausentes).
    pub lomiri: Option<String>,
    /// GB livres no disco.
    pub disco_gb: u64,
    /// `ssh` e `ssh-keygen` instalados (a chave é do próprio uStudio).
    pub ssh: bool,
}

/// QEMU mínimo (mesma regra do `poc/env-check.sh`).
pub const QEMU_MINIMO: (u32, u32) = (9, 0);

/// Disco mínimo em GB (mesma regra do `poc/env-check.sh`).
pub const DISCO_MINIMO_GB: u64 = 8;

/// Extrai a primeira versão `X.Y[.Z]` do texto (`None` sem número).
pub fn versao_de(saida: &str) -> Option<(u32, u32, u32)> {
    let bytes = saida.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut numeros = [0u32; 3];
            let mut n = 0;
            let mut j = i;
            while n < 3 {
                if j >= bytes.len() || !bytes[j].is_ascii_digit() {
                    break;
                }
                let mut valor = 0u32;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    valor = valor
                        .saturating_mul(10)
                        .saturating_add((bytes[j] - b'0') as u32);
                    j += 1;
                }
                numeros[n] = valor;
                n += 1;
                if n < 3 && j < bytes.len() && bytes[j] == b'.' {
                    j += 1;
                } else {
                    break;
                }
            }
            if n >= 2 {
                return Some((numeros[0], numeros[1], numeros[2]));
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    None
}

/// Expande `~` e `~/…` pelo `HOME` (`""` = `HOME`).
pub fn expandir(caminho: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    if caminho == "~" || caminho.is_empty() {
        home
    } else if let Some(resto) = caminho.strip_prefix("~/") {
        format!("{home}/{resto}")
    } else {
        caminho.to_string()
    }
}

/// Aplica as regras aos fatos (sempre os 9 itens, na ordem fixa).
pub fn verificar(fatos: &Fatos) -> Vec<Item> {
    vec![
        item_binario(
            "rust",
            "Rust estável",
            &fatos.rustc,
            "só para compilar o motor",
            "rustup toolchain install stable",
            Estado::Aviso,
        ),
        item_binario(
            "git",
            "git",
            &fatos.git,
            "não encontrado",
            "sudo apt install git",
            Estado::Aviso,
        ),
        if fatos.kvm {
            Item {
                id: "kvm",
                rotulo: "/dev/kvm acessível",
                estado: Estado::Ok,
                detalhe: "leitura e escrita ok".to_string(),
                comando: String::new(),
            }
        } else {
            Item {
                id: "kvm",
                rotulo: "/dev/kvm acessível",
                estado: Estado::Critico,
                detalhe: "sem leitura/escrita em /dev/kvm".to_string(),
                comando: "sudo usermod -aG kvm $USER".to_string(),
            }
        },
        item_qemu(fatos),
        if fatos.docker {
            Item {
                id: "docker",
                rotulo: "Docker",
                estado: Estado::Ok,
                detalhe: "daemon respondendo".to_string(),
                comando: String::new(),
            }
        } else {
            Item {
                id: "docker",
                rotulo: "Docker",
                estado: Estado::Aviso,
                detalhe: "daemon inacessível ou fora do grupo docker".to_string(),
                comando: "sudo usermod -aG docker $USER".to_string(),
            }
        },
        item_binario(
            "clickable",
            "clickable",
            &fatos.clickable,
            "não encontrado (só para ▶ Rodar)",
            "sudo snap install clickable",
            Estado::Aviso,
        ),
        match &fatos.lomiri {
            Some(v) => Item {
                id: "lomiri",
                rotulo: "Qt 5.15 + Lomiri no host",
                estado: Estado::Ok,
                detalhe: v.clone(),
                comando: String::new(),
            },
            None => Item {
                id: "lomiri",
                rotulo: "Qt 5.15 + Lomiri no host",
                estado: Estado::Critico,
                detalhe: "pacotes ausentes".to_string(),
                comando: "sudo apt install libqt5qml5 qml-module-lomiri-components".to_string(),
            },
        },
        if fatos.disco_gb >= DISCO_MINIMO_GB {
            Item {
                id: "disco",
                rotulo: "Espaço em disco",
                estado: Estado::Ok,
                detalhe: format!("{} GB livres", fatos.disco_gb),
                comando: String::new(),
            }
        } else {
            Item {
                id: "disco",
                rotulo: "Espaço em disco",
                estado: Estado::Critico,
                detalhe: format!(
                    "{} GB livres (precisa {DISCO_MINIMO_GB} GB)",
                    fatos.disco_gb
                ),
                comando: String::new(),
            }
        },
        if fatos.ssh {
            Item {
                id: "ssh",
                rotulo: "SSH para o emulador",
                estado: Estado::Ok,
                detalhe: "o uStudio cria a própria chave (não mexe no seu ~/.ssh)".to_string(),
                comando: String::new(),
            }
        } else {
            Item {
                id: "ssh",
                rotulo: "SSH para o emulador",
                estado: Estado::Aviso,
                detalhe: "faltam ssh ou ssh-keygen (para falar com a VM)".to_string(),
                comando: "sudo apt install openssh-client".to_string(),
            }
        },
    ]
}

/// Item de binário com versão: presente vira ok, ausente vira a severidade dada.
fn item_binario(
    id: &'static str,
    rotulo: &'static str,
    saida: &Option<String>,
    detalhe_falta: &str,
    comando: &str,
    falta: Estado,
) -> Item {
    match saida {
        Some(v) => Item {
            id,
            rotulo,
            estado: Estado::Ok,
            detalhe: v.clone(),
            comando: String::new(),
        },
        None => Item {
            id,
            rotulo,
            estado: falta,
            detalhe: detalhe_falta.to_string(),
            comando: comando.to_string(),
        },
    }
}

/// Item do QEMU: ausente ou abaixo do mínimo é crítico e cita o mínimo.
fn item_qemu(fatos: &Fatos) -> Item {
    const ROTULO: &str = "QEMU ≥ 9.0";
    let ausente = |detalhe: String| Item {
        id: "qemu",
        rotulo: ROTULO,
        estado: Estado::Critico,
        detalhe,
        comando: "sudo apt install qemu-system-x86".to_string(),
    };
    match &fatos.qemu {
        None => ausente(format!("{} não encontrado", bin_qemu(fatos.qemu_bin))),
        Some(saida) => match versao_de(saida) {
            Some((maior, menor, _)) if (maior, menor) >= QEMU_MINIMO => Item {
                id: "qemu",
                rotulo: ROTULO,
                estado: Estado::Ok,
                detalhe: format!("{saida} ({})", fatos.qemu_bin),
                comando: String::new(),
            },
            Some((maior, menor, micro)) => ausente(format!(
                "versão {maior}.{menor}.{micro} (precisa ≥ {}.{})",
                QEMU_MINIMO.0, QEMU_MINIMO.1
            )),
            None => ausente(format!("versão ilegível: {saida}")),
        },
    }
}

/// Nome do binário procurado para a mensagem (vazio = nenhum tentado).
fn bin_qemu(qemu_bin: &str) -> &str {
    if qemu_bin.is_empty() {
        "qemu-system-x86_64"
    } else {
        qemu_bin
    }
}

/// Pior estado da lista (`"critico"`, `"aviso"` ou `"ok"`).
pub fn resumo(itens: &[Item]) -> &'static str {
    let mut pior = Estado::Ok;
    for item in itens {
        pior = match (pior, item.estado) {
            (_, Estado::Critico) | (Estado::Critico, _) => Estado::Critico,
            (_, Estado::Aviso) | (Estado::Aviso, _) => Estado::Aviso,
            _ => Estado::Ok,
        };
    }
    match pior {
        Estado::Critico => "critico",
        Estado::Aviso => "aviso",
        Estado::Ok => "ok",
    }
}

/// Palavra do protocolo para a ponte.
fn palavra(estado: Estado) -> &'static str {
    match estado {
        Estado::Ok => "ok",
        Estado::Aviso => "aviso",
        Estado::Critico => "critico",
    }
}

/// Serializa para a ponte (`"id|rotulo|estado|detalhe|comando"`, um por linha).
pub fn para_linhas(itens: &[Item]) -> String {
    itens
        .iter()
        .map(|i| {
            format!(
                "{}|{}|{}|{}|{}",
                i.id,
                i.rotulo,
                palavra(i.estado),
                sem_barra(&i.detalhe),
                sem_barra(&i.comando)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// O protocolo separa por `|`: achata o separador que vier no texto.
fn sem_barra(texto: &str) -> String {
    texto.replace('|', "/")
}

/// Lê o sistema real (binário do clickable e pasta vindos do `config.toml`).
pub fn coletar(clickable_bin: &str, pasta_projetos: &str) -> Fatos {
    let (qemu_bin, qemu) = achar_qemu();
    Fatos {
        rustc: versao_de_bin("rustc"),
        git: versao_de_bin("git"),
        kvm: kvm_acessivel(),
        qemu,
        qemu_bin,
        docker: docker_ok(),
        clickable: versao_de_bin(clickable_bin),
        lomiri: lomiri_host(),
        disco_gb: disco_gb(pasta_projetos),
        ssh: tem_ssh(),
    }
}

/// Teto (s) de cada sonda externa: `docker info` com o daemon travado não prende o doctor.
const TETO_SONDA_S: &str = "10";

/// Primeira linha de `<bin> --version` (`None` quando não roda).
fn versao_de_bin(bin: &str) -> Option<String> {
    let saida = std::process::Command::new("timeout")
        .args(["--kill-after=2", TETO_SONDA_S, bin, "--version"])
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    linha_versao(
        &String::from_utf8_lossy(&saida.stdout),
        &String::from_utf8_lossy(&saida.stderr),
    )
}

/// Linha da versão: a primeira com número `X.Y`, senão a primeira não vazia.
/// Olha o stderr também: o clickable escreve a versão lá, e o snap dele
/// pode pôr avisos de conexão antes no stdout.
fn linha_versao(stdout: &str, stderr: &str) -> Option<String> {
    let linhas: Vec<String> = stdout
        .lines()
        .chain(stderr.lines())
        .map(|l| sem_ansi(l).trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    linhas
        .iter()
        .find(|l| versao_de(l).is_some())
        .or(linhas.first())
        .cloned()
}

/// Tira sequências ANSI (`clickable --version` colore a saída).
fn sem_ansi(texto: &str) -> String {
    let mut limpo = String::with_capacity(texto.len());
    let mut fuga = false;
    for c in texto.chars() {
        if fuga {
            if c == 'm' {
                fuga = false;
            }
        } else if c == '\u{1b}' {
            fuga = true;
        } else {
            limpo.push(c);
        }
    }
    limpo
}

/// QEMU x86_64, senão o ARM (`""` quando nenhum existe).
fn achar_qemu() -> (&'static str, Option<String>) {
    for bin in ["qemu-system-x86_64", "qemu-system-aarch64"] {
        if let Some(v) = versao_de_bin(bin) {
            return (bin, Some(v));
        }
    }
    ("", None)
}

/// `/dev/kvm` abre para leitura e escrita (só abre; sem ioctl).
fn kvm_acessivel() -> bool {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/kvm")
        .is_ok()
}

/// Daemon do Docker respondendo.
fn docker_ok() -> bool {
    std::process::Command::new("timeout")
        .args(["--kill-after=2", TETO_SONDA_S, "docker", "info"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Pacotes que o app precisa para rodar: o runtime do QML (o `.deb` depende
/// dele) e o módulo Lomiri. Não o `qtbase5-dev`: é só de desenvolvimento e o
/// `.deb` não o instala (issue #12).
const PACOTE_QT: &str = "libqt5qml5";
const PACOTE_LOMIRI: &str = "qml-module-lomiri-components";

/// Versões dos pacotes do host (`None` quando algum falta).
fn lomiri_host() -> Option<String> {
    lomiri_com(pacote_versao)
}

/// [`lomiri_host`] com a consulta de pacote injetável (testes).
fn lomiri_com(versao: impl Fn(&str) -> Option<String>) -> Option<String> {
    let qt = versao(PACOTE_QT)?;
    let lomiri = versao(PACOTE_LOMIRI)?;
    Some(format!("{qt} / {lomiri}"))
}

/// Versão instalada do pacote deb (`None` quando ausente).
fn pacote_versao(pacote: &str) -> Option<String> {
    let saida = std::process::Command::new("dpkg-query")
        .args(["-W", "-f=${Version}", pacote])
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    let versao = String::from_utf8_lossy(&saida.stdout).trim().to_string();
    if versao.is_empty() {
        None
    } else {
        Some(versao)
    }
}

/// A pasta mais próxima que existe (a própria, ou a primeira acima dela): é o disco dela que se mede.
/// Pasta que ainda vai ser criada, como a das imagens num outro disco, fica no disco do pai.
fn pasta_existente(caminho: &str) -> String {
    let mut p = std::path::Path::new(caminho);
    while !p.exists() {
        match p.parent() {
            Some(pai) if !pai.as_os_str().is_empty() => p = pai,
            _ => return expandir("~"),
        }
    }
    p.to_string_lossy().into_owned()
}

/// GB livres no disco (`0` quando não dá para medir).
pub fn disco_gb(pasta_projetos: &str) -> u64 {
    let pasta = pasta_existente(&expandir(pasta_projetos));
    let saida = std::process::Command::new("df")
        .args(["-BG", "--output=avail", &pasta])
        .output();
    let saida = match saida {
        Ok(s) if s.status.success() => s,
        _ => return 0,
    };
    String::from_utf8_lossy(&saida.stdout)
        .lines()
        .nth(1)
        .and_then(|l| {
            l.chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .ok()
        })
        .unwrap_or(0)
}

/// `ssh` e `ssh-keygen` no computador: o uStudio cria a própria chave para falar com a VM
/// (não precisa de chave nenhuma em `~/.ssh`).
fn tem_ssh() -> bool {
    crate::processos::tem_bin("ssh") && crate::processos::tem_bin("ssh-keygen")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Todos os fatos bons (cada teste apaga o que quer simular).
    fn fatos_bons() -> Fatos {
        Fatos {
            rustc: Some("rustc 1.82.0".to_string()),
            git: Some("git version 2.43.0".to_string()),
            kvm: true,
            qemu: Some("QEMU emulator version 9.2.0".to_string()),
            qemu_bin: "qemu-system-x86_64",
            docker: true,
            clickable: Some("Click 8.10".to_string()),
            lomiri: Some("5.15.19 / 1.3.5908".to_string()),
            disco_gb: 48,
            ssh: true,
        }
    }

    /// Versão completa no meio do texto.
    #[test]
    fn versao_qemu_completa() {
        assert_eq!(
            versao_de("QEMU emulator version 9.2.0 (Debian 1:9.2.0+ds-1)"),
            Some((9, 2, 0))
        );
    }

    /// O clickable escreve a versão (colorida) no stderr; o snap avisa antes.
    #[test]
    fn versao_no_stderr_e_depois_de_avisos() {
        assert_eq!(
            linha_versao("", "\u{1b}[92mclickable 8.10.0\u{1b}[0m\nlatest!"),
            Some("clickable 8.10.0".to_string())
        );
        assert_eq!(
            linha_versao("Missing connection(s). You can add\n", "clickable 8.10.0\n"),
            Some("clickable 8.10.0".to_string())
        );
        assert_eq!(
            linha_versao("git version 2.43.0\n", "aviso 1.2"),
            Some("git version 2.43.0".to_string())
        );
        assert_eq!(linha_versao("", ""), None);
    }

    /// Versão curta e texto sem número.
    #[test]
    fn versao_curta_e_ausente() {
        assert_eq!(versao_de("git version 2.43"), Some((2, 43, 0)));
        assert_eq!(versao_de("sem número aqui"), None);
    }

    /// Sempre os 9 itens, na ordem fixa (a tela nunca mostra lista vazia).
    #[test]
    fn nove_itens_em_ordem_fixa() {
        let itens = verificar(&fatos_bons());
        let ids: Vec<&str> = itens.iter().map(|i| i.id).collect();
        assert_eq!(
            ids,
            vec![
                "rust",
                "git",
                "kvm",
                "qemu",
                "docker",
                "clickable",
                "lomiri",
                "disco",
                "ssh"
            ]
        );
    }

    /// Quem instalou só o `.deb` (runtime do Qt + módulo Lomiri, sem o
    /// `qtbase5-dev`) não vê "pacotes ausentes" (issue #12).
    #[test]
    fn lomiri_nao_exige_pacote_de_desenvolvimento() {
        let instalados = |p: &str| match p {
            "libqt5qml5" => Some("5.15.13".to_string()),
            "qml-module-lomiri-components" => Some("1.3.5908".to_string()),
            _ => None,
        };
        assert_eq!(lomiri_com(instalados).as_deref(), Some("5.15.13 / 1.3.5908"));
        let sem_lomiri = |p: &str| (p == "libqt5qml5").then(|| "5.15.13".to_string());
        assert_eq!(lomiri_com(sem_lomiri), None);
    }

    /// Binário ausente classifica: qemu é crítico, clickable é aviso.
    #[test]
    fn binarios_ausentes_classificam() {
        let mut f = fatos_bons();
        f.qemu = None;
        f.qemu_bin = "";
        f.clickable = None;
        f.rustc = None;
        let itens = verificar(&f);
        let estado = |id: &str| {
            itens
                .iter()
                .find(|i| i.id == id)
                .map(|i| i.estado)
                .expect(id)
        };
        assert_eq!(estado("qemu"), Estado::Critico);
        assert_eq!(estado("clickable"), Estado::Aviso);
        assert_eq!(estado("rust"), Estado::Aviso);
        let qemu = itens.iter().find(|i| i.id == "qemu").expect("qemu");
        assert!(
            qemu.detalhe.contains("não encontrado"),
            "detalhe: {}",
            qemu.detalhe
        );
        assert!(!qemu.comando.is_empty());
    }

    /// QEMU abaixo do 9.0 é crítico e cita o mínimo; 9.0 e 10 passam.
    #[test]
    fn qemu_antigo_recusa() {
        let mut f = fatos_bons();
        f.qemu = Some("QEMU emulator version 8.1.0".to_string());
        let itens = verificar(&f);
        let qemu = itens.iter().find(|i| i.id == "qemu").expect("qemu");
        assert_eq!(qemu.estado, Estado::Critico);
        assert!(qemu.detalhe.contains("9.0"), "detalhe: {}", qemu.detalhe);

        for boa in [
            "QEMU emulator version 9.0.0",
            "QEMU emulator version 10.1.2",
        ] {
            f.qemu = Some(boa.to_string());
            let qemu = verificar(&f)
                .into_iter()
                .find(|i| i.id == "qemu")
                .expect("qemu");
            assert_eq!(qemu.estado, Estado::Ok, "versão: {boa}");
        }
    }

    /// Sem KVM o item é crítico e o resumo da tela também.
    #[test]
    fn kvm_bloqueia_emulador() {
        let mut f = fatos_bons();
        f.kvm = false;
        let itens = verificar(&f);
        let kvm = itens.iter().find(|i| i.id == "kvm").expect("kvm");
        assert_eq!(kvm.estado, Estado::Critico);
        assert!(kvm.comando.contains("kvm"), "comando: {}", kvm.comando);
        assert_eq!(resumo(&itens), "critico");
    }

    /// O item de SSH não manda criar chave em `~/.ssh`: o uStudio tem a própria; só pede os programas.
    #[test]
    fn ssh_pede_os_programas_e_nao_uma_chave() {
        let ok = verificar(&fatos_bons());
        let item = ok.iter().find(|i| i.id == "ssh").expect("item");
        assert!(item.detalhe.contains("própria chave") && item.comando.is_empty(), "{item:?}");
        let mut f = fatos_bons();
        f.ssh = false;
        let ruim = verificar(&f);
        let item = ruim.iter().find(|i| i.id == "ssh").expect("item");
        assert_eq!(item.comando, "sudo apt install openssh-client");
        assert!(!item.comando.contains("ssh-keygen -t"), "não manda criar chave");
    }

    /// Resumo é o pior estado: ok, aviso ou critico.
    #[test]
    fn resumo_pior_estado() {
        assert_eq!(resumo(&verificar(&fatos_bons())), "ok");
        let mut f = fatos_bons();
        f.ssh = false;
        assert_eq!(resumo(&verificar(&f)), "aviso");
        f.kvm = false;
        assert_eq!(resumo(&verificar(&f)), "critico");
    }

    /// Protocolo da ponte, um campo por coluna, estado em palavra.
    #[test]
    fn linhas_para_qml() {
        let linhas = para_linhas(&verificar(&fatos_bons()));
        let linhas: Vec<&str> = linhas.lines().collect();
        assert_eq!(linhas.len(), 9);
        assert!(linhas[0].starts_with("rust|Rust estável|ok|"));
        assert_eq!(linhas[0].split('|').count(), 5);
        let mut f = fatos_bons();
        f.qemu = None;
        f.qemu_bin = "";
        let texto = para_linhas(&verificar(&f));
        let criticas: Vec<&str> = texto
            .lines()
            .filter(|l| l.split('|').nth(2) == Some("critico"))
            .collect();
        assert!(criticas.iter().any(|l| l.starts_with("qemu|")));
    }

    /// Disco no limite passa; abaixo é crítico.
    #[test]
    fn pasta_existente_sobe_ate_o_que_existe() {
        let tmp = std::env::temp_dir();
        let fundo = tmp.join("ustudio-nao-existe").join("a").join("b");
        assert_eq!(pasta_existente(&fundo.to_string_lossy()), tmp.to_string_lossy());
        assert_eq!(pasta_existente(&tmp.to_string_lossy()), tmp.to_string_lossy());
        // Sem nada que exista no caminho, mede a casa (`~`).
        assert_eq!(pasta_existente("sem/raiz/nenhuma"), expandir("~"));
    }

    #[test]
    fn disco_no_limite() {
        let mut f = fatos_bons();
        f.disco_gb = 8;
        let disco = verificar(&f)
            .into_iter()
            .find(|i| i.id == "disco")
            .expect("disco");
        assert_eq!(disco.estado, Estado::Ok);
        f.disco_gb = 7;
        let disco = verificar(&f)
            .into_iter()
            .find(|i| i.id == "disco")
            .expect("disco");
        assert_eq!(disco.estado, Estado::Critico);
        assert!(disco.detalhe.contains("8 GB"), "detalhe: {}", disco.detalhe);
    }

    /// `~` e `~/…` expandem pelo HOME; absoluto passa direto.
    #[test]
    fn caminhos_do_config() {
        let home = std::env::var("HOME").expect("HOME");
        assert_eq!(expandir("~"), home);
        assert_eq!(expandir("~/uStudio"), format!("{home}/uStudio"));
        assert_eq!(expandir("/tmp/x"), "/tmp/x".to_string());
    }

    /// Coleta real devolve os 9 itens (fumaça: roda no sistema de verdade).
    #[test]
    fn coletar_devolve_nove() {
        let fatos = coletar("clickable", "~/uStudio");
        let itens = verificar(&fatos);
        assert_eq!(itens.len(), 9);
    }
}
