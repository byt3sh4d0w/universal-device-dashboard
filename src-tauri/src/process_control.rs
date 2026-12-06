use crate::core::Capability;

#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
pub use windows::{end_process, process_identity};

pub fn capability() -> Capability {
    #[cfg(target_os = "windows")]
    {
        Capability {
            id: "process_actions",
            status: crate::core::CapabilityStatus::Supported,
            reason: Some("End an eligible process in your Windows session after confirmation"),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Capability::unsupported(
            "process_actions",
            "Process termination is available on Windows",
        )
    }
}

#[cfg(not(target_os = "windows"))]
pub fn process_identity(_pid: u32, _start_time: u64) -> Option<String> {
    None
}

#[cfg(not(target_os = "windows"))]
pub fn end_process(_pid: u32, _identity: &str) -> Result<(), &'static str> {
    Err("Process termination is unavailable on this platform")
}
