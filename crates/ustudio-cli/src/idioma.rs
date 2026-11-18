//! Idioma da CLI: o do ambiente (`LC_ALL`, `LC_MESSAGES`, `LANG`, como no app). Português
//! vira `pt-BR`; qualquer outro (ou nenhum) vira inglês. As mensagens nascem em português
//! no código e passam pelo mesmo dicionário do app (`ustudio_core::traducao`).

use clap::Command;
use ustudio_core::traducao::{idioma_do_ambiente, msg_em};

/// O idioma de agora.
pub fn atual() -> &'static str {
    idioma_do_ambiente()
}

/// Traduz uma mensagem para o idioma de agora (sem tradução, volta como está).
pub fn t(texto: &str) -> String {
    msg_em(atual(), texto)
}

/// A ajuda (`--help`) no idioma de agora: descrição de cada comando e de cada opção.
pub fn traduzir_ajuda(cmd: Command) -> Command {
    traduzir(cmd, atual())
}

fn traduzir(cmd: Command, idioma: &str) -> Command {
    if idioma != "en" {
        return cmd;
    }
    let cmd = cmd.mut_args(|a| match a.get_help().map(ToString::to_string) {
        Some(ajuda) => a.help(msg_em(idioma, &ajuda)),
        None => a,
    });
    let sobre = cmd.get_about().map(ToString::to_string);
    let cmd = match sobre {
        Some(texto) => cmd.about(msg_em(idioma, &texto)),
        None => cmd,
    };
    let nomes: Vec<String> = cmd.get_subcommands().map(|s| s.get_name().to_string()).collect();
    nomes.into_iter().fold(cmd, |c, nome| c.mut_subcommand(nome, |s| traduzir(s, idioma)))
}

/// Todo texto de ajuda (`about` e `help`) de um comando e dos filhos, para o teste de que
/// nenhum fica sem tradução.
#[cfg(test)]
pub fn textos_de_ajuda(cmd: &Command) -> Vec<String> {
    let mut saida: Vec<String> = cmd.get_arguments().filter_map(|a| a.get_help().map(ToString::to_string)).collect();
    saida.extend(cmd.get_about().map(ToString::to_string));
    for filho in cmd.get_subcommands() {
        saida.extend(textos_de_ajuda(filho));
    }
    saida
}
