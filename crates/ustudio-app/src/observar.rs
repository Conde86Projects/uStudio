//! Observador da pasta (T34, fluxo do POC T10): sem dependências, por hash.
//!
//! Um `Timer` no QML chama `ponte.conferir()` a cada 1 s; aqui cada `.qml`
//! real é relido e o hash comparado com o `visto` do estado:
//!
//! - mudou e parseia → reestagia (URL nova = recarrega), zera o desfazer
//!   só desse arquivo e limpa o aviso;
//! - mudou e não parseia → mantém a última versão boa, mostra o aviso
//!   (`Arq.qml:linha`) e trava as edições visuais;
//! - voltou a parsear → reestagia e limpa o aviso.
//!
//! Escritas do próprio canvas atualizam o `visto`, então nunca disparam o
//! observador. Portado do protótipo `poc/app/src/watch.rs` (removido; está na tag `v0.2.2`).

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use ustudio_core::qml_source::parse;

/// Resultado de uma passada do observador.
pub enum Veredito {
    /// Nada mudou.
    Igual,
    /// Reestagiado após edição externa (devolve o arquivo).
    Mudou(PathBuf),
    /// Sintaxe quebrou (caminho + `Arq.qml:linha` para o aviso).
    /// O caminho só é lido pelos testes (fixa o arquivo quebrado); o
    /// aviso ao usuário usa o `Arq.qml:linha`.
    Quebrou(#[allow(dead_code)] PathBuf, String),
}

/// Hash dos bytes (o observador compara conteúdo, não data).
#[must_use]
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Instantâneo inicial: um hash por `.qml` real.
pub fn instantaneo(raiz: &Path) -> Result<HashMap<PathBuf, u64>, String> {
    let mut mapa = HashMap::new();
    for caminho in crate::stage::coletar_qml(raiz)? {
        let h = hash_do_arquivo(&caminho).map_err(|e| format!("ler: {e}"))?;
        mapa.insert(caminho, h);
    }
    Ok(mapa)
}

/// Caminho → (data, tamanho, resumo) da última leitura.
type Visto = HashMap<PathBuf, (std::time::SystemTime, u64, u64)>;
static CACHE: std::sync::Mutex<Option<Visto>> = std::sync::Mutex::new(None);

/// Tira do cache o que não está mais no disco (arquivo apagado ou pasta refeita).
fn podar_cache(atual: &HashMap<PathBuf, u64>) {
    if let Ok(mut guarda) = CACHE.lock() {
        if let Some(c) = guarda.as_mut() {
            c.retain(|k, _| atual.contains_key(k));
        }
    }
}

/// Resumo do arquivo, relido só quando a data de modificação ou o tamanho
/// mudam: a passada de 1 s não lê o projeto inteiro à toa.
/// shortcut: duas gravações no mesmo instante com o mesmo tamanho passam
/// despercebidas até a próxima mudança; trocar por aviso do sistema
/// (QFileSystemWatcher) se isso aparecer.
pub fn hash_do_arquivo(caminho: &Path) -> std::io::Result<u64> {
    let meta = std::fs::metadata(caminho)?;
    let marca = (meta.modified()?, meta.len());
    if let Ok(mut guarda) = CACHE.lock() {
        if let Some(&(data, tam, h)) = guarda.get_or_insert_with(HashMap::new).get(caminho) {
            if (data, tam) == marca {
                return Ok(h);
            }
        }
    }
    let h = hash_bytes(&std::fs::read(caminho)?);
    if let Ok(mut guarda) = CACHE.lock() {
        guarda
            .get_or_insert_with(HashMap::new)
            .insert(caminho.to_path_buf(), (marca.0, marca.1, h));
    }
    Ok(h)
}

/// Uma passada: compara, valida a sintaxe e diz o que fazer.
pub fn verificar(
    raiz: &Path,
    visto: &HashMap<PathBuf, u64>,
) -> Result<(Veredito, HashMap<PathBuf, u64>), String> {
    let mut atual = HashMap::new();
    let mut mudado: Option<PathBuf> = None;
    let mut arquivos = crate::stage::coletar_qml(raiz)?;
    arquivos.sort();
    for caminho in &arquivos {
        let h = hash_do_arquivo(caminho).map_err(|e| format!("ler: {e}"))?;
        atual.insert(caminho.clone(), h);
        if visto.get(caminho) != Some(&h) && mudado.is_none() {
            mudado = Some(caminho.clone());
        }
    }
    podar_cache(&atual);
    // Apagado: estava no visto e sumiu do disco.
    if mudado.is_none() {
        let mut sumidos: Vec<&PathBuf> = visto.keys().filter(|c| !atual.contains_key(*c)).collect();
        sumidos.sort();
        mudado = sumidos.first().map(|c| (*c).clone());
    }
    let Some(caminho) = mudado else {
        return Ok((Veredito::Igual, atual));
    };
    // O reestaging relê TODOS os arquivos: qualquer um quebrado (o mudado,
    // outro mudado na mesma passada ou um que segue quebrado) vence.
    for arquivo in &arquivos {
        let texto = std::fs::read_to_string(arquivo).map_err(|e| format!("ler: {e}"))?;
        if let Err(e) = parse(arquivo, &texto) {
            let nome = crate::stage::nome_arquivo(arquivo)?;
            let onde = match e {
                ustudio_core::qml_source::Error::Sintaxe { line, .. } => {
                    format!("{nome}:{line}")
                }
                outra => format!("{nome} ({outra})"),
            };
            return Ok((Veredito::Quebrou(arquivo.clone(), onde), atual));
        }
    }
    Ok((Veredito::Mudou(caminho), atual))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O resumo do arquivo só é recalculado quando a data ou o tamanho
    /// mudam; conteúdo novo com o mesmo tamanho também é visto.
    #[test]
    fn resumo_relido_so_quando_muda() {
        let dir = std::env::temp_dir().join(format!("ustudio-resumo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("pasta");
        let arq = dir.join("A.qml");
        std::fs::write(&arq, "Item {}\n").expect("a");
        let a = hash_do_arquivo(&arq).expect("hash");
        assert_eq!(a, hash_bytes(b"Item {}\n"));
        assert_eq!(hash_do_arquivo(&arq).expect("de novo"), a, "igual sem reler");
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&arq, "Item {X}\n").expect("b");
        assert_eq!(hash_do_arquivo(&arq).expect("mudou"), hash_bytes(b"Item {X}\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Pasta temporária própria do teste (limpa no começo).
    fn pasta(nome: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ustudio-observar-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("pasta temporária");
        dir
    }

    const BOM: &str = "import QtQuick 2.15\n\nItem {\n}\n";
    const QUEBRADO: &str = "import QtQuick 2.15\n\nItem {\n";

    /// Um arquivo segue quebrado e outro muda: o aviso do quebrado não some.
    #[test]
    fn outro_arquivo_muda_com_um_ainda_quebrado() {
        let dir = pasta("quebrado");
        std::fs::write(dir.join("A.qml"), BOM).unwrap();
        std::fs::write(dir.join("B.qml"), QUEBRADO).unwrap();
        // B já foi visto quebrado (o aviso dele está de pé).
        let visto = instantaneo(&dir).unwrap();
        std::fs::write(
            dir.join("A.qml"),
            "import QtQuick 2.15\n\nItem {\n    width: 1\n}\n",
        )
        .unwrap();
        let (veredito, _) = verificar(&dir, &visto).unwrap();
        match veredito {
            Veredito::Quebrou(caminho, onde) => {
                assert_eq!(caminho, dir.join("B.qml"));
                assert_eq!(onde, "B.qml:3");
            }
            Veredito::Mudou(c) => panic!("Mudou({}) com B.qml quebrado", c.display()),
            Veredito::Igual => panic!("Igual com A.qml mudado"),
        }
    }

    /// Apagar um `.qml` também é mudança (o staging precisa refazer).
    #[test]
    fn arquivo_apagado_muda() {
        let dir = pasta("apagado");
        std::fs::write(dir.join("A.qml"), BOM).unwrap();
        std::fs::write(dir.join("C.qml"), BOM).unwrap();
        let visto = instantaneo(&dir).unwrap();
        std::fs::remove_file(dir.join("C.qml")).unwrap();
        let (veredito, atual) = verificar(&dir, &visto).unwrap();
        match veredito {
            Veredito::Mudou(caminho) => assert_eq!(caminho, dir.join("C.qml")),
            Veredito::Quebrou(c, _) => panic!("Quebrou({c})", c = c.display()),
            Veredito::Igual => panic!("Igual com C.qml apagado"),
        }
        assert!(!atual.contains_key(&dir.join("C.qml")));
    }

    /// O cache só guarda o que ainda existe no disco.
    #[test]
    fn cache_e_podado_dos_arquivos_que_sumiram() {
        let dir = std::env::temp_dir().join(format!("ustudio-poda-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("pasta");
        let a = dir.join("A.qml");
        let b = dir.join("B.qml");
        std::fs::write(&a, "Page {}\n").expect("a");
        std::fs::write(&b, "Page {}\n").expect("b");
        let visto = instantaneo(&dir).expect("instantâneo");
        std::fs::remove_file(&b).expect("some o B");
        verificar(&dir, &visto).expect("verifica");
        let no_cache = |c: &PathBuf| CACHE.lock().expect("trava").as_ref().is_some_and(|m| m.contains_key(c));
        assert!(no_cache(&a));
        assert!(!no_cache(&b));
    }
}
