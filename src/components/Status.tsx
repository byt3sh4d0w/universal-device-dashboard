import { createContext, useContext } from 'react';
import type { ReactNode } from 'react';
import type { Metric, MetricStatus } from '../types/telemetry';

const statusText: Record<MetricStatus, string> = {
  ok: 'Available',
  warming_up: 'Collecting',
  unavailable: 'Unavailable',
  unsupported: 'Unsupported',
  permission_denied: 'Permission denied',
  error: 'Error',
};
export const MissingMetricStatus = createContext<MetricStatus>('warming_up');

export function StatusBadge({ children, tone = 'neutral' }: {
  children: ReactNode;
  tone?: 'neutral' | 'positive' | 'warning' | 'negative';
}) {
  return <span className={`status-badge status-${tone}`}><span aria-hidden="true" />{children}</span>;
}

export function MetricState({ metric, empty }: { metric?: Metric<unknown>; empty?: string }) {
  const implicitStatus = useContext(MissingMetricStatus);
  const status = metric?.status ?? implicitStatus;
  const title = status === 'ok' ? empty ?? 'No readings available' : statusText[status];
  return (
    <div className="metric-state">
      <strong>{title}</strong>
      {metric?.reason && <p>{metric.reason}</p>}
    </div>
  );
}

export function MetricBadge({ metric }: { metric?: Metric<unknown> }) {
  const implicitStatus = useContext(MissingMetricStatus);
  const status = metric?.status ?? implicitStatus;
  const tone = status === 'error' || status === 'permission_denied' ? 'negative' : 'neutral';
  return <StatusBadge tone={tone}>{statusText[status]}</StatusBadge>;
}
