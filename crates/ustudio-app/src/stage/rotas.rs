//! Mapa editável (0.3.0): ligar um botão a uma página, desligar e criar a
//! página nova pelo Storyboard.
//!
//! Cada gesto é um patch de QML (`ReplaceHandler`), num passo só do
//! Desfazer. O uStudio só reescreve a navegação no formato que ele mesmo
//! escreve: uma linha `pageStack.push(Qt.resolvedUrl("X.qml"))` direto no
//! handler. Navegação dentro de `if`, de função ou de outra forma escrita à
//! mão continua no mapa (as setas leem o código), mas só se edita no código.

use super::*;

/// O destino de uma linha que é só `pageStack.push(Qt.resolvedUrl("X.qml"))`
/// (ou `pageStack.push("X.qml")`), com `;` opcional.
fn destino_do_push(linha: &str) -> Option<String> {
    let limpa = linha.trim().trim_end_matches(';').trim();
    let args = limpa.strip_prefix("pageStack.push(")?.strip_suffix(')')?.trim();
    let args = match args.strip_prefix("Qt.resolvedUrl(") {
        Some(resto) => resto.strip_suffix(')')?.trim(),
        None => args,
    };
    let nome = args.strip_prefix('"')?.strip_suffix('"')?;
    (!nome.contains('"') && nome.ends_with(".qml")).then(|| nome.to_string())
}

/// Uma linha de navegação no formato que o uStudio escreve.
#[derive(Debug, PartialEq)]
enum Nav {
    /// `pageStack.push(Qt.resolvedUrl("X.qml"))`.
    Push(String),
    /// `pageStack.pop()`.
    Pop,
    /// `pageStack.pop(); pageStack.push(Qt.resolvedUrl("X.qml"))` (o Lomiri não tem `replace`).
    Trocar(String),
}

/// A navegação de uma linha, só no formato do uStudio (`None` = não é, ou foi escrita à mão).
fn navegacao_da_linha(linha: &str) -> Option<Nav> {
    let limpa = linha.trim().trim_end_matches(';').trim();
    if limpa == "pageStack.pop()" {
        return Some(Nav::Pop);
    }
    if let Some(resto) = limpa.strip_prefix("pageStack.pop();") {
        return destino_do_push(resto).map(Nav::Trocar);
    }
    destino_do_push(limpa).map(Nav::Push)
}

/// O que fazer com a navegação do handler.
enum Quer<'a> {
    /// O botão passa a ir só para esta página (`push`).
    Ligar(&'a str),
    /// O botão passa a trocar a página atual por esta (`pop` e `push`).
    Trocar(&'a str),
    /// O botão passa a só voltar (`pop`).
    Voltar,
    /// Tira o `push` (ou a troca) para esta página.
    Desligar(&'a str),
    /// Tira o `pop`.
    DesligarVolta,
}

/// Código novo do handler (`None` = o handler some), sem gravar nada.
///
/// # Erros
///
/// Recusa navegação escrita à mão (dentro de `if`, de função…) e, ao
/// desligar, botão que não vai para aquela página.
fn reescrever(texto_doc: &str, codigo: &str, membro: &str, quer: &Quer) -> Result<Option<String>, String> {
    const A_MAO: &str = "a navegação deste botão foi escrita à mão (dentro de if ou função): edite no código";
    let fim = if texto_doc.contains("\r\n") { "\r\n" } else { "\n" };
    let aparado = codigo.trim();
    let era_bloco = aparado.starts_with('{') && aparado.ends_with('}');
    let interno = if era_bloco { &aparado[1..aparado.len() - 1] } else { aparado };
    let linhas: Vec<&str> = interno.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let mut mantidas: Vec<String> = Vec::new();
    let mut profundidade: i32 = 0;
    let mut tirou = false;
    for linha in linhas.iter().filter(|l| !l.trim().is_empty()) {
        let nav = navegacao_da_linha(linha);
        if (linha.contains("pageStack.push") || linha.contains("pageStack.pop")) && (profundidade > 0 || nav.is_none()) {
            return Err(A_MAO.to_string());
        }
        if profundidade == 0 {
            if let Some(n) = nav {
                let mesmo = |d: &str, alvo: &str| d.rsplit('/').next() == alvo.rsplit('/').next();
                let tira = match (quer, &n) {
                    (Quer::Ligar(_) | Quer::Trocar(_) | Quer::Voltar, _) => true,
                    (Quer::Desligar(alvo), Nav::Push(d) | Nav::Trocar(d)) => mesmo(d, alvo),
                    (Quer::DesligarVolta, Nav::Pop) => true,
                    _ => false,
                };
                if tira {
                    tirou = true;
                    continue;
                }
            }
        }
        profundidade += linha.matches('{').count() as i32 - linha.matches('}').count() as i32;
        mantidas.push((*linha).to_string());
    }
    if !tirou {
        match quer {
            Quer::Desligar(alvo) => return Err(format!("este botão não navega para {alvo}")),
            Quer::DesligarVolta => return Err("este botão não volta".to_string()),
            _ => {}
        }
    }
    let unidade = if membro.contains('\t') { "\t" } else { "    " };
    let corpo = mantidas
        .first()
        .map(|l| l[..l.len() - l.trim_start().len()].to_string())
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| format!("{membro}{unidade}"));
    let push = match quer {
        Quer::Ligar(destino) => Some(format!("pageStack.push(Qt.resolvedUrl(\"{destino}\"))")),
        Quer::Trocar(destino) => Some(format!("pageStack.pop(); pageStack.push(Qt.resolvedUrl(\"{destino}\"))")),
        Quer::Voltar => Some("pageStack.pop()".to_string()),
        Quer::Desligar(_) | Quer::DesligarVolta => None,
    };
    if mantidas.is_empty() {
        return Ok(push.map(|p| {
            if era_bloco {
                format!("{{{fim}{corpo}{p}{fim}{membro}}}")
            } else {
                p
            }
        }));
    }
    let mut linhas_novas = mantidas.iter().map(|l| l.to_string()).collect::<Vec<_>>();
    if let Some(p) = push {
        linhas_novas.push(format!("{corpo}{p}"));
    }
    Ok(Some(format!("{{{fim}{}{fim}{membro}}}", linhas_novas.join(fim))))
}

/// Indentação da linha onde o handler começa (o "membro").
fn recuo_do_membro(texto: &str, pos: usize) -> String {
    let inicio = texto[..pos].rfind('\n').map_or(0, |i| i + 1);
    texto[inicio..pos].chars().take_while(|c| c.is_whitespace()).collect()
}

/// Chave de uma Action do cabeçalho: `us:Arq.qml#N@trailing.1` (o PageHeader, a barra e o índice
/// na lista `actions`). A Action não é objeto da página (mora no texto do array), então não tem chave própria.
pub(super) fn separar_acao(chave: &str) -> Option<(&str, &str, usize)> {
    let (objeto, resto) = chave.split_once('@')?;
    let (barra, indice) = resto.split_once('.')?;
    (matches!(barra, "leading" | "trailing")).then_some(())?;
    Some((objeto, barra, indice.parse().ok()?))
}

/// O texto sem espaço em branco: quebra de linha e recuo diferentes não fazem o array "escrito à mão".
fn sem_espacos(t: &str) -> String {
    t.chars().filter(|c| !c.is_whitespace()).collect()
}

/// As ações de uma barra do PageHeader no formato `icone|texto|destino` (uma por linha), só quando o array
/// é exatamente o que o painel (Ações) escreve: o que foi escrito à mão (outras propriedades, outro código)
/// não volta igual do serializador, e então só se edita no código.
pub(super) fn acoes_da_barra(doc: &ustudio_core::qml_source::QmlDocument, obj: usize, barra: &str) -> Result<Vec<String>, String> {
    const A_MAO: &str = "as ações deste cabeçalho foram escritas à mão: edite no código";
    let o = doc.objeto(obj);
    let nome = format!("{barra}ActionBar.actions");
    let prop = o.props.iter().find(|p| p.name == nome).ok_or_else(|| format!("o cabeçalho não tem {nome}"))?;
    let lido = acoes_de(&prop.text).ok_or_else(|| A_MAO.to_string())?;
    let recuo = format!("{}{}", o.indent, passo_de(&o.indent));
    let igual = serializar_acoes(&lido, &recuo, passo_de(&o.indent)).is_ok_and(|s| sem_espacos(&s) == sem_espacos(&prop.text));
    if !igual {
        return Err(A_MAO.to_string());
    }
    Ok(lido.lines().map(str::to_string).collect())
}

/// Troca o destino de uma Action do cabeçalho e grava o array inteiro (um passo do Desfazer).
fn ligar_acao(estado: &mut EstadoCanvas, chave: &str, destino: &str) -> Result<(String, String), String> {
    let (objeto, barra, indice) = separar_acao(chave).ok_or("chave de ação inválida")?;
    let (_, doc, obj) = alvo_por_chave(estado, objeto)?;
    let mut acoes = acoes_da_barra(&doc, obj, barra)?;
    let linha = acoes.get_mut(indice).ok_or_else(|| format!("o cabeçalho não tem a ação {}", indice + 1))?;
    let mut partes: Vec<&str> = linha.split('|').collect();
    partes[2] = destino;
    *linha = partes.join("|");
    // O painel junta pausas da mesma propriedade num passo só; o gesto do Mapa é sempre um passo.
    estado.sessao.cortar_mescla();
    let feito = definir_em(estado, objeto, &format!("{barra}ActionBar.actions"), &acoes.join("\n"));
    estado.sessao.cortar_mescla();
    feito
}

/// Reescreve a navegação do botão. `Ligar` num botão sem handler cria o
/// handler (o mesmo caminho do "Navegar" do painel).
fn editar_navegacao(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    quer: &Quer,
) -> Result<(String, String), String> {
    use ustudio_core::catalog::Catalogo;
    use ustudio_core::qml_source::EditOp;
    let (alvo, doc, obj) = alvo_por_chave(estado, chave)?;
    let nome_handler = Catalogo::nome_handler(sinal);
    let Some(handler) = doc.objeto(obj).handlers.iter().find(|h| h.signal == nome_handler) else {
        return match quer {
            Quer::Ligar(destino) => navegar_em(estado, chave, sinal, destino),
            Quer::Trocar(destino) => navegar_em(estado, chave, sinal, &format!("trocar:{destino}")),
            Quer::Voltar => navegar_em(estado, chave, sinal, "voltar"),
            Quer::Desligar(destino) => Err(format!("este botão não navega para {destino}")),
            Quer::DesligarVolta => Err("este botão não volta".to_string()),
        };
    };
    let membro = recuo_do_membro(&doc.text, handler.span.start);
    let novo = reescrever(&doc.text, &handler.code, &membro, quer)?;
    if novo.as_deref() != Some(handler.code.as_str()) {
        let op = EditOp::ReplaceHandler { obj: doc.referencia(obj), signal: nome_handler, code: novo };
        aplicar_e_gravar(estado, &alvo, &doc, &op)?;
    }
    let rotulo = estado.mapa.get(chave).cloned().ok_or("botão sumiu do mapa")?;
    Ok((chave.to_string(), rotulo))
}

/// A página existe (em qualquer pasta dos QML)? Devolve o nome dela.
fn pagina_existente(estado: &EstadoCanvas, pagina: &str) -> Result<String, String> {
    let nome = com_qml(pagina);
    arquivo_da_pagina(estado, &nome)?;
    Ok(nome)
}

/// Liga o botão à página: a navegação antiga sai e a nova entra (o resto do handler fica). `pagina` é
/// `X.qml` (empilha, `push`), `trocar:X.qml` (troca a atual: `pop` e `push`) ou `voltar` (`pop`).
/// Devolve a chave e o rótulo.
pub fn ligar_pagina_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    pagina: &str,
) -> Result<(String, String), String> {
    travado(estado)?;
    if pagina == "voltar" {
        if separar_acao(chave).is_some() {
            return ligar_acao(estado, chave, "voltar");
        }
        return editar_navegacao(estado, chave, sinal, &Quer::Voltar);
    }
    let (troca, pagina) = pagina.strip_prefix("trocar:").map_or((false, pagina), |p| (true, p));
    let arquivo = pagina_existente(estado, pagina)?;
    // `Qt.resolvedUrl` é relativo à pasta do arquivo do botão (páginas em pastas diferentes, #16).
    let destino = arquivo_da_pagina(estado, &arquivo)?;
    let (alvo, _, _) = alvo_por_chave(estado, separar_acao(chave).map_or(chave, |(o, _, _)| o))?;
    let relativo = caminho_relativo(alvo.caminho.parent().unwrap_or(&estado.origem), &destino);
    if separar_acao(chave).is_some() {
        return ligar_acao(estado, chave, &if troca { format!("trocar:{relativo}") } else { relativo });
    }
    editar_navegacao(estado, chave, sinal, &if troca { Quer::Trocar(&relativo) } else { Quer::Ligar(&relativo) })
}

/// `para` relativo à pasta `de` (`"X.qml"`, `"../ui/X.qml"`), com `/`.
fn caminho_relativo(de: &std::path::Path, para: &std::path::Path) -> String {
    let a: Vec<_> = de.components().collect();
    let b: Vec<_> = para.components().collect();
    let comum = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut partes: Vec<String> = vec!["..".to_string(); a.len() - comum];
    partes.extend(b[comum..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    partes.join("/")
}

/// Tira do botão a navegação para a página (`voltar` tira o `pop`). Numa Action do cabeçalho, que sempre
/// navega, a ação passa a voltar (`pop`); tirar o próprio voltar é recusado.
pub fn desligar_pagina_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    pagina: &str,
) -> Result<(String, String), String> {
    travado(estado)?;
    if let Some((objeto, barra, indice)) = separar_acao(chave) {
        let (_, doc, obj) = alvo_por_chave(estado, objeto)?;
        let acoes = acoes_da_barra(&doc, obj, barra)?;
        let destino = acoes.get(indice).and_then(|l| l.rsplit('|').next()).ok_or_else(|| format!("o cabeçalho não tem a ação {}", indice + 1))?;
        let atual = destino.strip_prefix("trocar:").unwrap_or(destino);
        if destino == "voltar" || atual.rsplit('/').next() != pagina.rsplit('/').next() {
            return Err("a ação do cabeçalho sempre navega: puxe a alça para outra página, ou mude no painel (Ações)".to_string());
        }
        return ligar_acao(estado, chave, "voltar");
    }
    if pagina == "voltar" {
        return editar_navegacao(estado, chave, sinal, &Quer::DesligarVolta);
    }
    // Só o arquivo (o Mapa chama a repetida de `timer/Main.qml`): o `push` casa pelo nome do arquivo.
    let arquivo = normalizar_existente(pagina)?;
    editar_navegacao(estado, chave, sinal, &Quer::Desligar(&arquivo))
}

/// Cria `NovaPagina.qml` (nome livre: `NovaPagina2.qml`…) e liga o botão a
/// ela. A página aberta continua a mesma. Devolve o arquivo criado.
pub fn nova_pagina_ligada_em(estado: &mut EstadoCanvas, chave: &str, sinal: &str) -> Result<String, String> {
    use ustudio_core::catalog::Catalogo;
    travado(estado)?;
    // Antes de criar qualquer coisa: o botão tem que aceitar a navegação.
    if let Some((objeto, barra, indice)) = separar_acao(chave) {
        let (_, doc, obj) = alvo_por_chave(estado, objeto)?;
        if indice >= acoes_da_barra(&doc, obj, barra)?.len() {
            return Err(format!("o cabeçalho não tem a ação {}", indice + 1));
        }
    } else {
        let (_, doc, obj) = alvo_por_chave(estado, chave)?;
        let nome_handler = Catalogo::nome_handler(sinal);
        if let Some(h) = doc.objeto(obj).handlers.iter().find(|h| h.signal == nome_handler) {
            let membro = recuo_do_membro(&doc.text, h.span.start);
            reescrever(&doc.text, &h.code, &membro, &Quer::Ligar("Teste.qml"))?;
        }
    }
    let base = (1..)
        .map(|n| if n == 1 { "NovaPagina".to_string() } else { format!("NovaPagina{n}") })
        .find(|b| nome_sem_uso(estado, &format!("{b}.qml")).is_ok())
        .unwrap_or_default();
    let aberta = estado.pagina.clone();
    let arquivo = criar_em(estado, &base)?;
    estado.pagina = aberta;
    let ligado = ligar_pagina_em(estado, chave, sinal, &arquivo);
    reestagiar(estado)?;
    ligado.map(|_| arquivo)
}

/// Cria um Diálogo, um Alerta ou uma Folha inferior (`Dialog` | `Alert` |
/// `BottomEdge`) na raiz da página do botão e liga o botão a ele
/// (`dialog1.open()` ou `bottomedge1.commit()`). Devolve o `id` do objeto novo.
/// O Alerta é um `Dialog` já com mensagem e um botão OK que o fecha. Se algo
/// falha, o que foi inserido é desfeito.
pub fn novo_overlay_ligado_em(
    estado: &mut EstadoCanvas,
    chave: &str,
    sinal: &str,
    tipo: &str,
) -> Result<String, String> {
    travado(estado)?;
    if separar_acao(chave).is_some() {
        return Err("a ação do cabeçalho só navega para páginas".to_string());
    }
    if !matches!(tipo, "Dialog" | "Alert" | "BottomEdge") {
        return Err(format!("tipo desconhecido (Dialog|Alert|BottomEdge): {tipo}"));
    }
    let tipo_qml = if tipo == "BottomEdge" { "BottomEdge" } else { "Dialog" };
    // A raiz da página é sempre o objeto 0 do mesmo arquivo (`us:Arq.qml#0`).
    let raiz = chave
        .rsplit_once('#')
        .map(|(arquivo, _)| format!("{arquivo}#0"))
        .ok_or_else(|| "chave inválida".to_string())?;
    let (nova, _) = inserir_em(estado, &raiz, usize::MAX, tipo_qml)?;
    let id = estado
        .alvos
        .get(&nova)
        .and_then(|a| a.id.clone())
        .ok_or_else(|| "peça nova sem id".to_string())?;
    let mut passos = 1;
    let pronto = if tipo == "Alert" {
        completar_alerta(estado, chave, &id).map(|()| passos += 1)
    } else {
        Ok(())
    };
    let ligado = pronto.and_then(|()| {
        if tipo_qml == "Dialog" {
            dialogo_acao_em(estado, chave, sinal, &id, "open").map(|_| ())
        } else {
            completar_handler(estado, chave, sinal, format!("{id}.commit()")).map(|_| ())
        }
    });
    if let Err(e) = ligado {
        for _ in 0..passos {
            let _ = estado.sessao.desfazer();
        }
        reestagiar(estado)?;
        return Err(e);
    }
    Ok(id)
}

/// Põe no `Dialog` recém-criado a mensagem e um botão OK que o fecha: o
/// Alerta. Um passo só (grava o arquivo inteiro).
fn completar_alerta(estado: &mut EstadoCanvas, chave: &str, id: &str) -> Result<(), String> {
    let (alvo, doc, _) = alvo_por_chave(estado, chave)?;
    let dialogo = doc.por_id(id).ok_or_else(|| format!("diálogo ausente: {id}"))?;
    let o = doc.objeto(dialogo);
    let recuo = o.indent.clone();
    let p = passo_de(&recuo);
    // O `}` que fecha o bloco abre a última linha: os filhos entram antes dela.
    let fim = o.span.end - 1;
    let inicio_chave = fim - recuo.len();
    if doc.text.get(inicio_chave..fim) != Some(recuo.as_str()) || !doc.text[..inicio_chave].ends_with('\n') {
        return Err("diálogo escrito à mão: edite no código".to_string());
    }
    let ok = format!("{id}Ok");
    if doc.por_id(&ok).is_some() {
        return Err(format!("já existe um objeto com id {ok}"));
    }
    let bloco = format!(
        "{recuo}{p}Label {{\n{recuo}{p}{p}text: i18n.tr(\"Mensagem\")\n{recuo}{p}{p}horizontalAlignment: Text.AlignHCenter\n{recuo}{p}{p}wrapMode: Text.Wrap\n{recuo}{p}}}\n{recuo}{p}Button {{\n{recuo}{p}{p}id: {ok}\n{recuo}{p}{p}text: i18n.tr(\"OK\")\n{recuo}{p}{p}onClicked: {id}.close()\n{recuo}{p}}}\n"
    );
    let mut novo = doc.text.clone();
    novo.insert_str(inicio_chave, &bloco);
    registrar(estado, &alvo.caminho, &novo)
}

/// Liga pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn ligar_pagina(chave: &str, sinal: &str, pagina: &str) -> String {
    com_estado(|e| ligar_pagina_em(e, chave, sinal, pagina).map(|(c, r)| format!("{c}|{r}")))
}

/// Desliga pelo `PRONTO` (`"ok|chave|rotulo"` ou `"erro: …"`).
pub fn desligar_pagina(chave: &str, sinal: &str, pagina: &str) -> String {
    com_estado(|e| desligar_pagina_em(e, chave, sinal, pagina).map(|(c, r)| format!("{c}|{r}")))
}

/// Cria o Diálogo ou a Folha inferior e liga pelo `PRONTO` (`"ok|id"` ou `"erro: …"`).
pub fn novo_overlay_ligado(chave: &str, sinal: &str, tipo: &str) -> String {
    com_estado(|e| novo_overlay_ligado_em(e, chave, sinal, tipo))
}

/// Cria a página e liga pelo `PRONTO` (`"ok|Arq.qml"` ou `"erro: …"`).
pub fn nova_pagina_ligada(chave: &str, sinal: &str) -> String {
    com_estado(|e| nova_pagina_ligada_em(e, chave, sinal))
}

/// Roda `f` com a sessão de edição (`"ok|…"` ou `"erro: …"`).
pub(super) fn com_estado(f: impl FnOnce(&mut EstadoCanvas) -> Result<String, String>) -> String {
    let mut guarda = match PRONTO.get().and_then(|m| m.lock().ok()) {
        Some(guarda) => guarda,
        None => return "erro: sessão de edição ausente".to_string(),
    };
    match f(&mut guarda) {
        Ok(texto) => format!("ok|{texto}"),
        Err(e) => format!("erro: {e}"),
    }
}
