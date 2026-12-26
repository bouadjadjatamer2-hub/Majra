//! The service the desktop shell drives: one facade over the download manager, the
//! settings file, the browser bridge, the scheduler and the Windows integrations.

use majra_core::{
    bridge::{BridgeOffer, BRIDGE_API, BRIDGE_PORTS},
    list_interfaces as core_list_interfaces, probe_url_with, test_interface as core_test_interface,
    DownloadEvent, DownloadManager, DownloadRequest, DownloadSnapshot, InterfaceInfo, ProbeResult,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::broadcast;

use crate::platform;
use crate::power;
use crate::scan;
use crate::schedule;
use crate::settings::{self, Settings, SettingsStore};
use crate::AppEvent;

/// Offers the extension confirmed but the user has not started yet. The browser's cookies
/// stay here, never in the window's state.
#[derive(Default)]
pub struct OfferStore {
    offers: Mutex<HashMap<String, BridgeOffer>>,
}

impl OfferStore {
    pub fn insert(&self, offer: BridgeOffer) {
        self.offers.lock().unwrap().insert(offer.id.clone(), offer);
    }

    pub fn get(&self, id: &str) -> Option<BridgeOffer> {
        self.offers.lock().unwrap().get(id).cloned()
    }

    pub fn remove(&self, id: &str) {
        self.offers.lock().unwrap().remove(id);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeStatus {
    pub running: bool,
    pub port: u16,
    pub ports: Vec<u16>,
    pub api: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemProfile {
    /// A connection count sized for the default adapter's link rate and the CPU.
    pub recommended_connections: u32,
    pub cpu_cores: u32,
    /// The Windows-reported link rate of the adapter downloads would use, in bits/s.
    pub link_speed_bps: Option<u64>,
    pub os: String,
}

fn message(error: majra_core::MajraError) -> String {
    error.to_string()
}

pub struct AppService {
    pub manager: Arc<DownloadManager>,
    pub offers: Arc<OfferStore>,
    pub settings: Arc<SettingsStore>,
    pub bridge_port: Arc<AtomicU16>,
    /// True once `shutdown /s /t` has been issued for the current batch. Starting or
    /// resuming a download clears it, so the next batch can arm it again.
    pub shutdown_armed: Arc<AtomicBool>,
    /// Rows the daily schedule paused at its stop edge; only these resume at the next start.
    pub schedule_paused: Arc<Mutex<HashSet<String>>>,
    pub version: String,
    events: broadcast::Sender<AppEvent>,
}

impl AppService {
    /// Load the saved settings and download history and wire the proxy into the core.
    pub fn new(version: impl Into<String>) -> Arc<Self> {
        let service = Self::build(
            version.into(),
            Arc::new(SettingsStore::load()),
            Arc::new(DownloadManager::new()),
        );
        // Keep the operating system's startup entry in step with the saved choice.
        if let Err(error) = platform::set_autostart(service.settings.get().start_at_login) {
            eprintln!("majra: could not sync start-at-login: {error}");
        }
        service
    }

    fn build(
        version: String,
        settings: Arc<SettingsStore>,
        manager: Arc<DownloadManager>,
    ) -> Arc<Self> {
        let initial = settings.get();
        settings::apply_proxy(&initial);
        manager.set_max_active(initial.max_active);
        let (events, _) = broadcast::channel(1024);
        Arc::new(Self {
            manager,
            offers: Arc::new(OfferStore::default()),
            settings,
            bridge_port: Arc::new(AtomicU16::new(0)),
            shutdown_armed: Arc::new(AtomicBool::new(false)),
            schedule_paused: Arc::new(Mutex::new(HashSet::new())),
            version,
            events,
        })
    }

    /// Clear "shut down when finished" for a new batch and undo a pending Windows timer.
    fn disarm_shutdown(&self) {
        if self.shutdown_armed.swap(false, Ordering::SeqCst) {
            if let Err(error) = power::cancel_shutdown() {
                eprintln!("majra: could not cancel pending shutdown: {error}");
            }
        }
    }

    fn forget_scheduled(&self, id: &str) {
        self.schedule_paused.lock().unwrap().remove(id);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AppEvent> {
        self.events.subscribe()
    }

    pub fn emit(&self, event: AppEvent) {
        let _ = self.events.send(event);
    }

    /// Start the background workers: the download event pump (which also drives the
    /// after-download actions), the browser bridge and the schedule clock.
    pub fn spawn_background(self: &Arc<Self>) {
        let pump = self.clone();
        tokio::spawn(async move { pump.download_pump().await });

        // The bridge holds an offer until the extension confirms its own copy is gone,
        // then this task stores it and tells the window.
        let (offer_tx, mut offer_rx) = tokio::sync::mpsc::unbounded_channel::<BridgeOffer>();
        let service = self.clone();
        tokio::spawn(async move {
            while let Some(offer) = offer_rx.recv().await {
                service.offers.insert(offer.clone());
                service.emit(AppEvent::Offer(offer));
            }
        });
        let version = self.version.clone();
        let port = self.bridge_port.clone();
        tokio::spawn(majra_core::bridge::serve(version, offer_tx, port));

        let manager = self.manager.clone();
        let settings = self.settings.clone();
        let events = self.events.clone();
        let shutdown_armed = self.shutdown_armed.clone();
        let schedule_paused = self.schedule_paused.clone();
        tokio::spawn(schedule::run(
            manager,
            settings,
            events,
            shutdown_armed,
            schedule_paused,
        ));
    }

    /// One aggregated stream: the core emits at 4 Hz, so the window never sees a per-chunk
    /// message. A finished row also feeds the two optional after-download actions.
    async fn download_pump(self: Arc<Self>) {
        let mut events = self.manager.subscribe();
        loop {
            match events.recv().await {
                Ok(event) => {
                    let finished = match &event {
                        DownloadEvent::Done { snapshot } => {
                            Some((snapshot.id.clone(), PathBuf::from(&snapshot.destination)))
                        }
                        _ => None,
                    };
                    self.emit(AppEvent::Download(event));

                    // Sleep is the one thing a long download cannot survive, so hold the
                    // machine awake only while something is moving or waiting to move.
                    let keep_awake = self.settings.get().keep_awake && self.manager.has_pending();
                    power::set_keep_awake(keep_awake);

                    let Some((id, path)) = finished else {
                        continue;
                    };
                    if self.settings.get().scan_with_defender {
                        let service = self.clone();
                        tokio::spawn(async move {
                            let result =
                                tokio::task::spawn_blocking(move || scan::scan(&id, &path)).await;
                            if let Ok(result) = result {
                                service.emit(AppEvent::Scan(result));
                            }
                        });
                    }
                    if self.settings.get().shutdown_when_done && !self.manager.has_pending() {
                        // Let the queue admit the next row before arming shutdown.
                        let service = self.clone();
                        tokio::spawn(async move {
                            tokio::time::sleep(Duration::from_secs(3)).await;
                            if !service.settings.get().shutdown_when_done
                                || service.manager.has_pending()
                                || service.shutdown_armed.swap(true, Ordering::SeqCst)
                            {
                                return;
                            }
                            match power::shutdown(60) {
                                Ok(()) => service.emit(AppEvent::Shutdown(60)),
                                Err(error) => {
                                    service.shutdown_armed.store(false, Ordering::SeqCst);
                                    eprintln!("majra: shutdown failed: {error}");
                                }
                            }
                        });
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    }

    pub fn list_interfaces(&self) -> Vec<InterfaceInfo> {
        core_list_interfaces()
    }

    pub async fn test_interface(&self, address: &str) -> Result<u64, String> {
        core_test_interface(address).await
    }

    pub fn get_settings(&self) -> Settings {
        self.settings.get()
    }

    pub fn save_settings(&self, next: Settings) -> Result<Settings, String> {
        let saved = self.settings.save(next)?;
        self.manager.set_max_active(saved.max_active);
        settings::apply_proxy(&saved);

        // The start-at-login entry lives in the operating system, not in settings.json. A
        // locked-down machine can refuse it; the preference is still saved so the user sees
        // the same state after a restart.
        if let Err(error) = platform::set_autostart(saved.start_at_login) {
            eprintln!("majra: could not update start-at-login: {error}");
        }
        Ok(saved)
    }

    pub fn settings_path(&self) -> String {
        self.settings.path().display().to_string()
    }

    pub fn data_folder() -> String {
        settings::data_dir().display().to_string()
    }

    /// The user's real Downloads folder, used as the add dialog's placeholder instead of a
    /// hard-coded account name.
    pub fn downloads_folder() -> String {
        dirs::download_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join("Downloads")))
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Downloads".into())
    }

    pub fn bridge_status(&self) -> BridgeStatus {
        let port = self.bridge_port.load(Ordering::Relaxed);
        BridgeStatus {
            running: port != 0,
            port,
            ports: BRIDGE_PORTS.to_vec(),
            api: BRIDGE_API,
        }
    }

    pub fn system_profile(&self) -> SystemProfile {
        let interfaces = core_list_interfaces();
        let default = interfaces
            .iter()
            .find(|interface| interface.is_default && interface.usable)
            .or_else(|| interfaces.iter().find(|interface| interface.usable));
        SystemProfile {
            recommended_connections: majra_core::recommended_connections(),
            cpu_cores: std::thread::available_parallelism()
                .map(|count| count.get() as u32)
                .unwrap_or(4),
            link_speed_bps: default.and_then(|interface| interface.link_speed_bps),
            os: std::env::consts::OS.to_string(),
        }
    }

    pub async fn probe_link(
        &self,
        url: String,
        offer_id: Option<String>,
    ) -> Result<ProbeResult, String> {
        let offer = offer_id
            .as_deref()
            .and_then(|id| self.offers.get(id))
            .filter(|offer| offer.url == url);
        let browser = offer.as_ref().and_then(|offer| offer.browser.clone());
        let mut probe = probe_url_with(&url, browser.as_ref())
            .await
            .map_err(message)?;
        if let Some(name) = offer.and_then(|offer| offer.file_name) {
            probe.file_name = name;
        }
        Ok(probe)
    }

    pub async fn start_download(
        &self,
        mut request: DownloadRequest,
        offer_id: Option<String>,
    ) -> Result<String, String> {
        self.disarm_shutdown();
        if let Some(id) = offer_id {
            if let Some(offer) = self
                .offers
                .get(&id)
                .filter(|offer| offer.url == request.url)
            {
                request.browser = offer.browser.clone();
                if request.file_name.is_none() {
                    request.file_name = offer.file_name.clone();
                }
                // The extension's probe is reused: a signed or one-time link must not be
                // fetched a second time before the transfer starts. Its requested URL is
                // normalized, so it is stamped with the exact link the window sent back.
                let mut probe = offer.probe.clone();
                probe.requested_url = request.url.clone();
                let result = self
                    .manager
                    .start_with_probe(request, probe)
                    .await
                    .map_err(message);
                if result.is_ok() {
                    self.offers.remove(&id);
                }
                return result;
            }
        }
        self.manager.start(request).await.map_err(message)
    }

    pub fn release_offer(&self, id: &str) {
        self.offers.remove(id);
    }

    pub async fn pause(&self, id: &str) -> Result<(), String> {
        self.forget_scheduled(id);
        self.manager.pause(id).await.map_err(message)
    }

    pub async fn resume(&self, id: &str) -> Result<(), String> {
        self.disarm_shutdown();
        self.forget_scheduled(id);
        self.manager.resume(id).await.map_err(message)
    }

    pub async fn cancel(&self, id: &str) -> Result<(), String> {
        self.forget_scheduled(id);
        self.manager.cancel(id).await.map_err(message)
    }

    pub fn forget(&self, id: &str) -> bool {
        self.forget_scheduled(id);
        self.manager.forget(id)
    }

    /// Stop every transfer before the process exits, leaving a clean resumable catalog.
    pub async fn pause_all(&self) {
        self.schedule_paused.lock().unwrap().clear();
        self.manager.pause_all().await;
    }

    pub fn list_downloads(&self) -> Vec<DownloadSnapshot> {
        self.manager.list()
    }

    pub fn snapshot(&self, id: &str) -> Option<DownloadSnapshot> {
        self.manager.snapshot(id)
    }

    pub async fn set_max_active(&self, value: u32) -> Result<u32, String> {
        self.manager.set_max_active(value);
        let saved = self.settings.set_max_active(value)?;
        Ok(saved.max_active)
    }

    pub fn read_clipboard(&self) -> Result<String, String> {
        platform::read_clipboard()
    }

    pub fn cancel_shutdown(&self) -> Result<(), String> {
        self.shutdown_armed.store(false, Ordering::SeqCst);
        power::cancel_shutdown()
    }

    pub fn open_folder(&self, path: String) -> Result<(), String> {
        platform::open_folder(path)
    }

    pub fn reveal_path(&self, path: String) -> Result<(), String> {
        platform::reveal_path(path)
    }

    pub fn open_file(&self, path: String) -> Result<(), String> {
        platform::open_file(path)
    }

    pub fn open_url(&self, url: String) -> Result<(), String> {
        platform::open_url(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use majra_core::browser::BrowserContext;
    use majra_core::probe::ProbeResult;

    fn service(dir: &std::path::Path) -> Arc<AppService> {
        AppService::build(
            "3.0.0-test".into(),
            Arc::new(SettingsStore::open(dir.join("settings.json"))),
            Arc::new(DownloadManager::with_catalog_path(
                dir.join("downloads.json"),
            )),
        )
    }

    #[test]
    fn the_audio_bridge_port_list_and_defaults_are_reported() {
        let dir = tempfile::tempdir().expect("tempdir");
        let service = service(dir.path());
        let status = service.bridge_status();
        assert!(!status.running);
        assert_eq!(status.port, 0);
        assert_eq!(status.ports, vec![19288, 19289, 19290]);
        assert_eq!(status.api, 1);
    }

    #[tokio::test]
    async fn the_parallel_limit_is_saved_and_applied_to_the_manager() {
        let dir = tempfile::tempdir().expect("tempdir");
        let service = service(dir.path());

        assert_eq!(service.set_max_active(5).await.expect("save"), 5);
        assert_eq!(service.manager.max_active(), 5);
        assert_eq!(service.get_settings().max_active, 5);

        // The same cap the settings file enforces: at most 64 rows at once.
        assert_eq!(service.set_max_active(99).await.expect("save"), 64);
        assert_eq!(service.manager.max_active(), 64);

        let reopened = SettingsStore::open(dir.path().join("settings.json"));
        assert_eq!(reopened.get().max_active, 64);
    }

    #[test]
    fn an_offer_is_kept_until_it_is_removed_or_released() {
        let offers = OfferStore::default();
        let offer = BridgeOffer {
            id: "offer-1".into(),
            url: "https://example.test/file.zip".into(),
            file_name: None,
            page_url: None,
            from: Some("chrome".into()),
            probe: ProbeResult {
                requested_url: "https://example.test/file.zip".into(),
                final_url: "https://example.test/file.zip".into(),
                supports_ranges: true,
                total_bytes: Some(10),
                file_name: "file.zip".into(),
                content_type: None,
                etag: None,
                last_modified: None,
            },
            browser: Some(BrowserContext::default()),
        };
        offers.insert(offer.clone());
        assert_eq!(
            offers.get("offer-1").map(|item| item.url),
            Some(offer.url.clone())
        );
        offers.remove("offer-1");
        assert!(offers.get("offer-1").is_none());
    }

    #[test]
    fn events_reach_every_subscriber() {
        let dir = tempfile::tempdir().expect("tempdir");
        let service = service(dir.path());
        let mut first = service.subscribe();
        let mut second = service.subscribe();
        service.emit(AppEvent::Wake);
        assert!(matches!(first.try_recv(), Ok(AppEvent::Wake)));
        assert!(matches!(second.try_recv(), Ok(AppEvent::Wake)));
    }

    #[test]
    fn the_system_profile_has_a_usable_connection_suggestion() {
        let dir = tempfile::tempdir().expect("tempdir");
        let service = service(dir.path());
        let profile = service.system_profile();
        assert!(profile.recommended_connections >= 1);
        assert!(profile.cpu_cores >= 1);
        assert_eq!(profile.os, std::env::consts::OS);
    }
}
