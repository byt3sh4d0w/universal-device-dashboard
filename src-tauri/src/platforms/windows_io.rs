use super::windows_gpu::{add_counter, read_counter_array};
use crate::collectors::InterfaceCounters;
use crate::core::{Metric, MetricStatus, NetworkDetails, StorageActivity};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, GetUnicastIpAddressTable, IF_TYPE_ETHERNET_CSMACD,
    IF_TYPE_IEEE80211, IF_TYPE_PPP, IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL, MIB_IF_ROW2,
    MIB_IF_TABLE2, MIB_UNICASTIPADDRESS_TABLE,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    WlanCloseHandle, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, wlan_intf_opcode_rssi,
};
use windows::Win32::Networking::WinSock::{ADDRESS_FAMILY, AF_INET, AF_INET6};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, DISK_GEOMETRY_EX, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
    IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR,
    STORAGE_PROPERTY_QUERY, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty,
};
use windows::Win32::System::Performance::{
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhCloseQuery, PdhCollectQueryData, PdhOpenQueryW,
};
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows::core::{GUID, PCWSTR, w};

const INVENTORY_INTERVAL: Duration = Duration::from_secs(15);
const MAX_INTERFACES: usize = 4096;
const MAX_IP_ADDRESSES: usize = 16384;
const MAX_DISKS: usize = 256;

#[derive(Default)]
pub(crate) struct IoSampler {
    last_inventory: Option<Instant>,
    network: Vec<NetworkDetails>,
    disk_inventory: BTreeMap<u32, DiskInfo>,
    disk_query: Option<DiskQuery>,
}

impl IoSampler {
    pub(crate) fn collect(
        &mut self,
    ) -> (
        Vec<StorageActivity>,
        Vec<NetworkDetails>,
        Metric<InterfaceCounters>,
    ) {
        let now = Instant::now();
        let interfaces = interface_table();
        if self
            .last_inventory
            .is_none_or(|last| now.duration_since(last) >= INVENTORY_INTERVAL)
        {
            self.last_inventory = Some(now);
            self.network = interfaces
                .as_ref()
                .map_or_else(Vec::new, |table| network_details(table.interfaces()));
            self.disk_inventory.clear();
            if self.disk_query.is_none() {
                self.disk_query = DiskQuery::open();
            }
        }

        let mut disks = self
            .disk_query
            .as_mut()
            .map(DiskQuery::sample)
            .unwrap_or_default();
        for (number, row) in &mut disks {
            let info = self
                .disk_inventory
                .entry(*number)
                .or_insert_with(|| disk_info(*number));
            row.capacity_bytes = info.capacity_bytes;
            row.media_type = info.media_type.clone();
            if let Some(model) = &info.model {
                row.name.push_str(" · ");
                row.name.push_str(model);
            }
        }
        (
            disks.into_values().collect(),
            self.network.clone(),
            interface_counters(interfaces.as_ref()),
        )
    }
}

struct DiskQuery {
    handle: PDH_HQUERY,
    counters: [Option<PDH_HCOUNTER>; 4],
    buffer: Vec<u64>,
    windows_volume: Option<char>,
}

impl DiskQuery {
    fn open() -> Option<Self> {
        let mut handle = PDH_HQUERY::default();
        // SAFETY: The null data source selects the local live provider; handle is writable.
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut handle) } != 0 {
            return None;
        }
        let counters = [
            add_counter(handle, w!(r"\PhysicalDisk(*)\% Idle Time")),
            add_counter(handle, w!(r"\PhysicalDisk(*)\Avg. Disk sec/Transfer")),
            add_counter(handle, w!(r"\PhysicalDisk(*)\Disk Read Bytes/sec")),
            add_counter(handle, w!(r"\PhysicalDisk(*)\Disk Write Bytes/sec")),
        ];
        let query = Self {
            handle,
            counters,
            buffer: Vec::new(),
            windows_volume: windows_drive(),
        };
        counters.iter().any(Option::is_some).then_some(query)
    }

    fn sample(&mut self) -> BTreeMap<u32, StorageActivity> {
        let mut disks = BTreeMap::new();
        // SAFETY: The query owns this handle and runs only on the sampling worker.
        if unsafe { PdhCollectQueryData(self.handle) } != 0 {
            return disks;
        }
        for (field, counter) in self.counters.iter().enumerate() {
            let Some(counter) = counter else { continue };
            read_counter_array(*counter, PDH_FMT_DOUBLE, &mut self.buffer, |name, value| {
                let Some((number, volumes)) = disk_instance(name) else {
                    return;
                };
                // SAFETY: The shared PDH reader validates CStatus and was asked for a double.
                let raw = unsafe { value.Anonymous.doubleValue };
                if !raw.is_finite()
                    || raw < 0.0
                    || (!disks.contains_key(&number) && disks.len() >= MAX_DISKS)
                {
                    return;
                }
                let row = disks.entry(number).or_insert_with(|| StorageActivity {
                    id: format!("physical-disk-{number}"),
                    name: if volumes.is_empty() {
                        format!("Disk {number}")
                    } else {
                        format!("Disk {number} ({volumes})")
                    },
                    system_disk: self.windows_volume.and_then(|letter| {
                        volumes
                            .split_whitespace()
                            .any(|volume| drive_letter(volume) == Some(letter))
                            .then_some(true)
                    }),
                    ..StorageActivity::default()
                });
                match field {
                    0 => row.active_percent = Some((100.0 - raw).clamp(0.0, 100.0)),
                    1 => row.response_ms = Some(raw * 1000.0).filter(|ms| ms.is_finite()),
                    2 => row.read_bytes_per_second = Some(raw),
                    3 => row.write_bytes_per_second = Some(raw),
                    _ => unreachable!(),
                }
            });
        }
        disks
    }
}

impl Drop for DiskQuery {
    fn drop(&mut self) {
        // SAFETY: This query is the only owner and PDH closes its counters too.
        unsafe { PdhCloseQuery(self.handle) };
    }
}

fn disk_instance(name: &str) -> Option<(u32, &str)> {
    let (number, volumes) = name.split_once(char::is_whitespace).unwrap_or((name, ""));
    Some((number.parse().ok()?, volumes.trim()))
}

fn drive_letter(path: &str) -> Option<char> {
    let bytes = path.as_bytes();
    (bytes.get(1) == Some(&b':') && bytes[0].is_ascii_alphabetic())
        .then(|| bytes[0].to_ascii_uppercase() as char)
}

fn windows_drive() -> Option<char> {
    let mut directory = [0u16; 512];
    // SAFETY: The binding passes the length of this writable buffer to Windows.
    let length = unsafe { GetSystemWindowsDirectoryW(Some(&mut directory)) } as usize;
    if length == 0 || length >= directory.len() {
        return None;
    }
    drive_letter(&String::from_utf16_lossy(&directory[..length]))
}

#[derive(Default)]
struct DiskInfo {
    model: Option<String>,
    capacity_bytes: Option<u64>,
    media_type: Option<String>,
}

struct DiskHandle(HANDLE);

impl Drop for DiskHandle {
    fn drop(&mut self) {
        // SAFETY: The successful CreateFileW call transferred ownership of the handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn disk_info(number: u32) -> DiskInfo {
    let path: Vec<_> = format!(r"\\.\PhysicalDrive{number}")
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: The only device path component is parsed as a number. Zero desired access opens
    // this known local device for metadata only. No elevation is attempted if it is unavailable.
    let Ok(handle) = (unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }) else {
        return DiskInfo::default();
    };
    let handle = DiskHandle(handle);

    // An aligned, initialized buffer also accommodates the trailing variable geometry fields.
    let mut geometry = [0u64; 64];
    let mut returned = 0u32;
    // SAFETY: The output buffer is writable, aligned and advertises its actual size.
    let result = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
            None,
            0,
            Some(geometry.as_mut_ptr().cast()),
            size_of_val(&geometry) as u32,
            Some(&mut returned),
            None,
        )
    };
    let capacity_bytes = if result.is_ok() && returned as usize >= size_of::<DISK_GEOMETRY_EX>() {
        // SAFETY: A successful geometry query initialized the fixed-size portion of the response.
        let geometry = unsafe { geometry.as_ptr().cast::<DISK_GEOMETRY_EX>().read() };
        u64::try_from(geometry.DiskSize)
            .ok()
            .filter(|bytes| *bytes > 0)
    } else {
        None
    };

    let (model, bus) = device_descriptor(&handle).unwrap_or_default();
    let solid_state = seek_penalty(&handle).map(|has_penalty| !has_penalty);
    let media_type = match (solid_state, bus.as_deref()) {
        (Some(true), Some(bus)) => Some(format!("Solid state ({bus})")),
        (Some(true), None) => Some("Solid state".into()),
        (None, Some("NVMe")) => Some("NVMe".into()),
        (_, bus) => bus.map(str::to_owned),
    };
    DiskInfo {
        model,
        capacity_bytes,
        media_type,
    }
}

fn device_descriptor(handle: &DiskHandle) -> Option<(Option<String>, Option<String>)> {
    let request = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut buffer = [0u64; 512];
    let mut returned = 0u32;
    // SAFETY: The query requests only storage identity and both input and output buffers live for the call.
    unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&raw const request).cast()),
            size_of_val(&request) as u32,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            Some(&mut returned),
            None,
        )
        .ok()?;
    }
    let returned = returned as usize;
    if returned < size_of::<STORAGE_DEVICE_DESCRIPTOR>() || returned > size_of_val(&buffer) {
        return None;
    }
    // SAFETY: A successful response initialized a fixed descriptor in the aligned buffer. The
    // descriptor's numeric fields are POD, and the supplied byte count bounds its trailing text.
    let (descriptor, bytes) = unsafe {
        (
            buffer.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>().read(),
            std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), returned),
        )
    };
    let model = if descriptor.ProductIdOffset as usize
        >= std::mem::offset_of!(STORAGE_DEVICE_DESCRIPTOR, RawDeviceProperties)
    {
        bytes
            .get(descriptor.ProductIdOffset as usize..)
            .and_then(|tail| {
                let end = tail.iter().position(|byte| *byte == 0)?;
                nonempty(String::from_utf8_lossy(&tail[..end]).trim().to_owned())
            })
    } else {
        None
    };
    let bus = match descriptor.BusType.0 {
        7 => Some("USB"),
        10 => Some("SAS"),
        11 => Some("SATA"),
        17 => Some("NVMe"),
        _ => None,
    }
    .map(str::to_owned);
    Some((model, bus))
}

fn seek_penalty(handle: &DiskHandle) -> Option<bool> {
    let request = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut descriptor = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut returned = 0u32;
    // SAFETY: The typed request and response have the exact sizes sent to this read-only property query.
    unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&raw const request).cast()),
            size_of_val(&request) as u32,
            Some((&raw mut descriptor).cast()),
            size_of_val(&descriptor) as u32,
            Some(&mut returned),
            None,
        )
        .ok()?;
    }
    (returned as usize >= size_of_val(&descriptor)).then_some(descriptor.IncursSeekPenalty)
}

struct MibAllocation<T>(*mut T);

impl<T> Drop for MibAllocation<T> {
    fn drop(&mut self) {
        // SAFETY: This is a successfully returned table from IP Helper and has a sole owner.
        unsafe { FreeMibTable(self.0.cast()) };
    }
}

fn interface_table() -> Option<MibAllocation<MIB_IF_TABLE2>> {
    let mut table: *mut MIB_IF_TABLE2 = null_mut();
    // SAFETY: The writable pointer receives a Windows-owned table on success.
    if unsafe { GetIfTable2(&mut table) }.0 != 0 || table.is_null() {
        return None;
    }
    let table = MibAllocation(table);
    // SAFETY: The successful call initialized the table header.
    (unsafe { (*table.0).NumEntries } as usize <= MAX_INTERFACES).then_some(table)
}

impl MibAllocation<MIB_IF_TABLE2> {
    fn interfaces(&self) -> impl Iterator<Item = &MIB_IF_ROW2> {
        // SAFETY: The returned table owns NumEntries initialized rows. The slice borrows it.
        let rows: &[MIB_IF_ROW2] = unsafe {
            std::slice::from_raw_parts(
                (&raw const (*self.0).Table).cast(),
                (*self.0).NumEntries as usize,
            )
        };
        rows.iter().filter(|row| is_reportable_interface(row))
    }
}

fn is_reportable_interface(row: &MIB_IF_ROW2) -> bool {
    // FilterInterface is bit 1 of the Windows MIB_IF_ROW2 flags (netioapi.h).
    const FILTER_INTERFACE: u8 = 1 << 1;
    row.OperStatus == IfOperStatusUp
        && row.Type != IF_TYPE_SOFTWARE_LOOPBACK
        && row.InterfaceAndOperStatusFlags._bitfield & FILTER_INTERFACE == 0
}

fn interface_counters(table: Option<&MibAllocation<MIB_IF_TABLE2>>) -> Metric<InterfaceCounters> {
    let Some(table) = table else {
        return Metric::missing(
            MetricStatus::Unavailable,
            "Windows interface discovery is unavailable",
        );
    };
    let counters = table
        .interfaces()
        .filter_map(|row| {
            let name = windows_string(&row.Alias)?;
            let mac = (row.PhysicalAddressLength == 6)
                .then(|| std::array::from_fn(|index| row.PhysicalAddress[index]))
                .filter(|address| *address != [0; 6]);
            Some(((name.into(), mac), (row.InOctets, row.OutOctets)))
        })
        .collect::<InterfaceCounters>();
    if counters.is_empty() {
        return Metric::missing(
            MetricStatus::Unavailable,
            "No eligible Windows network interface reported counters",
        );
    }
    Metric::ok(counters)
}

fn network_details<'a>(rows: impl Iterator<Item = &'a MIB_IF_ROW2>) -> Vec<NetworkDetails> {
    let mut addresses = unicast_addresses();
    let mut wlan = None;
    let mut wlan_attempted = false;
    let mut details = Vec::new();
    for row in rows {
        let Some(name) = windows_string(&row.Alias) else {
            continue;
        };
        let (ipv4, ipv6) = addresses.remove(&row.InterfaceIndex).unwrap_or_default();
        let wireless = row.Type == IF_TYPE_IEEE80211;
        if wireless && !wlan_attempted {
            wlan_attempted = true;
            wlan = WlanHandle::open();
        }
        let signal_percent = if wireless {
            wlan.as_ref()
                .and_then(|wlan| wlan.signal(&row.InterfaceGuid))
        } else {
            None
        };
        details.push(NetworkDetails {
            name,
            description: windows_string(&row.Description),
            connection_type: match row.Type {
                IF_TYPE_ETHERNET_CSMACD => Some("Ethernet"),
                IF_TYPE_IEEE80211 => Some("Wi-Fi"),
                IF_TYPE_TUNNEL => Some("Tunnel"),
                IF_TYPE_PPP => Some("PPP"),
                _ => None,
            }
            .map(str::to_owned),
            ipv4,
            ipv6,
            link_receive_bits_per_second: valid_link_speed(row.ReceiveLinkSpeed),
            link_transmit_bits_per_second: valid_link_speed(row.TransmitLinkSpeed),
            signal_percent,
            // Current-connection SSID access can trigger location consent on modern Windows.
            ssid: None,
        });
    }
    details.sort_unstable_by(|left, right| left.name.cmp(&right.name));
    details
}

fn unicast_addresses() -> BTreeMap<u32, (Vec<String>, Vec<String>)> {
    let mut table: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut();
    // SAFETY: AF_UNSPEC is zero and requests both address families. The output pointer is writable.
    if unsafe { GetUnicastIpAddressTable(ADDRESS_FAMILY(0), &mut table) }.0 != 0 || table.is_null()
    {
        return BTreeMap::new();
    }
    let table = MibAllocation(table);
    // SAFETY: IP Helper allocated a table with this many rows. We keep ownership until all reads finish.
    let rows = unsafe {
        let count = (*table.0).NumEntries as usize;
        if count > MAX_IP_ADDRESSES {
            return BTreeMap::new();
        }
        std::slice::from_raw_parts((&raw const (*table.0).Table).cast(), count)
    };
    let mut addresses = BTreeMap::<u32, (Vec<String>, Vec<String>)>::new();
    for row in rows {
        let row: &windows::Win32::NetworkManagement::IpHelper::MIB_UNICASTIPADDRESS_ROW = row;
        let list = addresses.entry(row.InterfaceIndex).or_default();
        // SAFETY: SOCKADDR_INET's first field supplies the family tag for its other union variants.
        match unsafe { row.Address.si_family } {
            AF_INET => {
                // SAFETY: AF_INET identifies the initialized IPv4 variant. The integer stores bytes in network order.
                let ip =
                    Ipv4Addr::from(unsafe { row.Address.Ipv4.sin_addr.S_un.S_addr }.to_ne_bytes());
                if !ip.is_unspecified() {
                    list.0.push(ip.to_string());
                }
            }
            AF_INET6 => {
                // SAFETY: AF_INET6 identifies the initialized IPv6 variant and its address bytes.
                let (address, scope) = unsafe {
                    let v6 = row.Address.Ipv6;
                    (v6.sin6_addr.u.Byte, v6.Anonymous.sin6_scope_id)
                };
                let ip = Ipv6Addr::from(address);
                if !ip.is_unspecified() {
                    list.1.push(if ip.is_unicast_link_local() && scope != 0 {
                        format!("{ip}%{scope}")
                    } else {
                        ip.to_string()
                    });
                }
            }
            _ => {}
        }
    }
    for (ipv4, ipv6) in addresses.values_mut() {
        ipv4.sort_unstable();
        ipv4.dedup();
        ipv6.sort_unstable();
        ipv6.dedup();
    }
    addresses
}

struct WlanHandle(HANDLE);

impl WlanHandle {
    fn open() -> Option<Self> {
        let mut handle = HANDLE::default();
        let mut version = 0;
        // SAFETY: Output pointers refer to writable local variables and the reserved argument is null.
        (unsafe { WlanOpenHandle(2, None, &mut version, &mut handle) } == 0).then_some(Self(handle))
    }

    fn signal(&self, interface: &GUID) -> Option<u32> {
        let mut length = 0;
        let mut data = null_mut();
        // SAFETY: This client handle and GUID are live; output storage is writable. RSSI does not
        // request the access-point identity or the location-sensitive current-connection fields.
        if unsafe {
            WlanQueryInterface(
                self.0,
                interface,
                wlan_intf_opcode_rssi,
                None,
                &mut length,
                &mut data,
                None,
            )
        } != 0
            || data.is_null()
        {
            return None;
        }
        let signal = if length as usize >= size_of::<i32>() {
            // SAFETY: The successful RSSI query returned a LONG and its size was checked.
            let dbm = unsafe { data.cast::<i32>().read_unaligned() };
            signal_percent(dbm)
        } else {
            None
        };
        // SAFETY: WlanQueryInterface allocated the result, and we no longer access it.
        unsafe { WlanFreeMemory(data) };
        signal
    }
}

impl Drop for WlanHandle {
    fn drop(&mut self) {
        // SAFETY: This handle belongs to this instance and is closed once.
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

fn signal_percent(dbm: i32) -> Option<u32> {
    // Windows' WLAN quality scale spans -100 dBm (0) to -50 dBm (100).
    (-150..0)
        .contains(&dbm)
        .then(|| ((dbm.clamp(-100, -50) + 100) * 2) as u32)
}

fn windows_string(value: &[u16]) -> Option<String> {
    let end = value
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(value.len());
    nonempty(String::from_utf16_lossy(&value[..end]))
}

fn nonempty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

fn valid_link_speed(speed: u64) -> Option<u64> {
    (speed != 0 && speed != u64::MAX).then_some(speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_filter_layers_and_loopback_but_keeps_logical_adapters() {
        let mut row = MIB_IF_ROW2 {
            OperStatus: IfOperStatusUp,
            Type: IF_TYPE_IEEE80211,
            ..Default::default()
        };
        assert!(is_reportable_interface(&row));
        row.InterfaceAndOperStatusFlags._bitfield = 1 << 1;
        assert!(!is_reportable_interface(&row));
        row.InterfaceAndOperStatusFlags._bitfield = 0;
        row.Type = IF_TYPE_SOFTWARE_LOOPBACK;
        assert!(!is_reportable_interface(&row));
    }

    #[test]
    fn excludes_aggregate_and_extracts_physical_disk_mount_names() {
        assert_eq!(disk_instance("_Total"), None);
        assert_eq!(disk_instance("0 C: D:"), Some((0, "C: D:")));
        assert_eq!(disk_instance("12"), Some((12, "")));
        assert_eq!(drive_letter(r"c:\Windows"), Some('C'));
        assert_eq!(drive_letter(r"\\?\Volume"), None);
        assert_eq!(drive_letter(""), None);
    }

    #[test]
    fn signal_quality_uses_windows_scale_and_rejects_invalid_values() {
        assert_eq!(signal_percent(-110), Some(0));
        assert_eq!(signal_percent(-75), Some(50));
        assert_eq!(signal_percent(-45), Some(100));
        assert_eq!(signal_percent(0), None);
        assert_eq!(signal_percent(i32::MIN), None);
    }
}
