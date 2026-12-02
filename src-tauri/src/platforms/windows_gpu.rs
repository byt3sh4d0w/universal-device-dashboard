use crate::core::{Gpu, GpuEngine, Metric, MetricStatus};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_Interface_PropertyW, CM_LOCATE_DEVNODE_NORMAL,
    CM_Locate_DevNodeW, CR_SUCCESS,
};
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_ADAPTER_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_ADAPTER_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DisplayConfigGetDeviceInfo,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_DriverDate, DEVPKEY_Device_DriverVersion, DEVPKEY_Device_InstanceId,
    DEVPKEY_Device_LocationInfo, DEVPROP_TYPE_FILETIME, DEVPROP_TYPE_STRING, DEVPROPTYPE,
};
use windows::Win32::Foundation::{DEVPROPKEY, FILETIME, LUID, SYSTEMTIME};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND, IDXGIAdapter1,
    IDXGIDevice, IDXGIFactory1,
};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT, PDH_FMT_COUNTERVALUE,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_FMT_LARGE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::Time::FileTimeToSystemTime;
use windows::core::{Interface, PCWSTR, w};

const DISCOVERY_INTERVAL: Duration = Duration::from_secs(30);
const MAX_COUNTER_BUFFER_BYTES: usize = 4 * 1024 * 1024;
const MAX_ADAPTERS: u32 = 64;
// These Win32 SDK flags are not currently exported by the windows crate's PDH binding.
const PDH_FMT_NOSCALE: u32 = 0x0000_1000;
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;

#[derive(Default)]
pub(crate) struct GpuSampler {
    adapters: Option<Vec<(AdapterLuid, Gpu)>>,
    last_discovery: Option<Instant>,
    query: Option<GpuQuery>,
}

impl GpuSampler {
    pub(crate) fn collect(&mut self) -> Metric<Vec<Gpu>> {
        let now = Instant::now();
        if self
            .last_discovery
            .is_none_or(|previous| now.duration_since(previous) >= DISCOVERY_INTERVAL)
        {
            self.last_discovery = Some(now);
            self.adapters = discover_adapters();
            if self.query.is_none() && self.adapters.as_ref().is_some_and(|rows| !rows.is_empty()) {
                self.query = GpuQuery::open();
            }
        }

        let Some(adapters) = self.adapters.as_ref().filter(|rows| !rows.is_empty()) else {
            return Metric::missing(
                MetricStatus::Unavailable,
                "Windows reported no hardware GPU",
            );
        };

        let mut readings = self
            .query
            .as_mut()
            .map(GpuQuery::sample)
            .unwrap_or_default();
        let gpus = adapters
            .iter()
            .map(|(id, gpu)| Gpu {
                usage_percent: readings.usage.get(id).copied(),
                dedicated_used_bytes: readings.dedicated.get(id).copied(),
                shared_used_bytes: readings.shared.get(id).copied(),
                engines: readings.engines.remove(id).unwrap_or_default(),
                ..gpu.clone()
            })
            .collect();
        Metric::ok(gpus)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct AdapterLuid(u32, u32);

fn discover_adapters() -> Option<Vec<(AdapterLuid, Gpu)>> {
    // SAFETY: The binding requests the IID of IDXGIFactory1 and owns the returned COM reference.
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
    let mut adapters = Vec::new();
    for index in 0..MAX_ADAPTERS {
        // SAFETY: The factory is live and the binding owns any returned adapter reference.
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(adapter) => adapter,
            Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(_) => return None,
        };
        // SAFETY: The adapter remains live for the duration of the call.
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let name_len = desc
            .Description
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..name_len])
            .trim()
            .to_owned();
        let luid = AdapterLuid(desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart);
        if name.is_empty() || adapters.iter().any(|(id, _)| *id == luid) {
            continue;
        }
        let device_node = adapter_device_node(desc.AdapterLuid);
        adapters.push((
            luid,
            Gpu {
                id: format!("dxgi-{:08x}-{:08x}", luid.0, luid.1),
                name,
                usage_percent: None,
                dedicated_total_bytes: Some(desc.DedicatedVideoMemory as u64),
                dedicated_used_bytes: None,
                shared_total_bytes: Some(desc.SharedSystemMemory as u64),
                shared_used_bytes: None,
                engines: Vec::new(),
                driver_version: device_node
                    .and_then(|node| device_string(node, &DEVPKEY_Device_DriverVersion))
                    .or_else(|| driver_version(&adapter)),
                driver_date: device_node.and_then(device_driver_date),
                directx_version: None,
                physical_location: device_node
                    .and_then(|node| device_string(node, &DEVPKEY_Device_LocationInfo)),
                temperature_celsius: None,
            },
        ));
    }
    Some(adapters)
}

fn adapter_device_node(luid: LUID) -> Option<u32> {
    let mut adapter = DISPLAYCONFIG_ADAPTER_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADAPTER_NAME,
            size: size_of::<DISPLAYCONFIG_ADAPTER_NAME>() as u32,
            adapterId: luid,
            id: 0,
        },
        ..Default::default()
    };
    // SAFETY: The header is the first member of a writable, correctly sized adapter packet.
    if unsafe { DisplayConfigGetDeviceInfo(&mut adapter.header) } != 0
        || !adapter.adapterDevicePath.contains(&0)
    {
        return None;
    }
    let mut instance_id = [0u16; 512];
    let mut size = size_of_val(&instance_id) as u32;
    let mut kind = DEVPROPTYPE::default();
    // SAFETY: The interface path is terminated, and the property output storage is valid.
    if unsafe {
        CM_Get_Device_Interface_PropertyW(
            PCWSTR(instance_path(&adapter)),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            Some(instance_id.as_mut_ptr().cast()),
            &mut size,
            0,
        )
    } != CR_SUCCESS
        || kind != DEVPROP_TYPE_STRING
        || terminated_utf16(&instance_id, size).is_none()
    {
        return None;
    }
    let mut node = 0;
    // SAFETY: A successful string property returned a terminated device instance identifier.
    (unsafe {
        CM_Locate_DevNodeW(
            &mut node,
            PCWSTR(instance_id.as_ptr()),
            CM_LOCATE_DEVNODE_NORMAL,
        )
    } == CR_SUCCESS)
        .then_some(node)
}

fn instance_path(adapter: &DISPLAYCONFIG_ADAPTER_NAME) -> *const u16 {
    adapter.adapterDevicePath.as_ptr()
}

fn device_string(node: u32, key: &DEVPROPKEY) -> Option<String> {
    let mut buffer = [0u16; 512];
    let mut size = size_of_val(&buffer) as u32;
    let mut kind = DEVPROPTYPE::default();
    // SAFETY: The output buffer is writable for the number of bytes supplied.
    if unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            key,
            &mut kind,
            Some(buffer.as_mut_ptr().cast()),
            &mut size,
            0,
        )
    } != CR_SUCCESS
        || kind != DEVPROP_TYPE_STRING
    {
        return None;
    }
    let value = String::from_utf16(terminated_utf16(&buffer, size)?).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn terminated_utf16(buffer: &[u16], bytes: u32) -> Option<&[u16]> {
    let size = bytes as usize;
    if !size.is_multiple_of(size_of::<u16>()) {
        return None;
    }
    let units = buffer.get(..size / size_of::<u16>())?;
    let terminator = units.iter().position(|unit| *unit == 0)?;
    (terminator > 0).then(|| &units[..terminator])
}

fn device_driver_date(node: u32) -> Option<String> {
    let mut time = FILETIME::default();
    let mut size = size_of::<FILETIME>() as u32;
    let mut kind = DEVPROPTYPE::default();
    // SAFETY: The supplied byte buffer is a writable FILETIME and its size is passed to the API.
    if unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_DriverDate,
            &mut kind,
            Some((&mut time as *mut FILETIME).cast()),
            &mut size,
            0,
        )
    } != CR_SUCCESS
        || kind != DEVPROP_TYPE_FILETIME
        || size as usize != size_of::<FILETIME>()
        || (time.dwLowDateTime == 0 && time.dwHighDateTime == 0)
    {
        return None;
    }
    let mut calendar = SYSTEMTIME::default();
    // SAFETY: Both pointers refer to initialized, correctly typed time structures.
    unsafe { FileTimeToSystemTime(&time, &mut calendar) }.ok()?;
    Some(format!(
        "{:04}-{:02}-{:02}",
        calendar.wYear, calendar.wMonth, calendar.wDay
    ))
}

fn driver_version(adapter: &IDXGIAdapter1) -> Option<String> {
    // SAFETY: The adapter is live and the IID selects the documented user-mode driver query.
    let version = unsafe { adapter.CheckInterfaceSupport(&IDXGIDevice::IID) }.ok()? as u64;
    unpack_driver_version(version)
}

fn unpack_driver_version(version: u64) -> Option<String> {
    (version != 0).then(|| {
        format!(
            "{}.{}.{}.{}",
            version >> 48,
            (version >> 32) & 0xffff,
            (version >> 16) & 0xffff,
            version & 0xffff
        )
    })
}

#[derive(Default)]
struct GpuReadings {
    usage: BTreeMap<AdapterLuid, f64>,
    engines: BTreeMap<AdapterLuid, Vec<GpuEngine>>,
    dedicated: BTreeMap<AdapterLuid, u64>,
    shared: BTreeMap<AdapterLuid, u64>,
}

struct GpuQuery {
    handle: PDH_HQUERY,
    engine: Option<PDH_HCOUNTER>,
    dedicated: Option<PDH_HCOUNTER>,
    shared: Option<PDH_HCOUNTER>,
    buffer: Vec<u64>,
}

impl GpuQuery {
    fn open() -> Option<Self> {
        let mut handle = PDH_HQUERY::default();
        // SAFETY: A null source selects the local computer. The output handle points to writable storage.
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut handle) } != 0 {
            return None;
        }
        let query = Self {
            handle,
            engine: add_counter(handle, w!(r"\GPU Engine(*)\Utilization Percentage")),
            dedicated: add_counter(handle, w!(r"\GPU Adapter Memory(*)\Dedicated Usage")),
            shared: add_counter(handle, w!(r"\GPU Adapter Memory(*)\Shared Usage")),
            buffer: Vec::new(),
        };
        (query.engine.is_some() || query.dedicated.is_some() || query.shared.is_some())
            .then_some(query)
    }

    fn sample(&mut self) -> GpuReadings {
        let mut readings = GpuReadings::default();
        // SAFETY: The query owns a live handle and is sampled only on the collector thread.
        if unsafe { PdhCollectQueryData(self.handle) } != 0 {
            return readings;
        }
        if let Some(counter) = self.engine {
            let mut engine_totals = EngineTotals::new();
            read_counter_array(
                counter,
                PDH_FMT(PDH_FMT_DOUBLE.0 | PDH_FMT_NOCAP100),
                &mut self.buffer,
                |name, value| {
                    // SAFETY: This array was requested with PDH_FMT_DOUBLE and the item's CStatus is valid.
                    let percent = unsafe { value.Anonymous.doubleValue };
                    add_engine_reading(&mut engine_totals, name, percent);
                },
            );
            readings.record_engines(engine_totals);
        }
        if let Some(counter) = self.dedicated {
            readings.dedicated = read_adapter_memory(counter, &mut self.buffer);
        }
        if let Some(counter) = self.shared {
            readings.shared = read_adapter_memory(counter, &mut self.buffer);
        }
        readings
    }
}

impl GpuReadings {
    fn record_engines(&mut self, totals: EngineTotals) {
        let mut by_type = BTreeMap::<(AdapterLuid, EngineType), f64>::new();
        // Add process utilization within one physical engine. Different engines of the same
        // type can work in parallel, so report the busiest one instead of summing them.
        for ((adapter, _, _), (kind, raw_percent)) in totals {
            let percent = raw_percent.min(100.0);
            let busiest = by_type.entry((adapter, kind)).or_default();
            *busiest = busiest.max(percent);
            let overall = self.usage.entry(adapter).or_default();
            *overall = overall.max(percent);
        }
        for ((adapter, kind), usage_percent) in by_type {
            self.engines.entry(adapter).or_default().push(GpuEngine {
                name: kind.label().to_owned(),
                usage_percent,
            });
        }
    }
}

fn read_adapter_memory(counter: PDH_HCOUNTER, buffer: &mut Vec<u64>) -> BTreeMap<AdapterLuid, u64> {
    let mut physical_nodes = BTreeMap::new();
    read_counter_array(
        counter,
        PDH_FMT(PDH_FMT_LARGE.0 | PDH_FMT_NOSCALE | PDH_FMT_NOCAP100),
        buffer,
        |name, value| {
            let Some((id, physical, "")) = adapter_instance(name) else {
                return;
            };
            // SAFETY: This array was requested with PDH_FMT_LARGE and the item's CStatus is valid.
            if let Ok(bytes) = u64::try_from(unsafe { value.Anonymous.largeValue }) {
                physical_nodes.insert((id, physical), bytes);
            }
        },
    );
    let mut adapter_totals = BTreeMap::<AdapterLuid, u64>::new();
    for ((id, _), bytes) in physical_nodes {
        let used = adapter_totals.entry(id).or_default();
        *used = used.saturating_add(bytes);
    }
    adapter_totals
}

impl Drop for GpuQuery {
    fn drop(&mut self) {
        // SAFETY: This is the sole owner of the live query and its counters.
        unsafe { PdhCloseQuery(self.handle) };
    }
}

pub(super) fn add_counter(handle: PDH_HQUERY, path: PCWSTR) -> Option<PDH_HCOUNTER> {
    let mut counter = PDH_HCOUNTER::default();
    // SAFETY: The query is live and path is a static, NUL-terminated UTF-16 literal.
    (unsafe { PdhAddEnglishCounterW(handle, path, 0, &mut counter) } == 0).then_some(counter)
}

pub(super) fn read_counter_array(
    counter: PDH_HCOUNTER,
    format: PDH_FMT,
    buffer: &mut Vec<u64>,
    mut read: impl FnMut(&str, &PDH_FMT_COUNTERVALUE),
) {
    const { assert!(align_of::<u64>() >= align_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) };
    let mut required = 0;
    let mut count = 0;
    // SAFETY: Zero size with a null buffer requests the required size. The output pointers are valid.
    if unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut required, &mut count, None) }
        != PDH_MORE_DATA
    {
        return;
    }
    let size = required as usize;
    if size == 0 || size > MAX_COUNTER_BUFFER_BYTES {
        return;
    }
    buffer.resize(size.div_ceil(size_of::<u64>()), 0);
    let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    // SAFETY: The aligned buffer contains at least the required number of writable bytes; PDH
    // writes the item array and the referenced UTF-16 names into that buffer.
    if unsafe {
        PdhGetFormattedCounterArrayW(counter, format, &mut required, &mut count, Some(items))
    } != 0
    {
        return;
    }
    let bytes = required as usize;
    let items_size = (count as usize).saturating_mul(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
    if bytes > size || items_size > bytes {
        return;
    }
    // SAFETY: A successful PDH call initialized count array entries in the aligned allocation.
    let entries = unsafe { std::slice::from_raw_parts(items, count as usize) };
    let base = buffer.as_ptr().cast::<u8>();
    for item in entries {
        if !matches!(
            item.FmtValue.CStatus,
            PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA
        ) {
            continue;
        }
        let offset = item.szName.0.addr().wrapping_sub(base.addr());
        if offset < items_size || offset >= bytes || !offset.is_multiple_of(align_of::<u16>()) {
            continue;
        }
        // SAFETY: The aligned offset is inside the allocation after the item array. The slice is
        // bounded by the byte count returned by PDH and the original buffer length.
        let units = unsafe {
            std::slice::from_raw_parts(
                base.add(offset).cast::<u16>(),
                ((bytes - offset) / 2).min(256),
            )
        };
        if let Some(end) = units.iter().position(|&unit| unit == 0)
            && let Ok(name) = String::from_utf16(&units[..end])
        {
            read(&name, &item.FmtValue);
        }
    }
}

fn adapter_instance(name: &str) -> Option<(AdapterLuid, u32, &str)> {
    let (high, suffix) = name.strip_prefix("luid_0x")?.split_once("_0x")?;
    let (low, suffix) = suffix.split_once("_phys_")?;
    let (physical, rest) = suffix.split_once('_').unwrap_or((suffix, ""));
    Some((
        AdapterLuid(
            u32::from_str_radix(high, 16).ok()?,
            u32::from_str_radix(low, 16).ok()?,
        ),
        physical.parse().ok()?,
        rest,
    ))
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum EngineType {
    ThreeD,
    Copy,
    VideoDecode,
    VideoProcessing,
    VideoEncode,
    Compute,
    Other,
}

impl EngineType {
    fn parse(value: &str) -> Self {
        let kind = value.split('#').next().unwrap_or_default();
        match kind {
            "3D" => Self::ThreeD,
            "Copy" => Self::Copy,
            "VideoDecode" => Self::VideoDecode,
            "VideoProcessing" => Self::VideoProcessing,
            "VideoEncode" => Self::VideoEncode,
            "Compute" => Self::Compute,
            value if value.starts_with("Compute_") => Self::Compute,
            _ => Self::Other,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::ThreeD => "3D",
            Self::Copy => "Copy",
            Self::VideoDecode => "Video Decode",
            Self::VideoProcessing => "Video Processing",
            Self::VideoEncode => "Video Encode",
            Self::Compute => "Compute",
            Self::Other => "Other",
        }
    }
}

type EngineTotals = BTreeMap<(AdapterLuid, u32, u32), (EngineType, f64)>;

fn add_engine_reading(totals: &mut EngineTotals, name: &str, percent: f64) {
    if !percent.is_finite() || percent < 0.0 {
        return;
    }
    let Some((pid, adapter)) = name
        .strip_prefix("pid_")
        .and_then(|name| name.split_once('_'))
    else {
        return;
    };
    if pid.parse::<u32>().is_err() {
        return;
    }
    let Some((id, phys, rest)) = adapter_instance(adapter) else {
        return;
    };
    let Some((engine, kind)) = rest
        .strip_prefix("eng_")
        .and_then(|suffix| suffix.split_once("_engtype_"))
        .and_then(|(engine, kind)| Some((engine.parse::<u32>().ok()?, EngineType::parse(kind))))
    else {
        return;
    };
    // The kernel instance field is scoped by adapter and physical node, not by display name.
    let total = totals.entry((id, phys, engine)).or_insert((kind, 0.0));
    total.1 += percent;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_same_engine_across_processes_without_mixing_adapters_or_nodes() {
        let mut totals = BTreeMap::new();
        for (name, value) in [
            (
                "pid_10_luid_0x00000000_0x0000DD46_phys_0_eng_0_engtype_3D",
                12.5,
            ),
            (
                "pid_11_luid_0x00000000_0x0000DD46_phys_0_eng_0_engtype_3D",
                17.5,
            ),
            (
                "pid_10_luid_0x00000000_0x0000DD46_phys_1_eng_0_engtype_3D",
                1.0,
            ),
            (
                "pid_10_luid_0x00000000_0x0000E0D8_phys_0_eng_0_engtype_3D",
                0.0,
            ),
            (
                "pid_10_luid_0x00000000_0x0000E0D8_phys_0_eng_1_engtype_Copy",
                f64::NAN,
            ),
            (
                "pid_bad_luid_0x00000000_0x0000DD46_phys_0_eng_0_engtype_3D",
                50.0,
            ),
        ] {
            add_engine_reading(&mut totals, name, value);
        }
        assert_eq!(
            totals[&(AdapterLuid(0, 0xdd46), 0, 0)],
            (EngineType::ThreeD, 30.0)
        );
        assert_eq!(
            totals[&(AdapterLuid(0, 0xdd46), 1, 0)],
            (EngineType::ThreeD, 1.0)
        );
        let mut readings = GpuReadings::default();
        readings.record_engines(totals);
        let first = &readings.engines[&AdapterLuid(0, 0xdd46)];
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].name, "3D");
        assert_eq!(first[0].usage_percent, 30.0);
        let idle = &readings.engines[&AdapterLuid(0, 0xe0d8)];
        assert_eq!(idle.len(), 1, "an invalid Copy counter must not look idle");
        assert_eq!(idle[0].usage_percent, 0.0);
        assert_eq!(readings.usage[&AdapterLuid(0, 0xe0d8)], 0.0);
    }

    #[test]
    fn labels_driver_engine_types_and_unpacks_version() {
        assert_eq!(EngineType::parse("Copy#2").label(), "Copy");
        assert_eq!(EngineType::parse("VideoDecode").label(), "Video Decode");
        assert_eq!(
            EngineType::parse("VideoProcessing").label(),
            "Video Processing"
        );
        assert_eq!(
            unpack_driver_version(0x0020_0000_0065_1bb4).as_deref(),
            Some("32.0.101.7092")
        );
        assert_eq!(unpack_driver_version(0), None);
    }

    #[test]
    fn parses_signed_high_luid_bits_and_rejects_malformed_names() {
        assert_eq!(
            adapter_instance("luid_0xFFFFFFFF_0x0000DD46_phys_9"),
            Some((AdapterLuid(u32::MAX, 0xdd46), 9, "")),
        );
        assert!(adapter_instance("luid_0xAAAAAAAA_0xGGGGGGGG_phys_0").is_none());
    }
}
