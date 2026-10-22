import QtQuick 2.12

// T8 — stub QML do plugin nativo AudioBridge (Rust via qmetaobject).
//
// O plugin real só existe dentro do binário do uDecibel; no canvas do
// Designer ele é carregado como "loader": este stub expõe a MESMA
// superfície usada pelo QML (propriedades, métodos e o sinal que a
// MeterPage observa) com valores parados. A página abre idêntica,
// só com o medidor parado em -80 dB.
//
// Superfície levantada de qml/Main.qml e qml/pages/MeterPage.qml do
// uDecibel real (somente leitura; o original nunca é alterado).
QtObject {
    id: root

    // A MeterPage observa onLast_errorChanged: é o sinal automático de
    // mudança da propriedade last_error abaixo (não declarar de novo —
    // o QML gera esse sinal sozinho e duplicar dá erro de importação).

    // Leituras (medidor parado).
    property real current_db: -80.0
    property real min_db: -80.0
    property real leq_db: -80.0
    property real max_db: -80.0
    property string history_json: "[]"
    property string sessions_json: "[]"
    property string weighting: "A"
    property string speed: "Fast"
    property bool is_running: false
    property real calibration_offset: 0.0
    property string last_error: ""

    // Ações (sem efeito no stub).
    function start_listening() {}
    function stop_listening() {}
    function tick() {}
    function reset_stats() {}
    function toggle_weighting() {}
    function toggle_speed() {}
    function set_weighting(w) { return true; }
    function set_speed(s) { return true; }
    function set_calibration(offset) {}
    function save_snapshot(label) { return true; }
    function clear_sessions() { return true; }
    function delete_session(index) { return true; }
}
