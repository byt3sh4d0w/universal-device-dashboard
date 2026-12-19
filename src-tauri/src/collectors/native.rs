use super::rates::counter_rate;
use crate::core::{Disk, Hardware, Metric, MetricStatus, Process, SelfStats};
use std::collections::HashMap;
use std::time::Instant;
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, ProcessRefreshKind, ProcessesToUpdate, System,
    ThreadKind, UpdateKind,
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

#[derive(Default)]
pub(crate) struct DiskSampler {
    disks: Option<Disks>,
}

impl DiskSampler {
    pub(crate) fn collect(&mut self) -> Metric<Vec<Disk>> {
        const MAX_VOLUMES: usize = 4096;
        let refresh = DiskRefreshKind::nothing().with_storage();
        let disks = match &mut self.disks {
            Some(disks) => {
                disks.refresh_specifics(true, refresh);
                disks
            }
            None => {
                let Ok(disks) = Disks::new_with_refreshed_list_specifics(refresh) else {
                    return Metric::missing(
                        MetricStatus::Unavailable,
                        "Mounted volume discovery is unavailable",
                    );
                };
                self.disks.insert(disks)
            }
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
                if total_bytes == 0
                    || available_bytes > total_bytes
                    || disk.file_system().is_empty()
                {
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
}

type ProcessIdentity = (u32, u64);

struct ProcessBaseline {
    sampled_at: Instant,
    logical_cores: usize,
    cpu_time_ms: HashMap<ProcessIdentity, u64>,
    io_bytes: HashMap<ProcessIdentity, (u64, u64)>,
}

struct CachedProcMeta {
    exe_path: Option<String>,
    user: Option<String>,
    icon_key: Option<String>,
    is_protected: bool,
}

#[derive(Default)]
pub(crate) struct ProcessSampler {
    system: Option<System>,
    previous: Option<ProcessBaseline>,
    scratch_cpu_time_ms: HashMap<ProcessIdentity, u64>,
    scratch_io_bytes: HashMap<ProcessIdentity, (u64, u64)>,
    meta_cache: HashMap<ProcessIdentity, CachedProcMeta>,
    #[cfg(target_os = "linux")]
    user_cache: Option<HashMap<u32, String>>,
    #[cfg(target_os = "linux")]
    self_uid: Option<u32>,
}

impl ProcessSampler {
    pub(crate) fn collect_with_self(
        &mut self,
        logical_cores: Option<usize>,
        foreground_pid: Option<u32>,
    ) -> (Metric<Vec<Process>>, Option<SelfStats>) {
        const MAX_PROCESSES: usize = 20_000;
        let system = match &mut self.system {
            Some(system) => system,
            None => match System::new() {
                Ok(system) => self.system.insert(system),
                Err(_) => {
                    self.previous = None;
                    return (
                        Metric::missing(
                            MetricStatus::Unavailable,
                            "Process discovery is unavailable",
                        ),
                        None,
                    );
                }
            },
        };
        let now = Instant::now();
        let refresh = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_user(UpdateKind::OnlyIfNotSet);
        let count = system.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh);
        if count == 0 {
            self.previous = None;
            return (
                Metric::missing(MetricStatus::Unavailable, "No processes were readable"),
                None,
            );
        }
        if system.processes().len() > MAX_PROCESSES {
            self.previous = None;
            return (
                Metric::missing(
                    MetricStatus::Unavailable,
                    "Process count exceeded the sampling limit",
                ),
                None,
            );
        }

        #[cfg(target_os = "linux")]
        let self_uid = *self
            .self_uid
            .get_or_insert_with(|| unsafe { libc::geteuid() });
        #[cfg(target_os = "linux")]
        let users = self.user_cache.get_or_insert_with(load_linux_users);

        let proc_count = system.processes().len();
        let mut cpu_time_ms = std::mem::take(&mut self.scratch_cpu_time_ms);
        cpu_time_ms.clear();
        cpu_time_ms.reserve(proc_count);
        let mut io_bytes = std::mem::take(&mut self.scratch_io_bytes);
        io_bytes.clear();
        io_bytes.reserve(proc_count);

        let self_pid = std::process::id();
        let mut self_stats: Option<SelfStats> = None;
        // sysinfo on Linux enumerates userland threads as separate entries with ThreadKind::Userland
        // and parent == tgid. Aggregate them into thread_count instead of listing threads as processes.
        let mut userland_threads: HashMap<u32, u32> = HashMap::new();
        for process in system.processes().values() {
            if process.thread_kind() == Some(ThreadKind::Userland)
                && let Some(tgid) = process.parent().map(|p| p.as_u32())
            {
                *userland_threads.entry(tgid).or_insert(0) += 1;
            }
        }
        let mut rows = Vec::with_capacity(proc_count);
        let mut next_meta = HashMap::with_capacity(proc_count);
        for process in system.processes().values() {
            if process.thread_kind() == Some(ThreadKind::Userland) {
                continue;
            }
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
            let ppid = process.parent().map(|p| p.as_u32());
            let raw_name = process.name().to_string_lossy().into_owned();

            let meta = if let Some(cached) = self.meta_cache.remove(&identity) {
                cached
            } else {
                let exe_path = process
                    .exe()
                    .map(|p| p.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty());
                let icon_key = derive_icon_key(&raw_name, exe_path.as_deref());
                let is_protected =
                    is_protected_process(pid, ppid, &raw_name, exe_path.as_deref(), self_pid);
                #[cfg(target_os = "linux")]
                let user = process.user_id().map(|uid| {
                    let raw_uid = **uid;
                    users
                        .get(&raw_uid)
                        .cloned()
                        .unwrap_or_else(|| raw_uid.to_string())
                });
                #[cfg(not(target_os = "linux"))]
                let user = process.user_id().map(|u| u.to_string());
                CachedProcMeta {
                    exe_path,
                    user,
                    icon_key,
                    is_protected,
                }
            };

            #[cfg(target_os = "linux")]
            let can_read_io = process
                .user_id()
                .is_some_and(|uid| **uid == self_uid || self_uid == 0);
            #[cfg(not(target_os = "linux"))]
            let can_read_io = true;

            let disk = process.disk_usage();
            let (disk_read_bytes_per_sec, disk_write_bytes_per_sec) =
                if can_read_io && (disk.total_read_bytes > 0 || disk.total_written_bytes > 0) {
                    let read = disk.total_read_bytes;
                    let written = disk.total_written_bytes;
                    io_bytes.insert(identity, (read, written));
                    self.previous
                        .as_ref()
                        .and_then(|prev| prev.io_rates(identity, read, written, now))
                        .map(|(r, w)| (Some(r), Some(w)))
                        .unwrap_or((None, None))
                } else {
                    (None, None)
                };

            let t_count = if cfg!(target_os = "linux") {
                Some(1 + userland_threads.get(&pid).copied().unwrap_or(0))
            } else {
                None
            };

            if pid == self_pid {
                self_stats = Some(SelfStats {
                    rss_bytes: memory,
                    cpu_percent,
                    thread_count: t_count,
                });
            }

            let exe_path = meta.exe_path.clone();
            let name = full_process_name(&raw_name, exe_path.as_deref());
            let user = meta.user.clone();
            let icon_key = meta.icon_key.clone();
            let is_protected = meta.is_protected;
            next_meta.insert(identity, meta);

            rows.push(Process {
                pid,
                start_time,
                name,
                cpu_percent,
                memory_bytes: (memory != 0).then_some(memory),
                status,
                ppid,
                exe_path,
                user,
                thread_count: t_count,
                disk_read_bytes_per_sec,
                disk_write_bytes_per_sec,
                icon_key,
                is_foreground: foreground_pid.map(|fg| fg == pid),
                is_protected,
            });
        }
        self.meta_cache = next_meta;
        if let Some(prev) = self.previous.take() {
            self.scratch_cpu_time_ms = prev.cpu_time_ms;
            self.scratch_io_bytes = prev.io_bytes;
        }
        self.previous = logical_cores.map(|logical_cores| ProcessBaseline {
            sampled_at: now,
            logical_cores,
            cpu_time_ms,
            io_bytes,
        });
        rows.sort_unstable_by_key(|row| (row.pid, row.start_time));
        let metric = if rows.is_empty() {
            Metric::missing(
                MetricStatus::Unavailable,
                "No process reported a readable start time",
            )
        } else {
            Metric::ok(rows)
        };
        (metric, self_stats)
    }
}

pub(crate) fn is_protected_process(
    pid: u32,
    ppid: Option<u32>,
    name: &str,
    exe_path: Option<&str>,
    self_pid: u32,
) -> bool {
    if pid <= 2 || pid == self_pid || ppid == Some(2) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        if exe_path.is_none()
            && (lower.starts_with("kworker")
                || lower.starts_with("ksoftirqd")
                || lower.starts_with("migration"))
        {
            return true;
        }
        matches!(
            lower.as_str(),
            "systemd"
                | "init"
                | "kthreadd"
                | "systemd-journald"
                | "systemd-udevd"
                | "systemd-logind"
                | "dbus-daemon"
                | "dbus-broker"
                | "xorg"
                | "xwayland"
                | "hyprland"
                | "sway"
                | "gnome-shell"
                | "kwin_wayland"
                | "kwin_x11"
                | "pipewire"
                | "wireplumber"
                | "kernel_task"
                | "launchd"
                | "windowserver"
                | "loginwindow"
                | "syspolicyd"
                | "trustd"
        )
    }
    #[cfg(target_os = "windows")]
    {
        let _ = exe_path;
        matches!(
            lower.as_str(),
            "system"
                | "system idle process"
                | "registry"
                | "smss.exe"
                | "csrss.exe"
                | "wininit.exe"
                | "services.exe"
                | "lsass.exe"
                | "lsaiso.exe"
                | "winlogon.exe"
                | "dwm.exe"
                | "svchost.exe"
                | "fontdrvhost.exe"
                | "memory compression"
        )
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = (exe_path, lower);
        false
    }
}

/// Linux `/proc/<pid>/comm` truncates process names to 15 bytes.
/// When the executable file name extends the truncated comm name, prefer the full name.
fn full_process_name(raw_name: &str, exe_path: Option<&str>) -> String {
    if cfg!(target_os = "linux")
        && raw_name.len() >= 15
        && let Some(path) = exe_path
        && let Some(file_name) = std::path::Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
        && file_name.len() > raw_name.len()
        && file_name
            .to_ascii_lowercase()
            .starts_with(&raw_name.to_ascii_lowercase())
    {
        return file_name.to_owned();
    }
    raw_name.to_owned()
}

fn derive_icon_key(name: &str, exe_path: Option<&str>) -> Option<String> {
    if let Some(path) = exe_path
        && let Some(stem) = std::path::Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
    {
        let lower = stem.to_ascii_lowercase();
        let cleaned = lower
            .trim_end_matches(".appimage")
            .trim_end_matches("-appimage");
        if !cleaned.is_empty() {
            return Some(cleaned.to_owned());
        }
        return Some(lower);
    }
    let trimmed = name.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_ascii_lowercase())
    }
}

#[cfg(target_os = "linux")]
fn load_linux_users() -> HashMap<u32, String> {
    let Ok(passwd) = std::fs::read_to_string("/etc/passwd") else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for line in passwd.lines() {
        let mut parts = line.split(':');
        let Some(name) = parts.next() else { continue };
        let _pass = parts.next();
        let Some(uid_str) = parts.next() else {
            continue;
        };
        if let Ok(uid) = uid_str.parse::<u32>() {
            map.insert(uid, name.to_owned());
        }
    }
    map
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
    fn io_rates(
        &self,
        identity: ProcessIdentity,
        read_bytes: u64,
        written_bytes: u64,
        now: Instant,
    ) -> Option<(f64, f64)> {
        let elapsed = now.checked_duration_since(self.sampled_at)?.as_secs_f64();
        let &(prev_read, prev_written) = self.io_bytes.get(&identity)?;
        let read_rate = counter_rate(prev_read, read_bytes, elapsed)?;
        let write_rate = counter_rate(prev_written, written_bytes, elapsed)?;
        Some((read_rate, write_rate))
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
            io_bytes: HashMap::new(),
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

    #[test]
    fn restores_truncated_linux_comm_name_from_exe_and_cleans_appimage_key() {
        #[cfg(target_os = "linux")]
        assert_eq!(
            full_process_name(
                "universal-devic",
                Some("/home/user/bin/universal-device-dashboard")
            ),
            "universal-device-dashboard"
        );
        assert_eq!(full_process_name("bash", Some("/usr/bin/bash")), "bash");
        assert_eq!(
            derive_icon_key("obsidian", Some("/opt/Obsidian.AppImage")),
            Some("obsidian".into())
        );
    }
}
