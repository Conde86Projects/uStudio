//! Verificador da loja (M8.5): regras de empacotamento da OpenStore.
//!
//! Valida o projeto clickable na pasta (`manifest.json`, apparmor, desktop
//! e ícone) antes da publicação: app-id no formato reverso `nome.autor`,
//! metadados obrigatórios, hooks com arquivos presentes e política do
//! apparmor. Cada aviso aponta `arquivo:linha` como os demais avisos.
//! Motor genérico do uStudio, sem vínculo com o app de consulta (D1/D4).

use std::path::{Path, PathBuf};

/// Aviso do Verificador da loja sobre o projeto.
#[derive(Debug, Clone, PartialEq)]
pub struct AvisoLoja {
    /// Caminho relativo à raiz do projeto (`manifest.json`).
    pub arquivo: String,
    /// Linha 1-based do trecho (1 quando a chave nem existe).
    pub linha: u32,
    /// Id da regra (`loja-nome`, `loja-metadados`, `loja-hooks`,
    /// `loja-apparmor`, `loja-icone`, `loja-manifest`, `loja-desktop`).
    pub regra: &'static str,
    /// Mensagem pronta para o usuário (português).
    pub mensagem: String,
    /// Onde ler a decisão (`doc/README.md Q3`).
    pub saiba_mais: &'static str,
}

/// Onde ler a decisão de produto Q3.
const SAIBA_MAIS: &str = "doc/README.md (Q3: OpenStore)";

/// Verifica o projeto na raiz e devolve os avisos em ordem de arquivo.
#[must_use]
pub fn verificar(raiz: &Path) -> Vec<AvisoLoja> {
    let raiz = normalizar(raiz);
    let mut avisos = Vec::new();
    let manifesto = raiz.join("manifest.json");
    let Ok(texto) = std::fs::read_to_string(&manifesto) else {
        return vec![AvisoLoja {
            arquivo: "manifest.json".to_string(),
            linha: 1,
            regra: "loja-manifest",
            mensagem: "manifest.json não encontrado (o projeto clickable precisa dele)".to_string(),
            saiba_mais: SAIBA_MAIS,
        }];
    };
    let Ok(valor) = serde_json::from_str::<serde_json::Value>(&texto) else {
        return vec![AvisoLoja {
            arquivo: "manifest.json".to_string(),
            linha: 1,
            regra: "loja-manifest",
            mensagem: "manifest.json inválido (não é JSON)".to_string(),
            saiba_mais: SAIBA_MAIS,
        }];
    };
    avisa_nome(&valor, &texto, &mut avisos);
    avisa_metadados(&valor, &texto, &mut avisos);
    avisa_hooks(&valor, &texto, &raiz, &mut avisos);
    avisos
}

/// App-id válido: reverso `nome.autor`, minúsculas, ao menos um ponto.
#[must_use]
pub fn nome_valido(nome: &str) -> bool {
    if nome.is_empty() || nome.starts_with('.') || nome.ends_with('.') {
        return false;
    }
    let mut tem_ponto = false;
    for parte in nome.split('.') {
        if parte.is_empty() {
            return false;
        }
        let mut letras = parte.chars();
        let primeira = letras.next().unwrap_or(' ');
        if !primeira.is_ascii_lowercase() && !primeira.is_ascii_digit() {
            return false;
        }
        for c in parte.chars() {
            if !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') {
                return false;
            }
        }
        tem_ponto = true;
    }
    tem_ponto && nome.contains('.')
}

/// Linha 1-based da chave `"chave"` no texto (1 quando ausente).
fn linha_de(texto: &str, chave: &str) -> u32 {
    let alvo = format!("\"{chave}\"");
    for (i, linha) in texto.lines().enumerate() {
        if linha.contains(&alvo) {
            return (i + 1) as u32;
        }
    }
    1
}

/// Caminho relativo à raiz (`manifest.json`, com `/`).
fn relativo(raiz: &Path, caminho: &Path) -> String {
    caminho
        .strip_prefix(raiz)
        .unwrap_or(caminho)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Garante o `PathBuf` da raiz (aceita `~` como o Abrir…).
fn normalizar(raiz: &Path) -> PathBuf {
    let texto = raiz.to_string_lossy();
    if texto == "~" {
        let casa = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        return PathBuf::from(casa);
    }
    if let Some(resto) = texto.strip_prefix("~/") {
        let casa = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        return PathBuf::from(casa).join(resto);
    }
    raiz.to_path_buf()
}

/// Regra `loja-nome`: app-id no reverso `nome.autor`.
fn avisa_nome(valor: &serde_json::Value, texto: &str, avisos: &mut Vec<AvisoLoja>) {
    match valor.get("name").and_then(|v| v.as_str()) {
        Some(nome) if nome_valido(nome) => {}
        Some(nome) => avisos.push(AvisoLoja {
            arquivo: "manifest.json".to_string(),
            linha: linha_de(texto, "name"),
            regra: "loja-nome",
            mensagem: format!(
                "app-id \"{nome}\" fora do padrão nome.autor (minúsculas, com ponto: meuapp.meuautor)"
            ),
            saiba_mais: SAIBA_MAIS,
        }),
        None => avisos.push(AvisoLoja {
            arquivo: "manifest.json".to_string(),
            linha: 1,
            regra: "loja-nome",
            mensagem: "falta \"name\" no manifest.json (ex.: \"meuapp.meuautor\")".to_string(),
            saiba_mais: SAIBA_MAIS,
        }),
    }
}

/// Regra `loja-metadados`: chaves obrigatórias com exemplo.
fn avisa_metadados(valor: &serde_json::Value, texto: &str, avisos: &mut Vec<AvisoLoja>) {
    const CHAVES: &[(&str, &str)] = &[
        ("title", "Amostra"),
        ("description", "O que o app faz"),
        ("version", "1.0.0"),
        ("maintainer", "Nome <email>"),
        ("framework", "ubuntu-sdk-20.04.1"),
        ("architecture", "all"),
    ];
    for (chave, exemplo) in CHAVES {
        let vale = valor.get(*chave).and_then(|v| v.as_str()).unwrap_or("");
        if vale.trim().is_empty() {
            avisos.push(AvisoLoja {
                arquivo: "manifest.json".to_string(),
                linha: linha_de(texto, chave),
                regra: "loja-metadados",
                mensagem: format!("falta \"{chave}\" no manifest.json (ex.: \"{exemplo}\")"),
                saiba_mais: SAIBA_MAIS,
            });
        } else if *chave == "version" && !versao_valida(vale) {
            avisos.push(AvisoLoja {
                arquivo: "manifest.json".to_string(),
                linha: linha_de(texto, chave),
                regra: "loja-metadados",
                mensagem: format!("versão \"{vale}\" fora do padrão N.N.N (ex.: \"1.0.0\")"),
                saiba_mais: SAIBA_MAIS,
            });
        }
    }
}

/// Versão `N.N.N` com números (a regra do `check` e do gerador de manifestos).
#[must_use]
pub fn versao_valida(versao: &str) -> bool {
    let partes: Vec<&str> = versao.split('.').collect();
    partes.len() == 3
        && partes
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// Regras `loja-hooks`/`loja-apparmor`/`loja-desktop`: hooks com arquivos.
fn avisa_hooks(valor: &serde_json::Value, texto: &str, raiz: &Path, avisos: &mut Vec<AvisoLoja>) {
    let vazio = serde_json::Map::new();
    let hooks = valor
        .get("hooks")
        .and_then(|v| v.as_object())
        .unwrap_or(&vazio);
    if hooks.is_empty() {
        avisos.push(AvisoLoja {
            arquivo: "manifest.json".to_string(),
            linha: linha_de(texto, "hooks"),
            regra: "loja-hooks",
            mensagem: "sem hooks no manifest.json: declare apparmor + desktop".to_string(),
            saiba_mais: SAIBA_MAIS,
        });
        return;
    }
    let mut nomes: Vec<&String> = hooks.keys().collect();
    nomes.sort();
    for nome in nomes {
        let gancho = &hooks[nome];
        let linha_gancho = linha_de(texto, nome);
        match gancho.get("apparmor").and_then(|v| v.as_str()) {
            Some(rel) => {
                let caminho = raiz.join(rel);
                if !caminho.is_file() {
                    avisos.push(AvisoLoja {
                        arquivo: "manifest.json".to_string(),
                        linha: linha_de(texto, "apparmor"),
                        regra: "loja-apparmor",
                        mensagem: format!(
                            "apparmor \"{rel}\" não encontrado (declarado no hook \"{nome}\")"
                        ),
                        saiba_mais: SAIBA_MAIS,
                    });
                } else {
                    avisa_apparmor(raiz, &caminho, avisos);
                }
            }
            None => avisos.push(AvisoLoja {
                arquivo: "manifest.json".to_string(),
                linha: linha_gancho,
                regra: "loja-hooks",
                mensagem: format!("hook \"{nome}\" sem \"apparmor\""),
                saiba_mais: SAIBA_MAIS,
            }),
        }
        match gancho.get("desktop").and_then(|v| v.as_str()) {
            Some(rel) => {
                let caminho = raiz.join(rel);
                if !caminho.is_file() {
                    avisos.push(AvisoLoja {
                        arquivo: "manifest.json".to_string(),
                        linha: linha_de(texto, "desktop"),
                        regra: "loja-desktop",
                        mensagem: format!(
                            "desktop \"{rel}\" não encontrado (declarado no hook \"{nome}\")"
                        ),
                        saiba_mais: SAIBA_MAIS,
                    });
                } else {
                    avisa_desktop(raiz, &caminho, avisos);
                }
            }
            None => avisos.push(AvisoLoja {
                arquivo: "manifest.json".to_string(),
                linha: linha_gancho,
                regra: "loja-hooks",
                mensagem: format!("hook \"{nome}\" sem \"desktop\""),
                saiba_mais: SAIBA_MAIS,
            }),
        }
    }
}

/// Grupos AppArmor "reserved" da lista oficial (docs.ubports.com, AppArmor
/// Policy Groups): a OpenStore aceita, mas com revisão manual.
const RESERVADOS: &[&str] = &[
    "bluetooth",
    "calendar",
    "contacts",
    "debug",
    "document_files",
    "document_files_read",
    "history",
    "music_files",
    "music_files_read",
    "picture_files",
    "picture_files_read",
    "video_files",
    "video_files_read",
];

/// Lembretes que não barram a loja nem o pacote (regra `loja-reservada`):
/// cada grupo reservado nos `.apparmor` da raiz, na linha em que aparece.
#[must_use]
pub fn lembretes(raiz: &Path) -> Vec<AvisoLoja> {
    let Ok(entradas) = std::fs::read_dir(raiz) else {
        return Vec::new();
    };
    let mut arquivos: Vec<_> = entradas
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "apparmor"))
        .collect();
    arquivos.sort();
    let mut notas = Vec::new();
    for caminho in arquivos {
        let Ok(texto) = std::fs::read_to_string(&caminho) else {
            continue;
        };
        let Ok(valor) = serde_json::from_str::<serde_json::Value>(&texto) else {
            continue;
        };
        let grupos = valor.get("policy_groups").and_then(|v| v.as_array());
        for grupo in grupos.into_iter().flatten().filter_map(|g| g.as_str()) {
            if RESERVADOS.contains(&grupo) {
                notas.push(AvisoLoja {
                    arquivo: relativo(raiz, &caminho),
                    linha: linha_de(&texto, grupo),
                    regra: "loja-reservada",
                    mensagem: format!(
                        "permissão \"{grupo}\" é reservada: a OpenStore aceita, mas com revisão manual"
                    ),
                    saiba_mais: "docs.ubports.com: AppArmor Policy Groups",
                });
            }
        }
    }
    notas
}

/// Regra `loja-apparmor`: JSON com `policy_groups` e `policy_version`.
fn avisa_apparmor(raiz: &Path, caminho: &Path, avisos: &mut Vec<AvisoLoja>) {
    let arquivo = relativo(raiz, caminho);
    let avisa = |linha: u32, mensagem: String| AvisoLoja {
        arquivo: arquivo.clone(),
        linha,
        regra: "loja-apparmor",
        mensagem,
        saiba_mais: SAIBA_MAIS,
    };
    let Ok(texto) = std::fs::read_to_string(caminho) else {
        avisos.push(avisa(1, "apparmor ilegível".to_string()));
        return;
    };
    let Ok(valor) = serde_json::from_str::<serde_json::Value>(&texto) else {
        avisos.push(avisa(1, "apparmor inválido (não é JSON)".to_string()));
        return;
    };
    if !valor.get("policy_groups").is_some_and(|v| v.is_array()) {
        avisos.push(avisa(
            linha_de(&texto, "policy_groups"),
            "apparmor sem \"policy_groups\" (ex.: [\"networking\"])".to_string(),
        ));
    }
    // A revisão do click exige número ("is not a JSON number" no texto).
    match valor.get("policy_version") {
        Some(v) if v.is_number() => {}
        Some(v) if v.is_string() => avisos.push(avisa(
            linha_de(&texto, "policy_version"),
            "apparmor com \"policy_version\" em texto: a loja exige número (ex.: 20.04)"
                .to_string(),
        )),
        _ => avisos.push(avisa(
            linha_de(&texto, "policy_version"),
            "apparmor sem \"policy_version\" (ex.: 20.04)".to_string(),
        )),
    }
}

/// Regras `loja-desktop`/`loja-icone`: atalho com chaves e ícone no disco.
fn avisa_desktop(raiz: &Path, caminho: &Path, avisos: &mut Vec<AvisoLoja>) {
    let arquivo = relativo(raiz, caminho);
    let avisa = |linha: u32, regra: &'static str, mensagem: String| AvisoLoja {
        arquivo: arquivo.clone(),
        linha,
        regra,
        mensagem,
        saiba_mais: SAIBA_MAIS,
    };
    let Ok(texto) = std::fs::read_to_string(caminho) else {
        avisos.push(avisa(1, "loja-desktop", "desktop ilegível".to_string()));
        return;
    };
    if !texto.lines().any(|l| l.trim() == "[Desktop Entry]") {
        avisos.push(avisa(
            1,
            "loja-desktop",
            "desktop sem \"[Desktop Entry]\"".to_string(),
        ));
    }
    for chave in ["Name", "Exec", "Type"] {
        if !texto.lines().any(|l| l.starts_with(&format!("{chave}="))) {
            avisos.push(avisa(1, "loja-desktop", format!("desktop sem \"{chave}\"")));
        }
    }
    let icone = texto
        .lines()
        .find_map(|l| l.strip_prefix("Icon="))
        .map(str::trim)
        .unwrap_or("");
    if icone.is_empty() {
        avisos.push(avisa(1, "loja-desktop", "desktop sem \"Icon\"".to_string()));
        return;
    }
    let no_disco = if icone.starts_with('/') {
        PathBuf::from(icone).is_file()
    } else {
        raiz.join(icone).is_file()
    };
    if !no_disco {
        let linha = texto
            .lines()
            .position(|l| l.starts_with("Icon="))
            .map(|i| (i + 1) as u32)
            .unwrap_or(1);
        avisos.push(avisa(
            linha,
            "loja-icone",
            format!("ícone \"{icone}\" não encontrado (Icon do desktop)"),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Pasta do caso golden `tests/fixtures/loja/<caso>/`.
    fn pasta(caso: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/loja")
            .join(caso)
    }

    /// Compara os avisos com o `avisos.txt` do caso, byte a byte.
    fn confere(caso: &str) {
        let base = pasta(caso);
        let esperado = std::fs::read_to_string(base.join("avisos.txt"))
            .unwrap_or_else(|_| panic!("{caso}/avisos.txt legível"));
        let linha = |a: &AvisoLoja| format!("{}:{}|{}|{}", a.arquivo, a.linha, a.regra, a.mensagem);
        let obtido: Vec<String> = verificar(&base).iter().map(linha).collect();
        let esperado: Vec<String> = esperado.lines().map(str::to_string).collect();
        assert_eq!(obtido, esperado, "golden {caso}");
        assert!(
            verificar(&base).iter().all(|a| !a.saiba_mais.is_empty()),
            "todo aviso cita a fonte"
        );
    }

    /// Permissão reservada (Bluetooth…) não barra a loja nem o pacote: vira
    /// lembrete, porque a OpenStore faz revisão manual desses apps.
    #[test]
    fn reservada_vira_lembrete_sem_barrar() {
        let base = std::env::temp_dir().join(format!("ustudio-reservada-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        for entrada in std::fs::read_dir(pasta("completo")).expect("completo") {
            let caminho = entrada.expect("entrada").path();
            if caminho.is_file() {
                std::fs::copy(&caminho, base.join(caminho.file_name().expect("nome"))).expect("copia");
            } else {
                let destino = base.join(caminho.file_name().expect("nome"));
                std::fs::create_dir_all(&destino).expect("pasta");
                for f in std::fs::read_dir(&caminho).expect("sub") {
                    let f = f.expect("f").path();
                    std::fs::copy(&f, destino.join(f.file_name().expect("n"))).expect("copia");
                }
            }
        }
        std::fs::write(
            base.join("amostra.apparmor"),
            "{\n    \"policy_groups\": [\n        \"networking\",\n        \"bluetooth\"\n    ],\n    \"policy_version\": 20.04\n}\n",
        )
        .expect("apparmor");
        assert!(verificar(&base).is_empty(), "não barra");
        let notas = lembretes(&base);
        assert_eq!(notas.len(), 1, "{notas:?}");
        assert_eq!(notas[0].regra, "loja-reservada");
        assert_eq!(notas[0].linha, 4, "aponta a linha");
        assert!(notas[0].mensagem.contains("bluetooth"), "{}", notas[0].mensagem);
        assert!(lembretes(&pasta("completo")).is_empty(), "comum não lembra");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Projeto íntegro passa limpo.
    #[test]
    fn golden_completo() {
        confere("completo");
    }

    /// M11.2: o app de exemplo passa com zero avisos (trava explícita do
    /// manifesto de publicação: ninguém "conserta" o golden aceitando aviso).
    #[test]
    fn exemplo_publicavel_sem_avisos() {
        assert!(
            verificar(&pasta("completo")).is_empty(),
            "app de exemplo sem avisos"
        );
        let publicacao =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packaging/openstore");
        assert!(
            verificar(&publicacao).is_empty(),
            "manifesto de publicação sem avisos"
        );
    }

    /// Ícone apontado pelo desktop precisa existir.
    #[test]
    fn golden_sem_icone() {
        confere("sem-icone");
    }

    /// Apparmor declarado no hook precisa existir.
    #[test]
    fn golden_sem_apparmor() {
        confere("sem-apparmor");
    }

    /// App-id fora do reverso `nome.autor` é recusado.
    #[test]
    fn golden_nome_invalido() {
        confere("nome-invalido");
    }

    /// Metadados ausentes acusam um aviso por chave.
    #[test]
    fn golden_metadados_faltando() {
        confere("metadados-faltando");
    }

    /// Apparmor sem `policy_version` acusa na linha do arquivo.
    #[test]
    fn golden_apparmor_invalido() {
        confere("apparmor-invalido");
    }

    /// `policy_version` em texto ("1.3") a revisão do click recusa ("is not
    /// a JSON number"): acusa na linha, pedindo número.
    #[test]
    fn golden_apparmor_versao_texto() {
        confere("apparmor-versao-texto");
    }

    /// Formatos de app-id aceitos e recusados.
    #[test]
    fn nomes() {
        assert!(nome_valido("amostra.ustudio"));
        assert!(nome_valido("meu-app.meu-autor"));
        assert!(!nome_valido("Amostra"));
        assert!(!nome_valido("amostra"));
        assert!(!nome_valido("amostra."));
        assert!(!nome_valido(".ustudio"));
        assert!(!nome_valido(""));
        assert!(!nome_valido("app com espaço.autor"));
    }

    /// `linha_de` acha a chave ou cai na linha 1.
    #[test]
    fn linhas() {
        let texto = "{\n    \"name\": \"x\",\n}\n";
        assert_eq!(linha_de(texto, "name"), 2);
        assert_eq!(linha_de(texto, "falta"), 1);
    }
}
