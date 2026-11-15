//! Menu principal (botão de três traços) e as janelas que ele abre.

use webkit6::gtk::{self, glib};
use webkit6::prelude::*;

use crate::usage::{format_kib, Sampler};

/// Lema provisório do projeto.
pub const MOTTO: &str = "Uma porta aberta para a internet.";

pub fn build_menu_button(window: &gtk::ApplicationWindow) -> gtk::MenuButton {
    let popover = gtk::Popover::new();

    let items = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .margin_start(6)
        .margin_end(6)
        .margin_top(6)
        .margin_bottom(6)
        .build();

    let usage_item = menu_item("Uso de recursos…");
    let settings_item = menu_item("Configurações…");
    let about_item = menu_item("Sobre o OpenDoor…");
    items.append(&usage_item);
    items.append(&settings_item);
    items.append(&about_item);
    popover.set_child(Some(&items));

    let parent = window.downgrade();
    let popover_weak = popover.downgrade();
    usage_item.connect_clicked(move |_| {
        if let Some(popover) = popover_weak.upgrade() {
            popover.popdown();
        }
        if let Some(parent) = parent.upgrade() {
            show_usage_window(&parent);
        }
    });

    let parent = window.downgrade();
    let popover_weak = popover.downgrade();
    settings_item.connect_clicked(move |_| {
        if let Some(popover) = popover_weak.upgrade() {
            popover.popdown();
        }
        if let Some(parent) = parent.upgrade() {
            show_settings_window(&parent);
        }
    });

    let parent = window.downgrade();
    let popover_weak = popover.downgrade();
    about_item.connect_clicked(move |_| {
        if let Some(popover) = popover_weak.upgrade() {
            popover.popdown();
        }
        if let Some(parent) = parent.upgrade() {
            show_about_window(&parent);
        }
    });

    gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Menu")
        .popover(&popover)
        .build()
}

fn menu_item(label: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("flat");
    button
}

fn value_label() -> gtk::Label {
    gtk::Label::builder().xalign(0.0).build()
}

fn content_box() -> gtk::Box {
    gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_start(16)
        .margin_end(16)
        .margin_top(16)
        .margin_bottom(16)
        .build()
}

fn show_settings_window(parent: &gtk::ApplicationWindow) {
    let window = gtk::Window::builder()
        .title("Configurações")
        .transient_for(parent)
        .default_width(420)
        .default_height(260)
        .build();

    let content = content_box();
    let title = gtk::Label::new(Some("Configurações locais"));
    title.add_css_class("heading");

    let search_opt = gtk::CheckButton::with_label("Usar busca pública do DuckDuckGo sem login");
    let strict_opt = gtk::CheckButton::with_label("Modo de segurança estrita");
    let eggs_opt = gtk::CheckButton::with_label("Permitir easter eggs no campo de endereço");

    search_opt.set_active(true);
    strict_opt.set_active(true);
    eggs_opt.set_active(true);

    let note = gtk::Label::builder()
        .wrap(true)
        .max_width_chars(46)
        .xalign(0.0)
        .label(
            "Estas opções ficam no próprio aparelho e não enviam dados para um backend. \
             Para uma busca de internet real, o app usa a URL pública do DuckDuckGo. \
             Nenhuma chave, login ou API paga é exigida.",
        )
        .build();
    note.add_css_class("dim-label");

    content.append(&title);
    content.append(&search_opt);
    content.append(&strict_opt);
    content.append(&eggs_opt);
    content.append(&note);
    window.set_child(Some(&content));
    window.present();
}

fn show_usage_window(parent: &gtk::ApplicationWindow) {
    let window = gtk::Window::builder()
        .title("Uso de recursos")
        .transient_for(parent)
        .default_width(440)
        .build();

    let processes = value_label();
    let ram = value_label();
    let cpu = value_label();
    let gpu = value_label();

    let note = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .max_width_chars(52)
        .label(
            "Medido só no próprio navegador (processo principal e subprocessos do \
             WebKitGTK), localmente, sem enviar nada. A memória soma o RSS de cada \
             processo e pode superestimar por páginas compartilhadas. Na CPU, 100% \
             é um núcleo inteiro. A GPU é o uso do sistema todo, quando o kernel o \
             expõe.",
        )
        .build();
    note.add_css_class("dim-label");

    let content = content_box();
    content.append(&processes);
    content.append(&ram);
    content.append(&cpu);
    content.append(&gpu);
    content.append(&note);
    window.set_child(Some(&content));

    let mut sampler = Sampler::new();
    let weak = window.downgrade();
    let mut tick = move || {
        let Some(window) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if !window.is_visible() {
            return glib::ControlFlow::Break;
        }

        let usage = sampler.sample();
        processes.set_text(&format!("Processos: {}", usage.processes));
        ram.set_text(&format!(
            "Memória (RSS somado): {}",
            format_kib(usage.rss_kib)
        ));
        match usage.cpu_percent {
            Some(percent) => cpu.set_text(&format!("CPU: {percent:.0}% (100% = um núcleo)")),
            None => cpu.set_text("CPU: medindo…"),
        }
        match usage.gpu_percent {
            Some(percent) => gpu.set_text(&format!("GPU (sistema inteiro): {percent}%")),
            None => gpu.set_text("GPU: indisponível (o kernel não expõe o uso aqui)"),
        }
        glib::ControlFlow::Continue
    };

    window.present();
    let _ = tick();
    let _ = glib::timeout_add_seconds_local(2, tick);
}

fn show_about_window(parent: &gtk::ApplicationWindow) {
    let window = gtk::Window::builder()
        .title("Sobre o OpenDoor")
        .transient_for(parent)
        .default_width(380)
        .build();

    let title = gtk::Label::new(None);
    title.set_markup("<span size='xx-large' weight='bold'>OpenDoor</span>");

    let version = gtk::Label::new(Some(&format!("Versão {}", env!("CARGO_PKG_VERSION"))));
    let motto = gtk::Label::new(Some(MOTTO));

    let notice = gtk::Label::builder()
        .wrap(true)
        .max_width_chars(46)
        .justify(gtk::Justification::Center)
        .label(
            "Protótipo experimental e não auditado. Não use para tarefas sensíveis.\n\n\
             O código do OpenDoor não inclui telemetria. O comportamento de rede do \
             motor WebKitGTK ainda não foi auditado por nós.\n\n\
             Licença: ainda não definida.",
        )
        .build();
    notice.add_css_class("dim-label");

    let content = content_box();
    content.set_spacing(10);
    content.append(&title);
    content.append(&version);
    content.append(&motto);
    content.append(&notice);
    window.set_child(Some(&content));
    window.present();
}

