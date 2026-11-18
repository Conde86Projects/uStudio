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
    relatar("linha-imagens", linha ? linha->property("text").toString() : "", "Imagens baixadas: 24.04 noble 2.0 GB · 20.04 focal 1.0 GB");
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
    // Apagar o último dispositivo da imagem oferece liberar o espaço dela.
    if (QObject *gerindo = raiz->findChild<QObject *>("gerindo")) gerindo->setProperty("visible", false);
    QMetaObject::invokeMethod(raiz, "preparar");
    QMetaObject::invokeMethod(raiz, "imagemSemDono", Q_ARG(QVariant, true));
    QTest::qWait(50);
    clicar(view, "menu:fp5");
    clicar(view, "Apagar dispositivo…");
    clicar(view, "confirmarPedido");
    QObject *liberando = raiz->findChild<QObject *>("liberando");
    relatar("apagar-oferece-liberar", liberando && liberando->property("visible").toBool() ? "sim" : "nao", "sim");
    // Há também a `focal` parada no disco, sem dono: a pergunta é sobre a `noble`, a do dispositivo apagado.
    QVariant canalOfertado;
    QMetaObject::invokeMethod(raiz, "sobraCanal", Q_RETURN_ARG(QVariant, canalOfertado));
    relatar("liberar-so-a-imagem-do-dispositivo", canalOfertado.toString(), "noble");
    QQuickItem *manter = achar(view.contentItem(), "manterImagem");
    QQuickItem *apagarSobra = achar(view.contentItem(), "apagarImagemSobra");
    relatar("liberar-tem-os-dois-botoes", manter && apagarSobra ? "sim" : "nao", "sim");
    clicar(view, "apagarImagemSobra");
    relatar("liberar-apaga-a-imagem", chamadas(), "imagens apagar noble");
    // Imagem que outro dispositivo usa: nenhuma pergunta.
    QMetaObject::invokeMethod(raiz, "preparar");
    QMetaObject::invokeMethod(raiz, "imagemSemDono", Q_ARG(QVariant, false));
    QTest::qWait(50);
    clicar(view, "menu:fp5");
    clicar(view, "Apagar dispositivo…");
    clicar(view, "confirmarPedido");
    relatar("imagem-em-uso-nao-pergunta", liberando && liberando->property("visible").toBool() ? "sim" : "nao", "nao");
    // Assistente "Preparar dispositivo": a lista de etapas, a barra, a correção e o terminal.
    const QString rodando =
        "etapa|computador|Conferir o computador|ok||KVM e QEMU ok, 61 GB livres|\n"
        "etapa|imagem|Baixar a imagem do Ubuntu Touch|rodando|43|baixando 1427 MB de ~3.400 MB|\n"
        "etapa|acesso|Autorizar o acesso (chave e sudo)|pendente|||\n"
        "log|espaço livre: 61 GB\nlog|baixando";
    const QString falhou =
        "etapa|computador|Conferir o computador|ok||KVM e QEMU ok|\n"
        "etapa|acesso|Autorizar o acesso (chave e sudo)|erro||a imagem noble é usada por vm1|ustudio device reset vm1\n"
        "etapa|ligar|Ligar e esperar a VM|pendente|||\n"
        "log|chave pronta\nlog|ERRO: a imagem noble é usada por vm1\nfim|erro";
    QMetaObject::invokeMethod(raiz, "roteiro", Q_ARG(QVariant, QVariant(QStringList{rodando, falhou})));
    // O diálogo "Imagens baixadas" dos testes anteriores segue aberto por cima: fecha.
    if (QObject *gerindo = raiz->findChild<QObject *>("gerindo")) gerindo->setProperty("visible", false);
    QMetaObject::invokeMethod(raiz, "abrirPreparo");
    QTest::qWait(30);
    relatar("botao-preparar-tudo", achar(view.contentItem(), "prepararTudo") ? "tem" : "falta", "tem");
    clicar(view, "preparoComecar");
    QVariant todas;
    QMetaObject::invokeMethod(raiz, "chamadas", Q_RETURN_ARG(QVariant, todas));
    relatar("preparo-pede-ao-nucleo", todas.toString().split(',').last(), "preparar emulador fp5 noble software");
    QQuickItem *etapaImagem = achar(view.contentItem(), "etapa:imagem");
    relatar("preparo-etapa-rodando", etapaImagem ? etapaImagem->property("text").toString() : "", "Baixar a imagem do Ubuntu Touch");
    QQuickItem *barra = achar(view.contentItem(), "barra:imagem");
    relatar("preparo-barra-43", barra ? QString::number(barra->property("value").toInt()) : "sem barra", "43");
    QQuickItem *terminal = achar(view.contentItem(), "terminalTitulo");
    relatar("preparo-terminal-minimizado", terminal ? terminal->property("text").toString() : "", "▸ Terminal   baixando");
    QTest::qWait(600);
    relatar("preparo-correcao-com-copiar", achar(view.contentItem(), "copiarCorrecao:acesso") ? "tem" : "falta", "tem");
    QQuickItem *tentar = achar(view.contentItem(), "preparoComecar");
    relatar("preparo-tentar-de-novo", tentar ? tentar->property("text").toString() : "", "Tentar de novo");
    relatar("preparo-sem-barra-no-fim", achar(view.contentItem(), "barra:imagem") ? "tem" : "sem", "sem");
    clicar(view, "terminalTitulo");
    QQuickItem *log = achar(view.contentItem(), "terminalLog");
    relatar("preparo-terminal-aberto", log ? log->property("text").toString() : "", "chave pronta\nERRO: a imagem noble é usada por vm1");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
