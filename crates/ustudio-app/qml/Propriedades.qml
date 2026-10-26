import QtQuick 2.15
import Lomiri.Components 1.3

// Painel de Propriedades (T3.4, M12.2): lê o catálogo pelo fio
// `ponte.propriedades` ("nome|rotulo|tipo|secao|controle|opcoes|padrao"),
// agrupa por seção que dobra (Secao), um controle por linha conforme
// `controle` (campo, medida, cor, interruptor, lista, alinhamento, estilo,
// icone — os dois últimos caem nos vizinhos). Sem valor atual (o painel
// oferece, não espelha — como o POC).
//
// Cabeçalho com o `id:` editável (ponte.renomear_id), busca por rótulo ou
// nome QML e padrão do catálogo em cinza com ↺ (ponte.remover apaga a
// linha, voltando ao padrão).
//
// Campos de texto gravam sozinhos: 0,8 s depois de parar de digitar (o
// parou do CampoTexto), no Enter, ao trocar a seleção, ao buscar e antes
// do Desfazer. Cada linha guarda a chave do objeto em que nasceu, então o
// pendente nunca vai parar no objeto selecionado depois. Vazio ou sem
// mudança não grava.
Column {
    id: painel
    spacing: 4

    property var ponte: null
    property var camada: null
    property var codigo: null
    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    // Buscar filtra as linhas (o filtro grava os pendentes antes).
    property string busca: ""
    onBuscaChanged: gravarPendentes()

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    Row {
        width: parent.width
        spacing: 8
        Text {
            visible: painel.comTitulo
            text: "Propriedades"
            font.bold: true
            color: estilo.texto
        }
        BotaoPlano {
            width: 44
            height: 26
            text: "</>"
            opacity: (camada && camada.chaveSel !== "" && codigo) ? 1.0 : 0.4
            onClicked: {
                if (camada && camada.chaveSel !== "" && codigo) {
                    codigo.ir_para(camada.chaveSel);
                }
            }
        }
    }

    // Objeto em edição (id · Tipo): trocar a seleção nunca passa despercebido.
    Text {
        objectName: "objetoEditado"
        width: painel.width
        visible: text !== ""
        text: painel.objetoEditado(painel.selecao, ponte ? ponte.versao : 0)
        color: estilo.acento
        font.bold: true
        elide: Text.ElideRight
    }

    // `id · Tipo` do rótulo da chave; sem id, só `Tipo (sem id)`. A versão
    // entra só para recalcular depois de gravar (renomear o id).
    function objetoEditado(chave, versao) {
        if (!ponte || chave === "") return "";
        var partes = ponte.descrever(chave).split(" · ");
        if (partes[0] === "") return "";
        if (partes.length < 2 || partes[0].indexOf("(sem id)") >= 0) return partes[0];
        return partes[0] + " · " + partes[1];
    }

    // Só o `id` (`""` sem id). A versão recalcula depois de renomear.
    function idDe(chave, versao) {
        if (!ponte || chave === "") return "";
        var partes = ponte.descrever(chave).split(" · ");
        if (partes.length < 2 || partes[0].indexOf("(sem id)") >= 0) return "";
        return partes[0];
    }

    Text {
        width: painel.width
        visible: !camada || camada.chaveSel === ""
        text: "Selecione um objeto no canvas ou na árvore."
        wrapMode: Text.WordWrap
        color: estilo.texto
        opacity: 0.7
    }

    // `id:` editável (o motor troca a declaração e as referências).
    Row {
        width: painel.width
        spacing: 8
        visible: camada && camada.chaveSel !== ""
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "id"
            font.bold: true
            color: estilo.texto
        }
        CampoTexto {
            id: campoId
            width: parent.width - 40
            exemplo: "sem id"
            text: painel.idDe(painel.selecao, ponte ? ponte.versao : 0)
            property string gravado: ""
            Component.onCompleted: gravado = text
            function gravarPendente() {
                if (text !== "" && text !== gravado && painel.renomear(text)) {
                    gravado = text;
                }
            }
            onAccepted: gravarPendente()
            onParou: gravarPendente()
        }
    }

    // Busca por rótulo ou nome QML (filtra sem sair da seleção).
    CampoTexto {
        width: painel.width
        visible: camada && camada.chaveSel !== ""
        exemplo: "Buscar propriedade…"
        onTextChanged: painel.busca = text
    }

    // Todas as linhas do catálogo para a seleção (`p` tem 7 campos; os 4
    // últimos ganham padrão quando o fio ainda é curto).
    function linhas() {
        if (!ponte || !camada || camada.chaveSel === "") return [];
        var bruto = ponte.propriedades(camada.chaveSel).split("\n");
        var saida = [];
        for (var i = 0; i < bruto.length; i++) {
            if (bruto[i] === "" || bruto[i].indexOf("erro: ") === 0) continue;
            var p = bruto[i].split("|");
            var opcoes = (p.length > 5 && p[5] !== "") ? p[5].split(",") : [];
            saida.push({
                nome: p[0], texto: p[1], tipo: p[2],
                secao: (p.length > 3 && p[3] !== "") ? p[3] : "Geral",
                controle: (p.length > 4 && p[4] !== "") ? p[4] : "campo",
                opcoes: opcoes,
                padrao: (p.length > 6) ? p[6] : ""
            });
        }
        return saida;
    }

    // Seções na ordem em que aparecem no catálogo.
    function secoes() {
        var lista = linhas();
        var saida = [];
        for (var i = 0; i < lista.length; i++) {
            if (saida.indexOf(lista[i].secao) < 0) saida.push(lista[i].secao);
        }
        return saida;
    }

    // Linhas da seção, já filtradas pela busca (rótulo ou nome QML).
    function linhasDaSecao(s) {
        var tudo = linhas();
        var saida = [];
        var q = busca.toLowerCase();
        for (var i = 0; i < tudo.length; i++) {
            var item = tudo[i];
            if (item.secao !== s) continue;
            if (q !== "" && item.texto.toLowerCase().indexOf(q) < 0
                    && item.nome.toLowerCase().indexOf(q) < 0) continue;
            saida.push(item);
        }
        return saida;
    }

    // Bool vira Sim/Não; o resto usa as opções do TOML como estão em QML.
    function opcoesDe(item) {
        if (item.controle === "interruptor" || item.controle === "estilo") {
            return [{ valor: "true", nome: "Sim" },
                    { valor: "false", nome: "Não" }];
        }
        var saida = [];
        for (var i = 0; i < item.opcoes.length; i++) {
            saida.push({ valor: item.opcoes[i], nome: item.opcoes[i] });
        }
        return saida;
    }

    function eEscolha(controle) {
        return controle === "lista" || controle === "alinhamento"
            || controle === "interruptor" || controle === "estilo";
    }

    // Texto, número, medida e nome da API — mais o `icone` e qualquer
    // controle que o painel ainda não conhece (oferece campo em vez de
    // esconder a propriedade).
    function eTexto(controle) {
        return !eEscolha(controle) && controle !== "cor";
    }

    function aplicar(nome, texto) {
        if (!camada) return false;
        return gravar(camada.chaveSel, nome, texto);
    }

    // Grava no objeto `chave`; só re-seleciona se ele ainda é o selecionado.
    function gravar(chave, nome, texto) {
        if (!ponte || !camada || chave === "") return false;
        var r = ponte.definir(chave, nome, texto);
        print("PROPS: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return false;
        }
        if (chave === camada.chaveSel) camada.pendente = r.split("|")[1];
        camada.mensagem = r.split("|")[2];
        return true;
    }

    // Renomeia o `id:` do selecionado (cabeçalho); inválido explica na barra.
    function renomear(novo) {
        if (!ponte || !camada || camada.chaveSel === "") return false;
        var r = ponte.renomear_id(camada.chaveSel, novo);
        print("PROPS: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return false;
        }
        camada.pendente = r.split("|")[1];
        camada.mensagem = r.split("|")[2];
        return true;
    }

    // O ↺ apaga a linha, voltando ao padrão do catálogo.
    function voltarAoPadrao(chave, nome) {
        if (!ponte || !camada || chave === "") return false;
        var r = ponte.remover(chave, nome);
        print("PROPS: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return false;
        }
        if (chave === camada.chaveSel) camada.pendente = r.split("|")[1];
        camada.mensagem = r.split("|")[2];
        return true;
    }

    // Linhas com texto ainda não gravado (cada uma sabe o seu objeto).
    property var pendentes: []

    function registrar(linha) {
        if (pendentes.indexOf(linha) < 0) pendentes.push(linha);
    }

    // Sai da lista quando já gravou (ou não tem o que gravar) e ao ser
    // destruída: a lista nunca guarda linha morta.
    function esquecer(linha) {
        var i = pendentes.indexOf(linha);
        if (i >= 0) pendentes.splice(i, 1);
    }

    // Grava o que estiver digitado e ainda não gravado (o Desfazer chama).
    function gravarPendentes() {
        var lista = pendentes;
        pendentes = [];
        for (var i = 0; i < lista.length; i++) {
            // Linha cujo contexto já morreu (recriada numa recarga): pula.
            if (typeof lista[i].gravarPendente !== "function") continue;
            lista[i].gravarPendente();
        }
    }

    // Trocar a seleção grava antes o que ficou digitado no objeto anterior.
    property string selecao: camada ? camada.chaveSel : ""
    onSelecaoChanged: gravarPendentes()

    Repeater {
        model: painel.secoes()
        delegate: Secao {
            id: grupo
            width: painel.width
            titulo: modelData
            Repeater {
                model: painel.linhasDaSecao(modelData)
                delegate: Column {
                    id: linha
                    width: grupo.width - 16
                    spacing: 2
                    property var item: modelData
                    // Objeto, propriedade e tipo em que a linha nasceu: na
                    // destruição (trocar a seleção) o modelo já mudou.
                    property string chave: ""
                    property string nome: ""
                    property string gravado: ""
                    Component.onCompleted: {
                        chave = camada ? camada.chaveSel : "";
                        nome = item.nome;
                    }
                    Component.onDestruction: painel.esquecer(linha)

                    // O CampoTexto grava pela pausa; a linha só traduz.
                    function gravarPendente() {
                        if (campo.visible && campo.text !== ""
                                && campo.text !== gravado
                                && painel.gravar(linha.chave, linha.nome,
                                                 campo.text)) {
                            gravado = campo.text;
                        }
                        if (campoHex.visible && campoHex.text !== ""
                                && campoHex.text !== gravadoHex
                                && painel.gravar(linha.chave, linha.nome,
                                                 "\"" + campoHex.text + "\"")) {
                            gravadoHex = campoHex.text;
                        }
                        if ((!campo.visible || campo.text === gravado
                             || campo.text === "")
                                && (!campoHex.visible || campoHex.text === gravadoHex
                                    || campoHex.text === "")) {
                            painel.esquecer(linha);
                        }
                    }
                    property string gravadoHex: ""

                    Row {
                        width: parent.width
                        spacing: 6
                        Text {
                            width: parent.width - (volta.visible ? 40 : 8)
                            text: item.texto
                            color: estilo.texto
                            font.bold: true
                            elide: Text.ElideRight
                        }
                        BotaoPlano {
                            id: volta
                            width: 32
                            height: 24
                            visible: item.padrao !== ""
                            text: "↺"
                            onClicked: painel.voltarAoPadrao(linha.chave,
                                                            linha.nome)
                        }
                    }

                    // Padrão do catálogo em cinza (o ↺ apaga a linha).
                    Text {
                        width: parent.width
                        visible: item.padrao !== ""
                        text: "Padrão: " + item.padrao
                        color: estilo.textoApagado
                        font.pixelSize: estilo.tamanhoMiudo
                        elide: Text.ElideRight
                    }

                    // Texto, número, medida e nome da API: grava sozinho (o
                    // Rust cita, converte ou valida conforme o tipo).
                    CampoTexto {
                        id: campo
                        visible: painel.eTexto(item.controle)
                        width: parent.width
                        exemplo: item.padrao
                        onTextChanged: {
                            if (text === gravado) return;
                            painel.registrar(linha);
                        }
                        onAccepted: linha.gravarPendente()
                        onParou: linha.gravarPendente()
                    }

                    // Lista, alinhamento e interruptor: escolhe e aplica.
                    Escolha {
                        visible: painel.eEscolha(item.controle)
                        width: parent.width
                        opcoes: painel.opcoesDe(item)
                        onEscolhido: painel.aplicar(linha.nome, valor)
                    }

                    // Cor: 4 papéis do tema + hex livre (o painel cita o hex).
                    Grid {
                        visible: item.controle === "cor"
                        width: parent.width
                        columns: 2
                        spacing: 4
                        property var fixas: [
                            { nome: "Positiva", valor: "theme.palette.normal.positive",
                              amostra: "#0d7c0d" },
                            { nome: "Negativa", valor: "theme.palette.normal.negative",
                              amostra: "#c7162b" },
                            { nome: "Foco", valor: "theme.palette.normal.focus",
                              amostra: "#e95420" },
                            { nome: "Laranja", valor: "\"#E95420\"", amostra: "#e95420" }
                        ]
                        // Cores do projeto (T39) depois das fixas; recarrega
                        // a cada versão.
                        function montar(v) {
                            var lista = fixas.slice();
                            if (!ponte) return lista;
                            var cores = ponte.tema_cores().split("\n");
                            for (var i = 0; i < cores.length; i++) {
                                if (cores[i] === ""
                                        || cores[i].indexOf("erro: ") === 0) continue;
                                var p = cores[i].split("|");
                                if (p.length < 2) continue;
                                var nomeCor = p[0], valor = p.slice(1).join("|");
                                var amostraCor = "#888888";
                                if (valor.length >= 2 && valor[0] === '"'
                                        && valor[valor.length - 1] === '"') {
                                    var dentro = valor.slice(1, -1);
                                    if (dentro[0] === "#") amostraCor = dentro;
                                }
                                lista.push({ nome: "Projeto · " + nomeCor,
                                             valor: "Theme." + nomeCor,
                                             amostra: amostraCor });
                            }
                            return lista;
                        }
                        Repeater {
                            model: parent.montar(ponte.versao)
                            delegate: BotaoPlano {
                                width: (linha.width - 4) / 2
                                height: 30
                                color: modelData.amostra
                                text: modelData.nome
                                onClicked: painel.aplicar(linha.nome,
                                                         modelData.valor)
                            }
                        }
                    }
                    // Hex livre: grava sozinho, citado.
                    CampoTexto {
                        id: campoHex
                        visible: item.controle === "cor"
                        width: parent.width
                        exemplo: "#rrggbb"
                        onTextChanged: {
                            if (text === gravadoHex) return;
                            painel.registrar(linha);
                        }
                        onAccepted: linha.gravarPendente()
                        onParou: linha.gravarPendente()
                    }
                }
            }
        }
    }
}
