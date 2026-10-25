//! M11.1: regressão dos metadados do pacote .deb (espelha o que
//! `packaging/deb/montar.sh` e `testar.sh` exigem: versões travadas,
//! `control.in` com marcadores e arquivos do pacote presentes).

use std::path::PathBuf;

/// Raiz do repo a partir deste teste (`crates/ustudio-core/tests/`).
fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../")
}

/// `version = "x.y.z"` do `Cargo.toml` da caixa.
fn versao_de(caixa: &str) -> String {
    let texto = std::fs::read_to_string(raiz().join(format!("crates/{caixa}/Cargo.toml")))
        .expect("Cargo.toml legível");
    texto
        .lines()
        .find_map(|l| {
            let resto = l.strip_prefix("version")?.trim().strip_prefix('=')?.trim();
            Some(resto.trim_matches('"').to_string())
        })
        .expect("versão no Cargo.toml")
}

/// M11.1: app e cli andam na mesma versão (o `montar.sh` aborta se divergir).
#[test]
fn versoes_app_e_cli_coincidem() {
    let app = versao_de("ustudio-app");
    let cli = versao_de("ustudio-cli");
    assert_eq!(app, cli, "app e cli na mesma versão");
    assert!(!app.is_empty(), "versão não vazia");
}

/// M11.3: o manifesto de lançamento trava versão, hash do .deb,
/// contagem de testes e portões (o relatório de conformidade do marco
/// sai daqui; sem o arquivo, o lançamento não fecha).
#[test]
fn manifesto_de_lancamento_confere() {
    let manifesto =
        std::fs::read_to_string(raiz().join("packaging/MANIFESTO.md")).expect("MANIFESTO legível");
    let versao = versao_de("ustudio-app");
    assert!(
        manifesto.contains(&format!("Versão: {versao}")),
        "manifesto na versão do Cargo"
    );
    let sha = manifesto
        .lines()
        .find_map(|l| l.split_once("SHA256: ").map(|(_, v)| v))
        .expect("linha SHA256")
        .trim();
    assert!(
        sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit()),
        "sha256 íntegro: {sha}"
    );
    let deb = raiz().join(format!("dist/ustudio_{versao}_amd64.deb"));
    if !deb.is_file() {
        eprintln!("SKIP confere-hash (sem o .deb; rode packaging/deb/montar.sh)");
        return;
    }
    let bytes = std::fs::read(&deb).expect(".deb legível");
    assert_eq!(sha_de(&bytes), sha, "hash do .deb confere");
}

/// SHA-256 em Rust puro (sem dependência nova só para o teste).
fn sha_de(bytes: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = bytes.to_vec();
    let fim = (msg.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&fim.to_be_bytes());
    for bloco in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                bloco[4 * i],
                bloco[4 * i + 1],
                bloco[4 * i + 2],
                bloco[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut saida = String::with_capacity(64);
    for v in h {
        saida.push_str(&format!("{v:08x}"));
    }
    saida
}

/// M11.1: `control.in` traz os marcadores que o `montar.sh` substitui e
/// os arquivos do pacote existem (binários saem do build, o resto é fonte).
#[test]
fn controle_e_arquivos_do_pacote() {
    let deb = raiz().join("packaging/deb");
    let controle =
        std::fs::read_to_string(deb.join("DEBIAN/control.in")).expect("control.in legível");
    assert!(controle.contains("@VERSION@"), "marcador de versão");
    assert!(controle.contains("@DEPS@"), "marcador de depends");
    assert!(controle.contains("Package: ustudio"), "nome do pacote");
    for f in [
        "montar.sh",
        "testar.sh",
        "usr/share/applications/ustudio-app.desktop",
        "usr/share/icons/hicolor/scalable/apps/ustudio-app.svg",
    ] {
        assert!(deb.join(f).is_file(), "presente: {f}");
    }
}
