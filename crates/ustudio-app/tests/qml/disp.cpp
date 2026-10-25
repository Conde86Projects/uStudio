// Verificação da M8.3 no motor QML real: Dispositivos de verdade, pontes
// falsas. Prova as duas fases do progresso e o erro em português.
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>

static int reprovado = 0;
static QStringList avisos;
static void capturar(QtMsgType tipo, const QMessageLogContext &, const QString &msg) {
    if (tipo == QtWarningMsg || tipo == QtCriticalMsg || tipo == QtFatalMsg) {
        avisos << msg;
    } else if (msg.contains("TypeError") || msg.contains("invalid context")) {
        avisos << msg;
    }
}

static void mostrar(QObject *raiz, const QString &estado) {
    QVariant v;
    QMetaObject::invokeMethod(raiz, "mostrar", Q_RETURN_ARG(QVariant, v),
                              Q_ARG(QVariant, estado));
}

static QString textoImagem(QObject *raiz) {
    QQuickItem *texto = raiz->findChild<QQuickItem *>("estadoImagem");
    if (!texto) return "<sem estadoImagem>";
    return texto->property("text").toString();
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
    // 1: fase 1 mostra o pct do download.
    mostrar(raiz, "45|10 MB");
    relatar("fase1", textoImagem(raiz), "baixando 45% (10 MB)");
    // 2: fase 2 troca o rótulo para descompressão.
    mostrar(raiz, "95|descomprimindo…");
    relatar("fase2", textoImagem(raiz), "descomprimindo 95%");
    // 3: pronta mostra o tamanho final.
    mostrar(raiz, "ok|pronta (3.6 GB)");
    relatar("pronta", textoImagem(raiz), "pronta (3.6 GB)");
    // 4: sem estado, dica de nunca baixada.
    mostrar(raiz, "");
    relatar("vazia", textoImagem(raiz), "ainda não baixada");
    // 5: erro do fundo vira recusa e dica de nova tentativa.
    mostrar(raiz, "erro: disco cheio");
    relatar("erro-texto", textoImagem(raiz), "falhou (tente de novo)");
    QVariant e;
    QMetaObject::invokeMethod(raiz, "verErro", Q_RETURN_ARG(QVariant, e));
    relatar("erro-ponte", e.toString(), "erro: disco cheio");
    // 6: nenhum aviso do QML no caminho novo.
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
