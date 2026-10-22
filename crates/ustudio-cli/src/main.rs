//! CLI `ustudio`: tudo que o núcleo faz ganha um comando aqui antes do botão.

use anyhow::Context;
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};
use ustudio_core::qml_source::{self, EditOp, ObjectId, ObjectRef, QmlDocument};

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
    /// Edita um `.qml` com patch mínimo (T3: propriedade; T4+: objeto).
    Edit {
        /// Arquivo `.qml` para editar.
        arquivo: PathBuf,
        #[command(subcommand)]
        operacao: Operacao,
    },
}

#[derive(Debug, Subcommand)]
enum Operacao {
    /// Troca o valor (ou cria a propriedade).
    #[command(name = "set-prop")]
    SetProp {
        /// `id:` do objeto ou caminho (`root/0/1`).
        alvo: String,
        /// Nome da propriedade.
        nome: String,
        /// Novo valor exato.
        valor: String,
    },
    /// Remove a linha da propriedade.
    #[command(name = "remove-prop")]
    RemoveProp {
        /// `id:` do objeto ou caminho (`root/0/1`).
        alvo: String,
        /// Nome da propriedade.
        nome: String,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.comando {
        Comando::Inspect { arquivo } => inspecionar(&arquivo),
        Comando::Edit { arquivo, operacao } => editar(&arquivo, operacao),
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

/// `ustudio edit <arquivo> set-prop|remove-prop …`: aplica e grava o patch.
fn editar(arquivo: &Path, operacao: Operacao) -> anyhow::Result<()> {
    let texto = std::fs::read_to_string(arquivo)
        .with_context(|| format!("não abri {}", arquivo.display()))?;
    let doc = qml_source::parse(arquivo, &texto)?;
    let op = match operacao {
        Operacao::SetProp { alvo, nome, valor } => EditOp::SetProperty {
            obj: ObjectRef::parse(&alvo),
            name: nome,
            value: valor,
        },
        Operacao::RemoveProp { alvo, nome } => EditOp::RemoveProperty {
            obj: ObjectRef::parse(&alvo),
            name: nome,
        },
    };
    let patch = qml_source::apply(&doc, &op)?;
    let novo = patch.aplicar(&texto)?;
    std::fs::write(arquivo, novo).with_context(|| format!("não gravei {}", arquivo.display()))?;
    println!("{}:{}", arquivo.display(), doc.linha(patch.trecho.start));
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
