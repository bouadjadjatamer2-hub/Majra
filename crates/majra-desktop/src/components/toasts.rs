use dioxus::prelude::*;

use crate::icons::Icon;
use crate::state::Ui;

#[component]
pub fn Toasts() -> Element {
    let ui = use_context::<Ui>();
    let toasts = ui.toasts.read().clone();

    let items: Vec<Element> = toasts
        .into_iter()
        .map(|toast| {
            let id = toast.id;
            let icon = if toast.kind == "error" {
                "alert"
            } else {
                "check"
            };
            let action = toast.action.map(|action| {
                let run = action.run.clone();
                let label = action.label.clone();
                (label, run)
            });
            rsx! {
                div { key: "{id}", class: "toast", "data-kind": "{toast.kind}",
                    Icon { name: icon, size: 14 }
                    span { class: "toast-text", "{toast.text}" }
                    if let Some((label, run)) = action {
                        button {
                            class: "toast-action",
                            r#type: "button",
                            onclick: move |_| {
                                run();
                                ui.dismiss_toast(id);
                            },
                            "{label}"
                        }
                    }
                    button {
                        class: "icon-btn",
                        r#type: "button",
                        aria_label: "{ui.t(\"dismiss\")}",
                        onclick: move |_| ui.dismiss_toast(id),
                        Icon { name: "close", size: 12 }
                    }
                }
            }
        })
        .collect();

    rsx! {
        div { class: "toasts", aria_live: "polite", {items.into_iter()} }
    }
}
