use dioxus::prelude::*;
use majra_app::Settings;
use majra_core::{DownloadStatus, InterfaceInfo, InterfaceKind};

use crate::format::format_link_speed;
use crate::i18n::{fill, Lang};
use crate::icons::Icon;
use crate::state::{SaveTicket, Ui};

const TABS: [(&str, &str, &str); 5] = [
    ("general", "sun", "settingsGeneral"),
    ("downloads", "download", "settingsDownloads"),
    ("network", "wifi", "settingsNetwork"),
    ("browser", "globe", "settingsBrowser"),
    ("advanced", "panel", "settingsAdvanced"),
];

const EXTENSION_URL: &str =
    "https://github.com/bouadjadjatamer2-hub/Majra/releases/latest/download/Majra-Browser-Extension.zip";

fn flag(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn kind_icon(kind: InterfaceKind) -> &'static str {
    match kind {
        InterfaceKind::Wifi => "wifi",
        InterfaceKind::Ethernet => "ethernet",
        InterfaceKind::Usb => "usb",
        InterfaceKind::Other => "globe",
    }
}

fn status_of(ui: Ui, iface: &InterfaceInfo) -> String {
    match ui.interface_tests.read().get(&iface.id).copied() {
        None => {
            if iface.usable {
                ui.t("interfaceReady").to_string()
            } else {
                ui.t("interfaceNoRoute").to_string()
            }
        }
        Some(test) => match test.state {
            "testing" => ui.t("testingInterface").to_string(),
            "ok" => format!("{} ms", test.latency.unwrap_or(0)),
            _ => test
                .error
                .map(str::to_string)
                .unwrap_or_else(|| ui.t("interfaceFailed").to_string()),
        },
    }
}

fn tone_of(ui: Ui, iface: &InterfaceInfo) -> &'static str {
    match ui
        .interface_tests
        .read()
        .get(&iface.id)
        .map(|test| test.state)
    {
        Some("fail") => "bad",
        Some("ok") => "ok",
        _ if iface.usable => "ok",
        _ => "bad",
    }
}

fn is_testing(ui: Ui, iface: &InterfaceInfo) -> bool {
    ui.interface_tests
        .read()
        .get(&iface.id)
        .is_some_and(|test| test.state == "testing")
}

fn switch_btn(label: &'static str, checked: bool, mut handler: impl FnMut() + 'static) -> Element {
    rsx! {
        button {
            class: "switch",
            r#type: "button",
            role: "switch",
            aria_checked: flag(checked),
            aria_label: "{label}",
            onclick: move |_| handler(),
        }
    }
}

#[component]
pub fn SettingsDialog() -> Element {
    let ui = use_context::<Ui>();
    let save_ticket = use_context::<SaveTicket>();

    let mut tab = use_signal(|| "general");
    let mut draft = use_signal(|| ui.current_settings());
    let initial_theme = *ui.theme.peek();
    let initial_lang = *ui.lang.peek();
    let initial_low_ram = *ui.low_ram.peek();
    let mut theme = use_signal(|| initial_theme);
    let mut lang = use_signal(|| initial_lang);
    let mut low_ram = use_signal(|| initial_low_ram);
    let mut saving = use_signal(|| false);
    let mut clearing = use_signal(|| false);
    let mut bridge_error = use_signal(|| Option::<String>::None);

    use_hook(move || {
        ui.refresh_interfaces(false);
        ui.refresh_bridge();
    });

    let d = draft();
    let current_tab = tab();
    let theme_val = theme();
    let lang_val = lang();
    let low_ram_val = low_ram();
    let saving_val = saving();
    let clearing_val = clearing();
    let bridge_error_val = bridge_error();

    let mut toggle_flag = move |get: fn(&Settings) -> bool, set: fn(&mut Settings, bool)| {
        let mut guard = draft.write();
        let next = !get(&guard);
        set(&mut guard, next);
    };
    let interfaces: Vec<InterfaceInfo> = ui
        .interfaces
        .read()
        .iter()
        .filter(|iface| iface.id != "auto")
        .cloned()
        .collect();
    let recommended = ui
        .system_profile
        .read()
        .as_ref()
        .map(|profile| profile.recommended_connections);
    let bridge = ui.bridge.read().clone();
    let version = ui.version.read().clone();
    let data_folder = ui.data_folder.read().clone();
    let settings_path = ui.settings_path.read().clone();
    let update_state = *ui.update_state.read();
    let update_version = ui.update_version.read().clone();
    let update_error = ui.update_error.read().clone();
    let finished_count = ui
        .downloads
        .read()
        .iter()
        .filter(|download| {
            matches!(
                download.status,
                DownloadStatus::Completed | DownloadStatus::Cancelled | DownloadStatus::Error
            )
        })
        .count();

    let tabs: Vec<Element> = TABS
        .iter()
        .map(|&(id, icon, label)| {
            let active = current_tab == id;
            rsx! {
                button {
                    key: "{id}",
                    class: "tab",
                    r#type: "button",
                    aria_current: if active { "true" } else { "false" },
                    onclick: move |_| tab.set(id),
                    Icon { name: icon, size: 15 }
                    span { "{ui.t(label)}" }
                }
            }
        })
        .collect();

    let save = move || {
        let ok = ui.save_settings(draft.peek().clone());
        if ok {
            // Only apply appearance values the dialog actually changed, so a toggle made
            // elsewhere while the dialog was open is not overwritten by a stale draft.
            if *theme.peek() != initial_theme {
                ui.set_theme(*theme.peek());
            }
            if *lang.peek() != initial_lang {
                ui.set_lang(*lang.peek());
            }
            if *low_ram.peek() != initial_low_ram {
                ui.set_low_ram(*low_ram.peek());
            }
            ui.toast("info", ui.t("settingsSaved"), None, 5200);
            ui.set_show_settings(false);
        }
    };
    let save_direct = save;
    use_effect(move || {
        if (save_ticket.0)() > 0 {
            // Consume the Ctrl+S ticket so reopening the dialog does not save and close.
            let mut ticket = save_ticket.0;
            ticket.set(0);
            save();
        }
    });
    let close = move || ui.set_show_settings(false);

    let content: Element = if current_tab == "general" {
        rsx! {
            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsAppearance\")}" }
                    span { class: "hint", "{ui.t(\"settingsAppearanceHint\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"language\")}" }
                        span { class: "hint", "{ui.t(\"settingsLanguageHint\")}" }
                    }
                    select {
                        class: "select compact",
                        value: "{lang_val.code()}",
                        onchange: move |event| {
                            let next = if event.value() == "ar" { Lang::Ar } else { Lang::En };
                            lang.set(next);
                        },
                        option { value: "en", selected: lang_val == Lang::En, "English" }
                        option { value: "ar", selected: lang_val == Lang::Ar, "العربية" }
                    }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"theme\")}" }
                        span { class: "hint", "{ui.t(\"settingsThemeHint\")}" }
                    }
                    select {
                        class: "select compact",
                        value: "{theme_val}",
                        onchange: move |event| {
                            let next = if event.value() == "light" { "light" } else { "dark" };
                            theme.set(next);
                        },
                        option { value: "dark", selected: theme_val == "dark", "{ui.t(\"themeDark\")}" }
                        option { value: "light", selected: theme_val == "light", "{ui.t(\"themeLight\")}" }
                    }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"lowRam\")}" }
                        span { class: "hint", "{ui.t(\"lowRamHint\")}" }
                    }
                    {switch_btn(ui.t("lowRam"), low_ram_val, move || low_ram.set(!low_ram_val))}
                }
            }

            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsWindow\")}" }
                    span { class: "hint", "{ui.t(\"settingsWindowHint\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsCloseToTray\")}" }
                        span { class: "hint", "{ui.t(\"settingsCloseToTrayHint\")}" }
                    }
                    {switch_btn(ui.t("settingsCloseToTray"), d.close_to_tray, move || {
                        toggle_flag(|s| s.close_to_tray, |s, v| s.close_to_tray = v);
                    })}
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsStartMinimized\")}" }
                        span { class: "hint", "{ui.t(\"settingsStartMinimizedHint\")}" }
                    }
                    {switch_btn(ui.t("settingsStartMinimized"), d.start_minimized, move || {
                        toggle_flag(|s| s.start_minimized, |s, v| s.start_minimized = v);
                    })}
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsStartAtLogin\")}" }
                        span { class: "hint", "{ui.t(\"settingsStartAtLoginHint\")}" }
                    }
                    {switch_btn(ui.t("settingsStartAtLogin"), d.start_at_login, move || {
                        toggle_flag(|s| s.start_at_login, |s, v| s.start_at_login = v);
                    })}
                }
            }

            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsBehavior\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsClipboardWatch\")}" }
                        span { class: "hint", "{ui.t(\"settingsClipboardWatchHint\")}" }
                    }
                    {switch_btn(ui.t("settingsClipboardWatch"), d.clipboard_watch, move || {
                        toggle_flag(|s| s.clipboard_watch, |s, v| s.clipboard_watch = v);
                    })}
                }
            }
        }
    } else if current_tab == "downloads" {
        let shown_connections = if d.auto_tune {
            recommended.unwrap_or(d.default_connections)
        } else {
            d.default_connections
        };
        rsx! {
            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsDownloads\")}" }
                    span { class: "hint", "{ui.t(\"settingsDownloadsHint\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsDefaultFolder\")}" }
                        span { class: "hint", "{ui.t(\"settingsDefaultFolderHint\")}" }
                    }
                    div { class: "folder-row",
                        input {
                            class: "input mono",
                            value: "{d.default_destination}",
                            placeholder: "{ui.t(\"settingsOsDownloads\")}",
                            spellcheck: "false",
                            dir: "ltr",
                            oninput: move |event| draft.write().default_destination = event.value(),
                        }
                        button {
                            class: "btn btn-ghost",
                            r#type: "button",
                            onclick: move |_| {
                                let current = draft.peek().default_destination.clone();
                                let mut dialog = rfd::FileDialog::new();
                                if !current.is_empty() {
                                    dialog = dialog.set_directory(current);
                                }
                                if let Some(folder) = dialog.pick_folder() {
                                    draft.write().default_destination = folder.display().to_string();
                                }
                            },
                            Icon { name: "folder", size: 13 }
                            "{ui.t(\"browse\")}"
                        }
                    }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"autoTune\")}" }
                        span { class: "hint",
                            "{ui.t(\"autoTuneHint\")}"
                            if let Some(recommended) = recommended {
                                " · {ui.t(\"recommended\")}: "
                                span { class: "num", "{recommended}" }
                            }
                        }
                    }
                    {switch_btn(ui.t("autoTune"), d.auto_tune, move || {
                        toggle_flag(|s| s.auto_tune, |s, v| s.auto_tune = v);
                    })}
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsDefaultConnections\")}" }
                        span { class: "hint", "{ui.t(\"connectionsHint\")}" }
                    }
                    div { class: "range-row",
                        input {
                            r#type: "range",
                            min: "1",
                            max: "32",
                            step: "1",
                            disabled: d.auto_tune,
                            value: "{shown_connections}",
                            oninput: move |event| {
                                if let Ok(parsed) = event.value().parse::<u32>() {
                                    draft.write().default_connections = parsed.clamp(1, 32);
                                }
                            },
                        }
                        span { class: "range-value num", "{shown_connections}" }
                    }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"keepAwake\")}" }
                        span { class: "hint", "{ui.t(\"keepAwakeHint\")}" }
                    }
                    {switch_btn(ui.t("keepAwake"), d.keep_awake, move || {
                        toggle_flag(|s| s.keep_awake, |s, v| s.keep_awake = v);
                    })}
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsMaxActive\")}" }
                        span { class: "hint", "{ui.t(\"parallelHint\")}" }
                    }
                    div { class: "range-row",
                        input {
                            r#type: "range",
                            min: "0",
                            max: "64",
                            step: "1",
                            value: "{d.max_active}",
                            oninput: move |event| {
                                if let Ok(parsed) = event.value().parse::<u32>() {
                                    draft.write().max_active = parsed.min(64);
                                }
                            },
                        }
                        span { class: "range-value num",
                            if d.max_active == 0 {
                                "∞"
                            } else {
                                "{d.max_active}"
                            }
                        }
                    }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsExtractDefault\")}" }
                        span { class: "hint", "{ui.t(\"extractHint\")}" }
                    }
                    {switch_btn(ui.t("settingsExtractDefault"), d.extract_by_default, move || {
                        toggle_flag(|s| s.extract_by_default, |s, v| s.extract_by_default = v);
                    })}
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsConfirmRemove\")}" }
                        span { class: "hint", "{ui.t(\"settingsConfirmRemoveHint\")}" }
                    }
                    {switch_btn(ui.t("settingsConfirmRemove"), d.confirm_remove, move || {
                        toggle_flag(|s| s.confirm_remove, |s, v| s.confirm_remove = v);
                    })}
                }
            }

            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsAfterDownload\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsScanDefender\")}" }
                        span { class: "hint", "{ui.t(\"settingsScanDefenderHint\")}" }
                    }
                    {switch_btn(ui.t("settingsScanDefender"), d.scan_with_defender, move || {
                        toggle_flag(|s| s.scan_with_defender, |s, v| s.scan_with_defender = v);
                    })}
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsShutdownDone\")}" }
                        span { class: "hint", "{ui.t(\"settingsShutdownDoneHint\")}" }
                    }
                    {switch_btn(ui.t("settingsShutdownDone"), d.shutdown_when_done, move || {
                        toggle_flag(|s| s.shutdown_when_done, |s, v| s.shutdown_when_done = v);
                    })}
                }
            }

            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsSchedule\")}" }
                    span { class: "hint", "{ui.t(\"settingsScheduleHint\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsScheduleEnable\")}" }
                    }
                    {switch_btn(ui.t("settingsScheduleEnable"), d.schedule_enabled, move || {
                        toggle_flag(|s| s.schedule_enabled, |s, v| s.schedule_enabled = v);
                    })}
                }
                if d.schedule_enabled {
                    div { class: "setting",
                        div { class: "setting-text",
                            b { "{ui.t(\"settingsScheduleStart\")}" }
                        }
                        input {
                            class: "input time mono",
                            r#type: "time",
                            value: "{d.schedule_start}",
                            aria_label: "{ui.t(\"settingsScheduleStart\")}",
                            oninput: move |event| draft.write().schedule_start = event.value(),
                        }
                    }
                    div { class: "setting",
                        div { class: "setting-text",
                            b { "{ui.t(\"settingsScheduleStop\")}" }
                        }
                        input {
                            class: "input time mono",
                            r#type: "time",
                            value: "{d.schedule_stop}",
                            aria_label: "{ui.t(\"settingsScheduleStop\")}",
                            oninput: move |event| draft.write().schedule_stop = event.value(),
                        }
                    }
                    div { class: "setting",
                        div { class: "setting-text",
                            b { "{ui.t(\"settingsScheduleStopAction\")}" }
                        }
                        select {
                            class: "select action-select",
                            value: "{d.schedule_stop_action}",
                            onchange: move |event| draft.write().schedule_stop_action = event.value(),
                            option {
                                value: "pause",
                                selected: d.schedule_stop_action == "pause",
                                "{ui.t(\"scheduleActionPause\")}"
                            }
                            option {
                                value: "exit",
                                selected: d.schedule_stop_action == "exit",
                                "{ui.t(\"scheduleActionExit\")}"
                            }
                            option {
                                value: "shutdown",
                                selected: d.schedule_stop_action == "shutdown",
                                "{ui.t(\"scheduleActionShutdown\")}"
                            }
                        }
                    }
                }
            }
        }
    } else if current_tab == "network" {
        let rows: Vec<Element> = interfaces
            .iter()
            .map(|iface| {
                let dead = !iface.usable;
                let row_class = if dead { "iface-row dead" } else { "iface-row" };
                let status = status_of(ui, iface);
                let tone = tone_of(ui, iface);
                let testing = is_testing(ui, iface);
                let mut detail = iface.address.clone();
                if let Some(network) = &iface.network {
                    detail.push_str(&format!(" · {network}"));
                }
                if iface.link_speed_bps.is_some() {
                    detail.push_str(&format!(" · {}", format_link_speed(iface.link_speed_bps)));
                }
                let test_iface = iface.clone();
                let icon = kind_icon(iface.kind);
                rsx! {
                    div { key: "{iface.id}", class: "{row_class}",
                        span { class: "iface-icon", Icon { name: icon, size: 15 } }
                        div { class: "iface-main",
                            div { class: "iface-title",
                                b { "{iface.name}" }
                                if iface.is_default {
                                    span { class: "chip", "data-tone": "info", "{ui.t(\"defaultAdapter\")}" }
                                }
                                span { class: "chip", "data-tone": "{tone}", "{status}" }
                            }
                            span { class: "iface-detail num", "{detail}" }
                        }
                        button {
                            class: "btn btn-ghost small",
                            r#type: "button",
                            disabled: dead || testing,
                            onclick: move |_| {
                                let target = test_iface.clone();
                                spawn(async move { ui.test_interface(target).await; });
                            },
                            if testing {
                                "{ui.t(\"testing\")}"
                            } else {
                                "{ui.t(\"test\")}"
                            }
                        }
                    }
                }
            })
            .collect();

        rsx! {
            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsNetwork\")}" }
                    div { class: "head-actions",
                        span { class: "hint", "{ui.t(\"settingsNetworkHint\")}" }
                        button {
                            class: "btn btn-ghost small",
                            r#type: "button",
                            onclick: move |_| ui.refresh_interfaces(false),
                            Icon { name: "refresh", size: 12 }
                            "{ui.t(\"refresh\")}"
                        }
                    }
                }
                div { class: "iface-list", {rows.into_iter()} }
                if interfaces.is_empty() {
                    div { class: "empty", "{ui.t(\"settingsNoInterfaces\")}" }
                }
                div { class: "note",
                    Icon { name: "alert", size: 13 }
                    span { "{ui.t(\"settingsNetworkNote\")}" }
                }
            }

            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsProxy\")}" }
                    span { class: "hint", "{ui.t(\"settingsProxyHint\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsProxyMode\")}" }
                    }
                    select {
                        class: "select compact",
                        value: "{d.proxy_mode}",
                        onchange: move |event| draft.write().proxy_mode = event.value(),
                        option {
                            value: "system",
                            selected: d.proxy_mode == "system",
                            "{ui.t(\"proxySystem\")}"
                        }
                        option {
                            value: "none",
                            selected: d.proxy_mode == "none",
                            "{ui.t(\"proxyNone\")}"
                        }
                        option {
                            value: "manual",
                            selected: d.proxy_mode == "manual",
                            "{ui.t(\"proxyManual\")}"
                        }
                    }
                }
                if d.proxy_mode == "manual" {
                    div { class: "setting",
                        div { class: "setting-text",
                            b { "{ui.t(\"settingsProxyUrl\")}" }
                            span { class: "hint", "{ui.t(\"settingsProxyUrlHint\")}" }
                        }
                        input {
                            class: "input proxy-url mono",
                            value: "{d.proxy_url}",
                            placeholder: "http://127.0.0.1:8080",
                            spellcheck: "false",
                            dir: "ltr",
                            oninput: move |event| draft.write().proxy_url = event.value(),
                        }
                    }
                    div { class: "setting",
                        div { class: "setting-text",
                            b { "{ui.t(\"settingsProxyUsername\")}" }
                            span { class: "hint", "{ui.t(\"optional\")}" }
                        }
                        input {
                            class: "input compact",
                            value: "{d.proxy_username}",
                            autocomplete: "off",
                            spellcheck: "false",
                            oninput: move |event| draft.write().proxy_username = event.value(),
                        }
                    }
                    div { class: "setting",
                        div { class: "setting-text",
                            b { "{ui.t(\"settingsProxyPassword\")}" }
                            span { class: "hint", "{ui.t(\"optional\")}" }
                        }
                        input {
                            class: "input compact",
                            r#type: "password",
                            value: "{d.proxy_password}",
                            autocomplete: "new-password",
                            oninput: move |event| draft.write().proxy_password = event.value(),
                        }
                    }
                }
            }
        }
    } else if current_tab == "browser" {
        let running = bridge.as_ref().is_some_and(|bridge| bridge.running);
        let bridge_live = flag(running);
        let bridge_card_class = "bridge-card";
        let bridge_line = match &bridge {
            Some(bridge) if bridge.running => {
                format!("127.0.0.1:{} · API {}", bridge.port, bridge.api)
            }
            _ => bridge_error_val
                .clone()
                .unwrap_or_else(|| ui.t("bridgeStoppedHint").to_string()),
        };
        let bridge_port = bridge
            .as_ref()
            .filter(|bridge| bridge.running)
            .map(|bridge| bridge.port);
        rsx! {
            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsBrowser\")}" }
                    span { class: "hint", "{ui.t(\"settingsBrowserHint\")}" }
                }
                div { class: "{bridge_card_class}", "data-live": "{bridge_live}",
                    span { class: "bridge-dot" }
                    div { class: "bridge-main",
                        b {
                            if running {
                                "{ui.t(\"bridgeRunning\")}"
                            } else {
                                "{ui.t(\"bridgeStopped\")}"
                            }
                        }
                        span { class: "hint", "{bridge_line}" }
                    }
                    if let Some(port) = bridge_port {
                        button {
                            class: "btn btn-ghost small",
                            r#type: "button",
                            onclick: move |_| {
                                let address = format!("127.0.0.1:{port}");
                                match arboard::Clipboard::new()
                                    .and_then(|mut clipboard| clipboard.set_text(address))
                                {
                                    Ok(()) => ui.toast("info", ui.t("copied"), None, 5200),
                                    Err(_) => ui.toast("error", ui.t("copyFailed"), None, 5200),
                                }
                            },
                            Icon { name: "copy", size: 12 }
                            "{ui.t(\"copyAddress\")}"
                        }
                    }
                }
                div { class: "steps",
                    div { class: "step",
                        span { class: "step-num", "1" }
                        span { "{ui.t(\"browserStepOne\")}" }
                    }
                    div { class: "step",
                        span { class: "step-num", "2" }
                        span { "{ui.t(\"browserStepTwo\")}" }
                    }
                    div { class: "step",
                        span { class: "step-num", "3" }
                        span { "{ui.t(\"browserStepThree\")}" }
                    }
                }
                div { class: "row-actions",
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        onclick: move |_| ui.open_url(EXTENSION_URL.to_string()),
                        Icon { name: "download", size: 13 }
                        "{ui.t(\"downloadExtension\")}"
                    }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| {
                            ui.refresh_bridge();
                            bridge_error.set(None);
                        },
                        Icon { name: "refresh", size: 13 }
                        "{ui.t(\"refresh\")}"
                    }
                }
                div { class: "note",
                    Icon { name: "link", size: 13 }
                    span { "{ui.t(\"deepLinkNote\")}" }
                }
            }
        }
    } else {
        let update_hint = if update_state == "available" {
            fill(ui.t("updateWaiting"), "{v}", &update_version)
        } else if update_state == "error" {
            update_error.clone()
        } else {
            fill(ui.t("updateCurrent"), "{v}", &version)
        };
        let checking = update_state == "checking";
        rsx! {
            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"settingsStorage\")}" }
                    span { class: "hint", "{ui.t(\"settingsStorageHint\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"dataFolder\")}" }
                        span { class: "path num",
                            if data_folder.is_empty() {
                                "—"
                            } else {
                                "{data_folder}"
                            }
                        }
                    }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| ui.open_folder(ui.data_folder.peek().clone()),
                        Icon { name: "folder", size: 13 }
                        "{ui.t(\"openFolder\")}"
                    }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsFile\")}" }
                        span { class: "path num",
                            if settings_path.is_empty() {
                                "—"
                            } else {
                                "{settings_path}"
                            }
                        }
                    }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"clearHistory\")}" }
                        span { class: "hint", "{ui.t(\"clearHistoryHint\")}" }
                    }
                    button {
                        class: "btn btn-danger",
                        r#type: "button",
                        disabled: clearing_val || finished_count == 0,
                        onclick: move |_| {
                            if !ui.confirm(
                                "Clear completed, failed and cancelled rows? Files on disk stay untouched.",
                                "تمسح الصفوف المنتهية والفاشلة والملغاة؟ الملفات على القرص تبقى كما هي.",
                            ) {
                                return;
                            }
                            clearing.set(true);
                            let count = ui.clear_history();
                            let key = if count > 0 { "historyCleared" } else { "historyEmpty" };
                            ui.toast("info", ui.t(key), None, 5200);
                            clearing.set(false);
                        },
                        Icon { name: "trash", size: 13 }
                        if clearing_val {
                            "{ui.t(\"clearing\")}"
                        } else {
                            "{ui.t(\"clearHistory\")} ({finished_count})"
                        }
                    }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"resetSettings\")}" }
                        span { class: "hint", "{ui.t(\"resetSettingsHint\")}" }
                    }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| {
                            draft.set(Settings::default());
                            theme.set("dark");
                            lang.set(Lang::En);
                            low_ram.set(true);
                        },
                        Icon { name: "refresh", size: 13 }
                        "{ui.t(\"reset\")}"
                    }
                }
            }

            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"updates\")}" }
                    span { class: "hint", "{ui.t(\"updatesHint\")}" }
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "{ui.t(\"settingsCheckUpdates\")}" }
                        span { class: "hint", "{ui.t(\"settingsCheckUpdatesHint\")}" }
                    }
                    {switch_btn(ui.t("settingsCheckUpdates"), d.check_updates, move || {
                        toggle_flag(|s| s.check_updates, |s, v| s.check_updates = v);
                    })}
                }
                div { class: "setting",
                    div { class: "setting-text",
                        b { "Majra {version}" }
                        span { class: "hint", "{update_hint}" }
                    }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        disabled: checking,
                        onclick: move |_| {
                            spawn(async move { ui.check_for_updates(true).await; });
                        },
                        Icon { name: "refresh", size: 13 }
                        if checking {
                            "{ui.t(\"updateChecking\")}"
                        } else {
                            "{ui.t(\"updateCheck\")}"
                        }
                    }
                }
            }

            section { class: "section",
                div { class: "section-head",
                    h3 { "{ui.t(\"about\")}" }
                }
                div { class: "about",
                    div { class: "about-mark", Icon { name: "download", size: 22 } }
                    div { class: "about-text",
                        b { "Majra {version}" }
                        span { class: "hint", "{ui.t(\"aboutHint\")}" }
                        span { class: "hint", "{ui.t(\"aboutEngine\")}" }
                    }
                }
            }
        }
    };

    rsx! {
        div {
            class: "overlay",
            "data-c": "settings",
            role: "presentation",
            onclick: move |_| close(),
            div {
                class: "dialog",
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: "settings-title",
                onclick: move |event| event.stop_propagation(),
                header { class: "dialog-head",
                    div { class: "title",
                        span { class: "mark", Icon { name: "gear", size: 15, stroke: 2.0 } }
                        div {
                            h2 { id: "settings-title", "{ui.t(\"settings\")}" }
                            span { class: "sub", "{ui.t(\"settingsSub\")}" }
                        }
                    }
                    button {
                        class: "icon-btn",
                        r#type: "button",
                        aria_label: "{ui.t(\"close\")}",
                        onclick: move |_| close(),
                        Icon { name: "close", size: 14 }
                    }
                }

                div { class: "settings-body",
                    nav { class: "tabs", aria_label: "{ui.t(\"settings\")}",
                        {tabs.into_iter()}
                        span { class: "tab-spacer" }
                        div { class: "version num", "v{version}" }
                    }
                    div { class: "content", {content} }
                }

                footer { class: "dialog-foot",
                    span { class: "flex" }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| close(),
                        "{ui.t(\"close\")}"
                    }
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        disabled: saving_val,
                        onclick: move |_| {
                            saving.set(true);
                            save_direct();
                            saving.set(false);
                        },
                        Icon { name: "check", size: 13 }
                        if saving_val {
                            "{ui.t(\"saving\")}"
                        } else {
                            "{ui.t(\"save\")}"
                        }
                    }
                }
            }
        }
    }
}
