//! Console (T6): cauda do log em tempo real e a resolução
//! `arquivo:linha → objeto` do fluxo 9.
//!
//! O clique não adivinha: `extrair_referencia` tira `Arq.qml:linha` do texto,
//! `ir_para` valida contra `qml/pages`, abre a página se preciso e devolve a
//! chave que o canvas seleciona (`codigo_objeto` = objeto mais interno).

use std::path::Path;

// O convidado por SSH mora no núcleo (a CLI usa o mesmo código).
pub use ustudio_core::convidado::{executar_no_convidado, instalar_click_em, log_convidado_em, normalizar_n, INSTALAR_REMOTO, TETO_LEITURA};


/// Tira `Arq.qml:linha` da linha de log (`None` = sem referência).
///
/// Vale o exemplo do fluxo 9:
/// `qml/pages/LoginPage.qml:15: ReferenceError: Theme is not defined`
/// → `("LoginPage.qml", 15)`.
pub fn extrair_referencia(texto: &str) -> Option<(String, usize)> {
    let fim = texto.find(".qml:")? + ".qml".len();
    let antes = &texto[..fim];
    let inicio = antes
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || "_-.".contains(c)))
        .map(|i| i + 1)
        .unwrap_or(0);
    let arquivo = &antes[inicio..];
    if arquivo.strip_suffix(".qml").is_none_or(str::is_empty) {
        return None;
    }
    let depois = &texto[fim..];
    let (_, digitos) = depois.split_once(':').unwrap_or(("", ""));
    let fim_num = digitos
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digitos.len());
    if fim_num == 0 {
        return None;
    }
    let linha: usize = digitos[..fim_num].parse().ok()?;
    if linha == 0 {
        return None;
    }
    let base = arquivo.rsplit('/').next().unwrap_or(arquivo).to_string();
    Some((base, linha))
}

/// Arquivo do histórico do Shell (`~/.config/ustudio/shell-historico`).
pub fn caminho_historico() -> Result<std::path::PathBuf, String> {
    let casa = std::env::var("HOME").map_err(|_| "sem pasta HOME".to_string())?;
    Ok(std::path::PathBuf::from(casa)
        .join(".config")
        .join("ustudio")
        .join("shell-historico"))
}

/// Guarda no histórico (sem repetir o último; máx 50; ignora vazio).
pub fn tocar_historico_em(arquivo: &std::path::Path, comando: &str) -> Vec<String> {
    // Uma linha por comando: quebra no meio viraria duas entradas.
    let comando = comando.trim().replace(['\n', '\r'], " ");
    let comando = comando.as_str();
    let mut hist = ler_historico_em(arquivo);
    if !comando.is_empty() && hist.first().map(String::as_str) != Some(comando) {
        hist.insert(0, comando.to_string());
        hist.truncate(50);
        if let Some(pai) = arquivo.parent() {
            let _ = std::fs::create_dir_all(pai);
        }
        let _ = crate::sessao::gravar_atomico(arquivo, &hist.join("\n"));
    }
    hist
}

/// Lê o histórico (mais novos primeiro; `[]` sem arquivo).
pub fn ler_historico_em(arquivo: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(arquivo)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// Últimas `n` linhas do arquivo (tudo, quando tem menos).
///
/// Lê da cauda com janela deslizante (64 KiB, quadruplica até cobrir `n`
/// linhas): tempo e memória limitados pelo pedido, não pelo arquivo —
/// o poll de 1 s do Console não degrada com logs longos.
///
/// # Erros
///
/// Arquivo ilegível.
pub fn ler_cauda(caminho: &Path, n: usize) -> Result<Vec<String>, String> {
    use std::io::{Read, Seek, SeekFrom};
    let n = n.max(1);
    let tamanho = std::fs::metadata(caminho)
        .map_err(|e| format!("ler log: {e}"))?
        .len();
    let mut janela: u64 = 65536;
    loop {
        let parcial = tamanho > janela;
        let texto = if parcial {
            let mut f = std::fs::File::open(caminho).map_err(|e| format!("ler log: {e}"))?;
            f.seek(SeekFrom::End(-(janela as i64)))
                .map_err(|e| format!("ler log: {e}"))?;
            let mut buf = vec![0u8; janela as usize];
            f.read_exact(&mut buf)
                .map_err(|e| format!("ler log: {e}"))?;
            // O corte pode partir um char multi-byte: só afeta a primeira
            // linha, que é descartada abaixo por estar incompleta.
            String::from_utf8_lossy(&buf).into_owned()
        } else {
            std::fs::read_to_string(caminho).map_err(|e| format!("ler log: {e}"))?
        };
        let mut linhas: Vec<&str> = texto.lines().collect();
        if parcial {
            linhas.remove(0);
        }
        if linhas.len() >= n || !parcial {
            let corte = linhas.len().saturating_sub(n);
            return Ok(linhas[corte..].iter().map(|l| l.to_string()).collect());
        }
        janela = janela.saturating_mul(4);
    }
}

/// Resolve `pagina:linha` no objeto e abre a página se preciso (fluxo 9).
/// Devolve a chave (`us:Arq.qml#n`) para o canvas selecionar.
///
/// # Erros
///
/// Página fora de `qml/pages`, linha inválida, sessão ausente ou sem objeto.
pub fn ir_para(pagina: &str, linha: usize) -> Result<String, String> {
    if linha == 0 {
        return Err("linha inválida: 0".to_string());
    }
    if !pagina.ends_with(".qml") || pagina.contains(['/', '\\', '"', ':']) {
        return Err(format!("página inválida: {pagina}"));
    }
    let (origem, aberta) = {
        let guarda = crate::stage::PRONTO
            .get()
            .ok_or("sessão de edição ausente")?;
        let estado = guarda.lock().map_err(|_| "ponte ocupada")?;
        (estado.origem.clone(), estado.pagina.clone())
    };
    let raiz = origem
        .parent()
        .map(std::path::Path::to_path_buf)
        .ok_or("sem raiz do projeto")?;
    let projeto = crate::projeto::abrir(&raiz).map_err(|e| format!("abrir: {e}"))?;
    if !projeto.paginas.iter().any(|p| p == pagina) {
        return Err(format!("página fora de qml/pages: {pagina}"));
    }
    if !aberta.ends_with(pagina) {
        crate::stage::abrir_pagina(&format!("qml/pages/{pagina}"))?;
    }
    crate::stage::codigo_objeto(linha)
}

/// Copia recursiva para os testes (T6 e cadeia M6.4 compartilham; fora dos
/// testes não há chamador).
#[cfg(test)]
pub(crate) fn copiar_dir(origem: &Path, destino: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destino)?;
    for entrada in std::fs::read_dir(origem)? {
        let caminho = entrada?.path();
        let alvo = destino.join(caminho.file_name().expect("nome"));
        if caminho.is_dir() {
            copiar_dir(&caminho, &alvo)?;
        } else {
            std::fs::copy(&caminho, &alvo)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;

    /// M8.1: histórico sem repeteco do último, teto de 50, ignora vazio.
    #[test]
    fn shell_historico_sem_repeteco() {
        let base = std::env::temp_dir().join(format!("ustudio-t6-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("pasta");
        let arq = base.join("hist");
        super::tocar_historico_em(&arq, "ls /");
        super::tocar_historico_em(&arq, "ls /");
        super::tocar_historico_em(&arq, "  ");
        super::tocar_historico_em(&arq, "uname -a");
        let hist = super::ler_historico_em(&arq);
        assert_eq!(hist, vec!["uname -a".to_string(), "ls /".to_string()]);
        for i in 0..60 {
            super::tocar_historico_em(&arq, &format!("cmd {i}"));
        }
        assert_eq!(super::ler_historico_em(&arq).len(), 50);
        let hist = super::tocar_historico_em(&arq, "echo a\necho b");
        assert_eq!(hist[0], "echo a echo b", "quebra de linha vira espaço");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T6: o exemplo do fluxo 9 resolve; ruído não.
    #[test]
    fn extrair_referencia_fluxo9() {
        let exemplo = "qml/pages/LoginPage.qml:15: ReferenceError: Theme is not defined";
        assert_eq!(
            extrair_referencia(exemplo),
            Some(("LoginPage.qml".to_string(), 15))
        );
        assert_eq!(
            extrair_referencia("erro em Main.qml:3: algo"),
            Some(("Main.qml".to_string(), 3))
        );
        assert_eq!(
            extrair_referencia("file:///a/b/Codigo.qml:42: x"),
            Some(("Codigo.qml".to_string(), 42))
        );
        for ruido in [
            "sem referência aqui",
            "LoginPage.qml sem linha",
            "LoginPage.qml:0: zero",
            "LoginPage.qml:: sem número",
            ".qml:5: sem nome",
        ] {
            assert_eq!(extrair_referencia(ruido), None, "{ruido}");
        }
    }

    /// Copia a `qml` da amostra para pasta temporária (o teste nunca escreve
    /// na amostra real: outro teste pode estar copiando ela em paralelo).
    fn copia_amostra_t6(nome: &str) -> PathBuf {
        let base = std::env::temp_dir().join(nome);
        let _ = std::fs::remove_dir_all(&base);
        let fonte =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra");
        copiar_dir(&fonte, &base).expect("copia a amostra");
        base.join("qml")
    }

    /// T6: `ir_para` resolve na página aberta, troca sozinho e recusa o resto.
    #[test]
    fn ir_para_resolve_e_troca() {
        let _guarda = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let origem = copia_amostra_t6("ustudio-t6-origem");
        if crate::stage::PRONTO.get().is_none() {
            crate::stage::preparar(&origem, "qml/pages/LoginPage.qml").expect("prepara");
        } else {
            crate::stage::trocar_origem(&origem, "qml/pages/LoginPage.qml").expect("volta");
        }
        // Linha 31 = `color:` dentro do `enterButton` (o exemplo do fluxo 9
        // com a linha 15 é de uma versão antiga do arquivo).
        let chave = ir_para("LoginPage.qml", 31).expect("resolve");
        assert!(chave.starts_with("us:LoginPage.qml#"), "{chave}");
        let rotulo = crate::stage::descrever_chave(&chave).unwrap_or_default();
        assert!(rotulo.contains("enterButton"), "{rotulo} <- {chave}");
        assert!(crate::stage::criar("Outra.qml").starts_with("ok|"));
        let chave2 = ir_para("Outra.qml", 5).expect("outra");
        assert!(chave2.starts_with("us:Outra.qml#"), "{chave2}");
        assert!(crate::stage::apagar("Outra.qml").starts_with("ok|"));
        let chave3 = ir_para("LoginPage.qml", 31).expect("volta");
        assert!(chave3.starts_with("us:LoginPage.qml#"), "{chave3}");
        ir_para("LoginPage.qml", 0).expect_err("linha zero");
        ir_para("../fora.qml", 1).expect_err("fora");
        ir_para("Fantasma.qml", 1).expect_err("fora do registro");
        let _ = std::fs::remove_dir_all(origem.parent().expect("base"));
    }

    /// M10.1: 50k linhas com orçamento (trava throughput + memória).
    #[test]
    fn ler_cauda_50k_orcamento() {
        let base = std::env::temp_dir().join(format!("ustudio-t6-50k-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("base");
        let arq = base.join("carga.log");
        let mut texto = String::new();
        for i in 0..50_000 {
            use std::fmt::Write as _;
            writeln!(
                texto,
                "2026-10-25T12:00:00 INFO [fluxo{}] linha {i} xxxxxxxxxxxxxxxxxxxx",
                i % 7
            )
            .expect("linha");
        }
        std::fs::write(&arq, &texto).expect("log");
        let antes = std::time::Instant::now();
        let cauda = super::ler_cauda(&arq, 200).expect("corta 50k");
        let gasto = antes.elapsed();
        assert_eq!(cauda.len(), 200, "tamanho");
        assert!(
            cauda[199].contains("linha 49999"),
            "última: {:?}",
            cauda[199]
        );
        assert!(cauda[0].contains("linha 49800"), "primeira: {:?}", cauda[0]);
        assert!(
            gasto.as_millis() < 100,
            "orçamento 100ms estourado (15x sobre os 6,6ms medidos): {gasto:?}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T6: cauda corta por baixo; arquivo ausente explica.
    #[test]
    fn ler_cauda_corta() {
        let base = std::env::temp_dir().join("ustudio-t6-cauda");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("base");
        let arq = base.join("saida.log");
        std::fs::write(&arq, "um\ndois\ntrês\n").expect("log");
        assert_eq!(ler_cauda(&arq, 2).expect("corta"), vec!["dois".to_string(), "três".to_string()]);
        assert_eq!(ler_cauda(&arq, 99).expect("tudo").len(), 3);
        ler_cauda(&base.join("sem.log"), 10).expect_err("ausente");
        let _ = std::fs::remove_dir_all(&base);
    }
}
