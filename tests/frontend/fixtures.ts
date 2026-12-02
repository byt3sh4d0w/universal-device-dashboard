import type { Metric, Process, Snapshot } from '../../src/types/telemetry';

export function ok<T>(value: T): Metric<T> {
  return { status: 'ok', value, reason: null };
}

export function makeProcess(overrides: Partial<Process> = {}): Process {
  return {
    pid: 42,
    startTime: 100,
    name: 'terminal',
    cpuPercent: 4,
    memoryBytes: 8192,
    status: 'running',
    ...overrides,
  };
}

export function makeSnapshot(overrides: Partial<Snapshot> = {}): Snapshot {
  return {
    schemaVersion: 1,
    sampledAtMs: 60_000,
    sequence: 1,
    device: { id: 'local', name: 'Test host', os: 'Test Linux', platform: 'linux', connection: 'local', status: 'online' },
    cpu: ok({ usagePercent: 12, logicalCores: 2, perCorePercent: [10, 14] }),
    memory: ok({ totalBytes: 10_000, usedBytes: 2_500, availableBytes: 7_500, swapTotalBytes: null, swapUsedBytes: null }),
    disks: ok([{ id: 'mount', name: 'test mount', mountPoint: '/', fileSystem: 'ext4', totalBytes: 1_000, availableBytes: 250 }]),
    network: ok([{ name: 'eth0', receivedBytes: 1_000, transmittedBytes: 500, receiveBytesPerSecond: 25, transmitBytesPerSecond: 5 }]),
    processes: ok([makeProcess()]),
    hardware: ok({ architecture: 'x86_64', cpuBrand: 'Test CPU', cpuVendor: 'Test vendor', physicalCores: 1, logicalProcessors: 2, osVersion: 'test' }),
    gpu: { status: 'unsupported', value: null, reason: 'Unavailable on this test platform' },
    uptimeSeconds: ok(0),
    capabilities: [],
    ...overrides,
  };
}
