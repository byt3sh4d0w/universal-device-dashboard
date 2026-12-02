use crate::core::{Device, SamplingWorker, Snapshot};
use std::sync::Arc;
use tauri::Manager;

#[tauri::command]
fn get_snapshot(worker: tauri::State<'_, SamplingWorker>) -> Option<Arc<Snapshot>> {
    worker.read_snapshot()
}

#[tauri::command]
fn list_devices(worker: tauri::State<'_, SamplingWorker>) -> Vec<Device> {
    worker.list_devices()
}

#[tauri::command]
fn set_refresh_interval(
    seconds: u64,
    worker: tauri::State<'_, SamplingWorker>,
) -> Result<(), &'static str> {
    worker.set_refresh_interval(seconds)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let worker = SamplingWorker::start()?;
    let app = tauri::Builder::default()
        .manage(worker)
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            list_devices,
            set_refresh_interval
        ])
        .build(tauri::generate_context!())?;
    let handle = app.handle().clone();
    let exit_code = app.run_return(|_, _| {});
    // Join after the webview event loop has stopped, never inside a UI callback.
    handle.state::<SamplingWorker>().shutdown();
    if exit_code != 0 {
        return Err(format!("Desktop event loop exited with code {exit_code}").into());
    }
    Ok(())
}
