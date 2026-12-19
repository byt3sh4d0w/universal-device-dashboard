//! Bounded, read-only telemetry for an authenticated remote viewer.
use crate::core::{Metric, MetricStatus, Network, Snapshot};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

const SCHEMA_VERSION: u8 = 1;
/// Maximum decoded JSON payload size, excluding the four-byte length prefix.
pub const MAX_FRAME_BYTES: usize = 16 * 1024;
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;
const MAX_TIMESTAMP_MS: u64 = 8_640_000_000_000_000;
const MAX_REMOTE_CORES: usize = 256;

/// Aggregate metrics only. Transport authentication supplies the peer identity.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteSnapshot {
    pub schema_version: u8,
    pub sequence: u64,
    pub sampled_at_ms: u64,
    pub cpu_percent: RemoteMetric<f64>,
    pub memory: RemoteMetric<RemoteMemory>,
    pub storage_used_percent: RemoteMetric<f64>,
    pub gpu_percent: RemoteMetric<f64>,
    pub uptime_seconds: RemoteMetric<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_per_core_percent: Option<RemoteMetric<Vec<f64>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network_receive_bytes_per_second: Option<RemoteMetric<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network_transmit_bytes_per_second: Option<RemoteMetric<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_percent: Option<RemoteMetric<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_temperature_celsius: Option<RemoteMetric<f64>>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteMetric<T> {
    pub status: RemoteStatus,
    pub value: Option<T>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteStatus {
    Ok,
    WarmingUp,
    Unavailable,
    Unsupported,
    PermissionDenied,
    Error,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteMemory {
    pub total_bytes: u64,
    pub used_bytes: u64,
}

impl RemoteSnapshot {
    /// Produce the original eight-field frame for legacy viewers.
    pub fn from_snapshot(snapshot: &Snapshot) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            sequence: snapshot.sequence,
            sampled_at_ms: snapshot.sampled_at_ms,
            cpu_percent: project(&snapshot.cpu, |cpu| {
                valid_percent(&cpu.usage_percent).then_some(cpu.usage_percent)
            }),
            memory: project(&snapshot.memory, |memory| {
                let memory = RemoteMemory {
                    total_bytes: memory.total_bytes,
                    used_bytes: memory.used_bytes,
                };
                valid_memory(&memory).then_some(memory)
            }),
            storage_used_percent: project(&snapshot.disks, |disks| {
                // Match the desktop's primary volume selection without transmitting its path.
                let disk = disks
                    .iter()
                    .filter(|disk| disk.total_bytes > 0 && disk.available_bytes <= disk.total_bytes)
                    .min_by(|left, right| left.mount_point.cmp(&right.mount_point))?;
                Some(
                    100.0 * (disk.total_bytes - disk.available_bytes) as f64
                        / disk.total_bytes as f64,
                )
            }),
            gpu_percent: project(&snapshot.gpu, |adapters| {
                adapters
                    .iter()
                    .filter_map(|adapter| adapter.usage_percent)
                    .filter(valid_percent)
                    .max_by(f64::total_cmp)
            }),
            uptime_seconds: project(&snapshot.uptime_seconds, |seconds| {
                (*seconds <= MAX_SAFE_INTEGER).then_some(*seconds)
            }),
            cpu_per_core_percent: None,
            network_receive_bytes_per_second: None,
            network_transmit_bytes_per_second: None,
            battery_percent: None,
            gpu_temperature_celsius: None,
        }
    }

    pub fn with_extended_metrics(snapshot: &Snapshot) -> Self {
        Self {
            cpu_per_core_percent: Some(project(&snapshot.cpu, |cpu| {
                let end = cpu.per_core_percent.len().min(MAX_REMOTE_CORES);
                let readings = &cpu.per_core_percent[..end];
                valid_core_percentages(readings).then(|| readings.to_vec())
            })),
            network_receive_bytes_per_second: Some(project(&snapshot.network, |interfaces| {
                total_rate(interfaces, |interface| interface.receive_bytes_per_second)
            })),
            network_transmit_bytes_per_second: Some(project(&snapshot.network, |interfaces| {
                total_rate(interfaces, |interface| interface.transmit_bytes_per_second)
            })),
            battery_percent: Some(RemoteMetric {
                status: RemoteStatus::Unsupported,
                value: None,
            }),
            gpu_temperature_celsius: Some(project(&snapshot.gpu, |adapters| {
                adapters
                    .iter()
                    .filter_map(|adapter| adapter.temperature_celsius)
                    .filter(valid_temperature)
                    .max_by(f64::total_cmp)
            })),
            ..Self::from_snapshot(snapshot)
        }
    }

    #[cfg(feature = "remote-pairing")]
    pub(crate) fn with_battery(mut self, reading: &Metric<f64>) -> Self {
        self.battery_percent = Some(project(reading, |percent| {
            valid_percent(percent).then_some(*percent)
        }));
        self
    }

    fn validate(&self) -> io::Result<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(invalid("unsupported remote telemetry schema"));
        }
        if !(1..=MAX_SAFE_INTEGER).contains(&self.sequence)
            || !(1..=MAX_TIMESTAMP_MS).contains(&self.sampled_at_ms)
            || !self.cpu_percent.valid(valid_percent)
            || !self.memory.valid(valid_memory)
            || !self.storage_used_percent.valid(valid_percent)
            || !self.gpu_percent.valid(valid_percent)
            || !self
                .uptime_seconds
                .valid(|seconds| *seconds <= MAX_SAFE_INTEGER)
            || !valid_optional(&self.cpu_per_core_percent, |values| {
                valid_core_percentages(values)
            })
            || !valid_optional(&self.network_receive_bytes_per_second, valid_rate)
            || !valid_optional(&self.network_transmit_bytes_per_second, valid_rate)
            || !valid_optional(&self.battery_percent, valid_percent)
            || !valid_optional(&self.gpu_temperature_celsius, valid_temperature)
        {
            return Err(invalid("invalid remote telemetry values"));
        }
        Ok(())
    }
}

impl<T> RemoteMetric<T> {
    fn valid(&self, value_valid: impl FnOnce(&T) -> bool) -> bool {
        match (&self.status, self.value.as_ref()) {
            (RemoteStatus::Ok, Some(value)) => value_valid(value),
            (RemoteStatus::Ok, None) | (_, Some(_)) => false,
            (_, None) => true,
        }
    }
}

fn project<T, U>(metric: &Metric<T>, extract: impl FnOnce(&T) -> Option<U>) -> RemoteMetric<U> {
    let value = if metric.status == MetricStatus::Ok {
        metric.value.as_ref().and_then(extract)
    } else {
        None
    };
    let status = match metric.status {
        MetricStatus::Ok if value.is_some() => RemoteStatus::Ok,
        MetricStatus::Ok | MetricStatus::Unavailable => RemoteStatus::Unavailable,
        MetricStatus::WarmingUp => RemoteStatus::WarmingUp,
        MetricStatus::Unsupported => RemoteStatus::Unsupported,
        MetricStatus::PermissionDenied => RemoteStatus::PermissionDenied,
        MetricStatus::Error => RemoteStatus::Error,
    };
    RemoteMetric { status, value }
}

fn valid_percent(value: &f64) -> bool {
    (0.0..=100.0).contains(value)
}

fn valid_optional<T>(
    metric: &Option<RemoteMetric<T>>,
    value_valid: impl FnOnce(&T) -> bool,
) -> bool {
    metric
        .as_ref()
        .is_none_or(|metric| metric.valid(value_valid))
}

fn valid_core_percentages(values: &[f64]) -> bool {
    (1..=MAX_REMOTE_CORES).contains(&values.len()) && values.iter().all(valid_percent)
}

fn valid_rate(rate: &f64) -> bool {
    rate.is_finite() && *rate >= 0.0
}

fn valid_temperature(celsius: &f64) -> bool {
    celsius.is_finite() && *celsius >= -273.15
}

fn total_rate(interfaces: &[Network], rate: impl Fn(&Network) -> Option<f64>) -> Option<f64> {
    // A missing interface reading would turn the aggregate into an unknown lower bound.
    let (first, remaining) = interfaces.split_first()?;
    let total = remaining
        .iter()
        .try_fold(rate(first).filter(valid_rate)?, |total, interface| {
            Some(total + rate(interface).filter(valid_rate)?)
        })?;
    valid_rate(&total).then_some(total)
}

fn valid_memory(memory: &RemoteMemory) -> bool {
    (1..=MAX_SAFE_INTEGER).contains(&memory.total_bytes) && memory.used_bytes <= memory.total_bytes
}

/// Write one versioned JSON snapshot with a big-endian length prefix and no delimiters.
pub fn write_snapshot(writer: &mut impl Write, snapshot: &RemoteSnapshot) -> io::Result<()> {
    snapshot.validate()?;
    let payload =
        serde_json::to_vec(snapshot).map_err(|_| invalid("could not encode telemetry"))?;
    if payload.len() > MAX_FRAME_BYTES {
        return Err(invalid("remote telemetry frame is too large"));
    }
    writer.write_all(&(payload.len() as u32).to_be_bytes())?;
    writer.write_all(&payload)
}

/// Read exactly one snapshot. The caller owns transport authentication and deadlines.
pub fn read_snapshot(reader: &mut impl Read) -> io::Result<RemoteSnapshot> {
    let mut header = [0; 4];
    reader.read_exact(&mut header)?;
    let size = u32::from_be_bytes(header) as usize;
    if !(1..=MAX_FRAME_BYTES).contains(&size) {
        return Err(invalid("remote telemetry frame length is invalid"));
    }
    let mut payload = vec![0; size];
    reader.read_exact(&mut payload)?;
    let snapshot: RemoteSnapshot = serde_json::from_slice(&payload)
        .map_err(|_| invalid("malformed remote telemetry frame"))?;
    snapshot.validate()?;
    Ok(snapshot)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{
        Connection, Cpu, Device, DeviceStatus, Disk, Gpu, Memory, NetworkDetails, Process,
    };
    use std::io::Cursor;

    fn local_snapshot() -> Snapshot {
        let disk = |mount_point: &str, available_bytes| Disk {
            id: mount_point.into(),
            name: "private-volume-name".into(),
            mount_point: mount_point.into(),
            file_system: "testfs".into(),
            total_bytes: 100,
            available_bytes,
        };
        Snapshot {
            schema_version: 1,
            sampled_at_ms: 1_000,
            sequence: 2,
            device: Device {
                id: "private-device-id".into(),
                name: "private-hostname".into(),
                os: "test".into(),
                platform: "test".into(),
                connection: Connection::Local,
                status: DeviceStatus::Online,
            },
            cpu: Metric::ok(Cpu {
                usage_percent: 0.0,
                logical_cores: 2,
                per_core_percent: vec![0.0; 2],
            }),
            memory: Metric::ok(Memory {
                total_bytes: 500,
                available_bytes: 200,
                used_bytes: 300,
                swap_total_bytes: None,
                swap_used_bytes: None,
            }),
            disks: Metric::ok(vec![
                disk("Z:/private-mount-z", 10),
                disk("A:/private-mount-a", 60),
            ]),
            network: Metric::missing(MetricStatus::WarmingUp, "warming up"),
            processes: Metric::ok(vec![Process {
                pid: 44321,
                start_time: 1_000,
                name: "private-process".into(),
                cpu_percent: Some(0.0),
                memory_bytes: Some(20),
                status: "running".into(),
                ppid: None,
                exe_path: None,
                user: None,
                thread_count: None,
                disk_read_bytes_per_sec: None,
                disk_write_bytes_per_sec: None,
                icon_key: None,
                is_foreground: None,
                is_protected: false,
            }]),
            uptime_seconds: Metric::ok(0),
            hardware: Metric::missing(MetricStatus::Unavailable, "private hardware reason"),
            gpu: Metric::missing(MetricStatus::PermissionDenied, "private GPU reason"),
            cpu_details: None,
            memory_details: None,
            storage_activity: None,
            network_details: Some(vec![NetworkDetails {
                name: "private-interface".into(),
                ipv4: vec!["192.0.2.123".into()],
                ..NetworkDetails::default()
            }]),
            power_watts: None,
            self_stats: None,
            capabilities: Vec::new(),
        }
    }

    fn adapter(usage_percent: Option<f64>, temperature_celsius: Option<f64>) -> Gpu {
        Gpu {
            id: "private-adapter-id".into(),
            name: "private-adapter-name".into(),
            usage_percent,
            dedicated_total_bytes: None,
            dedicated_used_bytes: None,
            shared_total_bytes: None,
            shared_used_bytes: None,
            engines: Vec::new(),
            driver_version: None,
            driver_date: None,
            directx_version: None,
            physical_location: None,
            temperature_celsius,
        }
    }

    fn interface(receive: Option<f64>, transmit: Option<f64>) -> Network {
        Network {
            name: "private-interface".into(),
            received_bytes: 150,
            transmitted_bytes: 200,
            receive_bytes_per_second: receive,
            transmit_bytes_per_second: transmit,
        }
    }

    #[test]
    fn frames_carry_values_and_availability_without_local_identity() {
        let projected = RemoteSnapshot::from_snapshot(&local_snapshot());
        let mut frames = Vec::new();
        write_snapshot(&mut frames, &projected).unwrap();
        let first_frame_end = frames.len();
        write_snapshot(&mut frames, &projected).unwrap();
        let json = std::str::from_utf8(&frames[4..first_frame_end]).unwrap();
        assert!(!json.contains("private"));
        assert!(!json.contains("44321"));
        assert!(!json.contains("192.0.2.123"));
        assert_eq!(projected.cpu_percent.value, Some(0.0));
        assert_eq!(projected.storage_used_percent.value, Some(40.0));
        assert_eq!(
            projected.memory.value,
            Some(RemoteMemory {
                total_bytes: 500,
                used_bytes: 300
            })
        );
        assert_eq!(projected.gpu_percent.status, RemoteStatus::PermissionDenied);
        assert_eq!(projected.gpu_percent.value, None);
        let properties = serde_json::from_str::<serde_json::Value>(json).unwrap();
        assert_eq!(properties.as_object().unwrap().len(), 8);
        let mut reader = Cursor::new(frames);
        assert_eq!(read_snapshot(&mut reader).unwrap(), projected);
        assert_eq!(read_snapshot(&mut reader).unwrap(), projected);
    }

    #[test]
    fn selects_busiest_reported_gpu_and_keeps_missing_subreadings_unavailable() {
        let mut local = local_snapshot();
        local.gpu = Metric::ok(vec![
            adapter(Some(5.0), None),
            adapter(None, None),
            adapter(Some(9.0), None),
        ]);
        assert_eq!(
            RemoteSnapshot::from_snapshot(&local).gpu_percent.value,
            Some(9.0)
        );
        local.gpu = Metric::ok(vec![adapter(None, None)]);
        local.disks = Metric::ok(Vec::new());
        local.cpu = Metric::missing(MetricStatus::WarmingUp, "test warm-up");
        let projected = RemoteSnapshot::from_snapshot(&local);
        assert_eq!(projected.cpu_percent.status, RemoteStatus::WarmingUp);
        assert_eq!(projected.gpu_percent.status, RemoteStatus::Unavailable);
        assert_eq!(
            projected.storage_used_percent.status,
            RemoteStatus::Unavailable
        );
    }

    #[test]
    fn extended_frame_carries_only_bounded_measurements() {
        let mut local = local_snapshot();
        let cpu = local.cpu.value.as_mut().unwrap();
        cpu.per_core_percent = (0..MAX_REMOTE_CORES + 1)
            .map(|index| (index % 101) as f64)
            .collect();
        cpu.logical_cores = cpu.per_core_percent.len();
        local.gpu = Metric::ok(vec![
            adapter(Some(5.0), Some(65.0)),
            adapter(None, Some(68.5)),
            adapter(None, None),
        ]);
        local.network = Metric::ok(vec![
            interface(Some(5.25), Some(0.0)),
            interface(Some(4.5), Some(0.0)),
        ]);
        let projected = RemoteSnapshot::with_extended_metrics(&local);
        let mut frame = Vec::new();
        write_snapshot(&mut frame, &projected).unwrap();
        let json = std::str::from_utf8(&frame[4..]).unwrap();
        assert!(!json.contains("private"));
        assert!(!json.contains("192.0.2.123"));
        assert!(!json.contains("44321"));
        assert_eq!(read_snapshot(&mut frame.as_slice()).unwrap(), projected);
        let cores = projected.cpu_per_core_percent.unwrap();
        assert_eq!(cores.status, RemoteStatus::Ok);
        assert_eq!(
            cores.value.unwrap(),
            local.cpu.value.unwrap().per_core_percent[..MAX_REMOTE_CORES]
        );
        assert_eq!(
            projected.network_receive_bytes_per_second.unwrap().value,
            Some(9.75)
        );
        assert_eq!(
            projected.network_transmit_bytes_per_second.unwrap().value,
            Some(0.0)
        );
        assert_eq!(projected.gpu_temperature_celsius.unwrap().value, Some(68.5));
        let battery = projected.battery_percent.unwrap();
        assert_eq!(battery.status, RemoteStatus::Unsupported);
        assert_eq!(battery.value, None);
    }

    #[test]
    fn extended_frame_keeps_missing_rates_and_sensor_states() {
        let mut local = local_snapshot();
        local.cpu = Metric::missing(MetricStatus::WarmingUp, "private CPU reason");
        local.gpu = Metric::ok(vec![adapter(None, None)]);
        local.network = Metric::ok(vec![
            interface(None, Some(2.0)),
            interface(Some(10.0), Some(3.0)),
        ]);
        let projected = RemoteSnapshot::with_extended_metrics(&local);
        let receive = projected.network_receive_bytes_per_second.unwrap();
        assert_eq!(receive.status, RemoteStatus::Unavailable);
        assert_eq!(receive.value, None);
        assert_eq!(
            projected.network_transmit_bytes_per_second.unwrap().value,
            Some(5.0)
        );
        assert_eq!(
            projected.cpu_per_core_percent.unwrap().status,
            RemoteStatus::WarmingUp
        );
        assert_eq!(
            projected.gpu_temperature_celsius.unwrap().status,
            RemoteStatus::Unavailable
        );

        local.network = Metric::missing(MetricStatus::PermissionDenied, "private network reason");
        let projected = RemoteSnapshot::with_extended_metrics(&local);
        assert_eq!(
            projected.network_receive_bytes_per_second.unwrap().status,
            RemoteStatus::PermissionDenied
        );
        assert_eq!(
            projected.network_transmit_bytes_per_second.unwrap().status,
            RemoteStatus::PermissionDenied
        );
    }

    #[test]
    fn rejects_invalid_lengths_before_reading_a_payload() {
        for length in [0, MAX_FRAME_BYTES as u32 + 1, u32::MAX] {
            let error = read_snapshot(&mut length.to_be_bytes().as_slice()).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        }
        assert_eq!(
            read_snapshot(&mut [0, 0, 0, 4, b'{'].as_slice())
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn validates_versions_and_measurements_on_both_sides() {
        let mut projected = RemoteSnapshot::from_snapshot(&local_snapshot());
        projected.cpu_percent.value = Some(f64::NAN);
        assert!(write_snapshot(&mut Vec::new(), &projected).is_err());

        let valid = serde_json::to_value(RemoteSnapshot::from_snapshot(&local_snapshot())).unwrap();
        for (field, corrupt) in [
            ("schemaVersion", serde_json::json!(2)),
            ("sequence", serde_json::json!(0)),
            ("sampledAtMs", serde_json::json!(MAX_TIMESTAMP_MS + 1)),
            (
                "cpuPercent",
                serde_json::json!({"status":"ok", "value":101}),
            ),
            (
                "gpuPercent",
                serde_json::json!({"status":"unsupported", "value":0}),
            ),
            (
                "memory",
                serde_json::json!({"status":"ok", "value":{"usedBytes":3,"totalBytes":2}}),
            ),
            (
                "uptimeSeconds",
                serde_json::json!({"status":"ok", "value":MAX_SAFE_INTEGER + 1}),
            ),
            (
                "cpuPerCorePercent",
                serde_json::json!({"status":"ok", "value":vec![0; MAX_REMOTE_CORES + 1]}),
            ),
            (
                "cpuPerCorePercent",
                serde_json::json!({"status":"ok", "value":[-1]}),
            ),
            (
                "networkReceiveBytesPerSecond",
                serde_json::json!({"status":"ok", "value":-1}),
            ),
            (
                "networkTransmitBytesPerSecond",
                serde_json::json!({"status":"ok", "value":null}),
            ),
            (
                "batteryPercent",
                serde_json::json!({"status":"ok", "value":101}),
            ),
            (
                "gpuTemperatureCelsius",
                serde_json::json!({"status":"ok", "value":-274}),
            ),
            ("processes", serde_json::json!([])),
        ] {
            let mut message = valid.clone();
            message[field] = corrupt;
            let payload = serde_json::to_vec(&message).unwrap();
            let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
            frame.extend(payload);
            assert_eq!(
                read_snapshot(&mut frame.as_slice()).unwrap_err().kind(),
                io::ErrorKind::InvalidData,
                "{field}"
            );
        }
    }
}
