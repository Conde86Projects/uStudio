# Perfis de dispositivo

> Fonte: [devices.ubuntu-touch.io](https://devices.ubuntu-touch.io/) e [página de promovidos](https://devices.ubuntu-touch.io/promoted/), consultados em 2026-10-20; telas de `billie2` e `mimir` lidas das páginas de cada aparelho em 2026-10-23.

## O que a estrela significa

A estrela na lista de aparelhos marca os **dispositivos promovidos**. A página de promovidos os divide em dois grupos:

- **Comunidade**: aparelhos com melhor nota de compatibilidade e manutenção contínua pelo porter.
- **Volla**: aparelhos da parceira Volla, que já vêm com Ubuntu Touch instalado.

Esses são os **perfis que o uStudio traz de fábrica**, nos mesmos papéis dos dispositivos padrão do Android Studio. Ela não é a mesma coisa que a nota de compatibilidade (★★★★★★★) das páginas de cada aparelho.

## Perfis padrão

| Perfil (`id`) | Aparelho | Codinome | Tela | Versão mais nova do UT | Grupo |
|---|---|---|---|---|---|
| `fp5` | Fairphone 5 | FP5 | 1224 × 2700, 6,46" | 24.04 noble (estável 24.04-1.4) | Comunidade |
| `fp4` | Fairphone 4 | FP4 | 1080 × 2340, 6,3" | 24.04 noble (estável 24.04-1.4) | Comunidade |
| `billie2` | OnePlus Nord N100 | billie2 | 720 × 1600, 6,52", ~269 PPI | 24.04 noble (estável 24.04-1.4) | Comunidade |
| `mimameid` | Volla Phone 22 | mimameid | 1080 × 2340, 6,3", 410 PPI, notch em V, cantos arredondados | 20.04 focal (OTA-12) | Volla |
| `algiz` | Volla Phone Quintus | algiz | a confirmar (a página não informa) | 20.04 focal (não suportado na versão atual) | Volla |
| `mimir` | Volla Tablet | mimir | 2560 × 1600, 12,6", 240 PPI, cantos arredondados | 24.04 noble (estável 24.04-1.4) | Volla |

Os campos "a confirmar" precisam ser lidos da página de cada aparelho antes de o perfil ir para o código. Não vamos chutar resolução. A página do Volla Tablet traz 12,6" na tabela de especificações e 12,3" na descrição; o perfil usa a tabela.

## Formato do perfil

Um arquivo por perfil em `profiles/<id>.json`:

```json
{
  "id": "fp5",
  "name": "Fairphone 5",
  "codename": "FP5",
  "group": "community",
  "screen": { "width": 1224, "height": 2700, "diagonalIn": 6.46 },
  "gridUnitPx": null,
  "formFactor": "phone",
  "utTargets": ["24.04", "20.04"],
  "skin": { "frame": "skins/fp5.svg", "cornerRadiusPx": 0, "notch": null },
  "vm": { "ramMb": 3072, "cpus": 4 },
  "source": "https://devices.ubuntu-touch.io/device/fp5"
}
```

- **`gridUnitPx`**: quantos pixels vale um `units.gu(1)` nesse aparelho. É o que faz o canvas do Designer e o emulador mostrarem o tamanho certo. Fica `null` até medirmos (no aparelho real, perguntando à comunidade ou na config do port). Enquanto for `null`, o uStudio calcula a partir do PPI e avisa que é uma estimativa.
- **`utTargets`**: versões que o aparelho real roda. O Designer avisa se o projeto mira uma versão que o aparelho escolhido não tem (ex.: projeto 24.04 no Volla 22).

## Como o perfil é usado

| Onde | Uso |
|---|---|
| Canvas do Designer | Proporção da tela e tamanho lógico na moldura (notch ainda não desenhado) |
| Emulador | Resolução do `virtio-gpu`, `GRID_UNIT_PX` no convidado, RAM/CPU da VM |
| Gerador | Nenhum: o código gerado não depende do aparelho (layout em gu) |

**Estimativa do canvas enquanto não há `gridUnitPx`:** a largura lógica da tela sai do tamanho físico, largura em polegadas × 18 gu (largura em px × 18 × diagonal ÷ diagonal em px). Os celulares dão perto de 48 gu e o Volla Tablet perto de 190 gu, então os tamanhos ficam proporcionais entre si; a moldura encolhe para caber e a legenda diz "tamanho estimado". Perfil sem polegadas usa 50 gu; perfil sem tela não aparece no seletor do canvas. "Livre" tira a moldura.

## Perfil personalizado

O usuário pode duplicar um perfil e mudar a resolução, o tamanho e a escala, como no "New Hardware Profile" do Android Studio. Perfis do usuário ficam em `~/.config/ustudio/profiles/`.
