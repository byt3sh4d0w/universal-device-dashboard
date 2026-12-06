use crate::core::{Device, Metric, MetricStatus, SamplingWorker, Snapshot};
use crate::inventory::{self, InventoryEntry};
use crate::pairing::{PairingService, PairingSession};
use std::sync::{Arc, Mutex};
use tauri::Manager;

mod history_commands;
#[cfg(windows)]
mod process_confirmation;

#[tauri::command]
fn get_snapshot(worker: tauri::State<'_, Arc<SamplingWorker>>) -> Option<Arc<Snapshot>> {
    worker.read_snapshot()
}

#[tauri::command]
fn list_devices(worker: tauri::State<'_, Arc<SamplingWorker>>) -> Vec<Device> {
    worker.list_devices()
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum InventoryKind {
    Services,
    Applications,
}

#[tauri::command]
async fn list_inventory(kind: InventoryKind) -> Metric<Vec<InventoryEntry>> {
    static SERVICE_SCAN: Mutex<()> = Mutex::new(());
    static APPLICATION_SCAN: Mutex<()> = Mutex::new(());
    tauri::async_runtime::spawn_blocking(move || {
        let lock = match kind {
            InventoryKind::Services => &SERVICE_SCAN,
            InventoryKind::Applications => &APPLICATION_SCAN,
        };
        let Ok(_guard) = lock.try_lock() else {
            return Metric::missing(
                MetricStatus::Unavailable,
                "An inventory scan is in progress. Refresh to retry.",
            );
        };
        match kind {
            InventoryKind::Services => inventory::services(),
            InventoryKind::Applications => inventory::applications(),
        }
    })
    .await
    .unwrap_or_else(|_| Metric::missing(MetricStatus::Error, "The inventory scan failed"))
}

#[tauri::command]
async fn request_process_end(
    pid: u32,
    start_time: u64,
    window: tauri::WebviewWindow,
    worker: tauri::State<'_, Arc<SamplingWorker>>,
) -> Result<bool, &'static str> {
    #[cfg(windows)]
    return process_confirmation::request(pid, start_time, window, worker.inner().as_ref()).await;
    #[cfg(not(windows))]
    {
        let _ = (pid, start_time, window, worker);
        Err("Ending processes is unavailable on this platform")
    }
}

#[tauri::command]
fn set_refresh_interval(
    seconds: u64,
    worker: tauri::State<'_, Arc<SamplingWorker>>,
) -> Result<(), &'static str> {
    worker.set_refresh_interval(seconds)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteSharing {
    suggested_address: Option<String>,
    session: Option<PairingSession>,
    saved_viewers: Vec<String>,
}

#[tauri::command]
async fn remote_sharing(
    pairing: tauri::State<'_, Arc<PairingService>>,
) -> Result<RemoteSharing, String> {
    let pairing = Arc::clone(pairing.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let session = pairing.status()?;
        Ok(RemoteSharing {
            suggested_address: if session.is_none() {
                crate::pairing::suggested_address()
            } else {
                None
            },
            saved_viewers: if session.is_none() {
                pairing.saved_viewers()?
            } else {
                Vec::new()
            },
            session,
        })
    })
    .await
    .map_err(|_| "Could not check remote sharing".to_owned())?
}

#[tauri::command]
async fn start_remote_sharing(
    address: String,
    duration_minutes: u16,
    pairing: tauri::State<'_, Arc<PairingService>>,
    worker: tauri::State<'_, Arc<SamplingWorker>>,
) -> Result<PairingSession, String> {
    let address = address
        .parse::<std::net::Ipv4Addr>()
        .map_err(|_| "Enter this PC’s private IPv4 address".to_owned())?;
    let pairing = Arc::clone(pairing.inner());
    let worker = Arc::clone(worker.inner());
    tauri::async_runtime::spawn_blocking(move || pairing.start(address, duration_minutes, worker))
        .await
        .map_err(|_| "Could not start remote sharing".to_owned())?
}

#[tauri::command]
async fn revoke_remote_viewer(
    id: String,
    pairing: tauri::State<'_, Arc<PairingService>>,
) -> Result<(), String> {
    let pairing = Arc::clone(pairing.inner());
    tauri::async_runtime::spawn_blocking(move || pairing.revoke(&id))
        .await
        .map_err(|_| "Could not revoke remote viewer".to_owned())?
}

#[tauri::command]
async fn create_remote_invitation(
    pairing: tauri::State<'_, Arc<PairingService>>,
) -> Result<PairingSession, String> {
    let pairing = Arc::clone(pairing.inner());
    tauri::async_runtime::spawn_blocking(move || pairing.invite())
        .await
        .map_err(|_| "Could not create a pairing code".to_owned())?
}

#[tauri::command]
async fn stop_remote_sharing(pairing: tauri::State<'_, Arc<PairingService>>) -> Result<(), String> {
    let pairing = Arc::clone(pairing.inner());
    tauri::async_runtime::spawn_blocking(move || pairing.stop())
        .await
        .map_err(|_| "Could not stop remote sharing".to_owned())?
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let worker = Arc::new(SamplingWorker::start()?);
    let app = tauri::Builder::default()
        .manage(worker)
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            let samples = Arc::clone(app.state::<Arc<SamplingWorker>>().inner());
            if let Ok(recorder) = crate::recorder::RecordingWorker::start(
                &data_dir.join("black-box.sqlite3"),
                samples,
            ) {
                app.manage(Arc::new(recorder));
            }
            app.manage(Arc::new(PairingService::with_data_dir(data_dir)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            list_devices,
            list_inventory,
            request_process_end,
            set_refresh_interval,
            remote_sharing,
            start_remote_sharing,
            stop_remote_sharing,
            revoke_remote_viewer,
            create_remote_invitation,
            history_commands::black_box_status,
            history_commands::black_box_configure,
            history_commands::black_box_sessions,
            history_commands::black_box_read,
            history_commands::black_box_bookmark,
            history_commands::black_box_diagnose,
            history_commands::capture_system_change,
            history_commands::list_system_changes,
            history_commands::compare_system_changes
        ])
        .build(tauri::generate_context!())?;
    let handle = app.handle().clone();
    let exit_code = app.run_return(|_, _| {});
    // Join after the webview event loop has stopped, never inside a UI callback.
    let _ = handle.state::<Arc<PairingService>>().stop();
    if let Some(recorder) = handle.try_state::<Arc<crate::recorder::RecordingWorker>>() {
        recorder.shutdown();
    }
    handle.state::<Arc<SamplingWorker>>().shutdown();
    if exit_code != 0 {
        return Err(format!("Desktop event loop exited with code {exit_code}").into());
    }
    Ok(())
}
