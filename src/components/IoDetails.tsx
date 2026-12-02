import { ArrowDown, ArrowUp } from 'lucide-react';
import { useState } from 'react';
import { formatBytes, formatPercent, formatRate } from '../lib/format';
import { metricValue } from '../lib/telemetry';
import { DetailChart, DetailSelector, quantity, StatPanel, yesNo } from './DetailTelemetry';
import type { StatItem } from './DetailTelemetry';
import { Panel } from './Panel';
import { ResourceCard } from './ResourceCards';
import type { ResourceData } from './ResourceCards';

export function StorageActivityDetails({ data }: { data: ResourceData }) {
  const [selectedId, setSelectedId] = useState('');
  const disks = data.snapshot?.storageActivity;
  const disk = disks?.find((entry) => entry.id === selectedId) ?? disks?.find((entry) => entry.systemDisk) ?? disks?.[0];
  const summary = <ResourceCard resource="storage" data={data} large />;
  if (!disks || !disk) return <div className="detail-grid detail-pairs"><Panel title="Physical disk activity">
    <p className="note">{!data.snapshot ? 'Waiting for storage readings.' : data.snapshot.device.platform === 'windows'
      ? 'Windows has not reported physical disk activity. Mounted volume capacity is listed below.'
      : 'Physical disk activity is unavailable on this platform. Mounted volume capacity is listed below.'}</p>
  </Panel>{summary}</div>;
  const { id } = disk;
  return <div className="stack">
    <DetailSelector label="Physical disk" options={disks} value={id} change={setSelectedId} />
    <div className="detail-grid detail-pairs">
      <DetailChart title="Active time" data={data} current={disk.activePercent}
        series={[{ key: 'active', label: 'Active time', read: (point) => point.diskActivity?.get(id)?.active ?? null }]} />
      {summary}
      <DetailChart title="Disk transfer rate" data={data} kind="rate" series={[
        { key: 'read', label: 'Read', read: (point) => point.diskActivity?.get(id)?.read ?? null },
        { key: 'write', label: 'Write', read: (point) => point.diskActivity?.get(id)?.write ?? null },
      ]} />
      <StatPanel title={disk.name} items={[
        ['Read speed', formatRate(disk.readBytesPerSecond)], ['Write speed', formatRate(disk.writeBytesPerSecond)],
        ['Active time', formatPercent(disk.activePercent)], ['Average response time', quantity(disk.responseMs, ' ms')],
        ['Physical capacity', formatBytes(disk.capacityBytes)], ['Disk type', disk.mediaType],
        ['Contains Windows volume', yesNo(disk.systemDisk)], ['Page file', yesNo(disk.pageFile)],
      ]} />
    </div>
  </div>;
}

function addresses(values: string[] | undefined) {
  return values?.length ? <ul className="address-list">{values.map((value) => <li key={value}>{value}</li>)}</ul> : null;
}

export function NetworkAdapterDetails({ data }: { data: ResourceData }) {
  const [selectedName, setSelectedName] = useState('');
  const counters = metricValue(data.snapshot?.network);
  const metadata = data.snapshot?.networkDetails;
  const names = [...new Set([...(counters ?? []).map(({ name }) => name), ...(metadata ?? []).map(({ name }) => name)])];
  const connectedWifi = metadata?.find((entry) => entry.connectionType === 'Wi-Fi' && entry.signalPercent != null);
  const name = names.includes(selectedName) ? selectedName : connectedWifi?.name ?? names[0];
  const summary = <div className="stack">
    <ResourceCard resource="network" data={data} large />
    <div className="chart-legend" aria-label="Network chart legend">
      <span><ArrowDown size={14} aria-hidden="true" /> Receive</span>
      <span><ArrowUp size={14} aria-hidden="true" /> Transmit</span>
    </div>
  </div>;
  if (!name) return summary;
  const adapter = counters?.find((entry) => entry.name === name);
  const details = metadata?.find((entry) => entry.name === name);
  const adapterItems: StatItem[] = [
    ['Adapter name', name], ['Connection type', details?.connectionType], ['Description', details?.description, true],
    ['IPv4 addresses', addresses(details?.ipv4), true], ['IPv6 addresses', addresses(details?.ipv6), true],
  ];
  if (details?.connectionType === 'Wi-Fi') {
    adapterItems.push(['SSID', details.ssid], ['Signal strength', quantity(details.signalPercent, '%')]);
  }
  return <div className="stack">
    <DetailSelector label="Network adapter" options={names.map((entry) => ({ id: entry, name: entry }))} value={name} change={setSelectedName} />
    <div className="detail-grid detail-pairs">
      <DetailChart title={`${name} throughput`} data={data} kind="rate" series={[
        { key: 'rx', label: 'Receive', read: (point) => point.interfaceRates?.get(name)?.rx ?? null },
        { key: 'tx', label: 'Send', read: (point) => point.interfaceRates?.get(name)?.tx ?? null },
      ]} />
      {summary}
      <StatPanel title="Network traffic" items={[
        ['Send', formatRate(adapter?.transmitBytesPerSecond)], ['Receive', formatRate(adapter?.receiveBytesPerSecond)],
        ['Sent total', formatBytes(adapter?.transmittedBytes)], ['Received total', formatBytes(adapter?.receivedBytes)],
        ['Transmit link speed', quantity(details?.linkTransmitBitsPerSecond == null ? null : details.linkTransmitBitsPerSecond / 1e6, ' Mbps')],
        ['Receive link speed', quantity(details?.linkReceiveBitsPerSecond == null ? null : details.linkReceiveBitsPerSecond / 1e6, ' Mbps')],
      ]} />
      <StatPanel title="Adapter information" items={adapterItems} />
    </div>
  </div>;
}
