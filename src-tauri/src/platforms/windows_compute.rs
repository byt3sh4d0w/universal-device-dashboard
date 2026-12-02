//! Windows processor topology, system counters, and RAM inventory.

use crate::core::{CpuDetails, MemoryDetails};
use std::collections::{BTreeMap, BTreeSet};
use std::mem::{offset_of, size_of};
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::System::Power::{
    CallNtPowerInformation, PROCESSOR_POWER_INFORMATION, ProcessorInformation,
};
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::{
    CACHE_RELATIONSHIP, GetLogicalProcessorInformationEx, GetPhysicallyInstalledSystemMemory,
    GetSystemFirmwareTable, RSMB, RelationAll, RelationCache, RelationProcessorPackage,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows::Win32::System::Threading::{
    ALL_PROCESSOR_GROUPS, GetActiveProcessorCount, IsProcessorFeaturePresent,
    PF_VIRT_FIRMWARE_ENABLED,
};

const MAX_SYSTEM_DATA_BYTES: usize = 1024 * 1024;
const MAX_LOGICAL_PROCESSORS: usize = 4096;

#[derive(Default)]
pub(crate) struct ComputeSampler {
    inventory: Option<ComputeInventory>,
    clocks: Vec<PROCESSOR_POWER_INFORMATION>,
}

#[derive(Default)]
struct ComputeInventory {
    topology: CpuTopology,
    memory: RamInventory,
    base_mhz: Option<u32>,
    virtualization_enabled: bool,
    installed_bytes: Option<u64>,
}

impl ComputeSampler {
    pub(crate) fn collect(
        &mut self,
        visible_memory_bytes: Option<u64>,
    ) -> (CpuDetails, MemoryDetails) {
        let inventory = self.inventory.get_or_insert_with(|| ComputeInventory {
            topology: processor_topology().unwrap_or_default(),
            memory: ram_inventory().unwrap_or_default(),
            base_mhz: processor_base_mhz(),
            // SAFETY: This is a read-only feature query with a documented constant.
            virtualization_enabled: unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) }
                .as_bool(),
            installed_bytes: installed_memory(),
        });
        let mut cpu = CpuDetails {
            current_mhz: current_processor_mhz(&mut self.clocks),
            base_mhz: inventory.base_mhz,
            sockets: inventory.topology.sockets,
            virtualization_enabled: Some(inventory.virtualization_enabled),
            l1_cache_bytes: inventory.topology.cache_bytes[0],
            l2_cache_bytes: inventory.topology.cache_bytes[1],
            l3_cache_bytes: inventory.topology.cache_bytes[2],
            ..Default::default()
        };
        let mut memory = MemoryDetails {
            installed_bytes: inventory.installed_bytes,
            hardware_reserved_bytes: inventory
                .installed_bytes
                .zip(visible_memory_bytes)
                .and_then(|(installed, visible)| installed.checked_sub(visible)),
            speed_mts: inventory.memory.speed_mts,
            slots_used: inventory.memory.slots_used,
            slots_total: inventory.memory.slots_total,
            form_factor: inventory.memory.form_factor.map(str::to_owned),
            ..Default::default()
        };

        let mut measured = PERFORMANCE_INFORMATION::default();
        let size = size_of::<PERFORMANCE_INFORMATION>() as u32;
        // SAFETY: The output pointer refers to a writable structure of the specified size.
        if unsafe { GetPerformanceInfo(&mut measured, size) }.is_ok() {
            cpu.process_count = Some(measured.ProcessCount);
            cpu.thread_count = Some(measured.ThreadCount);
            cpu.handle_count = Some(measured.HandleCount);
            let bytes = |pages| pages_to_bytes(pages, measured.PageSize);
            memory.commit_used_bytes = bytes(measured.CommitTotal);
            memory.commit_limit_bytes = bytes(measured.CommitLimit);
            memory.cache_bytes = bytes(measured.SystemCache);
            memory.paged_pool_bytes = bytes(measured.KernelPaged);
            memory.nonpaged_pool_bytes = bytes(measured.KernelNonpaged);
        }
        (cpu, memory)
    }
}

fn pages_to_bytes(pages: usize, page_size: usize) -> Option<u64> {
    if page_size == 0 {
        return None;
    }
    (pages as u64).checked_mul(page_size as u64)
}

fn installed_memory() -> Option<u64> {
    let mut kilobytes = 0_u64;
    // SAFETY: The pointer refers to a writable u64 for the reported KiB.
    unsafe { GetPhysicallyInstalledSystemMemory(&mut kilobytes) }.ok()?;
    (kilobytes != 0).then_some(kilobytes.checked_mul(1024)?)
}

fn current_processor_mhz(buffer: &mut Vec<PROCESSOR_POWER_INFORMATION>) -> Option<u32> {
    // SAFETY: This is a read-only count query covering all logical processor groups.
    let count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) } as usize;
    if count == 0 || count > MAX_LOGICAL_PROCESSORS {
        return None;
    }
    buffer.resize(count, PROCESSOR_POWER_INFORMATION::default());
    // Clear retained entries so that a partial response cannot reuse older clock values.
    buffer.fill(PROCESSOR_POWER_INFORMATION::default());
    let bytes = u32::try_from(size_of_val(buffer.as_slice())).ok()?;
    // SAFETY: This information level only reads. The output pointer refers to count contiguous,
    // aligned and writable records, and bytes is the size of that allocation in use.
    if !unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            None,
            0,
            Some(buffer.as_mut_ptr().cast()),
            bytes,
        )
    }
    .is_ok()
    {
        return None;
    }
    // Mean of all logical processors reported by the API. Zero from any row is not a clock
    // reading. Reject a partial list rather than silently substituting the available subset.
    average_processor_mhz(buffer)
}

fn average_processor_mhz(clocks: &[PROCESSOR_POWER_INFORMATION]) -> Option<u32> {
    let total = clocks.iter().try_fold(0_u64, |sum, clock| {
        (clock.CurrentMhz != 0).then_some(sum + u64::from(clock.CurrentMhz))
    })?;
    let count = u64::try_from(clocks.len()).ok()?;
    u32::try_from(total.checked_div(count)?).ok()
}

#[cfg(target_arch = "x86_64")]
fn processor_base_mhz() -> Option<u32> {
    use std::arch::x86_64::__cpuid;

    let basic = __cpuid(0);
    // Intel defines leaf 0x16 EAX[15:0] as advertised base speed for this logical processor.
    if (basic.ebx, basic.edx, basic.ecx) != (0x756e_6547, 0x4965_6e69, 0x6c65_746e)
        || basic.eax < 0x16
    {
        return None;
    }
    let mhz = __cpuid(0x16).eax & 0xffff;
    (mhz != 0).then_some(mhz)
}

#[cfg(not(target_arch = "x86_64"))]
fn processor_base_mhz() -> Option<u32> {
    None
}

#[derive(Debug, Default)]
struct CpuTopology {
    sockets: Option<u32>,
    cache_bytes: [Option<u64>; 3],
}

fn processor_topology() -> Option<CpuTopology> {
    let mut bytes = 0_u32;
    // SAFETY: The documented first call uses a null buffer to query the byte count.
    let error = unsafe { GetLogicalProcessorInformationEx(RelationAll, None, &mut bytes) }.err()?;
    let requested = bytes as usize;
    if error.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
        || requested == 0
        || requested > MAX_SYSTEM_DATA_BYTES
    {
        return None;
    }

    // Vec<u64> guarantees sufficient alignment for the records, including the union members.
    const {
        assert!(align_of::<u64>() >= align_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>());
    };
    let mut aligned = vec![0_u64; requested.div_ceil(size_of::<u64>())];
    let records = aligned
        .as_mut_ptr()
        .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
    // SAFETY: The aligned allocation contains at least bytes writable bytes and remains alive.
    unsafe { GetLogicalProcessorInformationEx(RelationAll, Some(records), &mut bytes) }.ok()?;
    let returned = bytes as usize;
    if returned == 0 || returned > requested {
        return None;
    }
    // SAFETY: The backing u64 elements are initialized and the slice is inside the allocation.
    let data = unsafe { std::slice::from_raw_parts(aligned.as_ptr().cast::<u8>(), returned) };
    parse_topology(data)
}

fn parse_topology(mut records: &[u8]) -> Option<CpuTopology> {
    const HEADER: usize = offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous);
    const LEVEL: usize = offset_of!(CACHE_RELATIONSHIP, Level);
    const SIZE: usize = offset_of!(CACHE_RELATIONSHIP, CacheSize);
    let mut result = CpuTopology::default();

    while !records.is_empty() {
        let kind = read_u32(records, 0)?;
        let length = read_u32(records, 4)? as usize;
        if length < HEADER {
            return None;
        }
        let (record, rest) = records.split_at_checked(length)?;
        records = rest;
        if kind == RelationProcessorPackage.0 as u32 {
            result.sockets = result.sockets.unwrap_or(0_u32).checked_add(1);
        } else if kind == RelationCache.0 as u32 {
            let cache = record.get(HEADER..)?;
            let level = *cache.get(LEVEL)? as usize;
            let bytes = u64::from(read_u32(cache, SIZE)?);
            if (1..=3).contains(&level) && bytes != 0 {
                let total = &mut result.cache_bytes[level - 1];
                *total = total.unwrap_or(0).checked_add(bytes);
            }
        }
    }
    Some(result)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct RamInventory {
    speed_mts: Option<u32>,
    slots_used: Option<u32>,
    slots_total: Option<u32>,
    form_factor: Option<&'static str>,
}

fn ram_inventory() -> Option<RamInventory> {
    // SAFETY: No buffer asks Windows for the size of its raw SMBIOS table.
    let requested = unsafe { GetSystemFirmwareTable(RSMB, 0, None) } as usize;
    if !(8..=MAX_SYSTEM_DATA_BYTES).contains(&requested) {
        return None;
    }
    let mut firmware = vec![0; requested];
    // SAFETY: The binding uses the writable byte slice length as the native buffer size.
    let returned = unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut firmware)) } as usize;
    let inventory = parse_ram_inventory(firmware.get(..returned)?);
    // The table can contain firmware identifiers. Only parsed RAM attributes leave this function.
    inventory
}

fn parse_ram_inventory(raw: &[u8]) -> Option<RamInventory> {
    const PHYSICAL_MEMORY_ARRAY: u8 = 16;
    const MEMORY_DEVICE: u8 = 17;
    const END_OF_TABLE: u8 = 127;
    const SYSTEM_MEMORY: u8 = 3;
    const LOGICAL_NONVOLATILE_DEVICE: u8 = 0x1f;
    let table_bytes = read_u32(raw, 4)? as usize;
    let modern_speed_units = (*raw.get(1)?, *raw.get(2)?) >= (3, 1);
    let mut table = raw.get(8..8_usize.checked_add(table_bytes)?)?;
    let mut arrays = BTreeMap::new();
    let mut devices = Vec::new();
    let mut device_handles = BTreeSet::new();

    loop {
        let kind = *table.first()?;
        let length = *table.get(1)? as usize;
        if length < 4 {
            return None;
        }
        let (record, strings) = table.split_at_checked(length)?;
        let end = strings.windows(2).position(|pair| pair == [0, 0])?;
        table = strings.get(end + 2..)?;
        if kind == END_OF_TABLE {
            break;
        }
        if kind == PHYSICAL_MEMORY_ARRAY && record.get(5) == Some(&SYSTEM_MEMORY) {
            if arrays
                .insert(read_u16(record, 2)?, read_u16(record, 0x0d)?)
                .is_some()
            {
                return None;
            }
        } else if kind == MEMORY_DEVICE && record.get(0x12) != Some(&LOGICAL_NONVOLATILE_DEVICE) {
            if !device_handles.insert(read_u16(record, 2)?) {
                return None;
            }
            devices.push(record);
        }
    }

    if arrays.is_empty() {
        return None;
    }
    let mut device_counts = BTreeMap::<u16, u32>::new();
    let mut counts_are_complete = true;
    let mut slots_used = 0_u32;
    let mut speeds = BTreeSet::new();
    let mut forms = BTreeSet::new();
    for record in devices {
        let array = read_u16(record, 4)?;
        if !arrays.contains_key(&array) {
            continue;
        }
        *device_counts.entry(array).or_default() += 1;
        match read_u16(record, 0x0c)? {
            0 => continue,
            0xffff => counts_are_complete = false,
            _ => slots_used += 1,
        }
        speeds.insert(configured_speed(record).filter(|_| modern_speed_units));
        forms.insert(record.get(0x0e).and_then(|code| form_factor(*code)));
    }
    counts_are_complete &= arrays
        .iter()
        .all(|(array, slots)| device_counts.get(array).copied() == Some(u32::from(*slots)));
    let slots_total = arrays.values().try_fold(0_u32, |sum, slots| {
        (*slots != 0)
            .then(|| sum.checked_add(u32::from(*slots)))
            .flatten()
    });
    Some(RamInventory {
        speed_mts: (speeds.len() == 1)
            .then(|| speeds.first().copied().flatten())
            .flatten(),
        slots_used: counts_are_complete.then_some(slots_used),
        slots_total,
        form_factor: (forms.len() == 1)
            .then(|| forms.first().copied().flatten())
            .flatten(),
    })
}

fn configured_speed(record: &[u8]) -> Option<u32> {
    match read_u16(record, 0x20)? {
        0 => None,
        0xffff => read_u32(record, 0x58).filter(|speed| (65_535..=0x7fff_ffff).contains(speed)),
        speed => Some(u32::from(speed)),
    }
}

fn form_factor(code: u8) -> Option<&'static str> {
    Some(match code {
        0x03 => "SIMM",
        0x04 => "SIP",
        0x05 => "Chip",
        0x06 => "DIP",
        0x07 => "ZIP",
        0x08 => "Proprietary card",
        0x09 => "DIMM",
        0x0a => "TSOP",
        0x0b => "Row of chips",
        0x0c => "RIMM",
        0x0d => "SODIMM",
        0x0e => "SRIMM",
        0x0f => "FB-DIMM",
        0x10 => "Die",
        0x11 => "CAMM",
        0x12 => "CUDIMM",
        0x13 => "CSODIMM",
        _ => return None,
    })
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smbios_table(records: &[&[u8]]) -> Vec<u8> {
        let mut result = vec![0, 3, 6, 0, 0, 0, 0, 0];
        for record in records
            .iter()
            .copied()
            .chain(std::iter::once(&[127, 4, 0, 0][..]))
        {
            result.extend_from_slice(record);
            result.extend_from_slice(&[0, 0]);
        }
        let length = (result.len() - 8) as u32;
        result[4..8].copy_from_slice(&length.to_le_bytes());
        result
    }

    fn memory_device(handle: u8, array: u8, size: u16, speed: u16, factor: u8) -> [u8; 34] {
        let mut device = [0_u8; 34];
        device[0] = 17;
        device[1] = device.len() as u8;
        device[2] = handle;
        device[4] = array;
        device[0x0c..0x0e].copy_from_slice(&size.to_le_bytes());
        device[0x0e] = factor;
        device[0x20..0x22].copy_from_slice(&speed.to_le_bytes());
        device
    }

    #[test]
    fn inventories_only_system_ram_and_preserves_empty_slots() {
        let system = [16, 15, 1, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 2, 0];
        let video = [16, 15, 2, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 1, 0];
        let used = memory_device(3, 1, 4096, 4800, 0x0b);
        let empty = memory_device(4, 1, 0, 0, 0);
        let graphics = memory_device(5, 2, 4096, 8000, 9);
        let raw = smbios_table(&[&system, &video, &used, &empty, &graphics]);
        assert_eq!(
            parse_ram_inventory(&raw),
            Some(RamInventory {
                speed_mts: Some(4800),
                slots_used: Some(1),
                slots_total: Some(2),
                form_factor: Some("Row of chips"),
            })
        );
        assert_eq!(parse_ram_inventory(&raw[..raw.len() - 1]), None);
    }

    #[test]
    fn mixed_memory_metadata_and_unknown_occupancy_remain_unavailable() {
        let array = [16, 15, 1, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 2, 0];
        let first = memory_device(2, 1, 4096, 4800, 0x0b);
        let second = memory_device(3, 1, 0xffff, 5600, 9);
        assert_eq!(
            parse_ram_inventory(&smbios_table(&[&array, &first, &second])),
            Some(RamInventory {
                slots_total: Some(2),
                ..Default::default()
            })
        );
    }

    #[test]
    fn topology_counts_packages_and_sums_distinct_cache_records() {
        fn record(kind: u32, level: u8, bytes: u32) -> [u8; 16] {
            let mut result = [0_u8; 16];
            result[0..4].copy_from_slice(&kind.to_le_bytes());
            result[4..8].copy_from_slice(&16_u32.to_le_bytes());
            result[8] = level;
            result[12..16].copy_from_slice(&bytes.to_le_bytes());
            result
        }
        let records = [
            record(RelationProcessorPackage.0 as u32, 0, 0),
            record(RelationCache.0 as u32, 1, 32_768),
            record(RelationCache.0 as u32, 1, 49_152),
            record(RelationCache.0 as u32, 3, 8_388_608),
        ]
        .concat();
        let parsed = parse_topology(&records).unwrap();
        assert_eq!(parsed.sockets, Some(1));
        assert_eq!(parsed.cache_bytes, [Some(81_920), None, Some(8_388_608)]);
        assert!(parse_topology(&records[..records.len() - 1]).is_none());
    }

    #[test]
    fn native_page_counts_and_clocks_preserve_unavailable_values() {
        assert_eq!(pages_to_bytes(2, 4096), Some(8192));
        assert_eq!(pages_to_bytes(0, 4096), Some(0));
        assert_eq!(pages_to_bytes(2, 0), None);
        let measured = |mhz| PROCESSOR_POWER_INFORMATION {
            CurrentMhz: mhz,
            ..Default::default()
        };
        assert_eq!(
            average_processor_mhz(&[measured(1000), measured(2000)]),
            Some(1500)
        );
        assert_eq!(average_processor_mhz(&[measured(1000), measured(0)]), None);
    }
}
