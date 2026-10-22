//! T5 — preservação sobre o corpus real: parseia todo `.qml` e aplica
//! operações aleatórias (semente fixa) com invariante e desfazer.
//!
//! Roda com:
//!   bash poc/corpus/fetch.sh && cargo test -p ustudio-core --features corpus -- --ignored
//!
//! O corpus fica fora do git (`poc/corpus/apps/` ignorado): uDecibel (nº 1,
//! exportado do HEAD local) + 5 apps da OpenStore (`poc/corpus/apps.txt`).

#![cfg(feature = "corpus")]

use std::path::{Path, PathBuf};
use ustudio_core::qml_source::{self, EditOp, ObjectRef};

/// Semente fixa: aleatório, mas reproduzível.
const SEMENTE: u64 = 20261021;
/// Operações por arquivo (cada uma com invariante + desfazer).
const OPS_POR_ARQUIVO: usize = 8;
/// Valores de troca (fragmentos QML válidos, que reparseiam).
const VALORES: &[&str] = &[
    "\"Texto\"",
    "42",
    "false",
    "units.gu(3)",
    "theme.palette.normal.negative",
];

/// Gerador determinístico próprio (sem dependência externa).
struct Rng(u64);

impl Rng {
    fn proximo(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    /// Número em `0..n` (`0` quando `n == 0`).
    fn abaixo(&mut self, n: usize) -> usize {
        (self.proximo() % n.max(1) as u64) as usize
    }
}

/// Coleta `.qml` em ordem (pula `.git`, `target` e links), para ser reproduzível.
fn coletar(dir: &Path, arquivos: &mut Vec<PathBuf>) {
    let entradas = std::fs::read_dir(dir).expect("pasta do corpus legível");
    let mut nomes: Vec<PathBuf> = entradas.filter_map(|e| e.ok().map(|e| e.path())).collect();
    nomes.sort();
    for caminho in nomes {
        if std::fs::symlink_metadata(&caminho).is_ok_and(|m| m.file_type().is_symlink()) {
            continue;
        }
        if caminho.is_dir() {
            let base = caminho.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if base.starts_with('.') || base == "target" {
                continue;
            }
            coletar(&caminho, arquivos);
        } else if caminho.extension().is_some_and(|ext| ext == "qml") {
            arquivos.push(caminho);
        }
    }
}

/// Confere que nada mudou fora do trecho do patch.
fn confere_invariante(
    antes: &str,
    depois: &str,
    inicio: usize,
    fim_novo: usize,
    trecho_fim: usize,
) {
    assert_eq!(
        &antes[..inicio],
        &depois[..inicio],
        "nada muda antes do trecho"
    );
    assert_eq!(
        &antes[trecho_fim..],
        &depois[fim_novo..],
        "nada muda depois do trecho"
    );
}

#[test]
#[ignore = "corpus real: rode com --features corpus -- --ignored"]
fn preservacao_no_corpus() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/corpus/apps");
    assert!(
        base.is_dir(),
        "corpus ausente: rode bash poc/corpus/fetch.sh na raiz"
    );
    let mut arquivos = Vec::new();
    coletar(&base, &mut arquivos);
    assert!(!arquivos.is_empty(), "nenhum .qml no corpus");

    let molde = {
        let caminho = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/Button.toml");
        let texto = std::fs::read_to_string(&caminho).expect("catalog/Button.toml legível");
        let valor: toml::Value = toml::from_str(&texto).expect("catálogo é TOML válido");
        valor
            .get("insert")
            .and_then(|v| v.as_str())
            .expect("catálogo tem insert")
            .to_string()
    };
    let tipo_base = "button";

    let mut rng = Rng(SEMENTE);
    let mut ok_parse = 0;
    let mut falhas_parse = Vec::new();
    let mut total_ops = 0;
    let mut pulos = 0;

    for arquivo in &arquivos {
        let texto = std::fs::read_to_string(arquivo).expect("arquivo legível");
        if qml_source::parse(arquivo, &texto).is_err() {
            let (linha, coluna) = primeira_linha_erro_ou_zero(arquivo, &texto);
            falhas_parse.push(format!(
                "{} (linha {linha}, coluna {coluna})",
                arquivo.display()
            ));
            continue;
        }
        ok_parse += 1;
        let mut atual = texto;
        for passo in 0..OPS_POR_ARQUIVO {
            let doc = match qml_source::parse(arquivo, &atual) {
                Ok(doc) => doc,
                Err(erro) => {
                    eprintln!("FALHA em {} passo {passo}: {erro:?}", arquivo.display());
                    for (n, linha) in atual.lines().enumerate() {
                        eprintln!("{:4} | {linha}", n + 1);
                    }
                    panic!("resultado intermediário não parseia");
                }
            };
            // Candidatos: (objeto, prop) para trocar/remover; qualquer objeto
            // como pai; qualquer não-raiz para apagar.
            let com_props: Vec<(usize, usize)> = doc
                .objects
                .iter()
                .enumerate()
                .flat_map(|(id, o)| (0..o.props.len()).map(move |p| (id, p)))
                .collect();
            let apagaveis: Vec<usize> = (0..doc.objects.len())
                .filter(|id| *id != doc.root)
                .collect();

            let op = match rng.abaixo(5) {
                0 if !com_props.is_empty() => {
                    let (id, p) = com_props[rng.abaixo(com_props.len())];
                    let alvo = id_para_ref(&doc, id);
                    EditOp::SetProperty {
                        obj: alvo,
                        name: doc.objeto(id).props[p].name.clone(),
                        value: VALORES[rng.abaixo(VALORES.len())].to_string(),
                    }
                }
                2 if !doc.objects.is_empty() => {
                    // T25: cria propriedade nova (nome ausente no objeto).
                    let id = rng.abaixo(doc.objects.len());
                    let alvo = id_para_ref(&doc, id);
                    EditOp::SetProperty {
                        obj: alvo,
                        name: format!("propriedadeNova{}", rng.abaixo(100)),
                        value: VALORES[rng.abaixo(VALORES.len())].to_string(),
                    }
                }
                1 if !com_props.is_empty() => {
                    let (id, p) = com_props[rng.abaixo(com_props.len())];
                    let alvo = id_para_ref(&doc, id);
                    EditOp::RemoveProperty {
                        obj: alvo,
                        name: doc.objeto(id).props[p].name.clone(),
                    }
                }
                3 if !apagaveis.is_empty() => {
                    let id = apagaveis[rng.abaixo(apagaveis.len())];
                    EditOp::DeleteObject {
                        obj: id_para_ref(&doc, id),
                    }
                }
                _ => {
                    let pai = rng.abaixo(doc.objects.len());
                    let max = doc.objeto(pai).children.len();
                    let id_novo = qml_source::proximo_id(&doc, tipo_base);
                    EditOp::InsertObject {
                        parent: id_para_ref(&doc, pai),
                        index: rng.abaixo(max + 1),
                        snippet: molde.replace("${id}", &id_novo),
                    }
                }
            };
            eprintln!("{} passo {passo}: {op:?}", arquivo.display());
            // Recusa graciosa (contêiner de uma linha): pula, sem contar.
            let patch = match qml_source::apply(&doc, &op) {
                Ok(patch) => patch,
                Err(qml_source::Error::TrechoInvalido) => {
                    pulos += 1;
                    continue;
                }
                Err(outro) => panic!("operação do corpus aplica: {outro:?}"),
            };
            let novo = patch.aplicar(&atual).expect("patch aplica");
            confere_invariante(
                &atual,
                &novo,
                patch.trecho.start,
                patch.trecho.start + patch.novo.len(),
                patch.trecho.end,
            );
            let de_volta = patch.inverso().aplicar(&novo).expect("inverso aplica");
            assert_eq!(de_volta, atual, "desfazer devolve o original");
            total_ops += 1;
            atual = novo;
        }
    }

    println!(
        "corpus: {} arquivos, {ok_parse} parse ok, {total_ops} ops com invariante+desfazer, {pulos} recusas, {} falhas",
        arquivos.len(),
        falhas_parse.len(),
    );
    assert!(
        falhas_parse.is_empty(),
        "falhas de parse:\n{}",
        falhas_parse.join("\n")
    );
}

/// `id:` quando existe, senão o caminho da raiz até o objeto.
fn id_para_ref(doc: &qml_source::QmlDocument, id: usize) -> ObjectRef {
    if let Some(nome) = doc.objeto(id).id.clone() {
        return ObjectRef::Id(nome);
    }
    // Sobe pelos pais até a raiz (custo ok para o corpus).
    let mut caminho = vec![id];
    loop {
        let atual = *caminho.last().expect("não vazio");
        if atual == doc.root {
            break;
        }
        let pai = (0..doc.objects.len())
            .find(|p| doc.objeto(*p).children.contains(&atual))
            .expect("todo objeto tem pai");
        caminho.push(pai);
    }
    caminho.pop(); // tira a raiz
    let mut indices = Vec::new();
    let mut pai = doc.root;
    for filho in caminho.iter().rev() {
        let pos = doc
            .objeto(pai)
            .children
            .iter()
            .position(|c| c == filho)
            .expect("filho do pai");
        indices.push(pos);
        pai = *filho;
    }
    ObjectRef::Path(indices)
}

/// Linha e coluna do primeiro problema (para o relatório).
fn primeira_linha_erro_ou_zero(arquivo: &Path, texto: &str) -> (usize, usize) {
    match qml_source::parse(arquivo, texto) {
        Ok(_) => (0, 0),
        Err(qml_source::Error::Sintaxe { line, column }) => (line, column),
        Err(_) => (0, 0),
    }
}
