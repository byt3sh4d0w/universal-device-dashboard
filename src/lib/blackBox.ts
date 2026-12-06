import { invoke } from '@tauri-apps/api/core';

export const historyMetrics = {
  cpu_percent: { label: 'CPU utilization', kind: 'percent' },
  memory_used_bytes: { label: 'Memory used', kind: 'bytes' },
  memory_used_percent: { label: 'Physical memory used', kind: 'percent' },
  gpu_percent: { label: 'GPU utilization', kind: 'percent' },
  storage_highest_used_percent: { label: 'Most-used volume', kind: 'percent' },
  network_receive_bytes_per_second: { label: 'Network receive', kind: 'rate' },
  network_transmit_bytes_per_second: { label: 'Network transmit', kind: 'rate' },
  gpu_temperature_celsius: { label: 'GPU temperature', kind: 'temperature' },
} as const;

export type HistoryMetric = keyof typeof historyMetrics;
export interface RecordingPreferences { enabled: boolean; retentionDays: number }
export interface RecordingStatus {
  preferences: RecordingPreferences;
  activeSession: number | null;
  storageBytes: number;
  writeFailed: boolean;
}
export interface HistorySession { id: number; startedAtMs: number }
type Missing = 'warming_up' | 'unavailable' | 'unsupported' | 'permission_denied' | 'error' | 'gap' | 'stale';
export type Observation = { timestampMs: number; metric: HistoryMetric } & (
  { status: 'ok'; value: number } | { status: Missing; value?: never }
);
export interface HistoryPage {
  observations: Observation[];
  bookmarks: { timestampMs: number; label: string }[];
  truncated: boolean;
}
export interface Finding {
  metric: HistoryMetric;
  title: string;
  component: string;
  startedAtMs: number;
  confirmedAtMs: number;
  peak: number;
  sampleCount: number;
  severity: string;
  contributingFactors: string;
  limitation: string;
  recommendation: string;
}
export interface Assessment { findings: Finding[]; truncated: boolean; measuredMetrics: number }

export const blackBox = {
  status: () => invoke<RecordingStatus>('black_box_status'),
  configure: (preferences: RecordingPreferences) => invoke<RecordingStatus>('black_box_configure', { preferences }),
  sessions: () => invoke<HistorySession[]>('black_box_sessions'),
  read: (session: number, metric: HistoryMetric, startMs: number, endMs: number) =>
    invoke<HistoryPage>('black_box_read', { session, metric, startMs, endMs }),
  bookmark: (session: number, timestampMs: number, label: string) =>
    invoke<void>('black_box_bookmark', { session, timestampMs, label }),
  diagnose: (session: number, startMs: number, endMs: number) =>
    invoke<Assessment>('black_box_diagnose', { session, startMs, endMs }),
};

export function downloadHistory(page: HistoryPage, format: 'csv' | 'json') {
  const body = format === 'json' ? JSON.stringify(page, null, 2) : [
    'timestamp_utc,metric,status,value',
    ...page.observations.map((point) =>
      [new Date(point.timestampMs).toISOString(), point.metric, point.status, point.value ?? ''].join(',')),
  ].join('\r\n');
  const blob = new Blob([body], { type: format === 'json' ? 'application/json' : 'text/csv' });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = `udd-history.${format}`;
  anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}
