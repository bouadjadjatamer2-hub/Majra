use dioxus::prelude::*;

use crate::format::format_speed;
use crate::i18n::Lang;
use crate::icons::Icon;
use crate::state::Ui;

#[component]
pub fn StatusBar() -> Element {
    let ui = use_context::<Ui>();
    let active = ui.active_count();
    let total_speed = ui.total_speed();
    let total = ui.downloads.read().len();
    let low_ram = *ui.low_ram.read();
    let theme = *ui.theme.read();
    let lang = *ui.lang.read();
    let version = ui.version.read().clone();
    let theme_icon = if theme == "dark" { "sun" } else { "moon" };
    let other_lang = if lang == Lang::En {
        "العربية"
    } else {
        "English"
    };
    let live_class = if active > 0 { "live on" } else { "live" };

    rsx! {
        footer { class: "statusbar", "data-c": "status",
            div { class: "side left",
                span { class: "{live_class}" }
                span { class: "num strong", "{format_speed(total_speed)}" }
                span { class: "muted",
                    "· {active} {ui.t(\"active\")} · {total} {ui.t(\"total\")}"
                }
            }
            div { class: "side center",
                if low_ram {
                    span { class: "chip", "data-tone": "ok", "{ui.t(\"lowRam\")}" }
                }
            }
            div { class: "side right",
                button {
                    class: "tool",
                    r#type: "button",
                    title: "{ui.t(\"theme\")}",
                    "aria-label": "{ui.t(\"theme\")}",
                    onclick: move |_| ui.toggle_theme(),
                    Icon { name: theme_icon, size: 13 }
                }
                button {
                    class: "tool lang",
                    r#type: "button",
                    title: "{ui.t(\"language\")}",
                    "aria-label": "{ui.t(\"language\")}",
                    onclick: move |_| ui.toggle_lang(),
                    Icon { name: "globe", size: 13 }
                    span { "{other_lang}" }
                }
                span { class: "version num", "{version}" }
            }
        }
    }
}
