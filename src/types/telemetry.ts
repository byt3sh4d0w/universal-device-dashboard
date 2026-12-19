export type MetricStatus =
  | 'ok'
  | 'warming_up'
  | 'unavailable'
  | 'unsupported'
  | 'permission_denied'
  | 'error';

export interface Metric<T> {
  status: MetricStatus;
  value: T | null;
  reason: string | null;
}

export interface InventoryEntry {
  id: string;
  name: string;
  detail: string | null;
  state: string | null;
}

export interface Device {
  id: string;
  name: string;
  os: string;
  platform: string;
  connection: 'local';
  status: 'online';
}

export interface Cpu {
  usagePercent: number;
  logicalCores: number;
  perCorePercent: number[];
}

export interface Memory {
  totalBytes: number;
  availableBytes: number;
  usedBytes: number;
  swapTotalBytes: number | null;
  swapUsedBytes: number | null;
}

export interface Disk {
  id: string;
  name: string;
  mountPoint: string;
  fileSystem: string;
  totalBytes: number;
  availableBytes: number;
}

export interface Network {
  name: string;
  receivedBytes: number;
  transmittedBytes: number;
  receiveBytesPerSecond: number | null;
  transmitBytesPerSecond: number | null;
}

export type PerformanceMode = 'live' | 'balanced' | 'ultra_light' | 'background';

export interface SelfStats {
  rssBytes: number;
  cpuPercent: number | null;
  threadCount: number | null;
}

export interface Process {
  pid: number;
  startTime: number;
  name: string;
  cpuPercent: number | null;
  memoryBytes: number | null;
  status: string;
  ppid?: number | null;
  exePath?: string | null;
  user?: string | null;
  threadCount?: number | null;
  diskReadBytesPerSec?: number | null;
  diskWriteBytesPerSec?: number | null;
  iconKey?: string | null;
  isForeground?: boolean | null;
  isProtected?: boolean;
}

export interface Hardware {
  cpuBrand: string | null;
  cpuVendor: string | null;
  physicalCores: number | null;
  logicalProcessors: number | null;
  architecture: string;
  osVersion: string | null;
}

export interface Gpu {
  id: string;
  name: string;
  usagePercent: number | null;
  dedicatedTotalBytes: number | null;
  dedicatedUsedBytes: number | null;
  sharedTotalBytes: number | null;
  sharedUsedBytes: number | null;
  engines?: { name: string; usagePercent: number }[];
  driverVersion?: string | null;
  driverDate?: string | null;
  directxVersion?: string | null;
  physicalLocation?: string | null;
  temperatureCelsius?: number | null;
}

export interface CpuDetails {
  currentMhz: number | null;
  baseMhz: number | null;
  sockets: number | null;
  processCount: number | null;
  threadCount: number | null;
  handleCount: number | null;
  virtualizationEnabled: boolean | null;
  l1CacheBytes: number | null;
  l2CacheBytes: number | null;
  l3CacheBytes: number | null;
}

export interface MemoryDetails {
  installedBytes: number | null;
  hardwareReservedBytes: number | null;
  commitUsedBytes: number | null;
  commitLimitBytes: number | null;
  cacheBytes: number | null;
  pagedPoolBytes: number | null;
  nonpagedPoolBytes: number | null;
  speedMts: number | null;
  slotsUsed: number | null;
  slotsTotal: number | null;
  formFactor: string | null;
  compressedBytes: number | null;
}

export interface StorageActivity {
  id: string;
  name: string;
  capacityBytes: number | null;
  activePercent: number | null;
  responseMs: number | null;
  readBytesPerSecond: number | null;
  writeBytesPerSecond: number | null;
  systemDisk: boolean | null;
  pageFile: boolean | null;
  mediaType: string | null;
}

export interface NetworkDetails {
  name: string;
  description: string | null;
  connectionType: string | null;
  ssid: string | null;
  ipv4: string[];
  ipv6: string[];
  signalPercent: number | null;
  linkReceiveBitsPerSecond: number | null;
  linkTransmitBitsPerSecond: number | null;
}

export interface Capability {
  id: string;
  status: 'supported' | 'unsupported' | 'unavailable';
  reason: string | null;
}

export interface Snapshot {
  schemaVersion: 1;
  sampledAtMs: number;
  sequence: number;
  device: Device;
  cpu: Metric<Cpu>;
  memory: Metric<Memory>;
  disks: Metric<Disk[]>;
  network: Metric<Network[]>;
  processes: Metric<Process[]>;
  uptimeSeconds: Metric<number>;
  hardware: Metric<Hardware>;
  gpu: Metric<Gpu[]>;
  cpuDetails?: CpuDetails | null;
  memoryDetails?: MemoryDetails | null;
  storageActivity?: StorageActivity[] | null;
  networkDetails?: NetworkDetails[] | null;
  powerWatts?: number | null;
  selfStats?: SelfStats | null;
  capabilities: Capability[];
}
