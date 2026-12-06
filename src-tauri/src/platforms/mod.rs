use crate::core::{Capability, Connection, Device, DeviceStatus, Metric, Snapshot};

#[cfg(any(target_os = "linux", all(test, target_os = "windows")))]
mod linux;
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

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn local_identity() -> (Option<String>, Option<String>) {
    (
        sysinfo::System::host_name().ok(),
        sysinfo::System::name().ok(),
    )
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn local_identity() -> (Option<String>, Option<String>) {
    (None, None)
}

#[derive(Default)]
pub(crate) struct Collector {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    cpu: current::CpuSampler,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    network: crate::collectors::NetworkSampler,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    processes: crate::collectors::ProcessSampler,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    hardware: Option<crate::core::Hardware>,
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

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub(crate) fn sample(&mut self, device: Device, sequence: u64, sampled_at_ms: u64) -> Snapshot {
        use crate::collectors::{collect_disks, collect_hardware, collect_uptime};

        let (cpu, logical_cores) = self.cpu.collect();
        let memory = current::collect_memory();
        #[cfg(target_os = "windows")]
        let (cpu_details, memory_details) = {
            let visible_bytes = memory.value.as_ref().map(|memory| memory.total_bytes);
            let (cpu, memory) = self.compute.collect(visible_bytes);
            (Some(cpu), Some(memory))
        };
        #[cfg(target_os = "linux")]
        let (cpu_details, memory_details) = (None, None);
        #[cfg(target_os = "windows")]
        let (storage_activity, network_details, interface_counters) = {
            let (disks, interfaces, counters) = self.io.collect();
            (Some(disks), Some(interfaces), counters)
        };
        #[cfg(target_os = "linux")]
        let (storage_activity, network_details, interface_counters) =
            (None, None, current::collect_network());
        let network = self.network.update(interface_counters);
        let uptime_seconds = collect_uptime();
        let processes = self.processes.collect(logical_cores);
        let disks = collect_disks();
        #[cfg(target_os = "windows")]
        let gpu = self.gpu.collect();
        #[cfg(target_os = "linux")]
        let gpu = Metric::missing(
            crate::core::MetricStatus::Unsupported,
            "GPU telemetry is currently available on Windows",
        );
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
            capabilities,
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    pub(crate) fn sample(&mut self, device: Device, sequence: u64, sampled_at_ms: u64) -> Snapshot {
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
            capabilities,
        }
    }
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
    #[cfg(all(feature = "desktop", any(target_os = "windows", target_os = "linux")))]
    return Capability {
        id: "remote",
        status: crate::core::CapabilityStatus::Supported,
        reason: Some("Read-only Android sharing on your local network"),
    };
    #[cfg(not(all(feature = "desktop", any(target_os = "windows", target_os = "linux"))))]
    Capability::unsupported("remote", "Requires the desktop pairing interface")
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn unsupported<T>() -> Metric<T> {
    Metric::missing(
        crate::core::MetricStatus::Unsupported,
        "Local telemetry is supported on Windows and Linux",
    )
}
