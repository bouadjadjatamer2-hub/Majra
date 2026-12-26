use std::collections::HashSet;
use std::time::Duration;

use dioxus::prelude::*;
use majra_app::AppService;
use majra_core::{DownloadRequest, ProbeResult};

use crate::format::format_bytes;
use crate::icons::Icon;
use crate::state::Ui;

fn urls_of(links: &str) -> Vec<String> {
    links
        .lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn valid_url(value: &str) -> bool {
    if value.chars().any(char::is_whitespace) {
        return false;
    }
    match url::Url::parse(value) {
        Ok(parsed) => {
            matches!(parsed.scheme(), "http" | "https")
                && parsed.host_str().is_some_and(|host| !host.is_empty())
        }
        Err(_) => false,
    }
}

fn offer_id_for(ui: Ui, url: &str) -> Option<String> {
    let offer = ui.offer.peek().clone()?;
    if offer.url == url {
        Some(offer.id)
    } else {
        None
    }
}

fn toggle_interface(ui: Ui, id: String, mut auto: Signal<bool>, mut chosen: Signal<Vec<String>>) {
    let usable = ui
        .interfaces
        .peek()
        .iter()
        .find(|iface| iface.id == id)
        .is_some_and(|iface| iface.usable);
    if !usable {
        return;
    }
    auto.set(false);
    {
        let mut list = chosen.write();
        if let Some(index) = list.iter().position(|item| item == &id) {
            list.remove(index);
        } else {
            list.push(id);
        }
        if list.is_empty() {
            auto.set(true);
        }
    }
}

#[component]
pub fn AddDownloadDialog() -> Element {
    let ui = use_context::<Ui>();
    let downloads_folder = AppService::downloads_folder();

    let mut links = use_signal(|| ui.prefill_url.peek().clone().unwrap_or_default());
    let mut destination = use_signal(|| ui.settings.peek().default_destination.clone());
    let mut connections = use_signal(|| ui.effective_connections());
    let mut auto = use_signal(|| true);
    let mut chosen = use_signal(Vec::<String>::new);
    let mut extract = use_signal(|| ui.settings.peek().extract_by_default);
    let mut probe = use_signal(|| Option::<ProbeResult>::None);
    let mut probing = use_signal(|| false);
    let mut starting = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);
    let mut last_offer_id = use_signal(|| Option::<String>::None);

    use_hook(move || {
        ui.set_prefill_url(None);
        ui.refresh_interfaces(false);
        spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(4000)).await;
                ui.refresh_interfaces(true);
            }
        });
    });

    use_effect(move || {
        let _ = document::eval("document.getElementById('add-links')?.focus();");
    });

    use_effect(move || {
        let offer = ui.offer.read().clone();
        match offer {
            None => {
                if last_offer_id.peek().is_some() {
                    last_offer_id.set(None);
                }
            }
            Some(offer) => {
                if last_offer_id.peek().as_deref() == Some(offer.id.as_str()) {
                    return;
                }
                last_offer_id.set(Some(offer.id.clone()));
                links.set(offer.url.clone());
                probe.set(Some(offer.probe.clone()));
                error.set(None);
                let _ = document::eval("document.getElementById('add-links')?.focus();");
            }
        }
    });

    let links_val = links();
    let urls = urls_of(&links_val);
    let destination_val = destination();
    let connections_val = connections();
    let auto_val = auto();
    let chosen_val = chosen();
    let extract_val = extract();
    let probe_val = probe();
    let probing_val = probing();
    let starting_val = starting();
    let error_val = error();
    let offer = ui.offer.read().clone();
    let interfaces = ui.interfaces.read().clone();
    let settings = ui.settings.read().clone();
    let recommended = ui
        .system_profile
        .read()
        .as_ref()
        .map(|profile| profile.recommended_connections);

    let usable: Vec<_> = interfaces
        .iter()
        .filter(|iface| iface.id != "auto" && iface.usable)
        .cloned()
        .collect();
    let chosen_networks: Vec<String> = usable
        .iter()
        .filter(|iface| !auto_val && chosen_val.contains(&iface.id))
        .filter_map(|iface| iface.network.clone())
        .collect();
    let unique_networks: HashSet<&String> = chosen_networks.iter().collect();
    let same_network = chosen_networks.len() > 1 && unique_networks.len() < chosen_networks.len();

    let iface_rows: Vec<Element> = interfaces
        .iter()
        .filter(|iface| iface.id != "auto")
        .map(|iface| {
            let is_chosen = chosen_val.contains(&iface.id);
            let shared = same_network && is_chosen;
            let mut classes = String::from("iface");
            if shared {
                classes.push_str(" shared");
            }
            if !iface.usable {
                classes.push_str(" unusable");
            }
            let title = if iface.usable {
                iface.address.clone()
            } else {
                ui.t("noRouteHint").to_string()
            };
            let address = iface
                .network
                .clone()
                .unwrap_or_else(|| iface.address.clone());
            let toggle_id = iface.id.clone();
            let disabled = !iface.usable;
            let checked = !auto_val && is_chosen;
            let is_default = iface.is_default;
            let not_usable = !iface.usable;
            rsx! {
                label {
                    key: "{iface.id}",
                    class: "{classes}",
                    title: "{title}",
                    input {
                        r#type: "checkbox",
                        disabled: disabled,
                        checked: checked,
                        onchange: move |_| {
                            toggle_interface(ui, toggle_id.clone(), auto, chosen);
                        },
                    }
                    span { class: "iface-name",
                        "{iface.name}"
                        if is_default {
                            span { class: "tag", "{ui.t(\"defaultAdapter\")}" }
                        }
                        if not_usable {
                            span { class: "tag dead", "{ui.t(\"noRoute\")}" }
                        }
                    }
                    span { class: "iface-addr num", "{address}" }
                }
            }
        })
        .collect();

    let no_usable = usable.is_empty();

    rsx! {
        div {
            class: "overlay",
            "data-c": "add",
            role: "presentation",
            onclick: move |_| ui.close_add(),
            div {
                class: "dialog",
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: "add-title",
                onclick: move |event| event.stop_propagation(),
                header { class: "dialog-head",
                    div { class: "title",
                        span { class: "mark", Icon { name: "plus", size: 15, stroke: 2.2 } }
                        h2 { id: "add-title", "{ui.t(\"newDownloadTitle\")}" }
                    }
                    button {
                        class: "icon-btn",
                        r#type: "button",
                        aria_label: "{ui.t(\"cancel\")}",
                        onclick: move |_| ui.close_add(),
                        Icon { name: "close", size: 14 }
                    }
                }

                div { class: "dialog-body",
                    if let Some(offer) = offer {
                        div { class: "offer",
                            span { class: "offer-mark", Icon { name: "link", size: 14 } }
                            span { class: "offer-text",
                                b { "{ui.t(\"browserOffer\")}" }
                                if let Some(from) = offer.from {
                                    span { class: "offer-from", "{from}" }
                                }
                                span { class: "hint", "{ui.t(\"browserOfferHint\")}" }
                            }
                        }
                    }

                    div { class: "field",
                        div { class: "field-head",
                            label { class: "field-label", r#for: "add-links", "{ui.t(\"links\")}" }
                            button {
                                class: "link-btn",
                                r#type: "button",
                                onclick: move |_| match ui.service().read_clipboard() {
                                    Ok(text) if !text.trim().is_empty() => {
                                        let trimmed = text.trim();
                                        let current = links.peek().trim().to_string();
                                        links.set(if current.is_empty() {
                                            trimmed.to_string()
                                        } else {
                                            format!("{current}\n{trimmed}")
                                        });
                                        error.set(None);
                                    }
                                    Ok(_) => {}
                                    Err(_) => error.set(Some(ui.t("pasteFailed").to_string())),
                                },
                                "{ui.t(\"paste\")}"
                            }
                        }
                        textarea {
                            id: "add-links",
                            class: "textarea",
                            rows: "3",
                            placeholder: "https://example.com/file.zip",
                            spellcheck: "false",
                            value: "{links_val}",
                            oninput: move |event| {
                                let value = event.value();
                                let first = urls_of(&value).into_iter().next();
                                let stale = probe
                                    .peek()
                                    .as_ref()
                                    .is_some_and(|probe| Some(&probe.requested_url) != first.as_ref());
                                if stale {
                                    probe.set(None);
                                }
                                links.set(value);
                            },
                        }
                        span { class: "hint", "{ui.t(\"linksHint\")}" }
                    }

                    div { class: "row",
                        div { class: "field grow",
                            label { class: "field-label", r#for: "add-dest", "{ui.t(\"destination\")}" }
                            div { class: "input-with-icon",
                                Icon { name: "folder", size: 14 }
                                input {
                                    id: "add-dest",
                                    class: "input bare",
                                    value: "{destination_val}",
                                    placeholder: "{downloads_folder}",
                                    spellcheck: "false",
                                    dir: "ltr",
                                    oninput: move |event| destination.set(event.value()),
                                }
                            }
                            span { class: "hint", "{ui.t(\"destinationHint\")}" }
                        }

                        div { class: "field conn",
                            label { class: "field-label", r#for: "add-conn", "{ui.t(\"connections\")}" }
                            div { class: "stepper",
                                input {
                                    id: "add-conn",
                                    r#type: "range",
                                    min: "1",
                                    max: "32",
                                    step: "1",
                                    value: "{connections_val}",
                                    oninput: move |event| {
                                        if let Ok(parsed) = event.value().parse::<u32>() {
                                            connections.set(parsed.clamp(1, 32));
                                        }
                                    },
                                }
                                span { class: "num value", "{connections_val}" }
                            }
                            span { class: "hint",
                                "{ui.t(\"connectionsHint\")}"
                                if settings.auto_tune {
                                    if let Some(recommended) = recommended {
                                        " · {ui.t(\"recommended\")}: "
                                        span { class: "num", "{recommended}" }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "field",
                        div { class: "field-head",
                            span { class: "field-label", "{ui.t(\"interfaces\")}" }
                            button {
                                class: "link-btn",
                                r#type: "button",
                                onclick: move |_| {
                                    let ids: Vec<String> = ui
                                        .interfaces
                                        .peek()
                                        .iter()
                                        .filter(|iface| iface.id != "auto" && iface.usable)
                                        .map(|iface| iface.id.clone())
                                        .collect();
                                    auto.set(ids.is_empty());
                                    chosen.set(ids);
                                },
                                "{ui.t(\"allInterfaces\")}"
                            }
                        }
                        label { class: "iface auto",
                            input {
                                r#type: "checkbox",
                                checked: auto_val,
                                onchange: move |event| auto.set(event.checked()),
                            }
                            span { class: "iface-name", "{ui.t(\"auto\")}" }
                            span { class: "iface-addr", "{ui.t(\"autoHint\")}" }
                        }
                        div { class: "ifaces", {iface_rows.into_iter()} }
                        if no_usable {
                            div { class: "warn",
                                Icon { name: "alert", size: 13 }
                                span { "{ui.t(\"noUsableInterfaces\")}" }
                            }
                        }
                        if same_network {
                            div { class: "warn",
                                Icon { name: "alert", size: 13 }
                                span { "{ui.t(\"sameNetworkHint\")}" }
                            }
                        }
                        span { class: "hint", "{ui.t(\"interfacesHint\")}" }
                    }

                    label { class: "toggle",
                        input {
                            r#type: "checkbox",
                            checked: extract_val,
                            onchange: move |event| extract.set(event.checked()),
                        }
                        span { class: "toggle-text",
                            b { "{ui.t(\"extract\")}" }
                            span { class: "hint", "{ui.t(\"extractHint\")}" }
                        }
                    }

                    if let Some(probe) = probe_val {
                        div { class: "probe",
                            div { class: "probe-row",
                                span { "{ui.t(\"fileName\")}" }
                                b { title: "{probe.file_name}", "{probe.file_name}" }
                            }
                            div { class: "probe-row",
                                span { "{ui.t(\"size\")}" }
                                b { class: "num",
                                    "{probe.total_bytes.map(|total| format_bytes(total as f64, 1)).unwrap_or_else(|| \"—\".to_string())}"
                                }
                            }
                            div { class: "probe-row",
                                span { "{ui.t(\"ranges\")}" }
                                b { class: if probe.supports_ranges { "ok" } else { "" },
                                    if probe.supports_ranges {
                                        "{ui.t(\"yes\")}"
                                    } else {
                                        "{ui.t(\"no\")}"
                                    }
                                }
                            }
                            div { class: "probe-row",
                                span { "{ui.t(\"type\")}" }
                                b { title: "{probe.content_type.as_deref().unwrap_or(\"\")}",
                                    "{probe.content_type.as_deref().unwrap_or(\"—\")}"
                                }
                            }
                        }
                    }

                    if let Some(error) = error_val {
                        div { class: "error",
                            Icon { name: "alert", size: 14 }
                            span { "{error}" }
                        }
                    }
                }

                footer { class: "dialog-foot",
                    button {
                        class: "btn",
                        r#type: "button",
                        disabled: probing_val || urls.is_empty(),
                        onclick: move |_| {
                            spawn(async move {
                                error.set(None);
                                probe.set(None);
                                let list = urls_of(&links.peek());
                                let Some(first) = list.into_iter().next() else {
                                    error.set(Some(ui.t("linksRequired").to_string()));
                                    return;
                                };
                                if !valid_url(&first) {
                                    error.set(Some(ui.t("invalidLink").to_string()));
                                    return;
                                }
                                probing.set(true);
                                let offer_id = offer_id_for(ui, &first);
                                match ui.probe_link(first, offer_id).await {
                                    Ok(result) => probe.set(Some(result)),
                                    Err(failure) => error.set(Some(format!(
                                        "{}: {}",
                                        ui.t("probeFailed"),
                                        failure
                                    ))),
                                }
                                probing.set(false);
                            });
                        },
                        Icon { name: "search", size: 13 }
                        if probing_val {
                            "{ui.t(\"checking\")}"
                        } else {
                            "{ui.t(\"check\")}"
                        }
                    }
                    span { class: "flex" }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| ui.close_add(),
                        "{ui.t(\"cancel\")}"
                    }
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        disabled: starting_val || urls.is_empty(),
                        onclick: move |_| {
                            spawn(async move {
                                error.set(None);
                                let list = urls_of(&links.peek());
                                if list.is_empty() {
                                    error.set(Some(ui.t("linksRequired").to_string()));
                                    return;
                                }
                                if let Some(invalid) = list.iter().find(|url| !valid_url(url)) {
                                    error.set(Some(format!(
                                        "{} {}",
                                        ui.t("invalidLink"),
                                        invalid
                                    )));
                                    return;
                                }
                                starting.set(true);
                                let dest = destination.peek().trim().to_string();
                                let conns = *connections.peek();
                                let extract_flag = *extract.peek();
                                let interface_ids: Vec<String> = if *auto.peek() {
                                    Vec::new()
                                } else {
                                    chosen.peek().clone()
                                };
                                let mut failed = false;
                                for url in list {
                                    let offer_id = offer_id_for(ui, &url);
                                    let request = DownloadRequest {
                                        url,
                                        destination: dest.clone(),
                                        connections: conns,
                                        interface_ids: interface_ids.clone(),
                                        block_size: None,
                                        extract: extract_flag,
                                        file_name: None,
                                        browser: None,
                                    };
                                    if let Err(failure) = ui.add_download(request, offer_id).await {
                                        error.set(Some(format!(
                                            "{}: {}",
                                            ui.t("startFailed"),
                                            failure
                                        )));
                                        failed = true;
                                        break;
                                    }
                                }
                                starting.set(false);
                                if !failed {
                                    ui.close_add();
                                }
                            });
                        },
                        Icon { name: "download", size: 14 }
                        "{ui.t(\"start\")}"
                    }
                }
            }
        }
    }
}
