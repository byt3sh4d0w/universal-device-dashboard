import type { Metric, Network, Snapshot } from '../types/telemetry';
import type { Preferences } from './settings';

export const MAX_HISTORY = 300;
const MAX_ALERTS = 100;

export function metricValue<T>(metric?: Metric<T>): T | null {
  return metric?.status === 'ok' ? metric.value : null;
}

export function percentOf(part: number, total: number): number | null {
  return total > 0 ? 100 * part / total : null;
}

type NetworkRate = 'receiveBytesPerSecond' | 'transmitBytesPerSecond';

export function totalRate(network: Network[] | null, key: NetworkRate): number | null {
  // A missing interface rate would make the aggregate an unknown lower bound.
  if (!network?.length) return null;
  let total = 0;
  for (const adapter of network) {
    if (adapter[key] === null) return null;
    total += adapter[key];
  }
  return total;
}

export interface HistoryPoint {
  time: number;
  cpu: number | null;
  memory: number | null;
  gpu: number | null;
  storage: number | null;
  rx: number | null;
  tx: number | null;
  graphics?: ReadonlyMap<string, { engines: ReadonlyMap<string, number>; shared: number | null; dedicated: number | null }>;
  diskActivity?: ReadonlyMap<string, { active: number | null; read: number | null; write: number | null }>;
  interfaceRates?: ReadonlyMap<string, { rx: number | null; tx: number | null }>;
}

export function readings(sample: Snapshot): HistoryPoint {
  const memory = metricValue(sample.memory);
  const network = metricValue(sample.network);
  // Chart a single stable mount to avoid double-counting shared filesystems.
  const disk = primaryDisk(sample);
  return {
    time: sample.sampledAtMs,
    cpu: metricValue(sample.cpu)?.usagePercent ?? null,
    memory: memory ? percentOf(memory.usedBytes, memory.totalBytes) : null,
    gpu: busiestGpu(sample)?.usagePercent ?? null,
    storage: disk ? percentOf(disk.totalBytes - disk.availableBytes, disk.totalBytes) : null,
    rx: totalRate(network, 'receiveBytesPerSecond'),
    tx: totalRate(network, 'transmitBytesPerSecond'),
    graphics: new Map(metricValue(sample.gpu)?.slice(0, 8).map((gpu) => [gpu.id, {
      engines: new Map(gpu.engines?.slice(0, 16).map((engine) => [engine.name, engine.usagePercent])),
      shared: gpu.sharedUsedBytes,
      dedicated: gpu.dedicatedUsedBytes,
    }])),
    diskActivity: new Map(sample.storageActivity?.slice(0, 16).map((disk) => [disk.id, {
      active: disk.activePercent, read: disk.readBytesPerSecond, write: disk.writeBytesPerSecond,
    }])),
    interfaceRates: new Map(network?.slice(0, 32).map((adapter) => [adapter.name, {
      rx: adapter.receiveBytesPerSecond, tx: adapter.transmitBytesPerSecond,
    }])),
  };
}

export function busiestGpu(sample?: Snapshot | null) {
  const adapters = metricValue(sample?.gpu);
  return adapters?.reduce<(typeof adapters)[number] | undefined>((busiest, adapter) => {
    if (!busiest || (adapter.usagePercent ?? -1) > (busiest.usagePercent ?? -1)) return adapter;
    return busiest;
  }, undefined);
}

export function primaryDisk(sample?: Snapshot | null) {
  const disks = metricValue(sample?.disks);
  return disks?.reduce<(typeof disks)[number] | undefined>((primary, disk) => {
    if (disk.totalBytes <= 0) return primary;
    if (!primary || disk.mountPoint.localeCompare(primary.mountPoint) < 0) return disk;
    return primary;
  }, undefined);
}

export function trimHistory(
  history: HistoryPoint[],
  now: number,
  historyMinutes: number,
) {
  const earliest = now - historyMinutes * 60_000;
  return history.filter((point) => point.time >= earliest).slice(-MAX_HISTORY);
}

export interface AlertEvent {
  sequence: number;
  time: number;
  metric: 'cpu' | 'memory';
  threshold: number;
  value: number;
}

interface TelemetryData {
  snapshot: Snapshot | null;
  history: HistoryPoint[];
  alerts: AlertEvent[];
  storageMountId: string | null;
  aboveThreshold: Record<AlertEvent['metric'], boolean>;
}

export const initialData: TelemetryData = {
  snapshot: null,
  history: [],
  alerts: [],
  storageMountId: null,
  aboveThreshold: { cpu: false, memory: false },
};

const alertMetrics = ['cpu', 'memory'] as const;

export function acceptSnapshot(
  current: TelemetryData,
  sample: Snapshot,
  preferences: Preferences,
): TelemetryData {
  const previous = current.snapshot;
  const sameDevice = previous?.device.id === sample.device.id;
  if (sameDevice && sample.sequence === previous.sequence) return current;
  const base = sameDevice && sample.sequence > previous.sequence ? current : initialData;
  const point = readings(sample);
  let history = base.history;
  const last = history.at(-1);
  if (last && point.time < last.time) history = [];
  else if (last && point.time - last.time > Math.max(2_500, preferences.refreshSeconds * 2_000)) {
    history = [...history, {
      time: last.time + 1,
      cpu: null,
      memory: null,
      gpu: null,
      storage: null,
      rx: null,
      tx: null,
    }];
  }

  // Change the plotted mount only after clearing comparisons with the old one.
  const storageMountId = primaryDisk(sample)?.id ?? base.storageMountId;
  const mountChanged = base.storageMountId !== null && base.storageMountId !== storageMountId;
  if (mountChanged) history = history.map((item) => ({ ...item, storage: null }));
  const aboveThreshold = { ...base.aboveThreshold };
  const newAlerts: AlertEvent[] = [];
  for (const metric of alertMetrics) {
    const value = point[metric];
    if (value === null) continue;
    const threshold = metric === 'cpu' ? preferences.cpuThreshold : preferences.memoryThreshold;
    const above = value >= threshold;
    if (above && !aboveThreshold[metric]) {
      newAlerts.push({ sequence: sample.sequence, time: point.time, metric, threshold, value });
    }
    aboveThreshold[metric] = above;
  }

  return {
    snapshot: sample,
    history: trimHistory([...history, point], point.time, preferences.historyMinutes),
    alerts: [...base.alerts, ...newAlerts].slice(-MAX_ALERTS),
    storageMountId,
    aboveThreshold,
  };
}

export function isStale(sampledAtMs: number, now: number, refreshSeconds: number) {
  return now - sampledAtMs >= Math.max(5_000, refreshSeconds * 3_000);
}
