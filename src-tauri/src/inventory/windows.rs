use super::{InventoryEntry, MAX_ENTRIES, finish};
use crate::core::{Metric, MetricStatus};
use std::mem::{size_of, size_of_val};
use windows::Win32::{
    Foundation::*,
    System::{Registry::*, Services::*},
};
use windows::core::{PCWSTR, PWSTR, w};

struct ServiceManager(SC_HANDLE);

impl Drop for ServiceManager {
    fn drop(&mut self) {
        // SAFETY: this type owns a successful local OpenSCManagerW handle.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

struct RegistryKey(HKEY);

impl Drop for RegistryKey {
    fn drop(&mut self) {
        // SAFETY: this type owns a successful RegOpenKeyExW handle.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

pub(super) fn services() -> Metric<Vec<InventoryEntry>> {
    // SAFETY: both null strings select the local machine and its active database.
    let manager = match unsafe {
        OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ENUMERATE_SERVICE)
    } {
        Ok(handle) => ServiceManager(handle),
        Err(error) => return service_error(error),
    };
    const MAX_BUFFER: usize = 256 * 1024;
    // Pointer-width words provide the record alignment and initialize all bytes, including padding.
    let mut buffer = vec![0usize; MAX_BUFFER / size_of::<usize>()];
    let mut entries = Vec::new();
    let mut resume = 0;
    for _ in 0..64 {
        let previous = resume;
        let mut needed = 0;
        let mut returned = 0;
        // SAFETY: the allocation is aligned for service records and all writable bytes are initialized.
        // The API writes the records and their UTF-16 string data into this allocation.
        let output = unsafe {
            std::slice::from_raw_parts_mut(
                buffer.as_mut_ptr().cast(),
                size_of_val(buffer.as_slice()),
            )
        };
        // SAFETY: the local SCM handle and output buffers remain valid for the synchronous call.
        let result = unsafe {
            EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(output),
                &mut needed,
                &mut returned,
                Some(&mut resume),
                PCWSTR::null(),
            )
        };
        if let Err(ref error) = result
            && error.code() != ERROR_MORE_DATA.to_hresult()
        {
            return service_error(error.clone());
        }
        let count = returned as usize;
        if count > MAX_BUFFER / size_of::<ENUM_SERVICE_STATUS_PROCESSW>()
            || entries.len() + count > MAX_ENTRIES
        {
            return invalid_services();
        }
        // SAFETY: SCM initialized `count` complete records in the checked, pointer-aligned buffer.
        let records = unsafe {
            std::slice::from_raw_parts(
                buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count,
            )
        };
        for record in records {
            let Some(id) = service_string(&buffer, record.lpServiceName) else {
                return invalid_services();
            };
            let Some(name) = service_string(&buffer, record.lpDisplayName) else {
                return invalid_services();
            };
            let status = record.ServiceStatusProcess.dwCurrentState;
            let pid = record.ServiceStatusProcess.dwProcessId;
            entries.push(InventoryEntry {
                id,
                name,
                detail: (pid != 0
                    && matches!(
                        status,
                        SERVICE_RUNNING
                            | SERVICE_PAUSED
                            | SERVICE_PAUSE_PENDING
                            | SERVICE_CONTINUE_PENDING
                    ))
                .then(|| format!("PID {pid}")),
                state: service_state(status).map(str::to_owned),
            });
        }
        if result.is_ok() {
            return finish(entries);
        }
        if resume == 0 || resume == previous {
            break;
        }
    }
    invalid_services()
}

fn invalid_services() -> Metric<Vec<InventoryEntry>> {
    Metric::missing(
        MetricStatus::Unavailable,
        "Windows service inventory exceeded its limits or returned invalid records",
    )
}

fn service_error(error: windows::core::Error) -> Metric<Vec<InventoryEntry>> {
    if error.code() == ERROR_ACCESS_DENIED.to_hresult() {
        Metric::missing(
            MetricStatus::PermissionDenied,
            "Reading the Windows Service Control Manager was denied",
        )
    } else {
        Metric::missing(
            MetricStatus::Unavailable,
            "Windows service inventory is unavailable",
        )
    }
}

fn service_string(buffer: &[usize], pointer: PWSTR) -> Option<String> {
    let byte_len = size_of_val(buffer);
    let offset = (pointer.0 as usize).checked_sub(buffer.as_ptr() as usize)?;
    if offset >= byte_len || !offset.is_multiple_of(size_of::<u16>()) {
        return None;
    }
    // SAFETY: the offset was validated against the original allocation and is aligned for u16.
    // The buffer was initialized and remains borrowed for the entire read.
    let data = unsafe {
        std::slice::from_raw_parts(
            buffer.as_ptr().cast::<u16>().add(offset / 2),
            (byte_len - offset) / 2,
        )
    };
    let end = data.iter().take(2048).position(|&word| word == 0)?;
    (end != 0).then(|| String::from_utf16_lossy(&data[..end]))
}

fn service_state(state: SERVICE_STATUS_CURRENT_STATE) -> Option<&'static str> {
    Some(match state {
        SERVICE_STOPPED => "Stopped",
        SERVICE_START_PENDING => "Starting",
        SERVICE_STOP_PENDING => "Stopping",
        SERVICE_RUNNING => "Running",
        SERVICE_CONTINUE_PENDING => "Resuming",
        SERVICE_PAUSE_PENDING => "Pausing",
        SERVICE_PAUSED => "Paused",
        _ => return None,
    })
}

pub(super) fn applications() -> Metric<Vec<InventoryEntry>> {
    let mut entries = Vec::new();
    let mut any_read = false;
    let mut denied = false;
    for (root, view, scope) in [
        (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, "machine-64"),
        (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, "machine-32"),
        (HKEY_CURRENT_USER, REG_SAM_FLAGS(0), "user"),
    ] {
        let mut key = HKEY::default();
        // SAFETY: this is a literal local registry path and the output handle is writable.
        let result = unsafe {
            RegOpenKeyExW(
                root,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
                None,
                KEY_ENUMERATE_SUB_KEYS | KEY_QUERY_VALUE | view,
                &mut key,
            )
        };
        match result {
            ERROR_SUCCESS => {
                let key = RegistryKey(key);
                match append_applications(&key, view, scope, &mut entries) {
                    Ok(()) => any_read = true,
                    Err(ERROR_ACCESS_DENIED) => denied = true,
                    Err(_) => {
                        return Metric::missing(
                            MetricStatus::Unavailable,
                            "Windows application inventory exceeded its limits or could not be read",
                        );
                    }
                }
            }
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => {}
            ERROR_ACCESS_DENIED => denied = true,
            _ => {
                return Metric::missing(
                    MetricStatus::Unavailable,
                    "Windows application registry is unavailable",
                );
            }
        }
    }
    if denied && !any_read {
        return Metric::missing(
            MetricStatus::PermissionDenied,
            "Reading the Windows application registry was denied",
        );
    }
    finish(entries)
}

fn append_applications(
    key: &RegistryKey,
    view: REG_SAM_FLAGS,
    scope: &str,
    rows: &mut Vec<InventoryEntry>,
) -> Result<(), WIN32_ERROR> {
    let mut subkey = [0u16; 256];
    for index in 0..=MAX_ENTRIES as u32 {
        let mut length = subkey.len() as u32;
        // SAFETY: the registry key remains open and the name buffer contains length writable words.
        let status = unsafe {
            RegEnumKeyExW(
                key.0,
                index,
                Some(PWSTR(subkey.as_mut_ptr())),
                &mut length,
                None,
                None,
                None,
                None,
            )
        };
        match status {
            ERROR_SUCCESS if index < MAX_ENTRIES as u32 && rows.len() < MAX_ENTRIES => {}
            ERROR_NO_MORE_ITEMS => return Ok(()),
            ERROR_SUCCESS => return Err(ERROR_MORE_DATA),
            other => return Err(other),
        }
        if length as usize >= subkey.len() {
            return Err(ERROR_MORE_DATA);
        }
        subkey[length as usize] = 0;
        let mut app_key = HKEY::default();
        // SAFETY: the enumerated name is terminated and the read-only handle stays in this scope.
        let opened = unsafe {
            RegOpenKeyExW(
                key.0,
                PCWSTR(subkey.as_ptr()),
                None,
                KEY_QUERY_VALUE | view,
                &mut app_key,
            )
        };
        if opened != ERROR_SUCCESS {
            continue;
        }
        let app_key = RegistryKey(app_key);
        if hidden_application(app_key.0) {
            continue;
        }
        let Some(name) = registry_string(app_key.0, w!("DisplayName")) else {
            continue;
        };
        let version = registry_string(app_key.0, w!("DisplayVersion"));
        let publisher = registry_string(app_key.0, w!("Publisher"));
        let detail = match (version, publisher) {
            (Some(version), Some(publisher)) => Some(format!("{version} · {publisher}")),
            (version, publisher) => version.or(publisher),
        };
        rows.push(InventoryEntry {
            id: format!(
                "{scope}:{}",
                String::from_utf16_lossy(&subkey[..length as usize])
            ),
            name,
            detail,
            state: None,
        });
    }
    Err(ERROR_MORE_DATA)
}

fn hidden_application(key: HKEY) -> bool {
    let mut value = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: the key remains open and value is a writable DWORD.
    let status = unsafe {
        RegGetValueW(
            key,
            PCWSTR::null(),
            w!("SystemComponent"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut bytes),
        )
    };
    status == ERROR_SUCCESS && value != 0
}

fn registry_string(key: HKEY, name: PCWSTR) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut bytes = size_of_val(&text) as u32;
    // SAFETY: name is terminated and RegGetValueW is given the exact writable byte length.
    let status = unsafe {
        RegGetValueW(
            key,
            PCWSTR::null(),
            name,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let value = String::from_utf16_lossy(&text[..text.iter().position(|&word| word == 0)?]);
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_strings_must_be_aligned_terminated_and_inside_the_buffer() {
        let words = [usize::from(b'A')];
        let base = words.as_ptr().cast::<u16>().cast_mut();
        assert_eq!(service_string(&words, PWSTR(base)).as_deref(), Some("A"));
        assert_eq!(service_string(&words, PWSTR(base.wrapping_add(1))), None);
        assert_eq!(service_string(&words, PWSTR::null()), None);
        assert_eq!(service_state(SERVICE_RUNNING), Some("Running"));
        assert_eq!(service_state(SERVICE_STATUS_CURRENT_STATE(0)), None);
    }

    #[test]
    #[ignore = "requires readable Windows SCM and registry inventories"]
    fn reads_native_windows_inventories() {
        for (kind, inventory) in [("services", services()), ("applications", applications())] {
            let rows = inventory
                .value
                .unwrap_or_else(|| panic!("{kind}: {:?}", inventory.reason));
            assert!(!rows.is_empty(), "{kind} is empty");
            assert!(
                rows.iter()
                    .all(|row| !row.id.is_empty() && !row.name.is_empty())
            );
            println!("{kind}: {} local records", rows.len());
        }
    }
}
