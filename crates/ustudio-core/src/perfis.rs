//! Perfis de aparelho de fábrica (`doc/dispositivos.md`): a tabela e as
//! consultas puras. Moram no núcleo porque o projeto novo (`ustudio new`) e o
//! gerente de dispositivos do app usam a mesma tabela.

/// Perfil de fábrica (`doc/dispositivos.md`): resolução `None` = "a confirmar"
/// (não chutamos); `alvos` vazio = combina com tudo até confirmarem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Perfil {
    /// `id` (`fp5`).
    pub id: &'static str,
    /// Nome de exibição (`Fairphone 5`).
    pub nome: &'static str,
    /// Grupo (`Comunidade` ou `Volla`).
    pub grupo: &'static str,
    /// Tela em px (`largura, altura`).
    pub tela: Option<(u32, u32)>,
    /// Diagonal da tela em polegadas (escala do canvas enquanto o
    /// `gridUnitPx` não é medido).
    pub polegadas: Option<f32>,
    /// Versões do UT que o aparelho real roda (`24.04`, `20.04`).
    pub alvos: &'static [&'static str],
    /// RAM padrão da VM (MB).
    pub ram_mb: u32,
    /// CPUs padrão da VM.
    pub cpus: u32,
}

/// Os 6 perfis de fábrica (T4.1 passo 1, `billie2` incluso).
pub const PERFIS: &[Perfil] = &[
    Perfil {
        id: "fp5",
        nome: "Fairphone 5",
        grupo: "Comunidade",
        tela: Some((1224, 2700)),
        polegadas: Some(6.46),
        alvos: &["24.04", "20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "fp4",
        nome: "Fairphone 4",
        grupo: "Comunidade",
        tela: Some((1080, 2340)),
        polegadas: Some(6.3),
        alvos: &["24.04", "20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "billie2",
        nome: "OnePlus Nord N100",
        grupo: "Comunidade",
        tela: Some((720, 1600)),
        polegadas: Some(6.52),
        alvos: &["24.04", "20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "mimameid",
        nome: "Volla Phone 22",
        grupo: "Volla",
        tela: Some((1080, 2340)),
        polegadas: Some(6.3),
        alvos: &["20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "algiz",
        nome: "Volla Phone Quintus",
        grupo: "Volla",
        tela: None,
        polegadas: None,
        alvos: &["20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
    Perfil {
        id: "mimir",
        nome: "Volla Tablet",
        grupo: "Volla",
        tela: Some((2560, 1600)),
        polegadas: Some(12.6),
        alvos: &["24.04", "20.04"],
        ram_mb: 3072,
        cpus: 4,
    },
];

/// Perfil pelo `id` (`None` = desconhecido).
#[must_use]
pub fn perfil(id: &str) -> Option<&'static Perfil> {
    PERFIS.iter().find(|p| p.id == id)
}

/// Nome de exibição (`None` = desconhecido).
#[must_use]
pub fn nome_aparelho(id: &str) -> Option<&'static str> {
    perfil(id).map(|p| p.nome)
}

/// Se o perfil roda a versão (`24.04`/`20.04`); sem alvos = combina.
#[must_use]
pub fn combina(perfil_id: &str, versao: &str) -> bool {
    match perfil(perfil_id) {
        None => false,
        Some(p) => p.alvos.is_empty() || p.alvos.contains(&versao),
    }
}
