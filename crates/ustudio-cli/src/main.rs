//! CLI `ustudio`: tudo que o núcleo faz ganha um comando aqui antes do botão.

/// `println!` que traduz: a mensagem nasce em português e sai no idioma do ambiente.
macro_rules! diz {
    () => { println!() };
    ($($a:tt)*) => { println!("{}", crate::idioma::t(&format!($($a)*))) };
}

/// `eprintln!` que traduz (o mesmo de [`diz`]).
macro_rules! avisa {
    ($($a:tt)*) => { eprintln!("{}", crate::idioma::t(&format!($($a)*))) };
}

mod idioma;
mod vm;

use anyhow::Context;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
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
    /// Cria um projeto novo (clickable, pronto para abrir no uStudio).
    New {
        /// Pasta do projeto (nova ou vazia).
        pasta: PathBuf,
        /// Versão do Ubuntu Touch: `24.04` ou `20.04`.
        #[arg(long, default_value = "24.04")]
        ut: String,
        /// Nome do app (padrão: o nome da pasta).
        #[arg(long)]
        nome: Option<String>,
        /// `nome.autor` em minúsculas (padrão: o nome da pasta + seu usuário).
        #[arg(long)]
        app_id: Option<String>,
        /// `Ambiance` ou `SuruDark`.
        #[arg(long, default_value = "Ambiance")]
        tema: String,
        /// Aparelho do canvas (`fp5`, `fp4`, `billie2`, `mimameid`, `algiz`, `mimir`).
        #[arg(long, default_value = "fp5")]
        aparelho: String,
        /// Página de partida: `vazio`, `login`, `lista` ou `abas`.
        #[arg(long, default_value = "vazio")]
        modelo: String,
    },
    /// Imagens do emulador (baixar e listar).
    Image {
        #[command(subcommand)]
        comando: vm::Imagem,
    },
    /// Dispositivos do emulador (criar, ligar, parar, fotos…).
    Device {
        #[command(subcommand)]
        comando: vm::Dispositivo,
    },
    /// Instala um `.click` no dispositivo ligado e abre o app.
    Install {
        /// Nome do dispositivo.
        nome: String,
        /// Arquivo `.click`.
        click: PathBuf,
    },
    /// Abre um app já instalado no dispositivo.
    Launch {
        /// Nome do dispositivo.
        nome: String,
        /// App-id (`pacote_app_versão`).
        app_id: String,
    },
    /// Mostra o log do dispositivo (`journalctl --user`), com `--follow` para acompanhar.
    Logs {
        /// Nome do dispositivo.
        nome: String,
        /// Só as linhas que citam este app-id.
        app_id: Option<String>,
        /// Quantas linhas ler (1 a 500).
        #[arg(short = 'n', long, default_value_t = 200)]
        linhas: usize,
        /// Fica acompanhando (Ctrl-C para sair).
        #[arg(short = 'f', long)]
        follow: bool,
    },
    /// Compila o app com o clickable (`clickable build --arch all`).
    Build {
        /// Pasta do projeto clickable.
        pasta: PathBuf,
        /// Programa do clickable.
        #[arg(long, default_value = "clickable")]
        clickable: String,
    },
    /// Compila (se for pasta), instala no dispositivo, abre o app e mostra o log.
    Run {
        /// Nome do dispositivo (já ligado: `ustudio device start`).
        nome: String,
        /// Pasta do projeto ou arquivo `.click`.
        alvo: PathBuf,
        /// Programa do clickable.
        #[arg(long, default_value = "clickable")]
        clickable: String,
        /// Segundos para esperar o dispositivo responder por SSH.
        #[arg(long, default_value_t = 180)]
        espera: u64,
    },
    /// Confere o computador (Rust, git, KVM, QEMU, Docker, clickable, Qt/Lomiri, disco, SSH).
    /// Sai com código 1 se algo crítico faltar.
    Doctor {
        /// Programa do clickable (como no `config.toml` do app).
        #[arg(long, default_value = "clickable")]
        clickable: String,
        /// Pasta dos projetos, onde se mede o espaço livre.
        #[arg(long, default_value = "~/uStudio")]
        pasta: String,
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

fn main() {
    let cmd = idioma::traduzir_ajuda(Cli::command());
    let cli = match Cli::from_arg_matches(&cmd.get_matches()) {
        Ok(cli) => cli,
        Err(e) => e.exit(),
    };
    if let Err(e) = executar(cli) {
        // Cada elo da cadeia de causas traduzido à parte (o último costuma ser texto do sistema).
        let partes: Vec<String> = e.chain().map(|c| idioma::t(&c.to_string())).collect();
        eprintln!("Error: {}", partes.join(": "));
        std::process::exit(1);
    }
}

fn executar(cli: Cli) -> anyhow::Result<()> {
    match cli.comando {
        Comando::Inspect { arquivo } => inspecionar(&arquivo),
        Comando::Edit { arquivo, operacao } => editar(&arquivo, operacao),
        Comando::Check { pasta } => verificar_loja(&pasta),
        Comando::New { pasta, ut, nome, app_id, tema, aparelho, modelo } => {
            criar_projeto(&pasta, &ut, nome, app_id, tema, aparelho, modelo)
        }
        Comando::Image { comando } => vm::imagem(comando),
        Comando::Device { comando } => vm::dispositivo(comando),
        Comando::Install { nome, click } => vm::instalar(&nome, &click),
        Comando::Launch { nome, app_id } => vm::abrir(&nome, &app_id),
        Comando::Logs { nome, app_id, linhas, follow } => vm::logs(&nome, app_id.as_deref(), linhas, follow),
        Comando::Build { pasta, clickable } => vm::compilar(&pasta, &clickable).map(|_| ()),
        Comando::Run { nome, alvo, clickable, espera } => vm::rodar(&nome, &alvo, &clickable, espera),
        Comando::Doctor { clickable, pasta } => diagnosticar(&clickable, &pasta),
    }
}

/// Minúsculas, letras e números: o que o `app-id` aceita como parte.
fn so_letras_e_numeros(texto: &str) -> String {
    texto.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

/// `ustudio new <pasta>`: cria o projeto e diz o que fazer em seguida.
fn criar_projeto(
    pasta: &Path,
    ut: &str,
    nome: Option<String>,
    app_id: Option<String>,
    tema: String,
    aparelho: String,
    modelo: String,
) -> anyhow::Result<()> {
    use ustudio_core::projeto::{self, NovoProjeto};
    let Some(versao) = ustudio_core::versoes_ut::da_curta(ut) else {
        anyhow::bail!("versão do UT desconhecida (24.04|20.04): {ut}");
    };
    let framework = versao.framework;
    // A pasta tem que ser absoluta para o núcleo; o atalho `.` e as relativas valem.
    let raiz = std::path::absolute(pasta).with_context(|| format!("pasta inválida: {}", pasta.display()))?;
    let base = raiz.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let app_id = app_id.unwrap_or_else(|| {
        let autor = std::env::var("USER").map(|u| so_letras_e_numeros(&u)).unwrap_or_default();
        format!("{}.{}", so_letras_e_numeros(&base), if autor.is_empty() { "dev" } else { &autor })
    });
    let params = NovoProjeto {
        nome: nome.unwrap_or(base),
        app_id,
        framework: framework.to_string(),
        tema,
        aparelho,
        modelo,
    };
    projeto::criar(&raiz, &params).map_err(anyhow::Error::msg)?;
    diz!("ok: projeto criado em {} (app-id {})", raiz.display(), params.app_id);
    if let Some(aviso) = projeto::aviso_aparelho(&params.aparelho, &params.framework) {
        diz!("aviso: {aviso}");
    }
    diz!("próximo passo: ustudio-app {}", raiz.display());
    Ok(())
}

/// Uma linha por item: `✔|⚠|✖ rótulo (detalhe)` e, se houver, `→ comando que resolve`.
fn linhas_do_doctor(itens: &[ustudio_core::ambiente::Item], traduz: &dyn Fn(&str) -> String) -> Vec<String> {
    use ustudio_core::ambiente::Estado;
    let mut linhas = Vec::new();
    for i in itens {
        let marca = match i.estado {
            Estado::Ok => "✔",
            Estado::Aviso => "⚠",
            Estado::Critico => "✖",
        };
        linhas.push(format!("{marca} {} ({})", traduz(i.rotulo), traduz(&i.detalhe)));
        if i.estado != Estado::Ok && !i.comando.is_empty() {
            linhas.push(format!("    → {}", i.comando));
        }
    }
    linhas
}

/// `ustudio doctor`: confere o computador; código 1 quando algo crítico falta.
fn diagnosticar(clickable: &str, pasta: &str) -> anyhow::Result<()> {
    use ustudio_core::ambiente;
    let itens = ambiente::verificar(&ambiente::coletar(clickable, pasta));
    for linha in linhas_do_doctor(&itens, &idioma::t) {
        println!("{linha}");
    }
    match ambiente::resumo(&itens) {
        ambiente::Estado::Critico => {
            diz!("falta algo que bloqueia o uStudio (✖ acima)");
            std::process::exit(1)
        }
        ambiente::Estado::Aviso => diz!("ok, com avisos (⚠ acima): o Designer funciona"),
        _ => diz!("ok: ambiente pronto"),
    }
    Ok(())
}

/// `ustudio check <pasta>`: um aviso por linha (`arquivo:linha: regra: msg`).
fn verificar_loja(pasta: &Path) -> anyhow::Result<()> {
    let avisos = ustudio_core::loja::verificar(pasta);
    for aviso in &avisos {
        diz!(
            "{}:{}: {}: {}",
            aviso.arquivo, aviso.linha, aviso.regra, aviso.mensagem
        );
    }
    if avisos.is_empty() {
        diz!("ok: projeto pronto para a OpenStore");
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
        avisa!("aviso: {tipo} não declara {nome} no catálogo; gravando como digitado");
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
        Some(nome) => diz!(
            "{recuo}{nome} · {} · {}:{linha}",
            objeto.type_name,
            doc.path.display()
        ),
        None => diz!(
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

#[cfg(test)]
mod testes_doctor {
    use super::linhas_do_doctor;
    use ustudio_core::ambiente::{Estado, Item};

    fn item(estado: Estado, comando: &str) -> Item {
        Item { id: "kvm", rotulo: "KVM", estado, detalhe: "sem acesso".to_string(), comando: comando.to_string() }
    }

    /// Cada item vira uma linha com a marca certa; o comando que resolve só
    /// aparece quando algo falha e há o que rodar.
    #[test]
    fn doctor_marca_cada_estado_e_mostra_o_comando_so_se_falha() {
        let itens = [item(Estado::Ok, "x"), item(Estado::Aviso, "sudo a"), item(Estado::Critico, ""), item(Estado::Critico, "sudo b")];
        assert_eq!(
            linhas_do_doctor(&itens, &|t| t.to_string()),
            [
                "✔ KVM (sem acesso)",
                "⚠ KVM (sem acesso)",
                "    → sudo a",
                "✖ KVM (sem acesso)",
                "✖ KVM (sem acesso)",
                "    → sudo b",
            ]
        );
    }
}

#[cfg(test)]
mod testes_idioma {
    use super::*;

    /// Toda frase de ajuda (`--help`) da CLI tem tradução para o inglês: quem usa a CLI em
    /// inglês não pode ver comando novo em português.
    #[test]
    fn toda_ajuda_da_cli_tem_traducao() {
        let dic = ustudio_core::traducao::dicionario_en();
        let sem: Vec<String> = idioma::textos_de_ajuda(&Cli::command()).into_iter().filter(|t| !dic.contains_key(t.as_str())).collect();
        assert!(sem.is_empty(), "{} frases de ajuda sem tradução em traducoes/en.toml:\n{}", sem.len(), sem.join("\n"));
    }
}
