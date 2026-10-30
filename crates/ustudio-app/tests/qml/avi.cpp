// Central de Alertas no motor QML real: Avisos de verdade, ponte falsa.
// Prova que os avisos têm corpo, não cobrem a barra, a gaveta rola e
// segura o clique, e o que o Rust publica chega à tela.
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>

static int reprovado = 0;
static QStringList queixas;
static void capturar(QtMsgType, const QMessageLogContext &, const QString &msg) {
    if (msg.contains("TypeError") || msg.contains("ReferenceError") || msg.contains("Unable"))
        queixas << msg;
}

static QString chamar(QObject *o, const char *f, const QString &a = QString()) {
    QVariant v;
    if (a.isNull()) QMetaObject::invokeMethod(o, f, Q_RETURN_ARG(QVariant, v));
    else QMetaObject::invokeMethod(o, f, Q_RETURN_ARG(QVariant, v), Q_ARG(QVariant, a));
    return v.toString();
}

static void chegar(QObject *o, const char *metodo, const char *id, const char *nivel, const char *texto) {
    QMetaObject::invokeMethod(o, metodo, Q_ARG(QVariant, QString(id)), Q_ARG(QVariant, QString(nivel)),
                              Q_ARG(QVariant, QString(texto)));
}

static void relatar(const char *nome, const QString &visto, const QString &esperado) {
    bool ok = visto == esperado;
    if (!ok) reprovado++;
    printf("%s %s: mostrou=[%s] esperado=[%s]\n", ok ? "PASS" : "FAIL", nome, qPrintable(visto),
           qPrintable(esperado));
}

int main(int argc, char **argv) {
    QGuiApplication app(argc, argv);
    setvbuf(stdout, nullptr, _IONBF, 0);
    qInstallMessageHandler(capturar);
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(QString::fromLocal8Bit(argv[1])));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view) || !view.rootObject()) {
        printf("FAIL cena: sem janela: %s\n", qPrintable(queixas.join(" | ")));
        return 1;
    }
    QQuickItem *r = view.rootObject();
    const QString ok = "altura-ok|separados|largura-ok|abaixo-da-barra";

    chegar(r, "chegar", "1", "critico", "Falhou ao gravar o arquivo de propriedades do projeto aberto agora");
    chegar(r, "chegar", "2", "critico", "Outro aviso");
    QTest::qWait(50);
    relatar("banners-com-corpo", chamar(r, "medir", "banner"), "2|" + ok);

    // O que o Rust publica (sem signal) aparece como banner ao atualizar.
    chegar(r, "publicar", "3", "critico", "Publicado pelo Rust");
    QMetaObject::invokeMethod(r, "atualizar");
    QTest::qWait(50);
    relatar("publicado-no-rust-aparece", QString::number(chamar(r, "medir", "banner").section('|', 0, 0).toInt()), "3");
    QMetaObject::invokeMethod(r, "atualizar");
    QTest::qWait(50);
    relatar("sem-repetir-banner", QString::number(chamar(r, "medir", "banner").section('|', 0, 0).toInt()), "3");

    // Gaveta: cartões com corpo, rola com muitos, segura o clique.
    for (int i = 10; i < 40; i++) chegar(r, "publicar", qPrintable(QString::number(i)), "aviso", "Mais um aviso");
    r->setProperty("gaveta", true);
    QMetaObject::invokeMethod(r, "atualizar");
    QTest::qWait(50);
    relatar("gaveta-com-corpo", chamar(r, "medir", "cartaoAviso").section('|', 1, 2), "altura-ok|separados");
    relatar("gaveta-rola", chamar(r, "rolavel"), "rola");
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(view.width() - 100, view.height() - 40));
    QTest::qWait(50);
    relatar("gaveta-segura-clique", r->property("cliquesAtras").toString(), "0");
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(100, view.height() - 40));
    QTest::qWait(50);
    relatar("fora-da-gaveta-passa", r->property("cliquesAtras").toString(), "1");

    QMetaObject::invokeMethod(r, "dispensarTudo");
    QTest::qWait(50);
    relatar("limpar-tudo", chamar(r, "contar", "cartaoAviso"), "0");

    relatar("sem-queixas", queixas.join(" | "), "");
    return reprovado == 0 ? 0 : 1;
}
