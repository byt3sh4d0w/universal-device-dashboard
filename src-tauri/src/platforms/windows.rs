use crate::core::{Cpu, Memory, Metric, MetricStatus};
use std::time::Instant;
use sysinfo::System;

#[derive(Default)]
pub(super) struct CpuSampler {
    system: Option<System>,
    previous: Option<(Instant, usize)>,
}

impl CpuSampler {
    pub(super) fn collect(&mut self) -> (Metric<Cpu>, Option<usize>) {
        if self.system.is_none() {
            self.system = System::new().ok();
        }
        let Some(system) = self.system.as_mut() else {
            return (
                Metric::missing(
                    MetricStatus::Unavailable,
                    "Windows CPU counters are unavailable",
                ),
                None,
            );
        };

        let now = Instant::now();
        if self.previous.is_some_and(|(previous, _)| {
            now.duration_since(previous) < sysinfo::MINIMUM_CPU_UPDATE_INTERVAL
        }) {
            return (
                Metric::missing(
                    MetricStatus::WarmingUp,
                    "CPU usage requires two spaced samples",
                ),
                self.previous.map(|(_, cores)| cores),
            );
        }

        system.refresh_cpu_usage();
        let logical_cores = system.cpus().len();
        if logical_cores == 0 {
            self.previous = None;
            return (
                Metric::missing(
                    MetricStatus::Unavailable,
                    "Windows did not report logical CPUs",
                ),
                None,
            );
        }
        if self
            .previous
            .replace((now, logical_cores))
            .is_none_or(|(_, previous_cores)| previous_cores != logical_cores)
        {
            return (
                Metric::missing(MetricStatus::WarmingUp, "CPU usage requires two samples"),
                Some(logical_cores),
            );
        }

        let usage_percent = f64::from(system.global_cpu_usage());
        let per_core_percent: Vec<_> = system
            .cpus()
            .iter()
            .map(|cpu| f64::from(cpu.usage()))
            .collect();
        let valid = |percent: &f64| (0.0..=100.0).contains(percent);
        // sysinfo's PDH API exposes defaults when no CPU counters could be obtained.
        let no_readings =
            usage_percent == 0.0 && per_core_percent.iter().all(|usage| *usage == 0.0);
        let metric = if no_readings || !valid(&usage_percent) || !per_core_percent.iter().all(valid)
        {
            Metric::missing(
                MetricStatus::Unavailable,
                "Windows CPU counters did not return usable readings",
            )
        } else {
            Metric::ok(Cpu {
                usage_percent,
                logical_cores,
                per_core_percent,
            })
        };
        (metric, Some(logical_cores))
    }
}

pub(super) fn collect_memory() -> Metric<Memory> {
    // A fresh System avoids retaining old page-file data after an unsuccessful refresh.
    let Ok(mut system) = System::new() else {
        return Metric::missing(
            MetricStatus::Unavailable,
            "Windows memory counters are unavailable",
        );
    };
    system.refresh_memory();
    memory_from_counters(
        system.total_memory(),
        system.available_memory(),
        system.total_swap(),
        system.used_swap(),
    )
}

fn memory_from_counters(
    total_bytes: u64,
    available_bytes: u64,
    swap_total_bytes: u64,
    swap_used_bytes: u64,
) -> Metric<Memory> {
    if total_bytes == 0 || available_bytes > total_bytes {
        return Metric::missing(
            MetricStatus::Unavailable,
            "Windows memory counters did not return usable readings",
        );
    }
    // The sysinfo API cannot distinguish a genuine zero commit allowance from a failed read.
    let has_commit_counters = swap_total_bytes > 0 && swap_used_bytes <= swap_total_bytes;
    Metric::ok(Memory {
        total_bytes,
        available_bytes,
        used_bytes: total_bytes - available_bytes,
        swap_total_bytes: has_commit_counters.then_some(swap_total_bytes),
        swap_used_bytes: has_commit_counters.then_some(swap_used_bytes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_commit_data_preserves_physical_memory_and_real_zero_usage() {
        let memory = memory_from_counters(4096, 1024, 0, 0);
        assert_eq!(memory.status, MetricStatus::Ok);
        let value = memory.value.unwrap();
        assert_eq!(value.used_bytes, 3072);
        assert_eq!(value.swap_total_bytes, None);
        assert_eq!(value.swap_used_bytes, None);

        let value = memory_from_counters(4096, 4096, 2048, 0).value.unwrap();
        assert_eq!(value.used_bytes, 0);
        assert_eq!(value.swap_used_bytes, Some(0));
        assert_eq!(value.swap_total_bytes, Some(2048));
        assert!(memory_from_counters(0, 0, 0, 0).value.is_none());
        assert!(memory_from_counters(4096, 4097, 0, 0).value.is_none());
    }
}
