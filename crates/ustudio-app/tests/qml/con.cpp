// Verificação da M7.5 no motor QML real: Console de verdade, pontes
// falsas. Prova a fonte convidada, o erro do SSH e o fluxo 9 no log remoto.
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
    // 1: fonte local lista as 2 linhas.
    relatar("local", chamar(raiz, "abrirLocal").toString(), "2");
    // 2: fonte convidado mostra o jornal remoto.
    relatar("convidado", chamar(raiz, "fonteConv").toString(),
            "2|LoginPage.qml:15: ReferenceError: x");
    // 3: sem dispositivo, dica em português em vez de chamar o SSH.
    relatar("sem-disp", chamar(raiz, "convSemDisp").toString(),
            "1|abra um dispositivo no Emulador para ver o log do convidado");
    // 4: SSH fora do ar vira linha de erro, sem travar.
    relatar("conv-erro", chamar(raiz, "convErro").toString(),
            "1|erro: ssh: convidado fora do ar (ligue o dispositivo)");
    // 5: clique na referência abre a página e seleciona (fluxo 9 remoto).
    relatar("fluxo9", chamar(raiz, "cliqueRef").toString(), "|LoginPage.qml|us:LoginPage.qml#1");
    // 6: aba Comandos lista as 2 linhas do registro.
    relatar("comandos", chamar(raiz, "abaComandos").toString(), "2|comandos");
    // 7: rodar de novo devolve ok e mostra na camada.
    relatar("rodar-dnv", chamar(raiz, "rodarDnv").toString(), "ok|0|oi");
    // 8: abrir pasta devolve ok na camada.
    relatar("abrir-pasta", chamar(raiz, "abrirPasta").toString(), "ok|aberta: /tmp");
    // 9: aba Shell carrega o histórico local.
    relatar("shell-hist", chamar(raiz, "abaShell").toString(), "2|shell|ls /");
    // 10: enviar no Shell mostra `$ comando` e a saída.
    relatar("shell-ok", chamar(raiz, "enviarOk").toString(), "2|saida de ls /");
    // 11: Shell com convidado fora do ar mostra erro limpo.
    relatar("shell-erro", chamar(raiz, "enviarErro").toString(),
            "erro: ssh: convidado fora do ar (ligue o dispositivo)");
    // 12: Shell sem dispositivo sugere abrir no Emulador.
    relatar("shell-sem-disp", chamar(raiz, "shellSemDisp").toString(),
            "abra um dispositivo no Emulador para usar o Shell");
    // 13: nenhum aviso do QML no caminho novo.
    relatar("sem-avisos", avisos.isEmpty() ? QString("ok") : avisos.join(" | "), "ok");
    return reprovado ? 1 : 0;
}
