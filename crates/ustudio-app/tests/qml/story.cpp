// Verificação da M8.2 no motor QML real: Storyboard de verdade, pontes
// falsas. Prova a fila padrão, o arrasto com setas vivas, a miniatura
// fiel contra a caixa e o clique que abre a página.
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>

static int reprovado = 0;
static QStringList avisos;
static void capturar(QtMsgType tipo, const QMessageLogContext &, const QString &msg) {
    // Aviso de desempenho do Qt (quadro lento com a máquina ocupada): não é erro da cena.
    if (msg.contains("Last frame took")) return;
    // print() do QML é debug e passa; warning/crítica (Loader que não
    // monta, tipo quebrado) reprova com o texto.
    if (tipo == QtWarningMsg || tipo == QtCriticalMsg || tipo == QtFatalMsg) {
        avisos << msg;
    } else if (msg.contains("TypeError") || msg.contains("invalid context")) {
        avisos << msg;
    }
}

static QVariant chamar(QObject *obj, const char *funcao) {
    QVariant v;
    QMetaObject::invokeMethod(obj, funcao, Q_RETURN_ARG(QVariant, v));
    return v;
}

static QVariant chamar(QObject *obj, const char *funcao, const QString &arg) {
    QVariant v;
    QMetaObject::invokeMethod(obj, funcao, Q_RETURN_ARG(QVariant, v), Q_ARG(QVariant, arg));
    return v;
}

static void relatar(const char *nome, const QString &visto, const QString &esperado) {
    bool ok = visto == esperado;
    if (!ok) reprovado++;
    printf("%s %s: mostrou=[%s] esperado=[%s]\n", ok ? "PASS" : "FAIL", nome,
           qPrintable(visto), qPrintable(esperado));
}

int main(int argc, char **argv) {
    QGuiApplication app(argc, argv);
    setvbuf(stdout, nullptr, _IONBF, 0);
    qInstallMessageHandler(capturar);
    const QString cena = QString::fromLocal8Bit(argv[1]);
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) {
        printf("FAIL cena: sem janela\n");
        return 1;
    }
    QQuickItem *raiz = view.rootObject();
    // 1: parse separa nós, seta válida e alerta (quebrada fica fora).
    relatar("contar", chamar(raiz, "contar").toString(), "2|5|1");
    // 2: golden antes — fila padrão, A na origem.
    relatar("antes", chamar(raiz, "posAntes").toString(), "10,10");
    // 2b: a peça clicável da miniatura ganha a alça (a posição assenta depois do layout).
    QTest::qWait(900);
    relatar("alca", chamar(raiz, "temAlca").toString(), "true");
    relatar("alcas-de-acao", chamar(raiz, "alcasDeAcao").toString(), "true|true|false|true");
    relatar("ligar-acao", chamar(raiz, "ligarAcao").toString(), "ligar|us:A.qml#9@trailing.0|clicked|B.qml");
    // 2c: soltar a alça sobre uma página liga os dois.
    relatar("ligar", chamar(raiz, "ligarPorSoltar").toString(), "ligar|us:A.qml#2|clicked|B.qml");
    // 2d: soltar no vazio abre o menu e ainda não cria nada; o menu cria e liga.
    relatar("vazio", chamar(raiz, "soltarNoVazio").toString(), "us:A.qml#2|0");
    relatar("nova", chamar(raiz, "criarNova").toString().left(26), "nova|us:A.qml#2|clicked||P");
    // 2e: um clique na alça, sem arrastar, não faz nada.
    relatar("sem-arrasto", chamar(raiz, "soltarSemMover").toString(), "0|");
    // 2f: o × da seta tira o push do código.
    relatar("tirar", chamar(raiz, "tirarSeta").toString(), "desligar|us:A.qml#1|clicked|B.qml");
    // C2: a troca (⇄) é seta com modo próprio; o que só volta vira chip; o menu da seta e o do vazio mudam o modo.
    relatar("pop-e-troca", chamar(raiz, "popETroca").toString(), "push,trocar,push,push,push|true|true|false");
    relatar("menu-da-seta", chamar(raiz, "menuDaSeta").toString(), "nav:push,nav:voltar,remover");
    relatar("modo-trocar", chamar(raiz, "trocarModoTroca").toString(), "ligar|us:A.qml#1|clicked|trocar:B.qml");
    relatar("modo-voltar", chamar(raiz, "trocarModoVoltar").toString(), "ligar|us:A.qml#1|clicked|voltar");
    relatar("voltar-aqui", chamar(raiz, "voltarAqui").toString(), "ligar|us:A.qml#2|clicked|voltar|");
    relatar("tirar-volta", chamar(raiz, "tirarVolta").toString(), "desligar|us:A.qml#6|clicked|voltar");
    // Diálogos e folhas da página aparecem como chips tracejados no nó.
    relatar("overlay-no-mapa", chamar(raiz, "temOverlay").toString(), "true|true|false");
    // 2f2: soltar no vazio também cria Diálogo e Folha inferior ligados ao botão.
    relatar("dialogo-aqui", chamar(raiz, "criarDialogo").toString(), "overlay|us:A.qml#2|clicked|Dialog||Diálogo ");
    relatar("folha-aqui", chamar(raiz, "criarFolha").toString(), "overlay|us:A.qml#2|clicked|BottomEdge||Folha in");
    // 2g: cada página mostra suas variáveis como chips.
    relatar("chips", chamar(raiz, "temChip").toString(), "true|true");
    // 2h: botão sobre variável bool oferece 3 ações; a escolhida vai para o código.
    relatar("botao-em-bool", chamar(raiz, "botaoNoChipBool").toString(), "true|3");
    relatar("acao", chamar(raiz, "escolherAcao").toString(), "variavel|us:A.qml#2|clicked|logado|alternar");
    // 2i: Interruptor sobre bool só oferece "ligar o valor"; sobre int, recusa; de outra página, recusa.
    relatar("chave-em-bool", chamar(raiz, "chaveNoChipBool").toString(), "true|1");
    relatar("chave-em-int", chamar(raiz, "chaveNoChipInt").toString(), "false|0|Interruptor");
    relatar("outra-pagina", chamar(raiz, "botaoNoChipDeOutraPagina").toString(), "false|0|A variável ");
    // Condição na seta: rótulos, painel (variáveis bool, For, destinos), gestos e o clique de verdade num chip.
    relatar("rotulos-condicionais", chamar(raiz, "rotulosCondicionais").toString(), "se logado · entra|senão · entra|↩ se não logado · sai");
    relatar("painel-opcoes", chamar(raiz, "opcoesDoPainel").toString(), "logado,B.qml,B.qml|quando:logado,for:verdadeiro,se:B.qml,senao:B.qml|true|false");
    relatar("painel-sem-variavel", chamar(raiz, "painelDaSetaSemVariavel").toString(), "false|Crie uma variável Sim/Não no + da página para usar uma condição.");   // o app tem uma Sim/Não: a condição já é possível
    relatar("painel-gestos", chamar(raiz, "gestosDoPainel").toString(),
            "condicao|us:A.qml#7|clicked|variavel|termos,condicao|us:A.qml#7|clicked|remover|,condicao|us:A.qml#7|clicked|inverter|,"
            "condicao|us:A.qml#7|clicked|destino|voltar,condicao|us:A.qml#7|clicked|tirar-senao|,condicao|us:A.qml#7|clicked|senao|voltar,"
            "condicao|us:A.qml#7|clicked|destino|trocar:B.qml,condicao|us:A.qml#7|clicked|senao|voltar,condicao|us:A.qml#1|clicked|se|logado");
    chamar(raiz, "abrirPainelDaSeta");
    for (const char *chip : {"pq:se:voltar", "pq:senao:nada"}) {
        QString pos = chamar(raiz, "centroDe", QString(chip)).toString();
        QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(pos.split(",")[0].toInt(), pos.split(",")[1].toInt()));
        QTest::qWait(30);
    }
    relatar("painel-clique-no-chip", chamar(raiz, "chamadasDoPainel").toString(),
            "condicao|us:A.qml#7|clicked|destino|voltar,condicao|us:A.qml#7|clicked|tirar-senao|");
    relatar("painel-fecha", chamar(raiz, "fecharPainel").toString(), "false");
    // Fila quebra em linhas; clicar no vazio fecha a caixa "Nova variável" (antes do zoom, que rola o mapa).
    relatar("fila-em-linhas", chamar(raiz, "fila").toString(), "410,10|10,true");
    relatar("form-abre", chamar(raiz, "abrirFormTeste").toString(), "A.qml");
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(560, 430));
    QTest::qWait(50);
    relatar("clique-no-vazio-fecha-form", chamar(raiz, "formAberto").toString(), "");
    // 2j: o + cria a variável com nome e tipo.
    relatar("zoom", chamar(raiz, "zoomTeste").toString(), "1.25|1.25|2|0.25|1");
    relatar("criar-variavel", chamar(raiz, "criarVariavelPeloForm").toString(), "criar|A.qml|ativo|real|0");
    // Variáveis do app: faixa, criar/tirar com "@app", alça solta no chip (de peça de outra página), painel.
    relatar("app-faixa", chamar(raiz, "faixaDoApp").toString(), "true|true|true|true");
    relatar("app-criar", chamar(raiz, "criarVariavelDoApp").toString(), "criar|@app|token|bool|Variável token criada no app.");
    relatar("app-tirar", chamar(raiz, "tirarVariavelDoApp").toString(), "removervar|@app|sessao|Variável ");
    relatar("app-botao-no-chip", chamar(raiz, "botaoNoChipDoApp").toString(), "true|3");
    relatar("app-alternar", chamar(raiz, "ligarAoApp").toString(), "variavel|us:B.qml#1|clicked|AppVars.sessao|alternar");
    relatar("app-chave-em-int", chamar(raiz, "chaveNoChipDoAppInt").toString(), "false|0|Interruptor");
    relatar("app-painel", chamar(raiz, "painelComApp").toString(), "sempre,logado,termos,app · sessao|quando:AppVars.sessao|se não sessao (app)|se sessao (app)|se logado");
    // 3: golden depois — arrasto move e a seta sobrevive.
    relatar("depois", chamar(raiz, "moverDepois").toString(), "120,80|5");
    // 4: miniatura fiel monta; sem URL cai na caixa.
    relatar("miniaturas", chamar(raiz, "miniaturas").toString(), "true|true");
    // 5: clique na miniatura abre a página e volta ao canvas.
    relatar("abrir", chamar(raiz, "abrir").toString(), "A.qml|canvas");
    // 6: nenhum aviso do QML no caminho novo.
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
