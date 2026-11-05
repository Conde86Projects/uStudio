//! Catálogo de componentes (`catalog/<Tipo>.toml`): o que cada tipo aceita.
//!
//! O motor nunca recusa propriedade desconhecida (a regra "+ propriedade
//! aceita qualquer nome" do Designer continua valendo); quem filtra ofertas
//! é o painel. Aqui moram a consulta por tipo, o molde de inserção e a
//! regra de instrumentação (`marcavel`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::qml_source::{proximo_id, Error, QmlDocument, QmlObject};

/// Entrada `[[propriedades]]` de um `.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Propriedade {
    /// Nome QML (`text`, `color`).
    pub nome: String,
    /// Rótulo em português para o painel.
    pub rotulo: String,
    /// Tipo do valor (`texto`, `cor`, `numero`, `bool`, `nome`, `medida`).
    pub tipo: String,
    /// Seção do painel (`Texto`, `Entrada`, `Avançado`, …).
    pub secao: String,
    /// Controle do painel (`campo`, `medida`, `cor`, `interruptor`,
    /// `lista`, `alinhamento`, `estilo`, `icone`).
    pub controle: String,
    /// Opções do controle (`lista`, `alinhamento`), como se escrevem em QML.
    pub opcoes: Vec<String>,
    /// Valor padrão do modelo de inserção, se houver.
    pub padrao: Option<String>,
}

/// Um `<Tipo>.toml` lido.
#[derive(Debug, Clone)]
pub struct Tipo {
    /// Nome QML (`Button`).
    pub nome: String,
    /// Rótulo em português (`Botão`).
    pub rotulo: String,
    /// Grupo da paleta (`Básicos`).
    pub grupo: String,
    /// Propriedades conhecidas (o painel oferece só estas).
    pub propriedades: Vec<Propriedade>,
    /// Sinais (`clicked`, …).
    pub sinais: Vec<String>,
    /// Parâmetros por sinal (`updated` → `"point:x,y"`, M32.2).
    pub parametros: Vec<(String, String)>,
    /// Se o tipo aceita filhos (contêiner).
    pub aceita_filhos: bool,
    /// Frameworks clickable suportados; vazio = todos.
    pub frameworks: Vec<String>,
    /// Bloco `insert` com `${id}` por resolver.
    pub molde: String,
}

/// Catálogo carregado de uma pasta (`catalog/`), por nome de arquivo.
#[derive(Debug, Default)]
pub struct Catalogo {
    tipos: HashMap<String, Tipo>,
}

impl Catalogo {
    /// Lê todos os `*.toml` da pasta.
    ///
    /// # Erros
    ///
    /// Devolve [`Error::Catalogo`] quando algum arquivo não é TOML válido
    /// ou não tem o esquema (`type`/`label`/`group`/`insert`).
    pub fn carregar(dir: &Path) -> Result<Self, Error> {
        let mut tipos = HashMap::new();
        let entradas =
            std::fs::read_dir(dir).map_err(|_| Error::Catalogo(dir.display().to_string()))?;
        let mut caminhos: Vec<PathBuf> =
            entradas.filter_map(|e| e.ok().map(|e| e.path())).collect();
        caminhos.sort();
        for caminho in caminhos {
            if caminho.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            if std::fs::symlink_metadata(&caminho).is_ok_and(|m| m.file_type().is_symlink()) {
                continue;
            }
            let Some(componente) = caminho
                .file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string)
            else {
                continue;
            };
            tipos.insert(componente, ler_tipo(&caminho)?);
        }
        Ok(Self { tipos })
    }

    /// Nomes das propriedades conhecidas do tipo (vazio se fora do catálogo).
    #[must_use]
    pub fn propriedades_de(&self, tipo: &str) -> Vec<String> {
        self.por_nome(tipo)
            .map(|t| t.propriedades.iter().map(|p| p.nome.clone()).collect())
            .unwrap_or_default()
    }

    /// Se o tipo aceita filhos; fora do catálogo ou sem a chave, sim.
    #[must_use]
    pub fn aceita_filhos(&self, tipo: &str) -> bool {
        self.por_nome(tipo).is_none_or(|t| t.aceita_filhos)
    }

    /// Amarra estrutural canônica da navegação global (M20.1): o
    /// componente só entra no pai como binding (`PageHeader` em `Page`
    /// vira `header:`, `Sections` em `PageHeader` vira `extension:`).
    /// `None` = sem amarra (vale a regra de `aceita_filhos`).
    #[must_use]
    pub fn vinculo_estrutural(componente: &str, tipo_pai: &str) -> Option<&'static str> {
        match (componente, tipo_pai) {
            ("PageHeader", "Page") => Some("header"),
            ("Sections", "PageHeader") => Some("extension"),
            _ => None,
        }
    }

    /// Sinais do tipo (vazio se fora do catálogo).
    #[must_use]
    pub fn sinais_de(&self, tipo: &str) -> Vec<String> {
        self.por_nome(tipo)
            .map(|t| t.sinais.clone())
            .unwrap_or_default()
    }

    /// Parâmetro do sinal (`updated` → `("point", ["x", "y"])`, M32.2;
    /// `None` quando o sinal não tem parâmetro ou é desconhecido).
    #[must_use]
    pub fn parametro_de(&self, tipo: &str, sinal: &str) -> Option<(String, Vec<String>)> {
        let bruto = self
            .por_nome(tipo)?
            .parametros
            .iter()
            .find(|(s, _)| s == sinal)?
            .1
            .clone();
        let (nome, campos) = bruto.split_once(':')?;
        Some((
            nome.to_string(),
            campos.split(',').map(str::to_string).collect(),
        ))
    }

    /// Nome do handler QML do sinal (`clicked` → `onClicked`, T33).
    #[must_use]
    pub fn nome_handler(sinal: &str) -> String {
        let mut letra = sinal.chars();
        match letra.next() {
            Some(inicial) => {
                format!("on{}{}", inicial.to_uppercase(), letra.as_str())
            }
            None => "on".to_string(),
        }
    }

    /// Metadados de uma propriedade (`None` se o tipo ou o nome é
    /// desconhecido — o motor grava mesmo assim e avisa).
    #[must_use]
    pub fn propriedade(&self, tipo: &str, nome: &str) -> Option<Propriedade> {
        self.por_nome(tipo)
            .and_then(|t| t.propriedades.iter().find(|p| p.nome == nome))
            .cloned()
    }

    /// Se o tipo existe na versão do UT (`frameworks` vazio = todos).
    pub fn suportado_em(&self, tipo: &str, framework: &str) -> bool {
        self.por_nome(tipo)
            .is_none_or(|t| t.frameworks.is_empty() || t.frameworks.iter().any(|f| f == framework))
    }

    /// Todos os componentes (`tipo`, rótulo, grupo), ordenados por grupo e
    /// rótulo — a paleta lista sem repetir a leitura dos TOMLs.
    #[must_use]
    pub fn componentes(&self) -> Vec<(String, String, String)> {
        let mut saida: Vec<(String, String, String)> = self
            .tipos
            .values()
            .map(|t| (t.nome.clone(), t.rotulo.clone(), t.grupo.clone()))
            .collect();
        saida.sort_by(|a, b| (&a.2, &a.1, &a.0).cmp(&(&b.2, &b.1, &b.0)));
        saida
    }

    /// Bloco de inserção com `${id}` resolvido para o menor livre.
    ///
    /// # Erros
    ///
    /// Devolve [`Error::Catalogo`] quando o componente falta no catálogo.
    pub fn molde(&self, doc: &QmlDocument, componente: &str) -> Result<String, Error> {
        let tipo = self
            .tipos
            .get(componente)
            .ok_or_else(|| Error::Catalogo(componente.to_string()))?;
        Ok(tipo
            .molde
            .replace("${id}", &proximo_id(doc, &tipo.nome.to_lowercase())))
    }

    /// Molde com `id` explícito (a página nova usa o nome do arquivo, T35).
    ///
    /// # Erros
    ///
    /// Devolve [`Error::Catalogo`] quando o componente falta no catálogo.
    pub fn molde_com_id(&self, componente: &str, id: &str) -> Result<String, Error> {
        let tipo = self
            .tipos
            .get(componente)
            .ok_or_else(|| Error::Catalogo(componente.to_string()))?;
        Ok(tipo.molde.replace("${id}", id))
    }

    /// Tipo pelo nome QML (`Button`), se algum TOML o declara.
    fn por_nome(&self, tipo: &str) -> Option<&Tipo> {
        self.tipos.values().find(|t| t.nome == tipo)
    }
}

/// Lê um `<Tipo>.toml` com o esquema do catálogo.
fn ler_tipo(caminho: &Path) -> Result<Tipo, Error> {
    let nome_arq = caminho.display().to_string();
    let falha = || Error::Catalogo(nome_arq.clone());
    let texto = std::fs::read_to_string(caminho).map_err(|_| falha())?;
    let valor: toml::Value = toml::from_str(&texto).map_err(|_| falha())?;
    let texto_req = |chave: &str| {
        valor
            .get(chave)
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(falha)
    };
    let mut propriedades = Vec::new();
    if let Some(lista) = valor.get("propriedades").and_then(|v| v.as_array()) {
        for item in lista {
            let nome = item
                .get("nome")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .ok_or_else(falha)?;
            let rotulo = item
                .get("rotulo")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| nome.clone());
            let tipo_prop = item
                .get("tipo")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| "texto".to_string());
            let padrao = item
                .get("padrao")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let secao = item
                .get("secao")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| "Geral".to_string());
            let controle = item
                .get("controle")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| "campo".to_string());
            let mut opcoes = Vec::new();
            if let Some(lista) = item.get("opcoes").and_then(|v| v.as_array()) {
                for opcao in lista {
                    opcoes.push(opcao.as_str().map(str::to_string).ok_or_else(falha)?);
                }
            }
            propriedades.push(Propriedade {
                nome,
                rotulo,
                tipo: tipo_prop,
                secao,
                controle,
                opcoes,
                padrao,
            });
        }
    }
    let mut sinais = Vec::new();
    if let Some(lista) = valor.get("sinais").and_then(|v| v.as_array()) {
        for item in lista {
            sinais.push(item.as_str().map(str::to_string).ok_or_else(falha)?);
        }
    }
    let mut parametros = Vec::new();
    if let Some(tabela) = valor.get("parametros").and_then(|v| v.as_table()) {
        for (sinal, spec) in tabela {
            let texto = spec.as_str().ok_or_else(falha)?;
            let (nome, campos) = texto.split_once(':').ok_or_else(falha)?;
            if nome.trim().is_empty() || campos.split(',').any(|c| c.trim().is_empty()) {
                return Err(falha());
            }
            parametros.push((sinal.clone(), texto.to_string()));
        }
    }
    let aceita_filhos = match valor.get("aceita_filhos") {
        None => true,
        Some(v) => v.as_bool().ok_or_else(falha)?,
    };
    let mut frameworks = Vec::new();
    if let Some(lista) = valor.get("frameworks").and_then(|v| v.as_array()) {
        for item in lista {
            frameworks.push(item.as_str().map(str::to_string).ok_or_else(falha)?);
        }
    }
    Ok(Tipo {
        nome: texto_req("type")?,
        rotulo: texto_req("label")?,
        grupo: texto_req("group")?,
        propriedades,
        sinais,
        parametros,
        aceita_filhos,
        frameworks,
        molde: texto_req("insert")?,
    })
}

/// Bloco de inserção do catálogo (`catalog/<componente>.toml`) com o
/// `${id}` resolvido para o menor `base + n` livre (`button1`, …).
/// `dir` é a pasta do catálogo (o canvas passa a sua).
///
/// # Erros
///
/// Devolve [`Error::Catalogo`] quando o arquivo falta ou não tem o molde.
pub fn snippet_catalogo(dir: &Path, doc: &QmlDocument, componente: &str) -> Result<String, Error> {
    Catalogo::carregar(dir)?.molde(doc, componente)
}

/// Diz se o valor é referência portátil de estilo (M28.1): `Theme.<token>`
/// (cor ou raio da paleta do projeto, no `Theme.qml`) ou papel semântico
/// `theme.palette.…` (SuruDark). Hex solto, `px` e texto fora do tema
/// devolvem `false`: o hex mora no arquivo de estilo, nunca no uso.
#[must_use]
pub fn eh_referencia_tema(valor: &str) -> bool {
    let valor = valor.trim();
    if let Some(resto) = valor.strip_prefix("Theme.") {
        return !resto.is_empty()
            && resto
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
    }
    if let Some(resto) = valor.strip_prefix("theme.palette.") {
        return !resto.is_empty()
            && resto
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    }
    false
}

/// Valida o uso de token no QML gerado (M28.1): só `Theme.<token>` ou papel
/// `theme.palette.…`; hex solto, `px` e texto fora do tema recusam em
/// português antes de tocar no disco.
pub fn validar_uso_tema(valor: &str) -> Result<(), String> {
    if eh_referencia_tema(valor) {
        return Ok(());
    }
    Err(format!(
        "cor fora do tema: use Theme.<paleta>_<token> ou papel theme.palette: {valor}"
    ))
}

/// Diz se o objeto ganha `objectName` (e entra no mapa): tipo com
/// maiúscula (não é propriedade agrupada como `anchors`), não é
/// `Component` (o QML só aceita `id` nele) e ainda não tem `objectName`.
///
/// O canvas usa a mesma regra para contar irmãos (QML enxerga só os
/// marcados; o índice marcado vira índice real aqui no `stage` da T10).
#[must_use]
pub fn marcavel(objeto: &QmlObject) -> bool {
    let eh_objeto = objeto
        .type_name
        .chars()
        .next()
        .is_some_and(|c| c.is_uppercase());
    let proibido = objeto.type_name == "Component";
    let ja_tem = objeto.props.iter().any(|p| p.name == "objectName");
    eh_objeto && !proibido && !ja_tem
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;

    fn catalogo_repo() -> Catalogo {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
        Catalogo::carregar(&dir).expect("catálogo do repo carrega")
    }

    /// M17.2: `Image.source` usa o controle de arquivo (o painel roteia
    /// pelo `vincular_asset`; absoluto cru nunca persiste).
    #[test]
    fn image_source_usa_controle_arquivo() {
        let cat = catalogo_repo();
        let source = cat
            .propriedade("Image", "source")
            .expect("Image.source existe");
        assert_eq!(source.secao, "Imagem");
        assert_eq!(source.tipo, "texto");
        assert_eq!(source.controle, "arquivo");
    }

    /// T31: a paleta lista os componentes agrupados e ordenados
    /// (M39.1 soma Audio e Video aos 32; M41.1 soma PositionSource e
    /// Accelerometer; M42.1 soma Notification; M43.1 soma Lifecycle;
    /// M44.1 soma Clipboard e ContentPeer; M45.1 soma Camera;
    /// M46.1 soma BluetoothDiscoveryModel e BluetoothSocket;
    /// M47.1 soma Printer e PrintDialog; M48.1 soma Keychain e
    /// SecretStorage; M49.1 soma PinchArea e ProximitySensor;
    /// M50.1 soma QuickAction e LockscreenHook; M51.1 soma
    /// AmbientLightSensor; M52.1 soma HapticsEffect e
    /// ThemeEffect; M53.1 soma OrientationSensor; M54.1 soma
    /// Magnetometer e Compass; M55.1 soma Gyroscope; M56.1 soma
    /// SmsModel e VoiceCallManager; M57.1 soma Battery e
    /// ThermalMonitor; M58.1 soma StorageInfo e StoragePeer;
    /// M59.1 soma MultiWindow e ConvergenceHook).
    #[test]
    fn paleta_lista_tudo() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        assert_eq!(todos.len(), 66, "componentes: {todos:?}");
        assert!(
            todos
                .iter()
                .any(|(t, r, g)| t == "Button" && r == "Botão" && g == "Básicos"),
            "tem Botão: {todos:?}"
        );
        let mut ordenados = todos.clone();
        ordenados.sort_by(|a, b| (&a.2, &a.1, &a.0).cmp(&(&b.2, &b.1, &b.0)));
        assert_eq!(todos, ordenados, "ordem grupo→rótulo");
    }

    /// M45.1: `Camera` é hardware com captura aninhada — modos de
    /// flash e captura nas opções do catálogo, resolução como texto
    /// de metadados, grupo `Hardware`, sem filhos.
    #[test]
    fn camera_tem_enums_e_captura() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        assert!(
            todos
                .iter()
                .any(|(t, r, g)| t == "Camera" && r == "Câmera" && g == "Mídia"),
            "paleta tem Câmera no Hardware: {todos:?}"
        );
        assert!(!cat.aceita_filhos("Camera"), "câmera não aceita filho");
        assert!(
            cat.sinais_de("Camera").contains(&"imageCaptured".to_string()),
            "sinal de captura"
        );
        let flash = cat
            .propriedade("Camera", "flash.mode")
            .expect("Camera.flash.mode existe");
        assert_eq!(flash.controle, "lista");
        for modo in [
            "Camera.FlashAuto",
            "Camera.FlashOn",
            "Camera.FlashOff",
            "Camera.FlashRedEyeReduction",
        ] {
            assert!(
                flash.opcoes.contains(&modo.to_string()),
                "flash tem {modo}: {:?}",
                flash.opcoes
            );
        }
        let captura = cat
            .propriedade("Camera", "captureMode")
            .expect("Camera.captureMode existe");
        assert_eq!(captura.controle, "lista");
        assert!(
            captura
                .opcoes
                .contains(&"Camera.CaptureStillImage".to_string()),
            "captura tem foto: {:?}",
            captura.opcoes
        );
        assert!(
            captura.opcoes.contains(&"Camera.CaptureVideo".to_string()),
            "captura tem vídeo: {:?}",
            captura.opcoes
        );
        let resolucao = cat
            .propriedade("Camera", "resolution")
            .expect("Camera.resolution existe");
        assert_eq!(resolucao.tipo, "texto");
    }

    /// M46.1: rádios são invisíveis do grupo `Sistema` — modos de
    /// descoberta nas opções do catálogo, filtro UUID como texto,
    /// chave `running` e sinais de descoberta declarados.
    #[test]
    fn bluetooth_tem_enums_e_sinais() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo, grupo) in [
            ("BluetoothDiscoveryModel", "Descoberta Bluetooth", "Conectividade"),
            ("BluetoothSocket", "Socket Bluetooth", "Conectividade"),
        ] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == grupo),
                "paleta tem {rotulo} no Sistema: {todos:?}"
            );
        }
        assert!(!cat.aceita_filhos("BluetoothDiscoveryModel"), "sem filho");
        assert!(!cat.aceita_filhos("BluetoothSocket"), "sem filho");
        for sinal in ["deviceDiscovered", "serviceDiscovered"] {
            assert!(
                cat.sinais_de("BluetoothDiscoveryModel")
                    .contains(&sinal.to_string()),
                "sinal {sinal}"
            );
        }
        let modo = cat
            .propriedade("BluetoothDiscoveryModel", "discoveryMode")
            .expect("modo existe");
        assert_eq!(modo.controle, "lista");
        for opcao in [
            "BluetoothDiscoveryModel.MinimalServiceDiscovery",
            "BluetoothDiscoveryModel.FullServiceDiscovery",
        ] {
            assert!(
                modo.opcoes.contains(&opcao.to_string()),
                "modo tem {opcao}: {:?}",
                modo.opcoes
            );
        }
        let chave = cat
            .propriedade("BluetoothDiscoveryModel", "running")
            .expect("chave existe");
        assert_eq!(chave.tipo, "bool");
        let filtro = cat
            .propriedade("BluetoothDiscoveryModel", "uuidFilter")
            .expect("filtro existe");
        assert_eq!(filtro.tipo, "texto");
    }

    /// M47.1: impressão é invisível do grupo `Sistema` — formato
    /// de saída nas opções do catálogo, resolução e nome de
    /// documento como texto, monitoramento de fila declarado.
    #[test]
    fn impressao_tem_enums_e_spool() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo) in [("Printer", "Impressora"), ("PrintDialog", "Diálogo de impressão")] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Sistema"),
                "paleta tem {rotulo} no Sistema: {todos:?}"
            );
        }
        assert!(!cat.aceita_filhos("Printer"), "sem filho");
        assert!(!cat.aceita_filhos("PrintDialog"), "sem filho");
        assert!(
            cat.sinais_de("Printer").contains(&"spoolChanged".to_string()),
            "fila monitorada"
        );
        let formato = cat
            .propriedade("Printer", "outputFormat")
            .expect("formato existe");
        assert_eq!(formato.controle, "lista");
        for opcao in ["Printer.PDF", "Printer.PostScript"] {
            assert!(
                formato.opcoes.contains(&opcao.to_string()),
                "formato tem {opcao}: {:?}",
                formato.opcoes
            );
        }
        let resolucao = cat
            .propriedade("Printer", "resolution")
            .expect("resolução existe");
        assert_eq!(resolucao.tipo, "texto");
        let documento = cat
            .propriedade("Printer", "documentName")
            .expect("documento existe");
        assert_eq!(documento.tipo, "texto");
    }

    /// M48.1: segredos são invisíveis do grupo `Sistema` — escopo
    /// nas opções do catálogo, serviço ASCII e chave como texto,
    /// mudança de segredo declarada.
    #[test]
    fn segredos_tem_enums_e_sinal() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo) in [
            ("Keychain", "Chaveiro"),
            ("SecretStorage", "Armazenamento de segredos"),
        ] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Segurança"),
                "paleta tem {rotulo} no Sistema: {todos:?}"
            );
        }
        assert!(!cat.aceita_filhos("Keychain"), "sem filho");
        assert!(!cat.aceita_filhos("SecretStorage"), "sem filho");
        assert!(
            cat.sinais_de("Keychain").contains(&"secretChanged".to_string()),
            "sinal de segredo"
        );
        let escopo = cat
            .propriedade("Keychain", "securityScope")
            .expect("escopo existe");
        assert_eq!(escopo.controle, "lista");
        for opcao in ["Keychain.ApplicationScope", "Keychain.SystemScope"] {
            assert!(
                escopo.opcoes.contains(&opcao.to_string()),
                "escopo tem {opcao}: {:?}",
                escopo.opcoes
            );
        }
        let servico = cat
            .propriedade("Keychain", "serviceName")
            .expect("serviço existe");
        assert_eq!(servico.tipo, "texto");
        let chave = cat.propriedade("Keychain", "key").expect("chave existe");
        assert_eq!(chave.tipo, "texto");
    }

    /// M49.1: pinça é área visível que aceita filhos, proximidade
    /// é invisível do grupo `Sistema` — limites como número, chave
    /// `active` e sinais de escuta declarados.
    #[test]
    fn gestos_tem_limites_e_sinais() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        assert!(
            todos
                .iter()
                .any(|(t, r, g)| t == "PinchArea" && r == "Área de pinça" && g == "Entrada"),
            "paleta tem pinça na Estrutura: {todos:?}"
        );
        assert!(
            todos
                .iter()
                .any(|(t, r, g)| t == "ProximitySensor" && r == "Sensor de proximidade" && g == "Sensores"),
            "paleta tem proximidade no Sistema: {todos:?}"
        );
        assert!(cat.aceita_filhos("PinchArea"), "pinça aceita filho");
        assert!(!cat.aceita_filhos("ProximitySensor"), "sem filho");
        assert!(
            cat.sinais_de("PinchArea").contains(&"pinchUpdated".to_string()),
            "sinal de pinça"
        );
        assert!(
            cat.sinais_de("ProximitySensor")
                .contains(&"readingChanged".to_string()),
            "sinal de leitura"
        );
        for nome in ["pinch.minimumScale", "pinch.maximumScale"] {
            let limite = cat.propriedade("PinchArea", nome).expect("limite existe");
            assert_eq!(limite.tipo, "numero", "{nome} é número");
        }
        let chave = cat
            .propriedade("ProximitySensor", "active")
            .expect("chave existe");
        assert_eq!(chave.tipo, "bool");
    }

    /// M50.1: atalhos são invisíveis do grupo `Sistema` — rótulo
    /// e ícone como texto, prioridade como número, disparo
    /// declarado.
    #[test]
    fn atalhos_tem_texto_e_prioridade() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo) in [
            ("QuickAction", "Atalho rápido"),
            ("LockscreenHook", "Gancho da lockscreen"),
        ] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Sistema"),
                "paleta tem {rotulo} no Sistema: {todos:?}"
            );
        }
        assert!(!cat.aceita_filhos("QuickAction"), "sem filho");
        assert!(!cat.aceita_filhos("LockscreenHook"), "sem filho");
        assert!(
            cat.sinais_de("QuickAction").contains(&"triggered".to_string()),
            "sinal de disparo"
        );
        for nome in ["text", "icon"] {
            let prop = cat.propriedade("QuickAction", nome).expect("prop existe");
            assert_eq!(prop.tipo, "texto", "{nome} é texto");
        }
        let prio = cat
            .propriedade("QuickAction", "priority")
            .expect("prioridade existe");
        assert_eq!(prio.tipo, "numero");
    }

    /// M51.1: luz ambiente é invisível do grupo `Sistema` — taxa
    /// como número, chave `active` e sinal de leitura declarados.
    #[test]
    fn luz_ambiente_tem_taxa_e_sinal() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        assert!(
            todos
                .iter()
                .any(|(t, r, g)| t == "AmbientLightSensor"
                    && r == "Sensor de luz ambiente"
                    && g == "Sensores"),
            "paleta tem luz ambiente no Sistema: {todos:?}"
        );
        assert!(!cat.aceita_filhos("AmbientLightSensor"), "sem filho");
        assert!(
            cat.sinais_de("AmbientLightSensor")
                .contains(&"readingChanged".to_string()),
            "sinal de leitura"
        );
        let taxa = cat
            .propriedade("AmbientLightSensor", "dataRate")
            .expect("taxa existe");
        assert_eq!(taxa.tipo, "numero");
        let chave = cat
            .propriedade("AmbientLightSensor", "active")
            .expect("chave existe");
        assert_eq!(chave.tipo, "bool");
    }

    /// M52.1: hápticos são invisíveis do grupo `Sistema` —
    /// `HapticsEffect` com duração e intensidade numéricas,
    /// `ThemeEffect` com efeito nas opções do catálogo.
    #[test]
    fn hapticos_tem_duracao_intensidade_e_efeito() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo) in [
            ("HapticsEffect", "Efeito háptico"),
            ("ThemeEffect", "Efeito do tema"),
        ] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Feedback"),
                "paleta tem {rotulo} no Sistema: {todos:?}"
            );
        }
        assert!(!cat.aceita_filhos("HapticsEffect"), "sem filho");
        assert!(!cat.aceita_filhos("ThemeEffect"), "sem filho");
        let duracao = cat
            .propriedade("HapticsEffect", "duration")
            .expect("duração existe");
        assert_eq!(duracao.tipo, "numero");
        let intensidade = cat
            .propriedade("HapticsEffect", "intensity")
            .expect("intensidade existe");
        assert_eq!(intensidade.tipo, "numero");
        let efeito = cat
            .propriedade("ThemeEffect", "effect")
            .expect("efeito existe");
        assert_eq!(efeito.controle, "lista");
        for opcao in ["ThemeEffect.Press", "ThemeEffect.Release"] {
            assert!(
                efeito.opcoes.contains(&opcao.to_string()),
                "efeito tem {opcao}: {:?}",
                efeito.opcoes
            );
        }
    }

    /// M54.1: magnetismo é invisível do grupo `Sensores` — taxa
    /// como número, chave `active` e sinal de leitura declarados
    /// (`Magnetometer` lê o vetor, `Compass` lê o norte).
    #[test]
    fn magneticos_tem_taxa_e_sinal() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo) in [
            ("Magnetometer", "Magnetômetro"),
            ("Compass", "Bússola"),
        ] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Sensores"),
                "paleta tem {tipo} nos Sensores: {todos:?}"
            );
            assert!(!cat.aceita_filhos(tipo), "{tipo} sem filho");
            assert!(
                cat.sinais_de(tipo).contains(&"readingChanged".to_string()),
                "{tipo} sinal de leitura"
            );
            let taxa = cat.propriedade(tipo, "dataRate").expect("taxa existe");
            assert_eq!(taxa.tipo, "numero");
            let chave = cat.propriedade(tipo, "active").expect("chave existe");
            assert_eq!(chave.tipo, "bool");
        }
        let (nome, campos) = cat
            .parametro_de("Magnetometer", "readingChanged")
            .expect("vetor magnético");
        assert_eq!(nome, "reading");
        assert_eq!(campos, vec!["x".to_string(), "y".to_string(), "z".to_string()]);
        let (nome, campos) = cat
            .parametro_de("Compass", "readingChanged")
            .expect("norte magnético");
        assert_eq!(nome, "reading");
        assert_eq!(campos, vec!["azimuth".to_string()]);
    }

    /// M55.1: giroscópio é invisível do grupo `Sensores` — taxa
    /// como número, chave `active` e sinal de leitura declarados
    /// (lê a velocidade angular nos três eixos).
    #[test]
    fn giroscopio_tem_taxa_e_sinal() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        assert!(
            todos
                .iter()
                .any(|(t, r, g)| t == "Gyroscope"
                    && r == "Giroscópio"
                    && g == "Sensores"),
            "paleta tem giroscópio nos Sensores: {todos:?}"
        );
        assert!(!cat.aceita_filhos("Gyroscope"), "sem filho");
        assert!(
            cat.sinais_de("Gyroscope")
                .contains(&"readingChanged".to_string()),
            "sinal de leitura"
        );
        let taxa = cat
            .propriedade("Gyroscope", "dataRate")
            .expect("taxa existe");
        assert_eq!(taxa.tipo, "numero");
        let chave = cat
            .propriedade("Gyroscope", "active")
            .expect("chave existe");
        assert_eq!(chave.tipo, "bool");
        let (nome, campos) = cat
            .parametro_de("Gyroscope", "readingChanged")
            .expect("velocidade angular");
        assert_eq!(nome, "reading");
        assert_eq!(campos, vec!["x".to_string(), "y".to_string(), "z".to_string()]);
    }

    /// M56.1: telefonia é invisível do grupo `Conectividade` —
    /// modos de serviço e filtros de sinal nas opções do catálogo,
    /// slot de SIM como número, chave `active` e sinais de mensagem
    /// e chamada declarados.
    #[test]
    fn celular_tem_slots_e_sinais() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo) in [
            ("SmsModel", "Modelo de SMS"),
            ("VoiceCallManager", "Gerenciador de chamadas"),
        ] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Conectividade"),
                "paleta tem {rotulo} na Conectividade: {todos:?}"
            );
            assert!(!cat.aceita_filhos(tipo), "{tipo} sem filho");
            let slot = cat.propriedade(tipo, "simSlot").expect("slot existe");
            assert_eq!(slot.tipo, "numero", "{tipo} slot é número");
            let chave = cat.propriedade(tipo, "active").expect("chave existe");
            assert_eq!(chave.tipo, "bool", "{tipo} chave é bool");
            let modo = cat
                .propriedade(tipo, "serviceMode")
                .expect("modo existe");
            assert_eq!(modo.controle, "lista", "{tipo} modo é lista");
            assert!(!modo.opcoes.is_empty(), "{tipo} modo tem opções");
        }
        assert!(
            cat.sinais_de("SmsModel")
                .contains(&"messageReceived".to_string()),
            "sinal de mensagem"
        );
        assert!(
            cat.sinais_de("VoiceCallManager")
                .contains(&"callStateChanged".to_string()),
            "sinal de chamada"
        );
        let (nome, campos) = cat
            .parametro_de("SmsModel", "messageReceived")
            .expect("texto da mensagem");
        assert_eq!(nome, "message");
        assert_eq!(campos, vec!["text".to_string()]);
        let (nome, campos) = cat
            .parametro_de("VoiceCallManager", "callStateChanged")
            .expect("estado da chamada");
        assert_eq!(nome, "call");
        assert_eq!(campos, vec!["state".to_string()]);
    }

    /// M57.1: energia é invisível do grupo `Sistema` —
    /// limites como número, chave `active`, modo de economia nas
    /// opções do catálogo e sinais de estado e temperatura
    /// declarados.
    #[test]
    fn energia_tem_limites_e_sinais() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for tipo in ["Battery", "ThermalMonitor"] {
            let rotulo = if tipo == "Battery" {
                "Bateria"
            } else {
                "Monitor térmico"
            };
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Aparelho"),
                "paleta tem {rotulo} no Aparelho: {todos:?}"
            );
            assert!(!cat.aceita_filhos(tipo), "{tipo} sem filho");
            let chave = cat.propriedade(tipo, "active").expect("chave existe");
            assert_eq!(chave.tipo, "bool", "{tipo} chave é bool");
        }
        let limite = cat
            .propriedade("Battery", "lowBatteryThreshold")
            .expect("limite existe");
        assert_eq!(limite.tipo, "numero", "limite é número");
        let modo = cat
            .propriedade("Battery", "powerMode")
            .expect("modo existe");
        assert_eq!(modo.controle, "lista", "modo é lista");
        assert!(!modo.opcoes.is_empty(), "modo tem opções");
        assert!(
            cat.sinais_de("Battery")
                .contains(&"statusChanged".to_string()),
            "sinal de estado"
        );
        assert!(
            cat.sinais_de("ThermalMonitor")
                .contains(&"temperatureChanged".to_string()),
            "sinal de temperatura"
        );
        let (nome, campos) = cat
            .parametro_de("Battery", "statusChanged")
            .expect("estado da carga");
        assert_eq!(nome, "battery");
        assert_eq!(campos, vec!["percent".to_string(), "isCharging".to_string()]);
        let (nome, campos) = cat
            .parametro_de("ThermalMonitor", "temperatureChanged")
            .expect("leitura térmica");
        assert_eq!(nome, "thermal");
        assert_eq!(campos, vec!["temperature".to_string()]);
    }

    /// M58.1: armazenamento é invisível do grupo `Sistema` —
    /// barreira de bytes livres como número, chave `active` e
    /// sinais de montagem declarados.
    #[test]
    fn armazenamento_tem_limites_e_sinais() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo) in [
            ("StorageInfo", "Armazenamento"),
            ("StoragePeer", "Par de armazenamento"),
        ] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Aparelho"),
                "paleta tem {rotulo} no Aparelho: {todos:?}"
            );
            assert!(!cat.aceita_filhos(tipo), "{tipo} sem filho");
            let barreira = cat
                .propriedade(tipo, "minimumFreeBytes")
                .expect("barreira existe");
            assert_eq!(barreira.tipo, "numero", "{tipo} barreira é número");
            let chave = cat.propriedade(tipo, "active").expect("chave existe");
            assert_eq!(chave.tipo, "bool", "{tipo} chave é bool");
            assert!(
                cat.suportado_em(tipo, "ubuntu-sdk-20.04.1")
                    && cat.suportado_em(tipo, "ubuntu-touch-24.04-1.x"),
                "{tipo} roda nos frameworks"
            );
        }
        assert!(
            cat.sinais_de("StorageInfo")
                .contains(&"volumeMounted".to_string()),
            "sinal de montagem"
        );
        assert!(
            cat.sinais_de("StoragePeer")
                .contains(&"volumeUnmounted".to_string()),
            "sinal de desmontagem"
        );
        let (nome, campos) = cat
            .parametro_de("StorageInfo", "volumeMounted")
            .expect("volume montado");
        assert_eq!(nome, "volume");
        assert_eq!(campos, vec!["path".to_string(), "freeBytes".to_string()]);
        let (nome, campos) = cat
            .parametro_de("StoragePeer", "volumeUnmounted")
            .expect("volume desmontado");
        assert_eq!(nome, "volume");
        assert_eq!(campos, vec!["path".to_string()]);
    }

    /// M59.1: convergência é invisível do grupo `Sistema` —
    /// limite de janelas como número, modo de foco nas opções do
    /// catálogo, chave `active` e sinais de convergência e janela
    /// declarados.
    #[test]
    fn convergencia_tem_limites_e_sinais() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        for (tipo, rotulo) in [
            ("MultiWindow", "Janela múltipla"),
            ("ConvergenceHook", "Gancho de convergência"),
        ] {
            assert!(
                todos
                    .iter()
                    .any(|(t, r, g)| t == tipo && r == rotulo && g == "Sistema"),
                "paleta tem {rotulo} no Sistema: {todos:?}"
            );
            assert!(!cat.aceita_filhos(tipo), "{tipo} sem filho");
            let limite = cat
                .propriedade(tipo, "maxWindowCount")
                .expect("limite existe");
            assert_eq!(limite.tipo, "numero", "{tipo} limite é número");
            let chave = cat.propriedade(tipo, "active").expect("chave existe");
            assert_eq!(chave.tipo, "bool", "{tipo} chave é bool");
            assert!(
                cat.suportado_em(tipo, "ubuntu-sdk-20.04.1")
                    && cat.suportado_em(tipo, "ubuntu-touch-24.04-1.x"),
                "{tipo} roda nos frameworks"
            );
        }
        let tela = cat
            .propriedade("MultiWindow", "secondaryDisplay")
            .expect("tela existe");
        assert_eq!(tela.tipo, "nome", "tela é identificador");
        let foco = cat
            .propriedade("ConvergenceHook", "focusMode")
            .expect("foco existe");
        assert_eq!(foco.controle, "lista", "foco é lista");
        assert!(!foco.opcoes.is_empty(), "foco tem opções");
        assert!(
            cat.sinais_de("MultiWindow")
                .contains(&"windowCreated".to_string()),
            "sinal de janela"
        );
        assert!(
            cat.sinais_de("ConvergenceHook")
                .contains(&"convergenceStateChanged".to_string()),
            "sinal de convergência"
        );
        let (nome, campos) = cat
            .parametro_de("MultiWindow", "windowCreated")
            .expect("janela criada");
        assert_eq!(nome, "window");
        assert_eq!(campos, vec!["id".to_string()]);
        let (nome, campos) = cat
            .parametro_de("ConvergenceHook", "convergenceStateChanged")
            .expect("estado de convergência");
        assert_eq!(nome, "features");
        assert_eq!(campos, vec!["isDesktopMode".to_string()]);
    }

    /// M53.1: orientação é invisível do grupo `Sistema` — taxa
    /// como número, chave `active` e sinal de leitura declarados.
    #[test]
    fn orientacao_tem_taxa_e_sinal() {
        let cat = catalogo_repo();
        let todos = cat.componentes();
        assert!(
            todos
                .iter()
                .any(|(t, r, g)| t == "OrientationSensor"
                    && r == "Sensor de orientação"
                    && g == "Sensores"),
            "paleta tem orientação no Sistema: {todos:?}"
        );
        assert!(!cat.aceita_filhos("OrientationSensor"), "sem filho");
        assert!(
            cat.sinais_de("OrientationSensor")
                .contains(&"readingChanged".to_string()),
            "sinal de leitura"
        );
        let taxa = cat
            .propriedade("OrientationSensor", "dataRate")
            .expect("taxa existe");
        assert_eq!(taxa.tipo, "numero");
        let chave = cat
            .propriedade("OrientationSensor", "active")
            .expect("chave existe");
        assert_eq!(chave.tipo, "bool");
    }

    /// M20.1: amarra estrutural da navegação global — só o par
    /// canônico (`Page → header:`, `PageHeader → extension:`).
    #[test]
    fn vinculo_estrutural_so_o_par_canonico() {
        assert_eq!(
            Catalogo::vinculo_estrutural("PageHeader", "Page"),
            Some("header")
        );
        assert_eq!(
            Catalogo::vinculo_estrutural("Sections", "PageHeader"),
            Some("extension")
        );
        assert_eq!(Catalogo::vinculo_estrutural("PageHeader", "Column"), None);
        assert_eq!(Catalogo::vinculo_estrutural("Sections", "Page"), None);
        assert_eq!(Catalogo::vinculo_estrutural("Button", "Page"), None);
    }

    /// T33: sinal vira handler (`clicked` → `onClicked`).
    #[test]
    fn sinal_vira_handler() {
        assert_eq!(Catalogo::nome_handler("clicked"), "onClicked");
        assert_eq!(Catalogo::nome_handler("pressed"), "onPressed");
        assert_eq!(Catalogo::nome_handler(""), "on");
    }

    /// T16: `Button` declara `text` e `color` para o painel oferecer.
    #[test]
    fn button_tem_text_e_color() {
        let cat = catalogo_repo();
        let props = cat.propriedades_de("Button");
        assert!(props.contains(&"text".to_string()), "props: {props:?}");
        assert!(props.contains(&"color".to_string()), "props: {props:?}");
    }

    /// T16: `Page` não tem `color` (o painel do M2 não vai oferecê-la).
    #[test]
    fn page_nao_tem_color() {
        let cat = catalogo_repo();
        assert!(
            !cat.propriedades_de("Page").contains(&"color".to_string()),
            "Page não tem color"
        );
    }

    /// T16: tipo fora do catálogo devolve vazio sem erro.
    #[test]
    fn tipo_fora_devolve_vazio() {
        let cat = catalogo_repo();
        assert!(cat.propriedades_de("MedidorXyz").is_empty());
        assert!(cat.sinais_de("MedidorXyz").is_empty());
        assert!(cat.aceita_filhos("MedidorXyz"));
        assert!(cat.suportado_em("MedidorXyz", "ubuntu-sdk-20.04.1"));
    }

    /// T16: todo `.toml` tem o esquema e o molde relê sem erro.
    #[test]
    fn esquema() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
        let cat = Catalogo::carregar(&dir).expect("catálogo do repo carrega");
        assert!(!cat.tipos.is_empty(), "catálogo não vazio");
        for (nome, tipo) in &cat.tipos {
            assert!(!tipo.rotulo.is_empty(), "{nome}: sem rotulo");
            assert!(!tipo.grupo.is_empty(), "{nome}: sem grupo");
            assert!(!tipo.molde.is_empty(), "{nome}: sem molde");
            let bloco = tipo.molde.replace("${id}", "x1");
            let texto = format!("Item {{\n{bloco}\n}}\n");
            crate::qml_source::parse(Path::new("molde.qml"), &texto)
                .expect("{nome}: molde relê sem erro");
        }
    }

    /// M12.2: toda propriedade traz seção/controle/opções para o painel
    /// dinâmico; opções sem `|`/`,` (o fio `ponte.propriedades` usa `|`
    /// entre campos e `,` entre opções).
    #[test]
    fn painel_tem_secao_controle_opcoes() {
        let cat = catalogo_repo();
        let text = cat
            .propriedade("TextField", "text")
            .expect("TextField.text existe");
        assert_eq!(text.secao, "Texto");
        assert_eq!(text.controle, "campo");
        let alinhar = cat
            .propriedade("TextField", "horizontalAlignment")
            .expect("alinhamento existe");
        assert_eq!(alinhar.controle, "alinhamento");
        assert!(
            alinhar.opcoes.contains(&"TextInput.AlignLeft".to_string()),
            "opções: {:?}",
            alinhar.opcoes
        );
        for tipo in cat.tipos.values() {
            for p in &tipo.propriedades {
                assert!(!p.secao.is_empty(), "{}.{}: sem secao", tipo.nome, p.nome);
                assert!(
                    !p.controle.is_empty(),
                    "{}.{}: sem controle",
                    tipo.nome,
                    p.nome
                );
                for o in &p.opcoes {
                    assert!(
                        !o.contains(['|', ',']),
                        "{}.{}: opção com separador: {o}",
                        tipo.nome,
                        p.nome
                    );
                }
            }
        }
    }

    /// T16: molde com `${id}` resolvido; componente ausente erra.
    #[test]
    fn molde_resolve_id() {
        use crate::qml_source::parse;
        let cat = catalogo_repo();
        let texto = "import QtQuick 2.15\n\nColumn {\n}\n";
        let doc = parse(Path::new("a.qml"), texto).expect("parseia");
        let bloco = cat.molde(&doc, "Button").expect("Button existe");
        assert!(bloco.contains("id: button1"), "bloco: {bloco}");
        assert!(bloco.contains("Button {"), "bloco: {bloco}");
        assert_eq!(
            cat.molde(&doc, "Inexistente"),
            Err(Error::Catalogo("Inexistente".to_string()))
        );
    }

    /// M28.1: só referência portátil vale como uso (`Theme.*` ou papel
    /// `theme.palette.…`); hex solto, `px` e texto fora do tema recusam.
    #[test]
    fn uso_tema_so_referencia_portatil() {
        assert!(super::eh_referencia_tema("Theme.outono_primaria"));
        assert!(super::eh_referencia_tema("theme.palette.normal.positive"));
        assert!(super::validar_uso_tema("Theme.outono_primaria").is_ok());
        assert!(super::validar_uso_tema("theme.palette.normal.positive").is_ok());
        for valor in [
            "#E95420",
            "\"#E95420\"",
            "12px",
            "vermelho",
            "",
            "Theme.",
            "parent.color",
        ] {
            assert!(!super::eh_referencia_tema(valor), "{valor} não é referência");
            let erro = super::validar_uso_tema(valor).expect_err("recusa");
            assert!(erro.contains("fora do tema"), "{valor} → {erro}");
        }
    }

    /// M32.1: áreas de toque existem no catálogo com sinais e molde.
    #[test]
    fn toque_no_catalogo() {
        use crate::qml_source::parse;
        use std::path::Path;
        let cat = catalogo_repo();
        let doc =
            parse(Path::new("a.qml"), "import Lomiri.Components 1.3\n\nPage {\n}\n")
                .expect("molde parseia");
        for tipo in ["TouchArea", "MultiPointTouchArea", "TouchPoint"] {
            if tipo != "TouchPoint" {
                assert!(!cat.sinais_de(tipo).is_empty(), "{tipo} tem sinais");
            }
            let bloco = cat.molde(&doc, tipo).expect("molde existe");
            assert!(bloco.contains(tipo), "{tipo} no molde: {bloco}");
        }
        assert!(
            cat.sinais_de("MultiPointTouchArea").contains(&"updated".to_string()),
            "updated existe"
        );
    }

    /// M30.1: sobreposições nascem ocultas no molde.
    #[test]
    fn sobreposicao_molde_nasce_oculta() {
        use crate::qml_source::parse;
        use std::path::Path;
        let cat = catalogo_repo();
        let doc =
            parse(Path::new("a.qml"), "import Lomiri.Components 1.3\n\nPage {\n}\n")
                .expect("molde parseia");
        for tipo in ["Dialog", "Popover"] {
            let bloco = cat.molde(&doc, tipo).expect("molde existe");
            assert!(
                bloco.contains("visible: false"),
                "{tipo} nasce oculto: {bloco}"
            );
        }
    }

    /// M29.2: campos de entrada oferecem `validator` (regex) no painel.
    #[test]
    fn entradas_tem_validator_regex() {
        let cat = catalogo_repo();
        for tipo in ["TextField", "TextArea"] {
            let v = cat
                .propriedade(tipo, "validator")
                .expect("validator existe");
            assert_eq!(v.secao, "Entrada", "{tipo}");
            assert_eq!(v.tipo, "regex", "{tipo}");
            assert_eq!(v.controle, "campo", "{tipo}");
        }
    }
}
