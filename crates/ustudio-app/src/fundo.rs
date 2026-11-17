//! Trabalhos lentos em segundo plano (SSH, desligar a VM, `docker info`): a
//! janela não espera. O QML pede (`pedir`) e consulta (`resultado`) a cada
//! 100 ms; cada tipo roda um por vez.

/// Trabalhos por tipo: `None` roda, `Some` espera ser lido.
static TRABALHOS: std::sync::Mutex<Vec<(String, Option<String>)>> = std::sync::Mutex::new(Vec::new());

/// Roda `trabalho` numa thread (`"ocupado"` se o tipo já roda). Pânico no
/// trabalho vira `"erro: …"`: o tipo não fica preso como ocupado.
pub fn pedir(tipo: &str, trabalho: impl FnOnce() -> String + Send + 'static) -> &'static str {
    let Ok(mut lista) = TRABALHOS.lock() else {
        return "erro: trabalhos indisponíveis";
    };
    match lista.iter_mut().find(|(t, _)| t == tipo) {
        Some((_, None)) => return "ocupado",
        Some((_, pronto)) => *pronto = None,
        None => lista.push((tipo.to_string(), None)),
    }
    drop(lista);
    let tipo = tipo.to_string();
    std::thread::spawn(move || {
        let mut resposta = std::panic::catch_unwind(std::panic::AssertUnwindSafe(trabalho))
            .unwrap_or_else(|_| "erro: o trabalho falhou".to_string());
        // `""` quer dizer "ainda roda" para quem consulta: resposta vazia vira "ok|".
        if resposta.is_empty() {
            resposta = "ok|".to_string();
        }
        if let Ok(mut lista) = TRABALHOS.lock() {
            if let Some((_, pronto)) = lista.iter_mut().find(|(t, _)| *t == tipo) {
                *pronto = Some(resposta);
            }
        }
    });
    "ok"
}

/// Entrega a resposta pronta do tipo (uma vez); `""` se ainda roda.
pub fn resultado(tipo: &str) -> String {
    let Ok(mut lista) = TRABALHOS.lock() else {
        return String::new();
    };
    // Lido, o tipo sai da lista: `None` na lista só pode significar "roda".
    match lista.iter().position(|(t, pronto)| t == tipo && pronto.is_some()) {
        Some(i) => lista.remove(i).1.unwrap_or_default(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    /// O tipo ocupado recusa o segundo pedido, a resposta sai uma vez só e
    /// um pânico no trabalho não deixa o tipo preso.
    #[test]
    fn trabalho_em_fundo_recusa_duplo_entrega_uma_vez_e_sobrevive_a_panico() {
        let (solta, espera) = std::sync::mpsc::channel::<()>();
        assert_eq!(super::pedir("teste-fundo", move || {
            let _ = espera.recv();
            "ok|pronto".to_string()
        }), "ok");
        assert_eq!(super::resultado("teste-fundo"), "", "ainda roda");
        assert_eq!(super::pedir("teste-fundo", || "x".to_string()), "ocupado");
        solta.send(()).expect("solta");
        assert_eq!(esperar("teste-fundo"), "ok|pronto");
        assert_eq!(super::resultado("teste-fundo"), "", "uma vez só");
        assert_eq!(super::pedir("teste-vazio", String::new), "ok");
        assert_eq!(esperar("teste-vazio"), "ok|", "resposta vazia não some");
        assert_eq!(super::pedir("teste-panico", || panic!("boom")), "ok");
        assert!(esperar("teste-panico").starts_with("erro: "));
        assert_eq!(super::pedir("teste-panico", || "de novo".to_string()), "ok", "livre depois do pânico");
        assert_eq!(esperar("teste-panico"), "de novo");
    }

    fn esperar(tipo: &str) -> String {
        for _ in 0..100 {
            let r = super::resultado(tipo);
            if !r.is_empty() {
                return r;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        String::new()
    }
}
