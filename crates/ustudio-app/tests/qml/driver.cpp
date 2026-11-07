// Teste de interface do painel Propriedades: cliques e teclas de verdade
// sobre o QML real (bug: o que se digitava só gravava com Enter).
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
#include <QTest>
#include <cstdio>
#include <string>
#include <utility>

// Avisos do QML durante o cenário (TypeError, contexto inválido).
static QStringList avisos;
static void capturar(QtMsgType, const QMessageLogContext &, const QString &msg) {
    if (msg.contains("TypeError") || msg.contains("invalid context")) avisos << msg;
}

static QPoint centro(QQuickItem *it) {
    return it->mapToScene(QPointF(it->width() / 2, it->height() / 2)).toPoint();
}

static QQuickItem *chamar(QQuickItem *raiz, const char *funcao) {
    QVariant v;
    QMetaObject::invokeMethod(raiz, funcao, Q_RETURN_ARG(QVariant, v));
    return qobject_cast<QQuickItem *>(v.value<QObject *>());
}

/// Roda um cenário numa cena nova; devolve true se as chamadas batem.
static bool cenario(const QString &cena, const QString &nome, const QStringList &esperado) {
    avisos.clear();
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) return false;
    QQuickItem *raiz = view.rootObject();
    QQuickItem *campo = raiz ? chamar(raiz, "campo") : nullptr;
    QQuickItem *botao = raiz ? raiz->findChild<QQuickItem *>("botaoFora") : nullptr;
    QQuickItem *desfazer = raiz ? chamar(raiz, "desfazer") : nullptr;
    if (!campo || !botao || !desfazer) {
        printf("FAIL %s: itens da cena não achados\n", qPrintable(nome));
        return false;
    }
    auto digitar = [&](const char *texto) {
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(campo));
        for (char c : std::string(texto)) QTest::keyClick(&view, c);
    };
    if (nome == "clicar-fora") {
        digitar("Vai");
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(botao));
        QTest::qWait(1300);
    } else if (nome == "trocar-selecao") {
        digitar("Vai");
        raiz->setProperty("chaveSel", "us:A.qml#2");
        QTest::qWait(100);
    } else if (nome == "sem-digitar") {
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(campo));
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(botao));
        QTest::qWait(1300);
    } else if (nome == "enter") {
        digitar("Vai");
        QTest::keyClick(&view, Qt::Key_Return);
        QTest::qWait(1300);
    } else if (nome == "pausa-no-meio") {
        digitar("Va");
        QTest::qWait(1300);
        for (char c : std::string("i")) QTest::keyClick(&view, c);
        QTest::qWait(1300);
        raiz->setProperty("chaveSel", "us:A.qml#2");
        QTest::qWait(100);
    } else if (nome == "campo-recriado") {
        digitar("Va");
        QTest::qWait(1300);                       // grava pela pausa
        raiz->setProperty("geracao", 1);          // os campos são recriados
        QTest::qWait(100);
        raiz->setProperty("chaveSel", "us:A.qml#2");
        QTest::qWait(100);
    } else if (nome == "apagar-volta-ao-padrao") {
        digitar("Vai");
        QTest::keyClick(&view, Qt::Key_Return);
        QTest::keyClick(&view, Qt::Key_A, Qt::ControlModifier);
        QTest::keyClick(&view, Qt::Key_Backspace);
        QTest::keyClick(&view, Qt::Key_Return);
        QTest::qWait(100);
    } else if (nome == "apagar-margem") {
        QQuickItem *margem = chamar(raiz, "margem");
        if (!margem) {
            printf("FAIL %s: campo da margem não achado\n", qPrintable(nome));
            return false;
        }
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(margem));
        QTest::keyClick(&view, Qt::Key_A, Qt::ControlModifier);
        QTest::keyClick(&view, Qt::Key_Backspace);
        QTest::keyClick(&view, Qt::Key_Return);
        QTest::qWait(100);
    } else if (nome == "sem-salvar-auto") {
        // "Salvar automático" desligado: a pausa não grava; trocar a seleção sim.
        raiz->setProperty("salvarAuto", false);
        digitar("Va");
        QTest::qWait(1300);
        for (char c : std::string("i")) QTest::keyClick(&view, c);
        QTest::qWait(1300);
        raiz->setProperty("chaveSel", "us:A.qml#2");
        QTest::qWait(100);
    } else if (nome == "margem-px") {
        // Unidade px nas Configurações: número puro na margem vai como px.
        raiz->setProperty("unidade", "px");
        QTest::qWait(50);
        QQuickItem *margem = chamar(raiz, "margem");
        if (!margem) {
            printf("FAIL %s: campo da margem não achado\n", qPrintable(nome));
            return false;
        }
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(margem));
        QTest::keyClick(&view, Qt::Key_A, Qt::ControlModifier);
        for (char c : std::string("16")) QTest::keyClick(&view, c);
        QTest::keyClick(&view, Qt::Key_Return);
        QTest::qWait(100);
    } else if (nome.startsWith("opcoes-")) {
        raiz->setProperty("chaveSel", "us:A.qml#3");
        QTest::qWait(100);
        const char *peca = nome == "opcoes-mais" ? "maisOpcao"
                           : nome == "opcoes-tirar" ? "tirarOpcao:1" : "opcao:0";
        QVariant v;
        QMetaObject::invokeMethod(raiz, "opcao", Q_RETURN_ARG(QVariant, v), Q_ARG(QVariant, peca));
        QQuickItem *alvo = qobject_cast<QQuickItem *>(v.value<QObject *>());
        if (!alvo) {
            printf("FAIL %s: %s não achado\n", qPrintable(nome), peca);
            return false;
        }
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(alvo));
        if (nome == "opcoes-renomear") {
            QTest::keyClick(&view, Qt::Key_A, Qt::ControlModifier);
            for (char c : std::string("Recife")) QTest::keyClick(&view, c);
            QTest::keyClick(&view, Qt::Key_Return);
        }
        QTest::qWait(100);
    } else if (nome == "tema-claro") {
        // Tema do componente: mostra "Claro (Ambiance)" e troca pela lista.
        raiz->setProperty("chaveSel", "us:A.qml#5");
        QTest::qWait(100);
        QVariant v;
        QMetaObject::invokeMethod(raiz, "temaMostrado", Q_RETURN_ARG(QVariant, v));
        if (v.toString() != "Claro (Ambiance)") {
            printf("FAIL %s: mostrou [%s]\n", qPrintable(nome), qPrintable(v.toString()));
            return false;
        }
        QVariant s;
        QMetaObject::invokeMethod(raiz, "seletorDoTema", Q_RETURN_ARG(QVariant, s));
        QQuickItem *sel = qobject_cast<QQuickItem *>(s.value<QObject *>());
        if (!sel) { printf("FAIL %s: seletor não achado\n", qPrintable(nome)); return false; }
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(sel));
        QTest::qWait(150);
        QVariant o;
        QMetaObject::invokeMethod(raiz, "opcoesAbertas", Q_RETURN_ARG(QVariant, o), Q_ARG(QVariant, s));
        QList<QQuickItem *> opcoes;
        for (auto &x : o.toList())
            if (auto *it = qobject_cast<QQuickItem *>(x.value<QObject *>())) opcoes << it;
        if (opcoes.size() < 2) { printf("FAIL %s: %d opções\n", qPrintable(nome), int(opcoes.size())); return false; }
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(opcoes[1]));
        QTest::qWait(100);
    } else if (nome == "desfazer") {
        digitar("Vai");
        QTest::mouseClick(&view, Qt::LeftButton, {}, centro(desfazer));
        QTest::qWait(100);
    }
    QStringList chamadas = raiz->property("chamadas").toStringList();
    bool ok = chamadas == esperado && avisos.isEmpty();
    if (!avisos.isEmpty()) printf("  avisos do QML: %s\n", qPrintable(avisos.join(" | ")));
    // Trocar a seleção não pode puxar a seleção de volta para o objeto antigo.
    if (nome == "trocar-selecao" && raiz->property("pendente").toString() == "us:A.qml#1") ok = false;
    printf("%s %s: chamadas=[%s] esperado=[%s]\n", ok ? "PASS" : "FAIL", qPrintable(nome),
           qPrintable(chamadas.join(", ")), qPrintable(esperado.join(", ")));
    return ok;
}

/// As amostras da lista de cores seguem o tema do PROJETO, não o do
/// uStudio: "Fundo" é escuro no SuruDark e branco no Ambiance (no
/// SuruDark a amostra mostrava branco e a cor saía escura).
static bool amostrasDoTema(const QString &cena) {
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) return false;
    QQuickItem *raiz = view.rootObject();
    auto amostra = [&](const char *tema) {
        raiz->setProperty("temaBase", tema);
        QTest::qWait(50);
        QVariant v;
        QMetaObject::invokeMethod(raiz, "amostra", Q_RETURN_ARG(QVariant, v), Q_ARG(QVariant, "background"));
        return v.toString();
    };
    const QString escuro = amostra("SuruDark"), claro = amostra("Ambiance");
    // Sem sessão a ponte devolve "erro: …": a amostra cai para o Ambiance,
    // sem vazar o erro para o nome do tema.
    const QString semSessao = amostra("erro: sessão de edição ausente");
    bool ok = escuro == "#111111" && claro == "#ffffff" && semSessao == "#ffffff";
    printf("%s amostras-do-tema: SuruDark=%s Ambiance=%s sem-sessao=%s\n", ok ? "PASS" : "FAIL",
           qPrintable(escuro), qPrintable(claro), qPrintable(semSessao));
    return ok;
}

/// Cor fixa vem primeiro e não muda com o tema: Branco e Preto gravam o
/// hex entre aspas; os papéis do tema ficam depois, avisando que mudam.
/// Uma cor `#ffffff` já gravada aparece como "Branco".
static bool coresFixas(const QString &cena) {
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) return false;
    QQuickItem *raiz = view.rootObject();
    QVariant v;
    QMetaObject::invokeMethod(raiz, "listaDeCores", Q_RETURN_ARG(QVariant, v));
    const QString lista = v.toString();
    raiz->setProperty("chaveSel", "us:A.qml#4");
    QTest::qWait(100);
    QMetaObject::invokeMethod(raiz, "corMostrada", Q_RETURN_ARG(QVariant, v));
    const QString mostrada = v.toString();
    const QStringList esperados{"[Cores fixas]|Branco=\"#ffffff\"|Preto=\"#000000\"|",
                                "Azul claro=LomiriColors.lightBlue", "Quase preto=LomiriColors.jet",
                                "[Do tema (muda no claro e no escuro)]"};
    bool ok = mostrada == "Branco";
    for (auto &e : esperados) ok &= lista.contains(e);
    ok &= lista.startsWith("[Cores fixas]") && lista.indexOf("[Do tema") > lista.indexOf("Quase preto");
    printf("%s cores-fixas: mostrada=%s lista=%s\n", ok ? "PASS" : "FAIL", qPrintable(mostrada),
           qPrintable(lista.left(160)));
    return ok;
}

/// As cores do app (painel de Tema) vêm primeiro na lista de cores, com a
/// amostra do tema atual do projeto: escuro no SuruDark, claro no Ambiance.
static bool coresDoApp(const QString &cena) {
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) return false;
    QQuickItem *raiz = view.rootObject();
    raiz->setProperty("coresApp", "textoPrincipal|#111111|#ffffff");
    auto ler = [&](const char *tema) {
        raiz->setProperty("temaBase", tema);
        QTest::qWait(50);
        QVariant v;
        QMetaObject::invokeMethod(raiz, "listaDeCores", Q_RETURN_ARG(QVariant, v));
        QVariant p;
        QMetaObject::invokeMethod(raiz, "primeiraDoGrupo", Q_RETURN_ARG(QVariant, p), Q_ARG(QVariant, "Cores do app"));
        return std::make_pair(v.toString(), p.toString());
    };
    auto [lista, escuro] = ler("SuruDark");
    auto claro = ler("Ambiance").second;
    bool ok = lista.startsWith("[Cores do app]|textoPrincipal=Theme.textoPrincipal")
              && escuro == "textoPrincipal=Theme.textoPrincipal@#ffffff"
              && claro == "textoPrincipal=Theme.textoPrincipal@#111111";
    printf("%s cores-do-app: %s | escuro=%s claro=%s\n", ok ? "PASS" : "FAIL", qPrintable(lista.left(60)),
           qPrintable(escuro), qPrintable(claro));
    return ok;
}

/// O topo do painel diz qual objeto está em edição (id · Tipo).
static bool objetoEditado(const QString &cena) {
    QQuickView view;
    view.setSource(QUrl::fromLocalFile(cena));
    view.show();
    if (!QTest::qWaitForWindowExposed(&view)) return false;
    QQuickItem *raiz = view.rootObject();
    auto mostra = [&]() {
        QVariant v;
        QMetaObject::invokeMethod(raiz, "objetoEditado", Q_RETURN_ARG(QVariant, v));
        return v.toString();
    };
    QStringList visto;
    visto << mostra();
    raiz->setProperty("chaveSel", "us:A.qml#2");
    QTest::qWait(50);
    visto << mostra();
    raiz->setProperty("chaveSel", "");
    QTest::qWait(50);
    visto << mostra();
    const QStringList esperado{"enterButton · Button", "Button (sem id)", ""};
    bool ok = visto == esperado;
    printf("%s objeto-editado: mostrou=[%s] esperado=[%s]\n", ok ? "PASS" : "FAIL",
           qPrintable(visto.join(" | ")), qPrintable(esperado.join(" | ")));
    return ok;
}

int main(int argc, char **argv) {
    QGuiApplication app(argc, argv);
    setvbuf(stdout, nullptr, _IONBF, 0);
    qInstallMessageHandler(capturar);
    const QString cena = QString::fromLocal8Bit(argv[1]);
    const QString vai = "us:A.qml#1:text=Vai";
    bool ok = true;
    ok &= cenario(cena, "clicar-fora", {vai});
    ok &= cenario(cena, "trocar-selecao", {vai});
    ok &= cenario(cena, "sem-digitar", {});
    ok &= cenario(cena, "enter", {vai});
    ok &= cenario(cena, "desfazer", {vai, "desfazer"});
    ok &= cenario(cena, "pausa-no-meio", {"us:A.qml#1:text=Va", vai});
    ok &= cenario(cena, "campo-recriado", {"us:A.qml#1:text=Va"});
    // Apagar o valor volta ao padrão (tira a linha do QML).
    ok &= cenario(cena, "apagar-volta-ao-padrao", {vai, "us:A.qml#1:-text"});
    ok &= cenario(cena, "apagar-margem", {"us:A.qml#1:-anchors.leftMargin"});
    ok &= cenario(cena, "sem-salvar-auto", {vai});
    ok &= cenario(cena, "margem-px", {"us:A.qml#1:anchors.leftMargin=16px"});
    // Dropdown: uma linha por opção, separadas por U+001E.
    const QString rs = QString(QChar(0x1e));
    ok &= cenario(cena, "opcoes-mais", {"us:A.qml#3:model=Rio" + rs + "SP" + rs + "Opção 3"});
    ok &= cenario(cena, "opcoes-renomear", {"us:A.qml#3:model=Recife" + rs + "SP"});
    ok &= cenario(cena, "opcoes-tirar", {"us:A.qml#3:model=Rio"});
    ok &= amostrasDoTema(cena);
    ok &= coresFixas(cena);
    ok &= coresDoApp(cena);
    ok &= cenario(cena, "tema-claro", {"us:A.qml#5:theme=SuruDark"});
    ok &= objetoEditado(cena);
    return ok ? 0 : 1;
}
