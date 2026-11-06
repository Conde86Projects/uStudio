// Menu do componente no canvas: clique direito de verdade seleciona e pede
// o menu com os pais; Excluir chama a ponte e limpa a seleção.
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
    // Botão direito sobre o Rectangle (dentro da Column em 20,20).
    QTest::mouseClick(&view, Qt::RightButton, {}, QPoint(50, 40));
    QTest::qWait(50);
    relatar("direito-seleciona-e-pede-menu", chamar(raiz, "estado"), "us:A.qml#2|form");
    relatar("excluir", chamar(raiz, "excluir"),
            "true||excluir us:A.qml#2|caixa · Rectangle excluído (Desfazer volta).");
    // Botão direito no vazio não pede menu nem seleciona.
    raiz->setProperty("menu", "");
    QTest::mouseClick(&view, Qt::RightButton, {}, QPoint(380, 280));
    QTest::qWait(50);
    relatar("direito-no-vazio", chamar(raiz, "estado"), "|");
    // Botão direito no item "caixa" da Árvore (2ª linha: y 20 + 26 + 12).
    raiz->setProperty("menu", "");
    QTest::mouseClick(&view, Qt::RightButton, {}, QPoint(300, 58));
    QTest::qWait(50);
    relatar("arvore-direito", chamar(raiz, "estado"), "us:A.qml#2|arvore:form");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
