use super::rates::counter_rate;
use crate::core::{Disk, Hardware, Metric, MetricStatus, Process};
use std::collections::HashMap;
use std::time::Instant;
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, ProcessRefreshKind, ProcessesToUpdate, System,
};

pub(crate) fn collect_uptime() -> Metric<u64> {
    match System::uptime() {
        Ok(seconds) => Metric::ok(seconds),
        Err(_) => Metric::missing(MetricStatus::Unavailable, "System uptime is unavailable"),
    }
}

pub(crate) fn collect_hardware() -> Metric<Hardware> {
    let Ok(mut system) = System::new() else {
        return Metric::missing(
            MetricStatus::Unavailable,
            "Hardware discovery is unavailable",
        );
    };
    system.refresh_cpu_list(CpuRefreshKind::nothing());
    let cpu_brand = system
        .cpus()
        .iter()
        .map(|cpu| cpu.brand().trim())
        .find(|brand| !brand.is_empty());
    let cpu_vendor = system
        .cpus()
        .iter()
        .map(|cpu| cpu.vendor_id().trim())
        .find(|vendor| !vendor.is_empty());
    Metric::ok(Hardware {
        cpu_brand: cpu_brand.map(str::to_owned),
        cpu_vendor: cpu_vendor.map(str::to_owned),
        physical_cores: System::physical_core_count()
            .ok()
            .filter(|count| *count > 0),
        logical_processors: Some(system.cpus().len()).filter(|count| *count > 0),
        architecture: System::cpu_arch(),
        os_version: System::os_version()
            .ok()
            .filter(|version| !version.is_empty()),
    })
}

pub(crate) fn collect_disks() -> Metric<Vec<Disk>> {
    const MAX_VOLUMES: usize = 4096;
    let Ok(disks) =
        Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage())
    else {
        return Metric::missing(
            MetricStatus::Unavailable,
            "Mounted volume discovery is unavailable",
        );
    };
    if disks.len() > MAX_VOLUMES {
        return Metric::missing(
            MetricStatus::Unavailable,
            "Mounted volumes exceeded the sampling limit",
        );
    }
    let mut rows: Vec<_> = disks
        .iter()
        .filter_map(|disk| {
            let total_bytes = disk.total_space();
            let available_bytes = disk.available_space();
            if total_bytes == 0 || available_bytes > total_bytes || disk.file_system().is_empty() {
                return None;
            }
            let mount_point = disk.mount_point().to_string_lossy().into_owned();
            let name = if disk.name().is_empty() {
                mount_point.clone()
            } else {
                disk.name().to_string_lossy().into_owned()
            };
            Some(Disk {
                // Debug escaping preserves identity even when display names need lossy decoding.
                id: format!("{:?}:{:?}", disk.mount_point(), disk.name()),
                name,
                mount_point,
                file_system: disk.file_system().to_string_lossy().into_owned(),
                total_bytes,
                available_bytes,
            })
        })
        .collect();
    rows.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    rows.dedup_by(|a, b| a.id == b.id);
    if rows.is_empty() {
        Metric::missing(
            MetricStatus::Unavailable,
            "No mounted volume reported a readable capacity",
        )
    } else {
        Metric::ok(rows)
    }
}

type ProcessIdentity = (u32, u64);

struct ProcessBaseline {
    sampled_at: Instant,
    logical_cores: usize,
    cpu_time_ms: HashMap<ProcessIdentity, u64>,
}

#[derive(Default)]
pub(crate) struct ProcessSampler {
    previous: Option<ProcessBaseline>,
}

impl ProcessSampler {
    pub(crate) fn collect(&mut self, logical_cores: Option<usize>) -> Metric<Vec<Process>> {
        const MAX_PROCESSES: usize = 20_000;
        // Win32 refresh can keep old PID handles or values when reads fail. Enumerating into a
        // fresh sysinfo System also discards any data for a row that disappears between reads.
        let Ok(mut system) = System::new() else {
            self.previous = None;
            return Metric::missing(
                MetricStatus::Unavailable,
                "Process discovery is unavailable",
            );
        };
        let now = Instant::now();
        let count = system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        if count == 0 {
            self.previous = None;
            return Metric::missing(MetricStatus::Unavailable, "No processes were readable");
        }
        if system.processes().len() > MAX_PROCESSES {
            self.previous = None;
            return Metric::missing(
                MetricStatus::Unavailable,
                "Process count exceeded the sampling limit",
            );
        }

        let mut cpu_time_ms = HashMap::with_capacity(system.processes().len());
        let mut rows = Vec::with_capacity(system.processes().len());
        for process in system.processes().values() {
            let pid = process.pid().as_u32();
            let start_time = process.start_time();
            if start_time == 0 {
                continue;
            }
            let identity = (pid, start_time);
            let total_cpu_ms = process.accumulated_cpu_time();
            let cpu_percent = if cfg!(target_os = "windows") && total_cpu_ms == 0 {
                // Win32 exposes zero for some failed reads as well as for a never-scheduled task.
                None
            } else {
                cpu_time_ms.insert(identity, total_cpu_ms);
                self.previous.as_ref().and_then(|previous| {
                    previous.usage_percent(identity, total_cpu_ms, logical_cores?, now)
                })
            };
            let memory = process.memory();
            let status = if cfg!(target_os = "windows") {
                // sysinfo's Windows process status is a fixed placeholder.
                "Unknown".into()
            } else {
                process.status().to_string()
            };
            rows.push(Process {
                pid,
                start_time,
                name: process.name().to_string_lossy().into_owned(),
                cpu_percent,
                memory_bytes: (memory != 0).then_some(memory),
                status,
            });
        }
        self.previous = logical_cores.map(|logical_cores| ProcessBaseline {
            sampled_at: now,
            logical_cores,
            cpu_time_ms,
        });
        rows.sort_unstable_by_key(|row| (row.pid, row.start_time));
        if rows.is_empty() {
            Metric::missing(
                MetricStatus::Unavailable,
                "No process reported a readable start time",
            )
        } else {
            Metric::ok(rows)
        }
    }
}

impl ProcessBaseline {
    fn usage_percent(
        &self,
        identity: ProcessIdentity,
        current_ms: u64,
        logical_cores: usize,
        now: Instant,
    ) -> Option<f64> {
        if logical_cores == 0 || logical_cores != self.logical_cores {
            return None;
        }
        let elapsed = now.checked_duration_since(self.sampled_at)?.as_secs_f64();
        let cpu_ms_per_second =
            counter_rate(*self.cpu_time_ms.get(&identity)?, current_ms, elapsed)?;
        // 1,000 busy milliseconds per wall-clock second is one logical CPU at 100%.
        Some((cpu_ms_per_second / (10.0 * logical_cores as f64)).min(100.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn process_cpu_is_normalized_and_pid_reuse_clears_the_rate() {
        let first = Instant::now();
        let next = first + Duration::from_secs(2);
        let baseline = ProcessBaseline {
            sampled_at: first,
            logical_cores: 4,
            cpu_time_ms: HashMap::from([((42, 1000), 100)]),
        };
        assert_eq!(
            baseline.usage_percent((42, 1000), 2100, 4, next),
            Some(25.0)
        );
        assert_eq!(baseline.usage_percent((42, 1001), 2100, 4, next), None);
        assert_eq!(baseline.usage_percent((42, 1000), 99, 4, next), None);
        assert_eq!(baseline.usage_percent((42, 1000), 2100, 8, next), None);
        assert_eq!(baseline.usage_percent((42, 1000), 2100, 4, first), None);
    }
}
