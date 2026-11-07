// Ficha da Paleta: parar o mouse numa peça abre a ficha (o que faz,
// propriedades e link); sair da peça fecha.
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
    // A 1ª peça, Botão (o primeiro movimento entra, o segundo paira).
    int y = chamar(raiz, "pecaY").toInt();
    QTest::mouseMove(&view, QPoint(60, y - 2));
    QTest::qWait(20);
    QTest::mouseMove(&view, QPoint(62, y));
    QTest::qWait(200);
    relatar("ficha-espera", chamar(raiz, "ficha"), "fechada");
    QTest::qWait(500);
    relatar("ficha-abre", chamar(raiz, "ficha"),
            "Botão · Button|Botão de ação com texto ou ícone; reage ao toque pelo clicked.|https://exemplo/botao|Cor de fundo, Cor do contorno, Degradê, Peso da fonte");
    // CAPTURA=arquivo.png guarda a ficha aberta (para conferir o visual).
    if (qEnvironmentVariableIsSet("CAPTURA")) view.grabWindow().save(qEnvironmentVariable("CAPTURA"));
    // Mouse longe (nem peça nem ficha): fecha.
    QTest::mouseMove(&view, QPoint(100, 280));
    QTest::qWait(20);
    QTest::mouseMove(&view, QPoint(102, 282));
    QTest::qWait(500);
    relatar("ficha-fecha", chamar(raiz, "ficha"), "fechada");
    // A busca acha o dropdown pelo nome comum (palavras de busca do catálogo).
    relatar("busca-dropdown", chamar(raiz, "buscar", "dropdown"), "Lista suspensa");
    relatar("busca-combo", chamar(raiz, "buscar", "COMBO"), "Lista suspensa");
    relatar("busca-vazia", chamar(raiz, "buscar", ""), "Botão,Rótulo");
    relatar("meus-componentes", chamar(raiz, "meus"), "Básicos,Entrada|Básicos,Entrada,Meus componentes|Cartao");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
