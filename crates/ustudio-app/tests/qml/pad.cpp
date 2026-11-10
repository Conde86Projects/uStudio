// Padrões › Loja: "Gerar manifestos…" abre o formulário, grava pela
// ponte e fecha; com erro, mostra a mensagem e o formulário fica.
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
    relatar("formulario-fechado", chamar(raiz, "visivel", "manifestoAppId"), "nao");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "gerarManifestos"));
    QTest::qWait(30);
    relatar("formulario-abre", chamar(raiz, "visivel", "manifestoAppId"), "sim");
    // Sem app-id: a ponte recusa, a mensagem aparece e o formulário fica.
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "manifestoGerar"));
    QTest::qWait(30);
    relatar("erro-fica", chamar(raiz, "visivel", "manifestoAppId") + "|" + chamar(raiz, "mensagem").left(21),
            "sim|erro: app id inválido");
    chamar(raiz, "escrever", "manifestoAppId=meuapp.eu");
    chamar(raiz, "escrever", "manifestoNome=Meu App");
    chamar(raiz, "escrever", "manifestoDescricao=Um app de teste");
    chamar(raiz, "escrever", "manifestoMantenedor=Eu <eu@exemplo.com>");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "manifestoGerar"));
    QTest::qWait(30);
    relatar("gera", chamar(raiz, "chamadas").split(",").last(),
            "meuapp.eu|Meu App|Um app de teste|1.0.0|Eu <eu@exemplo.com>|ubuntu-sdk-20.04.1");
    relatar("fecha", chamar(raiz, "visivel", "manifestoAppId"), "nao");
    relatar("mensagem", chamar(raiz, "mensagem"), "Manifestos gravados: manifest.json, meuapp.eu.apparmor, meuapp.eu.desktop.");
    if (qEnvironmentVariableIsSet("CAPTURA")) view.grabWindow().save(qEnvironmentVariable("CAPTURA"));
    // De novo, escolhendo UT 24.04: o framework segue a escolha.
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "gerarManifestos"));
    QTest::qWait(30);
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "UT 24.04"));
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "manifestoGerar"));
    QTest::qWait(30);
    relatar("framework", chamar(raiz, "chamadas").split(",").last().section("|", 5), "ubuntu-touch-24.04-1.x");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
