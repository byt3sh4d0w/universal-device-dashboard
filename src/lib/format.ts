const bytes = ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB'];
const decimal = new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 });
const clock = new Intl.DateTimeFormat(undefined, {
  hour: 'numeric',
  minute: '2-digit',
  second: '2-digit',
});

export function formatBytes(value: number | null | undefined) {
  if (value == null || !Number.isFinite(value) || value < 0) return '—';
  const scale = value > 0 ? Math.max(0, Math.min(bytes.length - 1, Math.floor(Math.log2(value) / 10))) : 0;
  return `${decimal.format(value / 1024 ** scale)} ${bytes[scale]}`;
}

export function formatRate(value: number | null | undefined) {
  return value == null ? '—' : `${formatBytes(value)}/s`;
}

export function formatPercent(value: number | null | undefined) {
  if (value == null) return '—';
  if (value > 0 && value < 0.1) return '<0.1%';
  return `${decimal.format(value)}%`;
}

export function formatTime(value: number) {
  return clock.format(value);
}

export function formatUptime(value: number | null) {
  if (value === null) return '—';
  const days = Math.floor(value / 86_400);
  const hours = Math.floor((value % 86_400) / 3_600);
  const minutes = Math.floor((value % 3_600) / 60);
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${minutes}m`;
  return `${minutes}m`;
}
