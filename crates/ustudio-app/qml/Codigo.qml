import QtQuick 2.15
import com.ustudio.app 1.0
import QtQuick.Controls 2.15 as QQC
import Lomiri.Components 1.3

// Editor de código (T37/T3.8): texto da página aberta ou de outro arquivo
// do projeto (lista Arquivos), salva no disco (o observador recarrega),
// pula para a linha do objeto e seleciona o objeto da linha do cursor.
// Copiar, Abrir pasta, editor externo e Ver mudanças (`git diff`). Autosave após 1,5 s parado (se "Salvar automático"
// estiver ligado nas Configurações) e Ctrl+S; conflito com edição externa
// pede escolha explícita.
Column {
    id: codigo
    spacing: 4

    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    // Painel aberto ao lado do canvas (o `</>` alterna; ir para o código abre).
    property bool aberto: true
    property var ponte: null
    property var camada: null
    property string base: ""
    property bool sujo: false
    property bool conflito: false
    // "Salvar automático" das Configurações (T7); desligado, só Salvar e Ctrl+S.
    property bool salvarAuto: true
    // Página mostrada (o Rodar pode mostrar outra sem trocar a aberta).
    property string pagina: ""
    // Linha destacada no editor (1-based; -1 = nenhuma): a do objeto
    // selecionado no canvas, ou a da última edição (que pisca).
    property int linhaSel: -1
    // Linha da última edição salva (para o teste e o pisca).
    property int linhaPiscada: -1
    // Fase do pisca (o Timer alterna); o destaque some nas fases ímpares.
    property bool piscaFase: true
    property int contaPisca: 0

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    Text {
        visible: comTitulo
        text: Idioma.tr("Código")
        font.bold: true
        color: estilo.texto
    }

    // Arquivo mostrado: "" = a página (a aberta ou a do Rodar); senão o
    // caminho relativo de outro arquivo do projeto (T3.8).
    property string arquivo: ""
    property bool comArquivos: false
    // `git diff` à vista no lugar do texto ("" = editor).
    property string diff: ""
    property bool vendoDiff: false

    Flow {
        width: parent.width
        spacing: 8
        Text {
            height: 28
            verticalAlignment: Text.AlignVCenter
            objectName: "codigoArquivo"
            text: codigo.relAtual().split("/").pop()
            color: estilo.textoForte
            font.bold: true
            elide: Text.ElideMiddle
            width: Math.min(implicitWidth, codigo.width * 0.5)
        }
        Text {
            height: 28
            verticalAlignment: Text.AlignVCenter
            text: sujo ? Idioma.tr("● editado") : Idioma.tr("salvo")
            color: estilo.texto
            opacity: 0.7
        }
        BotaoPlano {
            height: 28
            text: Idioma.tr("Salvar")
            font.bold: true
            onClicked: codigo.salvar()
        }
        BotaoPlano {
            height: 28
            text: Idioma.tr("Copiar")
            onClicked: codigo.copiar()
        }
        BotaoPlano {
            visible: codigo.arquivo === ""
            height: 28
            text: Idioma.tr("◉ Selecionar")
            onClicked: codigo.selecionarDoCodigo()
        }
    }

    // Arquivos do projeto (QML, manifesto, apparmor, desktop, clickable.yaml).
    BotaoPlano {
        width: parent.width
        height: 24
        aEsquerda: true
        text: (codigo.comArquivos ? "▾ " : "▸ ") + Idioma.tr("Arquivos")
        corTexto: estilo.textoSecundario
        onClicked: codigo.comArquivos = !codigo.comArquivos
    }
    Column {
        id: listaArquivos
        width: parent.width
        visible: codigo.comArquivos
        Repeater {
            model: codigo.comArquivos ? codigo.arquivos() : []
            delegate: BotaoPlano {
                objectName: "arquivo:" + modelData
                width: listaArquivos.width
                height: 22
                aEsquerda: true
                text: "  " + modelData
                corTexto: modelData === codigo.relAtual() ? estilo.acento : estilo.texto
                onClicked: codigo.abrirArquivo(modelData)
            }
        }
    }

    Item {
        width: parent.width
        // O resto da coluna: o rodapé e o aviso de conflito ficam embaixo.
        height: Math.max(80, codigo.height - y - rodape.height - 8
                         - (codigo.conflito ? avisoConflito.height + linhaConflito.height + 8 : 0))
        Rectangle {
            anchors.fill: parent
            color: estilo.campo
        }
        // Ver mudanças: o diff no lugar do texto, só leitura.
        Flickable {
            visible: codigo.vendoDiff
            anchors.fill: parent
            clip: true
            contentWidth: textoDiff.width
            contentHeight: textoDiff.paintedHeight
            QQC.ScrollBar.vertical: QQC.ScrollBar { policy: QQC.ScrollBar.AlwaysOn }
            TextEdit {
                id: textoDiff
                objectName: "textoDiff"
                readOnly: true
                selectByMouse: true
                font.family: "monospace"
                color: estilo.texto
                text: codigo.diff === "" ? Idioma.tr("Sem mudanças desde o último commit.") : codigo.diff
            }
        }
        Flickable {
            id: vista
            visible: !codigo.vendoDiff
            anchors.fill: parent
            clip: true
        contentWidth: texto.width
        contentHeight: texto.paintedHeight
        // Linha longa rola para o lado em vez de ser cortada.
        flickableDirection: Flickable.AutoFlickIfNeeded
        QQC.ScrollBar.horizontal: QQC.ScrollBar { policy: QQC.ScrollBar.AlwaysOn }
        QQC.ScrollBar.vertical: QQC.ScrollBar { policy: QQC.ScrollBar.AlwaysOn }
        // Faixa da linha do selecionado (ou da última edição, piscando).
        Rectangle {
            id: destaqueLinha
            objectName: "destaqueLinha"
            visible: codigo.linhaSel > 0 && !codigo.vendoDiff && codigo.piscaFase
            width: Math.max(vista.width, texto.implicitWidth)
            height: codigo.alturaLinha()
            y: codigo.topoLinha(codigo.linhaSel)
            color: estilo.selecao
            opacity: 0.6
        }
        TextEdit {
            id: texto
            objectName: "editorTexto"
            // Largura natural do texto (não depende da própria largura).
            width: Math.max(vista.width, implicitWidth)
            wrapMode: TextEdit.NoWrap
            font.family: "monospace"
            color: estilo.texto
            selectByMouse: true
            onTextChanged: {
                codigo.sujo = (text !== codigo.base);
                if (codigo.salvarAuto) autoSalvar.restart();
            }
        }
        }
    }

    Flow {
        id: rodape
        width: parent.width
        spacing: 8
        BotaoPlano {
            height: 26
            text: Idioma.tr("Abrir pasta")
            onClicked: codigo.abrirFora(codigo.raiz())
        }
        BotaoPlano {
            height: 26
            text: Idioma.tr("Abrir no editor externo")
            onClicked: codigo.abrirFora(codigo.raiz() + "/" + codigo.relAtual())
        }
        BotaoPlano {
            height: 26
            text: codigo.vendoDiff ? Idioma.tr("Voltar ao código") : Idioma.tr("Ver mudanças")
            onClicked: codigo.verMudancas()
        }
    }

    Text {
        id: avisoConflito
        width: parent.width
        visible: codigo.conflito
        text: Idioma.tr("Mudou fora do Designer.")
        wrapMode: Text.WordWrap
        color: estilo.texto
    }

    Row {
        id: linhaConflito
        width: parent.width
        spacing: 8
        visible: codigo.conflito
        BotaoPlano {
            height: 28
            text: Idioma.tr("Salvar por cima")
            font.bold: true
            onClicked: {
                codigo.conflito = false;
                codigo.salvar();
            }
        }
        BotaoPlano {
            height: 28
            text: Idioma.tr("Recarregar")
            onClicked: {
                codigo.conflito = false;
                codigo.reler();
            }
        }
    }

    Shortcut {
        sequence: StandardKey.Save
        enabled: codigo.aberto && codigo.visible
        onActivated: codigo.salvar()
    }

    Timer {
        id: autoSalvar
        interval: 1500
        onTriggered: {
            if (codigo.sujo) codigo.salvar();
        }
    }

    Timer {
        id: pisca
        interval: 220
        repeat: true
        onTriggered: {
            codigo.contaPisca++;
            codigo.piscaFase = (codigo.contaPisca % 2 === 0);
            if (codigo.contaPisca >= 6) {
                stop();
                codigo.piscaFase = true;
                codigo.destacarSelecao();
            }
        }
    }

    Connections {
        target: codigo.camada
        function onChaveSelChanged() { codigo.destacarSelecao(); }
    }

    Connections {
        target: ponte
        function onPaginaChanged() {
            if (codigo.sujo) {
                codigo.conflito = true;
                return;
            }
            codigo.conflito = false;
            codigo.reler();
        }
    }

    // Nome do arquivo no fim da URL (`…/qml/pages/Nome.qml`).
    function baseDaUrl(url) {
        var u = String(url);
        return u.slice(u.lastIndexOf("/") + 1);
    }

    // ── Arquivos (T3.8) ─────────────────────────────────────────────
    function arquivos() {
        if (!ponte) return [];
        var r = ponte.codigo_arquivo("listar", "", "");
        return r.indexOf("ok|") === 0 ? r.slice(3).split("\n").filter(function (a) { return a !== ""; }) : [];
    }
    // Caminho relativo do que está à vista (a página: achada na lista).
    function relAtual() {
        if (arquivo !== "") return arquivo;
        var nome = nomePagina();
        var achado = arquivos().filter(function (a) { return a.split("/").pop() === nome; })[0];
        return achado || nome;
    }
    // A página à vista: a aberta (o `pagina` dela é o Host do canvas) ou a
    // que o Rodar mostrou.
    function nomePagina() {
        return ponte && pagina === baseDaUrl(ponte.pagina) ? ponte.pagina_atual : pagina;
    }
    function raiz() { return ponte ? ponte.raiz_aberta() : ""; }
    function abrirFora(caminho) {
        if (caminho === "") return;
        Qt.openUrlExternally("file://" + caminho.split("/").map(encodeURIComponent).join("/"));
    }
    // Página do projeto abre no canvas (o editor segue); outro arquivo
    // aparece aqui mesmo.
    function abrirArquivo(rel) {
        if (sujo && !salvar()) return false;
        vendoDiff = false;
        var nome = rel.split("/").pop();
        var paginas = ponte.paginas.split("\n");
        if (rel.indexOf("qml/pages/") === 0 && paginas.indexOf(nome) >= 0) {
            arquivo = "";
            if (nome === ponte.pagina_atual) return ler();
            var a = ponte.abrir_pagina(nome);
            if (a !== "ok") { camada.mensagem = a; return false; }
            return ler();
        }
        var r = ponte.codigo_arquivo("ler", rel, "");
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return false;
        }
        arquivo = rel;
        base = r.slice(3);
        texto.text = base;
        sujo = false;
        autoSalvar.stop();
        destacarSelecao();
        return true;
    }
    function reler() { return arquivo === "" ? ler() : abrirArquivo(arquivo); }
    function copiar() {
        var c = texto.cursorPosition;
        texto.selectAll();
        texto.copy();
        texto.deselect();
        texto.cursorPosition = c;
        camada.mensagem = Idioma.tr("%1 copiado.").arg(relAtual().split("/").pop());
    }
    function verMudancas() {
        if (vendoDiff) { vendoDiff = false; return; }
        var r = ponte.codigo_arquivo("diff", relAtual(), "");
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return;
        }
        diff = r.slice(3);
        vendoDiff = true;
    }

    function ler() {
        if (!ponte) return false;
        if (ponte.pagina === "") return false;
        var r = ponte.codigo_ler();
        if (r.indexOf("erro: ") === 0) {
            camada.mensagem = r;
            return false;
        }
        arquivo = "";
        vendoDiff = false;
        pagina = baseDaUrl(ponte.pagina);
        base = r;
        texto.text = r;
        sujo = false;
        autoSalvar.stop();
        destacarSelecao();
        return true;
    }

    // Mostra outra página sem trocar a aberta (o salvar trava até voltar).
    function lerPagina(nome) {
        if (!ponte) return false;
        var r = ponte.codigo_ler_pagina(nome);
        if (r.indexOf("erro: ") === 0) {
            camada.mensagem = r;
            return false;
        }
        arquivo = "";
        vendoDiff = false;
        pagina = nome;
        base = r;
        texto.text = r;
        sujo = false;
        autoSalvar.stop();
        destacarSelecao();
        return true;
    }

    function salvar() {
        if (!ponte || !sujo) return true;
        if (arquivo !== "") {
            var ra = ponte.codigo_arquivo("salvar", arquivo, texto.text);
            print("CÓDIGO: " + arquivo + " " + ra);
            if (ra.indexOf("ok|") !== 0) {
                camada.mensagem = ra;
                var ma = ra.match(/linha (\d+)/);
                if (ma) gotoLinha(parseInt(ma[1], 10));
                return false;
            }
            base = texto.text;
            sujo = false;
            camada.mensagem = Idioma.tr("%1 salvo.").arg(arquivo.split("/").pop());
            piscarEdicao();
            return true;
        }
        if (pagina !== "" && pagina !== baseDaUrl(ponte.pagina)) {
            camada.mensagem = Idioma.tr("Mostrando %1: corrija no disco e abra a página.").arg(pagina);
            return false;
        }
        var r = ponte.codigo_salvar(texto.text);
        print("CÓDIGO: " + r);
        if (r !== "ok") {
            camada.mensagem = r;
            var m = r.match(/linha (\d+)/);
            if (m) gotoLinha(parseInt(m[1], 10));
            return false;
        }
        base = texto.text;
        sujo = false;
        camada.pendente = camada.chaveSel;
        camada.mensagem = Idioma.tr("Salvo.");
        piscarEdicao();
        return true;
    }

    // Posição (índice) do começo da linha n (1-based) no texto.
    function posicaoLinha(n) {
        var t = texto.text;
        var p = 0;
        for (var i = 1; i < n && p >= 0; i++) {
            p = t.indexOf("\n", p);
            if (p >= 0) p++;
        }
        return p < 0 ? t.length : p;
    }
    function topoLinha(n) { return texto.positionToRectangle(posicaoLinha(n)).y; }
    function alturaLinha() {
        var linhas = texto.text.split("\n").length;
        if (linhas < 1 || texto.paintedHeight <= 0) return texto.font.pixelSize * 1.3;
        return texto.paintedHeight / linhas;
    }
    // Rola até a linha sem mexer o cursor (destaque automático).
    function rolarPara(n) {
        var r = texto.positionToRectangle(posicaoLinha(n));
        vista.contentY = Math.max(0, r.y - 40);
    }
    function gotoLinha(n) {
        var p = posicaoLinha(n);
        texto.cursorPosition = p;
        texto.forceActiveFocus();
        linhaSel = n;
        rolarPara(n);
    }
    // Linha do objeto selecionado no canvas (sem reler: não mexe no
    // que está sendo editado). Sem seleção, ou fora da página, apaga.
    function destacarSelecao() {
        pisca.stop();
        piscaFase = true;
        // Só na página aberta: em outra página ou arquivo a linha é de outro texto.
        if (!ponte || arquivo !== "" || pagina !== baseDaUrl(ponte.pagina)
                || !camada || camada.chaveSel === "") {
            linhaSel = -1;
            return;
        }
        var linha = ponte.codigo_linha(camada.chaveSel);
        if (linha < 1) {
            linhaSel = -1;
            return;
        }
        linhaSel = linha;
        rolarPara(linha);
    }
    // Marca a linha da última edição e pisca 3 vezes; no fim volta ao
    // destaque da seleção.
    function piscarEdicao() {
        var antes = texto.text.slice(0, texto.cursorPosition);
        linhaPiscada = antes.split("\n").length;
        linhaSel = linhaPiscada;
        rolarPara(linhaPiscada);
        piscaFase = true;
        contaPisca = 0;
        pisca.restart();
    }

    // `</>`: abre a página (sempre a aberta) na linha do objeto.
    function ir_para(chave) {
        if (!ponte) return;
        aberto = true;
        if (!ler()) return;
        var linha = ponte.codigo_linha(chave);
        print("CÓDIGO: ir para " + chave + " linha " + linha);
        if (linha < 0) {
            camada.mensagem = Idioma.tr("Fora da página atual.");
            return;
        }
        gotoLinha(linha);
    }

    // Código → clique: objeto da linha do cursor seleciona no canvas.
    function selecionarDoCodigo() {
        if (!ponte) return;
        var antes = texto.text.slice(0, texto.cursorPosition);
        var linha = antes.split("\n").length;
        var chave = ponte.codigo_objeto(linha);
        print("CÓDIGO: objeto " + chave + " na linha " + linha);
        if (chave === "") {
            camada.mensagem = Idioma.tr("Nenhum objeto nessa linha.");
            return;
        }
        camada.selecionar(chave);
    }

    Component.onCompleted: {
        ler();
    }
}
