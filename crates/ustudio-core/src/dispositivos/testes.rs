//! Testes do gerente de dispositivos (servidores Unix falsos e `qemu-img` falso no `PATH`).

use super::*;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

fn base_temp(nome: &str) -> PathBuf {
    let base = std::env::temp_dir().join(nome);
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("base temp");
    base
}

fn disp_novo(base: &Path, nome: &str) -> Dispositivo {
    criar_em(base, nome, "fp5", "noble", 3072, 4).expect("cria")
}

/// 6 perfis de fábrica, sem resolução chutada (`billie2` sem tela).
#[test]
fn perfis_seis_e_sem_chute() {
    assert_eq!(
        PERFIS.len(),
        6,
        "fábrica: {:?}",
        PERFIS.iter().map(|p| p.id).collect::<Vec<_>>()
    );
    assert_eq!(nome_aparelho("billie2"), Some("OnePlus Nord N100"));
    assert_eq!(perfil("fp5").and_then(|p| p.tela), Some((1224, 2700)));
    assert_eq!(perfil("nokia"), None);
    // Confirmados em devices.ubuntu-touch.io (2026-10-23).
    assert_eq!(perfil("billie2").and_then(|p| p.tela), Some((720, 1600)));
    assert_eq!(perfil("billie2").and_then(|p| p.polegadas), Some(6.52));
    assert_eq!(
        perfil("billie2").map(|p| p.alvos),
        Some(&["24.04", "20.04"][..])
    );
    assert_eq!(perfil("mimir").and_then(|p| p.tela), Some((2560, 1600)));
    assert_eq!(perfil("mimir").and_then(|p| p.polegadas), Some(12.6));
    assert_eq!(perfil("fp5").and_then(|p| p.polegadas), Some(6.46));
    // A página do Quintus não informa a tela: segue sem chute.
    assert_eq!(perfil("algiz").and_then(|p| p.tela), None);
    assert_eq!(perfil("algiz").and_then(|p| p.polegadas), None);
}

/// Compatibilidade aparelho ↔ versão (vazio = a confirmar, combina).
#[test]
fn combina_versao() {
    assert!(combina("fp5", "24.04"));
    assert!(combina("fp5", "20.04"));
    assert!(!combina("mimameid", "24.04"));
    assert!(combina("mimameid", "20.04"));
    assert!(combina("mimir", "24.04"));
    assert!(combina("billie2", "20.04"));
    assert!(!combina("nokia", "24.04"));
}

/// Amostra com stubs — payload em português, sem QEMU de verdade.
#[test]
fn amostra_hospedeiro_com_stubs() {
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp("m24-amostra-base");
    let disco_ok = base.join("imagens");
    std::fs::create_dir_all(&disco_ok).expect("pasta");
    let fontes = super::Fontes {
        base: &base,
        registro_processos: &base.join("rodando.log"),
        pastas: &[&disco_ok, std::path::Path::new("/inexistente-m24-xyz")],
        bins: &[("qemu-img", true), ("clickable", false)],
    };
    let esperado = format!(
        "aparelhos|0|registrados\nprocessos|0|ativos\nbin|ok|qemu-img\nbin|ausente|clickable\ndisco|ok|{}\ndisco|ausente|/inexistente-m24-xyz",
        disco_ok.display()
    );
    assert_eq!(super::amostrar_em(&fontes), esperado);
}

/// A sonda publica amostras e para sem vazar thread.
#[test]
fn sonda_publica_e_para_sem_vazar() {
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let contador = std::sync::Arc::new(std::sync::Mutex::new(0usize));
    let fonte = {
        let contador = contador.clone();
        move || {
            let mut n = contador.lock().unwrap_or_else(|e| e.into_inner());
            *n += 1;
            format!("sonda|ok|{n}")
        }
    };
    let mut sonda = super::Sonda::iniciar(5, fonte).expect("inicia");
    std::thread::sleep(std::time::Duration::from_millis(100));
    sonda.parar();
    let n = *contador.lock().unwrap_or_else(|e| e.into_inner());
    assert!(n >= 3, "amostrou: {n}");
    assert_eq!(
        super::ultima_amostra(),
        format!("sonda|ok|{n}"),
        "última publicada"
    );
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(
        *contador.lock().unwrap_or_else(|e| e.into_inner()),
        n,
        "parada não amostra"
    );
}

/// A entrada de produção publica amostra real e para sem vazar.
#[test]
fn sonda_padrao_publica_e_para() {
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    super::sonda_parar();
    super::sonda_iniciar(100, "/tmp").expect("liga");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let payload = super::ultima_amostra();
    assert!(
        payload.starts_with("aparelhos|"),
        "cabeçalho: {payload}"
    );
    for fonte in ["processos|", "\nbin|", "\ndisco|"] {
        assert!(payload.contains(fonte), "tem {fonte}: {payload}");
    }
    assert!(super::sonda_parar(), "estava ligada");
    assert!(!super::sonda_parar(), "segunda para dá falso");
}

/// Criar lista reler; recusas não escrevem nada.
#[test]
fn criar_listar_apagar() {
    let base = base_temp("ustudio-t4-registro");
    assert!(listar_em(&base).is_empty());
    let disp = disp_novo(&base, "fp5");
    assert_eq!((disp.vnc, disp.ssh), (1, 22201));
    let segundo = criar_em(&base, "volla22", "mimameid", "focal", 2048, 2).expect("cria");
    assert_eq!((segundo.vnc, segundo.ssh), (2, 22202));
    let nomes: Vec<_> = listar_em(&base).iter().map(|d| d.nome.clone()).collect();
    assert_eq!(nomes, vec!["fp5".to_string(), "volla22".to_string()]);
    assert!(
        criar_em(&base, "fp5", "fp5", "noble", 3072, 4).is_err_and(|e| e.contains("já existe"))
    );
    assert!(criar_em(&base, "FP5", "fp5", "noble", 3072, 4).is_err());
    assert!(criar_em(&base, "novo", "nokia", "noble", 3072, 4)
        .is_err_and(|e| e.contains("desconhecido")));
    assert!(
        criar_em(&base, "novo", "fp5", "jammy", 3072, 4).is_err_and(|e| e.contains("canal"))
    );
    assert!(criar_em(&base, "novo", "fp5", "noble", 512, 4).is_err_and(|e| e.contains("RAM")));
    assert!(criar_em(&base, "novo", "fp5", "noble", 3072, 32).is_err_and(|e| e.contains("CPU")));
    apagar_em(&base, "fp5").expect("apaga");
    assert_eq!(listar_em(&base).len(), 1);
    apagar_em(&base, "fp5").expect_err("fora do registro");
    let _ = std::fs::remove_dir_all(&base);
}

/// Bordas das faixas no criar travadas byte a byte.
#[test]
fn criar_faixas_travadas() {
    let base = base_temp("ustudio-m61-faixas");
    criar_em(&base, "min", "fp5", "noble", 1024, 1).expect("mínimos");
    criar_em(&base, "max", "fp5", "noble", 16384, 16).expect("máximos");
    assert_eq!(
        criar_em(&base, "rc", "fp5", "noble", 512, 4).expect_err("ram abaixo"),
        "RAM inválida (1024–16384 MB): 512"
    );
    assert_eq!(
        criar_em(&base, "ra", "fp5", "noble", 32768, 4).expect_err("ram acima"),
        "RAM inválida (1024–16384 MB): 32768"
    );
    assert_eq!(
        criar_em(&base, "cb", "fp5", "noble", 2048, 0).expect_err("cpus abaixo"),
        "CPUs inválidas (1–16): 0"
    );
    assert_eq!(
        criar_em(&base, "ca", "fp5", "noble", 2048, 17).expect_err("cpus acima"),
        "CPUs inválidas (1–16): 17"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// A marca casa o argumento inteiro: `ustudio-a` não acha `ustudio-a-2`
/// nem o `ustudio-app` do próprio uStudio.
#[test]
fn cmdline_tem_casa_argumento_inteiro() {
    let mut filho = std::process::Command::new("bash")
        .args(["-c", "exec -a ustudio-a-2 sleep 30"])
        .spawn()
        .expect("filho");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let pid = filho.id();
    let casa = (cmdline_tem(pid, "ustudio-a-2"), cmdline_tem(pid, "ustudio-a"));
    let _ = filho.kill();
    let _ = filho.wait();
    assert_eq!(casa, (true, false));
}

/// Instalar + estado concordam na mesma pasta (fio único, Opção A;
/// red antes da nova assinatura). Pastas distintas não se enxergam.
#[test]
fn instalar_estado_mesma_pasta() {
    let base = base_temp("ustudio-m65-pasta");
    let padrao = dir_imagens(&base, "");
    let fora = base.join("fora");
    let falsa = base.join("falsa.raw");
    std::fs::write(&falsa, b"raw").expect("falsa");
    // Custom primeiro: o padrão continua sem a imagem (sem sobreposição).
    let destino_fora = instalar_imagem_em(&fora, "noble", &falsa).expect("instala fora");
    assert!(
        destino_fora.ends_with("fora/noble/base.raw"),
        "{}",
        destino_fora.display()
    );
    assert!(imagem_pronta(&fora, "noble"));
    assert!(!imagem_pronta(&padrao, "noble"));
    // Padrão: comportamento antigo preservado no fio único.
    let destino = instalar_imagem_em(&padrao, "noble", &falsa).expect("instala");
    assert!(destino.ends_with("images/noble/base.raw"));
    assert!(imagem_pronta(&padrao, "noble"));
    assert!(!imagem_pronta(&padrao, "focal"));
    let _ = std::fs::remove_dir_all(&base);
}

/// URL do CI por canal (o 24.04 sai do job 24.04-1.x, com o nome
/// que o CI publica); o 20.04 saiu do CI e recusa explicando.
#[test]
fn url_imagem_por_canal() {
    let noble = super::url_imagem("noble").expect("noble");
    assert_eq!(
        noble,
        "https://ci.ubports.com/job/ubuntu-touch-rootfs/job/ubports%252F24.04-1.x/lastSuccessfulBuild/artifact/ubuntu-touch-pdk-img-amd64.raw.xz"
    );
    let focal = super::url_imagem("focal").expect_err("focal fora do CI");
    assert!(focal.contains("20.04"), "{focal}");
    super::url_imagem("outro").expect_err("canal");
}

/// Percentual satura e zera sem total.
#[test]
fn pct_satura_e_zero() {
    assert_eq!(super::pct(50, Some(100)), 50);
    assert_eq!(super::pct(0, None), 0);
    assert_eq!(super::pct(200, Some(100)), 100);
    assert_eq!(super::pct(1, Some(3)), 33);
}

/// `file://` baixa, retoma do meio e falha em português.
#[test]
fn baixar_file_resume_e_erro() {
    let base = base_temp("ustudio-t4-baixar");
    let fonte = base.join("fonte.bin");
    let conteudo = vec![7u8; 200_000];
    std::fs::write(&fonte, &conteudo).expect("fonte");
    let url = format!("file://{}", fonte.display());
    let destino = base.join("baixada.bin");
    let mut visitas: Vec<(u8, u64)> = Vec::new();
    let bytes =
        super::baixar_em(&url, &destino, &mut |p, b| visitas.push((p, b))).expect("baixa");
    assert_eq!(bytes, conteudo.len() as u64);
    assert_eq!(std::fs::read(&destino).expect("lê"), conteudo);
    // Retoma do meio: corta e baixa de novo.
    let metade = conteudo.len() as u64 / 2;
    let arq = std::fs::OpenOptions::new()
        .write(true)
        .open(&destino)
        .expect("abre");
    arq.set_len(metade).expect("corta");
    drop(arq);
    let bytes = super::baixar_em(&url, &destino, &mut |_, _| {}).expect("retoma");
    assert_eq!(bytes, conteudo.len() as u64);
    assert_eq!(std::fs::read(&destino).expect("lê2"), conteudo);
    // Origem ausente: erro em português.
    let e =
        super::baixar_em("file:///nada-aqui-xyz", &destino, &mut |_, _| {}).expect_err("falha");
    assert!(e.contains("baixar"), "{e}");
    let _ = std::fs::remove_dir_all(&base);
}

/// `http://` local informa o total e o progresso chega a 100.
#[test]
fn baixar_http_com_total() {
    let base = base_temp("ustudio-t4-http");
    let conteudo = vec![9u8; 100_000];
    std::fs::write(base.join("a.bin"), &conteudo).expect("serve");
    let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").expect("porta");
    let porta = ouvinte.local_addr().expect("addr").port();
    drop(ouvinte);
    let raiz = base.clone();
    let _fundo = std::thread::spawn(move || {
        let _ = std::process::Command::new("python3")
            .args([
                "-m",
                "http.server",
                &porta.to_string(),
                "--directory",
                raiz.to_str().expect("texto"),
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    });
    // Espera o servidor aceitar conexão (até 10 s) em vez de um sono fixo: sob carga 800 ms não bastava.
    for _ in 0..100 {
        if std::net::TcpStream::connect(("127.0.0.1", porta)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let url = format!("http://127.0.0.1:{porta}/a.bin");
    assert!(super::tamanho_remoto(&url).is_some_and(|t| t == 100_000));
    let destino = base.join("b.bin");
    let mut maximo = 0u8;
    let bytes = super::baixar_em(&url, &destino, &mut |p, _| {
        maximo = maximo.max(p);
    })
    .expect("baixa http");
    assert_eq!(bytes, 100_000);
    assert_eq!(maximo, 100, "progresso chega a 100");
    assert_eq!(std::fs::read(&destino).expect("lê"), conteudo);
    let _ = std::fs::remove_dir_all(&base);
}

/// `unxz -t` aprova o íntegro e recusa o corrompido.
#[test]
fn verificar_xz_ok_e_ruim() {
    let base = base_temp("ustudio-t4-xz");
    std::fs::write(base.join("a.txt"), b"0123456789".repeat(100)).expect("txt");
    let saida = std::process::Command::new("xz")
        .args(["-c", "a.txt"])
        .current_dir(&base)
        .output()
        .expect("xz");
    assert!(saida.status.success(), "xz existe");
    std::fs::write(base.join("ok.xz"), &saida.stdout).expect("ok");
    let msg = super::verificar_xz(&base.join("ok.xz")).expect("íntegro");
    assert!(msg.contains("verificado"), "{msg}");
    std::fs::write(base.join("ruim.xz"), "não é xz".as_bytes()).expect("ruim");
    super::verificar_xz(&base.join("ruim.xz")).expect_err("corrompido");
    let _ = std::fs::remove_dir_all(&base);
}

/// Pct da fase 2 vai de 90 a 100 e satura sem total.
#[test]
fn pct_fase2_vai_90_a_100() {
    assert_eq!(super::pct_fase2(0, 100), 90);
    assert_eq!(super::pct_fase2(50, 100), 95);
    assert_eq!(super::pct_fase2(100, 100), 100);
    assert_eq!(super::pct_fase2(200, 100), 100);
    assert_eq!(super::pct_fase2(0, 0), 90);
}

/// Monta um `.xz` real para os testes de descompressão.
fn xz_teste(base: &Path, nome: &str, cru: &[u8]) -> PathBuf {
    std::fs::write(base.join("cru.bin"), cru).expect("cru");
    let saida = std::process::Command::new("xz")
        .args(["-c", "cru.bin"])
        .current_dir(base)
        .output()
        .expect("xz");
    assert!(saida.status.success(), "xz existe");
    let xz = base.join(nome);
    std::fs::write(&xz, &saida.stdout).expect("xz ok");
    xz
}

/// Descomprime ok (90→100 monotônico, parcial some, vira pronta).
#[test]
fn descomprimir_ok_com_progresso() {
    let base = base_temp("ustudio-t4-raw-ok");
    let cru = b"0123456789abcdef".repeat(20_000);
    let xz = xz_teste(&base, "ok.raw.xz", &cru);
    let imgs = base.join("imgs");
    let alvo = imgs.join("noble").join("base.raw");
    let mut pcts: Vec<u8> = Vec::new();
    let msg = super::descomprimir_xz_em("unxz", &xz, &alvo, &mut |p| pcts.push(p))
        .expect("descomprime");
    assert!(msg.contains("pronta"), "{msg}");
    assert_eq!(std::fs::read(&alvo).expect("lê"), cru);
    assert!(!alvo.with_extension("raw.tmp").exists(), "sem parcial");
    assert!(!pcts.is_empty() && pcts[0] == 90, "{pcts:?}");
    assert_eq!(*pcts.last().unwrap(), 100, "{pcts:?}");
    assert!(
        pcts.windows(2).all(|w| w[0] <= w[1]),
        "monotônico: {pcts:?}"
    );
    assert!(super::imagem_pronta(&imgs, "noble"), "liga acha");
    let _ = std::fs::remove_dir_all(&base);
}

/// `.xz` cortado (interrupção) vira erro PT sem parcial nem final.
#[test]
fn descomprimir_cortado_limpa() {
    let base = base_temp("ustudio-t4-raw-corta");
    let cru = b"0123456789abcdef".repeat(20_000);
    let xz = xz_teste(&base, "corta.raw.xz", &cru);
    let tamanho = std::fs::metadata(&xz).expect("meta").len();
    let arq = std::fs::OpenOptions::new()
        .write(true)
        .open(&xz)
        .expect("abre");
    arq.set_len(tamanho * 6 / 10).expect("corta");
    drop(arq);
    let alvo = base.join("base.raw");
    let mut pcts: Vec<u8> = Vec::new();
    let e = super::descomprimir_xz_em("unxz", &xz, &alvo, &mut |p| pcts.push(p))
        .expect_err("cortado");
    assert!(e.contains("descomprimir"), "{e}");
    assert_eq!(pcts.first(), Some(&90), "{pcts:?}");
    assert!(!alvo.with_extension("raw.tmp").exists(), "parcial some");
    assert!(!alvo.exists(), "sem final pela metade");
    let _ = std::fs::remove_dir_all(&base);
}

/// Sem descompactador, erro PT sem criar nada.
#[test]
fn descomprimir_sem_ferramenta() {
    let base = base_temp("ustudio-t4-raw-sem");
    let alvo = base.join("base.raw");
    let e = super::descomprimir_xz_em(
        "/bin/inexistente-xyz",
        &base.join("q.xz"),
        &alvo,
        &mut |_| {},
    )
    .expect_err("sem bin");
    assert!(e.contains("descomprimir"), "{e}");
    assert!(!alvo.exists(), "nada criado");
    let _ = std::fs::remove_dir_all(&base);
}

/// Download corrompido: o erro diz que não está íntegro e o arquivo sai,
/// para a próxima tentativa baixar de novo em vez de "retomar" o mesmo.
#[test]
fn descarga_corrompida_acusa_e_apaga() {
    let base = base_temp("ustudio-t4-corrompido");
    let imgs = base.join("imgs");
    let fonte = base.join("fonte.raw.xz");
    std::fs::write(&fonte, "não é xz".as_bytes()).expect("fonte");
    let url = format!("file://{}", fonte.display());
    super::baixar_iniciar_em(&imgs, "noble", &url).expect("inicia");
    let mut estado = String::new();
    for _ in 0..100 {
        estado = super::estado_descarga(&imgs, "noble");
        if estado.starts_with("erro:") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(estado.contains("não está íntegro"), "estado: {estado}");
    assert!(!imgs.join("noble").join("fonte.raw.xz").exists(), "corrompido sai do disco");
    let _ = std::fs::remove_dir_all(&base);
}

/// O fundo grava o estado; erro de rede aparece em português.
#[test]
fn descarga_thread_atualiza_estado() {
    let base = base_temp("ustudio-t4-fundo");
    let imgs = base.join("imgs");
    std::fs::write(base.join("f.txt"), b"0123456789".repeat(5000)).expect("txt");
    let saida = std::process::Command::new("xz")
        .args(["-c", "f.txt"])
        .current_dir(&base)
        .output()
        .expect("xz");
    assert!(saida.status.success(), "xz existe");
    let fonte = base.join("fonte.raw.xz");
    std::fs::write(&fonte, &saida.stdout).expect("fonte");
    let url = format!("file://{}", fonte.display());
    let id = super::baixar_iniciar_em(&imgs, "noble", &url).expect("inicia");
    assert_eq!(id, "noble");
    let mut estado = String::new();
    for _ in 0..100 {
        estado = super::estado_descarga(&imgs, "noble");
        if estado.starts_with("ok|") || estado.starts_with("erro:") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(estado.starts_with("ok|"), "estado: {estado}");
    assert!(!imgs.join("noble").join("fonte.raw.xz").exists(), "o .xz sai depois de descomprimir (3,4 GB perdidos)");
    // O fim do download descomprime sozinho para `base.raw`.
    let cru = b"0123456789".repeat(5000);
    assert_eq!(
        std::fs::read(imgs.join("noble").join("base.raw")).expect("raw"),
        cru
    );
    assert!(super::imagem_pronta(&imgs, "noble"), "liga acha");
    // Rede morta: erro em português, e chamar de novo tenta de novo.
    let id =
        super::baixar_iniciar_em(&imgs, "focal", "http://127.0.0.1:1/nada").expect("inicia2");
    assert_eq!(id, "focal");
    let mut estado = String::new();
    for _ in 0..150 {
        estado = super::estado_descarga(&imgs, "focal");
        if estado.starts_with("erro:") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(estado.contains("baixar"), "estado: {estado}");
    let _ = std::fs::remove_dir_all(&base);
}

/// Instala a imagem local e o overlay sai do `qemu-img` falso no PATH.
#[test]
fn instalar_imagem_e_overlay() {
    // Troca o PATH do processo: em série com quem roda programas.
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp("ustudio-t4-imagem");
    let falsa = base.join("base-falsa.raw");
    std::fs::write(&falsa, b"raw falsa").expect("falsa");
    let padrao = dir_imagens(&base, "");
    let destino = instalar_imagem_em(&padrao, "noble", &falsa).expect("instala");
    assert!(destino.ends_with("images/noble/base.raw"));
    assert!(imagem_pronta(&padrao, "noble"));
    assert!(!imagem_pronta(&padrao, "focal"));
    instalar_imagem_em(&padrao, "jammy", &falsa).expect_err("canal");
    instalar_imagem_em(&padrao, "noble", &base.join("sem-arquivo.raw")).expect_err("ausente");

    // `qemu-img` falso: só materializa o overlay.
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    crate::teste_util::executavel(&bin.join("qemu-img"), "#!/bin/sh\ntouch \"$8\"\n");
    let caminho = std::env::var_os("PATH").unwrap_or_default();
    let novo = format!("{}:{}", bin.display(), Path::new(&caminho).display());
    std::env::set_var("PATH", &novo);
    let disp = disp_novo(&base, "fp5");
    let overlay = garantir_overlay(&base, &disp, &dir_imagens(&base, "")).expect("overlay");
    assert!(overlay.is_file());
    assert_eq!(
        garantir_overlay(&base, &disp, &dir_imagens(&base, "")).expect("de novo"),
        overlay
    );
    std::env::set_var("PATH", &caminho);
    let _ = std::fs::remove_dir_all(&base);
}

/// Sem imagem no canal, o overlay manda usar o "Baixar imagem".
#[test]
fn overlay_sem_imagem_explica() {
    let base = base_temp("ustudio-t4-sem-imagem");
    let disp = disp_novo(&base, "fp5");
    let erro = garantir_overlay(&base, &disp, &dir_imagens(&base, "")).expect_err("sem base");
    assert!(erro.contains("Baixar imagem"), "{erro}");
    let _ = std::fs::remove_dir_all(&base);
}

/// Linha do QEMU segue a spec, com e sem resolução confirmada.
#[test]
fn args_qemu_golden() {
    let base = base_temp("ustudio-t4-args");
    let disp = disp_novo(&base, "fp5");
    let overlay = PathBuf::from("/b/fp5/disk.qcow2");
    let sock = PathBuf::from("/run/u/ustudio-fp5.qmp");
    let args = args_qemu(&disp, &overlay, &sock, "virgl");
    let linha = args.join(" ");
    assert!(linha.contains("-name ustudio-fp5"), "{linha}");
    assert!(
        linha.contains("-machine q35 -accel kvm -cpu host -smp 4 -m 3072"),
        "{linha}"
    );
    assert!(
        linha.contains("virtio-vga-gl,xres=1224,yres=2700"),
        "{linha}"
    );
    assert!(linha.contains("-vnc 127.0.0.1:1"), "{linha}");
    assert!(linha.contains("hostfwd=tcp:127.0.0.1:22201-:22"), "{linha}");
    assert!(
        linha.contains("unix:/run/u/ustudio-fp5.qmp,server=on,wait=off"),
        "{linha}"
    );
    // O Quintus segue sem resolução confirmada (a página não informa).
    let sem_tela = criar_em(&base, "quintus", "algiz", "focal", 3072, 4).expect("algiz");
    let linha2 = args_qemu(&sem_tela, &overlay, &sock, "virgl").join(" ");
    assert!(
        linha2.contains("-device virtio-vga-gl -display"),
        "{linha2}"
    );
    assert!(!linha2.contains("xres="), "{linha2}");
    let _ = std::fs::remove_dir_all(&base);
}

/// `software` troca o VGA (llvmpipe) mantendo o resto da linha.
#[test]
fn args_qemu_gpu_software() {
    let base = base_temp("ustudio-m53-gpu");
    let disp = disp_novo(&base, "fp5");
    let overlay = PathBuf::from("/b/fp5/disk.qcow2");
    let sock = PathBuf::from("/run/u/ustudio-fp5.qmp");
    let linha = args_qemu(&disp, &overlay, &sock, "software").join(" ");
    assert!(linha.contains("virtio-vga,xres=1224,yres=2700"), "{linha}");
    assert!(!linha.contains("virtio-vga-gl"), "{linha}");
    assert!(linha.contains("-display egl-headless"), "{linha}");
    assert!(
        linha.contains("-machine q35 -accel kvm -cpu host -smp 4 -m 3072"),
        "{linha}"
    );
    ligar_em(&base, "fp5", "metal", &dir_imagens(&base, "")).expect_err("gpu desconhecida");
    ligar_em(&base, "fantasma", "virgl", &dir_imagens(&base, ""))
        .expect_err("fora do registro");
    let _ = std::fs::remove_dir_all(&base);
}

/// Recusa da GPU no ligar travada byte a byte.
#[test]
fn ligar_gpu_travada() {
    let base = base_temp("ustudio-m62-gpu");
    disp_novo(&base, "fp5");
    assert_eq!(
        ligar_em(&base, "fp5", "metal", &base.join("images")).expect_err("desconhecida"),
        "GPU desconhecida (virgl|software): metal"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// A pasta de imagens da config vale no lookup; vazio é o registro.
#[test]
fn dir_imagens_honra_config() {
    let base = base_temp("ustudio-m53-pasta");
    assert_eq!(dir_imagens(&base, ""), base.join("images"));
    assert_eq!(dir_imagens(&base, "  "), base.join("images"));
    let fora = std::env::temp_dir().join("ustudio-m53-pasta-imgs");
    let _ = std::fs::remove_dir_all(&fora);
    std::fs::create_dir_all(fora.join("noble")).expect("dir");
    std::fs::write(fora.join("noble").join("base.raw"), b"raw").expect("raw");
    let fora_txt = fora.to_str().expect("utf8");
    assert_eq!(dir_imagens(&base, fora_txt), fora);
    assert_eq!(
        base_imagem("noble", &dir_imagens(&base, fora_txt)).expect("acha"),
        fora.join("noble").join("base.raw")
    );
    assert!(base_imagem("noble", &dir_imagens(&base, "")).is_none());
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&fora);
}

/// Servidor QMP falso: saudação, capacidades, e as respostas na ordem.
/// Teto de comandos por conexão no servidor falso (todos os clientes
/// mandam 2: `capabilities` + comando; folga para o futuro sem loop cego).
const MAX_COMANDOS: usize = 4;

/// Servidor QMP falso único: até `conexoes` conexões; cada comando
/// não-vazio passa por `rotear`, que devolve os bytes da resposta. O
/// screendump e a coleta de eventos vivem no `rotear` de cada teste.
fn servidor_qmp_unico(
    sock: PathBuf,
    conexoes: usize,
    rotear: impl Fn(&str) -> Vec<u8> + Send + 'static,
) -> std::thread::JoinHandle<()> {
    let _ = std::fs::remove_file(&sock);
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader, Write};
        let ouvido = UnixListener::bind(&sock).expect("bind falso");
        for _ in 0..conexoes {
            let Ok((mut tubo, _)) = ouvido.accept() else {
                break;
            };
            let mut leitor = BufReader::new(tubo.try_clone().expect("clone"));
            tubo.write_all(br#"{"QMP": {"version": {"qemu": {"micro": 0}}}}"#)
                .expect("saudar");
            tubo.write_all(b"\n").expect("nl");
            for _ in 0..MAX_COMANDOS {
                let mut linha = String::new();
                match leitor.read_line(&mut linha) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(_) => break,
                }
                if linha.trim().is_empty() {
                    break;
                }
                let resposta = rotear(linha.trim());
                tubo.write_all(&resposta).expect("responder");
                tubo.write_all(b"\n").expect("nl");
            }
        }
    })
}

/// O QMP mínimo fala com servidor de verdade (falso) e recusa erro.
#[test]
fn qmp_fala_e_recusa() {
    let sock = std::env::temp_dir().join(format!("ustudio-t4-qmp-{}.sock", std::process::id()));
    // Red: um servidor falso para os dois testes (some o duplo).
    let junta = servidor_qmp_unico(sock.clone(), 2, |pedido| {
        if pedido.contains("savevm") {
            br#"{"error": {}}"#.to_vec()
        } else if pedido.contains("query-status") {
            br#"{"return": {"status": "running"}}"#.to_vec()
        } else {
            br#"{"return": {}}"#.to_vec()
        }
    });
    let r = qmp_comando(&sock, r#"{"execute": "query-status"}"#).expect("fala");
    assert!(r.contains("running"), "{r}");
    // Segunda conexão: capabilities + comando com erro.
    let erro = qmp_comando(&sock, r#"{"execute": "savevm"}"#).expect_err("recusa");
    assert!(erro.contains("recusou"), "{erro}");
    junta.join().expect("servidor");
    let _ = std::fs::remove_file(&sock);
}

/// Processo falso: `argv[0]` com a marca (o `/proc` o entrega).
fn proc_falso(marca: &str) -> std::process::Child {
    std::process::Command::new("bash")
        .args(["-c", &format!("exec -a {marca} sleep 120")])
        .spawn()
        .expect("sleep falso")
}

/// Sondagem real — overlay+processo+QMP viram `Pronto`; sem socket, `Ligando`.
#[test]
fn estado_sonda_processo_e_qmp() {
    let base = base_temp("ustudio-t4-sonda");
    let _disp = disp_novo(&base, "sonda");
    assert_eq!(
        estado_em(&base, &dir_imagens(&base, ""), "sonda").expect("estado").0,
        Estado::SemImagem
    );
    std::fs::write(overlay_de(&base, "sonda"), b"falso").expect("overlay");
    assert_eq!(estado_em(&base, &dir_imagens(&base, ""), "sonda").expect("estado").0, Estado::Criado);
    estado_em(&base, &dir_imagens(&base, ""), "fantasma").expect_err("fora do registro");

    let marca = "ustudio-sonda";
    let mut falso = proc_falso(marca);
    // Sem socket: processo vivo, QMP mudo = Ligando.
    assert_eq!(
        estado_em(&base, &dir_imagens(&base, ""), "sonda").expect("estado").0,
        Estado::Ligando
    );
    // Com QMP `running`: Pronto.
    let sock = sock_qmp("sonda");
    let junta = servidor_qmp_unico(sock.clone(), 1, |pedido| {
        if pedido.contains("query-status") {
            br#"{"return": {"status": "running", "singlestep": false}}"#.to_vec()
        } else {
            br#"{"return": {}}"#.to_vec()
        }
    });
    while !sock.exists() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(estado_em(&base, &dir_imagens(&base, ""), "sonda").expect("estado").0, Estado::Pronto);
    junta.join().expect("servidor");
    let _ = falso.kill();
    let _ = falso.wait();
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_file(sock_qmp("sonda"));
}

/// A foto vai pelo monitor humano (`savevm` não existe no QMP), pula os
/// eventos `STOP`/`RESUME` do QEMU e acusa o `Error:` que vem como texto.
#[test]
fn foto_usa_o_monitor_humano_e_acusa_erro() {
    let base = base_temp("ustudio-foto-hmp");
    let _disp = disp_novo(&base, "foto");
    let mut falso = proc_falso("ustudio-foto");
    std::thread::sleep(std::time::Duration::from_millis(100));
    let sock = sock_qmp("foto");
    for (resposta, esperado_ok) in [
        ("Error: no block device can store vmstate for snapshot\\r\\n", false),
        ("", true),
    ] {
        let resposta = resposta.to_string();
        let junta = servidor_qmp_unico(sock.clone(), 1, move |pedido| {
            if pedido.contains("human-monitor-command") && pedido.contains("savevm antes") {
                format!(
                    "{{\"event\": \"STOP\"}}\n{{\"event\": \"RESUME\"}}\n{{\"return\": \"{resposta}\"}}"
                )
                .into_bytes()
            } else if pedido.contains("savevm") {
                br#"{"error": {"class": "CommandNotFound"}}"#.to_vec()
            } else {
                br#"{"return": {}}"#.to_vec()
            }
        });
        let r = foto_em(&base, "foto", "antes");
        junta.join().expect("servidor");
        assert_eq!(r.is_ok(), esperado_ok, "{r:?}");
        if !esperado_ok {
            assert!(r.expect_err("erro").starts_with("foto: Error"), "texto do QEMU");
        }
    }
    let _ = falso.kill();
    let _ = falso.wait();
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_file(sock);
}

/// Resposta do QEMU que não é texto (`{"return": {}}`) não vira "foto salva": é erro.
#[test]
fn foto_com_resposta_ilegivel_falha() {
    let base = base_temp("ustudio-foto-ilegivel");
    let _disp = disp_novo(&base, "fotoruim");
    let mut falso = proc_falso("ustudio-fotoruim");
    std::thread::sleep(std::time::Duration::from_millis(100));
    let sock = sock_qmp("fotoruim");
    let junta = servidor_qmp_unico(sock.clone(), 1, |_| br#"{"return": {}}"#.to_vec());
    let r = foto_em(&base, "fotoruim", "antes");
    junta.join().expect("servidor");
    let erro = r.expect_err("resposta sem texto");
    assert!(erro.contains("ilegível"), "{erro}");
    let _ = falso.kill();
    let _ = falso.wait();
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_file(sock);
}

/// Parar confere: se um processo com a marca continua vivo depois do kill (aqui, um segundo, noutro
/// grupo), é erro, não "Desligado".
#[test]
fn parar_acusa_processo_que_nao_morre() {
    let base = base_temp("ustudio-parar-teimoso");
    let _disp = disp_novo(&base, "teimoso");
    let marca = marca_de("teimoso");
    // A marca não pode aparecer inteira na linha do `bash` (que está no grupo do teste), senão
    // `procurar_pid` o acharia e o kill no grupo derrubaria o próprio teste.
    let script = format!(
        "m={}; setsid bash -c \"exec -a ${{m}}{} sleep 30\" & setsid bash -c \"exec -a ${{m}}{} sleep 30\" & wait",
        &marca[..8],
        &marca[8..],
        &marca[8..]
    );
    let mut pai = std::process::Command::new("bash").args(["-c", &script]).spawn().expect("dois processos");
    for _ in 0..50 {
        if pid_vivo(&base, "teimoso").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    let erro = parar_em(&base, "teimoso").expect_err("o outro continua vivo");
    assert!(erro.contains("não parou"), "{erro}");
    let _ = pai.kill();
    let _ = pai.wait();
    while let Some(pid) = procurar_pid(&marca) {
        matar_grupo(pid);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Todo comando QMP que o app manda existe no QEMU de verdade (o servidor
/// falso aceita qualquer nome e deixou passar o `savevm`). Sem QEMU, pula.
#[test]
fn comandos_qmp_do_app_existem_no_qemu_real() {
    use std::io::Write as _;
    let tem = std::process::Command::new("qemu-system-x86_64")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !tem {
        crate::teste_util::pular_sem("qemu-system-x86_64");
        return;
    }
    let destino = std::env::temp_dir().join("ustudio-qmp-real.ppm");
    let comandos = [
        r#"{"execute": "query-status"}"#.to_string(),
        r#"{"execute": "system_powerdown"}"#.to_string(),
        r#"{"execute": "human-monitor-command", "arguments": {"command-line": "info version"}}"#.to_string(),
        comando_tela(&destino),
        toque_json("fp5", 0.5, 0.5, true, false).expect("toque"),
        r#"{"execute": "quit"}"#.to_string(),
    ];
    let mut filho = std::process::Command::new("timeout")
        .args(["30", "qemu-system-x86_64", "-M", "none", "-nodefaults", "-display", "none", "-qmp", "stdio"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("qemu");
    let mut entrada = filho.stdin.take().expect("stdin");
    entrada.write_all(b"{\"execute\": \"qmp_capabilities\"}\n").expect("caps");
    for c in &comandos {
        entrada.write_all(c.as_bytes()).expect("comando");
        entrada.write_all(b"\n").expect("nl");
    }
    drop(entrada);
    let saida = String::from_utf8_lossy(&filho.wait_with_output().expect("saída").stdout).to_string();
    assert!(!saida.contains("CommandNotFound"), "{saida}");
    assert!(saida.contains("\"return\""), "{saida}");
    let _ = std::fs::remove_file(destino);
}

/// Fábrica apaga só o overlay; com processo vivo, recusa.
#[test]
fn fabrica_apaga_overlay() {
    let base = base_temp("ustudio-t4-fabrica");
    let disp = disp_novo(&base, "faca");
    let _ = disp;
    std::fs::write(overlay_de(&base, "faca"), b"falso").expect("overlay");
    let mut falso = proc_falso("ustudio-faca");
    fabrica_em(&base, "faca").expect_err("ligado recusa");
    let _ = falso.kill();
    let _ = falso.wait();
    // Sem o processo, o pid some do /proc: limpar o resto e restaurar.
    std::thread::sleep(std::time::Duration::from_millis(100));
    fabrica_em(&base, "faca").expect("restaura");
    assert!(!overlay_de(&base, "faca").exists());
    apagar_em(&base, "faca").expect("apaga parado");
    assert!(listar_em(&base).is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

/// Ligar recusa fora do registro, sem imagem e sem QEMU (rápido).
#[test]
fn ligar_recusas_rapidas() {
    // Trava o ambiente global (M6.4: `USTUDIO_QEMU` é processo todo).
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp("ustudio-t4-ligar");
    ligar_em(&base, "fantasma", "virgl", &dir_imagens(&base, ""))
        .expect_err("fora do registro");
    let _ = disp_novo(&base, "novo");
    let erro =
        ligar_em(&base, "novo", "virgl", &dir_imagens(&base, "")).expect_err("sem imagem");
    assert!(erro.contains("Baixar imagem"), "{erro}");
    // `false --version` sai 1: sem QEMU, sem esperar 30 s.
    std::env::set_var("USTUDIO_QEMU", "/bin/false");
    std::fs::write(overlay_de(&base, "novo"), b"falso").expect("overlay");
    let erro = ligar_em(&base, "novo", "virgl", &dir_imagens(&base, "")).expect_err("sem qemu");
    assert!(erro.contains("qemu-system"), "{erro}");
    std::env::remove_var("USTUDIO_QEMU");
    // Foto e voltar com o dispositivo parado recusam explicando.
    foto_em(&base, "novo", "antes").expect_err("parado");
    voltar_em(&base, "novo", "antes").expect_err("parado");
    foto_em(&base, "novo", "tem espaço").expect_err("rótulo");
    parar_em(&base, "novo").expect_err("já parado");
    parar_em(&base, "fantasma").expect_err("fora do registro");
    let _ = std::fs::remove_dir_all(&base);
}

/// Toque vira px da resolução confirmada; sem ela, recusa sem chutar.
#[test]
fn toque_json_golden() {
    let pressionado = toque_json("fp5", 0.5, 0.25, true, false).expect("fp5");
    assert!(
        pressionado.contains(r#""axis": "x", "value": 612"#),
        "{pressionado}"
    );
    assert!(
        pressionado.contains(r#""axis": "y", "value": 675"#),
        "{pressionado}"
    );
    assert!(
        pressionado.contains(r#""down": true, "button": "left""#),
        "{pressionado}"
    );
    let solto = toque_json("fp5", 2.0, -1.0, false, false).expect("limites");
    assert!(solto.contains(r#""value": 1224"#), "{solto}");
    assert!(solto.contains(r#""value": 0"#), "{solto}");
    assert!(solto.contains(r#""down": false"#), "{solto}");
    toque_json("algiz", 0.5, 0.5, true, false).expect_err("sem resolução");
    toque_json("nokia", 0.5, 0.5, true, false).expect_err("desconhecido");
}

/// Na vista girada, o 0..1 corre sobre o quadro exibido (2700×1224
/// no fp5): x exibido vira y do convidado, e vice-versa.
#[test]
fn toque_json_paisagem_golden() {
    let girado = toque_json("fp5", 0.5, 0.25, true, true).expect("paisagem");
    assert!(girado.contains(r#""axis": "x", "value": 306"#), "{girado}");
    assert!(girado.contains(r#""axis": "y", "value": 1350"#), "{girado}");
    assert!(
        girado.contains(r#""down": true, "button": "left""#),
        "{girado}"
    );
    let canto = toque_json("fp5", 2.0, 0.5, false, true).expect("limites");
    assert!(canto.contains(r#""axis": "x", "value": 612"#), "{canto}");
    assert!(canto.contains(r#""axis": "y", "value": 0"#), "{canto}");
    // O centro não se move ao girar.
    let centro_retrato = toque_json("fp5", 0.5, 0.5, true, false).expect("centro");
    let centro_girado = toque_json("fp5", 0.5, 0.5, true, true).expect("centro");
    assert!(
        centro_girado.contains(r#""axis": "x", "value": 612"#),
        "{centro_girado}"
    );
    assert!(
        centro_girado.contains(r#""axis": "y", "value": 1350"#),
        "{centro_girado}"
    );
    assert!(
        centro_retrato.contains(r#""axis": "y", "value": 1350"#),
        "{centro_retrato}"
    );
    toque_json("algiz", 0.5, 0.5, true, true).expect_err("sem resolução girada");
}

/// Deslize vira uma rajada só (`down`, interpolados, `up`); sem
/// resolução, recusa sem chutar.
#[test]
fn deslize_json_golden() {
    let ida = deslize_json("fp5", 0.1, 0.1, 0.5, 0.9, false).expect("fp5");
    assert_eq!(ida.matches("input-send-event").count(), 1, "{ida}");
    assert!(ida.contains(r#""axis": "x", "value": 122"#), "{ida}");
    assert!(ida.contains(r#""axis": "y", "value": 270"#), "{ida}");
    assert!(ida.contains(r#""axis": "y", "value": 2430"#), "{ida}");
    assert!(ida.contains(r#""down": true"#), "{ida}");
    assert!(ida.contains(r#""down": false"#), "{ida}");
    // Interpola de verdade (t=3/5), não só os extremos.
    assert!(ida.contains(r#""axis": "x", "value": 416"#), "{ida}");
    assert!(ida.contains(r#""axis": "y", "value": 1566"#), "{ida}");
    // Na vista girada, o 0..1 corre sobre o quadro exibido.
    let girado = deslize_json("fp5", 0.1, 0.1, 0.5, 0.9, true).expect("paisagem");
    assert!(girado.contains(r#""axis": "x", "value": 122"#), "{girado}");
    assert!(girado.contains(r#""axis": "y", "value": 2430"#), "{girado}");
    assert!(girado.contains(r#""axis": "x", "value": 1102"#), "{girado}");
    assert!(girado.contains(r#""axis": "y", "value": 1350"#), "{girado}");
    deslize_json("algiz", 0.1, 0.1, 0.5, 0.9, false).expect_err("sem resolução");
    deslize_json("algiz", 0.1, 0.1, 0.5, 0.9, true).expect_err("sem resolução girada");
}

/// Deslize grampa fora-da-faixa (F1; o toque já travava os limites).
#[test]
fn deslize_json_grampos() {
    let fora = deslize_json("fp5", -0.5, 0.5, 1.5, 0.5, false).expect("grampos");
    assert_eq!(fora.matches("input-send-event").count(), 1, "{fora}");
    assert!(fora.contains(r#""axis": "x", "value": 0"#), "{fora}");
    assert!(fora.contains(r#""axis": "x", "value": 1224"#), "{fora}");
    assert!(fora.contains(r#""axis": "y", "value": 1350"#), "{fora}");
    let fora_girado = deslize_json("fp5", -1.0, 0.5, 2.0, 0.5, true).expect("grampos");
    assert!(
        fora_girado.contains(r#""axis": "y", "value": 2700"#),
        "{fora_girado}"
    );
    assert!(
        fora_girado.contains(r#""axis": "y", "value": 0"#),
        "{fora_girado}"
    );
    assert!(
        fora_girado.contains(r#""axis": "x", "value": 612"#),
        "{fora_girado}"
    );
}

/// Pinça horizontal — centro (612,1350), vetor 0.3 vira 367.2 px
/// para cada lado: começa junta, termina em 245/979 (F3+F4; o formato
/// `mtt` de dois slots segue o esquema do QEMU 11).
#[test]
fn pinca_json_vetor() {
    let abre = pinca_json("fp5", 0.5, 0.5, 0.3, 0.0, false).expect("fp5");
    assert_eq!(abre.matches("input-send-event").count(), 1, "{abre}");
    assert_eq!(abre.matches(r#""type": "begin""#).count(), 2, "{abre}");
    assert!(abre.contains(r#""tracking-id": 1"#), "{abre}");
    assert!(abre.contains(r#""tracking-id": 2"#), "{abre}");
    // Começa junta no centro (dedos em 612/1350 nos dois slots).
    assert!(abre.contains(
        r#"{"type": "mtt", "data": {"type": "begin", "slot": 0, "tracking-id": 1, "axis": "x", "value": 612}}"#
    ), "{abre}");
    assert!(abre.contains(
        r#"{"type": "mtt", "data": {"type": "begin", "slot": 1, "tracking-id": 2, "axis": "x", "value": 612}}"#
    ), "{abre}");
    // Termina na abertura total (245/979, y parado em 1350).
    assert!(abre.contains(r#""axis": "x", "value": 245"#), "{abre}");
    assert!(abre.contains(r#""axis": "x", "value": 979"#), "{abre}");
    assert!(abre.contains(r#""axis": "y", "value": 1350"#), "{abre}");
    assert!(abre.contains(r#""type": "end""#), "{abre}");
    pinca_json("algiz", 0.5, 0.5, 0.3, 0.0, false).expect_err("sem resolução");
}

/// Pinça diagonal usa a distância euclidiana (F3): vetor (0.24,
/// 0.1) vira (293.76, 270.0) px, norma ≈ 399 — termina em (318, 1080) e
/// (906, 1620), cada dedo a 399 px do centro.
#[test]
fn pinca_json_diagonal_euclidiana() {
    let abre = pinca_json("fp5", 0.5, 0.5, 0.24, 0.1, false).expect("diagonal");
    assert_eq!(abre.matches("input-send-event").count(), 1, "{abre}");
    assert!(abre.contains(r#""axis": "x", "value": 318"#), "{abre}");
    assert!(abre.contains(r#""axis": "y", "value": 1080"#), "{abre}");
    assert!(abre.contains(r#""axis": "x", "value": 906"#), "{abre}");
    assert!(abre.contains(r#""axis": "y", "value": 1620"#), "{abre}");
    // Começa junta no centro, como na horizontal (F4).
    assert!(abre.contains(
        r#"{"type": "mtt", "data": {"type": "begin", "slot": 0, "tracking-id": 1, "axis": "x", "value": 612}}"#
    ), "{abre}");
}

/// Em paisagem o vetor gira sem transladar (F3): arrasto +x na
/// vista (0.2) abre na vertical do convidado — 810/1890 herdados do
/// golden antigo, eixo trocado de propósito, x parado em 612.
#[test]
fn pinca_json_paisagem_gira_vetor() {
    let girada = pinca_json("fp5", 0.5, 0.5, 0.2, 0.0, true).expect("paisagem");
    assert!(girada.contains(r#""axis": "x", "value": 612"#), "{girada}");
    assert!(girada.contains(r#""axis": "y", "value": 1890"#), "{girada}");
    assert!(girada.contains(r#""axis": "y", "value": 810"#), "{girada}");
}

/// Pinça grampa nas bordas (F1): vetor 2.0 larga os dedos em 0/1224.
#[test]
fn pinca_json_grampos() {
    let fora = pinca_json("fp5", 0.5, 0.5, 2.0, 0.0, false).expect("grampos");
    assert!(fora.contains(r#""axis": "x", "value": 0"#), "{fora}");
    assert!(fora.contains(r#""axis": "x", "value": 1224"#), "{fora}");
    pinca_json("algiz", 0.5, 0.5, 2.0, 0.0, true).expect_err("sem resolução girada");
}

/// Vetor nulo não abre nem quebra (F4 explícito): os 22 eventos
/// ficam no centro — se o raio inicial voltar, este golden quebra.
#[test]
fn pinca_json_vetor_nulo() {
    let junta = pinca_json("fp5", 0.5, 0.5, 0.0, 0.0, false).expect("nulo");
    assert_eq!(
        junta.matches(r#""axis": "x", "value": 612"#).count(),
        12,
        "{junta}"
    );
    assert_eq!(
        junta.matches(r#""axis": "y", "value": 1350"#).count(),
        10,
        "{junta}"
    );
}

/// Paisagem + vetor estourado grampa nos dois eixos (F1×F3):
/// dedos em (612, 0)/(612, 2700).
#[test]
fn pinca_json_paisagem_grampos() {
    let fora = pinca_json("fp5", 0.5, 0.5, 2.0, 0.0, true).expect("grampos");
    assert!(fora.contains(r#""axis": "x", "value": 612"#), "{fora}");
    assert!(fora.contains(r#""axis": "y", "value": 0"#), "{fora}");
    assert!(fora.contains(r#""axis": "y", "value": 2700"#), "{fora}");
}

/// 0..1 da vista vira px numa função só (red antes de existir).
#[test]
fn ponto_para_unico() {
    assert_eq!(
        ponto_para("fp5", 0.5, 0.25, false).expect("retrato"),
        (612, 675)
    );
    assert_eq!(
        ponto_para("fp5", 0.5, 0.25, true).expect("paisagem"),
        (306, 1350)
    );
    assert_eq!(
        ponto_para("fp5", 2.0, -1.0, false).expect("grampos"),
        (1224, 0)
    );
    ponto_para("nokia", 0.5, 0.5, false).expect_err("desconhecido");
}

/// Girar um PPM P6 90° no sentido horário, byte a byte.
#[test]
fn girar_ppm_golden() {
    fn ppm(larg: u32, alt: u32, px: &[u8]) -> Vec<u8> {
        let mut v = format!("P6\n{larg} {alt}\n255\n").into_bytes();
        v.extend_from_slice(px);
        v
    }
    // 2×3 vira 3×2: o canto de cima-esquerdo vai para cima-direita.
    let antes = ppm(
        2,
        3,
        &[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ],
    );
    let depois = girar_ppm(&antes).expect("gira");
    assert_eq!(
        depois,
        ppm(
            3,
            2,
            &[13, 14, 15, 7, 8, 9, 1, 2, 3, 16, 17, 18, 10, 11, 12, 4, 5, 6]
        )
    );
    girar_ppm(b"P6 falso").expect_err("não é ppm");
    girar_ppm(b"P5\n2 3\n255\n").expect_err("magia errada");
    girar_ppm(&ppm(2, 3, &[1, 2, 3])).expect_err("curto");
    let mut sobrando = ppm(
        2,
        3,
        &[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ],
    );
    sobrando.push(0);
    girar_ppm(&sobrando).expect_err("sobrando");
}

/// A foto com a GPU VirGL explica a saída; outro erro do QEMU passa como veio.
#[test]
fn foto_com_virgl_explica_a_saida() {
    let e = erro_da_foto("Error: virgl is not yet migratable");
    assert!(e.contains("GPU Software") && e.contains("--gpu software"), "{e}");
    assert_eq!(erro_da_foto("Error: disco cheio"), "foto: Error: disco cheio");
}

/// A orientação alterna, persiste e volta; registro antigo sem o
/// campo continua retrato.
#[test]
fn girar_alterna_e_persiste() {
    let base = base_temp("ustudio-m51-giro");
    let _disp = disp_novo(&base, "giro");
    assert!(!orientacao_em(&base, "giro").expect("retrato inicial"));
    assert!(girar_em(&base, "giro").expect("vira paisagem"));
    assert!(orientacao_em(&base, "giro").expect("lê paisagem"));
    assert!(!girar_em(&base, "giro").expect("volta retrato"));
    assert!(!orientacao_em(&base, "giro").expect("lê retrato"));
    // Registro antigo, sem o campo `paisagem`: retrato, e gira normal.
    let antigo = "{\n    \"nome\": \"giro\",\n    \"perfil\": \"fp5\",\n    \"canal\": \"noble\",\n    \"ram_mb\": 3072,\n    \"cpus\": 4,\n    \"vnc\": 1,\n    \"ssh\": 22201\n}\n";
    std::fs::write(json_de(&base, "giro"), antigo).expect("antigo");
    assert!(!orientacao_em(&base, "giro").expect("antigo é retrato"));
    assert!(girar_em(&base, "giro").expect("antigo gira"));
    girar_em(&base, "fantasma").expect_err("fora do registro");
    orientacao_em(&base, "fantasma").expect_err("fora do registro");
    let _ = std::fs::remove_dir_all(&base);
}

/// Tecla vira `qcode`; código estranho recusa.
#[test]
fn tecla_json_golden() {
    let volume = tecla_json("volume_up", true).expect("volume");
    assert!(volume.contains(r#""down": true"#), "{volume}");
    assert!(
        volume.contains(r#""type": "qcode", "data": "volume_up""#),
        "{volume}"
    );
    let solta = tecla_json("power", false).expect("power");
    assert!(solta.contains(r#""down": false"#), "{solta}");
    tecla_json("Volume Up", true).expect_err("maiúsculas e espaço");
    tecla_json("", true).expect_err("vazia");
}

/// Servidor QMP que materializa o `screendump` (extrai o `filename`).
fn servidor_tela(sock: PathBuf) -> std::thread::JoinHandle<Vec<String>> {
    servidor_tela_com(sock, b"P6 falso".to_vec())
}

/// Como o `servidor_tela`, mas a tela sai com os bytes dados.
fn servidor_tela_com(sock: PathBuf, tela: Vec<u8>) -> std::thread::JoinHandle<Vec<String>> {
    let _ = std::fs::remove_file(&sock);
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader, Write};
        let ouvido = UnixListener::bind(&sock).expect("bind tela");
        let mut comandos = Vec::new();
        for _ in 0..2 {
            let (mut tubo, _) = ouvido.accept().expect("accept tela");
            let mut leitor = BufReader::new(tubo.try_clone().expect("clone"));
            tubo.write_all(br#"{"QMP": {"version": {"qemu": {"micro": 0}}}}"#)
                .expect("saudar");
            tubo.write_all(b"\n").expect("nl");
            for _ in 0..2 {
                let mut linha = String::new();
                leitor.read_line(&mut linha).expect("ler");
                if linha.trim().is_empty() {
                    break;
                }
                comandos.push(linha.trim().to_string());
                if let Some(inicio) = comandos.last().and_then(|c| c.find("\"filename\": \"")) {
                    let resto = &comandos.last().unwrap()[inicio + 13..];
                    if let Some(fim) = resto.find('"') {
                        std::fs::write(&resto[..fim], &tela).expect("tela");
                    }
                }
                tubo.write_all(br#"{"return": {}}"#).expect("responder");
                tubo.write_all(b"\n").expect("nl");
            }
        }
        comandos
    })
}

/// Retrato e entrada falam com a VM (falsa) de ponta a ponta.
#[test]
fn retrato_e_entrada_ponta_a_ponta() {
    let base = base_temp("ustudio-t5-tela");
    let _disp = disp_novo(&base, "tela");
    retrato_em(&base, "tela").expect_err("parado recusa");
    entrada_em(&base, "tela", "{}").expect_err("parado recusa");
    retrato_em(&base, "fantasma").expect_err("fora do registro");

    let marca = "ustudio-tela";
    let mut falso = proc_falso(marca);
    std::thread::sleep(std::time::Duration::from_millis(100));
    let sock = sock_qmp("tela");
    let junta = servidor_tela(sock.clone());
    let destino = retrato_em(&base, "tela").expect("retrato");
    assert!(destino.ends_with("devices/tela/tela.ppm"));
    assert!(destino.is_file());
    let evento = toque_json("fp5", 0.1, 0.1, true, false).expect("toque");
    entrada_em(&base, "tela", &evento).expect("toque passa");
    drop(junta);
    let _ = falso.kill();
    let _ = falso.wait();
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_file(sock_qmp("tela"));
}

/// Espera o arquivo aparecer (poll de 50 ms até o prazo, sem sleep cego).
fn esperar_arquivo(caminho: &Path, prazo: std::time::Duration) -> bool {
    let voltas = prazo.as_millis() / 50 + 1;
    for _ in 0..voltas {
        if caminho.exists() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    caminho.exists()
}

/// Guarda da cadeia: mata o falso pelo pid, remove o socket,
/// restaura o ambiente e apaga a casa — inclusive em pânico (o `drop`
/// nunca panica: tudo com `let _ =`).
struct GuardaCadeia {
    base: PathBuf,
    nome: String,
    casa: PathBuf,
    sock: PathBuf,
    home_antigo: Option<std::ffi::OsString>,
    qemu_antigo: Option<std::ffi::OsString>,
}

impl GuardaCadeia {
    fn limpar(&self) {
        if let Ok(pid) =
            std::fs::read_to_string(pid_arq_de(&self.base, &self.nome))
        {
            let _ = std::process::Command::new("kill")
                .args(["-9", pid.trim()])
                .status();
        }
        let _ = std::fs::remove_file(&self.sock);
        match &self.home_antigo {
            Some(v) => std::env::set_var("HOME", v),
            None => std::env::remove_var("HOME"),
        }
        match &self.qemu_antigo {
            Some(v) => std::env::set_var("USTUDIO_QEMU", v),
            None => std::env::remove_var("USTUDIO_QEMU"),
        }
        let _ = std::fs::remove_dir_all(&self.casa);
    }
}

impl Drop for GuardaCadeia {
    fn drop(&mut self) {
        self.limpar();
    }
}

/// Registro corrompido vira `Err`, nunca pânico (barreira da cadeia).
#[test]
fn cadeia_registro_corrompido_nao_panica() {
    let base = base_temp("ustudio-m64-corrompido");
    disp_novo(&base, "ruim");
    std::fs::write(json_de(&base, "ruim"), b"{lixo")
        .expect("corrompe");
    assert!(criar_em(&base, "ruim", "fp5", "noble", 2048, 2)
        .is_err_and(|e| e.contains("já existe")));
    assert!(orientacao_em(&base, "ruim").is_err());
    assert!(ligar_em(&base, "ruim", "virgl", &dir_imagens(&base, "")).is_err());
    let _ = std::fs::remove_dir_all(&base);
}

/// QEMU que sai cedo vira `Err` sem deixar socket nem processo
/// (interrupção abrupta não polui a próxima execução; ~30 s pelo prazo).
#[test]
fn ligar_morre_cedo_e_limpo() {
    // Trava o ambiente global (M6.4: `USTUDIO_QEMU` é processo todo).
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp("ustudio-m64-cai");
    disp_novo(&base, "cai");
    std::fs::write(overlay_de(&base, "cai"), b"falso").expect("overlay");
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    crate::teste_util::executavel(&bin.join("qemu-system-x86_64"), "#!/bin/bash\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nexit 3\n");
    let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
    std::env::set_var("USTUDIO_QEMU", bin.join("qemu-system-x86_64"));
    let dir = dir_imagens(&base, "");
    let erro = ligar_em(&base, "cai", "virgl", &dir).expect_err("morre cedo");
    assert!(erro.contains("saiu cedo"), "{erro}");
    assert!(!sock_qmp("cai").exists(), "sem socket vazado");
    assert!(procurar_pid("ustudio-cai").is_none(), "sem processo vazado");
    match qemu_antigo {
        Some(v) => std::env::set_var("USTUDIO_QEMU", v),
        None => std::env::remove_var("USTUDIO_QEMU"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Apagar leva o socket junto (VM caída deixava `ustudio-*.qmp`
/// órfão no runtime; o próximo ligar até tolera, mas o lixo ficava).
#[test]
fn apagar_remove_socket_orfao() {
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp("ustudio-m102-apagar");
    disp_novo(&base, "some");
    std::fs::write(overlay_de(&base, "some"), b"falso").expect("overlay");
    let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
    std::env::set_var("XDG_RUNTIME_DIR", &base);
    let sock = sock_qmp("some");
    std::fs::write(&sock, b"restos de queda").expect("sock orfao");
    super::apagar_em(&base, "some").expect("apaga");
    assert!(!sock.exists(), "socket removido");
    match runtime_antigo {
        Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
        None => std::env::remove_var("XDG_RUNTIME_DIR"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Ligar que falha limpa grupo + socket (o filho subido sem
/// responder não vira órfão nem polui a próxima execução).
#[test]
fn ligar_falha_limpa_grupo_e_socket() {
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp("ustudio-m102-falha");
    disp_novo(&base, "falha");
    std::fs::write(overlay_de(&base, "falha"), b"falso").expect("overlay");
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nfor a in \"$@\"; do\n  case \"$a\" in unix:*) p=${a#unix:}; touch \"${p%%,*}\";;\n  esac\ndone\nexit 3\n");
    let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
    std::env::set_var("XDG_RUNTIME_DIR", &base);
    let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
    std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
    let dir = dir_imagens(&base, "");
    let erro = super::ligar_em(&base, "falha", "software", &dir).expect_err("falha");
    assert!(erro.contains("saiu cedo"), "{erro}");
    assert!(!sock_qmp("falha").exists(), "sem socket vazado");
    assert!(
        procurar_pid("ustudio-falha").is_none(),
        "sem processo vazado"
    );
    match qemu_antigo {
        Some(v) => std::env::set_var("USTUDIO_QEMU", v),
        None => std::env::remove_var("USTUDIO_QEMU"),
    }
    match runtime_antigo {
        Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
        None => std::env::remove_var("XDG_RUNTIME_DIR"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Filho que aparece DEPOIS da primeira varredura (janela de
/// corrida do `setsid -f`) morre no grupo antes do erro.
/// Determinístico pela grade de 1 s do `ligar`: o agente A toca o
/// socket a +1,2 s (mãos limpas, sem a marca no texto) e o agente B
/// nasce tardio a +2,2 s — a 1ª varredura cai em ~2,0 s sem ninguém,
/// a 2ª em ~3,0 s pega o tardio e o mata. A marca chega por arquivo
/// e ambiente para nenhuma cmdline a carregar antes da hora.
/// Dispositivo único por execução (lição M6.4): strays de outra rodada
/// nunca casam o prefixo `pid_vivo`.
#[test]
fn ligar_falha_mata_grupo_tardio() {
    static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let disp = format!("tardio-{unico}");
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp(&format!("ustudio-m102-tardio-{unico}"));
    disp_novo(&base, &disp);
    std::fs::write(overlay_de(&base, &disp), b"falso").expect("overlay");
    let marca = format!("ustudio-{disp}");
    std::fs::write(base.join("mark"), &marca).expect("marca");
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    // Sem `exec -a` (o `dash` não tem): a marca chega por arquivo e
    // ambiente para nenhuma cmdline a carregar antes da hora. O
    // principal só planta os dois agentes e MORRE (`exit 3`, como o
    // falso do teste-irmão) — a cmdline dele carrega `-name`, então
    // ela nunca pode estar viva na 1ª varredura; aqui ela morre em
    // ~ms, a 1ª varredura só chega em ~2 s, guiada pelo toque do A.
    // A toca o socket a +1,2 s e sai; B nasce tardio a +2,2 s e vira
    // o dorminhoco com a marca — a 2ª varredura (+1 s) o encontra.
    crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nsh -c 'sleep 1.2; : > \"$SOCK_TO_TOUCH\"' &\nsh -c 'sleep 2.2; M=$(cat \"$BASE_TARDIO/mark\"); touch \"$BASE_TARDIO/nascido\"; exec sleep 300 \"$M\"' &\nexit 3\n");
    let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
    std::env::set_var("XDG_RUNTIME_DIR", &base);
    let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
    std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
    let base_antiga = std::env::var_os("BASE_TARDIO");
    std::env::set_var("BASE_TARDIO", &base);
    let toque_antigo = std::env::var_os("SOCK_TO_TOUCH");
    std::env::set_var("SOCK_TO_TOUCH", sock_qmp(&disp));
    let dir = dir_imagens(&base, "");
    // Autolimpeza na entrada: rodada anterior que falhou no meio deixa
    // o tardio vivo, e o `estado_em` derivaria `Ligando` do prefixo —
    // só a nossa marca morre aqui, nada alheio casa `ustudio-tardio-N`.
    if let Some(pid) = procurar_pid(&marca) {
        super::matar_grupo(pid);
        for _ in 0..50 {
            if procurar_pid(&marca).is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    let erro = super::ligar_em(&base, &disp, "software", &dir).expect_err("falha");
    assert!(erro.contains("saiu cedo"), "{erro}");
    assert!(!sock_qmp(&disp).exists(), "sem socket vazado");
    // O tardio nasce a +2,2 s; espera limitada em vez de ponto seco.
    for _ in 0..50 {
        if base.join("nascido").is_file() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(base.join("nascido").is_file(), "tardio nasceu");
    // Autolimpeza na saída: em qualquer atraso de relógio que desvie
    // da grade, o tardio não sobrevive para envenenar a próxima rodada.
    if let Some(pid) = procurar_pid(&marca) {
        super::matar_grupo(pid);
        for _ in 0..50 {
            if procurar_pid(&marca).is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    assert!(procurar_pid(&marca).is_none(), "grupo tardio morto");
    match qemu_antigo {
        Some(v) => std::env::set_var("USTUDIO_QEMU", v),
        None => std::env::remove_var("USTUDIO_QEMU"),
    }
    match runtime_antigo {
        Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
        None => std::env::remove_var("XDG_RUNTIME_DIR"),
    }
    match base_antiga {
        Some(v) => std::env::set_var("BASE_TARDIO", v),
        None => std::env::remove_var("BASE_TARDIO"),
    }
    match toque_antigo {
        Some(v) => std::env::set_var("SOCK_TO_TOUCH", v),
        None => std::env::remove_var("SOCK_TO_TOUCH"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Ciclo criar→ligar→parar→apagar ×3 sem restos — o falso
/// some o socket logo após o `ligar` o ver (VM sem QMP: o `parar`
/// cai direto no `matar_grupo`, sem os 20 s de `powerdown`), então
/// cada volta é rápida e o final prova registro vazio, sem socket
/// e sem processo de nenhuma das voltas.
#[test]
fn ciclo_sem_restos_tres_voltas() {
    static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    // Com o pid: duas rodadas (`cargo test` em paralelo ou resto de
    // uma anterior morta no meio) não dividem pasta nem marca.
    let disp = format!("ciclo-{}-{}", std::process::id(), unico);
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp(&format!("ustudio-m102-ciclo-{unico}"));
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    // Fica vivo com a marca visível (`sleep` filho do `sh`: a cmdline
    // do líder guarda o `-name`) até o `parar` levar o grupo.
    crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nfor a in \"$@\"; do\n  case \"$a\" in unix:*) p=${a#unix:}; : > \"${p%%,*}\";;\n  esac\ndone\nsleep 300\n");
    let marca = format!("ustudio-{disp}");
    let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
    std::env::set_var("XDG_RUNTIME_DIR", &base);
    let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
    std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
    let dir = dir_imagens(&base, "");
    if let Some(pid) = procurar_pid(&marca) {
        super::matar_grupo(pid);
    }
    for volta in 0..3 {
        disp_novo(&base, &disp);
        std::fs::write(overlay_de(&base, &disp), b"falso").expect("overlay");
        let estado = super::ligar_em(&base, &disp, "software", &dir).expect("liga");
        assert_eq!(estado, super::Estado::Ligando, "volta {volta}");
        // O QMP cai entre o ligar e o parar (cenário real): sem socket,
        // o `parar` pula os 20 s de `powerdown` e vai direto ao grupo.
        let _ = std::fs::remove_file(sock_qmp(&disp));
        let estado = super::parar_em(&base, &disp).expect("para");
        assert_eq!(estado, super::Estado::Desligado, "volta {volta}");
        super::apagar_em(&base, &disp).expect("apaga");
    }
    assert!(super::listar_em(&base).is_empty(), "registro vazio");
    assert!(!sock_qmp(&disp).exists(), "sem socket vazado");
    assert!(procurar_pid(&marca).is_none(), "sem processo vazado");
    if let Some(pid) = procurar_pid(&marca) {
        super::matar_grupo(pid);
    }
    match qemu_antigo {
        Some(v) => std::env::set_var("USTUDIO_QEMU", v),
        None => std::env::remove_var("USTUDIO_QEMU"),
    }
    match runtime_antigo {
        Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
        None => std::env::remove_var("XDG_RUNTIME_DIR"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// T4 ⋮: fotos do disco (lista e volta com o dispositivo parado, pelo
/// `qemu-img`) e recursos (RAM/CPUs) trocados com ele parado.
#[test]
fn fotos_e_recursos() {
    // Outros testes trocam o PATH por um `qemu-img` falso: em série.
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp(&format!("ustudio-t4-fotos-{}", std::process::id()));
    disp_novo(&base, "fp5");
    assert!(super::fotos_em(&base, "fp5").expect("sem disco").is_empty());
    super::voltar_em(&base, "fp5", "antes").expect_err("sem disco");
    super::recursos_em(&base, "fp5", 2048, 2).expect("recursos");
    let d = super::ler_em(&base, "fp5").expect("relê");
    assert_eq!((d.ram_mb, d.cpus, d.canal.as_str()), (2048, 2, "noble"));
    super::recursos_em(&base, "fp5", 100, 2).expect_err("RAM baixa");
    super::recursos_em(&base, "fantasma", 2048, 2).expect_err("fora do registro");
    if !crate::sistema::tem_bin("qemu-img") {
        eprintln!("sem qemu-img: fotos não testadas");
        return;
    }
    let disco = overlay_de(&base, "fp5");
    let img = |args: &[&str]| {
        let ok = std::process::Command::new("qemu-img").args(args).arg(&disco).status().expect("qemu-img").success();
        assert!(ok, "qemu-img {args:?}");
    };
    // `create` recebe o tamanho depois do arquivo.
    let ok = std::process::Command::new("qemu-img").args(["create", "-q", "-f", "qcow2"]).arg(&disco).arg("1M").status().expect("cria").success();
    assert!(ok);
    img(&["snapshot", "-c", "antes"]);
    img(&["snapshot", "-c", "depois"]);
    assert_eq!(super::fotos_em(&base, "fp5").expect("lista"), vec!["antes", "depois"]);
    super::voltar_em(&base, "fp5", "antes").expect("volta parado");
    super::voltar_em(&base, "fp5", "nenhuma").expect_err("foto que não existe");
    super::voltar_em(&base, "fp5", "a b").expect_err("rótulo");
    let _ = std::fs::remove_dir_all(&base);
}

/// T5 ⧉: o primeiro visualizador VNC instalado, com a porta da tela;
/// sem nenhum, nada.
#[test]
fn janela_separada_escolhe_visualizador() {
    let so = |nomes: &'static [&'static str]| move |b: &str| nomes.contains(&b);
    assert_eq!(comando_janela(2, so(&["vinagre", "remmina"])).expect("remmina"), ["remmina", "-c", "vnc://127.0.0.1:5902"]);
    assert_eq!(comando_janela(1, so(&["vncviewer"])).expect("tiger"), ["vncviewer", "127.0.0.1:1"]);
    assert!(comando_janela(1, so(&[])).is_none());
    let base = base_temp(&format!("ustudio-t5-janela-{}", std::process::id()));
    disp_novo(&base, "fp5");
    let e = abrir_janela_em(&base, "fp5").expect_err("parado");
    assert!(e.contains("ligue"), "{e}");
    let _ = std::fs::remove_dir_all(&base);
}

/// T4 Gerir imagens: lista as baixadas com o tamanho; apagar e atualizar
/// recusam a imagem que um dispositivo usa (o disco dele depende dela).
/// Alguém (outro programa, ou este mesmo) já baixa a imagem: a trava do arquivo o diz, e quem
/// chega depois só acompanha, sem abrir um segundo `curl`.
#[test]
fn download_em_andamento_so_acompanha() {
    let base = base_temp(&format!("ustudio-trava-download-{}", std::process::id()));
    let imgs = base.join("images");
    std::fs::create_dir_all(imgs.join("noble")).expect("pasta");
    let dono = std::fs::File::create(imgs.join("noble").join("descarga.lock")).expect("trava");
    dono.try_lock().expect("o outro processo segura a trava");
    let id = super::baixar_iniciar_em(&imgs, "noble", "file:///nao/existe").expect("acompanha");
    assert_eq!(id, "noble");
    assert_eq!(super::estado_descarga(&imgs, "noble"), "", "não mexeu no estado do outro");
    // Quem espera precisa ver que o outro programa baixa, ou acusaria "parou sem avisar".
    assert!(super::descarga_ativa(&imgs, "noble"), "a trava do outro programa conta como download ativo");
    drop(dono);
    assert!(!super::descarga_ativa(&imgs, "noble"), "solta a trava, ninguém baixa");
    assert!(!super::descarga_ativa(&imgs, "focal"), "canal que nunca baixou");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn gerir_imagens() {
    let base = base_temp(&format!("ustudio-t4-imagens-{}", std::process::id()));
    let imgs = base.join("images");
    for canal in ["noble", "focal"] {
        std::fs::create_dir_all(imgs.join(canal)).expect("canal");
        std::fs::write(imgs.join(canal).join("base.raw"), vec![0u8; 2048]).expect("base");
    }
    disp_novo(&base, "fp5"); // usa noble
    let lista = super::imagens_em(&imgs);
    // O espaço é o de verdade no disco (blocos), não o tamanho aparente do arquivo.
    assert_eq!(lista.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(), ["noble", "focal"]);
    assert!(lista.iter().all(|(_, b)| *b >= 2048 && b % 512 == 0), "{lista:?}");
    assert_eq!(super::dispositivos_da_imagem(&base, "noble"), ["fp5"]);
    assert!(super::dispositivos_da_imagem(&base, "focal").is_empty());
    let e = super::apagar_imagem_em(&base, &imgs, "noble").expect_err("em uso");
    assert!(e.contains("fp5"), "{e}");
    let e = super::atualizar_imagem_em(&base, &imgs, "noble", "http://127.0.0.1:9/x").expect_err("em uso");
    assert!(e.contains("fp5"), "{e}");
    super::apagar_imagem_em(&base, &imgs, "focal").expect("apaga");
    assert!(!imgs.join("focal").exists());
    assert_eq!(super::imagens_em(&imgs).len(), 1);
    super::apagar_imagem_em(&base, &imgs, "outro").expect_err("canal desconhecido");
    let _ = std::fs::remove_dir_all(&base);
}

/// T7 "Desligar VMs ao sair": só os ligados param (cada um em paralelo);
/// o desligado fica de fora da lista.
#[test]
fn desligar_todos_para_so_os_ligados() {
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let unico = std::process::id();
    let (ligado, parado) = (format!("ligado-{unico}"), format!("parado-{unico}"));
    let base = base_temp(&format!("ustudio-t7-sair-{unico}"));
    disp_novo(&base, &ligado);
    disp_novo(&base, &parado);
    std::fs::write(overlay_de(&base, &ligado), b"falso").expect("overlay");
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    // Falso que sai sozinho em 3 s, como um QEMU que atende o powerdown.
    crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nfor a in \"$@\"; do\n  case \"$a\" in unix:*) p=${a#unix:}; : > \"${p%%,*}\";;\n  esac\ndone\nsleep 3\n");
    let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
    std::env::set_var("XDG_RUNTIME_DIR", &base);
    let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
    std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
    let dir = dir_imagens(&base, "");
    super::ligar_em(&base, &ligado, "software", &dir).expect("liga");
    let parados = super::desligar_todos_em(&base);
    assert_eq!(parados, vec![ligado.clone()]);
    assert!(super::pid_vivo(&base, &ligado).is_none(), "desligou");
    match qemu_antigo {
        Some(v) => std::env::set_var("USTUDIO_QEMU", v),
        None => std::env::remove_var("USTUDIO_QEMU"),
    }
    match runtime_antigo {
        Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
        None => std::env::remove_var("XDG_RUNTIME_DIR"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// `parar` com `powerdown` ignorado cai no grupo após os 20 s —
/// o falso segura o socket (QMP tentado, sem resposta) e dorme; o
/// `matar_grupo` leva líder + dorminhoco e o socket cai junto.
#[test]
fn parar_mata_grupo_apos_powerdown_ignorado() {
    static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let disp = format!("teimoso-{unico}");
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = base_temp(&format!("ustudio-m102-teimoso-{unico}"));
    disp_novo(&base, &disp);
    std::fs::write(overlay_de(&base, &disp), b"falso").expect("overlay");
    let marca = format!("ustudio-{disp}");
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    crate::teste_util::executavel(&bin.join("qemu-falso"), "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\nfor a in \"$@\"; do\n  case \"$a\" in unix:*) p=${a#unix:}; : > \"${p%%,*}\";;\n  esac\ndone\nsleep 300\n");
    let runtime_antigo = std::env::var_os("XDG_RUNTIME_DIR");
    std::env::set_var("XDG_RUNTIME_DIR", &base);
    let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
    std::env::set_var("USTUDIO_QEMU", bin.join("qemu-falso"));
    let dir = dir_imagens(&base, "");
    if let Some(pid) = procurar_pid(&marca) {
        super::matar_grupo(pid);
    }
    let estado = super::ligar_em(&base, &disp, "software", &dir).expect("liga");
    assert_eq!(estado, super::Estado::Ligando);
    let estado = super::parar_em(&base, &disp).expect("para pelo grupo");
    assert_eq!(estado, super::Estado::Desligado);
    assert!(!sock_qmp(&disp).exists(), "sem socket vazado");
    assert!(procurar_pid(&marca).is_none(), "grupo morto");
    if let Some(pid) = procurar_pid(&marca) {
        super::matar_grupo(pid);
    }
    match qemu_antigo {
        Some(v) => std::env::set_var("USTUDIO_QEMU", v),
        None => std::env::remove_var("USTUDIO_QEMU"),
    }
    match runtime_antigo {
        Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
        None => std::env::remove_var("XDG_RUNTIME_DIR"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// `matar_grupo` derruba a árvore inteira (líder + filhos),
/// não só o pid — o `kill -9` no líder deixava o filho órfão (probe).
#[test]
fn mata_grupo_mata_arvore() {
    static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let marca = format!("M10ARVORE-{}-{unico}", std::process::id());
    let base = base_temp(&format!("ustudio-m102-arvore-{unico}"));
    let stub = base.join("arvore.sh");
    crate::teste_util::executavel(&stub, &format!(
            "#!/bin/sh\nsh -c 'sleep 300' \"{marca}-FILHO\" &\nexec sh -c 'sleep 300' \"{marca}-LIDER\"\n"
        ));
    // O pai do `setsid -f` sai de imediato: o `wait` volta na hora e
    // colhe o zumbi (sem ele o clippy acusa `spawn` sem `wait`).
    let mut _filho = std::process::Command::new("setsid")
        .arg("-f")
        .arg(&stub)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("sobe a árvore");
    let _ = _filho.wait();
    let lider = format!("{marca}-LIDER");
    let filho = format!("{marca}-FILHO");
    let mut achado = None;
    for _ in 0..50 {
        if let Some(pid) = procurar_pid(&lider) {
            achado = Some(pid);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let pid = achado.expect("líder no ar");
    assert!(procurar_pid(&filho).is_some(), "filho no ar");
    super::matar_grupo(pid);
    for _ in 0..50 {
        if procurar_pid(&lider).is_none() && procurar_pid(&filho).is_none() {
            let _ = std::fs::remove_dir_all(&base);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("árvore sobreviveu: {lider} {filho}");
}

/// A cadeia T4→T5→T6 hermética — nomes únicos por execução (pid),
/// teardown pela guarda (vale em pânico), sem `pkill` nem sleep cego;
/// o QMP é o servidor único e a cópia é a compartilhada com o T6.
#[test]
fn cadeia_integrada_t4_t5_t6() {
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let nome = format!("cadeia-{}", std::process::id());
    let casa = base_temp("ustudio-m64-casa");
    let _ = std::fs::remove_dir_all(&casa);
    let home_antigo = std::env::var_os("HOME");
    let qemu_antigo = std::env::var_os("USTUDIO_QEMU");
    std::env::set_var("HOME", &casa);
    let base = pasta_base().expect("base");
    let sock = sock_qmp(&nome);
    let _guarda = GuardaCadeia {
        base: base.clone(),
        nome: nome.clone(),
        casa: casa.clone(),
        sock: sock.clone(),
        home_antigo,
        qemu_antigo,
    };
    // 1. Os padrões da config chegam como valores: a leitura do
    // `config.toml` é testada na `configuracao` do app.
    let (gpu, ram, cpus, pasta_imagens) = ("software", 2048, 2, "");
    // 2. T4 cria com os padrões (a forma envia vazio).
    let disp = criar_em(&base, &nome, "fp5", "noble", ram, cpus).expect("cria");
    assert_eq!((disp.ram_mb, disp.cpus), (2048, 2));
    // 3. Overlay pronto + QEMU falso (loga os args, dorme nomeado único).
    std::fs::write(overlay_de(&base, &nome), b"falso").expect("overlay");
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    let args_log = base.join("args.txt");
    crate::teste_util::executavel(
        &bin.join("qemu-system-x86_64"),
        &format!(
            "#!/bin/bash\nif [ \"$1\" = \"--version\" ]; then echo falso; exit 0; fi\necho \"$@\" > {}\nshift $#\nexec -a ustudio-{nome} sleep 30\n",
            args_log.display()
        ),
    );
    std::env::set_var("USTUDIO_QEMU", bin.join("qemu-system-x86_64"));
    let mut ppm = b"P6\n2 3\n255\n".to_vec();
    ppm.extend_from_slice(&[
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
    ]);
    // 4. T4 liga com a GPU e a pasta da config; o QMP sobe depois do
    // spawn, como o QEMU real (o `ligar` remove o socket antes). O poll
    // espera o falso spawnar (prazo, sem sleep cego).
    let dir = dir_imagens(&base, pasta_imagens);
    let tela = ppm.clone();
    let entradas = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let rotear_entradas = entradas.clone();
    let junta = std::thread::scope(|s| {
        let liga = s.spawn(|| ligar_em(&base, &nome, gpu, &dir));
        assert!(
            esperar_arquivo(&args_log, std::time::Duration::from_secs(10)),
            "qemu falso não spawnou"
        );
        let junta = servidor_qmp_unico(sock.clone(), 5, move |pedido| {
            if pedido.contains("query-status") {
                br#"{"return": {"status": "running", "running": true}}"#.to_vec()
            } else if let Some(inicio) = pedido.find("\"filename\": \"") {
                let resto = &pedido[inicio + 13..];
                if let Some(fim) = resto.find('"') {
                    std::fs::write(&resto[..fim], &tela).expect("tela");
                }
                br#"{"return": {}}"#.to_vec()
            } else if pedido.contains("input-send-event") {
                rotear_entradas
                    .lock()
                    .expect("cadeado")
                    .push(pedido.to_string());
                br#"{"return": {}}"#.to_vec()
            } else {
                br#"{"return": {}}"#.to_vec()
            }
        });
        assert_eq!(liga.join().expect("thread"), Ok(Estado::Ligando));
        junta
    });
    let linha = std::fs::read_to_string(&args_log).expect("args");
    assert!(linha.contains("-m 2048"), "{linha}");
    assert!(linha.contains("-smp 2"), "{linha}");
    assert!(linha.contains("virtio-vga,xres=1224,yres=2700"), "{linha}");
    assert!(!linha.contains("virtio-vga-gl"), "{linha}");
    // 5. T5 vê, toca, desliza e pinça pelo QMP.
    assert_eq!(estado_em(&base, &dir_imagens(&base, ""), &nome).expect("estado").0, Estado::Pronto);
    let destino = retrato_em(&base, &nome).expect("retrato");
    assert_eq!(std::fs::read(&destino).expect("lê"), ppm);
    let evento = toque_json("fp5", 0.1, 0.1, true, false).expect("toque");
    entrada_em(&base, &nome, &evento).expect("toque passa");
    let evento = deslize_json("fp5", 0.03, 0.5, 0.3, 0.5, false).expect("deslize");
    entrada_em(&base, &nome, &evento).expect("deslize passa");
    let evento = pinca_json("fp5", 0.5, 0.5, 0.0, 0.2, false).expect("pinça");
    entrada_em(&base, &nome, &evento).expect("pinça passa");
    junta.join().expect("servidor");
    let coletadas = entradas.lock().expect("cadeado");
    let entradas = coletadas.as_slice();
    assert_eq!(entradas.len(), 3);
    assert!(entradas[0].contains("input-send-event"), "{:?}", entradas);
    assert!(entradas[2].contains("\"type\": \"mtt\""), "{:?}", entradas);
    // 6. T5 captura onde a spec manda.
    let pasta = pasta_capturas().expect("pasta");
    assert!(pasta.ends_with("Imagens/uStudio"), "{}", pasta.display());
    assert!(pasta.is_dir());
    // 7. (T6, o log virar Botão clicável, é testado no `console` do app.)
    // 8. A guarda apaga tudo no `drop` (inclusive em pânico): nada manual.
}

/// Com a vista em paisagem, o retrato sai com o PPM girado.
#[test]
fn retrato_paisagem_gira_ppm() {
    fn ppm(larg: u32, alt: u32, px: &[u8]) -> Vec<u8> {
        let mut v = format!("P6\n{larg} {alt}\n255\n").into_bytes();
        v.extend_from_slice(px);
        v
    }
    let base = base_temp("ustudio-m51-tela");
    let _disp = disp_novo(&base, "giro");
    assert!(girar_em(&base, "giro").expect("paisagem"));
    let mut falso = proc_falso("ustudio-giro");
    std::thread::sleep(std::time::Duration::from_millis(100));
    let antes = ppm(
        2,
        3,
        &[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ],
    );
    let sock = sock_qmp("giro");
    let junta = servidor_tela_com(sock.clone(), antes);
    let destino = retrato_em(&base, "giro").expect("retrato girado");
    let depois = std::fs::read(&destino).expect("lê");
    assert_eq!(
        depois,
        ppm(
            3,
            2,
            &[13, 14, 15, 7, 8, 9, 1, 2, 3, 16, 17, 18, 10, 11, 12, 4, 5, 6]
        )
    );
    drop(junta);
    let _ = falso.kill();
    let _ = falso.wait();
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_file(sock_qmp("giro"));
}

/// Pasta de capturas nasce sob o HOME.
#[test]
fn pasta_capturas_sob_home() {
    // Trava o ambiente global (M6.4: `HOME` é processo todo).
    let _serie = crate::sistema::TRAVA_DE_AMBIENTE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let casa = std::env::temp_dir().join("ustudio-t5-casa");
    let _ = std::fs::remove_dir_all(&casa);
    let antes = std::env::var_os("HOME");
    std::env::set_var("HOME", &casa);
    let pasta = pasta_capturas().expect("cria");
    assert_eq!(pasta, casa.join("Imagens/uStudio"));
    assert!(pasta.is_dir());
    match antes {
        Some(h) => std::env::set_var("HOME", h),
        None => std::env::remove_var("HOME"),
    }
    let _ = std::fs::remove_dir_all(&casa);
}

/// O `kill -9` mira o grupo do QEMU, mas nunca o do próprio uStudio.
#[test]
fn kill_nunca_mira_o_grupo_do_proprio_programa() {
    assert_eq!(super::vm::alvo_do_kill(500, 500, 100), "-500");
    assert_eq!(super::vm::alvo_do_kill(500, 100, 100), "500");
}
