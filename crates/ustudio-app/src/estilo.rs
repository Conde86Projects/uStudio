//! Trava do Tema Global (M9.1): anti-hardcode nos QML da ferramenta.
//!
//! O `Estilo.qml` é a fonte única dos tokens visuais do uStudio (a única
//! morada legítima de `#hex`); os painéis já migrados (`MIGRADOS`) só usam
//! `estilo.*`. Este teste quebra o `cargo test` (porta do build) quando um
//! migrado volta a ter cor crua ou `px` em fonte. Sem vínculo com o app de
//! consulta (D1/D4): só lê `.qml` da ferramenta.

use std::path::{Path, PathBuf};

/// Achaque sintático com o ponto exato (`arquivo:linha`, como a loja).
#[derive(Debug, Clone, PartialEq)]
pub struct Achaque {
    /// Arquivo relativo à pasta `qml/`.
    pub arquivo: String,
    /// Linha 1-based.
    pub linha: u32,
    /// `estilo-cor`, `estilo-fonte` ou `estilo-token`.
    pub regra: &'static str,
    /// Mensagem pronta (português).
    pub mensagem: String,
}

/// Painéis já migrados para `estilo.*` (o M9.2 amplia a lista).
pub const MIGRADOS: &[&str] = &[
    "Estilo.qml",
    "BotaoPlano.qml",
    "Secao.qml",
    "Busca.qml",
    "Arvore.qml",
    "Ambiente.qml",
    "Padroes.qml",
    "Propriedades.qml",
    "Paleta.qml",
    "Configuracoes.qml",
    "Codigo.qml",
    "Console.qml",
    "Inicio.qml",
    "Dispositivos.qml",
    "Storyboard.qml",
    "main.qml",
    "Dialogo.qml",
    "Escolha.qml",
    "CampoTexto.qml",
    "Marcador.qml",
    "NovoProjeto.qml",
    "Paginas.qml",
    "Funcoes.qml",
    "Emulador.qml",
    "SelectionLayer.qml",
    "Tema.qml",
    "ItemMenu.qml",
    "Seletor.qml",
    "Chave.qml",
    "IconeAlinhamento.qml",
    "Avisos.qml",
    "BarraAparelho.qml",
];

/// Tokens que o `Estilo.qml` precisa expor (`nome` → valor aprovado).
pub const TOKENS: &[(&str, &str)] = &[
    ("fundoTrilho", "#1F1F1F"),
    ("fundo", "#2C2C2C"),
    ("fundoBarra", "#242424"),
    ("fundoCanvas", "#262626"),
    ("campo", "#1F1F1F"),
    ("cartao", "#333333"),
    ("superficie", "#3A3A3A"),
    ("linha", "#404040"),
    ("bordaCampo", "#4A4A4A"),
    ("selecao", "#4A2A1C"),
    ("acento", "#E95420"),
    ("texto", "#EDEDED"),
    ("textoForte", "#FFFFFF"),
    ("textoSecundario", "#AEA79F"),
    ("textoApagado", "#7A7A7A"),
    ("sombra", "#000000"),
    ("moldura", "#151515"),
    ("molduraBorda", "#555555"),
    ("espacamentoP", "units.gu(0.5)"),
    ("espacamentoM", "units.gu(1)"),
    ("espacamentoG", "units.gu(2)"),
    ("raioPequeno", "4"),
    ("raioMedio", "8"),
    ("raioGrande", "12"),
    ("tamanhoMiudo", "11"),
    ("tamanhoMedio", "13"),
    ("tamanhoGrande", "16"),
    ("tamanhoTitulo", "22"),
    ("estadoOk", "#3EB34F"),
    ("estadoAviso", "#F0A020"),
    ("estadoCritico", "#FF6B6B"),
    ("elo", "#F28B5C"),
    ("duracaoBreve", "LomiriAnimation.SnapDuration"),
    ("duracaoRapida", "LomiriAnimation.FastDuration"),
    ("duracaoMedia", "LomiriAnimation.BriskDuration"),
    ("duracaoLenta", "LomiriAnimation.SlowDuration"),
    ("duracaoLonga", "LomiriAnimation.SleepyDuration"),
    ("larguraDobra", "units.gu(80)"),
];

/// Verifica os migrados na pasta `qml/` (vazio = travado).
#[must_use]
pub fn verificar_qml(qml: &Path, migrados: &[&str]) -> Vec<Achaque> {
    let mut achaques = Vec::new();
    for nome in migrados {
        let caminho = qml.join(nome);
        let Ok(texto) = std::fs::read_to_string(&caminho) else {
            achaques.push(Achaque {
                arquivo: (*nome).to_string(),
                linha: 1,
                regra: "estilo-falta",
                mensagem: "migrado não encontrado".to_string(),
            });
            continue;
        };
        // O Estilo.qml é a morada legítima do `#hex`: vale a completude.
        if *nome == "Estilo.qml" {
            continue;
        }
        for (i, linha) in texto.lines().enumerate() {
            let recorte = linha.trim_start();
            if recorte.starts_with("//") {
                continue;
            }
            // Amostras do seletor de cor são dados (o swatch precisa do hex
            // literal), não estilo da ferramenta.
            if recorte.contains("amostra") {
                continue;
            }
            let numero = (i + 1) as u32;
            if let Some(crua) = cor_crua(recorte) {
                achaques.push(Achaque {
                    arquivo: (*nome).to_string(),
                    linha: numero,
                    regra: "estilo-cor",
                    mensagem: format!("cor crua \"{crua}\": use estilo.texto"),
                });
            } else if tem_hex(recorte) {
                achaques.push(Achaque {
                    arquivo: (*nome).to_string(),
                    linha: numero,
                    regra: "estilo-cor",
                    mensagem: "hex fora do Estilo.qml: use estilo.*".to_string(),
                });
            } else if tem_fonte_px(recorte) {
                achaques.push(Achaque {
                    arquivo: (*nome).to_string(),
                    linha: numero,
                    regra: "estilo-fonte",
                    mensagem: "px em fonte: use estilo.tamanho*".to_string(),
                });
            }
        }
    }
    achaques
}

/// Nomes de token ausentes no texto do `Estilo.qml` (vazio = completo).
#[must_use]
pub fn confere_tokens(texto: &str) -> Vec<String> {
    TOKENS
        .iter()
        .filter(|(nome, _)| !texto.contains(&format!("{nome}:")))
        .map(|(nome, _)| (*nome).to_string())
        .collect()
}

/// Pasta `qml/` da ferramenta a partir deste crate.
#[must_use]
pub fn pasta_qml() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("qml")
}

/// Achaques de movimento em TODOS os `.qml` da pasta (ordem de arquivo).
///
/// Só valem durações `estilo.duracao*`/`LomiriAnimation.*` e curvas
/// `StandardEasing` (`doc/padroes-ut.md` §6). `Timer.interval` é prazo
/// funcional (autosave, sondagem), não animação: passa.
#[must_use]
pub fn verificar_movimento(qml: &Path) -> Vec<Achaque> {
    let mut nomes: Vec<String> = Vec::new();
    let Ok(entradas) = std::fs::read_dir(qml) else {
        return Vec::new();
    };
    for entrada in entradas.flatten() {
        let caminho = entrada.path();
        if caminho.extension().is_some_and(|e| e == "qml") {
            nomes.push(caminho.display().to_string());
        }
    }
    nomes.sort();
    let mut achaques = Vec::new();
    for nome in &nomes {
        let caminho = PathBuf::from(nome);
        let Ok(texto) = std::fs::read_to_string(&caminho) else {
            continue;
        };
        let arquivo = caminho
            .file_name()
            .expect("qml tem nome")
            .to_string_lossy()
            .into_owned();
        for (i, linha) in texto.lines().enumerate() {
            let recorte = linha.trim_start();
            if recorte.starts_with("//") {
                continue;
            }
            let numero = (i + 1) as u32;
            if tem_duracao_crua(recorte) {
                achaques.push(Achaque {
                    arquivo: arquivo.clone(),
                    linha: numero,
                    regra: "movimento-duracao",
                    mensagem: "duração crua: use estilo.duracao*".to_string(),
                });
            }
            if tem_curva_crua(recorte) {
                achaques.push(Achaque {
                    arquivo: arquivo.clone(),
                    linha: numero,
                    regra: "movimento-curva",
                    mensagem: "curva crua: use LomiriAnimation.StandardEasing".to_string(),
                });
            }
        }
    }
    achaques
}

/// `"white"`/`"black"` literais na linha (`None` = limpo).
fn cor_crua(linha: &str) -> Option<&'static str> {
    for crua in ["white", "black"] {
        if linha.contains(&format!("\"{crua}\"")) {
            return Some(crua);
        }
    }
    None
}

/// `#hex` (3–8 dígitos) fora de comentário.
fn tem_hex(linha: &str) -> bool {
    let bytes = linha.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let mut n = 0;
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_hexdigit() && n < 8 {
                n += 1;
                j += 1;
            }
            if (3..=8).contains(&n) && (j >= bytes.len() || !bytes[j].is_ascii_hexdigit()) {
                return true;
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    false
}

/// `duration:` com número literal (`estilo.*`/`LomiriAnimation.*` passam).
fn tem_duracao_crua(linha: &str) -> bool {
    let Some(pos) = linha.find("duration") else {
        return false;
    };
    let depois = linha[pos + "duration".len()..]
        .split_once(':')
        .map(|(_, valor)| valor.trim_start())
        .unwrap_or("");
    depois.as_bytes().first().is_some_and(u8::is_ascii_digit)
}

/// Curva fora do padrão: o vão certo é `easing:` com o objeto
/// `LomiriAnimation.StandardEasing` (`easing.type:` só aceita enum int).
/// (`doc/padroes-ut.md` §6).
fn tem_curva_crua(linha: &str) -> bool {
    if linha.contains("easing.type") {
        return true;
    }
    linha.contains("easing:") && !linha.contains("StandardEasing") && !linha.contains("estilo.")
}

/// `font.pixelSize/pointSize:` com número literal (`estilo.*` passa).
fn tem_fonte_px(linha: &str) -> bool {
    for chave in ["font.pixelSize", "font.pointSize"] {
        if let Some((_, depois)) = linha.split_once(chave) {
            let valor = depois
                .split_once(':')
                .map(|(_, valor)| valor.trim_start())
                .unwrap_or("");
            if valor.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Escreve os arquivos na pasta temporária e devolve a base.
    fn base(arquivos: &[(&str, &str)]) -> PathBuf {
        // Contador atômico: nomes únicos mesmo com testes em paralelo e
        // relógio grosseiro (duas chamadas no mesmo nanos não colidem).
        static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unico = PROXIMO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let base = std::env::temp_dir().join(format!(
            "ustudio-estilo-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("relógio")
                .as_nanos(),
            unico
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("base legível");
        for (nome, texto) in arquivos {
            std::fs::write(base.join(nome), texto).expect("arquivo legível");
        }
        base
    }

    /// `Estilo.qml` mínimo com todos os tokens (só os nomes importam aqui).
    fn estilo_minimo() -> String {
        TOKENS
            .iter()
            .map(|(nome, valor)| format!("readonly property _ {nome}: {valor}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Cor crua, hex solto e `px` em fonte acusam `arquivo:linha`.
    #[test]
    fn recusa_cru() {
        let base = base(&[
            ("Estilo.qml", &estilo_minimo()),
            (
                "Ruim.qml",
                "Text {\n    color: \"white\"\n    color: \"#ff0000\"\n    font.pixelSize: 12\n}\n",
            ),
        ]);
        let achaques = verificar_qml(&base, &["Estilo.qml", "Ruim.qml"]);
        let linhas: Vec<String> = achaques
            .iter()
            .map(|a| format!("{}:{}|{}|{}", a.arquivo, a.linha, a.regra, a.mensagem))
            .collect();
        assert_eq!(
            linhas,
            vec![
                "Ruim.qml:2|estilo-cor|cor crua \"white\": use estilo.texto".to_string(),
                "Ruim.qml:3|estilo-cor|hex fora do Estilo.qml: use estilo.*".to_string(),
                "Ruim.qml:4|estilo-fonte|px em fonte: use estilo.tamanho*".to_string(),
            ],
            "{linhas:?}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// `estilo.*` e comentários passam limpos.
    #[test]
    fn aceita_tokens() {
        let base = base(&[
            ("Estilo.qml", &estilo_minimo()),
            (
                "Bom.qml",
                "// color: \"white\" de mentira no comentário\nText {\n    color: estilo.texto\n    font.pixelSize: estilo.tamanhoMiudo\n}\n",
            ),
        ]);
        let achaques = verificar_qml(&base, &["Estilo.qml", "Bom.qml"]);
        assert!(achaques.is_empty(), "{achaques:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Amostras do seletor de cor são dados (o swatch precisa do hex
    /// literal), não estilo: passam.
    #[test]
    fn dados_amostra_passam() {
        let base = base(&[
            ("Estilo.qml", &estilo_minimo()),
            (
                "Seletor.qml",
                "Grid {\n    property var fixas: [\n        { nome: \"Positiva\", amostra: \"#0d7c0d\" }\n    ]\n    function montar() {\n        var amostra = \"#888888\";\n        return amostra;\n    }\n}\n",
            ),
        ]);
        let achaques = verificar_qml(&base, &["Estilo.qml", "Seletor.qml"]);
        assert!(achaques.is_empty(), "{achaques:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Todo token aprovado aparece no `Estilo.qml` de verdade.
    #[test]
    fn tokens_completos() {
        let faltam = confere_tokens(&estilo_minimo());
        assert!(faltam.is_empty(), "{faltam:?}");
        let faltam = confere_tokens("readonly property color fundo: \"#2C001E\"\n");
        assert_eq!(faltam.len(), TOKENS.len() - 1, "{faltam:?}");
        assert!(faltam.contains(&"texto".to_string()));
    }

    /// Duração crua e curva crua acusam (`easing.type:` nunca vale, nem
    /// com StandardEasing: o vão certo é `easing:`); `Timer.interval`
    /// passa (prazo, não animação).
    #[test]
    fn recusa_movimento_cru() {
        let base = base(&[(
            "Ruim.qml",
            "Rectangle {\n    Behavior on color {\n        ColorAnimation { duration: 200; easing: Easing.InOutQuad }\n    }\n    Behavior on x {\n        NumberAnimation { easing.type: LomiriAnimation.StandardEasing }\n    }\n    Timer { interval: 1000 }\n}\n",
        )]);
        let achaques = verificar_movimento(&base);
        let linhas: Vec<String> = achaques
            .iter()
            .map(|a| format!("{}:{}|{}|{}", a.arquivo, a.linha, a.regra, a.mensagem))
            .collect();
        assert_eq!(
            linhas,
            vec![
                "Ruim.qml:3|movimento-duracao|duração crua: use estilo.duracao*".to_string(),
                "Ruim.qml:3|movimento-curva|curva crua: use LomiriAnimation.StandardEasing"
                    .to_string(),
                "Ruim.qml:6|movimento-curva|curva crua: use LomiriAnimation.StandardEasing"
                    .to_string(),
            ],
            "{linhas:?}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// `estilo.duracao*` e `easing:` com `StandardEasing` passam.
    #[test]
    fn aceita_movimento_token() {
        let base = base(&[(
            "Bom.qml",
            "Rectangle {\n    Behavior on color {\n        ColorAnimation { duration: estilo.duracaoRapida; easing: LomiriAnimation.StandardEasing }\n    }\n}\n",
        )]);
        let achaques = verificar_movimento(&base);
        assert!(achaques.is_empty(), "{achaques:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Todo `.qml` da ferramenta está no `build.rs`: fora dele o arquivo não
    /// entra no módulo e o `main.qml` nem carrega ("X is not a type").
    #[test]
    fn todo_qml_esta_no_build() {
        let qml = pasta_qml();
        let build = std::fs::read_to_string(qml.parent().expect("crate").join("build.rs"))
            .expect("build.rs legível");
        let mut faltam = Vec::new();
        for entrada in std::fs::read_dir(&qml).expect("pasta qml") {
            let nome = entrada.expect("entrada").file_name().to_string_lossy().to_string();
            if nome.ends_with(".qml") && !build.contains(&format!("\"qml/{nome}\"")) {
                faltam.push(nome);
            }
        }
        assert!(faltam.is_empty(), "fora do build.rs: {faltam:?}");
    }

    /// Contrato da ferramenta: migrados sem cru + tokens completos +
    /// movimento só por tokens.
    #[test]
    fn contrato_qml_real() {
        let qml = pasta_qml();
        let texto = std::fs::read_to_string(qml.join("Estilo.qml")).expect("Estilo.qml legível");
        assert!(confere_tokens(&texto).is_empty(), "tokens completos");
        let achaques = verificar_qml(&qml, MIGRADOS);
        assert!(achaques.is_empty(), "{achaques:?}");
        let achaques = verificar_movimento(&qml);
        assert!(achaques.is_empty(), "{achaques:?}");
    }
}
