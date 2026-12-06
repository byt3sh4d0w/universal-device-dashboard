import { ArrowDown, ArrowUp, ChevronsUpDown, Columns3, Ellipsis, Search, SquareTerminal, X } from 'lucide-react';
import { memo, useCallback, useDeferredValue, useMemo, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { formatBytes, formatPercent } from '../lib/format';
import { filterProcesses, processIdentity } from '../lib/processes';
import type { ProcessSort, SortColumn } from '../lib/processes';
import { metricValue } from '../lib/telemetry';
import type { Metric, Process } from '../types/telemetry';
import { Panel } from './Panel';
import { ProcessPopup } from './ProcessPopup';
import type { PopupAnchor } from './ProcessPopup';
import { MetricState } from './Status';

const columns: { name: string; key: SortColumn; numeric?: boolean }[] = [
  { name: 'Name', key: 'name' },
  { name: 'CPU', key: 'cpuPercent', numeric: true },
  { name: 'Memory', key: 'memoryBytes', numeric: true },
  { name: 'PID', key: 'pid', numeric: true },
  { name: 'Status', key: 'status' },
];
const uncollectedColumns = ['Disk', 'Network', 'GPU'];
const emptyProcesses: Process[] = [];

type OpenRow = (id: string, anchor: PopupAnchor) => void;

function below(trigger: HTMLElement): PopupAnchor {
  const bounds = trigger.getBoundingClientRect();
  return { x: bounds.left, y: bounds.bottom + 4, trigger };
}

function memoryShare(bytes: number | null | undefined, capacity?: number) {
  return bytes != null && capacity != null && capacity > 0 ? bytes / capacity * 100 : null;
}

function heat(value: number | null, fullScale: number): CSSProperties | undefined {
  if (value == null || value <= 0) return undefined;
  return { backgroundColor: `color-mix(in srgb, var(--accent) ${Math.min(32, 4 + value / fullScale * 28)}%, transparent)` };
}

const ProcessRow = memo(function ProcessRow({
  id, name, pid, cpuPercent, memoryBytes, status, selected, select, visible, capacity, memoryPercent, open,
}:
  Pick<Process, 'name' | 'pid' | 'cpuPercent' | 'memoryBytes' | 'status'> & {
    id: string;
    selected: boolean;
    select: (id: string | null) => void;
    visible: ReadonlySet<SortColumn>;
    capacity?: number;
    memoryPercent: boolean;
    open: OpenRow;
  }) {
  const share = memoryShare(memoryBytes, capacity);
  const menuButton = useRef<HTMLButtonElement>(null);
  return (
    <tr data-selected={selected} onContextMenu={(event) => {
      event.preventDefault();
      if (menuButton.current) open(id, { x: event.clientX, y: event.clientY, trigger: menuButton.current });
    }}>
      <td className="process-name">
        <div className="process-name-controls">
          <button type="button" className="process-inspect" title={name} aria-label={`Inspect ${name}, PID ${pid}`}
            aria-pressed={selected} onClick={() => select(selected ? null : id)}>
            <span className="process-icon"><SquareTerminal size={13} aria-hidden="true" /></span>
            <span>{name}</span>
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
      {visible.has('pid') && <td className="number">{pid}</td>}
      {visible.has('status') && <td><span className="table-status" title={status}>{status}</span></td>}
    </tr>
  );
});

type OpenPopup = PopupAnchor & ({ kind: 'columns' } | { kind: 'process'; id: string });

export function ProcessTable({ metric, selected, select, cpuUsage, memoryUsed, memoryCapacity, endProcess }: {
  metric?: Metric<Process[]>;
  selected: string | null;
  select: (id: string | null) => void;
  cpuUsage?: number;
  memoryUsed?: number;
  memoryCapacity?: number;
  endProcess?: (pid: number, startTime: number) => Promise<boolean>;
}) {
  const processes = metricValue(metric) ?? emptyProcesses;
  const [search, setSearch] = useState('');
  const [sort, setSort] = useState<ProcessSort>({ column: 'cpuPercent', direction: 'desc' });
  const [visible, setVisible] = useState(() => new Set(columns.map(({ key }) => key)));
  const [memoryPercent, setMemoryPercent] = useState(false);
  const [popup, setPopup] = useState<OpenPopup | null>(null);
  const [notice, setNotice] = useState('');
  const [ending, setEnding] = useState(false);
  const columnsButton = useRef<HTMLButtonElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const deferredSearch = useDeferredValue(search);
  const filtered = useMemo(() => filterProcesses(processes, deferredSearch, sort), [processes, deferredSearch, sort]);
  const displayedColumns = columns.filter(({ key }) => visible.has(key));
  const target = popup?.kind === 'process' ? processes.find((process) => processIdentity(process) === popup.id) : undefined;
  const openRow = useCallback<OpenRow>((id, anchor) => setPopup({ ...anchor, kind: 'process', id }), []);

  const closePopup = useCallback((restoreFocus: boolean) => {
    setPopup(null);
    if (restoreFocus) (popup?.trigger.isConnected ? popup.trigger : columnsButton.current)?.focus();
  }, [popup]);

  function resetScroll() {
    if (scroller.current) scroller.current.scrollTop = 0;
  }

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

  async function copy(value: string, label: string) {
    closePopup(true);
    try {
      await navigator.clipboard.writeText(value);
      setNotice(`${label} copied.`);
    } catch {
      setNotice(`Could not copy ${label.toLowerCase()}.`);
    }
  }

  async function requestEnd(target: Process) {
    if (!endProcess || ending) return;
    closePopup(true);
    setEnding(true);
    setNotice('');
    try {
      const ended = await endProcess(target.pid, target.startTime);
      setNotice(ended ? `End requested for PID ${target.pid}.` : 'Process action cancelled.');
    } catch (error) {
      setNotice(typeof error === 'string' ? error : 'Could not request a process end.');
    } finally {
      setEnding(false);
    }
  }

  return (
    <Panel
      title="Running processes"
      className="process-panel"
      action={metric?.status === 'ok' && <span className="count-tag">{deferredSearch.trim()
        ? `${filtered.length.toLocaleString()} of ${processes.length.toLocaleString()} processes`
        : `${processes.length.toLocaleString()} processes`}</span>}
    >
      <div className="process-toolbar">
        <label className="search-control">
          <Search size={15} aria-hidden="true" />
          <input
            type="search"
            aria-label="Search processes"
            placeholder="Search by name or PID"
            value={search}
            onChange={(event) => { setSearch(event.currentTarget.value); resetScroll(); }}
          />
        </label>
        <button className="process-columns-button" type="button" ref={columnsButton} aria-haspopup="dialog"
          aria-expanded={popup?.kind === 'columns'}
          onClick={(event) => {
            if (popup?.kind === 'columns') closePopup(true);
            else setPopup({ ...below(event.currentTarget), kind: 'columns' });
          }}>
          <Columns3 size={16} aria-hidden="true" /> Columns
        </button>
      </div>
      {notice && <p className="note" role="status">{notice}</p>}
      <div className="table-scroll process-scroll" ref={scroller} role="region" aria-label="Process list" tabIndex={0}>
        <table className="data-table process-table">
          <thead onContextMenu={(event) => {
            event.preventDefault();
            if (columnsButton.current) setPopup({
              kind: 'columns', x: event.clientX, y: event.clientY, trigger: columnsButton.current,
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
                      <span>{name}<SortIcon size={12} aria-hidden="true" /></span>
                    </button>
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody>
            {filtered.map((process) => {
              const id = processIdentity(process);
              return <ProcessRow key={id} {...process} id={id} selected={selected === id} select={select}
                visible={visible} capacity={memoryCapacity} memoryPercent={memoryPercent} open={openRow} />;
            })}
            {!filtered.length && (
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
          {endProcess && <button type="button" disabled={ending || target.startTime <= 0}
            onClick={() => void requestEnd(target)}>End process…</button>}
        </> : <p className="note" role="status">Process is no longer available.</p>}
      </ProcessPopup>}
    </Panel>
  );
}

export function ProcessDetail({ process, close, available }: {
  process: Process | undefined;
  close: () => void;
  available: boolean;
}) {
  const dismiss = <button className="icon-button" type="button" aria-label="Close process details" onClick={close}><X size={16} aria-hidden="true" /></button>;
  return (
    <Panel title="Process details" action={dismiss} className="process-detail">
      {process ? (
        <>
          <h3>{process.name}</h3>
          <dl className="fact-list">
            <div><dt>PID</dt><dd>{process.pid}</dd></div>
            <div><dt>State</dt><dd>{process.status}</dd></div>
            <div><dt>CPU capacity used</dt><dd>{formatPercent(process.cpuPercent)}</dd></div>
            <div><dt>Resident / working set</dt><dd>{formatBytes(process.memoryBytes)}</dd></div>
          </dl>
          <p className="note">CPU is a percentage of total logical CPU capacity.</p>
        </>
      ) : (
        <p className="note">{available ? 'The selected process is no longer present.' : 'Process telemetry is currently unavailable.'}</p>
      )}
    </Panel>
  );
}
