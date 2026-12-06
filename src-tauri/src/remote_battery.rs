//! System battery charge for the read-only remote snapshot.
use crate::core::{Metric, MetricStatus};

#[cfg(target_os = "windows")]
pub(crate) fn sample() -> Metric<f64> {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: The read-only Win32 query receives a writable, aligned output record
    // that lives for the duration of the call.
    match unsafe { GetSystemPowerStatus(&mut power) } {
        Ok(()) => windows_charge(power.BatteryFlag, power.BatteryLifePercent),
        Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => Metric::missing(
            MetricStatus::PermissionDenied,
            "Windows denied access to system battery charge",
        ),
        Err(_) => Metric::missing(MetricStatus::Error, "Windows power status query failed"),
    }
}

#[cfg(any(target_os = "windows", test))]
fn windows_charge(flags: u8, percent: u8) -> Metric<f64> {
    // In SYSTEM_POWER_STATUS, the unknown flag covers every bit, including no battery.
    const UNKNOWN: u8 = 255;
    const NO_SYSTEM_BATTERY: u8 = 128;
    if flags != UNKNOWN && flags & NO_SYSTEM_BATTERY != 0 {
        return Metric::missing(MetricStatus::Unsupported, "No system battery is installed");
    }
    match percent {
        0..=100 => Metric::ok(f64::from(percent)),
        UNKNOWN => Metric::missing(
            MetricStatus::Unavailable,
            "Windows did not report system battery charge",
        ),
        _ => Metric::missing(
            MetricStatus::Error,
            "Windows reported an invalid battery percentage",
        ),
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn sample() -> Metric<f64> {
    linux::sample_at(std::path::Path::new("/sys/class/power_supply"))
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub(crate) fn sample() -> Metric<f64> {
    Metric::missing(
        MetricStatus::Unsupported,
        "System battery charge is currently available on Windows and Linux",
    )
}

#[cfg(any(target_os = "linux", test))]
mod linux {
    use super::{Metric, MetricStatus};
    use std::fs::{self, File};
    use std::io::{self, Read};
    use std::path::{Path, PathBuf};

    const SUPPLY_LIMIT: usize = 128;
    const ATTRIBUTE_LIMIT: u64 = 64;

    enum Batteries {
        None,
        Single(PathBuf),
        Multiple,
    }

    pub(super) fn sample_at(root: &Path) -> Metric<f64> {
        match discover(root) {
            Ok(Batteries::None) => {
                Metric::missing(MetricStatus::Unsupported, "No system battery is installed")
            }
            Ok(Batteries::Single(battery)) => match read_attribute(&battery.join("capacity"))
                .and_then(|reading| parse_capacity(&reading))
            {
                Ok(percent) => Metric::ok(percent),
                Err(error) => read_error(error, "Linux battery capacity could not be read"),
            },
            Ok(Batteries::Multiple) => Metric::missing(
                MetricStatus::Unavailable,
                "Linux exposes per-battery percentages without a system-wide value",
            ),
            Err(error) => read_error(error, "Linux system battery discovery failed"),
        }
    }

    fn discover(root: &Path) -> io::Result<Batteries> {
        let mut battery = Batteries::None;
        for (index, entry) in fs::read_dir(root)?.enumerate() {
            if index == SUPPLY_LIMIT {
                return Err(io::Error::from(io::ErrorKind::InvalidData));
            }
            let entry = entry?;
            let path = entry.path();
            if read_attribute(&path.join("type"))? != "Battery" {
                continue;
            }
            // Older drivers may omit scope. Restrict the fallback to conventional BAT names
            // so a keyboard or other peripheral battery cannot stand in for the host.
            let scope = optional_attribute(&path.join("scope"))?;
            let is_system = match scope.as_deref() {
                Some("System") => true,
                None | Some("Unknown") => entry.file_name().as_encoded_bytes().starts_with(b"BAT"),
                _ => false,
            };
            if !is_system {
                continue;
            }
            match optional_attribute(&path.join("present"))?.as_deref() {
                Some("0") => continue,
                None | Some("1") => {}
                _ => return Err(io::Error::from(io::ErrorKind::InvalidData)),
            }
            if matches!(battery, Batteries::Single(_)) {
                return Ok(Batteries::Multiple);
            }
            battery = Batteries::Single(path);
        }
        Ok(battery)
    }

    fn read_attribute(path: &Path) -> io::Result<String> {
        let mut text = String::new();
        File::open(path)?
            .take(ATTRIBUTE_LIMIT + 1)
            .read_to_string(&mut text)?;
        if text.len() as u64 > ATTRIBUTE_LIMIT {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        }
        Ok(text.trim().to_owned())
    }

    fn optional_attribute(path: &Path) -> io::Result<Option<String>> {
        match read_attribute(path) {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn parse_capacity(text: &str) -> io::Result<f64> {
        match text.trim().parse::<u8>() {
            Ok(percent @ 0..=100) => Ok(f64::from(percent)),
            _ => Err(io::Error::from(io::ErrorKind::InvalidData)),
        }
    }

    fn read_error(error: io::Error, reason: &'static str) -> Metric<f64> {
        let status = match error.kind() {
            io::ErrorKind::NotFound => MetricStatus::Unavailable,
            io::ErrorKind::PermissionDenied => MetricStatus::PermissionDenied,
            #[cfg(target_os = "linux")]
            _ if matches!(error.raw_os_error(), Some(libc::ENODATA | libc::ENODEV)) => {
                MetricStatus::Unavailable
            }
            _ => MetricStatus::Error,
        };
        Metric::missing(status, reason)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::{SystemTime, UNIX_EPOCH};

        struct Fixture(PathBuf);

        impl Fixture {
            fn new() -> Self {
                let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
                let root = std::env::temp_dir().join(format!(
                    "udd-battery-{}-{}",
                    std::process::id(),
                    timestamp.as_nanos()
                ));
                fs::create_dir(&root).unwrap();
                Self(root)
            }

            fn battery(&self, name: &str, attributes: &[(&str, &str)]) -> PathBuf {
                let path = self.0.join(name);
                fs::create_dir(&path).unwrap();
                fs::write(path.join("type"), "Battery\n").unwrap();
                for (attribute, value) in attributes {
                    fs::write(path.join(attribute), value).unwrap();
                }
                path
            }
        }

        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        #[test]
        fn capacity_matches_kernel_percentage_and_rejects_invalid_values() {
            assert_eq!(parse_capacity("0\n").unwrap(), 0.0);
            assert_eq!(parse_capacity("100\n").unwrap(), 100.0);
            for invalid in ["", "-1", "101", "255", "44.5", "44%", "44\n45"] {
                assert!(parse_capacity(invalid).is_err(), "{invalid:?}");
            }
        }

        #[test]
        fn samples_only_a_single_present_system_battery() {
            let fixture = Fixture::new();
            fixture.battery("BAT-accessory", &[("scope", "Device"), ("capacity", "99")]);
            fixture.battery("BAT1", &[("scope", "System"), ("present", "0")]);
            assert_eq!(sample_at(&fixture.0).status, MetricStatus::Unsupported);

            let host = fixture.battery("BAT0", &[]);
            assert_eq!(sample_at(&fixture.0).status, MetricStatus::Unavailable);
            fs::write(host.join("capacity"), "256\n").unwrap();
            assert_eq!(sample_at(&fixture.0).status, MetricStatus::Error);
            fs::write(host.join("capacity"), "54\n").unwrap();
            assert_eq!(sample_at(&fixture.0).value, Some(54.0));

            fixture.battery("InternalCell", &[("scope", "System"), ("capacity", "88")]);
            assert_eq!(sample_at(&fixture.0).status, MetricStatus::Unavailable);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_distinguishes_zero_unknown_missing_and_invalid_charge() {
        assert_eq!(windows_charge(4, 0).value, Some(0.0));
        assert_eq!(windows_charge(8, 100).value, Some(100.0));
        assert_eq!(windows_charge(255, 65).value, Some(65.0));
        assert_eq!(windows_charge(255, 255).status, MetricStatus::Unavailable);
        assert_eq!(windows_charge(128, 255).status, MetricStatus::Unsupported);
        assert_eq!(windows_charge(0, 101).status, MetricStatus::Error);
    }
}
