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
    // Peça sem nada para ligar some; o rótulo tem o Buscar.
    relatar("column-sem-bloco", escolher("Column", "us:A.qml#2", "form"), "false|");
    relatar("label-busca", escolher("Label", "us:A.qml#2", "titulo"), "true|");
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
    // Buscar da internet: endereço ruim recusa; bom registra e liga (o
    // campo sem `text:` ganha o padrão vazio).
    QQuickItem *end = achar("dadosEndereco");
    if (end) end->setProperty("text", "exemplo.com");
    clicar(raiz, "Buscar");
    relatar("buscar-recusa", chamar(raiz, "estado").section("|", -1), "erro: url inválida: exemplo.com");
    if (end) end->setProperty("text", "https://exemplo.com/nome.txt");
    clicar(raiz, "Buscar");
    relatar("buscar-liga", chamar(raiz, "estado").section("|", 0, 0),
            "requisicao emailField_dados https://exemplo.com/nome.txt GET,conexao emailField_dados text texto,definir text [],conexao emailField_dados text texto");
    clicar(raiz, "Lembrar");
    relatar("campo-lembra", chamar(raiz, "estado").section("|", 0, 0),
            "chave us:A.qml#3 emailField_text,lembrar emailField_text text texto,definir text [],lembrar emailField_text text texto");
    // Fonte do projeto: só em peça de texto; escolher usa e reseleciona.
    QVariant fv;
    QMetaObject::invokeMethod(raiz, "fonteEm", Q_RETURN_ARG(QVariant, fv), Q_ARG(QVariant, QString("Column")), Q_ARG(QVariant, QString("us:A.qml#1")));
    relatar("fonte-sem-texto", fv.toString(), "false|");
    QMetaObject::invokeMethod(raiz, "fonteEm", Q_RETURN_ARG(QVariant, fv), Q_ARG(QVariant, QString("Button")), Q_ARG(QVariant, QString("us:A.qml#4")));
    relatar("fonte-botao", fv.toString(), "true|Titulo.ttf");
    QQuickItem *fa = achar("fonteArquivo");
    if (fa) QMetaObject::invokeMethod(fa, "escolhido", Q_ARG(QString, QString("Titulo.ttf")));
    QTest::qWait(30);
    relatar("fonte-usa", chamar(raiz, "estado"),
            QString::fromUtf8("fonte us:A.qml#4 Titulo.ttf|us:A.qml#5|Fonte Titulo.ttf carregada na página e usada nesta peça."));
    // Estados: sem id avisa; com id cria e anima com duração do Lomiri.
    QMetaObject::invokeMethod(raiz, "estadosEm", Q_RETURN_ARG(QVariant, fv), Q_ARG(QVariant, QString("us:A.qml#6")), Q_ARG(QVariant, QString("painel")));
    QTest::qWait(30);
    QQuickItem *en = achar("estadoNome"), *ev = achar("estadoValor");
    if (en) en->setProperty("text", "aberto");
    if (ev) ev->setProperty("text", "0.5");
    clicar(raiz, "Criar estado");
    relatar("estado-cria", chamar(raiz, "estado").section("|", 0, 0), "estado us:A.qml#6 aberto painel opacity=0.5");
    clicar(raiz, "Animar");
    relatar("estado-anima", chamar(raiz, "estado").section("|", 0, 0),
            "transicao * * tipo=NumberAnimation;propriedades=opacity;duracao=LomiriAnimation.BriskDuration;curva=LomiriAnimation.StandardEasing");
    // Botão: lista os campos com id e liga o envio ao clique.
    relatar("botao-campos", escolher("Button", "us:A.qml#4", "enterButton"), "true|");
    QQuickItem *ee = achar("dadosEnderecoEnvio");
    if (ee) ee->setProperty("text", "https://exemplo.com/api");
    clicar(raiz, "Ligar");
    relatar("botao-envia", chamar(raiz, "estado").section("|", 0, 0), "enviar us:A.qml#4 https://exemplo.com/api emailField");
    // Sensor de gesto ou leitura: "Escutar" fia as leituras no Console.
    relatar("gesto-visivel", escolher("ProximitySensor", "us:A.qml#11", "perto").section("|", 0, 0), "true");
    clicar(raiz, "Escutar (leituras no Console)");
    relatar("gesto", chamar(raiz, "estado").section("|", 0, 0), "gesto us:A.qml#11");
    // Peça com id e sensor na página: as leituras do gps vão para as
    // propriedades escritas (uma por campo); o sem id não aparece.
    relatar("telemetria-visivel", escolher("Label", "us:A.qml#2", "titulo").section("|", 0, 0), "true");
    relatar("telemetria-sem-id", achar("dadosSensor:PositionSource (sem id)") ? "dentro" : "fora", "fora");
    QQuickItem *cs = achar("dadosCanais:gps");
    if (cs) cs->setProperty("text", "text,opacity");
    clicar(raiz, "Ligar gps");
    relatar("telemetria", chamar(raiz, "estado").section("|", 0, 0), "telemetria us:A.qml#2 gps text,opacity");
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
