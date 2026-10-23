# Mapa de contextos

Dois contextos, dois glossários.

*Estado: `Final` — v1 aceita explicitamente.*

| Contexto | Glossário | Cobre |
|---|---|---|
| uStudio (ferramenta) | [../GLOSSARY.md](../GLOSSARY.md) | botões, páginas, funções — linguagem visível de quem usa o Designer |
| App de consulta (conteúdo) | [consulta.md](consulta.md) | hexagramas e dados do app |

## Decisões assentadas

- **D1 — hexagramas fora do uStudio**: "hexagramas" pertence ao domínio
  de conteúdo do app de consulta, não à ferramenta. Zero ocorrências no
  repo confirmam que o termo é novo aqui.
- **D2 — tudo neste checkout**: o glossário do app e este mapa moram
  neste repo, sob `doc/` — sem sincronia entre repos a cada termo novo.

## Decisões assentadas (cont.)

- **D3 — `doc/consulta.md`**: nome curto no padrão dos vizinhos
  (`telas.md`, `fluxos.md`); renomeia quando o nome do app assentar.

## Decisões assentadas (cont.)

- **D4 — hexagrama é dado, interface é meio**: o hexagrama (nome,
  julgamento, imagem, 64 figuras yin/yang) é o dado central que a
  consulta retorna; páginas, botões e funções só exibem, interagem e
  navegam. Termo registrado em `consulta.md`.
- **D5 — v1 fechada**: quatro termos (`Função`, `Botão`, `Página`,
  `Hexagrama`); novos termos de dados só quando o desenho do app exigir.
