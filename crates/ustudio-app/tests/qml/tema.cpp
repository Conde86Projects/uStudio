// Painel de Tema no motor QML real: cliques e teclas de verdade.
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>

static QQuickView *V;
static QQuickItem *R;
static QQuickItem *item(const QVariant &v) { return qobject_cast<QQuickItem *>(v.value<QObject *>()); }
static QQuickItem *js(const char *f, const QString &a) {
    QVariant v;
    QMetaObject::invokeMethod(R, f, Q_RETURN_ARG(QVariant, v), Q_ARG(QVariant, a));
    return item(v);
}
static void clicar(QQuickItem *it) {
    QTest::mouseClick(V, Qt::LeftButton, {}, it->mapToScene(QPointF(it->width() / 2, it->height() / 2)).toPoint());
    QTest::qWait(80);
}
static void digitar(QQuickItem *t, const char *s) {
    clicar(t);
    QTest::keyClick(V, Qt::Key_A, Qt::ControlModifier);
    for (const char *c = s; *c; ++c) QTest::keyClick(V, *c);
    QTest::keyClick(V, Qt::Key_Return);
    QTest::qWait(80);
}

static bool cenario(const QString &cena, const QString &nome) {
    QQuickView view;
    V = &view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) return false;
    R = view.rootObject();
    QString esperado, obtido;
    if (nome == "um-valor") {
        // Cor sem valor: o hex vale para os dois temas.
        digitar(js("campo", "claro:textoPrincipal"), "#111111");
        esperado = "definir:textoPrincipal|#111111|#111111";
    } else if (nome == "claro-e-escuro") {
        clicar(js("porNome", "igual:textoPrincipal"));
        digitar(js("campo", "escuro:textoPrincipal"), "#ffffff");
        digitar(js("campo", "claro:textoPrincipal"), "#111111");
        esperado = "definir:textoPrincipal|#111111|#ffffff";
    } else if (nome == "ja-separada") {
        // primaria vem com claro e escuro diferentes: campos separados.
        bool ok = js("campo", "escuro:primaria") != nullptr;
        printf("%s %s\n", ok ? "PASS" : "FAIL", qPrintable(nome));
        return ok;
    } else if (nome == "comecar-de") {
        QQuickItem *sel = js("porNome", "comecarDe");
        clicar(sel);
        QVariant v;
        QMetaObject::invokeMethod(R, "opcoesAbertas", Q_RETURN_ARG(QVariant, v), Q_ARG(QVariant, QVariant::fromValue<QObject *>(sel)));
        auto ops = v.toList();
        if (ops.isEmpty()) { printf("FAIL %s: menu vazio\n", qPrintable(nome)); return false; }
        clicar(item(ops[0]));
        auto c = R->property("chamadas").toStringList();
        bool ok = c == QStringList{"pronta:Ubuntu (laranja)"};
        printf("%s %s: %s\n", ok ? "PASS" : "FAIL", qPrintable(nome), qPrintable(c.join(" / ").left(140)));
        return ok;
    } else if (nome == "tema-do-app") {
        clicar(js("porNome", "temaApp:SuruDark"));
        obtido = R->property("temaPedido").toString();
        bool ok = obtido == "SuruDark";
        printf("%s %s: %s\n", ok ? "PASS" : "FAIL", qPrintable(nome), qPrintable(obtido));
        return ok;
    } else if (nome == "personalizada") {
        // `borda` não está nos grupos: aparece em Personalizadas, renomeável.
        digitar(js("campo", "nomeCor:borda"), "contorno");
        esperado = "renomear:borda>contorno";
    }
    obtido = R->property("chamadas").toStringList().join(" / ");
    bool ok = obtido == esperado;
    printf("%s %s: %s\n", ok ? "PASS" : "FAIL", qPrintable(nome), qPrintable(obtido));
    return ok;
}

int main(int argc, char **argv) {
    QGuiApplication app(argc, argv);
    setvbuf(stdout, nullptr, _IONBF, 0);
    const QString cena = QString::fromLocal8Bit(argv[1]);
    bool ok = true;
    for (auto n : {"um-valor", "claro-e-escuro", "ja-separada", "comecar-de", "tema-do-app", "personalizada"})
        ok &= cenario(cena, n);
    return ok ? 0 : 1;
}
