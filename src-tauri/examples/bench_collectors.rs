use std::time::Instant;
use sysinfo::{DiskRefreshKind, Disks, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use universal_device_dashboard::core::SamplingWorker;

fn main() {
    let mut sys = System::new().expect("System::new");
    let t0 = Instant::now();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    let t_cpu_mem_1 = t0.elapsed();

    let t1 = Instant::now();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );
    let t_cpu_mem_2 = t1.elapsed();

    let t2 = Instant::now();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_disk_usage(),
    );
    let t_disk_io = t2.elapsed();

    let t3 = Instant::now();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_user(UpdateKind::OnlyIfNotSet),
    );
    let t_exe_user_1 = t3.elapsed();

    let t4 = Instant::now();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_user(UpdateKind::OnlyIfNotSet),
    );
    let t_exe_user_2 = t4.elapsed();

    let td = Instant::now();
    let mut disks =
        Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage())
            .expect("Disks::new");
    let t_disks_new = td.elapsed();

    let td2 = Instant::now();
    disks.refresh_specifics(true, DiskRefreshKind::nothing().with_storage());
    let t_disks_refresh = td2.elapsed();

    let tw = Instant::now();
    let worker = SamplingWorker::start().expect("SamplingWorker::start");
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    let mut seq1_ms = None;
    let mut seq2_ms = None;
    while Instant::now() < deadline {
        if let Some(snap) = worker.read_snapshot() {
            if snap.sequence == 1 && seq1_ms.is_none() {
                seq1_ms = worker
                    .collection_duration(1)
                    .map(|d| d.as_secs_f64() * 1000.0);
            }
            if snap.sequence >= 2 {
                seq2_ms = worker
                    .collection_duration(snap.sequence)
                    .map(|d| d.as_secs_f64() * 1000.0);
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let wall = tw.elapsed();
    worker.shutdown();

    println!("proc_count={}", sys.processes().len());
    println!(
        "proc_cpu_mem_1_ms={:.3}",
        t_cpu_mem_1.as_secs_f64() * 1000.0
    );
    println!(
        "proc_cpu_mem_2_ms={:.3}",
        t_cpu_mem_2.as_secs_f64() * 1000.0
    );
    println!(
        "proc_with_disk_io_ms={:.3}",
        t_disk_io.as_secs_f64() * 1000.0
    );
    println!(
        "proc_exe_user_1_ms={:.3}",
        t_exe_user_1.as_secs_f64() * 1000.0
    );
    println!(
        "proc_exe_user_2_ms={:.3}",
        t_exe_user_2.as_secs_f64() * 1000.0
    );
    println!("disks_new_ms={:.3}", t_disks_new.as_secs_f64() * 1000.0);
    println!(
        "disks_refresh_ms={:.3}",
        t_disks_refresh.as_secs_f64() * 1000.0
    );
    println!("worker_seq1_ms={:?}", seq1_ms);
    println!("worker_seq2_ms={:?}", seq2_ms);
    println!("worker_total_wall_ms={:.3}", wall.as_secs_f64() * 1000.0);
}
