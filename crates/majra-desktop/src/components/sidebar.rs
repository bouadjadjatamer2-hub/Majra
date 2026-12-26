use dioxus::prelude::*;

use crate::icons::Icon;
use crate::state::Ui;

const PRIMARY: [(&str, &str, &str); 7] = [
    ("all", "list", "all"),
    ("downloading", "download", "downloading"),
    ("queued", "clock", "queued"),
    ("paused", "pause", "paused"),
    ("completed", "check", "completed"),
    ("cancelled", "close", "cancelled"),
    ("error", "alert", "failed"),
];

const CATEGORIES: [(&str, &str, &str); 6] = [
    ("video", "video", "video"),
    ("audio", "audio", "audio"),
    ("document", "document", "documents"),
    ("archive", "archive", "archives"),
    ("program", "program", "programs"),
    ("other", "file", "other"),
];

#[component]
pub fn Sidebar() -> Element {
    let ui = use_context::<Ui>();
    let current = *ui.filter.read();
    let max_active = *ui.max_active.read();
    let low_ram = *ui.low_ram.read();

    let primary: Vec<Element> = PRIMARY
        .iter()
        .map(|&(id, icon, label)| {
            let count = ui.count_for(id);
            let active = current == id;
            rsx! {
                button {
                    key: "{id}",
                    class: "item",
                    r#type: "button",
                    "aria-current": if active { "true" } else { "false" },
                    onclick: move |_| ui.set_filter(id),
                    Icon { name: icon, size: 15 }
                    span { class: "label", "{ui.t(label)}" }
                    span { class: "count num", "{count}" }
                }
            }
        })
        .collect();

    let categories: Vec<Element> = CATEGORIES
        .iter()
        .map(|&(id, icon, label)| {
            let count = ui.count_for(id);
            let active = current == id;
            rsx! {
                button {
                    key: "{id}",
                    class: "item",
                    r#type: "button",
                    "aria-current": if active { "true" } else { "false" },
                    onclick: move |_| ui.set_filter(id),
                    Icon { name: icon, size: 15 }
                    span { class: "label", "{ui.t(label)}" }
                    span { class: "count num", "{count}" }
                }
            }
        })
        .collect();

    let parallel_value = if max_active == 0 {
        "∞".to_string()
    } else {
        max_active.to_string()
    };

    rsx! {
        aside { class: "sidebar", "data-c": "sidebar",
            nav { class: "group", "aria-label": "{ui.t(\"all\")}",
                {primary.into_iter()}
            }
            div { class: "divider" }
            div { class: "group",
                div { class: "group-title", "{ui.t(\"categories\")}" }
                {categories.into_iter()}
            }
            div { class: "spacer" }
            div { class: "parallel", title: "{ui.t(\"parallelHint\")}",
                span { class: "parallel-title", "{ui.t(\"parallel\")}" }
                div { class: "stepper-mini",
                    button {
                        r#type: "button",
                        "aria-label": "{ui.t(\"parallelFewer\")}",
                        disabled: max_active == 1,
                        onclick: move |_| {
                            let next = if max_active == 0 {
                                64
                            } else {
                                max_active.saturating_sub(1).max(1)
                            };
                            spawn(async move { ui.set_max_active(next).await; });
                        },
                        "-"
                    }
                    span { class: "num", "{parallel_value}" }
                    button {
                        r#type: "button",
                        "aria-label": "{ui.t(\"parallelMore\")}",
                        disabled: max_active == 0,
                        onclick: move |_| {
                            let next = if max_active >= 64 { 0 } else { max_active + 1 };
                            spawn(async move { ui.set_max_active(next).await; });
                        },
                        "+"
                    }
                }
            }
            div { class: "low-ram-card",
                div { class: "low-ram-text",
                    div { class: "low-ram-title", "{ui.t(\"lowRam\")}" }
                    div { class: "low-ram-hint", "{ui.t(\"lowRamHint\")}" }
                }
                button {
                    class: "switch",
                    r#type: "button",
                    role: "switch",
                    "aria-checked": if low_ram { "true" } else { "false" },
                    "aria-label": "{ui.t(\"lowRam\")}",
                    onclick: move |_| ui.toggle_low_ram(),
                }
            }
        }
    }
}
