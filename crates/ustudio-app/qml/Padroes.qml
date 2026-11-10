import QtQuick 2.15
import com.ustudio.app 1.0
import Lomiri.Components 1.3

// Padrões (T3.10): duas verificações num painel. "Esta página" traz os
// avisos do Verificador de padrões (T40): "Ver" seleciona o objeto,
// Corrigir aplica edição desfazível, Por quê? mostra a seção do padrão,
// Ignorar grava em designer.json. "Loja (OpenStore)" traz as regras que a
// OpenStore exige do projeto (M8.5), cada uma apontando `arquivo:linha`.
Column {
    id: padroes
    spacing: 10

    // Mantido por compatibilidade (o título vem da Secao).
    property bool comTitulo: true
    property var ponte: null
    property var camada: null
    property int giro: 0

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    // Total de avisos (página + loja), para o selo da seção.
    readonly property int total: avisos(chaveAtual()).length + avisosLoja(chaveAtual()).length

    function avisos(v) {
        if (!ponte) return [];
        var linhas = ponte.padroes().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            if (p.length < 5) continue;
            saida.push({ chave: p[0], regra: p[1],
                         mensagem: p.slice(2, p.length - 2).join("|"),
                         fix: p[p.length - 2], mais: p[p.length - 1] });
        }
        return saida;
    }

    function erro(v) {
        if (!ponte) return "";
        var linhas = ponte.padroes().split("\n");
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i].indexOf("erro: ") === 0) return linhas[i];
        }
        return "";
    }

    // Avisos da loja (M8.5): `arquivo:linha` aponta o ponto exato. Sem
    // correção automática: o conserto é no manifesto, no apparmor ou no
    // ícone, arquivo por arquivo.
    function avisosLoja(v) {
        if (!ponte || !ponte.loja) return [];
        var linhas = ponte.loja().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            if (p.length < 3) continue;
            saida.push({ onde: p[0], regra: p[1],
                         mensagem: p.slice(2, p.length - 1).join("|"),
                         mais: p[p.length - 1] });
        }
        return saida;
    }

    // ── Esta página ─────────────────────────────────────────────────────
    Subtitulo {
        titulo: Idioma.tr("Esta página")
        explicacao: Idioma.tr("Medidas, fontes e cores fora do padrão do Ubuntu Touch.")
    }

    Text {
        width: padroes.width
        visible: padroes.erro(padroes.chaveAtual()) !== ""
        text: Idioma.msg(padroes.erro(padroes.chaveAtual()))
        wrapMode: Text.WordWrap
        color: estilo.estadoCritico
    }

    Tudo {
        visible: padroes.erro(padroes.chaveAtual()) === ""
                 && padroes.avisos(padroes.chaveAtual()).length === 0
        texto: Idioma.tr("Nada fora do padrão nesta página.")
    }

    Repeater {
        model: padroes.avisos(padroes.chaveAtual())
        delegate: Cartao {
            mensagem: modelData.mensagem
            Flow {
                width: parent.width
                spacing: 4
                BotaoPlano {
                    text: Idioma.tr("Ver")
                    onClicked: {
                        print("PADRÕES: ver " + modelData.chave);
                        if (camada) camada.selecionar(modelData.chave);
                    }
                }
                BotaoPlano {
                    visible: modelData.fix === "1"
                    text: Idioma.tr("Corrigir")
                    primario: true
                    onClicked: padroes.corrigir(modelData.chave, modelData.regra)
                }
                BotaoPlano {
                    text: Idioma.tr("Por quê?")
                    corTexto: estilo.elo
                    onClicked: { if (camada) camada.mensagem = modelData.mais; }
                }
                BotaoPlano {
                    text: Idioma.tr("Ignorar aqui")
                    corTexto: estilo.textoSecundario
                    onClicked: padroes.ignorar(modelData.chave, modelData.regra)
                }
            }
        }
    }

    // ── Loja (OpenStore) ────────────────────────────────────────────────
    Subtitulo {
        titulo: Idioma.tr("Loja (OpenStore)")
        explicacao: Idioma.tr("O que a OpenStore exige para publicar: manifesto, app-id nome.autor, metadados, apparmor, atalho .desktop e ícone.")
    }

    Tudo {
        visible: padroes.avisosLoja(padroes.chaveAtual()).length === 0
        texto: Idioma.tr("Pronto para a loja: passa nas 7 regras da OpenStore.")
    }

    Repeater {
        model: padroes.avisosLoja(padroes.chaveAtual())
        delegate: Cartao {
            onde: modelData.onde
            mensagem: modelData.mensagem
            BotaoPlano {
                text: Idioma.tr("Por quê?")
                corTexto: estilo.elo
                onClicked: { if (camada) camada.mensagem = modelData.mais; }
            }
        }
    }

    // Gerar os manifestos (manifest.json, .apparmor, .desktop) na raiz do
    // projeto: valida tudo antes e só grava se estiver certo.
    property bool gerando: false
    BotaoPlano {
        objectName: "gerarManifestos"
        visible: !padroes.gerando
        text: Idioma.tr("Gerar manifestos…")
        onClicked: padroes.gerando = true
    }
    Column {
        visible: padroes.gerando
        width: padroes.width
        spacing: 4
        Text {
            width: parent.width
            text: Idioma.tr("Grava manifest.json, <app-id>.apparmor e <app-id>.desktop na raiz do projeto (por cima dos que existirem).")
            color: estilo.textoApagado
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }
        CampoTexto { id: mAppId; objectName: "manifestoAppId"; width: parent.width; exemplo: Idioma.tr("app-id (meuapp.meuautor)") }
        CampoTexto { id: mNome; objectName: "manifestoNome"; width: parent.width; exemplo: Idioma.tr("nome do app") }
        CampoTexto { id: mDescricao; objectName: "manifestoDescricao"; width: parent.width; exemplo: Idioma.tr("descrição em uma frase") }
        CampoTexto { id: mVersao; objectName: "manifestoVersao"; width: parent.width; text: "1.0.0"; exemplo: "1.0.0" }
        CampoTexto { id: mMantenedor; objectName: "manifestoMantenedor"; width: parent.width; exemplo: Idioma.tr("Nome <email>") }
        Escolha {
            id: mFramework
            width: parent.width
            valor: "ubuntu-sdk-20.04.1"
            opcoes: [{ valor: "ubuntu-sdk-20.04.1", nome: "UT 20.04" }, { valor: "ubuntu-touch-24.04-1.x", nome: "UT 24.04" }]
            onEscolhido: mFramework.valor = valor
        }
        Row {
            spacing: 6
            BotaoPlano {
                objectName: "manifestoGerar"
                primario: true
                text: Idioma.tr("Gerar")
                onClicked: padroes.gerarManifestos()
            }
            BotaoPlano {
                text: Idioma.tr("Cancelar")
                onClicked: padroes.gerando = false
            }
        }
    }
    function gerarManifestos() {
        var r = String(ponte.gerar_manifestos(mAppId.text.trim(), mNome.text.trim(), mDescricao.text.trim(),
                                              mVersao.text.trim(), mMantenedor.text.trim(), mFramework.valor));
        print("PADRÕES: manifestos " + r);
        if (r.indexOf("ok|") !== 0) {
            if (camada) camada.mensagem = r;
            return;
        }
        if (camada) camada.mensagem = Idioma.tr("Manifestos gravados: %1.").arg(r.slice(3).split(",").join(", "));
        padroes.gerando = false;
        giro++;   // relê as regras da loja
    }

    // Versão + giro: recarrega a cada edição e a cada ignorar.
    function chaveAtual() {
        var v = ponte ? ponte.versao : 0;
        return v + padroes.giro;
    }

    function corrigir(chave, regra) {
        if (!ponte) return;
        var r = ponte.corrigir_padrao(chave, regra);
        print("PADRÕES: corrigir " + r);
        if (r.indexOf("ok|") !== 0 && camada) camada.mensagem = r;
    }

    function ignorar(chave, regra) {
        if (!ponte) return;
        var r = ponte.ignorar_padrao(chave, regra);
        print("PADRÕES: ignorar " + r);
        if (r === "ok") giro++;
        else if (camada) camada.mensagem = r;
    }

    // Título de cada verificação, com uma linha do que ela confere.
    component Subtitulo: Column {
        property string titulo: ""
        property string explicacao: ""
        width: padroes.width
        spacing: 2
        Text {
            text: parent.titulo
            color: estilo.textoForte
            font.bold: true
        }
        Text {
            width: parent.width
            text: parent.explicacao
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }
    }

    // Estado sem avisos: ✓ verde e a frase.
    component Tudo: Row {
        property string texto: ""
        width: padroes.width
        spacing: 6
        Text {
            text: "✓"
            color: estilo.estadoOk
            font.bold: true
        }
        Text {
            width: parent.width - 20
            text: parent.texto
            color: estilo.textoSecundario
            wrapMode: Text.WordWrap
        }
    }

    // Um aviso: faixa de alerta à esquerda, onde (opcional), a mensagem e
    // as ações embaixo.
    component Cartao: Rectangle {
        id: cartao
        property string onde: ""
        property string mensagem: ""
        default property alias acoes: linhaAcoes.data
        width: padroes.width
        height: corpo.height + 16
        radius: estilo.raioPequeno
        color: estilo.cartao
        border.color: estilo.linha
        Rectangle {
            width: 3
            height: parent.height - 2
            y: 1
            x: 1
            radius: 1
            color: estilo.estadoAviso
        }
        Column {
            id: corpo
            x: 12
            y: 8
            width: parent.width - 20
            spacing: 6
            Text {
                visible: cartao.onde !== ""
                width: parent.width
                text: cartao.onde
                color: estilo.textoApagado
                font.family: "monospace"
                font.pixelSize: estilo.tamanhoMiudo
                elide: Text.ElideMiddle
            }
            Text {
                width: parent.width
                text: Idioma.msg(cartao.mensagem)
                color: estilo.texto
                wrapMode: Text.WordWrap
            }
            Item {
                id: linhaAcoes
                width: parent.width
                height: childrenRect.height
            }
        }
    }
}
