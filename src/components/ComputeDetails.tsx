import { useState } from 'react';
import { formatBytes, formatPercent } from '../lib/format';
import { metricValue, percentOf } from '../lib/telemetry';
import { bytePair, DetailChart, DetailSelector, quantity, StatPanel, yesNo } from './DetailTelemetry';
import { Panel } from './Panel';
import { MetricState } from './Status';
import { Gauge } from './TelemetryPages';
import type { ResourceData } from './ResourceCards';

const cpuSeries = [{ key: 'cpu', label: 'Utilization' }] as const;
const memorySeries = [{ key: 'memory', label: 'Physical memory used' }] as const;
const standardEngines = ['3D', 'Copy', 'Video Decode', 'Video Processing'];
const ghz = (mhz: number | null | undefined) => mhz == null ? null : `${(mhz / 1_000).toFixed(2)} GHz`;

function uptimeClock(seconds: number | null) {
  if (seconds === null) return null;
  const parts = [Math.floor(seconds / 86_400), Math.floor(seconds / 3_600) % 24,
    Math.floor(seconds / 60) % 60, seconds % 60];
  return parts.map((value, index) => index ? String(value).padStart(2, '0') : value).join(':');
}

export function CpuDetailPage({ data }: { data: ResourceData }) {
  const { snapshot } = data;
  const cpu = metricValue(snapshot?.cpu);
  const hardware = metricValue(snapshot?.hardware);
  const details = snapshot?.cpuDetails;
  return <div className="detail-grid detail-pairs">
    <DetailChart title={hardware?.cpuBrand ?? 'CPU utilization'} data={data} series={[...cpuSeries]} current={cpu?.usagePercent ?? null} />
    <StatPanel title="CPU activity" items={[
      ['Utilization', formatPercent(cpu?.usagePercent)],
      ['Reported speed', ghz(details?.currentMhz)],
      ['Processes', quantity(details?.processCount)], ['Threads', quantity(details?.threadCount)],
      ['Handles', quantity(details?.handleCount)], ['Uptime (d:hh:mm:ss)', uptimeClock(metricValue(snapshot?.uptimeSeconds))],
    ]} />
    <StatPanel title="Processor specifications" items={[
      ['Base speed', ghz(details?.baseMhz)],
      ['Sockets', quantity(details?.sockets)], ['Cores', quantity(hardware?.physicalCores)],
      ['Logical processors', quantity(hardware?.logicalProcessors ?? cpu?.logicalCores)],
      ['Virtualization in firmware', yesNo(details?.virtualizationEnabled, 'Enabled', 'Disabled')],
      ['L1 cache', formatBytes(details?.l1CacheBytes)], ['L2 cache', formatBytes(details?.l2CacheBytes)],
      ['L3 cache', formatBytes(details?.l3CacheBytes)],
    ]} />
    <Panel title="Logical processors">
      {cpu?.perCorePercent.length ? <div className="core-list">{cpu.perCorePercent.map((value, index) => (
        <div key={index}><span>CPU {index + 1}</span><Gauge label={`CPU ${index + 1} utilization`} value={value} /></div>
      ))}</div> : <MetricState metric={snapshot?.cpu} empty="No per-core readings reported" />}
    </Panel>
  </div>;
}

export function MemoryDetailPage({ data }: { data: ResourceData }) {
  const memory = metricValue(data.snapshot?.memory);
  const details = data.snapshot?.memoryDetails;
  const used = memory ? percentOf(memory.usedBytes, memory.totalBytes) : null;
  const compressed = details?.compressedBytes;
  const windows = data.snapshot?.device.platform === 'windows';
  return <div className="detail-grid detail-pairs">
    <DetailChart title="Memory usage" data={data} series={[...memorySeries]} current={used} />
    <Panel title="Memory composition">
      {memory && used !== null ? <>
        <progress className="memory-composition" aria-label="Percentage of physical RAM in use" max={100} value={used} />
        <div className="memory-composition-legend"><span>{formatBytes(memory.usedBytes)} in use</span><span>{formatBytes(memory.availableBytes)} available</span></div>
      </> : <MetricState metric={data.snapshot?.memory} />}
    </Panel>
    <StatPanel title="Memory accounting" items={[
      ['In use', formatBytes(memory?.usedBytes)], ['Compressed', formatBytes(compressed)],
      ['Available', formatBytes(memory?.availableBytes)],
      [windows ? 'Committed' : 'Swap used / capacity', windows ? bytePair(details?.commitUsedBytes, details?.commitLimitBytes) : bytePair(memory?.swapUsedBytes, memory?.swapTotalBytes)],
      ['System cache', formatBytes(details?.cacheBytes)], ['Paged pool', formatBytes(details?.pagedPoolBytes)],
      ['Non-paged pool', formatBytes(details?.nonpagedPoolBytes)],
    ]} />
    <StatPanel title="Memory hardware" items={[
      ['OS-visible RAM', formatBytes(memory?.totalBytes)], ['Installed RAM', formatBytes(details?.installedBytes)],
      ['Speed', quantity(details?.speedMts, ' MT/s')],
      ['Slots used', details?.slotsUsed != null && details.slotsTotal != null ? `${details.slotsUsed} of ${details.slotsTotal}` : quantity(details?.slotsUsed)],
      ['Form factor', details?.formFactor], ['Hardware reserved', formatBytes(details?.hardwareReservedBytes)],
    ]} />
  </div>;
}

export function GpuDetailPage({ data }: { data: ResourceData }) {
  const [selectedId, setSelectedId] = useState('');
  const gpus = metricValue(data.snapshot?.gpu);
  const gpu = gpus?.find((adapter) => adapter.id === selectedId) ?? gpus?.[0];
  if (!gpu) return <Panel title="Graphics adapters"><MetricState metric={data.snapshot?.gpu} empty="No graphics adapters reported" /></Panel>;
  const { id } = gpu;
  const engines = [...new Set([...standardEngines, ...(gpu.engines ?? []).map((engine) => engine.name)])];
  return <div className="stack">
    {gpus && gpus.length > 1 && <DetailSelector label="Graphics adapter" options={gpus} value={id} change={setSelectedId} />}
    <div className="detail-grid detail-pairs gpu-engine-grid">
      {engines.map((engine) => <DetailChart key={engine} title={engine} data={data} compact
        current={gpu.engines?.find(({ name }) => name === engine)?.usagePercent ?? null}
        series={[{ key: engine, label: engine, read: (point) => point.graphics?.get(id)?.engines.get(engine) ?? null }]} />)}
    </div>
    <div className="detail-grid detail-pairs">
      <DetailChart title="Dedicated GPU memory" data={data} kind="bytes" current={gpu.dedicatedUsedBytes} maximum={gpu.dedicatedTotalBytes} compact
        series={[{ key: 'dedicated', label: 'Dedicated memory', read: (point) => point.graphics?.get(id)?.dedicated ?? null }]} />
      <DetailChart title="Shared GPU memory" data={data} kind="bytes" current={gpu.sharedUsedBytes} maximum={gpu.sharedTotalBytes} compact
        series={[{ key: 'shared', label: 'Shared memory', read: (point) => point.graphics?.get(id)?.shared ?? null }]} />
    </div>
    <div className="detail-grid detail-pairs">
      <StatPanel title={gpu.name} items={[
        ['Utilization', gpu.engines?.some((e) => e.name.includes('RC6 estimate')) && gpu.usagePercent != null
          ? `${formatPercent(gpu.usagePercent)} (RC6 estimate)` : formatPercent(gpu.usagePercent)],
        ['Temperature', quantity(gpu.temperatureCelsius, ' °C')],
        ['Dedicated memory used / capacity', bytePair(gpu.dedicatedUsedBytes, gpu.dedicatedTotalBytes)],
        ['Shared memory used / limit', bytePair(gpu.sharedUsedBytes, gpu.sharedTotalBytes)],
      ]} />
      <StatPanel title="Driver and hardware" items={[
        ['Driver version', gpu.driverVersion], ['Driver date', gpu.driverDate], ['DirectX version', gpu.directxVersion],
        ['Physical location', gpu.physicalLocation, true],
      ]} />
    </div>
  </div>;
}
