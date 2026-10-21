//! CLI `ustudio`: tudo que o núcleo faz ganha um comando aqui antes do botão.
//!
//! T1: só `--version`/`--help`. Subcomandos (`inspect`, `edit`, …) chegam na T2+.

use clap::Parser;

/// Estúdio de apps para Ubuntu Touch.
#[derive(Debug, Parser)]
#[command(name = "ustudio", version, about = "Estúdio de apps para Ubuntu Touch")]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
