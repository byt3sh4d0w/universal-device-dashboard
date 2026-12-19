import {
  AppWindow, ArrowDown, ArrowUp, ChevronDown, ChevronRight, ChevronsUpDown, Cog, Columns3,
  Cpu, Download, Ellipsis, Search, Shield, Terminal, X,
} from 'lucide-react';
import { memo, useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, RefObject } from 'react';
import { desktop } from '../lib/desktop';
import type { ProcessActionKind, ProcessActionReport, ProcessPriority } from '../lib/desktop';
import { formatBytes, formatPercent, formatRate, formatUptime } from '../lib/format';
import { classifyProcess } from '../lib/processIntelligence';
import {
  buildProcessTree, exportProcessesCsv, filterProcesses, groupApplications, processIdentity,
} from '../lib/processes';
import type { ApplicationGroup, ProcessSort, ProcessViewMode, SortColumn, TreeRow } from '../lib/processes';
import { metricValue } from '../lib/telemetry';
import type { Metric, Process } from '../types/telemetry';
import { Panel } from './Panel';
import { ProcessPopup } from './ProcessPopup';
import type { PopupAnchor } from './ProcessPopup';
import { MetricState, StatusBadge } from './Status';

const columns: { name: string; key: SortColumn; numeric?: boolean }[] = [
  { name: 'Name', key: 'name' },
  { name: 'CPU', key: 'cpuPercent', numeric: true },
  { name: 'Memory', key: 'memoryBytes', numeric: true },
  { name: 'Disk R/W', key: 'diskReadBytesPerSec', numeric: true },
  { name: 'PID', key: 'pid', numeric: true },
  { name: 'Status', key: 'status' },
];
const uncollectedColumns = ['Network', 'GPU'];
const emptyProcesses: Process[] = [];
const ROW_HEIGHT = 34;
const VIRTUALIZE_THRESHOLD = 40;
const OVERSCAN = 8;

const iconUrlCache = new Map<string, string | null>();
const MAX_CLIENT_ICON_CACHE = 256;

type OpenRow = (id: string, anchor: PopupAnchor) => void;

function below(trigger: HTMLElement): PopupAnchor {
  const bounds = trigger.getBoundingClientRect();
  return { x: bounds.left, y: bounds.bottom + 4, trigger };
}

function memoryShare(bytes: number | null | undefined, capacity?: number) {
  return bytes != null && capacity != null && capacity > 0 ? bytes / capacity * 100 : null;
}

function heat(value: number | null | undefined, fullScale: number): CSSProperties | undefined {
  if (value == null || value <= 0) return undefined;
  return { backgroundColor: `color-mix(in srgb, var(--accent) ${Math.min(32, 4 + value / fullScale * 28)}%, transparent)` };
}

function ProcessIcon({
  iconKey, icons, process,
}: {
  iconKey?: string | null;
  icons: Record<string, string>;
  process?: Process;
}) {
  const url = iconKey ? (icons[iconKey] ?? iconUrlCache.get(iconKey) ?? null) : null;
  if (url) {
    return (
      <span className="process-icon">
        <img src={url} alt="" width={14} height={14} style={{ objectFit: 'contain' }} />
      </span>
    );
  }
  const kind = process ? classifyProcess(process, 0).fallbackKind : 'app';
  const Fallback = kind === 'shield' ? Shield
    : kind === 'cpu' ? Cpu
      : kind === 'service' ? Cog
        : kind === 'terminal' ? Terminal
          : AppWindow;
  return <span className="process-icon"><Fallback size={13} aria-hidden="true" /></span>;
}

const ProcessRow = memo(function ProcessRow({
  id, name, pid, exePath, cpuPercent, memoryBytes, diskReadBytesPerSec, diskWriteBytesPerSec,
  status, iconKey, isForeground, isProtected, selected, select, visible, capacity,
  memoryPercent, open, icons, depth = 0, hasChildren = false, expanded = false, onToggleTree,
}:
  Pick<Process, 'name' | 'pid' | 'exePath' | 'cpuPercent' | 'memoryBytes' | 'diskReadBytesPerSec' | 'diskWriteBytesPerSec' | 'status' | 'iconKey' | 'isForeground' | 'isProtected'> & {
    id: string;
    selected: boolean;
    select: (id: string | null) => void;
    visible: ReadonlySet<SortColumn>;
    capacity?: number;
    memoryPercent: boolean;
    open: OpenRow;
    icons: Record<string, string>;
    depth?: number;
    hasChildren?: boolean;
    expanded?: boolean;
    onToggleTree?: (pid: number) => void;
  }) {
  const share = memoryShare(memoryBytes, capacity);
  const menuButton = useRef<HTMLButtonElement>(null);
  const diskTotal = diskReadBytesPerSec != null || diskWriteBytesPerSec != null
    ? (diskReadBytesPerSec ?? 0) + (diskWriteBytesPerSec ?? 0)
    : null;
  const fullTooltip = exePath ? `${name} — ${exePath}` : name;
  return (
    <tr data-selected={selected} onContextMenu={(event) => {
      event.preventDefault();
      if (menuButton.current) open(id, { x: event.clientX, y: event.clientY, trigger: menuButton.current });
    }}>
      <td className="process-name">
        <div className="process-name-controls" style={depth > 0 ? { paddingLeft: `${depth * 14}px` } : undefined}>
          {hasChildren && onToggleTree ? (
            <button
              type="button"
              className="icon-button"
              aria-label={expanded ? `Collapse ${name}` : `Expand ${name}`}
              onClick={() => onToggleTree(pid)}
            >
              {expanded ? <ChevronDown size={13} aria-hidden="true" /> : <ChevronRight size={13} aria-hidden="true" />}
            </button>
          ) : null}
          <button type="button" className="process-inspect" title={fullTooltip} aria-label={`Inspect ${name}, PID ${pid}`}
            aria-pressed={selected} onClick={() => select(selected ? null : id)}>
            <ProcessIcon iconKey={iconKey} icons={icons} process={{ pid, startTime: 0, name, exePath, cpuPercent, memoryBytes, status, iconKey, isForeground, isProtected }} />
            <span className="process-label">{name}</span>
            {isProtected && (
              <span className="process-protected-badge" title="Protected process" aria-label="Protected process">
                <Shield size={11} aria-hidden="true" />
              </span>
            )}
            {isForeground && <span className="count-tag" title="Foreground application">FG</span>}
          </button>
          <button type="button" className="process-row-action" ref={menuButton}
            aria-haspopup="dialog" aria-label={`Actions for ${name}, PID ${pid}`}
            onClick={(event) => open(id, below(event.currentTarget))}>
            <Ellipsis size={16} aria-hidden="true" />
          </button>
        </div>
      </td>
      {visible.has('cpuPercent') && <td className="number" style={heat(cpuPercent, 25)}>{formatPercent(cpuPercent)}</td>}
      {visible.has('memoryBytes') && <td className="number" style={heat(share, 10)} title={formatBytes(memoryBytes)}>
        {memoryPercent ? formatPercent(share) : formatBytes(memoryBytes)}
      </td>}
      {visible.has('diskReadBytesPerSec') && (
        <td className="number" title={diskTotal != null ? `R ${formatRate(diskReadBytesPerSec)} · W ${formatRate(diskWriteBytesPerSec)}` : 'Unavailable'}>
          {diskTotal != null ? formatRate(diskTotal) : '—'}
        </td>
      )}
      {visible.has('pid') && <td className="number">{pid}</td>}
      {visible.has('status') && <td><span className="table-status" title={status}>{status}</span></td>}
    </tr>
  );
});

type OpenPopup = PopupAnchor & ({ kind: 'columns' } | { kind: 'process'; id: string });
type PendingConfirm = {
  target: Process;
  action: ProcessActionKind;
  label: string;
  description: string;
};

export function ProcessToolbar({
  search,
  onSearchChange,
  viewMode,
  onViewModeChange,
  foregroundOnly,
  onForegroundOnlyChange,
  onExportCsv,
  columnsOpen,
  onColumnsClick,
  columnsButtonRef,
}: {
  search: string;
  onSearchChange: (value: string) => void;
  viewMode: ProcessViewMode;
  onViewModeChange: (mode: ProcessViewMode) => void;
  foregroundOnly: boolean;
  onForegroundOnlyChange: () => void;
  onExportCsv: () => void;
  columnsOpen: boolean;
  onColumnsClick: (anchor: HTMLButtonElement) => void;
  columnsButtonRef?: RefObject<HTMLButtonElement | null>;
}) {
  return (
    <div className="process-header-controls" role="toolbar" aria-label="Process toolbar">
      <label className="search-control process-header-search">
        <Search size={15} aria-hidden="true" />
        <input
          type="search"
          aria-label="Search processes"
          placeholder="Search by name, PID, or user"
          value={search}
          onChange={(event) => onSearchChange(event.currentTarget.value)}
        />
      </label>
      <div className="process-toolbar-actions">
        <div className="segmented-control" role="group" aria-label="Process view mode">
          {([
            ['processes', 'Processes'],
            ['applications', 'Applications'],
            ['tree', 'Tree'],
          ] as const).map(([mode, label]) => (
            <button
              key={mode}
              type="button"
              className={viewMode === mode ? 'nav-active' : undefined}
              aria-pressed={viewMode === mode}
              onClick={() => onViewModeChange(mode)}
            >
              {label}
            </button>
          ))}
        </div>
        <button
          type="button"
          className="process-columns-button"
          aria-pressed={foregroundOnly}
          onClick={onForegroundOnlyChange}
          title="Show foreground applications only"
        >
          FG only
        </button>
        <button
          type="button"
          className="process-columns-button"
          onClick={onExportCsv}
          title="Export visible processes to CSV"
        >
          <Download size={14} aria-hidden="true" /> CSV
        </button>
        <button
          type="button"
          ref={columnsButtonRef}
          className="process-columns-button"
          aria-haspopup="dialog"
          aria-expanded={columnsOpen}
          onClick={(event) => onColumnsClick(event.currentTarget)}
        >
          <Columns3 size={16} aria-hidden="true" /> Columns
        </button>
      </div>
    </div>
  );
}

export function ProcessTable({
  metric, selected, select, cpuUsage, memoryUsed, memoryCapacity, endProcess, executeAction, openLocation,
  externalHeader = false,
  search: controlledSearch,
  onSearchChange,
  viewMode: controlledViewMode,
  foregroundOnly: controlledForegroundOnly,
  columnsTrigger,
  csvExportTrigger,
  onColumnsOpenChange,
}: {
  metric?: Metric<Process[]>;
  selected: string | null;
  select: (id: string | null) => void;
  cpuUsage?: number;
  memoryUsed?: number;
  memoryCapacity?: number;
  endProcess?: (pid: number, startTime: number) => Promise<boolean>;
  executeAction?: (pid: number, startTime: number, action: ProcessActionKind, priority?: ProcessPriority) => Promise<ProcessActionReport>;
  openLocation?: (pid: number, startTime: number) => Promise<void>;
  externalHeader?: boolean;
  search?: string;
  onSearchChange?: (value: string) => void;
  viewMode?: ProcessViewMode;
  foregroundOnly?: boolean;
  columnsTrigger?: { seq: number; anchor: HTMLElement | null };
  csvExportTrigger?: number;
  onColumnsOpenChange?: (open: boolean) => void;
}) {
  const processes = metricValue(metric) ?? emptyProcesses;
  const [localViewMode, setLocalViewMode] = useState<ProcessViewMode>('processes');
  const [localForegroundOnly, setLocalForegroundOnly] = useState(false);
  const [localSearch, setLocalSearch] = useState('');
  const viewMode = controlledViewMode ?? localViewMode;
  const foregroundOnly = controlledForegroundOnly ?? localForegroundOnly;
  const search = controlledSearch ?? localSearch;
  const setSearch = onSearchChange ?? setLocalSearch;
  const [sort, setSort] = useState<ProcessSort>({ column: 'cpuPercent', direction: 'desc' });
  const [visible, setVisible] = useState(() => new Set<SortColumn>(['name', 'cpuPercent', 'memoryBytes', 'pid', 'status']));
  const [memoryPercent, setMemoryPercent] = useState(false);
  const [popup, setPopup] = useState<OpenPopup | null>(null);
  const [confirming, setConfirming] = useState<PendingConfirm | null>(null);
  const [notice, setNotice] = useState('');
  const [ending, setEnding] = useState(false);
  const [collapsedPids, setCollapsedPids] = useState<Set<number>>(() => new Set());
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(0);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const columnsButton = useRef<HTMLButtonElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const cancelConfirmButton = useRef<HTMLButtonElement>(null);
  const lastColumnsSeq = useRef(0);
  const lastCsvSeq = useRef(0);
  const deferredSearch = useDeferredValue(search);

  const filtered = useMemo(
    () => filterProcesses(processes, deferredSearch, sort, foregroundOnly),
    [processes, deferredSearch, sort, foregroundOnly],
  );
  const appGroups = useMemo<ApplicationGroup[]>(
    () => (viewMode === 'applications' ? groupApplications(processes, deferredSearch, sort) : []),
    [viewMode, processes, deferredSearch, sort],
  );
  const treeRows = useMemo<TreeRow[]>(
    () => (viewMode === 'tree' ? buildProcessTree(filtered, collapsedPids, sort) : []),
    [viewMode, filtered, collapsedPids, sort],
  );

  const totalRowCount = viewMode === 'applications'
    ? appGroups.length
    : viewMode === 'tree'
      ? treeRows.length
      : filtered.length;

  useEffect(() => {
    const el = scroller.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    setViewportHeight(el.clientHeight);
    const obs = new ResizeObserver(() => setViewportHeight(el.clientHeight));
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  useEffect(() => {
    if (confirming) cancelConfirmButton.current?.focus();
  }, [confirming]);

  const useVirtual = totalRowCount > VIRTUALIZE_THRESHOLD && viewportHeight > 0;
  const startIdx = useVirtual ? Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN) : 0;
  const endIdx = useVirtual
    ? Math.min(totalRowCount, Math.ceil((scrollTop + viewportHeight) / ROW_HEIGHT) + OVERSCAN)
    : totalRowCount;
  const topPad = useVirtual ? startIdx * ROW_HEIGHT : 0;
  const bottomPad = useVirtual ? Math.max(0, (totalRowCount - endIdx) * ROW_HEIGHT) : 0;

  useEffect(() => {
    if (typeof desktop.getProcessIcons !== 'function') return;
    const slice = viewMode === 'applications'
      ? appGroups.slice(startIdx, endIdx).map((g) => g.iconKey)
      : viewMode === 'tree'
        ? treeRows.slice(startIdx, endIdx).map((r) => r.process.iconKey)
        : filtered.slice(startIdx, endIdx).map((p) => p.iconKey);
    const missing = Array.from(new Set(
      slice.filter((k): k is string => Boolean(k) && !iconUrlCache.has(k!)),
    ));
    if (!missing.length) return;
    let cancelled = false;
    void desktop.getProcessIcons(missing).then((resolved) => {
      if (cancelled) return;
      for (const k of missing) {
        if (iconUrlCache.size >= MAX_CLIENT_ICON_CACHE) {
          const firstKey = iconUrlCache.keys().next().value;
          if (firstKey !== undefined) iconUrlCache.delete(firstKey);
        }
        iconUrlCache.set(k, resolved[k] ?? null);
      }
      if (Object.keys(resolved).length > 0) {
        setIcons((prev) => ({ ...prev, ...resolved }));
      }
    }).catch(() => {});
    return () => { cancelled = true; };
  }, [viewMode, appGroups, treeRows, filtered, startIdx, endIdx]);

  const displayedColumns = columns.filter(({ key }) => visible.has(key));
  const target = popup?.kind === 'process' ? processes.find((process) => processIdentity(process) === popup.id) : undefined;
  const openRow = useCallback<OpenRow>((id, anchor) => setPopup({ ...anchor, kind: 'process', id }), []);

  const closePopup = useCallback((restoreFocus: boolean) => {
    setPopup(null);
    onColumnsOpenChange?.(false);
    if (restoreFocus) (popup?.trigger.isConnected ? popup.trigger : columnsButton.current)?.focus();
  }, [popup, onColumnsOpenChange]);

  useEffect(() => {
    if (!columnsTrigger || columnsTrigger.seq === lastColumnsSeq.current) return;
    lastColumnsSeq.current = columnsTrigger.seq;
    if (popup?.kind === 'columns') {
      closePopup(true);
    } else if (columnsTrigger.anchor) {
      setPopup({ ...below(columnsTrigger.anchor), kind: 'columns' });
      onColumnsOpenChange?.(true);
    }
  }, [columnsTrigger, popup, closePopup, onColumnsOpenChange]);

  const exportCsv = useCallback(() => {
    const content = exportProcessesCsv(filtered);
    const blob = new Blob([content], { type: 'text/csv' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = 'udd-processes.csv';
    link.click();
    URL.revokeObjectURL(url);
    setNotice(`Exported ${filtered.length} processes to CSV.`);
  }, [filtered]);

  useEffect(() => {
    if (!csvExportTrigger || csvExportTrigger === lastCsvSeq.current) return;
    lastCsvSeq.current = csvExportTrigger;
    exportCsv();
  }, [csvExportTrigger, exportCsv]);

  function resetScroll() {
    if (scroller.current) scroller.current.scrollTop = 0;
    setScrollTop(0);
  }

  useEffect(() => {
    resetScroll();
  }, [viewMode, foregroundOnly, deferredSearch]);

  function sortColumn(column: SortColumn) {
    setSort((previous) => ({
      column,
      direction: previous.column === column && previous.direction === 'asc' ? 'desc' : 'asc',
    }));
    resetScroll();
  }

  function toggleColumn(column: SortColumn) {
    const next = new Set(visible);
    if (next.delete(column)) {
      if (sort.column === column) setSort({ column: 'name', direction: 'asc' });
    } else {
      next.add(column);
    }
    setVisible(next);
    resetScroll();
  }

  function toggleTreePid(pid: number) {
    setCollapsedPids((prev) => {
      const next = new Set(prev);
      if (next.has(pid)) next.delete(pid);
      else next.add(pid);
      return next;
    });
  }

  async function copy(value: string, label: string) {
    closePopup(true);
    try {
      await navigator.clipboard.writeText(value);
      setNotice(`${label} copied.`);
    } catch {
      setNotice(`Could not copy ${label.toLowerCase()}.`);
    }
  }

  async function runAction(targetProc: Process, action: ProcessActionKind, priority?: ProcessPriority) {
    if (ending) return;
    setEnding(true);
    setNotice('');
    try {
      if (executeAction) {
        const report = await executeAction(targetProc.pid, targetProc.startTime, action, priority);
        setNotice(report.message);
      } else if (endProcess && (action === 'graceful_close' || action === 'force_terminate')) {
        const ended = await endProcess(targetProc.pid, targetProc.startTime);
        setNotice(ended ? `End requested for PID ${targetProc.pid}.` : 'Process action cancelled.');
      }
    } catch (error) {
      setNotice(typeof error === 'string' ? error : 'Could not complete process action.');
    } finally {
      setEnding(false);
    }
  }

  function requestConfirmedAction(targetProc: Process, action: ProcessActionKind, label: string, description: string) {
    closePopup(false);
    if (!executeAction && endProcess) {
      void runAction(targetProc, action);
      return;
    }
    setConfirming({ target: targetProc, action, label, description });
  }

  return (
    <Panel
      title="Running processes"
      className="process-panel"
      action={metric?.status === 'ok' && <span className="count-tag">{deferredSearch.trim()
        ? `${filtered.length.toLocaleString()} of ${processes.length.toLocaleString()} processes`
        : `${processes.length.toLocaleString()} processes`}</span>}
    >
      {!externalHeader && (
        <ProcessToolbar
          search={search}
          onSearchChange={setSearch}
          viewMode={viewMode}
          onViewModeChange={setLocalViewMode}
          foregroundOnly={foregroundOnly}
          onForegroundOnlyChange={() => setLocalForegroundOnly((v) => !v)}
          onExportCsv={exportCsv}
          columnsOpen={popup?.kind === 'columns'}
          columnsButtonRef={columnsButton}
          onColumnsClick={(anchor) => {
            if (popup?.kind === 'columns') closePopup(true);
            else setPopup({ ...below(anchor), kind: 'columns' });
          }}
        />
      )}
      {confirming && (
        <div className="notice notice-warning" role="alertdialog" aria-labelledby="confirm-action-title">
          <div>
            <strong id="confirm-action-title">{confirming.label}: {confirming.target.name} (PID {confirming.target.pid})</strong>
            <p>{confirming.description}</p>
          </div>
          <div style={{ display: 'flex', gap: '0.5rem' }}>
            <button
              ref={cancelConfirmButton}
              className="text-button"
              type="button"
              onClick={() => { setConfirming(null); setNotice('Process action cancelled.'); }}
            >
              Cancel
            </button>
            <button
              className="text-button"
              type="button"
              disabled={ending}
              onClick={() => {
                const pending = confirming;
                setConfirming(null);
                void runAction(pending.target, pending.action);
              }}
            >
              Confirm
            </button>
          </div>
        </div>
      )}
      {notice && <p className="note" role="status">{notice}</p>}
      <div
        className="table-scroll process-scroll"
        ref={scroller}
        role="region"
        aria-label="Process list"
        tabIndex={0}
        onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
      >
        <table className="data-table process-table">
          <thead onContextMenu={(event) => {
            event.preventDefault();
            const anchor = columnsButton.current ?? columnsTrigger?.anchor;
            if (anchor) setPopup({
              kind: 'columns', x: event.clientX, y: event.clientY, trigger: anchor,
            });
          }}>
            <tr>
              {displayedColumns.map(({ name, key, numeric }) => {
                const active = sort.column === key;
                const SortIcon = active ? sort.direction === 'asc' ? ArrowUp : ArrowDown : ChevronsUpDown;
                const total = key === 'cpuPercent' ? cpuUsage : key === 'memoryBytes'
                  ? memoryShare(memoryUsed, memoryCapacity) : null;
                return (
                  <th
                    key={key}
                    scope="col"
                    className={numeric ? 'number' : undefined}
                    aria-sort={active ? sort.direction === 'asc' ? 'ascending' : 'descending' : undefined}
                  >
                    <button type="button" className="process-sort" onClick={() => sortColumn(key)}>
                      {total != null && <span className="process-total" title={`System-wide ${name} usage`}
                        aria-label={`System-wide ${name} usage ${formatPercent(total)}`}>{formatPercent(total)}</span>}
                      <span>{key === 'memoryBytes' && viewMode === 'applications' ? 'Memory (RSS sum)' : name}<SortIcon size={12} aria-hidden="true" /></span>
                    </button>
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody>
            {topPad > 0 && <tr aria-hidden="true" style={{ height: `${topPad}px` }}><td colSpan={displayedColumns.length} /></tr>}
            {viewMode === 'applications' && appGroups.slice(startIdx, endIdx).map((group) => {
              const id = processIdentity(group.primary);
              return (
                <ProcessRow
                  key={group.key}
                  id={id}
                  name={group.processCount > 1 ? `${group.name} (${group.processCount})` : group.name}
                  pid={group.primary.pid}
                  exePath={group.primary.exePath}
                  cpuPercent={group.cpuPercent}
                  memoryBytes={group.memoryBytes}
                  diskReadBytesPerSec={group.diskReadBytesPerSec}
                  diskWriteBytesPerSec={group.diskWriteBytesPerSec}
                  status={group.isForeground ? 'Foreground' : 'Background'}
                  iconKey={group.iconKey}
                  isForeground={group.isForeground}
                  isProtected={group.primary.isProtected}
                  selected={selected === id}
                  select={select}
                  visible={visible}
                  capacity={memoryCapacity}
                  memoryPercent={memoryPercent}
                  open={openRow}
                  icons={icons}
                />
              );
            })}
            {viewMode === 'tree' && treeRows.slice(startIdx, endIdx).map(({ process, depth, hasChildren, expanded }) => {
              const id = processIdentity(process);
              return (
                <ProcessRow
                  key={id}
                  {...process}
                  id={id}
                  selected={selected === id}
                  select={select}
                  visible={visible}
                  capacity={memoryCapacity}
                  memoryPercent={memoryPercent}
                  open={openRow}
                  icons={icons}
                  depth={depth}
                  hasChildren={hasChildren}
                  expanded={expanded}
                  onToggleTree={toggleTreePid}
                />
              );
            })}
            {viewMode === 'processes' && filtered.slice(startIdx, endIdx).map((process) => {
              const id = processIdentity(process);
              return (
                <ProcessRow
                  key={id}
                  {...process}
                  id={id}
                  selected={selected === id}
                  select={select}
                  visible={visible}
                  capacity={memoryCapacity}
                  memoryPercent={memoryPercent}
                  open={openRow}
                  icons={icons}
                />
              );
            })}
            {bottomPad > 0 && <tr aria-hidden="true" style={{ height: `${bottomPad}px` }}><td colSpan={displayedColumns.length} /></tr>}
            {totalRowCount === 0 && (
              <tr>
                <td colSpan={displayedColumns.length} className="empty-table">
                  <MetricState metric={metric} empty={deferredSearch ? 'No processes match your search' : 'No processes reported'} />
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
      {popup?.kind === 'columns' && <ProcessPopup anchor={popup} label="Process columns" close={closePopup}>
        <h3>Process columns</h3>
        {columns.filter(({ key }) => key !== 'name').map(({ name, key }) => (
          <label key={key}><input type="checkbox" checked={visible.has(key)} onChange={() => toggleColumn(key)} /> {name}</label>
        ))}
        <p className="note">Unavailable per process</p>
        {uncollectedColumns.map((name) => <label key={name}><input type="checkbox" disabled /> {name}</label>)}
        <label className="process-popup-pref"><input type="checkbox" checked={memoryPercent}
          onChange={(event) => setMemoryPercent(event.currentTarget.checked)} /> Memory as % of RAM</label>
      </ProcessPopup>}
      {popup?.kind === 'process' && <ProcessPopup anchor={popup} label="Process actions" close={closePopup}>
        {target ? <>
          <h3 title={target.name}>{target.name}</h3>
          <button type="button" onClick={() => { select(popup.id); closePopup(true); }}>View process details</button>
          <button type="button" onClick={() => {
            setSearch(target.name);
            resetScroll();
            closePopup(true);
          }}>Filter by process name</button>
          <button type="button" onClick={() => void copy(String(target.pid), 'PID')}>Copy PID</button>
          <button type="button" onClick={() => void copy(target.name, 'Process name')}>Copy process name</button>
          {target.exePath && <button type="button" onClick={() => void copy(target.exePath!, 'Executable path')}>Copy executable path</button>}
          {openLocation && target.exePath && (
            <button type="button" onClick={() => { closePopup(true); void openLocation(target.pid, target.startTime); }}>
              Open executable location
            </button>
          )}
          {(executeAction || endProcess) && !target.isProtected && (
            <>
              <button type="button" disabled={ending || target.startTime <= 0}
                onClick={() => requestConfirmedAction(target, 'graceful_close', 'End process', 'Sends a graceful termination signal to this process.')}>
                End process…
              </button>
              {executeAction && (
                <>
                  <button type="button" disabled={ending || target.startTime <= 0}
                    onClick={() => {
                      const affected = processes.filter((p) => p.pid === target.pid || p.ppid === target.pid).slice(0, 5);
                      const list = affected.map((p) => `${p.name} (${p.pid})`).join(', ');
                      requestConfirmedAction(target, 'end_tree', 'End process tree', `Terminates verified tree: ${list || target.name}.`);
                    }}>
                    End process tree…
                  </button>
                  <button type="button" disabled={ending || target.startTime <= 0}
                    onClick={() => {
                      const affected = processes.filter((p) => p.pid === target.pid || p.ppid === target.pid).slice(0, 5);
                      const list = affected.map((p) => `${p.name} (${p.pid})`).join(', ');
                      requestConfirmedAction(target, 'end_application', 'End application', `Terminates verified application tree/group: ${list || target.name}.`);
                    }}>
                    End application…
                  </button>
                  <button type="button" disabled={ending || target.startTime <= 0}
                    onClick={() => requestConfirmedAction(target, 'force_terminate', 'Force terminate', 'Immediately kills the process without cleanup (SIGKILL).')}>
                    Force terminate…
                  </button>
                  <button type="button" disabled={ending || target.startTime <= 0}
                    onClick={() => { closePopup(true); void runAction(target, target.status.toLowerCase().includes('stop') ? 'resume' : 'suspend'); }}>
                    {target.status.toLowerCase().includes('stop') ? 'Resume process' : 'Suspend process'}
                  </button>
                  <button type="button" disabled={ending || target.startTime <= 0}
                    onClick={() => { closePopup(true); void runAction(target, 'set_priority', 'below_normal'); }}>
                    Lower priority
                  </button>
                </>
              )}
            </>
          )}
          {target.isProtected && <p className="note">Protected system or dashboard process.</p>}
        </> : <p className="note" role="status">Process is no longer available.</p>}
      </ProcessPopup>}
    </Panel>
  );
}

export function ProcessDetail({
  process, close, available, allProcesses = [], executeAction, openLocation, endProcess,
}: {
  process: Process | undefined;
  close: () => void;
  available: boolean;
  allProcesses?: Process[];
  executeAction?: (pid: number, startTime: number, action: ProcessActionKind, priority?: ProcessPriority) => Promise<ProcessActionReport>;
  openLocation?: (pid: number, startTime: number) => Promise<void>;
  endProcess?: (pid: number, startTime: number) => Promise<boolean>;
}) {
  const [confirming, setConfirming] = useState<{ action: ProcessActionKind; label: string; description: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [pssBytes, setPssBytes] = useState<number | null>(null);
  const cancelBtn = useRef<HTMLButtonElement>(null);
  const dismiss = <button className="icon-button" type="button" aria-label="Close process details" onClick={close}><X size={16} aria-hidden="true" /></button>;

  useEffect(() => {
    if (confirming) cancelBtn.current?.focus();
  }, [confirming]);

  useEffect(() => {
    setConfirming(null);
    setFeedback(null);
    setPssBytes(null);
    if (!process || typeof desktop.getProcessPss !== 'function') return;
    let cancelled = false;
    void desktop.getProcessPss([process.pid]).then((val) => {
      if (!cancelled) setPssBytes(val);
    }).catch(() => {});
    return () => { cancelled = true; };
  }, [process?.pid, process?.startTime]);

  if (!process) {
    return (
      <Panel title="Process details" action={dismiss} className="process-detail">
        <p className="note">{available ? 'The selected process is no longer present.' : 'Process telemetry is currently unavailable.'}</p>
      </Panel>
    );
  }

  const childCount = allProcesses.filter((p) => p.ppid === process.pid && p.pid !== process.pid).length;
  const intel = classifyProcess(process, childCount);
  const uptimeSeconds = process.startTime > 0 ? Math.max(0, Math.floor(Date.now() / 1000) - process.startTime) : null;
  const cachedIcon = process.iconKey ? iconUrlCache.get(process.iconKey) : null;

  async function run(action: ProcessActionKind, priority?: ProcessPriority) {
    if (!process || busy) return;
    setBusy(true);
    setFeedback(null);
    try {
      if (executeAction) {
        const res = await executeAction(process.pid, process.startTime, action, priority);
        setFeedback(res.message);
      } else if (endProcess && (action === 'graceful_close' || action === 'force_terminate')) {
        const ok = await endProcess(process.pid, process.startTime);
        setFeedback(ok ? `End requested for PID ${process.pid}.` : 'Process action cancelled.');
      }
    } catch (err) {
      setFeedback(typeof err === 'string' ? err : 'Process action failed.');
    } finally {
      setBusy(false);
    }
  }

  return (
    <Panel title="Process details" action={dismiss} className="process-detail">
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '6px' }}>
        {cachedIcon ? <img src={cachedIcon} alt="" width={20} height={20} style={{ objectFit: 'contain' }} /> : <ProcessIcon iconKey={process.iconKey} icons={{}} process={process} />}
        <h3 style={{ margin: 0 }} title={process.exePath ? `${process.name} — ${process.exePath}` : process.name}>{process.name}</h3>
        {process.isProtected && (
          <span className="process-protected-badge" title="Protected process" aria-label="Protected process">
            <Shield size={13} aria-hidden="true" />
          </span>
        )}
      </div>

      <div className="process-detail-section">
        <h4>Identity</h4>
        <dl className="fact-list">
          <div><dt>PID</dt><dd>{process.pid}</dd></div>
          {process.ppid != null && <div><dt>Parent PID</dt><dd>{process.ppid}</dd></div>}
          {process.user && <div><dt>Owner</dt><dd>{process.user}</dd></div>}
          <div><dt>Type</dt><dd>{intel.category}</dd></div>
          <div><dt>Visibility</dt><dd>{process.isForeground ? 'Foreground' : 'Background'}</dd></div>
          <div><dt>State</dt><dd>{process.status}</dd></div>
          {uptimeSeconds != null && <div><dt>Uptime</dt><dd>{formatUptime(uptimeSeconds)}</dd></div>}
          {process.threadCount != null && <div><dt>Threads</dt><dd>{process.threadCount}</dd></div>}
          <div><dt>Child processes</dt><dd>{childCount}</dd></div>
          {process.exePath && <div><dt>Executable</dt><dd style={{ wordBreak: 'break-all' }}>{process.exePath}</dd></div>}
        </dl>
      </div>

      <div className="process-detail-section">
        <h4>Live resource usage</h4>
        <dl className="fact-list">
          <div><dt>CPU capacity used</dt><dd>{formatPercent(process.cpuPercent)}</dd></div>
          <div><dt>Resident (RSS)</dt><dd>{formatBytes(process.memoryBytes)}</dd></div>
          <div><dt>Proportional (PSS)</dt><dd>{pssBytes != null ? formatBytes(pssBytes) : 'Unavailable'}</dd></div>
          <div><dt>Disk read / write</dt><dd>{process.diskReadBytesPerSec != null ? `${formatRate(process.diskReadBytesPerSec)} / ${formatRate(process.diskWriteBytesPerSec ?? 0)}` : 'Unavailable'}</dd></div>
          <div><dt>GPU / Network</dt><dd>Unavailable per process</dd></div>
        </dl>
      </div>

      <div className="process-detail-section">
        <h4>Process intelligence</h4>
        <dl className="fact-list">
          <div><dt>Role</dt><dd>{intel.description}</dd></div>
          <div><dt>OS component</dt><dd>{intel.belongsToOs ? 'Yes' : 'No'}</dd></div>
          <div><dt>Kind</dt><dd>{intel.isService ? 'Service / daemon' : 'Application / task'}</dd></div>
          <div><dt>Session importance</dt><dd>{intel.sessionImportance}</dd></div>
          <div><dt>Impact of closing</dt><dd>{intel.impact}</dd></div>
          <div><dt>Auto-restart</dt><dd>{intel.mayRestart ? 'Likely managed by service manager' : 'No'}</dd></div>
          <div><dt>Termination</dt><dd>{intel.terminationPermitted ? 'Permitted with confirmation' : `Blocked (${intel.protectionReason})`}</dd></div>
        </dl>
      </div>

      <div className="process-detail-section">
        <h4>Safety recommendation</h4>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '4px' }}>
          <StatusBadge tone={intel.tone}>{intel.category}</StatusBadge>
        </div>
        <p className="note">{intel.recommendation}</p>
      </div>

      <div className="process-detail-section">
        <h4>Process controls</h4>
        {confirming && (
          <div className="notice notice-warning" role="alertdialog" style={{ marginBottom: '8px' }}>
            <div>
              <strong>{confirming.label}</strong>
              <p>{confirming.description}</p>
            </div>
            <div style={{ display: 'flex', gap: '6px' }}>
              <button ref={cancelBtn} className="text-button" type="button" onClick={() => { setConfirming(null); setFeedback('Cancelled.'); }}>Cancel</button>
              <button className="text-button" type="button" disabled={busy} onClick={() => {
                const act = confirming.action;
                setConfirming(null);
                void run(act);
              }}>Confirm</button>
            </div>
          </div>
        )}
        {feedback && <p className="note" role="status">{feedback}</p>}
        <div className="detail-actions-grid">
          <button type="button" onClick={() => { void navigator.clipboard?.writeText(String(process.pid)); setFeedback('PID copied.'); }}>Copy PID</button>
          {process.exePath && <button type="button" onClick={() => { void navigator.clipboard?.writeText(process.exePath!); setFeedback('Executable path copied.'); }}>Copy path</button>}
          {openLocation && process.exePath && (
            <button type="button" onClick={() => void openLocation(process.pid, process.startTime)}>Open location</button>
          )}
          {executeAction && (
            <>
              <button type="button" disabled={busy || !intel.terminationPermitted} onClick={() => void run(process.status.toLowerCase().includes('stop') ? 'resume' : 'suspend')}>
                {process.status.toLowerCase().includes('stop') ? 'Resume' : 'Suspend'}
              </button>
              <button type="button" disabled={busy || !intel.terminationPermitted} onClick={() => void run('set_priority', 'below_normal')}>Lower priority</button>
              <button type="button" className="danger" disabled={busy || !intel.terminationPermitted}
                onClick={() => setConfirming({ action: 'graceful_close', label: `End ${process.name}`, description: 'Send a graceful termination signal.' })}>
                End process
              </button>
              <button type="button" className="danger" disabled={busy || !intel.terminationPermitted}
                onClick={() => {
                  const affected = allProcesses.filter((p) => p.pid === process.pid || p.ppid === process.pid).slice(0, 5);
                  const list = affected.map((p) => `${p.name} (${p.pid})`).join(', ');
                  setConfirming({ action: 'end_tree', label: `End tree (${process.name})`, description: `Terminates verified tree: ${list || process.name}.` });
                }}>
                End tree
              </button>
              <button type="button" className="danger" disabled={busy || !intel.terminationPermitted}
                onClick={() => {
                  const affected = allProcesses.filter((p) => p.pid === process.pid || p.ppid === process.pid).slice(0, 5);
                  const list = affected.map((p) => `${p.name} (${p.pid})`).join(', ');
                  setConfirming({ action: 'end_application', label: `End app (${process.name})`, description: `Terminates verified application tree/group: ${list || process.name}.` });
                }}>
                End app
              </button>
              <button type="button" className="danger" disabled={busy || !intel.terminationPermitted}
                onClick={() => setConfirming({ action: 'force_terminate', label: `Force kill ${process.name}`, description: 'Immediately terminate without cleanup.' })}>
                Force kill
              </button>
            </>
          )}
        </div>
      </div>
    </Panel>
  );
}
