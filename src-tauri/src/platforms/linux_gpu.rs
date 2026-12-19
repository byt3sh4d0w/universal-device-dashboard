use crate::core::{Gpu, GpuEngine, Metric, MetricStatus};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

#[derive(Default)]
pub(super) struct LinuxGpuSampler {
    prev_rc6: HashMap<String, (Instant, u64)>,
}

impl LinuxGpuSampler {
    pub(super) fn collect(&mut self) -> Metric<Vec<Gpu>> {
        let Ok(entries) = fs::read_dir("/sys/class/drm") else {
            self.prev_rc6.clear();
            return Metric::missing(
                MetricStatus::Unsupported,
                "Linux DRM GPU sysfs interface is unavailable",
            );
        };
        let mut cards: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().and_then(|n| n.to_str()).is_some_and(|name| {
                    name.starts_with("card")
                        && name.len() > 4
                        && name[4..].bytes().all(|b| b.is_ascii_digit())
                })
            })
            .collect();
        cards.sort();

        let now = Instant::now();
        let mut gpus = Vec::new();
        for card in cards {
            if let Some(gpu) = self.read_drm_card(&card, now) {
                gpus.push(gpu);
            }
        }
        if gpus.is_empty() {
            Metric::missing(
                MetricStatus::Unsupported,
                "No supported Linux DRM graphics adapter was discovered",
            )
        } else {
            Metric::ok(gpus)
        }
    }

    fn read_drm_card(&mut self, card: &Path, now: Instant) -> Option<Gpu> {
        let device = card.join("device");
        if !device.exists() {
            return None;
        }
        let id = card
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("card0")
            .to_owned();
        let vendor_hex = read_trimmed(&device.join("vendor")).unwrap_or_default();
        let device_hex = read_trimmed(&device.join("device")).unwrap_or_default();
        let uevent = fs::read_to_string(device.join("uevent")).unwrap_or_default();
        let driver = uevent
            .lines()
            .find_map(|l| l.strip_prefix("DRIVER="))
            .map(str::to_owned);
        let pci_slot = uevent
            .lines()
            .find_map(|l| l.strip_prefix("PCI_SLOT_NAME="))
            .map(str::to_owned);

        let vendor_name = match vendor_hex.as_str() {
            "0x8086" => "Intel",
            "0x1002" => "AMD",
            "0x10de" => "NVIDIA",
            _ => "DRM",
        };
        let pci_name = lookup_pci_device_name(&vendor_hex, &device_hex);
        let label = read_trimmed(&device.join("label"))
            .filter(|l| !l.eq_ignore_ascii_case("Onboard - Video"));
        let name = match (pci_name, label, driver.as_deref()) {
            (Some(pci), _, _) => format!("{vendor_name} {pci}"),
            (None, Some(l), _) => l,
            (None, None, Some(drv)) if !device_hex.is_empty() => {
                format!("{vendor_name} Graphics ({drv} {device_hex})")
            }
            _ => format!("{vendor_name} Graphics"),
        };

        let mut usage_percent = read_trimmed(&device.join("gpu_busy_percent"))
            .and_then(|s| s.parse::<f64>().ok())
            .map(|v| v.clamp(0.0, 100.0));

        let mut engines = Vec::new();
        // Intel i915 exposes RC6 deep-sleep residency (ms) without root.
        // Active GT utilization = 100 * (elapsed_ms - delta_rc6_ms) / elapsed_ms.
        // Note: RC6 residency is a GT-wide C-state estimate, not per-engine PMU busy ticks.
        if usage_percent.is_none()
            && read_trimmed(&card.join("gt/gt0/rc6_enable")).as_deref() == Some("1")
            && let Some(rc6_ms) = read_trimmed(&card.join("gt/gt0/rc6_residency_ms"))
                .and_then(|s| s.parse::<u64>().ok())
        {
            if let Some((prev_at, prev_rc6_ms)) = self.prev_rc6.get(&id).copied() {
                let elapsed_ms = now.duration_since(prev_at).as_secs_f64() * 1000.0;
                if elapsed_ms >= 50.0
                    && let Some(idle_ms) = rc6_ms.checked_sub(prev_rc6_ms)
                {
                    let active_ms = (elapsed_ms - idle_ms as f64).max(0.0);
                    let est = (active_ms / elapsed_ms * 100.0).clamp(0.0, 100.0);
                    usage_percent = Some(est);
                    engines.push(GpuEngine {
                        name: "GT Active (RC6 estimate)".to_owned(),
                        usage_percent: est,
                    });
                }
            }
            self.prev_rc6.insert(id.clone(), (now, rc6_ms));
        }

        let dedicated_total_bytes =
            read_trimmed(&device.join("mem_info_vram_total")).and_then(|s| s.parse::<u64>().ok());
        let dedicated_used_bytes =
            read_trimmed(&device.join("mem_info_vram_used")).and_then(|s| s.parse::<u64>().ok());

        let cur_freq = read_trimmed(&card.join("gt/gt0/rps_act_freq_mhz"))
            .or_else(|| read_trimmed(&card.join("gt_act_freq_mhz")))
            .or_else(|| read_trimmed(&card.join("gt_cur_freq_mhz")))
            .and_then(|s| s.parse::<f64>().ok());
        let max_freq = read_trimmed(&card.join("gt_max_freq_mhz"))
            .or_else(|| read_trimmed(&card.join("gt/gt0/rps_max_freq_mhz")))
            .and_then(|s| s.parse::<f64>().ok());
        if let (Some(cur), Some(max)) = (cur_freq, max_freq)
            && max > 0.0
        {
            engines.push(GpuEngine {
                name: format!("GT Clock ({cur:.0}/{max:.0} MHz)"),
                usage_percent: (cur / max * 100.0).clamp(0.0, 100.0),
            });
        }

        let temperature_celsius = read_hwmon_temp(&device.join("hwmon"));

        Some(Gpu {
            id,
            name,
            usage_percent,
            dedicated_total_bytes,
            dedicated_used_bytes,
            shared_total_bytes: None,
            shared_used_bytes: None,
            engines,
            driver_version: driver,
            driver_date: None,
            directx_version: None,
            physical_location: pci_slot,
            temperature_celsius,
        })
    }
}

fn lookup_pci_device_name(vendor_hex: &str, device_hex: &str) -> Option<String> {
    let v = vendor_hex.strip_prefix("0x")?.to_ascii_lowercase();
    let d = device_hex.strip_prefix("0x")?.to_ascii_lowercase();
    if v.len() != 4 || d.len() != 4 {
        return None;
    }
    static PCI_IDS: OnceLock<Option<String>> = OnceLock::new();
    let content = PCI_IDS
        .get_or_init(|| {
            ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids"]
                .into_iter()
                .find_map(|p| fs::read_to_string(p).ok())
        })
        .as_deref()?;

    let mut in_vendor = false;
    for line in content.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !line.starts_with('\t') {
            in_vendor = line
                .get(..4)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(&v));
            continue;
        }
        if in_vendor && !line.starts_with("\t\t") {
            let trimmed = line.trim_start_matches('\t');
            if trimmed
                .get(..4)
                .is_some_and(|id| id.eq_ignore_ascii_case(&d))
            {
                return Some(trimmed[4..].trim().to_owned());
            }
        }
    }
    None
}

fn read_hwmon_temp(hwmon_dir: &Path) -> Option<f64> {
    let entries = fs::read_dir(hwmon_dir).ok()?;
    for entry in entries.flatten() {
        let temp_path = entry.path().join("temp1_input");
        if let Some(raw) = read_trimmed(&temp_path)
            && let Ok(millideg) = raw.parse::<f64>()
        {
            return Some(millideg / 1000.0);
        }
    }
    None
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    #[test]
    fn rc6_delta_calculates_active_percentage() {
        let elapsed_ms = 1000.0_f64;
        let idle_ms = 750_u64;
        let active_ms = (elapsed_ms - idle_ms as f64).max(0.0);
        let pct = (active_ms / elapsed_ms * 100.0).clamp(0.0, 100.0);
        assert!((pct - 25.0).abs() < 0.01);
    }
}
