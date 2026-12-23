use dioxus::prelude::*;
use majra_core::{DownloadSnapshot, DownloadStatus};

use crate::icons::Icon;
use crate::state::Ui;

fn can_pause(selected: &Option<DownloadSnapshot>) -> bool {
    selected.as_ref().is_some_and(|download| {
        matches!(
            download.status,
            DownloadStatus::Downloading | DownloadStatus::Queued
        )
    })
}

fn can_resume(selected: &Option<DownloadSnapshot>) -> bool {
    selected.as_ref().is_some_and(|download| {
        matches!(
            download.status,
            DownloadStatus::Paused | DownloadStatus::Error
        )
    })
}

fn can_cancel(selected: &Option<DownloadSnapshot>) -> bool {
    selected.as_ref().is_some_and(|download| {
        matches!(
            download.status,
            DownloadStatus::Downloading
                | DownloadStatus::Queued
                | DownloadStatus::Paused
                | DownloadStatus::Error
        )
    })
}

#[component]
pub fn Toolbar() -> Element {
    let ui = use_context::<Ui>();
    let selected = ui.selected();
    let pause_ok = can_pause(&selected);
    let resume_ok = can_resume(&selected);
    let cancel_ok = can_cancel(&selected);
    let remove_ok = selected.is_some();
    let paused_count = ui.paused_count();

    let pause_id = selected
        .as_ref()
        .filter(|_| pause_ok)
        .map(|download| download.id.clone());
    let resume_id = selected
        .as_ref()
        .filter(|_| resume_ok)
        .map(|download| download.id.clone());
    let cancel_id = selected
        .as_ref()
        .filter(|_| cancel_ok)
        .map(|download| download.id.clone());
    let remove_id = selected.as_ref().map(|download| download.id.clone());

    let query = ui.query.read().clone();
    let show_settings = *ui.show_settings.read();
    let details_open = *ui.details_open.read();
    let settings_title = format!("{} (Ctrl+,)", ui.t("settings"));
    let details_title = if details_open {
        ui.t("hideDetails")
    } else {
        ui.t("showDetails")
    };

    rsx! {
        div { class: "toolbar", "data-c": "toolbar",
            button {
                class: "btn btn-primary",
                r#type: "button",
                onclick: move |_| ui.set_show_add(true),
                Icon { name: "plus", size: 15, stroke: 2.2 }
                span { class: "label", "{ui.t(\"add\")}" }
                kbd { "Ctrl N" }
            }
            span { class: "sep", "aria-hidden": "true" }
            button {
                class: "btn btn-ghost",
                r#type: "button",
                disabled: !pause_ok,
                title: "{ui.t(\"pause\")}",
                onclick: move |_| {
                    if let Some(id) = pause_id.clone() {
                        spawn(async move { ui.pause(&id).await; });
                    }
                },
                Icon { name: "pause", size: 14 }
                span { class: "label", "{ui.t(\"pause\")}" }
            }
            button {
                class: "btn btn-ghost",
                r#type: "button",
                disabled: !resume_ok,
                title: "{ui.t(\"resume\")}",
                onclick: move |_| {
                    if let Some(id) = resume_id.clone() {
                        spawn(async move { ui.resume(&id).await; });
                    }
                },
                Icon { name: "play", size: 14 }
                span { class: "label", "{ui.t(\"resume\")}" }
            }
            button {
                class: "btn btn-ghost",
                r#type: "button",
                disabled: paused_count == 0,
                title: "{ui.t(\"resumeAll\")}",
                onclick: move |_| {
                    spawn(async move { ui.resume_all().await; });
                },
                Icon { name: "refresh", size: 14 }
                span { class: "label", "{ui.t(\"resumeAll\")}" }
            }
            button {
                class: "btn btn-ghost",
                r#type: "button",
                disabled: !cancel_ok,
                title: "{ui.t(\"cancelHint\")}",
                onclick: move |_| {
                    if let Some(id) = cancel_id.clone() {
                        spawn(async move { ui.cancel(&id, false).await; });
                    }
                },
                Icon { name: "close", size: 14 }
                span { class: "label", "{ui.t(\"cancel\")}" }
            }
            button {
                class: "btn btn-ghost",
                r#type: "button",
                disabled: !remove_ok,
                title: "{ui.t(\"remove\")}",
                onclick: move |_| {
                    if let Some(id) = remove_id.clone() {
                        spawn(async move { ui.remove(&id, false).await; });
                    }
                },
                Icon { name: "trash", size: 14 }
                span { class: "label", "{ui.t(\"remove\")}" }
            }
            div { class: "search",
                Icon { name: "search", size: 14 }
                input {
                    id: "majra-search",
                    class: "search-input",
                    r#type: "search",
                    placeholder: "{ui.t(\"search\")}",
                    "aria-label": "{ui.t(\"search\")}",
                    value: "{query}",
                    spellcheck: "false",
                    oninput: move |event| ui.set_query(event.value()),
                    onkeydown: move |event| event.stop_propagation(),
                }
                if !query.is_empty() {
                    button {
                        class: "clear",
                        r#type: "button",
                        "aria-label": "Clear search",
                        onclick: move |_| ui.set_query(String::new()),
                        Icon { name: "close", size: 12 }
                    }
                }
            }
            span { class: "spacer" }
            button {
                class: "btn btn-ghost",
                r#type: "button",
                "aria-pressed": if show_settings { "true" } else { "false" },
                title: "{settings_title}",
                onclick: move |_| ui.set_show_settings(true),
                Icon { name: "gear", size: 15 }
                span { class: "label", "{ui.t(\"settings\")}" }
            }
            button {
                class: "btn btn-ghost details-toggle",
                r#type: "button",
                "aria-pressed": if details_open { "true" } else { "false" },
                title: "{details_title}",
                onclick: move |_| ui.set_details_open(!details_open),
                Icon { name: "panel", size: 15 }
                span { class: "label", "{ui.t(\"details\")}" }
            }
        }
    }
}
