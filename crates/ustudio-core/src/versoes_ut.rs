//! As versões do Ubuntu Touch que o uStudio conhece, numa tabela só: a versão curta (`24.04`),
//! o `framework` do `manifest.json`, a `policy_version` do AppArmor que o clickable espera e o
//! canal da imagem do emulador. Antes, cada um desses pares estava copiado em uma dezena de
//! lugares; agora quem precisa de um lado consulta a tabela.

/// Uma versão do Ubuntu Touch.
#[derive(Debug, PartialEq, Eq)]
pub struct VersaoUt {
    /// Versão curta (`24.04`).
    pub curta: &'static str,
    /// `framework` do `manifest.json`.
    pub framework: &'static str,
    /// `policy_version` do AppArmor para este framework (tabela do clickable 8.10).
    pub policy: &'static str,
    /// Canal da imagem do emulador.
    pub canal: &'static str,
}

/// Todas as versões, da mais nova à mais antiga.
pub const VERSOES: [VersaoUt; 2] = [
    VersaoUt { curta: "24.04", framework: "ubuntu-touch-24.04-1.x", policy: "2404.1", canal: "noble" },
    VersaoUt { curta: "20.04", framework: "ubuntu-sdk-20.04.1", policy: "20.04", canal: "focal" },
];

/// A versão pela forma curta (`24.04`).
#[must_use]
pub fn da_curta(curta: &str) -> Option<&'static VersaoUt> {
    VERSOES.iter().find(|v| v.curta == curta)
}

/// A versão pelo `framework` do manifesto.
#[must_use]
pub fn do_framework(framework: &str) -> Option<&'static VersaoUt> {
    VERSOES.iter().find(|v| v.framework == framework)
}

/// A versão pelo canal da imagem (`noble`).
#[must_use]
pub fn do_canal(canal: &str) -> Option<&'static VersaoUt> {
    VERSOES.iter().find(|v| v.canal == canal)
}

/// O canal existe? Erro em português, com a lista, quando não.
///
/// # Erros
///
/// Canal fora da tabela.
pub fn validar_canal(canal: &str) -> Result<&'static VersaoUt, String> {
    do_canal(canal).ok_or_else(|| format!("canal desconhecido (noble|focal): {canal}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Cada consulta acha a mesma linha, e o que não está na tabela não acha nada.
    #[test]
    fn as_tres_consultas_dao_a_mesma_versao() {
        let v = da_curta("24.04").expect("24.04");
        assert_eq!(do_framework("ubuntu-touch-24.04-1.x"), Some(v));
        assert_eq!(do_canal("noble"), Some(v));
        assert_eq!((v.policy, v.canal), ("2404.1", "noble"));
        let antiga = da_curta("20.04").expect("20.04");
        assert_eq!((antiga.framework, antiga.policy, antiga.canal), ("ubuntu-sdk-20.04.1", "20.04", "focal"));
        assert_eq!(da_curta("18.04"), None);
        assert_eq!(do_framework("ubuntu-sdk-16.04"), None);
        assert_eq!(do_canal("xenial"), None);
    }

    /// O erro cita os canais que existem (a mesma frase que o app traduz).
    #[test]
    fn canal_desconhecido_diz_quais_existem() {
        assert!(validar_canal("noble").is_ok());
        assert_eq!(validar_canal("xenial"), Err("canal desconhecido (noble|focal): xenial".to_string()));
        let canais: Vec<&str> = VERSOES.iter().map(|v| v.canal).collect();
        assert_eq!(canais.join("|"), "noble|focal", "a frase do erro acompanha a tabela");
    }
}
