use serde::Serialize;
#[cfg(target_os = "linux")]
use std::collections::BTreeMap;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: Option<String>,
    pub enabled: bool,
    pub source: String,
    pub can_toggle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
}

#[cfg(target_os = "linux")]
const PROTECTED_SERVICES: &[&str] = &[
    "systemd-journald.service",
    "systemd-udevd.service",
    "systemd-logind.service",
    "dbus.service",
    "dbus-broker.service",
    "networkmanager.service",
    "display-manager.service",
    "gdm.service",
    "sddm.service",
    "lightdm.service",
    "polkit.service",
];

pub fn list_startup_entries() -> Result<Vec<StartupEntry>, String> {
    #[cfg(target_os = "linux")]
    {
        let mut entries: BTreeMap<String, StartupEntry> = BTreeMap::new();
        let system_dir = PathBuf::from("/etc/xdg/autostart");
        let user_dir = user_autostart_dir();
        if system_dir.is_dir() {
            read_autostart_dir(&system_dir, "system", &mut entries);
        }
        if let Some(ref dir) = user_dir
            && dir.is_dir()
        {
            read_autostart_dir(dir, "user", &mut entries);
        }
        Ok(entries.into_values().collect())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(Vec::new())
    }
}

pub fn set_startup_enabled(id: &str, enabled: bool) -> Result<StartupEntry, String> {
    #[cfg(target_os = "linux")]
    {
        let file_name = validate_desktop_id(id)?;
        let user_dir = user_autostart_dir().ok_or("User autostart directory is unavailable")?;
        fs::create_dir_all(&user_dir).map_err(|_| "Could not create autostart directory")?;
        let user_path = user_dir.join(&file_name);
        let source_path = if user_path.is_file() {
            user_path.clone()
        } else {
            let sys_path = PathBuf::from("/etc/xdg/autostart").join(&file_name);
            if sys_path.is_file() {
                sys_path
            } else {
                return Err("Startup entry was not found".into());
            }
        };
        let raw = fs::read_to_string(&source_path).map_err(|_| "Could not read startup entry")?;
        let updated = set_hidden_flag(&raw, !enabled);
        fs::write(&user_path, &updated).map_err(|_| "Could not update startup entry")?;
        parse_autostart_file(&file_name, &updated, "user")
            .ok_or_else(|| "Updated startup entry could not be parsed".into())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (id, enabled);
        Err("Startup management is currently implemented on Linux".into())
    }
}

pub fn control_service(unit_name: &str, action: ServiceAction) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        let unit = validate_unit_name(unit_name)?;
        if PROTECTED_SERVICES.contains(&unit.to_ascii_lowercase().as_str()) {
            return Err("This core system service is protected from modification".into());
        }
        let systemctl = ["/usr/bin/systemctl", "/bin/systemctl"]
            .into_iter()
            .find(|p| Path::new(p).is_file())
            .ok_or("systemctl is unavailable")?;
        let verb = match action {
            ServiceAction::Start => "start",
            ServiceAction::Stop => "stop",
            ServiceAction::Restart => "restart",
        };
        let out = Command::new(systemctl)
            .args(["--system", "--no-ask-password", verb, &unit])
            .env_clear()
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|_| "Could not invoke systemctl")?;
        if out.status.success() {
            Ok(format!("Service {unit} {verb} succeeded"))
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            if err.to_ascii_lowercase().contains("access denied")
                || err.to_ascii_lowercase().contains("authentication")
                || err.to_ascii_lowercase().contains("permission")
            {
                Err("Permission denied: administrative privileges are required to modify system services".into())
            } else if err.is_empty() {
                Err(format!("Service {verb} failed"))
            } else {
                Err(err)
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (unit_name, action);
        Err("Service control is currently implemented on Linux".into())
    }
}

#[cfg(target_os = "linux")]
fn user_autostart_dir() -> Option<PathBuf> {
    if let Some(cfg) = std::env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(cfg).join("autostart"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/autostart"))
}

#[cfg(target_os = "linux")]
fn validate_desktop_id(id: &str) -> Result<String, String> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 160
        || !trimmed.ends_with(".desktop")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err("Invalid startup entry identifier".into());
    }
    Ok(trimmed.to_owned())
}

#[cfg(target_os = "linux")]
fn validate_unit_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.len() > 160
        || trimmed.starts_with('-')
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'@'))
    {
        return Err("Invalid service unit name".into());
    }
    Ok(if trimmed.ends_with(".service") {
        trimmed.to_owned()
    } else {
        format!("{trimmed}.service")
    })
}

#[cfg(target_os = "linux")]
fn read_autostart_dir(dir: &Path, source: &str, out: &mut BTreeMap<String, StartupEntry>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".desktop") || !path.is_file() {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some(parsed) = parse_autostart_file(name, &content, source) {
            out.insert(name.to_owned(), parsed);
        }
    }
}

#[cfg(target_os = "linux")]
fn parse_autostart_file(id: &str, content: &str, source: &str) -> Option<StartupEntry> {
    let mut in_entry = false;
    let mut name: Option<String> = None;
    let mut command: Option<String> = None;
    let mut hidden = false;
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(val) = line.strip_prefix("Name=") {
            if name.is_none() && !val.trim().is_empty() {
                name = Some(val.trim().to_owned());
            }
        } else if let Some(val) = line.strip_prefix("Exec=") {
            if !val.trim().is_empty() {
                command = Some(val.trim().to_owned());
            }
        } else if let Some(val) = line.strip_prefix("Hidden=") {
            hidden = val.trim().eq_ignore_ascii_case("true");
        }
    }
    Some(StartupEntry {
        id: id.to_owned(),
        name: name.unwrap_or_else(|| id.trim_end_matches(".desktop").to_owned()),
        command,
        enabled: !hidden,
        source: source.to_owned(),
        can_toggle: true,
    })
}

#[cfg(target_os = "linux")]
fn set_hidden_flag(content: &str, hidden: bool) -> String {
    let mut lines: Vec<String> = content.lines().map(str::to_owned).collect();
    let mut replaced = false;
    for line in &mut lines {
        if line.trim_start().starts_with("Hidden=") {
            *line = format!("Hidden={hidden}");
            replaced = true;
            break;
        }
    }
    if !replaced {
        lines.push(format!("Hidden={hidden}"));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn validates_unit_and_desktop_ids() {
        assert_eq!(validate_unit_name("cups").unwrap(), "cups.service");
        assert!(validate_unit_name("--help").is_err());
        assert!(validate_unit_name("foo;rm -rf").is_err());
        assert!(validate_desktop_id("../evil.desktop").is_err());
        assert!(validate_desktop_id("app.desktop").is_ok());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn toggles_hidden_flag_cleanly() {
        let input = "[Desktop Entry]\nName=Test\nExec=/usr/bin/true\n";
        let disabled = set_hidden_flag(input, true);
        assert!(disabled.contains("Hidden=true"));
        let enabled = set_hidden_flag(&disabled, false);
        assert!(enabled.contains("Hidden=false"));
        assert!(!enabled.contains("Hidden=true"));
    }
}
