//! Imagem do dispositivo: download com `curl`, verificação e descompressão
//! do `.xz`, instalação local e estado da descarga.

use super::*;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

/// URL do CI da UBports por canal.
pub fn url_imagem(canal: &str) -> Result<String, String> {
    const BASE: &str = "https://ci.ubports.com/job/ubuntu-touch-rootfs/job";
    const ARQ: &str = "lastSuccessfulBuild/artifact/ubuntu-touch-pdk-img-amd64.raw.xz";
    match canal {
        // O `main` parou de gerar a imagem PDK; a estável 24.04-1.x gera.
        "noble" => Ok(format!("{BASE}/ubports%252F24.04-1.x/{ARQ}")),
        "focal" => Err("a UBports não publica mais a imagem PDK do 20.04 (focal) no CI: \
                        use o 24.04"
            .to_string()),
        _ => Err(format!("canal desconhecido (noble|focal): {canal}")),
    }
}

/// Percentual concluído (0 sem total; satura em 100).
pub fn pct(feitos: u64, total: Option<u64>) -> u8 {
    match total {
        Some(t) if t > 0 => ((feitos.saturating_mul(100) / t).min(100)) as u8,
        _ => 0,
    }
}

/// Tamanho remoto via `Content-Length` (`None` sem cabeçalho).
pub fn tamanho_remoto(url: &str) -> Option<u64> {
    let saida = std::process::Command::new("curl")
        .args(["-sSI", "--max-time", "15", url])
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    let texto = String::from_utf8_lossy(&saida.stdout);
    texto.lines().find_map(|l| {
        let (_, valor) = l.split_once(':')?;
        if valor.trim().is_empty() || !l.to_ascii_lowercase().starts_with("content-length") {
            return None;
        }
        valor.trim().parse().ok()
    })
}

// shortcut: sem SHA-256 da imagem (o CI da UBports não publica um); só
// `unxz -t` confere a integridade e a confiança fica no HTTPS. Conferir o
// hash quando a UBports passar a publicá-lo.
/// Baixa com `curl` (retoma com `-C -`), relatando `(pct, bytes)`; devolve
/// os bytes finais. Falha de rede vira erro em português.
pub fn baixar_em(
    url: &str,
    destino: &Path,
    relatar: &mut dyn FnMut(u8, u64),
) -> Result<u64, String> {
    if let Some(pai) = destino.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("criar pasta: {e}"))?;
    }
    let total = tamanho_remoto(url);
    let mut filho = std::process::Command::new("curl")
        .args([
            "-L",
            "--proto",
            "=https,http,file",
            "--proto-redir",
            "=https",
            "--fail",
            "-sS",
            "-C",
            "-",
            // Sem teto total (a imagem tem 3,4 GB): só aborta se parar de andar.
            "--speed-limit",
            "102400",
            "--speed-time",
            "60",
            "-o",
            destino.to_str().ok_or("destino inválido")?,
            url,
        ])
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("baixar: sem curl ({e})"))?;
    loop {
        let bytes = std::fs::metadata(destino).map(|m| m.len()).unwrap_or(0);
        relatar(pct(bytes, total), bytes);
        match filho
            .try_wait()
            .map_err(|e| format!("baixar: esperar ({e})"))?
        {
            Some(saida) => {
                if !saida.success() {
                    let mut detalhe = String::new();
                    if let Some(saida) = filho.stderr {
                        use std::io::Read as _;
                        let _ = saida.take(512).read_to_string(&mut detalhe);
                    }
                    let detalhe = detalhe.trim().replace('\n', " ");
                    return Err(format!(
                        "baixar: curl falhou{}",
                        if detalhe.is_empty() {
                            String::new()
                        } else {
                            format!(" ({detalhe})")
                        }
                    ));
                }
                break;
            }
            None => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
    let bytes = std::fs::metadata(destino).map(|m| m.len()).unwrap_or(0);
    relatar(pct(bytes, total.or(Some(bytes))), bytes);
    Ok(bytes)
}

/// Verifica o `.xz` (`unxz -t`); devolve `"verificado (N MB)"`.
pub fn verificar_xz(caminho: &Path) -> Result<String, String> {
    let estado = std::process::Command::new("unxz")
        .arg("-t")
        .arg(caminho)
        .output()
        .map_err(|e| format!("verificar: sem unxz ({e})"))?;
    if !estado.status.success() {
        return Err(format!("verificar: {} não está íntegro", caminho.display()));
    }
    let mb = std::fs::metadata(caminho)
        .map(|m| m.len() / 1_048_576)
        .unwrap_or(0);
    Ok(format!("verificado ({mb} MB)"))
}

/// Mapeia bytes saídos no progresso da fase 2 (90→100; sem total, 90).
pub(super) fn pct_fase2(feitos: u64, total: u64) -> u8 {
    if total == 0 {
        return 90;
    }
    90 + (feitos.saturating_mul(10) / total).min(10) as u8
}

/// Total descomprimido pelo `xz --robot --list` (`None` sem `xz`/dado ruim).
pub(super) fn total_xz(origem: &Path) -> Option<u64> {
    let saida = std::process::Command::new("xz")
        .args(["--robot", "--list"])
        .arg(origem)
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    let texto = String::from_utf8_lossy(&saida.stdout);
    texto.lines().find_map(|linha| {
        let campos: Vec<&str> = linha.split('\t').collect();
        if campos.first() == Some(&"totals") {
            campos.get(4)?.parse().ok()
        } else {
            None
        }
    })
}

/// Descomprime com o `unxz` do sistema (binário injetável no `_em`).
pub fn descomprimir_xz(
    origem: &Path,
    destino: &Path,
    relatar: &mut dyn FnMut(u8),
) -> Result<String, String> {
    descomprimir_xz_em("unxz", origem, destino, relatar)
}

/// Descomprime o `.xz` para o `.raw` final, relatando o pct da fase 2.
/// Parcial sai de cena em qualquer falha; erro sempre em português.
pub fn descomprimir_xz_em(
    unxz_bin: &str,
    origem: &Path,
    destino: &Path,
    relatar: &mut dyn FnMut(u8),
) -> Result<String, String> {
    if !origem.is_file() {
        return Err(format!(
            "descomprimir: fonte ausente ({})",
            origem.display()
        ));
    }
    let parcial = destino.with_extension("raw.tmp");
    if let Some(pai) = parcial.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("descomprimir: criar pasta ({e})"))?;
    }
    let saida_tmp = std::fs::File::create(&parcial)
        .map_err(|e| format!("descomprimir: criar parcial ({e})"))?;
    relatar(90);
    let mut filho = std::process::Command::new(unxz_bin)
        .arg("-c")
        .arg(origem)
        .stdout(std::process::Stdio::from(saida_tmp))
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            let _ = std::fs::remove_file(&parcial);
            format!("descomprimir: sem {unxz_bin} ({e})")
        })?;
    let esperado = total_xz(origem);
    let codigo = loop {
        match filho
            .try_wait()
            .map_err(|e| format!("descomprimir: esperar ({e})"))?
        {
            Some(saida) => break saida,
            None => {
                if let Some(total) = esperado.filter(|t| *t > 0) {
                    let feito = std::fs::metadata(&parcial).map(|m| m.len()).unwrap_or(0);
                    relatar(pct_fase2(feito, total));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    };
    if !codigo.success() {
        let mut detalhe = String::new();
        if let Some(saida) = filho.stderr {
            use std::io::Read as _;
            let _ = saida.take(512).read_to_string(&mut detalhe);
        }
        let detalhe = detalhe.trim().replace('\n', " ");
        let _ = std::fs::remove_file(&parcial);
        if detalhe.is_empty() {
            let n = codigo.code().map_or("sinal".to_string(), |c| c.to_string());
            return Err(format!("descomprimir: unxz falhou (código {n})"));
        }
        return Err(format!("descomprimir: arquivo corrompido ({detalhe})"));
    }
    relatar(100);
    std::fs::rename(&parcial, destino).map_err(|e| {
        let _ = std::fs::remove_file(&parcial);
        format!("descomprimir: publicar final ({e})")
    })?;
    // Espaço de verdade no disco (o raw é esparso), o mesmo que a lista de imagens mostra.
    use std::os::unix::fs::MetadataExt;
    let gb = std::fs::metadata(destino).map(|m| m.blocks() * 512).unwrap_or(0) as f64 / 1_073_741_824.0;
    Ok(format!("pronta ({gb:.1} GB)"))
}

/// Arquivo do estado do fundo (`<pasta do canal>/descarga.estado`).
pub(super) fn arquivo_estado(imgs: &Path, canal: &str) -> std::path::PathBuf {
    pasta_canal(imgs, canal).join("descarga.estado")
}

/// Grava o estado (troca atômica: escreve e renomeia).
pub(super) fn gravar_estado(imgs: &Path, canal: &str, linha: &str) {
    let alvo = arquivo_estado(imgs, canal);
    if std::fs::create_dir_all(alvo.parent().expect("pasta")).is_err() {
        return;
    }
    let tmp = alvo.with_extension("estado.tmp");
    if std::fs::write(&tmp, linha).is_err() {
        return;
    }
    let _ = std::fs::rename(&tmp, &alvo);
}

/// Downloads em andamento (um por pasta de canal): a thread sai da lista ao acabar.
static DESCARGAS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Tira o download da lista ao fim da thread, até se ela entrar em pânico.
struct SaiDaLista(PathBuf);

impl Drop for SaiDaLista {
    fn drop(&mut self) {
        if let Ok(mut lista) = DESCARGAS.lock() {
            lista.retain(|p| *p != self.0);
        }
    }
}

/// Alguém está baixando este canal? Este processo (a lista em memória) ou outro programa
/// (a trava do arquivo `descarga.lock`, que cai sozinha se ele morrer). Quem espera o fim lê o
/// estado gravado em disco; se ninguém baixa mais e o estado não é final (o disco encheu e nem
/// o erro coube no arquivo), ninguém mais vai atualizá-lo.
#[must_use]
pub fn descarga_ativa(imgs: &Path, canal: &str) -> bool {
    let pasta = pasta_canal(imgs, canal);
    if DESCARGAS.lock().is_ok_and(|l| l.contains(&pasta)) {
        return true;
    }
    // Sem `create`: se o arquivo nunca existiu, ninguém baixou. Conseguir a trava aqui prova que
    // ninguém a segura, e ela volta ao fechar o arquivo, no fim da expressão.
    std::fs::OpenOptions::new()
        .write(true)
        .open(pasta.join("descarga.lock"))
        .is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

/// Só os testes: põe ou tira a marca de download em andamento.
#[cfg(test)]
pub(super) fn marcar_para_teste(pasta: &Path, ativa: bool) {
    let mut lista = DESCARGAS.lock().expect("trava");
    lista.retain(|p| p != pasta);
    if ativa {
        lista.push(pasta.to_path_buf());
    }
}

/// Começa o download em segundo plano; devolve o canal (o estado sai em
/// `<pasta do canal>/descarga.estado`). Chamar de novo é a nova tentativa.
pub fn baixar_iniciar_em(imgs: &Path, canal: &str, url: &str) -> Result<String, String> {
    if canal != "noble" && canal != "focal" {
        return Err(format!("canal desconhecido (noble|focal): {canal}"));
    }
    let destino = pasta_canal(imgs, canal).join("fonte.raw.xz");
    let url = url.to_string();
    let canal_id = canal.to_string();
    let imgs_base = imgs.to_path_buf();
    // Um download por canal: dois `curl` no mesmo arquivo o corrompem. Quem chega com um já
    // rodando só acompanha o estado dele. Checar e registrar numa trava só evita a corrida.
    let marca = pasta_canal(imgs, canal);
    if let Ok(mut lista) = DESCARGAS.lock() {
        if lista.contains(&marca) {
            return Ok(canal.to_string());
        }
        lista.push(marca.clone());
    }
    // Entre processos (a CLI e o app) a lista em memória não vale: a trava do arquivo vale. Quem
    // não consegue só acompanha o estado do outro. A trava cai sozinha quando o processo morre.
    let _ = std::fs::create_dir_all(pasta_canal(imgs, canal));
    let trava = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(pasta_canal(imgs, canal).join("descarga.lock"));
    // Só "ocupada" quer dizer que outro programa baixa. Outro erro (um disco de rede sem
    // trava, por exemplo) segue sem trava, como quando o arquivo nem abre.
    let trava = match trava.map(|f| (f.try_lock(), f)) {
        Ok((Ok(()), f)) => Some(f),
        Ok((Err(std::fs::TryLockError::WouldBlock), _)) => {
            if let Ok(mut lista) = DESCARGAS.lock() {
                lista.retain(|p| *p != marca);
            }
            return Ok(canal.to_string());
        }
        Ok((Err(_), _)) | Err(_) => None,
    };
    gravar_estado(&imgs_base, &canal_id, "0|iniciando…");
    std::thread::spawn(move || {
        let _sai = SaiDaLista(marca);
        let _trava = trava;
        let fundo = |p: u8, b: u64| {
            gravar_estado(&imgs_base, &canal_id, &format!("{p}|{} MB", b / 1_048_576));
        };
        let mut fundo = fundo;
        match baixar_em(&url, &destino, &mut fundo) {
            Ok(_) => match verificar_xz(&destino) {
                Ok(_) => {
                    gravar_estado(&imgs_base, &canal_id, "90|descomprimindo…");
                    let final_raw = pasta_canal(&imgs_base, &canal_id).join("base.raw");
                    let mut fase2 = |p: u8| {
                        gravar_estado(&imgs_base, &canal_id, &format!("{p}|descomprimindo…"));
                    };
                    match descomprimir_xz(&destino, &final_raw, &mut fase2) {
                        Ok(msg) => {
                            // O `.xz` (3,4 GB) só servia para baixar e descomprimir; guardado, é espaço perdido.
                            let _ = std::fs::remove_file(&destino);
                            gravar_estado(&imgs_base, &canal_id, &format!("ok|{msg}"));
                        }
                        Err(e) => gravar_estado(&imgs_base, &canal_id, &format!("erro: {e}")),
                    }
                }
                Err(e) => {
                    // Corrompido: apaga, senão a próxima tentativa só "retoma" o mesmo arquivo.
                    let _ = std::fs::remove_file(&destino);
                    gravar_estado(&imgs_base, &canal_id, &format!("erro: {e}"));
                }
            },
            Err(e) => gravar_estado(&imgs_base, &canal_id, &format!("erro: {e}")),
        }
    });
    Ok(canal.to_string())
}

/// Imagens baixadas (T4 Gerir imagens): `(canal, bytes)` de cada canal
/// com a base pronta, na ordem noble, focal.
pub fn imagens_em(imgs: &Path) -> Vec<(String, u64)> {
    ["noble", "focal"]
        .iter()
        .filter(|c| imagem_pronta(imgs, c))
        .map(|c| {
            // Espaço de verdade no disco: a imagem raw é esparsa (25 GB aparentes, ~6 GB gravados).
            use std::os::unix::fs::MetadataExt;
            let bytes = std::fs::read_dir(pasta_canal(imgs, c))
                .map(|ls| ls.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.blocks() * 512).sum())
                .unwrap_or(0);
            ((*c).to_string(), bytes)
        })
        .collect()
}

/// Recusa mexer na imagem que algum dispositivo usa: o disco dele (overlay)
/// é a diferença sobre essa base.
pub(super) fn imagem_livre(base: &Path, canal: &str) -> Result<(), String> {
    if canal != "noble" && canal != "focal" {
        return Err(format!("canal desconhecido (noble|focal): {canal}"));
    }
    let usam: Vec<String> = listar_em(base).into_iter().filter(|d| d.canal == canal).map(|d| d.nome).collect();
    if usam.is_empty() {
        Ok(())
    } else {
        Err(format!("a imagem {canal} é usada por {}: apague esses dispositivos antes", usam.join(", ")))
    }
}

/// Os dispositivos que usam a imagem do canal (vazio = ninguém: dá para apagá-la).
pub fn dispositivos_da_imagem(base: &Path, canal: &str) -> Vec<String> {
    listar_em(base).into_iter().filter(|d| d.canal == canal).map(|d| d.nome).collect()
}

/// Apaga a imagem do canal (a pasta inteira, com o estado do download).
pub fn apagar_imagem_em(base: &Path, imgs: &Path, canal: &str) -> Result<(), String> {
    imagem_livre(base, canal)?;
    std::fs::remove_dir_all(pasta_canal(imgs, canal)).map_err(|e| format!("apagar a imagem {canal}: {e}"))
}

/// Baixa de novo a versão atual do canal (mesmo caminho do primeiro download).
pub fn atualizar_imagem_em(base: &Path, imgs: &Path, canal: &str, url: &str) -> Result<String, String> {
    imagem_livre(base, canal)?;
    baixar_iniciar_em(imgs, canal, url)
}

/// Estado do download (`"pct|detalhe"`, `"ok|verificado…"`, `"erro: …"` ou
/// `""` quando nunca baixou). Lê o arquivo que o fundo grava.
pub fn estado_descarga(imgs: &Path, canal: &str) -> String {
    std::fs::read_to_string(arquivo_estado(imgs, canal))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Só os testes: põe uma imagem pronta na pasta (`<imgs>/<canal>/`, por
/// extensão). O app não instala imagem local: baixa com `baixar_iniciar_em`.
///
/// # Erros
///
/// Canal desconhecido, origem ausente ou cópia impossível.
#[cfg(test)]
pub fn instalar_imagem_em(imgs: &Path, canal: &str, origem: &Path) -> Result<PathBuf, String> {
    if canal != "noble" && canal != "focal" {
        return Err(format!("canal desconhecido (noble|focal): {canal}"));
    }
    if !origem.is_file() {
        return Err(format!("imagem ausente: {}", origem.display()));
    }
    let destino = match origem.extension().and_then(|e| e.to_str()) {
        Some("qcow2") => "base.qcow2",
        _ => "base.raw",
    };
    let pasta = pasta_canal(imgs, canal);
    std::fs::create_dir_all(&pasta).map_err(|e| format!("criar {}: {e}", pasta.display()))?;
    let destino = pasta.join(destino);
    std::fs::copy(origem, &destino).map_err(|e| format!("copiar imagem: {e}"))?;
    Ok(destino)
}
