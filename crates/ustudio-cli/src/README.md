# ustudio-cli/src

## Overview
CLI `ustudio`: tudo que o núcleo faz ganha um comando aqui antes do botão. `main.rs` é o único fonte: `inspect` imprime a árvore do `.qml`, `check` roda o verificador da loja e `edit` aplica um `EditOp` com patch mínimo e grava o arquivo.

## Interface
- [main.rs:Cli](main.rs) — `struct Cli { comando: Comando }`
- [main.rs:Comando::Inspect](main.rs) — imprime a árvore `id · Tipo · linha` de um `.qml`
- [main.rs:Comando::Check](main.rs) — verifica o projeto (regras da loja)
- [main.rs:Comando::Edit](main.rs) — edita um `.qml` com patch mínimo
- [main.rs:Operacao::SetProp](main.rs) — troca o valor (ou cria a propriedade)
- [main.rs:Operacao::RemoveProp](main.rs) — remove a linha da propriedade
- [main.rs:Operacao::Insert](main.rs) — insere o bloco do catálogo no pai, na posição
- [main.rs:Operacao::Delete](main.rs) — apaga o bloco do objeto
- [main.rs:Operacao::Move](main.rs) — move o bloco para outro pai/posição
- [main.rs:Operacao::RenameId](main.rs) — troca o `id:` e as referências no arquivo
- [main.rs:Operacao::SetHandler](main.rs) — cria `sinal: { … }` (`--codigo`, `--navegar-para`, `--voltar`)
- [main.rs:editar](main.rs) — lê, `parse`, `apply`, grava; imprime `arquivo:linha`
- [main.rs:inspecionar](main.rs) — lê e imprime a árvore via `imprimir`
- [main.rs:verificar_loja](main.rs) — `loja::verificar` + `lembretes` sobre a pasta
- [main.rs:ler_catalogo](main.rs) — lê `catalog/<componente>.toml` (molde + base do `id`)
- [main.rs:avisar_prop_fora_do_catalogo](main.rs) — avisa mas aplica mesmo assim

## Invariants
- `editar` sempre segue lê → `qml_source::parse` → `qml_source::apply` → `patch.aplicar` → grava; parse quebrado aborta antes de gravar ([main.rs:editar](main.rs)).
- Propriedade fora do catálogo só gera aviso no stderr; a edição é aplicada do mesmo jeito ([main.rs:avisar_prop_fora_do_catalogo](main.rs)).
- `insert` gera o `id` com `proximo_id` sobre a base em minúsculas e resolve `${id}` no molde ([main.rs:editar](main.rs)).
- `set-handler` exige exatamente um de `--codigo`, `--navegar-para` ou `--voltar` ([main.rs:Operacao::SetHandler](main.rs)).

## Side Effects
- Leitura de disco: `.qml` alvo, `catalog/<componente>.toml`, `manifest.json` e vizinhos (via `loja::verificar`).
- Escrita em disco: `edit` reescreve o `.qml` com o texto do patch.
- Stdout: árvore (`inspect`), `arquivo:linha` (`edit`), avisos (`check`); stderr: aviso de prop fora do catálogo.

## Verification
- Run: `cargo test`
