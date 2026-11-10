// Verificação da M6.3 no motor QML real: Dispositivos e Configuracoes de
// verdade, conf falsa com valor() por campo. Prova que a forma mostra os
// mesmos padrões sem interpretar protocolo interno no QML.
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>
#include <string>

static int reprovado = 0;
static QStringList avisos;
static void capturar(QtMsgType, const QMessageLogContext &, const QString &msg) {
    if (msg.contains("TypeError") || msg.contains("invalid context")) avisos << msg;
}

static QVariant chamar(QObject *obj, const char *funcao) {
    QVariant v;
    QMetaObject::invokeMethod(obj, funcao, Q_RETURN_ARG(QVariant, v));
    return v;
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
    const QString cena = QString::fromLocal8Bit(argv[1]);
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) {
        printf("FAIL cena: sem janela\n");
        return 1;
    }
    QQuickItem *raiz = view.rootObject();
    // 1: erro no 2o campo não aplica nada (tudo-ou-nada, forma intacta).
    chamar(raiz, "abrirDispErro");
    QQuickItem *ram = raiz->findChild<QQuickItem *>("campoRam");
    QQuickItem *cpus = raiz->findChild<QQuickItem *>("campoCpus");
    QString erro;
    if (ram && cpus) {
        erro = ram->property("text").toString() + "|" + cpus->property("text").toString();
    }
    relatar("padroes-erro", erro, "3072|4");
    // 2: ajustes com erro não adota "erro: ..." como texto.
    relatar("ajustes-erro", chamar(raiz, "abrirAjustesErro").toString(), "erro: falha|");
    // 3: abrir() preenche ram/cpus pelos valor() da conf.
    chamar(raiz, "abrirDisp");
    QString visto;
    if (ram && cpus) {
        visto = ram->property("text").toString() + "|" + cpus->property("text").toString();
    }
    relatar("padroes", visto, "2048|2");
    // 2: ajustes com os 13 campos byte a byte.
    QString ajust = chamar(raiz, "abrirAjustes").toString();
    relatar("ajustes", ajust,
            "~/uStudio|pt-BR|escuro|gu|true|true||2048|2|software|true|clickable|all");
    // 4: baixar mostra o progresso e depois o verificado (fundo falso).
    QQuickItem *estado = nullptr;
    chamar(raiz, "baixarImagem");
    estado = raiz->findChild<QQuickItem *>("estadoImagem");
    relatar("baixar-progresso",
            estado ? estado->property("text").toString() : QString("sem item"),
            "baixando 45% (1,0 MB)");
    chamar(raiz, "baixarPronto");
    estado = raiz->findChild<QQuickItem *>("estadoImagem");
    relatar("baixar-pronto",
            estado ? estado->property("text").toString() : QString("sem item"),
            "verificado (4 MB)");
    // 6: parar no meio de um número ("1" a caminho de "1024") não desfaz o
    // que se digita; o erro aparece e some quando o valor fica válido.
    {
        chamar(raiz, "soAjustes");
        QQuickItem *campoRam = qobject_cast<QQuickItem *>(chamar(raiz, "ramAjustes").value<QObject *>());
        if (!campoRam) {
            relatar("ajustes-pausa", "sem campo", "");
        } else {
            QPoint c = campoRam->mapToScene(QPointF(campoRam->width() / 2, campoRam->height() / 2)).toPoint();
            QTest::mouseClick(&view, Qt::LeftButton, {}, c);
            QTest::keyClick(&view, Qt::Key_A, Qt::ControlModifier);
            QTest::keyClick(&view, '1');
            QTest::qWait(1300);
            QString meio = chamar(raiz, "estadoRam").toString();
            for (char k : std::string("024")) QTest::keyClick(&view, k);
            QTest::qWait(1300);
            relatar("ajustes-pausa", meio + " / " + chamar(raiz, "estadoRam").toString(),
                    "1|erro: RAM fora da faixa| / 1024||ram_padrao=1024");
        }
    }
    // 5: nenhum aviso do QML no caminho novo.
    relatar("idioma-reabrir", chamar(raiz, "trocarIdioma").toString(), "false|true|idioma=en|true|true");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
