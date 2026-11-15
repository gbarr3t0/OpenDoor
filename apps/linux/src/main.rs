//! Protótipo Linux do OpenDoor. Experimental e não auditado.
//! As sessões são efêmeras; TLS inválido, esquemas não HTTP(S), permissões e pop-ups são bloqueados.

mod browser_state;
mod menu;
mod usage;

use std::{cell::{Cell, RefCell}, rc::Rc};

use browser_state::BrowserSession;
use opendoor_core::{resolve_address_bar_input, validate_navigation_url};
use webkit6::gtk::{self, glib, pango};
use webkit6::prelude::*;
use webkit6::{LoadEvent, NavigationPolicyDecision, NetworkSession, PolicyDecision, PolicyDecisionType, ResponsePolicyDecision, WebView};

const APP_ID: &str = "io.github.gbarr3t0.OpenDoor";
const HOME_URL: &str = "https://duckduckgo.com/";
const HINT: &str = "Digite um endereço ou termo para pesquisar. A pesquisa abre o DuckDuckGo.";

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
    fn set_status(&self, message: &str) { self.status.set_text(message); }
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
    if let Some(settings) = gtk::Settings::default() { settings.set_gtk_application_prefer_dark_theme(true); }
    let window = gtk::ApplicationWindow::builder().application(app).title("OpenDoor").default_width(1000).default_height(700).build();
    let network = NetworkSession::new_ephemeral();
    let state = Rc::new(RefCell::new(BrowserSession::new()));
    let notebook = gtk::Notebook::new();
    notebook.set_scrollable(true);
    notebook.set_show_border(false);
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    let back = gtk::Button::from_icon_name("go-previous-symbolic"); back.set_tooltip_text(Some("Voltar"));
    let forward = gtk::Button::from_icon_name("go-next-symbolic"); forward.set_tooltip_text(Some("Avançar"));
    let reload = gtk::Button::from_icon_name("view-refresh-symbolic"); reload.set_tooltip_text(Some("Recarregar"));
    let stop = gtk::Button::from_icon_name("process-stop-symbolic"); stop.set_tooltip_text(Some("Parar carregamento"));
    let new_tab = gtk::Button::with_label("+"); new_tab.set_tooltip_text(Some("Nova aba"));
    let entry = gtk::Entry::builder().hexpand(true).placeholder_text("Endereço ou pesquisa").input_purpose(gtk::InputPurpose::Url).tooltip_text("Pesquisas são enviadas ao DuckDuckGo").build();
    let history_button = gtk::Button::with_label("Histórico");
    let bookmarks_button = gtk::Button::with_label("Favoritos");
    let bookmark_button = gtk::Button::with_label("☆"); bookmark_button.set_tooltip_text(Some("Adicionar favorito"));
    let settings_button = gtk::Button::with_label("Configurações");
    let menu_button = menu::build_menu_button(&window);
    let progress = gtk::ProgressBar::new(); progress.set_visible(false);
    let status = gtk::Label::builder().label(HINT).xalign(0.0).ellipsize(pango::EllipsizeMode::End).margin_start(8).margin_end(8).margin_top(4).margin_bottom(4).build();
    let ui = Ui { entry: entry.clone(), back: back.clone(), forward: forward.clone(), reload: reload.clone(), stop: stop.clone(), progress, status };
    for button in [&back, &forward, &reload, &stop, &new_tab, &history_button, &bookmarks_button, &bookmark_button, &settings_button] { button.add_css_class("flat"); }

    let toolbar = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(4).margin_start(6).margin_end(6).margin_top(6).margin_bottom(6).build();
    for button in [&back, &forward, &reload, &stop] { toolbar.append(button); }
    for widget in [&entry.clone().upcast::<gtk::Widget>(), &new_tab.clone().upcast(), &history_button.clone().upcast(), &bookmarks_button.clone().upcast(), &bookmark_button.clone().upcast(), &settings_button.clone().upcast(), &menu_button.clone().upcast()] { toolbar.append(widget); }
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&toolbar); root.append(&ui.progress); root.append(&notebook); root.append(&ui.status); window.set_child(Some(&root));

    add_tab(&notebook, &network, &state, &ui, &window, HOME_URL);
    connect_controls(&notebook, &network, &state, &ui, &window, &new_tab, &history_button, &bookmarks_button, &bookmark_button, &settings_button);
    let state_switch = state.clone(); let ui_switch = ui.clone(); let window_weak = window.downgrade();
    notebook.connect_switch_page(move |notebook, _page, page_num| {
        state_switch.borrow_mut().activate_tab(page_num as usize);
        if let Some(view) = current_view(notebook) {
            ui_switch.entry.set_text(&view.uri().unwrap_or_default()); ui_switch.refresh(&view);
            let title = view.title().unwrap_or_else(|| "OpenDoor".into());
            if let Some(window) = window_weak.upgrade() { window.set_title(Some(&format!("{title} — OpenDoor"))); }
        }
    });
    window.present(); entry.grab_focus();
}

fn current_view(notebook: &gtk::Notebook) -> Option<WebView> {
    let page = notebook.current_page()?;
    notebook.nth_page(Some(page))?.downcast::<WebView>().ok()
}

fn add_tab(notebook: &gtk::Notebook, network: &NetworkSession, state: &Rc<RefCell<BrowserSession>>, ui: &Ui, window: &gtk::ApplicationWindow, url: &str) {
    if state.borrow().tabs.len() >= BrowserSession::MAX_TABS { ui.set_status("Limite de 8 abas atingido."); return; }
    let id = state.borrow_mut().add_tab(url).expect("limite conferido");
    let view = WebView::builder().network_session(network).hexpand(true).vexpand(true).build();
    harden_settings(&view);
    let title = gtk::Label::new(Some(&format!("Aba {id}")));
    let close = gtk::Button::with_label("×"); close.set_tooltip_text(Some("Fechar aba")); close.add_css_class("flat");
    let label = gtk::Box::new(gtk::Orientation::Horizontal, 4); label.append(&title); label.append(&close);
    let page = notebook.append_page(&view, Some(&label)); notebook.set_current_page(Some(page));
    connect_security_handlers(&view, ui);
    connect_status_handlers(&view, notebook, state, ui, window, &title);
    let notebook_weak = notebook.downgrade(); let state_close = state.clone(); let network_close = network.clone(); let ui_close = ui.clone(); let window_weak = window.downgrade();
    close.connect_clicked(move |_| {
        let Some(notebook) = notebook_weak.upgrade() else { return };
        let Some(page) = notebook.page_num(&view) else { return };
        state_close.borrow_mut().close_tab(page as usize);
        notebook.remove_page(Some(page));
        if notebook.n_pages() == 0 {
            if let Some(window) = window_weak.upgrade() { add_tab(&notebook, &network_close, &state_close, &ui_close, &window, HOME_URL); }
        } else {
            let active = notebook.current_page().unwrap_or(0) as usize; state_close.borrow_mut().activate_tab(active);
            if let Some(view) = current_view(&notebook) { ui_close.entry.set_text(&view.uri().unwrap_or_default()); ui_close.refresh(&view); }
        }
    });
    view.load_uri(url); ui.entry.set_text(url); ui.refresh(&view);
}

fn connect_controls(notebook: &gtk::Notebook, network: &NetworkSession, state: &Rc<RefCell<BrowserSession>>, ui: &Ui, window: &gtk::ApplicationWindow, new_tab: &gtk::Button, history_button: &gtk::Button, bookmarks_button: &gtk::Button, bookmark_button: &gtk::Button, settings_button: &gtk::Button) {
    let weak = notebook.downgrade(); let network_new = network.clone(); let state_new = state.clone(); let ui_new = ui.clone(); let window_weak = window.downgrade();
    new_tab.connect_clicked(move |_| { if let (Some(notebook), Some(window)) = (weak.upgrade(), window_weak.upgrade()) { add_tab(&notebook, &network_new, &state_new, &ui_new, &window, HOME_URL); } });

    let weak = notebook.downgrade(); let ui_back = ui.clone(); ui.back.connect_clicked(move |_| { if let Some(view) = weak.upgrade().as_ref().and_then(current_view) { view.go_back(); ui_back.refresh(&view); } });
    let weak = notebook.downgrade(); let ui_forward = ui.clone(); ui.forward.connect_clicked(move |_| { if let Some(view) = weak.upgrade().as_ref().and_then(current_view) { view.go_forward(); ui_forward.refresh(&view); } });
    let weak = notebook.downgrade(); ui.reload.connect_clicked(move |_| { if let Some(view) = weak.upgrade().as_ref().and_then(current_view) { view.reload(); } });
    let weak = notebook.downgrade(); ui.stop.connect_clicked(move |_| { if let Some(view) = weak.upgrade().as_ref().and_then(current_view) { view.stop_loading(); } });

    let weak = notebook.downgrade(); let ui_entry = ui.clone(); let state_entry = state.clone();
    ui.entry.connect_activate(move |entry| {
        let Some(notebook) = weak.upgrade() else { return }; let Some(view) = current_view(&notebook) else { return }; let input = entry.text();
        match resolve_address_bar_input(input.as_str()) {
            Ok(url) => { ui_entry.set_status("Carregando…"); view.load_uri(url.as_str()); }
            Err(opendoor_core::NavigationError::NotAnAddress) => {
                let provider = state_entry.borrow().settings.search_provider;
                match provider.build_query_url(input.as_str()) { Ok(url) => { ui_entry.set_status(&format!("Pesquisando com {}…", provider.label())); view.load_uri(&url); }, Err(error) => ui_entry.set_status(&error.to_string()) }
            }
            Err(error) => ui_entry.set_status(&error.to_string()),
        }
    });

    let weak = notebook.downgrade(); let parent_weak = window.downgrade(); let history_state = state.clone(); let history_ui = ui.clone();
    history_button.connect_clicked(move |_| { let (Some(notebook), Some(parent)) = (weak.upgrade(), parent_weak.upgrade()) else { return }; let entries = history_state.borrow().history.iter().map(|url| (url.clone(), url.clone())).collect(); show_entries(&parent, "Histórico (sessão atual)", entries, &notebook, &history_ui); });
    let weak = notebook.downgrade(); let parent_weak = window.downgrade(); let bookmarks_state = state.clone(); let bookmarks_ui = ui.clone();
    bookmarks_button.connect_clicked(move |_| { let (Some(notebook), Some(parent)) = (weak.upgrade(), parent_weak.upgrade()) else { return }; let entries = bookmarks_state.borrow().bookmarks.iter().map(|item| (item.title.clone(), item.url.clone())).collect(); show_entries(&parent, "Favoritos", entries, &notebook, &bookmarks_ui); });
    let weak = notebook.downgrade(); let bookmark_state = state.clone(); let bookmark_ui = ui.clone();
    bookmark_button.connect_clicked(move |_| { let Some(view) = weak.upgrade().as_ref().and_then(current_view) else { return }; let Some(url) = view.uri() else { return }; let title = view.title().map(|s| s.to_string()).unwrap_or_else(|| url.to_string()); if bookmark_state.borrow_mut().add_bookmark(&title, &url) { bookmark_ui.set_status("Favorito adicionado."); } else { bookmark_ui.set_status("Este endereço já está nos favoritos."); } });
    let weak = notebook.downgrade(); let parent_weak = window.downgrade(); let settings_state = state.clone();
    settings_button.connect_clicked(move |_| { if let (Some(notebook), Some(parent)) = (weak.upgrade(), parent_weak.upgrade()) { show_settings(&parent, &notebook, &settings_state); } });
}

fn show_entries(parent: &gtk::ApplicationWindow, title: &str, entries: Vec<(String, String)>, notebook: &gtk::Notebook, ui: &Ui) {
    let window = gtk::Window::builder().title(title).transient_for(parent).default_width(520).default_height(420).build();
    let list = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).margin_start(12).margin_end(12).margin_top(12).margin_bottom(12).build();
    if entries.is_empty() { list.append(&gtk::Label::new(Some("Nada por aqui ainda."))); }
    for (label, url) in entries {
        let button = gtk::Button::with_label(&format!("{label}\n{url}")); button.set_halign(gtk::Align::Fill); button.add_css_class("flat");
        let notebook_weak = notebook.downgrade(); let window_weak = window.downgrade(); let ui = ui.clone();
        button.connect_clicked(move |_| { if let Some(notebook) = notebook_weak.upgrade() { if let Some(view) = current_view(&notebook) { view.load_uri(&url); ui.set_status("Carregando…"); } } if let Some(window) = window_weak.upgrade() { window.close(); } });
        list.append(&button);
    }
    let scroll = gtk::ScrolledWindow::builder().child(&list).vexpand(true).build(); window.set_child(Some(&scroll)); window.present();
}

fn show_settings(parent: &gtk::ApplicationWindow, notebook: &gtk::Notebook, state: &Rc<RefCell<BrowserSession>>) {
    let window = gtk::Window::builder().title("Configurações").transient_for(parent).default_width(460).build();
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_start(16).margin_end(16).margin_top(16).margin_bottom(16).build();
    content.append(&gtk::Label::builder().label(format!("Pesquisa: {}", state.borrow().settings.search_provider.label())).xalign(0.0).wrap(true).build());
    let javascript = gtk::CheckButton::with_label("Permitir JavaScript"); javascript.set_active(state.borrow().settings.javascript_enabled);
    let weak = notebook.downgrade(); let js_state = state.clone();
    javascript.connect_toggled(move |check| { let enabled = check.is_active(); js_state.borrow_mut().settings.javascript_enabled = enabled; if let Some(notebook) = weak.upgrade() { for index in 0..notebook.n_pages() { if let Some(view) = notebook.nth_page(Some(index)).and_then(|page| page.downcast::<WebView>().ok()) { if let Some(settings) = WebViewExt::settings(&view) { settings.set_enable_javascript(enabled); } } } } }); content.append(&javascript);
    let private = gtk::CheckButton::with_label("Não registrar histórico nesta sessão"); private.set_active(state.borrow().settings.private_mode); let private_state = state.clone(); private.connect_toggled(move |check| private_state.borrow_mut().settings.private_mode = check.is_active()); content.append(&private);
    let tor = gtk::Label::builder().label("Tor ainda não está disponível. O tráfego desta janela não passa pelo Tor. Não use esta versão para navegação Tor.").xalign(0.0).wrap(true).build(); tor.add_css_class("dim-label"); content.append(&tor);
    window.set_child(Some(&content)); window.present();
}

fn harden_settings(view: &WebView) {
    if let Some(settings) = WebViewExt::settings(view) { settings.set_allow_file_access_from_file_urls(false); settings.set_allow_universal_access_from_file_urls(false); settings.set_javascript_can_open_windows_automatically(false); settings.set_enable_developer_extras(false); }
}

fn connect_security_handlers(view: &WebView, ui: &Ui) {
    let policy_ui = ui.clone(); view.connect_decide_policy(move |_, decision, kind| { match kind { PolicyDecisionType::NavigationAction => { if navigation_allowed(decision) { decision.use_(); } else { decision.ignore(); policy_ui.set_status("Navegação bloqueada: só http:// e https:// são permitidos."); } }, PolicyDecisionType::Response => { if response_displayable(decision) { decision.use_(); } else { decision.ignore(); policy_ui.set_status("Conteúdo bloqueado: tipo não exibível (downloads não estão implementados)."); } }, _ => { decision.ignore(); policy_ui.set_status("Ação não suportada: bloqueada."); } } true });
    let permission_ui = ui.clone(); view.connect_permission_request(move |_, request| { request.deny(); permission_ui.set_status("Pedido de permissão negado (não há fluxo de consentimento)."); true });
    let popup_ui = ui.clone(); view.connect_create(move |_, _| { popup_ui.set_status("Nova janela bloqueada."); None });
}

fn connect_status_handlers(view: &WebView, notebook: &gtk::Notebook, state: &Rc<RefCell<BrowserSession>>, ui: &Ui, window: &gtk::ApplicationWindow, tab_title: &gtk::Label) {
    let failed = Rc::new(Cell::new(false)); let failed_load = failed.clone(); let load_ui = ui.clone(); let load_state = state.clone(); let notebook_weak = notebook.downgrade();
    view.connect_load_changed(move |view, event| {
        match event {
            LoadEvent::Started => { failed_load.set(false); if notebook_weak.upgrade().is_some_and(|n| n.page_num(view) == n.current_page()) { load_ui.set_status("Carregando…"); } }
            LoadEvent::Finished if !failed_load.get() => {
                let uri = view.uri().unwrap_or_default();
                if let Some(notebook) = notebook_weak.upgrade() { if let Some(page) = notebook.page_num(view) { let mut state = load_state.borrow_mut(); state.set_tab_url(page as usize, &uri); if !state.settings.private_mode { state.add_history(&uri); } } if notebook.page_num(view) == notebook.current_page() { load_ui.set_status("Pronto."); } }
            }
            _ => {}
        }
        if notebook_weak.upgrade().is_some_and(|n| n.page_num(view) == n.current_page()) { load_ui.refresh(view); }
    });
    let tls_ui = ui.clone(); let failed_tls = failed.clone(); view.connect_load_failed_with_tls_errors(move |_, _, _, _| { failed_tls.set(true); tls_ui.set_status("Conexão bloqueada: o certificado TLS não pôde ser validado."); true });
    let failed_ui = ui.clone(); view.connect_load_failed(move |_, _, _, error| { failed.set(true); failed_ui.set_status(&format!("Falha ao carregar: {}", error.message())); false });
    let crash_ui = ui.clone(); view.connect_web_process_terminated(move |_, _| crash_ui.set_status("O processo da página terminou inesperadamente."));
    let uri_ui = ui.clone(); let uri_state = state.clone(); let notebook_weak = notebook.downgrade();
    view.connect_uri_notify(move |view| { if let (Some(uri), Some(notebook)) = (view.uri(), notebook_weak.upgrade()) { if let Some(page) = notebook.page_num(view) { uri_state.borrow_mut().set_tab_url(page as usize, &uri); } if notebook.page_num(view) == notebook.current_page() { uri_ui.entry.set_text(&uri); uri_ui.refresh(view); } } });
    let progress_ui = ui.clone(); let notebook_weak = notebook.downgrade(); view.connect_estimated_load_progress_notify(move |view| { if notebook_weak.upgrade().is_some_and(|n| n.page_num(view) == n.current_page()) { progress_ui.refresh(view); } });
    let loading_ui = ui.clone(); let notebook_weak = notebook.downgrade(); view.connect_is_loading_notify(move |view| { if notebook_weak.upgrade().is_some_and(|n| n.page_num(view) == n.current_page()) { loading_ui.refresh(view); } });
    let title_state = state.clone(); let notebook_weak = notebook.downgrade(); let window_weak = window.downgrade(); let tab_title = tab_title.clone();
    view.connect_title_notify(move |view| { let Some(notebook) = notebook_weak.upgrade() else { return }; let Some(page) = notebook.page_num(view) else { return }; if let Some(title) = view.title() { title_state.borrow_mut().set_tab_title(page as usize, &title); tab_title.set_text(&title); } if notebook.current_page() == Some(page) { if let Some(window) = window_weak.upgrade() { let title = view.title().map(|t| t.to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| "OpenDoor".into()); window.set_title(Some(&format!("{title} — OpenDoor"))); } } });
}

fn navigation_allowed(decision: &PolicyDecision) -> bool {
    decision.downcast_ref::<NavigationPolicyDecision>().and_then(|n| n.navigation_action()).and_then(|a| a.request()).and_then(|r| r.uri()).is_some_and(|uri| validate_navigation_url(&uri).is_ok())
}
fn response_displayable(decision: &PolicyDecision) -> bool { decision.downcast_ref::<ResponsePolicyDecision>().is_some_and(|r| r.is_mime_type_supported()) }
