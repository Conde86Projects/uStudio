# ustudio-consulta/qml

## Overview
Páginas QML do app de consulta: `Consulta.qml` exibe um hexagrama via a ponte, `Harness.qml` carrega a página offscreen com uma ponte falsa para teste.

## Interface
- [Consulta.qml:Page consulta](Consulta.qml) — `Page` com `title: "Consulta"`, pronta para `pageStack.push`
- [Consulta.qml:ponte](Consulta.qml) — `property var ponte` (objeto com `consultar(n)`)
- [Consulta.qml:numero](Consulta.qml) — `property int numero`
- [Consulta.qml:nome](Consulta.qml) — `property string nome`
- [Consulta.qml:original](Consulta.qml) — `property string original`
- [Consulta.qml:julgamento](Consulta.qml) — `property string julgamento`
- [Consulta.qml:linhas](Consulta.qml) — `property var linhas` (base ao topo)
- [Consulta.qml:erro](Consulta.qml) — `property string erro`
- [Consulta.qml:mostrar](Consulta.qml) — `function mostrar(n)`; divide o pipe e preenche as propriedades
- [Harness.qml:falsa](Harness.qml) — `QtObject` com `function consultar(n)` (nº 1 fixo, resto erro)
- [Harness.qml:Consulta](Harness.qml) — instancia `Consulta` com `ponte: falsa`, `mostrar(1)` em `onCompleted`

## Invariants
- `mostrar` só preenche quando o retorno começa com `ok|` e tem ao menos 5 partes; senão copia o texto para `erro` ([Consulta.qml:mostrar](Consulta.qml)).
- `Harness.qml` não vai no módulo QML; serve só para carga offscreen ([Harness.qml:falsa](Harness.qml)).

## Side Effects
- Nenhum direto (UI pura); a leitura do dataset acontece na ponte Rust quando `mostrar` chama `ponte.consultar`.

## Verification
- Run: `cargo test`
