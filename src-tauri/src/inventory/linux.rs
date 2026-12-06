use super::InventoryEntry;

#[cfg(target_os = "linux")]
use super::{MAX_ENTRIES, finish};
#[cfg(target_os = "linux")]
use crate::core::{Metric, MetricStatus};
#[cfg(target_os = "linux")]
use std::{
    collections::HashSet,
    env, fs,
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    thread,
    time::{Duration, Instant},
};

#[cfg(target_os = "linux")]
pub(super) fn service_probe() -> Metric<&'static Path> {
    static SYSTEMCTL: OnceLock<Metric<&Path>> = OnceLock::new();
    SYSTEMCTL
        .get_or_init(|| {
            if !Path::new("/run/systemd/system").is_dir() {
                return Metric::missing(
                    MetricStatus::Unsupported,
                    "The Linux system service manager is not systemd",
                );
            }
            ["/usr/bin/systemctl", "/bin/systemctl"]
                .into_iter()
                .map(Path::new)
                .find(|path| path.is_file())
                .map(Metric::ok)
                .unwrap_or_else(|| {
                    Metric::missing(
                        MetricStatus::Unavailable,
                        "The systemd inventory tool is unavailable",
                    )
                })
        })
        .clone()
}

#[cfg(target_os = "linux")]
pub(super) fn services() -> Metric<Vec<InventoryEntry>> {
    let probe = service_probe();
    let Some(executable) = probe.value else {
        return Metric::missing(
            probe.status,
            probe
                .reason
                .unwrap_or("System service inventory is unavailable"),
        );
    };
    match list_systemd_units(executable) {
        Ok(output) => {
            let rows: Vec<_> = output
                .lines()
                .filter_map(service_row)
                .take(MAX_ENTRIES + 1)
                .collect();
            if rows.len() > MAX_ENTRIES {
                return Metric::missing(
                    MetricStatus::Unavailable,
                    "The systemd service list exceeded the inventory limit",
                );
            }
            if rows.is_empty() && !output.trim().is_empty() {
                return Metric::missing(
                    MetricStatus::Unavailable,
                    "Systemd returned unrecognized service records",
                );
            }
            finish(rows)
        }
        Err(error) => io_metric(
            error,
            "The systemd service list could not be read within the inventory limits",
        ),
    }
}

#[cfg(target_os = "linux")]
fn list_systemd_units(executable: &Path) -> io::Result<String> {
    const OUTPUT_LIMIT: u64 = 2 * 1024 * 1024;
    const TIMEOUT: Duration = Duration::from_secs(2);
    // A fixed local, read-only fallback avoids a separate D-Bus client dependency.
    // Start no shell or pager and accept no path, unit or argument from the frontend.
    let mut child = Command::new(executable)
        .args([
            "--system",
            "--no-ask-password",
            "--no-pager",
            "--no-legend",
            "--plain",
            "--full",
            "list-units",
            "--type=service",
            "--all",
        ])
        .env_clear()
        .env("LC_ALL", "C")
        .env("SYSTEMD_COLORS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let reader = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("systemd output pipe is unavailable"))
        .and_then(|stdout| {
            thread::Builder::new().spawn(move || {
                let mut output = String::new();
                stdout.take(OUTPUT_LIMIT + 1).read_to_string(&mut output)?;
                if output.len() as u64 > OUTPUT_LIMIT {
                    return Err(io::Error::other("systemd output exceeded its limit"));
                }
                Ok(output)
            })
        });
    let started = Instant::now();
    let result = reader.and_then(|reader| {
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err(io::Error::other("systemd inventory request failed"));
                }
                return reader
                    .join()
                    .map_err(|_| io::Error::other("systemd output reader failed"))?;
            }
            if started.elapsed() >= TIMEOUT {
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            thread::sleep(Duration::from_millis(20));
        }
    });
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn service_row(line: &str) -> Option<InventoryEntry> {
    let mut tail = line;
    let id = take_field(&mut tail)?;
    if !id.ends_with(".service") {
        return None;
    }
    let _load = take_field(&mut tail)?;
    let active = take_field(&mut tail)?;
    let sub = take_field(&mut tail)?;
    let description = tail.trim();
    Some(InventoryEntry {
        id: id.to_owned(),
        name: if description.is_empty() {
            id.to_owned()
        } else {
            description.to_owned()
        },
        detail: Some(id.to_owned()),
        state: Some(if active == sub {
            active.to_owned()
        } else {
            format!("{active} · {sub}")
        }),
    })
}

fn take_field<'a>(tail: &mut &'a str) -> Option<&'a str> {
    let remaining = tail.trim_start();
    let end = remaining
        .find(char::is_whitespace)
        .unwrap_or(remaining.len());
    *tail = &remaining[end..];
    (end != 0).then_some(&remaining[..end])
}

#[cfg(target_os = "linux")]
pub(super) fn applications() -> Metric<Vec<InventoryEntry>> {
    let home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|path| path.join(".local/share"))
        });
    let system = env::var_os("XDG_DATA_DIRS")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut data_dirs = home
        .into_iter()
        .chain(env::split_paths(&system).filter(|path| path.is_absolute()));
    let mut inventory = ApplicationInventory::default();
    let mut readable = false;
    let mut denied = false;
    for path in data_dirs.by_ref().take(32) {
        match inventory.scan(&path.join("applications"), "", 0) {
            Ok(()) => readable = true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => denied = true,
            Err(error) => {
                return io_metric(
                    error,
                    "An XDG application source could not be read within the inventory limits",
                );
            }
        }
    }
    if data_dirs.next().is_some() {
        return Metric::missing(
            MetricStatus::Unavailable,
            "XDG application sources exceeded the inventory limit",
        );
    }
    if !readable && denied {
        return Metric::missing(
            MetricStatus::PermissionDenied,
            "Reading XDG application directories was denied",
        );
    }
    finish(inventory.rows)
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct ApplicationInventory {
    examined: usize,
    seen: HashSet<String>,
    rows: Vec<InventoryEntry>,
}

#[cfg(target_os = "linux")]
impl ApplicationInventory {
    fn scan(&mut self, directory: &Path, prefix: &str, depth: u8) -> io::Result<()> {
        const MAX_FILES: usize = 16_384;
        const MAX_DEPTH: u8 = 4;
        const FILE_LIMIT: u64 = 64 * 1024;
        if fs::symlink_metadata(directory)?.is_symlink() {
            return Ok(());
        }
        for entry in fs::read_dir(directory)? {
            self.examined += 1;
            if self.examined > MAX_FILES {
                return Err(io::Error::other("application file budget exceeded"));
            }
            let Ok(entry) = entry else { continue };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let filename = entry.file_name();
            let Some(filename) = filename.to_str() else {
                continue;
            };
            if kind.is_dir() && depth < MAX_DEPTH {
                self.scan(&entry.path(), &format!("{prefix}{filename}-"), depth + 1)?;
            } else if kind.is_file() && filename.ends_with(".desktop") {
                let id = format!("{prefix}{filename}");
                if self.seen.contains(&id) {
                    continue;
                }
                // Avoid opening a symlink or blocking if a regular file changes into a FIFO.
                let Ok(file) = fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(entry.path())
                else {
                    continue;
                };
                if !file
                    .metadata()
                    .is_ok_and(|data| data.is_file() && data.len() <= FILE_LIMIT)
                {
                    continue;
                }
                let mut input = String::new();
                if file
                    .take(FILE_LIMIT + 1)
                    .read_to_string(&mut input)
                    .is_err()
                    || input.len() as u64 > FILE_LIMIT
                {
                    continue;
                }
                let row = desktop_row(&id, &input);
                self.seen.insert(id);
                if let Some(row) = row {
                    if self.rows.len() == MAX_ENTRIES {
                        return Err(io::Error::other("application row budget exceeded"));
                    }
                    self.rows.push(row);
                }
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn io_metric<T>(error: io::Error, reason: &'static str) -> Metric<T> {
    let status = if error.kind() == io::ErrorKind::PermissionDenied {
        MetricStatus::PermissionDenied
    } else {
        MetricStatus::Unavailable
    };
    Metric::missing(status, reason)
}

fn desktop_row(id: &str, input: &str) -> Option<InventoryEntry> {
    let mut section = false;
    let mut application = false;
    let mut name = None;
    let mut detail = None;
    for line in input.lines().map(str::trim) {
        if line.starts_with('[') {
            if section {
                break;
            }
            section = line == "[Desktop Entry]";
        } else if section && let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "Type" => application = value.trim() == "Application",
                "Hidden" | "NoDisplay" if value.trim() == "true" => return None,
                "Name" => name = bounded_display_text(value),
                "Comment" => detail = bounded_display_text(value),
                _ => {}
            }
        }
    }
    if !application {
        return None;
    }
    Some(InventoryEntry {
        id: id.to_owned(),
        name: name?,
        detail,
        state: None,
    })
}

fn bounded_display_text(value: &str) -> Option<String> {
    let input = value.trim();
    if input.is_empty() {
        return None;
    }
    let mut text = String::new();
    let mut chars = input.chars();
    for _ in 0..512 {
        let Some(character) = chars.next() else { break };
        if character == '\\' {
            let escaped = match chars.next() {
                Some('s' | 'n' | 'r' | 't') => ' ',
                Some('\\') | None => '\\',
                Some(other) => {
                    text.push('\\');
                    other
                }
            };
            text.push(escaped);
        } else {
            text.push(character);
        }
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_systemd_service_columns_and_preserves_reported_active_state() {
        let unit =
            service_row("   ssh.service  loaded active running  OpenBSD Secure Shell server")
                .unwrap();
        assert_eq!(unit.id, "ssh.service");
        assert_eq!(unit.name, "OpenBSD Secure Shell server");
        assert_eq!(unit.state.as_deref(), Some("active · running"));
        assert!(service_row("boot.target loaded active active Target").is_none());
        assert!(service_row("broken.service").is_none());
    }

    #[test]
    fn selects_desktop_metadata_without_reading_executable_or_action_fields() {
        let input = "[Desktop Entry]\nName=Safe\\sApp\nComment=Description\nType=Application\nExec=unsafe command\n[Desktop Action Extra]\nName=Other";
        let entry = desktop_row("example.desktop", input).unwrap();
        assert_eq!(entry.name, "Safe App");
        assert_eq!(entry.detail.as_deref(), Some("Description"));
        assert!(entry.state.is_none());
        assert!(
            desktop_row(
                "hidden.desktop",
                "[Desktop Entry]\nType=Application\nName=Hidden\nHidden=true"
            )
            .is_none()
        );
        assert!(desktop_row("link.desktop", "[Desktop Entry]\nType=Link\nName=Link").is_none());
    }
}
