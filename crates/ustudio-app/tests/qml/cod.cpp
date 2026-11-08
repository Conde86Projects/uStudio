// Painel Código: a lista Arquivos abre outro arquivo do projeto, Ctrl+S
// grava nele, Ver mudanças mostra o diff, Copiar põe o texto na área de
// transferência e uma página da lista abre no canvas.
#include <QClipboard>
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
    relatar("abre-na-pagina", chamar(raiz, "estado"), "qml/pages/LoginPage.qml|texto");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "▸ Arquivos"));
    QTest::qWait(30);
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "arquivo:clickable.yaml"));
    QTest::qWait(30);
    relatar("abre-arquivo", chamar(raiz, "estado"), "clickable.yaml|texto");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "Copiar"));
    relatar("copiar", QGuiApplication::clipboard()->text().trimmed(), "builder: pure-qml-cmake");
    // Digita no fim e grava com Ctrl+S.
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "editorTexto"));
    QTest::keyClick(&view, Qt::Key_End, Qt::ControlModifier);
    QTest::keyClick(&view, '#');
    QTest::keyClick(&view, Qt::Key_S, Qt::ControlModifier);
    QTest::qWait(30);
    relatar("ctrl-s", chamar(raiz, "chamadas"), "salvar clickable.yaml builder: pure-qml-cmake⏎#");
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "Ver mudanças"));
    QTest::qWait(30);
    relatar("diff", chamar(raiz, "estado"), "clickable.yaml|diff:+# nota");
    if (qEnvironmentVariableIsSet("CAPTURA")) view.grabWindow().save(qEnvironmentVariable("CAPTURA"));
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "arquivo:qml/pages/Sobre.qml"));
    QTest::qWait(30);
    relatar("pagina-no-canvas", chamar(raiz, "chamadas").split(",").last(), "abrir Sobre.qml");
    // Selecionar no canvas destaca a linha no código; limpar esconde.
    chamar(raiz, "trocarSel", "us:LoginPage.qml#1");
    QTest::qWait(50);
    relatar("destaca-linha", chamar(raiz, "linhaSel"), "2");
    relatar("destaque-visivel", chamar(raiz, "destaque"), "visivel");
    chamar(raiz, "trocarSel", "");
    QTest::qWait(50);
    relatar("limpa-linha", chamar(raiz, "linhaSel"), "-1");
    relatar("destaque-oculto", chamar(raiz, "destaque"), "oculto");
    // Outra página à vista: a linha do selecionado (da aberta) não marca
    // nada nela; voltar à aberta marca de novo.
    chamar(raiz, "trocarSel", "us:LoginPage.qml#1");
    QTest::qWait(50);
    chamar(raiz, "lerOutra", "Sobre.qml");
    QTest::qWait(50);
    relatar("outra-pagina-sem-destaque", chamar(raiz, "linhaSel"), "-1");
    chamar(raiz, "trocarSel", "");
    chamar(raiz, "trocarSel", "us:LoginPage.qml#1");
    QTest::qWait(50);
    relatar("outra-pagina-selecao-nova", chamar(raiz, "linhaSel"), "-1");
    chamar(raiz, "voltar");
    QTest::qWait(50);
    relatar("volta-destaca", chamar(raiz, "linhaSel"), "2");
    chamar(raiz, "trocarSel", "");
    QTest::qWait(50);
    // Editar no fim e salvar pisca a linha da última edição.
    QTest::mouseClick(&view, Qt::LeftButton, {}, ponto(raiz, "editorTexto"));
    QTest::keyClick(&view, Qt::Key_End, Qt::ControlModifier);
    QTest::keyClick(&view, '#');
    QTest::keyClick(&view, Qt::Key_S, Qt::ControlModifier);
    QTest::qWait(30);
    relatar("pisca-edicao", chamar(raiz, "linhaPiscada"), "2");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
