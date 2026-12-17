use super::{ProcessActionFailure, ProcessActionKind, ProcessActionReport, ProcessPriority};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const GONE: &str = "The selected process has exited";
const DENIED: &str = "macOS did not grant permission for the selected process";
const PROTECTED: &str = "macOS or the dashboard protects the selected process";
const IDENTITY_CHANGED: &str = "The selected process has changed. Select it again";

const PROTECTED_MACOS_NAMES: &[&str] = &[
    "kernel_task",
    "launchd",
    "windowserver",
    "loginwindow",
    "syspolicyd",
    "trustd",
    "opendirectoryd",
    "mds",
    "notifyd",
    "configd",
    "powerd",
];

fn verify_eligible(
    pid: u32,
    expected_start_time: u64,
) -> Result<(u64, String, Option<String>), &'static str> {
    let self_pid = std::process::id();
    if pid <= 1 || pid == self_pid {
        return Err(PROTECTED);
    }
    let Ok(mut sys) = System::new() else {
        return Err(DENIED);
    };
    let spid = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[spid]),
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let proc_entry = sys.process(spid).ok_or(GONE)?;
    let actual_start = proc_entry.start_time();
    if expected_start_time != 0 && actual_start.abs_diff(expected_start_time) > 2 {
        return Err(IDENTITY_CHANGED);
    }
    let name = proc_entry.name().to_string_lossy().into_owned();
    if PROTECTED_MACOS_NAMES.contains(&name.to_ascii_lowercase().as_str()) {
        return Err(PROTECTED);
    }
    let exe = proc_entry
        .exe()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty());
    Ok((actual_start, name, exe))
}

pub fn process_identity(pid: u32, start_time: u64) -> Option<String> {
    let (actual, _, _) = verify_eligible(pid, start_time).ok()?;
    Some(actual.to_string())
}

fn send_signal(pid: u32, expected_start: u64, signal: i32) -> Result<(), &'static str> {
    let (actual, _, _) = verify_eligible(pid, expected_start)?;
    if actual.abs_diff(expected_start) > 2 {
        return Err(IDENTITY_CHANGED);
    }
    // SAFETY: pid was just verified to match expected_start and is not protected.
    let res = unsafe { libc::kill(pid as libc::pid_t, signal) };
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
    let expected: u64 = identity
        .parse()
        .ok()
        .filter(|v| *v != 0)
        .ok_or(IDENTITY_CHANGED)?;
    send_signal(pid, expected, libc::SIGTERM)
}

pub fn foreground_pid() -> Option<u32> {
    None
}

pub fn execute_action(
    pid: u32,
    start_time: u64,
    action: ProcessActionKind,
    priority: Option<ProcessPriority>,
) -> Result<ProcessActionReport, &'static str> {
    let (actual_start, _name, exe) = verify_eligible(pid, start_time)?;
    match action {
        ProcessActionKind::GracefulClose => {
            send_signal(pid, actual_start, libc::SIGTERM)?;
            let exited = wait_exit(&[(pid, actual_start)], Duration::from_millis(250));
            Ok(report_from_exit(
                vec![pid],
                exited,
                Vec::new(),
                "Sent SIGTERM",
            ))
        }
        ProcessActionKind::ForceTerminate => {
            send_signal(pid, actual_start, libc::SIGKILL)?;
            let exited = wait_exit(&[(pid, actual_start)], Duration::from_millis(350));
            Ok(report_from_exit(
                vec![pid],
                exited,
                Vec::new(),
                "Sent SIGKILL",
            ))
        }
        ProcessActionKind::Suspend => {
            send_signal(pid, actual_start, libc::SIGSTOP)?;
            Ok(ProcessActionReport {
                targeted: 1,
                succeeded: vec![pid],
                remaining: Vec::new(),
                failed: Vec::new(),
                message: format!("Suspended process {pid}"),
            })
        }
        ProcessActionKind::Resume => {
            send_signal(pid, actual_start, libc::SIGCONT)?;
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
            let _ = verify_eligible(pid, actual_start)?;
            // SAFETY: setpriority on PRIO_PROCESS with verified pid and bounded nice value.
            let res = unsafe { libc::setpriority(libc::PRIO_PROCESS, pid, nice) };
            if res != 0 {
                return Err(DENIED);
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
            let targets = collect_targets(pid, actual_start, None);
            signal_group(&targets, libc::SIGTERM, "process tree")
        }
        ProcessActionKind::EndApplication => {
            let targets = collect_targets(pid, actual_start, exe.as_deref());
            signal_group(&targets, libc::SIGTERM, "application group")
        }
    }
}

pub fn open_executable_location(pid: u32, start_time: u64) -> Result<(), &'static str> {
    let (_st, _name, exe) = verify_eligible(pid, start_time)?;
    let exe = exe.ok_or("Executable path is unavailable")?;
    let path = Path::new(&exe);
    if !path.exists() {
        return Err("Executable path is unavailable");
    }
    Command::new("/usr/bin/open")
        .args(["-R", &exe])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|_| "Could not open Finder")
}

fn collect_targets(root_pid: u32, root_start: u64, match_exe: Option<&str>) -> Vec<(u32, u64)> {
    let Ok(mut sys) = System::new() else {
        return vec![(root_pid, root_start)];
    };
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let mut children: HashMap<u32, Vec<(u32, u64)>> = HashMap::new();
    for p in sys.processes().values() {
        if let Some(ppid) = p.parent().map(|pp| pp.as_u32()) {
            children
                .entry(ppid)
                .or_default()
                .push((p.pid().as_u32(), p.start_time()));
        }
    }
    let mut ordered = Vec::new();
    let mut seen = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back((root_pid, root_start));
    seen.insert(root_pid);
    while let Some((p, st)) = queue.pop_front() {
        ordered.push((p, st));
        if let Some(kids) = children.get(&p) {
            for &(kp, kst) in kids {
                if seen.insert(kp) {
                    queue.push_back((kp, kst));
                }
            }
        }
    }
    ordered.reverse();
    if let Some(exe) = match_exe {
        for p in sys.processes().values() {
            let pid = p.pid().as_u32();
            if !seen.contains(&pid) && p.exe().and_then(|e| e.to_str()) == Some(exe) {
                seen.insert(pid);
                ordered.push((pid, p.start_time()));
            }
        }
    }
    ordered
}

fn signal_group(
    targets: &[(u32, u64)],
    signal: i32,
    label: &str,
) -> Result<ProcessActionReport, &'static str> {
    let mut signaled = Vec::new();
    let mut failed = Vec::new();
    for &(pid, st) in targets {
        match send_signal(pid, st, signal) {
            Ok(()) => signaled.push((pid, st)),
            Err(GONE) => {}
            Err(reason) => failed.push(ProcessActionFailure {
                pid,
                reason: reason.to_owned(),
            }),
        }
    }
    let exited = wait_exit(&signaled, Duration::from_millis(350));
    let all_pids: Vec<u32> = targets.iter().map(|(p, _)| *p).collect();
    Ok(report_from_exit(
        all_pids,
        exited,
        failed,
        &format!("Sent terminate signal to {label}"),
    ))
}

fn wait_exit(targets: &[(u32, u64)], timeout: Duration) -> HashSet<u32> {
    let deadline = Instant::now() + timeout;
    let mut exited = HashSet::new();
    while Instant::now() < deadline && exited.len() < targets.len() {
        for &(pid, _) in targets {
            if exited.contains(&pid) {
                continue;
            }
            // SAFETY: kill(pid, 0) checks existence without delivering a signal.
            let res = unsafe { libc::kill(pid as libc::pid_t, 0) };
            if res != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
                exited.insert(pid);
            }
        }
        if exited.len() == targets.len() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    exited
}

fn report_from_exit(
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
    ProcessActionReport {
        targeted: targeted_pids.len(),
        message: format!(
            "{prefix}: {} exited, {} running, {} failed",
            succeeded.len(),
            remaining.len(),
            failed.len()
        ),
        succeeded,
        remaining,
        failed,
    }
}
