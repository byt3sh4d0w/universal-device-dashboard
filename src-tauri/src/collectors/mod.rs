#[cfg(any(target_os = "linux", target_os = "windows"))]
mod native;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod rates;

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) use native::{ProcessSampler, collect_disks, collect_hardware, collect_uptime};
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) use rates::{InterfaceCounters, NetworkSampler};
