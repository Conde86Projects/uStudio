# Plano de implementação: uStudio · M0 (provas de conceito)

> Base: [doc/README.md](../doc/README.md) e os specs em `doc/`. Tarefas detalhadas em [todo.md](todo.md).
> Status: **plano para revisão.** Nenhum código foi escrito. A implementação só começa quando você aprovar.

## Visão geral

O M0 existe para **provar as três apostas técnicas** do uStudio antes de construir o produto:

| Trilha | Aposta | Se falhar… |
|---|---|---|
| **C · Edição de QML** | O tree-sitter-qmljs lê QML real de apps UT e permite edições mínimas (trocar uma propriedade, inserir um bloco) **sem mudar nenhum byte fora do trecho editado** | Plano B: parser do Qt (`QQmlJS`) via C++. Isso muda a arquitetura do `qml-source` |
| **B · Canvas** | Uma página QML real carrega no host com os componentes Lomiri, e a camada de seleção por cima descobre o objeto clicado pela cópia instrumentada. O cxx-qt funciona com Qt 5.15 | Canvas sem Lomiri real (imitação), ou interface em outra stack. Muda o Designer inteiro |
| **A · Emulador** | Uma imagem amd64 da UBports boota no QEMU/KVM com o Lomiri visível, aceita toque e instala/abre um `.click` por SSH | Emulador vira "M5 opcional" e o ▶ Rodar mira o `clickable desktop` ou um aparelho real |

O M0 termina com um relatório (`poc/RESULTADOS.md`) com números medidos e as respostas a todos os itens ⚠ dos docs, que então são corrigidos. Só depois disso o M1 é detalhado em tarefas.

**A ordem segue o risco:** a trilha C vem primeiro (é a base do Designer e a que mais muda a arquitetura se falhar), a B depende de parte da C, e a A é independente e pode correr em paralelo.

## Decisões de arquitetura que o M0 assume

- O código da trilha C já nasce **no lugar definitivo** (`crates/ustudio-core/src/qml_source/`), com testes, porque é o começo do M1. As trilhas A e B são **descartáveis** (`poc/`): scripts e protótipos para medir e aprender.
- Todo comando usado nas provas é anotado no relatório, porque vira a base do `ustudio doctor`, do `vm-runtime` e do `guest-bridge`.
- Nada é instalado ou configurado no sistema sem a sua confirmação. Tarefas que exigem `sudo` ou mudar o Windows listam o comando para **você** rodar.
- **Qt 5 e Lomiri: dois caminhos possíveis, escolhidos na T0.** Verificado em 2026-10-20: o host não tem Qt 5 nem Lomiri instalados, mas o `apt` do 26.10 **oferece os dois** (`qtbase5-dev` 5.15.19 e `qml-module-lomiri-components` 1.3.5908). O `clickable` 8.10 e o `docker` também estão instalados, com as imagens 20.04 já baixadas, e o uDecibel já compilou por eles. Caminho recomendado para o canvas: **instalar no host** (precisa de `sudo`, mas a janela usa a tela e a GPU direto). O container fica como reserva.
- **O tema Mormacil é um overlay privado.** Os tokens ficam fora de qualquer repositório público (pasta ou repositório privado) e são copiados por cima do tema do app só num build privado. Os testes do M0 que usam o Mormacil rodam sobre cópias. Detalhes em [doc/tema-mormacil.md §12](../doc/tema-mormacil.md#12-propriedade-e-distribuição).

## Onde o M0 roda

**Tudo roda no Ubuntu 26.10 da partição.** Não há WSL2 instalado no Windows, e não precisa haver: o Ubuntu nativo tem o que as três trilhas pedem (KVM direto no hardware, GPU real para o virgl e o canvas, janelas para o Qt/Lomiri).

- O Windows fica só com a documentação, que é escrita nesta pasta e também vai para o repositório.
- O código fica num **repositório privado no GitHub do usuário**, clonado no Ubuntu.
- Os arquivos grandes (imagens de VM, corpus de apps) ficam fora do git e são baixados por script.

## Grafo de dependências

```
T0 Ambiente Linux ─┬─► T1 Workspace Rust ─► T2 Ler QML ─► T3 Trocar propriedade ─► T4 Inserir/apagar ─► T5 Corpus real
                   │                              │                │                       │
                   │                              │                └──────────┐            │
                   ├─► T6 Lomiri no host ─► T7 Ponte Rust Qt5 ─► T8 Seleção no canvas ─► T9 Cor pelo painel ─► T10 Arrastar botão
                   │                                                    (usa T2)       (usa T3)             (usa T4)
                   │
                   └─► T11 Boot da imagem ─► T12 Toque ─► T13 SSH + .click ─► T14 Resolução e escala
                                                                                       │
                                     T5 + T10 + T14 ──────────────────────────────► T15 Relatório e docs
```

## Lista de tarefas

### Fase 0 · Base
- [ ] T0: Ambiente Linux para o M0
- [ ] T1: Workspace Rust mínimo

### Fase 1 · Trilha C, edição de QML (maior risco, primeiro)
- [ ] T2: Ler QML em Documento QML com trechos
- [ ] T3: Trocar e remover propriedade com patch mínimo
- [ ] T4: Inserir e apagar objeto com indentação correta
- [ ] T5: Teste de preservação com apps UT reais

### Checkpoint C
- [ ] Todos os testes da trilha C passam; o relatório parcial diz se o tree-sitter-qmljs serve (ou se vamos para o plano B)

### Fase 2 · Trilha B, canvas
- [ ] T6: Página QML com Lomiri renderizando no host
- [ ] T7: Ponte Rust ↔ QML com Qt 5.15: objeto Rust visível no QML. Candidatos: **cxx-qt** e **qmetaobject** (este já funciona no uDecibel, versão 0.2.9)
- [ ] T8: Cópia instrumentada + clique mostra `id · Tipo · linha`. Inclui o `AudioBridge` do uDecibel, que deve aparecer como caixa cinza (premissa 3)
- [ ] T9: Clicar no botão, escolher cor, arquivo muda, canvas recarrega. Caso real: aplicar os tokens Mormacil numa cópia do uDecibel e conferir o Medidor (número branco, arco na cor da zona, gráfico neutro)
- [ ] T10: Arrastar Button para uma Column, bloco inserido no arquivo

### Checkpoint B
- [ ] Os fluxos 3 e 4 de [doc/fluxos.md](../doc/fluxos.md) funcionam de ponta a ponta no protótipo, com `git diff` mínimo

### Fase 3 · Trilha A, emulador (pode correr em paralelo com as fases 1 e 2)
- [ ] T11: Imagem PDK amd64 bootando no QEMU/KVM com Lomiri visível
- [ ] T12: Toque funcionando (clique abre um app)
- [ ] T13: SSH, instalar, abrir e ver logs de um `.click` QML
- [ ] T14: Resolução e escala do perfil Fairphone 5

### Checkpoint A
- [ ] Os tempos de boot, instalação e log estão medidos; os itens ⚠ de [doc/emulador.md](../doc/emulador.md) estão respondidos

### Fase 4 · Fechamento
- [ ] T15: Relatório do M0 e correção dos docs

### Checkpoint final do M0
- [ ] `poc/RESULTADOS.md` responde decisão por decisão: **seguir / plano B / adiar**
- [ ] Nenhum ⚠ sem resposta nos docs
- [ ] Revisão com você antes de detalhar o M1

## Paralelização

| Pode correr junto | Por quê |
|---|---|
| Trilha A (T11–T14) com as trilhas C e B | Não compartilha arquivo nem código; só precisa do T0 |
| T6 e T7 com T2–T5 | Só o T8 em diante usa o `qml_source` |
| **Sequencial:** T2 → T3 → T4, e T8 → T9 → T10 | Cada uma usa a anterior |

## Riscos e mitigações

| Risco | Impacto | Mitigação |
|---|---|---|
| A imagem amd64 da ubports-pdk não existe para 24.04 ou não sobe o Lomiri | Alto | T11 testa primeiro. Se só houver focal, o M0 segue com focal e o relatório registra isso |
| virgl indisponível com a GPU/driver do Ubuntu 26.10 | Médio | Medir com llvmpipe; aceitar desempenho baixo no M0 e anotar |
| tree-sitter-qmljs não cobre alguma sintaxe usada em apps UT | Alto | T5 mede a cobertura com apps reais; plano B é o `QQmlJS` |
| **Qt 5 / Lomiri no Ubuntu 26.10:** o host é 26.10 e o Lomiri UI Toolkit do UT é Qt 5. **Conferido em 2026-10-20: não instalados, mas disponíveis no `apt` do 26.10** (Qt 5.15.19, Lomiri Components 1.3.5908) | Médio | Caminho principal: instalar no host (T0). Reserva, em ordem: (1) container (imagem do `clickable`, ou **distrobox/toolbox com Ubuntu 24.04 ou Debian 13**) com acesso à tela e à GPU do host; (2) compilar o `lomiri-ui-toolkit`. Risco restante: o pacote do Debian é um *backport* (`1.3.6000~really1.3.5908`) e pode divergir do toolkit do aparelho; o T6 compara. O emulador (QEMU) não é afetado |
| cxx-qt com Qt 5.15 dá trabalho para compilar | Médio | T7 isolado e cedo; alternativa já provada: **qmetaobject** (usado pelo uDecibel). Última opção: Qt 5 em C++ fino chamando a CLI Rust |
| A camada de seleção não acha o item certo (itens sobrepostos, `Loader`, `Repeater`) | Médio | T8 inclui página com Repeater e Loader; registrar os limites |
| Toque via VNC chega como mouse e o Lomiri se comporta como desktop | Médio | T12 testa `virtio-multitouch` + `input-send-event` via QMP |

## Questões em aberto (precisam da sua resposta)

1. ~~Onde roda o M0~~ → **respondido:** tudo no Ubuntu 26.10 nativo (veja "Onde o M0 roda").
2. ~~Versão do Ubuntu na partição~~ → **respondido: Ubuntu 26.10.** Veja o risco "Qt 5 / Lomiri no Ubuntu 26.10".
3. ~~Repositório~~ → **respondido:** o uStudio fica no **GitHub (privado)**. Uma conta no **GitLab** é usada só para participar da comunidade UBports, onde ficam o UBports, o clickable, o Lomiri e a OpenStore: abrir issues, perguntar sobre os itens ⚠ (imagens da PDK, escala, logs) e, mais tarde, mandar correções. Onde o uStudio vai morar quando ficar público é decidido no lançamento.
4. ~~Corpus de teste (T5)~~ → **respondido:** o **app do usuário** (teste nº 1) + 5 apps de código aberto da OpenStore escolhidos para variar tamanho e estilo.
5. ~~App do usuário~~ → **respondido:** QML escrito à mão, rodado com o clickable e 100% funcional, que vai ser publicado no GitLab e na OpenStore (falta só o logo). É o caso real que motivou o uStudio: sem aparelho físico, não dava para saber as dimensões, as cores e o tamanho no celular. Ele entra em:
   - **T5:** primeiro do corpus (clonado do GitLab quando estiver público; antes disso, cópia local no Ubuntu).
   - **T6/T8:** aberto no canvas com o perfil Fairphone 5 e Volla 22, temas Ambiance e SuruDark.
   - **T13/T14:** instalado no emulador no lugar do app de exemplo do template.
   - **Regra:** os testes só leem e editam **cópias**. O projeto original nunca é alterado.
6. ~~Caminho ou URL do app do usuário~~ → **respondido:** é o **uDecibel**, em `~/Projetos/uDecibel` (decibelímetro, QML + Lomiri com motor em Rust via `qmetaobject`, GPLv3, para a OpenStore). Por ter backend Rust, ele também testa o caso "componente de plugin vira caixa cinza" no T5 e no T8.
7. ~~Tema no app do usuário~~ → **respondido:** o Mormacil entra no uDecibel só como **overlay privado**, e no projeto a fonte é só a Ubuntu. Ajustes do Medidor e exceções em [doc/tema-mormacil.md §12](../doc/tema-mormacil.md#12-propriedade-e-distribuição).
