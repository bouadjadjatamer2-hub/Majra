use dioxus::prelude::*;

use crate::i18n::fill;
use crate::icons::Icon;
use crate::state::Ui;

#[component]
pub fn UpdateDialog() -> Element {
    let ui = use_context::<Ui>();

    let state = *ui.update_state.read();
    let busy = matches!(state, "downloading" | "installing");
    let installing = state == "installing";
    let version = ui.update_version.read().clone();
    let current = ui.version.read().clone();
    let notes = ui.update_notes.read().clone();
    let progress = *ui.update_progress.read();
    let error = ui.update_error.read().clone();
    let notes_preview: String = notes.chars().take(4000).collect();
    let current_line = fill(ui.t("updateCurrent"), "{v}", &current);
    let progress_text = fill(ui.t("updateProgress"), "{p}", &progress.to_string());

    let close = move || ui.dismiss_update();

    rsx! {
        div {
            class: "overlay",
            "data-c": "update",
            role: "presentation",
            onclick: move |_| close(),
            div {
                class: "dialog",
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: "update-title",
                onclick: move |event| event.stop_propagation(),
                header { class: "dialog-head",
                    div { class: "title",
                        span { class: "mark", Icon { name: "download", size: 15, stroke: 2.0 } }
                        div {
                            h2 { id: "update-title", "{ui.t(\"updateAvailable\")}" }
                            span { class: "sub", "v{version}" }
                        }
                    }
                    button {
                        class: "icon-btn",
                        r#type: "button",
                        aria_label: "{ui.t(\"close\")}",
                        disabled: busy,
                        onclick: move |_| close(),
                        Icon { name: "close", size: 14 }
                    }
                }

                div { class: "dialog-body",
                    p { class: "line", "{current_line}" }

                    if !notes_preview.is_empty() {
                        div { class: "notes",
                            b { "{ui.t(\"updateNotes\")}" }
                            pre { "{notes_preview}" }
                        }
                    }

                    if busy {
                        div {
                            class: "progress",
                            role: "progressbar",
                            aria_valuemin: "0",
                            aria_valuemax: "100",
                            aria_valuenow: "{progress}",
                            aria_label: "{ui.t(\"updateDownloading\")}",
                            span { style: "width: {progress}%" }
                        }
                        span { class: "state",
                            if installing {
                                "{ui.t(\"updateInstalling\")}"
                            } else {
                                "{ui.t(\"updateDownloading\")} · {progress_text}"
                            }
                        }
                    } else if state == "error" {
                        div { class: "error", role: "alert",
                            Icon { name: "alert", size: 13 }
                            span { "{ui.t(\"updateFailed\")} {error}" }
                        }
                    } else {
                        span { class: "state hint", "{ui.t(\"updateAvailableHint\")}" }
                    }
                }

                footer { class: "dialog-foot",
                    span { class: "flex" }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        disabled: busy,
                        onclick: move |_| close(),
                        "{ui.t(\"updateLater\")}"
                    }
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        disabled: busy,
                        onclick: move |_| {
                            spawn(async move { ui.install_update().await; });
                        },
                        Icon { name: "download", size: 13 }
                        if installing {
                            "{ui.t(\"updateInstallingShort\")}"
                        } else {
                            "{ui.t(\"updateNow\")}"
                        }
                    }
                }
            }
        }
    }
}
