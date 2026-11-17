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
    // Aviso de desempenho do Qt (quadro lento com a máquina ocupada): não é erro da cena.
    if (msg.contains("Last frame took")) return;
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

// Item visível com esse objectName ou texto, em qualquer lugar da janela
// (os itens de um Menu moram na camada de popups, fora da cena).
static QQuickItem *achar(QQuickItem *item, const QString &nome) {
    for (QQuickItem *f : item->childItems()) {
        if (f->isVisible() && (f->objectName() == nome || f->property("text").toString() == nome)) return f;
        if (QQuickItem *r = achar(f, nome)) return r;
    }
    return nullptr;
}

static bool clicar(QQuickView &view, const QString &nome) {
    QQuickItem *f = achar(view.contentItem(), nome);
    if (!f) {
        printf("  (não achou: %s)\n", qPrintable(nome));
        return false;
    }
    QPoint p = f->mapToScene(QPointF(f->width() / 2, f->height() / 2)).toPoint();
    QTest::mouseClick(&view, Qt::LeftButton, {}, p);
    QTest::qWait(60);
    return true;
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
    // Menu ⋮ e Gerir imagens com um dispositivo parado na lista.
    QMetaObject::invokeMethod(raiz, "preparar");
    QTest::qWait(50);
    QQuickItem *linha = achar(view.contentItem(), "linhaImagens");
    relatar("linha-imagens", linha ? linha->property("text").toString() : "", "Imagens baixadas: 24.04 noble 2.0 GB");
    auto chamadas = [&]() {
        QVariant v;
        QMetaObject::invokeMethod(raiz, "chamadas", Q_RETURN_ARG(QVariant, v));
        return v.toString().split(",").last();
    };
    clicar(view, "menu:fp5");
    clicar(view, "Editar recursos…");
    QQuickItem *ram = achar(view.contentItem(), "campoRecursosRam");
    relatar("recursos-preenche", ram ? ram->property("text").toString() : "", "3072");
    if (ram) ram->setProperty("text", "2048");
    clicar(view, "confirmarPedido");
    relatar("recursos", chamadas(), "menu recursos fp5 2048|4");
    clicar(view, "menu:fp5");
    clicar(view, "Voltar a uma foto…");
    clicar(view, "foto:antes");
    clicar(view, "confirmarPedido");
    relatar("voltar-foto", chamadas(), "operar voltar fp5 antes");
    // Voltar roda no fundo: a janela segue viva e o aviso final chega depois.
    QTest::qWait(400);
    QVariant msgv;
    QMetaObject::invokeMethod(raiz, "mensagem", Q_RETURN_ARG(QVariant, msgv));
    relatar("voltar-foto-pronto", msgv.toString(), "fp5 volta à foto antes no próximo ligar.");
    // Salvar foto só com o dispositivo ligado: o item fica apagado.
    clicar(view, "menu:fp5");
    QQuickItem *salvar = achar(view.contentItem(), "Salvar foto…");
    relatar("foto-so-ligado", salvar ? salvar->property("enabled").toString() : "", "false");
    QTest::keyClick(&view, Qt::Key_Escape);
    QTest::qWait(50);
    clicar(view, "gerirImagens");
    clicar(view, "apagarImagem:noble");
    relatar("apagar-pede-confirmar", chamadas(), "operar voltar fp5 antes");
    clicar(view, "apagarImagem:noble");
    relatar("apagar-imagem", chamadas(), "imagens apagar noble");
    // Parar demora: a janela segue viva ("desligando…") e a resposta chega depois.
    QVariant m;
    QMetaObject::invokeMethod(raiz, "pararDevagar", Q_RETURN_ARG(QVariant, m));
    relatar("parar-pendente", m.toString(), "desligando…");
    QTest::qWait(400);
    QMetaObject::invokeMethod(raiz, "mensagem", Q_RETURN_ARG(QVariant, m));
    relatar("parar-pronto", m.toString(), "ok|Desligado");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
