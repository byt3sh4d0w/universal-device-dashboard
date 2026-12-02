use crate::collectors::InterfaceCounters;
use crate::core::{Cpu, Memory, Metric, MetricStatus};
use std::collections::BTreeMap;
use std::io;
#[cfg(target_os = "linux")]
use std::{fs::File, io::Read};

type CpuTimes = [u64; 8];

struct CpuCounters {
    total: CpuTimes,
    cores: BTreeMap<u32, CpuTimes>,
}

#[derive(Default)]
pub(super) struct CpuSampler {
    previous: Option<CpuCounters>,
}

impl CpuSampler {
    #[cfg(target_os = "linux")]
    pub(super) fn collect(&mut self) -> (Metric<Cpu>, Option<usize>) {
        match read_proc("/proc/stat")
            .and_then(|input| parse_cpu(&input).ok_or_else(invalid_counters))
        {
            Ok(counters) => self.update(counters),
            Err(error) => {
                self.previous = None;
                (
                    source_error(&error, "Linux CPU counters could not be read"),
                    None,
                )
            }
        }
    }

    fn update(&mut self, current: CpuCounters) -> (Metric<Cpu>, Option<usize>) {
        let logical_cores = current.cores.len();
        let metric = match self.previous.as_ref() {
            None => Metric::missing(MetricStatus::WarmingUp, "CPU usage requires two samples"),
            Some(previous) => {
                if previous.cores.keys().ne(current.cores.keys()) {
                    Metric::missing(MetricStatus::WarmingUp, "Logical CPU topology changed")
                } else if let Some(cpu) = cpu_delta(previous, &current) {
                    Metric::ok(cpu)
                } else {
                    Metric::missing(
                        MetricStatus::Unavailable,
                        "CPU counters reset or did not advance",
                    )
                }
            }
        };
        self.previous = Some(current);
        (metric, Some(logical_cores))
    }
}

fn parse_cpu(input: &str) -> Option<CpuCounters> {
    let mut rows = input.lines().map(str::split_whitespace);
    let mut total = rows.next()?;
    if total.next()? != "cpu" {
        return None;
    }
    let total = parse_cpu_row(total)?;
    let mut cores = BTreeMap::new();
    for mut row in rows {
        let Some(id) = row.next().and_then(|column| column.strip_prefix("cpu")) else {
            break;
        };
        if cores
            .insert(id.parse().ok()?, parse_cpu_row(row)?)
            .is_some()
        {
            return None;
        }
    }
    (!cores.is_empty()).then_some(CpuCounters { total, cores })
}

fn parse_cpu_row(mut columns: std::str::SplitWhitespace<'_>) -> Option<CpuTimes> {
    let mut times = [0; 8];
    // The first eight fields are user through steal. Guest times are already in user/nice.
    for time in &mut times {
        *time = columns.next()?.parse().ok()?;
    }
    Some(times)
}

fn cpu_delta(previous: &CpuCounters, current: &CpuCounters) -> Option<Cpu> {
    let usage_percent = busy_percent(&previous.total, &current.total)?;
    let per_core_percent = current
        .cores
        .iter()
        .map(|(id, times)| busy_percent(previous.cores.get(id)?, times))
        .collect::<Option<Vec<_>>>()?;
    Some(Cpu {
        usage_percent,
        logical_cores: per_core_percent.len(),
        per_core_percent,
    })
}

fn busy_percent(previous: &CpuTimes, current: &CpuTimes) -> Option<f64> {
    let mut elapsed = 0_u64;
    for (old, new) in previous.iter().zip(current) {
        elapsed = elapsed.checked_add(new.checked_sub(*old)?)?;
    }
    // Idle and I/O wait are not counted as running work. Linux can report a decrease in
    // iowait, which is rejected above to avoid emitting a misleading interval percentage.
    let idle = (current[3] - previous[3]).checked_add(current[4] - previous[4])?;
    (elapsed != 0).then(|| 100.0 * (elapsed - idle) as f64 / elapsed as f64)
}

#[cfg(target_os = "linux")]
pub(super) fn collect_memory() -> Metric<Memory> {
    match read_proc("/proc/meminfo")
        .and_then(|input| parse_memory(&input).ok_or_else(invalid_counters))
    {
        Ok(memory) => Metric::ok(memory),
        Err(error) => source_error(&error, "Linux memory counters could not be read"),
    }
}

fn parse_memory(input: &str) -> Option<Memory> {
    let mut values = [None; 4];
    for line in input.lines() {
        let Some((key, fields)) = line.split_once(':') else {
            continue;
        };
        let position = match key {
            "MemTotal" => 0,
            "MemAvailable" => 1,
            "SwapTotal" => 2,
            "SwapFree" => 3,
            _ => continue,
        };
        let mut fields = fields.split_whitespace();
        let kib: u64 = fields.next()?.parse().ok()?;
        if fields.next()? != "kB" || values[position].is_some() {
            return None;
        }
        values[position] = Some(kib.checked_mul(1024)?);
    }
    let [
        Some(total_bytes),
        Some(available_bytes),
        Some(swap_total_bytes),
        Some(swap_free_bytes),
    ] = values
    else {
        return None;
    };
    if total_bytes == 0 {
        return None;
    }
    Some(Memory {
        total_bytes,
        available_bytes,
        used_bytes: total_bytes.checked_sub(available_bytes)?,
        swap_total_bytes: Some(swap_total_bytes),
        swap_used_bytes: Some(swap_total_bytes.checked_sub(swap_free_bytes)?),
    })
}

#[cfg(target_os = "linux")]
pub(super) fn collect_network() -> Metric<InterfaceCounters> {
    match read_proc("/proc/net/dev")
        .and_then(|input| parse_network(&input).ok_or_else(invalid_counters))
    {
        Ok(counters) => Metric::ok(counters),
        Err(error) => source_error(&error, "Linux interface byte counters could not be read"),
    }
}

fn parse_network(input: &str) -> Option<InterfaceCounters> {
    let mut lines = input.lines();
    if !lines.next()?.contains("Receive") || !lines.next()?.contains("face") {
        return None;
    }
    let mut counters = InterfaceCounters::new();
    for line in lines {
        let (name, bytes) = line.split_once(':')?;
        let mut fields = bytes.split_whitespace();
        let received = fields.next()?.parse().ok()?;
        let sent = fields.nth(7)?.parse().ok()?;
        let name = name.trim();
        if name.is_empty()
            || counters
                .insert((name.into(), None), (received, sent))
                .is_some()
        {
            return None;
        }
    }
    Some(counters)
}

#[cfg(target_os = "linux")]
fn read_proc(path: &str) -> io::Result<String> {
    const BUFFER_LIMIT: u64 = 1024 * 1024;
    let mut input = String::new();
    File::open(path)?
        .take(BUFFER_LIMIT + 1)
        .read_to_string(&mut input)?;
    if input.len() as u64 > BUFFER_LIMIT {
        return Err(invalid_counters());
    }
    Ok(input)
}

#[cfg(target_os = "linux")]
fn invalid_counters() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidData)
}

fn source_error<T>(error: &io::Error, reason: &'static str) -> Metric<T> {
    let status = match error.kind() {
        io::ErrorKind::PermissionDenied => MetricStatus::PermissionDenied,
        io::ErrorKind::NotFound => MetricStatus::Unavailable,
        _ => MetricStatus::Error,
    };
    Metric::missing(status, reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_cpu_uses_busy_deltas_and_resets_on_topology_change() {
        let first = "cpu  10 0 0 40 2 0 0 0 5 0\ncpu0 10 0 0 40 2 0 0 0 5 0\nintr 5";
        let second = "cpu  20 0 0 49 3 0 0 0 15 0\ncpu0 20 0 0 49 3 0 0 0 15 0\nintr 5";
        let mut sampler = CpuSampler::default();
        assert_eq!(
            sampler.update(parse_cpu(first).unwrap()).0.status,
            MetricStatus::WarmingUp
        );
        let reading = sampler.update(parse_cpu(second).unwrap()).0.value.unwrap();
        assert_eq!(reading.usage_percent, 50.0);
        assert_eq!(reading.per_core_percent, vec![50.0]);
        assert_eq!(
            sampler.update(parse_cpu(second).unwrap()).0.status,
            MetricStatus::Unavailable
        );
        let changed = second.replace("cpu0", "cpu1");
        assert_eq!(
            sampler.update(parse_cpu(&changed).unwrap()).0.status,
            MetricStatus::WarmingUp
        );
        assert!(busy_percent(&[1; 8], &[0; 8]).is_none());
    }

    #[test]
    fn linux_memory_requires_real_values_and_accepts_zero_swap() {
        let input = "MemTotal: 16 kB\nMemAvailable: 4 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB";
        let memory = parse_memory(input).unwrap();
        assert_eq!(memory.used_bytes, 12 * 1024);
        assert_eq!(memory.swap_used_bytes, Some(0));
        assert!(parse_memory(&input.replace("SwapFree:", "Unknown:")).is_none());
        assert!(parse_memory(&input.replace("4 kB", "20 kB")).is_none());
        let denied =
            source_error::<Memory>(&io::Error::from(io::ErrorKind::PermissionDenied), "Denied");
        assert_eq!(denied.status, MetricStatus::PermissionDenied);
        assert!(denied.value.is_none());
    }

    #[test]
    fn linux_network_selects_byte_columns_without_defaulting_missing_values() {
        let headers = "Inter-|   Receive |  Transmit\n face |bytes packets errs drop fifo frame compressed multicast|bytes packets errs drop fifo colls carrier compressed";
        let input = format!("{headers}\neth0:  10 1 0 0 0 0 0 0  20 1 0 0 0 0 0 0");
        assert_eq!(
            parse_network(&input).unwrap()[&("eth0".into(), None)],
            (10, 20)
        );
        let malformed = format!("{headers}\neth0: 0 1 0 0");
        assert!(parse_network(&malformed).is_none());
        assert!(parse_network(headers).unwrap().is_empty());
    }
}
