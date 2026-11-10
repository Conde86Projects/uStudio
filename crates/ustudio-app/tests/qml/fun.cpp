// Ações das Funções: o botão do diálogo da página e o campo de URL,
// estado ou JavaScript chamam a ponte com o primeiro sinal.
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>
#include <string>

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
    // Só o diálogo com id vira botão (o sem id não tem como abrir).
    relatar("dialogo-sem-id", ponto(raiz, "▢ Abrir Dialog (sem id)") == QPoint(-1, -1) ? "fora" : "dentro", "fora");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "▢ Abrir aviso"));
    QTest::qWait(30);
    relatar("abrir-dialogo", chamar(raiz, "chamadas"), "dialogo clicked aviso open");
    // Estado: escolhe o tipo, digita e Enter; o campo esvazia.
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "tipoAcao:estado"));
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "valorAcao"));
    for (char c : std::string("enviando")) QTest::keyClick(&view, c);
    QTest::keyClick(&view, Qt::Key_Return);
    QTest::qWait(30);
    relatar("estado", chamar(raiz, "chamadas").split(",").last(), "acao clicked estado enviando");
    // Troca para URL e grava pelo +.
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "tipoAcao:url"));
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "valorAcao"));
    for (char c : std::string("https://ubports.com")) QTest::keyClick(&view, c);
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "+"));
    QTest::qWait(30);
    relatar("url", chamar(raiz, "chamadas").split(",").last(), "acao clicked url https://ubports.com");
    // Peças da página com id viram ações do clique (mídia, foto, vibrar,
    // Bluetooth); a sem id fica de fora.
    relatar("midia-sem-id", ponto(raiz, "pecaAcao:Audio (sem id):play") == QPoint(-1, -1) ? "fora" : "dentro", "fora");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "pecaAcao:som:pause"));
    QTest::qWait(30);
    relatar("midia", chamar(raiz, "chamadas").split(",").last(), "playback som pause");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "pecaAcao:camera:foto"));
    QTest::qWait(30);
    relatar("camera", chamar(raiz, "chamadas").split(",").last(), "camera camera assets/camera.jpg");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "pecaAcao:toque:vibrar"));
    QTest::qWait(30);
    relatar("haptico", chamar(raiz, "chamadas").split(",").last(), "haptico toque");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "pecaAcao:radio:buscar"));
    QTest::qWait(30);
    relatar("bluetooth", chamar(raiz, "chamadas").split(",").last(), "bluetooth radio");
    if (qEnvironmentVariableIsSet("CAPTURA")) view.grabWindow().save(qEnvironmentVariable("CAPTURA"));
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
