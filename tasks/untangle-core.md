# Desembaraçar o `ustudio-core` — diário de decisões

Branch `untangle-core` (a partir da `v0.4.0`). Pergunta única para cada peça: *estas coisas devem mudar juntas?*
Extras escolhidos: **comentários** e **testes**. Comportamento tem que ficar igual (exceto bugs achados).

## Correções (cada uma acima dos problemas que resolve)

- **Uma tabela de versões do Ubuntu Touch** (`versoes_ut`: curta `24.04`, framework `ubuntu-touch-24.04-1.x`, policy, canal `noble`), com consultas; o resto só consulta.
  - `projeto.rs` `versao_politica` / validação em `criar` / `aviso_aparelho` repetem o mapa; `versao_politica` devolve 20.04 para qualquer framework (bug).
  - CLI `main.rs` (UT→framework), `vm.rs` (noble→24.04), app `bridge.rs`, `stage/tema.rs`, `empacotar.rs` repetem o mesmo mapa.
  - `dispositivos.rs`/`imagem.rs` repetem `canal != "noble" && canal != "focal"` 5 vezes e a lista `["noble","focal"]`.
- **Um módulo de base do sistema** (`sistema`: `tem_bin`, `pasta_config`, `~`/HOME, caminho do `debugfs`) em vez de morar no registro de processos.
  - `tem_bin` e `pasta_config` vivem em `processos.rs` (registro do Console) e 5 módulos os importam.
  - Cinco expansores de `~/` com comportamentos diferentes (`loja`, `projeto`, `ambiente`, `dispositivos`, app `bridge`); o de `dispositivos` cai numa pasta literal `~` sem HOME.
  - A lista `/usr/sbin/debugfs`, `/sbin/debugfs` está em `acesso.rs` e `preparar.rs`.
- **A chave SSH do uStudio sai de `dispositivos::acesso`** para um módulo próprio; `convidado` (estável) para de importar o gerente de VM (volátil).
- **Cada arquivo do dispositivo tem um dono**: `overlay_de`, `pid_arq_de`, `json_de`, `marca_de`, `arquivo_base`, `exigir_em` (a mensagem "fora do registro" copiada 15 vezes); registro em serde + gravação atômica; `dispositivos.rs` (3400 linhas) dividido por trabalho.
  - `disk.qcow2`, `qemu.pid`, `dispositivo.json`, `base.raw`, marca `ustudio-{nome}` espalhados por literal.
  - Três cópias do esquema JSON do registro; só `recursos_em` grava atômico (`criar_em`/`girar_em` não).
  - `dispositivos.rs` mistura registro, ciclo de vida da VM, QMP, entrada/tela, fotos e telemetria; `imagem.rs`/`acesso.rs` usam `use super::*` e internos privados do pai.
- **Quem decide o estado não finge**: `estado_em` usa a imagem para dizer `Criado` (hoje devolve `SemImagem` com a imagem baixada); `parar_em` confere que parou; `foto_em` falha com resposta ilegível; `ler_na_imagem` devolve `Result` (hoje, se o `debugfs` falha, regrava `authorized_keys` só com a chave do uStudio e apaga as do usuário); `estado_em` com tentativa única (hoje cada consulta de estado sem socket espera ~1 s).
- **Uma coordenação de download**: só a trava de arquivo (`descarga.lock`); some a lista em memória + `SaiDaLista` + `marcar_para_teste`.
- **`projeto.rs` dividido por trabalho** (núcleo, framework, designer.json, canvas.json, novo, importar), com um `Designer{home, ignorar, fechados}` em serde (hoje três escritores à mão, parse manual de `ignorar`, fallback que apaga o `home`).
- **O catálogo não importa `qml_source` (e vice-versa)**: `marcavel` vai para `instrument`; um só "caminho da raiz até o objeto"; um só formato de chave `us:{arquivo}#{n}`; `destacar` usa `arquivo::gravar_atomico`; `molde` usa `molde_com_id`; helpers de linha/recuo num só lugar.
- **`ambiente` e `preparar` sem cópias**: limiares de disco lado a lado (medidos em bytes, piso); `verificar` com um construtor de `Item`; `resumo` devolve `Estado`; ids dos passos em constantes (e `marcar` com id desconhecido não passa calado); `conferir` recebe fatos (testável) em vez de rodar todas as sondas; sem ramo morto de `KVM_CORRECAO`.
- **Apagar o que ninguém usa**: `Evento`/`transicao`, `processos::caminho()`, `eh_referencia_tema`, `validar_uso_tema`, `desfazer_tudo`, `snippet_catalogo`, `instrumentar` (wrapper), `projeto::nome_aparelho`, `descomprimir_xz`, `reexecutar_em` (wrapper), `_doc` sem uso; estreitar `pub` do que só os testes usam.

## Especiais que ficam (o sistema ainda precisa)
- Retry do `curl` (servidor lento, retoma de onde parou): requisito real.
- Esperas do `ligar_em`/`parar_em` (boot e desligamento da VM): requisito real; só saem de dentro de função geral (`estado_em`).

## Estado
- [x] 1 mortos e comentários
- [x] 2 sistema (`tem_bin`, config, `~`, debugfs)
- [x] 3 tabela de versões do UT
- [x] 4 chave SSH fora do gerente de VM
- [x] 5 dispositivos: segurança e donos dos arquivos
- [x] 6 dividir `dispositivos.rs`
- [x] 7 dividir `projeto.rs`
- [x] 8 `ambiente` e `preparar`
- [x] 9 catálogo e `qml_source`
- [x] 10 testes
- [x] 11 nova varredura por subagentes até não sobrar nada

## Deixado de propósito (varredura final)
- Constantes soltas (`manifest.json`, `base.raw`, `qemu.log`, `phablet@…`) e `qmp_falar` com tentativas: baixo risco, sem bug; ficam.
- Ciclo `document`/`mod`/`edit` do `qml_source` (`ObjectRef`/`Error`): só reexport, não muda por razões diferentes.
- Telemetria lê o registro de processos; o canal "focal" sem URL do CI: especial real do UBports.
- Testes que dão `return` sem a ferramenta (`ssh-keygen`, `debugfs`, QEMU): a ausência é do ambiente, não do código.
