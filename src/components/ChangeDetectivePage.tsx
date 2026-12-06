import { invoke } from '@tauri-apps/api/core';
import { memo, useEffect, useState } from 'react';
import { Panel } from './Panel';

const categories = {
  applications: 'Applications', services: 'Services', operating_system: 'Operating system',
  hardware: 'Hardware', graphics_drivers: 'Graphics drivers', network_interfaces: 'Network interfaces',
};
type Category = keyof typeof categories;
interface Capture { id: number; capturedAtMs: number }
interface Item { name: string; detail: string | null }
interface Comparison {
  changes: { category: Category; kind: 'added' | 'removed' | 'changed'; before: Item | null; after: Item | null }[];
  incompleteCategories: Category[];
  truncated: boolean;
}

function defaultPair(captures: Capture[], incident: number | null) {
  if (incident === null) return { before: captures[1]?.id, after: captures[0]?.id };
  return {
    before: captures.find((item) => item.capturedAtMs <= incident)?.id,
    after: [...captures].reverse().find((item) => item.capturedAtMs > incident)?.id,
  };
}

export const ChangeDetectivePage = memo(function ChangeDetectivePage({ available, incident }: {
  available: boolean;
  incident: number | null;
}) {
  const [captures, setCaptures] = useState<Capture[]>();
  const [selection, setSelection] = useState<{ before?: number; after?: number }>({});
  const [comparison, setComparison] = useState<Comparison>();
  const [category, setCategory] = useState<Category | ''>('');
  const [search, setSearch] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    if (!available) return;
    let active = true;
    invoke<Capture[]>('list_system_changes').then((rows) => {
      if (!active) return;
      setCaptures(rows);
      setSelection(defaultPair(rows, incident));
    }).catch((reason: unknown) => { if (active) setError(String(reason)); });
    return () => { active = false; };
  }, [available, incident]);

  async function capture() {
    setBusy(true);
    setError('');
    try {
      await invoke<Capture>('capture_system_change');
      const rows = await invoke<Capture[]>('list_system_changes');
      setCaptures(rows);
      setSelection(defaultPair(rows, incident));
      setComparison(undefined);
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  async function compare() {
    setBusy(true);
    setError('');
    setComparison(undefined);
    try {
      setComparison(await invoke<Comparison>('compare_system_changes', {
        previous: selection.before, latest: selection.after,
      }));
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  if (!available) return <Panel title="System captures"><p className="note">Open the desktop app to compare local system captures.</p></Panel>;
  const query = search.trim().toLowerCase();
  const results = comparison?.changes.filter((change) => (!category || change.category === category)
    && [change.before?.name, change.after?.name, change.before?.detail, change.after?.detail]
      .some((text) => text?.toLowerCase().includes(query)));

  return <div className="stack">
    <Panel title="System captures">
      {incident !== null && <p>Incident confirmed at {new Date(incident).toLocaleString()}. Captures bracket observations in time. That timing alone cannot establish a cause.</p>}
      <div className="black-box-controls"><button type="button" disabled={busy || (!captures && !error)} onClick={() => void capture()}>
        Capture current system
      </button></div>
      {error && <p role="alert">{error}</p>}
      {!captures && !error && <p role="status">Loading captures…</p>}
      {captures && captures.length < 2 && <p className="note">Take two captures to compare the reported system state.</p>}
      {captures && captures.length >= 2 && <div className="black-box-controls">
        {(['before', 'after'] as const).map((key) => <label key={key}>{key === 'before' ? 'Earlier capture' : 'Later capture'}
          <select value={selection[key] ?? ''} disabled={busy} onChange={(event) => {
            setSelection({ ...selection, [key]: event.currentTarget.value ? Number(event.currentTarget.value) : undefined });
            setComparison(undefined);
          }}>
            <option value="">Choose a capture</option>
            {captures.map((item) => <option key={item.id} value={item.id}>{new Date(item.capturedAtMs).toLocaleString()}</option>)}
          </select>
        </label>)}
        <button type="button" disabled={busy || !selection.before || !selection.after || selection.before === selection.after}
          onClick={() => void compare()}>Compare captures</button>
      </div>}
    </Panel>
    {comparison && <Panel title="Observed differences">
      {comparison.truncated && <p role="status">Showing the first 1,000 differences.</p>}
      {comparison.incompleteCategories.length > 0 && <p className="note">
        Insufficient observations for {comparison.incompleteCategories.map((key) => categories[key]).join(', ')}.
      </p>}
      <div className="black-box-controls">
        <label>Search differences <input value={search} onChange={(event) => setSearch(event.currentTarget.value)} /></label>
        <label>Category <select value={category} onChange={(event) => setCategory(event.currentTarget.value as Category | '')}>
          <option value="">All categories</option>
          {Object.entries(categories).map(([key, name]) => <option key={key} value={key}>{name}</option>)}
        </select></label>
      </div>
      {results?.length ? <ul className="stack">{results.map((change, index) => <li key={index} className="panel">
        <strong>{change.after?.name ?? change.before?.name}</strong>
        <p>{categories[change.category]} · {change.kind}</p>
        {change.before?.detail && <p>Earlier · {change.before.detail}</p>}
        {change.after?.detail && <p>Later · {change.after.detail}</p>}
      </li>)}</ul> : <p className="note">No differences match this filter.</p>}
    </Panel>}
  </div>;
});
