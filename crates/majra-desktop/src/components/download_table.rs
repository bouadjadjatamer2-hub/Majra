use dioxus::prelude::*;
use majra_core::{DownloadSnapshot, DownloadStatus};

use crate::format::{
    category_of, format_bytes, format_eta, format_speed, host_of, interfaces_of, percent,
    phase_label, status_label, status_tone,
};
use crate::icons::Icon;
use crate::state::Ui;

const OVERSCAN: f64 = 6.0;

fn row_view(ui: Ui, download: DownloadSnapshot, selected: bool, _row_h: f64, top: f64) -> Element {
    let id = download.id.clone();
    let tone = status_tone(download.status);
    let value = percent(download.downloaded_bytes, download.total_bytes);
    let nets = interfaces_of(&download);
    let status_text = match phase_label(download.status, &download.phase) {
        Some(key) => ui.t(key),
        None => ui.t(status_label(download.status)),
    };
    let category = category_of(&download.file_name);
    let row_title = format!("{}\n{}", download.file_name, host_of(&download.url));
    let size_title = format!(
        "{} / {}",
        format_bytes(download.downloaded_bytes as f64, 1),
        if download.total_bytes > 0 {
            format_bytes(download.total_bytes as f64, 1)
        } else {
            "?".to_string()
        }
    );
    let pct_text = format!("{:.0}%", value.round());
    let speed_text = if download.status == DownloadStatus::Downloading {
        format_speed(download.speed_bytes_per_sec)
    } else {
        "—".to_string()
    };
    let eta_text = if download.status == DownloadStatus::Downloading {
        format_eta(download.eta_seconds)
    } else {
        "—".to_string()
    };
    let net_text = match nets.split_first() {
        Some((first, [])) => first.clone(),
        Some((first, rest)) => format!("{first} +{}", rest.len()),
        None => "—".to_string(),
    };
    let net_class = if nets.is_empty() { "net muted" } else { "net" };
    let row_class = if selected { "row selected" } else { "row" };
    let transform = format!("translateY({top}px)");
    let key_id = id.clone();
    let select_id = id.clone();
    let key_id_pause = id.clone();
    let dbl_id = id.clone();
    let dbl_snapshot = download.clone();
    let double_click_pause = download.status != DownloadStatus::Completed;
    let row_aria = if selected { "true" } else { "false" };

    rsx! {
        div {
            key: "{key_id}",
            class: "{row_class}",
            role: "row",
            tabindex: "0",
            style: "transform: {transform}",
            aria_selected: "{row_aria}",
            onclick: move |_| ui.set_selected_id(Some(select_id.clone())),
            onkeydown: move |event| {
                let key = event.key().to_string();
                if key == "Enter" {
                    ui.set_selected_id(Some(key_id_pause.clone()));
                } else if key == " " {
                    event.prevent_default();
                    event.stop_propagation();
                    let target = key_id_pause.clone();
                    spawn(async move { ui.toggle_pause(&target).await; });
                }
            },
            ondoubleclick: move |_| {
                if double_click_pause {
                    let target = dbl_id.clone();
                    spawn(async move { ui.toggle_pause(&target).await; });
                } else {
                    ui.open_download(&dbl_snapshot);
                }
            },
            div { class: "cell cell-file", role: "cell", title: "{row_title}",
                span { class: "file-icon", "data-cat": "{category.as_str()}",
                    Icon { name: category.icon(), size: 13 }
                }
                span { class: "file-text",
                    span { class: "file-name", "{download.file_name}" }
                }
            }
            div { class: "cell num size-cell", role: "cell", title: "{size_title}",
                span { "{format_bytes(download.downloaded_bytes as f64, 1)}" }
                if download.total_bytes > 0 {
                    span { class: "size-total",
                        "/ {format_bytes(download.total_bytes as f64, 1)}"
                    }
                }
            }
            div { class: "cell progress-cell", role: "cell",
                span { class: "bar", "data-tone": "{tone}",
                    span { style: "width: {value:.1}%" }
                }
                span { class: "pct num", "{pct_text}" }
            }
            div { class: "cell num speed", role: "cell", "{speed_text}" }
            div { class: "cell num", role: "cell", "{eta_text}" }
            div { class: "cell", role: "cell",
                span { class: "chip", "data-tone": "{tone}",
                    span { class: "dot", "data-tone": "{tone}" }
                    "{status_text}"
                }
            }
            div { class: "cell cell-net", role: "cell",
                span { class: "{net_class}", "{net_text}" }
            }
        }
    }
}

#[component]
pub fn DownloadTable() -> Element {
    let ui = use_context::<Ui>();
    let rows = ui.visible_downloads();
    let low_ram = *ui.low_ram.read();
    let row_h: f64 = if low_ram { 28.0 } else { 34.0 };

    let mut scroll_top = use_signal(|| 0.0_f64);
    let mut viewport_h = use_signal(|| 560.0_f64);

    let top = scroll_top();
    let height = viewport_h();
    let start = ((top / row_h).floor() - OVERSCAN).max(0.0) as usize;
    let end = (((top + height) / row_h).ceil() + OVERSCAN)
        .max(0.0)
        .min(rows.len() as f64) as usize;
    let selected_id = ui.selected_id.read().clone();
    let rendered: Vec<Element> = rows
        .iter()
        .enumerate()
        .skip(start)
        .take(end.saturating_sub(start))
        .map(|(index, download)| {
            let selected = selected_id.as_deref() == Some(download.id.as_str());
            row_view(ui, download.clone(), selected, row_h, index as f64 * row_h)
        })
        .collect();
    let total_height = rows.len() as f64 * row_h;

    rsx! {
        section { class: "table", "data-c": "table", aria_label: "{ui.t(\"all\")}",
            div { class: "head", role: "row",
                div { class: "col-file", role: "columnheader", "{ui.t(\"file\")}" }
                div { class: "col-size", role: "columnheader", "{ui.t(\"sizeDownloaded\")}" }
                div { class: "col-progress", role: "columnheader", "{ui.t(\"progress\")}" }
                div { class: "col-speed", role: "columnheader", "{ui.t(\"speed\")}" }
                div { class: "col-eta", role: "columnheader", "{ui.t(\"eta\")}" }
                div { class: "col-status", role: "columnheader", "{ui.t(\"status\")}" }
                div { class: "col-net", role: "columnheader", "{ui.t(\"network\")}" }
            }
            div {
                class: "viewport",
                onscroll: move |event| {
                    scroll_top.set(event.scroll_top());
                    viewport_h.set(event.client_height() as f64);
                },
                if rows.is_empty() {
                    div { class: "empty",
                        span { class: "empty-icon", Icon { name: "download", size: 26 } }
                        div { class: "empty-title", "{ui.t(\"noDownloads\")}" }
                        p { class: "empty-hint", "{ui.t(\"noDownloadsHint\")}" }
                        button {
                            class: "btn btn-primary",
                            r#type: "button",
                            onclick: move |_| ui.set_show_add(true),
                            Icon { name: "plus", size: 14, stroke: 2.2 }
                            "{ui.t(\"add\")}"
                        }
                    }
                } else {
                    div { class: "canvas", style: "height: {total_height}px",
                        {rendered.into_iter()}
                    }
                }
            }
        }
    }
}
