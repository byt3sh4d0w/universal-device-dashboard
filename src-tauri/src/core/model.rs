use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricStatus {
    Ok,
    WarmingUp,
    Unavailable,
    Unsupported,
    PermissionDenied,
    Error,
}

#[derive(Clone, Debug, Serialize)]
pub struct Metric<T> {
    pub status: MetricStatus,
    pub value: Option<T>,
    pub reason: Option<&'static str>,
}

impl<T> Metric<T> {
    pub(crate) fn ok(value: T) -> Self {
        Self {
            status: MetricStatus::Ok,
            value: Some(value),
            reason: None,
        }
    }

    pub(crate) fn missing(status: MetricStatus, reason: &'static str) -> Self {
        Self {
            status,
            value: None,
            reason: Some(reason),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub os: String,
    pub platform: String,
    pub connection: Connection,
    pub status: DeviceStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Connection {
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceStatus {
    Online,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cpu {
    pub usage_percent: f64,
    pub logical_cores: usize,
    pub per_core_percent: Vec<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub swap_total_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuDetails {
    pub current_mhz: Option<u32>,
    pub base_mhz: Option<u32>,
    pub sockets: Option<u32>,
    pub process_count: Option<u32>,
    pub thread_count: Option<u32>,
    pub handle_count: Option<u32>,
    pub virtualization_enabled: Option<bool>,
    pub l1_cache_bytes: Option<u64>,
    pub l2_cache_bytes: Option<u64>,
    pub l3_cache_bytes: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDetails {
    pub installed_bytes: Option<u64>,
    pub hardware_reserved_bytes: Option<u64>,
    pub commit_used_bytes: Option<u64>,
    pub commit_limit_bytes: Option<u64>,
    pub cache_bytes: Option<u64>,
    pub paged_pool_bytes: Option<u64>,
    pub nonpaged_pool_bytes: Option<u64>,
    pub speed_mts: Option<u32>,
    pub slots_used: Option<u32>,
    pub slots_total: Option<u32>,
    pub form_factor: Option<String>,
    pub compressed_bytes: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageActivity {
    pub id: String,
    pub name: String,
    pub capacity_bytes: Option<u64>,
    pub active_percent: Option<f64>,
    pub response_ms: Option<f64>,
    pub read_bytes_per_second: Option<f64>,
    pub write_bytes_per_second: Option<f64>,
    pub system_disk: Option<bool>,
    pub page_file: Option<bool>,
    pub media_type: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDetails {
    pub name: String,
    pub description: Option<String>,
    pub connection_type: Option<String>,
    pub ssid: Option<String>,
    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
    pub signal_percent: Option<u32>,
    pub link_receive_bits_per_second: Option<u64>,
    pub link_transmit_bits_per_second: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    pub id: String,
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub name: String,
    pub received_bytes: u64,
    pub transmitted_bytes: u64,
    pub receive_bytes_per_second: Option<f64>,
    pub transmit_bytes_per_second: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceMode {
    #[default]
    Live,
    Balanced,
    UltraLight,
    Background,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfStats {
    pub rss_bytes: u64,
    pub cpu_percent: Option<f64>,
    pub thread_count: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    pub pid: u32,
    pub start_time: u64,
    pub name: String,
    pub cpu_percent: Option<f64>,
    pub memory_bytes: Option<u64>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ppid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exe_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk_read_bytes_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk_write_bytes_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_foreground: Option<bool>,
    #[serde(default)]
    pub is_protected: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub cpu_brand: Option<String>,
    pub cpu_vendor: Option<String>,
    pub physical_cores: Option<usize>,
    pub logical_processors: Option<usize>,
    pub architecture: String,
    pub os_version: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub id: String,
    pub name: String,
    pub usage_percent: Option<f64>,
    pub dedicated_total_bytes: Option<u64>,
    pub dedicated_used_bytes: Option<u64>,
    pub shared_total_bytes: Option<u64>,
    pub shared_used_bytes: Option<u64>,
    pub engines: Vec<GpuEngine>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub directx_version: Option<String>,
    pub physical_location: Option<String>,
    pub temperature_celsius: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuEngine {
    pub name: String,
    pub usage_percent: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityStatus {
    Supported,
    Unsupported,
    Unavailable,
}

#[derive(Clone, Debug, Serialize)]
pub struct Capability {
    pub id: &'static str,
    pub status: CapabilityStatus,
    pub reason: Option<&'static str>,
}

impl Capability {
    pub(crate) fn unsupported(id: &'static str, reason: &'static str) -> Self {
        Self {
            id,
            status: CapabilityStatus::Unsupported,
            reason: Some(reason),
        }
    }

    pub(crate) fn from_metric<T>(id: &'static str, metric: &Metric<T>) -> Self {
        let status = match metric.status {
            MetricStatus::Ok | MetricStatus::WarmingUp => CapabilityStatus::Supported,
            MetricStatus::Unsupported => CapabilityStatus::Unsupported,
            _ => CapabilityStatus::Unavailable,
        };
        let reason = if status == CapabilityStatus::Supported {
            None
        } else {
            metric.reason
        };
        Self { id, status, reason }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub schema_version: u8,
    pub sampled_at_ms: u64,
    pub sequence: u64,
    pub device: Device,
    pub cpu: Metric<Cpu>,
    pub memory: Metric<Memory>,
    pub disks: Metric<Vec<Disk>>,
    pub network: Metric<Vec<Network>>,
    pub processes: Metric<Vec<Process>>,
    pub uptime_seconds: Metric<u64>,
    pub hardware: Metric<Hardware>,
    pub gpu: Metric<Vec<Gpu>>,
    pub cpu_details: Option<CpuDetails>,
    pub memory_details: Option<MemoryDetails>,
    pub storage_activity: Option<Vec<StorageActivity>>,
    pub network_details: Option<Vec<NetworkDetails>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_watts: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub self_stats: Option<SelfStats>,
    pub capabilities: Vec<Capability>,
}
