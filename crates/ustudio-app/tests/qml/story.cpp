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
    relatar("contar", chamar(raiz, "contar").toString(), "2|1|1");
    // 2: golden antes — fila padrão, A na origem.
    relatar("antes", chamar(raiz, "posAntes").toString(), "10,10");
    // 3: golden depois — arrasto move e a seta sobrevive.
    relatar("depois", chamar(raiz, "moverDepois").toString(), "120,80|1");
    // 4: miniatura fiel monta; sem URL cai na caixa.
    relatar("miniaturas", chamar(raiz, "miniaturas").toString(), "true|true");
    // 5: clique na miniatura abre a página e volta ao canvas.
    relatar("abrir", chamar(raiz, "abrir").toString(), "A.qml|canvas");
    // 6: nenhum aviso do QML no caminho novo.
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
