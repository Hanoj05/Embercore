//! Embercore: Taskmanager für GNOME. Apps statt Prozesse, Zurückspulen, dazu Kühlung und Licht.

mod cooling;
mod cooling_view;
mod draw;
mod light;
mod light_view;
mod metric;
mod model;
#[cfg(feature = "pruefung")]
mod pruefung;
mod sample;
mod table;
mod verdict;
mod window;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use sample::{Catalog, Ident, Sampler};
use std::sync::Arc;
use std::time::Duration;

/// shortcut: wird nur beim Start gelesen, neu installierte Apps bekommen Name und Symbol erst beim nächsten Start
fn catalog() -> Catalog {
    let mut catalog = Catalog::new();
    let apps: Vec<_> = gio::AppInfo::all().into_iter().filter_map(|app| {
        let id = app.id()?.trim_end_matches(".desktop").to_lowercase();
        let icon = app.icon().and_then(|i| IconExt::to_string(&i)).map(Into::into);
        Some((id, Arc::new(Ident { name: app.display_name().into(), icon, guarded: false })))
    }).collect();
    for (id, ident) in &apps {
        catalog.insert(id.clone(), ident.clone());
        if let Some(number) = ident.icon.as_ref().and_then(|i| i.strip_prefix("steam_icon_")) {
            catalog.insert(format!("steam:{number}"), ident.clone());
        }
    }
    // Danach die Kurzformen, die genauen Kennungen haben Vorrang
    for (id, ident) in &apps {
        for short in [id.split_once('-').map(|p| p.1), id.rsplit_once('.').map(|p| p.1)].into_iter().flatten() {
            catalog.entry(short.to_string()).or_insert_with(|| ident.clone());
        }
    }
    catalog
}

fn measure(ui: std::rc::Rc<window::Ui>) {
    let catalog = catalog();
    glib::spawn_future_local(async move {
        let mut sampler = gio::spawn_blocking(move || Sampler::new(catalog)).await.expect("measuring does not start");
        glib::timeout_future(Duration::from_millis(300)).await;
        while ui.window.application().is_some() {
            let (snap, back) = gio::spawn_blocking(move || (sampler.sample(), sampler)).await.expect("measuring was cancelled");
            sampler = back;
            ui.push(snap);
            glib::timeout_future(Duration::from_secs(1)).await;
        }
    });
}

fn watch_cooling(ui: std::rc::Rc<window::Ui>) {
    glib::spawn_future_local(async move {
        let mut client = cooling::Client::new();
        while ui.window.application().is_some() {
            if !ui.window.is_suspended() {
                let (state, back) = gio::spawn_blocking(move || (client.read(), client)).await.expect("cooling was cancelled");
                client = back;
                ui.show_cooling(&state);
            }
            glib::timeout_future(Duration::from_secs(2)).await;
        }
    });
}

fn main() -> glib::ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--light") {
        return light::restore().map_or_else(|fault| {
            eprintln!("Lights not restored: {fault:?}");
            glib::ExitCode::FAILURE
        }, |_| glib::ExitCode::SUCCESS);
    }
    let app = adw::Application::builder().application_id("de.aislop.Embercore").build();
    app.connect_startup(|_| {
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let css = gtk::CssProvider::new();
        css.load_from_string(include_str!("style.css"));
        let display = gdk::Display::default().expect("no display");
        gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    });
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() { return window.present() }
        let ui = window::Ui::new(app);
        ui.window.present();
        #[cfg(feature = "pruefung")]
        if pruefung::start(&ui) { return }
        watch_cooling(ui.clone());
        measure(ui);
    });
    app.run()
}
