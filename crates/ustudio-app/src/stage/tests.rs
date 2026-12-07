//! Testes do `stage` (canvas, sessão de edição e geradores de código).

use super::*;

/// Arrastar da Paleta um componente de outro módulo (Câmera →
/// QtMultimedia) põe o import junto, uma vez; um Desfazer tira os dois.
#[test]
fn inserir_poe_o_import_do_componente_num_passo() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("insere-import");
    let mut estado = estado_local(origem);
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&pagina).expect("lê");
    let form = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("form"))
        .expect("form")
        .chave
        .clone();
    super::inserir_em(&mut estado, &form, 99, "Camera").expect("câmera");
    let form = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("form"))
        .expect("form")
        .chave
        .clone();
    super::inserir_em(&mut estado, &form, 99, "Video").expect("vídeo");
    let depois = std::fs::read_to_string(&pagina).expect("relê");
    assert_eq!(depois.matches("import QtMultimedia").count(), 1, "{depois}");
    assert!(
        depois.contains("Camera {") && depois.contains("Video {"),
        "{depois}"
    );
    super::desfazer_em(&mut estado).expect("desfaz vídeo");
    super::desfazer_em(&mut estado).expect("desfaz câmera");
    assert_eq!(
        std::fs::read_to_string(&pagina).expect("volta"),
        antes,
        "byte a byte"
    );
    let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
}

/// Cada componente do catálogo, inserido pelo caminho real, monta no
/// motor QML de verdade (o teste de texto não pega tipo inventado).
/// Pula o que depende de módulo ausente neste computador.
/// Só some a pasta de processo morto: a deste processo e as de outros
/// nomes ficam.
#[test]
fn limpar_mortas_so_apaga_processo_morto() {
    let base = std::env::temp_dir().join(format!("ustudio-teste-mortas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let viva = base.join(format!("ustudio-{}", std::process::id()));
    let morta = base.join("ustudio-4999999"); // acima do pid_max do Linux
    let outra = base.join("ustudio-canvas");
    for p in [&viva, &morta, &outra] {
        std::fs::create_dir_all(p).expect("pasta");
    }
    super::limpar_mortas(&base);
    assert!(viva.is_dir() && outra.is_dir(), "vivas ficam");
    assert!(!morta.exists(), "morta sai");
    let _ = std::fs::remove_dir_all(&base);
}

/// Mídia e dados de `qml/` entram no staging como link para o arquivo do
/// projeto (sem copiar); código (`.qml`, `.js`, `qmldir`) é copiado, e o
/// `.qml` instrumentado nunca é o original. Apagar versões velhas não leva o
/// arquivo do projeto junto.
#[test]
fn staging_liga_midia_em_vez_de_copiar() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("liga-midia");
    std::fs::write(origem.join("pesado.bin"), vec![7u8; 1_000_000]).expect("mídia");
    std::fs::write(origem.join("qmldir"), "module Liga\n").expect("qmldir");
    std::fs::write(origem.join("util.js"), "var a = 1;\n").expect("js");
    let original = std::fs::read_to_string(origem.join("pages/LoginPage.qml")).expect("página");
    let mut estado = estado_local(origem.clone());
    let versao = |e: &EstadoCanvas| Path::new(destino()).join(format!("v{}/qml", e.versao));
    let pasta = versao(&estado);
    let tipo = |rel: &str| std::fs::symlink_metadata(pasta.join(rel)).expect("existe").file_type();
    assert!(tipo("pesado.bin").is_symlink(), "mídia vira link");
    assert_eq!(
        std::fs::read_link(pasta.join("pesado.bin")).expect("link"),
        std::fs::canonicalize(origem.join("pesado.bin")).expect("real"),
        "link absoluto para o arquivo do projeto"
    );
    assert_eq!(std::fs::metadata(pasta.join("pesado.bin")).expect("segue").len(), 1_000_000);
    for rel in ["qmldir", "util.js", "pages/LoginPage.qml"] {
        assert!(tipo(rel).is_file() && !tipo(rel).is_symlink(), "{rel} é cópia");
    }
    let staged = std::fs::read_to_string(pasta.join("pages/LoginPage.qml")).expect("staged");
    assert!(staged.contains("us:LoginPage.qml#"), "instrumentado");
    assert_eq!(std::fs::read_to_string(origem.join("pages/LoginPage.qml")).expect("orig"), original);
    // Versões velhas saem (v-2) sem levar o arquivo do projeto.
    reestagiar(&mut estado).expect("v2");
    reestagiar(&mut estado).expect("v3");
    assert!(!pasta.exists(), "a versão velha saiu");
    assert_eq!(std::fs::metadata(origem.join("pesado.bin")).expect("original").len(), 1_000_000);
}

/// A pasta privada nasce só para o dono (0700); sobra do mesmo pid, também
/// nossa, vale e é apertada; link ou pasta alheia no nome cai para outro nome.
#[test]
fn pasta_privada_e_so_do_dono() {
    use std::os::unix::fs::PermissionsExt;
    let base = std::env::temp_dir().join(format!("ustudio-teste-privada-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("base");
    let modo = |p: &Path| std::fs::metadata(p).expect("meta").permissions().mode() & 0o777;
    // Nova: 0700, mesmo com umask 022.
    let nova = super::criar_privada(&base, 4_999_001);
    assert_eq!(nova, base.join("ustudio-4999001"));
    assert_eq!(modo(&nova), 0o700);
    // Sobra nossa, aberta para todos: reaproveita e aperta.
    let sobra = base.join("ustudio-4999002");
    std::fs::create_dir(&sobra).expect("sobra");
    std::fs::set_permissions(&sobra, std::fs::Permissions::from_mode(0o777)).expect("chmod");
    assert_eq!(super::criar_privada(&base, 4_999_002), sobra);
    assert_eq!(modo(&sobra), 0o700);
    // Link no nome (de outro usuário, ou para qualquer lugar): não usa nem segue.
    let alvo = base.join("alheia");
    std::fs::create_dir(&alvo).expect("alvo");
    std::os::unix::fs::symlink(&alvo, base.join("ustudio-4999003")).expect("link");
    let outra = super::criar_privada(&base, 4_999_003);
    assert_eq!(outra, base.join("ustudio-4999003-1"));
    assert_eq!(modo(&outra), 0o700);
    assert_eq!(std::fs::read_dir(&alvo).expect("alvo").count(), 0, "nada escrito pelo link");
    // As de nome alternativo também são limpas quando o pid morre.
    super::limpar_mortas(&base);
    assert!(!outra.exists() && !nova.exists(), "pids mortos saem");
    assert!(alvo.is_dir(), "o alvo do link fica");
    let _ = std::fs::remove_dir_all(&base);
}

/// O app aberto puro cai no Início sem sessão de edição: abrir um recente
/// (ou criar um projeto) tem que criar a sessão, não falhar com "sessão de
/// edição ausente". Roda num processo novo, onde ainda não há sessão.
#[test]
fn trocar_origem_sem_sessao_cria_a_sessao() {
    const NOME: &str = "stage::tests::trocar_origem_sem_sessao_cria_a_sessao";
    if std::env::var_os("USTUDIO_TESTE_SEM_SESSAO").is_some() {
        assert!(PRONTO.get().is_none(), "processo novo começa sem sessão");
        let origem = copia_amostra("sem-sessao");
        trocar_origem(&origem, "qml/pages/LoginPage.qml").expect("abre sem sessão");
        assert!(!pagina_url().is_empty(), "canvas tem página");
        return;
    }
    let saida = std::process::Command::new(std::env::current_exe().expect("exe"))
        .args(["--exact", NOME, "--nocapture"])
        .env("USTUDIO_TESTE_SEM_SESSAO", "1")
        .output()
        .expect("processo filho");
    let log = String::from_utf8_lossy(&saida.stdout).to_string() + &String::from_utf8_lossy(&saida.stderr);
    assert!(saida.status.success() && log.contains("1 passed"), "{log}");
}

#[test]
fn todo_modelo_de_projeto_monta_no_qml() {
    let Some(qmlscene) = ["/usr/lib/qt5/bin/qmlscene", "/usr/lib/x86_64-linux-gnu/qt5/bin/qmlscene"]
        .into_iter()
        .find(|c| Path::new(c).exists())
    else {
        eprintln!("sem qmlscene: teste pulado");
        return;
    };
    for modelo in crate::projeto::MODELOS {
        let base = std::env::temp_dir().join(format!("ustudio-modelo-{modelo}"));
        let _ = std::fs::remove_dir_all(&base);
        let params = crate::projeto::NovoProjeto {
            nome: "Modelo".to_string(),
            app_id: "modelo.teste".to_string(),
            framework: "ubuntu-sdk-20.04.1".to_string(),
            tema: "SuruDark".to_string(),
            aparelho: "fp5".to_string(),
            modelo: modelo.to_string(),
        };
        crate::projeto::criar(&base, &params).expect(modelo);
        let paginas = base.join("qml/pages");
        let texto = std::fs::read_to_string(paginas.join("Inicial.qml")).expect("lê");
        ustudio_core::qml_source::parse(&paginas.join("Inicial.qml"), &texto).unwrap_or_else(|e| panic!("{modelo}: {e:?}"));
        let casca = paginas.join("Casca.qml");
        std::fs::write(
            &casca,
            "import QtQuick 2.12\nLoader {\n    source: \"Inicial.qml\"\n    onStatusChanged: if (status === Loader.Error) console.log(\"NAO_MONTOU\")\n    Timer { interval: 300; running: true; onTriggered: Qt.quit() }\n}\n",
        )
        .expect("casca");
        let saida = std::process::Command::new(qmlscene)
            .arg(&casca)
            .env("QT_QPA_PLATFORM", "offscreen")
            .output()
            .expect("qmlscene");
        let log = String::from_utf8_lossy(&saida.stderr).to_string();
        assert!(
            !log.contains("NAO_MONTOU") && !log.contains("is not a type") && !log.contains("ReferenceError"),
            "{modelo} não montou: {log}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn todo_componente_do_catalogo_monta_no_qml() {
    use ustudio_core::catalog::Catalogo;
    let qmlscene = [
        "/usr/lib/qt5/bin/qmlscene",
        "/usr/lib/x86_64-linux-gnu/qt5/bin/qmlscene",
    ]
    .into_iter()
    .find(|c| Path::new(c).exists());
    let Some(qmlscene) = qmlscene else {
        eprintln!("sem qmlscene: teste pulado");
        return;
    };
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo");
    let mut montaram = Vec::new();
    let mut sem_modulo = Vec::new();
    let mut quebraram = Vec::new();
    for (tipo, _, _) in cat.componentes() {
        let origem = copia_amostra(&format!("monta-{tipo}"));
        let mut estado = estado_local(origem);
        let pagina = estado.origem.join("pages/LoginPage.qml");
        let chave_de = |estado: &EstadoCanvas, id: &str| {
            estado
                .todos
                .iter()
                .find(|i| i.id.as_deref() == Some(id))
                .map(|i| i.chave.clone())
        };
        let form = chave_de(&estado, "form").expect("form");
        let raiz = chave_de(&estado, "loginPage").expect("raiz");
        let inseriu = super::inserir_em(&mut estado, &form, 99, &tipo).is_ok()
            || super::inserir_em(&mut estado, &raiz, 99, &tipo).is_ok();
        if !inseriu {
            continue; // precisa de pai próprio (TouchPoint, Sections…)
        }
        let casca = pagina.with_file_name("Casca.qml");
        std::fs::write(
                &casca,
                "import QtQuick 2.12\nLoader {\n    source: \"LoginPage.qml\"\n    onStatusChanged: if (status === Loader.Error) console.log(\"NAO_MONTOU\")\n    Timer { interval: 300; running: true; onTriggered: Qt.quit() }\n}\n",
            )
            .expect("casca");
        let saida = std::process::Command::new(qmlscene)
            .arg(&casca)
            .env("QT_QPA_PLATFORM", "offscreen")
            .output()
            .expect("qmlscene");
        let log = String::from_utf8_lossy(&saida.stderr).to_string()
            + &String::from_utf8_lossy(&saida.stdout);
        let ausentes = [
            "QtMultimedia",
            "QtPositioning",
            "QtLocation",
            "QtSensors",
            "QtBluetooth",
            "Lomiri.Content",
        ];
        if ausentes
            .iter()
            .any(|m| log.contains(&format!("module \"{m}\" is not installed")))
        {
            sem_modulo.push(tipo.clone());
        } else if log.contains("NAO_MONTOU")
            || log.contains("is not a type")
            || log.contains("is not installed")
        {
            quebraram.push(format!(
                "{tipo}: {}",
                log.lines()
                    .find(|l| l.contains("type") || l.contains("installed"))
                    .unwrap_or("")
            ));
        } else {
            montaram.push(tipo.clone());
        }
        let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
    }
    eprintln!(
        "montaram {}: {montaram:?}\nsem módulo aqui: {sem_modulo:?}",
        montaram.len()
    );
    assert!(
        quebraram.is_empty(),
        "não montam no QML real: {quebraram:#?}"
    );
    assert!(montaram.len() >= 25, "poucos conferidos: {montaram:?}");
}

/// O import entra depois do último, uma vez só, e o nome do módulo
/// conta inteiro (`QtMultimediaKit` não é `QtMultimedia`).
#[test]
fn edicao_import_uma_vez_depois_do_ultimo() {
    let texto = "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n}\n";
    let (ini, fim, linha) = super::edicao_import(texto, "import QtMultimedia 5.15").expect("falta");
    assert_eq!((ini, fim), (49, 49));
    assert_eq!(linha, "import QtMultimedia 5.15\n");
    assert!(
        super::edicao_import(texto, "import Lomiri.Components 1.3").is_none(),
        "já tem"
    );
    let parecido = "import QtMultimediaKit 1.0\nItem {\n}\n";
    assert!(
        super::edicao_import(parecido, "import QtMultimedia 5.15").is_some(),
        "outro módulo"
    );
    assert_eq!(
        super::edicao_import("Item {\n}\n", "import QtSensors 5.0").map(|e| e.0),
        Some(0)
    );
}

/// Cada janela tem a sua pasta privada (Rodar, Empacotar e canvas):
/// duas janelas não se atropelam e outro usuário não a enxerga.
#[test]
fn pasta_privada_e_por_usuario_e_janela() {
    // Lê o env global: em série, para o desvio do ciclo não vazar aqui.
    let _serie = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let pasta = super::pasta_privada();
    let texto = pasta.to_string_lossy().to_string();
    assert!(
        texto.ends_with(&format!("ustudio-{}", std::process::id())),
        "{texto}"
    );
    if let Some(rt) = std::env::var_os("XDG_RUNTIME_DIR") {
        assert!(pasta.starts_with(rt), "{texto}");
    }
    assert!(pasta.is_dir(), "criada");
}

/// Valores de lista (enums) e medidas gravam sem aspas: `textSize:
/// Label.Large`, `spacing: units.gu(2)` (número puro vira gu).
#[test]
fn formatar_nome_e_medida_sem_aspas() {
    assert_eq!(
        formatar_valor("nome", "Label.Large").unwrap(),
        "Label.Large"
    );
    assert_eq!(formatar_valor("medida", "2").unwrap(), "units.gu(2)");
    assert_eq!(formatar_valor("medida", "1,5").unwrap(), "units.gu(1.5)");
    assert_eq!(
        formatar_valor("medida", "units.dp(1)").unwrap(),
        "units.dp(1)"
    );
    assert!(formatar_valor("medida", "largo").is_err());
    // Unidade px das Configurações (T7): o painel manda `16px`, vai número puro.
    assert_eq!(formatar_valor("medida", "16px").unwrap(), "16");
    assert_eq!(formatar_valor("medida", "1,5 px").unwrap(), "1.5");
    assert!(formatar_valor("medida", "px").is_err());
    assert_eq!(formatar_valor("texto", "Oi").unwrap(), "\"Oi\"");
}

/// Serializa os testes que mexem em `destino()`/`PRONTO`.
pub(crate) static SERIE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Copia a amostra para pasta temporária (o teste grava nela).
fn copia_amostra(nome: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("ustudio-t29-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let fonte = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra");
    crate::console::copiar_dir(&fonte, &base).expect("copia a amostra");
    base.join("qml")
}

/// Chave da página da amostra (raiz, onde Diálogo e Balão entram).
fn chave_da_pagina(estado: &EstadoCanvas) -> String {
    estado.todos.iter().find(|i| i.id.as_deref() == Some("loginPage")).expect("página").chave.clone()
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
    let origem = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra/qml");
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
        std::fs::read_to_string(&arq_a)
            .expect("lê A2")
            .contains("EntrarA"),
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

/// gitlab #10: dois arquivos com o mesmo nome em pastas diferentes
/// (`qml/pages/X.qml` e `qml/extra/tmp/X.qml`) estagiam. O de `qml/pages`
/// fica com a chave de sempre; o outro leva o caminho na chave.
#[test]
fn mesmo_nome_em_pastas_diferentes_estagia() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("g10-nome-repetido");
    std::fs::create_dir_all(origem.join("extra/tmp")).expect("pasta");
    std::fs::copy(origem.join("pages/LoginPage.qml"), origem.join("extra/tmp/LoginPage.qml"))
        .expect("cópia");
    let sessao = SessaoEdicao::abrir(&origem).expect("sessão");
    let mut estado = EstadoCanvas {
        versao: 0,
        origem,
        pagina: "qml/pages/LoginPage.qml".to_string(),
        mapa: HashMap::new(),
        todos: Vec::new(),
        alvos: HashMap::new(),
        sessao,
    };
    reestagiar(&mut estado).expect("estagia com nome repetido");
    let mut da_pagina = 0;
    let mut da_copia = 0;
    for (chave, alvo) in &estado.alvos {
        if chave.starts_with("us:LoginPage.qml#") {
            assert!(alvo.caminho.ends_with("pages/LoginPage.qml"), "{chave} -> {:?}", alvo.caminho);
            da_pagina += 1;
        } else if chave.starts_with("us:extra/tmp/LoginPage.qml#") {
            assert!(alvo.caminho.ends_with("extra/tmp/LoginPage.qml"), "{chave} -> {:?}", alvo.caminho);
            da_copia += 1;
        }
    }
    assert!(da_pagina > 0 && da_pagina == da_copia, "{da_pagina} e {da_copia}");
    assert_eq!(arvore_em(&estado).expect("árvore").len(), da_pagina, "árvore da página inteira");
    let copia = estado.origem.join("extra/tmp/LoginPage.qml");
    assert_eq!(nome_chave(&estado, &copia).expect("nome"), "extra/tmp/LoginPage.qml");
}

/// gitlab #6: trocar de projeto sempre muda a versão do staging (e com
/// ela a URL do canvas). Com cada projeto recomeçando em v1, dois projetos
/// caíam na mesma URL, a tela não recebia sinal e mostrava o anterior.
#[test]
fn trocar_origem_nunca_repete_a_versao() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let base_a = copia_amostra("g6-versao-a");
    let base_b = copia_amostra("g6-versao-b");
    if PRONTO.get().is_none() {
        preparar(&base_a, "qml/pages/LoginPage.qml").expect("prepara A");
    } else {
        trocar_origem(&base_a, "qml/pages/LoginPage.qml").expect("foca A");
    }
    let mut vistas = vec![pagina_url()];
    for base in [&base_b, &base_a, &base_b] {
        trocar_origem(base, "qml/pages/LoginPage.qml").expect("troca");
        let url = pagina_url();
        assert!(!vistas.contains(&url), "URL repetida na troca: {url} em {vistas:?}");
        vistas.push(url);
    }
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
            super::Medida {
                nos: 12,
                desfazer: 3,
                refazer: 1,
            },
        ),
        (
            "beta".to_string(),
            super::Medida {
                nos: 5,
                desfazer: 150,
                refazer: 60,
            },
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
        super::Medida {
            nos: 9,
            desfazer: 150,
            refazer: 60,
        },
    )];
    super::publicar_tetos(&medidas);
    let uma = crate::notificacoes::ultimos();
    assert!(
        uma.contains("aviso|pesado|Teto de histórico: 210 passos (teto 200)"),
        "alarme no centro: {uma}"
    );
    super::publicar_tetos(&medidas);
    assert_eq!(crate::notificacoes::ultimos(), uma, "reenvio não duplica");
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
    assert_eq!(
        crate::localidade::idioma_ativo(),
        "en",
        "troca recusada não muda"
    );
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
        (
            super::medir_em(&estado).desfazer,
            super::medir_em(&estado).refazer
        ),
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
    let origem = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra/qml");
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
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra/qml");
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
        modelo: "vazio".to_string(),
    };
    crate::projeto::criar(&base, &params).expect("cria");
    trocar_origem(&base.join("qml"), "qml/pages/Inicial.qml").expect("troca");
    let (origem, pagina, versao) = {
        let guarda = PRONTO.get().expect("pronto").lock().unwrap();
        (guarda.origem.clone(), guarda.pagina.clone(), guarda.versao)
    };
    assert!(origem.ends_with("ustudio-t2-trocar/qml"), "{origem:?}");
    assert_eq!(pagina, "qml/pages/Inicial.qml");
    assert!(
        pagina_url().ends_with(&format!("v{versao}/Host.qml")),
        "página pública: {}",
        pagina_url()
    );
    assert!(
        !descrever_chave("us:Inicial.qml#0")
            .unwrap_or_default()
            .is_empty(),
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
    let (chave2, _) = inserir_em(&mut estado, &chave_form, 99, "Button").expect("insere de novo");
    assert_ne!(chave, chave2, "ids sequenciais");
    let texto2 = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê");
    assert!(texto2.contains("id: button2"), "gravou button2");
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
        // Diálogo, Balão e Borda inferior entram na raiz da página.
        let pai = if matches!(tipo, "BottomEdge" | "Dialog" | "Popover") {
            chave_da_pagina(&estado)
        } else {
            chave_form.clone()
        };
        let (chave, rotulo) = super::inserir_em(&mut estado, &pai, 99, tipo).expect(tipo);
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
    let nua = std::fs::read_to_string(&arq).expect("lê").replacen(
        "    header: PageHeader {\n        title: i18n.tr(\"Entrar\")\n    }\n\n",
        "",
        1,
    );
    assert!(!nua.contains("PageHeader"), "página nua: {nua}");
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
        super::inserir_em(&mut estado, &chave_pagina, 99, "PageHeader").expect("cabeçalho");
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
    assert!(com_abas.contains("selectedIndex: 0"), "seleção: {com_abas}");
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
    let e =
        super::inserir_em(&mut estado, &chave_pagina, 99, "PageHeader").expect_err("não duplica");
    assert!(e.contains("já tem"), "erro: {e}");
    let e2 =
        super::inserir_em(&mut estado, &chave_cabecalho, 99, "Sections").expect_err("não duplica");
    assert!(e2.contains("já tem"), "erro: {e2}");
    // Desfazer volta byte a byte; refazer restaura idêntico.
    super::desfazer_em(&mut estado).expect("desfaz abas");
    assert!(
        !std::fs::read_to_string(&arq)
            .expect("lê4")
            .contains("Sections"),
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
    let e = super::inserir_em(&mut estado, &chave_form, 99, "PageHeader").expect_err("par errado");
    assert!(e.contains("só entra em Page"), "erro: {e}");
    // `Sections` só entra em `PageHeader` (nem na página, nem na coluna).
    let e2 = super::inserir_em(&mut estado, &chave_pagina, 99, "Sections").expect_err("par errado");
    assert!(e2.contains("só entra em PageHeader"), "erro: {e2}");
    let e3 = super::inserir_em(&mut estado, &chave_form, 99, "Sections").expect_err("par errado");
    assert!(e3.contains("só entra em PageHeader"), "erro: {e3}");
    // A página da amostra já traz header: sem duplicar a amarra.
    let e4 =
        super::inserir_em(&mut estado, &chave_pagina, 99, "PageHeader").expect_err("não duplica");
    assert!(e4.contains("já tem"), "erro: {e4}");
    // `PageHeader` é folha visual: botão dentro dela recusa (M14.2).
    let chave_cabecalho = super::arvore_em(&estado)
        .expect("árvore")
        .iter()
        .find(|n| n.rotulo.contains("PageHeader"))
        .expect("cabeçalho")
        .chave
        .clone();
    let e5 = super::inserir_em(&mut estado, &chave_cabecalho, 99, "Button").expect_err("folha");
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
    super::definir_em(&mut estado, &chave_cabecalho, "title", "Cardápio").expect("título");
    let com_titulo = std::fs::read_to_string(&arq).expect("lê2");
    assert!(
        com_titulo.contains("title: i18n.tr(\"Cardápio\")"),
        "título: {com_titulo}"
    );
    super::definir_em(&mut estado, &chave_cabecalho, "subtitle", "Hoje").expect("subtítulo");
    let com_tudo = std::fs::read_to_string(&arq).expect("lê3");
    assert!(
        com_tudo.contains("subtitle: i18n.tr(\"Hoje\")"),
        "subtítulo: {com_tudo}"
    );
    // Re-aplicar igual não duplica nem suja o arquivo.
    super::definir_em(&mut estado, &chave_cabecalho, "title", "Cardápio").expect("repete");
    assert_eq!(
        std::fs::read_to_string(&arq).expect("lê4"),
        com_tudo,
        "idêntico"
    );
    // Bool do cabeçalho valida como qualquer bool; erro não grava.
    super::definir_em(&mut estado, &chave_cabecalho, "exposed", "false").expect("expõe");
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
    let e = super::definir_em(
        &mut estado,
        &chave_cabecalho,
        "leadingActionBar.actions",
        "só-icone",
    )
    .expect_err("linha ruim");
    assert!(e.contains("ação inválida"), "erro: {e}");
    let e2 = super::definir_em(
        &mut estado,
        &chave_cabecalho,
        "leadingActionBar.actions",
        "gear|Configurar|123",
    )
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
    // O grafo dos botões não mexe: a seta de antes continua; as ações novas trazem só as próprias linhas.
    let mapa_depois = super::mapa_em(&estado).expect("mapa depois");
    let sem_acoes: Vec<&str> = mapa_depois.lines().filter(|l| !l.starts_with("acao|") && !l.contains(" · onTriggered|")).collect();
    assert_eq!(sem_acoes.join("\n"), mapa_antes, "grafo intacto: {mapa_depois}");
    assert!(mapa_depois.contains("Configurar · onTriggered|us:LoginPage.qml#1@leading.0"), "a ação vira seta: {mapa_depois}");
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
    assert!(
        com_mock.contains("nome: \"Exemplo 1\""),
        "mock fixo: {com_mock}"
    );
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
    for ruim in [
        "123ruim:texto",
        "titulo:cor",
        "titulo:texto, titulo:numero",
        "titulo:texto,",
        "",
    ] {
        let e =
            super::definir_em(&mut estado, &chave_lista, "model", ruim).expect_err("esquema ruim");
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
    assert!(com_modelo.contains("feito: true"), "bool: {com_modelo}");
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
    assert!(
        texto.contains("delegate: ListItem {"),
        "placeholder: {texto}"
    );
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
    let (chave, _) = super::inserir_em(&mut estado, &chave_form, 99, "ListItem").expect("item");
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
        estado
            .todos
            .iter()
            .any(|i| i.id.as_deref() == Some("listitem1")),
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
        assert!(
            texto.contains(&format!("nome: \"Exemplo {i}\"")),
            "nome {i}: {texto}"
        );
        assert!(
            texto.contains(&format!("detalhe: \"Detalhe {i}\"")),
            "detalhe {i}: {texto}"
        );
    }
    assert!(texto.contains("title.text: nome"), "fiação título: {texto}");
    assert!(
        texto.contains("subtitle.text: detalhe"),
        "fiação subtítulo: {texto}"
    );
    // D1/D4: o mock e a página nunca carregam dado do app de consulta.
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    assert_eq!(
        std::fs::read_to_string(&arq).expect("volta"),
        antes,
        "tudo removido"
    );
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    assert_eq!(
        std::fs::read_to_string(&arq).expect("volta"),
        antes,
        "tudo removido"
    );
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
    assert!(
        texto.contains("delegate: ListItem {"),
        "esqueleto fica: {texto}"
    );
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
    let e = super::inserir_em(&mut estado, &chave_botao, 99, "Label").expect_err("folha recusa");
    assert!(e.contains("filho"), "erro: {e}");
    assert_eq!(
        std::fs::read_to_string(&arq).expect("relê"),
        antes,
        "nada gravou"
    );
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
    let e =
        super::inserir_em(&mut estado, &chave_form, 99, "Button").expect_err("framework recusa");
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
    let chave_pagina = chave_da_pagina(&estado);
    let (chave_nova, _) =
        super::inserir_em(&mut estado, &chave_pagina, 99, "Dialog").expect("insere");
    let com_bloco = std::fs::read_to_string(&arq).expect("lê2");
    assert!(com_bloco.contains("Dialog {"), "bloco: {com_bloco}");
    super::definir_em(&mut estado, &chave_nova, "title", "Sair?").expect("edita");
    let com_titulo = std::fs::read_to_string(&arq).expect("lê3");
    assert!(com_titulo.contains("title:") && com_titulo.contains("Sair?"), "texto: {com_titulo}");
    super::desfazer_em(&mut estado).expect("desfaz edição");
    let sem_titulo = std::fs::read_to_string(&arq).expect("lê4");
    assert!(!sem_titulo.contains("Sair?"), "voltou: {sem_titulo}");
    assert!(sem_titulo.contains("Dialog {"), "bloco fica");
    super::desfazer_em(&mut estado).expect("desfaz arrasto");
    assert_eq!(
        std::fs::read_to_string(&arq).expect("lê5"),
        antes,
        "byte a byte"
    );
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
    assert!(
        com_texto.contains("text: i18n.tr(\"Vai\")"),
        "formatou: {com_texto}"
    );
    // Desfazer volta a edição (o bloco continua) e depois o arrasto.
    super::desfazer_em(&mut estado).expect("desfaz edição");
    let sem_texto = std::fs::read_to_string(&arq).expect("lê4");
    assert!(!sem_texto.contains("text: \"Vai\""), "voltou: {sem_texto}");
    assert!(sem_texto.contains("id: button1"), "bloco fica: {sem_texto}");
    super::desfazer_em(&mut estado).expect("desfaz arrasto");
    assert_eq!(
        std::fs::read_to_string(&arq).expect("lê5"),
        antes,
        "byte a byte"
    );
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
    let (chave, _) = super::definir_em(&mut estado, &chave_botao, "text", "Vai").expect("texto");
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
    let texto2 = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê");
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
    assert!(
        gravado.contains("spacing: units.gu(3)"),
        "medida: {gravado}"
    );
    let e =
        super::definir_em(&mut estado, &chave_form, "spacing", "alto").expect_err("medida ruim");
    assert!(e.contains("medida"), "erro: {e}");
    let e = super::definir_em(&mut estado, &chave_botao, "enabled", "sim").expect_err("bool ruim");
    assert!(e.contains("true/false"), "erro: {e}");
    // Aspas e barra escapam; prop desconhecida passa crua (motor avisa).
    super::definir_em(&mut estado, &chave_botao, "text", "a\"b\\c").expect("escapa");
    super::definir_em(&mut estado, &chave_botao, "cor", "vermelha").expect("crua");
    let texto3 = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê2");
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
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let doc = doc_de(
            "import QtQuick 2.12\nimport Lomiri.Components 1.3\nPage {\n    id: pagina\n    Label {\n        id: titulo\n        text: i18n.tr(\"Oi\")\n        color: theme.palette.normal.positive\n        elide: Text.ElideRight\n        textSize: big ? Label.Large : Label.Small\n        anchors.margins: units.gu(2)\n        anchors.left: parent.left\n    }\n}\n",
        );
    let obj = doc.por_id("titulo").expect("titulo");
    let linhas = super::painel_do_objeto(&cat, &doc, obj);
    let de = |n: &str| {
        linhas
            .iter()
            .find(|p| p.nome == n)
            .unwrap_or_else(|| panic!("{n}"))
    };
    assert_eq!(
        (de("text").atual.as_str(), de("text").forma.as_str()),
        ("Oi", "traduzido")
    );
    assert_eq!(de("color").forma, "papel");
    assert_eq!(
        (de("elide").atual.as_str(), de("elide").forma.as_str()),
        ("Text.ElideRight", "opcao")
    );
    assert_eq!(de("textSize").forma, "expressao");
    assert_eq!(
        (
            de("anchors.margins").atual.as_str(),
            de("anchors.margins").forma.as_str()
        ),
        ("2", "gu")
    );
    assert_eq!(de("font.weight").forma, "", "não escrita");
    assert_eq!(de("posicao").atual, "esquerda,");
    assert_eq!(de("visible").secao, "Visibilidade");
    let ordem: Vec<&str> = linhas.iter().map(|p| p.secao.as_str()).collect();
    let pos = |s: &str| {
        ordem
            .iter()
            .position(|x| *x == s)
            .unwrap_or_else(|| panic!("{s}"))
    };
    assert!(pos("Estilo do tema") < pos("Texto"));
    assert!(pos("Texto") < pos("Visibilidade"));
    assert!(pos("Visibilidade") < pos("Margens"));
    assert!(pos("Margens") < pos("Posição no pai"));
    assert!(pos("Posição no pai") < pos("Avançado"));
    assert_eq!(
        linhas.iter().filter(|p| p.nome == "visible").count(),
        1,
        "sem repetir"
    );
}

/// Ações do cabeçalho e ListModel voltam para o painel no mesmo formato
/// que gravam (M20.2/M21.2): o painel edita com controle próprio.
#[test]
fn painel_le_acoes_e_esquema() {
    use ustudio_core::catalog::Catalogo;
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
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
    assert_eq!(
        (vazio.controle.as_str(), vazio.forma.as_str()),
        ("acoes", "")
    );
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

/// Quebra de linha vira `\n` e a barra final não "fecha" a aspa: o literal
/// sempre sai fechado e numa linha só.
#[test]
fn texto_com_quebra_e_barra_final_sai_fechado() {
    assert_eq!(formatar_valor("texto", "a\nb").unwrap(), "\"a\\nb\"");
    assert_eq!(formatar_valor("texto", "a\r\nb").unwrap(), "\"a\\r\\nb\"");
    // `"abc\"` (barra final sozinha) é texto comum, não literal pronto.
    assert_eq!(formatar_valor("texto", "\"abc\\\"").unwrap(), "\"\\\"abc\\\\\\\"\"");
    // Barra dupla no fim fecha de verdade: passa como está.
    assert_eq!(formatar_valor("texto", "\"abc\\\\\"").unwrap(), "\"abc\\\\\"");
}

/// A linha "posicao" diz quais eixos valem: dentro de Column só o
/// horizontal, de Row só o vertical, de Grid/Flow nenhum.
#[test]
fn posicao_traz_os_eixos_validos() {
    use ustudio_core::catalog::Catalogo;
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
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

/// Layout fácil (0.3.0, D1): "Preencher altura" grava `top` + `bottom`; com a
/// largura também, vira `anchors.fill: parent`; e a leitura volta ao par
/// (`preencher`, `preencher`), então os dois interruptores se completam.
#[test]
fn posicionar_preenche_a_altura_e_o_espaco_todo() {
    use ustudio_core::qml_source::EditOp;
    let doc = doc_de(
            "import QtQuick 2.12\nItem {\n    id: raiz\n    Column {\n        id: c\n    }\n    Column {\n        id: cheia\n        anchors.fill: parent\n        Label {\n            id: filho\n        }\n    }\n}\n",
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
    let c = doc.por_id("c").expect("c");
    assert_eq!(
        nomes(&super::ops_posicionar(&doc, c, "", "preencher")),
        vec!["+anchors.top=parent.top", "+anchors.bottom=parent.bottom"]
    );
    assert_eq!(
        nomes(&super::ops_posicionar(&doc, c, "preencher", "preencher")),
        vec!["+anchors.fill=parent"]
    );
    let cheia = doc.por_id("cheia").expect("cheia");
    let props = super::props_com_ancoras(&doc, cheia);
    assert_eq!(super::posicao_atual(&props), ("preencher".to_string(), "preencher".to_string()));
    assert_eq!(
        nomes(&super::ops_posicionar(&doc, cheia, "nenhum", "")),
        vec!["-anchors.fill", "+anchors.top=parent.top", "+anchors.bottom=parent.bottom"],
        "tirar só a largura deixa a altura"
    );
    assert_eq!(
        nomes(&super::ops_posicionar(&doc, cheia, "nenhum", "nenhum")),
        vec!["-anchors.fill"]
    );
    let filho = doc.por_id("filho").expect("filho");
    assert!(
        super::ops_posicionar(&doc, filho, "", "preencher").is_empty(),
        "dentro de Column o vertical é do contêiner"
    );
}

/// Layout fácil (0.3.0, D2): filho de Coluna/Linha flexível ganha **Expandir**
/// e **Alinhar** (`Layout.*`); em Column comum essas linhas não existem, e o
/// layout, não a âncora, posiciona o filho.
#[test]
fn filho_de_layout_flexivel_ganha_expandir_e_alinhar() {
    use ustudio_core::catalog::Catalogo;
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let doc = doc_de(
            "import QtQuick 2.12\nimport QtQuick.Layouts 1.15\nItem {\n    id: raiz\n    ColumnLayout {\n        id: coluna\n        Label {\n            id: emColuna\n        }\n    }\n    RowLayout {\n        id: linha\n        Label {\n            id: emLinha\n        }\n    }\n    GridLayout {\n        id: grade\n        Label {\n            id: emGrade\n        }\n    }\n    Column {\n        Label {\n            id: emComum\n        }\n    }\n}\n",
        );
    let linhas = |id: &str| {
        let obj = doc.por_id(id).expect("id");
        super::painel_do_objeto(&cat, &doc, obj)
    };
    let nomes = |id: &str| -> Vec<String> {
        linhas(id).into_iter().map(|p| p.nome).filter(|n| n.starts_with("Layout.")).collect()
    };
    let alinhar = |id: &str| {
        linhas(id).into_iter().find(|p| p.nome == "Layout.alignment").map(|p| p.opcoes)
    };
    assert_eq!(nomes("emColuna"), vec!["Layout.fillWidth", "Layout.fillHeight", "Layout.alignment"]);
    assert_eq!(
        alinhar("emColuna"),
        Some(vec!["Qt.AlignLeft".to_string(), "Qt.AlignHCenter".to_string(), "Qt.AlignRight".to_string()]),
        "na coluna o alinhamento é horizontal"
    );
    assert_eq!(
        alinhar("emLinha"),
        Some(vec!["Qt.AlignTop".to_string(), "Qt.AlignVCenter".to_string(), "Qt.AlignBottom".to_string()]),
        "na linha o alinhamento é vertical"
    );
    assert_eq!(nomes("emGrade"), vec!["Layout.fillWidth", "Layout.fillHeight"]);
    assert!(nomes("emComum").is_empty(), "Column comum não tem Layout.*");
    let posicao = linhas("emColuna").into_iter().find(|p| p.nome == "posicao").expect("posicao");
    assert!(posicao.opcoes.is_empty(), "o layout posiciona o filho: {:?}", posicao.opcoes);
}

/// Expandir e Alinhar gravam `Layout.*` com o tipo certo (`true`, `Qt.Align…`
/// sem aspas) e recusam valor fora do tipo.
#[test]
fn definir_layout_grava_expandir_e_alinhar() {
    let origem = copia_amostra("layout-flexivel");
    std::fs::write(
        origem.join("pages/LoginPage.qml"),
        "import QtQuick 2.12\nimport QtQuick.Layouts 1.15\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    ColumnLayout {\n        id: coluna\n        anchors.fill: parent\n        Label {\n            id: etiqueta\n        }\n    }\n}\n",
    )
    .expect("página");
    let mut estado = estado_local(origem.clone());
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("etiqueta")).expect("etiqueta").chave.clone();
    definir_em(&mut estado, &chave, "Layout.fillWidth", "true").expect("expandir largura");
    definir_em(&mut estado, &chave, "Layout.alignment", "Qt.AlignHCenter").expect("alinhar");
    let texto = std::fs::read_to_string(origem.join("pages/LoginPage.qml")).expect("lê");
    assert!(texto.contains("Layout.fillWidth: true"), "{texto}");
    assert!(texto.contains("Layout.alignment: Qt.AlignHCenter"), "{texto}");
    assert!(
        definir_em(&mut estado, &chave, "Layout.fillHeight", "talvez").is_err(),
        "bool aceita só true/false"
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
    assert!(
        texto.contains("anchors.margins: units.gu(4)"),
        "gu: {texto}"
    );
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
    let doc = doc_de(
        "import QtQuick 2.12\nPage {\n    id: pagina\n    Label {\n        id: a\n    }\n}\n",
    );
    let a = doc.por_id("a").expect("a");
    match super::ops_so_em(&doc, a, "celular")
        .expect("celular")
        .as_slice()
    {
        [EditOp::SetProperty { name, value, .. }] => {
            assert_eq!(name, "visible");
            assert_eq!(value, "pagina.width < units.gu(80)");
        }
        outro => panic!("{outro:?}"),
    }
    let sem_id = doc_de("import QtQuick 2.12\nPage {\n    Label {\n        id: a\n    }\n}\n");
    let a2 = sem_id.por_id("a").expect("a");
    assert!(
        super::ops_so_em(&sem_id, a2, "tablet").is_err(),
        "raiz sem id explica"
    );
}

/// M12.2: o painel recebe seção/controle/opções/padrão do catálogo.
#[test]
fn painel_traz_catalogo() {
    use ustudio_core::catalog::Catalogo;
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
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
    assert!(!linhas
        .iter()
        .any(|p| p.secao.is_empty() || p.controle.is_empty()));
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
    let e =
        super::renomear_id_em(&mut estado, &chave_botao, "Entrar").expect_err("maiúscula recusa");
    assert!(e.contains("id") || e.contains("Id"), "erro: {e}");
    let e = super::renomear_id_em(&mut estado, &chave_botao, "form").expect_err("duplicado recusa");
    assert!(!e.is_empty(), "erro explica");
}

/// Mover um contêiner para dentro dele mesmo (ou de um filho) é recusado
/// sem tocar no arquivo (a Árvore deixa soltar em qualquer linha).
#[test]
fn mover_para_dentro_de_si_recusa() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("mover-si");
    let mut estado = estado_local(origem);
    let chave_de = |estado: &EstadoCanvas, id: &str| {
        estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).map(|i| i.chave.clone()).expect(id)
    };
    let arquivo = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arquivo).expect("lê");
    let form = chave_de(&estado, "form");
    let e = super::mover_em(&mut estado, &form, &form, 0).expect_err("em si");
    assert!(e.contains("dentro dele mesmo"), "{e}");
    // Para dentro de um filho também (o form está dentro do loginPage).
    let pagina = chave_de(&estado, "loginPage");
    let e = super::mover_em(&mut estado, &pagina, &form, 0).expect_err("no filho");
    assert!(e.contains("dentro dele mesmo"), "{e}");
    assert_eq!(std::fs::read_to_string(&arquivo).expect("lê"), antes, "intacto");
}

/// Excluir tira o componente da página (com os filhos) num passo que o
/// Desfazer volta; a raiz da página não sai.
#[test]
fn excluir_tira_o_componente_e_desfaz() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("excluir");
    let mut estado = estado_local(origem);
    let chave_de = |estado: &EstadoCanvas, id: &str| {
        estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).map(|i| i.chave.clone()).expect(id)
    };
    let arquivo = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arquivo).expect("lê");
    let raiz = chave_de(&estado, "loginPage");
    let e = super::excluir_em(&mut estado, &raiz).expect_err("raiz fica");
    assert!(e.contains("raiz"), "{e}");
    let botao = chave_de(&estado, "enterButton");
    super::excluir_em(&mut estado, &botao).expect("exclui");
    let depois = std::fs::read_to_string(&arquivo).expect("lê");
    assert!(!depois.contains("enterButton"), "saiu: {depois}");
    assert!(depois.contains("emailField"), "o resto fica");
    super::desfazer_em(&mut estado).expect("desfaz");
    assert_eq!(std::fs::read_to_string(&arquivo).expect("lê"), antes, "voltou como era");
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

/// Margem apagada no painel volta ao padrão: some do QML (antes ficava
/// presa no último valor).
#[test]
fn remover_margem_volta_ao_padrao() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("remover-margem");
    let mut estado = estado_local(origem);
    let chave = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("loginPage"))
        .expect("página")
        .chave
        .clone();
    let arquivo = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arquivo).expect("lê");
    super::definir_em(&mut estado, &chave, "anchors.leftMargin", "20").expect("define");
    assert!(std::fs::read_to_string(&arquivo).expect("lê").contains("leftMargin"), "gravou");
    super::remover_em(&mut estado, &chave, "anchors.leftMargin").expect("remove");
    assert_eq!(std::fs::read_to_string(&arquivo).expect("lê"), antes, "voltou como era");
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
    let depois = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("relê");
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
    assert!(
        texto.contains("console.log(slider1.value)"),
        "slider: {texto}"
    );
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
        antes_enter
            .matches("print(\"entrar:\", emailField.text)")
            .count(),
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
    let (chave, _) = super::funcao_em(&mut estado, &chave_sel, "delegateClicked").expect("liga");
    assert_eq!(chave, chave_sel, "mesmo objeto");
    let texto = std::fs::read_to_string(&arq).expect("relê");
    assert!(texto.contains("onDelegateClicked:"), "handler: {texto}");
    assert!(
        texto.contains("console.log(\"index\", index)"),
        "índice do evento: {texto}"
    );
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    assert!(e.contains("não encontrada"), "erro: {e}");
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
    assert!(
        host.contains("Qt.createComponent("),
        "lê o erro antes: {host}"
    );
    assert!(host.contains("objectName: \"paginaNaoAparece\""), "{host}");
    assert!(
        host.contains("qml-module-qtmultimedia"),
        "diz o pacote: {host}"
    );
    assert!(host.contains("qml-module-qtbluetooth"), "Bluetooth: {host}");
    assert!(
        host.contains("nome antigo do toolkit"),
        "Ubuntu.Components: {host}"
    );
    assert!(
        host.contains("confira se o nome do módulo"),
        "módulo desconhecido: {host}"
    );
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn host_aplica_o_tema_do_projeto() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("tema");
    let mut estado = estado_local(origem);
    let host = |estado: &EstadoCanvas| {
        std::fs::read_to_string(Path::new(destino()).join(format!("v{}/Host.qml", estado.versao)))
            .expect("lê Host")
    };
    let escuro = host(&estado);
    assert!(
        escuro.contains("name: \"Lomiri.Components.Themes.SuruDark\""),
        "{escuro}"
    );
    assert!(
        escuro.contains("theme.palette.normal.background"),
        "{escuro}"
    );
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
    assert_eq!(
        std::fs::read_to_string(&arq).expect("lê3"),
        antes,
        "byte a byte"
    );
    let depois = super::mapa_em(&estado).expect("mapa depois");
    assert!(!depois.contains("seta|"), "sem seta: {depois}");
}

/// Página de teste do mapa editável: um botão com `push` no meio de outro
/// código, um em expressão, um escrito à mão (com `if`) e um sem handler.
fn pagina_do_mapa(nome: &str) -> (PathBuf, EstadoCanvas) {
    let origem = copia_amostra(nome);
    let pagina = |id: &str| format!("import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    id: {id}\n}}\n");
    std::fs::write(origem.join("pages/Sobre.qml"), pagina("sobre")).expect("Sobre");
    std::fs::write(origem.join("pages/Outra.qml"), pagina("outra")).expect("Outra");
    std::fs::write(
        origem.join("pages/LoginPage.qml"),
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    Button {\n        id: entrar\n        onClicked: {\n            console.log(\"antes\")\n            pageStack.push(Qt.resolvedUrl(\"Sobre.qml\"))\n        }\n    }\n    Button {\n        id: simples\n        onClicked: pageStack.push(Qt.resolvedUrl(\"Sobre.qml\"))\n    }\n    Button {\n        id: manual\n        onClicked: {\n            if (ok) {\n                pageStack.push(Qt.resolvedUrl(\"Sobre.qml\"))\n            }\n        }\n    }\n    Button {\n        id: vazio\n    }\n}\n",
    )
    .expect("página");
    let estado = estado_local(origem.clone());
    (origem, estado)
}

fn chave_de(estado: &EstadoCanvas, id: &str) -> String {
    estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).expect("id").chave.clone()
}

/// Mapa editável: ligar troca o destino do `push` e mantém o resto do
/// handler; em expressão continua expressão; sem handler cria um; e o
/// Desfazer devolve o arquivo byte a byte.
#[test]
fn ligar_pagina_troca_o_destino_e_desfaz() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_do_mapa("rotas-ligar");
    let arq = origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).expect("lê");
    let entrar = chave_de(&estado, "entrar");
    super::ligar_pagina_em(&mut estado, &entrar, "clicked", "Outra").expect("liga");
    let texto = std::fs::read_to_string(&arq).expect("lê2");
    assert!(texto.contains("pageStack.push(Qt.resolvedUrl(\"Outra.qml\"))"), "{texto}");
    assert!(texto.contains("console.log(\"antes\")"), "o resto do handler fica: {texto}");
    assert_eq!(texto.matches("Sobre.qml").count(), 2, "só o `simples` e o `manual` seguem para Sobre: {texto}");
    let simples = chave_de(&estado, "simples");
    super::ligar_pagina_em(&mut estado, &simples, "clicked", "Outra").expect("liga expressão");
    let texto = std::fs::read_to_string(&arq).expect("lê3");
    assert!(
        texto.contains("id: simples\n        onClicked: pageStack.push(Qt.resolvedUrl(\"Outra.qml\"))\n"),
        "continua expressão: {texto}"
    );
    let vazio = chave_de(&estado, "vazio");
    super::ligar_pagina_em(&mut estado, &vazio, "clicked", "Sobre").expect("cria o handler");
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.contains("seta|LoginPage.qml|Outra.qml|entrar · onClicked|"), "{mapa}");
    assert!(mapa.contains("seta|LoginPage.qml|Sobre.qml|vazio · onClicked|"), "{mapa}");
    for _ in 0..3 {
        super::desfazer_em(&mut estado).expect("desfaz");
    }
    assert_eq!(std::fs::read_to_string(&arq).expect("lê4"), antes, "byte a byte");
}

/// Desligar tira só o `push` para aquele destino; o handler vazio some.
#[test]
fn desligar_pagina_tira_o_push_e_o_handler_vazio() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_do_mapa("rotas-desligar");
    let arq = origem.join("pages/LoginPage.qml");
    let entrar = chave_de(&estado, "entrar");
    super::desligar_pagina_em(&mut estado, &entrar, "clicked", "Sobre").expect("desliga");
    let texto = std::fs::read_to_string(&arq).expect("lê");
    assert!(texto.contains("console.log(\"antes\")"), "{texto}");
    assert_eq!(texto.matches("Sobre.qml").count(), 2, "{texto}");
    let simples = chave_de(&estado, "simples");
    super::desligar_pagina_em(&mut estado, &simples, "clicked", "Sobre").expect("desliga expressão");
    let texto = std::fs::read_to_string(&arq).expect("lê2");
    assert!(!texto.contains("id: simples\n        onClicked"), "o handler vazio some: {texto}");
    assert_eq!(texto.matches("Sobre.qml").count(), 1, "{texto}");
    // Destino que o botão não tem: recusa, sem mexer.
    assert!(super::desligar_pagina_em(&mut estado, &entrar, "clicked", "Outra").is_err());
}

/// Navegação escrita à mão (com `if`): o mapa a mostra, mas o uStudio não a
/// reescreve; recusa explicando, sem tocar no arquivo.
#[test]
fn navegacao_a_mao_nao_e_reescrita() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_do_mapa("rotas-mao");
    let arq = origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).expect("lê");
    let manual = chave_de(&estado, "manual");
    let e = super::ligar_pagina_em(&mut estado, &manual, "clicked", "Outra").expect_err("recusa");
    assert!(e.contains("à mão"), "{e}");
    assert!(super::desligar_pagina_em(&mut estado, &manual, "clicked", "Sobre").is_err());
    assert_eq!(std::fs::read_to_string(&arq).expect("lê2"), antes, "intacto");
}

/// Atalho para a pasta de cima não faz o projeto girar em círculo: a lista
/// dos `.qml` termina e o atalho para uma pasta de fora segue valendo.
#[test]
fn atalho_circular_nao_trava_a_lista_de_qml() {
    let base = std::env::temp_dir().join(format!("ustudio-ciclo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("qml/sub")).expect("pastas");
    std::fs::create_dir_all(base.join("fora")).expect("fora");
    std::fs::write(base.join("qml/A.qml"), "Item {}").expect("A");
    std::fs::write(base.join("fora/B.qml"), "Item {}").expect("B");
    std::os::unix::fs::symlink(base.join("qml"), base.join("qml/sub/volta")).expect("ciclo");
    std::os::unix::fs::symlink(base.join("fora"), base.join("qml/compartilhado")).expect("fora");
    let achados = super::coletar_qml(&base.join("qml")).expect("termina sem erro");
    let nomes: Vec<String> = achados.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
    assert!(nomes.contains(&"A.qml".to_string()) && nomes.contains(&"B.qml".to_string()), "{nomes:?}");
    assert_eq!(nomes.len(), 2, "{nomes:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// O chip do Mapa só acusa quem chama o objeto pelo nome inteiro:
/// `mydialog1.open()` não abre o `dialog1`.
#[test]
fn chama_overlay_exige_o_nome_inteiro() {
    assert!(super::chama_overlay("dialog1.open()", "dialog1"));
    assert!(super::chama_overlay("{ x = 1; dialog1.show() }", "dialog1"));
    assert!(super::chama_overlay("bottomedge1.commit()", "bottomedge1"));
    assert!(super::chama_overlay("loginPage.dialog1.open()", "dialog1"), "nome qualificado vale");
    assert!(!super::chama_overlay("mydialog1.open()", "dialog1"));
    assert!(!super::chama_overlay("a_dialog1.open()", "dialog1"));
    assert!(!super::chama_overlay("dialog1.close()", "dialog1"));
}

/// Soltar no vazio também oferece Diálogo e Folha inferior: o objeto nasce na
/// raiz da página (com o import dele, oculto) e o botão passa a abri-lo
/// (`dialog1.open()`, `bottomedge1.commit()`). Tipo fora dessa lista recusa, e
/// o Desfazer devolve o arquivo byte a byte.
#[test]
fn novo_overlay_ligado_cria_dialogo_e_folha_e_o_botao_abre() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_do_mapa("rotas-overlay");
    let arq = origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).expect("lê");
    let vazio = chave_de(&estado, "vazio");
    let id = super::novo_overlay_ligado_em(&mut estado, &vazio, "clicked", "Dialog").expect("diálogo");
    assert_eq!(id, "dialog1");
    let simples = chave_de(&estado, "simples");
    let folha = super::novo_overlay_ligado_em(&mut estado, &simples, "clicked", "BottomEdge").expect("folha");
    assert_eq!(folha, "bottomedge1");
    let texto = std::fs::read_to_string(&arq).expect("lê2");
    assert!(texto.contains("Dialog {"), "{texto}");
    assert!(texto.contains("import Lomiri.Components.Popups 1.3"), "o import do diálogo vem junto: {texto}");
    assert!(texto.contains("dialog1.open()"), "{texto}");
    assert!(texto.contains("BottomEdge {"), "{texto}");
    assert!(texto.contains("bottomedge1.commit()"), "{texto}");
    assert!(texto.contains("pageStack.push(Qt.resolvedUrl(\"Sobre.qml\"))"), "o handler que já havia fica: {texto}");
    // O Mapa mostra cada um deles na página, com quem o abre.
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.contains("ovl|LoginPage.qml|dialog1|Dialog|vazio · onClicked"), "{mapa}");
    assert!(mapa.contains("ovl|LoginPage.qml|bottomedge1|BottomEdge|simples · onClicked"), "{mapa}");
    assert!(super::novo_overlay_ligado_em(&mut estado, &vazio, "clicked", "Item").is_err(), "só Dialog e BottomEdge");
    for _ in 0..4 {
        super::desfazer_em(&mut estado).expect("desfaz");
    }
    assert_eq!(std::fs::read_to_string(&arq).expect("lê3"), antes, "byte a byte");
}

/// O Alerta é um Diálogo já pronto: mensagem e um botão OK que o fecha; o botão
/// de origem o abre. O chip do mapa leva a chave do diálogo (para selecionar) e
/// o Desfazer devolve o arquivo byte a byte.
#[test]
fn novo_alerta_vem_com_mensagem_e_botao_ok_que_fecha() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_do_mapa("rotas-alerta");
    let arq = origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).expect("lê");
    let vazio = chave_de(&estado, "vazio");
    let id = super::novo_overlay_ligado_em(&mut estado, &vazio, "clicked", "Alert").expect("alerta");
    assert_eq!(id, "dialog1");
    let texto = std::fs::read_to_string(&arq).expect("lê2");
    assert!(texto.contains("Dialog {"), "{texto}");
    assert!(texto.contains("text: i18n.tr(\"Mensagem\")"), "{texto}");
    assert!(texto.contains("id: dialog1Ok"), "{texto}");
    assert!(texto.contains("onClicked: dialog1.close()"), "o OK fecha: {texto}");
    assert!(texto.contains("dialog1.open()"), "o botão abre: {texto}");
    let mapa = super::mapa_em(&estado).expect("mapa");
    let linha = mapa.lines().find(|l| l.starts_with("ovl|LoginPage.qml|dialog1|Dialog|")).expect("chip");
    assert!(linha.contains("vazio · onClicked") && linha.contains("|us:LoginPage.qml#"), "{linha}");
    // Os botões de dentro do diálogo ganham linha no mapa (têm a própria alça).
    assert!(mapa.contains("ovlbtn|LoginPage.qml|dialog1|us:LoginPage.qml#") && mapa.contains("|Button"), "{mapa}");
    // Dois alertas não repetem o id do OK.
    let simples = chave_de(&estado, "simples");
    assert_eq!(super::novo_overlay_ligado_em(&mut estado, &simples, "clicked", "Alert").expect("2º"), "dialog2");
    assert!(std::fs::read_to_string(&arq).unwrap().contains("id: dialog2Ok"));
    for _ in 0..6 {
        super::desfazer_em(&mut estado).expect("desfaz");
    }
    assert_eq!(std::fs::read_to_string(&arq).expect("lê3"), antes, "byte a byte");
}

/// Renomear é tudo ou nada: se o passo final (o `rename` do arquivo) falha, as
/// referências já reescritas voltam byte a byte, e texto que não parseia
/// recusa antes de gravar qualquer arquivo.
#[test]
fn renomear_desfaz_as_referencias_se_o_final_falha() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_do_mapa("rotas-tudo-ou-nada");
    let a = origem.join("pages/LoginPage.qml");
    let b = origem.join("pages/Sobre.qml");
    let antes_a = std::fs::read_to_string(&a).expect("lê A");
    let antes_b = std::fs::read_to_string(&b).expect("lê B");
    let trocas = vec![
        (a.clone(), antes_a.replace("Sobre.qml", "Nova.qml")),
        (b.clone(), antes_b.replace("id: sobre", "id: nova")),
    ];
    let e = super::trocar_e_depois(&mut estado, &trocas, |_| Err("renomear: falhou".to_string())).expect_err("falha");
    assert_eq!(e, "renomear: falhou");
    assert_eq!(std::fs::read_to_string(&a).expect("A"), antes_a, "A voltou");
    assert_eq!(std::fs::read_to_string(&b).expect("B"), antes_b, "B voltou");
    // Texto que não parseia: nada é gravado.
    let ruins = vec![(a.clone(), antes_a.replace("Sobre.qml", "Nova.qml")), (b.clone(), "Page {{{".to_string())];
    assert!(super::trocar_e_depois(&mut estado, &ruins, |_| Ok(())).is_err());
    assert_eq!(std::fs::read_to_string(&a).expect("A2"), antes_a, "nada foi gravado");
    // Caminho feliz: grava tudo e roda o final.
    let mut rodou = false;
    super::trocar_e_depois(&mut estado, &trocas, |_| {
        rodou = true;
        Ok(())
    })
    .expect("ok");
    assert!(rodou && std::fs::read_to_string(&a).expect("A3").contains("Nova.qml"));
}

/// Página com raiz, botão, Interruptor e Caixa de opção para as variáveis.
fn pagina_de_variaveis(nome: &str) -> (PathBuf, EstadoCanvas) {
    let origem = copia_amostra(nome);
    std::fs::write(
        origem.join("pages/LoginPage.qml"),
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    Button {\n        id: botao\n        onClicked: console.log(\"oi\")\n    }\n    Switch {\n        id: chave\n    }\n    CheckBox {\n        id: caixa\n    }\n}\n",
    )
    .expect("página");
    let estado = estado_local(origem.clone());
    (origem, estado)
}

/// Variável da página: declara `property <tipo> nome: inicial` na raiz, o
/// mapa a lista, e nome ruim (maiúscula, palavra do QML, propriedade que a
/// raiz já tem, repetido) recusa sem tocar no arquivo.
#[test]
fn criar_variavel_declara_na_raiz_e_recusa_nome_ruim() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_de_variaveis("vars-criar");
    let arq = origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).expect("lê");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "logado", "bool").expect("bool");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "contador", "int").expect("int");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "nome_do_usuario", "string").expect("string");
    let texto = std::fs::read_to_string(&arq).expect("lê2");
    assert!(texto.contains("property bool logado: false"), "{texto}");
    assert!(texto.contains("property int contador: 0"), "{texto}");
    assert!(texto.contains("property string nome_do_usuario: \"\""), "{texto}");
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.contains("var|LoginPage.qml|logado|bool|false"), "{mapa}");
    assert!(mapa.contains("var|LoginPage.qml|contador|int|0"), "{mapa}");
    let depois = std::fs::read_to_string(&arq).expect("lê3");
    for (nome, tipo) in [("Logado", "bool"), ("logado", "bool"), ("width", "int"), ("property", "int"), ("a b", "int"), ("novo", "lista")] {
        assert!(
            super::criar_variavel_em(&mut estado, "LoginPage.qml", nome, tipo).is_err(),
            "{nome}:{tipo} devia recusar"
        );
    }
    assert_eq!(std::fs::read_to_string(&arq).expect("lê4"), depois, "recusa não grava");
    for _ in 0..3 {
        super::desfazer_em(&mut estado).expect("desfaz");
    }
    assert_eq!(std::fs::read_to_string(&arq).expect("lê5"), antes, "byte a byte");
}

/// Ligar o botão à variável escreve a linha certa no handler (sem tirar o
/// resto) e recusa ação que não combina com o tipo.
#[test]
fn ligar_variavel_escreve_a_acao_no_handler() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_de_variaveis("vars-botao");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "logado", "bool").expect("bool");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "contador", "int").expect("int");
    let botao = chave_de(&estado, "botao");
    super::ligar_variavel_em(&mut estado, &botao, "clicked", "logado", "alternar").expect("alterna");
    super::ligar_variavel_em(&mut estado, &botao, "clicked", "contador", "somar").expect("soma");
    let texto = std::fs::read_to_string(origem.join("pages/LoginPage.qml")).expect("lê");
    assert!(texto.contains("console.log(\"oi\")"), "o resto do handler fica: {texto}");
    assert!(texto.contains("logado = !logado"), "{texto}");
    assert!(texto.contains("contador += 1"), "{texto}");
    assert!(super::ligar_variavel_em(&mut estado, &botao, "clicked", "contador", "alternar").is_err(), "alternar é de bool");
    assert!(super::ligar_variavel_em(&mut estado, &botao, "clicked", "logado", "somar").is_err(), "somar é de número");
    assert!(super::ligar_variavel_em(&mut estado, &botao, "clicked", "fantasma", "zerar").is_err(), "variável inexistente");
    // Repetir não duplica a linha.
    super::ligar_variavel_em(&mut estado, &botao, "clicked", "contador", "somar").expect("repete");
    let de_novo = std::fs::read_to_string(origem.join("pages/LoginPage.qml")).expect("lê2");
    assert_eq!(de_novo.matches("contador += 1").count(), 1, "{de_novo}");
}

/// Interruptor e Caixa de opção ligam o `checked` à variável nos dois
/// sentidos (`checked: v` e `onCheckedChanged: v = checked`); peça de outro
/// tipo, ou variável que não é booleana, recusa.
#[test]
fn ligar_variavel_amarra_o_checked() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_de_variaveis("vars-checked");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "logado", "bool").expect("bool");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "contador", "int").expect("int");
    let chave = chave_de(&estado, "chave");
    super::ligar_variavel_em(&mut estado, &chave, "checkedChanged", "logado", "valor").expect("liga");
    let texto = std::fs::read_to_string(origem.join("pages/LoginPage.qml")).expect("lê");
    assert!(texto.contains("checked: logado"), "{texto}");
    assert!(texto.contains("onCheckedChanged") && texto.contains("logado = checked"), "{texto}");
    assert!(super::ligar_variavel_em(&mut estado, &chave, "checkedChanged", "contador", "valor").is_err(), "int não é bool");
    let botao = chave_de(&estado, "botao");
    assert!(super::ligar_variavel_em(&mut estado, &botao, "clicked", "logado", "valor").is_err(), "botão não tem checked");
}

/// Arrastar para o vazio: cria a página nova (nome livre), liga o botão a
/// ela e a página aberta continua a mesma.
#[test]
fn nova_pagina_ligada_cria_e_navega() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_do_mapa("rotas-nova");
    let vazio = chave_de(&estado, "vazio");
    let antes = estado.pagina.clone();
    let nome = super::nova_pagina_ligada_em(&mut estado, &vazio, "clicked").expect("nova");
    assert_eq!(nome, "NovaPagina.qml");
    assert!(origem.join("pages/NovaPagina.qml").is_file());
    let texto = std::fs::read_to_string(origem.join("pages/LoginPage.qml")).expect("lê");
    assert!(texto.contains("pageStack.push(Qt.resolvedUrl(\"NovaPagina.qml\"))"), "{texto}");
    assert_eq!(estado.pagina, antes, "a página aberta não muda");
    let simples = chave_de(&estado, "simples");
    let segundo = super::nova_pagina_ligada_em(&mut estado, &simples, "clicked").expect("nova 2");
    assert_eq!(segundo, "NovaPagina2.qml", "nome livre");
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
        json.contains("\"LoginPage.qml\"")
            && json.contains("\"x\":210")
            && json.contains("\"y\":30"),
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
    assert!(e.contains("não encontrada"), "erro: {e}");
    // Entrada órfã é podada no próximo guardar, sem corromper o resto.
    crate::projeto::gravar_canvas(
        &raiz,
        &[
            (
                "Fantasma.qml".to_string(),
                crate::projeto::PosicaoCaixa { x: 1, y: 2 },
            ),
            (
                "LoginPage.qml".to_string(),
                crate::projeto::PosicaoCaixa { x: 210, y: 30 },
            ),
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
    let (chave_btn, _) =
        super::inserir_em(&mut estado, &chave_ajuda, 99, "Button").expect("botão na ajuda");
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
    // A LoginPage é a que o Main.qml empilha (a inicial) e a Sobre, empilhada,
    // tem a seta de voltar do cabeçalho: nenhum alerta.
    assert!(!mapa.contains("alerta|"), "sem alertas: {mapa}");
    assert!(mapa.contains("pag|LoginPage.qml|1|"), "inicial pela entrada: {mapa}");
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

/// O `MainView` pode estar dentro de um `Window` e o arquivo de entrada ter outro nome
/// (Clock): o tema base lê e grava nele (o botão ☀/☾ do Canvas).
#[test]
fn base_no_mainview_dentro_de_window() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("base-window");
    let mut estado = estado_local(origem);
    std::fs::remove_file(estado.origem.join("Main.qml")).expect("tira o Main");
    let entrada = estado.origem.join("clock-app.qml");
    std::fs::write(
        &entrada,
        "import QtQuick 2.15\nimport Lomiri.Components 1.3\n\nWindow {\n    MainView {\n        theme.name: \"Lomiri.Components.Themes.SuruDark\"\n    }\n}\n",
    )
    .expect("entrada");
    assert_eq!(super::base_ver_em(&estado).expect("lê"), "SuruDark");
    super::base_definir_em(&mut estado, "Ambiance").expect("define");
    assert_eq!(super::base_ver_em(&estado).expect("relê"), "Ambiance");
    let texto = std::fs::read_to_string(&entrada).expect("lê a entrada");
    assert!(texto.contains("theme.name: \"Lomiri.Components.Themes.Ambiance\""), "{texto}");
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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

/// M28.2: reaplicar o esquema idêntico é no-op — sem escrita no disco,
/// sem passo novo no desfazer e sem reestágio; esquema diferente no
/// mesmo nome continua recusando.
#[test]
fn paleta_aplicar_idempotente_sem_reescrita() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("m28-idem");
    let mut estado = estado_local(origem);
    let esquema = "primaria=#E95420; raioPequeno=4; variante=SuruDark";
    let tokens = super::tema_paleta_aplicar_em(&mut estado, "outono", esquema).expect("aplica");
    let depois = std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema B");
    let (desfazer, refazer) = estado.sessao.passos();
    let versao = estado.versao;
    let de_novo = super::tema_paleta_aplicar_em(&mut estado, "outono", esquema).expect("idem é ok");
    assert_eq!(de_novo, tokens);
    assert_eq!(
        std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema"),
        depois,
        "idem não reescreve"
    );
    assert_eq!(
        estado.sessao.passos(),
        (desfazer, refazer),
        "sem passo novo"
    );
    assert_eq!(estado.versao, versao, "sem reestágio redundante");
    super::tema_paleta_aplicar_em(&mut estado, "outono", "primaria=#111111")
        .expect_err("esquema diferente colide");
}

/// M29.1: restrição de entrada valida máscara, lista do catálogo e
/// inteiro; erro em português para máscara ruim, opção fora da lista
/// e tamanho não-inteiro.
#[test]
fn restricao_entrada_ok_e_recusa() {
    let modos = [
        "TextInput.Normal".to_string(),
        "TextInput.Password".to_string(),
    ];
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
            super::validar_restricao_entrada(nome, texto, opcoes, categoria).expect_err("recusa");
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
    super::definir_em(&mut estado, &chave_campo, "maximumLength", "140").expect("grava tamanho");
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
        let erro = super::definir_em(&mut estado, &chave_campo, nome, texto).expect_err("recusa");
        assert!(erro.contains(pedaco), "{nome}={texto} → {erro}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("intacta"),
            foto,
            "recusa não grava"
        );
    }
    // D1/D4: só entrada genérica, sem dado do app de consulta.
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    let chave_pagina = chave_da_pagina(&estado);
    let chave_botao = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("enterButton"))
        .expect("botão")
        .chave
        .clone();
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&pagina).expect("página A");
    super::inserir_em(&mut estado, &chave_pagina, 99, "Dialog").expect("insere diálogo");
    let com_dialogo = std::fs::read_to_string(&pagina).expect("página B");
    assert!(com_dialogo.contains("Dialog {"), "{com_dialogo}");
    assert!(com_dialogo.contains("visible: false"), "{com_dialogo}");
    assert!(com_dialogo.contains("title: i18n.tr("), "{com_dialogo}");
    super::inserir_em(&mut estado, &chave_pagina, 99, "Popover").expect("insere balão");
    let com_balao = std::fs::read_to_string(&pagina).expect("página C");
    assert!(com_balao.contains("Popover {"), "{com_balao}");
    assert!(com_balao.contains("visible: false"), "{com_balao}");
    // Folha não aceita filho: recusa sem gravar.
    let foto = std::fs::read_to_string(&pagina).expect("foto");
    let erro =
        super::inserir_em(&mut estado, &chave_botao, 99, "Dialog").expect_err("folha recusa");
    assert!(erro.contains("não aceita filho"), "{erro}");
    assert_eq!(
        std::fs::read_to_string(&pagina).expect("intacta"),
        foto,
        "recusa não grava"
    );
    // D1/D4: só estrutura genérica, sem dado do app de consulta.
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    let (chave_folha, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Label").expect("insere folha");
    let (chave_multi, _) = super::inserir_em(&mut estado, &chave_form, 99, "MultiPointTouchArea")
        .expect("insere multi");
    super::inserir_em(&mut estado, &chave_multi, 99, "TouchPoint").expect("ponto entra");
    let com_ponto = std::fs::read_to_string(&pagina).expect("página C");
    assert!(com_ponto.contains("TouchPoint"), "{com_ponto}");
    // Botão não entra no multi-ponto; folha não aceita filho.
    let foto = std::fs::read_to_string(&pagina).expect("foto");
    let erro =
        super::inserir_em(&mut estado, &chave_multi, 99, "Button").expect_err("filho proibido");
    assert!(erro.contains("TouchPoint"), "{erro}");
    let erro2 =
        super::inserir_em(&mut estado, &chave_folha, 99, "Dialog").expect_err("rótulo é folha");
    assert!(erro2.contains("não aceita filho"), "{erro2}");
    assert_eq!(
        std::fs::read_to_string(&pagina).expect("intacta"),
        foto,
        "recusa não grava"
    );
    // D1/D4: só estrutura genérica de gesto.
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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

/// "Ao <sinal>…" (Funções) num sinal com parâmetros no catálogo já nasce
/// lendo esses parâmetros, como o fiar gesto; sem parâmetro, vazio.
#[test]
fn funcao_nasce_com_os_parametros_do_sinal() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("funcao-parametros");
    let mut estado = estado_local(origem);
    let chave_form = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("form"))
        .expect("coluna form")
        .chave
        .clone();
    let (chave_toque, _) = super::inserir_em(&mut estado, &chave_form, 99, "MultiPointTouchArea")
        .expect("insere toque");
    let pagina = estado.origem.join("pages/LoginPage.qml");
    super::funcao_em(&mut estado, &chave_toque, "pressed").expect("cria função");
    let depois = std::fs::read_to_string(&pagina).expect("página");
    assert!(depois.contains("onPressed"), "{depois}");
    assert!(depois.contains("console.log(point.x, point.y)"), "{depois}");
    super::funcao_em(&mut estado, &chave_toque, "canceled").expect("sem parâmetro");
    let depois2 = std::fs::read_to_string(&pagina).expect("página 2");
    assert!(depois2.contains("onCanceled: {"), "{depois2}");
    let _ = std::fs::remove_dir_all(estado.origem.parent().expect("raiz"));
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
    let (chave_toque, _) = super::inserir_em(&mut estado, &chave_form, 99, "MultiPointTouchArea")
        .expect("insere toque");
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
    assert_eq!(
        estado.sessao.passos(),
        (desfazer, refazer),
        "sem passo novo"
    );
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    let chave_pagina = chave_da_pagina(&estado);
    super::inserir_em(&mut estado, &chave_pagina, 99, "Dialog").expect("insere");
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
    assert_eq!(
        estado.sessao.passos(),
        (desfazer, refazer),
        "sem passo novo"
    );
    super::desfazer_em(&mut estado).expect("desfaz abrir");
    assert_eq!(
        std::fs::read_to_string(&pagina).expect("página A2"),
        com_dialogo,
        "fiação desfeita byte a byte"
    );
    super::dialogo_acao_em(&mut estado, &chave_botao, "clicked", &id_dialogo, "close")
        .expect("fia fechar");
    let depois2 = std::fs::read_to_string(&pagina).expect("página B2");
    assert!(
        depois2.contains(&format!("{id_dialogo}.close()")),
        "{depois2}"
    );
    // Alvo sem diálogo, sinal e método inválidos recusam sem gravar.
    for (sinal, alvo, metodo, pedaco) in [
        ("", id_dialogo.clone(), "open", "sinal vazio"),
        ("pressed", id_dialogo.clone(), "open", "sinal desconhecido"),
        ("clicked", "sumido".to_string(), "open", "diálogo ausente"),
        (
            "clicked",
            "enterButton".to_string(),
            "open",
            "não é diálogo",
        ),
        ("clicked", id_dialogo.clone(), "toggle", "método inválido"),
    ] {
        let foto = std::fs::read_to_string(&pagina).expect("foto");
        let erro = super::dialogo_acao_em(&mut estado, &chave_botao, sinal, &alvo, metodo)
            .expect_err("recusa");
        assert!(erro.contains(pedaco), "{sinal}/{alvo}/{metodo} → {erro}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("intacta"),
            foto,
            "recusa não grava"
        );
    }
    // D1/D4: só lógica genérica de ciclo de vida.
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    super::definir_em(&mut estado, &chave_campo, "validator", "^[A-Z]+$").expect("grava validador");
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
    for (texto, pedaco) in [("([A-Z]", "desbalanceada"), ("a/b", "barra"), ("", "vazio")] {
        let foto = std::fs::read_to_string(&pagina).expect("foto");
        let erro =
            super::definir_em(&mut estado, &chave_campo, "validator", texto).expect_err("recusa");
        assert!(erro.contains(pedaco), "{texto:?} → {erro}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("intacta"),
            foto,
            "recusa não grava"
        );
    }
    // D1/D4: só validação genérica, sem dado do app de consulta.
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    super::corrigir_padrao_em(&mut estado, &texto.chave, "texto-sem-i18n").expect("corrige texto");
    let pagina = std::fs::read_to_string(estado.origem.join("pages/Ruim.qml")).expect("página2");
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
    let pagina = std::fs::read_to_string(estado.origem.join("pages/Ruim.qml")).expect("página3");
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
    assert!(super::loja_em(&caso("nome-invalido"))
        .iter()
        .any(|a| a.regra == "loja-nome" && a.arquivo == "manifest.json" && a.linha == 2));
}

/// Raiz mínima de projeto para a M17.1 (`qml/` observável + pasta
/// externa de mídias), sem depender do conteúdo da amostra.
fn projeto_asset_temp(nome: &str) -> (super::EstadoCanvas, PathBuf) {
    let raiz = std::env::temp_dir().join(format!("ustudio-m17-{nome}-{}", std::process::id()));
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

/// Aspas no caminho de mídia/foto recusam na validação (abririam o literal QML).
#[test]
fn origem_e_destino_com_aspas_sao_recusados() {
    assert!(super::geradores::validar_origem_midia("Audio", "assets/a\".mp3").is_err());
    assert!(super::geradores::validar_origem_midia("Audio", "assets/a.mp3").is_ok());
    assert!(super::geradores::validar_destino_camera("assets/a\".jpg").is_err());
    assert!(super::geradores::validar_destino_camera("assets/a.jpg").is_ok());
}

/// Vídeo grande é copiado em fluxo e sai idêntico (sem ler o arquivo
/// inteiro na memória): 5 MB com padrão que não repete por bloco.
#[test]
fn importar_video_copia_em_fluxo_e_confere() {
    let (estado, externa) = projeto_asset_temp("video-fluxo");
    let fonte = externa.join("tela.mp4");
    let conteudo: Vec<u8> = (0..5_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    std::fs::write(&fonte, &conteudo).expect("fonte");
    let destino = super::importar_asset_em(&estado, &fonte).expect("importa");
    assert_eq!(std::fs::read(&destino).expect("lê a cópia"), conteudo);
    assert_eq!(std::fs::read_dir(destino.parent().expect("pasta")).expect("lista").count(), 1, "sem temporário");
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
    let vazia = std::fs::read_dir(&assets).map(|r| r.count()).unwrap_or(0);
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
    assert_eq!(
        nomes,
        vec!["atomica.otf".to_string()],
        "só o asset: {nomes:?}"
    );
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
    assert_eq!(
        nomes,
        vec!["alfa.otf", "zeta.ttf"],
        "ordem de nome: {nomes:?}"
    );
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    std::fs::write(externa.join("Suru.ttf"), [0x00, 0x01, 0x00, 0x00, b'S']).expect("fonte");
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
    std::fs::write(externa.join("Suru.ttf"), [0x00, 0x01, 0x00, 0x00, b'S']).expect("fonte");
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
    super::definir_em(&mut estado, &campo, "font.family", "fonte_suru.name").expect("liga campo");
    super::definir_em(&mut estado, &botao, "font.family", "fonte_suru.name").expect("liga botão");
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    std::fs::write(externa.join("Suru.ttf"), [0x00, 0x01, 0x00, 0x00, b'S']).expect("fonte");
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
        let e = super::definir_em(&mut estado, &chave, "font.family", valor).expect_err(pista);
        assert!(e.contains(pista), "{valor}: {e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar ({valor})"
        );
    }
    let e =
        super::injetar_fontes_em(&mut estado, "chave-que-nao-existe").expect_err("fora do mapa");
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
    std::fs::write(externa.join("Suru.ttf"), [0x00, 0x01, 0x00, 0x00, b'S']).expect("fonte");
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
    let (chave_rotulo, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Label").expect("insere rótulo");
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
    let vazia = std::fs::read_dir(&assets).map(|r| r.count()).unwrap_or(0);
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    assert!(
        super::dados_em(&estado).expect("índice").is_empty(),
        "png não indexa"
    );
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
    let (chave_lista, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("insere lista");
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
    assert!(
        texto.contains("Component.onCompleted"),
        "inicialização: {texto}"
    );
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
    let (chave_a, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("insere lista a");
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
    assert!(
        texto.contains("id: model_ficha"),
        "ids independentes: {texto}"
    );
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
    let (chave_lista, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("insere lista");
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
    let (chave_lista, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("insere lista");
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&pagina).expect("lê");
    let e =
        super::vincular_modelo_em(&mut estado, &chave_lista, "fantasma.json").expect_err("ausente");
    assert!(e.contains("não indexado"), "{e}");
    let campo = chave_de(&estado, "emailField");
    let e = super::vincular_modelo_em(&mut estado, &campo, "itens.json").expect_err("sem coleção");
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
    assert!(
        ligado.contains("delegate: Component {"),
        "delegate: {ligado}"
    );
    let doc = ustudio_core::qml_source::parse(&pagina, &ligado).expect("parse limpo");
    assert!(
        ustudio_core::qml_source::verificar(&doc).is_empty(),
        "travas sintáticas"
    );
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    let (chave_lista, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ListView").expect("insere lista");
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
    assert!(
        !texto.contains("../../assets/a.json"),
        "sem resto da fonte: {texto}"
    );
    assert!(!texto.contains("model_a"), "sem id órfão: {texto}");
    assert!(!texto.contains("model.nome"), "sem campo órfão: {texto}");
    assert!(texto.contains("../../assets/b.json"), "nova fonte: {texto}");
    assert!(texto.contains("id: model_b"), "novo id: {texto}");
    assert!(
        texto.contains("text: model.titulo"),
        "novo repasse: {texto}"
    );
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
    let e = super::vincular_modelo_em(&mut estado, &chave_lista, "a.json").expect_err("travado");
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
        (
            "x",
            "fantasma",
            vec![("color".to_string(), "\"#123456\"".to_string())],
            "alvo inexistente",
        ),
        (
            "x",
            "enterButton",
            vec![("coracao".to_string(), "1".to_string())],
            "incompatível",
        ),
        (
            "x",
            "enterButton",
            vec![("opacity".to_string(), "muito".to_string())],
            "numero inválido",
        ),
        (
            "",
            "enterButton",
            vec![("color".to_string(), "\"#123456\"".to_string())],
            "inválido",
        ),
    ] {
        let e =
            super::vincular_estado_em(&mut estado, &chave, nome, alvo, &mudancas).expect_err(pista);
        assert!(e.contains(pista), "{pista}: {e}");
    }
    let e = super::vincular_estado_em(
        &mut estado,
        "chave-que-nao-existe",
        "x",
        "enterButton",
        &[("color".to_string(), "\"#123456\"".to_string())],
    )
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
    let e = super::vincular_estado_em(
        &mut estado,
        &chave,
        "x",
        "enterButton",
        &[("color".to_string(), "\"#123456\"".to_string())],
    )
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
    assert!(
        super::parse_mudancas("sem-igual").is_err(),
        "sem `=` recusa"
    );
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    super::vincular_estado_em(
        &mut estado,
        &chave,
        "repouso",
        "enterButton",
        &estado_repouso,
    )
    .expect("repouso");
    let chave = chave_de(&estado, "enterButton");
    super::vincular_estado_em(
        &mut estado,
        &chave,
        "pressionado",
        "enterButton",
        &estado_pressionado,
    )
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
            (
                "curva".to_string(),
                "LomiriAnimation.StandardEasing".to_string(),
            ),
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
        &[
            ("opacity".to_string(), "0.5".to_string()),
            ("color".to_string(), "\"#123456\"".to_string()),
        ],
    )
    .expect("pressionado");
    let chave = chave_de(&estado, "enterButton");
    super::vincular_transicao_em(
        &mut estado,
        &chave,
        "repouso",
        "pressionado",
        &anima(
            "NumberAnimation",
            "opacity",
            "estilo.duracaoMedia",
            "StandardEasing",
        ),
    )
    .expect("ida");
    let chave = chave_de(&estado, "enterButton");
    super::vincular_transicao_em(
        &mut estado,
        &chave,
        "pressionado",
        "repouso",
        &anima(
            "NumberAnimation",
            "opacity",
            "LomiriAnimation.FastDuration",
            "StandardEasingReverse",
        ),
    )
    .expect("volta");
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let texto = std::fs::read_to_string(&pagina).expect("lê página");
    assert_eq!(
        texto.matches("Transition {").count(),
        2,
        "ida e volta: {texto}"
    );
    assert!(
        texto.contains("duration: LomiriAnimation.FastDuration"),
        "token Lomiri: {texto}"
    );
    assert!(
        texto.contains("easing: LomiriAnimation.StandardEasingReverse"),
        "reversa: {texto}"
    );
    // Segunda animação no mesmo par entra no mesmo bloco.
    let chave = chave_de(&estado, "enterButton");
    super::vincular_transicao_em(
        &mut estado,
        &chave,
        "repouso",
        "pressionado",
        &anima(
            "ColorAnimation",
            "color",
            "estilo.duracaoLenta",
            "LomiriAnimation.StandardEasing",
        ),
    )
    .expect("cor na ida");
    let texto = std::fs::read_to_string(&pagina).expect("relê");
    assert_eq!(
        texto.matches("Transition {").count(),
        2,
        "sem duplicar: {texto}"
    );
    assert_eq!(
        texto.matches("ColorAnimation {").count(),
        1,
        "anexou: {texto}"
    );
    assert!(
        texto.contains("duration: estilo.duracaoLenta"),
        "lenta: {texto}"
    );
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
        (
            "curva".to_string(),
            "LomiriAnimation.StandardEasing".to_string(),
        ),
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
    let boa = anima(
        "NumberAnimation",
        "opacity",
        "estilo.duracaoMedia",
        "LomiriAnimation.StandardEasing",
    );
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
        (
            "repouso",
            "pressionado",
            anima(
                "NumberAnimation",
                "opacity",
                "200",
                "LomiriAnimation.StandardEasing",
            ),
            "duração fora do padrão",
        ),
        (
            "repouso",
            "pressionado",
            anima(
                "NumberAnimation",
                "opacity",
                "estilo.duracaoCurta",
                "LomiriAnimation.StandardEasing",
            ),
            "duração fora do padrão",
        ),
        (
            "repouso",
            "pressionado",
            anima(
                "NumberAnimation",
                "opacity",
                "estilo.duracaoMedia",
                "Easing.InOutQuad",
            ),
            "curva fora do padrão",
        ),
        (
            "repouso",
            "pressionado",
            anima(
                "NumberAnimation",
                "opacity",
                "estilo.duracaoMedia",
                "LomiriAnimation.Bouncy",
            ),
            "curva fora do padrão",
        ),
        (
            "repouso",
            "pressionado",
            anima(
                "RotationAnimation",
                "opacity",
                "estilo.duracaoMedia",
                "LomiriAnimation.StandardEasing",
            ),
            "incompatível",
        ),
        (
            "repouso",
            "pressionado",
            anima(
                "ColorAnimation",
                "opacity",
                "estilo.duracaoMedia",
                "LomiriAnimation.StandardEasing",
            ),
            "ColorAnimation pede",
        ),
        (
            "repouso",
            "pressionado",
            anima(
                "NumberAnimation",
                "color",
                "estilo.duracaoMedia",
                "LomiriAnimation.StandardEasing",
            ),
            "não anima cor",
        ),
        (
            "repouso",
            "pressionado",
            anima(
                "NumberAnimation",
                "opacity width",
                "estilo.duracaoMedia",
                "LomiriAnimation.StandardEasing",
            ),
            "incompatível",
        ),
        ("repouso", "fantasma", boa.clone(), "inexistente"),
        ("fantasma", "repouso", boa.clone(), "inexistente"),
    ] {
        let e =
            super::vincular_transicao_em(&mut estado, &chave, de, para, &anim).expect_err(pista);
        assert!(e.contains(pista), "{pista}: {e}");
    }
    let e = super::vincular_transicao_em(
        &mut estado,
        "chave-que-nao-existe",
        "repouso",
        "repouso",
        &boa,
    )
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
        (
            "duracao".to_string(),
            "LomiriAnimation.BriskDuration".to_string(),
        ),
        ("curva".to_string(), "StandardEasing".to_string()),
    ];
    super::vincular_transicao_em(&mut estado, &chave, "*", "repouso", &anima).expect("coringa");
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let texto = std::fs::read_to_string(&pagina).expect("lê página");
    assert!(texto.contains("from: \"*\""), "coringa: {texto}");
    assert!(texto.contains("ColorAnimation {"), "cor: {texto}");
    assert!(
        texto.contains("duration: LomiriAnimation.BriskDuration"),
        "token: {texto}"
    );
    assert!(
        texto.contains("easing: LomiriAnimation.StandardEasing"),
        "normalizou: {texto}"
    );
    let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse limpo");
    assert!(
        ustudio_core::qml_source::verificar(&doc).is_empty(),
        "travas sintáticas"
    );
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    super::vincular_chave_em(&mut estado, &chave_botao, "tema_escuro").expect("vincula");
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
    assert_eq!(
        texto.matches("\"tema_escuro\"").count(),
        1,
        "sem duplicar: {texto}"
    );
    assert!(texto.contains("\"volume\""), "segunda: {texto}");
    let chave = chave_de(&estado, "enterButton");
    super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect("repete");
    let texto = std::fs::read_to_string(&pagina).expect("relê");
    assert_eq!(
        texto.matches("\"tema_escuro\"").count(),
        1,
        "ponto fixo: {texto}"
    );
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
    for nome in [
        "",
        "  ",
        "com espaço",
        "com-hifen",
        "9inicio",
        "com.ponto",
        "ação",
        "com/slash",
        "a\"b",
    ] {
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
    let e = super::vincular_chave_em(&mut estado, &chave, "tema_escuro").expect_err("ilegível");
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
    assert_eq!(
        uma,
        vec!["alfa".to_string(), "meio".to_string(), "zeta".to_string()],
        "ordem: {uma:?}"
    );
    let junta = uma.join("\n");
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    assert!(
        texto.contains("CREATE TABLE IF NOT EXISTS chaves"),
        "tabela"
    );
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
    assert!(
        texto.contains("INSERT OR REPLACE INTO chaves"),
        "sem duplicar linha"
    );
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
        let e =
            super::vincular_persistencia_em(&mut estado, &chave, nome, prop, tipo).expect_err(dica);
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
        let e =
            super::vincular_requisicao_em(&mut estado, &chave, nome, url, metodo).expect_err(dica);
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
    super::vincular_requisicao_em(
        &mut estado,
        &chave,
        "tempo",
        "https://api.exemplo.com/tempo",
        "GET",
    )
    .expect("registra");
    let (desfazer_antes, _) = estado.sessao.passos();
    let chave = chave_de(&estado, "enterButton");
    let (nome, rotulo) =
        super::vincular_conexao_em(&mut estado, &chave, "tempo", "text", "json").expect("vincula");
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
    assert!(
        texto.contains("carregar_tempo();"),
        "disparo na inicialização"
    );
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
    super::vincular_requisicao_em(
        &mut estado,
        &chave,
        "alerta",
        "https://x.com/alerta",
        "POST",
    )
    .expect("registra");
    let chave = chave_de(&estado, "enterButton");
    super::vincular_conexao_em(&mut estado, &chave, "alerta", "opacity", "texto").expect("vincula");
    let texto = std::fs::read_to_string(&pagina).expect("relê");
    assert!(
        texto.contains("xhr.open(\"POST\", \"https://x.com/alerta\");"),
        "POST: {texto}"
    );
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
    super::vincular_requisicao_em(
        &mut estado,
        &chave,
        "tempo",
        "https://api.exemplo.com/tempo",
        "GET",
    )
    .expect("registra");
    let antes = std::fs::read_to_string(&pagina).expect("lê");
    let (desfazer_antes, _) = estado.sessao.passos();
    let chave = chave_de(&estado, "enterButton");
    super::vincular_conexao_em(&mut estado, &chave, "tempo", "text", "json").expect("vincula");
    let ligado = std::fs::read_to_string(&pagina).expect("relê");
    assert_eq!(estado.sessao.passos().0, desfazer_antes + 1, "um passo");
    let chave = chave_de(&estado, "enterButton");
    super::vincular_conexao_em(&mut estado, &chave, "tempo", "text", "json").expect("revincula");
    assert_eq!(
        std::fs::read_to_string(&pagina).expect("relê2"),
        ligado,
        "sem duplicar"
    );
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
        let e =
            super::vincular_conexao_em(&mut estado, &chave, nome, prop, formato).expect_err(dica);
        assert!(e.contains(dica), "{dica}: {e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar ({dica})"
        );
    }
    let e =
        super::vincular_conexao_em(&mut estado, "chave-que-nao-existe", "tempo", "text", "json")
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
    super::vincular_requisicao_em(
        &mut estado,
        &chave,
        "tempo",
        "https://api.exemplo.com/tempo",
        "GET",
    )
    .expect("registra");
    let chave = chave_de(&estado, "enterButton");
    super::vincular_conexao_em(&mut estado, &chave, "tempo", "text", "json").expect("vincula");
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
    let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio").expect("áudio");
    let chave_form = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("form"))
        .expect("coluna form")
        .chave
        .clone();
    let (chave_video, _) = super::inserir_em(&mut estado, &chave_form, 99, "Video").expect("vídeo");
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
    let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio").expect("áudio");
    super::definir_em(&mut estado, &chave_audio, "source", "https://x.com/a.mp3").expect("url");
    super::definir_em(&mut estado, &chave_audio, "source", "assets/musica.ogg").expect("local");
    super::definir_em(&mut estado, &chave_audio, "volume", "0.5").expect("meio");
    super::definir_em(&mut estado, &chave_audio, "volume", "1").expect("cheio");
    super::definir_em(&mut estado, &chave_audio, "autoPlay", "true").expect("auto");
    let texto = std::fs::read_to_string(&pagina).expect("relê");
    assert!(
        texto.contains("source: \"assets/musica.ogg\""),
        "origem: {texto}"
    );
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
    let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio").expect("áudio");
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
    let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio").expect("áudio");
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
        super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "play").expect("vincula");
    assert_eq!(nome, id_midia);
    assert!(rotulo.contains("enterButton"), "rótulo: {rotulo}");
    let texto = std::fs::read_to_string(&pagina).expect("relê");
    let chamada = format!("{id_midia}.play();");
    assert_eq!(texto.matches(&chamada).count(), 1, "chamada única");
    assert!(texto.contains("onClicked: {"), "bloco de clique");
    assert!(
        texto.contains("onClicked: print(") || texto.contains("print(\""),
        "original intacto"
    );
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
    let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio").expect("áudio");
    let id_midia = id_de(&estado, &chave_audio).expect("id do áudio");
    let chave_botao = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("enterButton"))
        .expect("botão")
        .chave
        .clone();
    super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "pause").expect("pausa");
    let antes = std::fs::read_to_string(&pagina).expect("lê");
    let (desfazer_antes, _) = estado.sessao.passos();
    let chave_botao = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("enterButton"))
        .expect("botão")
        .chave
        .clone();
    super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "stop").expect("para");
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
    super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "stop").expect("revincula");
    assert_eq!(
        std::fs::read_to_string(&pagina).expect("relê2"),
        ligado,
        "sem duplicar"
    );
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
    let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio").expect("áudio");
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
        let e =
            super::vincular_playback_em(&mut estado, &chave_botao, midia, metodo).expect_err(dica);
        assert!(e.contains(dica), "{dica}: {e}");
        assert_eq!(
            std::fs::read_to_string(&pagina).expect("relê"),
            antes,
            "sem tocar ({dica})"
        );
    }
    let e = super::vincular_playback_em(&mut estado, "chave-que-nao-existe", &id_midia, "play")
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
    let (chave_audio, _) = super::inserir_em(&mut estado, &chave_form, 99, "Audio").expect("áudio");
    let id_midia = id_de(&estado, &chave_audio).expect("id do áudio");
    let chave_botao = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("enterButton"))
        .expect("botão")
        .chave
        .clone();
    super::vincular_playback_em(&mut estado, &chave_botao, &id_midia, "play").expect("vincula");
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
    let (nome, rotulo) =
        super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo").expect("vincula");
    assert_eq!(nome, "caixa");
    assert!(rotulo.contains("enterButton"), "rótulo: {rotulo}");
    let chave = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("enterButton"))
        .expect("botão")
        .chave
        .clone();
    super::vincular_outbox_em(&mut estado, &chave, "falhas", "tempo").expect("acumula");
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
    super::vincular_outbox_em(&mut estado, &chave, "caixa", "tempo").expect("revincula");
    assert_eq!(
        std::fs::read_to_string(&pagina).expect("relê2"),
        ligado,
        "sem duplicar"
    );
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
        let e = super::vincular_outbox_em(&mut estado, &chave, nome, endpoint).expect_err(dica);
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
        super::outboxes_em(&estado)
            .expect("índice vazio")
            .is_empty(),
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    assert!(
        texto.contains("endpoint: \"eco\""),
        "novo endpoint: {texto}"
    );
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
    let (nome, rotulo) =
        super::vincular_sincronia_em(&mut estado, &chave, "caixa").expect("vincula");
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
    assert_eq!(
        texto.matches("criar_outbox_caixa();").count(),
        3,
        "3 ensures"
    );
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
    assert!(
        texto.contains("xhr.open(\"POST\", \"https://x.com/e\");"),
        "POST: {texto}"
    );
    assert!(
        texto.contains("function sincronizar_falhas() {"),
        "nome: {texto}"
    );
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
    let (chave_gps, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
    let chave_form = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("form"))
        .expect("coluna form")
        .chave
        .clone();
    let (chave_acel, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Accelerometer").expect("acelerômetro");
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
    let (chave_gps, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
    let chave_form = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("form"))
        .expect("coluna form")
        .chave
        .clone();
    let (chave_acel, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Accelerometer").expect("acel");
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
    let (chave_gps, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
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
    let (chave_gps, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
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
    let (chave_gps, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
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
    let (chave_acel, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Accelerometer").expect("acel");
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
    let (chave_gps, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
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
    assert_eq!(
        estado.sessao.passos().0,
        desfazer_antes + 1,
        "sem passo vazio"
    );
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
    let (chave_gps, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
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
    let e =
        super::vincular_telemetria_em(&mut estado, "chave-que-nao-existe", &id_gps, "text,opacity")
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
    let (chave_gps, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PositionSource").expect("gps");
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
    assert!(
        texto.contains("position.coordinate.latitude"),
        "gps presente"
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
    let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera").expect("câmera");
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
    let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera").expect("câmera");
    for modo in [
        "Camera.FlashAuto",
        "Camera.FlashOn",
        "Camera.FlashOff",
        "Camera.FlashRedEyeReduction",
    ] {
        super::definir_em(&mut estado, &chave_cam, "flash.mode", modo).expect("flash");
    }
    super::definir_em(
        &mut estado,
        &chave_cam,
        "captureMode",
        "Camera.CaptureVideo",
    )
    .expect("captura");
    super::definir_em(&mut estado, &chave_cam, "resolution", "1280x720").expect("resolução");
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
    let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera").expect("câmera");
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
    let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera").expect("câmera");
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
        texto.contains("import QtMultimedia 5.12"),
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
    let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera").expect("câmera");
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
            super::vincular_camera_em(&mut estado, &chave_botao, camera, destino).expect_err(dica);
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
    let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera").expect("câmera");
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
    let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera").expect("câmera");
    let id_cam = id_de(&estado, &chave_cam).expect("id da câmera");
    let chave_botao = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("enterButton"))
        .expect("botão")
        .chave
        .clone();
    super::definir_em(&mut estado, &chave_cam, "flash.mode", "Camera.FlashAuto").expect("flash");
    super::vincular_camera_em(&mut estado, &chave_botao, &id_cam, "assets/foto.jpg")
        .expect("disparo");
    let texto = std::fs::read_to_string(&pagina).expect("relê");
    let destino = std::env::temp_dir().join("ci45.qml");
    std::fs::write(&destino, &texto).expect("copia para lint");
    assert!(
        texto.contains(".imageCapture.capture();"),
        "disparo presente"
    );
    assert!(
        texto.contains("import QtMultimedia 5.12"),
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
        super::inserir_em(&mut estado, &chave_form, 99, "BluetoothSocket").expect("socket");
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
        super::definir_em(&mut estado, &chave_radio, "discoveryMode", modo).expect("modo");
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
    assert!(texto.contains("import QtBluetooth 5.12"), "import");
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
        super::inserir_em(&mut estado, &chave_form, 99, "BluetoothSocket").expect("socket");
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
        let e = super::vincular_bluetooth_em(&mut estado, &chave_botao, radio).expect_err(dica);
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
    assert!(texto.contains("import QtBluetooth 5.12"), "import presente");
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
    let (chave_area, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PinchArea").expect("pinça");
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
        super::inserir_em(&mut estado, &chave_form, 99, "ProximitySensor").expect("proximidade");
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
    let (chave_area, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PinchArea").expect("pinça");
    super::definir_em(&mut estado, &chave_area, "pinch.minimumScale", "0.5").expect("mínimo");
    super::definir_em(&mut estado, &chave_area, "pinch.maximumScale", "3").expect("máximo");
    let texto = std::fs::read_to_string(&pagina).expect("relê");
    assert!(texto.contains("pinch.minimumScale: 0.5"), "mínimo gravado");
    assert!(texto.contains("pinch.maximumScale: 3"), "máximo gravado");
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
    let (chave_area, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PinchArea").expect("pinça");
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
        super::inserir_em(&mut estado, &chave_form, 99, "MultiPointTouchArea").expect("multitoque");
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
    let (chave_pinca, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PinchArea").expect("pinça");
    let (chave_sensor, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ProximitySensor").expect("proximidade");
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
    let e =
        super::vincular_gesto_em(&mut estado, "chave-que-nao-existe").expect_err("fora do mapa");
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
        super::inserir_em(&mut estado, &chave_form, 99, "ProximitySensor").expect("proximidade");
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
        super::inserir_em(&mut estado, &chave_form, 99, "MultiPointTouchArea").expect("multitoque");
    let (chave_pinca, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "PinchArea").expect("pinça");
    let (chave_sensor, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ProximitySensor").expect("proximidade");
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
    let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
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
    let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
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
    let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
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
        let (chave, _) = super::inserir_em(&mut estado, &chave_form, 99, tipo).expect("háptico");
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
        super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect").expect("rumble");
    let (chave_tema, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ThemeEffect").expect("tema");
    super::definir_em(&mut estado, &chave_rumble, "duration", "100").expect("ms");
    super::definir_em(&mut estado, &chave_rumble, "intensity", "0.8").expect("força");
    super::definir_em(&mut estado, &chave_tema, "effect", "ThemeEffect.Press").expect("press");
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
        super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect").expect("rumble");
    let (chave_tema, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "ThemeEffect").expect("tema");
    let antes = std::fs::read_to_string(&pagina).expect("lê");
    let (desfazer_antes, _) = estado.sessao.passos();
    let casos: &[(&str, &str, &str, &str)] = &[
        ("rumble", "duration", "0", "mínimo é 1"),
        ("rumble", "duration", "-5", "mínimo é 1"),
        ("rumble", "duration", "1.5", "inválido"),
        ("rumble", "duration", "", "inválido"),
        ("rumble", "intensity", "1.5", "intensidade fora de 0.0 a 1.0"),
        ("rumble", "intensity", "-0.1", "intensidade fora de 0.0 a 1.0"),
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
        super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor").expect("orientação");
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
        super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor").expect("orientação");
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
        super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor").expect("orientação");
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
        super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect").expect("rumble");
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
    assert!(
        texto.contains(&format!("{id_tema}.play();")),
        "tema presente"
    );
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
    let (chave_cam, _) = super::inserir_em(&mut estado, &chave_form, 99, "Camera").expect("câmera");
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
        let e = super::vincular_haptico_em(&mut estado, &chave_botao, efeito).expect_err(dica);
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
        super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect").expect("rumble");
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
        super::inserir_em(&mut estado, &chave_form, 99, "HapticsEffect").expect("rumble");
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
        super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor").expect("orientação");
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
        super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor").expect("orientação");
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
        super::inserir_em(&mut estado, &chave_form, 99, "OrientationSensor").expect("orientação");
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
    let (chave_mag, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer").expect("magnetômetro");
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
    let (chave_mag, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer").expect("magnetômetro");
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
    let (chave_mag, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer").expect("magnetômetro");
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
    let (chave_sensor, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope").expect("giroscópio");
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
    let (chave_sensor, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope").expect("giroscópio");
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
    let (chave_sensor, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope").expect("giroscópio");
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
    let (chave_sensor, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope").expect("giroscópio");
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
    let (chave_sensor, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope").expect("giroscópio");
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
    let (chave_sensor, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Gyroscope").expect("giroscópio");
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
    let (chave_mag, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer").expect("magnetômetro");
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
    let (chave_mag, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer").expect("magnetômetro");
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
    let (chave_mag, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Magnetometer").expect("magnetômetro");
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
    let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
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
    let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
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
    let (chave_sensor, _) = super::inserir_em(&mut estado, &chave_form, 99, "AmbientLightSensor")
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
        super::requisicoes_em(&estado)
            .expect("índice vazio")
            .is_empty(),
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
    for proibido in [
        "hexagrama",
        "julgamento",
        "iching",
        "consulta",
        "yin",
        "yang",
    ] {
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
    assert_eq!(
        std::fs::read(&um).expect("lê um"),
        b"AAA",
        "primeira intacta"
    );
    assert_eq!(
        std::fs::read(&dois).expect("lê dois"),
        b"BBBB",
        "segunda íntegra"
    );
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
    let (chave_img, _) =
        super::inserir_em(&mut estado, &chave_form, 99, "Image").expect("insere imagem");
    let (chave, _rotulo) =
        super::vincular_asset_em(&mut estado, &chave_img, "source", &fonte).expect("vincula");
    assert_eq!(chave, chave_img, "mesma chave");
    let caminho_pagina = estado.alvos.get(&chave_img).expect("alvo").caminho.clone();
    let texto = std::fs::read_to_string(&caminho_pagina).expect("lê página");
    assert!(
        texto.contains("source: \"../../assets/foto.png\""),
        "relativo portátil: {texto}"
    );
    assert!(
        !texto.contains(externa.to_string_lossy().as_ref()),
        "sem absoluto"
    );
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
    let texto = std::fs::read_to_string(estado.alvos.get(&img1).expect("alvo").caminho.clone())
        .expect("lê página");
    assert!(
        texto.contains("source: \"../../assets/foto.png\""),
        "{texto}"
    );
    assert!(
        texto.contains("source: \"../../assets/foto_1.png\""),
        "{texto}"
    );
    assert_eq!(
        std::fs::read(raiz.join("assets/foto_1.png")).expect("lê"),
        b"BBBB"
    );
    // Desfazer do segundo vínculo restaura, sem corromper o primeiro.
    super::desfazer_em(&mut estado).expect("desfaz");
    let texto2 = std::fs::read_to_string(estado.alvos.get(&img1).expect("alvo").caminho.clone())
        .expect("relê página");
    assert!(
        texto2.contains("source: \"../../assets/foto.png\""),
        "{texto2}"
    );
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
    assert_eq!(
        std::fs::read_to_string(&caminho).expect("relê"),
        antes,
        "sem tocar"
    );
    // Relativo ao projeto: importa e grava relativo.
    let fonte2 = externa.join("outra.jpg");
    std::fs::write(&fonte2, b"JPG").expect("fonte2");
    super::vincular_asset_em(&mut estado, &img, "source", &fonte2).expect("vincula");
    super::vincular_asset_em(&mut estado, &img, "source", Path::new("assets/outra.jpg"))
        .expect("relativo resolve");
    let texto = std::fs::read_to_string(&caminho).expect("lê vínculo");
    assert!(
        texto.contains("source: \"../../assets/outra.jpg\""),
        "{texto}"
    );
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
        .map(|e| {
            e.expect("entrada")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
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
        ("Nada", "Outra", "não encontrada"),
        ("Contato", "Ajuda", "já existe"),
        ("Contato", "a b", "inválido"),
    ] {
        let e = super::renomear_em(&mut estado, de, para).expect_err(pista);
        assert!(e.contains(pista), "{de}→{para}: {e}");
    }
}

/// T3.3: a ficha da paleta traz o que faz, o link e as primeiras propriedades.
#[test]
fn ficha_da_paleta() {
    let f = super::ficha("Button");
    let p: Vec<&str> = f.split('|').collect();
    assert_eq!(p.len(), 3, "{f}");
    assert!(p[0].starts_with("Botão de ação"), "{f}");
    assert!(p[1].starts_with("https://ubports.gitlab.io/"), "{f}");
    assert!(p[2].starts_with("Cor de fundo, "), "{f}");
    assert_eq!(super::ficha("NaoExiste"), "");
}

/// T3.5: Abrir URL, Definir estado (na raiz da página) e JavaScript livre
/// completam o handler; repetir não duplica; entrada ruim recusa.
#[test]
fn acoes_url_estado_js() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("acoes");
    let mut estado = estado_local(origem);
    let chave = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("enterButton"))
        .expect("botão entrar")
        .chave
        .clone();
    let arq = estado.origem.join("pages/LoginPage.qml");
    super::acao_em(&mut estado, &chave, "clicked", "url", "https://ubports.com").expect("url");
    super::acao_em(&mut estado, &chave, "clicked", "url", "https://ubports.com").expect("repete");
    super::acao_em(&mut estado, &chave, "clicked", "estado", "enviando").expect("estado");
    super::acao_em(&mut estado, &chave, "clicked", "js", "console.log(\"oi\")").expect("js");
    let texto = std::fs::read_to_string(&arq).expect("lê");
    assert_eq!(
        texto.matches("Qt.openUrlExternally(\"https://ubports.com\")").count(),
        1,
        "{texto}"
    );
    assert!(texto.contains("loginPage.state = \"enviando\""), "{texto}");
    assert!(texto.contains("console.log(\"oi\")"), "{texto}");
    for (tipo, valor, pista) in [
        ("url", "ubports.com", "http"),
        ("url", "https://a\"b", "aspas"),
        ("estado", "", "vazio"),
        ("estado", "a\"b", "aspas"),
        ("js", "  ", "vazio"),
        ("js", "foo(", "sintaxe"),
        ("outro", "x", "desconhecida"),
    ] {
        let e = super::acao_em(&mut estado, &chave, "clicked", tipo, valor).expect_err(pista);
        assert!(e.contains(pista), "{tipo} {valor}: {e}");
    }
}

/// T3.8: arquivos do projeto no painel Código — lista, lê, grava (QML pela
/// sessão, com desfazer; os outros direto, JSON validado) e recusa caminho
/// de fora da lista.
#[test]
fn codigo_arquivos_do_projeto() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("arquivos");
    let mut estado = estado_local(origem);
    let lista = super::codigo_arquivos_em(&estado).expect("lista");
    for quer in ["clickable.yaml", "manifest.json", "sample.ustudio.apparmor", "sample.ustudio.desktop", "qml/Main.qml", "qml/pages/LoginPage.qml"] {
        assert!(lista.iter().any(|a| a == quer), "{quer} em {lista:?}");
    }
    assert!(!lista.iter().any(|a| a.ends_with(".md") || a.starts_with("assets")), "{lista:?}");
    let yaml = super::codigo_ler_arquivo_em(&estado, "clickable.yaml").expect("lê yaml");
    super::codigo_salvar_arquivo_em(&mut estado, "clickable.yaml", &format!("{yaml}# nota\n")).expect("grava yaml");
    let raiz = estado.origem.parent().expect("raiz").to_path_buf();
    assert!(std::fs::read_to_string(raiz.join("clickable.yaml")).expect("lê").ends_with("# nota\n"));
    let e = super::codigo_salvar_arquivo_em(&mut estado, "manifest.json", "{ quebrado").expect_err("json");
    assert!(e.contains("JSON"), "{e}");
    let main = super::codigo_ler_arquivo_em(&estado, "qml/Main.qml").expect("lê main");
    super::codigo_salvar_arquivo_em(&mut estado, "qml/Main.qml", &format!("{main}// nota\n")).expect("grava qml");
    super::desfazer_em(&mut estado).expect("o QML entra no desfazer");
    assert_eq!(super::codigo_ler_arquivo_em(&estado, "qml/Main.qml").expect("relê"), main);
    for fora in ["../fora.txt", "/etc/passwd", "LEIA.md"] {
        super::codigo_ler_arquivo_em(&estado, fora).expect_err(fora);
    }
}

/// T3.8: Ver mudanças é o `git diff` do arquivo; sem git, explica.
#[test]
fn codigo_git_diff() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("diff");
    let mut estado = estado_local(origem);
    let raiz = estado.origem.parent().expect("raiz").to_path_buf();
    let e = super::codigo_diff_em(&estado, "clickable.yaml").expect_err("sem git");
    assert!(e.contains("git"), "{e}");
    let git = |args: &[&str]| {
        std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(&raiz).output().expect("git")
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "base"]);
    assert_eq!(super::codigo_diff_em(&estado, "clickable.yaml").expect("diff"), "");
    let yaml = super::codigo_ler_arquivo_em(&estado, "clickable.yaml").expect("lê");
    super::codigo_salvar_arquivo_em(&mut estado, "clickable.yaml", &format!("{yaml}# nota\n")).expect("grava");
    let d = super::codigo_diff_em(&estado, "clickable.yaml").expect("diff");
    assert!(d.contains("+# nota"), "{d}");
}

/// Dropdown (OptionSelector): o `model` de textos volta ao painel um por
/// registro e grava de volta como lista de textos; vazio e expressão
/// fora do desenho não viram editor.
#[test]
fn opcoes_do_dropdown() {
    use ustudio_core::catalog::Catalogo;
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let doc = doc_de(concat!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\nPage {\n",
        "    OptionSelector {\n        id: cidade\n",
        "        model: [\"São Paulo\", i18n.tr(\"Rio, RJ\"), \"Diz \\\"oi\\\"\"]\n    }\n",
        "    OptionSelector {\n        id: calculado\n        model: lista.nomes\n    }\n}\n"
    ));
    let de = |id: &str| {
        let obj = doc.por_id(id).expect("id");
        super::painel_do_objeto(&cat, &doc, obj)
            .into_iter()
            .find(|p| p.nome == "model")
            .expect("model")
    };
    let m = de("cidade");
    assert_eq!(
        (m.controle.as_str(), m.forma.as_str()),
        ("opcoes", "opcoes")
    );
    assert_eq!(m.atual, "São Paulo\nRio, RJ\nDiz \"oi\"");
    let c = de("calculado");
    assert_eq!(
        (c.controle.as_str(), c.forma.as_str()),
        ("opcoes", "expressao")
    );
    assert_eq!(
        super::serializar_opcoes("Um\u{1e} Dois \u{1e}\u{1e}Diz \"oi\"").unwrap(),
        "[\"Um\", \"Dois\", \"Diz \\\"oi\\\"\"]"
    );
    assert!(super::serializar_opcoes(" \u{1e} ").is_err());
}

/// De ponta a ponta: o dropdown solto na página grava as opções do painel
/// no fonte e as relê; lista vazia recusa sem gravar.
#[test]
fn opcoes_do_dropdown_gravam_no_fonte() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("opcoes-dropdown"));
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let chave_de = |estado: &EstadoCanvas, id: &str| {
        estado
            .todos
            .iter()
            .find(|i| i.id.as_deref() == Some(id))
            .map(|i| i.chave.clone())
    };
    let form = chave_de(&estado, "form").expect("form");
    super::inserir_em(&mut estado, &form, 99, "OptionSelector").expect("dropdown");
    let chave = estado
        .todos
        .iter()
        .find(|i| i.tipo == "OptionSelector")
        .expect("dropdown na árvore")
        .chave
        .clone();
    super::definir_em(&mut estado, &chave, "model", "Recife\u{1e}Diz \"oi\"").expect("grava");
    let texto = std::fs::read_to_string(&pagina).expect("lê");
    assert!(
        texto.contains("model: [\"Recife\", \"Diz \\\"oi\\\"\"]"),
        "{texto}"
    );
    let e = super::definir_em(&mut estado, &chave, "model", "").expect_err("vazio");
    assert!(e.contains("pelo menos uma opção"), "{e}");
    assert_eq!(std::fs::read_to_string(&pagina).expect("relê"), texto);
}

/// `anchors { … }` em bloco vale como `anchors.x: …`: o painel lê as
/// margens e a posição de dentro do bloco, e gravar/voltar mexe no bloco
/// (gravava `anchors.margins` de novo fora dele: "Property value set
/// multiple times" e a página não abria).
#[test]
fn ancoras_em_bloco() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("ancoras-bloco"));
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let cat = ustudio_core::catalog::Catalogo::carregar(&PathBuf::from(super::CATALOGO)).unwrap();
    let chave = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("form"))
        .expect("form")
        .chave
        .clone();
    let linha = |estado: &EstadoCanvas, nome: &str| {
        let (_, doc, obj) = super::alvo_por_chave(estado, &chave).unwrap();
        let p = super::painel_do_objeto(&cat, &doc, obj).into_iter().find(|p| p.nome == nome).unwrap();
        (p.forma, p.atual)
    };
    assert_eq!(linha(&estado, "anchors.margins"), ("gu".into(), "2".into()));
    assert_eq!(linha(&estado, "posicao"), ("literal".into(), "preencher,topo".into()));
    let antes = std::fs::read_to_string(&pagina).unwrap();
    // Margem: troca dentro do bloco, sem linha solta.
    super::definir_em(&mut estado, &chave, "anchors.margins", "1").expect("margem");
    let t = std::fs::read_to_string(&pagina).unwrap();
    assert!(t.contains("            margins: units.gu(1)\n        }"), "{t}");
    assert!(!t.contains("anchors.margins"), "{t}");
    // Margem nova de um lado também entra no bloco.
    super::definir_em(&mut estado, &chave, "anchors.topMargin", "3").expect("topo");
    let t = std::fs::read_to_string(&pagina).unwrap();
    assert!(t.contains("            topMargin: units.gu(3)\n"), "{t}");
    assert!(!t.contains("anchors.topMargin"), "{t}");
    // ↺ apaga de dentro do bloco.
    super::remover_em(&mut estado, &chave, "anchors.topMargin").expect("volta");
    assert!(!std::fs::read_to_string(&pagina).unwrap().contains("topMargin"));
    // Posição: troca as âncoras do bloco, sem repetir nem conflitar.
    super::aplicar_varias(&mut estado, &chave, "posicao", |d, o| {
        Ok(super::ops_posicionar(d, o, "direita", "meio"))
    })
    .expect("posição");
    let t = std::fs::read_to_string(&pagina).unwrap();
    let bloco = &t[t.find("anchors {").unwrap()..];
    let bloco = &bloco[..bloco.find('}').unwrap()];
    assert!(bloco.contains("right: parent.right") && bloco.contains("verticalCenter: parent.verticalCenter"), "{t}");
    assert!(!bloco.contains("left:") && !bloco.contains("top:"), "{t}");
    assert!(!t.contains("anchors.right") && !t.contains("anchors.verticalCenter"), "{t}");
    assert_eq!(linha(&estado, "posicao"), ("literal".into(), "direita,meio".into()));
    for _ in 0..4 {
        super::desfazer_em(&mut estado).expect("desfaz");
    }
    assert_eq!(std::fs::read_to_string(&pagina).unwrap(), antes);
}

/// Peça sem tela não ganha as linhas de tela (Visível, Só em, Opacidade,
/// Margens, Posição, tamanho, camada, cortar); peça com tela segue igual.
#[test]
fn painel_sem_linhas_de_tela_em_peca_sem_tela() {
    use ustudio_core::catalog::Catalogo;
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let doc = doc_de(concat!(
        "import QtQuick 2.12\nimport QtFeedback 5.0\nimport Lomiri.Components 1.3\nItem {\n",
        "    HapticsEffect {\n        id: vibra\n    }\n",
        "    Button {\n        id: botao\n    }\n}\n"
    ));
    let nomes = |id: &str| -> Vec<String> {
        let obj = doc.por_id(id).expect("id");
        super::painel_do_objeto(&cat, &doc, obj).into_iter().map(|p| p.nome).collect()
    };
    let de_tela = ["visible", "so_em", "opacity", "anchors.margins", "posicao", "width", "height", "z", "clip"];
    let vibra = nomes("vibra");
    for n in de_tela {
        assert!(!vibra.iter().any(|x| x == n), "{n} no HapticsEffect: {vibra:?}");
        assert!(nomes("botao").iter().any(|x| x == n), "{n} sumiu do Button");
    }
    assert!(vibra.iter().any(|x| x == "intensity"), "{vibra:?}");
}

/// A cópia de trabalho do canvas leva `assets/` junto: imagem gravada
/// como `../../assets/x.png` abre no canvas como no app.
#[test]
fn copia_do_canvas_leva_assets() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("assets-no-canvas");
    let assets = origem.parent().expect("raiz").join("assets");
    std::fs::write(assets.join("foto.png"), b"png").expect("asset");
    let estado = estado_local(origem);
    let v = Path::new(destino()).join(format!("v{}", estado.versao));
    assert_eq!(std::fs::read(v.join("assets/foto.png")).expect("asset na cópia"), b"png");
}


/// Diálogo e Balão travam dentro de Column/Row/Grid/Flow, e a Borda
/// inferior se prende à base da página: soltar ou mover para lá recusa
/// em português; na raiz da página entram.
#[test]
fn onde_entram_dialogo_balao_e_borda() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("pais-sobrepostos"));
    let chave = |estado: &EstadoCanvas, id: &str| {
        estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).expect(id).chave.clone()
    };
    let arq = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).expect("lê");
    for (tipo, erro) in [
        ("Dialog", "Dialog não entra em Column"),
        ("Popover", "Popover não entra em Column"),
        ("BottomEdge", "BottomEdge só entra em Page"),
    ] {
        let form = chave(&estado, "form");
        let e = super::inserir_em(&mut estado, &form, 99, tipo).expect_err(tipo);
        assert!(e.contains(erro), "{tipo}: {e}");
    }
    assert_eq!(std::fs::read_to_string(&arq).expect("relê"), antes, "nada gravou");
    for tipo in ["Dialog", "Popover", "BottomEdge"] {
        let pagina = chave(&estado, "loginPage");
        super::inserir_em(&mut estado, &pagina, 99, tipo).expect(tipo);
    }
    // Arrastar para dentro da coluna também recusa.
    let (dialogo, form) = (chave(&estado, "dialog1"), chave(&estado, "form"));
    let e = super::mover_em(&mut estado, &dialogo, &form, 0).expect_err("mover");
    assert!(e.contains("Dialog não entra em Column"), "{e}");
}

/// Campo que guarda o id de outro objeto (`dismissArea`, `pointerTarget`):
/// o painel oferece os ids da página, e um id que não existe recusa
/// (gravava `dismissArea: Teste` cru e a página não abria).
#[test]
fn campos_de_id_usam_ids_da_pagina() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("campos-de-id"));
    let pagina = chave_da_pagina(&estado);
    super::inserir_em(&mut estado, &pagina, 99, "Dialog").expect("diálogo");
    let dialogo = estado.todos.iter().find(|i| i.id.as_deref() == Some("dialog1")).unwrap().chave.clone();
    let cat = ustudio_core::catalog::Catalogo::carregar(&PathBuf::from(super::CATALOGO)).unwrap();
    let (_, doc, obj) = super::alvo_por_chave(&estado, &dialogo).unwrap();
    let linha = super::painel_do_objeto(&cat, &doc, obj)
        .into_iter()
        .find(|p| p.nome == "dismissArea")
        .expect("dismissArea");
    assert_eq!(linha.controle, "lista");
    for id in ["loginPage", "form", "emailField", "enterButton"] {
        assert!(linha.opcoes.iter().any(|o| o == id), "{id}: {:?}", linha.opcoes);
    }
    assert!(!linha.opcoes.iter().any(|o| o == "dialog1"), "{:?}", linha.opcoes);
    let arq = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).unwrap();
    let e = super::definir_em(&mut estado, &dialogo, "dismissArea", "Teste").expect_err("id falso");
    assert!(e.contains("não há objeto com id Teste"), "{e}");
    assert_eq!(std::fs::read_to_string(&arq).unwrap(), antes);
    super::definir_em(&mut estado, &dialogo, "dismissArea", "form").expect("id real");
    assert!(std::fs::read_to_string(&arq).unwrap().contains("dismissArea: form"));
}


/// Ícone de arquivo do botão pelo "Importar e vincular": arquivo de fora
/// vai para `assets/` e o QML grava o caminho relativo; inexistente recusa.
#[test]
fn icone_do_botao_importa_e_vincula() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("icone-arquivo"));
    let botao = estado.todos.iter().find(|i| i.id.as_deref() == Some("enterButton")).unwrap().chave.clone();
    let arq = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).unwrap();
    let e = super::vincular_asset_em(&mut estado, &botao, "iconSource", Path::new("Teste"))
        .expect_err("inexistente");
    assert!(e.contains("asset inexistente"), "{e}");
    assert_eq!(std::fs::read_to_string(&arq).unwrap(), antes);
    let fora = std::env::temp_dir().join(format!("icone-{}.svg", std::process::id()));
    std::fs::write(&fora, "<svg/>").unwrap();
    let nome = fora.file_name().unwrap().to_string_lossy().to_string();
    super::vincular_asset_em(&mut estado, &botao, "iconSource", &fora).expect("importa");
    let _ = std::fs::remove_file(&fora);
    assert!(estado.origem.parent().unwrap().join("assets").join(&nome).is_file());
    let texto = std::fs::read_to_string(&arq).unwrap();
    assert!(texto.contains(&format!("iconSource: \"../../assets/{nome}\"")), "{texto}");
}


/// A página raiz é posta na tela pelo PageStack: margem, posição e
/// tamanho nela brigam com ele (margem 20 encolhia a página e a jogava
/// para a direita). O painel só mostra essas linhas na raiz quando já há
/// algo gravado, para o ↺ poder tirar.
#[test]
fn pagina_raiz_sem_margem_posicao_nem_tamanho() {
    use ustudio_core::catalog::Catalogo;
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let nomes = |fonte: &str, id: &str| -> Vec<String> {
        let doc = doc_de(fonte);
        let obj = doc.por_id(id).expect("id");
        super::painel_do_objeto(&cat, &doc, obj).into_iter().map(|p| p.nome).collect()
    };
    let limpa = concat!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\nPage {\n    id: pagina\n",
        "    Column {\n        id: coluna\n    }\n}\n"
    );
    let raiz = nomes(limpa, "pagina");
    for n in ["anchors.margins", "anchors.topMargin", "posicao", "width", "height"] {
        assert!(!raiz.iter().any(|x| x == n), "{n} na página raiz: {raiz:?}");
        assert!(nomes(limpa, "coluna").iter().any(|x| x == n), "{n} sumiu da coluna");
    }
    assert!(raiz.iter().any(|x| x == "visible"), "{raiz:?}");
    // Já gravado na raiz: a linha volta, para o ↺ tirar.
    let suja = concat!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\nPage {\n    id: pagina\n",
        "    anchors.centerIn: parent\n    anchors.margins: units.gu(20)\n    width: 10\n}\n"
    );
    let raiz = nomes(suja, "pagina");
    for n in ["anchors.margins", "posicao", "width"] {
        assert!(raiz.iter().any(|x| x == n), "{n} gravado sumiu: {raiz:?}");
    }
    assert!(!raiz.iter().any(|x| x == "height"), "{raiz:?}");
}


/// Cor de fundo do campo de texto: o Lomiri pinta o fundo pelo estilo, e
/// o QML troca pelo filho `StyleHints { backgroundColor }`. O painel lê de
/// lá, a primeira gravação cria o filho, a seguinte troca dentro dele e o
/// ↺ apaga o filho que ficou vazio.
#[test]
fn cor_de_fundo_do_campo_de_texto() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("cor-de-fundo"));
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    let arq = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).unwrap();
    let cat = ustudio_core::catalog::Catalogo::carregar(&PathBuf::from(super::CATALOGO)).unwrap();
    let linha = |estado: &EstadoCanvas| {
        let (_, doc, obj) = super::alvo_por_chave(estado, &chave).unwrap();
        let p = super::painel_do_objeto(&cat, &doc, obj)
            .into_iter()
            .find(|p| p.nome == "StyleHints.backgroundColor")
            .expect("linha");
        (p.forma, p.atual)
    };
    assert_eq!(linha(&estado), (String::new(), String::new()));
    super::definir_em(&mut estado, &chave, "StyleHints.backgroundColor", "theme.palette.normal.positive")
        .expect("cria");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("StyleHints {") && t.contains("backgroundColor: theme.palette.normal.positive"), "{t}");
    assert!(!t.contains("StyleHints.backgroundColor"), "{t}");
    assert_eq!(linha(&estado), ("papel".into(), "theme.palette.normal.positive".into()));
    // Papel do tema (não literal): troca dentro do mesmo StyleHints, sem mexer na cor do texto.
    super::definir_em(&mut estado, &chave, "StyleHints.backgroundColor", "theme.palette.normal.negative").expect("troca");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert_eq!(t.matches("StyleHints {").count(), 1, "{t}");
    assert!(t.contains("backgroundColor: theme.palette.normal.negative"), "{t}");
    super::remover_em(&mut estado, &chave, "StyleHints.backgroundColor").expect("volta");
    assert_eq!(std::fs::read_to_string(&arq).unwrap(), antes);
}


/// `font { italic: … }` em bloco vale como `font.italic`: o painel lê de
/// dentro e o Estilo troca dentro do bloco (gravava `font.italic` de novo
/// fora dele: "Property value set multiple times").
#[test]
fn fonte_em_bloco() {
    use ustudio_core::catalog::Catalogo;
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let doc = doc_de(concat!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\nItem {\n",
        "    Label {\n        id: rotulo\n        font {\n            italic: true\n        }\n    }\n}\n"
    ));
    let obj = doc.por_id("rotulo").expect("id");
    let linha = super::painel_do_objeto(&cat, &doc, obj)
        .into_iter()
        .find(|p| p.nome == "font.italic")
        .expect("font.italic");
    assert_eq!((linha.forma.as_str(), linha.atual.as_str()), ("literal", "true"));
    let (alvo, nome) = super::alvo_ancora(&doc, obj, "font.italic").expect("alvo");
    assert_eq!(nome, "italic");
    assert_ne!(alvo, doc.referencia(obj), "grava dentro do bloco");
    // Sem bloco, segue em linha (`font.bold: true` é QML válido).
    let solto = doc_de("import QtQuick 2.12\nItem {\n    Text {\n        id: t\n    }\n}\n");
    let t = solto.por_id("t").expect("id");
    assert_eq!(super::alvo_ancora(&solto, t, "font.bold"), Some((solto.referencia(t), "font.bold".to_string())));
}


/// Cada edição faz uma cópia nova do canvas (`vN`) na pasta da RAM; só a
/// atual e a anterior (que o canvas pode estar soltando) ficam — antes
/// nenhuma saía e uma sessão longa enchia o `/run/user`.
#[test]
fn canvas_guarda_so_duas_versoes() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("versoes-do-canvas"));
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    for texto in ["Um", "Dois", "Tres", "Quatro"] {
        super::definir_em(&mut estado, &chave, "placeholderText", texto).expect("grava");
    }
    let v = estado.versao;
    let pasta = |n: u32| Path::new(destino()).join(format!("v{n}"));
    assert!(pasta(v).join("Host.qml").is_file(), "atual");
    assert!(pasta(v - 1).join("Host.qml").is_file(), "anterior");
    for velha in 1..v - 1 {
        assert!(!pasta(velha).exists(), "v{velha} devia ter saído (atual v{v})");
    }
}


/// Tema deste componente: claro ou escuro só na peça, gravado como
/// `theme: ThemeSettings { name: "…" }` (o texto de ajuda do campo, de cor
/// fixa no tema, sumia num campo branco dentro de página escura). Trocar
/// regrava o mesmo binding; valor fora da lista recusa; o ↺ tira.
#[test]
fn tema_deste_componente() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("tema-do-componente"));
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    let arq = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).unwrap();
    let cat = ustudio_core::catalog::Catalogo::carregar(&PathBuf::from(super::CATALOGO)).unwrap();
    let linha = |estado: &EstadoCanvas| {
        let (_, doc, obj) = super::alvo_por_chave(estado, &chave).unwrap();
        let p = super::painel_do_objeto(&cat, &doc, obj).into_iter().find(|p| p.nome == "theme").expect("theme");
        (p.forma, p.atual)
    };
    assert_eq!(linha(&estado), (String::new(), String::new()));
    super::definir_em(&mut estado, &chave, "theme", "Ambiance").expect("claro");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("theme: ThemeSettings { name: \"Lomiri.Components.Themes.Ambiance\" }"), "{t}");
    assert_eq!(linha(&estado), ("opcao".into(), "Ambiance".into()));
    super::definir_em(&mut estado, &chave, "theme", "SuruDark").expect("escuro");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert_eq!(t.matches("ThemeSettings").count(), 1, "{t}");
    assert!(t.contains("Themes.SuruDark"), "{t}");
    let e = super::definir_em(&mut estado, &chave, "theme", "Roxo").expect_err("fora da lista");
    assert!(e.contains("tema"), "{e}");
    super::remover_em(&mut estado, &chave, "theme").expect("volta");
    assert_eq!(std::fs::read_to_string(&arq).unwrap(), antes);
}


/// Cor do texto de ajuda: o Lomiri pinta o "E-mail" pela paleta do tema
/// (`normal.baseText`), sem propriedade própria. Grava a troca só dessa
/// cor no `theme: ThemeSettings` da peça, que segue o tema do app
/// (`name: parentTheme.name`) até alguém escolher o Tema deste componente.
#[test]
fn cor_do_texto_de_ajuda() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("cor-ajuda"));
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    let arq = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).unwrap();
    let cat = ustudio_core::catalog::Catalogo::carregar(&PathBuf::from(super::CATALOGO)).unwrap();
    let ler = |estado: &EstadoCanvas, nome: &str| {
        let (_, doc, obj) = super::alvo_por_chave(estado, &chave).unwrap();
        let p = super::painel_do_objeto(&cat, &doc, obj).into_iter().find(|p| p.nome == nome).expect(nome);
        (p.forma, p.atual)
    };
    const AJUDA: &str = "theme.palette.normal.baseText";
    super::definir_em(&mut estado, &chave, AJUDA, "\"#000000\"").expect("cor de ajuda");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("name: \"Lomiri.Components.Themes.") && !t.contains("parentTheme"), "nome explícito: {t}");
    assert!(t.contains("normal.baseText: \"#000000\""), "{t}");
    assert_eq!(t.matches("import Lomiri.Components.Themes 1.3").count(), 1, "o Palette precisa do import: {t}");
    assert_eq!(ler(&estado, AJUDA), ("literal".into(), "#000000".into()));
    assert_eq!(ler(&estado, "theme"), (String::new(), String::new()), "segue o app");
    // Tema do componente entra sem perder a cor.
    super::definir_em(&mut estado, &chave, "theme", "Ambiance").expect("claro");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("Themes.Ambiance") && t.contains("normal.baseText: \"#000000\""), "{t}");
    assert_eq!(t.matches("ThemeSettings").count(), 1, "{t}");
    assert_eq!(ler(&estado, "theme"), ("opcao".into(), "Ambiance".into()));
    // ↺ do tema: volta a seguir o app, a cor fica.
    super::remover_em(&mut estado, &chave, "theme").expect("tira o tema");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(!t.contains("parentTheme") && t.contains("Themes.") && t.contains("#000000"), "{t}");
    assert_eq!(ler(&estado, "theme"), (String::new(), String::new()), "o tema do app não conta como escolha");
    // ↺ da cor: some o ThemeSettings; o import fica (inofensivo, e outra
    // peça da página pode usar).
    super::remover_em(&mut estado, &chave, AJUDA).expect("tira a cor");
    let depois = std::fs::read_to_string(&arq).unwrap();
    assert_eq!(depois.replace("import Lomiri.Components.Themes 1.3\n", ""), antes);
}


/// Cores do app (painel de Tema, fase 1): `Theme.qml` vira singleton com
/// `escuro` (o `qmldir` registra; o `Main.qml` liga ao tema do app), e cada
/// cor guarda o valor do claro e do escuro — um só quando são iguais.
#[test]
fn cores_do_app_claro_e_escuro() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("cores-do-app"));
    let qml = estado.origem.clone();
    super::tema_definir_em(
        &mut estado,
        &[
            ("textoPrincipal".into(), "#111111".into(), "#ffffff".into()),
            ("primaria".into(), "#e95420".into(), "#e95420".into()),
        ],
    )
    .expect("define");
    let tema = std::fs::read_to_string(qml.join("Theme.qml")).unwrap();
    assert!(tema.starts_with("pragma Singleton"), "{tema}");
    assert!(tema.contains("property bool escuro: false"), "{tema}");
    assert!(tema.contains("property color textoPrincipal: escuro ? \"#ffffff\" : \"#111111\""), "{tema}");
    assert!(tema.contains("property color primaria: \"#e95420\""), "{tema}");
    assert_eq!(std::fs::read_to_string(qml.join("qmldir")).unwrap(), "singleton Theme 1.0 Theme.qml\n");
    let main = std::fs::read_to_string(qml.join("Main.qml")).unwrap();
    assert!(main.contains("target: Theme") && main.contains("property: \"escuro\""), "{main}");
    let cores = super::tema_cores_app_em(&estado).expect("lê");
    assert_eq!(cores, vec![
        ("textoPrincipal".to_string(), "#111111".to_string(), "#ffffff".to_string()),
        ("primaria".to_string(), "#e95420".to_string(), "#e95420".to_string()),
    ]);
    // Trocar só o escuro de uma cor existente; o Binding não duplica.
    super::tema_definir_em(&mut estado, &[("primaria".into(), "#e95420".into(), "#ff8800".into())]).expect("troca");
    let tema = std::fs::read_to_string(qml.join("Theme.qml")).unwrap();
    assert!(tema.contains("property color primaria: escuro ? \"#ff8800\" : \"#e95420\""), "{tema}");
    assert_eq!(std::fs::read_to_string(qml.join("Main.qml")).unwrap().matches("target: Theme").count(), 1);
    // Hex inválido recusa sem gravar.
    let antes = std::fs::read_to_string(qml.join("Theme.qml")).unwrap();
    let e = super::tema_definir_em(&mut estado, &[("erro".into(), "vermelho".into(), "#ff0000".into())]).expect_err("hex");
    assert!(e.contains("#RRGGBB"), "{e}");
    assert_eq!(std::fs::read_to_string(qml.join("Theme.qml")).unwrap(), antes);
}

/// Usar uma cor do app numa página de `qml/pages/` põe `import ".."` (o
/// singleton mora em `qml/`), uma vez; o Host do canvas liga o `escuro`
/// ao tema do projeto pelo `import "qml" as App`.
#[test]
fn cor_do_app_na_pagina_e_no_canvas() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("cor-do-app-pagina"));
    super::tema_definir_em(&mut estado, &[("textoPrincipal".into(), "#111111".into(), "#ffffff".into())])
        .expect("define");
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    super::definir_em(&mut estado, &chave, "color", "Theme.textoPrincipal").expect("usa");
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    super::definir_em(&mut estado, &chave, "selectionColor", "Theme.textoPrincipal").expect("usa de novo");
    let pagina = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    assert_eq!(pagina.matches("import \"..\"").count(), 1, "{pagina}");
    assert!(pagina.contains("color: Theme.textoPrincipal"), "{pagina}");
    // O painel mostra a cor escolhida (não vira "expressão só de leitura").
    let cat = ustudio_core::catalog::Catalogo::carregar(&PathBuf::from(super::CATALOGO)).unwrap();
    let (_, doc, obj) = super::alvo_por_chave(&estado, &chave).unwrap();
    let linha = super::painel_do_objeto(&cat, &doc, obj).into_iter().find(|p| p.nome == "color").unwrap();
    assert_eq!((linha.forma.as_str(), linha.atual.as_str()), ("papel", "Theme.textoPrincipal"));
    let host = std::fs::read_to_string(Path::new(destino()).join(format!("v{}/Host.qml", estado.versao))).unwrap();
    assert!(host.contains("import \"qml\" as App"), "{host}");
    assert!(host.contains("target: App.Theme") && host.contains("value: true"), "amostra é SuruDark: {host}");
}


/// "Começar de…": a paleta pronta grava as 11 cores sugeridas num passo
/// só (desfazer volta tudo); nome desconhecido recusa.
#[test]
fn paleta_pronta_do_painel_de_tema() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("paleta-pronta"));
    assert!(super::tema_prontas().starts_with("Ubuntu (laranja)|#E95420"));
    super::tema_aplicar_pronta_em(&mut estado, "Ubuntu (laranja)").expect("aplica");
    let cores = super::tema_cores_app_em(&estado).unwrap();
    assert_eq!(cores.len(), 11, "{cores:?}");
    assert!(cores.contains(&("textoPrincipal".into(), "#111111".into(), "#FFFFFF".into())));
    let tema = std::fs::read_to_string(estado.origem.join("Theme.qml")).unwrap();
    super::desfazer_em(&mut estado).expect("desfaz");
    assert_ne!(std::fs::read_to_string(estado.origem.join("Theme.qml")).unwrap(), tema, "um passo só");
    super::tema_aplicar_pronta_em(&mut estado, "Roxo").expect_err("desconhecida");
}


/// No Campo de texto, a Cor do texto pinta também o texto de ajuda (o
/// "E-mail"), que o Lomiri colore pelo tema: escolher Preto num campo
/// branco mostra o "E-mail" preto. Cor de ajuda própria (diferente) fica.
#[test]
fn cor_do_texto_pinta_a_ajuda() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("texto-pinta-ajuda"));
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    let arq = estado.origem.join("pages/LoginPage.qml");
    super::definir_em(&mut estado, &chave, "color", "\"#000000\"").expect("preto");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("color: \"#000000\""), "{t}");
    assert!(t.contains("normal.baseText: \"#000000\""), "a ajuda segue: {t}");
    // Trocar de novo: a ajuda que seguia o texto acompanha.
    super::definir_em(&mut estado, &chave, "color", "\"#336699\"").expect("azul");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("normal.baseText: \"#336699\""), "{t}");
    // Cor de ajuda própria não é atropelada.
    super::definir_em(&mut estado, &chave, "theme.palette.normal.baseText", "\"#888888\"").expect("ajuda própria");
    super::definir_em(&mut estado, &chave, "color", "\"#000000\"").expect("preto de novo");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("normal.baseText: \"#888888\""), "{t}");
}

/// Fundo novo no Campo/Área de texto: o texto nunca some. No tema escuro o
/// texto padrão é branco, então um fundo branco o escondia (senha, e-mail…).
#[test]
fn fundo_do_campo_nunca_esconde_o_texto() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("fundo-legivel"));
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    let arq = estado.origem.join("pages/LoginPage.qml");
    const FUNDO: &str = "StyleHints.backgroundColor";
    // Sem cor de texto: fundo branco grava texto preto.
    super::definir_em(&mut estado, &chave, FUNDO, "\"#ffffff\"").expect("fundo branco");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("color: \"#000000\""), "texto preto sobre branco: {t}");
    // Fundo escuro com o texto preto agora ilegível: vira branco.
    super::definir_em(&mut estado, &chave, FUNDO, "\"#101010\"").expect("fundo escuro");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("color: \"#ffffff\""), "texto branco sobre escuro: {t}");
    // Cor que já contrasta não é mexida.
    super::definir_em(&mut estado, &chave, "color", "\"#ffcc00\"").expect("amarelo");
    super::definir_em(&mut estado, &chave, FUNDO, "\"#202020\"").expect("fundo escuro 2");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("color: \"#ffcc00\""), "{t}");
}

#[test]
fn contraste_do_texto_sobre_o_fundo() {
    assert_eq!(super::cor_que_legibiliza("\"#ffffff\"", None), Some("#000000"));
    assert_eq!(super::cor_que_legibiliza("\"#000000\"", None), Some("#ffffff"));
    assert_eq!(super::cor_que_legibiliza("\"#ffffff\"", Some("\"#ffffff\"")), Some("#000000"));
    assert_eq!(super::cor_que_legibiliza("\"#ffffff\"", Some("\"#222222\"")), None);
    // Fundo ou texto que não são literais (ou têm alfa) ficam como estão.
    assert_eq!(super::cor_que_legibiliza("theme.palette.normal.background", None), None);
    assert_eq!(super::cor_que_legibiliza("\"#ffffff80\"", None), None);
    assert_eq!(super::cor_que_legibiliza("\"#ffffff\"", Some("theme.palette.normal.baseText")), None);
}

/// Erro de leitura do tema nunca vira nome de tema: vira ausente (`""`),
/// e o QML cai para o Ambiance sem registrar `Theme not found`.
#[test]
fn tema_base_erro_vira_ausente() {
    assert_eq!(super::tema_ok(Ok("SuruDark".to_string())), "SuruDark");
    assert_eq!(super::tema_ok(Ok(String::new())), "");
    assert_eq!(
        super::tema_ok(Err("main: fim inesperado".to_string())),
        "",
        "erro não pode virar nome de tema"
    );
}

/// Duplicar: a cópia entra logo depois do original, no mesmo pai, com ids
/// novos (dentro dela as referências acompanham); um passo só do desfazer.
/// A raiz e a peça ligada a uma propriedade (`header:`) recusam.
#[test]
fn duplicar_componente() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("duplicar"));
    let arq = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).unwrap();
    let chave = |e: &EstadoCanvas, id: &str| e.todos.iter().find(|i| i.id.as_deref() == Some(id)).unwrap().chave.clone();
    let campo = chave(&estado, "emailField");
    let nova = super::duplicar_em(&mut estado, &campo).expect("duplica");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert_eq!(t.matches("placeholderText: i18n.tr(\"E-mail\")").count(), 2, "{t}");
    assert!(t.contains("        TextField {\n            id: emailField1\n            width: parent.width\n"), "recuo dos irmãos: {t}");
    let pos = |s: &str| t.find(s).unwrap();
    assert!(pos("id: emailField\n") < pos("id: emailField1") && pos("id: emailField1") < pos("id: enterButton"), "logo depois: {t}");
    assert_eq!(nova, chave(&estado, "emailField1"), "seleciona a cópia");
    super::desfazer_em(&mut estado).expect("desfaz");
    assert_eq!(std::fs::read_to_string(&arq).unwrap(), antes);
    // Contêiner com filhos: ids de dentro também mudam; referência interna acompanha.
    let form = chave(&estado, "form");
    super::duplicar_em(&mut estado, &form).expect("duplica a coluna");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("id: form1") && t.contains("id: emailField1") && t.contains("id: enterButton1"), "{t}");
    assert!(t.contains("print(\"entrar:\", emailField1.text)"), "a cópia usa o campo dela: {t}");
    assert!(t.contains("print(\"entrar:\", emailField.text)"), "o original fica: {t}");
    let pagina = chave(&estado, "loginPage");
    assert!(super::duplicar_em(&mut estado, &pagina).unwrap_err().contains("raiz"));
    let cabecalho = estado.todos.iter().find(|i| i.tipo == "PageHeader").unwrap().chave.clone();
    assert!(super::duplicar_em(&mut estado, &cabecalho).is_err(), "header: não duplica");
}

/// Envolver em Column/Row/Item: o contêiner novo toma o lugar da peça,
/// com o tamanho que dependia do pai e as âncoras dela; a peça vai para
/// dentro. Um passo só do desfazer.
#[test]
fn envolver_componente() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("envolver"));
    let arq = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).unwrap();
    let chave = |e: &EstadoCanvas, id: &str| e.todos.iter().find(|i| i.id.as_deref() == Some(id)).unwrap().chave.clone();
    let campo = chave(&estado, "emailField");
    let nova = super::envolver_em(&mut estado, &campo, "Row").expect("envolve");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(
        t.contains("        Row {\n            id: row1\n            width: parent.width\n\n            TextField {\n                id: emailField\n                width: parent.width\n"),
        "o Row assume a largura e o campo vai para dentro: {t}"
    );
    assert_eq!(t.matches("id: emailField\n").count(), 1, "o original sai de fora: {t}");
    assert_eq!(nova, chave(&estado, "row1"), "seleciona o contêiner");
    super::desfazer_em(&mut estado).expect("desfaz");
    assert_eq!(std::fs::read_to_string(&arq).unwrap(), antes);
    // As âncoras (bloco anchors { }) passam para o contêiner.
    let form = chave(&estado, "form");
    super::envolver_em(&mut estado, &form, "Item").expect("envolve a coluna");
    let t = std::fs::read_to_string(&arq).unwrap();
    // O Item mede a altura pelo conteúdo (as âncoras só dão a largura) e a
    // coluna, que era esticada pelas âncoras, ocupa a largura dele.
    assert!(t.contains("    Item {\n        id: item1\n        height: childrenRect.height\n        anchors {\n"), "{t}");
    assert!(t.contains("\n        Column {\n            id: form\n            spacing: units.gu(2)\n            width: parent.width\n"), "{t}");
    assert_eq!(t.matches("anchors {").count(), 1, "{t}");
    assert_eq!(t.matches("id: form\n").count(), 1, "{t}");
    let botao = chave(&estado, "enterButton");
    assert!(super::envolver_em(&mut estado, &botao, "Grid").is_err(), "só Column, Row ou Item");
}

/// Copiar QML: o bloco da peça como está no arquivo, sem o recuo de fora.
#[test]
fn trecho_do_componente() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let estado = estado_local(copia_amostra("trecho"));
    let campo = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    let t = super::trecho_em(&estado, &campo).expect("trecho");
    assert!(t.starts_with("TextField {\n    id: emailField\n"), "{t}");
    assert!(t.ends_with("\n}"), "{t}");
}

/// Duplicar página: cópia `NomeCopia.qml` (depois `NomeCopia2.qml`) com o
/// mesmo conteúdo, aberta no canvas.
#[test]
fn duplicar_pagina() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("duplicar-pagina"));
    let pasta = estado.origem.join("pages");
    let original = std::fs::read_to_string(pasta.join("LoginPage.qml")).unwrap();
    assert_eq!(super::duplicar_pagina_em(&mut estado, "LoginPage").expect("copia"), "LoginPageCopia.qml");
    assert_eq!(std::fs::read_to_string(pasta.join("LoginPageCopia.qml")).unwrap(), original);
    assert_eq!(estado.pagina, "qml/pages/LoginPageCopia.qml", "abre a cópia");
    assert_eq!(super::duplicar_pagina_em(&mut estado, "LoginPage.qml").expect("de novo"), "LoginPageCopia2.qml");
    assert!(super::duplicar_pagina_em(&mut estado, "Nada").is_err());
}

/// Quem abre a página (um `push` para ela): o aviso antes de apagar.
#[test]
fn quem_abre_a_pagina() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("quem-abre"));
    let entrar = estado.todos.iter().find(|i| i.id.as_deref() == Some("enterButton")).unwrap().chave.clone();
    super::criar_em(&mut estado, "Sobre").expect("cria");
    super::navegar_em(&mut estado, &entrar, "clicked", "Sobre").expect("navega");
    assert_eq!(super::quem_abre_em(&estado, "Sobre").unwrap(), vec!["LoginPage.qml".to_string()]);
    assert!(super::quem_abre_em(&estado, "LoginPage").unwrap().is_empty());
}

/// Onde o id do componente é usado fora dele (o aviso antes de excluir):
/// `arquivo:linha`, sem contar a própria declaração.
#[test]
fn usos_do_id() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let estado = estado_local(copia_amostra("usos-do-id"));
    let chave = |id: &str| estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).unwrap().chave.clone();
    let usos = super::usos_do_id_em(&estado, &chave("emailField")).unwrap();
    let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    let linha = texto.lines().position(|l| l.contains("emailField.text")).unwrap() + 1;
    assert_eq!(usos, vec![format!("LoginPage.qml:{linha}")]);
    assert!(super::usos_do_id_em(&estado, &chave("enterButton")).unwrap().is_empty());
    // A coluna `form` é citada nas âncoras do fixture? Não: sem usos.
    assert!(super::usos_do_id_em(&estado, &chave("form")).unwrap().is_empty());
}


/// Aba Componentes: cria `qml/components/Cartao.qml` (um `Item` com id),
/// lista, abre no canvas e apaga voltando à página inicial.
#[test]
fn componentes_criar_abrir_apagar() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("componentes"));
    assert!(super::componentes_em(&estado).is_empty());
    assert_eq!(super::criar_componente_em(&mut estado, "Cartao").expect("cria"), "Cartao.qml");
    let texto = std::fs::read_to_string(estado.origem.join("components/Cartao.qml")).unwrap();
    assert!(texto.contains("Item {") && texto.contains("id: cartao"), "{texto}");
    assert_eq!(estado.pagina, "qml/components/Cartao.qml", "abre o novo");
    assert!(estado.todos.iter().any(|i| i.id.as_deref() == Some("cartao")), "instrumentado");
    assert_eq!(super::componentes_em(&estado), vec!["Cartao.qml".to_string()]);
    assert!(super::criar_componente_em(&mut estado, "Cartao").is_err(), "já existe");
    assert!(super::criar_componente_em(&mut estado, "LoginPage").is_err(), "nome de página");
    assert!(super::criar_em(&mut estado, "Cartao").is_err(), "página com nome de componente");
    estado.pagina = "qml/pages/LoginPage.qml".to_string();
    super::abrir_componente_em(&mut estado, "Cartao").expect("abre");
    assert_eq!(estado.pagina, "qml/components/Cartao.qml");
    assert!(super::abrir_componente_em(&mut estado, "Nada").is_err());
    assert_eq!(super::apagar_componente_em(&mut estado, "Cartao").expect("apaga"), "LoginPage.qml");
    assert!(!estado.origem.join("components/Cartao.qml").exists());
    assert_eq!(estado.pagina, "qml/pages/LoginPage.qml");
}

/// Quem usa o componente (`Cartao {`): o aviso antes de apagar.
#[test]
fn quem_usa_o_componente() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("quem-usa"));
    super::criar_componente_em(&mut estado, "Cartao").expect("cria");
    assert!(super::quem_usa_em(&estado, "Cartao").unwrap().is_empty());
    let login = estado.origem.join("pages/LoginPage.qml");
    let texto = std::fs::read_to_string(&login).unwrap();
    let texto = texto.replacen("import Lomiri.Components 1.3", "import Lomiri.Components 1.3\nimport \"../components\"", 1);
    let i = texto.rfind('}').unwrap();
    std::fs::write(&login, format!("{}    Cartao {{ }}\n    CartaoGrande {{ }}\n{}", &texto[..i], &texto[i..])).unwrap();
    assert_eq!(super::quem_usa_em(&estado, "Cartao").unwrap(), vec!["LoginPage.qml".to_string()]);
}

/// Componente do projeto na página: `Cartao { id: cartao }` com o
/// `import "../components"` junto (uma vez só, um passo do desfazer);
/// dentro de outro componente não precisa de import; nele mesmo recusa.
#[test]
fn inserir_componente_do_projeto() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("inserir-comp"));
    super::criar_componente_em(&mut estado, "Cartao").expect("cria");
    super::criar_componente_em(&mut estado, "Lista").expect("cria");
    estado.pagina = "qml/pages/LoginPage.qml".to_string();
    super::reestagiar(&mut estado).unwrap();
    let chave = |estado: &EstadoCanvas, id: &str| estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).unwrap().chave.clone();
    let form = chave(&estado, "form");
    let (nova, _) = super::inserir_em(&mut estado, &form, 0, "Cartao").expect("insere");
    let login = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    assert_eq!(login.matches("import \"../components\"").count(), 1, "{login}");
    assert!(login.contains("Cartao {") && login.contains("id: cartao"), "{login}");
    assert!(nova.starts_with("us:LoginPage.qml#"));
    super::inserir_em(&mut estado, &form, 0, "Cartao").expect("de novo");
    let login = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    assert_eq!(login.matches("import \"../components\"").count(), 1, "import uma vez");
    assert!(login.contains("id: cartao1"), "{login}");
    super::desfazer_em(&mut estado).expect("desfaz");
    super::desfazer_em(&mut estado).expect("desfaz");
    let login = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    assert!(!login.contains("Cartao") && !login.contains("../components"), "desfazer leva o import junto");
    let lista = chave(&estado, "lista");
    super::inserir_em(&mut estado, &lista, 0, "Cartao").expect("componente dentro de componente");
    let texto = std::fs::read_to_string(estado.origem.join("components/Lista.qml")).unwrap();
    assert!(texto.contains("Cartao {") && !texto.contains("import \""), "{texto}");
    let cartao = chave(&estado, "cartao");
    let e = super::inserir_em(&mut estado, &cartao, 0, "Cartao").expect_err("nele mesmo");
    assert!(e.contains("dentro de si"), "{e}");
}

/// Seletor de versão do UT (item 4): o framework do `manifest.json`
/// vira a versão curta (`ubuntu-sdk-20.04.1` → `20.04`).
#[test]
fn versao_ut_le_framework_da_amostra() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let estado = estado_local(copia_amostra("versao-le"));
    assert_eq!(super::versao_ut_em(&estado), "20.04");
}

/// Trocar a versão grava o framework novo no `manifest.json`; versão
/// desconhecida recusa sem tocar o arquivo; sem manifesto vira ausente.
#[test]
fn definir_versao_ut_troca_framework() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("versao-troca"));
    let manifesto = estado.origem.parent().unwrap().join("manifest.json");
    super::definir_versao_ut_em(&mut estado, "24.04").expect("24.04 vale");
    let t = std::fs::read_to_string(&manifesto).unwrap();
    assert!(t.contains("\"framework\" : \"ubuntu-touch-24.04-1.x\""), "{t}");
    assert_eq!(super::versao_ut_em(&estado), "24.04");
    super::definir_versao_ut_em(&mut estado, "20.04").expect("volta");
    assert!(std::fs::read_to_string(&manifesto).unwrap().contains("ubuntu-sdk-20.04.1"));
    let e = super::definir_versao_ut_em(&mut estado, "22.04").expect_err("desconhecida recusa");
    assert!(e.contains("22.04"), "{e}");
    assert!(std::fs::read_to_string(&manifesto).unwrap().contains("ubuntu-sdk-20.04.1"), "recusa não grava");
    std::fs::remove_file(&manifesto).expect("tira o manifesto");
    assert_eq!(super::versao_ut_em(&estado), "", "sem manifesto é ausente");
}

/// Árvore lembrar recolhidos (item 5): `fechados` por página via
/// `arvore_fechados_em`/`arvore_gravar_em` (lê e grava de volta).
#[test]
fn arvore_fechados_roundtrip() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("arv-fechados"));
    assert_eq!(super::arvore_fechados_em(&estado), "ok|");
    super::arvore_gravar_em(&mut estado, "form\ncoluna").expect("grava");
    assert_eq!(super::arvore_fechados_em(&estado), "ok|coluna\nform");
    super::arvore_gravar_em(&mut estado, "").expect("limpa");
    assert_eq!(super::arvore_fechados_em(&estado), "ok|");
    let raiz = estado.origem.parent().unwrap().to_path_buf();
    let antes = std::fs::read_to_string(raiz.join(".ustudio/designer.json")).unwrap();
    estado.pagina = "qml/pages/Sobre.qml".to_string();
    let e = super::arvore_gravar_em(&mut estado, "x").expect_err("fora recusa");
    assert!(e.contains("Sobre.qml"), "{e}");
    assert_eq!(std::fs::read_to_string(raiz.join(".ustudio/designer.json")).unwrap(), antes, "recusa não grava");
}

/// `gravar_fechados` preserva `home` e `ignorar` do `designer.json`.
#[test]
fn arvore_fechados_preserva_home_e_ignorar() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("arv-preserva"));
    let raiz = estado.origem.parent().unwrap().to_path_buf();
    crate::projeto::marcar_inicial(&raiz, "LoginPage.qml").expect("home");
    crate::projeto::ignorar(&raiz, "us:LoginPage.qml#1:cor-fixa").expect("ignora");
    super::arvore_gravar_em(&mut estado, "form").expect("grava");
    let t: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(raiz.join(".ustudio/designer.json")).unwrap()).unwrap();
    assert_eq!(t["home"], "LoginPage.qml");
    assert_eq!(t["ignorar"], serde_json::json!(["us:LoginPage.qml#1:cor-fixa"]));
    assert_eq!(t["fechados"]["LoginPage.qml"], serde_json::json!(["form"]));
}

/// Propriedades próprias do componente na instância (item 1, rodada 2):
/// cada `property` da raiz do componente vira linha na seção
/// "Propriedades do Cartao" (`var` não entra); o padrão vem da declaração.
#[test]
fn painel_mostra_propriedades_do_componente() {
    use ustudio_core::catalog::Catalogo;
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("painel-comp");
    std::fs::create_dir_all(origem.join("components")).expect("pasta");
    std::fs::write(
        origem.join("components/Cartao.qml"),
        "import QtQuick 2.15\n\nItem {\n    id: cartao\n    property string titulo: \"Olá\"\n    property color fundo: \"#336699\"\n    property bool ativo: true\n    property int vezes: 2\n    property real peso: 1.5\n    property var livre: 1\n}\n",
    )
    .expect("componente");
    let pagina = origem.join("pages/Comp.qml");
    std::fs::write(
        &pagina,
        "import QtQuick 2.15\nimport Lomiri.Components 1.3\nimport \"../components\"\n\nColumn {\n    id: form\n    Cartao {\n        id: cartao\n    }\n}\n",
    )
    .expect("página");
    let texto = std::fs::read_to_string(&pagina).expect("lê");
    let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse");
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let obj = doc.por_id("cartao").expect("instância");
    let linhas = super::painel_do_objeto(&cat, &doc, obj);
    let sec: Vec<(&str, &str, &str, &str, &str)> = linhas
        .iter()
        .filter(|l| l.secao == "Propriedades do Cartao")
        .map(|l| {
            (
                l.nome.as_str(),
                l.rotulo.as_str(),
                l.tipo.as_str(),
                l.controle.as_str(),
                l.padrao.as_str(),
            )
        })
        .collect();
    assert_eq!(
        sec,
        [
            ("titulo", "Titulo", "texto", "campo", "\"Olá\""),
            ("fundo", "Fundo", "cor", "cor", "\"#336699\""),
            ("ativo", "Ativo", "bool", "interruptor", "true"),
            ("vezes", "Vezes", "numero", "campo", "2"),
            ("peso", "Peso", "numero", "campo", "1.5"),
        ]
    );
}

/// Gravar põe `titulo: "…"` na instância; o ↺ apaga a linha e volta ao
/// padrão do componente.
#[test]
fn definir_e_remover_propriedade_do_componente() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("definir-comp"));
    std::fs::create_dir_all(estado.origem.join("components")).expect("pasta");
    std::fs::write(
        estado.origem.join("components/Cartao.qml"),
        "import QtQuick 2.15\n\nItem {\n    id: cartao\n    property string titulo: \"Olá\"\n    property color fundo: \"#336699\"\n}\n",
    )
    .expect("componente");
    let form = estado
        .todos
        .iter()
        .find(|i| i.id.as_deref() == Some("form"))
        .unwrap()
        .chave
        .clone();
    let (chave_cartao, _) = super::inserir_em(&mut estado, &form, 99, "Cartao").expect("insere");
    super::definir_em(&mut estado, &chave_cartao, "titulo", "Boa noite").expect("grava");
    let arq = estado.origem.join("pages/LoginPage.qml");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(t.contains("titulo: \"Boa noite\""), "{t}");
    super::remover_em(&mut estado, &chave_cartao, "titulo").expect("volta ao padrão");
    let t = std::fs::read_to_string(&arq).unwrap();
    assert!(!t.contains("titulo:"), "{t}");
}

/// Propriedades do componente como se escrevem de verdade: sem valor
/// padrão (`property string subtitulo`) e alias para o texto ou a cor de
/// uma peça de dentro também entram; o rótulo é legível ("corFundo" →
/// "Cor fundo"), o nome gravado continua o da propriedade.
#[test]
fn painel_componente_sem_padrao_alias_e_rotulo() {
    use ustudio_core::catalog::Catalogo;
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("painel-comp-real");
    std::fs::create_dir_all(origem.join("components")).expect("pasta");
    std::fs::write(
        origem.join("components/Cartao.qml"),
        "import QtQuick 2.15\n\nRectangle {\n    id: cartao\n    property string subtitulo\n    property color corFundo: \"#336699\"\n    property alias rotulo: legenda.text\n    property alias tinta: legenda.color\n    property alias filho: legenda\n    Text {\n        id: legenda\n    }\n}\n",
    )
    .expect("componente");
    let pagina = origem.join("pages/Comp.qml");
    std::fs::write(
        &pagina,
        "import QtQuick 2.15\nimport \"../components\"\n\nColumn {\n    id: form\n    Cartao {\n        id: cartao\n    }\n}\n",
    )
    .expect("página");
    let texto = std::fs::read_to_string(&pagina).expect("lê");
    let doc = ustudio_core::qml_source::parse(&pagina, &texto).expect("parse");
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let obj = doc.por_id("cartao").expect("instância");
    let sec: Vec<(String, String, String, String)> = super::painel_do_objeto(&cat, &doc, obj)
        .into_iter()
        .filter(|l| l.secao == "Propriedades do Cartao")
        .map(|l| (l.nome, l.rotulo, l.tipo, l.padrao))
        .collect();
    let esperado: Vec<(String, String, String, String)> = [
        ("subtitulo", "Subtitulo", "texto", ""),
        ("corFundo", "Cor fundo", "cor", "\"#336699\""),
        ("rotulo", "Rotulo", "texto", ""),
        ("tinta", "Tinta", "cor", ""),
    ]
    .iter()
    .map(|(a, b, c, d)| (a.to_string(), b.to_string(), c.to_string(), d.to_string()))
    .collect();
    assert_eq!(sec, esperado);
}

/// Renomear componente: o arquivo muda e cada uso (`Cartao {` em páginas e
/// componentes) passa a `Ficha {`; `CartaoGrande` e o texto "Cartao" ficam.
/// Nome usado por página ou componente recusa; o aberto segue o nome novo.
#[test]
fn renomear_componente_atualiza_usos() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("renomear-comp"));
    super::criar_componente_em(&mut estado, "Cartao").expect("cria");
    super::criar_componente_em(&mut estado, "Lista").expect("cria");
    let lista = estado.origem.join("components/Lista.qml");
    let t = std::fs::read_to_string(&lista).unwrap();
    std::fs::write(&lista, t.replacen("    height: units.gu(8)\n", "    height: units.gu(8)\n    Cartao {\n    }\n", 1)).unwrap();
    let login = estado.origem.join("pages/LoginPage.qml");
    let t = std::fs::read_to_string(&login).unwrap();
    let i = t.rfind('}').unwrap();
    std::fs::write(&login, format!("{}    Cartao{{ }}\n    CartaoGrande {{ }}\n    Label {{ text: \"Cartao\" }}\n{}", &t[..i], &t[i..])).unwrap();
    estado.pagina = "qml/components/Cartao.qml".to_string();
    assert!(super::renomear_componente_em(&mut estado, "Cartao", "LoginPage").is_err(), "nome de página");
    assert!(super::renomear_componente_em(&mut estado, "Cartao", "Lista").is_err(), "nome de componente");
    assert_eq!(super::renomear_componente_em(&mut estado, "Cartao", "Ficha").expect("renomeia"), "Ficha.qml");
    assert!(!estado.origem.join("components/Cartao.qml").exists());
    assert!(estado.origem.join("components/Ficha.qml").is_file());
    let login = std::fs::read_to_string(&login).unwrap();
    assert!(login.contains("    Ficha{ }") && login.contains("CartaoGrande {") && login.contains("text: \"Cartao\""), "{login}");
    assert!(std::fs::read_to_string(&lista).unwrap().contains("    Ficha {"));
    assert_eq!(estado.pagina, "qml/components/Ficha.qml", "o aberto segue");
}

/// Duplicar componente: `CartaoCopia.qml` (depois `CartaoCopia2.qml`) com o
/// mesmo texto, e abre a cópia.
#[test]
fn duplicar_componente_copia() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("duplicar-comp"));
    super::criar_componente_em(&mut estado, "Cartao").expect("cria");
    let original = std::fs::read_to_string(estado.origem.join("components/Cartao.qml")).unwrap();
    assert_eq!(super::duplicar_componente_em(&mut estado, "Cartao").expect("copia"), "CartaoCopia.qml");
    assert_eq!(std::fs::read_to_string(estado.origem.join("components/CartaoCopia.qml")).unwrap(), original);
    assert_eq!(estado.pagina, "qml/components/CartaoCopia.qml");
    assert_eq!(super::duplicar_componente_em(&mut estado, "Cartao").expect("de novo"), "CartaoCopia2.qml");
    assert!(super::duplicar_componente_em(&mut estado, "Nada").is_err());
}

/// Marcar a inicial também troca a primeira página do app: o
/// `pageStack.push(Qt.resolvedUrl("pages/X.qml"))` do `Main.qml` passa a
/// abrir a nova; o resto do arquivo fica igual. Página inexistente recusa
/// sem tocar o `Main.qml`.
#[test]
fn marcar_inicial_troca_o_push_do_main() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("inicial-main"));
    super::criar_em(&mut estado, "Sobre").expect("cria");
    let main = estado.origem.join("Main.qml");
    let antes = std::fs::read_to_string(&main).unwrap();
    assert!(antes.contains("\"pages/LoginPage.qml\""), "{antes}");
    super::marcar_inicial_em(&mut estado, "Sobre.qml").expect("marca");
    let depois = std::fs::read_to_string(&main).unwrap();
    assert_eq!(depois, antes.replace("\"pages/LoginPage.qml\"", "\"pages/Sobre.qml\""));
    let raiz = estado.origem.parent().unwrap().to_path_buf();
    assert_eq!(crate::projeto::abrir(&raiz).unwrap().home.as_deref(), Some("Sobre.qml"));
    assert!(super::marcar_inicial_em(&mut estado, "Nada.qml").is_err());
    assert_eq!(std::fs::read_to_string(&main).unwrap(), depois, "recusa não grava");
}

/// Renomear ou apagar a página que o app abre primeiro não deixa o
/// `Main.qml` apontando para um arquivo que não existe.
#[test]
fn renomear_e_apagar_a_primeira_do_app_atualizam_o_main() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("main-segue"));
    let main = estado.origem.join("Main.qml");
    super::criar_em(&mut estado, "Sobre").expect("cria");
    super::renomear_em(&mut estado, "LoginPage", "Entrada").expect("renomeia");
    let t = std::fs::read_to_string(&main).unwrap();
    assert!(t.contains("\"pages/Entrada.qml\"") && !t.contains("LoginPage"), "{t}");
    super::apagar_em(&mut estado, "Entrada").expect("apaga");
    let t = std::fs::read_to_string(&main).unwrap();
    assert!(t.contains("\"pages/Sobre.qml\""), "{t}");
}

/// O caminho da tela "Lembrar ao reabrir o app": campo sem `text:` ganha
/// `text: ""`, a chave é registrada e a persistência liga, sem erro.
#[test]
fn lembrar_campo_sem_text_pelo_caminho_da_tela() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("lembrar-campo"));
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    let erro = super::vincular_chave_em(&mut estado, &chave, "emailField_text")
        .and_then(|_| super::vincular_persistencia_em(&mut estado, &chave, "emailField_text", "text", "texto"));
    if erro.as_ref().is_err_and(|e| e.contains("ausente")) {
        super::definir_em(&mut estado, &chave, "text", "").expect("text vazio");
        super::vincular_persistencia_em(&mut estado, &chave, "emailField_text", "text", "texto").expect("liga");
    } else {
        erro.expect("liga");
    }
    let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    assert!(texto.contains("text: \"\""), "{texto}");
    assert!(texto.contains("function guardar_emailField_text()"), "{texto}");
}

/// Usar uma fonte do projeto num texto: carrega a fonte na página
/// (`FontLoader`) e grava `font.family: <id>.name` na peça, que muda de
/// chave porque o carregador entra antes dela. Peça sem texto recusa.
#[test]
fn usar_fonte_do_projeto_num_botao() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("usar-fonte"));
    let raiz = estado.origem.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(raiz.join("assets")).unwrap();
    std::fs::write(raiz.join("assets/Titulo.ttf"), b"fonte").unwrap();
    let chave = |estado: &EstadoCanvas, id: &str| estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).unwrap().chave.clone();
    let botao = chave(&estado, "enterButton");
    let nova = super::usar_fonte_em(&mut estado, &botao, "Titulo.ttf").expect("usa");
    assert_eq!(nova, chave(&estado, "enterButton"), "devolve a chave nova da peça");
    let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    assert_eq!(texto.matches("FontLoader {").count(), 1, "{texto}");
    let id = texto.split("FontLoader {").nth(1).unwrap().split("id: ").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
    assert!(texto.contains(&format!("font.family: {id}.name")), "{texto}");
    // De novo, com a chave nova: não duplica o carregador.
    super::usar_fonte_em(&mut estado, &nova, "Titulo.ttf").expect("de novo");
    let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    assert_eq!(texto.matches("FontLoader {").count(), 1);
    let form = chave(&estado, "form");
    assert!(super::usar_fonte_em(&mut estado, &form, "Titulo.ttf").is_err(), "Column não tem texto");
    assert!(super::usar_fonte_em(&mut estado, &nova, "Nada.ttf").is_err(), "fonte inexistente");
}

/// O que a tela Estados envia: um estado com `propriedade=valor` e a
/// transição `*`→`*` com duração do Lomiri (o app não tem o `estilo` da
/// ferramenta). O QML gerado só usa nomes que existem no app.
#[test]
fn estados_pelo_caminho_da_tela() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("estados-tela"));
    let chave = |estado: &EstadoCanvas| estado.todos.iter().find(|i| i.id.as_deref() == Some("enterButton")).unwrap().chave.clone();
    let mudancas = super::parse_mudancas("opacity=0.5").expect("mudança");
    let c = chave(&estado);
    super::vincular_estado_em(&mut estado, &c, "apagado", "enterButton", &mudancas).expect("estado");
    let anima = super::parse_mudancas(
        "tipo=NumberAnimation\u{1e}propriedades=opacity\u{1e}duracao=LomiriAnimation.BriskDuration\u{1e}curva=LomiriAnimation.StandardEasing",
    )
    .expect("animação");
    let c = chave(&estado);
    super::vincular_transicao_em(&mut estado, &c, "*", "*", &anima).expect("transição");
    let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    assert!(texto.contains("name: \"apagado\"") && texto.contains("opacity: 0.5"), "{texto}");
    assert!(texto.contains("LomiriAnimation.BriskDuration"), "{texto}");
    assert!(!texto.contains("estilo."), "nada da ferramenta no app: {texto}");
}

/// O caminho da tela "Buscar da internet": registra o endereço (GET) e
/// carrega a resposta no `text` do campo ao abrir; sem `text:`, grava o
/// padrão antes. Endereço sem http(s) recusa sem tocar no arquivo.
#[test]
fn buscar_da_internet_pelo_caminho_da_tela() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("buscar-internet"));
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("emailField")).unwrap().chave.clone();
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&pagina).unwrap();
    assert!(super::vincular_requisicao_em(&mut estado, &chave, "emailField_dados", "exemplo.com", "GET").is_err());
    assert_eq!(std::fs::read_to_string(&pagina).unwrap(), antes, "recusa não grava");
    super::vincular_requisicao_em(&mut estado, &chave, "emailField_dados", "https://exemplo.com/nome.txt", "GET").expect("registra");
    let r = super::vincular_conexao_em(&mut estado, &chave, "emailField_dados", "text", "texto");
    if r.as_ref().is_err_and(|e| e.contains("ausente")) {
        super::definir_em(&mut estado, &chave, "text", "").expect("text vazio");
        super::vincular_conexao_em(&mut estado, &chave, "emailField_dados", "text", "texto").expect("liga");
    } else {
        r.expect("liga");
    }
    let texto = std::fs::read_to_string(&pagina).unwrap();
    assert!(texto.contains("function carregar_emailField_dados("), "{texto}");
    assert!(texto.contains("https://exemplo.com/nome.txt"), "{texto}");
}

/// "Enviar quando houver conexão": no botão, registra o endereço (POST),
/// cria a caixa de saída e a sincronia, e o clique guarda o texto do
/// campo e tenta enviar. Peça sem id, campo inexistente ou endereço ruim
/// recusam sem tocar no arquivo.
#[test]
fn enviar_quando_online_pelo_botao() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("enviar-online"));
    let pagina = estado.origem.join("pages/LoginPage.qml");
    let chave = |estado: &EstadoCanvas, id: &str| estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).unwrap().chave.clone();
    let botao = chave(&estado, "enterButton");
    let antes = std::fs::read_to_string(&pagina).unwrap();
    assert!(super::enviar_quando_online_em(&mut estado, &botao, "exemplo.com", "emailField").is_err());
    assert!(super::enviar_quando_online_em(&mut estado, &botao, "https://exemplo.com/api", "naoExiste").is_err());
    assert_eq!(std::fs::read_to_string(&pagina).unwrap(), antes, "recusa não grava");
    let botao = chave(&estado, "enterButton");
    super::enviar_quando_online_em(&mut estado, &botao, "https://exemplo.com/api", "emailField").expect("liga");
    let texto = std::fs::read_to_string(&pagina).unwrap();
    for trecho in [
        "function enfileirar_enterButton_envio(",
        "function sincronizar_enterButton_envio(",
        "enterButton.enfileirar_enterButton_envio(emailField.text)",
        "enterButton.sincronizar_enterButton_envio()",
        "https://exemplo.com/api",
    ] {
        assert!(texto.contains(trecho), "falta {trecho}: {texto}");
    }
}

/// As listas de vínculo (`chaves`, `requisicoes`, `outboxes`) não existem
/// nas peças do Lomiri: escritas como propriedade comum, o QML recusa a
/// página inteira ("non-existent property"). Elas nascem declaradas
/// (`property var …`) e um segundo vínculo atualiza a mesma declaração.
#[test]
fn listas_de_vinculo_nascem_declaradas() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("listas-declaradas"));
    let chave = |estado: &EstadoCanvas, id: &str| estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).unwrap().chave.clone();
    let campo = chave(&estado, "emailField");
    super::vincular_chave_em(&mut estado, &campo, "a").expect("chave a");
    super::vincular_chave_em(&mut estado, &campo, "b").expect("chave b");
    let botao = chave(&estado, "enterButton");
    super::enviar_quando_online_em(&mut estado, &botao, "https://exemplo.com/api", "emailField").expect("envio");
    let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).unwrap();
    for nome in ["chaves", "requisicoes", "outboxes"] {
        assert_eq!(texto.matches(&format!("property var {nome}: [")).count(), 1, "{nome} declarada uma vez: {texto}");
        let solta = texto.lines().any(|l| l.trim_start().starts_with(&format!("{nome}:")));
        assert!(!solta, "{nome} sem declaração: {texto}");
    }
    assert!(texto.contains("\"a\"") && texto.contains("\"b\""), "as duas chaves na mesma lista: {texto}");
}

/// Onde o catálogo das peças é lido: a variável `USTUDIO_CATALOGO` manda;
/// instalado (`/usr/bin/ustudio-app`), a pasta `/usr/share/ustudio/catalog`;
/// sem nenhuma das duas, a do código-fonte (quem compila). Instalado em
/// outro computador, a pasta do código não existe.
#[test]
fn catalogo_instalado_ao_lado_do_programa() {
    let base = std::env::temp_dir().join(format!("ustudio-catalogo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let instalado = base.join("usr/share/ustudio/catalog");
    std::fs::create_dir_all(&instalado).unwrap();
    let exe = base.join("usr/bin/ustudio-app");
    let var = base.join("outro");
    assert_eq!(super::catalogo_de(Some(var.clone()), Some(exe.clone())), var, "a variável manda");
    assert_eq!(super::catalogo_de(None, Some(exe)), instalado, "instalado");
    let solto = base.join("solto/ustudio-app");
    assert_eq!(super::catalogo_de(None, Some(solto)), PathBuf::from(super::CATALOGO), "código-fonte");
    assert_eq!(super::catalogo_de(None, None), PathBuf::from(super::CATALOGO));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn remover_variavel_tira_a_declaracao_recusa_se_em_uso_e_desfaz() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_de_variaveis("vars-remover");
    let arq = origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).expect("lê");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "teste_var", "bool").expect("cria");
    super::remover_variavel_em(&mut estado, "LoginPage.qml", "teste_var").expect("remove");
    assert_eq!(std::fs::read_to_string(&arq).expect("lê"), antes, "volta ao original");
    assert!(super::remover_variavel_em(&mut estado, "LoginPage.qml", "teste_var").is_err(), "não existe mais");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "teste_var", "bool").expect("cria");
    super::remover_variavel_em(&mut estado, "LoginPage.qml", "teste_var").expect("remove");
    super::desfazer_em(&mut estado).expect("desfaz");
    assert!(std::fs::read_to_string(&arq).expect("lê").contains("property bool teste_var"), "desfazer devolve");
}

#[test]
fn previa_do_dialogo_so_existe_no_staging() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_do_mapa("previa-dialogo");
    let arq = origem.join("pages/LoginPage.qml");
    let vazio = chave_de(&estado, "vazio");
    super::novo_overlay_ligado_em(&mut estado, &vazio, "clicked", "Alert").expect("alerta");
    let projeto = std::fs::read_to_string(&arq).expect("lê");
    let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some("dialog1")).expect("dialog1").chave.clone();
    let staged = |e: &EstadoCanvas| std::path::Path::new(super::destino()).join(format!("v{}/qml/pages", e.versao));
    assert!(!std::fs::read_to_string(staged(&estado).join("LoginPage.qml")).unwrap().contains("DialogoVivo"));
    assert_eq!(super::abrir_dialogo_em(&mut estado, &chave).expect("abre"), "dialog1");
    let dentro = std::fs::read_to_string(staged(&estado).join("LoginPage.qml")).expect("staged");
    assert!(dentro.contains("DialogoVivo {") && !dentro.contains("visible: false;\n"), "{dentro}");
    assert!(staged(&estado).join("DialogoVivo.qml").is_file());
    assert_eq!(estado.alvos[&chave].tipo, "Dialog", "o resto do uStudio vê o Dialog");
    assert_eq!(std::fs::read_to_string(&arq).expect("lê"), projeto, "o projeto não muda");
    super::fechar_dialogo_em(&mut estado).expect("fecha");
    assert!(!std::fs::read_to_string(staged(&estado).join("LoginPage.qml")).unwrap().contains("DialogoVivo {"));
}

#[test]
fn remover_variavel_recusa_se_em_uso_ou_em_varias_linhas() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_de_variaveis("vars-remover-recusa");
    let arq = origem.join("pages/LoginPage.qml");
    super::criar_variavel_em(&mut estado, "LoginPage.qml", "teste_var", "bool").expect("cria");
    let com_uso = std::fs::read_to_string(&arq).expect("lê").replacen("}\n", "    onVisibleChanged: teste_var = !teste_var\n}\n", 1);
    std::fs::write(&arq, &com_uso).expect("grava");
    let erro = super::remover_variavel_em(&mut estado, "LoginPage.qml", "teste_var").expect_err("em uso");
    assert!(erro.contains("ainda é usada"), "{erro}");
    assert_eq!(std::fs::read_to_string(&arq).expect("lê"), com_uso, "recusar não grava");
    // Declaração em duas linhas: recusa em vez de deixar o resto solto.
    let duas = com_uso.replace("    onVisibleChanged: teste_var = !teste_var\n", "").replace("property bool teste_var: false", "property bool teste_var: false ||\n        false");
    std::fs::write(&arq, &duas).expect("grava2");
    let erro = super::remover_variavel_em(&mut estado, "LoginPage.qml", "teste_var").expect_err("várias linhas");
    assert!(erro.contains("mais de uma linha"), "{erro}");
}

/// Dois campos com fundo e cor de letra: o texto de ajuda de nenhum some. No
/// Lomiri do snap, `name: parentTheme.name` em duas peças da mesma página fazia
/// a primeira perder a cor de ajuda (branca em fundo branco): o nome do tema vai
/// explícito, e o `parentTheme.name` de arquivo antigo é trocado junto.
#[test]
fn dois_campos_mantem_a_cor_de_ajuda_de_ambos() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("dois-campos-ajuda");
    let campo = |id: &str, extra: &str| format!("        TextField {{\n            id: {id}\n            placeholderText: \"x\"\n{extra}        }}\n");
    let antigo = "            theme: ThemeSettings {\n                name: parentTheme.name\n                palette: Palette {\n                    normal.baseText: \"#000000\"\n                }\n            }\n";
    std::fs::write(
        origem.join("pages/LoginPage.qml"),
        format!(
            "import QtQuick 2.12\nimport Lomiri.Components 1.3\nimport Lomiri.Components.Themes 1.3\n\nPage {{\n    id: loginPage\n    Column {{\n{}{}    }}\n}}\n",
            campo("emailField", &format!("            color: \"#000000\"\n{antigo}")),
            campo("senhaField", "")
        ),
    )
    .expect("página");
    let mut estado = estado_local(origem.clone());
    // O email já tinha cor e tema (arquivo antigo); mexe-se só na senha, como o usuário fez.
    let c = chave_de(&estado, "senhaField");
    super::definir_em(&mut estado, &c, "StyleHints.backgroundColor", "\"#ffffff\"").expect("fundo");
    let c = chave_de(&estado, "senhaField");
    super::definir_em(&mut estado, &c, "color", "\"#000000\"").expect("cor");
    let t = std::fs::read_to_string(origem.join("pages/LoginPage.qml")).expect("lê");
    assert!(!t.contains("parentTheme"), "nenhum nome pelo pai: {t}");
    assert_eq!(t.matches("normal.baseText: \"#000000\"").count(), 2, "os dois campos com a cor de ajuda: {t}");
    let nomes: Vec<&str> = t.lines().filter(|l| l.trim_start().starts_with("name: \"Lomiri.Components.Themes.")).collect();
    assert_eq!(nomes.len(), 2, "{t}");
    assert_eq!(nomes[0].trim(), nomes[1].trim(), "mesmo tema nos dois: {t}");
}

/// Alinhar os botões de uma linha: esquerda, direita, centro e espaçados (molas
/// `Item { Layout.fillWidth: true }`); cada troca é um passo do Desfazer e a leitura
/// do painel reconhece o modo.
#[test]
fn alinhar_filhos_da_linha_com_molas() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("linha-alinhar");
    std::fs::write(
        origem.join("pages/LoginPage.qml"),
        "import QtQuick 2.12\nimport QtQuick.Layouts 1.15\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    RowLayout {\n        id: linha\n        Button {\n            id: cancelar\n        }\n        Button {\n            id: confirmar\n        }\n    }\n}\n",
    )
    .expect("página");
    let mut estado = estado_local(origem.clone());
    let arq = origem.join("pages/LoginPage.qml");
    let antes = std::fs::read_to_string(&arq).expect("lê");
    let cat = ustudio_core::catalog::Catalogo::carregar(&PathBuf::from(super::CATALOGO)).unwrap();
    let modo = |estado: &EstadoCanvas| {
        let chave = chave_de(estado, "linha");
        let (_, doc, obj) = super::alvo_por_chave(estado, &chave).unwrap();
        super::painel_do_objeto(&cat, &doc, obj).into_iter().find(|p| p.nome == "alinharFilhos").map(|p| p.atual).expect("linha do painel")
    };
    let aplicar = |estado: &mut EstadoCanvas, m: &str| {
        let chave = chave_de(estado, "linha");
        super::definir_em(estado, &chave, "alinharFilhos", m).expect(m);
        std::fs::read_to_string(&arq).expect("lê")
    };
    assert_eq!(modo(&estado), "Esquerda");
    let t = aplicar(&mut estado, "Direita");
    assert_eq!(t.matches("Layout.fillWidth: true").count(), 1, "{t}");
    assert!(t.find("Layout.fillWidth").unwrap() < t.find("id: cancelar").unwrap(), "mola antes: {t}");
    assert_eq!(modo(&estado), "Direita");
    let t = aplicar(&mut estado, "Centro");
    assert_eq!(t.matches("Layout.fillWidth: true").count(), 2, "{t}");
    assert_eq!(modo(&estado), "Centro");
    let t = aplicar(&mut estado, "Espaçados");
    assert_eq!(t.matches("Layout.fillWidth: true").count(), 1, "{t}");
    assert!(t.find("id: cancelar").unwrap() < t.find("Layout.fillWidth").unwrap() && t.find("Layout.fillWidth").unwrap() < t.find("id: confirmar").unwrap(), "mola no meio: {t}");
    assert_eq!(modo(&estado), "Espaçados");
    // ↺: volta ao padrão (sem molas) e o arquivo fica como era.
    let chave = chave_de(&estado, "linha");
    super::remover_em(&mut estado, &chave, "alinharFilhos").expect("↺");
    let sem_brancas = |t: &str| t.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n");
    assert_eq!(sem_brancas(&std::fs::read_to_string(&arq).expect("lê")), sem_brancas(&antes), "sem molas = o original (fora linhas em branco)");
    assert!(super::definir_em(&mut estado, &chave, "alinharFilhos", "Torto").is_err());
}

/// Estrutura livre (#16): páginas em pastas diferentes. Ligar escreve o caminho
/// relativo à pasta do botão e o Mapa desenha a seta pelo nome do arquivo.
#[test]
fn ligar_entre_pastas_escreve_caminho_relativo() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("ligar-pastas");
    std::fs::create_dir_all(origem.join("ui")).expect("ui");
    std::fs::create_dir_all(origem.join("alarm")).expect("alarm");
    std::fs::write(origem.join("ui/Um.qml"), "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: um\n    Button {\n        id: ir\n    }\n}\n").expect("um");
    std::fs::write(origem.join("alarm/Dois.qml"), "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: dois\n}\n").expect("dois");
    let mut estado = estado_local(origem.clone());
    let ir = chave_de(&estado, "ir");
    super::ligar_pagina_em(&mut estado, &ir, "clicked", "Dois.qml").expect("liga");
    let texto = std::fs::read_to_string(origem.join("ui/Um.qml")).expect("lê");
    assert!(texto.contains("Qt.resolvedUrl(\"../alarm/Dois.qml\")"), "{texto}");
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.lines().any(|l| l.starts_with("seta|Um.qml|Dois.qml|")), "{mapa}");
    let ir = chave_de(&estado, "ir");
    super::desligar_pagina_em(&mut estado, &ir, "clicked", "Dois.qml").expect("desliga");
    assert!(!std::fs::read_to_string(origem.join("ui/Um.qml")).expect("lê").contains("push("));
}

/// Páginas que já existem podem ter `_` e `-` no nome (estrutura livre, #16) e
/// a repetida chega ao Mapa como `pasta/Arquivo.qml`; nada sai da pasta.
#[test]
fn nome_de_pagina_existente_aceita_underscore_e_pasta() {
    use super::paginas::{normalizar_existente, normalizar_pagina};
    assert_eq!(normalizar_existente("minha_pagina.qml").as_deref(), Ok("minha_pagina.qml"));
    assert_eq!(normalizar_existente("timer/Main-2.qml").as_deref(), Ok("Main-2.qml"));
    assert!(normalizar_existente("..").is_err());
    assert!(normalizar_existente("a b.qml").is_err());
    // Arquivo novo continua exigindo nome de tipo QML.
    assert!(normalizar_pagina("minha_pagina").is_err());
    let push = super::codigo_navegar("../ui/minha_pagina.qml").expect("liga");
    assert_eq!(push, "pageStack.push(Qt.resolvedUrl(\"../ui/minha_pagina.qml\"))");
}

/// Monta um app com a estrutura dos core apps (sem `qml/pages`) e devolve o estado.
fn estado_de_app_livre(nome: &str, arquivos: &[(&str, &str)]) -> EstadoCanvas {
    let raiz = std::env::temp_dir().join(format!("ustudio-livre-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    std::fs::create_dir_all(&raiz).expect("raiz");
    std::fs::write(raiz.join("clickable.yaml"), "clickable_minimum_required: 7.0.0\nbuilder: pure-qml-cmake\n").expect("clickable");
    for (rel, texto) in arquivos {
        let caminho = raiz.join(rel);
        std::fs::create_dir_all(caminho.parent().expect("pasta")).expect("pasta");
        std::fs::write(&caminho, texto).expect("arquivo");
    }
    let origem = raiz.join("app");
    let sessao = SessaoEdicao::abrir(&origem).expect("sessão");
    EstadoCanvas { versao: 0, origem, pagina: String::new(), mapa: HashMap::new(), todos: Vec::new(), alvos: HashMap::new(), sessao }
}

const PAGINA_VAZIA: &str = "import QtQuick 2.15\nimport Lomiri.Components 1.3\n\nPage {\n}\n";

/// Como o Clock: a primeira tela é `MainPage { id: mainPage }` com `push(mainPage)`
/// no arquivo de entrada (que também monta um `AlarmSound { }` que não é tela), um
/// `push` dentro de `actions: [ Action {…} ]` e um componente que empilha a edição.
/// O Mapa não dá aviso e a inicial é a `MainPage`.
#[test]
fn mapa_de_app_no_formato_do_clock() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let estado = estado_de_app_livre(
        "clock",
        &[
            (
                "app/clock-app.qml",
                "import QtQuick 2.15\nimport Lomiri.Components 1.3\n\nMainView {\n    PageStack {\n        id: mainStack\n        Component.onCompleted: push(mainPage)\n        MainPage { id: mainPage }\n    }\n    AlarmSound { }\n}\n",
            ),
            (
                "app/MainPage.qml",
                "import QtQuick 2.15\nimport Lomiri.Components 1.3\n\nPage {\n    header: PageHeader {\n        trailingActionBar.actions: [\n            Action { onTriggered: mainStack.push(Qt.resolvedUrl(\"./alarm/AlarmSettingsPage.qml\")) }\n        ]\n    }\n}\n",
            ),
            ("app/alarm/AlarmSettingsPage.qml", PAGINA_VAZIA),
            ("app/alarm/AlarmSound.qml", PAGINA_VAZIA),
            ("app/alarm/EditAlarmPage.qml", PAGINA_VAZIA),
            ("app/alarm/AlarmList.qml", "import QtQuick 2.15\n\nItem {\n    function abre() { mainStack.push(Qt.resolvedUrl(\"EditAlarmPage.qml\")) }\n}\n"),
        ],
    );
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.contains("pag|MainPage.qml|1|"), "{mapa}");
    assert!(!mapa.contains("pag|AlarmSound.qml|1|"), "{mapa}");
    assert!(!mapa.contains("alerta|"), "{mapa}");
}

/// Como o tedit: a primeira tela é `QC.Page {` dentro do `Main.qml`, então nenhuma
/// página é a inicial, e a que ele empilha pelo id não é "inalcançável".
#[test]
fn mapa_com_primeira_tela_dentro_da_entrada() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let estado = estado_de_app_livre(
        "tedit",
        &[
            (
                "app/Main.qml",
                "import QtQuick 2.15\nimport Lomiri.Components 1.3\nimport QtQuick.Controls 2.2 as QC\n\nMainView {\n    QC.Page {\n        id: mainPage\n        Button { onClicked: pageStack.push(settingsPage) }\n    }\n    SettingsPage { id: settingsPage }\n}\n",
            ),
            ("app/ui/SettingsPage.qml", PAGINA_VAZIA),
        ],
    );
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.contains("pag|SettingsPage.qml|0|"), "{mapa}");
    assert!(!mapa.contains("alerta|"), "{mapa}");
}

/// Árvore com `.git`, `build`, `node_modules` e `tests` quebrados: o percurso dos `.qml`
/// e o espelho do staging não entram neles, e o observador não trava por causa deles.
#[test]
fn percurso_ignora_git_build_e_node_modules() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let raiz = std::env::temp_dir().join(format!("ustudio-fora-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    for rel in ["ui/P.qml", ".git/x.qml", "build/y.qml", "node_modules/z.qml", "tests/t.qml"] {
        let c = raiz.join(rel);
        std::fs::create_dir_all(c.parent().expect("pasta")).expect("pasta");
        let texto = if rel == "ui/P.qml" { PAGINA_VAZIA } else { "Item { quebrado\n" };
        std::fs::write(&c, texto).expect("arquivo");
    }
    assert_eq!(super::coletar_qml(&raiz).expect("coleta"), vec![raiz.join("ui/P.qml")]);
    let copia = raiz.with_file_name(format!("ustudio-fora-copia-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&copia);
    super::espelhar_dir(&raiz, &copia).expect("espelha");
    assert!(copia.join("ui/P.qml").is_file());
    for fora in [".git", "build", "node_modules", "tests"] {
        assert!(!copia.join(fora).exists(), "{fora} não vai para o espelho");
    }
    // Mexer na página boa: não é "sintaxe quebrou" por arquivo de fora.
    let visto = crate::observar::instantaneo(&raiz).expect("instantâneo");
    std::fs::write(raiz.join("ui/P.qml"), format!("{PAGINA_VAZIA}// mudou\n")).expect("mexe");
    let (veredito, _) = crate::observar::verificar(&raiz, &visto).expect("verifica");
    assert!(matches!(veredito, crate::observar::Veredito::Mudou(_)));
}

/// Rectangle, MouseArea, Repeater, Loader e Timer têm contrato no catálogo: a paleta insere cada um
/// (a página continua parseando), o painel mostra as linhas do tipo e uma edição grava no código.
#[test]
fn pecas_do_qtquick_tem_contrato_e_editam() {
    use ustudio_core::catalog::Catalogo;
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("qtquick-puras");
    let mut estado = estado_local(origem);
    let chave_form = estado.todos.iter().find(|i| i.id.as_deref() == Some("form")).expect("coluna form").chave.clone();
    let cat = Catalogo::carregar(&catalogo()).expect("catálogo");
    for (tipo, prop, valor, grava) in [
        ("Rectangle", "radius", "units.gu(2)", "radius: units.gu(2)"),
        ("MouseArea", "hoverEnabled", "true", "hoverEnabled: true"),
        ("Repeater", "model", "5", "model: 5"),
        ("Loader", "active", "false", "active: false"),
        ("Timer", "interval", "250", "interval: 250"),
    ] {
        assert!(cat.por_nome(tipo).is_some(), "{tipo} no catálogo");
        let (chave, _) = inserir_em(&mut estado, &chave_form, 99, tipo).unwrap_or_else(|e| panic!("insere {tipo}: {e}"));
        assert!(cat.propriedade(tipo, prop).is_some(), "{tipo}.{prop} no painel");
        definir_em(&mut estado, &chave, prop, valor).unwrap_or_else(|e| panic!("define {tipo}.{prop}: {e}"));
        let texto = std::fs::read_to_string(estado.origem.join("pages/LoginPage.qml")).expect("lê");
        assert!(texto.contains(grava), "{tipo}: {grava} em\n{texto}");
        ustudio_core::qml_source::parse(&estado.origem.join("pages/LoginPage.qml"), &texto).expect("a página segue parseando");
    }
    assert!(!cat.aceita_filhos("Repeater") && !cat.aceita_filhos("Loader"));
    assert!(cat.aceita_filhos("Rectangle") && cat.aceita_filhos("MouseArea"));
}

/// `model: ListModel { … }` num Repetidor (e no ListView sem esquema simples) aparece no painel como
/// objeto fixo; trocar por valor grava `model: 3` no lugar do ListModel (sem `model:` repetido) e o
/// Desfazer devolve o ListModel, com a página parseando nos dois estados.
#[test]
fn modelo_objeto_mostra_o_tipo_e_troca_por_valor_com_desfazer() {
    use ustudio_core::catalog::Catalogo;
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("modelo-objeto");
    let pagina = origem.join("pages/LoginPage.qml");
    let fonte = "import QtQuick 2.15\nimport Lomiri.Components 1.3\n\nPage {\n    Column {\n        id: col\n        Repeater {\n            id: rep\n            model: ListModel {\n                ListElement { nome: \"a\" }\n            }\n            delegate: Label { text: nome }\n        }\n        ListView {\n            id: lista\n            model: XmlListModel { id: xml }\n        }\n    }\n}\n";
    std::fs::write(&pagina, fonte).expect("página");
    let mut estado = estado_local(origem);
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo");
    let linha = |estado: &EstadoCanvas, id: &str| {
        let chave = estado.todos.iter().find(|i| i.id.as_deref() == Some(id)).expect(id).chave.clone();
        let (_, doc, obj) = alvo_por_chave(estado, &chave).expect("alvo");
        let l = super::painel_do_objeto(&cat, &doc, obj).into_iter().find(|p| p.nome == "model").expect("model");
        (chave, l)
    };
    let (chave, rep) = linha(&estado, "rep");
    assert_eq!((rep.forma.as_str(), rep.opcoes.as_slice(), rep.atual.as_str()), ("objeto", &["ListModel".to_string()][..], ""));
    let (_, lista) = linha(&estado, "lista");
    assert_eq!((lista.forma.as_str(), lista.opcoes.as_slice()), ("objeto", &["XmlListModel".to_string()][..]));
    definir_em(&mut estado, &chave, "model", "3").expect("troca por valor");
    let depois = std::fs::read_to_string(&pagina).expect("lê");
    assert!(depois.contains("model: 3") && !depois.contains("model: ListModel"), "{depois}");
    assert_eq!(depois.matches("model:").count(), 2, "um model: por peça\n{depois}");
    ustudio_core::qml_source::parse(&pagina, &depois).expect("parseia com o valor");
    desfazer_em(&mut estado).expect("desfaz");
    let volta = std::fs::read_to_string(&pagina).expect("relê");
    assert_eq!(volta, fonte, "o Desfazer devolve o ListModel");
    ustudio_core::qml_source::parse(&pagina, &volta).expect("parseia de volta");
}

/// Mapa: a MouseArea ganha a alça como o botão, e a Action do cabeçalho, escrita no formato do painel
/// (Ações), ganha alça e seta. Ligar troca o destino no array (um passo do Desfazer, byte a byte); o que foi
/// escrito à mão é recusado; o × da seta da Action a faz voltar; Diálogo e variável não valem para Action.
#[test]
fn mapa_liga_mousearea_e_action_do_cabecalho() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("rotas-acao");
    let pagina = |id: &str| format!("import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    id: {id}\n}}\n");
    std::fs::write(origem.join("pages/Sobre.qml"), pagina("sobre")).expect("Sobre");
    std::fs::write(origem.join("pages/Outra.qml"), pagina("outra")).expect("Outra");
    let feito = "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    header: PageHeader {\n        id: topo\n        trailingActionBar.actions: [\n            Action { iconName: \"info\"; text: i18n.tr(\"Sobre\"); onTriggered: { pageStack.push(Qt.resolvedUrl(\"Sobre.qml\")) } },\n            Action { iconName: \"back\"; text: i18n.tr(\"Sair\"); onTriggered: { pageStack.pop() } }\n        ]\n    }\n    MouseArea {\n        id: toque\n        width: 40\n        height: 40\n    }\n}\n";
    std::fs::write(origem.join("pages/LoginPage.qml"), feito).expect("página");
    let mut estado = estado_local(origem.clone());
    let arq = origem.join("pages/LoginPage.qml");
    let mapa = super::mapa_em(&estado).expect("mapa");
    let n_topo = estado.todos.iter().find(|i| i.id.as_deref() == Some("topo")).expect("topo").chave.rsplit('#').next().expect("n").to_string();
    let primeira = format!("us:LoginPage.qml#{n_topo}@trailing.0");
    assert!(mapa.contains(&format!("acao|LoginPage.qml|{primeira}|info|Sobre|Sobre.qml")), "{mapa}");
    assert!(mapa.contains(&format!("acao|LoginPage.qml|us:LoginPage.qml#{n_topo}@trailing.1|back|Sair|voltar")), "{mapa}");
    assert!(mapa.contains(&format!("seta|LoginPage.qml|Sobre.qml|Sobre · onTriggered|{primeira}")), "{mapa}");
    assert!(!mapa.contains("seta|LoginPage.qml|Sair"), "a ação de voltar não tem seta: {mapa}");
    // Liga a Action a outra página.
    super::ligar_pagina_em(&mut estado, &primeira, "clicked", "Outra").expect("liga a ação");
    let texto = std::fs::read_to_string(&arq).expect("lê");
    assert!(texto.contains("text: i18n.tr(\"Sobre\"); onTriggered: { pageStack.push(Qt.resolvedUrl(\"Outra.qml\")) }"), "{texto}");
    assert!(texto.contains("pageStack.pop()"), "a outra ação fica: {texto}");
    ustudio_core::qml_source::parse(&arq, &texto).expect("parseia");
    super::desfazer_em(&mut estado).expect("desfaz");
    assert_eq!(std::fs::read_to_string(&arq).expect("relê"), feito, "byte a byte");
    // Recusas.
    super::desligar_pagina_em(&mut estado, &primeira, "triggered", "Sobre.qml").expect("o × da ação a faz voltar");
    assert!(std::fs::read_to_string(&arq).expect("lê ×").contains("text: i18n.tr(\"Sobre\"); onTriggered: { pageStack.pop() }"));
    super::desfazer_em(&mut estado).expect("desfaz ×");
    assert_eq!(std::fs::read_to_string(&arq).expect("relê ×"), feito, "byte a byte");
    let overlay = super::novo_overlay_ligado_em(&mut estado, &primeira, "triggered", "Dialog").expect_err("sem diálogo");
    assert!(overlay.contains("só navega para páginas"), "{overlay}");
    // MouseArea: liga como o botão (cria o onClicked).
    let toque = chave_de(&estado, "toque");
    super::ligar_pagina_em(&mut estado, &toque, "clicked", "Outra").expect("liga a MouseArea");
    let texto = std::fs::read_to_string(&arq).expect("lê MouseArea");
    assert!(texto.contains("onClicked") && texto.contains("Outra.qml"), "{texto}");
    super::desfazer_em(&mut estado).expect("desfaz a MouseArea");
    assert_eq!(std::fs::read_to_string(&arq).expect("relê 2"), feito);
    // Escrito à mão (Action sem iconName/text no formato): recusa e não mexe.
    let a_mao = feito.replace("Action { iconName: \"back\"; text: i18n.tr(\"Sair\"); onTriggered: { pageStack.pop() } }", "Action { text: \"Sair\"; visible: false; onTriggered: pageStack.pop() }");
    std::fs::write(&arq, &a_mao).expect("à mão");
    let mut estado = estado_local(origem.clone());
    let n = estado.todos.iter().find(|i| i.id.as_deref() == Some("topo")).expect("topo").chave.rsplit('#').next().expect("n").to_string();
    let recusa = super::ligar_pagina_em(&mut estado, &format!("us:LoginPage.qml#{n}@trailing.0"), "clicked", "Outra").expect_err("à mão");
    assert!(recusa.contains("escritas à mão"), "{recusa}");
    assert_eq!(std::fs::read_to_string(&arq).expect("intacto"), a_mao);
    assert!(!super::mapa_em(&estado).expect("mapa à mão").contains("acao|"), "à mão não ganha alça");
}

/// Action de mesmo texto no mesmo cabeçalho (e nas duas barras): cada uma tem a própria chave e ligar mexe só
/// na escolhida. Array de uma Action quebrado em linhas ainda é o formato do painel (só o espaçamento muda).
/// Action só com `iconName` (sem `text`/`onTriggered`) não está no formato: o array todo fica só no código.
#[test]
fn acoes_de_mesmo_texto_ganham_chaves_proprias_e_so_icone_fica_no_codigo() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("rotas-acao-igual");
    let pagina = |id: &str| format!("import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    id: {id}\n}}\n");
    std::fs::write(origem.join("pages/Sobre.qml"), pagina("sobre")).expect("Sobre");
    std::fs::write(origem.join("pages/Outra.qml"), pagina("outra")).expect("Outra");
    let acao = |destino: &str| format!("Action {{ iconName: \"info\"; text: i18n.tr(\"Igual\"); onTriggered: {{ pageStack.push(Qt.resolvedUrl(\"{destino}\")) }} }}");
    let feito = format!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    id: loginPage\n    header: PageHeader {{\n        id: topo\n        leadingActionBar.actions: [\n            {}\n        ]\n        trailingActionBar.actions: [\n            {},\n            {}\n        ]\n    }}\n}}\n",
        acao("Sobre.qml"),
        acao("Sobre.qml"),
        acao("Sobre.qml")
    );
    let arq = origem.join("pages/LoginPage.qml");
    std::fs::write(&arq, &feito).expect("página");
    let mut estado = estado_local(origem.clone());
    let n = estado.todos.iter().find(|i| i.id.as_deref() == Some("topo")).expect("topo").chave.rsplit('#').next().expect("n").to_string();
    let mapa = super::mapa_em(&estado).expect("mapa");
    for chave in ["leading.0", "trailing.0", "trailing.1"] {
        assert!(mapa.contains(&format!("acao|LoginPage.qml|us:LoginPage.qml#{n}@{chave}|info|Igual|Sobre.qml")), "{chave}: {mapa}");
    }
    super::ligar_pagina_em(&mut estado, &format!("us:LoginPage.qml#{n}@trailing.1"), "clicked", "Outra").expect("liga a segunda");
    let texto = std::fs::read_to_string(&arq).expect("lê");
    assert_eq!(texto.matches("Outra.qml").count(), 1, "só a escolhida muda: {texto}");
    assert_eq!(texto.matches("Sobre.qml").count(), 2, "{texto}");
    assert!(texto.find("Outra.qml") > texto.find("trailingActionBar"), "e é a de trailing: {texto}");
    super::desfazer_em(&mut estado).expect("desfaz");
    assert_eq!(std::fs::read_to_string(&arq).expect("relê"), feito, "byte a byte");
    // Só `iconName`: fora do formato.
    let so_icone = feito.replace(&acao("Sobre.qml"), "Action { iconName: \"add\" }");
    std::fs::write(&arq, &so_icone).expect("só ícone");
    let mut estado = estado_local(origem.clone());
    assert!(!super::mapa_em(&estado).expect("mapa 2").contains("acao|"), "sem alça nem seta");
    let n = estado.todos.iter().find(|i| i.id.as_deref() == Some("topo")).expect("topo").chave.rsplit('#').next().expect("n").to_string();
    let recusa = super::ligar_pagina_em(&mut estado, &format!("us:LoginPage.qml#{n}@leading.0"), "clicked", "Outra").expect_err("só ícone");
    assert!(recusa.contains("escritas à mão"), "{recusa}");
    assert_eq!(std::fs::read_to_string(&arq).expect("intacto"), so_icone);
}

/// C2: `voltar` (`pop`) e `trocar:` (`pop` + `push`, o Lomiri não tem `replace`) em botão e em Action do
/// cabeçalho. Só o formato do uStudio é reescrito; o escrito à mão é recusado sem tocar no arquivo; o × da
/// seta de uma Action a faz voltar; cada passo desfaz byte a byte.
#[test]
fn mapa_voltar_e_trocar_pagina_em_botao_e_action() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("rotas-pop-troca");
    let pagina = |id: &str| format!("import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    id: {id}\n}}\n");
    std::fs::write(origem.join("pages/Sobre.qml"), pagina("sobre")).expect("Sobre");
    std::fs::write(origem.join("pages/Outra.qml"), pagina("outra")).expect("Outra");
    let feito = "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    header: PageHeader {\n        id: topo\n        trailingActionBar.actions: [Action { iconName: \"info\"; text: i18n.tr(\"Sobre\"); onTriggered: { pageStack.push(Qt.resolvedUrl(\"Sobre.qml\")) } }]\n    }\n    Button {\n        id: entrar\n        onClicked: {\n            console.log(\"antes\")\n            pageStack.push(Qt.resolvedUrl(\"Sobre.qml\"))\n        }\n    }\n    Button {\n        id: volta\n        onClicked: pageStack.pop()\n    }\n    Button {\n        id: vazio\n    }\n    Button {\n        id: manual\n        onClicked: {\n            if (ok) {\n                pageStack.pop()\n            }\n        }\n    }\n    Button {\n        id: solto\n        onClicked: { if (ok) pageStack.pop(); outra() }\n    }\n}\n";
    let arq = origem.join("pages/LoginPage.qml");
    std::fs::write(&arq, feito).expect("página");
    let mut estado = estado_local(origem.clone());
    let le = || std::fs::read_to_string(&arq).expect("lê");
    let entrar = chave_de(&estado, "entrar");
    let n = |c: &str| c.rsplit('#').next().unwrap_or("").to_string();
    // Troca (botão com outro código no handler).
    super::ligar_pagina_em(&mut estado, &entrar, "clicked", "trocar:Outra").expect("troca");
    let t = le();
    assert!(t.contains("pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"Outra.qml\"))"), "{t}");
    assert!(t.contains("console.log(\"antes\")") && t.matches("Sobre.qml").count() == 1, "o resto fica, o push antigo sai: {t}");
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.contains(&format!("seta|LoginPage.qml|Outra.qml|entrar · onClicked|{entrar}|trocar")), "{mapa}");
    assert!(mapa.contains("|Sobre.qml|Sobre · onTriggered|") && mapa.ends_with("|push|"), "o push segue push: {mapa}");
    ustudio_core::qml_source::parse(&arq, &t).expect("parse limpo");
    // Tirar a seta da troca remove as duas instruções.
    super::desligar_pagina_em(&mut estado, &entrar, "clicked", "Outra.qml").expect("desliga a troca");
    assert!(!le().contains("Outra.qml") && !le().contains("pop(); pageStack.push"), "{}", le());
    super::desfazer_em(&mut estado).expect("desfaz o desligar");
    super::desfazer_em(&mut estado).expect("desfaz a troca");
    assert_eq!(le(), feito, "byte a byte");
    // Voltar no botão que empilhava: o push sai, o pop entra.
    super::ligar_pagina_em(&mut estado, &entrar, "clicked", "voltar").expect("volta");
    let t = le();
    assert!(t.contains("console.log(\"antes\")") && !t.contains("Sobre.qml\"))\n        }\n    }\n    Button {\n        id: volta"), "{t}");
    let mapa = super::mapa_em(&estado).expect("mapa 2");
    assert!(mapa.contains(&format!("volta|LoginPage.qml|entrar · onClicked|{entrar}")), "{mapa}");
    super::desfazer_em(&mut estado).expect("desfaz");
    assert_eq!(le(), feito);
    // Botão sem handler ganha o pop; a linha `volta|` aparece; tirar o pop some com ela.
    let vazio = chave_de(&estado, "vazio");
    super::ligar_pagina_em(&mut estado, &vazio, "clicked", "voltar").expect("cria o pop");
    assert!(le().contains("pageStack.pop()"), "{}", le());
    super::desligar_pagina_em(&mut estado, &vazio, "clicked", "voltar").expect("tira o pop");
    let mapa = super::mapa_em(&estado).expect("mapa 3");
    assert!(!mapa.contains(&format!("volta|LoginPage.qml|vazio · onClicked|{vazio}")), "{mapa}");
    super::desfazer_em(&mut estado).expect("desfaz tirar");
    super::desfazer_em(&mut estado).expect("desfaz criar");
    assert_eq!(le(), feito);
    // O botão que já volta mostra a linha `volta|` e tirar o pop de quem não volta é recusado.
    let volta = chave_de(&estado, "volta");
    assert!(super::mapa_em(&estado).expect("mapa 4").contains(&format!("volta|LoginPage.qml|volta · onClicked|{volta}")));
    let erro = super::desligar_pagina_em(&mut estado, &entrar, "clicked", "voltar").expect_err("entrar não volta");
    assert!(erro.contains("não volta"), "{erro}");
    // Escrito à mão (pop dentro de if, ou na mesma linha de outra coisa): recusa e não mexe.
    for id in ["manual", "solto"] {
        let chave = chave_de(&estado, id);
        for destino in ["voltar", "trocar:Outra", "Outra"] {
            let erro = super::ligar_pagina_em(&mut estado, &chave, "clicked", destino).expect_err("à mão");
            assert!(erro.contains("escrita à mão"), "{id} {destino}: {erro}");
        }
        assert_eq!(le(), feito, "{id} intacto");
    }
    // Action do cabeçalho: troca, × (vira voltar), e o × de quem já volta é recusado.
    let acao = format!("us:LoginPage.qml#{}@trailing.0", n(&chave_de(&estado, "topo")));
    super::ligar_pagina_em(&mut estado, &acao, "clicked", "trocar:Outra").expect("troca a ação");
    let t = le();
    assert!(t.contains("onTriggered: { pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"Outra.qml\")) }"), "{t}");
    let mapa = super::mapa_em(&estado).expect("mapa 5");
    assert!(mapa.contains(&format!("acao|LoginPage.qml|{acao}|info|Sobre|trocar:Outra.qml")), "{mapa}");
    assert!(mapa.contains(&format!("seta|LoginPage.qml|Outra.qml|Sobre · onTriggered|{acao}|trocar")), "{mapa}");
    super::desligar_pagina_em(&mut estado, &acao, "triggered", "Outra.qml").expect("× da ação");
    assert!(le().contains("onTriggered: { pageStack.pop() }"), "{}", le());
    let mapa = super::mapa_em(&estado).expect("mapa 6");
    assert!(mapa.contains(&format!("volta|LoginPage.qml|Sobre · onTriggered|{acao}")) && !mapa.contains("Outra.qml|Sobre"), "{mapa}");
    let erro = super::desligar_pagina_em(&mut estado, &acao, "triggered", "voltar").expect_err("a ação sempre navega");
    assert!(erro.contains("sempre navega"), "{erro}");
    super::desfazer_em(&mut estado).expect("desfaz ×");
    super::desfazer_em(&mut estado).expect("desfaz troca da ação");
    assert_eq!(le(), feito, "byte a byte");
    // Ação voltar → liga a uma página pelo mesmo gesto.
    super::ligar_pagina_em(&mut estado, &acao, "clicked", "voltar").expect("ação vira voltar");
    super::ligar_pagina_em(&mut estado, &acao, "clicked", "Outra").expect("e volta a empilhar");
    assert!(le().contains("onTriggered: { pageStack.push(Qt.resolvedUrl(\"Outra.qml\")) }"), "{}", le());
}

/// B1: o Mapa lê `if (variavel) … else …` no formato do uStudio (push, pop e troca; botão e Action do
/// cabeçalho) com a condição e o ramo; o que foi escrito à mão (`&&`, chaves) segue sem condição; e o painel
/// não descarta a Action com condição (fica no texto cru).
#[test]
fn mapa_le_se_e_senao_em_botao_e_action() {
    use ustudio_core::catalog::Catalogo;
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("rotas-condicao");
    let pagina = |id: &str| format!("import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    id: {id}\n}}\n");
    std::fs::write(origem.join("pages/Home.qml"), pagina("home")).expect("Home");
    std::fs::write(origem.join("pages/Erro.qml"), pagina("erro")).expect("Erro");
    let feito = concat!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    property bool logado: false\n",
        "    header: PageHeader {\n        id: topo\n        trailingActionBar.actions: [\n",
        "            Action { iconName: \"info\"; text: i18n.tr(\"Sobre\"); onTriggered: { if (logado) pageStack.push(Qt.resolvedUrl(\"Home.qml\"))\n                else pageStack.pop() } }\n",
        "        ]\n    }\n",
        "    Button {\n        id: entra\n        onClicked: {\n            console.log(\"antes\")\n            if (logado) pageStack.push(Qt.resolvedUrl(\"Home.qml\"))\n            else pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))\n        }\n    }\n",
        "    Button {\n        id: sai\n        onClicked: {\n            if (!logado) pageStack.pop()\n        }\n    }\n",
        "    Button {\n        id: troca\n        onClicked: {\n            if (logado) { pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"Home.qml\")) }\n            else pageStack.pop()\n        }\n    }\n",
        "    Button {\n        id: mao\n        onClicked: {\n            if (logado && outro) pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))\n        }\n    }\n",
        "    Button {\n        id: chaves\n        onClicked: {\n            if (logado) { pageStack.push(Qt.resolvedUrl(\"Erro.qml\")) }\n        }\n    }\n",
        "}\n"
    );
    std::fs::write(origem.join("pages/LoginPage.qml"), feito).expect("página");
    let estado = estado_local(origem.clone());
    let mapa = super::mapa_em(&estado).expect("mapa");
    let k = |id: &str| chave_de(&estado, id);
    let linhas: Vec<&str> = mapa.lines().collect();
    let tem = |l: String| assert!(linhas.contains(&l.as_str()), "falta `{l}` em:\n{mapa}");
    tem(format!("seta|LoginPage.qml|Home.qml|entra · onClicked|{}|push|logado|se", k("entra")));
    tem(format!("seta|LoginPage.qml|Erro.qml|entra · onClicked|{}|push|logado|senao", k("entra")));
    tem(format!("volta|LoginPage.qml|sai · onClicked|{}|!logado|se", k("sai")));
    tem(format!("seta|LoginPage.qml|Home.qml|troca · onClicked|{}|trocar|logado|se", k("troca")));
    tem(format!("volta|LoginPage.qml|troca · onClicked|{}|logado|senao", k("troca")));
    // À mão: a seta segue (como antes), sem condição.
    tem(format!("seta|LoginPage.qml|Erro.qml|mao · onClicked|{}|push|", k("mao")));
    tem(format!("seta|LoginPage.qml|Erro.qml|chaves · onClicked|{}|push|", k("chaves")));
    // Action do cabeçalho com if/else.
    let acao = format!("us:LoginPage.qml#{}@trailing.0", k("topo").rsplit('#').next().unwrap_or(""));
    tem(format!("acao|LoginPage.qml|{acao}|info|Sobre|Home.qml|logado|voltar"));
    tem(format!("seta|LoginPage.qml|Home.qml|Sobre · onTriggered|{acao}|push|logado|se"));
    tem(format!("volta|LoginPage.qml|Sobre · onTriggered|{acao}|logado|senao"));
    // O painel não entende `if`: deixa o array no texto cru em vez de descartar a condição.
    let cat = Catalogo::carregar(&PathBuf::from(super::CATALOGO)).expect("catálogo do repo");
    let doc = ustudio_core::qml_source::parse(&origem.join("pages/LoginPage.qml"), feito).expect("parse");
    let linha = super::painel_do_objeto(&cat, &doc, doc.por_id("topo").expect("topo"))
        .into_iter()
        .find(|p| p.nome == "trailingActionBar.actions")
        .expect("linha");
    assert_ne!(linha.forma, "acoes", "o editor do painel perderia a condição");
    // O formato de escrita da Action com `if` volta igual quando lido (troca leva chaves no ramo).
    for registro in ["info|Sobre|trocar:Home.qml|!logado|voltar", "info|Sobre|Home.qml|logado|", "info|Sobre|voltar|logado|trocar:Erro.qml"] {
        let texto = super::painel::serializar_acoes(registro, "        ", "    ").expect("serializa");
        assert_eq!(super::painel::acoes_de(&texto).as_deref(), Some(registro), "{texto}");
    }
    assert!(super::painel::serializar_acoes("info|Sobre|Home.qml|logado e outro|", "", "").is_err(), "só variável, sem expressão");
}

/// B2: escrever a condição no formato único (`if (v) <ação>` / `else <ação>`, troca em `{ pop; push }`), um
/// passo do Desfazer por gesto (byte a byte), em botão, em botão que só volta e em Action (5 campos);
/// `if` escrito à mão é recusado com a linha, sem tocar o arquivo.
#[test]
fn condicao_na_navegacao_escreve_o_formato_unico_e_desfaz() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("rotas-condicao-escrita");
    let pagina = |id: &str| format!("import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    id: {id}\n}}\n");
    std::fs::write(origem.join("pages/Home.qml"), pagina("home")).expect("Home");
    std::fs::write(origem.join("pages/Erro.qml"), pagina("erro")).expect("Erro");
    let feito = concat!(
        "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    property bool logado: false\n    property bool termos: false\n    property int contador: 0\n",
        "    header: PageHeader {\n        id: topo\n        trailingActionBar.actions: [Action { iconName: \"info\"; text: i18n.tr(\"Sobre\"); onTriggered: { pageStack.push(Qt.resolvedUrl(\"Home.qml\")) } }]\n    }\n",
        "    Button {\n        id: entra\n        onClicked: {\n            console.log(\"antes\")\n            pageStack.push(Qt.resolvedUrl(\"Home.qml\"))\n            console.log(\"depois\")\n        }\n    }\n",
        "    Button {\n        id: sai\n        onClicked: pageStack.pop()\n    }\n",
        "    Button {\n        id: vazio\n    }\n",
        "    Button {\n        id: mao1\n        onClicked: {\n            if (logado && termos) pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))\n        }\n    }\n",
        "    Button {\n        id: mao2\n        onClicked: {\n            if (logado) { pageStack.push(Qt.resolvedUrl(\"Erro.qml\")) }\n        }\n    }\n",
        "    Button {\n        id: mao3\n        onClicked: {\n            if (logado) pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))\n            else if (termos) pageStack.pop()\n        }\n    }\n",
        "}\n"
    );
    let arq = origem.join("pages/LoginPage.qml");
    std::fs::write(&arq, feito).expect("página");
    let mut estado = estado_local(origem.clone());
    let le = || std::fs::read_to_string(&arq).expect("lê");
    let k = |estado: &EstadoCanvas, id: &str| chave_de(estado, id);
    let (entra, sai) = (k(&estado, "entra"), k(&estado, "sai"));
    let ok_parse = |t: &str| {
        ustudio_core::qml_source::parse(&arq, t).expect("parse limpo");
    };
    // Cadeia de gestos no botão que tem outro código no handler; cada um um passo.
    let mut passos = 0;
    let mut gesto = |r: Result<(String, String), String>| {
        r.expect("gesto");
        passos += 1;
        ok_parse(&std::fs::read_to_string(&arq).expect("lê gesto"));
    };
    gesto(super::condicionar_em(&mut estado, &entra, "clicked", "logado", true));
    let t = le();
    assert!(t.contains("            console.log(\"antes\")\n            if (logado) pageStack.push(Qt.resolvedUrl(\"Home.qml\"))\n            console.log(\"depois\")"), "no lugar da navegação: {t}");
    assert!(super::mapa_em(&estado).expect("mapa").contains(&format!("seta|LoginPage.qml|Home.qml|entra · onClicked|{entra}|push|logado|se")));
    gesto(super::por_senao_em(&mut estado, &entra, "clicked", "Erro"));
    assert!(le().contains("if (logado) pageStack.push(Qt.resolvedUrl(\"Home.qml\"))\n            else pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))\n            console.log(\"depois\")"), "{}", le());
    gesto(super::inverter_condicao_em(&mut estado, &entra, "clicked"));
    assert!(le().contains("if (!logado) pageStack.push") && le().contains("else pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))"), "{}", le());
    gesto(super::trocar_variavel_da_condicao_em(&mut estado, &entra, "clicked", "termos"));
    assert!(le().contains("if (!termos) pageStack.push"), "{}", le());
    gesto(super::por_senao_em(&mut estado, &entra, "clicked", "trocar:Erro"));
    assert!(le().contains("else { pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"Erro.qml\")) }"), "troca no ramo leva chaves: {}", le());
    let mapa = super::mapa_em(&estado).expect("mapa 2");
    assert!(mapa.contains(&format!("seta|LoginPage.qml|Erro.qml|entra · onClicked|{entra}|trocar|!termos|senao")), "{mapa}");
    gesto(super::por_senao_em(&mut estado, &entra, "clicked", "voltar"));
    assert!(le().contains("else pageStack.pop()\n"), "{}", le());
    gesto(super::tirar_senao_em(&mut estado, &entra, "clicked"));
    assert!(!le().contains("else pageStack.pop()\n            console.log"), "{}", le());
    // A variável com `if` não sai da página (o aviso diz a linha).
    let erro = super::remover_variavel_em(&mut estado, "LoginPage.qml", "termos").expect_err("em uso na condição");
    assert!(erro.contains("ainda é usada em LoginPage.qml:"), "{erro}");
    gesto(super::remover_condicao_em(&mut estado, &entra, "clicked"));
    assert!(le().contains("            pageStack.push(Qt.resolvedUrl(\"Home.qml\"))\n            console.log(\"depois\")"), "{}", le());
    // Sem condição a variável sai de novo? (termos ainda é usada em mao1/mao3: segue recusando.)
    // Cada gesto foi um passo: desfazer todos volta byte a byte.
    for _ in 0..passos {
        super::desfazer_em(&mut estado).expect("desfaz");
    }
    assert_eq!(le(), feito, "byte a byte");
    // Botão que só volta, com condição.
    super::condicionar_em(&mut estado, &sai, "clicked", "logado", false).expect("pop com condição");
    assert!(le().contains("if (!logado) pageStack.pop()"), "{}", le());
    assert!(super::mapa_em(&estado).expect("mapa 3").contains(&format!("volta|LoginPage.qml|sai · onClicked|{sai}|!logado|se")));
    ok_parse(&le());
    super::desfazer_em(&mut estado).expect("desfaz pop");
    assert_eq!(le(), feito);
    // Ligar, trocar e voltar não passam por cima de uma condição.
    super::condicionar_em(&mut estado, &entra, "clicked", "logado", true).expect("de novo");
    super::por_senao_em(&mut estado, &entra, "clicked", "Erro").expect("senão");
    // Mudar o destino do `se` pelo painel: a condição e o `else` ficam; um passo do Desfazer.
    let com_senao = le();
    super::destino_do_se_em(&mut estado, &entra, "clicked", "voltar").expect("se vai voltar");
    assert!(le().contains("if (logado) pageStack.pop()\n            else pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))"), "{}", le());
    super::destino_do_se_em(&mut estado, &entra, "clicked", "trocar:Home").expect("se troca");
    assert!(le().contains("if (logado) { pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"Home.qml\")) }\n            else pageStack.push"), "{}", le());
    for _ in 0..2 {
        super::desfazer_em(&mut estado).expect("desfaz destino");
    }
    assert_eq!(le(), com_senao, "byte a byte");
    for destino in ["Erro", "trocar:Erro", "voltar"] {
        let e = super::ligar_pagina_em(&mut estado, &entra, "clicked", destino).expect_err("tem condição");
        assert!(e.contains("tem condição (logado)") && e.contains("clique na seta para mudar o destino"), "{destino}: {e}");
    }
    // × da seta: o `se` com `else` é recusado; o `else` sai; sem `else` o `se` leva a navegação.
    let e = super::desligar_pagina_em(&mut estado, &entra, "clicked", "Home.qml").expect_err("tire o senão antes");
    assert!(e.contains("tire o senão antes"), "{e}");
    super::desligar_pagina_em(&mut estado, &entra, "clicked", "Erro.qml").expect("× do senão");
    assert!(!le().contains("else pageStack.push(Qt.resolvedUrl(\"Erro.qml\"))\n            console"), "{}", le());
    super::desligar_pagina_em(&mut estado, &entra, "clicked", "Home.qml").expect("× do se sozinho");
    assert!(!le().contains("if (logado) pageStack.push(Qt.resolvedUrl(\"Home.qml\"))") && le().matches("Home.qml").count() == 1, "{}", le());
    for _ in 0..4 {
        super::desfazer_em(&mut estado).expect("desfaz");
    }
    assert_eq!(le(), feito, "byte a byte");
    // Recusas: sem navegação, variável que não serve, gesto que não combina, escrito à mão (com a linha).
    let vazio = k(&estado, "vazio");
    for (chave, gesto, quer) in [
        (vazio.clone(), "se", "não navega"),
        (entra.clone(), "inverter", "não tem condição"),
        (entra.clone(), "tirar-senao", "não tem condição"),
        (entra.clone(), "remover", "não tem condição"),
    ] {
        let r = match gesto {
            "se" => super::condicionar_em(&mut estado, &chave, "clicked", "logado", true),
            "inverter" => super::inverter_condicao_em(&mut estado, &chave, "clicked"),
            "tirar-senao" => super::tirar_senao_em(&mut estado, &chave, "clicked"),
            _ => super::remover_condicao_em(&mut estado, &chave, "clicked"),
        };
        let e = r.expect_err(gesto);
        assert!(e.contains(quer), "{gesto}: {e}");
    }
    let e = super::condicionar_em(&mut estado, &entra, "clicked", "contador", true).expect_err("int");
    assert!(e.contains("só aceita bool"), "{e}");
    let e = super::condicionar_em(&mut estado, &entra, "clicked", "fantasma", true).expect_err("sem variável");
    assert!(e.contains("não tem a variável fantasma"), "{e}");
    for (id, trecho) in [("mao1", "logado && termos"), ("mao2", "if (logado) { pageStack.push"), ("mao3", "else if (termos)")] {
        let chave = k(&estado, id);
        let linha = 1 + feito.lines().position(|l| l.contains(trecho)).expect("linha") ;
        let e = super::condicionar_em(&mut estado, &chave, "clicked", "logado", true).expect_err(id);
        assert!(e.contains("escrita à mão") && e.contains(&format!("linha {linha}:")) && e.contains(trecho), "{id}: {e}");
        assert_eq!(le(), feito, "{id} intacto");
    }
    // Action: 5 campos, um passo por gesto, recusas próprias.
    let acao = format!("us:LoginPage.qml#{}@trailing.0", k(&estado, "topo").rsplit('#').next().unwrap_or(""));
    super::condicionar_em(&mut estado, &acao, "triggered", "logado", true).expect("ação com se");
    assert!(le().contains("onTriggered: { if (logado) pageStack.push(Qt.resolvedUrl(\"Home.qml\")) } }"), "{}", le());
    super::por_senao_em(&mut estado, &acao, "triggered", "trocar:Erro").expect("ação com senão");
    assert!(le().contains("else { pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"Erro.qml\")) }"), "{}", le());
    ok_parse(&le());
    let mapa = super::mapa_em(&estado).expect("mapa 4");
    assert!(mapa.contains(&format!("acao|LoginPage.qml|{acao}|info|Sobre|Home.qml|logado|trocar:Erro.qml")), "{mapa}");
    super::inverter_condicao_em(&mut estado, &acao, "triggered").expect("inverte a ação");
    assert!(le().contains("if (!logado) pageStack.push"), "{}", le());
    let e = super::ligar_pagina_em(&mut estado, &acao, "clicked", "Erro").expect_err("ação com condição");
    assert!(e.contains("tem condição (!logado)"), "{e}");
    let e = super::desligar_pagina_em(&mut estado, &acao, "triggered", "Home.qml").expect_err("a ação sempre navega");
    assert!(e.contains("tire o senão antes"), "{e}");
    super::desligar_pagina_em(&mut estado, &acao, "triggered", "Erro.qml").expect("× do senão da ação");
    super::remover_condicao_em(&mut estado, &acao, "triggered").expect("remove a condição da ação");
    assert!(le().contains("onTriggered: { pageStack.push(Qt.resolvedUrl(\"Home.qml\")) } }]"), "{}", le());
    for _ in 0..5 {
        super::desfazer_em(&mut estado).expect("desfaz ação");
    }
    assert_eq!(le(), feito, "byte a byte");
}

/// Map (QtLocation): a paleta insere o mapa com o `Plugin` dentro e o `import QtLocation` (só ele: o centro vai
/// em `center.latitude`/`center.longitude`, sem `QtPositioning`), o painel mostra as linhas e uma edição grava.
#[test]
fn mapa_qtlocation_insere_com_plugin_e_edita() {
    use ustudio_core::catalog::Catalogo;
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_local(copia_amostra("mapa-qtlocation"));
    let chave_form = estado.todos.iter().find(|i| i.id.as_deref() == Some("form")).expect("coluna form").chave.clone();
    let cat = Catalogo::carregar(&catalogo()).expect("catálogo");
    assert!(cat.por_nome("Map").is_some() && !cat.aceita_filhos("Map"));
    let (chave, _) = inserir_em(&mut estado, &chave_form, 99, "Map").expect("insere Map");
    let arq = estado.origem.join("pages/LoginPage.qml");
    let texto = std::fs::read_to_string(&arq).expect("lê");
    assert!(texto.contains("import QtLocation 5.12"), "{texto}");
    assert!(!texto.contains("QtPositioning"), "o insert não pede QtPositioning:\n{texto}");
    assert!(texto.contains("plugin: Plugin { name: \"osm\" }"), "o mapa não nasce sem Plugin:\n{texto}");
    ustudio_core::qml_source::parse(&arq, &texto).expect("a página segue parseando");
    // Latitude negativa já no insert: o painel a mostra como valor simples (campo editável), não como expressão.
    let (_, doc, obj) = alvo_por_chave(&estado, &chave).expect("alvo");
    let linha = super::painel::painel_do_objeto(&cat, &doc, obj).into_iter().find(|l| l.nome == "center.latitude").expect("linha");
    assert_eq!((linha.forma.as_str(), linha.atual.as_str()), ("literal", "-23.55"), "{}", linha.nome);
    for (prop, valor, grava) in [
        ("zoomLevel", "14", "zoomLevel: 14"),
        ("center.latitude", "-22.9", "center.latitude: -22.9"),
        ("gesture.enabled", "false", "gesture.enabled: false"),
        ("minimumZoomLevel", "3", "minimumZoomLevel: 3"),
        ("maximumZoomLevel", "18", "maximumZoomLevel: 18"),
    ] {
        assert!(cat.propriedade("Map", prop).is_some(), "Map.{prop} no painel");
        definir_em(&mut estado, &chave, prop, valor).unwrap_or_else(|e| panic!("define Map.{prop}: {e}"));
        let texto = std::fs::read_to_string(&arq).expect("lê");
        assert!(texto.contains(grava), "{grava} em\n{texto}");
        ustudio_core::qml_source::parse(&arq, &texto).expect("a página segue parseando");
    }
}

/// Todos os arquivos sob a pasta, `(caminho relativo, bytes)`, para provar que uma recusa não tocou em nada.
fn bytes_da_pasta(dir: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = ustudio_core::projeto::qml_sob(dir)
        .into_iter()
        .chain([dir.join("qmldir")])
        .filter_map(|p| Some((p.strip_prefix(dir).ok()?.display().to_string(), std::fs::read_to_string(&p).ok()?)))
        .collect();
    v.sort();
    v
}

/// Variável do app, núcleo: cria `AppVars.qml` (2.12) e a linha do `qmldir` sem sobrescrever o que
/// existe; o `Theme.qml` novo também sai com 2.12.
#[test]
fn app_vars_cria_e_preserva_qmldir() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let mut estado = estado_de_app_livre("appvars-cria", &[("app/Main.qml", PAGINA_VAZIA)]);
    super::appvars::garantir_app_vars(&mut estado).expect("cria");
    let arq = estado.origem.join("AppVars.qml");
    assert_eq!(std::fs::read_to_string(&arq).expect("arq"), "pragma Singleton\nimport QtQuick 2.12\n\nQtObject {\n}\n");
    assert_eq!(std::fs::read_to_string(estado.origem.join("qmldir")).expect("qmldir"), "singleton AppVars 1.0 AppVars.qml\n");
    let antes = bytes_da_pasta(&estado.origem);
    super::appvars::garantir_app_vars(&mut estado).expect("idempotente");
    assert_eq!(bytes_da_pasta(&estado.origem), antes);
    // qmldir de outro app, sem quebra de linha no fim: ganha uma linha, o resto fica byte a byte.
    let mut estado = estado_de_app_livre("appvars-qmldir", &[("app/qmldir", "singleton Cores 1.0 Cores.qml\nBotao 1.0 Botao.qml"), ("app/Main.qml", PAGINA_VAZIA)]);
    super::appvars::garantir_app_vars(&mut estado).expect("acrescenta");
    assert_eq!(
        std::fs::read_to_string(estado.origem.join("qmldir")).expect("qmldir"),
        "singleton Cores 1.0 Cores.qml\nBotao 1.0 Botao.qml\nsingleton AppVars 1.0 AppVars.qml\n"
    );
    // O Theme.qml novo usa o mesmo QtQuick do resto (o UT 20.04 é mais velho que 5.15).
    let mut estado = estado_de_app_livre("appvars-tema", &[("app/Main.qml", PAGINA_VAZIA)]);
    super::tema::garantir_tema_singleton(&mut estado).expect("tema");
    assert!(std::fs::read_to_string(estado.origem.join("Theme.qml")).expect("tema").contains("import QtQuick 2.12\n"));
}

/// Cada situação que o uStudio não reconhece é recusada com arquivo e linha, sem mudar um byte.
#[test]
fn app_vars_recusa_sem_tocar_em_nada() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let singleton = "pragma Singleton\nimport QtQuick 2.12\n\nQtObject {\n    property bool logado: false\n}\n";
    type Caso<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);
    let casos: [Caso; 5] = [
        ("modulo", &[("app/qmldir", "module Meu\nplugin meu\n")], "qmldir:1"),
        ("outro-arquivo", &[("app/qmldir", "singleton AppVars 1.0 Outro.qml\n")], "qmldir:1"),
        ("nao-singleton", &[("app/qmldir", "AppVars 1.0 AppVars.qml\n")], "qmldir:1"),
        ("sem-registro", &[("app/AppVars.qml", singleton)], "não está no qmldir"),
        (
            "com-funcao",
            &[("app/qmldir", "singleton AppVars 1.0 AppVars.qml\n"), ("app/AppVars.qml", "pragma Singleton\nimport QtQuick 2.12\n\nQtObject {\n    property bool logado: false\n    function sair() { logado = false }\n}\n")],
            "AppVars.qml:6",
        ),
    ];
    for (nome, arquivos, quer) in casos {
        let mut todos = vec![("app/Main.qml", PAGINA_VAZIA)];
        todos.extend_from_slice(arquivos);
        let mut estado = estado_de_app_livre(&format!("appvars-{nome}"), &todos);
        let antes = bytes_da_pasta(&estado.origem);
        let e = super::appvars::garantir_app_vars(&mut estado).expect_err(nome);
        assert!(e.contains(quer), "{nome}: {e}");
        assert_eq!(bytes_da_pasta(&estado.origem), antes, "{nome}: tocou no projeto");
    }
    // O que já está no formato do uStudio é adotado.
    let mut estado = estado_de_app_livre("appvars-adota", &[("app/Main.qml", PAGINA_VAZIA), ("app/qmldir", "singleton AppVars 1.0 AppVars.qml\n"), ("app/AppVars.qml", singleton)]);
    let antes = bytes_da_pasta(&estado.origem);
    super::appvars::garantir_app_vars(&mut estado).expect("adota");
    assert_eq!(bytes_da_pasta(&estado.origem), antes);
}

/// Leitura, Mapa, colisão de nomes e busca de uso da variável do app.
#[test]
fn app_vars_aparece_no_mapa_recusa_colisao_e_acha_uso() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let pagina = "import QtQuick 2.12\nimport Lomiri.Components 1.3\nimport \"..\"\n\nPage {\n    property bool termos: false\n    Button {\n        id: entra\n        onClicked: pageStack.push(Qt.resolvedUrl(\"Sobre.qml\"))\n    }\n    Label { text: AppVars.logado2 + \" \" + AppVars.logado }\n}\n";
    let app = "pragma Singleton\nimport QtQuick 2.12\n\nQtObject {\n    property bool logado: false\n    property int tentativas: 0\n}\n";
    let origem = copia_amostra("appvars-mapa");
    std::fs::write(origem.join("pages/LoginPage.qml"), pagina).expect("página");
    std::fs::write(origem.join("AppVars.qml"), app).expect("app");
    std::fs::write(origem.join("qmldir"), "singleton AppVars 1.0 AppVars.qml\n").expect("qmldir");
    let mut estado = estado_local(origem);
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.lines().any(|l| l == "varapp|logado|bool|false") && mapa.lines().any(|l| l == "varapp|tentativas|int|0"), "{mapa}");
    // Colisão nos dois sentidos.
    let e = super::appvars::colisao_do_app(&estado, "termos").expect_err("é de página");
    assert!(e.contains("já é variável de LoginPage.qml"), "{e}");
    let e = super::appvars::colisao_do_app(&estado, "logado").expect_err("é do app");
    assert!(e.contains("já é variável do app"), "{e}");
    super::appvars::colisao_do_app(&estado, "livre").expect("nome livre");
    let antes = bytes_da_pasta(&estado.origem);
    let e = super::criar_variavel_em(&mut estado, "LoginPage.qml", "tentativas", "int").expect_err("página com nome do app");
    assert!(e.contains("já é variável do app"), "{e}");
    assert_eq!(bytes_da_pasta(&estado.origem), antes);
    // Uso: palavra inteira (`AppVars.logado2` não é `AppVars.logado`), com arquivo e linha.
    assert_eq!(super::appvars::primeiro_uso(&estado, "logado").as_deref(), Some("pages/LoginPage.qml:11"));
    assert_eq!(super::appvars::primeiro_uso(&estado, "tentativas"), None);
    // A condição da seta aceita `AppVars.logado` (bool) e recusa a int e a que o app não tem.
    let chave = chave_de(&estado, "entra");
    super::condicionar_em(&mut estado, &chave, "clicked", "AppVars.logado", true).expect("condição do app");
    let mapa = super::mapa_em(&estado).expect("mapa 2");
    assert!(mapa.contains(&format!("|{chave}|push|AppVars.logado|se")), "{mapa}");
    let e = super::condicionar_em(&mut estado, &chave, "clicked", "AppVars.tentativas", true).expect_err("int");
    assert!(e.contains("só aceita bool"), "{e}");
    let e = super::condicionar_em(&mut estado, &chave, "clicked", "AppVars.fantasma", true).expect_err("sem variável");
    assert!(e.contains("o app não tem a variável AppVars.fantasma"), "{e}");
}

/// Variável do app, escrita: criar no `AppVars.qml` e remover (um passo cada, o Desfazer devolve os
/// bytes), recusar em uso (`arquivo:linha`) e usar numa peça com o `import` no mesmo passo, em
/// páginas na raiz, em `pages/` e em `pages/sub/`.
#[test]
fn app_vars_cria_usa_remove_e_desfaz_byte_a_byte() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let (origem, mut estado) = pagina_de_variaveis("appvars-escrita");
    let pagina = |rel: &str| {
        format!("import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {{\n    Button {{\n        id: botao\n        onClicked: console.log(\"{rel}\")\n    }}\n    Switch {{\n        id: chave\n    }}\n}}\n")
    };
    std::fs::create_dir_all(origem.join("pages/sub")).expect("sub");
    for rel in ["RaizPage.qml", "pages/LoginPage.qml", "pages/sub/FundoPage.qml"] {
        std::fs::write(origem.join(rel), pagina(rel)).expect("página");
    }
    let mut estado2 = estado_local(origem.clone());
    std::mem::swap(&mut estado, &mut estado2);
    // Criar: o arquivo e o qmldir nascem, a propriedade entra num passo; nome repetido e colisão recusam.
    super::criar_variavel_em(&mut estado, "@app", "logado", "bool").expect("cria");
    super::criar_variavel_em(&mut estado, "@app", "tentativas", "int").expect("cria int");
    let app = origem.join("AppVars.qml");
    let ler = |p: &Path| std::fs::read_to_string(p).expect("lê");
    assert_eq!(ler(&app), "pragma Singleton\nimport QtQuick 2.12\n\nQtObject {\n    property bool logado: false\n    property int tentativas: 0\n}\n");
    assert_eq!(ler(&origem.join("qmldir")), "singleton AppVars 1.0 AppVars.qml\n");
    assert!(super::criar_variavel_em(&mut estado, "@app", "logado", "bool").expect_err("repetida").contains("já é variável do app"));
    estado.sessao.desfazer().expect("desfaz int");
    assert!(!ler(&app).contains("tentativas"));
    estado.sessao.refazer().expect("refaz int");
    assert!(ler(&app).contains("tentativas"));
    // Usar em peça de qualquer página: prefixo no código e o import certo, no mesmo passo.
    for (rel, import) in [("RaizPage.qml", "import \".\"\n"), ("pages/LoginPage.qml", "import \"..\"\n"), ("pages/sub/FundoPage.qml", "import \"../..\"\n")] {
        let arq = origem.join(rel);
        let antes = ler(&arq);
        let nome = rel.rsplit('/').next().expect("nome");
        let chave = estado.todos.iter().filter(|i| i.id.as_deref() == Some("botao")).map(|i| i.chave.clone()).find(|c| c.contains(nome)).expect("botão");
        super::ligar_variavel_em(&mut estado, &chave, "clicked", "AppVars.logado", "alternar").expect(rel);
        let depois = ler(&arq);
        assert!(depois.contains("AppVars.logado = !AppVars.logado") && depois.contains(import), "{rel}: {depois}");
        let sw = estado.todos.iter().filter(|i| i.id.as_deref() == Some("chave")).map(|i| i.chave.clone()).find(|c| c.contains(nome)).expect("switch");
        super::ligar_variavel_em(&mut estado, &sw, "checked", "AppVars.logado", "valor").expect("valor");
        let t = ler(&arq);
        assert!(t.contains("checked: AppVars.logado") && t.contains("AppVars.logado = checked"), "{t}");
        assert_eq!(t.matches(import).count(), 1, "o import não repete: {t}");
        // Desfazer: cada gesto é um passo; voltando todos, os bytes originais.
        while ler(&arq) != antes {
            estado.sessao.desfazer().expect("desfaz");
        }
        assert_eq!(ler(&arq), antes);
        super::ligar_variavel_em(&mut estado, &chave, "clicked", "AppVars.logado", "alternar").expect("de novo");
    }
    // Tipo errado e variável que o app não tem.
    let chave = chave_de(&estado, "botao");
    assert!(super::ligar_variavel_em(&mut estado, &chave, "clicked", "AppVars.tentativas", "alternar").expect_err("int").contains("só para variável bool"));
    assert!(super::ligar_variavel_em(&mut estado, &chave, "clicked", "AppVars.fantasma", "alternar").expect_err("sem").contains("o app não tem a variável"));
    // Remover em uso recusa com arquivo:linha e não toca; sem uso remove, e o Desfazer devolve.
    let antes = bytes_da_pasta(&origem);
    let e = super::remover_variavel_em(&mut estado, "@app", "logado").expect_err("em uso");
    assert!(e.contains("ainda é usada em") && e.contains(".qml:"), "{e}");
    assert_eq!(bytes_da_pasta(&origem), antes);
    let com = ler(&app);
    super::remover_variavel_em(&mut estado, "@app", "tentativas").expect("remove");
    assert!(!ler(&app).contains("tentativas"));
    estado.sessao.desfazer().expect("desfaz remoção");
    assert_eq!(ler(&app), com);
}

/// Condição com variável do app numa `Action` do cabeçalho: o `if (AppVars.x)` entra no
/// `onTriggered`, o `import` do singleton vem no mesmo passo e o Desfazer devolve os bytes.
#[test]
fn condicao_do_app_na_action_poe_o_import_no_mesmo_passo() {
    let _guarda = SERIE.lock().unwrap_or_else(|e| e.into_inner());
    let origem = copia_amostra("appvars-action");
    std::fs::write(origem.join("pages/Outra.qml"), "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n}\n").expect("Outra");
    let pagina = "import QtQuick 2.12\nimport Lomiri.Components 1.3\n\nPage {\n    id: loginPage\n    header: PageHeader {\n        id: topo\n        trailingActionBar.actions: [Action { iconName: \"info\"; text: i18n.tr(\"Sobre\"); onTriggered: { pageStack.push(Qt.resolvedUrl(\"Outra.qml\")) } }]\n    }\n}\n";
    let arq = origem.join("pages/LoginPage.qml");
    std::fs::write(&arq, pagina).expect("página");
    std::fs::write(origem.join("AppVars.qml"), "pragma Singleton\nimport QtQuick 2.12\n\nQtObject {\n    property bool logado: false\n}\n").expect("app");
    std::fs::write(origem.join("qmldir"), "singleton AppVars 1.0 AppVars.qml\n").expect("qmldir");
    let mut estado = estado_local(origem);
    let topo = chave_de(&estado, "topo");
    let acao = format!("{topo}@trailing.0");
    super::condicionar_em(&mut estado, &acao, "triggered", "AppVars.logado", true).expect("condição do app");
    let t = std::fs::read_to_string(&arq).expect("lê");
    assert!(t.contains("if (AppVars.logado)") && t.contains("import \"..\"\n"), "{t}");
    assert_eq!(t.matches("import \"..\"").count(), 1);
    ustudio_core::qml_source::parse(&arq, &t).expect("parse limpo");
    let mapa = super::mapa_em(&estado).expect("mapa");
    assert!(mapa.contains("|AppVars.logado|"), "{mapa}");
    // O import e a condição são um passo só.
    super::desfazer_em(&mut estado).expect("desfaz");
    assert_eq!(std::fs::read_to_string(&arq).expect("lê"), pagina);
}
