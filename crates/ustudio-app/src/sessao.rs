//! Sessão de edição: os `.qml` reais que o Designer está editando.
//!
//! Dona do texto de cada arquivo com o seu `Historico`, da ordem global do
//! desfazer (que atravessa arquivos), do hash que o observador compara e da
//! trava de arquivo quebrado. Grava no disco e devolve o arquivo gravado;
//! não sabe nada de staging (quem chama reestagia).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ustudio_core::qml_source::{EditOp, Historico, QmlDocument};

/// Erro de uma operação da sessão.
#[derive(Debug, PartialEq)]
pub enum ErroSessao {
    /// Algum `.qml` está quebrado (`Arq.qml:linha`): nada edita até corrigir.
    Travado {
        /// Onde está o erro de sintaxe.
        onde: String,
    },
    /// A ordem do desfazer está vazia.
    NadaADesfazer,
    /// A ordem do refazer está vazia.
    NadaARefazer,
    /// A edição foi recusada (alvo, operação ou texto inválido).
    Edicao(String),
    /// Ler ou gravar no disco falhou.
    Disco(String),
}

impl std::fmt::Display for ErroSessao {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErroSessao::Travado { onde } => {
                write!(f, "{onde} com erro de sintaxe; corrija fora do Designer")
            }
            ErroSessao::NadaADesfazer => write!(f, "nada a desfazer"),
            ErroSessao::NadaARefazer => write!(f, "nada a refazer"),
            ErroSessao::Edicao(motivo) | ErroSessao::Disco(motivo) => write!(f, "{motivo}"),
        }
    }
}

/// Resultado de uma passada do observador.
#[derive(Debug, PartialEq)]
pub enum Observado {
    /// Nada mudou fora da sessão.
    Igual,
    /// Um `.qml` mudou fora da sessão e parseia (a pilha dele foi zerada).
    Mudou(PathBuf),
    /// Algum `.qml` está quebrado (`Arq.qml:linha`): a sessão travou.
    Quebrou(String),
}

/// Sessão de edição sobre a pasta `qml` do app.
pub struct SessaoEdicao {
    raiz: PathBuf,
    historicos: HashMap<PathBuf, Historico>,
    ordem: Vec<PathBuf>,
    /// Pilha do refazer (o desfazer empilha aqui; edição nova zera).
    refeitos: Vec<PathBuf>,
    visto: HashMap<PathBuf, u64>,
    trava: Option<String>,
    /// Arquivo e chave da última edição mesclável (a próxima igual funde).
    ultima_mescla: Option<(PathBuf, String)>,
}

impl SessaoEdicao {
    /// Abre a sessão: foto inicial dos hashes de todos os `.qml` da pasta.
    ///
    /// # Erros
    ///
    /// [`ErroSessao::Disco`] se a pasta não pode ser lida.
    pub fn abrir(raiz: &Path) -> Result<Self, ErroSessao> {
        Ok(Self {
            raiz: raiz.to_path_buf(),
            historicos: HashMap::new(),
            ordem: Vec::new(),
            refeitos: Vec::new(),
            visto: crate::observar::instantaneo(raiz).map_err(ErroSessao::Disco)?,
            trava: None,
            ultima_mescla: None,
        })
    }

    /// Edita pelo canvas: a sessão lê e faz o parse do texto real, `montar`
    /// devolve a operação sobre esse mesmo `doc`, e o resultado é gravado.
    ///
    /// # Erros
    ///
    /// [`ErroSessao::Travado`], [`ErroSessao::Edicao`] (inclui o erro de
    /// `montar`) ou [`ErroSessao::Disco`].
    pub fn editar<F>(&mut self, arquivo: &Path, montar: F) -> Result<PathBuf, ErroSessao>
    where
        F: FnOnce(&QmlDocument) -> Result<EditOp, String>,
    {
        self.editar_com(arquivo, None, montar)
    }

    /// Troca o texto inteiro (editor de código, troca de tema).
    ///
    /// # Erros
    ///
    /// [`ErroSessao::Travado`], [`ErroSessao::Edicao`] (texto que não
    /// parseia) ou [`ErroSessao::Disco`].
    pub fn substituir(&mut self, arquivo: &Path, texto: &str) -> Result<PathBuf, ErroSessao> {
        self.travada()?;
        ustudio_core::qml_source::parse(arquivo, texto)
            .map_err(|e| ErroSessao::Edicao(format!("código: {e}")))?;
        let atual = ler(arquivo)?;
        self.historico(arquivo, atual).substituir(texto.to_string());
        self.ultima_mescla = None;
        self.refeitos.clear();
        self.gravar(arquivo, texto)?;
        self.ordem.push(arquivo.to_path_buf());
        Ok(arquivo.to_path_buf())
    }

    /// Cria um `.qml` novo (fora do desfazer).
    ///
    /// # Erros
    ///
    /// [`ErroSessao::Travado`], [`ErroSessao::Edicao`] (já existe ou não
    /// parseia) ou [`ErroSessao::Disco`].
    pub fn criar(&mut self, arquivo: &Path, texto: &str) -> Result<PathBuf, ErroSessao> {
        self.travada()?;
        if arquivo.exists() {
            return Err(ErroSessao::Edicao(format!(
                "já existe: {}",
                arquivo.display()
            )));
        }
        ustudio_core::qml_source::parse(arquivo, texto)
            .map_err(|e| ErroSessao::Edicao(format!("molde quebrou: {e}")))?;
        if let Some(pai) = arquivo.parent() {
            std::fs::create_dir_all(pai).map_err(|e| ErroSessao::Disco(format!("criar: {e}")))?;
        }
        self.gravar(arquivo, texto)?;
        self.ultima_mescla = None;
        Ok(arquivo.to_path_buf())
    }

    /// Apaga um `.qml` (fora do desfazer) e o tira da ordem do desfazer.
    ///
    /// # Erros
    ///
    /// [`ErroSessao::Travado`] ou [`ErroSessao::Disco`].
    pub fn apagar(&mut self, arquivo: &Path) -> Result<(), ErroSessao> {
        self.travada()?;
        std::fs::remove_file(arquivo).map_err(|e| ErroSessao::Disco(format!("apagar: {e}")))?;
        self.visto.remove(arquivo);
        self.historicos.remove(arquivo);
        self.ordem.retain(|c| c != arquivo);
        self.refeitos.retain(|c| c != arquivo);
        self.ultima_mescla = None;
        Ok(())
    }

    /// Troca o dono do acompanhamento (o arquivo foi renomeado fora dela):
    /// histórico, ordem, hash e mescla passam de `de` para `para`. O
    /// conteúdo já gravado não muda; o rename em si fica fora do desfazer,
    /// como o criar/apagar.
    pub fn renomear(&mut self, de: &Path, para: &Path) {
        if let Some(hist) = self.historicos.remove(de) {
            self.historicos.insert(para.to_path_buf(), hist);
        }
        if let Some(hash) = self.visto.remove(de) {
            self.visto.insert(para.to_path_buf(), hash);
        }
        for dono in self.ordem.iter_mut() {
            if dono == de {
                *dono = para.to_path_buf();
            }
        }
        for dono in self.refeitos.iter_mut() {
            if dono == de {
                *dono = para.to_path_buf();
            }
        }
        if let Some((ultimo, mescla)) = self.ultima_mescla.take() {
            if ultimo == de {
                self.ultima_mescla = Some((para.to_path_buf(), mescla));
            } else {
                self.ultima_mescla = Some((ultimo, mescla));
            }
        }
    }

    /// Como [`SessaoEdicao::editar`], mas junta com a edição anterior quando
    /// ela foi no mesmo arquivo com a mesma `mescla` (a mesma propriedade
    /// digitada em pausas): um desfazer volta às duas.
    ///
    /// # Erros
    ///
    /// Os mesmos de [`SessaoEdicao::editar`].
    pub fn editar_mesclando<F>(
        &mut self,
        arquivo: &Path,
        mescla: &str,
        montar: F,
    ) -> Result<PathBuf, ErroSessao>
    where
        F: FnOnce(&QmlDocument) -> Result<EditOp, String>,
    {
        self.editar_com(arquivo, Some(mescla), montar)
    }

    fn editar_com<F>(
        &mut self,
        arquivo: &Path,
        mescla: Option<&str>,
        montar: F,
    ) -> Result<PathBuf, ErroSessao>
    where
        F: FnOnce(&QmlDocument) -> Result<EditOp, String>,
    {
        self.travada()?;
        let atual = ler(arquivo)?;
        let doc = ustudio_core::qml_source::parse(arquivo, &atual)
            .map_err(|e| ErroSessao::Edicao(format!("parse: {e}")))?;
        let op = montar(&doc).map_err(ErroSessao::Edicao)?;
        let continua = mescla.is_some_and(|m| {
            self.ultima_mescla.as_ref() == Some(&(arquivo.to_path_buf(), m.to_string()))
                && self.ordem.last().map(PathBuf::as_path) == Some(arquivo)
        });
        // Não grava QML que não parseia: a sessão travaria e o desfazer
        // ficaria bloqueado até consertar o arquivo à mão.
        ustudio_core::qml_source::apply(&doc, &op)
            .and_then(|p| p.aplicar(&atual))
            .map_err(|e| ErroSessao::Edicao(format!("editar: {e}")))
            .and_then(|novo| {
                ustudio_core::qml_source::parse(arquivo, &novo)
                    .map(|_| ())
                    .map_err(|e| ErroSessao::Edicao(format!("resultado inválido: {e}")))
            })?;
        let hist = self.historico(arquivo, atual);
        hist.aplicar(&doc, &op)
            .map_err(|e| ErroSessao::Edicao(format!("editar: {e}")))?;
        let fundiu = continua && hist.fundir();
        let novo = hist.atual().to_string();
        self.gravar(arquivo, &novo)?;
        if !fundiu {
            self.ordem.push(arquivo.to_path_buf());
        }
        self.refeitos.clear();
        self.ultima_mescla = mescla.map(|m| (arquivo.to_path_buf(), m.to_string()));
        Ok(arquivo.to_path_buf())
    }

    /// Profundidade das pilhas `(desfazer, refazer)` somando todos os
    /// arquivos (M24.2: telemetria só-leitura, sem tocar na sessão).
    /// Conta os textos guardados (`refeitos` só repete `posteriores`).
    #[must_use]
    pub fn passos(&self) -> (usize, usize) {
        let (mut desfazer, mut refazer) = (0, 0);
        for historico in self.historicos.values() {
            let (d, r) = historico.passos();
            desfazer += d;
            refazer += r;
        }
        (desfazer, refazer)
    }

    /// Desfaz a última gravação da sessão, em qualquer arquivo.
    ///
    /// # Erros
    ///
    /// [`ErroSessao::Travado`], [`ErroSessao::NadaADesfazer`] ou
    /// [`ErroSessao::Disco`].
    pub fn desfazer(&mut self) -> Result<PathBuf, ErroSessao> {
        self.travada()?;
        let arquivo = self
            .ordem
            .last()
            .cloned()
            .ok_or(ErroSessao::NadaADesfazer)?;
        let texto = self
            .historicos
            .get_mut(&arquivo)
            .and_then(Historico::desfazer)
            .ok_or(ErroSessao::NadaADesfazer)?;
        // Só sai da ordem quando desfez de verdade.
        self.ordem.pop();
        self.refeitos.push(arquivo.clone());
        self.ultima_mescla = None;
        self.gravar(&arquivo, &texto)?;
        Ok(arquivo)
    }

    /// Refaz a última gravação desfeita, em qualquer arquivo.
    ///
    /// # Erros
    ///
    /// [`ErroSessao::Travado`], [`ErroSessao::NadaARefazer`] ou
    /// [`ErroSessao::Disco`].
    pub fn refazer(&mut self) -> Result<PathBuf, ErroSessao> {
        self.travada()?;
        let arquivo = self
            .refeitos
            .last()
            .cloned()
            .ok_or(ErroSessao::NadaARefazer)?;
        let texto = self
            .historicos
            .get_mut(&arquivo)
            .and_then(Historico::refazer)
            .ok_or(ErroSessao::NadaARefazer)?;
        // Só sai da pilha quando refez de verdade.
        self.refeitos.pop();
        self.ordem.push(arquivo.clone());
        self.ultima_mescla = None;
        self.gravar(&arquivo, &texto)?;
        Ok(arquivo)
    }

    /// Uma passada do observador: compara os hashes com o disco.
    ///
    /// # Erros
    ///
    /// [`ErroSessao::Disco`] se a pasta não pode ser lida.
    pub fn observar(&mut self) -> Result<Observado, ErroSessao> {
        use crate::observar::{verificar, Veredito};
        let (veredito, atual) = verificar(&self.raiz, &self.visto).map_err(ErroSessao::Disco)?;
        match veredito {
            Veredito::Igual => {
                // Voltou ao conteúdo visto (que parseava): destrava.
                self.visto = atual;
                self.trava = None;
                Ok(Observado::Igual)
            }
            Veredito::Mudou(arquivo) => {
                // A pilha desse arquivo zera (sem desfazer por cima do
                // externo); a dos outros continua.
                match std::fs::read_to_string(&arquivo) {
                    Ok(texto) => {
                        if let Some(hist) = self.historicos.get_mut(&arquivo) {
                            hist.zerar(texto);
                        }
                    }
                    Err(_) => {
                        self.historicos.remove(&arquivo);
                    }
                }
                self.ordem.retain(|c| c != &arquivo);
                self.visto = atual;
                self.trava = None;
                self.ultima_mescla = None;
                Ok(Observado::Mudou(arquivo))
            }
            // O visto não avança: a passada seguinte confere de novo.
            Veredito::Quebrou(_, onde) => {
                self.trava = Some(onde.clone());
                Ok(Observado::Quebrou(onde))
            }
        }
    }

    /// O `Arq.qml:linha` que trava a sessão, se houver.
    #[must_use]
    pub fn trava(&self) -> Option<&str> {
        self.trava.as_deref()
    }

    /// Pilha do arquivo a partir do texto real. Se o disco divergiu dela
    /// (edição externa ainda não observada), zera a pilha e tira o arquivo
    /// da ordem: o desfazer nunca volta por cima do texto externo.
    fn historico(&mut self, arquivo: &Path, atual: String) -> &mut Historico {
        let divergiu = self
            .historicos
            .get(arquivo)
            .is_some_and(|h| h.atual() != atual);
        if divergiu {
            self.ordem.retain(|c| c != arquivo);
            self.refeitos.retain(|c| c != arquivo);
        }
        let hist = self
            .historicos
            .entry(arquivo.to_path_buf())
            .or_insert_with(|| Historico::novo(atual.clone()));
        if divergiu {
            hist.zerar(atual);
        }
        hist
    }

    /// Recusa quando algum `.qml` está quebrado.
    fn travada(&self) -> Result<(), ErroSessao> {
        match &self.trava {
            Some(onde) => Err(ErroSessao::Travado { onde: onde.clone() }),
            None => Ok(()),
        }
    }

    /// Grava e marca o hash visto (a gravação da sessão não é mudança externa).
    fn gravar(&mut self, arquivo: &Path, texto: &str) -> Result<(), ErroSessao> {
        gravar_atomico(arquivo, texto).map_err(|e| ErroSessao::Disco(format!("gravar: {e}")))?;
        self.visto.insert(
            arquivo.to_path_buf(),
            crate::observar::hash_bytes(texto.as_bytes()),
        );
        Ok(())
    }
}

/// Grava trocando o arquivo de uma vez: escreve um temporário na mesma
/// pasta e renomeia por cima. Queda de energia ou disco cheio no meio
/// deixam o original intacto, nunca cortado.
pub fn gravar_atomico(arquivo: &Path, texto: &str) -> std::io::Result<()> {
    // Link simbólico: grava no alvo, senão o rename troca o link por arquivo.
    let arquivo = std::fs::canonicalize(arquivo).unwrap_or_else(|_| arquivo.to_path_buf());
    let nome = arquivo.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let temporario = arquivo.with_file_name(format!(".{nome}.ustudio-tmp"));
    let resultado = std::fs::write(&temporario, texto)
        .and_then(|()| match std::fs::metadata(&arquivo) {
            // Mantém as permissões do original (ex.: arquivo executável).
            Ok(m) => std::fs::set_permissions(&temporario, m.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|()| std::fs::File::open(&temporario)?.sync_all())
        .and_then(|()| std::fs::rename(&temporario, &arquivo));
    if resultado.is_err() {
        let _ = std::fs::remove_file(&temporario);
    }
    resultado
}

/// Lê o texto real do arquivo.
fn ler(arquivo: &Path) -> Result<String, ErroSessao> {
    std::fs::read_to_string(arquivo).map_err(|e| ErroSessao::Disco(format!("ler: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ustudio_core::qml_source::ObjectRef;

    /// Gravar troca o arquivo de uma vez: sem temporário sobrando e, se a
    /// gravação falhar no meio, o original fica intacto (nunca cortado).
    #[test]
    fn gravar_atomico_nao_corta_o_original() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ustudio-atomico-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("pasta");
        let arq = dir.join("A.qml");
        std::fs::write(&arq, "original\n").expect("original");
        gravar_atomico(&arq, "novo\n").expect("grava");
        assert_eq!(std::fs::read_to_string(&arq).expect("lê"), "novo\n");
        assert_eq!(std::fs::read_dir(&dir).expect("lista").count(), 1, "sem temporário");
        // Pasta sem escrita: o temporário não nasce, o original não muda.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).expect("trava");
        assert!(gravar_atomico(&arq, "perdido\n").is_err(), "recusa");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("solta");
        assert_eq!(std::fs::read_to_string(&arq).expect("relê"), "novo\n", "intacto");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Gravar mantém as permissões e escreve no alvo de um link simbólico.
    #[test]
    fn gravar_atomico_mantem_modo_e_link() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ustudio-atomico-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("pasta");
        let real = dir.join("real.qml");
        std::fs::write(&real, "a\n").expect("real");
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o750)).expect("modo");
        let link = dir.join("link.qml");
        std::os::unix::fs::symlink(&real, &link).expect("link");
        gravar_atomico(&link, "b\n").expect("grava");
        assert!(std::fs::symlink_metadata(&link).expect("meta").file_type().is_symlink(), "link intacto");
        assert_eq!(std::fs::read_to_string(&real).expect("lê"), "b\n");
        let modo = std::fs::metadata(&real).expect("meta").permissions().mode() & 0o777;
        assert_eq!(modo, 0o750);
        let _ = std::fs::remove_dir_all(&dir);
    }

    const A: &str = "import QtQuick 2.15\n\nItem {\n    id: a\n    width: 10\n}\n";
    const B: &str = "import QtQuick 2.15\n\nItem {\n    id: b\n    width: 10\n}\n";

    /// Pasta temporária própria do teste, com os arquivos dados.
    fn pasta(nome: &str, arquivos: &[(&str, &str)]) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ustudio-sessao-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("pasta temporária");
        for (nome, texto) in arquivos {
            std::fs::write(dir.join(nome), texto).expect("arquivo");
        }
        dir
    }

    fn ler(dir: &Path, nome: &str) -> String {
        std::fs::read_to_string(dir.join(nome)).expect("lê")
    }

    /// `width` do objeto `id` passa a `valor`.
    fn largura(id: &str, valor: &str) -> impl FnOnce(&QmlDocument) -> Result<EditOp, String> {
        let (id, valor) = (id.to_string(), valor.to_string());
        move |_doc| {
            Ok(EditOp::SetProperty {
                obj: ObjectRef::Id(id),
                name: "width".to_string(),
                value: valor,
            })
        }
    }

    /// Valor que quebra o QML é recusado antes de gravar: arquivo intacto,
    /// sessão destravada e sem passo no desfazer.
    #[test]
    fn edicao_que_quebra_o_qml_nao_grava() {
        let dir = pasta("quebra", &[("A.qml", A)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        let r = sessao.editar(&dir.join("A.qml"), largura("a", "\"abc\\\""));
        assert!(matches!(r, Err(ErroSessao::Edicao(_))), "{r:?}");
        assert_eq!(ler(&dir, "A.qml"), A);
        assert_eq!(sessao.passos(), (0, 0));
        sessao.editar(&dir.join("A.qml"), largura("a", "20")).expect("segue editando");
    }

    /// Editar grava no disco e devolve o arquivo; desfazer volta ao original.
    #[test]
    fn editar_grava_e_desfazer_volta() {
        let dir = pasta("editar", &[("A.qml", A)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        let gravado = sessao
            .editar(&dir.join("A.qml"), largura("a", "20"))
            .expect("edita");
        assert_eq!(gravado, dir.join("A.qml"));
        assert!(ler(&dir, "A.qml").contains("width: 20"));
        assert_eq!(sessao.desfazer(), Ok(dir.join("A.qml")));
        assert_eq!(ler(&dir, "A.qml"), A);
        assert_eq!(sessao.desfazer(), Err(ErroSessao::NadaADesfazer));
    }

    /// O desfazer volta pelas gravações na ordem inversa, entre arquivos.
    #[test]
    fn desfazer_atravessa_arquivos() {
        let dir = pasta("ordem", &[("A.qml", A), ("B.qml", B)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        sessao
            .editar(&dir.join("A.qml"), largura("a", "20"))
            .expect("A");
        sessao
            .editar(&dir.join("B.qml"), largura("b", "30"))
            .expect("B");
        sessao
            .editar(&dir.join("A.qml"), largura("a", "40"))
            .expect("A de novo");
        assert_eq!(sessao.desfazer(), Ok(dir.join("A.qml")));
        assert!(ler(&dir, "A.qml").contains("width: 20"));
        assert_eq!(sessao.desfazer(), Ok(dir.join("B.qml")));
        assert_eq!(ler(&dir, "B.qml"), B);
        assert_eq!(sessao.desfazer(), Ok(dir.join("A.qml")));
        assert_eq!(ler(&dir, "A.qml"), A);
    }

    /// O refazer anda na ordem do desfazer; edição nova zera o caminho.
    #[test]
    fn refazer_anda_e_edicao_zera() {
        let dir = pasta("refazer", &[("A.qml", A), ("B.qml", B)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        assert_eq!(sessao.refazer(), Err(ErroSessao::NadaARefazer));
        sessao
            .editar(&dir.join("A.qml"), largura("a", "20"))
            .expect("A");
        sessao
            .editar(&dir.join("B.qml"), largura("b", "30"))
            .expect("B");
        assert_eq!(sessao.desfazer(), Ok(dir.join("B.qml")));
        assert_eq!(ler(&dir, "B.qml"), B);
        assert_eq!(sessao.refazer(), Ok(dir.join("B.qml")));
        assert!(ler(&dir, "B.qml").contains("width: 30"));
        assert_eq!(sessao.refazer(), Err(ErroSessao::NadaARefazer));
        assert_eq!(sessao.desfazer(), Ok(dir.join("B.qml")));
        sessao
            .editar(&dir.join("B.qml"), largura("b", "40"))
            .expect("B de novo");
        assert_eq!(sessao.refazer(), Err(ErroSessao::NadaARefazer));
        assert!(ler(&dir, "B.qml").contains("width: 40"));
    }

    /// Edição externa zera só a pilha daquele arquivo.
    #[test]
    fn edicao_externa_zera_so_o_arquivo() {
        let dir = pasta("externa", &[("A.qml", A), ("B.qml", B)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        sessao
            .editar(&dir.join("A.qml"), largura("a", "20"))
            .expect("A");
        sessao
            .editar(&dir.join("B.qml"), largura("b", "30"))
            .expect("B");
        let externo = A.replace("width: 10", "width: 99");
        std::fs::write(dir.join("A.qml"), &externo).expect("edição externa");
        assert_eq!(sessao.observar(), Ok(Observado::Mudou(dir.join("A.qml"))));
        assert_eq!(sessao.observar(), Ok(Observado::Igual));
        assert_eq!(sessao.desfazer(), Ok(dir.join("B.qml")));
        assert_eq!(sessao.desfazer(), Err(ErroSessao::NadaADesfazer));
        assert_eq!(ler(&dir, "A.qml"), externo);
    }

    /// Com um `.qml` quebrado, nada edita, substitui nem desfaz.
    #[test]
    fn arquivo_quebrado_trava_tudo() {
        let dir = pasta("trava", &[("A.qml", A), ("B.qml", B)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        sessao
            .editar(&dir.join("A.qml"), largura("a", "20"))
            .expect("A");
        std::fs::write(dir.join("B.qml"), "import QtQuick 2.15\n\nItem {\n").expect("quebra B");
        let Ok(Observado::Quebrou(onde)) = sessao.observar() else {
            panic!("B quebrado não travou");
        };
        assert!(onde.starts_with("B.qml:"), "onde: {onde}");
        let travado = Err(ErroSessao::Travado { onde: onde.clone() });
        let antes = ler(&dir, "A.qml");
        assert_eq!(
            sessao.editar(&dir.join("A.qml"), largura("a", "30")),
            travado
        );
        assert_eq!(sessao.substituir(&dir.join("A.qml"), A), travado);
        assert_eq!(sessao.desfazer(), travado);
        assert_eq!(ler(&dir, "A.qml"), antes, "nada gravado");
        assert_eq!(sessao.trava(), Some(onde.as_str()));
    }

    /// Substituir grava texto válido (desfazível) e recusa o que não parseia.
    #[test]
    fn substituir_valida_o_parse() {
        let dir = pasta("substituir", &[("A.qml", A)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        let novo = A.replace("width: 10", "width: 50");
        assert_eq!(
            sessao.substituir(&dir.join("A.qml"), &novo),
            Ok(dir.join("A.qml"))
        );
        assert_eq!(ler(&dir, "A.qml"), novo);
        let quebrado = "import QtQuick 2.15\n\nItem {\n";
        assert!(matches!(
            sessao.substituir(&dir.join("A.qml"), quebrado),
            Err(ErroSessao::Edicao(_))
        ));
        assert_eq!(ler(&dir, "A.qml"), novo, "inválido não grava");
        assert_eq!(sessao.desfazer(), Ok(dir.join("A.qml")));
        assert_eq!(ler(&dir, "A.qml"), A);
    }

    /// Edição externa ainda não observada: editar parte do texto externo
    /// (zera a pilha de A) e o desfazer pula a vez antiga de A até B.
    #[test]
    fn desfazer_pula_arquivo_zerado() {
        let dir = pasta("pula", &[("A.qml", A), ("B.qml", B)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        sessao
            .editar(&dir.join("B.qml"), largura("b", "30"))
            .expect("B");
        sessao
            .editar(&dir.join("A.qml"), largura("a", "20"))
            .expect("A");
        let externo = A.replace("width: 10", "width: 99");
        std::fs::write(dir.join("A.qml"), &externo).expect("edição externa");
        sessao
            .editar(&dir.join("A.qml"), largura("a", "40"))
            .expect("A sobre o externo");
        assert_eq!(sessao.desfazer(), Ok(dir.join("A.qml")));
        assert_eq!(ler(&dir, "A.qml"), externo);
        assert_eq!(sessao.desfazer(), Ok(dir.join("B.qml")));
        assert_eq!(ler(&dir, "B.qml"), B);
        assert_eq!(sessao.desfazer(), Err(ErroSessao::NadaADesfazer));
    }

    /// Criar e apagar não acusam "mudou" no observador; apagar um arquivo
    /// editado o tira do desfazer.
    #[test]
    fn criar_e_apagar_sem_alarme() {
        let dir = pasta("criar", &[("A.qml", A)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        let c = dir.join("C.qml");
        assert_eq!(sessao.criar(&c, B), Ok(c.clone()));
        assert_eq!(ler(&dir, "C.qml"), B);
        assert_eq!(sessao.observar(), Ok(Observado::Igual));
        assert!(
            matches!(sessao.criar(&c, B), Err(ErroSessao::Edicao(_))),
            "já existe"
        );
        sessao.editar(&c, largura("b", "30")).expect("edita C");
        sessao.apagar(&c).expect("apaga");
        assert!(!c.exists());
        assert_eq!(sessao.observar(), Ok(Observado::Igual));
        assert_eq!(sessao.desfazer(), Err(ErroSessao::NadaADesfazer));
    }

    /// A mesma propriedade gravada em pausas é um passo só do desfazer.
    #[test]
    fn mesma_propriedade_em_pausas_e_um_passo() {
        let dir = pasta("mescla", &[("A.qml", A)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        let a = dir.join("A.qml");
        sessao
            .editar_mesclando(&a, "a|width", largura("a", "2"))
            .expect("2");
        sessao
            .editar_mesclando(&a, "a|width", largura("a", "20"))
            .expect("20");
        assert!(ler(&dir, "A.qml").contains("width: 20"));
        assert_eq!(sessao.desfazer(), Ok(a.clone()));
        assert_eq!(ler(&dir, "A.qml"), A);
        assert_eq!(sessao.desfazer(), Err(ErroSessao::NadaADesfazer));
    }

    /// Outra gravação no meio (o editor de código, no mesmo arquivo) corta
    /// a mescla: a digitação seguinte é um passo próprio.
    #[test]
    fn outra_gravacao_no_meio_corta_a_mescla() {
        let dir = pasta("corta", &[("A.qml", A)]);
        let mut sessao = SessaoEdicao::abrir(&dir).expect("abre");
        let a = dir.join("A.qml");
        sessao
            .editar_mesclando(&a, "a|width", largura("a", "2"))
            .expect("2");
        let codigo = ler(&dir, "A.qml").replace("id: a", "id: a\n    height: 5");
        sessao.substituir(&a, &codigo).expect("código");
        sessao
            .editar_mesclando(&a, "a|width", largura("a", "20"))
            .expect("20");
        assert_eq!(sessao.desfazer(), Ok(a.clone()));
        assert_eq!(ler(&dir, "A.qml"), codigo, "volta só a digitação nova");
        assert_eq!(sessao.desfazer(), Ok(a.clone()));
        assert!(ler(&dir, "A.qml").contains("width: 2"), "volta o código");
        assert_eq!(sessao.desfazer(), Ok(a.clone()));
        assert_eq!(ler(&dir, "A.qml"), A);
    }
}
