import { ChevronRight, Cpu, HardDrive, MemoryStick, Monitor, Network } from 'lucide-react';
import { lazy, Suspense } from 'react';
import type { ReactNode } from 'react';
import { formatBytes, formatPercent, formatRate } from '../lib/format';
import type { Preferences } from '../lib/settings';
import { busiestGpu, metricValue, percentOf, primaryDisk, totalRate } from '../lib/telemetry';
import type { HistoryPoint } from '../lib/telemetry';
import type { Metric, Snapshot } from '../types/telemetry';
import type { ChartSeries } from './HistoryChart';
import { MetricBadge } from './Status';

export type Resource = 'cpu' | 'memory' | 'gpu' | 'storage' | 'network';

const HistoryChart = lazy(() => import('./HistoryChart'));

const chartSettings = {
  cpu: { icon: Cpu, title: 'CPU', series: [{ key: 'cpu', label: 'CPU' }], kind: 'percent' },
  memory: { icon: MemoryStick, title: 'Memory', series: [{ key: 'memory', label: 'Memory' }], kind: 'percent' },
  gpu: { icon: Monitor, title: 'GPU', series: [{ key: 'gpu', label: 'Busiest reporting GPU' }], kind: 'percent' },
  storage: { icon: HardDrive, title: 'Storage', series: [{ key: 'storage', label: 'Capacity in use or reserved' }], kind: 'percent' },
  network: { icon: Network, title: 'Network', series: [{ key: 'rx', label: 'Receive' }, { key: 'tx', label: 'Transmit' }], kind: 'rate' },
} satisfies Record<Resource, {
  icon: typeof Cpu;
  title: string;
  series: ChartSeries[];
  kind: 'percent' | 'rate';
}>;

function resourceReading(resource: Resource, snapshot: Snapshot | null): {
  metric?: Metric<unknown>;
  value: string;
  description: ReactNode;
  hasValue: boolean;
} {
  switch (resource) {
    case 'cpu': {
      const cpu = metricValue(snapshot?.cpu);
      return {
        metric: snapshot?.cpu,
        value: formatPercent(cpu?.usagePercent),
        hasValue: !!cpu,
        description: <CpuDescription snapshot={snapshot} />,
      };
    }
    case 'memory': {
      const memory = metricValue(snapshot?.memory);
      const usage = memory ? percentOf(memory.usedBytes, memory.totalBytes) : null;
      return {
        metric: snapshot?.memory,
        value: formatPercent(usage),
        hasValue: usage !== null,
        description: memory ? <>
          <span>{formatBytes(memory.usedBytes)} / {formatBytes(memory.totalBytes)} used</span><br />
          <span>{formatBytes(memory.availableBytes)} available</span>
        </> : 'Physical memory used',
      };
    }
    case 'gpu': {
      const gpu = busiestGpu(snapshot);
      const total = gpu?.dedicatedTotalBytes;
      const isRc6Est = gpu?.engines?.some((e) => e.name.includes('RC6 estimate')) ?? false;
      const pct = formatPercent(gpu?.usagePercent);
      return {
        metric: snapshot?.gpu,
        value: isRc6Est && gpu?.usagePercent != null ? `${pct} (est.)` : pct,
        hasValue: gpu?.usagePercent != null,
        description: gpu ? <>
          <span className="resource-model">{gpu.name}</span>
          {isRc6Est && <span className="resource-stat">RC6 C-state activity estimate</span>}
          {total != null && <span className="resource-stat">{gpu.dedicatedUsedBytes == null ? '' : `${formatBytes(gpu.dedicatedUsedBytes)} / `}{formatBytes(total)} dedicated</span>}
          {gpu.sharedUsedBytes != null && <span className="resource-stat">{formatBytes(gpu.sharedUsedBytes)} shared in use</span>}
        </> : 'Graphics utilization',
      };
    }
    case 'storage': {
      const disk = primaryDisk(snapshot);
      const used = disk ? disk.totalBytes - disk.availableBytes : null;
      return {
        metric: snapshot?.disks,
        value: formatPercent(disk && used !== null ? percentOf(used, disk.totalBytes) : null),
        hasValue: !!disk,
        description: disk ? `${disk.mountPoint} · ${formatBytes(used)} used or reserved` : 'Mounted filesystem capacity',
      };
    }
    case 'network': {
      const network = metricValue(snapshot?.network);
      const rx = totalRate(network, 'receiveBytesPerSecond');
      const tx = totalRate(network, 'transmitBytesPerSecond');
      return {
        metric: snapshot?.network,
        value: formatRate(rx),
        hasValue: rx !== null,
        description: network?.length ? <>↓ receive · ↑ {formatRate(tx)}</> : 'Aggregate interface traffic',
      };
    }
  }
}

function CpuDescription({ snapshot }: { snapshot: Snapshot | null }) {
  const hardware = metricValue(snapshot?.hardware);
  const logical = hardware?.logicalProcessors ?? metricValue(snapshot?.cpu)?.logicalCores;
  const details = [
    hardware?.physicalCores != null ? `${hardware.physicalCores} cores` : null,
    logical != null ? `${logical} logical processors` : null,
    hardware?.architecture,
  ].filter(Boolean).join(' · ');
  return <>
    {hardware?.cpuBrand && <span className="resource-model">{hardware.cpuBrand}</span>}
    {details || 'Total utilization'}
  </>;
}

export interface ResourceData {
  snapshot: Snapshot | null;
  history: HistoryPoint[];
  end: number;
  preferences: Preferences;
}

export function ResourceCard({ resource, data, open, large = false, showScale = false }: {
  resource: Resource;
  data: ResourceData;
  open?: () => void;
  large?: boolean;
  showScale?: boolean;
}) {
  const { icon: Icon, title, series, kind } = chartSettings[resource];
  const reading = resourceReading(resource, data.snapshot);
  const minutes = data.preferences.historyMinutes;
  return (
    <section className={`panel resource-card ${large ? 'resource-large' : ''}`} aria-label={title}>
      <div className="resource-plot">
        <Suspense fallback={<div className="history-chart" aria-hidden="true" />}>
          <HistoryChart
            history={data.history}
            series={series}
            end={data.end}
            kind={kind}
            minutes={minutes}
            theme={data.preferences.theme}
            showScale={showScale}
            label={`${title} over the last ${minutes} minutes in ${kind === 'rate' ? 'bytes per second' : 'percent'}. Current reading ${reading.value === '—' ? 'unavailable' : reading.value}.`}
          />
        </Suspense>
        <div className="chart-caption"><span>−{minutes} min</span><span>Latest sample</span></div>
      </div>
      <div className="resource-copy">
        <h2><Icon size={15} aria-hidden="true" />{title}</h2>
        <div className="resource-value">{reading.value}</div>
        <p className="resource-meta">{reading.description}</p>
        {!reading.hasValue && (
          reading.metric?.status === 'ok'
            ? <p className="resource-state">{resource === 'network' ? 'Rate unavailable' : 'Reading unavailable'}</p>
            : <MetricBadge metric={reading.metric} />
        )}
        {open && <button className="text-button" type="button" aria-label={`Open ${title.toLowerCase()} details`} onClick={open}><span>Details</span><ChevronRight size={13} aria-hidden="true" /></button>}
      </div>
    </section>
  );
}
