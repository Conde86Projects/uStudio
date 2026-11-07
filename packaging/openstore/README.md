# Manifesto de publicação (OpenStore)

Pacote de referência do app de exemplo: os mesmos arquivos que a loja
exige (`manifest.json`, apparmor, desktop e ícone). O `ustudio check`
passa limpo aqui — é o que "pronto para a OpenStore" significa:

    ustudio check packaging/openstore
    # ok: projeto pronto para a OpenStore

Regras cobradas (ver `ustudio-core/src/loja.rs`, decisões em
`doc/README.md` Q3): app-id no reverso `nome.autor` em minúsculas,
metadados (`title`, `description`, `version` N.N.N, `maintainer`,
`framework`, `architecture`), hooks com apparmor (`policy_groups`,
`policy_version`) e desktop (`[Desktop Entry]`, `Name`, `Exec`,
`Type`, `Icon` com o arquivo no disco).

O teste `exemplo_publicavel_sem_avisos` trava este pacote em zero
avisos; os casos quebrados vivem em `tests/fixtures/loja/`.
Motor genérico do uStudio, sem vínculo com o app de consulta (D1/D4).

## Interface

- `[manifest.json:name]` (`amostra.ustudio`) — app-id reverso `nome.autor` em minúsculas.
- `[manifest.json:title]` / `[manifest.json:description]` / `[manifest.json:version]` (`1.0.0` N.N.N) / `[manifest.json:maintainer]` / `[manifest.json:framework]` (`ubuntu-sdk-20.04.1`) / `[manifest.json:architecture]` (`all`).
- `[manifest.json:hooks.amostra.apparmor]` → `amostra.apparmor`; `[manifest.json:hooks.amostra.desktop]` → `amostra.desktop`.
- `[amostra.apparmor:policy_groups]` (`networking`) / `[amostra.apparmor:policy_version]` (`20.04`).
- `[amostra.desktop:Desktop Entry]` — `Name=Amostra`, `Exec=amostra %U`, `Type=Application`, `Icon=assets/logo.svg`, `X-Lomiri-Touch=true`.
- `[clickable.yaml:builder]` (`pure`) / `[clickable.yaml:install_root_data]` (`manifest.json`, apparmor, desktop, `assets`).
- `[assets/logo.svg]` — arquivo de ícone referenciado pelo campo `Icon`.

## Invariants

- `ustudio check packaging/openstore` deve passar com zero avisos (travado por `exemplo_publicavel_sem_avisos`).
- App-id, metadados, hooks apparmor/desktop e presença do ícone no disco seguem `ustudio-core/src/loja.rs` e `doc/README.md` Q3.
- Pacote é o motor genérico do uStudio, sem vínculo com o app de consulta (D1/D4).
- Casos quebrados vivem em `tests/fixtures/loja/`, não neste diretório.

## Side Effects

- None — diretório somente de referência; nenhuma escrita, rede ou mutação em tempo de execução.

## Verification

- Run: `cargo test`
- Loja: `ustudio check packaging/openstore` (esperado: ok, pronto para a OpenStore)
