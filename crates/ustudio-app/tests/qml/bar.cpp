// Barra do aparelho do Canvas: girar, tirar a moldura, teclado, tema e câmera.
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

static QString chamar(QObject *obj, const char *funcao) {
    QVariant v;
    QMetaObject::invokeMethod(obj, funcao, Q_RETURN_ARG(QVariant, v));
    return v.toString();
}

static void relatar(const char *nome, const QString &visto, const QString &esperado) {
    bool ok = visto == esperado;
    if (!ok) reprovado++;
    printf("%s %s: mostrou=[%s] esperado=[%s]\n", ok ? "PASS" : "FAIL", nome,
           qPrintable(visto), qPrintable(esperado));
}

static void clicar(QQuickView &view, QObject *raiz, const char *botao) {
    QVariant v;
    QMetaObject::invokeMethod(raiz, "centro", Q_RETURN_ARG(QVariant, v), Q_ARG(QVariant, botao));
    QStringList xy = v.toString().split(',');
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(xy[0].toInt(), xy[1].toInt()));
    QTest::qWait(30);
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
    relatar("inicial", chamar(raiz, "estado"), "false|true|false");
    clicar(view, raiz, "botaoGirar");
    relatar("girar", chamar(raiz, "estado"), "true|true|false");
    clicar(view, raiz, "botaoGirar");
    relatar("girar-volta", chamar(raiz, "estado"), "false|true|false");
    clicar(view, raiz, "botaoMoldura");
    relatar("tirar-moldura", chamar(raiz, "estado"), "false|false|false");
    clicar(view, raiz, "botaoTeclado");
    relatar("teclado", chamar(raiz, "estado"), "false|false|true");
    clicar(view, raiz, "botaoTemaClaroEscuro");
    clicar(view, raiz, "botaoCamera");
    relatar("tema-e-camera", raiz->property("eventos").toString(), "tema:Ambiance;camera;");
    relatar("sem-aparelho-desliga", chamar(raiz, "semPerfil"), "false|false|true");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
