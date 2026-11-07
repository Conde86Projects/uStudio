// Verificação da M7.2 no motor QML real: Inicio de verdade, pontes
// falsas. Prova que a tela lista, abre, recusa sem travar e atalha.
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QScopedPointer>
#include <QTest>
#include <cstdio>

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

// Nome do item com o foco do teclado (sobe até 3 níveis: o foco cai no
// TextInput interno, e o cartão testável está no pai).
static QString nomeFoco(QQuickView &vista) {
    QQuickItem *f = vista.activeFocusItem();
    for (int i = 0; i < 3 && f; i++) {
        if (!f->objectName().isEmpty()) return f->objectName();
        f = f->parentItem();
    }
    return "";
}

static QQuickView *vistaT1(const QString &cena) {
    auto *vista = new QQuickView;
    vista->setSource(QUrl::fromLocalFile(cena));
    vista->show();
    if (!QTest::qWaitForWindowExposed(vista)) {
        printf("FAIL tab-t1: sem janela\n");
        return nullptr;
    }
    QQuickItem *raiz = vista->rootObject();
    chamar(raiz, "abrirIni");
    return vista;
}

// 13: o Tab percorre os controles da T1 em ordem visual.
static QString tabOrdem(const QString &cena) {
    QScopedPointer<QQuickView> vista(vistaT1(cena));
    if (!vista) return "sem-janela";
    const QStringList ordem = {"novo",         "abrir",       "ambiente",   "modelo:vazio",
                               "modelo:login", "modelo:lista", "modelo:abas", "busca",
                               "cartao:MeuApp", "maisCartao",  "cartao:Velho", "remover:Velho"};
    QStringList visto;
    for (int i = 0; i < ordem.size(); i++) {
        QTest::keyClick(vista.data(), Qt::Key_Tab);
        visto << nomeFoco(*vista.data());
    }
    return visto.join(",");
}

// 14: o Enter ativa o controle focado (Novo chama a ponte).
static QString tabAtiva(const QString &cena) {
    QScopedPointer<QQuickView> vista(vistaT1(cena));
    if (!vista) return "sem-janela";
    QTest::keyClick(vista.data(), Qt::Key_Tab);
    QTest::keyClick(vista.data(), Qt::Key_Return);
    return chamar(vista->rootObject(), "chamadasFeitas").toString();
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
    // 1: abrir() lista os 2 recentes.
    relatar("abrir", chamar(raiz, "abrirIni").toString(), "true|2");
    // 2: recente válido cai no canvas (fecha) e chama a ponte.
    relatar("abrir-ok", chamar(raiz, "abrirOk").toString(), "false|/casa/MeuApp");
    // 3: pasta apagada mostra erro sem travar (fica aberta).
    relatar("apagado", chamar(raiz, "abrirMorto").toString(),
            "true|pasta não encontrada: /casa/Velho (apagada ou movida)");
    // 4: sem clickable.yaml, o erro da ponte aparece na tela.
    relatar("sem-yaml", chamar(raiz, "abrirSemYaml").toString(),
            "true|erro: pasta sem clickable.yaml: abra a raiz do app");
    // 5: os 4 atalhos chamam na ordem.
    relatar("lixeira", chamar(raiz, "lixeiraFluxo").toString(),
            "true|/casa/MeuApp,/casa/Aberto|true|erro: o projeto está aberto no Designer: abra outro antes");
    relatar("url", chamar(raiz, "urlComCerquilha").toString(), "file:///casa/App%232/100%25");
    relatar("atalhos", chamar(raiz, "atalhos").toString(), "novo,amb");
    // 7: Abrir… lista a partir do HOME.
    relatar("seletor-abre", chamar(raiz, "seletorAbre").toString(), "/casa|2");
    // 8: entrar navega e lista as filhas.
    relatar("seletor-entra", chamar(raiz, "seletorEntra").toString(), "/casa/MeuApp|1|qml");
    // 9: subir volta ao pai.
    relatar("seletor-sobe", chamar(raiz, "seletorSobe").toString(), "/casa");
    // 10: pasta válida cai no canvas (fecha).
    relatar("seletor-ok", chamar(raiz, "seletorOk").toString(), "false");
    // 11: pasta inválida recusa explicando sem travar.
    relatar("seletor-erro", chamar(raiz, "seletorErro").toString(),
            "true|erro: pasta sem clickable.yaml: abra a raiz do app");
    // 13: o Tab percorre os controles da T1 em ordem visual.
    relatar("tab-ordem", tabOrdem(cena),
            "novo,abrir,ambiente,modelo:vazio,modelo:login,modelo:lista,modelo:abas,busca,"
            "cartao:MeuApp,maisCartao,cartao:Velho,remover:Velho");
    // 14: o Enter ativa o controle focado (Novo chama a ponte).
    relatar("tab-ativa", tabAtiva(cena), "novo");
    // 15: nenhum aviso do QML no caminho novo.
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
