#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod components;
mod format;
mod i18n;
mod icons;
mod prefs;
mod state;

use std::sync::Arc;
use std::time::Duration;

use dioxus::desktop::tao::window::Icon as WindowIcon;
use dioxus::desktop::trayicon::{Icon as TrayIcon, TrayIconBuilder};
use dioxus::desktop::{
    icon_from_memory, use_tray_menu_event_handler, use_wry_event_handler, Config, WindowBuilder,
    WindowCloseBehaviour,
};
use dioxus::prelude::*;
use dioxus::LaunchBuilder;
use majra_app::{platform, AppEvent, AppService};
use majra_core::DownloadStatus;

use crate::components::{
    AddDownloadDialog, DetailsPanel, DownloadTable, SettingsDialog, Sidebar, StatusBar, TitleBar,
    Toasts, Toolbar, UpdateDialog,
};
use crate::state::{show_main_window, SaveTicket, Ui};

/// Same WebView2 flags the 2.0.4 Tauri config passed to keep the shell light.
const WINDOW_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu --disable-background-networking --disable-sync --no-first-run";

/// Bubble-free window shortcuts. Dioxus/WebView focus can sit on `<body>`, where an
/// rsx `onkeydown` on the root would never fire, so one capture listener forwards keys
/// to Rust and only suppresses the browser defaults Majra actually owns.
const KEY_RELAY_JS: &str = r#"
const handler = (event) => {
  const target = event.target;
  const tag = target && target.tagName ? String(target.tagName).toUpperCase() : '';
  const typing = !!target && (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target.isContentEditable === true);
  const interactive = typing || tag === 'BUTTON' || tag === 'A';
  const key = typeof event.key === 'string' ? event.key : '';
  const lower = key.toLowerCase();
  const mod = event.ctrlKey || event.metaKey;
  if (mod && (lower === 'n' || lower === 'f' || lower === 's' || key === ',')) {
    event.preventDefault();
  } else if (key === 'Escape') {
    event.preventDefault();
  } else if (!interactive && (key === 'Delete' || key === 'Enter' || key === ' ')) {
    event.preventDefault();
  }
  // A focused row owns Space so one press is one pause/resume, not two.
  if (key === ' ' && !interactive && target && target.closest && target.closest('.row')) {
    return;
  }
  dioxus.send({ key, ctrl: !!event.ctrlKey, meta: !!event.metaKey, typing: interactive });
};
window.addEventListener('keydown', handler, true);
await new Promise(() => {});
"#;

#[derive(serde::Deserialize)]
struct KeyMessage {
    key: String,
    ctrl: bool,
    meta: bool,
    typing: bool,
}

fn install_tray() {
    use dioxus::desktop::muda::{Menu, MenuItem};

    let menu = Menu::new();
    let new_download = MenuItem::with_id("new", "New download", true, None);
    let open = MenuItem::with_id("open", "Open Majra", true, None);
    let quit = MenuItem::with_id("quit", "Quit Majra", true, None);
    if let Err(error) = menu.append_items(&[&new_download, &open, &quit]) {
        eprintln!("majra: tray menu failed: {error}");
        return;
    }
    let icon = TrayIcon::from_rgba(
        include_bytes!("../assets/icons/tray-32.rgba").to_vec(),
        32,
        32,
    )
    .ok();
    let mut builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false);
    if let Some(icon) = icon {
        builder = builder.with_icon(icon);
    }
    // The tray lives for the whole process; a failed Shell_NotifyIcon (no explorer
    // shell) must not take the window down with it.
    match builder.build() {
        Ok(tray) => std::mem::forget(tray),
        Err(error) => eprintln!("majra: tray icon unavailable: {error}"),
    }
}

async fn handle_key(ui: Ui, save_ticket: SaveTicket, message: KeyMessage) {
    let key = message.key.as_str();
    let lower = key.to_ascii_lowercase();
    let modifier = message.ctrl || message.meta;

    if *ui.show_update.peek() {
        if key == "Escape" {
            ui.dismiss_update();
        }
        return;
    }
    if *ui.show_settings.peek() {
        if key == "Escape" {
            ui.set_show_settings(false);
        } else if modifier && lower == "s" {
            let mut ticket = save_ticket.0;
            let next = *ticket.peek() + 1;
            ticket.set(next);
        }
        return;
    }
    if *ui.show_add.peek() {
        if key == "Escape" {
            ui.close_add();
        }
        return;
    }
    if modifier && lower == "n" {
        ui.set_show_add(true);
        return;
    }
    if modifier && lower == "f" {
        let _ = document::eval("document.getElementById('majra-search')?.focus();");
        return;
    }
    if modifier && key == "," {
        ui.set_show_settings(true);
        return;
    }
    if message.typing {
        return;
    }
    let selected_id = ui.selected_id.peek().clone();
    if key == "Delete" {
        if let Some(id) = selected_id {
            if modifier {
                ui.cancel(&id, false).await;
            } else {
                ui.remove(&id, false).await;
            }
        }
    } else if key == "Enter" {
        if let Some(selected) = ui.selected() {
            if selected.status == DownloadStatus::Completed {
                ui.open_download(&selected);
            }
        }
    } else if key == " " {
        if let Some(id) = selected_id {
            ui.toggle_pause(&id).await;
        }
    } else if key == "Escape" {
        ui.close_add();
    }
}

fn main() {
    let guard = match platform::acquire_single_instance() {
        platform::Instance::Primary(guard) => guard,
        platform::Instance::Secondary => std::process::exit(0),
    };

    let service = AppService::new(env!("CARGO_PKG_VERSION"));
    let settings = service.get_settings();
    let args: Vec<String> = std::env::args().collect();
    let start_hidden =
        platform::should_start_hidden(settings.start_minimized, args.iter().cloned());
    let launched_from_link = platform::launched_from_link(args);
    if let Err(error) = platform::register_deep_link() {
        eprintln!("majra: could not register the majra:// handler: {error}");
    }

    // A second launch or `majra://open` signals the instance mutex; forward it into the
    // service's event stream so the UI brings the window to the front.
    let (wake_tx, mut wake_rx) = tokio::sync::broadcast::channel::<AppEvent>(16);
    guard.spawn_wake_listener(wake_tx);
    let relay = service.clone();
    let _ = std::thread::Builder::new()
        .name("majra-wake-relay".into())
        .spawn(move || loop {
            match wake_rx.blocking_recv() {
                Ok(event) => relay.emit(event),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        });

    let window = WindowBuilder::new()
        .with_title("Majra")
        .with_inner_size(dioxus::desktop::LogicalSize::new(1180.0, 720.0))
        .with_min_inner_size(dioxus::desktop::LogicalSize::new(900.0, 560.0))
        .with_decorations(false)
        .with_resizable(true)
        .with_visible(!start_hidden || launched_from_link);
    let icon = icon_from_memory::<WindowIcon>(include_bytes!("../assets/icons/icon.png"))
        .expect("bundled window icon");
    let custom_head = format!(
        "<title>Majra</title><link rel=\"icon\" href=\"data:,\"><style id=\"majra-style\">{}{}{}</style>",
        include_str!("../assets/fonts.css"),
        include_str!("../assets/app.css"),
        include_str!("../assets/components.css"),
    );
    let cfg = Config::new()
        .with_window(window)
        .with_icon(icon)
        .with_close_behaviour(WindowCloseBehaviour::WindowHides)
        .with_exits_when_last_window_closes(true)
        .with_tray_icon_show_window_on_click(true)
        .with_windows_browser_args(WINDOW_ARGS)
        .with_custom_head(custom_head);

    LaunchBuilder::desktop()
        .with_cfg(cfg)
        .with_context(service)
        .launch(App);
}

#[component]
fn App() -> Element {
    let service: Arc<AppService> = use_context();
    let ui = use_context_provider(|| Ui::new(service.clone(), prefs::load()));
    let save_ticket = use_context_provider(|| SaveTicket(Signal::new(0)));

    use_hook(move || {
        install_tray();
        service.spawn_background();

        let mut events = service.subscribe();
        spawn(async move {
            loop {
                match events.recv().await {
                    Ok(event) => {
                        if matches!(event, AppEvent::Offer(_)) {
                            show_main_window();
                        }
                        ui.apply_app_event(event);
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        spawn(async move {
            let mut eval = document::eval(KEY_RELAY_JS);
            while let Ok(message) = eval.recv::<KeyMessage>().await {
                handle_key(ui, save_ticket, message).await;
            }
        });

        spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(1200)).await;
                ui.poll_clipboard().await;
            }
        });

        spawn(async move {
            ui.init().await;
            if ui.settings.peek().check_updates {
                tokio::time::sleep(Duration::from_millis(2500)).await;
                if ui.settings.peek().check_updates {
                    ui.check_for_updates(false).await;
                }
            }
            loop {
                tokio::time::sleep(Duration::from_secs(6 * 60 * 60)).await;
                if ui.settings.peek().check_updates && *ui.update_state.peek() != "available" {
                    ui.check_for_updates(false).await;
                }
            }
        });
    });

    use_wry_event_handler(move |event, _| {
        if let dioxus::desktop::tao::event::Event::WindowEvent {
            event: dioxus::desktop::tao::event::WindowEvent::CloseRequested,
            ..
        } = event
        {
            ui.handle_os_close();
        }
    });

    use_tray_menu_event_handler(move |event| match event.id.0.as_str() {
        "new" => {
            show_main_window();
            ui.set_show_update(false);
            ui.set_show_add(true);
        }
        "open" => show_main_window(),
        "quit" => {
            spawn(async move {
                ui.quit().await;
            });
        }
        _ => {}
    });

    use_effect(move || {
        let theme = *ui.theme.read();
        let lang = *ui.lang.read();
        let dir = if lang.rtl() { "rtl" } else { "ltr" };
        let script = format!(
            "document.title = 'Majra'; document.documentElement.dataset.theme = {}; document.documentElement.lang = {}; document.documentElement.dir = {};",
            serde_json::to_string(&theme).unwrap_or_else(|_| "\"dark\"".to_string()),
            serde_json::to_string(lang.code()).unwrap_or_else(|_| "\"en\"".to_string()),
            serde_json::to_string(dir).unwrap_or_else(|_| "\"ltr\"".to_string()),
        );
        let _ = document::eval(&script);
    });

    use_effect(move || {
        let close_to_tray = ui.settings.read().close_to_tray;
        dioxus::desktop::window().set_close_behavior(if close_to_tray {
            WindowCloseBehaviour::WindowHides
        } else {
            WindowCloseBehaviour::WindowCloses
        });
    });

    let low_ram = *ui.low_ram.read();
    let details_open = *ui.details_open.read();
    let show_add = *ui.show_add.read();
    let show_settings = *ui.show_settings.read();
    let show_update = *ui.show_update.read();
    let row_h = if low_ram { 28 } else { 34 };
    let app_class = if low_ram { "app low-ram" } else { "app" };
    let workspace_class = if details_open {
        "workspace"
    } else {
        "workspace no-details"
    };

    rsx! {
        div { class: "{app_class}", style: "--row-h: {row_h}px",
            TitleBar {}
            Toolbar {}
            div { class: "{workspace_class}",
                Sidebar {}
                DownloadTable {}
                if details_open {
                    DetailsPanel {}
                }
            }
            StatusBar {}
        }
        if show_add {
            AddDownloadDialog {}
        }
        if show_settings {
            SettingsDialog {}
        }
        if show_update {
            UpdateDialog {}
        }
        Toasts {}
    }
}
