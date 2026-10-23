//! Contrato do dataset de hexagramas (`consulta/hexagramas.toml`).
//!
//! Valida o esquema sem acoplar o motor ao contexto do app de consulta
//! (D1/D4): cada entrada tem número único de 1 a 64, nome e julgamento
//! não vazios e 6 linhas `yin`/`yang` da base ao topo. Vale para a
//! amostragem inicial e continua valendo quando o arquivo tiver as 64.

use std::collections::HashSet;
use std::path::PathBuf;

/// Carrega o dataset a partir do checkout (caminho relativo ao crate).
fn carregar() -> Vec<toml::Value> {
    let caminho: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "consulta", "hexagramas.toml"]
        .iter()
        .collect();
    let texto = std::fs::read_to_string(&caminho).expect("dataset legível");
    let valor: toml::Value = toml::from_str(&texto).expect("dataset parseia");
    valor
        .get("hexagrama")
        .and_then(|v| v.as_array())
        .cloned()
        .expect("dataset tem [[hexagrama]]")
}

/// Amostragem inicial válida e ordenada por número.
#[test]
fn esquema_valido() {
    let entradas = carregar();
    assert!(!entradas.is_empty(), "amostragem não vazia");
    let mut numeros = HashSet::new();
    let mut anterior = 0;
    for e in &entradas {
        let numero = e
            .get("numero")
            .and_then(|v| v.as_integer())
            .expect("numero inteiro");
        assert!((1..=64).contains(&numero), "numero 1–64: {numero}");
        assert!(numeros.insert(numero), "numero único: {numero}");
        assert!(numero > anterior, "ordem crescente: {numero}");
        anterior = numero;
        for campo in ["nome", "original", "julgamento"] {
            let texto = e
                .get(campo)
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("campo texto ausente: {campo}"));
            assert!(!texto.trim().is_empty(), "{campo} não vazio");
        }
        let linhas = e
            .get("linhas")
            .and_then(|v| v.as_array())
            .expect("6 linhas");
        assert_eq!(linhas.len(), 6, "seis linhas da base ao topo");
        for linha in linhas {
            let linha = linha.as_str().expect("linha é texto");
            assert!(
                linha == "yin" || linha == "yang",
                "linha yin/yang: {linha}"
            );
        }
        e.get("imagem").expect("campo imagem presente");
    }
}

/// Hexagramas 1 e 2 conferem com a tradição (seis yang / seis yin).
#[test]
fn amostra_inicial_confere() {
    let entradas = carregar();
    let primeiro = &entradas[0];
    assert_eq!(
        primeiro.get("numero").and_then(|v| v.as_integer()),
        Some(1)
    );
    assert_eq!(
        primeiro
            .get("linhas")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|i| i.as_str()).collect::<Vec<_>>()),
        Some(vec!["yang"; 6])
    );
    let segundo = &entradas[1];
    assert_eq!(
        segundo.get("numero").and_then(|v| v.as_integer()),
        Some(2)
    );
    assert_eq!(
        segundo
            .get("linhas")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|i| i.as_str()).collect::<Vec<_>>()),
        Some(vec!["yin"; 6])
    );
}
