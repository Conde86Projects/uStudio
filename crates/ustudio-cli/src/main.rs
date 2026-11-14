//! CLI `ustudio`: tudo que o núcleo faz ganha um comando aqui antes do botão.

use anyhow::Context;
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};
use ustudio_core::catalog::Catalogo;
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
    /// Verifica o projeto (regras da loja: app-id, metadados, apparmor, ícone).
    Check {
        /// Pasta do projeto clickable.
        pasta: PathBuf,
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
    /// Insere o bloco do catálogo no pai, na posição entre os filhos.
    #[command(name = "insert")]
    Insert {
        /// `id:` do pai ou caminho (`root/0/1`).
        alvo: String,
        /// Posição entre os filhos (0 = antes do primeiro).
        #[arg(long, default_value_t = 0)]
        index: usize,
        /// Componente do catálogo (`catalog/<nome>.toml` no diretório atual).
        #[arg(long)]
        component: String,
    },
    /// Apaga o bloco do objeto (com os comentários colados acima).
    #[command(name = "delete")]
    Delete {
        /// `id:` do objeto ou caminho (`root/0/1`).
        alvo: String,
    },
    /// Move o bloco (com os comentários colados) para outro pai/posição.
    #[command(name = "move")]
    Move {
        /// `id:` do objeto ou caminho (`root/0/1`).
        alvo: String,
        /// `id:` do novo pai ou caminho.
        pai: String,
        /// Posição entre os filhos do novo pai (sem contar o próprio objeto).
        #[arg(long, default_value_t = 0)]
        index: usize,
    },
    /// Troca o `id:` e as referências a ele no mesmo arquivo.
    #[command(name = "rename-id")]
    RenameId {
        /// `id:` do objeto ou caminho (`root/0/1`).
        alvo: String,
        /// Novo `id:` (minúscula ou `_` abrindo, sem espaços nem reservados).
        novo: String,
    },
    /// Cria `sinal: { … }` ou completa o bloco existente.
    #[command(name = "set-handler")]
    SetHandler {
        /// `id:` do objeto ou caminho (`root/0/1`).
        alvo: String,
        /// Sinal (`onClicked`).
        sinal: String,
        /// Linha de código a acrescentar.
        #[arg(long, group = "funcao")]
        codigo: Option<String>,
        /// Escreve `pageStack.push(Qt.resolvedUrl("<Pagina>.qml"))`.
        #[arg(long, group = "funcao")]
        navegar_para: Option<String>,
        /// Escreve `pageStack.pop()`.
        #[arg(long, group = "funcao")]
        voltar: bool,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.comando {
        Comando::Inspect { arquivo } => inspecionar(&arquivo),
        Comando::Edit { arquivo, operacao } => editar(&arquivo, operacao),
        Comando::Check { pasta } => verificar_loja(&pasta),
    }
}

/// `ustudio check <pasta>`: um aviso por linha (`arquivo:linha: regra: msg`).
fn verificar_loja(pasta: &Path) -> anyhow::Result<()> {
    let avisos = ustudio_core::loja::verificar(pasta);
    for aviso in &avisos {
        println!(
            "{}:{}: {}: {}",
            aviso.arquivo, aviso.linha, aviso.regra, aviso.mensagem
        );
    }
    if avisos.is_empty() {
        println!("ok: projeto pronto para a OpenStore");
        return Ok(());
    }
    // Código 1 com aviso: scripts e CI (`ustudio check . && enviar`) param.
    std::process::exit(1)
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
        Operacao::SetProp { alvo, nome, valor } => {
            let obj = ObjectRef::parse(&alvo);
            avisar_prop_fora_do_catalogo(&doc, &obj, &nome);
            EditOp::SetProperty {
                obj,
                name: nome,
                value: valor,
            }
        }
        Operacao::RemoveProp { alvo, nome } => EditOp::RemoveProperty {
            obj: ObjectRef::parse(&alvo),
            name: nome,
        },
        Operacao::Insert {
            alvo,
            index,
            component,
        } => {
            let molde = ler_catalogo(&component)?;
            let base = molde.0.to_lowercase();
            let id = qml_source::proximo_id(&doc, &base);
            EditOp::InsertObject {
                parent: ObjectRef::parse(&alvo),
                index,
                snippet: molde.1.replace("${id}", &id),
            }
        }
        Operacao::Delete { alvo } => EditOp::DeleteObject {
            obj: ObjectRef::parse(&alvo),
        },
        Operacao::Move { alvo, pai, index } => EditOp::MoveObject {
            obj: ObjectRef::parse(&alvo),
            new_parent: ObjectRef::parse(&pai),
            index,
        },
        Operacao::RenameId { alvo, novo } => EditOp::RenameId {
            obj: ObjectRef::parse(&alvo),
            new_id: novo,
        },
        Operacao::SetHandler {
            alvo,
            sinal,
            codigo,
            navegar_para,
            voltar,
        } => {
            let code = if let Some(codigo) = codigo {
                codigo
            } else if let Some(pagina) = navegar_para {
                let pagina = pagina.strip_suffix(".qml").unwrap_or(&pagina);
                format!("pageStack.push(Qt.resolvedUrl(\"{pagina}.qml\"))")
            } else if voltar {
                "pageStack.pop()".to_string()
            } else {
                anyhow::bail!("diga --codigo, --navegar-para ou --voltar");
            };
            EditOp::SetHandler {
                obj: ObjectRef::parse(&alvo),
                signal: sinal,
                code,
            }
        }
    };
    let patch = qml_source::apply(&doc, &op)?;
    let novo = patch.aplicar(&texto)?;
    ustudio_core::arquivo::gravar_atomico(arquivo, &novo)
        .with_context(|| format!("não gravei {}", arquivo.display()))?;
    println!("{}:{}", arquivo.display(), doc.linha(patch.trecho.start));
    Ok(())
}

/// Avisa quando o par (tipo, prop) não está no catálogo; aplica mesmo assim
/// (a regra "+ propriedade aceita qualquer nome" continua valendo).
fn avisar_prop_fora_do_catalogo(doc: &QmlDocument, obj: &ObjectRef, nome: &str) {
    let Ok(cat) = Catalogo::carregar(&ustudio_core::catalog::pasta_do_catalogo()) else {
        return;
    };
    let Some(tipo) = tipo_do_alvo(doc, obj) else {
        return;
    };
    if !cat.propriedades_de(&tipo).iter().any(|p| p == nome) {
        eprintln!("aviso: {tipo} não declara {nome} no catálogo; gravando como digitado");
    }
}

/// Tipo QML do alvo (`Button`), pelo `id:` ou pelo caminho.
fn tipo_do_alvo(doc: &QmlDocument, obj: &ObjectRef) -> Option<String> {
    match obj {
        ObjectRef::Id(id) => doc.por_id(id).map(|i| doc.objeto(i).type_name.clone()),
        ObjectRef::Path(indices) => {
            let mut id = doc.root;
            for i in indices {
                id = *doc.objeto(id).children.get(*i)?;
            }
            Some(doc.objeto(id).type_name.clone())
        }
    }
}

/// Lê `<catálogo>/<componente>.toml` (tipo + bloco `insert`); o catálogo é o do app.
fn ler_catalogo(componente: &str) -> anyhow::Result<(String, String)> {
    let caminho = ustudio_core::catalog::pasta_do_catalogo().join(format!("{componente}.toml"));
    let texto = std::fs::read_to_string(&caminho)
        .with_context(|| format!("não abri {}", caminho.display()))?;
    let valor: toml::Value = toml::from_str(&texto)
        .with_context(|| format!("{} não é TOML válido", caminho.display()))?;
    let tipo = valor
        .get("type")
        .and_then(|v| v.as_str())
        .with_context(|| format!("{caminho} sem type", caminho = caminho.display()))?;
    let molde = valor
        .get("insert")
        .and_then(|v| v.as_str())
        .with_context(|| format!("{caminho} sem insert", caminho = caminho.display()))?;
    Ok((tipo.to_string(), molde.to_string()))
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
