//! A daily download window: start the queue at `schedule_start`, stop it at
//! `schedule_stop`, then optionally pause, exit or shut the machine down.
//!
//! The window can cross midnight (`22:00` → `06:00`). Times are local and compared as
//! minutes since midnight, so the check costs nothing and needs no date arithmetic.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{Local, Timelike};
use majra_core::{DownloadManager, DownloadStatus};
use serde::Serialize;
use tokio::sync::broadcast;

use crate::power;
use crate::settings::{Settings, SettingsStore};
use crate::AppEvent;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleEvent {
    /// "start" or "stop"
    pub state: String,
    /// What the stop transition did: pause | exit | shutdown
    pub action: String,
}

/// `HH:MM` → minutes since midnight. The settings layer normalizes the value first, so a
/// failure here only means a hand-edited file slipped through.
pub fn parse_minutes(value: &str) -> Option<u32> {
    let (hour, minute) = value.split_once(':')?;
    let hour: u32 = hour.trim().parse().ok()?;
    let minute: u32 = minute.trim().parse().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    Some(hour * 60 + minute)
}

/// Inclusive start, exclusive stop. A window whose ends match is treated as empty rather
/// than as a full day, so an accidental `02:00` → `02:00` cannot start downloads forever.
pub fn in_window(now: u32, start: u32, stop: u32) -> bool {
    if start == stop {
        return false;
    }
    if start < stop {
        now >= start && now < stop
    } else {
        now >= start || now < stop
    }
}

fn now_minutes() -> u32 {
    let now = Local::now();
    now.hour() * 60 + now.minute()
}

/// Whether `now` is inside the enabled window, or `None` when no valid window is configured.
fn window_state(saved: &Settings, now: u32) -> Option<bool> {
    if !saved.schedule_enabled {
        return None;
    }
    match (
        parse_minutes(&saved.schedule_start),
        parse_minutes(&saved.schedule_stop),
    ) {
        (Some(start), Some(stop)) => Some(in_window(now, start, stop)),
        _ => None,
    }
}

/// Run forever. A transition is acted on once; the 20-second tick is only a clock, so a
/// suspended laptop still notices a window that it slept through.
pub async fn run(
    manager: Arc<DownloadManager>,
    settings: Arc<SettingsStore>,
    events: broadcast::Sender<AppEvent>,
    shutdown_armed: Arc<AtomicBool>,
    schedule_paused: Arc<Mutex<HashSet<String>>>,
) {
    // Starting the app inside the window is not a transition: only rows paused by an
    // earlier stop transition of this run are resumed, so a fresh launch never kicks off
    // downloads the user paused or that failed.
    let mut was_inside = window_state(&settings.get(), now_minutes()).unwrap_or(false);
    loop {
        was_inside = tick(
            &manager,
            &settings,
            &events,
            &shutdown_armed,
            &schedule_paused,
            was_inside,
            now_minutes(),
        )
        .await;
        tokio::time::sleep(Duration::from_secs(20)).await;
    }
}

/// One clock tick. Returns whether the clock is inside an enabled window, for the next tick
/// to compare against so a transition only fires once.
pub async fn tick(
    manager: &DownloadManager,
    settings: &SettingsStore,
    events: &broadcast::Sender<AppEvent>,
    shutdown_armed: &AtomicBool,
    schedule_paused: &Mutex<HashSet<String>>,
    was_inside: bool,
    now: u32,
) -> bool {
    let saved = settings.get();
    let window = window_state(&saved, now);
    match window {
        Some(true) if !was_inside => {
            if shutdown_armed.swap(false, Ordering::SeqCst) {
                if let Err(error) = power::cancel_shutdown() {
                    eprintln!("majra: could not cancel pending shutdown: {error}");
                }
            }
            let ids: Vec<String> = schedule_paused.lock().unwrap().drain().collect();
            for id in ids {
                let still_paused = manager
                    .snapshot(&id)
                    .is_some_and(|snapshot| snapshot.status == DownloadStatus::Paused);
                if still_paused {
                    let _ = manager.resume(&id).await;
                }
            }
            let _ = events.send(AppEvent::Schedule(ScheduleEvent {
                state: "start".into(),
                action: "resume".into(),
            }));
        }
        Some(false) if was_inside => {
            let active: Vec<String> = manager
                .list()
                .into_iter()
                .filter(|snapshot| {
                    matches!(
                        snapshot.status,
                        DownloadStatus::Downloading | DownloadStatus::Queued
                    )
                })
                .map(|snapshot| snapshot.id)
                .collect();
            manager.pause_all().await;
            {
                let mut paused = schedule_paused.lock().unwrap();
                for id in active {
                    let still_paused = manager
                        .snapshot(&id)
                        .is_some_and(|snapshot| snapshot.status == DownloadStatus::Paused);
                    if still_paused {
                        paused.insert(id);
                    }
                }
            }
            let action = saved.schedule_stop_action.clone();
            let _ = events.send(AppEvent::Schedule(ScheduleEvent {
                state: "stop".into(),
                action: action.clone(),
            }));
            match action.as_str() {
                "exit" => std::process::exit(0),
                "shutdown" if !shutdown_armed.swap(true, Ordering::SeqCst) => {
                    match power::shutdown(60) {
                        Ok(()) => {
                            let _ = events.send(AppEvent::Shutdown(60));
                        }
                        Err(error) => {
                            shutdown_armed.store(false, Ordering::SeqCst);
                            eprintln!("majra: scheduled shutdown failed: {error}");
                        }
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
    window.unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, SettingsStore};
    use majra_core::DownloadStatus;

    #[test]
    fn a_daytime_window_has_clear_edges() {
        let start = parse_minutes("09:30").unwrap();
        let stop = parse_minutes("18:00").unwrap();
        assert!(!in_window(parse_minutes("09:29").unwrap(), start, stop));
        assert!(in_window(parse_minutes("09:30").unwrap(), start, stop));
        assert!(in_window(parse_minutes("17:59").unwrap(), start, stop));
        assert!(!in_window(parse_minutes("18:00").unwrap(), start, stop));
    }

    #[test]
    fn a_window_can_cross_midnight() {
        let start = parse_minutes("22:00").unwrap();
        let stop = parse_minutes("06:00").unwrap();
        assert!(in_window(parse_minutes("23:15").unwrap(), start, stop));
        assert!(in_window(parse_minutes("02:00").unwrap(), start, stop));
        assert!(!in_window(parse_minutes("12:00").unwrap(), start, stop));
    }

    #[test]
    fn equal_ends_do_not_mean_all_day() {
        let start = parse_minutes("02:00").unwrap();
        assert!(!in_window(parse_minutes("02:00").unwrap(), start, start));
        assert!(!in_window(parse_minutes("12:00").unwrap(), start, start));
    }

    #[test]
    fn invalid_times_are_rejected() {
        assert!(parse_minutes("24:00").is_none());
        assert!(parse_minutes("12:60").is_none());
        assert!(parse_minutes("noon").is_none());
    }

    #[tokio::test]
    async fn opening_the_window_announces_once_and_resumes_paused_rows() {
        let dir = tempfile::tempdir().expect("tempdir");
        let settings = SettingsStore::open(dir.path().join("settings.json"));
        settings
            .save(Settings {
                schedule_enabled: true,
                schedule_start: "09:00".into(),
                schedule_stop: "10:00".into(),
                ..Settings::default()
            })
            .expect("save");
        let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
        let (tx, mut rx) = broadcast::channel(8);
        let armed = AtomicBool::new(false);
        let paused: Mutex<HashSet<String>> = Mutex::new(HashSet::new());

        let inside = tick(&manager, &settings, &tx, &armed, &paused, false, 9 * 60).await;
        assert!(inside);
        match rx.try_recv().expect("schedule event") {
            AppEvent::Schedule(event) => {
                assert_eq!(event.state, "start");
                assert_eq!(event.action, "resume");
            }
            other => panic!("unexpected event: {other:?}"),
        }
        // Still inside: nothing new is announced.
        tick(
            &manager,
            &settings,
            &tx,
            &armed,
            &paused,
            inside,
            9 * 60 + 5,
        )
        .await;
        assert!(rx.try_recv().is_err());

        let inside = tick(&manager, &settings, &tx, &armed, &paused, true, 10 * 60).await;
        assert!(!inside);
        match rx.try_recv().expect("stop event") {
            AppEvent::Schedule(event) => {
                assert_eq!(event.state, "stop");
                assert_eq!(event.action, "pause");
            }
            other => panic!("unexpected event: {other:?}"),
        }
        assert!(manager
            .list()
            .iter()
            .all(|row| row.status != DownloadStatus::Downloading));
    }

    #[test]
    fn a_launch_inside_the_window_is_not_a_transition() {
        let settings = Settings {
            schedule_enabled: true,
            schedule_start: "09:00".into(),
            schedule_stop: "10:00".into(),
            ..Settings::default()
        };
        assert_eq!(window_state(&settings, 9 * 60 + 30), Some(true));
        assert_eq!(window_state(&settings, 11 * 60), Some(false));
        assert_eq!(window_state(&Settings::default(), 9 * 60), None);
    }

    #[tokio::test]
    async fn opening_the_window_consumes_only_scheduled_rows() {
        let dir = tempfile::tempdir().expect("tempdir");
        let settings = SettingsStore::open(dir.path().join("settings.json"));
        settings
            .save(Settings {
                schedule_enabled: true,
                schedule_start: "09:00".into(),
                schedule_stop: "10:00".into(),
                ..Settings::default()
            })
            .expect("save");
        let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
        let (tx, mut rx) = broadcast::channel(8);
        let armed = AtomicBool::new(false);
        let paused = Mutex::new(HashSet::from(["a-row-the-user-paused".to_string()]));
        let inside = tick(&manager, &settings, &tx, &armed, &paused, false, 9 * 60).await;
        assert!(inside);
        assert!(paused.lock().unwrap().is_empty());
        assert!(matches!(rx.try_recv(), Ok(AppEvent::Schedule(_))));
    }
}
