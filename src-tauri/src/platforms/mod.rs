use crate::core::{
    Capability, Connection, Device, DeviceStatus, Disk, Metric, PerformanceMode, Process,
    SelfStats, Snapshot,
};
use std::time::{Duration, Instant};

#[cfg(any(target_os = "linux", all(test, target_os = "windows")))]
mod linux;
#[cfg(target_os = "linux")]
mod linux_gpu;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
mod windows_compute;
#[cfg(target_os = "windows")]
mod windows_gpu;
#[cfg(target_os = "windows")]
mod windows_io;

#[cfg(target_os = "linux")]
use linux as current;
#[cfg(target_os = "macos")]
use macos as current;
#[cfg(target_os = "windows")]
use windows as current;

pub fn list_devices() -> Vec<Device> {
    vec![discover_local_device()]
}

pub(crate) fn discover_local_device() -> Device {
    let platform = std::env::consts::OS;
    let (name, os) = local_identity();
    Device {
        id: "local".into(),
        name: name
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Local device".into()),
        os: os
            .filter(|os| !os.is_empty())
            .unwrap_or_else(|| platform.into()),
        platform: platform.into(),
        connection: Connection::Local,
        status: DeviceStatus::Online,
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
fn local_identity() -> (Option<String>, Option<String>) {
    (
        sysinfo::System::host_name().ok(),
        sysinfo::System::name().ok(),
    )
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn local_identity() -> (Option<String>, Option<String>) {
    (None, None)
}

#[derive(Default)]
pub(crate) struct Collector {
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    cpu: current::CpuSampler,
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    network: crate::collectors::NetworkSampler,
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    processes: crate::collectors::ProcessSampler,
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    disks: crate::collectors::DiskSampler,
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    cached_disks: Option<(Instant, Metric<Vec<Disk>>)>,
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    cached_processes: Option<(Instant, Metric<Vec<Process>>, Option<SelfStats>)>,
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    hardware: Option<crate::core::Hardware>,
    #[cfg(target_os = "linux")]
    gpu: linux_gpu::LinuxGpuSampler,
    #[cfg(target_os = "windows")]
    gpu: windows_gpu::GpuSampler,
    #[cfg(target_os = "windows")]
    compute: windows_compute::ComputeSampler,
    #[cfg(target_os = "windows")]
    io: windows_io::IoSampler,
}

impl Collector {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(crate) fn sample(&mut self, device: Device, sequence: u64, sampled_at_ms: u64) -> Snapshot {
        self.sample_with_mode(device, sequence, sampled_at_ms, PerformanceMode::Live)
    }

    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    pub(crate) fn sample_with_mode(
        &mut self,
        device: Device,
        sequence: u64,
        sampled_at_ms: u64,
        mode: PerformanceMode,
    ) -> Snapshot {
        use crate::collectors::{collect_hardware, collect_uptime};

        let now = Instant::now();
        let process_cadence = match mode {
            PerformanceMode::Live => Duration::ZERO,
            PerformanceMode::Balanced => Duration::from_secs(3),
            PerformanceMode::UltraLight => Duration::from_secs(6),
            PerformanceMode::Background => Duration::from_secs(15),
        };
        let disk_cadence = match mode {
            PerformanceMode::Live => Duration::from_secs(5),
            PerformanceMode::Balanced => Duration::from_secs(10),
            PerformanceMode::UltraLight => Duration::from_secs(15),
            PerformanceMode::Background => Duration::from_secs(30),
        };

        let (cpu, logical_cores) = self.cpu.collect();
        let memory = current::collect_memory();
        #[cfg(target_os = "windows")]
        let (cpu_details, memory_details) = {
            let visible_bytes = memory.value.as_ref().map(|memory| memory.total_bytes);
            let (cpu, memory) = self.compute.collect(visible_bytes);
            (Some(cpu), Some(memory))
        };
        #[cfg(not(target_os = "windows"))]
        let (cpu_details, memory_details) = (None, None);
        #[cfg(target_os = "windows")]
        let (storage_activity, network_details, interface_counters) = {
            let (disks, interfaces, counters) = self.io.collect();
            (Some(disks), Some(interfaces), counters)
        };
        #[cfg(not(target_os = "windows"))]
        let (storage_activity, network_details, interface_counters) =
            (None, None, current::collect_network());
        let network = self.network.update(interface_counters);
        let uptime_seconds = collect_uptime();

        let (processes, self_stats) = if let Some((last, cached_procs, cached_self)) =
            &self.cached_processes
            && !process_cadence.is_zero()
            && now.duration_since(*last) < process_cadence
        {
            (cached_procs.clone(), cached_self.clone())
        } else {
            let fg_pid = crate::process_control::foreground_pid();
            let (procs, self_stats) = self.processes.collect_with_self(logical_cores, fg_pid);
            self.cached_processes = Some((now, procs.clone(), self_stats.clone()));
            (procs, self_stats)
        };

        let disks = if let Some((last, cached_disks)) = &self.cached_disks
            && now.duration_since(*last) < disk_cadence
        {
            cached_disks.clone()
        } else {
            let disks = self.disks.collect();
            self.cached_disks = Some((now, disks.clone()));
            disks
        };

        #[cfg(target_os = "windows")]
        let gpu = self.gpu.collect();
        #[cfg(target_os = "linux")]
        let gpu = self.gpu.collect();
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        let gpu = Metric::missing(
            crate::core::MetricStatus::Unsupported,
            "GPU telemetry is currently available on Windows and Linux",
        );
        #[cfg(target_os = "linux")]
        let power_watts = read_linux_power_watts();
        #[cfg(not(target_os = "linux"))]
        let power_watts = None;
        let hardware = if let Some(hardware) = &self.hardware {
            Metric::ok(hardware.clone())
        } else {
            let reading = collect_hardware();
            self.hardware = reading.value.clone();
            reading
        };
        let mut capabilities = vec![
            Capability::from_metric("cpu", &cpu),
            Capability::from_metric("memory", &memory),
            Capability::from_metric("disks", &disks),
            Capability::from_metric("network", &network),
            Capability::from_metric("processes", &processes),
            Capability::from_metric("uptime", &uptime_seconds),
            Capability::from_metric("hardware", &hardware),
            Capability::from_metric("gpu", &gpu),
        ];
        capabilities.extend(management_capabilities());
        Snapshot {
            schema_version: 1,
            sampled_at_ms,
            sequence,
            device,
            cpu,
            memory,
            disks,
            network,
            processes,
            uptime_seconds,
            hardware,
            gpu,
            cpu_details,
            memory_details,
            storage_activity,
            network_details,
            power_watts,
            self_stats,
            capabilities,
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(crate) fn sample_with_mode(
        &mut self,
        device: Device,
        sequence: u64,
        sampled_at_ms: u64,
        _mode: PerformanceMode,
    ) -> Snapshot {
        let capabilities = [
            "cpu",
            "memory",
            "disks",
            "network",
            "processes",
            "uptime",
            "hardware",
            "gpu",
        ]
        .into_iter()
        .map(|id| Capability::from_metric(id, &unsupported::<()>()))
        .chain(management_capabilities())
        .collect();
        Snapshot {
            schema_version: 1,
            sampled_at_ms,
            sequence,
            device,
            cpu: unsupported(),
            memory: unsupported(),
            disks: unsupported(),
            network: unsupported(),
            processes: unsupported(),
            uptime_seconds: unsupported(),
            hardware: unsupported(),
            gpu: unsupported(),
            cpu_details: None,
            memory_details: None,
            storage_activity: None,
            network_details: None,
            power_watts: None,
            self_stats: None,
            capabilities,
        }
    }
}

#[cfg(target_os = "linux")]
fn read_linux_power_watts() -> Option<f64> {
    use std::path::PathBuf;
    use std::sync::OnceLock;
    static POWER_FILES: OnceLock<Vec<PathBuf>> = OnceLock::new();
    let files = POWER_FILES.get_or_init(|| {
        let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") else {
            return Vec::new();
        };
        entries
            .flatten()
            .map(|e| e.path().join("power_now"))
            .filter(|p| p.is_file())
            .collect()
    });
    if files.is_empty() {
        return None;
    }
    let mut total_uw: u64 = 0;
    let mut found = false;
    for path in files {
        if let Ok(raw) = std::fs::read_to_string(path)
            && let Ok(uw) = raw.trim().parse::<u64>()
        {
            total_uw = total_uw.saturating_add(uw);
            found = true;
        }
    }
    found.then(|| total_uw as f64 / 1_000_000.0)
}

fn management_capabilities() -> [Capability; 4] {
    [
        crate::inventory::services_capability(),
        crate::inventory::applications_capability(),
        crate::process_control::capability(),
        remote_capability(),
    ]
}

fn remote_capability() -> Capability {
    #[cfg(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "linux", target_os = "macos")
    ))]
    return Capability {
        id: "remote",
        status: crate::core::CapabilityStatus::Supported,
        reason: Some("Read-only Android sharing on your local network"),
    };
    #[cfg(not(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "linux", target_os = "macos")
    )))]
    Capability::unsupported("remote", "Requires the desktop pairing interface")
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn unsupported<T>() -> Metric<T> {
    Metric::missing(
        crate::core::MetricStatus::Unsupported,
        "Local telemetry is supported on Windows and Linux",
    )
}
