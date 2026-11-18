# ustudio-app/src

## Overview
Designer uStudio (binário `ustudio-app`): staging do canvas em `/tmp`, sessão de edição com desfazer global, ~150 invokables da ponte `PonteRust` para o QML, pontes satélite por painel, geradores de vínculo (`stage/geradores.rs`), emulador/dispositivos QEMU, empacotar/rodar, console e processos. `main.rs` abre a janela; `stage.rs` é o núcleo do canvas (staging, árvore, busca, edições estruturais) e delega por assunto a `stage/tema.rs` (cores, paletas, versão do UT), `stage/midia.rs` (mídia e fontes), `stage/dados.rs` (esquema de JSON/XML), `stage/painel.rs` (painel de Propriedades), `stage/paginas.rs` (páginas e componentes) e `stage/codigo.rs` (painel Código), todos reexportados como `crate::stage::nome`; `sessao.rs` é dona dos textos.

## Interface
- [stage.rs:EstadoCanvas](stage.rs) — estado do canvas (origem + textos + mapa chave→rótulo)
- [stage.rs:Projetos](stage.rs) — `novo`, `reter`, `tomar`, `medir_todas`, `tem`
- [stage.rs:destino](stage.rs) — base do staging versionado (`$USTUDIO_STAGING` ou `pasta_privada/canvas`)
- [stage.rs:pasta_privada](stage.rs) — `$XDG_RUNTIME_DIR/ustudio-<pid>` (só usuário+janela; criada 0700, e sem `XDG_RUNTIME_DIR` em `/tmp` recusa link ou pasta alheia e usa `ustudio-<pid>-<n>`)
- [stage.rs:preparar](stage.rs) — monta o staging (copia `.qml`/`.js`/`qmldir`, liga o resto), instrumenta e gera `Host.qml`
- [stage.rs:arvore_em / arvore](stage.rs) — `Vec<NoArvore>` do canvas; `arvore_fechados_em`/`arvore_gravar_em` (recolhidos por página no `designer.json`)
- [stage.rs:busca_em / busca](stage.rs) — `Vec<Achado>` / JSON de busca
- [stage/tema.rs:tema_*](stage/tema.rs) — `tema_cores_app`, `tema_renomear`, `tema_definir`, `tema_prontas`, `tema_aplicar_pronta`, `tema_paleta_aplicar`, `tema_base`, `definir_base`
- [stage.rs:inserir / mover_em](stage.rs) — edições estruturais via `EditOp`
- [stage/paginas.rs:componentes_em / criar_componente_em / abrir_componente_em / apagar_componente_em / quem_usa_em / renomear_componente_em / duplicar_componente_em](stage/paginas.rs) — aba Componentes (`qml/components/*.qml`); `inserir_em` aceita o componente do projeto (fora do catálogo) e põe o `import "../components"`; `nome_sem_uso` impede página e componente com o mesmo nome
- [stage/geradores.rs:nome_da_lista](stage/geradores.rs) — `chaves`, `requisicoes` e `outboxes` nascem `property var` (as peças do Lomiri não têm essas propriedades; sem declaração o QML recusa a página)
- [stage.rs:enviar_quando_online_em](stage.rs) — requisição POST + caixa de saída + sincronia + ação no clique (`<id>.enfileirar_…(<campo>.text)`), validado antes de gravar
- [localidade.rs:idioma_do_sistema / idioma_efetivo / tr](localidade.rs) — idioma da interface (`auto` = `LANG`; pt → pt-BR, outro → en) e tradução pelo `traducoes/en.toml` (sem entrada, o português)
- [ponte_idioma.rs:Idioma](ponte_idioma.rs) — singleton QML: `Idioma.tr("Páginas")` (texto da interface) e `Idioma.msg(texto)` (mensagem do núcleo, por molde `{}` em `localidade::msg_em`)
- [stage.rs:catalogo / catalogo_de](stage.rs) — pasta do catálogo: `USTUDIO_CATALOGO`, a instalada (`<prefixo>/share/ustudio/catalog`) ou a do código; o `main` avisa se faltar
- [stage/midia.rs:usar_fonte_em](stage/midia.rs) — injeta as fontes de `assets/` na página e grava `font.family: <id>.name`; devolve a chave nova da peça
- [stage/paginas.rs:marcar_inicial_em / apontar_main](stage/paginas.rs) — ⌂ marca a inicial no Designer e no `pageStack.push` do `Main.qml`; renomear e apagar página mantêm o `Main.qml` apontando para uma página que existe
- [stage/paginas.rs:duplicar_pagina_em / quem_abre_em / usos_do_id_em](stage/paginas.rs) — duplicar página (`NomeCopia.qml`), quem abre a página (aviso ao apagar) e onde o `id` do componente é usado (aviso ao excluir)
- [stage.rs:duplicar_em / envolver_em / trecho_em](stage.rs) — menu do componente: duplicar com ids novos, envolver em Column/Row/Item (o contêiner toma o lugar), bloco QML para copiar
- [stage/codigo.rs:codigo_*](stage/codigo.rs) — `codigo_ler`, `codigo_ler_pagina`, `codigo_linha`, `codigo_objeto`, `codigo_salvar`, `codigo_arquivo`
- [stage.rs:conferir / desfazer / refazer](stage.rs) — verificação e histórico do canvas
- [stage/geradores.rs:vincular_estado_em](stage/geradores.rs) — gerador de vínculo de estado
- [stage/geradores.rs:vincular_transicao_em](stage/geradores.rs) — gerador de transição
- [stage/geradores.rs:vincular_chave_em / chaves_em / chaves](stage/geradores.rs) — vínculos e lista de chaves
- [stage/geradores.rs:vincular_persistencia_em](stage/geradores.rs) — gerador de persistência
- [stage/geradores.rs:vincular_requisicao_em / requisicoes_em](stage/geradores.rs) — gerador de requisição
- [stage/geradores.rs:vincular_outbox_em / outboxes_em](stage/geradores.rs) — gerador de outbox
- [stage/geradores.rs:vincular_sincronia_em / vincular_conexao_em](stage/geradores.rs) — geradores de sincronia/conexão
- [stage/geradores.rs:vincular_playback_em / vincular_telemetria_em](stage/geradores.rs) — geradores de mídia/telemetria
- [stage/geradores.rs:vincular_camera_em / vincular_bluetooth_em / vincular_haptico_em / vincular_gesto_em](stage/geradores.rs) — geradores de sensores
- [sessao.rs:SessaoEdicao](sessao.rs) — `abrir`, `editar`, `substituir`, `criar`, `apagar`, `renomear`, `desfazer`, `refazer`, `observar`, `trava`
- [sessao.rs:ErroSessao](sessao.rs) — `Travado`, `NadaADesfazer`, `NadaARefazer`, `Edicao`, `Disco`
- [sessao.rs:Observado](sessao.rs) — `Igual`, `Mudou`, `Quebrou`
- [bridge.rs:ponte](bridge.rs) — módulo da ponte principal `RustQt`
- [bridge.rs:PonteRust](bridge.rs) — QObject com os invokables do Designer (`abrir_pagina`, `inserir`, `definir`, `duplicar`, `envolver`, `trecho`, `rodar`, `empacotar`, `tema_*`, `arvore`, `arvore_fechados`, `arvore_gravar`, `versao_ut`, `definir_versao_ut`, `destacar_*`, …)
- [ponte_amb.rs:PonteAmbienteRust](ponte_amb.rs) — `verificar`, `telemetria_projetos`
- [ponte_conf.rs:PonteConfigRust](ponte_conf.rs) — `ler`, `valor`, `definir`
- [fundo.rs:pedir / resultado](fundo.rs) — trabalho lento numa thread (SSH, ligar/parar a VM, doctor); o QML pede e consulta a cada 100 ms
- [ponte_cons.rs:PonteConsoleRust](ponte_cons.rs) — `ler`, `ler_empacotar`, `pedir` / `resultado` (SSH, reexecutar e shell em segundo plano), `ir_para`, `processos_*`, `shell_historico`
- [ponte_disp.rs:PonteDispositivosRust](ponte_disp.rs) — ponte do painel Dispositivos
- [ponte_inicio.rs:PonteInicioRust](ponte_inicio.rs) — `recentes`, `esquecer`, `lixeira`, `miniatura`, `escolher_pasta`
- [ambiente.rs:verificar](../../ustudio-core/src/ambiente.rs) — checagens do host (`Fatos -> Vec<Item>`)
- [ambiente.rs:QEMU_MINIMO / DISCO_MINIMO_GB](../../ustudio-core/src/ambiente.rs) — `(9, 0)` / `8`
- [configuracao.rs:Configuracao](configuracao.rs) — `carregar_em`, `definir`, `valor_da`, `ram_cpus`
- [configuracao.rs:FAIXA_RAM_MB / FAIXA_CPUS / FAIXA_COLUNA / GPUS](configuracao.rs) — `1024..=16384` / `1..=16` / `200..=900` / `virgl, software`
- [dispositivos.rs:Dispositivo](dispositivos.rs) — `listar_em`, `ligar_em`, `parar_em`, `args_qemu`, `apagar_em`
- [dispositivos.rs:transicao / estado_nome](dispositivos.rs) — máquina `Estado` × `Evento`
- [dispositivos/imagem.rs:baixar_em](dispositivos/imagem.rs) — download, `.xz` e instalação da imagem do dispositivo
- [empacotar.rs:empacotar_em / gerar_manifestos_em](empacotar.rs) — empacota via clickable
- [rodar.rs:rodar_em / checar_tudo](rodar.rs) — roda o app no emulador
- [console.rs:ler_cauda / executar_no_convidado](console.rs) — cauda de log e shell no convidado
- [processos.rs:listar_em / reexecutar_com_teto](processos.rs) — registro de processos com teto
- [projeto.rs:criar / abrir / marcar_inicial](../../ustudio-core/src/projeto.rs) — criação/abertura (`MODELOS`, `PAGINA_INICIAL`); `ler_framework`/`gravar_framework` (versão do UT) e `ler_fechados`/`gravar_fechados` (recolhidos da Árvore) no `.ustudio/designer.json`
- [recentes.rs:tocar_em / remover_em / MAXIMO](recentes.rs) — recentes (teto 10)
- [notificacoes.rs:Centro](notificacoes.rs) — `notificar`, `dispensar`, `linhas` (teto 200)
- [observar.rs:verificar / Veredito](observar.rs) — observador de mudanças externas
- [localidade.rs:Localidade](localidade.rs) — `nova`, `ativar`, `traduzir` (`IDIOMA_PADRAO = "pt-BR"`)
- [sessao.rs:trava](sessao.rs) — trava de arquivo quebrado

## Invariants
- Arquivo quebrado trava tudo: `ErroSessao::Travado { onde }` bloqueia edições até corrigir fora do Designer ([sessao.rs:ErroSessao](sessao.rs)).
- Desfazer atravessa arquivos em ordem global; edição nova zera o refazer ([sessao.rs:SessaoEdicao](sessao.rs)).
- Staging é por processo (`ustudio-<pid>`, `v<N>`); `USTUDIO_STAGING` isola instâncias e pastas de PIDs mortos são limpas ([stage.rs:pasta_privada](stage.rs)).
- Limites: `TETO_PASSOS = 200` ([stage.rs:TETO_PASSOS](stage.rs)), `TETO_HISTORICO = 200` ([notificacoes.rs:TETO_HISTORICO](notificacoes.rs)), `TETO_LEITURA = 500` ([console.rs:TETO_LEITURA](console.rs)), recentes `MAXIMO = 10` ([recentes.rs:MAXIMO](recentes.rs)); RAM/CPUs validados contra `FAIXA_RAM_MB`/`FAIXA_CPUS` ([configuracao.rs:FAIXA_RAM_MB](configuracao.rs)).
- QEMU mínimo `(9, 0)` e disco mínimo 8 GB ([ambiente.rs:QEMU_MINIMO](../../ustudio-core/src/ambiente.rs)); `transicao` rege `Estado` × `Evento` dos dispositivos ([dispositivos.rs:transicao](dispositivos.rs)).
- Erros de E/S e edição viram `Result<_, String>`/`ErroSessao::Disco`, nunca pânico no caminho do usuário.

## Side Effects
- Disco: lê/grava `.qml` do projeto, `canvas` versionado em `/tmp`/`$XDG_RUNTIME_DIR`, histórico de console, registro de processos, recentes, miniaturas, overlays QEMU, imagens de emulador, manifestos clickable.
- Processos/rede: gera QEMU (`args_qemu`), SSH no convidado (`executar_no_convidado`), downloads de imagem (`baixar_iniciar_em`), QMP/VNC, `clickable`, abertura de pasta/janela.
- QML gerado: instrumentação injeta marcadores e `Host.qml` no staging.

## Verification
- Run: `cargo test`
