use dioxus::prelude::*;

use crate::i18n::Lang;
use crate::icons::Icon;
use crate::state::Ui;

#[component]
pub fn TitleBar() -> Element {
    let ui = use_context::<Ui>();
    let descriptor = if *ui.lang.read() == Lang::Ar {
        "مُدير التحميل"
    } else {
        "download canal"
    };
    rsx! {
        header {
            class: "titlebar",
            "data-c": "titlebar",
            onmousedown: move |_| dioxus::desktop::window().drag(),
            div { class: "brand",
                span { class: "mark",
                    svg {
                        view_box: "0 0 32 32",
                        width: "22",
                        height: "22",
                        "aria-hidden": "true",
                        defs {
                            linearGradient { id: "majra-mark", x1: "0", y1: "0", x2: "32", y2: "32",
                                stop { "stop-color": "#ffc46b" }
                                stop { offset: "1", "stop-color": "#dd8618" }
                            }
                        }
                        rect { x: "1", y: "1", width: "30", height: "30", rx: "9", fill: "url(#majra-mark)" }
                        path {
                            d: "M7 11.5c3.6 0 4.6 4.5 9 4.5s5.4-4.5 9-4.5",
                            fill: "none",
                            stroke: "#1d1404",
                            "stroke-width": "2.2",
                            "stroke-linecap": "round",
                        }
                        path {
                            d: "M7 19c3.6 0 4.6 4.5 9 4.5s5.4-4.5 9-4.5",
                            fill: "none",
                            stroke: "#1d1404",
                            "stroke-opacity": ".55",
                            "stroke-width": "2.2",
                            "stroke-linecap": "round",
                        }
                    }
                }
                span { class: "name", "Majra" }
                span { class: "descriptor", "{descriptor}" }
            }
            div { class: "meta" }
            div {
                class: "controls",
                onmousedown: move |event| event.stop_propagation(),
                button {
                    class: "win",
                    r#type: "button",
                    "aria-label": "{ui.t(\"minimize\")}",
                    title: "{ui.t(\"minimize\")}",
                    onclick: move |_| dioxus::desktop::window().set_minimized(true),
                    Icon { name: "minimize", size: 14 }
                }
                button {
                    class: "win",
                    r#type: "button",
                    "aria-label": "{ui.t(\"maximize\")}",
                    title: "{ui.t(\"maximize\")}",
                    onclick: move |_| dioxus::desktop::window().toggle_maximized(),
                    Icon { name: "maximize", size: 13 }
                }
                button {
                    class: "win close",
                    r#type: "button",
                    "aria-label": "{ui.t(\"close\")}",
                    title: "{ui.t(\"close\")}",
                    onclick: move |_| ui.request_close(),
                    Icon { name: "close", size: 14 }
                }
            }
        }
    }
}
