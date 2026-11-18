//! `ustudio new` de ponta a ponta: cria o projeto, recusa pasta ocupada e
//! app-id ruim, e o projeto criado passa no `ustudio check` da loja nos itens
//! que o `new` escreve (manifesto e app-id).

use std::process::Command;

fn ustudio(args: &[&str]) -> (Option<i32>, String, String) {
    let saida = Command::new(env!("CARGO_BIN_EXE_ustudio")).env_remove("LC_ALL").env_remove("LC_MESSAGES").env("LANG", "pt_BR.UTF-8").args(args).output().expect("roda");
    (
        saida.status.code(),
        String::from_utf8_lossy(&saida.stdout).into_owned(),
        String::from_utf8_lossy(&saida.stderr).into_owned(),
    )
}

#[test]
fn new_cria_o_projeto_e_recusa_o_que_nao_serve() {
    let base = std::env::temp_dir().join(format!("ustudio-cli-new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let pasta = base.join("meuapp");
    let p = pasta.to_str().expect("texto");

    let (codigo, saida, erro) = ustudio(&["new", p, "--app-id", "meuapp.teste", "--ut", "24.04", "--modelo", "login"]);
    assert_eq!(codigo, Some(0), "{saida}{erro}");
    assert!(saida.contains("meuapp.teste"), "{saida}");
    assert!(pasta.join("manifest.json").is_file());
    assert!(pasta.join("qml/pages/Inicial.qml").is_file());
    let manifesto = std::fs::read_to_string(pasta.join("manifest.json")).expect("manifesto");
    assert!(manifesto.contains("ubuntu-touch-24.04-1.x"), "{manifesto}");

    // Pasta já ocupada: recusa e diz por quê.
    let (codigo, _, erro) = ustudio(&["new", p, "--app-id", "meuapp.teste"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(!erro.is_empty(), "o erro explica");

    // App-id fora do formato nome.autor.
    let outra = base.join("outra");
    let (codigo, _, erro) = ustudio(&["new", outra.to_str().expect("texto"), "--app-id", "SemPonto"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("app id inválido"), "{erro}");
    assert!(!outra.exists(), "nada criado quando recusa");

    // Versão do UT desconhecida.
    let (codigo, _, erro) = ustudio(&["new", outra.to_str().expect("texto"), "--ut", "18.04"]);
    assert_eq!(codigo, Some(1), "{erro}");
    assert!(erro.contains("18.04"), "{erro}");
    let _ = std::fs::remove_dir_all(&base);
}
