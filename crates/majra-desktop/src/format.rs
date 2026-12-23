//! Text formatting and derivations shared by the window components.
//!
//! `format.ts` from the Svelte UI ported one-for-one so numbers and labels read the
//! same as they did in 2.0.4.

use majra_core::{DownloadSnapshot, DownloadStatus};

use crate::i18n::Lang;

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

pub fn format_bytes(value: f64, digits: usize) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "0 B".into();
    }
    let mut size = value;
    let mut unit = 0usize;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    let decimals = if unit == 0 { 0 } else { digits };
    format!("{size:.decimals$} {}", UNITS[unit])
}

pub fn format_speed(bytes_per_second: f64) -> String {
    if bytes_per_second > 512.0 {
        format!("{}/s", format_bytes(bytes_per_second, 1))
    } else {
        "—".into()
    }
}

/// The adapter's link rate, in the unit people recognise from Windows.
pub fn format_link_speed(bits_per_second: Option<u64>) -> String {
    let Some(bits) = bits_per_second.filter(|bits| *bits > 0) else {
        return "—".into();
    };
    if bits >= 1_000_000_000 {
        let gbps = bits as f64 / 1_000_000_000.0;
        if gbps >= 10.0 {
            format!("{gbps:.0} Gbps")
        } else {
            format!("{gbps:.1} Gbps")
        }
    } else {
        format!("{} Mbps", ((bits as f64) / 1_000_000.0).round() as u64)
    }
}

pub fn format_eta(seconds: Option<u64>) -> String {
    let Some(total) = seconds.filter(|seconds| *seconds > 0) else {
        return "—".into();
    };
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

pub fn percent(downloaded: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    ((downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
}

/// The host part of a URL, or the best-effort guess for a half-typed link.
pub fn host_of(raw: &str) -> String {
    if let Ok(parsed) = url::Url::parse(raw) {
        if let Some(host) = parsed.host_str() {
            return match parsed.port() {
                Some(port) => format!("{host}:{port}"),
                None => host.to_string(),
            };
        }
    }
    let without_scheme = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
        .unwrap_or(raw);
    without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Video,
    Audio,
    Document,
    Archive,
    Program,
    Other,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Video => "video",
            Category::Audio => "audio",
            Category::Document => "document",
            Category::Archive => "archive",
            Category::Program => "program",
            Category::Other => "other",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Category::Video => "video",
            Category::Audio => "audio",
            Category::Document => "document",
            Category::Archive => "archive",
            Category::Program => "program",
            Category::Other => "file",
        }
    }
}

const EXTENSIONS: [(&str, &[&str]); 5] = [
    (
        "video",
        &[
            "mp4", "mkv", "avi", "mov", "webm", "m4v", "wmv", "flv", "mpg", "mpeg", "ts",
        ],
    ),
    (
        "audio",
        &["mp3", "flac", "wav", "aac", "ogg", "m4a", "opus", "wma"],
    ),
    (
        "document",
        &[
            "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "epub", "rtf", "odt", "csv",
        ],
    ),
    (
        "archive",
        &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso", "cab"],
    ),
    (
        "program",
        &[
            "exe", "msi", "msix", "apk", "dmg", "pkg", "deb", "rpm", "appimage",
        ],
    ),
];

pub fn category_of(file_name: &str) -> Category {
    let extension = file_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    for (category, list) in EXTENSIONS {
        if list.contains(&extension.as_str()) {
            return match category {
                "video" => Category::Video,
                "audio" => Category::Audio,
                "document" => Category::Document,
                "archive" => Category::Archive,
                _ => Category::Program,
            };
        }
    }
    Category::Other
}

fn month_short(month: u32, lang: Lang) -> &'static str {
    const EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const AR: [&str; 12] = [
        "يناير",
        "فبراير",
        "مارس",
        "أبريل",
        "مايو",
        "يونيو",
        "يوليو",
        "أغسطس",
        "سبتمبر",
        "أكتوبر",
        "نوفمبر",
        "ديسمبر",
    ];
    let index = (month.clamp(1, 12) - 1) as usize;
    match lang {
        Lang::En => EN[index],
        Lang::Ar => AR[index],
    }
}

fn to_arabic_digits(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '0'..='9' => char::from_u32('٠' as u32 + (ch as u32 - '0' as u32)).unwrap_or(ch),
            other => other,
        })
        .collect()
}

pub fn format_when(ms: u64, lang: Lang) -> String {
    use chrono::{Datelike, Timelike};
    let Some(utc) = chrono::DateTime::from_timestamp_millis(ms as i64) else {
        return String::new();
    };
    let local: chrono::DateTime<chrono::Local> = utc.with_timezone(&chrono::Local);
    let day = local.day();
    let month = month_short(local.month(), lang);
    let hour = local.hour();
    let minute = local.minute();
    match lang {
        Lang::En => format!("{day:02} {month}, {hour:02}:{minute:02}"),
        Lang::Ar => to_arabic_digits(&format!("{day:02} {month}، {hour:02}:{minute:02}")),
    }
}

pub fn status_tone(status: DownloadStatus) -> &'static str {
    match status {
        DownloadStatus::Completed => "ok",
        DownloadStatus::Downloading => "run",
        DownloadStatus::Paused | DownloadStatus::Queued => "warn",
        DownloadStatus::Error => "bad",
        DownloadStatus::Cancelled => "info",
    }
}

/// i18n key for a status chip. (`completed` is shown as "Finished".)
pub fn status_label(status: DownloadStatus) -> &'static str {
    match status {
        DownloadStatus::Downloading => "downloading",
        DownloadStatus::Queued => "queued",
        DownloadStatus::Paused => "paused",
        DownloadStatus::Completed => "completed",
        DownloadStatus::Cancelled => "cancelled",
        DownloadStatus::Error => "failed",
    }
}

/// Label under the percentage while a transfer is still finding its feet.
pub fn phase_label(status: DownloadStatus, phase: &str) -> Option<&'static str> {
    if status != DownloadStatus::Downloading {
        return None;
    }
    match phase {
        "starting" => Some("connecting"),
        "reconnecting" => Some("reconnecting"),
        "finalizing" => Some("finalizing"),
        _ => None,
    }
}

/// Distinct adapter names carrying a download's connections, in connection order.
pub fn interfaces_of(download: &DownloadSnapshot) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for connection in &download.connections {
        if !connection.interface_name.is_empty() && !seen.contains(&connection.interface_name) {
            seen.push(connection.interface_name.clone());
        }
    }
    seen
}

/// Sparkline geometry for a speed history: `(line, area)` SVG path data.
pub fn spark_paths(values: &[f64], width: f64, height: f64) -> (String, String) {
    if values.len() < 2 {
        return (String::new(), String::new());
    }
    let max = values.iter().cloned().fold(1.0_f64, f64::max);
    let step = width / (values.len() - 1) as f64;
    let mut line = String::new();
    for (index, sample) in values.iter().enumerate() {
        if index > 0 {
            line.push(' ');
        }
        let x = index as f64 * step;
        let y = height - ((sample / max) * height).max(1.5);
        line.push_str(&format!(
            "{}{x:.1} {y:.1}",
            if index == 0 { 'M' } else { 'L' }
        ));
    }
    let area = format!("{line} L {width} {height} L 0 {height} Z");
    (line, area)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_use_binary_units_and_drop_decimals_for_bytes() {
        assert_eq!(format_bytes(0.0, 1), "0 B");
        assert_eq!(format_bytes(-5.0, 1), "0 B");
        assert_eq!(format_bytes(512.0, 1), "512 B");
        assert_eq!(format_bytes(1536.0, 1), "1.5 KB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 3.25, 1), "3.2 MB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 1024.0, 2), "1.00 GB");
    }

    #[test]
    fn speed_waits_for_more_than_512_bytes_per_second() {
        assert_eq!(format_speed(512.0), "—");
        assert_eq!(format_speed(513.0), "513 B/s");
        assert_eq!(format_speed(2.5 * 1024.0 * 1024.0), "2.5 MB/s");
    }

    #[test]
    fn link_speed_matches_windows_units() {
        assert_eq!(format_link_speed(None), "—");
        assert_eq!(format_link_speed(Some(0)), "—");
        assert_eq!(format_link_speed(Some(100_000_000)), "100 Mbps");
        assert_eq!(format_link_speed(Some(1_000_000_000)), "1.0 Gbps");
        assert_eq!(format_link_speed(Some(10_000_000_000)), "10 Gbps");
    }

    #[test]
    fn eta_switches_to_hours_only_when_needed() {
        assert_eq!(format_eta(None), "—");
        assert_eq!(format_eta(Some(0)), "—");
        assert_eq!(format_eta(Some(9)), "0:09");
        assert_eq!(format_eta(Some(75)), "1:15");
        assert_eq!(format_eta(Some(3661)), "1:01:01");
    }

    #[test]
    fn percent_clamps_and_handles_unknown_totals() {
        assert_eq!(percent(50, 0), 0.0);
        assert_eq!(percent(25, 100), 25.0);
        assert_eq!(percent(200, 100), 100.0);
    }

    #[test]
    fn host_prefers_url_parsing_and_falls_back_for_partial_links() {
        assert_eq!(host_of("https://example.com/a/b.zip"), "example.com");
        assert_eq!(host_of("http://example.com:8080/a"), "example.com:8080");
        assert_eq!(host_of("https://user@example.com/x"), "example.com");
        assert_eq!(host_of("https://example.com"), "example.com");
        assert_eq!(host_of("http://files.local/path"), "files.local");
    }

    #[test]
    fn categories_follow_the_last_extension() {
        assert_eq!(category_of("movie.MKV"), Category::Video);
        assert_eq!(category_of("song.flac"), Category::Audio);
        assert_eq!(category_of("report.pdf"), Category::Document);
        assert_eq!(category_of("backup.tar.gz"), Category::Archive);
        assert_eq!(category_of("setup.exe"), Category::Program);
        assert_eq!(category_of("notes"), Category::Other);
        assert_eq!(category_of("trailing."), Category::Other);
    }

    #[test]
    fn status_labels_and_phases() {
        assert_eq!(status_label(DownloadStatus::Error), "failed");
        assert_eq!(status_label(DownloadStatus::Completed), "completed");
        assert_eq!(status_tone(DownloadStatus::Paused), "warn");
        assert_eq!(
            phase_label(DownloadStatus::Downloading, "starting"),
            Some("connecting")
        );
        assert_eq!(phase_label(DownloadStatus::Paused, "starting"), None);
    }

    #[test]
    fn spark_paths_need_two_points_and_floor_flat_values() {
        assert_eq!(
            spark_paths(&[1.0], 280.0, 46.0),
            (String::new(), String::new())
        );
        let (line, area) = spark_paths(&[0.0, 0.0], 280.0, 46.0);
        assert_eq!(line, "M0.0 44.5 L280.0 44.5");
        assert_eq!(area, "M0.0 44.5 L280.0 44.5 L 280 46 L 0 46 Z");
        let (line, _) = spark_paths(&[1.0, 2.0, 1.0], 280.0, 46.0);
        assert_eq!(line, "M0.0 23.0 L140.0 0.0 L280.0 23.0");
    }

    #[test]
    fn formatted_dates_are_stable_for_both_languages() {
        let ms = 1_700_000_000_000; // a fixed instant; rendered in the machine's zone
        let en = format_when(ms, Lang::En);
        assert!(
            en.contains(':') && en.contains(','),
            "unexpected en date: {en}"
        );
        let ar = format_when(ms, Lang::Ar);
        assert!(ar.contains('،'), "unexpected ar date: {ar}");
        assert!(
            ar.chars().any(|ch| ('٠'..='٩').contains(&ch)),
            "arabic date should use arabic-indic digits: {ar}"
        );
    }
}
