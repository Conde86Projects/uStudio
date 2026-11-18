//! `image`, `device`, `install`, `launch`, `logs`, `build` e `run` de ponta a
//! ponta: o binário de verdade, com `HOME` temporário e um `ssh` e um
//! `clickable` falsos no `PATH` (nenhum teste liga QEMU nem baixa imagem).

use std::path::{Path, PathBuf};
use std::process::Command;

struct Ambiente {
    raiz: PathBuf,
}

impl Ambiente {
    fn novo(nome: &str) -> Self {
        let raiz = std::env::temp_dir().join(format!("ustudio-cli-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(raiz.join("bin")).expect("bin");
        std::fs::create_dir_all(raiz.join("casa")).expect("casa");
        Self { raiz }
    }

    fn casa(&self) -> PathBuf {
        self.raiz.join("casa")
    }

    fn chamadas(&self) -> String {
        std::fs::read_to_string(self.raiz.join("chamadas")).unwrap_or_default()
    }

    /// Programa falso: grava em `bin/` e deixa executável.
    fn falso(&self, nome: &str, texto: &str) {
        let caminho = self.raiz.join("bin").join(nome);
        std::fs::write(&caminho, texto).expect("grava");
        let ok = Command::new("chmod").arg("755").arg(&caminho).status().expect("chmod").success();
        assert!(ok);
    }

    /// `ssh` falso: anota a chamada; responde como o convidado.
    fn ssh_falso(&self) {
        let log = self.raiz.join("chamadas");
        self.falso(
            "ssh",
            &format!(
                "#!/bin/sh\necho \"$@\" >> '{log}'\ncase \"$*\" in\n  *journalctl*) echo 'meuapp.eu_meuapp_1.0.0 iniciou'; echo 'outro serviço'; echo 'meuapp.eu_meuapp_1.0.0 pronto';;\n  *pkcon*) cat > /dev/null; echo '{{\"name\": \"meuapp.eu\", \"version\": \"1.0.0\", \"hooks\": {{\"meuapp\": {{\"desktop\": \"m.desktop\"}}}}}}';;\n  *) echo ok;;\nesac\n",
                log = log.display()
            ),
        );
    }

    fn ustudio(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let caminho = format!("{}:{}", self.raiz.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        let saida = Command::new(env!("CARGO_BIN_EXE_ustudio")).env_remove("LC_ALL").env_remove("LC_MESSAGES").env("LANG", "pt_BR.UTF-8")
            .args(args)
            .env("HOME", self.casa())
            .env("PATH", caminho)
            .output()
            .expect("roda");
        (
            saida.status.code(),
            String::from_utf8_lossy(&saida.stdout).into_owned(),
            String::from_utf8_lossy(&saida.stderr).into_owned(),
        )
    }
}

impl Drop for Ambiente {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

#[test]
fn device_cria_lista_recusa_e_apaga() {
    let a = Ambiente::novo("device");
    let (codigo, saida, _) = a.ustudio(&["device", "list"]);
    assert_eq!((codigo, saida.contains("nenhum dispositivo")), (Some(0), true), "{saida}");

    let (codigo, saida, erro) = a.ustudio(&["device", "create", "teste", "--profile", "fp5"]);
    assert_eq!(codigo, Some(0), "{saida}{erro}");
    assert!(saida.contains("ssh 22201"), "{saida}");
    assert!(saida.contains("image pull noble"), "avisa que falta a imagem: {saida}");

    let (_, saida, _) = a.ustudio(&["device", "list"]);
    assert!(saida.contains("teste  fp5  noble  3072 MB  4 CPUs"), "{saida}");

    let (codigo, _, erro) = a.ustudio(&["device", "create", "teste"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("já existe"), "{erro}");
    let (codigo, _, erro) = a.ustudio(&["device", "create", "x", "--profile", "naoexiste"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("aparelho desconhecido"), "{erro}");
    let (codigo, _, erro) = a.ustudio(&["device", "create", "y", "--ram", "100"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("RAM inválida"), "{erro}");

    let (codigo, saida, _) = a.ustudio(&["device", "status", "teste"]);
    assert_eq!(codigo, Some(0), "{saida}");
    assert!(saida.contains("SemImagem"), "{saida}");
    let (codigo, _, erro) = a.ustudio(&["device", "snapshot", "teste", "foto1"]);
    assert_eq!(codigo, Some(1), "parado não fotografa: {erro}");

    let (codigo, _, _) = a.ustudio(&["device", "delete", "teste"]);
    assert_eq!(codigo, Some(0));
    let (_, saida, _) = a.ustudio(&["device", "list"]);
    assert!(saida.contains("nenhum dispositivo"), "{saida}");
}

#[test]
fn image_lista_e_recusa_canal_sem_imagem() {
    let a = Ambiente::novo("image");
    let (codigo, saida, _) = a.ustudio(&["image", "list"]);
    assert_eq!(codigo, Some(0));
    assert!(saida.contains("noble (24.04): não baixada") && saida.contains("focal (20.04): não baixada"), "{saida}");
    let (codigo, _, erro) = a.ustudio(&["image", "pull", "focal"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("UBports"), "{erro}");
    let (codigo, _, erro) = a.ustudio(&["image", "pull", "xenial"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("canal desconhecido"), "{erro}");
}

#[test]
fn install_launch_e_logs_falam_com_o_convidado() {
    let a = Ambiente::novo("convidado");
    a.ssh_falso();
    assert_eq!(a.ustudio(&["device", "create", "t1"]).0, Some(0));

    // Logs: tudo, e só as linhas do app.
    let (codigo, saida, erro) = a.ustudio(&["logs", "t1", "-n", "50"]);
    assert_eq!(codigo, Some(0), "{erro}");
    assert!(saida.contains("outro serviço"), "{saida}");
    let (_, saida, _) = a.ustudio(&["logs", "t1", "meuapp.eu_meuapp_1.0.0"]);
    assert!(saida.contains("pronto") && !saida.contains("outro serviço"), "{saida}");
    assert!(a.chamadas().contains("-p 22201") && a.chamadas().contains("journalctl"), "{}", a.chamadas());

    // Launch: o app-id vira comando no shell do emulador; o que não é nome é recusado antes do ssh.
    let (codigo, _, erro) = a.ustudio(&["launch", "t1", "a;rm -rf ~"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("app-id inválido"), "{erro}");
    assert!(!a.chamadas().contains("rm -rf"), "{}", a.chamadas());
    let (codigo, saida, erro) = a.ustudio(&["launch", "t1", "meuapp.eu_meuapp_1.0.0"]);
    assert_eq!(codigo, Some(0), "{erro}");
    assert!(saida.contains("aberto"), "{saida}");
    assert!(a.chamadas().contains("lomiri-app-launch meuapp.eu_meuapp_1.0.0"), "{}", a.chamadas());

    // Install: só .click; o app abre pelo id do manifesto.
    let click = a.raiz.join("meuapp.eu_1.0.0_all.click");
    std::fs::write(&click, b"bytes").expect("click");
    let (codigo, saida, erro) = a.ustudio(&["install", "t1", click.to_str().expect("texto")]);
    assert_eq!(codigo, Some(0), "{erro}");
    assert!(saida.contains("meuapp.eu_meuapp_1.0.0"), "{saida}");
    let (codigo, _, erro) = a.ustudio(&["install", "t1", a.raiz.join("x.txt").to_str().expect("texto")]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("não é um .click"), "{erro}");

    // Dispositivo que não existe.
    let (codigo, _, erro) = a.ustudio(&["logs", "fantasma"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("fora do registro"), "{erro}");
}

/// `clickable` falso: grava o `.click` em `build/all/app/` (ou falha).
fn clickable_falso(a: &Ambiente, sucesso: bool) {
    let corpo = if sucesso {
        "mkdir -p build/all/app && echo x > build/all/app/meuapp.eu_1.0.0_all.click\necho compilou\n"
    } else {
        "echo quebrou >&2\nexit 3\n"
    };
    a.falso("clickable", &format!("#!/bin/sh\necho \"$@\" > \"$HOME/clickable-args\"\n{corpo}"));
}

fn projeto_vazio(a: &Ambiente) -> PathBuf {
    let pasta = a.raiz.join("meuapp");
    std::fs::create_dir_all(&pasta).expect("projeto");
    pasta
}

fn args_do_clickable(a: &Ambiente) -> String {
    std::fs::read_to_string(a.casa().join("clickable-args")).unwrap_or_default()
}

#[test]
fn build_acha_o_click_e_repassa_a_falha() {
    let a = Ambiente::novo("build");
    let pasta = projeto_vazio(&a);
    clickable_falso(&a, true);
    let (codigo, saida, erro) = a.ustudio(&["build", pasta.to_str().expect("texto")]);
    assert_eq!(codigo, Some(0), "{saida}{erro}");
    assert!(saida.contains("meuapp.eu_1.0.0_all.click"), "{saida}");
    assert_eq!(args_do_clickable(&a).trim(), "build --arch all");

    clickable_falso(&a, false);
    let _ = std::fs::remove_dir_all(pasta.join("build"));
    let (codigo, _, erro) = a.ustudio(&["build", pasta.to_str().expect("texto")]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("o clickable falhou"), "{erro}");

    let (codigo, _, erro) = a.ustudio(&["build", pasta.to_str().expect("texto"), "--clickable", "/nao/existe"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("instale o clickable"), "{erro}");
}

#[test]
fn run_compila_instala_abre_e_mostra_o_log() {
    let a = Ambiente::novo("run");
    a.ssh_falso();
    clickable_falso(&a, true);
    assert_eq!(a.ustudio(&["device", "create", "t1"]).0, Some(0));
    let pasta = projeto_vazio(&a);
    let (codigo, saida, erro) = a.ustudio(&["run", "t1", pasta.to_str().expect("texto"), "--espera", "10"]);
    assert_eq!(codigo, Some(0), "{saida}{erro}");
    assert!(saida.contains("instalado e aberto: meuapp.eu_meuapp_1.0.0"), "{saida}");
    assert!(saida.contains("meuapp.eu_meuapp_1.0.0 pronto"), "mostra o log: {saida}");
    let chamadas = a.chamadas();
    let (pkcon, abrir) = (chamadas.find("pkcon"), chamadas.find("lomiri-app-launch"));
    assert!(pkcon.is_some() && abrir.is_some() && pkcon < abrir, "instala antes de abrir: {chamadas}");
    assert_eq!(args_do_clickable(&a).trim(), "build --arch all");

    // Um .click pronto dispensa o clickable.
    let _ = std::fs::remove_file(a.casa().join("clickable-args"));
    let click = a.raiz.join("pronto.click");
    std::fs::write(&click, b"x").expect("click");
    let (codigo, _, erro) = a.ustudio(&["run", "t1", click.to_str().expect("texto"), "--espera", "10"]);
    assert_eq!(codigo, Some(0), "{erro}");
    assert!(!Path::new(&a.casa().join("clickable-args")).exists(), "não compilou");
}

/// Apagar o último dispositivo que usa a imagem avisa quanto ela pesa e como liberar o
/// espaço; `--imagem` apaga junto; imagem que outro dispositivo usa não é oferecida.
#[test]
fn apagar_dispositivo_oferece_liberar_a_imagem() {
    let a = Ambiente::novo("liberar");
    let imgs = a.casa().join(".local/share/ustudio/images/noble");
    std::fs::create_dir_all(&imgs).expect("imagens");
    std::fs::write(imgs.join("base.raw"), vec![1u8; 8192]).expect("imagem");
    assert_eq!(a.ustudio(&["device", "create", "um"]).0, Some(0));
    assert_eq!(a.ustudio(&["device", "create", "dois"]).0, Some(0));

    // Ainda há o "dois": nada a oferecer.
    let (codigo, saida, _) = a.ustudio(&["device", "delete", "um"]);
    assert_eq!(codigo, Some(0), "{saida}");
    assert!(saida.contains("apagado do disco") && !saida.contains("image delete"), "{saida}");

    // O último: diz o peso e o comando.
    let (_, saida, _) = a.ustudio(&["device", "delete", "dois"]);
    assert!(saida.contains("A imagem noble ocupa") && saida.contains("ustudio image delete noble"), "{saida}");
    assert!(imgs.join("base.raw").is_file(), "sem --imagem a imagem fica");

    // `--imagem` apaga junto.
    assert_eq!(a.ustudio(&["device", "create", "tres"]).0, Some(0));
    let (codigo, saida, _) = a.ustudio(&["device", "delete", "tres", "--imagem"]);
    assert_eq!(codigo, Some(0), "{saida}");
    assert!(saida.contains("imagem noble apagada também"), "{saida}");
    assert!(!imgs.exists(), "a pasta da imagem saiu do disco");

    // `image delete` direto; sem imagem, erro claro.
    let (codigo, _, erro) = a.ustudio(&["image", "delete", "noble"]);
    assert_eq!(codigo, Some(1), "{erro}");
}
