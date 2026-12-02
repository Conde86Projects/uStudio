// Menu do componente no canvas: clique direito de verdade seleciona e pede
// o menu com os pais; Excluir chama a ponte e limpa a seleção.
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
    // Botão direito sobre o Rectangle (dentro da Column em 20,20).
    QTest::mouseClick(&view, Qt::RightButton, {}, QPoint(50, 40));
    QTest::qWait(50);
    relatar("direito-seleciona-e-pede-menu", chamar(raiz, "estado"), "us:A.qml#2|form");
    relatar("excluir", chamar(raiz, "excluir"),
            "true||excluir us:A.qml#2|caixa · Rectangle excluído (Desfazer volta).");
    relatar("lista-rolada-nao-rouba-clique", chamar(raiz, "cliqueNaListaRolada"), "us:A.qml#4");
    relatar("clique-no-que-sobra-do-componente", chamar(raiz, "cliqueNoQueSobra"), "us:A.qml#7");
    relatar("moldura-do-repetidor", chamar(raiz, "molduraDoRepetidor"), "true:130,275 62x18");
    // Botão direito no vazio não pede menu nem seleciona.
    raiz->setProperty("menu", "");
    QTest::mouseClick(&view, Qt::RightButton, {}, QPoint(380, 280));
    QTest::qWait(50);
    relatar("direito-no-vazio", chamar(raiz, "estado"), "|");
    // Botão direito no item "caixa" da Árvore (2ª linha: y 20 + 26 + 12).
    raiz->setProperty("menu", "");
    QTest::mouseClick(&view, Qt::RightButton, {}, QPoint(300, 58));
    QTest::qWait(50);
    relatar("arvore-direito", chamar(raiz, "estado"), "us:A.qml#2|arvore:form");
    // Arrastar "entrar" (3ª linha, y 72) até a metade de cima de "caixa"
    // (2ª linha, y ~49): vai para antes dela, posição 0 dentro do form.
    raiz->setProperty("menu", "");
    QTest::mousePress(&view, Qt::LeftButton, {}, QPoint(300, 84));
    for (int y = 84; y >= 50; y -= 4) QTest::mouseMove(&view, QPoint(300, y));
    QTest::mouseRelease(&view, Qt::LeftButton, {}, QPoint(300, 50));
    QTest::qWait(50);
    relatar("arvore-arrastar", chamar(raiz, "chamadasJ").split(",").last(), "mover us:A.qml#3 us:A.qml#1 0");
    // Arrastar "caixa" (2ª linha, y 58) até o meio do "form" (Column, y 32):
    // vai para dentro dele, no fim (o form tem 2 filhos).
    QTest::mousePress(&view, Qt::LeftButton, {}, QPoint(300, 58));
    for (int y = 58; y >= 32; y -= 2) QTest::mouseMove(&view, QPoint(300, y));
    QTest::mouseRelease(&view, Qt::LeftButton, {}, QPoint(300, 32));
    QTest::qWait(50);
    relatar("arvore-dentro", chamar(raiz, "chamadasJ").split(",").last(), "mover us:A.qml#2 us:A.qml#1 2");
    // Seta do "form" (1ª linha, canto direito da Árvore): recolhe os 2
    // filhos; de novo, mostra. Selecionar um filho escondido abre o pai.
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(376, 32));
    QTest::qWait(30);
    QString fechado = chamar(raiz, "visiveis");
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(376, 32));
    QTest::qWait(30);
    QString aberto = chamar(raiz, "visiveis");
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(376, 32));
    QTest::qWait(30);
    relatar("arvore-recolher", fechado + "|" + aberto + "|" + chamar(raiz, "selecionarCaixa"), "1|3|3");
    chamar(raiz, "regrasPreparar");
    QTest::qWait(50);
    relatar("arvore-regras", chamar(raiz, "regrasMedir"), "-1:|2:dentro|us:B#1|");
    // Passar o mouse no canvas mostra a etiqueta `id · Tipo` do item; com
    // "Mostrar etiquetas" ligado, aparecem as de todos (e a do mouse some).
    QTest::mouseMove(&view, QPoint(48, 38));
    QTest::qWait(20);
    QTest::mouseMove(&view, QPoint(50, 40));
    QTest::qWait(50);
    QObject *etq = raiz->findChild<QObject *>("etiquetaMouse");
    relatar("etiqueta-mouse",
            etq ? etq->property("visible").toString() + ":" + etq->property("texto").toString() : "sem",
            "true:caixa · Rectangle");
    raiz->setProperty("sempre", true);
    QTest::qWait(500);
    relatar("etiquetas-sempre", chamar(raiz, "etiquetas") + "|" + (etq ? etq->property("visible").toString() : ""),
            "form · Column › caixa · Rectangle,cartao · Cartao,caixa · Rectangle,caixa · Rectangle|false");
    // Duplo clique no componente abre; em peça da paleta, nada chama.
    QString antes = chamar(raiz, "nChamadas");
    QTest::mouseDClick(&view, Qt::LeftButton, {}, QPoint(100, 235));
    QTest::qWait(50);
    relatar("duplo-componente", chamar(raiz, "chamadasJ").split(",").last(), "componente abrir Cartao");
    QTest::mouseDClick(&view, Qt::LeftButton, {}, QPoint(50, 40));
    QTest::qWait(50);
    relatar("duplo-paleta", chamar(raiz, "nChamadas"), QString::number(antes.toInt() + 1));
    // Clique na peça de dentro do componente seleciona a instância;
    // em peça aninhada normal, seleciona a peça.
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(70, 250));
    QTest::qWait(50);
    relatar("clique-instancia", chamar(raiz, "sel"), "us:A.qml#4");
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(50, 40));
    QTest::qWait(50);
    relatar("clique-aninhado", chamar(raiz, "sel"), "us:A.qml#2");
    // Passar o mouse e clicar não releem a pasta de componentes: a lista
    // só muda quando a versão muda (criar ou apagar componente).
    chamar(raiz, "zerarLeituras");
    for (int x = 60; x <= 140; x += 8) QTest::mouseMove(&view, QPoint(x, 245));
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(70, 250));
    QTest::qWait(50);
    relatar("mouse-sem-ler-disco", chamar(raiz, "leituras"), "0");
    relatar("excluir-id-usado", chamar(raiz, "excluirUsado"),
            "false:form · Column é usado em A.qml:40. Exclua de novo para confirmar.|true:excluir us:A.qml#1");
    // Tecla Delete com seleção exclui de verdade; sem seleção, nada chama;
    // com pausa (diálogo ou campo de texto), a tecla não exclui.
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(50, 40));
    QTest::qWait(50);
    QTest::keyClick(&view, Qt::Key_Delete);
    QTest::qWait(50);
    relatar("delete-exclui", chamar(raiz, "chamadasJ").split(",").last(), "excluir us:A.qml#2");
    QString aposDel = chamar(raiz, "nChamadas");
    QTest::keyClick(&view, Qt::Key_Delete);
    QTest::qWait(50);
    relatar("delete-sem-selecao", chamar(raiz, "nChamadas"), aposDel);
    QTest::mouseClick(&view, Qt::LeftButton, {}, QPoint(50, 40));
    QTest::qWait(50);
    chamar(raiz, "pausar");
    QString antesPausa = chamar(raiz, "nChamadas");
    QTest::keyClick(&view, Qt::Key_Delete);
    QTest::qWait(50);
    relatar("delete-com-pausa", chamar(raiz, "nChamadas"), antesPausa);
    chamar(raiz, "pausar");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
