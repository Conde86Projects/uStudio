//! Alvo de soltar tolerante: ponto em y vira índice entre os filhos.
//!
//! Regra testável da tolerância (item 2 do M1): soltar logo abaixo do
//! último filho conta como fim, logo acima do primeiro conta como início.
//! A adoção no SelectionLayer fica para o M2. Caixas ordenadas, sem
//! sobreposição, na mesma unidade do ponto e da tolerância.

/// Para onde o ponto solto aponta: posição entre os filhos ou fora.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Alvo {
    /// Posição entre os filhos (`0` = antes do primeiro).
    Indice(usize),
    /// Longe demais: a faixa explica o motivo.
    Fora,
}

/// Índice de inserção para o ponto `y` entre as caixas `(topo, base)`.
///
/// Entre filhos vale a fronteira dos centros; nas pontas, a tolerância:
/// até `tol` acima do primeiro conta como início, até `tol` abaixo do
/// último conta como fim. Sem caixas, fora.
#[must_use]
pub fn indice(caixas: &[(f64, f64)], ponto: f64, tol: f64) -> Alvo {
    let Some(primeira) = caixas.first() else {
        return Alvo::Fora;
    };
    let Some(ultima) = caixas.last() else {
        return Alvo::Fora;
    };
    if ponto < primeira.0 - tol || ponto > ultima.1 + tol {
        return Alvo::Fora;
    }
    let antes = caixas
        .iter()
        .filter(|(topo, base)| (topo + base) / 2.0 <= ponto)
        .count();
    Alvo::Indice(antes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Caixas simuladas: três filhos com vãos entre eles.
    fn caixas() -> Vec<(f64, f64)> {
        vec![(10.0, 30.0), (40.0, 60.0), (70.0, 90.0)]
    }

    /// T24: logo abaixo do último (dentro da tol) conta como fim.
    #[test]
    fn abaixo_dentro_da_tolerancia_eh_fim() {
        assert_eq!(indice(&caixas(), 95.0, 10.0), Alvo::Indice(3));
    }

    /// T24: abaixo além da tol é fora.
    #[test]
    fn abaixo_fora_da_tolerancia_eh_fora() {
        assert_eq!(indice(&caixas(), 125.0, 10.0), Alvo::Fora);
    }

    /// T24: logo acima do primeiro (dentro da tol) conta como início.
    #[test]
    fn acima_dentro_da_tolerancia_eh_inicio() {
        assert_eq!(indice(&caixas(), 5.0, 10.0), Alvo::Indice(0));
    }

    /// T24: acima além da tol é fora.
    #[test]
    fn acima_fora_da_tolerancia_eh_fora() {
        assert_eq!(indice(&caixas(), -5.0, 10.0), Alvo::Fora);
    }

    /// Entre filhos vale a fronteira dos centros.
    #[test]
    fn entre_filhos_pela_fronteira_dos_centros() {
        // Centros em 20, 50 e 80; fronteiras em 35 e 65.
        assert_eq!(indice(&caixas(), 34.0, 0.0), Alvo::Indice(1));
        assert_eq!(indice(&caixas(), 36.0, 0.0), Alvo::Indice(1));
        assert_eq!(indice(&caixas(), 50.0, 0.0), Alvo::Indice(2));
        assert_eq!(indice(&caixas(), 64.0, 0.0), Alvo::Indice(2));
        assert_eq!(indice(&caixas(), 66.0, 0.0), Alvo::Indice(2));
    }

    /// Sem tolerância, só dentro da caixa dos filhos conta.
    #[test]
    fn sem_tolerancia_estrito() {
        assert_eq!(indice(&caixas(), 9.9, 0.0), Alvo::Fora);
        assert_eq!(indice(&caixas(), 10.0, 0.0), Alvo::Indice(0));
        assert_eq!(indice(&caixas(), 90.0, 0.0), Alvo::Indice(3));
        assert_eq!(indice(&caixas(), 90.1, 0.0), Alvo::Fora);
    }

    /// Sem caixas, fora.
    #[test]
    fn sem_caixas_eh_fora() {
        assert_eq!(indice(&[], 50.0, 10.0), Alvo::Fora);
    }
}
