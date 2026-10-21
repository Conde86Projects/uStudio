//! CLI `ustudio`: tudo que o núcleo faz ganha um comando aqui antes do botão.

use anyhow::Context;
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};
use ustudio_core::qml_source::{self, ObjectId, QmlDocument};

/// Estúdio de apps para Ubuntu Touch.
#[derive(Debug, Parser)]
#[command(name = "ustudio", version, about = "Estúdio de apps para Ubuntu Touch")]
struct Cli {
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Debug, Subcommand)]
enum Comando {
    /// Imprime a árvore `id · Tipo · linha` de um `.qml`.
    Inspect {
        /// Arquivo `.qml` para ler.
        arquivo: PathBuf,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.comando {
        Comando::Inspect { arquivo } => inspecionar(&arquivo),
    }
}

/// `ustudio inspect <arquivo>`: lê e imprime a árvore de objetos.
fn inspecionar(arquivo: &Path) -> anyhow::Result<()> {
    let texto = std::fs::read_to_string(arquivo)
        .with_context(|| format!("não abri {}", arquivo.display()))?;
    let doc = qml_source::parse(arquivo, &texto)?;
    imprimir(&doc, doc.root, 0);
    Ok(())
}

/// Uma linha por objeto: `id · Tipo · arquivo:linha`, com recuo por nível.
fn imprimir(doc: &QmlDocument, id: ObjectId, nivel: usize) {
    let objeto = doc.objeto(id);
    let recuo = "  ".repeat(nivel);
    let linha = doc.linha(objeto.span.start);
    // Sem id: mostra o tipo marcado, como na Árvore do Designer.
    match &objeto.id {
        Some(nome) => println!(
            "{recuo}{nome} · {} · {}:{linha}",
            objeto.type_name,
            doc.path.display()
        ),
        None => println!(
            "{recuo}{} (sem id) · {} · {}:{linha}",
            objeto.type_name,
            objeto.type_name,
            doc.path.display()
        ),
    }
    for filho in &objeto.children {
        imprimir(doc, *filho, nivel + 1);
    }
}
