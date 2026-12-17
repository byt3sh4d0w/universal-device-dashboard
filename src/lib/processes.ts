import type { Process } from '../types/telemetry';

export type SortColumn = 'name' | 'pid' | 'cpuPercent' | 'memoryBytes' | 'diskReadBytesPerSec' | 'status';
export type ProcessSort = { column: SortColumn; direction: 'asc' | 'desc' };
export type ProcessViewMode = 'processes' | 'applications' | 'tree';

export interface ApplicationGroup {
  key: string;
  name: string;
  iconKey: string | null;
  processCount: number;
  cpuPercent: number | null;
  memoryBytes: number | null;
  diskReadBytesPerSec: number | null;
  diskWriteBytesPerSec: number | null;
  isForeground: boolean;
  primary: Process;
  processes: Process[];
}

export interface TreeRow {
  process: Process;
  depth: number;
  hasChildren: boolean;
  expanded: boolean;
}

export function processIdentity(process: Process) {
  return `${process.pid}:${process.startTime}`;
}

export function filterProcesses(processes: Process[], search: string, sort: ProcessSort, foregroundOnly = false) {
  const query = search.trim().toLowerCase();
  const matches = processes.filter((process) => {
    if (foregroundOnly && !process.isForeground) return false;
    if (!query) return true;
    return (
      process.name.toLowerCase().includes(query)
      || String(process.pid).includes(query)
      || (process.user?.toLowerCase().includes(query) ?? false)
      || (process.exePath?.toLowerCase().includes(query) ?? false)
    );
  });
  return matches.sort((left, right) => compareProcesses(left, right, sort));
}

function compareProcesses(left: Process, right: Process, sort: ProcessSort) {
  const a = left[sort.column] ?? null;
  const b = right[sort.column] ?? null;
  if (a === null) return b === null ? left.pid - right.pid : 1;
  if (b === null) return -1;
  const order = typeof a === 'number' && typeof b === 'number'
    ? a - b
    : String(a).localeCompare(String(b));
  return (sort.direction === 'asc' ? order : -order) || left.pid - right.pid;
}

export function groupApplications(processes: Process[], search: string, sort: ProcessSort): ApplicationGroup[] {
  const groups = new Map<string, ApplicationGroup>();
  const query = search.trim().toLowerCase();
  for (const proc of processes) {
    if (query && !proc.name.toLowerCase().includes(query) && !String(proc.pid).includes(query)) {
      continue;
    }
    const key = (proc.iconKey ?? proc.name).toLowerCase();
    const existing = groups.get(key);
    if (!existing) {
      groups.set(key, {
        key,
        name: proc.name,
        iconKey: proc.iconKey ?? null,
        processCount: 1,
        cpuPercent: proc.cpuPercent,
        memoryBytes: proc.memoryBytes,
        diskReadBytesPerSec: proc.diskReadBytesPerSec ?? null,
        diskWriteBytesPerSec: proc.diskWriteBytesPerSec ?? null,
        isForeground: Boolean(proc.isForeground),
        primary: proc,
        processes: [proc],
      });
      continue;
    }
    existing.processCount += 1;
    existing.processes.push(proc);
    if (proc.cpuPercent !== null) {
      existing.cpuPercent = (existing.cpuPercent ?? 0) + proc.cpuPercent;
    }
    if (proc.memoryBytes !== null) {
      existing.memoryBytes = (existing.memoryBytes ?? 0) + proc.memoryBytes;
    }
    if (proc.diskReadBytesPerSec != null) {
      existing.diskReadBytesPerSec = (existing.diskReadBytesPerSec ?? 0) + proc.diskReadBytesPerSec;
    }
    if (proc.diskWriteBytesPerSec != null) {
      existing.diskWriteBytesPerSec = (existing.diskWriteBytesPerSec ?? 0) + proc.diskWriteBytesPerSec;
    }
    if (proc.isForeground) existing.isForeground = true;
    if ((proc.ppid ?? 0) < (existing.primary.ppid ?? Infinity) || proc.pid < existing.primary.pid) {
      existing.primary = proc;
    }
  }
  return Array.from(groups.values()).sort((left, right) => {
    if (left.isForeground !== right.isForeground) return left.isForeground ? -1 : 1;
    if (sort.column === 'name') {
      const ord = left.name.localeCompare(right.name);
      return sort.direction === 'asc' ? ord : -ord;
    }
    if (sort.column === 'memoryBytes') {
      const a = left.memoryBytes ?? -1;
      const b = right.memoryBytes ?? -1;
      return sort.direction === 'asc' ? a - b : b - a;
    }
    const a = left.cpuPercent ?? -1;
    const b = right.cpuPercent ?? -1;
    return (sort.direction === 'asc' ? a - b : b - a) || left.name.localeCompare(right.name);
  });
}

export function buildProcessTree(
  processes: Process[],
  collapsedPids: ReadonlySet<number>,
  sort: ProcessSort,
): TreeRow[] {
  const byPid = new Map<number, Process>();
  const children = new Map<number, Process[]>();
  for (const proc of processes) {
    byPid.set(proc.pid, proc);
  }
  const roots: Process[] = [];
  for (const proc of processes) {
    const ppid = proc.ppid ?? 0;
    if (ppid > 0 && ppid !== proc.pid && byPid.has(ppid)) {
      const list = children.get(ppid) ?? [];
      list.push(proc);
      children.set(ppid, list);
    } else {
      roots.push(proc);
    }
  }
  roots.sort((a, b) => compareProcesses(a, b, sort));
  const rows: TreeRow[] = [];
  const visited = new Set<number>();

  function visit(proc: Process, depth: number) {
    if (visited.has(proc.pid) || depth > 32) return;
    visited.add(proc.pid);
    const kids = children.get(proc.pid) ?? [];
    const hasChildren = kids.length > 0;
    const expanded = !collapsedPids.has(proc.pid);
    rows.push({ process: proc, depth, hasChildren, expanded });
    if (hasChildren && expanded) {
      kids.sort((a, b) => compareProcesses(a, b, sort));
      for (const kid of kids) visit(kid, depth + 1);
    }
  }

  for (const root of roots) visit(root, 0);
  return rows;
}

export function exportProcessesCsv(processes: Process[]): string {
  const header = 'pid,ppid,startTime,name,cpuPercent,memoryBytes,diskReadBps,diskWriteBps,user,status,exePath';
  const escape = (v: string | number | null | undefined) => {
    if (v === null || v === undefined) return '';
    const s = String(v);
    return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
  };
  const lines = processes.map((p) => [
    p.pid,
    p.ppid ?? '',
    p.startTime,
    escape(p.name),
    p.cpuPercent !== null ? p.cpuPercent.toFixed(2) : '',
    p.memoryBytes ?? '',
    p.diskReadBytesPerSec != null ? p.diskReadBytesPerSec.toFixed(0) : '',
    p.diskWriteBytesPerSec != null ? p.diskWriteBytesPerSec.toFixed(0) : '',
    escape(p.user),
    escape(p.status),
    escape(p.exePath),
  ].join(','));
  return [header, ...lines].join('\n');
}
