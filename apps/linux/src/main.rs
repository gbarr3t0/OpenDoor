//! Protótipo Linux do OpenDoor: navegador GTK 4 com WebView do WebKitGTK.
//! Experimental e não auditado. A rede usa sessão efêmera; TLS inválido,
//! esquemas fora de HTTP(S), permissões e janelas sem clique são bloqueados.

mod browser_state;
mod menu;
mod usage;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use browser_state::BrowserSession;
use opendoor_core::{
    decide_address_bar_action, validate_navigation_url, AddressAction, NavigationError,
    SearchProvider,
};
use webkit6::gtk::{self, glib, pango};
use webkit6::prelude::*;
use webkit6::{
    LoadEvent, NavigationPolicyDecision, NetworkSession, PolicyDecision, PolicyDecisionType,
    ResponsePolicyDecision, WebView,
};

const APP_ID: &str = "io.github.gbarr3t0.OpenDoor";
const HINT: &str = "Digite um endereço, como exemplo.org, e pressione Enter.";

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
    fn set_status(&self, message: &str) {
        self.status.set_text(message);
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

/// Contexto compartilhado pelas abas. Janela e Notebook são referências fracas
/// para não criar ciclos com os callbacks guardados nas WebViews.
#[derive(Clone)]
struct TabCtx {
    notebook: glib::WeakRef<gtk::Notebook>,
    window: glib::WeakRef<gtk::ApplicationWindow>,
    network: NetworkSession,
    state: Rc<RefCell<BrowserSession>>,
    ui: Ui,
}

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run()
}

fn build_ui(app: &gtk::Application) {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("OpenDoor")
        .default_width(1000)
        .default_height(700)
        .build();
    let network = NetworkSession::new_ephemeral();
    let state = Rc::new(RefCell::new(BrowserSession::new()));
    let notebook = gtk::Notebook::new();
    notebook.set_scrollable(true);
    notebook.set_show_border(false);
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    let back = gtk::Button::from_icon_name("go-previous-symbolic");
    back.set_tooltip_text(Some("Voltar"));
    let forward = gtk::Button::from_icon_name("go-next-symbolic");
    forward.set_tooltip_text(Some("Avançar"));
    let reload = gtk::Button::from_icon_name("view-refresh-symbolic");
    reload.set_tooltip_text(Some("Recarregar"));
    let stop = gtk::Button::from_icon_name("process-stop-symbolic");
    stop.set_tooltip_text(Some("Parar carregamento"));
    let new_tab = gtk::Button::with_label("+");
    new_tab.set_tooltip_text(Some("Nova aba"));
    let entry = gtk::Entry::builder()
        .hexpand(true)
        .placeholder_text("Endereço (ex.: exemplo.org)")
        .input_purpose(gtk::InputPurpose::Url)
        .build();
    let history = gtk::Button::from_icon_name("document-open-recent-symbolic");
    history.set_tooltip_text(Some("Histórico (sessão atual)"));
    let bookmarks = gtk::Button::from_icon_name("user-bookmarks-symbolic");
    bookmarks.set_tooltip_text(Some("Favoritos"));
    let bookmark = gtk::Button::from_icon_name("non-starred-symbolic");
    bookmark.set_tooltip_text(Some("Adicionar aos favoritos"));
    let settings = gtk::Button::from_icon_name("preferences-system-symbolic");
    settings.set_tooltip_text(Some("Configurações"));
    let menu_button = menu::build_menu_button(&window);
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
    for button in [
        &back, &forward, &reload, &stop, &new_tab, &history, &bookmarks, &bookmark, &settings,
    ] {
        button.add_css_class("flat");
    }

    let toolbar = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(4)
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
    toolbar.append(&new_tab);
    toolbar.append(&history);
    toolbar.append(&bookmarks);
    toolbar.append(&bookmark);
    toolbar.append(&settings);
    toolbar.append(&menu_button);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&toolbar);
    root.append(&progress);
    root.append(&notebook);
    root.append(&ui.status);
    window.set_child(Some(&root));

    let ctx = TabCtx {
        notebook: notebook.downgrade(),
        window: window.downgrade(),
        network,
        state: state.clone(),
        ui: ui.clone(),
    };
    add_tab(&ctx, None);
    connect_controls(&ctx, &new_tab, &history, &bookmarks, &bookmark, &settings);

    let switch_state = state.clone();
    let switch_ui = ui.clone();
    let weak_window = window.downgrade();
    notebook.connect_switch_page(move |notebook, _page, page_num| {
        switch_state.borrow_mut().activate_tab(page_num as usize);
        if let Some(view) = current_view(notebook) {
            switch_ui.entry.set_text(&view.uri().unwrap_or_default());
            switch_ui.refresh(&view);
            let title = view
                .title()
                .map(|t| t.to_string())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "OpenDoor".into());
            if let Some(window) = weak_window.upgrade() {
                window.set_title(Some(&format!("{title} — OpenDoor")));
            }
        }
    });
    window.present();
    entry.grab_focus();
}

fn current_view(notebook: &gtk::Notebook) -> Option<WebView> {
    notebook
        .current_page()
        .and_then(|page| notebook.nth_page(Some(page)))
        .and_then(|widget| widget.downcast::<WebView>().ok())
}

/// Abre uma aba. Com `url: None` a aba nasce em branco e nenhuma requisição
/// de rede é feita. Devolve `false` se a aba não pôde ser aberta.
fn add_tab(ctx: &TabCtx, url: Option<&str>) -> bool {
    let (Some(notebook), Some(window)) = (ctx.notebook.upgrade(), ctx.window.upgrade()) else {
        return false;
    };
    if ctx.state.borrow().tabs.len() >= BrowserSession::MAX_TABS {
        ctx.ui.set_status("Limite de 8 abas atingido.");
        return false;
    }
    ctx.state
        .borrow_mut()
        .add_tab(url.unwrap_or(""))
        .expect("limite de abas conferido");
    let view = WebView::builder()
        .network_session(&ctx.network)
        .hexpand(true)
        .vexpand(true)
        .build();
    harden_settings(&view);
    let title_label = gtk::Label::new(Some("Nova aba"));
    title_label.set_ellipsize(pango::EllipsizeMode::End);
    title_label.set_max_width_chars(20);
    let close = gtk::Button::with_label("×");
    close.set_tooltip_text(Some("Fechar aba"));
    close.add_css_class("flat");
    let label = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    label.append(&title_label);
    label.append(&close);
    let page = notebook.append_page(&view, Some(&label));
    notebook.set_current_page(Some(page));
    connect_security_handlers(&view, ctx);
    connect_status_handlers(&view, &notebook, &ctx.state, &ctx.ui, &window, &title_label);

    let close_ctx = ctx.clone();
    let close_view = view.clone();
    close.connect_clicked(move |_| {
        let Some(notebook) = close_ctx.notebook.upgrade() else {
            return;
        };
        let Some(page) = notebook.page_num(&close_view) else {
            return;
        };
        close_ctx.state.borrow_mut().close_tab(page as usize);
        notebook.remove_page(Some(page));
        if notebook.n_pages() == 0 {
            add_tab(&close_ctx, None);
        } else {
            let active = notebook.current_page().unwrap_or(0) as usize;
            close_ctx.state.borrow_mut().activate_tab(active);
            if let Some(view) = current_view(&notebook) {
                close_ctx.ui.entry.set_text(&view.uri().unwrap_or_default());
                close_ctx.ui.refresh(&view);
            }
        }
    });

    if let Some(url) = url {
        view.load_uri(url);
        ctx.ui.entry.set_text(url);
    } else {
        ctx.ui.entry.set_text("");
        ctx.ui.entry.grab_focus();
    }
    ctx.ui.refresh(&view);
    true
}

fn connect_controls(
    ctx: &TabCtx,
    new_tab: &gtk::Button,
    history: &gtk::Button,
    bookmarks: &gtk::Button,
    bookmark: &gtk::Button,
    settings: &gtk::Button,
) {
    let new_ctx = ctx.clone();
    new_tab.connect_clicked(move |_| {
        add_tab(&new_ctx, None);
    });

    let weak = ctx.notebook.clone();
    let back_ui = ctx.ui.clone();
    ctx.ui.back.connect_clicked(move |_| {
        if let Some(view) = weak.upgrade().as_ref().and_then(current_view) {
            view.go_back();
            back_ui.refresh(&view);
        }
    });
    let weak = ctx.notebook.clone();
    let forward_ui = ctx.ui.clone();
    ctx.ui.forward.connect_clicked(move |_| {
        if let Some(view) = weak.upgrade().as_ref().and_then(current_view) {
            view.go_forward();
            forward_ui.refresh(&view);
        }
    });
    let weak = ctx.notebook.clone();
    ctx.ui.reload.connect_clicked(move |_| {
        if let Some(view) = weak.upgrade().as_ref().and_then(current_view) {
            view.reload();
        }
    });
    let weak = ctx.notebook.clone();
    ctx.ui.stop.connect_clicked(move |_| {
        if let Some(view) = weak.upgrade().as_ref().and_then(current_view) {
            view.stop_loading();
        }
    });

    let weak = ctx.notebook.clone();
    let entry_ui = ctx.ui.clone();
    let entry_state = ctx.state.clone();
    ctx.ui.entry.connect_activate(move |entry| {
        let Some(notebook) = weak.upgrade() else {
            return;
        };
        let Some(view) = current_view(&notebook) else {
            return;
        };
        let text = entry.text();
        let search = entry_state.borrow().settings.search;
        match decide_address_bar_action(text.as_str(), search) {
            Ok(AddressAction::Navigate(url)) => {
                entry_ui.set_status("Carregando…");
                view.load_uri(url.as_str());
            }
            Ok(AddressAction::Search { provider, url }) => {
                entry_ui.set_status(&format!(
                    "Pesquisando no {} (o texto digitado foi enviado a esse provedor)…",
                    provider.label()
                ));
                view.load_uri(url.as_str());
            }
            Err(NavigationError::NotAnAddress) => entry_ui.set_status(
                "Isso não parece um endereço. A pesquisa está desligada: ative-a em Configurações ou digite algo como exemplo.org.",
            ),
            Err(error) => entry_ui.set_status(&error.to_string()),
        }
    });

    let h_ctx = ctx.clone();
    history.connect_clicked(move |_| {
        let (Some(notebook), Some(parent)) = (h_ctx.notebook.upgrade(), h_ctx.window.upgrade())
        else {
            return;
        };
        let entries = h_ctx
            .state
            .borrow()
            .history
            .iter()
            .map(|url| (url.clone(), url.clone()))
            .collect();
        show_entries(
            &parent,
            "Histórico (sessão atual)",
            entries,
            &notebook,
            &h_ctx.ui,
        );
    });
    let b_ctx = ctx.clone();
    bookmarks.connect_clicked(move |_| {
        let (Some(notebook), Some(parent)) = (b_ctx.notebook.upgrade(), b_ctx.window.upgrade())
        else {
            return;
        };
        let entries = b_ctx
            .state
            .borrow()
            .bookmarks
            .iter()
            .map(|b| (b.title.clone(), b.url.clone()))
            .collect();
        show_entries(&parent, "Favoritos", entries, &notebook, &b_ctx.ui);
    });
    let weak = ctx.notebook.clone();
    let add_state = ctx.state.clone();
    let add_ui = ctx.ui.clone();
    bookmark.connect_clicked(move |_| {
        let Some(view) = weak.upgrade().as_ref().and_then(current_view) else {
            return;
        };
        let Some(url) = view.uri() else { return };
        let title = view
            .title()
            .map(|t| t.to_string())
            .unwrap_or_else(|| url.to_string());
        if add_state.borrow_mut().add_bookmark(&title, &url) {
            add_ui.set_status("Favorito adicionado.");
        } else {
            add_ui.set_status("Este endereço já está nos favoritos.");
        }
    });
    let s_ctx = ctx.clone();
    settings.connect_clicked(move |_| {
        if let (Some(notebook), Some(parent)) = (s_ctx.notebook.upgrade(), s_ctx.window.upgrade()) {
            show_settings(&parent, &notebook, &s_ctx.state);
        }
    });
}

fn show_entries(
    parent: &gtk::ApplicationWindow,
    title: &str,
    entries: Vec<(String, String)>,
    notebook: &gtk::Notebook,
    ui: &Ui,
) {
    let window = gtk::Window::builder()
        .title(title)
        .transient_for(parent)
        .default_width(520)
        .default_height(420)
        .build();
    let list = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .margin_start(12)
        .margin_end(12)
        .margin_top(12)
        .margin_bottom(12)
        .build();
    if entries.is_empty() {
        list.append(&gtk::Label::new(Some("Nada por aqui ainda.")));
    }
    for (label, url) in entries {
        let button = gtk::Button::with_label(&format!("{label}\n{url}"));
        button.set_halign(gtk::Align::Fill);
        button.add_css_class("flat");
        let weak_notebook = notebook.downgrade();
        let weak_window = window.downgrade();
        let ui = ui.clone();
        button.connect_clicked(move |_| {
            if let Some(notebook) = weak_notebook.upgrade() {
                if let Some(view) = current_view(&notebook) {
                    view.load_uri(&url);
                    ui.set_status("Carregando…");
                }
            }
            if let Some(window) = weak_window.upgrade() {
                window.close();
            }
        });
        list.append(&button);
    }
    let scroll = gtk::ScrolledWindow::builder()
        .child(&list)
        .vexpand(true)
        .build();
    window.set_child(Some(&scroll));
    window.present();
}

fn show_settings(
    parent: &gtk::ApplicationWindow,
    notebook: &gtk::Notebook,
    state: &Rc<RefCell<BrowserSession>>,
) {
    let window = gtk::Window::builder()
        .title("Configurações")
        .transient_for(parent)
        .default_width(460)
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .margin_start(16)
        .margin_end(16)
        .margin_top(16)
        .margin_bottom(16)
        .build();

    let search_title = gtk::Label::builder()
        .label("Pesquisa pela barra de endereço")
        .xalign(0.0)
        .build();
    search_title.add_css_class("heading");
    content.append(&search_title);
    let current = state.borrow().settings.search;
    let off = gtk::CheckButton::with_label("Desligada (padrão)");
    off.set_active(current.is_none());
    let off_state = state.clone();
    off.connect_toggled(move |radio| {
        if radio.is_active() {
            off_state.borrow_mut().settings.search = None;
        }
    });
    content.append(&off);
    for provider in SearchProvider::ALL {
        let radio = gtk::CheckButton::with_label(provider.label());
        radio.set_group(Some(&off));
        radio.set_active(current == Some(provider));
        let radio_state = state.clone();
        radio.connect_toggled(move |radio| {
            if radio.is_active() {
                radio_state.borrow_mut().settings.search = Some(provider);
            }
        });
        content.append(&radio);
    }
    let search_warning = gtk::Label::builder()
        .label(
            "Ao ligar, o texto digitado que não for um endereço é enviado ao provedor \
             escolhido, que passa a ver o que você pesquisa e o seu endereço IP. A \
             mudança vale para as próximas pesquisas.",
        )
        .xalign(0.0)
        .wrap(true)
        .max_width_chars(52)
        .build();
    search_warning.add_css_class("dim-label");
    content.append(&search_warning);

    let javascript = gtk::CheckButton::with_label("Permitir JavaScript");
    javascript.set_active(state.borrow().settings.javascript_enabled);
    let weak_notebook = notebook.downgrade();
    let js_state = state.clone();
    javascript.connect_toggled(move |check| {
        let enabled = check.is_active();
        js_state.borrow_mut().settings.javascript_enabled = enabled;
        if let Some(notebook) = weak_notebook.upgrade() {
            for index in 0..notebook.n_pages() {
                if let Some(view) = notebook
                    .nth_page(Some(index))
                    .and_then(|page| page.downcast::<WebView>().ok())
                {
                    if let Some(settings) = WebViewExt::settings(&view) {
                        settings.set_enable_javascript(enabled);
                    }
                }
            }
        }
    });
    content.append(&javascript);
    let private = gtk::CheckButton::with_label("Não registrar histórico nesta sessão");
    private.set_active(state.borrow().settings.private_mode);
    let private_state = state.clone();
    private.connect_toggled(move |check| {
        private_state.borrow_mut().settings.private_mode = check.is_active()
    });
    content.append(&private);
    let tor = gtk::Label::builder()
        .label("Tor ainda não está disponível. O tráfego não é roteado pelo Tor.")
        .xalign(0.0)
        .wrap(true)
        .build();
    tor.add_css_class("dim-label");
    content.append(&tor);
    window.set_child(Some(&content));
    window.present();
}

fn harden_settings(view: &WebView) {
    if let Some(settings) = WebViewExt::settings(view) {
        settings.set_allow_file_access_from_file_urls(false);
        settings.set_allow_universal_access_from_file_urls(false);
        settings.set_javascript_can_open_windows_automatically(false);
        settings.set_enable_developer_extras(false);
    }
}

fn connect_security_handlers(view: &WebView, ctx: &TabCtx) {
    let policy_ui = ctx.ui.clone();
    view.connect_decide_policy(move |_, decision, kind| {
        match kind {
            PolicyDecisionType::NavigationAction => match navigation_uri(decision) {
                Some(uri) if validate_navigation_url(&uri).is_ok() => decision.use_(),
                Some(uri) => {
                    decision.ignore();
                    policy_ui.set_status(&format!(
                        "Navegação bloqueada (só http/https): {}",
                        shorten(&uri, 80)
                    ));
                }
                None => {
                    decision.ignore();
                    policy_ui.set_status("Navegação bloqueada: endereço não identificado.");
                }
            },
            PolicyDecisionType::Response => {
                if response_displayable(decision) {
                    decision.use_();
                } else {
                    decision.ignore();
                    policy_ui.set_status(
                        "Conteúdo bloqueado: tipo não exibível (downloads não estão implementados).",
                    );
                }
            }
            _ => {
                decision.ignore();
                policy_ui.set_status("Ação não suportada: bloqueada.");
            }
        }
        true
    });

    let permission_ui = ctx.ui.clone();
    view.connect_permission_request(move |_, request| {
        request.deny();
        permission_ui.set_status("Pedido de permissão negado (não há fluxo de consentimento).");
        true
    });

    // Novas janelas: só viram aba se foram um clique da pessoa e a URL for
    // http/https. Qualquer outra tentativa continua bloqueada.
    let create_ctx = ctx.clone();
    view.connect_create(move |_, action| {
        #[allow(unused_mut)]
        let mut action = action.clone();
        let uri = action
            .request()
            .and_then(|request| request.uri())
            .map(|uri| uri.to_string());
        let user_gesture = action.is_user_gesture();
        match uri {
            Some(uri) if user_gesture && validate_navigation_url(&uri).is_ok() => {
                if add_tab(&create_ctx, Some(uri.as_str())) {
                    create_ctx.ui.set_status("Aberto em nova aba.");
                }
            }
            _ => create_ctx
                .ui
                .set_status("Nova janela bloqueada (sem clique seu ou endereço não permitido)."),
        }
        None
    });
}

fn connect_status_handlers(
    view: &WebView,
    notebook: &gtk::Notebook,
    state: &Rc<RefCell<BrowserSession>>,
    ui: &Ui,
    window: &gtk::ApplicationWindow,
    tab_label: &gtk::Label,
) {
    let failed = Rc::new(Cell::new(false));
    let failed_load = failed.clone();
    let load_ui = ui.clone();
    let load_state = state.clone();
    let weak_notebook = notebook.downgrade();
    view.connect_load_changed(move |view, event| {
        match event {
            LoadEvent::Started => {
                failed_load.set(false);
                if weak_notebook
                    .upgrade()
                    .is_some_and(|n| n.page_num(view) == n.current_page())
                {
                    load_ui.set_status("Carregando…");
                }
            }
            LoadEvent::Finished if !failed_load.get() => {
                let uri = view.uri().unwrap_or_default();
                if let Some(notebook) = weak_notebook.upgrade() {
                    if let Some(page) = notebook.page_num(view) {
                        let mut state = load_state.borrow_mut();
                        state.set_tab_url(page as usize, &uri);
                        if !state.settings.private_mode {
                            state.add_history(&uri);
                        }
                    }
                    if notebook.page_num(view) == notebook.current_page() {
                        load_ui.set_status("Pronto.");
                    }
                }
            }
            _ => {}
        }
        if weak_notebook
            .upgrade()
            .is_some_and(|n| n.page_num(view) == n.current_page())
        {
            load_ui.refresh(view);
        }
    });
    let tls_ui = ui.clone();
    let tls_failed = failed.clone();
    view.connect_load_failed_with_tls_errors(move |_, _, _, _| {
        tls_failed.set(true);
        tls_ui.set_status("Conexão bloqueada: o certificado TLS não pôde ser validado.");
        true
    });
    let error_ui = ui.clone();
    view.connect_load_failed(move |_, _, _, error| {
        failed.set(true);
        error_ui.set_status(&format!("Falha ao carregar: {}", error.message()));
        false
    });
    let crash_ui = ui.clone();
    view.connect_web_process_terminated(move |_, _| {
        crash_ui.set_status("O processo da página terminou inesperadamente.")
    });
    let uri_ui = ui.clone();
    let uri_state = state.clone();
    let weak_notebook = notebook.downgrade();
    view.connect_uri_notify(move |view| {
        if let (Some(uri), Some(notebook)) = (view.uri(), weak_notebook.upgrade()) {
            if let Some(page) = notebook.page_num(view) {
                uri_state.borrow_mut().set_tab_url(page as usize, &uri);
            }
            if notebook.page_num(view) == notebook.current_page() {
                uri_ui.entry.set_text(&uri);
                uri_ui.refresh(view);
            }
        }
    });
    let progress_ui = ui.clone();
    let weak_notebook = notebook.downgrade();
    view.connect_estimated_load_progress_notify(move |view| {
        if weak_notebook
            .upgrade()
            .is_some_and(|n| n.page_num(view) == n.current_page())
        {
            progress_ui.refresh(view);
        }
    });
    let loading_ui = ui.clone();
    let weak_notebook = notebook.downgrade();
    view.connect_is_loading_notify(move |view| {
        if weak_notebook
            .upgrade()
            .is_some_and(|n| n.page_num(view) == n.current_page())
        {
            loading_ui.refresh(view);
        }
    });
    let title_state = state.clone();
    let weak_notebook = notebook.downgrade();
    let weak_window = window.downgrade();
    let tab_label = tab_label.clone();
    view.connect_title_notify(move |view| {
        let Some(notebook) = weak_notebook.upgrade() else {
            return;
        };
        let Some(page) = notebook.page_num(view) else {
            return;
        };
        if let Some(title) = view.title() {
            title_state
                .borrow_mut()
                .set_tab_title(page as usize, &title);
            tab_label.set_text(&title);
        }
        if notebook.current_page() == Some(page) {
            if let Some(window) = weak_window.upgrade() {
                let title = view
                    .title()
                    .map(|t| t.to_string())
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| "OpenDoor".into());
                window.set_title(Some(&format!("{title} — OpenDoor")));
            }
        }
    });
}

/// Endereço que uma navegação quer abrir, se o WebKit o informou.
fn navigation_uri(decision: &PolicyDecision) -> Option<String> {
    decision
        .downcast_ref::<NavigationPolicyDecision>()
        .and_then(|n| n.navigation_action())
        .and_then(|a| a.request())
        .and_then(|r| r.uri())
        .map(|uri| uri.to_string())
}

fn response_displayable(decision: &PolicyDecision) -> bool {
    decision
        .downcast_ref::<ResponsePolicyDecision>()
        .is_some_and(|response| response.is_mime_type_supported())
}

/// Corta textos longos para caber na barra de status.
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        let mut short: String = text.chars().take(max).collect();
        short.push('…');
        short
    } else {
        text.to_string()
    }
}
