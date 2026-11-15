//! Protótipo Linux do OpenDoor: janela GTK 4 com uma WebView do WebKitGTK.
//!
//! Experimental e não auditado. Decisões de segurança deste arquivo:
//!
//! * A sessão de rede é efêmera: nada é gravado em disco.
//! * Erros de certificado TLS bloqueiam a carga; nunca é criada exceção.
//! * Toda navegação passa por `validate_navigation_url` (só http/https).
//! * Pop-ups e pedidos de permissão são negados.
//! * Conteúdo que o WebKit não exibe é bloqueado em vez de virar download.

mod menu;
mod usage;

use std::cell::Cell;
use std::rc::Rc;

use opendoor_core::{
    build_duckduckgo_search_url, resolve_address_bar_input, validate_navigation_url,
};
use webkit6::gtk::{self, glib, pango};
use webkit6::prelude::*;
use webkit6::{
    LoadEvent, NavigationPolicyDecision, NetworkSession, PolicyDecision, PolicyDecisionType,
    ResponsePolicyDecision, WebView,
};

const APP_ID: &str = "io.github.gbarr3t0.OpenDoor";
const HINT: &str = "Digite um endereço, como exemplo.org, e pressione Enter. Sem http:// ou https://, usa https://.";
const EASTER_EGG_HTML: &str = include_str!("../resources/index.html");

/// Widgets que precisam ser atualizados a partir de vários sinais.
#[derive(Clone)]
struct Ui {
    entry: gtk::Entry,
    back: gtk::Button,
    forward: gtk::Button,
    reload: gtk::Button,
    stop: gtk::Button,
    progress: gtk::ProgressBar,
    status: gtk::Label,
}

impl Ui {
    fn set_status(&self, text: &str) {
        self.status.set_text(text);
    }

    fn refresh(&self, view: &WebView) {
        self.back.set_sensitive(view.can_go_back());
        self.forward.set_sensitive(view.can_go_forward());
        let loading = view.is_loading();
        self.reload.set_sensitive(!loading);
        self.stop.set_sensitive(loading);
        self.progress.set_visible(loading);
        self.progress.set_fraction(view.estimated_load_progress());
    }
}

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run()
}

fn build_ui(app: &gtk::Application) {
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(true);
    }
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("OpenDoor")
        .default_width(1000)
        .default_height(700)
        .build();

    // Sessão efêmera: sem cookies, cache ou histórico persistentes.
    let session = NetworkSession::new_ephemeral();
    let webview = WebView::builder()
        .network_session(&session)
        .hexpand(true)
        .vexpand(true)
        .build();
    harden_settings(&webview);

    let back = gtk::Button::from_icon_name("go-previous-symbolic");
    back.set_tooltip_text(Some("Voltar"));
    let forward = gtk::Button::from_icon_name("go-next-symbolic");
    forward.set_tooltip_text(Some("Avançar"));
    let reload = gtk::Button::from_icon_name("view-refresh-symbolic");
    reload.set_tooltip_text(Some("Recarregar"));
    let stop = gtk::Button::from_icon_name("process-stop-symbolic");
    stop.set_tooltip_text(Some("Parar carregamento"));

    let entry = gtk::Entry::builder()
        .hexpand(true)
        .placeholder_text("exemplo.org")
        .input_purpose(gtk::InputPurpose::Url)
        .tooltip_text("Endereço")
        .build();

    let menu_button = menu::build_menu_button(&window);

    for button in [&back, &forward, &reload, &stop] {
        button.add_css_class("flat");
        button.add_css_class("opendoor-tool");
    }

    let progress = gtk::ProgressBar::new();
    progress.set_visible(false);

    let status = gtk::Label::builder()
        .label(HINT)
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::End)
        .margin_start(8)
        .margin_end(8)
        .margin_top(4)
        .margin_bottom(4)
        .build();

    let ui = Ui {
        entry: entry.clone(),
        back: back.clone(),
        forward: forward.clone(),
        reload: reload.clone(),
        stop: stop.clone(),
        progress: progress.clone(),
        status,
    };
    ui.refresh(&webview);

    let toolbar = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .margin_start(6)
        .margin_end(6)
        .margin_top(6)
        .margin_bottom(6)
        .build();
    toolbar.append(&back);
    toolbar.append(&forward);
    toolbar.append(&reload);
    toolbar.append(&stop);
    toolbar.append(&entry);
    toolbar.append(&menu_button);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&toolbar);
    root.append(&progress);
    root.append(&webview);
    window.set_child(Some(&root));

    connect_controls(&webview, &ui);
    connect_security_handlers(&webview, &ui);
    connect_status_handlers(&webview, &ui, &window);

    window.present();
    entry.grab_focus();
}

/// Ajustes conservadores nas configurações da WebView.
fn harden_settings(webview: &WebView) {
    // Chamada qualificada: `WidgetExt` também tem um método `settings`.
    if let Some(settings) = WebViewExt::settings(webview) {
        settings.set_allow_file_access_from_file_urls(false);
        settings.set_allow_universal_access_from_file_urls(false);
        settings.set_javascript_can_open_windows_automatically(false);
        settings.set_enable_developer_extras(false);
    }
}

/// Ovo de Páscoa: só muda a mensagem de status; não navega nem envia nada.
fn is_easter_egg(_input: &str) -> bool {
    false
}

/// Botões e barra de endereço.
fn connect_controls(webview: &WebView, ui: &Ui) {
    let view = webview.clone();
    ui.back.connect_clicked(move |_| view.go_back());

    let view = webview.clone();
    ui.forward.connect_clicked(move |_| view.go_forward());

    let view = webview.clone();
    ui.reload.connect_clicked(move |_| view.reload());

    let view = webview.clone();
    ui.stop.connect_clicked(move |_| view.stop_loading());

    let view = webview.clone();
    let ui = ui.clone();
    let entry = ui.entry.clone();
    entry.connect_activate(move |entry| {
        let text = entry.text();
        if is_easter_egg(text.as_str()) {
            entry.set_text("");
            ui.set_status("Página inicial do OpenDoor.");
            view.load_html(EASTER_EGG_HTML, None);
            return;
        }
        match resolve_address_bar_input(text.as_str()) {
            Ok(url) => {
                ui.set_status("Carregando…");
                view.load_uri(url.as_str());
            }
            Err(opendoor_core::NavigationError::NotAnAddress) => {
                match build_duckduckgo_search_url(text.as_str()) {
                    Ok(search_url) => {
                        ui.set_status("Buscando no DuckDuckGo…");
                        view.load_uri(search_url.as_str());
                    }
                    Err(error) => ui.set_status(&error.to_string()),
                }
            }
            Err(error) => ui.set_status(&error.to_string()),
        }
    });
}

/// Políticas de navegação, permissões, pop-ups e erros de certificado.
fn connect_security_handlers(webview: &WebView, ui: &Ui) {
    let ui_policy = ui.clone();
    webview.connect_decide_policy(move |_, decision, kind| {
        match kind {
            PolicyDecisionType::NavigationAction => {
                if navigation_allowed(decision) {
                    decision.use_();
                } else {
                    decision.ignore();
                    ui_policy
                        .set_status("Navegação bloqueada: só http:// e https:// são permitidos.");
                }
            }
            PolicyDecisionType::Response => {
                if response_displayable(decision) {
                    decision.use_();
                } else {
                    decision.ignore();
                    ui_policy.set_status(
                        "Conteúdo bloqueado: tipo não exibível (downloads não estão implementados).",
                    );
                }
            }
            _ => {
                decision.ignore();
                ui_policy.set_status("Ação não suportada: bloqueada.");
            }
        }
        true
    });

    let ui_permission = ui.clone();
    webview.connect_permission_request(move |_, request| {
        request.deny();
        ui_permission.set_status("Pedido de permissão negado (não há fluxo de consentimento).");
        true
    });

    let ui_popup = ui.clone();
    webview.connect_create(move |_, _| {
        ui_popup.set_status("Nova janela bloqueada.");
        None
    });
}

/// Estado de carregamento, erros e título da janela.
fn connect_status_handlers(webview: &WebView, ui: &Ui, window: &gtk::ApplicationWindow) {
    let failed = Rc::new(Cell::new(false));

    let ui_load = ui.clone();
    let failed_load = failed.clone();
    webview.connect_load_changed(move |view, event| {
        match event {
            LoadEvent::Started => {
                failed_load.set(false);
                ui_load.set_status("Carregando…");
            }
            LoadEvent::Finished if !failed_load.get() => ui_load.set_status("Pronto."),
            _ => {}
        }
        ui_load.refresh(view);
    });

    // Erro de certificado: bloqueia e informa. Nunca cria exceção.
    // Retornar `true` evita que `load-failed` sobrescreva esta mensagem.
    let ui_tls = ui.clone();
    let failed_tls = failed.clone();
    webview.connect_load_failed_with_tls_errors(move |_, _uri, _certificate, _flags| {
        failed_tls.set(true);
        ui_tls.set_status("Conexão bloqueada: o certificado TLS não pôde ser validado.");
        true
    });

    let ui_failed = ui.clone();
    let failed_other = failed;
    webview.connect_load_failed(move |_, _event, _uri, error| {
        failed_other.set(true);
        ui_failed.set_status(&format!("Falha ao carregar: {}", error.message()));
        false
    });

    let ui_crash = ui.clone();
    webview.connect_web_process_terminated(move |_, _reason| {
        ui_crash.set_status("O processo da página terminou inesperadamente.");
    });

    let ui_uri = ui.clone();
    webview.connect_uri_notify(move |view| {
        if let Some(uri) = view.uri() {
            ui_uri.entry.set_text(&uri);
        }
        ui_uri.refresh(view);
    });

    let ui_progress = ui.clone();
    webview.connect_estimated_load_progress_notify(move |view| ui_progress.refresh(view));

    let ui_loading = ui.clone();
    webview.connect_is_loading_notify(move |view| ui_loading.refresh(view));

    // Referência fraca para não criar ciclo janela -> WebView -> janela.
    let window_weak = window.downgrade();
    webview.connect_title_notify(move |view| {
        if let Some(window) = window_weak.upgrade() {
            let title = view
                .title()
                .map(|title| title.to_string())
                .filter(|title| !title.is_empty());
            match title {
                Some(title) => window.set_title(Some(&format!("{title} — OpenDoor"))),
                None => window.set_title(Some("OpenDoor")),
            }
        }
    });
}

/// Só permite navegação cuja URL passe na validação estrita do núcleo.
/// Na dúvida (sem ação, sem requisição, sem URI), nega.
fn navigation_allowed(decision: &PolicyDecision) -> bool {
    decision
        .downcast_ref::<NavigationPolicyDecision>()
        .and_then(|navigation| navigation.navigation_action())
        .and_then(|action| action.request())
        .and_then(|request| request.uri())
        .is_some_and(|uri| validate_navigation_url(&uri).is_ok())
}

/// Só deixa o WebKit usar respostas que ele sabe exibir. As demais, que
/// normalmente virariam download, são ignoradas.
fn response_displayable(decision: &PolicyDecision) -> bool {
    decision
        .downcast_ref::<ResponsePolicyDecision>()
        .is_some_and(|response| response.is_mime_type_supported())
}
