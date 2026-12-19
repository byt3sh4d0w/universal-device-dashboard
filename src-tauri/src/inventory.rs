#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
use crate::core::MetricStatus;
use crate::core::{Capability, Metric};
use serde::Serialize;

#[cfg(any(target_os = "linux", all(test, target_os = "windows")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
use windows as platform;

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
const MAX_ENTRIES: usize = 4096;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryEntry {
    pub id: String,
    pub name: String,
    pub detail: Option<String>,
    pub state: Option<String>,
}

pub fn services() -> Metric<Vec<InventoryEntry>> {
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    return platform::services();
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    Metric::missing(
        MetricStatus::Unsupported,
        "Service inventory is unsupported on this platform",
    )
}

pub fn applications() -> Metric<Vec<InventoryEntry>> {
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    return platform::applications();
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    Metric::missing(
        MetricStatus::Unsupported,
        "Application inventory is unsupported on this platform",
    )
}

pub fn services_capability() -> Capability {
    #[cfg(target_os = "linux")]
    return Capability::from_metric("services", &linux::service_probe());
    #[cfg(not(target_os = "linux"))]
    capability("services")
}

pub fn applications_capability() -> Capability {
    capability("applications")
}

fn capability(id: &'static str) -> Capability {
    if cfg!(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos"
    )) {
        Capability::from_metric(id, &Metric::ok(()))
    } else {
        Capability::unsupported(id, "Inventory is unsupported on this platform")
    }
}

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
fn finish(mut entries: Vec<InventoryEntry>) -> Metric<Vec<InventoryEntry>> {
    let mut ids = std::collections::HashSet::new();
    entries.retain(|entry| ids.insert(entry.id.clone()));
    entries.sort_unstable_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Metric::ok(entries)
}
