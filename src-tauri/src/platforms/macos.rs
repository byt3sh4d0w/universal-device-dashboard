use crate::collectors::InterfaceCounters;
use crate::core::{Cpu, Memory, Metric, MetricStatus};
use std::ffi::OsString;
use sysinfo::{MemoryRefreshKind, Networks, System};

#[derive(Default)]
pub(super) struct CpuSampler {
    system: Option<System>,
    warmed: bool,
}

impl CpuSampler {
    pub(super) fn collect(&mut self) -> (Metric<Cpu>, Option<usize>) {
        let system = match &mut self.system {
            Some(sys) => sys,
            None => match System::new() {
                Ok(mut sys) => {
                    sys.refresh_cpu_usage();
                    self.warmed = false;
                    return (
                        Metric::missing(MetricStatus::WarmingUp, "CPU usage requires two samples"),
                        {
                            let count = sys.cpus().len();
                            self.system = Some(sys);
                            (count > 0).then_some(count)
                        },
                    );
                }
                Err(_) => {
                    return (
                        Metric::missing(
                            MetricStatus::Unavailable,
                            "macOS CPU counters are unavailable",
                        ),
                        None,
                    );
                }
            },
        };
        system.refresh_cpu_usage();
        let cpus = system.cpus();
        if cpus.is_empty() {
            return (
                Metric::missing(MetricStatus::Unavailable, "No logical CPUs reported"),
                None,
            );
        }
        let per_core_percent: Vec<f64> = cpus.iter().map(|c| f64::from(c.cpu_usage())).collect();
        let usage_percent = f64::from(system.global_cpu_usage());
        let logical_cores = per_core_percent.len();
        if !self.warmed {
            self.warmed = true;
            return (
                Metric::missing(MetricStatus::WarmingUp, "CPU usage requires two samples"),
                Some(logical_cores),
            );
        }
        (
            Metric::ok(Cpu {
                usage_percent,
                logical_cores,
                per_core_percent,
            }),
            Some(logical_cores),
        )
    }
}

pub(super) fn collect_memory() -> Metric<Memory> {
    let Ok(mut sys) = System::new() else {
        return Metric::missing(
            MetricStatus::Unavailable,
            "macOS memory counters are unavailable",
        );
    };
    sys.refresh_memory_specifics(MemoryRefreshKind::everything());
    let total_bytes = sys.total_memory();
    let available_bytes = sys.available_memory();
    if total_bytes == 0 || available_bytes > total_bytes {
        return Metric::missing(
            MetricStatus::Unavailable,
            "macOS memory counters are invalid",
        );
    }
    let swap_total = sys.total_swap();
    let swap_used = sys.used_swap();
    Metric::ok(Memory {
        total_bytes,
        available_bytes,
        used_bytes: total_bytes - available_bytes,
        swap_total_bytes: Some(swap_total),
        swap_used_bytes: Some(swap_used),
    })
}

pub(super) fn collect_network() -> Metric<InterfaceCounters> {
    let Ok(networks) = Networks::new_with_refreshed_list() else {
        return Metric::missing(
            MetricStatus::Unavailable,
            "macOS network counters are unavailable",
        );
    };
    let mut rows = InterfaceCounters::new();
    for (name, data) in networks.iter() {
        if name == "lo0" {
            continue;
        }
        rows.insert(
            (OsString::from(name), Some(data.mac_address().0)),
            (data.total_received(), data.total_transmitted()),
        );
    }
    if rows.is_empty() {
        Metric::missing(
            MetricStatus::Unavailable,
            "No active macOS network interface reported",
        )
    } else {
        Metric::ok(rows)
    }
}
