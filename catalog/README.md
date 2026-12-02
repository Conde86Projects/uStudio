# catalog

## Overview

Data-contract package: one TOML file per QML component offered in the
uStudio component palette. Each file declares the component's identity
(`type`, `label`, `group`), documentation link, child policy, signals,
supported frameworks, QML insert snippet, and its editable
`[[propriedades]]` table. No Rust code lives here; consumers
(`crates/ustudio-core`) read these contracts to render the palette,
property editors, and code generation.

## Interface

Shared schema — every file defines these top-level keys
(examples from [Button.toml: type](./Button.toml),
[Label.toml: textSize](./Label.toml), [Item.toml: aceita_filhos](./Item.toml)):

| Key | Meaning |
| --- | ------- |
| `type` | QML type name; always equals the file basename |
| `label` | Display name in Portuguese |
| `group` | Palette group (`Básicos`, `Entrada`, `Estrutura`, `Feedback`, `Layout`, `Listas`, `Mídia`, `Conectividade`, `Sensores`, `Sistema`) |
| `descricao` | One-line description in Portuguese |
| `doc` | Upstream API documentation URL |
| `aceita_filhos` | Whether the component accepts child items |
| `sinais` | QML signals the component emits |
| `frameworks` | Supported Ubuntu Touch frameworks |
| `insert` | QML snippet template inserted on palette drop (`${id}` placeholder) |
| `[[propriedades]]` | Editable properties; each entry has `nome`, `rotulo`, `tipo`, `secao`, `controle`, `padrao`, optional `opcoes` |

Component contracts by group:

| Contract | Type | Group |
| -------- | ---- | ----- |
| [Accelerometer.toml](./Accelerometer.toml) | `Accelerometer` | Sensores |
| [ActivityIndicator.toml](./ActivityIndicator.toml) | `ActivityIndicator` | Feedback |
| [AmbientLightSensor.toml](./AmbientLightSensor.toml) | `AmbientLightSensor` | Sensores |
| [Audio.toml](./Audio.toml) | `Audio` | Mídia |
| [BluetoothDiscoveryModel.toml](./BluetoothDiscoveryModel.toml) | `BluetoothDiscoveryModel` | Conectividade |
| [BluetoothSocket.toml](./BluetoothSocket.toml) | `BluetoothSocket` | Conectividade |
| [BottomEdge.toml](./BottomEdge.toml) | `BottomEdge` | Estrutura |
| [Button.toml](./Button.toml) | `Button` | Básicos |
| [Camera.toml](./Camera.toml) | `Camera` | Mídia |
| [CheckBox.toml](./CheckBox.toml) | `CheckBox` | Entrada |
| [Column.toml](./Column.toml) | `Column` | Layout |
| [ComboButton.toml](./ComboButton.toml) | `ComboButton` | Entrada |
| [Compass.toml](./Compass.toml) | `Compass` | Sensores |
| [ContentPeer.toml](./ContentPeer.toml) | `ContentPeer` | Sistema |
| [Dialog.toml](./Dialog.toml) | `Dialog` | Feedback |
| [Flickable.toml](./Flickable.toml) | `Flickable` | Layout |
| [Grid.toml](./Grid.toml) | `Grid` | Layout |
| [Gyroscope.toml](./Gyroscope.toml) | `Gyroscope` | Sensores |
| [HapticsEffect.toml](./HapticsEffect.toml) | `HapticsEffect` | Feedback |
| [Icon.toml](./Icon.toml) | `Icon` | Básicos |
| [Image.toml](./Image.toml) | `Image` | Básicos |
| [Item.toml](./Item.toml) | `Item` | Layout |
| [Label.toml](./Label.toml) | `Label` | Básicos |
| [ListItem.toml](./ListItem.toml) | `ListItem` | Listas |
| [ListItemLayout.toml](./ListItemLayout.toml) | `ListItemLayout` | Listas |
| [ListView.toml](./ListView.toml) | `ListView` | Listas |
| [Loader.toml](./Loader.toml) | `Loader` | Estrutura |
| [LomiriShape.toml](./LomiriShape.toml) | `LomiriShape` | Layout |
| [Magnetometer.toml](./Magnetometer.toml) | `Magnetometer` | Sensores |
| [Map.toml](./Map.toml) | `Map` | Mídia |
| [MouseArea.toml](./MouseArea.toml) | `MouseArea` | Entrada |
| [MultiPointTouchArea.toml](./MultiPointTouchArea.toml) | `MultiPointTouchArea` | Entrada |
| [OptionSelector.toml](./OptionSelector.toml) | `OptionSelector` | Entrada |
| [OrientationSensor.toml](./OrientationSensor.toml) | `OrientationSensor` | Sensores |
| [Page.toml](./Page.toml) | `Page` | Estrutura |
| [PageHeader.toml](./PageHeader.toml) | `PageHeader` | Estrutura |
| [PinchArea.toml](./PinchArea.toml) | `PinchArea` | Entrada |
| [Repeater.toml](./Repeater.toml) | `Repeater` | Listas |
| [Popover.toml](./Popover.toml) | `Popover` | Feedback |
| [Rectangle.toml](./Rectangle.toml) | `Rectangle` | Layout |
| [PositionSource.toml](./PositionSource.toml) | `PositionSource` | Sensores |
| [ProgressBar.toml](./ProgressBar.toml) | `ProgressBar` | Feedback |
| [ProximitySensor.toml](./ProximitySensor.toml) | `ProximitySensor` | Sensores |
| [Row.toml](./Row.toml) | `Row` | Layout |
| [ScrollView.toml](./ScrollView.toml) | `ScrollView` | Layout |
| [Sections.toml](./Sections.toml) | `Sections` | Estrutura |
| [Slider.toml](./Slider.toml) | `Slider` | Entrada |
| [Switch.toml](./Switch.toml) | `Switch` | Entrada |
| [TextArea.toml](./TextArea.toml) | `TextArea` | Entrada |
| [TextField.toml](./TextField.toml) | `TextField` | Entrada |
| [ThemeEffect.toml](./ThemeEffect.toml) | `ThemeEffect` | Feedback |
| [Timer.toml](./Timer.toml) | `Timer` | Sistema |
| [TouchPoint.toml](./TouchPoint.toml) | `TouchPoint` | Entrada |
| [Video.toml](./Video.toml) | `Video` | Mídia |

Notable symbols: [Button.toml: sinais](./Button.toml) (`clicked`),
[Label.toml: sinais](./Label.toml) (`linkActivated`),
[Item.toml: aceita_filhos](./Item.toml) (`true`),
container contracts with `aceita_filhos = true` include
[Column.toml](./Column.toml), [Dialog.toml](./Dialog.toml),
[Grid.toml](./Grid.toml), [Flickable.toml](./Flickable.toml).

## Invariants

- `type` equals the file basename in all 48 contracts
  (verified: `[Button.toml: type]` is `"Button"`, etc.).
- Every contract declares `type`, `label`, `group`, `descricao`,
  `frameworks`, and `insert`; `doc` is present on the sampled files.
- `group` is always one of the ten vocabulary values in the schema
  table above.
- Each `[[propriedades]]` entry carries `nome`, `rotulo`, `tipo`,
  `secao`, `controle`, and `padrao`; `opcoes` appears only on
  `lista`/`alinhamento`-style controls.
- `insert` snippets contain an `id: ${id}` placeholder.

## Side Effects

- ["None"] — static data contracts; reading them performs no
  mutation, network, or disk writes.

## Verification

- Run: `cargo test`
