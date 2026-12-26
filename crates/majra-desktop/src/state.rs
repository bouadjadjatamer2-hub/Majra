//! Window state and actions, ported from `state.svelte.ts` without the demo fallback.
//!
//! Every field lives in a Dioxus signal and `Ui` is `Copy` (signals are handles), so event
//! handlers can capture it freely. Nothing here uses the network except the updater calls,
//! which already live in `majra-app`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dioxus::prelude::*;
use majra_app::updater::{self, UpdateRelease};
use majra_app::{AppEvent, AppService, BridgeStatus, Settings, SystemProfile};
use majra_core::bridge::BridgeOffer;
use majra_core::{
    DownloadEvent, DownloadRequest, DownloadSnapshot, DownloadStatus, InterfaceInfo, ProbeResult,
};

use crate::format::category_of;
use crate::i18n::{fill, tr, Lang};
use crate::prefs::{self, UiPrefs};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterfaceTest {
    pub state: &'static str,
    pub latency: Option<u64>,
    pub error: Option<&'static str>,
}

#[derive(Clone)]
pub struct ToastAction {
    pub label: String,
    pub run: Rc<dyn Fn()>,
}

impl ToastAction {
    pub fn new(label: String, run: impl Fn() + 'static) -> Self {
        Self {
            label,
            run: Rc::new(run),
        }
    }
}

#[derive(Clone)]
pub struct Toast {
    pub id: u64,
    pub kind: &'static str,
    pub text: String,
    pub action: Option<ToastAction>,
}

/// Ctrl+S bridge: the window key handler bumps the counter and the open settings
/// dialog saves when it changes.
#[derive(Clone, Copy)]
pub struct SaveTicket(pub Signal<u32>);

#[derive(Clone, Copy)]
pub struct Ui {
    service: Signal<Arc<AppService>>,
    pub downloads: Signal<Vec<DownloadSnapshot>>,
    pub selected_id: Signal<Option<String>>,
    pub query: Signal<String>,
    pub filter: Signal<&'static str>,
    pub interfaces: Signal<Vec<InterfaceInfo>>,
    pub offer: Signal<Option<BridgeOffer>>,
    pub details_open: Signal<bool>,
    pub low_ram: Signal<bool>,
    pub max_active: Signal<u32>,
    pub settings: Signal<Settings>,
    pub show_add: Signal<bool>,
    pub show_settings: Signal<bool>,
    pub show_update: Signal<bool>,
    pub update_state: Signal<&'static str>,
    pub update_version: Signal<String>,
    pub update_notes: Signal<String>,
    pub update_progress: Signal<u8>,
    pub update_error: Signal<String>,
    pub update_dismissed: Signal<bool>,
    pub pending_update: Signal<Option<UpdateRelease>>,
    pub system_profile: Signal<Option<SystemProfile>>,
    pub prefill_url: Signal<Option<String>>,
    pub settings_path: Signal<String>,
    pub data_folder: Signal<String>,
    pub version: Signal<String>,
    pub bridge: Signal<Option<BridgeStatus>>,
    pub interface_tests: Signal<HashMap<String, InterfaceTest>>,
    pub speed_history: Signal<HashMap<String, Vec<f64>>>,
    pub toasts: Signal<Vec<Toast>>,
    pub theme: Signal<&'static str>,
    pub lang: Signal<Lang>,
    /// Rows removed from the list this session, so a late cancel event cannot bring one
    /// back as a ghost.
    dismissed_ids: Signal<HashSet<String>>,
    last_clipboard: Signal<String>,
    loaded: Signal<bool>,
    toast_seq: Signal<u64>,
}

fn status_key(status: DownloadStatus) -> &'static str {
    match status {
        DownloadStatus::Queued => "queued",
        DownloadStatus::Downloading => "downloading",
        DownloadStatus::Paused => "paused",
        DownloadStatus::Completed => "completed",
        DownloadStatus::Cancelled => "cancelled",
        DownloadStatus::Error => "error",
    }
}

fn matches_filter(download: &DownloadSnapshot, filter: &str) -> bool {
    match filter {
        "all" => true,
        "downloading" | "queued" | "paused" | "completed" | "cancelled" | "error" => {
            status_key(download.status) == filter
        }
        other => category_of(&download.file_name).as_str() == other,
    }
}

fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        text.get(prefix.len()..)
    } else {
        None
    }
}

/// The old clipboard gate: one `http(s)://` token with no whitespace.
pub fn is_link(text: &str) -> bool {
    let text = text.trim();
    let rest = strip_prefix_ci(text, "http://").or_else(|| strip_prefix_ci(text, "https://"));
    matches!(rest, Some(rest) if !rest.is_empty() && !rest.chars().any(char::is_whitespace))
}

/// Bring the main window back from the tray.
pub fn show_main_window() {
    let window = dioxus::desktop::window();
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

impl Ui {
    pub fn new(service: Arc<AppService>, prefs: UiPrefs) -> Self {
        let theme: &'static str = if prefs.theme.eq_ignore_ascii_case("light") {
            "light"
        } else {
            "dark"
        };
        let lang = match prefs.lang.as_str() {
            "ar" => Lang::Ar,
            _ => Lang::En,
        };
        let version = service.version.clone();
        let data_folder = AppService::data_folder();
        Self {
            service: Signal::new(service),
            downloads: Signal::new(Vec::new()),
            selected_id: Signal::new(None),
            query: Signal::new(String::new()),
            filter: Signal::new("all"),
            interfaces: Signal::new(Vec::new()),
            offer: Signal::new(None),
            details_open: Signal::new(true),
            low_ram: Signal::new(prefs.low_ram),
            max_active: Signal::new(0),
            settings: Signal::new(Settings::default()),
            show_add: Signal::new(false),
            show_settings: Signal::new(false),
            show_update: Signal::new(false),
            update_state: Signal::new("idle"),
            update_version: Signal::new(String::new()),
            update_notes: Signal::new(String::new()),
            update_progress: Signal::new(0),
            update_error: Signal::new(String::new()),
            update_dismissed: Signal::new(false),
            pending_update: Signal::new(None),
            system_profile: Signal::new(None),
            prefill_url: Signal::new(None),
            settings_path: Signal::new(String::new()),
            data_folder: Signal::new(data_folder),
            version: Signal::new(version),
            bridge: Signal::new(None),
            interface_tests: Signal::new(HashMap::new()),
            speed_history: Signal::new(HashMap::new()),
            toasts: Signal::new(Vec::new()),
            theme: Signal::new(theme),
            lang: Signal::new(lang),
            dismissed_ids: Signal::new(HashSet::new()),
            last_clipboard: Signal::new(String::new()),
            loaded: Signal::new(false),
            toast_seq: Signal::new(0),
        }
    }

    pub fn service(&self) -> Arc<AppService> {
        self.service.peek().clone()
    }

    pub fn t(&self, key: &'static str) -> &'static str {
        tr(*self.lang.read(), key)
    }

    pub fn selected(&self) -> Option<DownloadSnapshot> {
        let id = self.selected_id.read().clone()?;
        self.downloads
            .read()
            .iter()
            .find(|download| download.id == id)
            .cloned()
    }

    pub fn find_download(&self, id: &str) -> Option<DownloadSnapshot> {
        self.downloads
            .read()
            .iter()
            .find(|download| download.id == id)
            .cloned()
    }

    pub fn active_count(&self) -> usize {
        self.downloads
            .read()
            .iter()
            .filter(|download| download.status == DownloadStatus::Downloading)
            .count()
    }

    pub fn total_speed(&self) -> f64 {
        self.downloads
            .read()
            .iter()
            .filter(|download| download.status == DownloadStatus::Downloading)
            .map(|download| download.speed_bytes_per_sec)
            .sum()
    }

    pub fn paused_count(&self) -> usize {
        self.downloads
            .read()
            .iter()
            .filter(|download| {
                matches!(
                    download.status,
                    DownloadStatus::Paused | DownloadStatus::Error
                )
            })
            .count()
    }

    pub fn effective_connections(&self) -> u32 {
        let settings = self.settings.read();
        let fallback = settings.default_connections.clamp(1, 32);
        if settings.auto_tune {
            self.system_profile
                .read()
                .as_ref()
                .map(|profile| profile.recommended_connections.clamp(1, 32))
                .unwrap_or(fallback)
        } else {
            fallback
        }
    }

    pub fn visible_downloads(&self) -> Vec<DownloadSnapshot> {
        let query = self.query.read().trim().to_lowercase();
        let filter = *self.filter.read();
        self.downloads
            .read()
            .iter()
            .filter(|download| {
                if !matches_filter(download, filter) {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                format!("{} {}", download.file_name, download.url)
                    .to_lowercase()
                    .contains(&query)
            })
            .cloned()
            .collect()
    }

    pub fn count_for(&self, filter: &str) -> usize {
        if filter == "all" {
            return self.downloads.read().len();
        }
        self.downloads
            .read()
            .iter()
            .filter(|download| matches_filter(download, filter))
            .count()
    }

    pub fn current_settings(&self) -> Settings {
        self.settings.read().clone()
    }

    // ----- small setters so handlers do not have to make signals mutable by hand -----

    pub fn set_selected_id(&self, id: Option<String>) {
        let mut signal = self.selected_id;
        signal.set(id);
    }

    pub fn set_query(&self, value: String) {
        let mut signal = self.query;
        signal.set(value);
    }

    pub fn set_filter(&self, value: &'static str) {
        let mut signal = self.filter;
        signal.set(value);
    }

    pub fn set_details_open(&self, value: bool) {
        let mut signal = self.details_open;
        signal.set(value);
    }

    pub fn set_show_add(&self, value: bool) {
        let mut signal = self.show_add;
        signal.set(value);
    }

    pub fn set_show_settings(&self, value: bool) {
        let mut signal = self.show_settings;
        signal.set(value);
    }

    pub fn set_show_update(&self, value: bool) {
        let mut signal = self.show_update;
        signal.set(value);
    }

    pub fn set_update_state(&self, value: &'static str) {
        let mut signal = self.update_state;
        signal.set(value);
    }

    pub fn set_update_progress(&self, value: u8) {
        let mut signal = self.update_progress;
        signal.set(value);
    }

    pub fn set_update_error(&self, value: &str) {
        let mut signal = self.update_error;
        signal.set(value.to_string());
    }

    pub fn set_prefill_url(&self, value: Option<String>) {
        let mut signal = self.prefill_url;
        signal.set(value);
    }

    fn set_bridge(&self, value: Option<BridgeStatus>) {
        let mut signal = self.bridge;
        signal.set(value);
    }

    fn set_system_profile(&self, value: Option<SystemProfile>) {
        let mut signal = self.system_profile;
        signal.set(value);
    }

    fn set_settings_path(&self, value: String) {
        let mut signal = self.settings_path;
        signal.set(value);
    }

    fn set_data_folder(&self, value: String) {
        let mut signal = self.data_folder;
        signal.set(value);
    }

    fn set_loaded(&self, value: bool) {
        let mut signal = self.loaded;
        signal.set(value);
    }

    fn set_last_clipboard(&self, value: String) {
        let mut signal = self.last_clipboard;
        signal.set(value);
    }

    // ----- startup -----

    pub async fn init(&self) {
        let service = self.service();
        let interfaces = service.list_interfaces();
        let settings = service.get_settings();
        let downloads = service.list_downloads();
        let bridge = service.bridge_status();
        let settings_path = service.settings_path();
        let data_folder = AppService::data_folder();
        let system_profile = service.system_profile();

        {
            let mut signal = self.interfaces;
            signal.set(interfaces);
        }
        {
            let mut signal = self.interface_tests;
            signal.set(HashMap::new());
        }
        self.apply_settings(settings);
        let first_id = downloads.first().map(|download| download.id.clone());
        {
            let mut signal = self.downloads;
            signal.set(downloads);
        }
        self.set_selected_id(first_id);
        self.set_bridge(Some(bridge));
        self.set_settings_path(settings_path);
        self.set_data_folder(data_folder);
        self.set_system_profile(Some(system_profile));
        self.set_loaded(true);
    }

    pub fn apply_settings(&self, saved: Settings) {
        let saved = saved.sanitized();
        let max_active = saved.max_active;
        {
            let mut signal = self.settings;
            signal.set(saved);
        }
        {
            let mut signal = self.max_active;
            signal.set(max_active);
        }
    }

    pub fn save_settings(&self, next: Settings) -> bool {
        match self.service().save_settings(next) {
            Ok(saved) => {
                self.apply_settings(saved);
                true
            }
            Err(error) => {
                self.toast("error", &error, None, 5200);
                false
            }
        }
    }

    // ----- updater -----

    pub async fn check_for_updates(&self, manual: bool) {
        if matches!(
            *self.update_state.peek(),
            "checking" | "downloading" | "installing"
        ) {
            return;
        }
        self.set_update_state("checking");
        self.set_update_error("");
        let version = self.version.peek().clone();
        match updater::check(updater::DEFAULT_ENDPOINT, &version).await {
            Ok(None) => {
                self.set_update_state("idle");
                if manual {
                    self.toast("info", self.t("updateLatest"), None, 5200);
                }
            }
            Ok(Some(release)) => {
                let version = release.version.trim().to_string();
                let notes = release.notes.trim().to_string();
                {
                    let mut signal = self.update_version;
                    signal.set(version);
                }
                {
                    let mut signal = self.update_notes;
                    signal.set(notes);
                }
                {
                    let mut signal = self.pending_update;
                    signal.set(Some(release));
                }
                self.set_update_state("available");
                if manual {
                    let mut signal = self.update_dismissed;
                    signal.set(false);
                }
                if !*self.update_dismissed.peek() {
                    self.set_show_update(true);
                }
            }
            Err(error) => {
                self.set_update_state("error");
                self.set_update_error(&error);
                if manual {
                    let text = format!("{} {}", self.t("updateFailed"), error);
                    self.toast("error", &text, None, 5200);
                }
            }
        }
    }

    pub async fn install_update(&self) {
        let pending = self.pending_update.read().clone();
        let Some(release) = pending else {
            return;
        };
        if matches!(*self.update_state.peek(), "downloading" | "installing") {
            return;
        }
        self.set_update_state("downloading");
        self.set_update_progress(0);
        self.set_update_error("");
        let key = match updater::parse_public_key(updater::PUBLIC_KEY) {
            Ok(key) => key,
            Err(error) => {
                self.set_update_state("error");
                self.set_update_error(&error);
                return;
            }
        };
        let ui = *self;
        let directory = updater::update_dir();
        let result = updater::download_verified(&release, &key, &directory, move |percent| {
            ui.set_update_progress(percent);
        })
        .await;
        match result {
            Ok(path) => {
                self.set_update_state("installing");
                self.set_update_progress(100);
                match updater::install_verified(&path) {
                    Ok(()) => {
                        self.service().pause_all().await;
                        std::process::exit(0);
                    }
                    Err(error) => {
                        self.set_update_state("error");
                        self.set_update_error(&error);
                    }
                }
            }
            Err(error) => {
                self.set_update_state("error");
                self.set_update_error(&error);
            }
        }
    }

    pub fn dismiss_update(&self) {
        if !*self.show_update.peek() {
            return;
        }
        if matches!(*self.update_state.peek(), "downloading" | "installing") {
            return;
        }
        self.set_show_update(false);
        if *self.update_state.peek() != "available" {
            return;
        }
        {
            let mut signal = self.update_dismissed;
            signal.set(true);
        }
        let version = self.update_version.peek().clone();
        let text = fill(self.t("updateWaiting"), "{v}", &version);
        let label = self.t("updateNow").to_string();
        let ui = *self;
        let action = ToastAction::new(label, move || {
            ui.set_show_update(true);
        });
        self.toast("info", &text, Some(action), 5200);
    }

    // ----- interfaces -----

    pub fn refresh_interfaces(&self, _quiet: bool) {
        let interfaces = self.service().list_interfaces();
        {
            let mut signal = self.interfaces;
            signal.set(interfaces);
        }
        {
            let mut signal = self.interface_tests;
            signal.set(HashMap::new());
        }
    }

    pub fn refresh_bridge(&self) {
        self.set_bridge(Some(self.service().bridge_status()));
    }

    pub async fn test_interface(&self, interface: InterfaceInfo) {
        let id = interface.id.clone();
        {
            let mut signal = self.interface_tests;
            signal.write().insert(
                id.clone(),
                InterfaceTest {
                    state: "testing",
                    latency: None,
                    error: None,
                },
            );
        }
        let result = self.service().test_interface(&interface.address).await;
        let entry = match result {
            Ok(latency) => InterfaceTest {
                state: "ok",
                latency: Some(latency),
                error: None,
            },
            Err(_) => InterfaceTest {
                state: "fail",
                latency: None,
                error: None,
            },
        };
        {
            let mut signal = self.interface_tests;
            signal.write().insert(id, entry);
        }
    }

    // ----- downloads -----

    pub fn apply_event(&self, event: DownloadEvent) {
        let event_id = match &event {
            DownloadEvent::Progress { snapshot }
            | DownloadEvent::Done { snapshot }
            | DownloadEvent::Paused { snapshot }
            | DownloadEvent::Cancelled { snapshot }
            | DownloadEvent::Error { snapshot } => snapshot.id.clone(),
        };
        if self.dismissed_ids.peek().contains(&event_id) {
            return;
        }
        let (kind_error, kind_done, snapshot) = match event {
            DownloadEvent::Progress { snapshot } => (false, false, snapshot),
            DownloadEvent::Done { snapshot } => (false, true, snapshot),
            DownloadEvent::Paused { snapshot } => (false, false, snapshot),
            DownloadEvent::Cancelled { snapshot } => (false, false, snapshot),
            DownloadEvent::Error { snapshot } => (true, false, snapshot),
        };
        {
            let mut signal = self.downloads;
            let mut list = signal.write();
            if let Some(index) = list.iter().position(|item| item.id == snapshot.id) {
                list[index] = snapshot.clone();
            } else {
                list.insert(0, snapshot.clone());
            }
        }
        let needs_selection = self.selected_id.peek().is_none();
        if needs_selection {
            self.set_selected_id(Some(snapshot.id.clone()));
        }
        if snapshot.status == DownloadStatus::Downloading {
            self.push_speed(&snapshot.id, snapshot.speed_bytes_per_sec);
        }
        if kind_error {
            if let Some(error) = &snapshot.error {
                let text = error.clone();
                self.toast("error", &text, None, 5200);
            }
        } else if kind_done {
            let text = format!("{} · {}", snapshot.file_name, self.t("downloadFinished"));
            let label = self.t("open").to_string();
            let ui = *self;
            let finished = snapshot.clone();
            let action = ToastAction::new(label, move || {
                ui.open_download(&finished);
            });
            self.toast("info", &text, Some(action), 5200);
        }
    }

    pub fn push_speed(&self, id: &str, speed: f64) {
        let mut signal = self.speed_history;
        let mut history = signal.write();
        let samples = history.entry(id.to_string()).or_default();
        samples.push(speed);
        if samples.len() > 48 {
            let excess = samples.len() - 48;
            samples.drain(..excess);
        }
    }

    pub async fn add_download(
        &self,
        request: DownloadRequest,
        offer_id: Option<String>,
    ) -> Result<(), String> {
        let id = self.service().start_download(request, offer_id).await?;
        self.set_selected_id(Some(id));
        Ok(())
    }

    pub async fn probe_link(
        &self,
        url: String,
        offer_id: Option<String>,
    ) -> Result<ProbeResult, String> {
        self.service().probe_link(url, offer_id).await
    }

    pub fn receive_offer(&self, offer: BridgeOffer) {
        {
            let mut signal = self.offer;
            signal.set(Some(offer));
        }
        self.set_show_update(false);
        self.set_show_add(true);
    }

    pub fn close_add(&self) {
        let offer = self.offer.read().clone();
        if let Some(offer) = offer {
            self.service().release_offer(&offer.id);
            let mut signal = self.offer;
            signal.set(None);
        }
        self.set_prefill_url(None);
        self.set_show_add(false);
    }

    pub async fn pause(&self, id: &str) {
        if let Err(error) = self.service().pause(id).await {
            self.toast("error", &error, None, 5200);
        }
    }

    pub async fn resume(&self, id: &str) {
        if let Err(error) = self.service().resume(id).await {
            self.toast("error", &error, None, 5200);
        }
    }

    pub async fn resume_all(&self) {
        let ids: Vec<String> = self
            .downloads
            .read()
            .iter()
            .filter(|download| {
                matches!(
                    download.status,
                    DownloadStatus::Paused | DownloadStatus::Error
                )
            })
            .map(|download| download.id.clone())
            .collect();
        for id in ids {
            self.resume(&id).await;
        }
    }

    pub async fn toggle_pause(&self, id: &str) {
        let Some(download) = self.find_download(id) else {
            return;
        };
        match download.status {
            DownloadStatus::Downloading | DownloadStatus::Queued => self.pause(id).await,
            DownloadStatus::Paused | DownloadStatus::Error => self.resume(id).await,
            _ => {}
        }
    }

    pub fn confirm(&self, english: &str, arabic: &str) -> bool {
        let text = if *self.lang.peek() == Lang::Ar {
            arabic
        } else {
            english
        };
        matches!(
            rfd::MessageDialog::new()
                .set_title("Majra")
                .set_description(text)
                .set_buttons(rfd::MessageButtons::YesNo)
                .show(),
            rfd::MessageDialogResult::Yes
        )
    }

    pub async fn cancel(&self, id: &str, force: bool) {
        let Some(download) = self.find_download(id) else {
            return;
        };
        if download.status == DownloadStatus::Completed {
            return;
        }
        if !force
            && !self.confirm(
                "Cancel this download and delete the partial file?",
                "تلغي هذا التحميل وتحذف الملف الجزئي؟",
            )
        {
            return;
        }
        if let Err(error) = self.service().cancel(id).await {
            self.toast("error", &error, None, 5200);
        }
    }

    pub fn open_download(&self, download: &DownloadSnapshot) {
        if download.status != DownloadStatus::Completed {
            return;
        }
        if let Some(extraction) = &download.extraction {
            if extraction.status == "done" {
                self.open_folder(extraction.folder.clone());
                return;
            }
        }
        if let Err(error) = self.service().open_file(download.destination.clone()) {
            self.toast("error", &error, None, 5200);
        }
    }

    fn confirm_quit(&self) -> bool {
        let active = self
            .downloads
            .read()
            .iter()
            .filter(|download| {
                matches!(
                    download.status,
                    DownloadStatus::Downloading | DownloadStatus::Queued
                )
            })
            .count();
        if active == 0 {
            return true;
        }
        let english = format!(
            "Quit Majra? {active} active download(s) will be paused and can resume next time."
        );
        let arabic = format!(
            "تغلق مجرى؟ {active} تحميل(ات) نشطة ستتوقف مؤقتاً ويمكن استئنافها في المرة القادمة."
        );
        self.confirm(&english, &arabic)
    }

    async fn finish_quit(&self) {
        self.service().pause_all().await;
        std::process::exit(0);
    }

    /// Quit from the tray or the window's close button. Active transfers are confirmed and
    /// paused first so the next launch can resume them.
    pub async fn quit(&self) {
        if !self.confirm_quit() {
            return;
        }
        self.finish_quit().await;
    }

    /// OS close request (Alt+F4 / taskbar). Dioxus would exit before the async pause
    /// finishes, so when closing to tray is off we divert this one request to hiding and
    /// run the same confirm → pause → exit flow as the titlebar button.
    pub fn handle_os_close(&self) {
        if self.settings.peek().close_to_tray {
            return;
        }
        dioxus::desktop::window()
            .set_close_behavior(dioxus::desktop::WindowCloseBehaviour::WindowHides);
        let ui = *self;
        spawn(async move {
            if !ui.confirm_quit() {
                dioxus::desktop::window()
                    .set_close_behavior(dioxus::desktop::WindowCloseBehaviour::WindowCloses);
                show_main_window();
                return;
            }
            ui.finish_quit().await;
        });
    }

    /// The titlebar close button: hide to tray or run the quit flow with its pause prompt.
    pub fn request_close(&self) {
        if self.settings.peek().close_to_tray {
            dioxus::desktop::window().set_visible(false);
        } else {
            let ui = *self;
            spawn(async move {
                ui.quit().await;
            });
        }
    }

    pub async fn remove(&self, id: &str, force: bool) {
        let Some(download) = self.find_download(id) else {
            return;
        };
        let active = matches!(
            download.status,
            DownloadStatus::Downloading | DownloadStatus::Paused | DownloadStatus::Queued
        );
        if !force
            && self.settings.peek().confirm_remove
            && !self.confirm(
                if active {
                    "Cancel this download, delete its partial file and remove it from the list?"
                } else {
                    "Remove this download from the list?"
                },
                if active {
                    "تلغي هذا التحميل وتحذف الملف الجزئي وتحذفه من القائمة؟"
                } else {
                    "تحذف هذا التحميل من القائمة؟"
                },
            )
        {
            return;
        }
        {
            let mut signal = self.dismissed_ids;
            signal.write().insert(id.to_string());
        }
        let service = self.service();
        if active {
            if let Err(error) = service.cancel(id).await {
                let mut signal = self.dismissed_ids;
                signal.write().remove(id);
                self.toast("error", &error, None, 5200);
                return;
            }
        }
        service.forget(id);
        {
            let mut signal = self.downloads;
            signal.write().retain(|item| item.id != id);
        }
        if self.selected_id.peek().as_deref() == Some(id) {
            let next = self
                .downloads
                .peek()
                .first()
                .map(|download| download.id.clone());
            self.set_selected_id(next);
        }
    }

    pub fn clear_history(&self) -> usize {
        let ids: Vec<String> = self
            .downloads
            .read()
            .iter()
            .filter(|download| {
                matches!(
                    download.status,
                    DownloadStatus::Completed | DownloadStatus::Cancelled | DownloadStatus::Error
                )
            })
            .map(|download| download.id.clone())
            .collect();
        if ids.is_empty() {
            return 0;
        }
        {
            let mut signal = self.dismissed_ids;
            let mut dismissed = signal.write();
            for id in &ids {
                dismissed.insert(id.clone());
            }
        }
        let service = self.service();
        for id in &ids {
            service.forget(id);
        }
        {
            let mut signal = self.downloads;
            signal
                .write()
                .retain(|download| !ids.contains(&download.id));
        }
        let selected_removed = self
            .selected_id
            .peek()
            .as_ref()
            .is_some_and(|selected| ids.contains(selected));
        if selected_removed {
            let next = self
                .downloads
                .peek()
                .first()
                .map(|download| download.id.clone());
            self.set_selected_id(next);
        }
        ids.len()
    }

    pub fn open_folder(&self, path: String) {
        if let Err(error) = self.service().open_folder(path) {
            self.toast("error", &error, None, 5200);
        }
    }

    pub fn reveal_path(&self, path: String) {
        if let Err(error) = self.service().reveal_path(path) {
            self.toast("error", &error, None, 5200);
        }
    }

    pub fn open_url(&self, url: String) {
        if let Err(error) = self.service().open_url(url) {
            self.toast("error", &error, None, 5200);
        }
    }

    // ----- UI preferences and parallelism -----

    pub fn set_theme(&self, theme: &'static str) {
        {
            let mut signal = self.theme;
            signal.set(theme);
        }
        self.persist_ui();
    }

    pub fn set_lang(&self, lang: Lang) {
        {
            let mut signal = self.lang;
            signal.set(lang);
        }
        self.persist_ui();
    }

    pub fn set_low_ram(&self, value: bool) {
        {
            let mut signal = self.low_ram;
            signal.set(value);
        }
        self.persist_ui();
    }

    pub fn toggle_theme(&self) {
        let next = if *self.theme.peek() == "dark" {
            "light"
        } else {
            "dark"
        };
        self.set_theme(next);
    }

    pub fn toggle_lang(&self) {
        let next = if *self.lang.peek() == Lang::En {
            Lang::Ar
        } else {
            Lang::En
        };
        self.set_lang(next);
    }

    pub fn toggle_low_ram(&self) {
        let next = !*self.low_ram.peek();
        self.set_low_ram(next);
    }

    fn persist_ui(&self) {
        let prefs = UiPrefs {
            theme: (*self.theme.peek()).to_string(),
            lang: self.lang.peek().code().to_string(),
            low_ram: *self.low_ram.peek(),
        };
        if let Err(error) = prefs::save(&prefs) {
            self.toast("error", &error, None, 5200);
        }
    }

    pub async fn set_max_active(&self, value: u32) {
        let next = value.min(64);
        if next == *self.max_active.peek() {
            return;
        }
        {
            let mut signal = self.max_active;
            signal.set(next);
        }
        match self.service().set_max_active(next).await {
            Ok(saved) => {
                let mut signal = self.settings;
                let mut current = signal.peek().clone();
                if current.max_active != saved {
                    current.max_active = saved;
                    signal.set(current);
                }
            }
            Err(error) => {
                self.toast("error", &error, None, 5200);
            }
        }
    }

    // ----- toasts -----

    pub fn toast(&self, kind: &'static str, text: &str, action: Option<ToastAction>, ttl: u64) {
        let id = {
            let mut signal = self.toast_seq;
            let next = *signal.peek() + 1;
            signal.set(next);
            next
        };
        {
            let mut signal = self.toasts;
            signal.write().push(Toast {
                id,
                kind,
                text: text.to_string(),
                action,
            });
        }
        let ui = *self;
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(ttl)).await;
            ui.dismiss_toast(id);
        });
    }

    pub fn dismiss_toast(&self, id: u64) {
        let mut signal = self.toasts;
        signal.write().retain(|toast| toast.id != id);
    }

    // ----- background events and clipboard -----

    pub fn apply_app_event(&self, event: AppEvent) {
        match event {
            AppEvent::Download(event) => self.apply_event(event),
            AppEvent::Offer(offer) => self.receive_offer(offer),
            AppEvent::Scan(result) => {
                let key = match result.status.as_str() {
                    "threat" => "scanThreat",
                    "clean" => "scanClean",
                    "unavailable" => "scanUnavailable",
                    _ => "scanFailed",
                };
                let text = format!("{}: {}", result.file_name, self.t(key));
                let kind = if result.status == "threat" {
                    "error"
                } else {
                    "info"
                };
                self.toast(kind, &text, None, 5200);
            }
            AppEvent::Shutdown(seconds) => {
                let text = fill(self.t("shutdownSoon"), "{s}", &seconds.to_string());
                let label = self.t("cancelShutdown").to_string();
                let ui = *self;
                let service = self.service();
                let action = ToastAction::new(label, move || match service.cancel_shutdown() {
                    Ok(()) => ui.toast("info", ui.t("shutdownCancelled"), None, 5200),
                    Err(_) => ui.toast("error", ui.t("shutdownCancelFailed"), None, 5200),
                });
                self.toast(
                    "info",
                    &text,
                    Some(action),
                    seconds.saturating_mul(1000).saturating_add(2000),
                );
            }
            AppEvent::Schedule(event) => {
                let key = if event.state == "start" {
                    "scheduleStarted"
                } else {
                    "scheduleStopped"
                };
                self.toast("info", self.t(key), None, 5200);
            }
            AppEvent::Wake => show_main_window(),
            AppEvent::NewDownload => {
                self.set_show_update(false);
                self.set_show_add(true);
            }
        }
    }

    pub async fn poll_clipboard(&self) {
        if !self.settings.peek().clipboard_watch {
            return;
        }
        if *self.show_add.peek() || *self.show_settings.peek() || *self.show_update.peek() {
            return;
        }
        if !dioxus::desktop::window().is_focused() {
            return;
        }
        let Ok(raw) = self.service().read_clipboard() else {
            return;
        };
        let text = raw.trim().to_string();
        if text.is_empty() || text == *self.last_clipboard.peek() {
            return;
        }
        self.set_last_clipboard(text.clone());
        if text.len() > 4096 || !is_link(&text) {
            return;
        }
        self.set_prefill_url(Some(text));
        self.set_show_update(false);
        self.set_show_add(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_gate_matches_http_urls_only() {
        assert!(is_link("https://example.com/a.zip"));
        assert!(is_link("HTTP://example.com"));
        assert!(!is_link("ftp://example.com/a"));
        assert!(!is_link("https://example.com/a b"));
        assert!(!is_link("https://"));
        assert!(!is_link("example.com/a"));
    }

    #[test]
    fn filter_matches_status_and_category() {
        let snapshot = DownloadSnapshot {
            id: "1".into(),
            status: DownloadStatus::Paused,
            phase: String::new(),
            url: "https://example.com/movie.mkv".into(),
            file_name: "movie.mkv".into(),
            destination: String::new(),
            total_bytes: 0,
            downloaded_bytes: 0,
            speed_bytes_per_sec: 0.0,
            eta_seconds: None,
            connections: Vec::new(),
            error: None,
            started_at: 0,
            completed_at: None,
            extraction: None,
        };
        assert!(matches_filter(&snapshot, "all"));
        assert!(matches_filter(&snapshot, "paused"));
        assert!(!matches_filter(&snapshot, "downloading"));
        assert!(matches_filter(&snapshot, "video"));
        assert!(!matches_filter(&snapshot, "audio"));
    }
}
