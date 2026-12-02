use std::io;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use universal_device_dashboard::core::{MetricStatus, SamplingWorker, Snapshot};

fn wait_for(worker: &SamplingWorker, sequence: u64) -> io::Result<Arc<Snapshot>> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(snapshot) = worker
            .read_snapshot()
            .filter(|snapshot| snapshot.sequence >= sequence)
        {
            return Ok(snapshot);
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Sampling worker timed out",
            ));
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let expected = match arguments.as_slice() {
        [] => None,
        [flag, cores, bytes] if flag == "--verify-host" => {
            Some((cores.parse::<usize>()?, bytes.parse::<u64>()?))
        }
        _ => return Err("Usage: smoke [--verify-host LOGICAL_CORES TOTAL_MEMORY_BYTES]".into()),
    };
    let started = Instant::now();
    let worker = SamplingWorker::start()?;
    let first = wait_for(&worker, 1)?;
    let first_duration = worker.collection_duration(first.sequence);
    println!(
        "platform={} schema={} first_cpu={:?} first_sample_ms={:.1} collection_ms={:?}",
        first.device.platform,
        first.schema_version,
        first.cpu.status,
        started.elapsed().as_secs_f64() * 1000.0,
        first_duration.map(|duration| duration.as_secs_f64() * 1000.0)
    );

    let second = wait_for(&worker, first.sequence + 1)?;
    let second_duration = worker.collection_duration(second.sequence);
    worker.shutdown();
    println!(
        "sequence={} period_ms={} collection_ms={:?}",
        second.sequence,
        second.sampled_at_ms.saturating_sub(first.sampled_at_ms),
        second_duration.map(|duration| duration.as_secs_f64() * 1000.0)
    );

    let cpu = second.cpu.value.as_ref();
    let memory = second.memory.value.as_ref();
    let network = second.network.value.as_ref();
    let processes = second.processes.value.as_ref();
    println!(
        "cpu={:?} logical_cores={:?} utilization_percent={:?}",
        second.cpu.status,
        cpu.map(|cpu| cpu.logical_cores),
        cpu.map(|cpu| cpu.usage_percent)
    );
    println!(
        "memory={:?} total_bytes={:?} available_bytes={:?} swap_total_bytes={:?} swap_used_bytes={:?}",
        second.memory.status,
        memory.map(|memory| memory.total_bytes),
        memory.map(|memory| memory.available_bytes),
        memory.and_then(|memory| memory.swap_total_bytes),
        memory.and_then(|memory| memory.swap_used_bytes)
    );
    println!(
        "disks={:?} count={:?} network={:?} interfaces={:?} interfaces_with_rates={:?}",
        second.disks.status,
        second.disks.value.as_ref().map(Vec::len),
        second.network.status,
        network.map(Vec::len),
        network.map(|networks| networks
            .iter()
            .filter(|network| network.receive_bytes_per_second.is_some()
                && network.transmit_bytes_per_second.is_some())
            .count())
    );
    println!(
        "processes={:?} count={:?} processes_with_cpu={:?} hardware={:?} uptime={:?} uptime_seconds={:?}",
        second.processes.status,
        processes.map(Vec::len),
        processes.map(|processes| processes
            .iter()
            .filter(|process| process.cpu_percent.is_some())
            .count()),
        second.hardware.status,
        second.uptime_seconds.status,
        second.uptime_seconds.value
    );
    if let Some(hardware) = &second.hardware.value {
        println!(
            "processor={:?} vendor={:?} physical_cores={:?} logical_processors={:?} architecture={}",
            hardware.cpu_brand,
            hardware.cpu_vendor,
            hardware.physical_cores,
            hardware.logical_processors,
            hardware.architecture
        );
    }
    println!(
        "gpu_status={:?} reason={:?}",
        second.gpu.status, second.gpu.reason
    );
    if let Some(adapters) = &second.gpu.value {
        for gpu in adapters {
            println!(
                "adapter={:?} utilization_percent={:?} dedicated_used_bytes={:?} dedicated_total_bytes={:?} shared_used_bytes={:?} shared_total_bytes={:?}",
                gpu.name,
                gpu.usage_percent,
                gpu.dedicated_used_bytes,
                gpu.dedicated_total_bytes,
                gpu.shared_used_bytes,
                gpu.shared_total_bytes
            );
        }
    }
    if let Some(cpu) = &second.cpu_details {
        println!(
            "cpu_details speed_mhz={:?} base_mhz={:?} sockets={:?} threads={:?} handles={:?}",
            cpu.current_mhz, cpu.base_mhz, cpu.sockets, cpu.thread_count, cpu.handle_count
        );
    }
    if let Some(memory) = &second.memory_details {
        println!(
            "memory_details commit_bytes={:?}/{:?} speed_mts={:?} slots={:?}/{:?}",
            memory.commit_used_bytes,
            memory.commit_limit_bytes,
            memory.speed_mts,
            memory.slots_used,
            memory.slots_total
        );
    }
    if let Some(adapters) = &second.gpu.value {
        println!(
            "gpu_engine_counters={}",
            adapters.iter().map(|gpu| gpu.engines.len()).sum::<usize>()
        );
    }
    if let Some(disks) = &second.storage_activity {
        let live_disks = disks
            .iter()
            .filter(|disk| {
                disk.active_percent.is_some()
                    && disk.read_bytes_per_second.is_some()
                    && disk.write_bytes_per_second.is_some()
            })
            .count();
        println!(
            "physical_disks={} disks_with_live_activity={live_disks}",
            disks.len()
        );
    }
    if let Some(adapters) = &second.network_details {
        let with_addresses = adapters
            .iter()
            .filter(|adapter| !adapter.ipv4.is_empty() || !adapter.ipv6.is_empty())
            .count();
        println!(
            "adapter_metadata_count={} adapters_with_local_addresses={with_addresses}",
            adapters.len()
        );
    }
    if let Some((expected_cores, expected_memory)) = expected {
        let domains = [
            second.cpu.status,
            second.memory.status,
            second.disks.status,
            second.network.status,
            second.processes.status,
            second.hardware.status,
            second.uptime_seconds.status,
        ];
        if domains.iter().any(|status| *status != MetricStatus::Ok)
            || cpu.map(|cpu| cpu.logical_cores) != Some(expected_cores)
            || memory.map(|memory| memory.total_bytes) != Some(expected_memory)
            || second.sequence <= first.sequence
            || second.sampled_at_ms <= first.sampled_at_ms
            || !network.is_some_and(|rows| {
                rows.iter().any(|row| {
                    row.receive_bytes_per_second.is_some()
                        && row.transmit_bytes_per_second.is_some()
                })
            })
            || !processes.is_some_and(|rows| !rows.is_empty())
        {
            return Err("Host verification failed: missing domain, non-advancing samples, or independent CPU/memory mismatch".into());
        }
        println!("Host verification passed: advancing samples and independent CPU/memory match");
    }
    Ok(())
}
