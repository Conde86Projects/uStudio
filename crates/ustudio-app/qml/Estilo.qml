import QtQuick 2.15
import Lomiri.Components 1.3

// Tema Global do uStudio (M9.1): fonte única dos tokens visuais da
// ferramenta. É a única morada legítima de `#hex` nos QML do uStudio
// (a trava `estilo` no Rust recusa hex fora daqui); os painéis migrados
// só usam `estilo.*`.
//
// Reconciliações (divergências da #49, decididas aqui):
// - Tipografia em `px` × §5 ("sempre textSize, nunca px"): o `textSize`
//   só existe nos componentes Lomiri; nos `Text` QtQuick da ferramenta
//   valem estes ints centralizados (host desktop), e nos componentes
//   Lomiri valem os nomes ao lado (mapa §5: 11→Small, 13→Medium,
//   16→Large, 22→XLarge).
// - Aubergine `#2C001E` × §2 (SuruDark usa Jet): aubergine é a marca do
//   uStudio (trilho e Início), registrado em `doc/padroes-ut.md` §10;
//   as superfícies de trabalho seguem o cinza SuruDark. Raios em `px` centralizados (host) com os nomes do §3
//   (small/medium/large) como referência.
QtObject {
    id: estilo
    // Papéis (matriz da #49, revista no lançamento: superfícies cinza
    // SuruDark em camadas, aubergine só como marca, laranja como acento
    // único — seleção, foco, aba ativa e botão primário).
    readonly property color marca: "#2C001E"
    readonly property color fundo: "#2C2C2C"
    readonly property color fundoBarra: "#242424"
    readonly property color fundoCanvas: "#262626"
    readonly property color campo: "#1F1F1F"
    readonly property color cartao: "#333333"
    readonly property color superficie: "#3A3A3A"
    readonly property color linha: "#404040"
    readonly property color bordaCampo: "#4A4A4A"
    readonly property color selecao: "#4A2A1C"
    readonly property color acento: "#E95420"
    readonly property color texto: "#EDEDED"
    readonly property color textoForte: "#FFFFFF"
    readonly property color textoSecundario: "#AEA79F"
    readonly property color textoApagado: "#7A7A7A"
    readonly property color sombra: "#000000"
    // Moldura do aparelho no canvas.
    readonly property color moldura: "#151515"
    readonly property color molduraBorda: "#555555"
    // Geometria: espaçamentos em `gu`; raios centralizados em px.
    readonly property real espacamentoP: units.gu(0.5)
    readonly property real espacamentoM: units.gu(1)
    readonly property real espacamentoG: units.gu(2)
    readonly property int raioPequeno: 4
    readonly property int raioMedio: 8
    readonly property int raioGrande: 12
    // Tipografia: ints centralizados (≈ textSize ao lado).
    readonly property int tamanhoMiudo: 11
    readonly property int tamanhoMedio: 13
    readonly property int tamanhoGrande: 16
    readonly property int tamanhoTitulo: 22
    // Semânticos de estado e elo (Suru-doc §2; fora da matriz, mas com a
    // mesma regra: moram aqui, nunca soltos nos painéis).
    readonly property color estadoOk: "#3EB34F"
    readonly property color estadoAviso: "#F0A020"
    readonly property color estadoCritico: "#FF6B6B"
    readonly property color elo: "#F28B5C"
    // Movimento (M9.3, §6): só constantes Lomiri + StandardEasing.
    readonly property int duracaoBreve: LomiriAnimation.SnapDuration
    readonly property int duracaoRapida: LomiriAnimation.FastDuration
    readonly property int duracaoMedia: LomiriAnimation.BriskDuration
    readonly property int duracaoLenta: LomiriAnimation.SlowDuration
    readonly property int duracaoLonga: LomiriAnimation.SleepyDuration
    // Convergência (M9.3, §4): abaixo de 80gu, uma coluna.
    readonly property real larguraDobra: units.gu(80)
    // Derivados sem hex novo (estados de hover/pressionado).
    function claro(cor, fator) { return Qt.lighter(cor, fator); }
    function escuro(cor, fator) { return Qt.darker(cor, fator); }
}
