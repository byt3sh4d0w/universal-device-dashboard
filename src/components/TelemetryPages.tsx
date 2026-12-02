import { Bell, Cpu, HardDrive, Monitor, Plug, ShieldCheck } from 'lucide-react';
import type { ReactNode } from 'react';
import { formatBytes, formatPercent, formatRate, formatTime, formatUptime } from '../lib/format';
import type { Preferences } from '../lib/settings';
import { metricValue, percentOf } from '../lib/telemetry';
import type { AlertEvent } from '../lib/telemetry';
import type { Capability, Device, Snapshot } from '../types/telemetry';
import { Panel } from './Panel';
import { ResourceCard } from './ResourceCards';
import type { Resource, ResourceData } from './ResourceCards';
import { MetricState, StatusBadge } from './Status';

export function Gauge({ label, value }: { label: string; value: number | null }) {
  return value === null ? <span>Unavailable</span> : (
    <div className="gauge">
      <progress aria-label={label} max={100} value={Math.max(0, Math.min(100, value))} />
      <span>{formatPercent(value)}</span>
    </div>
  );
}

export function Facts({ values }: { values: [string, ReactNode][] }) {
  return (
    <dl className="fact-list">
      {values.map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value ?? '—'}</dd></div>)}
    </dl>
  );
}

export function SystemPage({ snapshot, device, openHardware }: {
  snapshot: Snapshot | null;
  device: Device | undefined;
  openHardware: () => void;
}) {
  const hardware = metricValue(snapshot?.hardware);
  const memory = metricValue(snapshot?.memory);
  const cpu = metricValue(snapshot?.cpu);
  const graphics = metricValue(snapshot?.gpu);
  const uptime = metricValue(snapshot?.uptimeSeconds);
  return (
    <div className="detail-grid">
      <Panel title="Device and operating system">
        <Facts values={[
          ['Device', device?.name],
          ['Operating system', device?.os],
          ['OS version', hardware?.osVersion],
          ['Architecture', hardware?.architecture],
          ['Uptime', formatUptime(uptime)],
          ['Connection', device?.connection === 'local' ? 'Local device' : null],
          ['Last sample', snapshot ? formatTime(snapshot.sampledAtMs) : null],
        ]} />
      </Panel>
      <Panel title="Processor and memory" action={<button className="text-button" type="button" onClick={openHardware}>Hardware details</button>}>
        <Facts values={[
          ['Processor', hardware?.cpuBrand],
          ['CPU vendor ID', hardware?.cpuVendor],
          ['Physical cores', hardware?.physicalCores],
          ['Logical processors', hardware?.logicalProcessors ?? cpu?.logicalCores],
          ['Physical RAM', formatBytes(memory?.totalBytes)],
          ['RAM available', formatBytes(memory?.availableBytes)],
        ]} />
      </Panel>
      <Panel title="Local resources">
        <Facts values={[
          ['Graphics adapters', graphics?.length ? graphics.map((gpu) => gpu.name).join(', ') : 'Unavailable'],
          ['Mounted volumes', metricValue(snapshot?.disks)?.length],
          ['Network interfaces', metricValue(snapshot?.network)?.length],
          ['Reported processes', metricValue(snapshot?.processes)?.length],
        ]} />
      </Panel>
    </div>
  );
}

const performanceResources: Resource[] = ['cpu', 'memory', 'gpu', 'storage', 'network'];

export function PerformancePage({ data, openResource }: {
  data: ResourceData;
  openResource: (resource: Resource) => void;
}) {
  const cpu = metricValue(data.snapshot?.cpu);
  const memory = metricValue(data.snapshot?.memory);
  const windows = data.snapshot?.device.platform.toLowerCase() === 'windows';

  return (
    <div className="stack">
      <div className="performance-grid">
        {performanceResources.map((resource) => (
          <ResourceCard key={resource} resource={resource} data={data} open={() => openResource(resource)} large showScale />
        ))}
      </div>
      <div className="detail-grid">
        <div>
          <Panel title="Logical processors">
            {cpu?.perCorePercent.length ? (
              <div className="core-list">
                {cpu.perCorePercent.map((value, index) => (
                  <div key={index}><span>CPU {index + 1}</span><Gauge label={`CPU ${index + 1} utilization`} value={value} /></div>
                ))}
              </div>
            ) : <MetricState metric={data.snapshot?.cpu} empty="No per-core readings reported" />}
          </Panel>
        </div>
        <div>
          <Panel title={windows ? 'Physical memory and commit' : 'Physical memory and swap'}>
            {memory ? <>
              <Facts values={[
                ['Physical memory', formatBytes(memory.totalBytes)],
                ['Used', formatBytes(memory.usedBytes)],
                ['Available', formatBytes(memory.availableBytes)],
                [windows ? 'Commit beyond physical' : 'Swap used', formatBytes(memory.swapUsedBytes)],
                [windows ? 'Page-file commit allowance' : 'Swap capacity', formatBytes(memory.swapTotalBytes)],
              ]} />
              {windows && <p className="note">Commit values reflect Windows memory accounting. Page-file occupancy is unavailable.</p>}
            </> : <MetricState metric={data.snapshot?.memory} />}
          </Panel>
        </div>
      </div>
      <GraphicsDetails snapshot={data.snapshot} />
    </div>
  );
}

export function StoragePage({ data }: { data: ResourceData }) {
  const disks = metricValue(data.snapshot?.disks);
  return (
    <Panel title="Filesystems" description="Capacity by mount point. Used or reserved is total capacity minus space available to this user.">
      {disks?.length ? (
        <div className="table-scroll">
          <table className="data-table detail-table">
            <thead><tr><th scope="col">Mount point</th><th scope="col">Type</th><th scope="col" className="number">Total</th><th scope="col" className="number">Available</th><th scope="col">Used or reserved</th></tr></thead>
            <tbody>
              {disks.map((disk) => (
                <tr key={disk.id}>
                  <td title={disk.name}><div className="table-name"><HardDrive size={14} aria-hidden="true" /><span>{disk.mountPoint}</span></div></td>
                  <td>{disk.fileSystem || '—'}</td>
                  <td className="number">{formatBytes(disk.totalBytes)}</td>
                  <td className="number">{formatBytes(disk.availableBytes)}</td>
                  <td><Gauge label={`${disk.mountPoint} capacity used or reserved`} value={percentOf(disk.totalBytes - disk.availableBytes, disk.totalBytes)} /></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : <MetricState metric={data.snapshot?.disks} empty="No mounted filesystems reported" />}
    </Panel>
  );
}

export function NetworkPage({ data }: { data: ResourceData }) {
  const adapters = metricValue(data.snapshot?.network);
  return (
    <Panel title="Interfaces" description="Current transfer rates and cumulative byte counters">
      {adapters?.length ? (
        <div className="table-scroll">
          <table className="data-table detail-table">
            <thead><tr><th scope="col">Interface</th><th scope="col" className="number">Receive</th><th scope="col" className="number">Transmit</th><th scope="col" className="number">Received total</th><th scope="col" className="number">Sent total</th></tr></thead>
            <tbody>
              {adapters.map((adapter) => (
                <tr key={adapter.name}>
                  <td>{adapter.name}</td>
                  <td className="number">{formatRate(adapter.receiveBytesPerSecond)}</td>
                  <td className="number">{formatRate(adapter.transmitBytesPerSecond)}</td>
                  <td className="number">{formatBytes(adapter.receivedBytes)}</td>
                  <td className="number">{formatBytes(adapter.transmittedBytes)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : <MetricState metric={data.snapshot?.network} empty="No network interfaces reported" />}
    </Panel>
  );
}

export function Unsupported({ title, message }: { title: string; message: string }) {
  return (
    <Panel title={title} className="unsupported-panel">
      <StatusBadge>Unsupported</StatusBadge>
      <p className="note">{message}</p>
    </Panel>
  );
}

export function HardwarePage({ snapshot }: { snapshot: Snapshot | null }) {
  const hardware = metricValue(snapshot?.hardware);
  const cpu = metricValue(snapshot?.cpu);
  return (
    <div className="detail-grid">
      <Panel title="Hardware identity" action={<Cpu size={18} className="panel-icon" aria-hidden="true" />}>
        {hardware ? <Facts values={[
          ['Processor', hardware.cpuBrand ?? 'Unavailable'],
          ['Vendor ID', hardware.cpuVendor ?? 'Unavailable'],
          ['Physical cores', hardware.physicalCores ?? 'Unavailable'],
          ['Logical processors', hardware.logicalProcessors ?? cpu?.logicalCores ?? 'Unavailable'],
          ['Architecture', hardware.architecture],
          ['OS version', hardware.osVersion],
        ]} /> : <MetricState metric={snapshot?.hardware} />}
      </Panel>
      <GraphicsDetails snapshot={snapshot} />
    </div>
  );
}

function GraphicsDetails({ snapshot }: { snapshot: Snapshot | null }) {
  const adapters = metricValue(snapshot?.gpu);
  return (
    <div className="stack">
      {adapters?.length ? adapters.map((gpu) => (
        <Panel key={gpu.id} title={gpu.name}>
          <Facts values={[
            ['GPU utilization', gpu.usagePercent == null ? 'Unavailable' : <Gauge label={`${gpu.name} utilization`} value={gpu.usagePercent} />],
            ['Dedicated memory used', gpu.dedicatedUsedBytes == null ? 'Unavailable' : formatBytes(gpu.dedicatedUsedBytes)],
            ['Dedicated memory capacity', gpu.dedicatedTotalBytes == null ? 'Unavailable' : formatBytes(gpu.dedicatedTotalBytes)],
            ['Shared system memory used', gpu.sharedUsedBytes == null ? 'Unavailable' : formatBytes(gpu.sharedUsedBytes)],
            ['Shared system memory limit', gpu.sharedTotalBytes == null ? 'Unavailable' : formatBytes(gpu.sharedTotalBytes)],
          ]} />
        </Panel>
      )) : <Panel title="Graphics adapters"><MetricState metric={snapshot?.gpu} empty="No graphics adapters reported" /></Panel>}
    </div>
  );
}

const capabilityNames: Record<string, string> = {
  cpu: 'CPU', memory: 'Memory', disks: 'Storage', storage: 'Storage', network: 'Network', processes: 'Processes',
  uptime: 'Uptime', hardware: 'Hardware', gpu: 'GPU', services: 'Services', applications: 'Applications',
  process_actions: 'Process actions', remote_devices: 'Remote devices',
};

function Capabilities({ values }: { values: Capability[] | undefined }) {
  return (
    <Panel title="Capabilities" action={<ShieldCheck size={18} className="panel-icon" aria-hidden="true" />}>
      {values?.length ? (
        <ul className="capabilities">
          {values.map((capability) => (
            <li key={capability.id}>
              <div><strong>{capabilityNames[capability.id] ?? capability.id.replaceAll('_', ' ')}</strong>{capability.reason && <small>{capability.reason}</small>}</div>
              <StatusBadge tone={capability.status === 'supported' ? 'positive' : 'neutral'}>{capability.status}</StatusBadge>
            </li>
          ))}
        </ul>
      ) : <MetricState empty="No capabilities reported" />}
    </Panel>
  );
}

export function DevicesPage({ devices, snapshot, deviceError }: {
  devices: Device[] | null;
  snapshot: Snapshot | null;
  deviceError: boolean;
}) {
  return (
    <div className="detail-grid">
      <div className="stack">
        <Panel title="Local device registry">
          {devices?.length ? (
            <ul className="device-list">
              {devices.map((device) => (
                <li key={device.id}>
                  <span className="device-icon"><Monitor size={18} aria-hidden="true" /></span>
                  <div><strong>{device.name}</strong><small>{device.os} · Local</small></div>
                  <StatusBadge tone="positive">Online</StatusBadge>
                </li>
              ))}
            </ul>
          ) : (
            <div className="metric-state"><strong>{deviceError ? 'Device discovery failed' : devices ? 'No devices discovered' : 'Device registry unavailable'}</strong></div>
          )}
        </Panel>
        <Panel title="Remote devices" action={<Plug size={18} className="panel-icon" aria-hidden="true" />}>
          <StatusBadge>Unsupported</StatusBadge>
          <p className="note">Remote pairing and monitoring are unsupported in this release.</p>
        </Panel>
      </div>
      <Capabilities values={snapshot?.capabilities} />
    </div>
  );
}

export function AlertsPage({ alerts, preferences }: { alerts: AlertEvent[]; preferences: Preferences }) {
  return (
    <div className="detail-grid">
      <Panel title="Alert history" description="Threshold crossings in this session">
        {alerts.length ? (
          <ul className="alert-list">
            {alerts.slice().reverse().map((alert) => (
              <li key={`${alert.sequence}:${alert.metric}`}>
                <Bell size={15} aria-hidden="true" />
                <div><strong>{alert.metric === 'cpu' ? 'CPU' : 'Memory'} reached {formatPercent(alert.value)}</strong><small>{formatPercent(alert.threshold)} threshold</small></div>
                <time dateTime={new Date(alert.time).toISOString()}>{formatTime(alert.time)}</time>
              </li>
            ))}
          </ul>
        ) : <div className="metric-state"><strong>No threshold crossings recorded</strong></div>}
      </Panel>
      <Panel title="Active thresholds">
        <Facts values={[
          ['CPU', formatPercent(preferences.cpuThreshold)],
          ['Physical memory', formatPercent(preferences.memoryThreshold)],
        ]} />
        <p className="note">Edit thresholds on the Settings page.</p>
      </Panel>
    </div>
  );
}
