// Verificação da M7.1 no motor QML real: Ambiente de verdade, ponte e
// camada falsas. Prova que a tela lista os itens, recoleta e trata o erro.
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickView>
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
    // 1: abrir() mostra os 3 itens com o pior resumo.
    relatar("abrir", chamar(raiz, "abrirAmb").toString(), "true|3|critico");
    // 2: "Verificar de novo" recoleta (2a chamada) sem duplicar linhas.
    relatar("reverificar", chamar(raiz, "resumoAposReverificar").toString(), "2|3|critico");
    // 3: erro da ponte vira mensagem, sem linhas.
    relatar("erro", chamar(raiz, "abrirErro").toString(), "erro: falha|0");
    // 3b: lista vazia não finge "tudo pronto".
    relatar("vazio", chamar(raiz, "abrirVazio").toString(), "true|0|");
    // 4: "Continuar mesmo assim" fecha e avisa na faixa (crítico).
    relatar("continuar", chamar(raiz, "mensagemAposContinuar").toString(),
            "false|Emulador desabilitado: falta item crítico (verifique o ambiente).");
    // 5: nenhum aviso do QML no caminho novo.
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
