use super::{ProcessActionFailure, ProcessActionKind, ProcessActionReport, ProcessPriority};
use std::collections::{HashMap, HashSet, VecDeque};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::process::{Command, Stdio};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use windows::Win32::{
    Foundation::{
        ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME, HANDLE, HWND, LPARAM,
        WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
    },
    Security::{
        EqualSid, GetTokenInformation, IsWellKnownSid, PSID, TOKEN_QUERY, TOKEN_USER,
        TokenSessionId, TokenUser, WinLocalServiceSid, WinLocalSystemSid, WinNetworkServiceSid,
    },
    System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess,
        GetProcessTimes, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, IsProcessCritical,
        NORMAL_PRIORITY_CLASS, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SYNCHRONIZE,
        PROCESS_TERMINATE, QueryFullProcessImageNameW, SetPriorityClass, TerminateProcess,
        WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    },
};
use windows::core::{BOOL, HRESULT, PWSTR};

const TICKS_PER_SECOND: u64 = 10_000_000;
const FILETIME_EPOCH_OFFSET: u64 = 11_644_473_600;
const GONE: &str = "The selected process has exited";
const DENIED: &str = "Windows did not grant access to the selected process";
const PROTECTED: &str = "Windows or the dashboard protects the selected process";
const IDENTITY_CHANGED: &str = "The selected process has changed. Select it again";

pub fn process_identity(pid: u32, start_time: u64) -> Option<String> {
    let (process, ticks) = open_eligible_process(pid).ok()?;
    let seconds = (ticks / TICKS_PER_SECOND).checked_sub(FILETIME_EPOCH_OFFSET)?;
    if start_time == 0 || seconds != start_time {
        return None;
    }
    drop(process);
    Some(ticks.to_string())
}

pub fn foreground_pid() -> Option<u32> {
    // SAFETY: GetForegroundWindow takes no pointers and returns a handle or null.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: hwnd is non-null and pid is a valid writable u32.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    (pid != 0).then_some(pid)
}

pub fn execute_action(
    pid: u32,
    start_time: u64,
    action: ProcessActionKind,
    priority: Option<ProcessPriority>,
) -> Result<ProcessActionReport, &'static str> {
    let (process, expected_ticks) = open_eligible_process(pid)?;
    let seconds = (expected_ticks / TICKS_PER_SECOND)
        .checked_sub(FILETIME_EPOCH_OFFSET)
        .unwrap_or(0);
    if start_time != 0 && seconds != start_time {
        return Err(IDENTITY_CHANGED);
    }

    match action {
        ProcessActionKind::GracefulClose => {
            let posted = post_wm_close_to_pid(pid);
            if !posted {
                return Ok(ProcessActionReport {
                    targeted: 1,
                    succeeded: Vec::new(),
                    remaining: vec![pid],
                    failed: Vec::new(),
                    message: format!("Process {pid} has no top-level window to close gracefully"),
                });
            }
            // SAFETY: process has PROCESS_SYNCHRONIZE.
            let exited = unsafe { WaitForSingleObject(handle(&process), 300) } == WAIT_OBJECT_0;
            Ok(ProcessActionReport {
                targeted: 1,
                succeeded: if exited { vec![pid] } else { Vec::new() },
                remaining: if exited { Vec::new() } else { vec![pid] },
                failed: Vec::new(),
                message: if exited {
                    format!("Gracefully closed process {pid}")
                } else {
                    format!("Sent WM_CLOSE to process {pid}; still running")
                },
            })
        }
        ProcessActionKind::ForceTerminate => {
            // SAFETY: process has PROCESS_TERMINATE and identity was verified.
            unsafe { TerminateProcess(handle(&process), 1) }
                .map_err(|error| process_error(&error))?;
            // SAFETY: process has PROCESS_SYNCHRONIZE.
            let exited = unsafe { WaitForSingleObject(handle(&process), 350) } == WAIT_OBJECT_0;
            Ok(ProcessActionReport {
                targeted: 1,
                succeeded: if exited { vec![pid] } else { Vec::new() },
                remaining: if exited { Vec::new() } else { vec![pid] },
                failed: Vec::new(),
                message: if exited {
                    format!("Terminated process {pid}")
                } else {
                    format!("Sent TerminateProcess to {pid}; waiting for exit")
                },
            })
        }
        ProcessActionKind::SetPriority => {
            let prio = priority.ok_or("Priority level is required")?;
            let class = match prio {
                ProcessPriority::Low => IDLE_PRIORITY_CLASS,
                ProcessPriority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
                ProcessPriority::Normal => NORMAL_PRIORITY_CLASS,
                ProcessPriority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
                ProcessPriority::High => HIGH_PRIORITY_CLASS,
            };
            // SAFETY: Open a handle with PROCESS_SET_INFORMATION after verifying identity.
            let raw = unsafe { OpenProcess(PROCESS_SET_INFORMATION, false, pid) }
                .map_err(|error| process_error(&error))?;
            // SAFETY: raw is owned here.
            let owned = unsafe { OwnedHandle::from_raw_handle(raw.0) };
            // SAFETY: owned has PROCESS_SET_INFORMATION.
            unsafe { SetPriorityClass(handle(&owned), class) }
                .map_err(|error| process_error(&error))?;
            Ok(ProcessActionReport {
                targeted: 1,
                succeeded: vec![pid],
                remaining: Vec::new(),
                failed: Vec::new(),
                message: format!("Updated process {pid} priority"),
            })
        }
        ProcessActionKind::EndTree => {
            drop(process);
            let targets = collect_windows_tree(pid, false);
            terminate_windows_targets(&targets, "process tree")
        }
        ProcessActionKind::EndApplication => {
            drop(process);
            let targets = collect_windows_tree(pid, true);
            terminate_windows_targets(&targets, "application group")
        }
        ProcessActionKind::Suspend | ProcessActionKind::Resume => {
            Err("Process suspend/resume is not supported on Windows without undocumented APIs")
        }
    }
}

pub fn open_executable_location(pid: u32, start_time: u64) -> Result<(), &'static str> {
    let (process, expected_ticks) = open_eligible_process(pid)?;
    let seconds = (expected_ticks / TICKS_PER_SECOND)
        .checked_sub(FILETIME_EPOCH_OFFSET)
        .unwrap_or(0);
    if start_time != 0 && seconds != start_time {
        return Err(IDENTITY_CHANGED);
    }
    let path = query_image_path(handle(&process))?;
    let exe = Path::new(&path);
    if !exe.is_file() {
        return Err("Executable path is unavailable");
    }
    Command::new("explorer.exe")
        .arg(format!("/select,{}", exe.display()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|_| "Could not open Windows Explorer")
}

fn post_wm_close_to_pid(target_pid: u32) -> bool {
    struct Ctx {
        pid: u32,
        posted: bool,
    }
    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam points to stack-pinned Ctx for the duration of EnumWindows.
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        let mut win_pid = 0u32;
        // SAFETY: hwnd is a valid window handle from EnumWindows.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut win_pid)) };
        if win_pid == ctx.pid {
            // SAFETY: Posting WM_CLOSE is asynchronous and non-blocking.
            if unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok() {
                ctx.posted = true;
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        pid: target_pid,
        posted: false,
    };
    // SAFETY: callback and &mut ctx remain valid for the synchronous EnumWindows call.
    let _ = unsafe { EnumWindows(Some(callback), LPARAM((&mut ctx as *mut Ctx) as isize)) };
    ctx.posted
}

fn collect_windows_tree(root_pid: u32, include_same_image: bool) -> Vec<(u32, u64)> {
    let Ok(mut sys) = System::new() else {
        return vec![(root_pid, 0)];
    };
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(sysinfo::UpdateKind::OnlyIfNotSet),
    );
    let mut children: HashMap<u32, Vec<(u32, u64)>> = HashMap::new();
    let mut root_exe = None;
    let mut root_start = 0;
    for proc_entry in sys.processes().values() {
        let p = proc_entry.pid().as_u32();
        let st = proc_entry.start_time();
        if p == root_pid {
            root_start = st;
            root_exe = proc_entry.exe().map(|e| e.to_path_buf());
        }
        if let Some(ppid) = proc_entry.parent().map(|pp| pp.as_u32()) {
            children.entry(ppid).or_default().push((p, st));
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
            for &(kid_pid, kid_st) in kids {
                if seen.insert(kid_pid) {
                    queue.push_back((kid_pid, kid_st));
                }
            }
        }
    }
    ordered.reverse();
    if include_same_image && let Some(ref exe) = root_exe {
        for proc_entry in sys.processes().values() {
            let p = proc_entry.pid().as_u32();
            if !seen.contains(&p) && proc_entry.exe() == Some(exe.as_path()) {
                seen.insert(p);
                ordered.push((p, proc_entry.start_time()));
            }
        }
    }
    ordered
}

fn terminate_windows_targets(
    targets: &[(u32, u64)],
    label: &str,
) -> Result<ProcessActionReport, &'static str> {
    let mut succeeded = Vec::new();
    let mut remaining = Vec::new();
    let mut failed = Vec::new();
    for &(pid, _st) in targets {
        match open_eligible_process(pid) {
            Ok((process, _ticks)) => {
                // SAFETY: process has PROCESS_TERMINATE and passed eligibility checks.
                match unsafe { TerminateProcess(handle(&process), 1) } {
                    Ok(()) => {
                        // SAFETY: process has PROCESS_SYNCHRONIZE.
                        if unsafe { WaitForSingleObject(handle(&process), 250) } == WAIT_OBJECT_0 {
                            succeeded.push(pid);
                        } else {
                            remaining.push(pid);
                        }
                    }
                    Err(err) => failed.push(ProcessActionFailure {
                        pid,
                        reason: process_error(&err).to_owned(),
                    }),
                }
            }
            Err(GONE) => succeeded.push(pid),
            Err(reason) => failed.push(ProcessActionFailure {
                pid,
                reason: reason.to_owned(),
            }),
        }
    }
    Ok(ProcessActionReport {
        targeted: targets.len(),
        message: format!(
            "Ended {label}: {} exited, {} running, {} failed",
            succeeded.len(),
            remaining.len(),
            failed.len()
        ),
        succeeded,
        remaining,
        failed,
    })
}

fn query_image_path(process: HANDLE) -> Result<String, &'static str> {
    let mut image = vec![0u16; 32_768];
    let mut size = image.len() as u32;
    // SAFETY: image supplies size writable UTF-16 code units.
    unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(image.as_mut_ptr()),
            &mut size,
        )
    }
    .map_err(|error| process_error(&error))?;
    Ok(String::from_utf16_lossy(
        image.get(..size as usize).ok_or(DENIED)?,
    ))
}

pub fn end_process(pid: u32, identity: &str) -> Result<(), &'static str> {
    let expected: u64 = identity
        .parse()
        .ok()
        .filter(|value| *value != 0)
        .ok_or(IDENTITY_CHANGED)?;
    let (process, actual) = open_eligible_process(pid)?;
    if actual != expected {
        return Err(IDENTITY_CHANGED);
    }
    // SAFETY: The owned handle identifies the exact authorized process even if its PID changes.
    // OpenProcess granted PROCESS_TERMINATE. It remains owned throughout the call.
    unsafe { TerminateProcess(handle(&process), 1) }.map_err(|error| process_error(&error))
}

fn open_eligible_process(pid: u32) -> Result<(OwnedHandle, u64), &'static str> {
    if pid <= 4 || pid == std::process::id() {
        return Err(PROTECTED);
    }
    // SAFETY: A non-inheritable handle is requested for one validated local PID with only
    // the access rights needed to inspect and terminate that process.
    let raw = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE,
            false,
            pid,
        )
    }
    .map_err(|error| process_error(&error))?;
    // SAFETY: OpenProcess returned a fresh real handle and transfers its sole ownership here.
    let process = unsafe { OwnedHandle::from_raw_handle(raw.0) };
    // SAFETY: raw belongs to process and includes PROCESS_SYNCHRONIZE. The zero timeout never waits.
    match unsafe { WaitForSingleObject(raw, 0) } {
        WAIT_TIMEOUT => {}
        WAIT_OBJECT_0 => return Err(GONE),
        _ => return Err(DENIED),
    }

    // SAFETY: GetCurrentProcess returns a borrowed pseudo handle for the caller.
    let caller = unsafe { GetCurrentProcess() };
    let caller_token = open_token(caller)?;
    let target_token = open_token(raw)?;
    let caller_user = TokenUserBuffer::read(&caller_token)?;
    let target_user = TokenUserBuffer::read(&target_token)?;
    // SAFETY: Both SID pointers come from successful token queries and their buffers remain live.
    let same_user = unsafe { EqualSid(caller_user.sid(), target_user.sid()) }.is_ok();
    // SAFETY: The system-issued SID remains inside the Win32 token user buffer for this check.
    let service_account = unsafe {
        IsWellKnownSid(target_user.sid(), WinLocalSystemSid).as_bool()
            || IsWellKnownSid(target_user.sid(), WinLocalServiceSid).as_bool()
            || IsWellKnownSid(target_user.sid(), WinNetworkServiceSid).as_bool()
    };
    let target_session = session(&target_token)?;
    if !same_user
        || service_account
        || target_session == 0
        || target_session != session(&caller_token)?
    {
        return Err(PROTECTED);
    }
    if protected_image(raw)? {
        return Err(PROTECTED);
    }

    let mut critical = BOOL(0);
    // SAFETY: raw is open with PROCESS_QUERY_LIMITED_INFORMATION and critical is writable.
    unsafe { IsProcessCritical(raw, &mut critical) }.map_err(|error| process_error(&error))?;
    if critical.as_bool() {
        return Err(PROTECTED);
    }
    let ticks = creation_ticks(raw)?;
    Ok((process, ticks))
}

fn handle(owned: &OwnedHandle) -> HANDLE {
    HANDLE(owned.as_raw_handle())
}

fn open_token(process: HANDLE) -> Result<OwnedHandle, &'static str> {
    let mut token = HANDLE::default();
    // SAFETY: The caller supplies a process handle with query rights and token is writable.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }
        .map_err(|error| process_error(&error))?;
    // SAFETY: OpenProcessToken succeeded and gave ownership of the real token handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(token.0) })
}

// Boxed storage keeps TOKEN_USER's interior SID pointer valid when the value is returned.
#[repr(C)]
struct TokenUserBuffer {
    user: TOKEN_USER,
    sid_data: [u32; 17],
}

impl TokenUserBuffer {
    fn read(token: &OwnedHandle) -> Result<Box<Self>, &'static str> {
        let mut buffer = Box::new(Self {
            user: TOKEN_USER::default(),
            sid_data: [0; 17],
        });
        let mut size = 0;
        // SAFETY: This aligned allocation holds TOKEN_USER and 68 bytes for the maximum-sized
        // Windows SID. The SDK reports failure if the result does not fit the supplied length.
        unsafe {
            GetTokenInformation(
                handle(token),
                TokenUser,
                Some((&mut *buffer as *mut Self).cast()),
                size_of::<Self>() as u32,
                &mut size,
            )
        }
        .map_err(|error| process_error(&error))?;
        Ok(buffer)
    }

    fn sid(&self) -> PSID {
        self.user.User.Sid
    }
}

fn session(token: &OwnedHandle) -> Result<u32, &'static str> {
    let mut session = 0u32;
    let mut size = 0;
    // SAFETY: TokenSessionId writes a single DWORD into the initialized u32 buffer.
    unsafe {
        GetTokenInformation(
            handle(token),
            TokenSessionId,
            Some((&mut session as *mut u32).cast()),
            size_of::<u32>() as u32,
            &mut size,
        )
    }
    .map_err(|error| process_error(&error))?;
    Ok(session)
}

fn creation_ticks(process: HANDLE) -> Result<u64, &'static str> {
    let (mut creation, mut exit, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: The handle has process query rights and the four outputs are distinct writable values.
    unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) }
        .map_err(|error| process_error(&error))?;
    Ok((u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime))
}

fn protected_image(process: HANDLE) -> Result<bool, &'static str> {
    let mut image = vec![0u16; 32_768];
    let mut size = image.len() as u32;
    // SAFETY: image supplies size writable UTF-16 code units. The queried process handle is live.
    unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(image.as_mut_ptr()),
            &mut size,
        )
    }
    .map_err(|error| process_error(&error))?;
    let path = String::from_utf16_lossy(image.get(..size as usize).ok_or(DENIED)?);
    let executable = path
        .rsplit('\\')
        .next()
        .filter(|part| !part.is_empty())
        .ok_or(DENIED)?;
    Ok([
        "universal-device-dashboard.exe",
        "msedgewebview2.exe",
        "explorer.exe",
    ]
    .iter()
    .any(|protected| executable.eq_ignore_ascii_case(protected)))
}

fn process_error(error: &windows::core::Error) -> &'static str {
    match error.code() {
        code if code == HRESULT::from_win32(ERROR_ACCESS_DENIED.0) => DENIED,
        code if code == HRESULT::from_win32(ERROR_INVALID_PARAMETER.0) => GONE,
        _ => "Windows could not complete the process action",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Read,
        process::{Child, Command, Stdio},
        time::{Duration, Instant},
    };

    #[test]
    fn protected_targets_are_rejected_before_windows_lookup() {
        for pid in [0, 4, std::process::id()] {
            assert_eq!(process_identity(pid, 1), None);
            assert_eq!(end_process(pid, "1"), Err(PROTECTED));
        }
    }

    #[test]
    fn end_process_revalidates_exact_identity_of_disposable_child() {
        struct Disposable(Child);
        impl Drop for Disposable {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        let executable = std::env::current_exe().unwrap();
        let mut child = Disposable(
            Command::new(executable)
                .args([
                    "--exact",
                    "process_control::windows::tests::disposable_child",
                    "--ignored",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let pid = child.0.id();
        let (handle, ticks) = open_eligible_process(pid).unwrap();
        let start_time = ticks / TICKS_PER_SECOND - FILETIME_EPOCH_OFFSET;
        assert_eq!(process_identity(pid, start_time + 1), None);
        assert_eq!(process_identity(pid, start_time), Some(ticks.to_string()));
        assert_eq!(
            end_process(pid, &(ticks + 1).to_string()),
            Err(IDENTITY_CHANGED)
        );
        assert!(child.0.try_wait().unwrap().is_none());
        drop(handle);

        end_process(pid, &ticks.to_string()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert_eq!(status.code(), Some(1));
                break;
            }
            assert!(Instant::now() < deadline, "child did not exit");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    #[ignore = "subprocess fixture"]
    fn disposable_child() {
        // Keeps the fixture alive until the parent test ends its process or closes the pipe.
        let _ = std::io::stdin().read(&mut [0]);
    }
}
