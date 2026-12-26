//! End-to-end tests for the transfer core against a local HTTP range server.
//! They verify the two things that matter most: the bytes on disk are exact, and a
//! paused download resumes without skipping or duplicating data.

use majra_core::{
    BrowserContext, BrowserCookie, DownloadEvent, DownloadManager, DownloadRequest,
    DownloadSnapshot, DownloadStatus,
};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

#[derive(Clone, Copy)]
struct ServerConfig {
    ranges: bool,
    throttle: Option<(usize, Duration)>,
}

fn payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 7) % 251) as u8).collect()
}

async fn start_server(payload: Arc<Vec<u8>>, config: ServerConfig) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let handle = tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let payload = payload.clone();
            tokio::spawn(async move { serve(stream, payload, config, config.ranges).await });
        }
    });
    (addr, handle)
}

/// A host that answers the probe with 206 and then ignores `Range` on every later
/// request. Some CDNs do this once a session is established, and the engine has to
/// notice instead of failing the transfer.
async fn start_lying_server(payload: Arc<Vec<u8>>) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let served = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let handle = tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let payload = payload.clone();
            let grant = served.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0;
            tokio::spawn(async move {
                serve(
                    stream,
                    payload,
                    ServerConfig {
                        ranges: true,
                        throttle: None,
                    },
                    grant,
                )
                .await
            });
        }
    });
    (addr, handle)
}

async fn serve(
    mut stream: TcpStream,
    payload: Arc<Vec<u8>>,
    config: ServerConfig,
    range_granted: bool,
) {
    let mut head = Vec::new();
    let mut buf = [0u8; 2048];
    loop {
        let Ok(n) = stream.read(&mut buf).await else {
            return;
        };
        if n == 0 {
            return;
        }
        head.extend_from_slice(&buf[..n]);
        if head.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
        if head.len() > 64 * 1024 {
            return;
        }
    }

    let text = String::from_utf8_lossy(&head);
    let range = text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if !name.trim().eq_ignore_ascii_case("range") {
            return None;
        }
        let spec = value.trim().strip_prefix("bytes=")?;
        let (start, end) = spec.split_once('-')?;
        Some((start.parse::<u64>().ok()?, end.parse::<u64>().ok()?))
    });

    let total = payload.len() as u64;
    let (start, end, partial) = match range {
        Some((start, end)) if range_granted && total > 0 => {
            (start.min(total - 1), end.min(total - 1), true)
        }
        _ => (0, total.saturating_sub(1), false),
    };

    let header = if partial {
        format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nETag: \"majra-test\"\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
            end - start + 1
        )
    } else {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nETag: \"majra-test\"\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n"
        )
    };
    if stream.write_all(header.as_bytes()).await.is_err() {
        return;
    }

    let body = &payload[start as usize..=end as usize];
    match config.throttle {
        Some((chunk, delay)) => {
            for piece in body.chunks(chunk) {
                if stream.write_all(piece).await.is_err() {
                    return;
                }
                tokio::time::sleep(delay).await;
            }
        }
        None => {
            let _ = stream.write_all(body).await;
        }
    }
    let _ = stream.shutdown().await;
}

fn snapshot_of(event: DownloadEvent) -> DownloadSnapshot {
    match event {
        DownloadEvent::Progress { snapshot }
        | DownloadEvent::Done { snapshot }
        | DownloadEvent::Paused { snapshot }
        | DownloadEvent::Cancelled { snapshot }
        | DownloadEvent::Error { snapshot } => snapshot,
    }
}

async fn wait_status(
    rx: &mut broadcast::Receiver<DownloadEvent>,
    id: &str,
    status: DownloadStatus,
) -> DownloadSnapshot {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(90);
    loop {
        let event = tokio::time::timeout_at(deadline, rx.recv())
            .await
            .expect("timed out waiting for the download")
            .expect("event stream closed");
        let snapshot = snapshot_of(event);
        if snapshot.id == id && snapshot.status == status {
            return snapshot;
        }
    }
}

async fn wait_progress(rx: &mut broadcast::Receiver<DownloadEvent>, id: &str) -> DownloadSnapshot {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    loop {
        let event = tokio::time::timeout_at(deadline, rx.recv())
            .await
            .expect("timed out waiting for progress")
            .expect("event stream closed");
        let snapshot = snapshot_of(event);
        // Connection counters advance only after the writer puts bytes on disk; the
        // transfer total counts buffered bytes that a pause may still roll back.
        let written: u64 = snapshot
            .connections
            .iter()
            .map(|connection| connection.downloaded_bytes)
            .sum();
        if snapshot.id == id && snapshot.status == DownloadStatus::Downloading && written > 0 {
            return snapshot;
        }
    }
}

/// With one slot, a second download must wait in the queue and start only when the
/// first one stops, the way IDM schedules its list.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn second_download_waits_in_queue_until_a_slot_frees() {
    let data = Arc::new(payload(8 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: true,
            throttle: Some((16 * 1024, Duration::from_millis(2))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let first_target = dir.path().join("first.bin");
    let second_target = dir.path().join("second.bin");

    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    manager.set_max_active(1);
    assert_eq!(manager.max_active(), 1);
    let mut rx = manager.subscribe();

    let first = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/first.bin"),
            destination: first_target.display().to_string(),
            connections: 2,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start first");
    let second = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/second.bin"),
            destination: second_target.display().to_string(),
            connections: 2,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start second");

    let queued = wait_status(&mut rx, &second, DownloadStatus::Queued).await;
    assert_eq!(queued.downloaded_bytes, 0);
    assert_eq!(manager.active_count(), 1, "only the first row runs");
    assert!(
        !second_target.exists(),
        "a queued download must not create its file yet"
    );

    // Pausing the running row frees the slot and the queued one takes it.
    manager.pause(&first).await.expect("pause first");
    wait_status(&mut rx, &first, DownloadStatus::Paused).await;
    wait_status(&mut rx, &second, DownloadStatus::Downloading).await;
    let done = wait_status(&mut rx, &second, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, data.len() as u64);
    assert_eq!(std::fs::read(&second_target).expect("read"), *data);

    // The paused row can resume now that nothing else is running.
    manager.resume(&first).await.expect("resume first");
    let done = wait_status(&mut rx, &first, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, data.len() as u64);
    assert_eq!(std::fs::read(&first_target).expect("read"), *data);
    server.abort();
}

/// Raising the limit must fill every free slot, not just one, and lowering it must not
/// start anything while the running rows still exceed it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn raising_the_limit_fills_every_free_slot() {
    let data = Arc::new(payload(16 * 1024 * 1024));
    let (addr, server) = start_server(
        data,
        ServerConfig {
            ranges: true,
            throttle: Some((16 * 1024, Duration::from_millis(10))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    manager.set_max_active(1);
    let mut rx = manager.subscribe();

    let start = |name: &str| {
        let manager = manager.clone();
        let url = format!("http://{addr}/{name}");
        let destination = dir.path().join(name).display().to_string();
        async move {
            manager
                .start(DownloadRequest {
                    url,
                    destination,
                    connections: 2,
                    interface_ids: Vec::new(),
                    block_size: None,
                    extract: false,
                    file_name: None,
                    browser: None,
                })
                .await
                .expect("start")
        }
    };

    let first = start("raise-a.bin").await;
    let second = start("raise-b.bin").await;
    let third = start("raise-c.bin").await;
    wait_status(&mut rx, &second, DownloadStatus::Queued).await;
    wait_status(&mut rx, &third, DownloadStatus::Queued).await;
    assert_eq!(manager.active_count(), 1);

    manager.set_max_active(3);
    wait_status(&mut rx, &second, DownloadStatus::Downloading).await;
    wait_status(&mut rx, &third, DownloadStatus::Downloading).await;
    assert_eq!(manager.active_count(), 3);

    manager.set_max_active(1);
    assert_eq!(
        manager.active_count(),
        3,
        "lowering the limit never stops a running row"
    );
    let fourth = start("raise-d.bin").await;
    wait_status(&mut rx, &fourth, DownloadStatus::Queued).await;
    assert_eq!(manager.active_count(), 3);

    for id in [&first, &second, &third, &fourth] {
        manager.cancel(id).await.ok();
        manager.forget(id);
    }
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn multi_connection_download_matches_bytes() {
    let data = Arc::new(payload(4 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: true,
            throttle: None,
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("multi.bin");

    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/multi.bin"),
            destination: target.display().to_string(),
            connections: 4,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");

    let done = wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, data.len() as u64);
    assert_eq!(done.connections.len(), 4);
    let written = std::fs::read(&target).expect("read file");
    assert_eq!(written, *data, "downloaded bytes differ from the source");
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_then_resume_keeps_integrity() {
    let data = Arc::new(payload(24 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: true,
            throttle: Some((16 * 1024, Duration::from_millis(8))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("resume.bin");

    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/resume.bin"),
            destination: target.display().to_string(),
            connections: 4,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");

    // Wait until at least 2 MB have been written to disk, so the paused snapshot has
    // durable bytes to report: bytes still buffered in a worker are rolled back when the
    // attempt is cancelled, because resume fetches them again. Connection counters only
    // advance after the writer has stored a chunk.
    let progress = {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        loop {
            let event = tokio::time::timeout_at(deadline, rx.recv())
                .await
                .expect("timed out waiting for progress")
                .expect("event stream closed");
            let snapshot = snapshot_of(event);
            let written: u64 = snapshot
                .connections
                .iter()
                .map(|connection| connection.downloaded_bytes)
                .sum();
            if snapshot.id == id
                && snapshot.status == DownloadStatus::Downloading
                && written >= 2 * 1024 * 1024
            {
                break snapshot;
            }
        }
    };
    assert!(progress.downloaded_bytes < progress.total_bytes);

    manager.pause(&id).await.expect("pause");
    let paused = wait_status(&mut rx, &id, DownloadStatus::Paused).await;
    assert!(paused.downloaded_bytes > 0);
    assert!(paused.downloaded_bytes < paused.total_bytes);
    assert!(target.exists());
    let state_file = dir.path().join("resume.bin.majra.json");
    assert!(state_file.exists(), "pause must persist resume state");

    manager.resume(&id).await.expect("resume");
    let done = wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, data.len() as u64);
    let written = std::fs::read(&target).expect("read file");
    assert_eq!(written, *data, "resumed bytes differ from the source");
    assert!(
        !state_file.exists(),
        "completed download drops its state file"
    );
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancel_after_pause_removes_partial_file() {
    let data = Arc::new(payload(16 * 1024 * 1024));
    let (addr, server) = start_server(
        data,
        ServerConfig {
            ranges: true,
            throttle: Some((16 * 1024, Duration::from_millis(2))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("cancel.bin");

    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/cancel.bin"),
            destination: target.display().to_string(),
            connections: 4,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");

    wait_progress(&mut rx, &id).await;
    manager.pause(&id).await.expect("pause");
    wait_status(&mut rx, &id, DownloadStatus::Paused).await;
    assert!(target.exists());

    manager.cancel(&id).await.expect("cancel");
    let cancelled = manager.snapshot(&id).expect("snapshot");
    assert_eq!(cancelled.status, DownloadStatus::Cancelled);
    assert!(!target.exists(), "cancel must remove the partial file");
    assert!(
        !dir.path().join("cancel.bin.majra.json").exists(),
        "cancel must remove the resume state"
    );
    assert!(manager.forget(&id));
    assert!(manager.snapshot(&id).is_none());
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn server_without_ranges_falls_back_to_one_stream() {
    let data = Arc::new(payload(8 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: false,
            throttle: None,
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("single.bin");

    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/single.bin"),
            destination: target.display().to_string(),
            connections: 8,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");

    let done = wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, data.len() as u64);
    let written = std::fs::read(&target).expect("read file");
    assert_eq!(written, *data);
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn server_that_ignores_ranges_after_the_probe_still_finishes() {
    let data = Arc::new(payload(8 * 1024 * 1024));
    let (addr, server) = start_lying_server(data.clone()).await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("lying.bin");

    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/lying.bin"),
            destination: target.display().to_string(),
            connections: 8,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");

    let done = wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, data.len() as u64);
    assert!(done.error.is_none());
    let written = std::fs::read(&target).expect("read file");
    assert_eq!(written, *data);
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn history_survives_a_restart_and_resumes() {
    let data = Arc::new(payload(8 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: true,
            throttle: Some((16 * 1024, Duration::from_millis(8))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("history.bin");
    let catalog_path = dir.path().join("downloads.json");

    let manager = DownloadManager::with_catalog_path(catalog_path.clone());
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/history.bin"),
            destination: target.display().to_string(),
            connections: 2,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");

    wait_progress(&mut rx, &id).await;
    manager.pause(&id).await.expect("pause");
    let paused = wait_status(&mut rx, &id, DownloadStatus::Paused).await;
    let partial = paused.downloaded_bytes;
    assert!(partial > 0 && partial < data.len() as u64);
    drop(manager);

    // A new manager reads the catalog: the row is back, paused, with its byte count.
    let manager = DownloadManager::with_catalog_path(catalog_path);
    let restored = manager.list();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].id, id);
    assert_eq!(restored[0].status, DownloadStatus::Paused);
    assert_eq!(restored[0].downloaded_bytes, partial);

    let mut rx = manager.subscribe();
    manager.resume(&id).await.expect("resume restored");
    let done = wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, data.len() as u64);
    assert_eq!(std::fs::read(&target).expect("read"), *data);
    server.abort();
}

/// Minimal stored-only ZIP writer for tests. Sizes live in the local header, which is the
/// shape Majra's progressive extractor can consume before the central directory arrives.
fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32fast::hash(data);
        let size = data.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn extracts_zip_while_the_download_is_running() {
    let big = payload(200 * 1024);
    let small = payload(300 * 1024);
    let archive = Arc::new(stored_zip(&[
        ("alpha.bin", big.as_slice()),
        ("folder/beta.bin", small.as_slice()),
        ("../escape.txt", &b"must not land outside"[..]),
    ]));
    // One connection plus small blocks makes the order deterministic: alpha.bin lands in
    // the first blocks, so the extractor can finish it while the rest still arrives.
    let (addr, server) = start_server(
        archive,
        ServerConfig {
            ranges: true,
            throttle: Some((2048, Duration::from_millis(3))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("bundle.zip");

    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/bundle.zip"),
            destination: target.display().to_string(),
            connections: 1,
            interface_ids: Vec::new(),
            block_size: Some(128 * 1024),
            extract: true,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");

    let mut overlapped = false;
    let done = loop {
        let event = rx.recv().await.expect("event");
        match event {
            DownloadEvent::Progress { snapshot } => {
                if snapshot.status == DownloadStatus::Downloading
                    && snapshot
                        .extraction
                        .as_ref()
                        .is_some_and(|extraction| extraction.entries_done > 0)
                {
                    overlapped = true;
                }
            }
            DownloadEvent::Done { snapshot } => break snapshot,
            DownloadEvent::Error { snapshot } => {
                panic!("download failed: {:?}", snapshot.error);
            }
            _ => {}
        }
    };

    let extraction = done.extraction.expect("extraction snapshot");
    assert_eq!(done.id, id);
    assert_eq!(extraction.status, "done", "{:?}", extraction.error);
    assert_eq!(extraction.entries_total, Some(3));
    assert_eq!(
        extraction.entries_done, 3,
        "the traversal entry is processed"
    );
    assert!(overlapped, "extraction must start before the download ends");

    let root = dir.path().join("bundle");
    assert_eq!(std::fs::read(root.join("alpha.bin")).expect("alpha"), big);
    assert_eq!(
        std::fs::read(root.join("folder").join("beta.bin")).expect("beta"),
        small
    );
    assert!(
        !dir.path().join("escape.txt").exists(),
        "zip-slip entry escaped the extraction folder"
    );
    server.abort();
}

/// Several archives must download and unpack at the same time. The app has no built-in
/// cap: with the limit at 0 every row starts at once, and each row's extractor runs
/// beside its transfer.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn three_archives_download_and_extract_together() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    manager.set_max_active(0);
    assert_eq!(manager.max_active(), 0, "zero means no limit");
    let mut rx = manager.subscribe();

    let mut ids = Vec::new();
    let mut archives = Vec::new();
    for index in 0..3 {
        let body = payload(600 * 1024);
        let name = format!("entry-{index}.bin");
        let archive = Arc::new(stored_zip(&[(name.as_str(), body.as_slice())]));
        let (addr, server) = start_server(
            archive,
            ServerConfig {
                ranges: true,
                throttle: Some((16 * 1024, Duration::from_millis(2))),
            },
        )
        .await;
        let id = manager
            .start(DownloadRequest {
                url: format!("http://{addr}/set-{index}.zip"),
                destination: dir
                    .path()
                    .join(format!("set-{index}.zip"))
                    .display()
                    .to_string(),
                connections: 2,
                interface_ids: Vec::new(),
                block_size: None,
                extract: true,
                file_name: None,
                browser: None,
            })
            .await
            .expect("start");
        ids.push(id);
        archives.push((server, format!("set-{index}"), name, body));
    }

    assert_eq!(
        manager.active_count(),
        3,
        "no cap means every archive starts at once"
    );

    let mut done = std::collections::HashSet::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while done.len() < 3 {
        let event = tokio::time::timeout_at(deadline, rx.recv())
            .await
            .expect("timed out waiting for the three downloads")
            .expect("event stream closed");
        match event {
            DownloadEvent::Done { snapshot } => {
                assert_eq!(snapshot.downloaded_bytes, snapshot.total_bytes);
                let extraction = snapshot.extraction.expect("extraction snapshot");
                assert_eq!(extraction.status, "done", "{:?}", extraction.error);
                done.insert(snapshot.id);
            }
            DownloadEvent::Error { snapshot } => {
                panic!("download failed: {:?}", snapshot.error);
            }
            _ => {}
        }
    }
    assert_eq!(done.len(), 3);

    for (server, root, name, body) in archives {
        let written = std::fs::read(dir.path().join(&root).join(&name)).expect("extracted entry");
        assert_eq!(written, body);
        server.abort();
    }
}

/// The list has to tell the truth about a slow start: the row exists and says
/// "connecting" before any byte lands, then flips to "downloading" once data arrives.
/// Without that, a big file from a slow host looks like a frozen app at 0 %.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_row_says_connecting_before_the_first_byte() {
    let data = Arc::new(payload(8 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: true,
            throttle: Some((256 * 1024, Duration::from_millis(40))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("slow.bin");

    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/slow.bin"),
            destination: target.display().to_string(),
            connections: 4,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");

    // The row is published before the first worker runs, so the oldest event is its
    // starting state: status downloading, no bytes, phase "starting".
    let first = snapshot_of(rx.recv().await.expect("first event"));
    assert_eq!(first.id, id);
    assert_eq!(first.status, DownloadStatus::Downloading);
    assert_eq!(first.phase, "starting");
    assert_eq!(first.downloaded_bytes, 0);

    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    let live = loop {
        let event = tokio::time::timeout_at(deadline, rx.recv())
            .await
            .expect("timed out waiting for the first byte")
            .expect("event stream closed");
        let snapshot = snapshot_of(event);
        if snapshot.id == id && snapshot.downloaded_bytes > 0 {
            break snapshot;
        }
    };
    assert_eq!(
        live.phase, "downloading",
        "a transfer with bytes on disk must not still say connecting"
    );

    wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    assert_eq!(std::fs::read(&target).expect("read file"), *data);
    server.abort();
}

/// A server that answers `Range` with `206` and `Content-Range: bytes a-b/*`, so the
/// total size is unknown. The probe must not treat the 16 KiB response length as the
/// whole file or the download would be cut off after the first block.
async fn start_unknown_total_server(payload: Arc<Vec<u8>>) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let payload = payload.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut buf = [0u8; 2048];
                loop {
                    let Ok(n) = stream.read(&mut buf).await else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    head.extend_from_slice(&buf[..n]);
                    if head.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                    if head.len() > 64 * 1024 {
                        return;
                    }
                }
                let text = String::from_utf8_lossy(&head);
                let range = text.lines().find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    if !name.trim().eq_ignore_ascii_case("range") {
                        return None;
                    }
                    let spec = value.trim().strip_prefix("bytes=")?;
                    let (start, end) = spec.split_once('-')?;
                    Some((start.parse::<u64>().ok()?, end.parse::<u64>().ok()?))
                });
                let total = payload.len() as u64;
                match range {
                    Some((start, end)) if total > 0 => {
                        let start = start.min(total - 1);
                        let end = end.min(total - 1);
                        let header = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/*\r\nContent-Length: {}\r\nETag: \"majra-test\"\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                            end - start + 1
                        );
                        if stream.write_all(header.as_bytes()).await.is_ok() {
                            let _ = stream
                                .write_all(&payload[start as usize..=end as usize])
                                .await;
                        }
                    }
                    _ => {
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nETag: \"majra-test\"\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n"
                        );
                        if stream.write_all(header.as_bytes()).await.is_ok() {
                            let _ = stream.write_all(&payload).await;
                        }
                    }
                }
                let _ = stream.shutdown().await;
            });
        }
    });
    (addr, handle)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unknown_content_range_total_falls_back_to_one_stream() {
    let data = Arc::new(payload(512 * 1024));
    let (addr, server) = start_unknown_total_server(data.clone()).await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("open-ended.bin");
    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/open-ended.bin"),
            destination: target.display().to_string(),
            connections: 4,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");
    let done = wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    assert_eq!(done.downloaded_bytes, data.len() as u64);
    let written = std::fs::read(&target).expect("read file");
    assert_eq!(
        written.len(),
        data.len(),
        "a 206 without a total must not be mistaken for a 16 KiB file"
    );
    assert_eq!(written, *data);
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fresh_download_never_collides_with_a_paused_partial() {
    let data = Arc::new(payload(8 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: true,
            throttle: Some((16 * 1024, Duration::from_millis(8))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("report.bin");
    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let request = || DownloadRequest {
        url: format!("http://{addr}/report.bin"),
        destination: target.display().to_string(),
        connections: 2,
        interface_ids: Vec::new(),
        block_size: None,
        extract: false,
        file_name: None,
        browser: None,
    };
    let first = manager.start(request()).await.expect("start first");
    wait_progress(&mut rx, &first).await;
    manager.pause(&first).await.expect("pause first");
    let paused = wait_status(&mut rx, &first, DownloadStatus::Paused).await;
    assert!(paused.downloaded_bytes > 0 && paused.downloaded_bytes < data.len() as u64);
    assert!(target.exists());

    // A second download to the same folder must not adopt the paused partial file as
    // its own or overwrite it; it gets the next free name.
    let second = manager.start(request()).await.expect("start second");
    let second_snapshot = manager.snapshot(&second).expect("second snapshot");
    let second_path = std::path::PathBuf::from(&second_snapshot.destination);
    assert_ne!(second_path, target);
    assert_eq!(
        second_path.file_name().and_then(|name| name.to_str()),
        Some("report (1).bin")
    );
    wait_status(&mut rx, &second, DownloadStatus::Completed).await;
    assert_eq!(std::fs::read(&second_path).expect("second file"), *data);
    assert!(target.exists(), "the paused partial must stay where it was");

    manager.resume(&first).await.expect("resume first");
    wait_status(&mut rx, &first, DownloadStatus::Completed).await;
    assert_eq!(std::fs::read(&target).expect("first file"), *data);
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_restored_extensionless_file_keeps_its_exact_path() {
    let data = Arc::new(payload(8 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: true,
            throttle: Some((16 * 1024, Duration::from_millis(8))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = dir.path().join("out");
    std::fs::create_dir(&folder).expect("folder");
    let catalog_path = dir.path().join("downloads.json");
    let manager = DownloadManager::with_catalog_path(catalog_path.clone());
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/README"),
            destination: folder.display().to_string(),
            connections: 2,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");
    let expected = folder.join("README");
    assert_eq!(
        manager.snapshot(&id).expect("snapshot").destination,
        expected.display().to_string()
    );
    wait_progress(&mut rx, &id).await;
    manager.pause(&id).await.expect("pause");
    wait_status(&mut rx, &id, DownloadStatus::Paused).await;
    drop(manager);

    let manager = DownloadManager::with_catalog_path(catalog_path);
    let mut rx = manager.subscribe();
    let restored = manager.list();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].status, DownloadStatus::Paused);
    manager.resume(&id).await.expect("resume restored");
    wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    let written = std::fs::read(&expected).expect("README file");
    assert_eq!(written, *data);
    assert!(
        !expected.join("README").exists(),
        "an extensionless file must not turn into a folder of the same name"
    );
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancel_clears_a_live_row_that_failed() {
    let data = payload(4096);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let served = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let server = tokio::spawn({
        let served = served.clone();
        async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let data = data.clone();
                let first = served.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0;
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let mut buf = [0u8; 2048];
                    loop {
                        let Ok(n) = stream.read(&mut buf).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        head.extend_from_slice(&buf[..n]);
                        if head.windows(4).any(|window| window == b"\r\n\r\n") {
                            break;
                        }
                    }
                    let response = if first {
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                            data.len()
                        )
                    } else {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_string()
                    };
                    if stream.write_all(response.as_bytes()).await.is_err() {
                        return;
                    }
                    if first {
                        let _ = stream.write_all(&data).await;
                    }
                    let _ = stream.shutdown().await;
                });
            }
        }
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("missing.bin");
    let manager = DownloadManager::with_catalog_path(dir.path().join("downloads.json"));
    let mut rx = manager.subscribe();
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/missing.bin"),
            destination: target.display().to_string(),
            connections: 2,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: None,
        })
        .await
        .expect("start");
    let failed = wait_status(&mut rx, &id, DownloadStatus::Error).await;
    assert!(failed.error.is_some());
    manager.cancel(&id).await.expect("cancel failed row");
    let cancelled = wait_status(&mut rx, &id, DownloadStatus::Cancelled).await;
    assert_eq!(cancelled.status, DownloadStatus::Cancelled);
    assert_eq!(
        manager.snapshot(&id).expect("snapshot").status,
        DownloadStatus::Cancelled
    );
    assert!(!target.exists(), "cancel removes the partial file");
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn completed_rows_drop_their_browser_cookies_from_disk() {
    let data = Arc::new(payload(8 * 1024 * 1024));
    let (addr, server) = start_server(
        data.clone(),
        ServerConfig {
            ranges: true,
            throttle: Some((16 * 1024, Duration::from_millis(8))),
        },
    )
    .await;
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("private.bin");
    let catalog_path = dir.path().join("downloads.json");
    let manager = DownloadManager::with_catalog_path(catalog_path.clone());
    let mut rx = manager.subscribe();
    let browser = BrowserContext {
        cookies: vec![BrowserCookie {
            name: "sid".into(),
            value: "topsecret-cookie".into(),
            domain: "127.0.0.1".into(),
            host_only: true,
            path: "/".into(),
            secure: false,
        }],
        ..BrowserContext::default()
    };
    let id = manager
        .start(DownloadRequest {
            url: format!("http://{addr}/private.bin"),
            destination: target.display().to_string(),
            connections: 2,
            interface_ids: Vec::new(),
            block_size: None,
            extract: false,
            file_name: None,
            browser: Some(browser),
        })
        .await
        .expect("start");
    wait_progress(&mut rx, &id).await;
    manager.pause(&id).await.expect("pause");
    wait_status(&mut rx, &id, DownloadStatus::Paused).await;
    let paused_json = std::fs::read_to_string(&catalog_path).expect("catalog");
    assert!(
        paused_json.contains("topsecret-cookie"),
        "a paused row still needs its cookie to resume"
    );
    manager.resume(&id).await.expect("resume");
    wait_status(&mut rx, &id, DownloadStatus::Completed).await;
    let finished_json = std::fs::read_to_string(&catalog_path).expect("catalog");
    assert!(
        !finished_json.contains("topsecret-cookie"),
        "a completed row must not leave its session cookie in downloads.json"
    );
    assert_eq!(std::fs::read(&target).expect("file"), *data);
    server.abort();
}
