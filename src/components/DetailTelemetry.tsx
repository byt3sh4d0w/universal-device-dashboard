import { lazy, Suspense } from 'react';
import type { ReactNode } from 'react';
import { formatBytes, formatPercent, formatRate } from '../lib/format';
import { Panel } from './Panel';
import type { ChartSeries } from './HistoryChart';
import type { ResourceData } from './ResourceCards';

const HistoryChart = lazy(() => import('./HistoryChart'));
const numberFormat = new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 });

export function quantity(value: number | null | undefined, unit = '') {
  return value == null ? null : `${numberFormat.format(value)}${unit}`;
}

export function bytePair(used: number | null | undefined, total: number | null | undefined) {
  if (used == null && total == null) return null;
  return `${formatBytes(used)} / ${formatBytes(total)}`;
}

export function yesNo(value: boolean | null | undefined, yes = 'Yes', no = 'No') {
  return value == null ? null : value ? yes : no;
}

export type StatItem = [label: string, value: ReactNode, wide?: true];

export function StatPanel({ title, items }: { title: string; items: StatItem[] }) {
  return (
    <Panel title={title}>
      <dl className="detail-stats">
        {items.map(([label, value, wide]) => (
          <div key={label} className={wide ? 'detail-stat-wide' : undefined}>
            <dt>{label}</dt>
            <dd>{value == null || value === '—' ? <span className="stat-missing">Unavailable</span> : value}</dd>
          </div>
        ))}
      </dl>
    </Panel>
  );
}

export function DetailChart({ title, data, series, kind = 'percent', current, maximum, compact = false }: {
  title: string;
  data: ResourceData;
  series: ChartSeries[];
  kind?: 'percent' | 'rate' | 'bytes';
  current?: number | null;
  maximum?: number | null;
  compact?: boolean;
}) {
  const format = kind === 'bytes' ? formatBytes : kind === 'rate' ? formatRate : formatPercent;
  const reading = current === undefined ? null : current === null ? 'Unavailable' : format(current);
  const minutes = data.preferences.historyMinutes;
  return (
    <Panel title={title} className={`detail-chart${compact ? ' detail-chart-compact' : ''}`}
      action={reading && <span className="detail-chart-value">{reading}</span>}>
      <Suspense fallback={<div className="history-chart" aria-hidden="true" />}>
        <HistoryChart history={data.history} series={series} end={data.end} minutes={minutes}
          theme={data.preferences.theme} kind={kind} maximum={maximum}
          label={`${title}, last ${minutes} minutes${reading ? `, current reading ${reading}` : ''}`} />
      </Suspense>
      <div className="chart-caption"><span>−{minutes} min</span><span>Latest sample</span></div>
      {series.length > 1 && <ul className="detail-legend">{series.map((item) => <li key={item.key}>{item.label}</li>)}</ul>}
    </Panel>
  );
}

export function DetailSelector({ label, options, value, change }: {
  label: string;
  options: { id: string; name: string }[];
  value: string;
  change: (id: string) => void;
}) {
  return <label className="detail-selector">{label}
    <select value={value} onChange={(event) => change(event.currentTarget.value)}>
      {options.map(({ id, name }) => <option key={id} value={id}>{name}</option>)}
    </select>
  </label>;
}
