import type { Process } from '../types/telemetry';

export type SortColumn = 'name' | 'pid' | 'cpuPercent' | 'memoryBytes' | 'status';
export type ProcessSort = { column: SortColumn; direction: 'asc' | 'desc' };

export function processIdentity(process: Process) {
  return `${process.pid}:${process.startTime}`;
}

export function filterProcesses(processes: Process[], search: string, sort: ProcessSort) {
  const query = search.trim().toLowerCase();
  const matches = processes.filter((process) =>
    process.name.toLowerCase().includes(query) || String(process.pid).includes(query),
  );
  return matches.sort((left, right) => {
    const a = left[sort.column];
    const b = right[sort.column];
    if (a === null) return b === null ? left.pid - right.pid : 1;
    if (b === null) return -1;
    const order = typeof a === 'number' && typeof b === 'number'
      ? a - b
      : String(a).localeCompare(String(b));
    return (sort.direction === 'asc' ? order : -order) || left.pid - right.pid;
  });
}
