// Verificação da M5.1 no motor QML real: o Emulador.qml de verdade, ponte e
// camada falsas falando o protocolo (`ok|…`), cliques de verdade no ⟳ e na
// tela, capturas nas duas orientações e cronometragem da rotação.
#include <QElapsedTimer>
#include <QGuiApplication>
#include <QImage>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>
#include <cmath>

static int reprovado = 0;
static QStringList avisos;
static void capturar(QtMsgType tipo, const QMessageLogContext &, const QString &msg) {
    // Aviso de desempenho do Qt (quadro lento com a máquina ocupada): não é erro da cena.
    if (msg.contains("Last frame took")) return;
    if (msg.contains("TypeError") || msg.contains("invalid context")) avisos << msg;
    if (tipo == QtWarningMsg || tipo == QtCriticalMsg || tipo == QtFatalMsg) {
        fprintf(stderr, "QML: %s\n", qPrintable(msg));
    }
}

static void relatar(const char *nome, bool ok, const QString &detalhe = QString()) {
    if (!ok) reprovado++;
    printf("%s %s%s\n", ok ? "PASS" : "FAIL", nome,
           detalhe.isEmpty() ? "" : qPrintable(QString(": ") + detalhe));
}

static QPoint centro(QQuickItem *it) {
    return it->mapToScene(QPointF(it->width() / 2, it->height() / 2)).toPoint();
}

// Ponto da cena sobre o conteúdo (fx, fy em 0..1), descontando as barras do
// PreserveAspectFit para um original de cw×ch.
static QPoint pontoConteudo(QQuickItem *it, double fx, double fy, double cw, double ch) {
    double escala = std::min(it->width() / cw, it->height() / ch);
    double ox = (it->width() - cw * escala) / 2;
    double oy = (it->height() - ch * escala) / 2;
    return it->mapToScene(QPointF(ox + fx * cw * escala, oy + fy * ch * escala)).toPoint();
}

static QVariant chamar(QObject *obj, const char *funcao) {
    QVariant v;
    QMetaObject::invokeMethod(obj, funcao, Q_RETURN_ARG(QVariant, v));
    return v;
}

// Média 5×5 (robusta ao suavizado das bordas do escalonamento).
static void media(const QImage &img, QPoint p, int &r, int &g, int &b) {
    long sr = 0, sg = 0, sb = 0;
    int n = 0;
    for (int dy = -2; dy <= 2; dy++) {
        for (int dx = -2; dx <= 2; dx++) {
            QPoint q = p + QPoint(dx, dy);
            if (!QRect(QPoint(0, 0), img.size()).contains(q)) continue;
            QRgb px = img.pixel(q);
            sr += qRed(px);
            sg += qGreen(px);
            sb += qBlue(px);
            n++;
        }
    }
    r = int(sr / n);
    g = int(sg / n);
    b = int(sb / n);
}

// Canal 0=R, 1=G, 2=B dominante (quadrantes são cores puras).
static bool domina(int r, int g, int b, int canal) {
    int v[3] = {r, g, b};
    if (v[canal] < 150) return false;
    for (int i = 0; i < 3; i++) {
        if (i != canal && v[i] > 150) return false;
    }
    return true;
}

int main(int argc, char **argv) {
    QGuiApplication app(argc, argv);
    setvbuf(stdout, nullptr, _IONBF, 0);
    qInstallMessageHandler(capturar);
    if (argc < 5) {
        printf("uso: giro Cena.qml retrato.ppm paisagem.ppm saida/\n");
        return 2;
    }
    const QString cena = QString::fromLocal8Bit(argv[1]);
    const QString retrato = QStringLiteral("file://") + QString::fromLocal8Bit(argv[2]);
    const QString paisagemArq = QStringLiteral("file://") + QString::fromLocal8Bit(argv[3]);
    const QString saida = QString::fromLocal8Bit(argv[4]);

    QQuickView view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) {
        relatar("janela", false, "não expôs");
        return 1;
    }
    QQuickItem *raiz = view.rootObject();
    relatar("carrega", raiz != nullptr);
    if (!raiz) return 1;
    QObject *ponte = raiz->findChild<QObject *>("ponteFalsa");
    QQuickItem *emu = raiz->findChild<QQuickItem *>("emuReal");
    relatar("itens", ponte != nullptr && emu != nullptr);
    if (!ponte || !emu) return 1;
    ponte->setProperty("arquivoRetrato", retrato);
    ponte->setProperty("arquivoPaisagem", paisagemArq);

    chamar(raiz, "abrir");
    QTest::qWait(200);
    relatar("abrir", emu->property("visible").toBool()
                            && emu->property("nome").toString() == "giro"
                            && emu->property("estado").toString() == "Pronto"
                            && !emu->property("paisagem").toBool());

    QQuickItem *tela = nullptr;
    QQuickItem *girar = nullptr;
    for (QQuickItem *c : emu->findChildren<QQuickItem *>()) {
        if (c->property("source").toString().startsWith("file://")) tela = c;
        if (c->property("text").toString() == QStringLiteral("⟳")) girar = c;
    }
    relatar("acha-tela-e-girar", tela != nullptr && girar != nullptr);
    if (!tela || !girar) return 1;
    for (int i = 0; i < 60 && tela->property("progress").toDouble() < 1.0; i++) QTest::qWait(100);
    QTest::qWait(300);
    relatar("tela-retrato", std::abs(tela->height() - 480.0) < 1.0
                                && std::abs(tela->parentItem()->parentItem()->width() - 322.0) < 1.0);

    QImage foto = view.grabWindow();
    printf("INFO grab-retrato=%dx%d\n", foto.width(), foto.height());
    foto.save(saida + "/giro-retrato.png");
    int r, g, b;
    int r2, g2, b2;
    media(foto, pontoConteudo(tela, 0.25, 0.25, 122, 270), r, g, b);
    bool tlVermelho = domina(r, g, b, 0);
    media(foto, pontoConteudo(tela, 0.75, 0.25, 122, 270), r2, g2, b2);
    bool trVerde = domina(r2, g2, b2, 1);
    relatar("retrato-pinta", tlVermelho && trVerde,
            QString("TL=(%1,%2,%3) TR=(%4,%5,%6)").arg(r).arg(g).arg(b).arg(r2).arg(g2).arg(b2));

    QTest::mouseClick(&view, Qt::LeftButton, {}, centro(girar));
    QTest::qWait(200);
    bool virou = emu->property("paisagem").toBool()
                 && ponte->property("paisagem").toBool()
                 && ponte->property("ultimoGirar").toString() == "paisagem";
    relatar("clicar-girar", virou);
    relatar("moldura-paisagem", std::abs(tela->height() - 218.0) < 2.0
                                    && std::abs(tela->parentItem()->parentItem()->width() - 504.0) < 1.0,
            QString("tela=%1").arg(tela->height()));

    for (int i = 0; i < 60 && tela->property("progress").toDouble() < 1.0; i++) QTest::qWait(100);
    QTest::qWait(300);
    QImage foto2 = view.grabWindow();
    foto2.save(saida + "/giro-paisagem.png");
    media(foto2, pontoConteudo(tela, 0.25, 0.25, 270, 122), r, g, b);
    bool tlAzul = domina(r, g, b, 2);
    media(foto2, pontoConteudo(tela, 0.75, 0.25, 270, 122), r2, g2, b2);
    bool trVermelho = domina(r2, g2, b2, 0);
    relatar("paisagem-pinta", tlAzul && trVermelho,
            QString("TL=(%1,%2,%3) TR=(%4,%5,%6)").arg(r).arg(g).arg(b).arg(r2).arg(g2).arg(b2));

    // Toque na paisagem: o QML entrega o 0..1 sobre a vista; o Rust remapeia
    // (golden fp5: 0,5/0,25 vira px 306/1350).
    QPoint origem = tela->mapToScene(QPointF(0, 0)).toPoint();
    QPoint toque = pontoConteudo(tela, 0.5, 0.25, 270, 122);
    double ex = (toque.x() - origem.x()) / tela->width();
    double ey = (toque.y() - origem.y()) / tela->height();
    QTest::mouseClick(&view, Qt::LeftButton, {}, toque);
    QTest::qWait(200);
    QStringList toques = ponte->property("toques").toStringList();
    bool aperta = false;
    if (toques.size() >= 2) {
        QStringList a = toques[toques.size() - 2].split("|");
        QStringList s = toques.last().split("|");
        aperta = a.size() == 3 && s.size() == 3 && a[2] == "1" && s[2] == "0"
                 && std::abs(a[0].toDouble() - ex) < 0.01 && std::abs(a[1].toDouble() - ey) < 0.01
                 && std::abs(s[0].toDouble() - ex) < 0.01 && std::abs(s[1].toDouble() - ey) < 0.01;
    }
    int gx = int(std::round(ey * 1224));
    int gy = int(std::round((1 - ex) * 2700));
    relatar("toque-paisagem", aperta,
            QString("0..1=(%1,%2) convidado=(%3,%4)").arg(ex, 0, 'f', 3).arg(ey, 0, 'f', 3).arg(gx).arg(gy));

    chamar(raiz, "girar");
    QTest::qWait(200);
    relatar("girar-volta", !emu->property("paisagem").toBool()
                               && std::abs(tela->height() - 480.0) < 1.0);

    auto listaToques = [&]() { return ponte->property("toques").toStringList(); };

    // Toque simples: press+release sem mover vira o par 1/0, sem gesto.
    {
        int antes = listaToques().size();
        QString pincaAntes = ponte->property("ultimoPinca").toString();
        QTest::mouseClick(&view, Qt::LeftButton, {}, pontoConteudo(tela, 0.5, 0.5, 122, 270));
        QTest::qWait(200);
        QStringList novos = listaToques().mid(antes);
        bool ok = novos.size() == 2 && novos[0].endsWith("|1") && novos[1].endsWith("|0")
                  && ponte->property("ultimoPinca").toString() == pincaAntes
                  && ponte->property("ultimoDeslize").toString().isEmpty();
        relatar("toque-simples", ok);
    }

    // Arrasto comum: transmite e solta, sem gesto.
    {
        int antes = listaToques().size();
        QPoint a = pontoConteudo(tela, 0.4, 0.4, 122, 270);
        QPoint b = pontoConteudo(tela, 0.5, 0.5, 122, 270);
        QTest::mousePress(&view, Qt::LeftButton, {}, a);
        QTest::mouseMove(&view, pontoConteudo(tela, 0.45, 0.45, 122, 270));
        QTest::mouseMove(&view, b);
        QTest::mouseRelease(&view, Qt::LeftButton, {}, b);
        QTest::qWait(200);
        QStringList novos = listaToques().mid(antes);
        bool ok = novos.size() >= 3 && novos.first().endsWith("|1") && novos.last().endsWith("|0")
                  && ponte->property("ultimoPinca").toString().isEmpty()
                  && ponte->property("ultimoDeslize").toString().isEmpty();
        relatar("arrasto-comum", ok, QString("%1 chamadas").arg(novos.size()));
    }

    // Ctrl+arrastar: vira pinça centrada no pressionar, sem toque transmitido.
    {
        int antes = listaToques().size();
        QPoint origem = tela->mapToScene(QPointF(0, 0)).toPoint();
        QPoint a = pontoConteudo(tela, 0.5, 0.4, 122, 270);
        QPoint b = pontoConteudo(tela, 0.5, 0.6, 122, 270);
        QTest::mousePress(&view, Qt::LeftButton, Qt::ControlModifier, a);
        QTest::mouseMove(&view, b);
        QTest::mouseRelease(&view, Qt::LeftButton, {}, b);
        QTest::qWait(200);
        double ex = (a.x() - origem.x()) / tela->width();
        double ey = (a.y() - origem.y()) / tela->height();
        double d = std::abs((b.y() - a.y()) / tela->height());
        QStringList p = ponte->property("ultimoPinca").toString().split("|");
        bool ok = listaToques().size() == antes && p.size() == 4
                  && std::abs(p[0].toDouble() - ex) < 0.02 && std::abs(p[1].toDouble() - ey) < 0.02
                  && std::abs(p[2].toDouble()) < 0.02 && std::abs(p[3].toDouble() - d) < 0.02;
        relatar("pinca-ctrl", ok, ponte->property("ultimoPinca").toString());
    }

    // Ctrl+diagonal: a pinça leva o vetor (dx, dy), não só a horizontal.
    {
        int antes = listaToques().size();
        QPoint origem = tela->mapToScene(QPointF(0, 0)).toPoint();
        QPoint a = pontoConteudo(tela, 0.4, 0.4, 122, 270);
        QPoint b = pontoConteudo(tela, 0.6, 0.7, 122, 270);
        QTest::mousePress(&view, Qt::LeftButton, Qt::ControlModifier, a);
        QTest::mouseMove(&view, b);
        QTest::mouseRelease(&view, Qt::LeftButton, {}, b);
        QTest::qWait(200);
        double ex = (a.x() - origem.x()) / tela->width();
        double ey = (a.y() - origem.y()) / tela->height();
        double edx = (b.x() - a.x()) / tela->width();
        double edy = (b.y() - a.y()) / tela->height();
        QStringList p = ponte->property("ultimoPinca").toString().split("|");
        bool ok = listaToques().size() == antes && p.size() == 4
                  && std::abs(p[0].toDouble() - ex) < 0.02 && std::abs(p[1].toDouble() - ey) < 0.02
                  && std::abs(p[2].toDouble() - edx) < 0.02 && std::abs(p[3].toDouble() - edy) < 0.02;
        relatar("pinca-diagonal", ok, ponte->property("ultimoPinca").toString());
    }

    // Borda direita: pela regra atual (só topo/esquerda deslizam) transmite
    // toques, sem deslize — trava o comportamento vigente, não o ideal.
    {
        int antes = listaToques().size();
        QPoint origem = tela->mapToScene(QPointF(0, 0)).toPoint();
        QPoint a = origem + QPoint(int(0.97 * tela->width()), int(0.5 * tela->height()));
        QPoint b = origem + QPoint(int(0.7 * tela->width()), int(0.5 * tela->height()));
        QString antesDeslize = ponte->property("ultimoDeslize").toString();
        QTest::mousePress(&view, Qt::LeftButton, {}, a);
        QTest::mouseMove(&view, b);
        QTest::mouseRelease(&view, Qt::LeftButton, {}, b);
        QTest::qWait(200);
        bool ok = listaToques().size() > antes
                  && ponte->property("ultimoDeslize").toString() == antesDeslize;
        relatar("borda-direita-toca", ok, ponte->property("ultimoDeslize").toString());
    }

    // Borda esquerda: vira deslize até soltar, sem toque transmitido.
    {
        int antes = listaToques().size();
        QPoint origem = tela->mapToScene(QPointF(0, 0)).toPoint();
        QPoint a = origem + QPoint(int(0.03 * tela->width()), int(0.5 * tela->height()));
        QPoint b = origem + QPoint(int(0.3 * tela->width()), int(0.5 * tela->height()));
        QTest::mousePress(&view, Qt::LeftButton, {}, a);
        QTest::mouseMove(&view, b);
        QTest::mouseRelease(&view, Qt::LeftButton, {}, b);
        QTest::qWait(200);
        double ax = (a.x() - origem.x()) / tela->width();
        double ay = (a.y() - origem.y()) / tela->height();
        double bx = (b.x() - origem.x()) / tela->width();
        double by = (b.y() - origem.y()) / tela->height();
        QStringList p = ponte->property("ultimoDeslize").toString().split("|");
        bool ok = listaToques().size() == antes && p.size() == 4
                  && std::abs(p[0].toDouble() - ax) < 0.02 && std::abs(p[1].toDouble() - ay) < 0.02
                  && std::abs(p[2].toDouble() - bx) < 0.02 && std::abs(p[3].toDouble() - by) < 0.02;
        relatar("deslize-borda", ok, ponte->property("ultimoDeslize").toString());
    }

    // Cronometragem honesta: 20 alternâncias sem espera (custo da chamada +
    // persistência) e um giro com assentamento visual (troca + recarga + grab).
    QElapsedTimer relogio;
    relogio.start();
    for (int i = 0; i < 20; i++) chamar(raiz, "girar");
    double chamadaMs = relogio.elapsed() / 20.0;
    relogio.restart();
    chamar(raiz, "girar");
    for (int i = 0; i < 60 && tela->property("progress").toDouble() < 1.0; i++) QTest::qWait(50);
    view.grabWindow();
    qint64 assentaMs = relogio.elapsed();
    relogio.restart();
    for (int i = 0; i < 30; i++) view.grabWindow();
    double fps = 30000.0 / std::max<qint64>(relogio.elapsed(), 1);
    printf("INFO girar-ms=%.1f assenta-ms=%lld grabs-fps=%.1f (offscreen/software)\n", chamadaMs,
           (long long)assentaMs, fps);

    // T5: soltar `.click` instala no dispositivo aberto e avisa ao terminar.
    {
        auto texto = [&](const char *f) {
            QVariant v;
            QMetaObject::invokeMethod(raiz, f, Q_RETURN_ARG(QVariant, v));
            return v.toString();
        };
        QString nada = texto("soltarNada");
        relatar("soltar-sem-click", nada == "Solte um arquivo .click.", nada);
        QString inst = texto("soltarClick");
        relatar("soltar-click", inst == "giro /tmp/Meu App.click", inst);
        QTest::qWait(700);
        QString msg = texto("mensagem");
        relatar("click-instalado", msg == "Instalado e aberto: meuapp.eu_meuapp_1.0.0.", msg);
        QString jan = texto("janela");
        relatar("janela-separada", jan == "giro|Tela de giro aberta no remmina.", jan);
    }

    if (!avisos.isEmpty()) printf("  avisos do QML: %s\n", qPrintable(avisos.join(" | ")));
    relatar("sem-avisos", avisos.isEmpty());
    return reprovado == 0 ? 0 : 1;
}
