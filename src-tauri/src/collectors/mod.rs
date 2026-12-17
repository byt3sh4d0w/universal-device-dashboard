#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod native;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod rates;

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub(crate) use native::{
    DiskSampler, ProcessSampler, collect_hardware, collect_uptime, is_protected_process,
};
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub(crate) use rates::{InterfaceCounters, NetworkSampler};
