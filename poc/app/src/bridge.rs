//! Ponte Rust↔QML da T7 (protótipo cxx-qt, modo Qt 5).
//!
//! `Ponte`: propriedade `texto`, sinal `tocada` e método `atualizar()` (T7),
//! mais `pagina`/`rotulo`/`chave`/`esperado` e `descrever()` (T8: seleção).

use core::pin::Pin;

use crate::stage::PRONTO;

#[cxx_qt::bridge]
pub mod ponte {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das propriedades e do retorno de `descrever`.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `Ponte`.
        #[qobject]
        #[qml_element]
        #[qproperty(QString, texto)]
        #[qproperty(i32, contador)]
        /// URL `file://` do `Host.qml` instrumentado (o `Loader` carrega).
        #[qproperty(QString, pagina)]
        /// Versão do staging (`v<N>`); a casca recarrega quando muda.
        #[qproperty(i32, versao)]
        /// Rótulo da seleção (`id · Tipo · arquivo:linha`).
        #[qproperty(QString, rotulo)]
        /// Chave do auto-clique (`""` = sem teste).
        #[qproperty(QString, chave)]
        /// Rótulo esperado do auto-clique.
        #[qproperty(QString, esperado)]
        /// Cor do auto-teste (`""` = sem teste de cor).
        #[qproperty(QString, teste_cor)]
        /// O auto-teste termina com `desfazer()` (0/1).
        #[qproperty(i32, teste_desfaz)]
        /// Aviso de sintaxe do observador (`""` = tudo certo).
        #[qproperty(QString, aviso)]
        /// Auto-soltar (`<id-pai>,<indice>`, `""` = sem teste).
        #[qproperty(QString, teste_soltar)]
        type Ponte = super::PonteRust;

        /// Emitido a cada clique tratado no Rust.
        #[qsignal]
        fn tocada(self: Pin<&mut Ponte>);

        /// Troca `texto` e emite `tocada`.
        #[qinvokable]
        fn atualizar(self: Pin<&mut Self>);

        /// Resolve a chave `us:Arq.qml#n` no mapa do staging.
        #[qinvokable]
        fn descrever(self: Pin<&mut Self>, chave: QString) -> QString;

        /// Aplica `SetProperty(color)` no arquivo real e reestagia.
        /// Devolve `ok <rótulo>` ou `erro: …`.
        #[qinvokable]
        fn aplicar_cor(self: Pin<&mut Self>, chave: QString, valor: QString) -> QString;

        /// O objeto da chave aceita cor (o painel se apaga quando não).
        #[qinvokable]
        fn aceita_cor(self: Pin<&mut Self>, chave: QString) -> bool;

        /// Desfaz a última aplicação (texto anterior de volta ao disco).
        #[qinvokable]
        fn desfazer(self: Pin<&mut Self>) -> QString;

        /// Insere um Button do catálogo (`ok|chave|rótulo` ou `erro: …`).
        #[qinvokable]
        fn inserir_botao(self: Pin<&mut Self>, pai: QString, indice: i32) -> QString;

        /// Uma passada do observador da pasta (`igual`, `mudou …`, `erro …`).
        #[qinvokable]
        fn conferir(self: Pin<&mut Self>) -> QString;
    }
}

use cxx_qt_lib::QString;

/// Implementação Rust do `Ponte` (estado extra em tipos Rust, se precisar).
pub struct PonteRust {
    contador: i32,
    texto: QString,
    pagina: QString,
    versao: i32,
    rotulo: QString,
    chave: QString,
    esperado: QString,
    teste_cor: QString,
    teste_desfaz: i32,
    aviso: QString,
    teste_soltar: QString,
}

impl Default for PonteRust {
    fn default() -> Self {
        let (pagina, versao, rotulo, chave, esperado, teste_cor, teste_desfaz, teste_soltar) =
            match PRONTO.get().and_then(|m| m.lock().ok()) {
                // Sem pagina_url() aqui: o guarda já está preso (Mutex não
                // é reentrante; travar de novo no mesmo fio = deadlock).
                Some(estado) => (
                    QString::from(&format!(
                        "file://{}/v{}/Host.qml",
                        crate::stage::DESTINO,
                        estado.versao
                    )),
                    estado.versao as i32,
                    QString::from(""),
                    QString::from(&estado.chave),
                    QString::from(&estado.esperado),
                    QString::from(&estado.teste_cor),
                    if estado.teste_desfaz { 1 } else { 0 },
                    QString::from(&estado.teste_soltar),
                ),
                None => (
                    QString::from(""),
                    0,
                    QString::from(""),
                    QString::from(""),
                    QString::from(""),
                    QString::from(""),
                    0,
                    QString::from(""),
                ),
            };
        PonteRust {
            contador: 0,
            texto: QString::from(""),
            pagina,
            versao,
            rotulo,
            chave,
            esperado,
            teste_cor,
            teste_desfaz,
            aviso: QString::from(""),
            teste_soltar,
        }
    }
}

impl ponte::Ponte {
    /// Rótulo da chave no mapa do staging (`"? · ? · ?:?"` se falhar).
    pub fn descrever(self: Pin<&mut Self>, chave: QString) -> QString {
        match crate::stage::descrever_chave(&String::from(&chave)) {
            Some(rotulo) => QString::from(&rotulo),
            None => QString::from("? · ? · ?:?"),
        }
    }

    /// O tipo do objeto da chave tem `color`.
    pub fn aceita_cor(self: Pin<&mut Self>, chave: QString) -> bool {
        crate::stage::aceita_cor(&String::from(&chave))
    }

    /// Insere o botão, avança a versão e devolve `ok|chave|rótulo`.
    pub fn inserir_botao(mut self: Pin<&mut Self>, pai: QString, indice: i32) -> QString {
        if indice < 0 {
            return QString::from("erro: índice negativo");
        }
        match crate::stage::inserir_botao(&String::from(&pai), indice as usize) {
            Ok((chave, rotulo)) => {
                self.as_mut()
                    .set_pagina(QString::from(&crate::stage::pagina_url()));
                self.as_mut().set_versao(crate::stage::versao_atual());
                QString::from(&format!("ok|{chave}|{rotulo}"))
            }
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Uma passada do observador; atualiza o aviso e devolve o veredito.
    pub fn conferir(mut self: Pin<&mut Self>) -> QString {
        let r = crate::stage::conferir();
        let aviso = PRONTO
            .get()
            .and_then(|m| m.lock().ok())
            .and_then(|estado| estado.aviso.clone())
            .unwrap_or_default();
        self.as_mut().set_aviso(QString::from(&aviso));
        if r.starts_with("mudou") {
            self.as_mut()
                .set_pagina(QString::from(&crate::stage::pagina_url()));
            self.as_mut().set_versao(crate::stage::versao_atual());
        }
        QString::from(&r)
    }

    /// Aplica a cor, avança a versão do staging e devolve `ok <rótulo>`.
    pub fn aplicar_cor(mut self: Pin<&mut Self>, chave: QString, valor: QString) -> QString {
        match crate::stage::aplicar_cor(&String::from(&chave), &String::from(&valor)) {
            Ok(rotulo) => {
                self.as_mut()
                    .set_pagina(QString::from(&crate::stage::pagina_url()));
                self.as_mut().set_versao(crate::stage::versao_atual());
                QString::from(&format!("ok {rotulo}"))
            }
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Desfaz no disco, reestagia e devolve `ok` (ou o motivo).
    pub fn desfazer(mut self: Pin<&mut Self>) -> QString {
        match crate::stage::desfazer() {
            Ok(rotulo) => {
                self.as_mut()
                    .set_pagina(QString::from(&crate::stage::pagina_url()));
                self.as_mut().set_versao(crate::stage::versao_atual());
                QString::from(&rotulo)
            }
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Conta o clique, atualiza `texto` e avisa o QML.
    pub fn atualizar(mut self: Pin<&mut Self>) {
        let proximo = self.contador() + 1;
        self.as_mut().set_contador(proximo);
        self.as_mut()
            .set_texto(QString::from(&format!("Clique {proximo} tratado no Rust!")));
        self.as_mut().tocada();
    }
}
