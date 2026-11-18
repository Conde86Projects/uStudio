//! Tela e entrada da VM: o retrato (`screendump`), o toque, o deslize, a pinça e a tecla pelo QMP.

use crate::perfis::perfil;
use std::path::{Path, PathBuf};
use super::qmp::*;
use super::registro::*;
use super::vm::*;

/// Resolução confirmada do perfil (não chutamos, `doc/dispositivos.md`).
pub(super) fn resolucao(perfil_id: &str) -> Result<(u32, u32), String> {
    perfil(perfil_id)
        .and_then(|p| p.tela)
        .ok_or_else(|| format!("sem resolução confirmada para {perfil_id}"))
}

/// 0..1 da vista vira px do convidado (gira + grampa + arredonda) — o mapa
/// que toque, deslize e pinça compartilham (M6.6, fio único do F5).
pub(super) fn ponto_para(perfil_id: &str, x: f64, y: f64, paisagem: bool) -> Result<(u32, u32), String> {
    let (larg, alt) = resolucao(perfil_id)?;
    let (xn, yn) = if paisagem { (y, 1.0 - x) } else { (x, y) };
    Ok((
        (xn.clamp(0.0, 1.0) * larg as f64).round() as u32,
        (yn.clamp(0.0, 1.0) * alt as f64).round() as u32,
    ))
}

/// Monta o toque absoluto: 0..1 viram px da resolução confirmada do perfil.
/// Sem resolução confirmada, recusa (não chutamos, `doc/dispositivos.md`).
///
/// Com a vista em paisagem, o 0..1 corre sobre o quadro exibido (girado):
/// x exibido vira y do convidado, e vice-versa (`girar_em`).
///
/// O botão é `left`: o `input-send-event` do QEMU o entrega como toque na
/// tela `virtio-multitouch-pci` (pinça com dois dedos é follow-up).
pub fn toque_json(
    perfil_id: &str,
    x: f64,
    y: f64,
    baixo: bool,
    paisagem: bool,
) -> Result<String, String> {
    let (px, py) = ponto_para(perfil_id, x, y, paisagem)?;
    let baixo = if baixo { "true" } else { "false" };
    Ok(format!(
        concat!(
            "{{\"execute\": \"input-send-event\", \"arguments\": {{\"events\": [",
            "{{\"type\": \"abs\", \"data\": {{\"axis\": \"x\", \"value\": {x}}}}}, ",
            "{{\"type\": \"abs\", \"data\": {{\"axis\": \"y\", \"value\": {y}}}}}, ",
            "{{\"type\": \"btn\", \"data\": {{\"down\": {baixo}, \"button\": \"left\"}}}}",
            "]}}}}"
        ),
        x = px,
        y = py,
        baixo = baixo
    ))
}

/// Um passo absoluto (`abs` x/y) na rajada de eventos.
pub(super) fn empurra_abs(eventos: &mut String, coord: &str, valor: u32) {
    eventos.push_str(&format!(
        "{{\"type\": \"abs\", \"data\": {{\"axis\": \"{coord}\", \"value\": {valor}}}}}, "
    ));
}

/// Monta o deslize (arrasto com o dedo embaixo): uma rajada só de
/// `input-send-event` — `down` no início, 5 pontos interpolados e `up` no fim
/// (atômico: sem idas e vindas por ponto como no arrasto transmitido). A
/// borda esquerda abre o launcher e a de cima, as notificações (a T5 decide).
/// Como no toque, a vista girada corre sobre o quadro exibido.
pub fn deslize_json(
    perfil_id: &str,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    paisagem: bool,
) -> Result<String, String> {
    let ponto = |x: f64, y: f64| ponto_para(perfil_id, x, y, paisagem);
    let mut eventos = String::new();
    let (ax, ay) = ponto(x0, y0)?;
    empurra_abs(&mut eventos, "x", ax);
    empurra_abs(&mut eventos, "y", ay);
    eventos.push_str("{\"type\": \"btn\", \"data\": {\"down\": true, \"button\": \"left\"}}, ");
    for i in 1..=5 {
        let t = f64::from(i) / 5.0;
        let (px, py) = ponto(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)?;
        empurra_abs(&mut eventos, "x", px);
        empurra_abs(&mut eventos, "y", py);
    }
    eventos.push_str("{\"type\": \"btn\", \"data\": {\"down\": false, \"button\": \"left\"}}");
    Ok(format!(
        "{{\"execute\": \"input-send-event\", \"arguments\": {{\"events\": [{eventos}]}}}}"
    ))
}

/// Monta a pinça (dois dedos juntos no centro e 4 passos até a abertura
/// total ao longo do vetor): uma rajada só de `input-send-event` com `mtt`
/// em dois slots — `begin`, 4 passos de `update` e `end` (o `end` solta na
/// abertura final). O vetor chega em 0..1 da vista e vira px euclidiano do
/// convidado (gira sem transladar); cada dedo grampa nas bordas. O formato
/// segue o esquema do QEMU real (`query-qmp-schema`: `type`, `slot`,
/// `tracking-id`, `axis`, `value`). Como no toque, a vista girada corre
/// sobre o quadro exibido.
pub fn pinca_json(
    perfil_id: &str,
    cx: f64,
    cy: f64,
    dx: f64,
    dy: f64,
    paisagem: bool,
) -> Result<String, String> {
    let (larg, alt) = resolucao(perfil_id)?;
    let (ccx, ccy) = ponto_para(perfil_id, cx, cy, paisagem)?;
    let (vx, vy) = if paisagem {
        (dy * larg as f64, -dx * alt as f64)
    } else {
        (dx * larg as f64, dy * alt as f64)
    };
    let mtt = |tipo: &str, slot: u32, tid: u32, eixo: &str, valor: u32| {
        format!("{{\"type\": \"mtt\", \"data\": {{\"type\": \"{tipo}\", \"slot\": {slot}, \"tracking-id\": {tid}, \"axis\": \"{eixo}\", \"value\": {valor}}}}}")
    };
    let mut eventos = Vec::new();
    let dedo = |lado: f64, t: f64| {
        (
            (ccx as f64 + lado * vx * t).clamp(0.0, larg as f64).round() as u32,
            (ccy as f64 + lado * vy * t).clamp(0.0, alt as f64).round() as u32,
        )
    };
    let (ax0, ay0) = dedo(-1.0, 0.0);
    let (bx0, by0) = dedo(1.0, 0.0);
    eventos.push(mtt("begin", 0, 1, "x", ax0));
    eventos.push(mtt("update", 0, 1, "y", ay0));
    eventos.push(mtt("begin", 1, 2, "x", bx0));
    eventos.push(mtt("update", 1, 2, "y", by0));
    for i in 1..=4 {
        let t = f64::from(i) / 4.0;
        let (ax, ay) = dedo(-1.0, t);
        let (bx, by) = dedo(1.0, t);
        eventos.push(mtt("update", 0, 1, "x", ax));
        eventos.push(mtt("update", 0, 1, "y", ay));
        eventos.push(mtt("update", 1, 2, "x", bx));
        eventos.push(mtt("update", 1, 2, "y", by));
    }
    let (ax, _) = dedo(-1.0, 1.0);
    let (bx, _) = dedo(1.0, 1.0);
    eventos.push(mtt("end", 0, 1, "x", ax));
    eventos.push(mtt("end", 1, 2, "x", bx));
    let eventos = eventos.join(", ");
    Ok(format!(
        "{{\"execute\": \"input-send-event\", \"arguments\": {{\"events\": [{eventos}]}}}}"
    ))
}

/// Monta a tecla (`volume_up`, `power`, …) para o `input-send-event`.
pub fn tecla_json(codigo: &str, baixo: bool) -> Result<String, String> {
    let ok = !codigo.is_empty()
        && codigo
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !ok {
        return Err(format!("tecla inválida: {codigo}"));
    }
    let baixo = if baixo { "true" } else { "false" };
    Ok(format!(
        concat!(
            "{{\"execute\": \"input-send-event\", \"arguments\": {{\"events\": [",
            "{{\"type\": \"key\", \"data\": {{\"down\": {baixo}, ",
            "\"key\": {{\"type\": \"qcode\", \"data\": \"{codigo}\"}}}}}}",
            "]}}}}"
        ),
        baixo = baixo,
        codigo = codigo
    ))
}

/// Comando `screendump` para o destino (`.ppm`, como o `qmp.py`).
#[must_use]
pub fn comando_tela(destino: &Path) -> String {
    format!(
        "{{\"execute\": \"screendump\", \"arguments\": {{\"filename\": \"{}\"}}}}",
        destino.display()
    )
}

/// Gira um PPM P6 90° no sentido horário (a vista paisagem da T5).
/// Devolve os bytes inteiros (cabeçalho com as dims trocadas + pixels).
///
/// # Erros
///
/// Magia, máximo ou tamanho que não formam um P6 íntegro.
pub fn girar_ppm(ppm: &[u8]) -> Result<Vec<u8>, String> {
    fn branco(b: u8) -> bool {
        b == b' ' || b == b'\t' || b == b'\n' || b == b'\r'
    }
    // Lê um átomo pulando brancos e comentários (`#` até a quebra).
    fn atomo(bytes: &[u8], pos: &mut usize) -> Result<String, String> {
        loop {
            while *pos < bytes.len() && branco(bytes[*pos]) {
                *pos += 1;
            }
            if *pos < bytes.len() && bytes[*pos] == b'#' {
                while *pos < bytes.len() && bytes[*pos] != b'\n' {
                    *pos += 1;
                }
                continue;
            }
            break;
        }
        let inicio = *pos;
        while *pos < bytes.len() && !branco(bytes[*pos]) {
            *pos += 1;
        }
        if inicio == *pos {
            return Err("ppm cortado no cabeçalho".to_string());
        }
        String::from_utf8(bytes[inicio..*pos].to_vec())
            .map_err(|_| "ppm com cabeçalho inválido".to_string())
    }
    let mut pos = 0;
    if atomo(ppm, &mut pos)? != "P6" {
        return Err("ppm sem magia P6".to_string());
    }
    let larg: usize = atomo(ppm, &mut pos)?
        .parse()
        .map_err(|_| "ppm com largura inválida".to_string())?;
    let alt: usize = atomo(ppm, &mut pos)?
        .parse()
        .map_err(|_| "ppm com altura inválida".to_string())?;
    if atomo(ppm, &mut pos)? != "255" {
        return Err("ppm com máximo diferente de 255".to_string());
    }
    if larg == 0 || alt == 0 {
        return Err("ppm com dimensão zero".to_string());
    }
    // Um branco separa o cabeçalho dos pixels; o resto é `larg*alt*3` bytes.
    if pos >= ppm.len() || !branco(ppm[pos]) {
        return Err("ppm sem separador antes dos pixels".to_string());
    }
    pos += 1;
    let px = &ppm[pos..];
    if px.len() != larg * alt * 3 {
        return Err(format!(
            "ppm com {} bytes, esperava {}",
            px.len(),
            larg * alt * 3
        ));
    }
    // Horário: o pixel exibido (dx, dy) no quadro (alt×larg) é o (dy, alt-1-dx)
    // da imagem original (larg×alt, linha com passo `larg`).
    let mut fora = format!("P6\n{alt} {larg}\n255\n").into_bytes();
    fora.reserve(alt * larg * 3);
    for dy in 0..larg {
        for dx in 0..alt {
            let de = ((alt - 1 - dx) * larg + dy) * 3;
            fora.extend_from_slice(&px[de..de + 3]);
        }
    }
    Ok(fora)
}

/// Foto da tela via QMP (`devices/<nome>/tela.ppm`). Com a vista em
/// paisagem, o arquivo sai com o PPM girado (`girar_em`).
///
/// # Erros
///
/// Fora do registro, parado, QMP mudo, a tela não saiu no arquivo, ou o PPM
/// saiu ilegível com a vista girada.
pub fn retrato_em(base: &Path, nome: &str) -> Result<PathBuf, String> {
    let disp = exigir_em(base, nome)?;
    if pid_vivo(base, nome).is_none() {
        return Err(format!("{nome} está parado: ligue para ver a tela"));
    }
    let destino = pasta_disp(base, nome).join("tela.ppm");
    let _ = std::fs::remove_file(&destino);
    qmp_comando(&sock_qmp(nome), &comando_tela(&destino))?;
    if !destino.is_file() {
        return Err(format!("a tela de {nome} não saiu no arquivo"));
    }
    if disp.paisagem {
        let bytes = std::fs::read(&destino).map_err(|e| format!("ler a tela de {nome}: {e}"))?;
        let girados =
            girar_ppm(&bytes).map_err(|e| format!("a tela de {nome} saiu ilegível: {e}"))?;
        std::fs::write(&destino, girados).map_err(|e| format!("girar a tela de {nome}: {e}"))?;
    }
    Ok(destino)
}

/// Envia um `input-send-event` pronto (`toque_json`/`tecla_json`).
///
/// # Erros
///
/// Fora do registro, parado, ou QMP mudo.
pub fn entrada_em(base: &Path, nome: &str, evento: &str) -> Result<(), String> {
    exigir_em(base, nome)?;
    if pid_vivo(base, nome).is_none() {
        return Err(format!("{nome} está parado: ligue para tocar"));
    }
    qmp_comando(&sock_qmp(nome), evento)?;
    Ok(())
}

/// Pasta das capturas (`~/Imagens/uStudio`, spec T5), criando se faltar.
pub fn pasta_capturas() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "sem HOME para as capturas".to_string())?;
    let pasta = home.join("Imagens/uStudio");
    std::fs::create_dir_all(&pasta).map_err(|e| format!("criar capturas: {e}"))?;
    Ok(pasta)
}
