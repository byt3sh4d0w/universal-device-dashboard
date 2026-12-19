use std::collections::{HashMap, VecDeque};
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_CACHED_ICONS: usize = 256;
#[cfg(target_os = "linux")]
const MAX_ICON_BYTES: usize = 128 * 1024;

#[derive(Default)]
pub struct IconCache {
    entries: HashMap<String, Option<String>>,
    order: VecDeque<String>,
}

impl IconCache {
    pub fn get_or_resolve(&mut self, keys: &[String]) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for raw_key in keys.iter().take(64) {
            let Some(key) = sanitize_icon_key(raw_key) else {
                continue;
            };
            if let Some(cached) = self.entries.get(&key) {
                if let Some(url) = cached {
                    out.insert(raw_key.clone(), url.clone());
                }
                continue;
            }
            let resolved = resolve_icon(&key);
            if self.entries.len() >= MAX_CACHED_ICONS
                && let Some(oldest) = self.order.pop_front()
            {
                self.entries.remove(&oldest);
            }
            self.order.push_back(key.clone());
            if let Some(ref url) = resolved {
                out.insert(raw_key.clone(), url.clone());
            }
            self.entries.insert(key, resolved);
        }
        out
    }
}

pub fn shared_icon_cache() -> &'static Mutex<IconCache> {
    static CACHE: OnceLock<Mutex<IconCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(IconCache::default()))
}

pub fn sanitize_icon_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return None;
    }
    if trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
        && !trimmed.contains("..")
    {
        Some(trimmed)
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn desktop_icon_index() -> &'static HashMap<String, String> {
    static INDEX: OnceLock<HashMap<String, String>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = HashMap::new();
        let mut dirs = vec![
            PathBuf::from("/usr/share/applications"),
            PathBuf::from("/usr/local/share/applications"),
            PathBuf::from("/var/lib/flatpak/exports/share/applications"),
            PathBuf::from("/var/lib/snapd/desktop/applications"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            dirs.push(home.join(".local/share/applications"));
            dirs.push(home.join(".local/share/flatpak/exports/share/applications"));
        }
        for dir in dirs {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(content) = fs::read_to_string(&path) else {
                    continue;
                };
                if let Some((keys, icon)) = parse_desktop_icon(&path, &content) {
                    for k in keys {
                        map.entry(k).or_insert_with(|| icon.clone());
                    }
                }
            }
        }
        map
    })
}

#[cfg(target_os = "linux")]
fn parse_desktop_icon(path: &Path, content: &str) -> Option<(Vec<String>, String)> {
    let mut in_entry = false;
    let mut icon: Option<String> = None;
    let mut exec_bin: Option<String> = None;
    let mut wm_class: Option<String> = None;
    let mut app_name: Option<String> = None;
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(val) = line.strip_prefix("Icon=") {
            let v = val.trim();
            if !v.is_empty() {
                icon = Some(v.to_owned());
            }
        } else if let Some(val) = line.strip_prefix("Name=") {
            if app_name.is_none() && !val.trim().is_empty() {
                app_name = Some(val.trim().to_ascii_lowercase());
            }
        } else if let Some(val) = line.strip_prefix("Exec=") {
            let mut parts = val.split_whitespace();
            let first = parts
                .next()
                .map(|s| s.trim_matches('"'))
                .and_then(|s| Path::new(s).file_stem())
                .and_then(|s| s.to_str())
                .map(str::to_ascii_lowercase);
            if let Some(bin) = first {
                if bin == "flatpak" {
                    // Extract app ID from `flatpak run [--flags] <app.id>`
                    let app_id = parts
                        .skip_while(|p| *p != "run")
                        .skip(1)
                        .find(|p| !p.starts_with('-') && p.contains('.'));
                    if let Some(id) = app_id {
                        exec_bin = Some(id.to_ascii_lowercase());
                    }
                } else if !bin.is_empty() && bin != "env" {
                    exec_bin = Some(bin);
                }
            }
        } else if let Some(val) = line.strip_prefix("StartupWMClass=") {
            let v = val.trim().to_ascii_lowercase();
            if !v.is_empty() {
                wm_class = Some(v);
            }
        }
    }
    let icon = icon?;
    let mut keys = Vec::new();
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        keys.push(stem.to_ascii_lowercase());
    }
    if let Some(bin) = exec_bin {
        keys.push(bin);
    }
    if let Some(wm) = wm_class {
        keys.push(wm);
    }
    if let Some(name) = app_name {
        keys.push(name);
    }
    (!keys.is_empty()).then_some((keys, icon))
}

#[cfg(target_os = "linux")]
fn resolve_icon(key: &str) -> Option<String> {
    let idx = desktop_icon_index();
    let trimmed = key
        .trim_end_matches(".bin")
        .trim_end_matches("-bin")
        .trim_end_matches(".exe");
    let icon_name = idx
        .get(key)
        .or_else(|| idx.get(trimmed))
        .map(String::as_str)
        .unwrap_or(trimmed);
    let path = find_icon_file(icon_name)?;
    encode_icon_data_url(&path)
}

#[cfg(target_os = "linux")]
fn find_icon_file(icon_name: &str) -> Option<PathBuf> {
    let as_path = Path::new(icon_name);
    if as_path.is_absolute() && as_path.is_file() {
        return Some(as_path.to_path_buf());
    }
    let mut search_dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        for size in ["48x48", "64x64", "32x32", "scalable"] {
            search_dirs.push(home.join(format!(".local/share/icons/hicolor/{size}/apps")));
            search_dirs.push(home.join(format!(".local/share/icons/Papirus/{size}/apps")));
            search_dirs.push(home.join(format!(
                ".local/share/flatpak/exports/share/icons/hicolor/{size}/apps"
            )));
        }
        search_dirs.push(home.join(".icons"));
    }
    for base in [
        "/usr/share/icons/hicolor",
        "/usr/share/icons/Papirus",
        "/usr/share/icons/Adwaita",
        "/usr/share/icons/breeze",
        "/var/lib/flatpak/exports/share/icons/hicolor",
        "/var/lib/snapd/desktop/icons/hicolor",
    ] {
        for size in ["48x48", "64x64", "32x32", "128x128", "256x256", "scalable"] {
            search_dirs.push(PathBuf::from(base).join(size).join("apps"));
        }
    }
    search_dirs.push(PathBuf::from("/usr/share/pixmaps"));

    for dir in search_dirs {
        for ext in ["png", "svg"] {
            let candidate = dir.join(format!("{icon_name}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn encode_icon_data_url(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() as usize > MAX_ICON_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let mime = match path.extension().and_then(|e| e.to_str()) {
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        _ => return None,
    };
    Some(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

#[cfg(not(target_os = "linux"))]
fn resolve_icon(_key: &str) -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_icon_keys_against_path_traversal() {
        assert_eq!(sanitize_icon_key("Firefox"), Some("firefox".into()));
        assert_eq!(
            sanitize_icon_key("org.gnome.Terminal"),
            Some("org.gnome.terminal".into())
        );
        assert_eq!(sanitize_icon_key("../etc/passwd"), None);
        assert_eq!(sanitize_icon_key("/usr/bin/bash"), None);
        assert_eq!(sanitize_icon_key(""), None);
    }

    #[test]
    fn icon_cache_is_bounded() {
        let mut cache = IconCache::default();
        let keys: Vec<String> = (0..(MAX_CACHED_ICONS + 20))
            .map(|i| format!("nonexistent-app-{i}"))
            .collect();
        let _ = cache.get_or_resolve(&keys);
        assert!(cache.entries.len() <= MAX_CACHED_ICONS);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn parses_flatpak_exec_app_id_for_desktop_icon() {
        let desktop = "[Desktop Entry]\nName=Sample App\nExec=flatpak run --branch=stable org.example.SampleApp\nIcon=org.example.SampleApp\n";
        let (keys, icon) =
            parse_desktop_icon(Path::new("/tmp/org.example.SampleApp.desktop"), desktop).unwrap();
        assert_eq!(icon, "org.example.SampleApp");
        assert!(keys.contains(&"org.example.sampleapp".to_owned()));
        assert!(keys.contains(&"sample app".to_owned()));
    }
}
