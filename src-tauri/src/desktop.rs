use crate::core::{Device, Metric, MetricStatus, PerformanceMode, SamplingWorker, Snapshot};
use crate::inventory::{self, InventoryEntry};
use crate::pairing::{PairingService, PairingSession};
use crate::process_control::{ProcessActionKind, ProcessActionReport, ProcessPriority};
use crate::startup_services::{ServiceAction, StartupEntry};
use std::collections::HashMap;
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
fn get_snapshot_if_newer(
    last_sequence: Option<u64>,
    include_processes: bool,
    worker: tauri::State<'_, Arc<SamplingWorker>>,
) -> Option<Arc<Snapshot>> {
    let snapshot = worker.read_snapshot()?;
    if last_sequence == Some(snapshot.sequence) {
        return None;
    }
    if include_processes {
        return Some(snapshot);
    }
    let mut compact = (*snapshot).clone();
    compact.processes = Metric::missing(
        MetricStatus::Unavailable,
        "Process list omitted on non-process view",
    );
    Some(Arc::new(compact))
}

#[tauri::command]
fn set_performance_mode(mode: PerformanceMode, worker: tauri::State<'_, Arc<SamplingWorker>>) {
    worker.set_performance_mode(mode);
}

#[tauri::command]
async fn execute_process_action(
    pid: u32,
    start_time: u64,
    action: ProcessActionKind,
    priority: Option<ProcessPriority>,
) -> Result<ProcessActionReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::process_control::execute_action(pid, start_time, action, priority)
            .map_err(str::to_owned)
    })
    .await
    .map_err(|_| "Process action failed".to_owned())?
}

#[tauri::command]
async fn open_process_location(pid: u32, start_time: u64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::process_control::open_executable_location(pid, start_time).map_err(str::to_owned)
    })
    .await
    .map_err(|_| "Could not open executable location".to_owned())?
}

#[tauri::command]
async fn get_process_pss(pids: Vec<u32>) -> Option<u64> {
    tauri::async_runtime::spawn_blocking(move || crate::process_control::read_process_pss(&pids))
        .await
        .ok()
        .flatten()
}

#[tauri::command]
async fn get_process_icons(keys: Vec<String>) -> HashMap<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Ok(mut cache) = crate::icons::shared_icon_cache().lock() else {
            return HashMap::new();
        };
        cache.get_or_resolve(&keys)
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
async fn list_startup_entries() -> Result<Vec<StartupEntry>, String> {
    tauri::async_runtime::spawn_blocking(crate::startup_services::list_startup_entries)
        .await
        .map_err(|_| "Could not list startup entries".to_owned())?
}

#[tauri::command]
async fn set_startup_enabled(id: String, enabled: bool) -> Result<StartupEntry, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::startup_services::set_startup_enabled(&id, enabled)
    })
    .await
    .map_err(|_| "Could not update startup entry".to_owned())?
}

#[tauri::command]
async fn control_service(unit_name: String, action: ServiceAction) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::startup_services::control_service(&unit_name, action)
    })
    .await
    .map_err(|_| "Service action failed".to_owned())?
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
            get_snapshot_if_newer,
            set_performance_mode,
            list_devices,
            list_inventory,
            request_process_end,
            execute_process_action,
            open_process_location,
            get_process_pss,
            get_process_icons,
            list_startup_entries,
            set_startup_enabled,
            control_service,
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
