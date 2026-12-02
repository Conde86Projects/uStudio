//! Testes do projeto.

use super::*;

/// A amostra abre com páginas, framework e sem home.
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

/// O seletor lista só subpastas, ordenadas; `~` e vazio partem do HOME.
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

/// O framework é a chave do JSON, não a palavra solta numa linha: "framework:" na descrição não vira o
/// framework; JSON quebrado não lê nada; modelo (`$…`) é ausente. O `home` só vale se a página existe.
#[test]
fn framework_e_home_vem_das_chaves_certas() {
    let base = std::env::temp_dir().join(format!("ustudio-chave-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join(".ustudio")).expect("pasta");
    std::fs::create_dir_all(base.join("qml/pages")).expect("páginas");
    std::fs::write(base.join("clickable.yaml"), "builder: pure-qml-cmake\n").expect("clickable");
    std::fs::write(base.join("qml/pages/Inicial.qml"), "Item {}\n").expect("página");
    let manifesto = base.join("manifest.json");
    std::fs::write(
        &manifesto,
        "{\n  \"description\": \"Qt framework: demo\",\n  \"framework\" : \"ubuntu-touch-24.04-1.x\"\n}\n",
    )
    .expect("manifesto");
    assert_eq!(ler_framework(&base).as_deref(), Some("ubuntu-touch-24.04-1.x"));
    std::fs::write(&manifesto, "{ \"framework\": \"$ENV{CLICK_FRAMEWORK}\" }").expect("modelo");
    assert_eq!(ler_framework(&base), None);
    std::fs::write(&manifesto, "{ \"framework\": \"x\",").expect("quebrado");
    assert_eq!(ler_framework(&base), None);
    let designer = base.join(".ustudio/designer.json");
    std::fs::write(&designer, "{\n\"home\": \"Inicial.qml\",\n\"ignorar\": [\"us:home.qml#1:x\"]\n}\n").expect("designer");
    let projeto = abrir(&base).expect("abre");
    assert_eq!(projeto.home.as_deref(), Some("Inicial.qml"));
    assert_eq!(projeto.ignorar, ["us:home.qml#1:x"]);
    // Home de página que sumiu: o projeto não a usa, mas gravar outra chave não a apaga.
    std::fs::write(&designer, "{\"home\": \"Sumiu.qml\"}").expect("designer");
    assert_eq!(abrir(&base).expect("abre").home, None);
    ignorar(&base, "us:x#1:y").expect("ignora");
    assert!(std::fs::read_to_string(&designer).unwrap().contains("Sumiu.qml"));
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

/// Pasta sem `clickable.yaml` recusa explicando.
#[test]
fn sem_clickable_recusa() {
    let raiz = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/canvas");
    let erro = abrir(&raiz).expect_err("sem clickable.yaml recusa");
    assert!(erro.contains("clickable.yaml"), "explica o motivo: {erro}");
}

/// Marcar e reler a inicial.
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

/// Ignorar grava sem tocar no código e preserva a inicial.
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
    // Com o JSON feito por serde, aspas e barras no item não quebram o arquivo.
    ignorar(&base, "tem \"aspas\" e \\").expect("aspas");
    let projeto = abrir(&base).expect("reabre");
    assert_eq!(projeto.home.as_deref(), Some("A.qml"));
    assert_eq!(projeto.ignorar, vec!["tem \"aspas\" e \\".to_string(), "us:A.qml#1:cor-fixa".to_string()]);
    let _ = std::fs::remove_dir_all(&base);
}

/// Criar escreve o projeto clicável e devolve ele aberto.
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

/// Rodar: o app criado sai publicável e rodável — `builder`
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
    // O contrato do manifesto fica travado — `policy_version`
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
        crate::loja::verificar(&base).is_empty(),
        "criado já publica"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// `app_id` fora do `nome.autor` recusa explicando.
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

/// Pasta existente e cheia recusa; versão, tema e aparelho errados também.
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

/// Aviso só quando o aparelho não roda a versão (mimir nunca avisa).
/// Alvos canônicos em `dispositivos` (`doc/dispositivos.md`: fp5 mira
/// 24.04 e 20.04; Volla 22/Quintus só 20.04).
#[test]
fn aviso_aparelho_compativel() {
    assert_eq!(aviso_aparelho("fp5", "ubuntu-touch-24.04-1.x"), None);
    assert_eq!(aviso_aparelho("fp5", "ubuntu-sdk-20.04.1"), None);
    assert_eq!(aviso_aparelho("mimameid", "ubuntu-sdk-20.04.1"), None);
    assert_eq!(aviso_aparelho("mimir", "ubuntu-sdk-20.04.1"), None);
    assert_eq!(aviso_aparelho("mimir", "ubuntu-touch-24.04-1.x"), None);
    // Framework que a tabela não conhece: não há versão para comparar, então não há aviso
    // (antes o texto cru do framework virava "não roda essa versão do UT").
    assert_eq!(aviso_aparelho("mimameid", "ubuntu-sdk-16.04"), None);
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

/// Canvas.json salva e restaura posições; regravar igual não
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

/// Ausente ou corrompido cai na fila padrão (vazio), sem erro;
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

/// Um `designer.json` com erro de sintaxe não é sobrescrito por uma gravação: o usuário perderia a
/// página inicial e os avisos ignorados que ainda estão lá.
#[test]
fn designer_corrompido_nao_e_sobrescrito() {
    let base = std::env::temp_dir().join(format!("ustudio-designer-ruim-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join(".ustudio")).expect("pasta");
    std::fs::create_dir_all(base.join("qml/pages")).expect("páginas");
    std::fs::write(base.join("clickable.yaml"), "builder: pure\n").expect("yaml");
    let ruim = "{\"home\": \"A.qml\", \"ignorar\": [";
    std::fs::write(base.join(".ustudio/designer.json"), ruim).expect("designer");
    ignorar(&base, "us:A.qml#1:x").expect_err("não grava em cima de arquivo ilegível");
    assert_eq!(std::fs::read_to_string(base.join(".ustudio/designer.json")).unwrap(), ruim);
    let _ = std::fs::remove_dir_all(&base);
}

/// Estrutura livre (#16): a pasta dos QML vem do app (o `.desktop`, senão o
/// `MainView` mais raso), as páginas são as raízes `Page` em qualquer nível e
/// nomes repetidos usam o caminho relativo.
#[test]
fn raiz_qml_e_paginas_de_apps_reais() {
    let base = std::env::temp_dir().join(format!("ustudio-livre-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let grava = |rel: &str, texto: &str| {
        let p = base.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).expect("pastas");
        std::fs::write(p, texto).expect("grava");
    };
    let pagina = "import QtQuick 2.7\n/* licença\n Page { */\nPage {\n}\n";
    // Como o Clock: app/ com MainView, páginas em subpastas, testes fora.
    grava("clickable.yaml", "builder: cmake\n");
    grava("app/lomiri-clock-app.qml", "import QtQuick 2.7\nWindow {\n    MainView {\n    }\n}\n");
    grava("app/alarm/AlarmPage.qml", pagina);
    grava("app/timer/TimerPage.qml", pagina);
    grava("app/components/Linha.qml", "Item {\n}\n");
    grava("app/worldclock/AlarmPage.qml", pagina);
    grava("tests/unit/tst_x.qml", "import QtQuick 2.7\nMainView {\n}\n");
    assert_eq!(raiz_qml(&base), base.join("app"));
    assert_eq!(
        paginas_em(&base.join("app")),
        [
            ("AlarmPage.qml".to_string(), "alarm/AlarmPage.qml".to_string()),
            ("TimerPage.qml".to_string(), "timer/TimerPage.qml".to_string()),
            ("worldclock/AlarmPage.qml".to_string(), "worldclock/AlarmPage.qml".to_string()),
        ]
    );
    assert_eq!(caminho_pagina(&base.join("app"), "TimerPage.qml"), Some(base.join("app/timer/TimerPage.qml")));
    // Sem MainView nem .desktop: qml/ (como antes).
    let vazio = base.join("vazio");
    std::fs::create_dir_all(&vazio).expect("vazio");
    assert_eq!(raiz_qml(&vazio), vazio.join("qml"));
    let _ = std::fs::remove_dir_all(&base);
}

/// Abrir a pasta de cima de vários apps diz quais apps há dentro.
#[test]
fn pasta_com_apps_dentro_diz_quais() {
    let base = std::env::temp_dir().join(format!("ustudio-varios-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for app in ["tedit", "clock"] {
        std::fs::create_dir_all(base.join(app)).expect("pasta");
        std::fs::write(base.join(app).join("clickable.yaml"), "builder: cmake\n").expect("config");
    }
    std::fs::create_dir_all(base.join("solta")).expect("solta");
    let e = abrir(&base).expect_err("não é app");
    assert!(e.contains("clock, tedit") && !e.contains("solta"), "{e}");
    let _ = std::fs::remove_dir_all(&base);
}

/// Um atalho para uma pasta de cima não faz a busca de `.qml` girar: acha o arquivo
/// uma vez e termina.
#[test]
fn qml_sob_nao_segue_link_para_pasta() {
    let d = std::env::temp_dir().join(format!("ustudio-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("ui")).expect("pasta");
    std::fs::write(d.join("ui/A.qml"), "Page {}\n").expect("arquivo");
    std::os::unix::fs::symlink(&d, d.join("ui/volta")).expect("link");
    assert_eq!(crate::projeto::qml_sob(&d), vec![d.join("ui/A.qml")]);
}

/// Link para uma pasta de fora (pasta compartilhada) entra; o que volta para cima não.
#[test]
fn qml_sob_segue_link_de_fora_e_nao_gira() {
    let d = std::env::temp_dir().join(format!("ustudio-link2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("app/ui")).expect("app");
    std::fs::create_dir_all(d.join("compartilhado")).expect("fora");
    std::fs::write(d.join("compartilhado/Q.qml"), "Page {}\n").expect("fora");
    std::os::unix::fs::symlink(d.join("compartilhado"), d.join("app/ui/lib")).expect("link de fora");
    std::os::unix::fs::symlink(d.join("app"), d.join("app/ui/volta")).expect("link para cima");
    assert_eq!(crate::projeto::qml_sob(&d.join("app")), vec![d.join("app/ui/lib/Q.qml")]);
}
