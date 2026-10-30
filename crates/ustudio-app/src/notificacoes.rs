//! Centro de notificações (M25.1): fila única com níveis em português,
//! histórico capado e dispensa individual. Sem Qt aqui: a ponte emite o
//! `signal` a cada novidade; os testes cobrem o centro sem motor gráfico.

use std::collections::VecDeque;

/// Teto do histórico (M25.1): os mesmos "últimos 200" de `processos.rs`.
pub const TETO_HISTORICO: usize = 200;

/// Severidade em português (o nome viaja na linha para a T0/gaveta).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nivel {
    /// Some sozinho.
    Info,
    /// Some sozinho.
    Aviso,
    /// Fica até dispensar.
    Critico,
}

impl Nivel {
    /// Nome estável do nível (ponte e QML).
    #[must_use]
    pub const fn nome(nivel: Nivel) -> &'static str {
        match nivel {
            Nivel::Info => "info",
            Nivel::Aviso => "aviso",
            Nivel::Critico => "critico",
        }
    }

    /// Lê o nível (`"info|aviso|critico"`).
    pub fn de(texto: &str) -> Result<Nivel, String> {
        match texto.trim() {
            "info" => Ok(Nivel::Info),
            "aviso" => Ok(Nivel::Aviso),
            "critico" => Ok(Nivel::Critico),
            outro => Err(format!("nível inválido (info|aviso|critico): {outro}")),
        }
    }

    /// Some sozinho (`false` = fica até dispensar).
    #[must_use]
    pub const fn efemero(nivel: Nivel) -> bool {
        !matches!(nivel, Nivel::Critico)
    }
}

/// Um aviso na fila.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aviso {
    /// Identificador sequencial (nunca reutilizado).
    pub id: u64,
    /// Severidade.
    pub nivel: Nivel,
    /// Origem técnica (`teto`, `disco`, `escrita`…).
    pub origem: String,
    /// Texto em português para a UI.
    pub texto: String,
}

/// Fila única com histórico capado (M25.1).
#[derive(Debug, Default)]
pub struct Centro {
    avisos: VecDeque<Aviso>,
    proximo_id: u64,
}

impl Centro {
    /// Centro vazio (ids começam em 1).
    pub fn novo() -> Self {
        Self {
            avisos: VecDeque::new(),
            proximo_id: 1,
        }
    }

    /// Enfileira (`(id, novo)`): aviso idêntico ainda vivo não duplica e
    /// devolve o id antigo; cheio descarta o mais antigo.
    pub fn notificar(&mut self, nivel: Nivel, origem: &str, texto: &str) -> (u64, bool) {
        if let Some(vivo) = self
            .avisos
            .iter()
            .find(|a| a.nivel == nivel && a.origem == origem && a.texto == texto)
        {
            return (vivo.id, false);
        }
        let id = self.proximo_id;
        self.proximo_id += 1;
        self.avisos.push_back(Aviso {
            id,
            nivel,
            origem: origem.to_string(),
            texto: texto.to_string(),
        });
        while self.avisos.len() > TETO_HISTORICO {
            self.avisos.pop_front();
        }
        (id, true)
    }

    /// Dispensa um aviso (`false` quando não está lá).
    pub fn dispensar(&mut self, id: u64) -> bool {
        if let Some(pos) = self.avisos.iter().position(|a| a.id == id) {
            self.avisos.remove(pos);
            true
        } else {
            false
        }
    }

    /// Quantos avisos guardados.
    pub fn len(&self) -> usize {
        self.avisos.len()
    }

    /// Centro vazio.
    pub fn is_empty(&self) -> bool {
        self.avisos.is_empty()
    }

    /// `"id|nivel|origem|texto"`, um por linha.
    pub fn linhas(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        self.avisos
            .iter()
            .map(|a| format!("{}|{}|{}|{}", a.id, Nivel::nome(a.nivel), a.origem, a.texto))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Centro único do processo (M25.1): todos os emissores publicam aqui.
static CENTRO: std::sync::OnceLock<std::sync::Mutex<Centro>> = std::sync::OnceLock::new();

fn centro() -> &'static std::sync::Mutex<Centro> {
    CENTRO.get_or_init(|| std::sync::Mutex::new(Centro::novo()))
}

/// Enfileira no centro único (`(id, novo)`).
pub fn publicar(nivel: Nivel, origem: &str, texto: &str) -> (u64, bool) {
    centro()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .notificar(nivel, origem, texto)
}

/// Dispensa do centro único (`false` quando não está lá).
pub fn dispensar_aviso(id: u64) -> bool {
    centro().lock().unwrap_or_else(|e| e.into_inner()).dispensar(id)
}

/// Histórico atual (`"id|nivel|origem|texto"`, um por linha).
#[must_use]
pub fn ultimos() -> String {
    centro().lock().unwrap_or_else(|e| e.into_inner()).linhas()
}

#[cfg(test)]
mod testes {
    /// M25.1: fila preserva ordem e fala português.
    #[test]
    fn fila_preserva_ordem_e_portugues() {
        let mut centro = super::Centro::novo();
        let a = centro.notificar(super::Nivel::Info, "teto", "Tudo certo");
        let b = centro.notificar(super::Nivel::Aviso, "disco", "Espaço acabando");
        let c = centro.notificar(super::Nivel::Critico, "escrita", "Nada gravou");
        assert_eq!((a.0, b.0, c.0), (1, 2, 3), "ids sequenciais");
        assert!(a.1 && b.1 && c.1, "todas novas");
        assert_eq!(
            centro.linhas(),
            "1|info|teto|Tudo certo\n2|aviso|disco|Espaço acabando\n3|critico|escrita|Nada gravou"
        );
    }

    /// M25.1: cheio descarta o mais antigo, nunca estoura.
    #[test]
    fn teto_descarta_antigo() {
        let mut centro = super::Centro::novo();
        for i in 1..=super::TETO_HISTORICO + 1 {
            centro.notificar(super::Nivel::Info, "teto", &format!("aviso {i}"));
        }
        assert_eq!(centro.len(), super::TETO_HISTORICO, "capa em 200");
        let linhas = centro.linhas();
        assert!(linhas.starts_with("2|info|teto|aviso 2\n"), "o 1 saiu: {linhas}");
        assert!(
            linhas.ends_with(&format!("{}|info|teto|aviso {}", super::TETO_HISTORICO + 1, super::TETO_HISTORICO + 1)),
            "o 201 entrou: {linhas}"
        );
    }

    /// M25.1: dispensar é atômico — tira um, o resto fica.
    #[test]
    fn dispensar_atomico() {
        let mut centro = super::Centro::novo();
        centro.notificar(super::Nivel::Info, "a", "um");
        centro.notificar(super::Nivel::Aviso, "b", "dois");
        centro.notificar(super::Nivel::Critico, "c", "três");
        assert!(centro.dispensar(2), "tira o do meio");
        assert!(!centro.dispensar(2), "duas vezes dá falso");
        assert!(!centro.dispensar(99), "fora dá falso");
        assert_eq!(centro.linhas(), "1|info|a|um\n3|critico|c|três");
    }

    /// M25.1: idêntico vivo não duplica; dispensado libera de novo.
    #[test]
    fn duplicado_vivo_nao_duplica() {
        let mut centro = super::Centro::novo();
        let (id1, novo1) = centro.notificar(super::Nivel::Aviso, "disco", "cheio");
        let (id2, novo2) = centro.notificar(super::Nivel::Aviso, "disco", "cheio");
        assert_eq!((id1, id2), (1, 1), "mesmo id");
        assert!(!novo2, "não é novo");
        assert_eq!(centro.len(), 1, "um só");
        assert!(novo1, "primeiro era novo");
        assert!(centro.dispensar(id1), "dispensa");
        let (id3, novo3) = centro.notificar(super::Nivel::Aviso, "disco", "cheio");
        assert!(novo3 && id3 != id1, "volta com id novo");
        assert_eq!(centro.len(), 1, "só o novo");
    }

    /// M25.1: contrato por nível — só crítico fica até dispensar.
    #[test]
    fn nivel_contrato_e_parse() {
        assert!(super::Nivel::efemero(super::Nivel::Info), "info some");
        assert!(super::Nivel::efemero(super::Nivel::Aviso), "aviso some");
        assert!(!super::Nivel::efemero(super::Nivel::Critico), "crítico fica");
        assert_eq!(super::Nivel::de("aviso"), Ok(super::Nivel::Aviso));
        assert_eq!(super::Nivel::de(" critico "), Ok(super::Nivel::Critico));
        let e = super::Nivel::de("urgente").expect_err("nível ruim");
        assert!(e.contains("nível inválido"), "erro claro: {e}");
    }

    /// M25.1: emissores concorrentes não perdem aviso.
    #[test]
    fn publicar_concorrente_sem_perder() {
        let _serie = crate::stage::tests::SERIE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let antes = super::ultimos();
        let antes_n = if antes.is_empty() { 0 } else { antes.lines().count() };
        let ids = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut fios = Vec::new();
        for t in 0..4 {
            let ids = ids.clone();
            fios.push(std::thread::spawn(move || {
                for i in 0..25 {
                    let (id, _) = super::publicar(
                        super::Nivel::Info,
                        "concorrente",
                        &format!("t{t} n{i}"),
                    );
                    ids.lock().unwrap().push(id);
                }
            }));
        }
        for fio in fios {
            fio.join().expect("fio");
        }
        let mut ids = ids.lock().unwrap().clone();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 100, "cem ids únicos");
        let depois = super::ultimos();
        assert_eq!(depois.lines().count(), antes_n + 100, "nenhum perdido");
    }
}
