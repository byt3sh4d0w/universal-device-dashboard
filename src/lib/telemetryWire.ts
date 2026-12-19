import type { Device, InventoryEntry, Metric, Snapshot } from '../types/telemetry';

type Check = (value: unknown) => boolean;

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function fields(checks: Record<string, Check>): Check {
  const entries = Object.entries(checks);
  return (value) => record(value) && entries.every(([name, check]) => check(value[name]));
}

const string: Check = (value) => typeof value === 'string';
const number: Check = (value) => typeof value === 'number' && Number.isFinite(value);
const boolean: Check = (value) => typeof value === 'boolean';
const nullable = (check: Check): Check => (value) => value === null || check(value);
const optional = (check: Check): Check => (value) => value === undefined || check(value);
const list = (check: Check): Check => (value) => Array.isArray(value) && value.every(check);
const numeric = nullable(number);
const text = nullable(string);
function positiveInteger(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value > 0;
}
const metricFailures = new Set(['warming_up', 'unavailable', 'unsupported', 'permission_denied', 'error']);

function metric(check: Check): Check {
  return (value) => record(value) && text(value.reason) && (
    value.status === 'ok'
      ? check(value.value)
      : typeof value.status === 'string' && metricFailures.has(value.status) && value.value === null
  );
}

const device = fields({
  id: string, name: string, os: string, platform: string,
  connection: (value) => value === 'local', status: (value) => value === 'online',
} satisfies Record<keyof Device, Check>);
const disks = list(fields({
  id: string, name: string, mountPoint: string, fileSystem: string, totalBytes: number, availableBytes: number,
}));
const network = list(fields({
  name: string, receivedBytes: number, transmittedBytes: number,
  receiveBytesPerSecond: numeric, transmitBytesPerSecond: numeric,
}));
const processes = list(fields({
  pid: number, startTime: number, name: string, cpuPercent: numeric, memoryBytes: numeric, status: string,
  ppid: optional(numeric), exePath: optional(text), user: optional(text), threadCount: optional(numeric),
  diskReadBytesPerSec: optional(numeric), diskWriteBytesPerSec: optional(numeric),
  iconKey: optional(text), isForeground: optional(nullable(boolean)), isProtected: optional(boolean),
}));
const gpu = list(fields({
  id: string, name: string, usagePercent: numeric, dedicatedTotalBytes: numeric, dedicatedUsedBytes: numeric,
  sharedTotalBytes: numeric, sharedUsedBytes: numeric,
  engines: optional(list(fields({ name: string, usagePercent: number }))),
  driverVersion: optional(text), driverDate: optional(text), directxVersion: optional(text),
  physicalLocation: optional(text), temperatureCelsius: optional(numeric),
}));
const cpuDetails = fields({
  currentMhz: numeric, baseMhz: numeric, sockets: numeric, processCount: numeric, threadCount: numeric,
  handleCount: numeric, virtualizationEnabled: nullable(boolean), l1CacheBytes: numeric,
  l2CacheBytes: numeric, l3CacheBytes: numeric,
});
const memoryDetails = fields({
  installedBytes: numeric, hardwareReservedBytes: numeric, commitUsedBytes: numeric, commitLimitBytes: numeric,
  cacheBytes: numeric, pagedPoolBytes: numeric, nonpagedPoolBytes: numeric, speedMts: numeric, slotsUsed: numeric,
  slotsTotal: numeric, formFactor: text, compressedBytes: numeric,
});
const storageActivity = list(fields({
  id: string, name: string, capacityBytes: numeric, activePercent: numeric, responseMs: numeric,
  readBytesPerSecond: numeric, writeBytesPerSecond: numeric, systemDisk: nullable(boolean),
  pageFile: nullable(boolean), mediaType: text,
}));
const networkDetails = list(fields({
  name: string, description: text, connectionType: text, ssid: text, ipv4: list(string), ipv6: list(string),
  signalPercent: numeric, linkReceiveBitsPerSecond: numeric, linkTransmitBitsPerSecond: numeric,
}));
const capabilities = list(fields({
  id: string, reason: text, status: (value) =>
    value === 'supported' || value === 'unsupported' || value === 'unavailable',
}));

const inventory = metric(list(fields({
  id: string, name: string, detail: text, state: text,
} satisfies Record<keyof InventoryEntry, Check>)));

const snapshot = fields({
  schemaVersion: (value) => value === 1,
  sampledAtMs: (value) => positiveInteger(value) && value <= 8_640_000_000_000_000,
  sequence: positiveInteger,
  device,
  cpu: metric(fields({ usagePercent: number, logicalCores: number, perCorePercent: list(number) })),
  memory: metric(fields({
    totalBytes: number, availableBytes: number, usedBytes: number, swapTotalBytes: numeric, swapUsedBytes: numeric,
  })),
  disks: metric(disks), network: metric(network), processes: metric(processes), uptimeSeconds: metric(number),
  hardware: metric(fields({
    cpuBrand: text, cpuVendor: text, physicalCores: numeric, logicalProcessors: numeric,
    architecture: string, osVersion: text,
  })),
  gpu: metric(gpu), capabilities,
  cpuDetails: optional(nullable(cpuDetails)), memoryDetails: optional(nullable(memoryDetails)),
  storageActivity: optional(nullable(storageActivity)), networkDetails: optional(nullable(networkDetails)),
  powerWatts: optional(numeric),
  selfStats: optional(nullable(fields({
    rssBytes: number, cpuPercent: numeric, threadCount: numeric,
  }))),
} satisfies Record<keyof Snapshot, Check>);

function isSnapshot(value: unknown): value is Snapshot {
  return snapshot(value);
}

function isDeviceList(value: unknown): value is Device[] {
  return Array.isArray(value) && value.every(device);
}

export function readSnapshotResponse(value: unknown): Snapshot | null {
  if (value === null || isSnapshot(value)) return value;
  throw new Error('Invalid telemetry snapshot response');
}

export function readDeviceResponse(value: unknown): Device[] {
  if (isDeviceList(value)) return value;
  throw new Error('Invalid local device response');
}

function isInventoryResponse(value: unknown): value is Metric<InventoryEntry[]> {
  return inventory(value);
}

export function readInventoryResponse(value: unknown): Metric<InventoryEntry[]> {
  if (isInventoryResponse(value)) return value;
  throw new Error('Invalid inventory response');
}
