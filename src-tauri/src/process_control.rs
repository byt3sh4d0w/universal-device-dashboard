use crate::core::Capability;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessActionKind {
    GracefulClose,
    ForceTerminate,
    Suspend,
    Resume,
    SetPriority,
    EndTree,
    EndApplication,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessPriority {
    Low,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessActionFailure {
    pub pid: u32,
    pub reason: String,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessActionReport {
    pub targeted: usize,
    pub succeeded: Vec<u32>,
    pub remaining: Vec<u32>,
    pub failed: Vec<ProcessActionFailure>,
    pub message: String,
}

#[cfg(target_os = "windows")]
pub use windows::{
    end_process, execute_action, foreground_pid, open_executable_location, process_identity,
    read_process_pss,
};

#[cfg(target_os = "linux")]
pub use linux::{
    end_process, execute_action, foreground_pid, open_executable_location, process_identity,
    read_process_pss,
};

#[cfg(target_os = "macos")]
pub use macos::{
    end_process, execute_action, foreground_pid, open_executable_location, process_identity,
    read_process_pss,
};

pub fn capability() -> Capability {
    #[cfg(target_os = "windows")]
    {
        Capability {
            id: "process_actions",
            status: crate::core::CapabilityStatus::Supported,
            reason: Some("Manage eligible processes in your Windows session after confirmation"),
        }
    }
    #[cfg(target_os = "linux")]
    {
        Capability {
            id: "process_actions",
            status: crate::core::CapabilityStatus::Supported,
            reason: Some("Manage eligible processes in your Linux session after confirmation"),
        }
    }
    #[cfg(target_os = "macos")]
    {
        Capability {
            id: "process_actions",
            status: crate::core::CapabilityStatus::Supported,
            reason: Some("Manage eligible processes in your macOS session after confirmation"),
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Capability::unsupported(
            "process_actions",
            "Process control is available on Windows, Linux, and macOS",
        )
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn process_identity(_pid: u32, _start_time: u64) -> Option<String> {
    None
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn end_process(_pid: u32, _identity: &str) -> Result<(), &'static str> {
    Err("Process termination is unavailable on this platform")
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn foreground_pid() -> Option<u32> {
    None
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn execute_action(
    _pid: u32,
    _start_time: u64,
    _action: ProcessActionKind,
    _priority: Option<ProcessPriority>,
) -> Result<ProcessActionReport, &'static str> {
    Err("Process control is unavailable on this platform")
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn open_executable_location(_pid: u32, _start_time: u64) -> Result<(), &'static str> {
    Err("Open executable location is unavailable on this platform")
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn read_process_pss(_pids: &[u32]) -> Option<u64> {
    None
}
