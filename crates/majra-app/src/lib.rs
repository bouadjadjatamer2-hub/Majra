//! Majra desktop services.
//!
//! This crate is everything the 2.0.4 Tauri shell did in Rust outside the download core:
//! the settings file, the daily schedule, the Defender scan hook, Windows integration
//! (single instance, autostart, `majra://` links, file opening, clipboard, keep-awake) and
//! the signed self-updater. [`AppService`] ties them to the core's [`majra_core::DownloadManager`]
//! and broadcasts one [`AppEvent`] stream for the UI.

pub mod app;
pub mod platform;
pub mod power;
pub mod scan;
pub mod schedule;
pub mod settings;
pub mod updater;

pub use app::{AppService, BridgeStatus, OfferStore, SystemProfile};
pub use scan::ScanResult;
pub use schedule::ScheduleEvent;
pub use settings::{Settings, SettingsStore};

use majra_core::bridge::BridgeOffer;
use majra_core::DownloadEvent;

/// Everything the window needs to hear about from the background workers.
#[derive(Debug, Clone)]
pub enum AppEvent {
    /// A download row changed state (progress is throttled to 4 Hz by the core).
    Download(DownloadEvent),
    /// The browser extension handed over a link and is waiting for the user.
    Offer(BridgeOffer),
    /// Windows Defender finished scanning a finished file.
    Scan(ScanResult),
    /// A shutdown was scheduled; carries the delay in seconds so the toast can offer undo.
    Shutdown(u64),
    /// The daily download window opened or closed.
    Schedule(ScheduleEvent),
    /// A second launch (or `majra://open`) asked the running copy to come to the front.
    Wake,
    /// The tray menu's "New download" item was clicked.
    NewDownload,
}
