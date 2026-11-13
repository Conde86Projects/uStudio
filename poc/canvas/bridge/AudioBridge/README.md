# AudioBridge

## Overview

Stub QML do plugin nativo `AudioBridge` (T8): expõe a mesma superfície usada pela `MeterPage` do uDecibel real com valores parados (medidor em −80 dB), para o canvas abrir a página sem o plugin nativo.

## Interface

- [qmldir:AudioBridge](qmldir) — `module AudioBridge`; `AudioBridge 1.0 AudioBridge.qml`.
- [AudioBridge.qml:current_db](AudioBridge.qml) — leitura parada (`-80.0`).
- [AudioBridge.qml:min_db](AudioBridge.qml) — leitura parada (`-80.0`).
- [AudioBridge.qml:leq_db](AudioBridge.qml) — leitura parada (`-80.0`).
- [AudioBridge.qml:max_db](AudioBridge.qml) — leitura parada (`-80.0`).
- [AudioBridge.qml:history_json](AudioBridge.qml) — `"[]"`.
- [AudioBridge.qml:sessions_json](AudioBridge.qml) — `"[]"` .
- [AudioBridge.qml:weighting](AudioBridge.qml) — `"A"`.
- [AudioBridge.qml:speed](AudioBridge.qml) — `"Fast"`.
- [AudioBridge.qml:is_running](AudioBridge.qml) — `false` (o `Timer` de 50 ms da página real fica parado).
- [AudioBridge.qml:calibration_offset](AudioBridge.qml) — `0.0`.
- [AudioBridge.qml:last_error](AudioBridge.qml) — `""` (a página observa `onLast_errorChanged`, sinal automático — não redeclarar).
- [AudioBridge.qml:start_listening](AudioBridge.qml) — sem efeito (stub).
- [AudioBridge.qml:stop_listening](AudioBridge.qml) — sem efeito (stub).
- [AudioBridge.qml:tick](AudioBridge.qml) — sem efeito (stub).
- [AudioBridge.qml:reset_stats](AudioBridge.qml) — sem efeito (stub).
- [AudioBridge.qml:toggle_weighting](AudioBridge.qml) — sem efeito (stub).
- [AudioBridge.qml:toggle_speed](AudioBridge.qml) — sem efeito (stub).
- [AudioBridge.qml:set_weighting](AudioBridge.qml) — retorna `true`, sem efeito.
- [AudioBridge.qml:set_speed](AudioBridge.qml) — retorna `true`, sem efeito.
- [AudioBridge.qml:set_calibration](AudioBridge.qml) — sem efeito (stub).
- [AudioBridge.qml:save_snapshot](AudioBridge.qml) — retorna `true`, sem efeito.
- [AudioBridge.qml:clear_sessions](AudioBridge.qml) — retorna `true`, sem efeito.
- [AudioBridge.qml:delete_session](AudioBridge.qml) — retorna `true`, sem efeito.

## Invariants

- Superfície idêntica à usada por `qml/Main.qml` e `qml/pages/MeterPage.qml` do uDecibel real: mesmos nomes de propriedades, métodos e aridade.
- Sem sinal `onLast_errorChanged` declarado: o QML gera o sinal de mudança sozinho; duplicar quebra a importação.
- Somente leitura do original: o stub nunca altera o uDecibel real.

## Side Effects

- Nenhum: todas as ações são no-ops; nenhuma rede, disco ou áudio.

## Verification

- Run: `cargo test` (contrato QML verificado pelos harnesses `run-instrumented.sh --loader on` e pelo binário `poc/app` (removido na 0.2.3; tag `v0.2.2`) em modo `udecibel`).
