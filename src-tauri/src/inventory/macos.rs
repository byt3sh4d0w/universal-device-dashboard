use super::{InventoryEntry, MAX_ENTRIES, finish};
use crate::core::{Metric, MetricStatus};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub(super) fn services() -> Metric<Vec<InventoryEntry>> {
    let out = Command::new("/bin/launchctl")
        .arg("list")
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    let Ok(out) = out else {
        return Metric::missing(MetricStatus::Unavailable, "launchctl is unavailable");
    };
    if !out.status.success() {
        return Metric::missing(MetricStatus::Unavailable, "launchctl list failed");
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rows = Vec::new();
    for line in text.lines().skip(1).take(MAX_ENTRIES) {
        let mut cols = line.split('\t');
        let pid = cols.next().unwrap_or("-");
        let status = cols.next().unwrap_or("-");
        let Some(label) = cols.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let state = if pid != "-" {
            format!("running (PID {pid})")
        } else if status == "0" {
            "loaded".into()
        } else {
            format!("exited ({status})")
        };
        rows.push(InventoryEntry {
            id: label.to_owned(),
            name: label.to_owned(),
            detail: None,
            state: Some(state),
        });
    }
    finish(rows)
}

pub(super) fn applications() -> Metric<Vec<InventoryEntry>> {
    let mut dirs = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join("Applications"));
    }
    let mut rows = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if rows.len() >= MAX_ENTRIES {
                break;
            }
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("app") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            rows.push(InventoryEntry {
                id: path.to_string_lossy().into_owned(),
                name: stem.to_owned(),
                detail: Some(dir.to_string_lossy().into_owned()),
                state: None,
            });
        }
    }
    finish(rows)
}
