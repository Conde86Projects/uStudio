//! Ponte dos dispositivos (T4): o Device Manager fala aqui; o outro `Ponte`
//! (em `bridge.rs`) continua só com a sessão de edição.

/// Implementação Rust do `PonteDispositivos` (sem estado: lê o disco a cada chamada).
#[derive(Default)]
pub struct PonteDispositivosRust;

/// Ponte dos dispositivos (T4).
#[cxx_qt::bridge]
pub mod ponte_disp {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das respostas.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `PonteDispositivos`.
        #[qobject]
        #[qml_element]
        type PonteDispositivos = super::PonteDispositivosRust;

        /// Dispositivos (`"nome|Aparelho|Estado|detalhe"`, um por linha).
        #[qinvokable]
        fn listar(self: Pin<&mut Self>) -> QString;

        /// Perfis de fábrica (`"id|nome|grupo|alvos|ram|cpus|tela|polegadas"`, um por linha).
        #[qinvokable]
        fn perfis(self: Pin<&mut Self>) -> QString;

        /// Cria no registro (`"ok|nome"` ou `"erro: …"`).
        #[qinvokable]
        fn criar(
            self: Pin<&mut Self>,
            nome: QString,
            perfil: QString,
            canal: QString,
            ram: QString,
            cpus: QString,
        ) -> QString;

        /// Começa o download da imagem do canal (`"ok|canal"`; nova
        /// chamada é a nova tentativa).
        #[qinvokable]
        fn baixar_imagem(self: Pin<&mut Self>, canal: QString) -> QString;

        /// Estado do download (`"pct|detalhe"`, `"ok|…"`, `"erro: …"`).
        #[qinvokable]
        fn baixar_estado(self: Pin<&mut Self>, canal: QString) -> QString;

        /// Assistente "Preparar dispositivo": começa em segundo plano (`"ok"` ou
        /// `"erro: …"`; só um por vez).
        #[qinvokable]
        fn preparar_iniciar(
            self: Pin<&mut Self>,
            nome: QString,
            perfil: QString,
            canal: QString,
            ram_mb: QString,
            cpus: QString,
            gpu: QString,
        ) -> QString;

        /// Estado do assistente (`etapa|…`, `log|…`, `fim|…`; vazio se nunca rodou).
        #[qinvokable]
        fn preparar_estado(self: Pin<&mut Self>) -> QString;

        /// Gerir imagens (T4): `listar` (`"canal|bytes"` por linha),
        /// `apagar` ou `atualizar` o canal (`"ok|…"` ou `"erro: …"`).
        #[qinvokable]
        fn imagens(self: Pin<&mut Self>, acao: QString, canal: QString) -> QString;

        /// Menu ⋮ do dispositivo (T4): `ver` (`"ram|cpus"`), `fotos` (nomes por linha), `foto`
        /// (salva `valor`, ligado), `voltar` (à foto `valor`, parado) e
        /// `recursos` (`valor` = `"ram|cpus"`, parado). `"ok|…"` ou `"erro: …"`.
        #[qinvokable]
        fn menu(self: Pin<&mut Self>, acao: QString, nome: QString, valor: QString) -> QString;

        /// Abre a tela num visualizador VNC do sistema (T5 ⧉; `"ok|programa"`).
        #[qinvokable]
        fn janela(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Começa a instalar o `.click` no dispositivo e abrir o app (T5;
        /// `"ok"` ou `"erro: …"`; o resultado sai em `instalar_estado`).
        #[qinvokable]
        fn instalar_click(self: Pin<&mut Self>, nome: QString, caminho: QString) -> QString;

        /// Resultado da instalação: `""` enquanto roda, depois `"ok|app-id"`
        /// ou `"erro: …"` (uma vez).
        #[qinvokable]
        fn instalar_estado(self: Pin<&mut Self>) -> QString;

        /// Operação lenta em segundo plano (`tipo`: `ligar`, `parar`, `foto` ou
        /// `voltar`; `valor` é o rótulo da foto). Devolve `"ok"`, `"ocupado"` ou
        /// `"erro: …"`; a resposta sai em `operar_resultado`.
        #[qinvokable]
        fn operar(self: Pin<&mut Self>, tipo: QString, nome: QString, valor: QString) -> QString;

        /// Resposta do `operar` (`"ok|Ligando"`, `"ok|Desligado"`, `"ok|rótulo"` ou
        /// `"erro: …"`, uma vez só); `""` enquanto roda.
        #[qinvokable]
        fn operar_resultado(self: Pin<&mut Self>, tipo: QString) -> QString;

        /// Estado atual (`"Estado|detalhe"` ou `"erro: …"`).
        #[qinvokable]
        fn estado_de(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Telemetria do GuardaCadeia (`"fonte|estado|detalhe"`, uma por
        /// linha; vazia antes da primeira amostra; a T0 consome por polling).
        #[qinvokable]
        fn telemetria(self: Pin<&mut Self>) -> QString;

        /// Liga a sonda periódica (`"ok"` ou `"erro: …"`; `ms` mínimo 100,
        /// troca a anterior).
        #[qinvokable]
        fn telemetria_iniciar(self: Pin<&mut Self>, ms: QString) -> QString;

        /// Para a sonda (`"ok"` ou `"erro: sem sonda"`).
        #[qinvokable]
        fn telemetria_parar(self: Pin<&mut Self>) -> QString;

        /// Restaura de fábrica (`"ok|Criado"` ou `"erro: …"`).
        #[qinvokable]
        fn restaurar(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Apaga do registro (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn apagar(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Foto da tela (`"ok|file://…/tela.ppm"` ou `"erro: …"`).
        #[qinvokable]
        fn retrato_tela(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Toque na tela (0..1; baixo `"1"` pressiona): `"ok"` ou `"erro: …"`.
        #[qinvokable]
        fn toque(
            self: Pin<&mut Self>,
            nome: QString,
            x: QString,
            y: QString,
            baixo: QString,
        ) -> QString;

        /// Tecla (`volume_up`, `power`; baixo `"1"` pressiona).
        #[qinvokable]
        fn tecla(self: Pin<&mut Self>, nome: QString, codigo: QString, baixo: QString) -> QString;

        /// Pasta das capturas (`"ok|/caminho"` ou `"erro: …"`).
        #[qinvokable]
        fn pasta_capturas(self: Pin<&mut Self>) -> QString;

        /// Orientação da vista (`"ok|retrato|larg|alt"` ou `"ok|paisagem|…"`, dims exibidos).
        #[qinvokable]
        fn orientacao(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Gira a vista retrato↔paisagem (mesmo protocolo do `orientacao`, com o estado novo).
        #[qinvokable]
        fn girar(self: Pin<&mut Self>, nome: QString) -> QString;

        /// Deslize do dedo (0..1 sobre a vista atual): `"ok"` ou `"erro: …"`.
        #[qinvokable]
        fn deslize(
            self: Pin<&mut Self>,
            nome: QString,
            x0: QString,
            y0: QString,
            x1: QString,
            y1: QString,
        ) -> QString;

        /// Pinça (centro e vetor 0..1 sobre a vista atual): `"ok"` ou `"erro: …"`.
        #[qinvokable]
        fn pinca(
            self: Pin<&mut Self>,
            nome: QString,
            cx: QString,
            cy: QString,
            dx: QString,
            dy: QString,
        ) -> QString;
    }
}
