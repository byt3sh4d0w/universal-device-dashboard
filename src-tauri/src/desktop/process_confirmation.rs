use crate::core::{MetricStatus, SamplingWorker};
use crate::process_control;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    IDCANCEL, IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MessageBoxW,
};
use windows::core::{PCWSTR, w};

const MAX_SAMPLE_AGE_MS: u128 = 15_000;

pub(super) async fn request(
    pid: u32,
    start_time: u64,
    window: tauri::WebviewWindow,
    worker: &SamplingWorker,
) -> Result<bool, &'static str> {
    static OPEN_PROMPT: Mutex<()> = Mutex::new(());
    let snapshot = worker
        .read_snapshot()
        .ok_or("No process sample is available")?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "System time is unavailable")?
        .as_millis();
    let sampled = snapshot.sampled_at_ms;
    // A row sampled in its creation second could refer to another PID holder from that second.
    if start_time == 0
        || sampled / 1000 <= start_time
        || !now
            .checked_sub(u128::from(sampled))
            .is_some_and(|age| age <= MAX_SAMPLE_AGE_MS)
    {
        return Err("Wait for a fresh process sample and try again");
    }
    let row = snapshot
        .processes
        .value
        .as_ref()
        .filter(|_| snapshot.processes.status == MetricStatus::Ok)
        .and_then(|rows| {
            rows.iter()
                .find(|row| row.pid == pid && row.start_time == start_time)
        })
        .ok_or("The process is no longer in the current sample")?;
    let name: String = row
        .name
        .chars()
        .filter(|character| {
            !character.is_control()
                && !matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(120)
        .collect();
    drop(snapshot);
    tauri::async_runtime::spawn_blocking(move || {
        let _prompt = OPEN_PROMPT
            .try_lock()
            .map_err(|_| "A process confirmation is already open")?;
        let identity = process_control::process_identity(pid, start_time)
            .ok_or("This process has changed or Windows permissions prevent ending it")?;
        let owner = window
            .hwnd()
            .map_err(|_| "The dashboard window is unavailable")?;
        let text: Vec<_> =
            format!("End {name} (PID {pid})?\n\nUnsaved work in this process may be lost.")
                .encode_utf16()
                .chain([0])
                .collect();
        // The Tauri window is held for the call. The UTF-16 buffer is NUL-terminated and live
        // until the modal, cancel-default Win32 dialog returns.
        let choice = unsafe {
            MessageBoxW(
                Some(HWND(owner.0)),
                PCWSTR(text.as_ptr()),
                w!("End process"),
                MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        };
        if choice == IDCANCEL {
            return Ok(false);
        }
        if choice != IDOK {
            return Err("Could not show process confirmation");
        }
        let result = process_control::end_process(pid, &identity);
        tracing::info!(success = result.is_ok(), "Local process end requested");
        result.map(|()| true)
    })
    .await
    .map_err(|_| "The process action failed")?
}
