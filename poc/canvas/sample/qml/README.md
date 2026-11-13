# sample/qml

## Overview

Amostra QML editável do canvas (T6): `MainView` + `PageStack` que empilha a página de login com componentes Lomiri reais. É o alvo editável do staging (`USTUDIO_MODO=sample`); empacotamento Click descrito por `manifest.json`/`clickable.yaml` na pasta `sample/`.

## Interface

- [Main.qml:root](Main.qml) — `MainView` (`sample.ustudio`, `47x104 gu`, tema `SuruDark`).
- [Main.qml:pageStack](Main.qml) — `PageStack` que empilha `pages/LoginPage.qml` ao completar.
- [pages/LoginPage.qml:loginPage](pages/LoginPage.qml) — `Page` com `PageHeader` ("Entrar").
- [pages/LoginPage.qml:form](pages/LoginPage.qml) — `Column` do formulário.
- [pages/LoginPage.qml:emailField](pages/LoginPage.qml) — `TextField` do e-mail.
- [pages/LoginPage.qml:enterButton](pages/LoginPage.qml) — `Button` "Entrar" (cor `positive`).
- [pages/LoginPage.qml:button1](pages/LoginPage.qml) — `Button` alvo dos auto-testes de clique/cor/soltar.

## Invariants

- `Main.qml` é a entrada: `PageStack` empilha `pages/LoginPage.qml` por URL resolvida.
- `button1` existe e é selecionável: os auto-testes de clique, cor e soltar dependem dele.
- Escopo deste contrato: só `qml/` + `manifest.json`/`clickable.yaml`; `assets/` (ex. `logo.svg`) e `build/` (artefato, excluído) não são contrato.

## Side Effects

- Nenhum: QML declarativo; `onClicked` só imprime no console.

## Verification

- Run: `cargo test` (amostra exercitada por `run-sample.sh` e, até a 0.2.2, pelo binário `poc/app` em modo `sample` (removido; tag `v0.2.2`)).
