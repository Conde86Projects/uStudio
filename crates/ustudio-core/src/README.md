# ustudio-core/src

## Overview
Motor do uStudio: edição mínima de QML, catálogo de componentes, verificador da loja e VM/build. `lib.rs` expõe os três módulos (`catalog`, `loja`, `qml_source`); `qml_source/` lê o `.qml` para o `QmlDocument` e aplica `EditOp` como patch mínimo de texto.

## Interface
- [lib.rs:catalog](lib.rs) — `pub mod catalog`
- [lib.rs:loja](lib.rs) — `pub mod loja`
- [lib.rs:qml_source](lib.rs) — `pub mod qml_source`
- [catalog.rs:Catalogo](catalog.rs) — `carregar`, `propriedades_de`, `import_de`, `aceita_filhos`, `sinais_de`, `molde`, `molde_com_id`, `por_nome`
- [catalog.rs:Tipo](catalog.rs) — `nome`, `propriedades`, `sinais`, `aceita_filhos`, `frameworks`, `molde`, `visual`
- [catalog.rs:Propriedade](catalog.rs) — `nome`, `rotulo`, `tipo`, `secao`, `controle`, `opcoes`, `padrao`
- [catalog.rs:snippet_catalogo](catalog.rs) — molde de inserção por componente
- [catalog.rs:marcavel](catalog.rs) — regra de instrumentação
- [catalog.rs:vinculo_estrutural](catalog.rs) — vínculo estrutural componente/pai
- [loja.rs:AvisoLoja](loja.rs) — `arquivo`, `linha`, `regra`, `mensagem`, `saiba_mais`
- [loja.rs:verificar](loja.rs) — valida o projeto clickable na pasta
- [loja.rs:nome_valido](loja.rs) — app-id reverso `nome.autor`
- [loja.rs:lembretes](loja.rs) — lembretes de loja
- [qml_source/document.rs:QmlDocument](qml_source/document.rs) — `objeto`, `por_id`, `referencia`, `caminho` (sempre pela posição), `linha`
- [qml_source/document.rs:QmlObject](qml_source/document.rs) — `type_name`, objeto parseado
- [qml_source/document.rs:Property](qml_source/document.rs) — propriedade QML
- [qml_source/document.rs:ValueKind](qml_source/document.rs) — classe do valor
- [qml_source/document.rs:Error](qml_source/document.rs) — erro de parse/edição
- [qml_source/edit.rs:EditOp](qml_source/edit.rs) — `SetProperty`, `RemoveProperty`, `InsertObject`, `DeleteObject`, `MoveObject`, `RenameId`, `SetHandler`
- [qml_source/edit.rs:ObjectRef](qml_source/edit.rs) — `parse`, alvo `id:` ou caminho `root/0/1`
- [qml_source/edit.rs:apply](qml_source/edit.rs) — `apply(doc, op) -> TextPatch`
- [qml_source/edit.rs:proximo_id](qml_source/edit.rs) — próximo `id` livre no documento
- [qml_source/parse.rs:parse](qml_source/parse.rs) — `parse(path, text) -> QmlDocument`
- [qml_source/patch.rs:TextPatch](qml_source/patch.rs) — `substituir`, `aplicar`, `inverso`
- [qml_source/historico.rs:Historico](qml_source/historico.rs) — `novo`, `atual`, `aplicar`, `desfazer`, `refazer`, `desfazer_tudo`, `fundir`, `zerar`
- [qml_source/instrument.rs:instrumentar](qml_source/instrument.rs) — instrumenta o documento para o canvas
- [qml_source/instrument.rs:rotulo](qml_source/instrument.rs) — rótulo chave → exibição
- [qml_source/soltar.rs:indice](qml_source/soltar.rs) — índice de soltura entre caixas
- [qml_source/soltar.rs:Alvo](qml_source/soltar.rs) — alvo de soltura
- [qml_source/storyboard.rs:montar](qml_source/storyboard.rs) — `montar(paginas, inicial) -> Mapa`
- [qml_source/style_rules.rs:verificar](qml_source/style_rules.rs) — regras de estilo, devolve `Vec<Aviso>`
- [qml_source/style_rules.rs:verificar_com_destaques](qml_source/style_rules.rs) — como `verificar`, pulando `cor-fixa` nos slots destacados
- [destacar.rs:Registro](destacar.rs) — `{arquivo, chave, propriedade, ligacao, literal}` do override explícito
- [destacar.rs:ler / salvar / definir / reverter / por_slot / confere](destacar.rs) — ciclo de vida do sidecar `ustudio.destacar.json` (tmp+rename, versão ignorada quando incompatível)
- [ambiente.rs:coletar / verificar / resumo](ambiente.rs) — verificação do computador (`ustudio doctor` e a tela Ambiente)
- [dispositivos.rs:criar_em / ligar_em / parar_em / fotos / args_qemu](dispositivos.rs) — registro, ciclo de vida e linha do QEMU (a tela Dispositivos e `ustudio device`); [dispositivos/imagem.rs](dispositivos/imagem.rs): download e preparo da imagem (`ustudio image`)
- [traducao.rs:msg_em / tr_em / idioma_do_ambiente](traducao.rs) — o dicionário português → inglês (`traducoes/en.toml`) e o casamento de frases com `{}`; o app e a CLI usam o mesmo
- [preparar.rs:preparar / executar_passos / Estado](preparar.rs) — o assistente "Preparar dispositivo" (`ustudio device setup` e a tela T4.2)
- [dispositivos/acesso.rs:garantir_chave / autorizar_imagem_em](dispositivos/acesso.rs) — chave SSH do uStudio e `sudo` sem senha gravados na imagem com o `debugfs`
- [convidado.rs:log_convidado_em / executar_no_convidado / instalar_click_em](convidado.rs) — SSH para o convidado (`ustudio install|launch|logs`)
- [processos.rs:iniciar / concluir_em / listar_em](processos.rs) — registro de processos do Console
- [perfis.rs:PERFIS / perfil / combina](perfis.rs) — aparelhos de fábrica (tela, RAM, versões do UT)
- [projeto.rs:criar / abrir / importar](projeto.rs) — projeto clickable (`ustudio new` e o assistente de Novo projeto)

## Invariants
- O motor nunca recusa propriedade desconhecida (regra "+ propriedade aceita qualquer nome" em [catalog.rs:Catalogo](catalog.rs)); quem filtra ofertas é o painel.
- `nome_valido` exige app-id reverso em minúsculas com ao menos um ponto ([loja.rs:nome_valido](loja.rs)).
- Avisos da loja apontam `arquivo:linha` 1-based ([loja.rs:AvisoLoja](loja.rs)).
- `Historico::aplicar` só aceita `EditOp` sobre um documento que parseia; texto externo entra via `zerar`/`substituir` ([qml_source/historico.rs:Historico](qml_source/historico.rs)).
- `TextPatch::aplicar` falha se o trecho não casa com o texto atual ([qml_source/patch.rs:TextPatch](qml_source/patch.rs)).
- Detach resolve por `(arquivo, chave, propriedade)` com staleness por resolução, nunca por número de linha; sidecar de outra versão lê vazio ([destacar.rs:confere](destacar.rs)).

## Side Effects
- Leitura de disco: `Catalogo::carregar` lê `catalog/<Tipo>.toml`; `loja::verificar` lê `manifest.json` e arquivos referenciados pelos hooks; `destacar::ler` lê o sidecar do projeto.
- Escrita em disco: só `destacar::salvar` (tmp+rename); `projeto::criar` escreve a pasta do projeto novo. Sem rede. Só `ambiente::coletar` roda programas do computador (`rustc`, `git`, `qemu-system-*`, `docker info`, o clickable) e só para ler a versão; `dispositivos` liga o QEMU, `convidado` roda o `ssh` e `dispositivos/imagem` baixa com o `curl`; o `parse` recebe `text` já lido e quem grava é o chamador.

## Verification
- Run: `cargo test`
