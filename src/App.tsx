import {
  Activity, ArrowLeft, Bell, ChartNoAxesCombined, ChevronDown, ChevronRight, Cpu, HardDrive,
  Info, List, Menu, Monitor, Network, RefreshCw, ServerCog, Settings2,
  Shapes,
} from 'lucide-react';
import { Suspense, lazy, useCallback, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { desktop } from './lib/desktop';
import { formatTime } from './lib/format';
import { processIdentity } from './lib/processes';
import type { ProcessViewMode } from './lib/processes';
import { defaultPreferences } from './lib/settings';
import type { Preferences } from './lib/settings';
import { metricValue, trimHistory } from './lib/telemetry';
import { ProcessDetail, ProcessTable, ProcessToolbar } from './components/ProcessTable';
import type { Resource, ResourceData } from './components/ResourceCards';
import { CpuDetailPage, GpuDetailPage, MemoryDetailPage } from './components/ComputeDetails';
import { NetworkAdapterDetails, StorageActivityDetails } from './components/IoDetails';
import { InventoryPage } from './components/InventoryPage';
import { Settings } from './components/Settings';
import { MissingMetricStatus, StatusBadge } from './components/Status';
import {
  AlertsPage, DevicesPage, HardwarePage, NetworkPage, PerformancePage,
  StoragePage, SystemPage,
} from './components/TelemetryPages';
import { useTelemetry } from './useTelemetry';

const BlackBoxPage = lazy(() => import('./components/BlackBoxPage').then((m) => ({ default: m.BlackBoxPage })));
const ChangeDetectivePage = lazy(() => import('./components/ChangeDetectivePage').then((m) => ({ default: m.ChangeDetectivePage })));

const pages = {
  Performance: { icon: ChartNoAxesCombined, description: 'Live CPU, memory, GPU, storage, and network activity.' },
  System: { icon: Info, description: 'Device identity, operating system, and hardware at a glance.' },
  Devices: { icon: Monitor, description: 'Discovered devices and available telemetry sources.' },
  Processes: { icon: List, description: 'Inspect current processes by CPU, memory, and state.' },
  Storage: { icon: HardDrive, description: 'Space available on mounted filesystems.' },
  Network: { icon: Network, description: 'Traffic and byte counters across local interfaces.' },
  Hardware: { icon: Cpu, description: 'Processor, architecture, and operating system details.' },
  Services: { icon: ServerCog, description: 'Operating system service inventory.' },
  Applications: { icon: Shapes, description: 'Applications reported by the local operating system.' },
  Alerts: { icon: Bell, description: 'Local CPU and memory threshold crossings.' },
  'Black Box': { icon: Activity, description: 'Review recorded telemetry, gaps, and incident bookmarks.' },
  'Change Detective': { icon: List, description: 'Compare captures of the local system.' },
  Settings: { icon: Settings2, description: 'Adjust telemetry, alert thresholds, and appearance.' },
};
type Page = keyof typeof pages;
const primaryPages: Page[] = ['Performance', 'System', 'Devices', 'Processes', 'Storage', 'Network', 'Hardware', 'Services', 'Applications'];
const secondaryPages: Page[] = ['Black Box', 'Change Detective', 'Alerts', 'Settings'];
const performanceDetails = {
  cpu: { title: 'CPU details', View: CpuDetailPage },
  memory: { title: 'Memory details', View: MemoryDetailPage },
  gpu: { title: 'GPU details', View: GpuDetailPage },
};

interface Notice {
  title: string;
  message: string;
  tone: 'neutral' | 'warning' | 'negative';
}

export function App() {
  const [page, setPage] = useState<Page>('Performance');
  const [selectedMetric, setSelectedMetric] = useState<keyof typeof performanceDetails | null>(null);
  const [collapsed, setCollapsed] = useState(false);
  const [preferences, setPreferences] = useState(defaultPreferences);
  const [deviceId, setDeviceId] = useState('');
  const [selectedProcess, setSelectedProcess] = useState<string | null>(null);
  const [processSearch, setProcessSearch] = useState('');
  const [processViewMode, setProcessViewMode] = useState<ProcessViewMode>('processes');
  const [processForegroundOnly, setProcessForegroundOnly] = useState(false);
  const [columnsOpen, setColumnsOpen] = useState(false);
  const [columnsTrigger, setColumnsTrigger] = useState<{ seq: number; anchor: HTMLElement | null }>({ seq: 0, anchor: null });
  const [csvExportTrigger, setCsvExportTrigger] = useState(0);
  const [incident, setIncident] = useState<number | null>(null);
  const [initialTime] = useState(Date.now);
  const main = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const { available, data, devices, deviceError, connectionError, stale, startupDelayed, retry } = useTelemetry(
    preferences,
    page === 'Processes' || page === 'System',
  );
  const { snapshot } = data;
  const device = devices?.find((item) => item.id === deviceId) ?? devices?.[0];
  const end = snapshot?.sampledAtMs ?? initialTime;
  const history = useMemo(() => trimHistory(data.history, end, preferences.historyMinutes), [data.history, end, preferences.historyMinutes]);
  const resourceData: ResourceData = { history, end, snapshot, preferences };
  const processes = metricValue(snapshot?.processes);
  const process = selectedProcess ? processes?.find((item) => processIdentity(item) === selectedProcess) : undefined;
  const hasPartialMetrics = snapshot && [
    snapshot.cpu, snapshot.memory, snapshot.disks, snapshot.network,
    ...(snapshot.processes.reason === 'Process list omitted on non-process view' ? [] : [snapshot.processes]),
    snapshot.hardware, snapshot.uptimeSeconds,
  ].some(({ status }) => status !== 'ok');
  const lastUpdated = snapshot ? formatTime(snapshot.sampledAtMs) : null;
  let notice: Notice | undefined;

  if (!available) {
    notice = { title: 'Desktop app required', message: 'Open Universal Device Dashboard in its desktop window to collect local device telemetry.', tone: 'neutral' };
  } else if (connectionError) {
    notice = {
      title: snapshot ? 'Connection error · Stale data' : 'Telemetry connection error',
      message: lastUpdated ? `Showing the last reading from ${lastUpdated}.` : 'The desktop collector could not be reached. Retry to check the connection.',
      tone: 'negative',
    };
  } else if (stale && lastUpdated) {
    notice = { title: 'Stale data', message: `Showing the last reading from ${lastUpdated} while the collector catches up.`, tone: 'warning' };
  } else if (startupDelayed) {
    notice = { title: 'Waiting for the collector', message: 'The desktop collector has yet to return a first sample. Retry to check for new readings.', tone: 'warning' };
  } else if (deviceError && page === 'Devices') {
    notice = { title: 'Device discovery error', message: 'Retry to reload the local device registry.', tone: 'negative' };
  }

  const resetContent = useCallback(() => {
    main.current?.scrollTo?.(0, 0);
    window.requestAnimationFrame(() => heading.current?.focus({ preventScroll: true }));
  }, []);

  const compareIncident = useCallback((timestamp: number) => {
    setIncident(timestamp);
    setPage('Change Detective');
    setSelectedMetric(null);
    resetContent();
  }, [resetContent]);

  function navigate(next: Page) {
    if (page === next && !selectedMetric) return;
    if (next === 'Change Detective') setIncident(null);
    setPage(next);
    setSelectedMetric(null);
    resetContent();
  }

  function openResource(resource: Resource) {
    if (resource === 'storage' || resource === 'network') {
      navigate(resource === 'storage' ? 'Storage' : 'Network');
      return;
    }
    setSelectedMetric(resource);
    resetContent();
  }

  async function save(next: Preferences) {
    if (next.refreshSeconds !== preferences.refreshSeconds) await desktop.refresh(next.refreshSeconds);
    if (next.performanceMode !== preferences.performanceMode && typeof desktop.setPerformanceMode === 'function') {
      await desktop.setPerformanceMode(next.performanceMode ?? 'live');
    }
    setPreferences(next);
  }

  function navItems(items: Page[]) {
    return items.map((item) => {
      const Icon = pages[item].icon;
      return (
        <button
          key={item}
          type="button"
          aria-current={page === item ? 'page' : undefined}
          className={`nav-item ${page === item ? 'nav-active' : ''}`}
          title={collapsed ? item : undefined}
          onClick={() => navigate(item)}
        >
          <Icon size={17} aria-hidden="true" />
          <span>{item}</span>
        </button>
      );
    });
  }

  const canControl = available && !stale && !connectionError
    && snapshot?.capabilities.some(({ id, status }) => id === 'process_actions' && status === 'supported');
  const detail = selectedProcess && (
    <ProcessDetail
      process={process}
      available={processes !== null}
      allProcesses={processes ?? undefined}
      close={() => setSelectedProcess(null)}
      endProcess={canControl ? desktop.requestProcessEnd : undefined}
      executeAction={canControl && typeof desktop.executeProcessAction === 'function'
        ? desktop.executeProcessAction : undefined}
      openLocation={canControl && typeof desktop.openProcessLocation === 'function'
        ? desktop.openProcessLocation : undefined}
    />
  );
  const activeMetric = page === 'Performance' && selectedMetric ? performanceDetails[selectedMetric] : null;
  let content: ReactNode;
  switch (page) {
    case 'Processes': {
      const memory = metricValue(snapshot?.memory);
      const canControl = available && !stale && !connectionError
        && snapshot?.capabilities.some(({ id, status }) => id === 'process_actions' && status === 'supported');
      content = (
        <div className={`process-page ${detail ? 'process-layout' : ''}`}>
          <ProcessTable metric={snapshot?.processes} selected={selectedProcess} select={setSelectedProcess}
            cpuUsage={metricValue(snapshot?.cpu)?.usagePercent} memoryUsed={memory?.usedBytes}
            memoryCapacity={memory?.totalBytes}
            externalHeader
            search={processSearch}
            onSearchChange={setProcessSearch}
            viewMode={processViewMode}
            foregroundOnly={processForegroundOnly}
            columnsTrigger={columnsTrigger}
            csvExportTrigger={csvExportTrigger}
            onColumnsOpenChange={setColumnsOpen}
            endProcess={canControl ? desktop.requestProcessEnd : undefined}
            executeAction={canControl && typeof desktop.executeProcessAction === 'function'
              ? desktop.executeProcessAction : undefined}
            openLocation={canControl && typeof desktop.openProcessLocation === 'function'
              ? desktop.openProcessLocation : undefined} />
          {detail}
        </div>
      );
      break;
    }
    case 'Devices': content = <DevicesPage devices={devices} snapshot={snapshot} deviceError={deviceError} available={available} />; break;
    case 'System': content = <SystemPage snapshot={snapshot} device={device} openHardware={() => navigate('Hardware')} />; break;
    case 'Performance': content = activeMetric ? (
      <div className="stack">
        <button className="text-button" type="button" onClick={() => navigate('Performance')}><ArrowLeft size={14} aria-hidden="true" /> Back to Performance</button>
        <activeMetric.View data={resourceData} />
      </div>
    ) : <PerformancePage data={resourceData} openResource={openResource} />; break;
    case 'Storage': content = <div className="stack"><StorageActivityDetails data={resourceData} /><StoragePage data={resourceData} /></div>; break;
    case 'Network': content = <div className="stack"><NetworkAdapterDetails data={resourceData} /><NetworkPage data={resourceData} /></div>; break;
    case 'Hardware': content = <HardwarePage snapshot={snapshot} />; break;
    case 'Services': content = <InventoryPage key="services" kind="services" available={available} />; break;
    case 'Applications': content = <InventoryPage key="applications" kind="applications" available={available} />; break;
    case 'Alerts': content = <AlertsPage alerts={data.alerts} preferences={preferences} />; break;
    case 'Black Box': content = <BlackBoxPage available={available} theme={preferences.theme} onCompare={compareIncident} />; break;
    case 'Change Detective': content = <ChangeDetectivePage available={available} incident={incident} />; break;
    case 'Settings': content = <Settings preferences={preferences} save={save} desktopAvailable={available} />; break;
  }

  const missingMetricStatus = !available ? 'unavailable' : connectionError || startupDelayed ? 'error' : 'warming_up';

  return (
    <div data-theme={preferences.theme} className={`shell ${collapsed ? 'sidebar-collapsed' : ''}`}>
      <aside className="sidebar" id="dashboard-sidebar" aria-label="Dashboard sidebar">
        <div className="wordmark">
          <span className="brand-icon" aria-hidden="true"><Activity size={21} strokeWidth={2.25} /></span>
          <span className="brand-name">Universal Device<small>Dashboard</small></span>
        </div>
        <div className="sidebar-scroll">
          <nav aria-label="Dashboard pages">
            <div>{navItems(primaryPages)}</div>
            <div className="secondary-nav">{navItems(secondaryPages)}</div>
          </nav>
        </div>
        <div className="sidebar-foot">
          <span className="device-icon"><Monitor size={15} aria-hidden="true" /></span>
          <div><strong>{device?.name ?? 'This device'}</strong><small>{device ? device.platform : 'Local monitoring'}</small></div>
        </div>
      </aside>
      <div className="workspace">
        <header className="topbar">
          <div className="breadcrumbs">
            <button type="button" className="icon-button sidebar-toggle" onClick={() => setCollapsed(!collapsed)} aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'} aria-expanded={!collapsed} aria-controls="dashboard-sidebar">
              <Menu size={17} aria-hidden="true" />
            </button>
            <span className="breadcrumb-label">Dashboard</span>
            <ChevronRight className="breadcrumb-label" size={13} aria-hidden="true" />
            <span>{page}</span>
          </div>
          <div className="header-tools">
            <label className="device-picker">
              <Monitor size={15} aria-hidden="true" />
              <select aria-label="Select device" value={device?.id ?? ''} disabled={!devices?.length} onChange={(event) => setDeviceId(event.currentTarget.value)}>
                {!devices?.length && <option value="">This device</option>}
                {devices?.map((entry) => <option key={entry.id} value={entry.id}>{entry.name}</option>)}
              </select>
              <ChevronDown size={13} aria-hidden="true" />
            </label>
            {available && (
              <button className="icon-button" type="button" onClick={retry} aria-label="Check for a new telemetry sample" title="Check for a new sample">
                <RefreshCw size={16} aria-hidden="true" />
              </button>
            )}
          </div>
        </header>
        <main ref={main} className={page === 'Processes' ? 'content content-processes' : 'content'} id="main-content">
          <div className={`page-heading ${page === 'Processes' ? 'process-page-heading' : ''}`}>
            <div className="title-group">
              <h1 ref={heading} tabIndex={-1}>{activeMetric?.title ?? page}</h1>
              {!activeMetric && <p>{pages[page].description}</p>}
            </div>
            {page === 'Processes' && (
              <ProcessToolbar
                search={processSearch}
                onSearchChange={setProcessSearch}
                viewMode={processViewMode}
                onViewModeChange={setProcessViewMode}
                foregroundOnly={processForegroundOnly}
                onForegroundOnlyChange={() => setProcessForegroundOnly((v) => !v)}
                onExportCsv={() => setCsvExportTrigger((n) => n + 1)}
                columnsOpen={columnsOpen}
                onColumnsClick={(anchor) => setColumnsTrigger((prev) => ({ seq: prev.seq + 1, anchor }))}
              />
            )}
            <div className="freshness">
              {!available ? <StatusBadge>Desktop required</StatusBadge>
                : connectionError ? <StatusBadge tone="negative">{snapshot ? 'Stale' : 'Connection error'}</StatusBadge>
                  : stale ? <StatusBadge tone="warning">Stale</StatusBadge>
                    : startupDelayed ? <StatusBadge tone="warning">Delayed</StatusBadge>
                      : !snapshot ? <StatusBadge>Collecting</StatusBadge>
                        : hasPartialMetrics ? <StatusBadge tone="warning">Partial</StatusBadge>
                          : <StatusBadge tone="positive">Live</StatusBadge>}
              {lastUpdated && <time dateTime={new Date(end).toISOString()}>Sampled {lastUpdated}</time>}
            </div>
          </div>
          {notice && (
            <div className={`notice notice-${notice.tone}`} role="status">
              <Activity size={17} aria-hidden="true" />
              <div><strong>{notice.title}</strong><p>{notice.message}</p></div>
              {available && <button className="text-button" type="button" onClick={retry}>Retry</button>}
            </div>
          )}
          <MissingMetricStatus.Provider value={missingMetricStatus}>
            <Suspense fallback={<p className="note">Loading view…</p>}>
              {content}
            </Suspense>
          </MissingMetricStatus.Provider>
        </main>
      </div>
    </div>
  );
}
