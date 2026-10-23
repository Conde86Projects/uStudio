//! Dados da consulta para a página QML (#10 prototipou, #11 oficializou).
//!
//! A consulta retorna um hexagrama e uma página o exibe; páginas,
//! botões e funções só exibem, interagem e navegam (D4 do mapa).
//! Pertence ao contexto do app de consulta (D1/D4), fora do motor.

use std::path::Path;

mod bridge;

/// Linha do hexagrama, da base ao topo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linha {
    Yin,
    Yang,
}

/// Um hexagrama do dataset (`consulta/hexagramas.toml`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hexagrama {
    pub numero: i32,
    pub nome: String,
    pub original: String,
    pub julgamento: String,
    pub linhas: Vec<Linha>,
}

/// Carrega o dataset (`[[hexagrama]]` com `numero`, `nome`, `original`,
/// `julgamento`, `linhas` de 6 e `imagem`).
pub fn carregar(caminho: &Path) -> Result<Vec<Hexagrama>, String> {
    let texto =
        std::fs::read_to_string(caminho).map_err(|e| format!("ler {}: {e}", caminho.display()))?;
    let valor: toml::Value = toml::from_str(&texto).map_err(|e| format!("parse: {e}"))?;
    let entradas = valor
        .get("hexagrama")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "sem [[hexagrama]]".to_string())?;
    entradas.iter().map(ler_hexagrama).collect()
}

fn campo_texto(e: &toml::Value, chave: &str) -> Result<String, String> {
    e.get(chave)
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| format!("sem `{chave}`"))
}

/// Uma entrada `[[hexagrama]]` vira `Hexagrama` (6 linhas yin/yang).
fn ler_hexagrama(e: &toml::Value) -> Result<Hexagrama, String> {
    let numero = e
        .get("numero")
        .and_then(|v| v.as_integer())
        .ok_or_else(|| "sem `numero`".to_string())? as i32;
    let linhas = e
        .get("linhas")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "sem `linhas`".to_string())?;
    if linhas.len() != 6 {
        return Err(format!("hexagrama {numero}: 6 linhas, não {}", linhas.len()));
    }
    let mut convertidas = Vec::with_capacity(6);
    for linha in linhas {
        match linha.as_str() {
            Some("yin") => convertidas.push(Linha::Yin),
            Some("yang") => convertidas.push(Linha::Yang),
            outra => return Err(format!("hexagrama {numero}: linha inválida: {outra:?}")),
        }
    }
    Ok(Hexagrama {
        numero,
        nome: campo_texto(e, "nome")?,
        original: campo_texto(e, "original")?,
        julgamento: campo_texto(e, "julgamento")?,
        linhas: convertidas,
    })
}

/// Hexagrama pelo número (1–64), ou `None` fora da faixa/ausente.
pub fn consultar(lista: &[Hexagrama], numero: i32) -> Option<&Hexagrama> {
    lista.iter().find(|h| h.numero == numero)
}

/// Protocolo da ponte (`"ok|nome|original|julgamento|yin,yang,…"`,
/// linhas da base ao topo).
pub fn protocolo(h: &Hexagrama) -> String {
    let linhas = h
        .linhas
        .iter()
        .map(|l| match l {
            Linha::Yin => "yin",
            Linha::Yang => "yang",
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("ok|{}|{}|{}|{linhas}", h.nome, h.original, h.julgamento)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dataset() -> Vec<Hexagrama> {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        carregar(&base.join("../../consulta/hexagramas.toml")).expect("dataset lê")
    }

    /// O dataset real carrega com 64 entradas ordenadas.
    #[test]
    fn carrega_64() {
        let lista = dataset();
        assert_eq!(lista.len(), 64);
        assert!(lista.windows(2).all(|w| w[0].numero + 1 == w[1].numero));
    }

    /// Consulta devolve o hexagrama certo com as 6 linhas.
    #[test]
    fn consulta_1_e_64() {
        let lista = dataset();
        let um = consultar(&lista, 1).expect("hexagrama 1");
        assert_eq!(um.nome, "O Criativo");
        assert!(um.julgamento.contains("firme"));
        assert_eq!(um.linhas, vec![Linha::Yang; 6]);
        let ultimo = consultar(&lista, 64).expect("hexagrama 64");
        assert_eq!(ultimo.nome, "Inconcluído");
        assert!(ultimo.julgamento.contains("raposa"));
    }

    /// Todo hexagrama gera protocolo parseável pela página (a arte deriva daqui).
    #[test]
    fn protocolo_64_parseavel() {
        let lista = dataset();
        assert_eq!(lista.len(), 64);
        for h in &lista {
            let p = protocolo(h).split('|').map(str::to_string).collect::<Vec<_>>();
            assert_eq!(p.len(), 5, "5 campos: {}", h.numero);
            assert_eq!(p[0], "ok");
            assert_eq!(p[1], h.nome);
            let linhas = p[4].split(',').collect::<Vec<_>>();
            assert_eq!(linhas.len(), 6, "6 linhas: {}", h.numero);
            assert!(
                linhas.iter().all(|l| *l == "yin" || *l == "yang"),
                "yin/yang: {}",
                h.numero
            );
        }
    }

    /// Fora da faixa não há hexagrama.
    #[test]
    fn consulta_invalida() {
        let lista = dataset();
        assert!(consultar(&lista, 0).is_none());
        assert!(consultar(&lista, 65).is_none());
    }

    /// Protocolo da ponte no formato que a página QML parseia.
    #[test]
    fn protocolo_formato() {
        let lista = dataset();
        let h = consultar(&lista, 1).expect("hexagrama 1");
        let p = protocolo(h).split('|').map(str::to_string).collect::<Vec<_>>();
        assert_eq!(p[0], "ok");
        assert_eq!(p[1], "O Criativo");
        assert_eq!(p[4], "yang,yang,yang,yang,yang,yang");
    }
}
