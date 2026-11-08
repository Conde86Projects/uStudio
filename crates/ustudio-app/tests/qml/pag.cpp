// Painel Páginas: ⧉ duplica, × de página aberta por outra pede o segundo
// clique, e a aba Componentes abre, cria e apaga (com o mesmo aviso).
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

// Itens na árvore visual (os do Repeater não são filhos QObject).
static void juntar(QQuickItem *i, QList<QQuickItem *> &saida) {
    saida << i;
    for (QQuickItem *f : i->childItems()) juntar(f, saida);
}

// Clica no n-ésimo botão visível com esse texto (ordem da árvore).
static void clicar(QObject *raiz, const QString &texto, int n = 0) {
    QList<QQuickItem *> itens;
    juntar(qobject_cast<QQuickItem *>(raiz), itens);
    for (QQuickItem *b : itens) {
        if (!b->isVisible() || b->metaObject()->indexOfSignal("clicked()") < 0) continue;
        if (b->property("text").toString() != texto) continue;
        if (n-- == 0) {
            QMetaObject::invokeMethod(b, "clicked");
            QTest::qWait(30);
            return;
        }
    }
    printf("FAIL sem botão %s\n", qPrintable(texto));
    reprovado++;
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
    // A inicial tem o ⌂ em destaque; o ⌂ de outra página troca a marca.
    relatar("inicial-marcada", chamar(raiz, "iniciais"), "LoginPage.qml");
    clicar(raiz, QString::fromUtf8("⌂"), 1);
    relatar("inicial-troca", chamar(raiz, "estado") + chamar(raiz, "iniciais"), "inicial Sobre.qml|LoginPage.qml|Sobre.qml");
    clicar(raiz, QString::fromUtf8("⧉"));
    relatar("duplicar", chamar(raiz, "estado"), "duplicar LoginPage.qml|LoginPageCopia.qml|");
    clicar(raiz, QString::fromUtf8("×"), 1);
    relatar("apagar-avisa", chamar(raiz, "estado"),
            QString::fromUtf8("|LoginPageCopia.qml|Sobre é aberta por LoginPage.qml. Clique × de novo para apagar."));
    clicar(raiz, QString::fromUtf8("×"), 1);
    relatar("apagar-confirma", chamar(raiz, "estado"), "apagar Sobre.qml|LoginPage.qml|");
    clicar(raiz, QString::fromUtf8("×"), 0);
    relatar("apagar-sem-aviso", chamar(raiz, "estado"), "apagar LoginPage.qml|LoginPage.qml|");
    clicar(raiz, "Componentes");
    clicar(raiz, "Rodape");
    relatar("comp-abrir", chamar(raiz, "estado"), "abrir Rodape.qml|Rodape.qml|");
    clicar(raiz, QString::fromUtf8("×"), 0);
    relatar("comp-apagar-avisa", chamar(raiz, "estado"),
            QString::fromUtf8("|Rodape.qml|Cartao é usado em LoginPage.qml. Clique × de novo para apagar."));
    clicar(raiz, QString::fromUtf8("×"), 0);
    relatar("comp-apagar", chamar(raiz, "estado"), "apagar Cartao.qml|LoginPage.qml|");
    QObject *campo = raiz->findChild<QObject *>("novaNome");
    if (campo) campo->setProperty("text", "Novo");
    clicar(raiz, "+");
    relatar("comp-criar", chamar(raiz, "estado"), "criar Novo|Novo.qml|");
    clicar(raiz, QString::fromUtf8("⧉"), 0);
    relatar("comp-duplicar", chamar(raiz, "estado"), "duplicar Cartao.qml|CartaoCopia.qml|");
    // ✎ abre o campo com o nome; Enter renomeia.
    clicar(raiz, QString::fromUtf8("✎"), 1);
    QList<QQuickItem *> itens;
    juntar(qobject_cast<QQuickItem *>(raiz), itens);
    QQuickItem *campoNome = nullptr;
    for (QQuickItem *i : itens)
        if (i->isVisible() && QString(i->metaObject()->className()).contains("TextInput")
            && i->property("text").toString() == "Rodape")
            campoNome = i;
    if (campoNome) {
        campoNome->setProperty("text", "Base");
        QMetaObject::invokeMethod(campoNome, "accepted");
        QTest::qWait(30);
    }
    relatar("comp-renomear", (campoNome ? QString() : QString("sem campo|")) + chamar(raiz, "estado"),
            "renomear Rodape.qml Base|CartaoCopia.qml|");
    clicar(raiz, QString::fromUtf8("Páginas"));
    clicar(raiz, "Sobre");
    relatar("volta-paginas", chamar(raiz, "estado"), "abrir_pagina Sobre.qml|Sobre.qml|");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
