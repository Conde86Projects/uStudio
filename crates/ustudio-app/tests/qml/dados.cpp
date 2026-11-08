// Bloco Dados do painel: liga a ListView a um arquivo de assets e lembra o
// valor de um campo no celular (gravando o padrão quando falta).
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
    auto escolher = [&](const char *tipo, const char *chave, const char *id) {
        QVariant v;
        QMetaObject::invokeMethod(raiz, "escolher", Q_RETURN_ARG(QVariant, v),
                                  Q_ARG(QVariant, QString(tipo)), Q_ARG(QVariant, QString(chave)),
                                  Q_ARG(QVariant, QString(id)));
        QTest::qWait(30);
        return v.toString();
    };
    auto achar = [&](const char *nome) -> QQuickItem * {
        QList<QQuickItem *> itens;
        juntar(qobject_cast<QQuickItem *>(raiz), itens);
        for (QQuickItem *i : itens)
            if (i->objectName() == nome) return i;
        return nullptr;
    };
    // Peça sem dado nem valor para lembrar: o bloco some.
    relatar("label-sem-bloco", escolher("Label", "us:A.qml#2", "titulo"), "false|");
    // ListView: lista os arquivos de assets; escolher liga e reseleciona.
    relatar("lista-arquivos", escolher("ListView", "us:A.qml#1", "lista"), "true|itens.json,ficha.xml");
    QQuickItem *arq = achar("dadosArquivo");
    if (arq) QMetaObject::invokeMethod(arq, "escolhido", Q_ARG(QString, QString("itens.json")));
    QTest::qWait(30);
    relatar("lista-liga", chamar(raiz, "estado"),
            QString::fromUtf8("modelo us:A.qml#1 itens.json|us:A.qml#9|Lista ligada a itens.json: um item por registro."));
    // Campo sem `text:`: sugere o nome, grava o padrão e liga.
    escolher("TextField", "us:A.qml#3", "emailField");
    QQuickItem *campo = achar("dadosChave");
    relatar("campo-sugestao", campo ? campo->property("text").toString() : "sem campo", "emailField_text");
    clicar(raiz, "Lembrar");
    relatar("campo-lembra", chamar(raiz, "estado").section("|", 0, 0),
            "chave us:A.qml#3 emailField_text,lembrar emailField_text text texto,definir text [],lembrar emailField_text text texto");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
