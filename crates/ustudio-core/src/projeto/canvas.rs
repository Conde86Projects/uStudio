//! O `.ustudio/canvas.json`: onde cada caixa de página fica no Storyboard.


/// Posição da caixa de uma página no Storyboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PosicaoCaixa {
    /// Coluna em px (inteiro ≥ 0, como o `moverPara` do QML).
    pub x: i64,
    /// Linha em px (inteiro ≥ 0).
    pub y: i64,
}

impl PosicaoCaixa {
    /// Ancora em zero, como o `moverPara` do Storyboard.
    #[must_use]
    pub fn ancorada(x: i64, y: i64) -> Self {
        Self {
            x: x.max(0),
            y: y.max(0),
        }
    }
}

/// Nome de página válido para o canvas: termina em `.qml`, base não
/// vazia, sem pastas nem caracteres que quebram JSON/chave/ponte. Segue
/// o que `listar_qml` aceita (qualquer nome de arquivo `.qml`), não a
/// regra estrita de criação de páginas.
pub(super) fn pagina_canvas_valida(nome: &str) -> bool {
    nome.ends_with(".qml")
        && nome
            .strip_suffix(".qml")
            .is_some_and(|b| !b.is_empty() && !b.contains(['/', '\\', '"', ':', '|', '\n']))
}

/// Lê `.ustudio/canvas.json` (`{"posicoes": {"A.qml": {"x": 1, "y": 2}}}`).
/// Ausente ou inválido: fila padrão (vazio), sem erro. Negativo ancora
/// em zero; chave fora do formato de página é ignorada; com páginas
/// listadas, entradas órfãs são podadas (a apagada some ao reabrir).
pub fn ler_canvas(raiz: &std::path::Path) -> Vec<(String, PosicaoCaixa)> {
    let texto = match std::fs::read_to_string(raiz.join(".ustudio/canvas.json")) {
        Ok(texto) => texto,
        Err(_) => return Vec::new(),
    };
    let valor: serde_json::Value = match serde_json::from_str(&texto) {
        Ok(valor) => valor,
        Err(_) => return Vec::new(),
    };
    let mut saidas: Vec<(String, PosicaoCaixa)> = valor
        .get("posicoes")
        .and_then(|p| p.as_object())
        .map(|mapa| {
            mapa.iter()
                .filter(|(nome, _)| pagina_canvas_valida(nome))
                .map(|(nome, ponto)| {
                    let x = ponto.get("x").and_then(serde_json::Value::as_i64).unwrap_or(0);
                    let y = ponto.get("y").and_then(serde_json::Value::as_i64).unwrap_or(0);
                    (nome.clone(), PosicaoCaixa::ancorada(x, y))
                })
                .collect()
        })
        .unwrap_or_default();
    // Poda as órfãs sem tocar no arquivo (a próxima guarda reescreve).
    let paginas: Vec<String> = super::paginas_em(&super::raiz_qml(raiz)).into_iter().map(|(n, _)| n).collect();
    if !paginas.is_empty() {
        saidas.retain(|(pagina, _)| paginas.iter().any(|p| p == pagina));
    }
    saidas.sort_by(|a, b| a.0.cmp(&b.0));
    saidas
}

/// Grava `.ustudio/canvas.json` ordenado por página, com clamp ≥ 0.
/// Idêntico ao salvo: não reescreve o arquivo (devolve `false`). Nome
/// fora do formato de página recusa sem gravar.
pub fn gravar_canvas(
    raiz: &std::path::Path,
    posicoes: &[(String, PosicaoCaixa)],
) -> Result<bool, String> {
    for (nome, _) in posicoes {
        if !pagina_canvas_valida(nome) {
            return Err(format!("página inválida para o canvas: {nome}"));
        }
    }
    // Última ocorrência vence; coordenadas ancoradas no construtor.
    let mut mapa = std::collections::BTreeMap::new();
    for (nome, ponto) in posicoes {
        let ponto = PosicaoCaixa::ancorada(ponto.x, ponto.y);
        mapa.insert(nome.clone(), serde_json::json!({"x": ponto.x, "y": ponto.y}));
    }
    let texto = format!(
        "{{\n  \"posicoes\": {}\n}}\n",
        serde_json::to_string_pretty(&mapa).map_err(|e| format!("serializar canvas: {e}"))?
    );
    let caminho = raiz.join(".ustudio/canvas.json");
    if std::fs::read_to_string(&caminho).map(|atual| atual == texto).unwrap_or(false) {
        return Ok(false);
    }
    if let Some(pai) = caminho.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("criar .ustudio: {e}"))?;
    }
    std::fs::write(&caminho, &texto).map_err(|e| format!("gravar canvas.json: {e}"))?;
    Ok(true)
}
