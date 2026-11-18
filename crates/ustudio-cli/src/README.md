# ustudio-cli/src

## Overview
CLI `ustudio`: tudo que o núcleo faz ganha um comando aqui antes do botão. `main.rs` é o único fonte: `inspect` imprime a árvore do `.qml`, `check` roda o verificador da loja, `device setup` roda o assistente (`ustudio_core::preparar`: etapas com barra, correção e log), `image authorize` grava a chave e o sudo na imagem (`ustudio_core::dispositivos::acesso`), Idioma: a CLI fala o do ambiente (`LC_ALL`, `LC_MESSAGES`, `LANG`; português ou inglês, o resto cai em inglês), na ajuda (`--help`), nas mensagens e nos erros; as frases nascem em português e passam pelo dicionário `ustudio-core/traducoes/en.toml` (`ustudio_core::traducao`), o mesmo do app. `image`, `device`, `install`, `launch`, `logs`, `build` e `run` (em `vm.rs`) dirigem o emulador e o app com o mesmo código do app (`ustudio_core::dispositivos` e `convidado`; a CLI lê a configuração do app para `gpu`, `pasta_imagens`, `ram_padrao` e `cpus_padrao`), `new` cria um projeto (o mesmo `projeto::criar` do assistente de Novo projeto, hoje em `ustudio_core::projeto`), `doctor` confere o computador (a mesma verificação da tela Ambiente, que mora em `ustudio_core::ambiente`; sai com 1 se algo crítico faltar) e `edit` aplica um `EditOp` com patch mínimo e grava o arquivo.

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
- Stdout: árvore (`inspect`), `arquivo:linha` (`edit`), avisos (`check`), um ✔/⚠/✖ por item (`doctor`); stderr: aviso de prop fora do catálogo.

## Verification
- Run: `cargo test`
