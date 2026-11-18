//! A CLI fala o idioma do ambiente (`LC_ALL`, `LC_MESSAGES`, `LANG`): português para quem
//! está em português, inglês para o resto. Vale para a ajuda, as mensagens e os erros.

use std::process::Command;

fn ustudio(lang: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let casa = std::env::temp_dir().join(format!("ustudio-cli-idioma-{}", std::process::id()));
    std::fs::create_dir_all(&casa).expect("casa");
    let saida = Command::new(env!("CARGO_BIN_EXE_ustudio"))
        .args(args)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("LANG", lang)
        .env("HOME", &casa)
        .output()
        .expect("roda");
    (
        saida.status.code(),
        String::from_utf8_lossy(&saida.stdout).into_owned(),
        String::from_utf8_lossy(&saida.stderr).into_owned(),
    )
}

#[test]
fn a_ajuda_segue_o_idioma() {
    let (_, ajuda, _) = ustudio("en_US.UTF-8", &["--help"]);
    assert!(ajuda.contains("App studio for Ubuntu Touch"), "{ajuda}");
    assert!(ajuda.contains("Checks the computer"), "{ajuda}");
    assert!(!ajuda.contains("Confere o computador"), "{ajuda}");
    let (_, ajuda, _) = ustudio("pt_BR.UTF-8", &["--help"]);
    assert!(ajuda.contains("Estúdio de apps para Ubuntu Touch") && ajuda.contains("Confere o computador"), "{ajuda}");
    // Também a ajuda de um subcomando e das opções dele.
    let (_, ajuda, _) = ustudio("en_US.UTF-8", &["device", "setup", "--help"]);
    assert!(ajuda.contains("Prepares everything for a device to work") && ajuda.contains("Shows the whole log at the end"), "{ajuda}");
}

#[test]
fn as_mensagens_e_os_erros_seguem_o_idioma() {
    let (codigo, saida, _) = ustudio("en_US.UTF-8", &["device", "list"]);
    assert_eq!(codigo, Some(0));
    assert!(saida.contains("no devices (create one: ustudio device create <name>)"), "{saida}");
    let (_, saida, _) = ustudio("pt_BR.UTF-8", &["device", "list"]);
    assert!(saida.contains("nenhum dispositivo (crie um: ustudio device create <nome>)"), "{saida}");

    let (_, saida, _) = ustudio("en_US.UTF-8", &["image", "list"]);
    assert!(saida.contains("noble (24.04): not downloaded"), "{saida}");

    // Erro: a cadeia de causas também sai traduzida; o texto do sistema (inglês) fica como está.
    let (codigo, _, erro) = ustudio("en_US.UTF-8", &["new", "/tmp/ustudio-nao-cria", "--ut", "18.04"]);
    assert_eq!(codigo, Some(1));
    assert!(erro.contains("Error: unknown UT version (24.04|20.04): 18.04"), "{erro}");
    let (_, _, erro) = ustudio("pt_BR.UTF-8", &["new", "/tmp/ustudio-nao-cria", "--ut", "18.04"]);
    assert!(erro.contains("versão do UT desconhecida (24.04|20.04): 18.04"), "{erro}");
    // Sem nenhuma variável de idioma: inglês.
    let (_, saida, _) = ustudio("C", &["device", "list"]);
    assert!(saida.contains("no devices"), "{saida}");
}
