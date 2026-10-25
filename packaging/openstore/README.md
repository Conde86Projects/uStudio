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
