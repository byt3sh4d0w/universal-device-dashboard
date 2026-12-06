import { lazy, memo, Suspense, useEffect, useState } from 'react';
import { blackBox, downloadHistory, historyMetrics } from '../lib/blackBox';
import type { Assessment, HistoryMetric, HistoryPage, HistorySession, RecordingStatus } from '../lib/blackBox';
import { formatBytes } from '../lib/format';
import type { Preferences } from '../lib/settings';
import { Panel } from './Panel';

const HistoryChart = lazy(() => import('./HistoryChart'));
const series = [{ key: 'cpu' as const, label: 'Recorded value' }];
const HOUR = 3_600_000;

function localDate(ms: number) {
  const date = new Date(ms);
  return new Date(ms - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

export const BlackBoxPage = memo(function BlackBoxPage({ available, theme, onCompare }: {
  available: boolean;
  theme: Preferences['theme'];
  onCompare?: (incident: number) => void;
}) {
  const [status, setStatus] = useState<RecordingStatus>();
  const [sessions, setSessions] = useState<HistorySession[]>([]);
  const [session, setSession] = useState<number>();
  const [retention, setRetention] = useState(7);
  const [metric, setMetric] = useState<HistoryMetric>('cpu_percent');
  const [window, setWindow] = useState(() => ({ start: Date.now() - HOUR, end: Date.now() + 60_000 }));
  const [from, setFrom] = useState(() => localDate(window.start));
  const [to, setTo] = useState(() => localDate(window.end));
  const [page, setPage] = useState<HistoryPage>();
  const [revision, setRevision] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [label, setLabel] = useState('');
  const [bookmarkAt, setBookmarkAt] = useState('');
  const [assessment, setAssessment] = useState<{ key: string; result: Assessment }>();
  const assessmentKey = `${session}:${window.start}:${window.end}`;

  useEffect(() => {
    if (!available) return;
    let current = true;
    Promise.all([blackBox.status(), blackBox.sessions()]).then(([result, rows]) => {
      if (!current) return;
      setStatus(result);
      setRetention(result.preferences.retentionDays);
      setSessions(rows);
      setSession((selected) => rows.some((row) => row.id === selected) ? selected : rows[0]?.id);
    }).catch((reason: unknown) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [available, revision]);

  useEffect(() => {
    if (!available || session === undefined) return;
    let current = true;
    setPage(undefined);
    setBookmarkAt('');
    blackBox.read(session, metric, window.start, window.end).then((result) => {
      if (current) setPage(result);
    }).catch((reason: unknown) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [available, session, metric, window, revision]);

  function apply(start: number, end: number) {
    start = Math.floor(start);
    end = Math.floor(end);
    if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || start >= end) {
      setError('Enter a start date and time before the end.');
      return;
    }
    setError('');
    setFrom(localDate(start));
    setTo(localDate(end));
    setWindow({ start, end });
  }

  async function save(enabled: boolean) {
    setBusy(true);
    setError('');
    try {
      setStatus(await blackBox.configure({ enabled, retentionDays: retention }));
      setRevision((value) => value + 1);
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  async function saveBookmark() {
    if (session === undefined || bookmarkAt === '' || !label.trim()) return;
    setBusy(true);
    setError('');
    try {
      await blackBox.bookmark(session, Number(bookmarkAt), label);
      setLabel('');
      setRevision((value) => value + 1);
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  async function diagnose() {
    if (session === undefined) return;
    setBusy(true);
    setError('');
    try {
      const result = await blackBox.diagnose(session, window.start, window.end);
      setAssessment({ key: assessmentKey, result });
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  if (!available) return <Panel title="System Black Box"><p className="note">Open the desktop app to record and inspect local history.</p></Panel>;

  const span = window.end - window.start;
  const observations = page?.observations ?? [];
  const points = observations.map((point) => ({
    time: point.timestampMs, cpu: point.value ?? null, memory: null, gpu: null, storage: null, rx: null, tx: null,
  }));
  const gaps = observations.filter((point) => point.status === 'gap' || point.status === 'stale');
  const definition = historyMetrics[metric];
  const hasData = observations.some((point) => point.status === 'ok');
  const diagnosis = assessment?.key === assessmentKey ? assessment.result : undefined;

  return <div className="stack">
    <Panel title="Recording">
      {status ? <div className="stack">
        <p>{status.preferences.enabled ? 'Recording enabled' : 'Recording off'} · {formatBytes(status.storageBytes)} allocated</p>
        {status.writeFailed && <p role="status">Black Box could not persist a recent recording batch.</p>}
        <div className="black-box-controls">
          <button type="button" disabled={busy} onClick={() => void save(!status.preferences.enabled)}>
            {status.preferences.enabled ? 'Stop recording' : 'Start recording'}
          </button>
          <label>Retention <input type="number" min={1} max={30} value={retention} onChange={(event) => setRetention(event.currentTarget.valueAsNumber)} /> days</label>
          <button type="button" disabled={busy || !Number.isInteger(retention) || retention < 1 || retention > 30}
            onClick={() => void save(status.preferences.enabled)}>Save retention</button>
          <button type="button" onClick={() => { setError(''); setRevision((value) => value + 1); }}>Refresh</button>
        </div>
      </div> : !error && <p role="status">Opening recording history…</p>}
      {error && <p role="alert">{error}</p>}
    </Panel>
    {status && <Panel title="Performance timeline">
      {sessions.length === 0 ? <p className="note">No recording sessions yet. Enable recording and refresh after the collector has saved its first batch.</p> : <>
        <div className="black-box-controls">
          <label>Local device session <select value={session ?? ''} onChange={(event) => {
            const selected = sessions.find((row) => row.id === Number(event.currentTarget.value));
            if (!selected) return;
            setSession(selected.id);
            apply(selected.startedAtMs, selected.startedAtMs + HOUR);
          }}>{sessions.map((row) => <option value={row.id} key={row.id}>{new Date(row.startedAtMs).toLocaleString()}</option>)}</select></label>
          <label>Metric <select value={metric} onChange={(event) => setMetric(event.currentTarget.value as HistoryMetric)}>
            {Object.entries(historyMetrics).map(([key, item]) => <option value={key} key={key}>{item.label}</option>)}
          </select></label>
        </div>
        <form className="black-box-controls" onSubmit={(event) => { event.preventDefault(); apply(Date.parse(from), Date.parse(to)); }}>
          <label>From <input type="datetime-local" required value={from} onChange={(event) => setFrom(event.currentTarget.value)} /></label>
          <label>To <input type="datetime-local" required value={to} onChange={(event) => setTo(event.currentTarget.value)} /></label>
          <button type="submit">Apply range</button>
        </form>
        <div className="black-box-controls">
          <button type="button" disabled={window.start <= 0} onClick={() => { const start = Math.max(0, window.start - span / 2); apply(start, start + span); }}>Earlier</button>
          <button type="button" onClick={() => apply(window.start + span / 2, window.end + span / 2)}>Later</button>
          <button type="button" disabled={span <= 60_000} onClick={() => apply(window.start + span / 4, window.end - span / 4)}>Zoom in</button>
          <button type="button" onClick={() => apply(Math.max(0, window.start - span / 2), window.end + span / 2)}>Zoom out</button>
        </div>
        {!page && !error && <p role="status">Loading timeline…</p>}
        {page && <>
          {page.truncated && <p role="status">Showing the first 3,599 observations. Narrow the range for the remaining readings.</p>}
          {gaps.length > 0 && <p>{gaps.length} gaps or stale readings in this range.</p>}
          {hasData ? <div className="black-box-chart"><Suspense fallback={<p>Loading chart…</p>}>
            <HistoryChart history={points} series={series} end={window.end} minutes={span / 60_000}
              theme={theme} kind={definition.kind} label={definition.label} showScale historical />
          </Suspense></div> : <p className="note">{observations.length ? 'No available readings for this metric in the selected range.' : 'No samples in the selected range.'}</p>}
          {observations.length > 0 && <div className="black-box-controls">
            <button type="button" onClick={() => downloadHistory(page, 'csv')}>Export CSV</button>
            <button type="button" onClick={() => downloadHistory(page, 'json')}>Export JSON</button>
            <label>Bookmark time <select value={bookmarkAt} onChange={(event) => setBookmarkAt(event.currentTarget.value)}>
              <option value="">Select a sample</option>
              {observations.map((point) => <option key={point.timestampMs} value={point.timestampMs}>{new Date(point.timestampMs).toLocaleString()}</option>)}
            </select></label>
            <label>Bookmark label <input value={label} maxLength={120} onChange={(event) => setLabel(event.currentTarget.value)} /></label>
            <button type="button" disabled={busy || !bookmarkAt || !label.trim()} onClick={() => void saveBookmark()}>Add bookmark</button>
          </div>}
          {page.bookmarks.length > 0 && <ul>{page.bookmarks.map((item) =>
            <li key={item.timestampMs}>{new Date(item.timestampMs).toLocaleString()} · {item.label}</li>)}</ul>}
        </>}
      </>}
    </Panel>}
    {session !== undefined && <Panel title="System Doctor">
      <div className="black-box-controls">
        <button type="button" disabled={busy} onClick={() => void diagnose()}>Analyze selected range</button>
      </div>
      {diagnosis && <div className="stack">
        {diagnosis.truncated && <p role="status">Analysis reached its query limit. Narrow the time range for more detail.</p>}
        {diagnosis.findings.length === 0 && <p className="note">{diagnosis.measuredMetrics
          ? 'No sustained threshold crossings in the available readings.'
          : 'The selected range has no usable readings for the current diagnostic rules.'}</p>}
        {diagnosis.findings.map((finding) => <article className="panel stack" key={`${finding.metric}:${finding.confirmedAtMs}`}>
          <h3>{finding.title}</h3>
          <p>{finding.severity === 'warning' ? 'Warning' : finding.severity} · {finding.component} · {new Date(finding.confirmedAtMs).toLocaleString()}</p>
          <p>Peak {finding.peak.toFixed(1)}{historyMetrics[finding.metric].kind === 'temperature' ? ' °C' : '%'} across {finding.sampleCount} readings.</p>
          <p>{finding.contributingFactors} {finding.limitation}</p>
          <p>{finding.recommendation}</p>
          <div className="black-box-controls"><button type="button" onClick={() => {
            setMetric(finding.metric);
            apply(Math.max(0, finding.startedAtMs - 30_000), finding.confirmedAtMs + 30_000);
          }}>View evidence in timeline</button>
          {onCompare && <button type="button" onClick={() => onCompare(finding.confirmedAtMs)}>Compare nearby captures</button>}
          </div>
        </article>)}
      </div>}
    </Panel>}
  </div>;
});
