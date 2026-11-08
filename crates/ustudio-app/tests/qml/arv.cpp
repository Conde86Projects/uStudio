// Árvore: a seta recolhe/expande, o recolhido volta do disco ao abrir a
// página e cada troca grava (`arvore_fechados`/`arvore_gravar`).
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>

static int reprovado = 0;
static QStringList avisos;
static void capturar(QtMsgType, const QMessageLogContext &, const QString &msg) {
    if (msg.contains("TypeError") || msg.contains("ReferenceError")) avisos << msg;
}

static QString chamar(QObject *obj, const char *funcao, const QString &arg = QString()) {
    QVariant v;
    if (arg.isNull())
        QMetaObject::invokeMethod(obj, funcao, Q_RETURN_ARG(QVariant, v));
    else
        QMetaObject::invokeMethod(obj, funcao, Q_RETURN_ARG(QVariant, v), Q_ARG(QVariant, arg));
    return v.toString();
}

static QPoint ponto(QObject *raiz, const QString &nome) {
    QStringList p = chamar(raiz, "centro", nome).split(",");
    return QPoint(p[0].toInt(), p[1].toInt());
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
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(QString::fromLocal8Bit(argv[1])));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) {
        printf("FAIL cena: sem janela\n");
        return 1;
    }
    QObject *raiz = view.rootObject();
    QTest::qWait(100);
    // O `form` volta recolhido do disco; o filho some.
    relatar("comeca-fechado", chamar(raiz, "seta", "us:A.qml#2"), "▸");
    relatar("filho-oculto", chamar(raiz, "ocultas"), "false,false,true,false");
    // Abrir pela seta mostra o filho e grava a lista vazia.
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "seta:us:A.qml#2"));
    QTest::qWait(50);
    relatar("abre-seta", chamar(raiz, "seta", "us:A.qml#2"), "▾");
    relatar("filho-visivel", chamar(raiz, "ocultas"), "false,false,false,false");
    relatar("grava-abriu", chamar(raiz, "gravados"), "gravar ");
    // Fechar de novo grava o `form`.
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "seta:us:A.qml#2"));
    QTest::qWait(50);
    relatar("fecha-seta", chamar(raiz, "seta", "us:A.qml#2"), "▸");
    relatar("grava-fechou", chamar(raiz, "gravados").split("|").last(), "gravar form");
    relatar("estrutura-esquece", chamar(raiz, "mudarEstrutura"), "form");
    relatar("estrutura-grava", chamar(raiz, "gravados"), "gravar form");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
