use super::{ProcessActionFailure, ProcessActionKind, ProcessActionReport, ProcessPriority};
use crate::collectors::is_protected_process;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const GONE: &str = "The selected process has exited";
const DENIED: &str = "Linux did not grant permission for the selected process";
const PROTECTED: &str = "Linux or the dashboard protects the selected process";
const IDENTITY_CHANGED: &str = "The selected process has changed. Select it again";

#[derive(Clone, Debug)]
struct ProcStat {
    pid: u32,
    ppid: u32,
    state: char,
    name: String,
    starttime_ticks: u64,
    start_unix_secs: u64,
}

fn boot_time_secs() -> Option<u64> {
    static BTIME: OnceLock<Option<u64>> = OnceLock::new();
    *BTIME.get_or_init(|| {
        let stat = fs::read_to_string("/proc/stat").ok()?;
        for line in stat.lines() {
            if let Some(rest) = line.strip_prefix("btime ") {
                return rest.trim().parse().ok();
            }
        }
        None
    })
}

fn clk_tck() -> u64 {
    static TCK: OnceLock<u64> = OnceLock::new();
    *TCK.get_or_init(|| {
        // SAFETY: sysconf(_SC_CLK_TCK) is thread-safe and reads kernel clock ticks per second.
        let val = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if val > 0 { val as u64 } else { 100 }
    })
}

fn read_proc_stat(pid: u32) -> Option<ProcStat> {
    let raw = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    parse_proc_stat(pid, &raw)
}

fn parse_proc_stat(pid: u32, raw: &str) -> Option<ProcStat> {
    let open = raw.find('(')?;
    let close = raw.rfind(')')?;
    if close <= open {
        return None;
    }
    let name = raw[open + 1..close].to_owned();
    let rest = raw.get(close + 2..)?;
    let mut fields = rest.split_whitespace();
    let state = fields.next()?.chars().next()?; // field 3
    let ppid: u32 = fields.next()?.parse().ok()?; // field 4
    // Skip fields 5..21 (17 fields) to reach field 22 (starttime).
    for _ in 5..=21 {
        fields.next()?;
    }
    let starttime_ticks: u64 = fields.next()?.parse().ok()?;
    let btime = boot_time_secs().unwrap_or(0);
    let start_unix_secs = btime + starttime_ticks / clk_tck().max(1);
    Some(ProcStat {
        pid,
        ppid,
        state,
        name,
        starttime_ticks,
        start_unix_secs,
    })
}

fn exe_path_of(pid: u32) -> Option<String> {
    fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
}

fn verify_eligible(pid: u32, expected_start_time: u64) -> Result<ProcStat, &'static str> {
    let self_pid = std::process::id();
    if pid <= 2 || pid == self_pid {
        return Err(PROTECTED);
    }
    let stat = read_proc_stat(pid).ok_or(GONE)?;
    if expected_start_time != 0 && stat.start_unix_secs.abs_diff(expected_start_time) > 2 {
        return Err(IDENTITY_CHANGED);
    }
    let exe = exe_path_of(pid);
    if is_protected_process(pid, Some(stat.ppid), &stat.name, exe.as_deref(), self_pid) {
        return Err(PROTECTED);
    }
    Ok(stat)
}

pub fn process_identity(pid: u32, start_time: u64) -> Option<String> {
    let stat = verify_eligible(pid, start_time).ok()?;
    Some(stat.starttime_ticks.to_string())
}

fn open_pidfd(pid: u32) -> Result<Option<OwnedFd>, &'static str> {
    // SAFETY: SYS_pidfd_open takes (pid_t, unsigned int flags) and returns a new fd or -1.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0_u32) };
    if fd >= 0 {
        // SAFETY: syscall returned a fresh owned file descriptor.
        return Ok(Some(unsafe { OwnedFd::from_raw_fd(fd as i32) }));
    }
    let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    if err == libc::ENOSYS {
        Ok(None)
    } else if err == libc::ESRCH {
        Err(GONE)
    } else if err == libc::EPERM || err == libc::EACCES {
        Err(DENIED)
    } else {
        Err(GONE)
    }
}

fn send_signal_identity_safe(
    pid: u32,
    expected_ticks: u64,
    signal: i32,
) -> Result<(), &'static str> {
    let pidfd = open_pidfd(pid)?;
    // Re-verify /proc/<pid>/stat after opening pidfd to close any PID-reuse window.
    let actual = read_proc_stat(pid).ok_or(GONE)?;
    if actual.starttime_ticks != expected_ticks {
        return Err(IDENTITY_CHANGED);
    }
    let res = if let Some(fd) = pidfd {
        // SAFETY: fd is a valid pidfd for the verified process, siginfo is null, flags is 0.
        unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                fd.as_raw_fd(),
                signal,
                std::ptr::null::<libc::siginfo_t>(),
                0_u32,
            )
        }
    } else {
        // SAFETY: fallback when pidfd_open is ENOSYS; identity was just re-verified.
        unsafe { libc::kill(pid as libc::pid_t, signal) as i64 }
    };
    if res == 0 {
        Ok(())
    } else {
        let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        if err == libc::ESRCH {
            Err(GONE)
        } else if err == libc::EPERM || err == libc::EACCES {
            Err(DENIED)
        } else {
            Err("Signal delivery failed")
        }
    }
}

pub fn end_process(pid: u32, identity: &str) -> Result<(), &'static str> {
    let expected_ticks: u64 = identity
        .parse()
        .ok()
        .filter(|v| *v != 0)
        .ok_or(IDENTITY_CHANGED)?;
    let stat = verify_eligible(pid, 0)?;
    if stat.starttime_ticks != expected_ticks {
        return Err(IDENTITY_CHANGED);
    }
    send_signal_identity_safe(pid, expected_ticks, libc::SIGTERM)
}

pub fn execute_action(
    pid: u32,
    start_time: u64,
    action: ProcessActionKind,
    priority: Option<ProcessPriority>,
) -> Result<ProcessActionReport, &'static str> {
    let root = verify_eligible(pid, start_time)?;
    match action {
        ProcessActionKind::GracefulClose => {
            send_signal_identity_safe(pid, root.starttime_ticks, libc::SIGTERM)?;
            let exited = wait_exit(&[(pid, root.starttime_ticks)], Duration::from_millis(250));
            Ok(build_report(
                vec![pid],
                exited,
                Vec::new(),
                "Sent graceful terminate (SIGTERM)",
            ))
        }
        ProcessActionKind::ForceTerminate => {
            send_signal_identity_safe(pid, root.starttime_ticks, libc::SIGKILL)?;
            let exited = wait_exit(&[(pid, root.starttime_ticks)], Duration::from_millis(350));
            Ok(build_report(
                vec![pid],
                exited,
                Vec::new(),
                "Sent force terminate (SIGKILL)",
            ))
        }
        ProcessActionKind::Suspend => {
            send_signal_identity_safe(pid, root.starttime_ticks, libc::SIGSTOP)?;
            Ok(ProcessActionReport {
                targeted: 1,
                succeeded: vec![pid],
                remaining: Vec::new(),
                failed: Vec::new(),
                message: format!("Suspended process {pid}"),
            })
        }
        ProcessActionKind::Resume => {
            send_signal_identity_safe(pid, root.starttime_ticks, libc::SIGCONT)?;
            Ok(ProcessActionReport {
                targeted: 1,
                succeeded: vec![pid],
                remaining: Vec::new(),
                failed: Vec::new(),
                message: format!("Resumed process {pid}"),
            })
        }
        ProcessActionKind::SetPriority => {
            let prio = priority.ok_or("Priority level is required")?;
            let nice = match prio {
                ProcessPriority::Low => 15,
                ProcessPriority::BelowNormal => 5,
                ProcessPriority::Normal => 0,
                ProcessPriority::AboveNormal => -5,
                ProcessPriority::High => -10,
            };
            // Re-verify identity immediately before setpriority.
            let actual = read_proc_stat(pid).ok_or(GONE)?;
            if actual.starttime_ticks != root.starttime_ticks {
                return Err(IDENTITY_CHANGED);
            }
            // SAFETY: setpriority on PRIO_PROCESS with validated pid and bounded nice value.
            let res = unsafe { libc::setpriority(libc::PRIO_PROCESS, pid, nice) };
            if res != 0 {
                let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                return Err(if err == libc::EPERM || err == libc::EACCES {
                    DENIED
                } else {
                    "Could not change process priority"
                });
            }
            Ok(ProcessActionReport {
                targeted: 1,
                succeeded: vec![pid],
                remaining: Vec::new(),
                failed: Vec::new(),
                message: format!("Updated process {pid} priority (nice {nice})"),
            })
        }
        ProcessActionKind::EndTree => {
            let targets = collect_tree_targets(pid, root.starttime_ticks);
            signal_group(&targets, libc::SIGTERM, "process tree")
        }
        ProcessActionKind::EndApplication => {
            let targets = collect_app_targets(&root);
            signal_group(&targets, libc::SIGTERM, "application group")
        }
    }
}

fn scan_proc_stats() -> Vec<ProcStat> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut stats = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if let Ok(pid) = name.parse::<u32>()
            && let Some(stat) = read_proc_stat(pid)
        {
            stats.push(stat);
        }
    }
    stats
}

fn collect_tree_targets(root_pid: u32, root_ticks: u64) -> Vec<(u32, u64)> {
    let self_pid = std::process::id();
    let all = scan_proc_stats();
    let mut children: HashMap<u32, Vec<&ProcStat>> = HashMap::new();
    for stat in &all {
        children.entry(stat.ppid).or_default().push(stat);
    }
    let mut ordered = Vec::new();
    let mut queue = VecDeque::new();
    let mut seen = HashSet::new();
    queue.push_back((root_pid, root_ticks));
    seen.insert(root_pid);
    while let Some((pid, ticks)) = queue.pop_front() {
        ordered.push((pid, ticks));
        if let Some(kids) = children.get(&pid) {
            for kid in kids {
                if seen.insert(kid.pid) {
                    let exe = exe_path_of(kid.pid);
                    if !is_protected_process(
                        kid.pid,
                        Some(kid.ppid),
                        &kid.name,
                        exe.as_deref(),
                        self_pid,
                    ) {
                        queue.push_back((kid.pid, kid.starttime_ticks));
                    }
                }
            }
        }
    }
    // Signal leaves first, root last so parent doesn't respawn children mid-walk.
    ordered.reverse();
    ordered
}

pub fn read_process_pss(pids: &[u32]) -> Option<u64> {
    let mut total_bytes: u64 = 0;
    let mut any_read = false;
    for &pid in pids.iter().take(64) {
        if let Ok(raw) = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) {
            for line in raw.lines() {
                if let Some(rest) = line.strip_prefix("Pss:")
                    && let Some(kb) = rest
                        .split_whitespace()
                        .next()
                        .and_then(|v| v.parse::<u64>().ok())
                {
                    total_bytes = total_bytes.saturating_add(kb.saturating_mul(1024));
                    any_read = true;
                    break;
                }
            }
        }
    }
    any_read.then_some(total_bytes)
}

fn collect_app_targets(root: &ProcStat) -> Vec<(u32, u64)> {
    // Scope EndApplication to the verified process tree (parent + helper/renderer descendants)
    // so independent instances sharing an executable or session cgroup are never terminated.
    collect_tree_targets(root.pid, root.starttime_ticks)
}

fn signal_group(
    targets: &[(u32, u64)],
    signal: i32,
    label: &str,
) -> Result<ProcessActionReport, &'static str> {
    let mut signaled = Vec::new();
    let mut failed = Vec::new();
    for &(pid, ticks) in targets {
        match send_signal_identity_safe(pid, ticks, signal) {
            Ok(()) => signaled.push((pid, ticks)),
            Err(GONE) => {}
            Err(reason) => failed.push(ProcessActionFailure {
                pid,
                reason: reason.to_owned(),
            }),
        }
    }
    let exited = wait_exit(&signaled, Duration::from_millis(350));
    let all_pids: Vec<u32> = targets.iter().map(|(p, _)| *p).collect();
    Ok(build_report(
        all_pids,
        exited,
        failed,
        &format!("Sent terminate signal to {label}"),
    ))
}

fn wait_exit(targets: &[(u32, u64)], timeout: Duration) -> HashSet<u32> {
    let deadline = Instant::now() + timeout;
    let mut exited = HashSet::new();
    loop {
        for &(pid, ticks) in targets {
            if exited.contains(&pid) {
                continue;
            }
            match read_proc_stat(pid) {
                None => {
                    exited.insert(pid);
                }
                Some(stat)
                    if stat.starttime_ticks != ticks || matches!(stat.state, 'Z' | 'X' | 'x') =>
                {
                    exited.insert(pid);
                }
                Some(_) => {}
            }
        }
        if exited.len() == targets.len() || Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    exited
}

fn build_report(
    targeted_pids: Vec<u32>,
    exited: HashSet<u32>,
    failed: Vec<ProcessActionFailure>,
    prefix: &str,
) -> ProcessActionReport {
    let failed_pids: HashSet<u32> = failed.iter().map(|f| f.pid).collect();
    let mut succeeded = Vec::new();
    let mut remaining = Vec::new();
    for pid in &targeted_pids {
        if exited.contains(pid) {
            succeeded.push(*pid);
        } else if !failed_pids.contains(pid) {
            remaining.push(*pid);
        }
    }
    let message = if remaining.is_empty() && failed.is_empty() {
        format!(
            "{prefix}: all {} targeted process(es) exited",
            targeted_pids.len()
        )
    } else {
        format!(
            "{prefix}: {} exited, {} still running, {} failed",
            succeeded.len(),
            remaining.len(),
            failed.len()
        )
    };
    ProcessActionReport {
        targeted: targeted_pids.len(),
        succeeded,
        remaining,
        failed,
        message,
    }
}

pub fn open_executable_location(pid: u32, start_time: u64) -> Result<(), &'static str> {
    let _ = verify_eligible_or_self(pid, start_time)?;
    let exe = exe_path_of(pid).ok_or("Executable path is unavailable")?;
    let path = Path::new(&exe);
    let parent = path
        .parent()
        .filter(|p| p.is_dir())
        .ok_or("Executable directory is unavailable")?;
    let canonical = fs::canonicalize(parent).map_err(|_| "Executable directory is unavailable")?;
    spawn_xdg_open(&canonical)
}

fn verify_eligible_or_self(pid: u32, expected_start_time: u64) -> Result<ProcStat, &'static str> {
    let stat = read_proc_stat(pid).ok_or(GONE)?;
    if expected_start_time != 0 && stat.start_unix_secs.abs_diff(expected_start_time) > 2 {
        return Err(IDENTITY_CHANGED);
    }
    Ok(stat)
}

fn spawn_xdg_open(dir: &Path) -> Result<(), &'static str> {
    let opener = ["/usr/bin/xdg-open", "/bin/xdg-open"]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .ok_or("xdg-open is unavailable")?;
    Command::new(opener)
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|_| "Could not open executable location")
}

/// Returns the active foreground PID on Hyprland if available, without spawning subprocesses.
pub fn foreground_pid() -> Option<u32> {
    static HYPR_SOCK: OnceLock<Option<PathBuf>> = OnceLock::new();
    let sock_path = HYPR_SOCK
        .get_or_init(|| {
            let sig = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
            let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
            let mut path = PathBuf::from(runtime);
            path.push("hypr");
            path.push(sig);
            path.push(".socket.sock");
            path.exists().then_some(path)
        })
        .as_ref()?;
    let mut stream = UnixStream::connect(sock_path).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(40)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(40)));
    stream.write_all(b"j/activewindow").ok()?;
    let mut buf = [0_u8; 4096];
    let n = stream.read(&mut buf).ok()?;
    let json: serde_json::Value = serde_json::from_slice(&buf[..n]).ok()?;
    json.get("pid").and_then(|v| v.as_u64()).map(|p| p as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_stat_with_spaces_and_parens_in_comm() {
        let line = "4242 (Web Content (1)) S 1000 4242 1000 0 -1 4194304 10 0 0 0 5 2 0 0 20 0 4 0 123456 0 0 0 0 0 0 0 0 0 0 0 0 0 0 17 0 0 0 0 0 0";
        let stat = parse_proc_stat(4242, line).unwrap();
        assert_eq!(stat.pid, 4242);
        assert_eq!(stat.ppid, 1000);
        assert_eq!(stat.name, "Web Content (1)");
        assert_eq!(stat.starttime_ticks, 123456);
    }

    #[test]
    fn protects_init_and_self_pid() {
        assert_eq!(verify_eligible(1, 0).unwrap_err(), PROTECTED);
        assert_eq!(
            verify_eligible(std::process::id(), 0).unwrap_err(),
            PROTECTED
        );
    }

    #[test]
    fn terminates_disposable_child_with_identity_verification() {
        let mut child = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn disposable sleep child");
        let pid = child.id();
        let stat = read_proc_stat(pid).expect("read child stat");
        let wrong_time = stat.start_unix_secs.saturating_add(100);
        assert_eq!(
            execute_action(pid, wrong_time, ProcessActionKind::GracefulClose, None).unwrap_err(),
            IDENTITY_CHANGED
        );
        let suspend = execute_action(pid, stat.start_unix_secs, ProcessActionKind::Suspend, None)
            .expect("suspend disposable child");
        assert_eq!(suspend.succeeded, vec![pid]);
        let resume = execute_action(pid, stat.start_unix_secs, ProcessActionKind::Resume, None)
            .expect("resume disposable child");
        assert_eq!(resume.succeeded, vec![pid]);
        let report = execute_action(
            pid,
            stat.start_unix_secs,
            ProcessActionKind::ForceTerminate,
            None,
        )
        .expect("terminate disposable child");
        assert_eq!(report.succeeded, vec![pid]);
        assert!(report.remaining.is_empty());
        let _ = child.wait();
    }

    #[test]
    fn end_application_does_not_terminate_unrelated_same_exe_instance() {
        let mut child1 = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn child1");
        let mut child2 = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn child2");
        let pid1 = child1.id();
        let pid2 = child2.id();
        let stat1 = read_proc_stat(pid1).expect("read child1 stat");

        let report = execute_action(
            pid1,
            stat1.start_unix_secs,
            ProcessActionKind::EndApplication,
            None,
        )
        .expect("end_application on child1");
        assert_eq!(report.succeeded, vec![pid1]);
        assert!(!report.succeeded.contains(&pid2));
        assert!(child2.try_wait().expect("try_wait child2").is_none());

        let _ = child1.wait();
        let _ = child2.kill();
        let _ = child2.wait();
    }
}
