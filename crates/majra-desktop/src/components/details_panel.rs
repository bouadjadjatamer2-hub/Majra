use std::collections::HashMap;

use dioxus::prelude::*;
use majra_core::extract::ExtractionSnapshot;
use majra_core::{DownloadSnapshot, DownloadStatus};

use crate::format::{
    category_of, format_bytes, format_eta, format_speed, format_when, percent, phase_label,
    spark_paths, status_label, status_tone,
};
use crate::icons::Icon;
use crate::state::Ui;

struct PathRow {
    id: String,
    name: String,
    speed: f64,
    network: Option<String>,
}

fn extract_key(status: &str) -> &'static str {
    match status {
        "pending" => "extraction",
        "running" => "extracting",
        "paused" => "paused",
        "cancelled" => "cancelled",
        "done" => "extractDone",
        "error" => "extractFailed",
        "skipped" => "extractSkipped",
        _ => "extraction",
    }
}

fn extract_percent(extraction: &ExtractionSnapshot) -> f64 {
    if let Some(total) = extraction.entries_total.filter(|total| *total > 0) {
        return (extraction.entries_done as f64 / total as f64 * 100.0).min(100.0);
    }
    if let Some(total) = extraction.bytes_total.filter(|total| *total > 0) {
        return (extraction.bytes_written as f64 / total as f64 * 100.0).min(100.0);
    }
    0.0
}

fn copy_link(ui: Ui, url: &str) -> bool {
    let copied = arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_text(url.to_string()))
        .is_ok();
    if copied {
        ui.toast("info", ui.t("copied"), None, 5200);
    } else {
        ui.toast("error", ui.t("copyFailed"), None, 5200);
    }
    copied
}

#[component]
pub fn DetailsPanel() -> Element {
    let ui = use_context::<Ui>();
    let download = ui.selected();

    let Some(download) = download else {
        return rsx! {
            aside { class: "details", "data-c": "details", aria_label: "{ui.t(\"details\")}",
                div { class: "placeholder",
                    span { class: "placeholder-icon", Icon { name: "panel", size: 22 } }
                    p { "{ui.t(\"emptySelection\")}" }
                }
            }
        };
    };

    full_panel(ui, download)
}

fn full_panel(ui: Ui, download: DownloadSnapshot) -> Element {
    let id = download.id.clone();
    let category = category_of(&download.file_name);
    let tone = status_tone(download.status);
    let value = percent(download.downloaded_bytes, download.total_bytes);
    let pct_text = format!("{:.0}%", value.round());
    let status_text = match phase_label(download.status, &download.phase) {
        Some(key) => ui.t(key),
        None => ui.t(status_label(download.status)),
    };
    let lang = *ui.lang.read();

    let history = ui
        .speed_history
        .read()
        .get(&download.id)
        .cloned()
        .unwrap_or_default();
    let spark = spark_paths(&history, 280.0, 46.0);

    let size_full = if download.total_bytes > 0 {
        format!(
            "{} / {}",
            format_bytes(download.downloaded_bytes as f64, 1),
            format_bytes(download.total_bytes as f64, 1)
        )
    } else {
        format_bytes(download.downloaded_bytes as f64, 1)
    };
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
    let hero_accent = if download.status == DownloadStatus::Downloading {
        format_speed(download.speed_bytes_per_sec)
    } else {
        format_eta(download.eta_seconds)
    };
    let started = format_when(download.started_at, lang);

    let paths: Vec<PathRow> = {
        let interfaces = ui.interfaces.read();
        let mut map: HashMap<String, PathRow> = HashMap::new();
        for connection in &download.connections {
            let key = if connection.interface_id.is_empty() {
                "auto".to_string()
            } else {
                connection.interface_id.clone()
            };
            if let Some(current) = map.get_mut(&key) {
                current.speed += connection.speed_bytes_per_sec;
            } else {
                let known = interfaces
                    .iter()
                    .find(|iface| iface.id == connection.interface_id);
                map.insert(
                    key.clone(),
                    PathRow {
                        id: key,
                        name: if connection.interface_name.is_empty() {
                            "Auto".to_string()
                        } else {
                            connection.interface_name.clone()
                        },
                        speed: connection.speed_bytes_per_sec,
                        network: known.and_then(|iface| iface.network.clone()),
                    },
                );
            }
        }
        let mut rows: Vec<PathRow> = map.into_values().collect();
        rows.sort_by(|a, b| b.speed.total_cmp(&a.speed));
        rows
    };
    let total_path_speed: f64 = paths.iter().map(|path| path.speed).sum();
    let networks: Vec<&String> = paths
        .iter()
        .filter_map(|path| path.network.as_ref())
        .collect();
    let unique_networks: std::collections::HashSet<&String> = networks.iter().copied().collect();
    let shared_network = networks.len() > 1 && unique_networks.len() < networks.len();

    let path_rows: Vec<Element> = paths
        .iter()
        .map(|path| {
            let width = if total_path_speed <= 0.0 {
                0.0
            } else {
                (path.speed / total_path_speed * 100.0).max(2.0)
            };
            let width_text = format!("{width:.0}%");
            let speed_text = format_speed(path.speed);
            let id = path.id.clone();
            let network = path.network.clone();
            rsx! {
                div { key: "{id}", class: "conn",
                    span { class: "conn-name",
                        span { class: "path-label", "{path.name}" }
                        if let Some(network) = network {
                            span { class: "conn-net num", "{network}" }
                        }
                    }
                    span { class: "conn-bar",
                        span { style: "width: {width_text}" }
                    }
                    span { class: "conn-speed num", "{speed_text}" }
                }
            }
        })
        .collect();

    let extraction = download.extraction.clone();
    let extraction_view: Option<Element> = extraction.as_ref().map(|extraction| {
        let label = ui.t(extract_key(&extraction.status));
        let has_total =
            extraction.entries_total.unwrap_or(0) > 0 || extraction.bytes_total.unwrap_or(0) > 0;
        let pct = extract_percent(extraction);
        let extract_tone = if extraction.status == "error" {
            "bad"
        } else {
            "ok"
        };
        let entries = format!(
            "{}{} {}",
            extraction.entries_done,
            extraction
                .entries_total
                .map(|total| format!(" / {total}"))
                .unwrap_or_default(),
            ui.t("entries")
        );
        let bytes = format!(
            "{}{}",
            format_bytes(extraction.bytes_written as f64, 1),
            extraction
                .bytes_total
                .map(|total| format!(" / {}", format_bytes(total as f64, 1)))
                .unwrap_or_default()
        );
        let skipped = extraction.status == "skipped";
        let current = extraction.current.clone();
        let folder = extraction.folder.clone();
        let error = extraction.error.clone();
        rsx! {
            section { class: "block",
                div { class: "section-title",
                    span { "{ui.t(\"extraction\")}" }
                    span { class: "section-count", "{label}" }
                }
                if has_total {
                    span { class: "bar extract-bar", "data-tone": "{extract_tone}",
                        span { style: "width: {pct:.1}%" }
                    }
                }
                if !skipped {
                    div { class: "extract-meta",
                        span { class: "num", "{entries}" }
                        span { class: "num", "{bytes}" }
                    }
                    if let Some(current) = current {
                        div { class: "extract-current", title: "{current}", "{current}" }
                    }
                    div { class: "extract-folder", title: "{folder}",
                        span { "{ui.t(\"unpackingTo\")}" }
                        span { class: "num", "{folder}" }
                    }
                }
                if let Some(error) = error {
                    div { class: "error-box",
                        Icon { name: "alert", size: 14 }
                        span { "{error}" }
                    }
                }
            }
        }
    });

    let url = download.url.clone();
    let url_copy = download.url.clone();
    let destination = download.destination.clone();
    let reveal_destination = download.destination.clone();
    let open_snapshot = download.clone();
    let pause_id = id.clone();
    let resume_id = id.clone();
    let cancel_id = id.clone();
    let remove_id = id.clone();
    let status = download.status;

    rsx! {
        aside { class: "details", "data-c": "details", aria_label: "{ui.t(\"details\")}",
            header { class: "head",
                span { class: "file-icon", "data-cat": "{category.as_str()}",
                    Icon { name: category.icon(), size: 16 }
                }
                div { class: "title-wrap",
                    h2 { title: "{download.file_name}", "{download.file_name}" }
                    div { class: "destination", title: "{destination}", "{download.destination}" }
                }
                button {
                    class: "icon-btn",
                    r#type: "button",
                    aria_label: "{ui.t(\"hideDetails\")}",
                    title: "{ui.t(\"hideDetails\")}",
                    onclick: move |_| ui.set_details_open(false),
                    Icon { name: "close", size: 14 }
                }
            }
            div { class: "scroll",
                section { class: "hero",
                    div { class: "hero-top",
                        span { class: "chip", "data-tone": "{tone}",
                            span { class: "dot", "data-tone": "{tone}" }
                            "{status_text}"
                        }
                        span { class: "hero-pct num", "{pct_text}" }
                    }
                    span { class: "bar hero-bar", "data-tone": "{tone}",
                        span { style: "width: {value:.1}%" }
                    }
                    div { class: "hero-meta",
                        span { class: "num", "{size_full}" }
                        span { class: "num accent", "{hero_accent}" }
                    }
                }

                if history.len() > 1 {
                    section { class: "sparkline", aria_hidden: "true",
                        svg { view_box: "0 0 280 46", preserve_aspect_ratio: "none",
                            defs {
                                linearGradient {
                                    id: "spark-fill",
                                    x1: "0",
                                    y1: "0",
                                    x2: "0",
                                    y2: "1",
                                    stop { offset: "0", stop_color: "var(--accent)", stop_opacity: "0.28" }
                                    stop { offset: "1", stop_color: "var(--accent)", stop_opacity: "0" }
                                }
                            }
                            path { d: "{spark.1}", fill: "url(#spark-fill)" }
                            path {
                                d: "{spark.0}",
                                fill: "none",
                                stroke: "var(--accent)",
                                stroke_width: "1.6",
                            }
                        }
                    }
                }

                section { class: "stats",
                    div { class: "stat",
                        span { class: "stat-label", "{ui.t(\"speed\")}" }
                        span { class: "stat-value num", "{speed_text}" }
                    }
                    div { class: "stat",
                        span { class: "stat-label", "{ui.t(\"eta\")}" }
                        span { class: "stat-value num", "{eta_text}" }
                    }
                    div { class: "stat",
                        span { class: "stat-label", "{ui.t(\"sizeDownloaded\")}" }
                        span { class: "stat-value num", "{size_full}" }
                    }
                    div { class: "stat",
                        span { class: "stat-label", "{ui.t(\"started\")}" }
                        span { class: "stat-value", "{started}" }
                    }
                }

                if let Some(error) = download.error.clone() {
                    div { class: "error-box",
                        Icon { name: "alert", size: 14 }
                        span { "{error}" }
                    }
                }

                if !paths.is_empty() {
                    section { class: "block",
                        div { class: "section-title",
                            span { "{ui.t(\"paths\")}" }
                            span { class: "section-count num", "{paths.len()}" }
                        }
                        div { class: "conns paths", {path_rows.into_iter()} }
                        if shared_network {
                            div { class: "path-warn",
                                Icon { name: "alert", size: 13 }
                                span { "{ui.t(\"sameNetworkHint\")}" }
                            }
                        }
                    }
                }

                {extraction_view}

                section { class: "block",
                    div { class: "section-title",
                        span { "{ui.t(\"source\")}" }
                    }
                    div { class: "url", title: "{url}", "{download.url}" }
                    button {
                        class: "btn btn-ghost copy",
                        r#type: "button",
                        onclick: move |_| {
                            copy_link(ui, &url_copy);
                        },
                        Icon { name: "copy", size: 13 }
                        "{ui.t(\"copyLink\")}"
                    }
                }
            }
            footer { class: "actions",
                if status == DownloadStatus::Downloading {
                    button {
                        class: "btn",
                        r#type: "button",
                        onclick: move |_| {
                            let target = pause_id.clone();
                            spawn(async move { ui.pause(&target).await; });
                        },
                        Icon { name: "pause", size: 14 }
                        "{ui.t(\"pause\")}"
                    }
                } else if matches!(status, DownloadStatus::Paused | DownloadStatus::Error) {
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        onclick: move |_| {
                            let target = resume_id.clone();
                            spawn(async move { ui.resume(&target).await; });
                        },
                        Icon { name: "play", size: 14 }
                        "{ui.t(\"resume\")}"
                    }
                } else if status == DownloadStatus::Completed {
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        onclick: move |_| ui.open_download(&open_snapshot),
                        Icon { name: "external", size: 14 }
                        "{ui.t(\"open\")}"
                    }
                }
                button {
                    class: "btn btn-ghost",
                    r#type: "button",
                    onclick: move |_| ui.reveal_path(reveal_destination.clone()),
                    Icon { name: "folder", size: 14 }
                    "{ui.t(\"openFolder\")}"
                }
                span { class: "flex" }
                if status != DownloadStatus::Completed {
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        title: "{ui.t(\"cancelHint\")}",
                        onclick: move |_| {
                            let target = cancel_id.clone();
                            spawn(async move { ui.cancel(&target, false).await; });
                        },
                        Icon { name: "close", size: 14 }
                        "{ui.t(\"cancel\")}"
                    }
                }
                button {
                    class: "btn btn-danger",
                    r#type: "button",
                    onclick: move |_| {
                        let target = remove_id.clone();
                        spawn(async move { ui.remove(&target, false).await; });
                    },
                    Icon { name: "trash", size: 14 }
                    "{ui.t(\"remove\")}"
                }
            }
        }
    }
}
